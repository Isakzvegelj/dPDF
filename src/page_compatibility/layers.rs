//! Keep document-level optional content settings with their page references.
use super::{Graph, catalog_key, is_reference, page_at, page_inventory, page_reference};
use crate::{
    assembly::{path_string, qpdf_executable, rewrite_metadata, run_qpdf_cancellable},
    pages::PagePlan,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::Write,
    path::Path,
    process::Command,
    sync::atomic::AtomicBool,
};

const ERROR: &str = "Page assembly cannot preserve the PDF layer configuration; originals and existing output preserved";

#[derive(Default)]
pub(super) struct Layers {
    sources: Vec<LayerSource>,
    carrier: Option<String>,
    expected: Option<Fingerprint>,
}

struct LayerSource {
    output_page: Option<usize>,
    configuration: Fingerprint,
}

#[derive(PartialEq)]
enum Fingerprint {
    Literal(Value),
    Array(Vec<Self>),
    Dictionary(BTreeMap<String, Self>),
    Reference(usize, Option<Box<Self>>),
}

fn fingerprint(graph: &mut Graph<'_>, value: &Value) -> Result<Fingerprint> {
    fn visit(
        graph: &mut Graph<'_>,
        value: &Value,
        references: &mut HashMap<String, usize>,
        depth: usize,
    ) -> Result<Fingerprint> {
        graph.step(depth)?;
        if let Some(reference) = value.as_str().filter(|text| is_reference(text)) {
            let next = references.len();
            let index = *references.entry(reference.into()).or_insert(next);
            return if index == next {
                let target = graph.objects[format!("obj:{reference}")]
                    .get("value")
                    .context("Invalid optional content object reference")?;
                let target = visit(graph, target, references, depth + 1)?;
                Ok(Fingerprint::Reference(index, Some(Box::new(target))))
            } else {
                Ok(Fingerprint::Reference(index, None))
            };
        }
        Ok(match value {
            Value::Array(items) => Fingerprint::Array(
                items
                    .iter()
                    .map(|item| visit(graph, item, references, depth + 1))
                    .collect::<Result<_>>()?,
            ),
            Value::Object(items) => Fingerprint::Dictionary(
                items
                    .iter()
                    .filter(|(_, item)| !item.is_null())
                    .map(|(key, item)| {
                        Ok((key.clone(), visit(graph, item, references, depth + 1)?))
                    })
                    .collect::<Result<_>>()?,
            ),
            value => Fingerprint::Literal(value.clone()),
        })
    }
    visit(graph, value, &mut HashMap::new(), 0)
}

pub(super) fn verify_preserved(
    source: &Value,
    output: &Value,
    cancel: Option<&AtomicBool>,
) -> Result<()> {
    fn catalog_fingerprint(document: &Value, cancel: Option<&AtomicBool>) -> Result<Fingerprint> {
        let mut graph = Graph::new(document, cancel)?;
        let props = &graph.catalog["/OCProperties"];
        configuration(&mut graph, props)?;
        fingerprint(&mut graph, props)
    }
    ensure!(
        catalog_fingerprint(source, cancel)? == catalog_fingerprint(output, cancel)?,
        "Mark export changed the original PDF layer configuration; originals and existing output preserved"
    );
    Ok(())
}

