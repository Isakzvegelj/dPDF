//! Preserve catalog metadata for explicit PDF page assembly.
mod layers;
use crate::{assembly::inspect_metadata_cancellable, pages::PagePlan};
use anyhow::{Context, Result, bail, ensure};
pub(crate) use layers::Layers;
use serde_json::{Map, Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

fn catalog_key(document: &Value) -> Result<String> {
    let root = document["qpdf"][1]["trailer"]["value"]["/Root"]
        .as_str()
        .context("Missing PDF catalog reference")?;
    Ok(format!("obj:{root}"))
}

fn catalog(document: &Value) -> Result<&Value> {
    let catalog = &document["qpdf"][1][catalog_key(document)?]["value"];
    ensure!(catalog.is_object(), "Missing PDF catalog dictionary");
    Ok(catalog)
}

pub(crate) fn has_optional_content(document: &Value) -> Result<bool> {
    Ok(!catalog(document)?["/OCProperties"].is_null())
}

pub(crate) fn verify_optional_content(
    source: &Value,
    output: &Value,
    cancel: Option<&AtomicBool>,
) -> Result<()> {
    layers::verify_preserved(source, output, cancel)
}

pub(crate) fn attach_layered_marks(
    document: &Value,
    input: &Path,
    scratch: &Path,
    original_pages: usize,
    marked: &[usize],
    cancel: Option<&AtomicBool>,
) -> Result<Map<String, Value>> {
    layers::attach_marks(document, input, scratch, original_pages, marked, cancel)
}

fn page_inventory(document: &Value) -> Result<&[Value]> {
    document["pages"]
        .as_array()
        .map(Vec::as_slice)
        .context("Missing page inventory")
}

fn page_reference(page: &Value) -> Result<&str> {
    page["object"]
        .as_str()
        .context("Invalid PDF page reference")
}

fn page_at(pages: &[Value], index: usize) -> Result<&Value> {
    pages
        .get(index)
        .context("Page-link inventory does not match the page plan")
}

fn is_reference(text: &str) -> bool {
    let mut parts = text.split_whitespace();
    parts.next().is_some_and(|part| part.parse::<u32>().is_ok())
        && parts.next().is_some_and(|part| part.parse::<u16>().is_ok())
        && parts.next() == Some("R")
        && parts.next().is_none()
}

struct Graph<'a> {
    objects: &'a Value,
    catalog: &'a Value,
    remaining: usize,
    cancel: Option<&'a AtomicBool>,
}
impl<'a> Graph<'a> {
    fn new(document: &'a Value, cancel: Option<&'a AtomicBool>) -> Result<Self> {
        Ok(Self {
            objects: &document["qpdf"][1],
            catalog: catalog(document)?,
            remaining: 1_000_000,
            cancel,
        })
    }

    fn step(&mut self, depth: usize) -> Result<()> {
        crate::background_jobs::check_cancelled(self.cancel)?;
        ensure!(
            depth < 64 && self.remaining > 0,
            "Form metadata exceeds its bounded validation scope"
        );
        self.remaining -= 1;
        Ok(())
    }
    fn resolve(&mut self, mut value: &'a Value) -> Result<&'a Value> {
        for _ in 0..16 {
            self.step(0)?;
            let Some(reference) = value.as_str().filter(|text| is_reference(text)) else {
                return Ok(value);
            };
            value = self
                .objects
                .get(format!("obj:{reference}"))
                .and_then(|record| record.get("value"))
                .context("Unresolved form metadata reference")?;
        }
        bail!("Form reference exceeds 16 levels")
    }
}

const PRESERVATION_ERROR: &str = "Page assembly cannot preserve form calculations for this edit; originals and existing output preserved";

#[derive(Default)]
pub(crate) struct FormCalculations {
    present: bool,
    widgets: Vec<Widget>,
    calculations: Vec<Calculation>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Widget {
    page: usize,
    name: String,
    field_type: String,
}

struct Calculation {
    widgets: Vec<Widget>,
    script: Script,
}

#[derive(PartialEq, Eq)]
enum Script {
    Inline(String),
    Stream { length: u64 },
}

fn fields<'a>(document: &'a Value, graph: &mut Graph<'a>) -> Result<Vec<(Widget, &'a str)>> {
    document["acroform"]["fields"]
        .as_array()
        .context("Missing form field inventory")?
        .iter()
        .map(|field| {
            graph.step(0)?;
            let name = field["fullname"]
                .as_str()
                .filter(|name| !name.is_empty())
                .context("Missing form field name")?;
            let page = field["pageposfrom1"]
                .as_u64()
                .and_then(|page| usize::try_from(page).ok())
                .and_then(|page| page.checked_sub(1))
                .context("Missing form field page")?;
            let field_type = field["fieldtype"]
                .as_str()
                .context("Missing form field type")?;
            let id = field["object"]
                .as_str()
                .filter(|text| is_reference(text))
                .context("Missing form field reference")?;
            Ok((
                Widget {
                    page,
                    name: name.into(),
                    field_type: field_type.into(),
                },
                id,
            ))
        })
        .collect()
}

fn order<'a>(graph: &mut Graph<'a>) -> Result<&'a [Value]> {
    let form = graph.resolve(&graph.catalog["/AcroForm"])?;
    let order = graph.resolve(&form["/CO"])?;
    if order.is_null() {
        return Ok(&[]);
    }
    order
        .as_array()
        .map(Vec::as_slice)
        .context("Invalid interactive form calculation order")
}

