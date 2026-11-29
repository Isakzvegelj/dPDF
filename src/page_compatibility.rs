//! Narrow assembly refusals. This is not general destination-tree repair or a
//! complete metadata-preservation proof. All inspection remains byte-only.
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
    sync::atomic::AtomicBool,
};

use crate::{
    assembly::inspect_metadata_cancellable,
    pages::{PagePlan, SourcePage},
};

#[derive(Default, PartialEq, Eq)]
pub(crate) struct CatalogAttachments {
    names: HashSet<String>,
    associated: Vec<AssociatedFile>,
}

impl CatalogAttachments {
    fn is_empty(&self) -> bool {
        self.names.is_empty() && self.associated.is_empty()
    }
}

#[derive(PartialEq, Eq)]
struct AssociatedFile {
    attributes: BTreeMap<&'static str, String>,
    embedded_types: BTreeMap<String, Value>,
}

pub(crate) fn inspect_sources(
    paths: &[PathBuf],
    plan: &PagePlan,
    preserve_catalog: bool,
    cancel: Option<&AtomicBool>,
) -> Result<CatalogAttachments> {
    let used_sources: HashSet<_> = plan.pages().iter().map(|page| page.source).collect();
    let mut retained = CatalogAttachments::default();
    for (index, path) in paths.iter().enumerate() {
        crate::background_jobs::check_cancelled(cancel)?;
        if index != 0 && !used_sources.contains(&index) {
            continue;
        }
        let document = inspect_metadata_cancellable(path, cancel)?;
        refuse_xfa(&document)?;
        let attachments = attachment_inventory(&document, cancel)?;
        ensure!(
            attachments.is_empty() || (index == 0 && preserve_catalog),
            "Page assembly cannot preserve catalog attachments or associated files for this edit; originals and existing output preserved"
        );
        if index == 0 && preserve_catalog {
            retained = attachments;
        }
    }
    Ok(retained)
}

fn catalog(document: &Value) -> Result<&Value> {
    let objects = &document["qpdf"][1];
    let root = objects["trailer"]["value"]["/Root"]
        .as_str()
        .context("Missing PDF catalog reference")?;
    let catalog = &objects[format!("obj:{root}")]["value"];
    ensure!(catalog.is_object(), "Missing PDF catalog dictionary");
    Ok(catalog)
}

fn refuse_xfa(document: &Value) -> Result<()> {
    let Some(form) = catalog(document)?
        .get("/AcroForm")
        .filter(|form| !form.is_null())
    else {
        return Ok(());
    };
    let form = match form.as_str() {
        Some(reference) => &document["qpdf"][1][format!("obj:{reference}")]["value"],
        None => form,
    };
    ensure!(
        form.is_object() && form["/XFA"].is_null(),
        "Page assembly cannot preserve XFA or unresolved form data; originals and existing output preserved"
    );
    Ok(())
}

fn attachment_inventory(
    document: &Value,
    cancel: Option<&AtomicBool>,
) -> Result<CatalogAttachments> {
    let names = document["attachments"]
        .as_object()
        .context("Missing catalog attachment inventory")?
        .keys()
        .cloned()
        .collect();
    // qpdf's attachment list covers the EmbeddedFiles name tree. Catalog /AF
    // entries can refer to a separate filespec that isn't in that name tree.
    let associated = Graph {
        objects: &document["qpdf"][1],
        catalog: catalog(document)?,
        pages: HashSet::new(),
        remaining: 1_000_000,
        cancel,
    }
    .catalog_associated_files()
    .context(
        "Page assembly cannot inspect catalog associated files; originals and existing output preserved",
    )?;
    Ok(CatalogAttachments { names, associated })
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
    pages: HashSet<&'a str>,
    remaining: usize,
    cancel: Option<&'a AtomicBool>,
}
impl<'a> Graph<'a> {
    fn step(&mut self, depth: usize) -> Result<()> {
        crate::background_jobs::check_cancelled(self.cancel)?;
        ensure!(
            depth < 64 && self.remaining > 0,
            "Page-link metadata exceeds its bounded validation scope"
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
                .context("Unresolved page-link metadata reference")?;
        }
        bail!("Page-link reference exceeds 16 levels")
    }