pub(super) fn attach_marks(
    document: &Value,
    input: &Path,
    scratch: &Path,
    original_pages: usize,
    marked: &[usize],
    cancel: Option<&AtomicBool>,
) -> Result<Map<String, Value>> {
    let pages = page_inventory(document)?;
    ensure!(
        pages.len() == original_pages + marked.len(),
        "Missing companion mark pages"
    );
    let last = document["qpdf"][0]["maxobjectid"]
        .as_u64()
        .context("Missing PDF object counter")?;
    ensure!(
        last <= u64::from(u32::MAX) - 1 - 2 * marked.len() as u64,
        "Too many PDF objects for mark export"
    );
    let prefix = format!("{} 0 R", last + 1);
    let file = scratch.join("mark-prefix.txt");
    std::fs::write(&file, b"q\n")?;
    let mut changes = Map::from_iter([(
        format!("obj:{prefix}"),
        json!({"stream": {"dict": {}, "datafile": path_string(&file)?}}),
    )]);
    let mut graph = Graph::new(document, cancel)?;
    for (index, &target) in marked.iter().enumerate() {
        graph.step(0)?;
        let target_key = page_key(document, target)?;
        let mark_key = page_key(document, original_pages + index)?;
        let target_page = &graph.objects[&target_key]["value"];
        let mark_page = &graph.objects[&mark_key]["value"];
        let resource_value = graph.resolve(&target_page["/Resources"])?;
        let mut resources = optional_dictionary(resource_value)?;
        let mut xobjects = optional_dictionary(graph.resolve(&resource_value["/XObject"])?)?;
        let name = (1..)
            .map(|index| format!("/dPDFMark{index}"))
            .find(|name| !xobjects.contains_key(name))
            .unwrap();
        let form = Map::from_iter([
            ("/Type".into(), json!("/XObject")),
            ("/Subtype".into(), json!("/Form")),
            (
                "/BBox".into(),
                graph.resolve(&mark_page["/MediaBox"])?.clone(),
            ),
            (
                "/Resources".into(),
                json!(optional_dictionary(
                    graph.resolve(&mark_page["/Resources"])?
                )?),
            ),
        ]);
        let mark_streams = array(&mut graph, &pages[original_pages + index]["contents"])?;
        let form_ref = if let [stream] = mark_streams {
            let reference = stream_reference(stream)?;
            let original = graph.objects[format!("obj:{reference}")]["stream"]["dict"]
                .as_object()
                .context("Missing mark content stream")?;
            let mut dictionary = original.clone();
            dictionary.extend(form);
            changes.insert(
                format!("obj:{reference}"),
                json!({"stream": {"dict": dictionary}}),
            );
            reference.to_owned()
        } else {
            ensure!(!mark_streams.is_empty(), "Missing rendered mark contents");
            let file = scratch.join(format!("mark-form-{index}.txt"));
            let mut data = std::fs::File::create(&file)?;
            for stream in mark_streams {
                let reference = stream_reference(stream)?;
                let object = reference.trim_end_matches(" R").replace(' ', ",");
                let output = run_qpdf_cancellable(
                    Command::new(qpdf_executable())
                        .arg(format!("--show-object={object}"))
                        .arg("--filtered-stream-data")
                        .arg(path_string(input)?.as_ref()),
                    "Read rendered mark contents",
                    cancel,
                )?;
                data.write_all(&output.stdout)?;
                data.write_all(b"\n")?;
            }
            let reference = format!("{} 0 R", last + 2 + 2 * index as u64);
            changes.insert(
                format!("obj:{reference}"),
                json!({"stream": {"dict": form,"datafile": path_string(&file)?}}),
            );
            reference
        };
        xobjects.insert(name.clone(), json!(form_ref));
        resources.insert("/XObject".into(), json!(xobjects));
        let suffix = format!("{} 0 R", last + 3 + 2 * index as u64);
        let file = scratch.join(format!("mark-suffix-{index}.txt"));
        std::fs::write(&file, format!("\nQ\nq\n{name} Do\nQ\n"))?;
        changes.insert(
            format!("obj:{suffix}"),
            json!({"stream": {"dict": {}, "datafile": path_string(&file)?}}),
        );
        let mut contents = vec![json!(prefix)];
        contents.extend_from_slice(array(&mut graph, &pages[target]["contents"])?);
        contents.push(json!(suffix));
        let mut page = target_page.clone();
        page["/Contents"] = json!(contents);
        page["/Resources"] = json!(resources);
        changes.insert(target_key, json!({"value": page}));
    }
    Ok(changes)
}

fn optional_dictionary(value: &Value) -> Result<Map<String, Value>> {
    if value.is_null() {
        return Ok(Map::new());
    }
    value
        .as_object()
        .cloned()
        .context("Invalid PDF resource dictionary")
}

fn stream_reference(value: &Value) -> Result<&str> {
    value
        .as_str()
        .filter(|text| is_reference(text))
        .context("Invalid mark content reference")
}

fn page_key(document: &Value, index: usize) -> Result<String> {
    Ok(format!(
        "obj:{}",
        page_reference(page_at(page_inventory(document)?, index)?)?
    ))
}

fn array<'a>(graph: &mut Graph<'a>, value: &'a Value) -> Result<&'a [Value]> {
    let value = graph.resolve(value)?;
    if value.is_null() {
        return Ok(&[]);
    }
    value
        .as_array()
        .map(Vec::as_slice)
        .context("Invalid optional content array")
}