fn calculation_field<'a>(graph: &mut Graph<'a>, mut reference: &'a str) -> Result<Option<&'a str>> {
    // QPDF lists the widget's object. The calculation and /CO can instead
    // refer to its separate terminal field dictionary.
    let mut depth = 0;
    loop {
        graph.step(depth)?;
        let field = graph.resolve(&graph.objects[format!("obj:{reference}")]["value"])?;
        let actions = graph.resolve(&field["/AA"])?;
        if !actions["/C"].is_null() {
            return Ok(Some(reference));
        }
        let Some(parent) = field["/Parent"]
            .as_str()
            .filter(|parent| is_reference(parent))
        else {
            return Ok(None);
        };
        reference = parent;
        depth += 1;
    }
}

fn script(graph: &mut Graph<'_>, reference: &str) -> Result<Script> {
    let field = graph.resolve(&graph.objects[format!("obj:{reference}")]["value"])?;
    let actions = graph.resolve(&field["/AA"])?;
    let action = graph.resolve(&actions["/C"])?;
    ensure!(
        action["/S"] == "/JavaScript",
        "Unsupported form calculation action"
    );
    let source = &action["/JS"];
    if let Some(reference) = source.as_str().filter(|text| is_reference(text)) {
        let record = &graph.objects[format!("obj:{reference}")];
        if let Some(dictionary) = record["stream"].get("dict") {
            // Assembly preserves encoded streams. The metadata view can also
            // check that the copied action still refers to a stream of this length.
            let length = graph
                .resolve(&dictionary["/Length"])?
                .as_u64()
                .context("Missing calculated form script stream length")?;
            return Ok(Script::Stream { length });
        }
    }
    graph
        .resolve(source)?
        .as_str()
        .filter(|script| script.starts_with("u:") || script.starts_with("b:"))
        .map(|script| Script::Inline(script.into()))
        .context("Unsupported form calculation script")
}

impl FormCalculations {
    pub(crate) fn inspect_sources(
        paths: &[PathBuf],
        plan: &PagePlan,
        preserve_catalog: bool,
        cancel: Option<&AtomicBool>,
    ) -> Result<(Self, Layers)> {
        let used: HashSet<_> = plan.pages().iter().map(|page| page.source).collect();
        let mut retained = Self::default();
        let mut layers = Layers::default();
        for (index, path) in paths.iter().enumerate() {
            let keep_catalog = index == 0 && preserve_catalog;
            if keep_catalog || used.contains(&index) {
                let metadata = inspect_metadata_cancellable(path, cancel)?;
                retained.capture(&metadata, plan, index, keep_catalog, cancel)?;
                layers.capture(&metadata, path, plan, index, keep_catalog, cancel)?;
            }
        }
        Ok((retained, layers))
    }

    pub(crate) fn is_present(&self) -> bool {
        self.present
    }

    fn capture(
        &mut self,
        document: &Value,
        plan: &PagePlan,
        source: usize,
        keep_catalog: bool,
        cancel: Option<&AtomicBool>,
    ) -> Result<()> {
        self.capture_source(document, plan, source, keep_catalog, cancel)
            .context(PRESERVATION_ERROR)
    }