    fn catalog_associated_files(&mut self) -> Result<Vec<AssociatedFile>> {
        let associated = self.resolve(&self.catalog["/AF"])?;
        if associated.is_null() {
            return Ok(Vec::new());
        }
        let mut files = Vec::new();
        for value in associated.as_array().context("Invalid catalog /AF array")? {
            let spec = self.resolve(value)?;
            ensure!(spec.is_object(), "Invalid associated file specification");
            let mut attributes = BTreeMap::new();
            for key in [
                "/F",
                "/UF",
                "/DOS",
                "/Mac",
                "/Unix",
                "/FS",
                "/Desc",
                "/AFRelationship",
            ] {
                if let Some(attribute) = spec.get(key)
                    && let Some(attribute) = self.resolve(attribute)?.as_str()
                {
                    attributes.insert(key, attribute.to_owned());
                }
            }
            let mut embedded_types = BTreeMap::new();
            let embedded = self.resolve(&spec["/EF"])?;
            if !embedded.is_null() {
                for (key, stream) in embedded
                    .as_object()
                    .context("Invalid embedded file table")?
                {
                    self.step(0)?;
                    let reference = stream.as_str().context("Missing embedded file reference")?;
                    let dictionary = self.objects[format!("obj:{reference}")]["stream"]["dict"]
                        .as_object()
                        .context("Missing embedded file stream")?;
                    embedded_types.insert(
                        key.clone(),
                        dictionary.get("/Subtype").cloned().unwrap_or_default(),
                    );
                }
            }
            files.push(AssociatedFile {
                attributes,
                embedded_types,
            });
        }
        Ok(files)
    }
    fn named(&mut self, tree: &'a Value, name: &str, depth: usize) -> Result<Option<&'a Value>> {
        self.step(depth)?;
        let tree = self.resolve(tree)?;
        if let Some(values) = tree.get("/Names") {
            let values = self
                .resolve(values)?
                .as_array()
                .context("Invalid destination names")?;
            let (pairs, remainder) = values.as_chunks::<2>();
            ensure!(remainder.is_empty(), "Invalid destination name pairs");
            for pair in pairs {
                self.step(depth)?;
                if self.resolve(&pair[0])?.as_str() == Some(name) {
                    return Ok(Some(&pair[1]));
                }
            }
        }
        if let Some(kids) = tree.get("/Kids") {
            let kids = self
                .resolve(kids)?
                .as_array()
                .context("Invalid destination tree children")?;
            for child in kids {
                if let Some(destination) = self.named(child, name, depth + 1)? {
                    return Ok(Some(destination));
                }
            }
        }
        Ok(None)
    }
    fn destination(&mut self, value: &'a Value, depth: usize, primary_catalog: bool) -> Result<()> {
        self.step(depth)?;
        let value = self.resolve(value)?;
        if let Some(array) = value.as_array() {
            ensure!(
                array
                    .first()
                    .and_then(Value::as_str)
                    .is_some_and(|page| self.pages.contains(page)),
                "Retained page link targets a page outside the output page tree"
            );
            return Ok(());
        }
        if let Some(destination) = value.get("/D") {
            return self.destination(destination, depth + 1, primary_catalog);
        }
        let name = value
            .as_str()
            .context("Unsupported local page-link destination")?;
        // A secondary link may match a name in the output catalog while pointing
        // to a different page than it did in its own document.
        ensure!(
            primary_catalog,
            "Named page link requires its source catalog"
        );
        // Old catalog /Dests uses PDF name keys; name-tree keys are PDF strings.
        let legacy_key = if name.starts_with('/') {
            name.to_owned()
        } else if let Some(text) = name.strip_prefix("u:") {
            format!("/{text}")
        } else {
            String::new()
        };
        if let Some(legacy) = self.catalog.get("/Dests") {
            let legacy = self.resolve(legacy)?;
            if let Some(target) = legacy.get(&legacy_key) {
                return self.destination(target, depth + 1, primary_catalog);
            }
        }
        let lookup = name.strip_prefix('/').map(|text| format!("u:{text}"));
        if let Some(names) = self.catalog.get("/Names") {
            let names = self.resolve(names)?;
            if let Some(tree) = names.get("/Dests")
                && let Some(target) =
                    self.named(tree, lookup.as_deref().unwrap_or(name), depth + 1)?
            {
                return self.destination(target, depth + 1, primary_catalog);
            }
        }
        bail!("Retained page link has an unresolved named destination")
    }
    fn action(&mut self, value: &'a Value, depth: usize, primary_catalog: bool) -> Result<()> {
        self.step(depth)?;
        let value = self.resolve(value)?;
        if let Some(actions) = value.as_array() {
            for action in actions {
                self.action(action, depth + 1, primary_catalog)?;
            }
            return Ok(());
        }
        let action = value.as_object().context("Unsupported page-link action")?;
        if action.get("/S").and_then(Value::as_str) == Some("/GoTo") {
            self.destination(
                action.get("/D").context("Missing local link target")?,
                depth + 1,
                primary_catalog,
            )?;
        }
        if let Some(next) = action.get("/Next") {
            self.action(next, depth + 1, primary_catalog)?;
        }
        Ok(())
    }
    fn page_links(
        &mut self,
        pages: &'a [Value],
        source_pages: &[SourcePage],
        preserve_catalog: bool,
    ) -> Result<()> {
        ensure!(
            pages.len() == source_pages.len(),
            "Output has an unexpected page count"
        );
        for (page, source_page) in pages.iter().zip(source_pages) {
            let primary_catalog = preserve_catalog && source_page.source == 0;
            self.step(0)?;
            let dictionary = self.resolve(
                page.get("object")
                    .context("Missing output page reference")?,
            )?;
            let Some(annotations) = dictionary.get("/Annots") else {
                continue;
            };
            let annotations = self.resolve(annotations)?;
            if annotations.is_null() {
                continue;
            }
            for annotation in annotations
                .as_array()
                .context("Invalid output annotations")?
            {
                self.step(0)?;
                let annotation = self
                    .resolve(annotation)?
                    .as_object()
                    .context("Invalid output annotation dictionary")?;
                if let Some(destination) = annotation.get("/Dest") {
                    self.destination(destination, 0, primary_catalog)?;
                }
                if let Some(action) = annotation.get("/A") {
                    self.action(action, 0, primary_catalog)?;
                }
                if let Some(additional) = annotation.get("/AA") {
                    let additional = self
                        .resolve(additional)?
                        .as_object()
                        .context("Invalid annotation actions")?;
                    for action in additional.values() {
                        self.action(action, 0, primary_catalog)?;
                    }
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn validate(
    document: &Value,
    attachments: &CatalogAttachments,
    plan: &PagePlan,
    preserve_catalog: bool,
    cancel: Option<&AtomicBool>,
) -> Result<()> {
    crate::background_jobs::check_cancelled(cancel)?;
    ensure!(
        &attachment_inventory(document, cancel)? == attachments,
        "Page assembly changed the catalog attachment inventory; originals and existing output preserved"
    );
    let catalog = catalog(document)?;
    let output_pages = document["pages"]
        .as_array()
        .context("Missing output page inventory")?;
    let pages = output_pages
        .iter()
        .map(|page| {
            page["object"]
                .as_str()
                .context("Invalid output page reference")
        })
        .collect::<Result<HashSet<_>>>()?;
    Graph { objects: &document["qpdf"][1], catalog, pages, remaining: 1_000_000, cancel }
        .page_links(output_pages, plan.pages(), preserve_catalog)
        .context("Page assembly cannot preserve retained internal page links; originals and existing output preserved")?;
    crate::review::validate_assembled_review(document, plan, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn validate(
        document: &Value,
        attachments: &CatalogAttachments,
        cancel: Option<&AtomicBool>,
    ) -> Result<()> {
        super::validate(
            document,
            attachments,
            &PagePlan::new(vec![1]).unwrap(),
            true,
            cancel,
        )
    }

    fn document(destination: Value) -> Value {
        json!({
            "attachments": {}, "pages": [{"object": "3 0 R"}],
            "qpdf": [{}, {
                "trailer": {"value": {"/Root": "1 0 R"}},
                "obj:1 0 R": {"value": {"/Type": "/Catalog"}},
                "obj:3 0 R": {"value": {"/Annots": ["5 0 R"]}},
                "obj:5 0 R": {"value": {"/Type": "/Annot", "/Subtype": "/Link", "/Dest": destination}}
            }]
        })
    }
    #[test]
    fn direct_destinations_must_refer_to_an_output_page() {
        assert!(
            validate(
                &document(json!(["3 0 R", "/Fit"])),
                &CatalogAttachments::default(),
                None
            )
            .is_ok()
        );
        for target in [
            json!(["4 0 R", "/Fit"]),
            json!([0, "/Fit"]),
            json!([]),
            Value::Null,
        ] {
            assert!(validate(&document(target), &CatalogAttachments::default(), None).is_err());
        }
    }
    #[test]
    fn named_tree_and_legacy_destination_dictionaries_are_resolved() {
        let mut tree = document(json!("u:generated target R"));
        tree["qpdf"][1]["obj:1 0 R"]["value"]["/Names"] = json!({"/Dests": {"/Kids": ["7 0 R"]}});
        tree["qpdf"][1]["obj:7 0 R"] =
            json!({"value": {"/Names": ["u:generated target R", {"/D": ["3 0 R", "/Fit"]}]}});
        assert!(validate(&tree, &CatalogAttachments::default(), None).is_ok());
        tree["qpdf"][1]["obj:7 0 R"]["value"]["/Names"][1]["/D"][0] = json!("4 0 R");
        assert!(validate(&tree, &CatalogAttachments::default(), None).is_err());
        let mut legacy = document(json!("/target"));
        legacy["qpdf"][1]["obj:1 0 R"]["value"]["/Dests"] =
            json!({"/target": {"/D": ["3 0 R", "/Fit"]}});
        assert!(validate(&legacy, &CatalogAttachments::default(), None).is_ok());
        assert!(
            validate(
                &document(json!("u:missing")),
                &CatalogAttachments::default(),
                None
            )
            .is_err()
        );
    }
    #[test]
    fn next_actions_are_checked_even_after_an_external_action() {
        let mut data = document(json!(["3 0 R", "/Fit"]));
        data["qpdf"][1]["obj:5 0 R"]["value"] = json!({"/A": {"/S": "/URI", "/URI": "u:https://example.invalid/", "/Next": [{"/S": "/GoTo", "/D": ["3 0 R", "/Fit"]}]}});
        assert!(validate(&data, &CatalogAttachments::default(), None).is_ok());
        data["qpdf"][1]["obj:5 0 R"]["value"]["/A"]["/Next"][0]["/D"][0] = json!("4 0 R");
        assert!(validate(&data, &CatalogAttachments::default(), None).is_err());
    }
    #[test]
    fn cyclic_actions_and_destination_trees_are_bounded_refusals() {
        let mut data = document(json!(["3 0 R", "/Fit"]));
        data["qpdf"][1]["obj:5 0 R"]["value"] = json!({"/A": "7 0 R"});
        data["qpdf"][1]["obj:7 0 R"] = json!({"value": {"/S": "/URI", "/Next": "7 0 R"}});
        assert!(validate(&data, &CatalogAttachments::default(), None).is_err());
        let mut tree = document(json!("u:missing"));
        tree["qpdf"][1]["obj:1 0 R"]["value"]["/Names"] = json!({"/Dests": "7 0 R"});
        tree["qpdf"][1]["obj:7 0 R"] = json!({"value": {"/Kids": ["7 0 R"]}});
        assert!(validate(&tree, &CatalogAttachments::default(), None).is_err());
    }
    #[test]
    fn attachment_inventory_and_cancellation_are_checked() {
        let mut data = document(json!(["3 0 R", "/Fit"]));
        let attachments = CatalogAttachments {
            names: HashSet::from(["generated.txt".to_owned()]),
            ..CatalogAttachments::default()
        };
        assert!(validate(&data, &attachments, None).is_err());
        data["attachments"] = json!({"generated.txt": {}});
        assert!(validate(&data, &attachments, None).is_ok());
        assert!(validate(&data, &attachments, Some(&AtomicBool::new(true))).is_err());
    }

    #[test]
    fn catalog_associated_files_survive_renumbering_and_cannot_disappear() {
        let mut data = document(json!(["3 0 R", "/Fit"]));
        let objects = &mut data["qpdf"][1];
        objects["obj:1 0 R"]["value"]["/AF"] = json!("7 0 R");
        objects["obj:7 0 R"] = json!({"value": ["8 0 R"]});
        objects["obj:8 0 R"] = json!({"value": {
            "/UF": "u:fixture.dat", "/AFRelationship": "/Data", "/EF": {"/F": "9 0 R"},
        }});
        objects["obj:9 0 R"] =
            json!({"stream": {"dict": {"/Subtype": "/application/octet-stream"}}});
        let inventory = attachment_inventory(&data, None).unwrap();
        assert!(inventory.names.is_empty());
        assert!(!inventory.is_empty());
        assert!(validate(&data, &inventory, None).is_ok());

        let mut output = data.clone();
        let objects = &mut output["qpdf"][1];
        objects["obj:7 0 R"]["value"] = json!(["20 0 R"]);
        objects["obj:20 0 R"] = objects["obj:8 0 R"].take();
        objects["obj:20 0 R"]["value"]["/EF"]["/F"] = json!("21 0 R");
        objects["obj:21 0 R"] = objects["obj:9 0 R"].take();
        assert!(validate(&output, &inventory, None).is_ok());
        output["qpdf"][1]["obj:20 0 R"]["value"]["/AFRelationship"] = json!("/Source");
        assert!(validate(&output, &inventory, None).is_err());
        output["qpdf"][1]["obj:1 0 R"]["value"]["/AF"] = Value::Null;
        assert!(validate(&output, &inventory, None).is_err());
    }
}