fn configuration<'a>(
    graph: &mut Graph<'a>,
    props: &'a Value,
) -> Result<(&'a Value, &'a [Value], &'a Value)> {
    let props = graph.resolve(props)?;
    let groups = array(graph, &props["/OCGs"])?;
    let default = graph.resolve(&props["/D"])?;
    ensure!(
        props.is_object() && default.is_object() && !props["/OCGs"].is_null(),
        "Invalid optional content configuration"
    );
    let mut owned = HashSet::new();
    for group in groups {
        ensure!(
            group.as_str().is_some_and(is_reference)
                && owned.insert(group.as_str())
                && graph.resolve(group)?["/Type"] == "/OCG",
            "Invalid optional content group registry"
        );
    }
    Ok((props, groups, default))
}

fn combined<'a>(graph: &mut Graph<'a>, settings: &[&'a Value]) -> Result<Value> {
    let mut groups = Vec::new();
    let mut owned = HashSet::new();
    let mut default = Map::new();
    let mut list_mode = None;
    for props in settings {
        let (props, source_groups, source_default) = configuration(graph, props)?;
        ensure!(
            array(graph, &props["/Configs"])?.is_empty()
                && props
                    .as_object()
                    .unwrap()
                    .keys()
                    .all(|key| matches!(key.as_str(), "/OCGs" | "/D" | "/Configs")),
            "Layered sources have alternate configurations or catalog extensions"
        );
        ensure!(
            source_default
                .as_object()
                .unwrap()
                .keys()
                .all(|key| matches!(
                    key.as_str(),
                    "/Name"
                        | "/Creator"
                        | "/BaseState"
                        | "/Intent"
                        | "/ListMode"
                        | "/ON"
                        | "/OFF"
                        | "/Order"
                        | "/RBGroups"
                        | "/Locked"
                        | "/AS"
                )),
            "Layered sources have unsupported configuration settings"
        );
        let intent = graph.resolve(&source_default["/Intent"])?;
        ensure!(
            intent.is_null() || intent == "/View" || intent == &json!(["/View"]),
            "Layered sources require a non-default viewing intent"
        );
        let mode = graph.resolve(&source_default["/ListMode"])?;
        let mode = if mode.is_null() {
            "/AllPages"
        } else {
            mode.as_str()
                .filter(|mode| matches!(*mode, "/AllPages" | "/VisiblePages"))
                .context("Invalid optional content layer list mode")?
        };
        ensure!(
            list_mode.is_none_or(|previous| previous == mode),
            "Layered sources have different layer list modes"
        );
        list_mode = Some(mode);

        let local = source_groups
            .iter()
            .map(|group| group.as_str().unwrap())
            .collect::<HashSet<_>>();
        ensure!(
            local.iter().all(|group| owned.insert(*group)),
            "Layered sources unexpectedly share imported groups"
        );
        groups.extend_from_slice(source_groups);
        let on = array(graph, &source_default["/ON"])?;
        let off = array(graph, &source_default["/OFF"])?;
        ensure!(
            on.iter()
                .chain(off)
                .all(|group| group.as_str().is_some_and(|name| local.contains(name)))
                && on.iter().all(|group| !off.contains(group)),
            "Invalid optional content visibility overrides"
        );
        let base = graph.resolve(&source_default["/BaseState"])?;
        let hidden = if base == "/OFF" {
            source_groups
                .iter()
                .filter(|group| !on.contains(group))
                .cloned()
                .collect::<Vec<_>>()
        } else {
            ensure!(
                base.is_null() || base == "/ON",
                "Layered sources have an undefined initial visibility"
            );
            off.to_vec()
        };
        for key in ["/Name", "/Creator"] {
            if let Some(value) = source_default.get(key).filter(|value| !value.is_null()) {
                default.entry(key).or_insert_with(|| value.clone());
            }
        }
        for (key, added) in [
            ("/OFF", hidden.as_slice()),
            ("/Order", array(graph, &source_default["/Order"])?),
            ("/RBGroups", array(graph, &source_default["/RBGroups"])?),
            ("/Locked", array(graph, &source_default["/Locked"])?),
            ("/AS", array(graph, &source_default["/AS"])?),
        ] {
            if !added.is_empty() {
                default
                    .entry(key)
                    .or_insert_with(|| json!([]))
                    .as_array_mut()
                    .unwrap()
                    .extend_from_slice(added);
            }
        }
    }
    if list_mode == Some("/VisiblePages") {
        default.insert("/ListMode".into(), json!("/VisiblePages"));
    }
    Ok(json!({"/OCGs": groups, "/D": default}))
}