    fn capture_source(
        &mut self,
        document: &Value,
        plan: &PagePlan,
        source: usize,
        keep_catalog: bool,
        cancel: Option<&AtomicBool>,
    ) -> Result<()> {
        let mut graph = Graph::new(document, cancel)?;
        let order = order(&mut graph)?;
        if order.is_empty() {
            return Ok(());
        }
        self.present = true;
        let mut pages = HashMap::new();
        let mut duplicate_pages = HashSet::new();
        for (output, page) in plan
            .pages()
            .iter()
            .enumerate()
            .filter(|(_, p)| p.source == source)
        {
            graph.step(0)?;
            if pages.insert(page.page, output).is_some() {
                duplicate_pages.insert(page.page);
            }
        }
        let fields = fields(document, &mut graph)?;
        if !fields
            .iter()
            .any(|(field, _)| pages.contains_key(&field.page))
        {
            return Ok(());
        }
        if !keep_catalog {
            let names = graph.resolve(&graph.catalog["/Names"])?;
            let open_action = graph.resolve(&graph.catalog["/OpenAction"])?;
            ensure!(
                names["/JavaScript"].is_null()
                    && graph.catalog["/AA"].is_null()
                    && open_action["/S"] != "/JavaScript",
                "Calculated form uses actions in its original document catalog"
            );
        }

        // A formula can read any of its original form's fields. Keep all
        // widgets on their corresponding output pages and require the original names.
        let mut by_reference: HashMap<_, Vec<_>> = HashMap::new();
        for (mut widget, reference) in fields {
            ensure!(
                !duplicate_pages.contains(&widget.page),
                "A page used by a calculated form was duplicated"
            );
            widget.page = *pages
                .get(&widget.page)
                .context("A page used by a calculated form was left out")?;
            if let Some(owner) = calculation_field(&mut graph, reference)? {
                by_reference.entry(owner).or_default().push(widget.clone());
            }
            self.widgets.push(widget);
        }
        let mut seen = HashSet::new();
        for value in order {
            let reference = value
                .as_str()
                .context("Invalid calculation field reference")?;
            ensure!(
                seen.insert(reference),
                "Duplicate field in calculation order"
            );
            let widgets = by_reference
                .remove(reference)
                .context("Calculation field has no retained widget")?;
            self.calculations.push(Calculation {
                widgets,
                script: script(&mut graph, reference)?,
            });
        }
        Ok(())
    }

    fn expected_order<'a>(&self, document: &'a Value, graph: &mut Graph<'a>) -> Result<Vec<Value>> {
        if self.widgets.is_empty() {
            return Ok(Vec::new());
        }
        let mut expected = HashMap::new();
        let names: HashSet<_> = self
            .widgets
            .iter()
            .map(|widget| widget.name.as_str())
            .collect();
        for widget in &self.widgets {
            *expected.entry(widget).or_insert(0usize) += 1;
        }
        let mut actual: HashMap<_, Vec<_>> = HashMap::new();
        for (widget, reference) in fields(document, graph)? {
            if names.contains(widget.name.as_str()) {
                actual.entry(widget).or_default().push(reference);
            }
        }
        ensure!(
            actual.len() == expected.len()
                && expected.iter().all(|(widget, &count)| {
                    actual.get(*widget).is_some_and(|refs| refs.len() == count)
                }),
            "Calculated form field names or their page assignments changed"
        );
        self.calculations
            .iter()
            .map(|calculation| {
                let mut owner = None;
                for widget in &calculation.widgets {
                    for reference in &actual[widget] {
                        let reference = calculation_field(graph, reference)?
                            .context("Assembled form field lost its calculation action")?;
                        ensure!(
                            *owner.get_or_insert(reference) == reference,
                            "A calculated field split into different assembled fields"
                        );
                    }
                }
                let reference = owner.context("Assembled calculation field has no widget")?;
                ensure!(
                    script(graph, reference)? == calculation.script,
                    "Assembled form calculation changed"
                );
                Ok(json!(reference))
            })
            .collect()
    }

    pub(crate) fn restore(
        &self,
        document: &Value,
        changes: &mut Map<String, Value>,
        cancel: Option<&AtomicBool>,
    ) -> Result<()> {
        if !self.present {
            return Ok(());
        }
        let mut graph = Graph::new(document, cancel)?;
        let expected = self
            .expected_order(document, &mut graph)
            .context(PRESERVATION_ERROR)?;
        if order(&mut graph)? == expected.as_slice() {
            return Ok(());
        }
        let form = &graph.catalog["/AcroForm"];
        let patched = if let Some(reference) = form.as_str().filter(|text| is_reference(text)) {
            // Preserve an indirect form's identity and any other changes in its object.
            let key = format!("obj:{reference}");
            let object = &graph.objects[&key]["value"];
            &mut changes
                .entry(key)
                .or_insert_with(|| json!({"value": object}))["value"]
        } else {
            let key = catalog_key(document)?;
            let record = changes
                .entry(key)
                .or_insert_with(|| json!({"value": graph.catalog}));
            &mut record["value"]["/AcroForm"]
        };
        let dictionary = patched.as_object_mut().context(PRESERVATION_ERROR)?;
        if expected.is_empty() {
            dictionary.remove("/CO");
        } else {
            dictionary.insert("/CO".into(), Value::Array(expected));
        }
        Ok(())
    }

    pub(crate) fn validate(&self, document: &Value, cancel: Option<&AtomicBool>) -> Result<()> {
        if self.present {
            let mut graph = Graph::new(document, cancel)?;
            let expected = self
                .expected_order(document, &mut graph)
                .context(PRESERVATION_ERROR)?;
            ensure!(
                order(&mut graph)? == expected.as_slice(),
                PRESERVATION_ERROR
            );
        }
        Ok(())
    }
}