impl Layers {
    pub(super) fn is_present(&self) -> bool {
        !self.sources.is_empty()
    }

    pub(super) fn capture(
        &mut self,
        document: &Value,
        path: &Path,
        plan: &PagePlan,
        source: usize,
        keep_catalog: bool,
        cancel: Option<&AtomicBool>,
    ) -> Result<()> {
        let mut graph = Graph::new(document, cancel)?;
        let props = &graph.catalog["/OCProperties"];
        if props.is_null() {
            return Ok(());
        }
        (|| -> Result<()> {
            configuration(&mut graph, props)?;
            let configuration = fingerprint(&mut graph, props)?;
            let output_page = if keep_catalog {
                None
            } else {
                let (output, page) = plan
                    .pages()
                    .iter()
                    .enumerate()
                    .find(|(_, page)| page.source == source)
                    .context("Missing selected page for optional content copy")?;
                let key = page_key(document, page.page)?;
                let mut dictionary = document["qpdf"][1][&key]["value"].clone();
                let marker = self.carrier.get_or_insert_with(|| {
                    format!("/dPDFOptionalContent{}", uuid::Uuid::new_v4().simple())
                });
                ensure!(
                    dictionary.is_object() && dictionary.get(marker.as_str()).is_none(),
                    "Invalid selected page for optional content copy"
                );
                dictionary[marker.as_str()] = props.clone();
                // The page brings the real object references with it while qpdf
                // assigns destination object numbers. Only the private snapshot is altered.
                rewrite_metadata(
                    path,
                    path.parent().context("Missing layer snapshot directory")?,
                    Map::from_iter([(key, json!({"value": dictionary}))]),
                    "Stage PDF optional content",
                    "disable",
                    cancel,
                )?;
                Some(output)
            };
            self.sources.push(LayerSource {
                output_page,
                configuration,
            });
            Ok(())
        })()
        .context(ERROR)
    }

    pub(super) fn restore(
        &mut self,
        document: &Value,
        changes: &mut Map<String, Value>,
        cancel: Option<&AtomicBool>,
    ) -> Result<()> {
        if !self.is_present() {
            return Ok(());
        }
        (|| -> Result<()> {
            let mut graph = Graph::new(document, cancel)?;
            let mut configurations = Vec::new();
            for source in &self.sources {
                let value = if let Some(index) = source.output_page {
                    let key = page_key(document, index)?;
                    &document["qpdf"][1][&key]["value"][self.carrier.as_deref().unwrap()]
                } else {
                    &graph.catalog["/OCProperties"]
                };
                ensure!(
                    fingerprint(&mut graph, value)? == source.configuration,
                    "Layer configuration changed while copying pages"
                );
                configurations.push(value);
            }
            let props = if configurations.len() == 1 {
                configurations[0].clone()
            } else {
                combined(&mut graph, &configurations)?
            };
            self.expected = Some(fingerprint(&mut graph, &props)?);
            let catalog = changes
                .entry(catalog_key(document)?)
                .or_insert_with(|| json!({"value": graph.catalog}));
            catalog["value"]["/OCProperties"] = props;

            if let Some(marker) = &self.carrier {
                for page in page_inventory(document)? {
                    graph.step(0)?;
                    let key = format!("obj:{}", page_reference(page)?);
                    let value = &graph.objects[&key]["value"];
                    if value.get(marker).is_some() {
                        let record = changes
                            .entry(key)
                            .or_insert_with(|| json!({"value": value}));
                        record["value"]
                            .as_object_mut()
                            .context("Invalid copied layer page")?
                            .remove(marker);
                    }
                }
            }
            Ok(())
        })()
        .context(ERROR)
    }

    pub(super) fn validate(&self, document: &Value, cancel: Option<&AtomicBool>) -> Result<()> {
        if let Some(expected) = &self.expected {
            let mut graph = Graph::new(document, cancel)?;
            let props = &graph.catalog["/OCProperties"];
            ensure!(
                &fingerprint(&mut graph, props)? == expected,
                "Layer configuration changed while writing output"
            );
            if let Some(marker) = &self.carrier {
                for page in page_inventory(document)? {
                    graph.step(0)?;
                    let key = format!("obj:{}", page_reference(page)?);
                    ensure!(
                        graph.objects[key]["value"].get(marker).is_none(),
                        "Temporary layer metadata remained on an output page"
                    );
                }
            }
        }
        Ok(())
    }
}
