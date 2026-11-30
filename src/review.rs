//! Independent review revisions and interoperable PDF annotations. Never signature content.
use crate::{
    assembly::{ExportResult, SourceSnapshot, path_string, qpdf_executable},
    document::NormalizedRect,
    pages::PagePlan,
};
use anyhow::{Context, Result, bail, ensure};
use pdfium_render::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, atomic::AtomicBool},
};

const MAX_MODEL: usize = 1024 * 1024;
const MAX_REMARKS: usize = 1000;
const MAX_REMARK_ID: u32 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    pub id: u32,
    pub label: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Note,
    Highlight,
    Underline,
}
impl Kind {
    fn native_subtype(self) -> &'static str {
        match self {
            Self::Note => "/Text",
            Self::Highlight => "/Highlight",
            Self::Underline => "/Underline",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remark {
    pub id: u32,
    pub page: usize,
    pub revision: u32,
    pub kind: Kind,
    pub bounds: NormalizedRect,
    pub text: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Filter {
    All,
    Current,
    Selected(Vec<u32>),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub schema_version: u32,
    pub workspace: String,
    pub revisions: Vec<Revision>,
    pub current: u32,
    pub visible: bool,
    pub filter: Filter,
    pub remarks: Vec<Remark>,
    #[serde(skip)]
    native_markup: Arc<HashMap<u32, NativeMarkup>>,
    #[serde(skip)]
    source_remark_ids: Arc<HashSet<u32>>,
}
impl Default for Review {
    fn default() -> Self {
        Self {
            schema_version: 1,
            workspace: uuid::Uuid::new_v4().to_string(),
            revisions: vec![Revision {
                id: 1,
                label: "Revision 1".into(),
            }],
            current: 1,
            visible: true,
            filter: Filter::All,
            remarks: vec![],
            native_markup: Arc::default(),
            source_remark_ids: Arc::default(),
        }
    }
}
fn valid_bounds(b: NormalizedRect) -> bool {
    [b.x, b.y, b.width, b.height].iter().all(|n| n.is_finite())
        && b.x >= 0.0
        && b.y >= 0.0
        && b.width > 0.0
        && b.height > 0.0
        && b.x + b.width <= 1.00001
        && b.y + b.height <= 1.00001
}
impl Review {
    pub(crate) fn markup_outline(
        &self,
        remark: &Remark,
        turns: u8,
        width: f32,
        height: f32,
    ) -> Option<String> {
        let markup = self.native_markup.get(&remark.id)?;
        if (markup.page, markup.kind, markup.bounds) != (remark.page, remark.kind, remark.bounds) {
            return None;
        }
        let mut outline = String::new();
        for quad in &markup.quads {
            let points: &[_] = match remark.kind {
                Kind::Underline if quad.first_edge_is_lower => &quad.corners[..2],
                Kind::Underline => &quad.corners[2..],
                _ => &quad.corners,
            };
            for (index, &(x, y)) in points.iter().enumerate() {
                let (x, y) = match turns % 4 {
                    1 => (1.0 - y, x),
                    2 => (1.0 - x, 1.0 - y),
                    3 => (y, 1.0 - x),
                    _ => (x, y),
                };
                let command = if index == 0 { 'M' } else { 'L' };
                write!(outline, "{command}{:.3} {:.3} ", x * width, y * height).unwrap();
            }
            if remark.kind == Kind::Highlight {
                outline.push('Z');
            }
        }
        Some(outline)
    }

    /// Content of `snapshot` (revisions and remarks) with the view state of `present`:
    /// visibility, the active revision and the filter stay as the user last set them,
    /// dropping references to revisions the snapshot does not contain.
    pub fn restored_from(snapshot: &Review, present: &Review) -> Review {
        let exists = |id: u32| snapshot.revisions.iter().any(|r| r.id == id);
        let mut restored = snapshot.clone();
        restored.reserve_source_remark_ids(present);
        restored.visible = present.visible;
        restored.schema_version = snapshot.schema_version.max(present.schema_version);
        // A step that adds/removes revisions also restores which one is active.
        if snapshot.revisions == present.revisions {
            restored.current = present.current;
        }
        restored.filter = match &present.filter {
            Filter::Selected(ids) => {
                let kept: Vec<u32> = ids.iter().copied().filter(|id| exists(*id)).collect();
                if kept.is_empty() {
                    Filter::All
                } else {
                    Filter::Selected(kept)
                }
            }
            other => other.clone(),
        };
        restored
    }
    /// True when revisions or remarks differ (view state is not document content).
    pub fn content_differs(&self, other: &Review) -> bool {
        self.revisions != other.revisions || self.remarks != other.remarks
    }
    pub(crate) fn reserve_source_remark_ids(&mut self, source: &Review) {
        if self.workspace == source.workspace {
            self.source_remark_ids = source.source_remark_ids.clone();
        }
    }
    pub fn validate(&self, pages: usize) -> Result<()> {
        if !matches!(self.schema_version, 1 | 2)
            || uuid::Uuid::try_parse(&self.workspace).is_err()
            || self.revisions.is_empty()
            || self.revisions.len() > 64
            || self.remarks.len() > MAX_REMARKS
        {
            bail!("Unsupported or oversized review model");
        }
        if matches!(self.filter, Filter::Current) && self.schema_version < 2 {
            bail!("Current-revision filters require review metadata version 2");
        }
        let mut revisions = HashSet::new();
        let mut labels = HashSet::new();
        for revision in &self.revisions {
            if revision.id == 0
                || revision.id > 1_000_000
                || revision.label.trim().is_empty()
                || revision.label.len() > 128
                || !revisions.insert(revision.id)
                || !labels.insert(&revision.label)
            {
                bail!("Invalid or duplicate review revision");
            }
        }
        if !revisions.contains(&self.current) {
            bail!("Active revision does not exist");
        }
        if let Filter::Selected(ids) = &self.filter {
            let mut seen = HashSet::new();
            if ids
                .iter()
                .any(|id| !revisions.contains(id) || !seen.insert(*id))
            {
                bail!("Invalid review visibility filter");
            }
        }
        let mut remarks = HashSet::new();
        for mark in &self.remarks {
            if mark.id == 0
                || mark.id > MAX_REMARK_ID
                || !remarks.insert(mark.id)
                || mark.page >= pages
                || !revisions.contains(&mark.revision)
                || !valid_bounds(mark.bounds)
                || mark.text.len() > 4096
            {
                bail!("Invalid or oversized review remark");
            }
        }
        if serde_json::to_vec(self)?.len() > MAX_MODEL {
            bail!("Review metadata exceeds 1 MiB");
        }
        Ok(())
    }
    pub fn new_revision(&mut self, label: &str) -> Result<u32> {
        let label = label.trim();
        if self.revisions.len() >= 64
            || label.is_empty()
            || label.len() > 128
            || self.revisions.iter().any(|r| r.label == label)
        {
            bail!("Choose a unique revision label of 1–128 bytes (up to 64 revisions)");
        }
        let id = self.revisions.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        if id > 1_000_000 {
            bail!("Revision identifier limit reached");
        }
        self.revisions.push(Revision {
            id,
            label: label.into(),
        });
        self.current = id;
        Ok(id)
    }
    pub fn add(
        &mut self,
        page: usize,
        bounds: NormalizedRect,
        kind: Kind,
        text: &str,
        pages: usize,
    ) -> Result<u32> {
        if kind == Kind::Note && text.trim().is_empty() {
            bail!("Enter a note");
        }
        let next = self.remarks.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        let id = (next..=MAX_REMARK_ID)
            .find(|id| !self.source_remark_ids.contains(id))
            .context("Remark identifier limit reached")?;
        let remark = Remark {
            id,
            page,
            revision: self.current,
            kind,
            bounds,
            text: text.into(),
        };
        self.remarks.push(remark);
        if let Err(error) = self.validate(pages) {
            self.remarks.pop();
            return Err(error);
        }
        Ok(id)
    }
    pub fn filter_for_positions(&self, positions: &str) -> Result<Filter> {
        let mut selected = vec![];
        for part in positions.split(',') {
            let position = part
                .trim()
                .parse::<usize>()
                .context("Enter revision positions such as 1,3")?;
            let revision = position
                .checked_sub(1)
                .and_then(|i| self.revisions.get(i))
                .context("Selected revision does not exist")?;
            if !selected.contains(&revision.id) {
                selected.push(revision.id);
            }
        }
        Ok(Filter::Selected(selected))
    }
    pub fn is_visible(&self, remark: &Remark) -> bool {
        self.visible
            && match &self.filter {
                Filter::All => true,
                Filter::Current => remark.revision == self.current,
                Filter::Selected(ids) => ids.contains(&remark.revision),
            }
    }
    fn prefix(&self) -> String {
        format!("dpdf-review:{}:", self.workspace)
    }
    pub fn annotation_name(&self, id: u32) -> String {
        format!("{}{id}", self.prefix())
    }
}
#[derive(Clone, Copy)]
pub enum ExportMode {
    Visible,
    Current,
    Clean,
}
impl ExportMode {
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "visible" => Ok(Self::Visible),
            "current" => Ok(Self::Current),
            "clean" => Ok(Self::Clean),
            _ => bail!("Choose visible, current or clean review export"),
        }
    }
}
#[derive(Clone)]
pub struct NativeGeometry {
    rect: [f32; 4],
    quad: [f32; 8],
    point_step: f32,
}
#[derive(Clone, Debug, PartialEq)]
struct NativeMarkup {
    page: usize,
    kind: Kind,
    bounds: NormalizedRect,
    quads: Vec<MarkupQuad>,
}
#[derive(Clone, Debug, PartialEq)]
struct MarkupQuad {
    corners: [(f32, f32); 4],
    first_edge_is_lower: bool,
}

const REVIEW_GRID_SIZE: i32 = 1_000_000;

fn native_geometry(page: &PdfPage<'_>, bounds: NormalizedRect) -> Result<NativeGeometry> {
    if !valid_bounds(bounds) {
        bail!("Review bounds must lie inside the page");
    }
    let config = PdfRenderConfig::new().set_fixed_size(REVIEW_GRID_SIZE, REVIEW_GRID_SIZE);
    let corners = [
        (bounds.x, bounds.y),
        (bounds.x + bounds.width, bounds.y),
        (bounds.x, bounds.y + bounds.height),
        (bounds.x + bounds.width, bounds.y + bounds.height),
    ];
    let mut quad = [0.0; 8];
    for (index, (x, y)) in corners.into_iter().enumerate() {
        let (x, y) = page.pixels_to_points(
            (x * REVIEW_GRID_SIZE as f32).round() as i32,
            (y * REVIEW_GRID_SIZE as f32).round() as i32,
            &config,
        )?;
        quad[index * 2] = x.value;
        quad[index * 2 + 1] = y.value;
    }
    let xs = [quad[0], quad[2], quad[4], quad[6]];
    let ys = [quad[1], quad[3], quad[5], quad[7]];
    Ok(NativeGeometry {
        rect: [
            xs.into_iter().fold(f32::INFINITY, f32::min),
            ys.into_iter().fold(f32::INFINITY, f32::min),
            xs.into_iter().fold(f32::NEG_INFINITY, f32::max),
            ys.into_iter().fold(f32::NEG_INFINITY, f32::max),
        ],
        quad,
        point_step: page.width().value.max(page.height().value) / REVIEW_GRID_SIZE as f32,
    })
}
fn view_bounds(page: &PdfPage<'_>, rect: [f32; 4]) -> Result<NormalizedRect> {
    let config = PdfRenderConfig::new().set_fixed_size(REVIEW_GRID_SIZE, REVIEW_GRID_SIZE);
    let corners = [
        (rect[0], rect[1]),
        (rect[0], rect[3]),
        (rect[2], rect[1]),
        (rect[2], rect[3]),
    ];
    let (mut left, mut top, mut right, mut bottom) = (1.0f32, 1.0f32, 0.0f32, 0.0f32);
    for (x, y) in corners {
        let (x, y) = view_point(page, &config, x, y)?;
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
    }
    let bounds = NormalizedRect {
        x: left.max(0.0),
        y: top.max(0.0),
        width: right.min(1.0) - left.max(0.0),
        height: bottom.min(1.0) - top.max(0.0),
    };
    if !valid_bounds(bounds) {
        bail!("Native remark moved outside the page");
    }
    Ok(bounds)
}

fn view_point(page: &PdfPage<'_>, config: &PdfRenderConfig, x: f32, y: f32) -> Result<(f32, f32)> {
    let (x, y) = page.points_to_pixels(PdfPoints::new(x), PdfPoints::new(y), config)?;
    Ok((
        x as f32 / REVIEW_GRID_SIZE as f32,
        y as f32 / REVIEW_GRID_SIZE as f32,
    ))
}

fn checked(
    command: &mut Command,
    action: &str,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> Result<()> {
    crate::background_jobs::check_cancelled(cancel)?;
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        checked_with_limits_cancel(
            command,
            action,
            crate::helper_process::Limits {
                timeout: std::time::Duration::from_secs(60),
                stdout: 64 * 1024,
                stderr: 0,
            },
            cancel,
        )
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let output = command
            .output()
            .with_context(|| format!("Start qpdf to {action}"))?;
        if !output.status.success() {
            bail!(
                "qpdf could not {action} (exit {}); previous files preserved",
                output.status
            );
        }
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
fn checked_with_limits(
    command: &mut Command,
    action: &str,
    limits: crate::helper_process::Limits,
) -> Result<()> {
    checked_with_limits_cancel(command, action, limits, None)
}
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn checked_with_limits_cancel(
    command: &mut Command,
    action: &str,
    limits: crate::helper_process::Limits,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> Result<()> {
    let output = crate::helper_process::run(command, b"", limits, cancel)
        .with_context(|| format!("Run qpdf to {action}"))?;
    if !output.status.success() {
        bail!(
            "qpdf could not {action} (exit {}); previous files preserved",
            output.status
        );
    }
    Ok(())
}

fn objects(document: &Value) -> Result<&Map<String, Value>> {
    document["qpdf"][1]
        .as_object()
        .context("Missing qpdf objects")
}
fn catalog(objects: &Map<String, Value>) -> Result<(&str, &Value)> {
    let root = objects
        .get("trailer")
        .and_then(|t| t["value"]["/Root"].as_str())
        .context("Missing PDF catalog reference")?;
    let catalog = objects
        .get(&format!("obj:{root}"))
        .map(|o| &o["value"])
        .context("Missing PDF catalog")?;
    if !catalog.is_object() {
        bail!("Invalid PDF catalog");
    }
    Ok((root, catalog))
}
fn resolve<'a>(objects: &'a Map<String, Value>, mut value: &'a Value) -> Result<&'a Value> {
    for _ in 0..8 {
        let Some(reference) = value.as_str().filter(|s| s.ends_with(" R")) else {
            return Ok(value);
        };
        value = objects
            .get(&format!("obj:{reference}"))
            .map(|o| &o["value"])
            .context("Missing indirect review object")?;
    }
    bail!("Cyclic or deeply indirect review object")
}
fn native_rectangle(objects: &Map<String, Value>, value: &Value) -> Result<[f32; 4]> {
    let numbers = resolve(objects, value)?
        .as_array()
        .filter(|numbers| numbers.len() == 4)
        .context("Invalid native remark rectangle")?;
    let mut rect = [0.0; 4];
    for (coordinate, number) in rect.iter_mut().zip(numbers) {
        *coordinate = number.as_f64().context("Invalid remark coordinate")? as f32;
        ensure!(coordinate.is_finite(), "Invalid remark coordinate");
    }
    Ok(rect)
}

fn native_markup_geometry_matches(
    objects: &Map<String, Value>,
    annotation: &Value,
    geometry: &NativeGeometry,
) -> bool {
    let Ok([x0, y0, x1, y1]) = native_rectangle(objects, &annotation["/Rect"]) else {
        return false;
    };
    let rect = [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)];
    // Loading and writing bounds rounds at each step on the review coordinate grid.
    let same_rect = rect.into_iter().zip(geometry.rect).all(|(saved, draft)| {
        (saved - draft).abs() <= 2.0 * (geometry.point_step + saved.abs() * f32::EPSILON)
    });
    same_rect && native_quad_points(objects, annotation).is_some()
}

fn native_quad_points<'a>(
    objects: &'a Map<String, Value>,
    annotation: &'a Value,
) -> Option<&'a [Value]> {
    let points = resolve(objects, &annotation["/QuadPoints"])
        .ok()?
        .as_array()?;
    (!points.is_empty() && points.len().is_multiple_of(8) && points.iter().all(Value::is_number))
        .then_some(points.as_slice())
}

fn preview_quads(
    objects: &Map<String, Value>,
    annotation: &Value,
    page: &PdfPage<'_>,
) -> Option<Vec<MarkupQuad>> {
    let config = PdfRenderConfig::new().set_fixed_size(REVIEW_GRID_SIZE, REVIEW_GRID_SIZE);
    native_quad_points(objects, annotation)?
        .as_chunks::<8>()
        .0
        .iter()
        .map(|quad| {
            let mut corners = [(0.0, 0.0); 4];
            for (point, pair) in corners.iter_mut().zip(quad.as_chunks::<2>().0) {
                let x = pair[0].as_f64()? as f32;
                let y = pair[1].as_f64()? as f32;
                if !x.is_finite() || !y.is_finite() {
                    return None;
                }
                *point = view_point(page, &config, x, y).ok()?;
            }
            let (x, y) = corners[0];
            let (dx, dy) = (corners[1].0 - x, corners[1].1 - y);
            let side = dx * (corners[2].1 - y) - dy * (corners[2].0 - x);
            if side == 0.0 {
                return None;
            }
            // PDF files use both perimeter order and Z order. The first pair
            // gives text direction. Order the opposite pair around the polygon.
            let along_text = |point: (f32, f32)| (point.0 - x) * dx + (point.1 - y) * dy;
            if along_text(corners[2]) < along_text(corners[3]) {
                corners.swap(2, 3);
            }
            Some(MarkupQuad {
                corners,
                first_edge_is_lower: side < 0.0,
            })
        })
        .collect()
}

fn text(value: &Value) -> Option<&str> {
    value.as_str()?.strip_prefix("u:")
}
fn stored(document: &Value) -> Result<Option<Review>> {
    let (_, root) = catalog(objects(document)?)?;
    let Some(value) = root.get("/dPDFReview") else {
        return Ok(None);
    };
    let source = text(value).context("Unsupported dPDF review metadata string")?;
    if source.len() > MAX_MODEL {
        bail!("Review metadata exceeds 1 MiB");
    }
    let model: Review = serde_json::from_str(source).context("Read dPDF review revisions")?;
    model.validate(100_000)?;
    Ok(Some(model))
}
fn annotations(document: &Value, page: usize) -> Result<Vec<&Value>> {
    let objects = objects(document)?;
    let reference = document["pages"][page]["object"]
        .as_str()
        .context("Missing page reference")?;
    let page = objects
        .get(&format!("obj:{reference}"))
        .map(|v| &v["value"])
        .context("Missing page dictionary")?;
    let Some(annotations) = page.get("/Annots") else {
        return Ok(vec![]);
    };
    Ok(resolve(objects, annotations)?
        .as_array()
        .context("Invalid page annotation array")?
        .iter()
        .collect())
}

pub(crate) fn validate_assembled_review(
    document: &Value,
    plan: &PagePlan,
    cancel: Option<&AtomicBool>,
) -> Result<()> {
    let Some(model) = stored(document)? else {
        return Ok(());
    };
    let objects = objects(document)?;
    let prefix = model.prefix();
    let mut names = HashSet::new();
    let mut imported_from_same_workspace = false;
    for (page, source) in plan.pages().iter().enumerate() {
        crate::background_jobs::check_cancelled(cancel)?;
        for annotation in annotations(document, page)? {
            crate::background_jobs::check_cancelled(cancel)?;
            let value = resolve(objects, annotation)?;
            if let Some(name) = text(&value["/NM"]).filter(|name| name.starts_with(&prefix)) {
                ensure!(
                    names.insert(name),
                    "Page assembly found duplicate native review identifiers; originals and existing output preserved"
                );
                imported_from_same_workspace |= source.source != 0;
            }
        }
    }
    ensure!(
        !imported_from_same_workspace,
        "Page assembly cannot combine annotations from separate copies of the same dPDF review; originals and existing output preserved"
    );
    Ok(())
}

pub(crate) fn from_metadata(document: &Value, pdf: &PdfDocument<'_>) -> Result<Option<Review>> {
    let Some(mut model) = stored(document)? else {
        return Ok(None);
    };
    let objects = objects(document)?;
    let prefix = model.prefix();
    let mut native = HashMap::new();
    for page in 0..pdf.pages().len() as usize {
        for annotation in annotations(document, page)? {
            let value = resolve(objects, annotation)?;
            if let Some(name) = text(&value["/NM"]).filter(|name| name.starts_with(&prefix))
                && native.insert(name.to_string(), (page, value)).is_some()
            {
                bail!("Duplicate native remark identifiers; existing annotations were preserved");
            }
        }
    }
    // The input remains immutable through draft edits. Deleted and unregistered
    // annotations still occupy their native identities until a new copy is written.
    model.source_remark_ids = Arc::new(
        native
            .keys()
            .filter_map(|name| {
                let suffix = name.strip_prefix(&prefix)?;
                let id: u32 = suffix.parse().ok()?;
                (id > 0 && id <= MAX_REMARK_ID && id.to_string() == suffix).then_some(id)
            })
            .collect(),
    );
    model.remarks.retain_mut(|remark| {
        let Some((page, value)) = native.get(&format!("{prefix}{}", remark.id)) else {
            return false;
        };
        remark.page = *page;
        if let Some(contents) = text(&value["/Contents"]) {
            remark.text = contents.into();
        }
        true
    });
    let mut markup = HashMap::new();
    for remark in &mut model.remarks {
        let (_, value) = native[&format!("{prefix}{}", remark.id)];
        let rect = native_rectangle(objects, &value["/Rect"])?;
        let page = pdf.pages().get(remark.page as i32)?;
        remark.bounds = view_bounds(&page, rect)?;
        if remark.kind != Kind::Note
            && value["/Subtype"] == remark.kind.native_subtype()
            && let Some(quads) = preview_quads(objects, value, &page)
        {
            markup.insert(
                remark.id,
                NativeMarkup {
                    page: remark.page,
                    kind: remark.kind,
                    bounds: remark.bounds,
                    quads,
                },
            );
        }
    }
    model.native_markup = Arc::new(markup);
    model.validate(pdf.pages().len() as usize)?;
    Ok(Some(model))
}
pub fn read(source: &SourceSnapshot, pdf: &PdfDocument<'_>) -> Result<Option<Review>> {
    from_metadata(
        &crate::assembly::inspect_snapshot(source.bytes.as_slice())?,
        pdf,
    )
}

fn annotation_flags(value: &Value, visible: bool) -> u64 {
    let original = value["/F"].as_u64().unwrap_or(0);
    if visible {
        (original & !(2 | 32)) | 4
    } else {
        (original & !4) | 2 | 32
    }
}

fn update(
    document: &Value,
    model: &Review,
    mode: ExportMode,
    geometry: &[NativeGeometry],
) -> Result<Value> {
    let objects = objects(document)?;
    let (root, catalog) = catalog(objects)?;
    let pages = document["pages"].as_array().context("Missing PDF pages")?;
    model.validate(pages.len())?;
    let prior = stored(document)?;
    if let Some(prior) = &prior
        && prior.workspace != model.workspace
    {
        bail!("Review workspace differs from the saved document; load its revisions first");
    }
    if !matches!(mode, ExportMode::Clean) && geometry.len() != model.remarks.len() {
        bail!("Missing review geometry");
    }
    let clean = matches!(mode, ExportMode::Clean);
    let mut saved = model.clone();
    if matches!(mode, ExportMode::Visible) {
        saved.visible = true;
        saved.filter = Filter::All;
    }
    let wanted: HashMap<_, _> = if clean {
        HashMap::new()
    } else {
        saved
            .remarks
            .iter()
            .map(|r| (saved.annotation_name(r.id), r))
            .collect()
    };
    let prefix = model.prefix();
    let registered = prior.as_ref().map(|prior| {
        prior
            .remarks
            .iter()
            .map(|remark| prior.annotation_name(remark.id))
            .collect::<HashSet<_>>()
    });
    let mut native_names = HashSet::new();
    let mut owners: HashMap<String, String> = HashMap::new();
    let mut main = HashMap::new();
    let mut all = vec![];
    for page in 0..pages.len() {
        for (index, annotation) in annotations(document, page)?.into_iter().enumerate() {
            let value = resolve(objects, annotation)?;
            if let Some(name) = text(&value["/NM"]).filter(|name| name.starts_with(&prefix)) {
                ensure!(
                    native_names.insert(name),
                    "Duplicate native remark identifiers; input preserved"
                );
                if registered
                    .as_ref()
                    .is_some_and(|names| !names.contains(name))
                {
                    // An older assembly could leave this native annotation
                    // without a matching entry in the saved review model.
                    ensure!(
                        !wanted.contains_key(name),
                        "New remark identifier collides with an unregistered native annotation; input preserved"
                    );
                } else {
                    let reference = annotation.as_str().map(str::to_string);
                    if let Some(reference) = &reference {
                        owners.insert(reference.clone(), name.into());
                    }
                    if let Some(popup) = value["/Popup"].as_str() {
                        owners.insert(popup.into(), name.into());
                    }
                    main.insert(name.to_string(), (page, reference, value));
                }
            }
            all.push((page, index, annotation, value));
        }
    }
    loop {
        let before = owners.len();
        for &(_, _, annotation, value) in &all {
            let owner = ["/Parent", "/IRT"]
                .iter()
                .find_map(|key| value[*key].as_str().and_then(|r| owners.get(r)))
                .cloned();
            if let Some(owner) = owner {
                if let Some(reference) = annotation.as_str() {
                    owners.insert(reference.into(), owner.clone());
                }
                if let Some(popup) = value["/Popup"].as_str() {
                    owners.insert(popup.into(), owner);
                }
            }
        }
        if owners.len() == before {
            break;
        }
        if owners.len() > 10_000 {
            bail!("Review reply graph exceeds its limit");
        }
    }
    let mut changes = Map::new();
    // Keep retained native object references stable so popup/reply links survive edits.
    // Deleted dictionaries become null, including objects reachable outside /Annots.
    for (reference, owner) in &owners {
        if let Some(remark) = wanted.get(owner) {
            if let Some(original) = objects
                .get(&format!("obj:{reference}"))
                .map(|o| &o["value"])
            {
                let mut value = original.clone();
                value
                    .as_object_mut()
                    .context("Invalid native review dictionary")?;
                value["/F"] = json!(annotation_flags(&value, saved.is_visible(remark)));
                value["/P"] = pages[remark.page]["object"].clone();
                changes.insert(format!("obj:{reference}"), json!({"value":value}));
            }
        } else {
            changes.insert(format!("obj:{reference}"), json!({"value":null}));
        }
    }
    let mut arrays = vec![vec![]; pages.len()];
    let mut retained_slots = HashMap::new();
    for &(page, _, annotation, value) in &all {
        if let Some(name) = text(&value["/NM"]).filter(|name| main.contains_key(*name)) {
            if wanted.get(name).is_some_and(|remark| remark.page == page) {
                // Fill this slot when writing the managed annotation so overlapping marks keep their order.
                retained_slots.insert(name, arrays[page].len());
                arrays[page].push(Value::Null);
            }
            continue;
        }
        let owner = annotation.as_str().and_then(|r| owners.get(r)).or_else(|| {
            ["/Parent", "/IRT"]
                .iter()
                .find_map(|key| value[*key].as_str().and_then(|r| owners.get(r)))
        });
        if let Some(owner) = owner {
            if let Some(remark) = wanted.get(owner) {
                let kept = if annotation.is_string() {
                    annotation.clone()
                } else {
                    let mut value = value.clone();
                    value["/F"] = json!(annotation_flags(&value, saved.is_visible(remark)));
                    value["/P"] = pages[remark.page]["object"].clone();
                    value
                };
                arrays[remark.page].push(kept);
            }
        } else {
            arrays[page].push(annotation.clone());
        }
    }
    let mut next = document["qpdf"][0]["maxobjectid"]
        .as_u64()
        .context("Missing PDF object count")?
        + 1;
    if next > 10_000_000 {
        bail!("PDF object identifier range is too large for review editing");
    }
    if !matches!(mode, ExportMode::Clean) {
        for (remark, g) in saved.remarks.iter().zip(geometry) {
            let name = saved.annotation_name(remark.id);
            let existing = main.get(&name);
            let reference = if let Some((_, Some(reference), _)) = existing {
                reference.clone()
            } else {
                let reference = format!("{next} 0 R");
                next += 1;
                reference
            };
            let subtype = remark.kind.native_subtype();
            let revision = saved
                .revisions
                .iter()
                .find(|r| r.id == remark.revision)
                .unwrap();
            let existing_markup = existing
                .filter(|(_, _, value)| remark.kind != Kind::Note && value["/Subtype"] == subtype);
            let retained_rect = existing_markup
                .filter(|(page, _, value)| {
                    *page == remark.page && native_markup_geometry_matches(objects, value, g)
                })
                .map(|(_, _, value)| value["/Rect"].clone());
            let preserve_markup = retained_rect.is_some();
            let rect = retained_rect.unwrap_or_else(|| json!(g.rect));
            let managed = json!({"/Type":"/Annot","/Subtype":subtype,"/P":pages[remark.page]["object"],"/Rect":rect,
                "/Contents":format!("u:{}",remark.text),"/NM":format!("u:{name}"),"/Subj":format!("u:{}",revision.label)});
            let mut annotation = existing
                .map(|(_, _, value)| (**value).clone())
                .unwrap_or_else(|| json!({"/T":"u:dPDF"}));
            let dictionary = annotation
                .as_object_mut()
                .context("Invalid native review dictionary")?;
            if !preserve_markup {
                // Appearance streams are tied to the native geometry and annotation type.
                dictionary.remove("/AP");
                dictionary.remove("/AS");
                dictionary.remove("/QuadPoints");
            }
            dictionary.extend(managed.as_object().unwrap().clone());
            if existing_markup.is_none() {
                let color = if remark.kind == Kind::Underline {
                    [0.15, 0.35, 0.85]
                } else {
                    [1.0, 0.8, 0.0]
                };
                let opacity = if remark.kind == Kind::Highlight {
                    0.35
                } else {
                    1.0
                };
                annotation["/C"] = json!(color);
                annotation["/CA"] = json!(opacity);
            }
            annotation["/F"] = json!(annotation_flags(&annotation, saved.is_visible(remark)));
            if remark.kind == Kind::Note {
                annotation["/Name"] = json!("/Comment");
            } else if !preserve_markup {
                annotation["/QuadPoints"] = json!(g.quad);
            }
            changes.insert(format!("obj:{reference}"), json!({"value":annotation}));
            let annotations = &mut arrays[remark.page];
            let reference = json!(reference);
            if let Some(slot) = retained_slots.remove(name.as_str()) {
                annotations[slot] = reference;
            } else {
                annotations.push(reference);
            }
        }
    }
    ensure!(
        retained_slots.is_empty(),
        "Missing retained review annotations"
    );
    let mut catalog = catalog.clone();
    if matches!(mode, ExportMode::Clean) {
        catalog.as_object_mut().unwrap().remove("/dPDFReview");
    } else {
        catalog["/dPDFReview"] = json!(format!("u:{}", serde_json::to_string(&saved)?));
    }
    changes.insert(format!("obj:{root}"), json!({"value":catalog}));
    for (page, annotations) in arrays.into_iter().enumerate() {
        let reference = pages[page]["object"]
            .as_str()
            .context("Missing page reference")?;
        let mut dictionary = objects[&format!("obj:{reference}")]["value"].clone();
        if annotations.is_empty() {
            dictionary
                .as_object_mut()
                .context("Invalid page dictionary")?
                .remove("/Annots");
        } else {
            dictionary["/Annots"] = json!(annotations);
        }
        changes.insert(format!("obj:{reference}"), json!({"value":dictionary}));
    }
    Ok(json!({"qpdf":[{"jsonversion":2},changes]}))
}

pub struct Prepared {
    source: SourceSnapshot,
    model: Review,
    mode: ExportMode,
    geometry: Vec<NativeGeometry>,
    pages: usize,
}
pub fn prepare(
    source: SourceSnapshot,
    pdf: &PdfDocument<'_>,
    model: &Review,
    mode: ExportMode,
) -> Result<Prepared> {
    let pages = pdf.pages().len() as usize;
    model.validate(pages)?;
    let geometry = if matches!(mode, ExportMode::Clean) {
        vec![]
    } else {
        model
            .remarks
            .iter()
            .map(|r| native_geometry(&pdf.pages().get(r.page as i32)?, r.bounds))
            .collect::<Result<_>>()?
    };
    Ok(Prepared {
        source,
        model: model.clone(),
        mode,
        geometry,
        pages,
    })
}
impl Prepared {
    pub fn set_source_bytes(&mut self, bytes: Arc<Vec<u8>>) {
        self.source.bytes = bytes;
    }
    pub fn save(self, destination: &Path) -> Result<ExportResult> {
        self.save_cancellable(destination, None)
    }
    pub(crate) fn save_cancellable(
        self,
        destination: &Path,
        cancel: Option<&std::sync::atomic::AtomicBool>,
    ) -> Result<ExportResult> {
        crate::background_jobs::check_cancelled(cancel)?;
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()?;
        let destination = parent.join(
            destination
                .file_name()
                .context("Choose review output filename")?,
        );
        crate::storage::ensure_separate_output(&destination, &[&self.source.path])?;
        let scratch = tempfile::tempdir()?;
        let input = scratch.path().join("source.pdf");
        let patch = scratch.path().join("review.json");
        std::fs::write(&input, self.source.bytes.as_slice())?;
        let document = crate::assembly::inspect_metadata_cancellable(&input, cancel)?;
        if document["pages"].as_array().map(Vec::len) != Some(self.pages) {
            bail!("Review page count differs from its opened snapshot");
        }
        std::fs::write(
            &patch,
            serde_json::to_vec(&update(&document, &self.model, self.mode, &self.geometry)?)?,
        )?;
        let output = tempfile::Builder::new()
            .prefix(".dpdf-review-")
            .suffix(".pdf")
            .tempfile_in(&parent)?
            .into_temp_path();
        checked(
            Command::new(qpdf_executable())
                .arg(path_string(&input)?.as_ref())
                .arg(format!("--update-from-json={}", path_string(&patch)?))
                .arg("--stream-data=preserve")
                .arg("--object-streams=preserve")
                .arg(path_string(&output)?.as_ref()),
            "write review annotations",
            cancel,
        )?;
        checked(
            Command::new(qpdf_executable())
                .arg("--check")
                .arg(path_string(&output)?.as_ref()),
            "validate review output",
            cancel,
        )?;
        let verify = crate::assembly::inspect_metadata_cancellable(&output, cancel)?;
        if verify["pages"].as_array().map(Vec::len) != Some(self.pages) {
            bail!("Review output lost pages");
        }
        let saved = stored(&verify)?;
        if matches!(self.mode, ExportMode::Clean) && saved.is_some()
            || !matches!(self.mode, ExportMode::Clean) && saved.is_none()
        {
            bail!("Review metadata did not survive output");
        }
        std::fs::OpenOptions::new()
            .write(true)
            .open(&output)?
            .sync_all()?;
        crate::storage::ensure_separate_output(&destination, &[&self.source.path])?;
        crate::background_jobs::check_cancelled(cancel)?;
        output
            .persist(&destination)
            .map_err(|e| e.error)
            .context("Publish review copy")?;
        Ok(ExportResult {
            path: destination,
            pages: self.pages,
        })
    }
}
pub fn run_cli(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<()> {
    let action = args
        .next()
        .context("--review inspect INPUT | export INPUT OUTPUT MODEL visible|current|clean")?;
    let input = PathBuf::from(args.next().context("Missing input PDF")?).canonicalize()?;
    let source = SourceSnapshot {
        path: input.clone(),
        bytes: Arc::new(std::fs::read(&input)?),
    };
    let pdfium = crate::pdf::bind_pdfium()?;
    let pdf = pdfium.load_pdf_from_byte_slice(source.bytes.as_slice(), None)?;
    if action == "inspect" {
        if args.next().is_some() {
            bail!("--review inspect INPUT");
        }
        println!("{}", serde_json::to_string(&read(&source, &pdf)?)?);
        return Ok(());
    }
    if action != "export" {
        bail!("Choose inspect or export");
    }
    let output = PathBuf::from(args.next().context("Missing review output")?);
    let recipe = PathBuf::from(args.next().context("Missing review model JSON")?);
    let mode = ExportMode::parse(
        &args
            .next()
            .context("Missing export mode")?
            .to_string_lossy(),
    )?;
    if args.next().is_some() {
        bail!("--review export INPUT OUTPUT MODEL visible|current|clean");
    }
    crate::storage::ensure_separate_output(&output, &[&input, &recipe])?;
    let mut bytes = Vec::new();
    std::fs::File::open(&recipe)?
        .take(MAX_MODEL as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_MODEL {
        bail!("Review model exceeds 1 MiB");
    }
    let model: Review = serde_json::from_slice(&bytes)?;
    let prepared = prepare(source.clone(), &pdf, &model, mode)?;
    crate::storage::ensure_separate_output(&output, &[&input, &recipe])?;
    let result = prepared.save(&output)?;
    println!(
        "saved_pages={} output={}",
        result.pages,
        result.path.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn cancelled_review_save_preserves_source_and_existing_destination() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("source.pdf");
        let destination = folder.path().join("existing.pdf");
        std::fs::write(&source, b"generated immutable source").unwrap();
        std::fs::write(&destination, b"existing destination").unwrap();
        let prepared = super::Prepared {
            source: crate::assembly::SourceSnapshot {
                path: source.clone(),
                bytes: std::sync::Arc::new(std::fs::read(&source).unwrap()),
            },
            model: super::Review::default(),
            mode: super::ExportMode::Clean,
            geometry: vec![],
            pages: 1,
        };
        let cancelled = std::sync::atomic::AtomicBool::new(true);
        let error = prepared
            .save_cancellable(&destination, Some(&cancelled))
            .err()
            .unwrap();
        assert!(error.to_string().contains("cancelled"));
        assert_eq!(
            std::fs::read(source).unwrap(),
            b"generated immutable source"
        );
        assert_eq!(std::fs::read(destination).unwrap(), b"existing destination");
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn review_helper_errors_and_stalls_are_bounded_and_retryable() {
        use std::{
            process::Command,
            time::{Duration, Instant},
        };
        let policy = || crate::helper_process::Limits {
            timeout: Duration::from_millis(150),
            stdout: 4096,
            stderr: 0,
        };
        let start = Instant::now();
        let error = super::checked_with_limits(
            Command::new("sh").args(["-c", "sleep 30"]),
            "test review",
            policy(),
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains("deadline"));
        assert!(start.elapsed() < Duration::from_secs(3));
        for command in [
            "printf 'private helper detail' >&2; exit 3",
            "cat /dev/zero",
        ] {
            let mut limits = policy();
            limits.timeout = Duration::from_secs(3);
            let error = super::checked_with_limits(
                Command::new("sh").args(["-c", command]),
                "test review",
                limits,
            )
            .unwrap_err();
            assert!(!format!("{error:#}").contains("private helper detail"));
        }
        let mut limits = policy();
        limits.timeout = Duration::from_secs(3);
        super::checked_with_limits(
            Command::new("sh").args(["-c", "exit 0"]),
            "test review",
            limits,
        )
        .unwrap();
    }
    use super::*;
    #[test]
    fn undo_restores_content_but_keeps_view_state() {
        let page = NormalizedRect {
            x: 0.1,
            y: 0.1,
            width: 0.2,
            height: 0.05,
        };
        let mut before = Review::default();
        before.add(0, page, Kind::Highlight, "first", 3).unwrap();
        let mut present = before.clone();
        let second = present.new_revision("Second pass").unwrap();
        present.add(1, page, Kind::Note, "second", 3).unwrap();
        present.visible = false;
        present.filter = Filter::Selected(vec![1, second]);
        let restored = Review::restored_from(&before, &present);
        assert_eq!(restored.remarks, before.remarks);
        assert_eq!(restored.revisions, before.revisions);
        assert!(!restored.visible);
        assert_eq!(restored.current, 1);
        assert_eq!(restored.filter, Filter::Selected(vec![1]));
        assert!(present.content_differs(&before));
        assert!(!restored.content_differs(&before));
        present.filter = Filter::Selected(vec![second]);
        assert_eq!(Review::restored_from(&before, &present).filter, Filter::All);
        // Redoing the new revision makes it active again; an unrelated step keeps the choice.
        assert_eq!(Review::restored_from(&present, &before).current, second);
        let mut chosen = present.clone();
        chosen.current = 1;
        let mut edited = present.clone();
        edited.remarks.pop();
        assert_eq!(Review::restored_from(&edited, &chosen).current, 1);
    }
    fn bounds() -> NormalizedRect {
        NormalizedRect {
            x: 0.1,
            y: 0.2,
            width: 0.3,
            height: 0.05,
        }
    }
    #[test]
    fn recovered_draft_reserves_deleted_and_unregistered_source_remarks() {
        let mut source = Review::default();
        assert_eq!(
            source.add(0, bounds(), Kind::Note, "Original", 1).unwrap(),
            1
        );
        source.source_remark_ids = Arc::new(HashSet::from([1, 3]));
        let mut draft = source.clone();
        draft.remarks.clear();
        let json = serde_json::to_value(draft).unwrap();
        assert!(json.get("source_remark_ids").is_none());
        let mut recovered: Review = serde_json::from_value(json).unwrap();
        recovered.reserve_source_remark_ids(&source);
        assert_eq!(recovered.add(0, bounds(), Kind::Note, "New", 1).unwrap(), 2);
        assert_eq!(
            recovered.add(0, bounds(), Kind::Note, "Later", 1).unwrap(),
            4
        );
    }
    #[test]
    fn current_filter_tracks_active_revision_while_selected_sets_remain_fixed() {
        let mut review = Review::default();
        review.add(0, bounds(), Kind::Note, "First", 1).unwrap();
        let second = review.new_revision("Second").unwrap();
        review.add(0, bounds(), Kind::Note, "Second", 1).unwrap();
        review.schema_version = 2;
        review.filter = Filter::Current;
        assert!(!review.is_visible(&review.remarks[0]));
        assert!(review.is_visible(&review.remarks[1]));
        review.current = 1;
        assert!(review.is_visible(&review.remarks[0]));
        assert!(!review.is_visible(&review.remarks[1]));
        review.filter = Filter::Selected(vec![second]);
        review.current = second;
        review.current = 1;
        assert!(!review.is_visible(&review.remarks[0]));
        assert!(review.is_visible(&review.remarks[1]));
        review.filter = Filter::Current;
        review.schema_version = 1;
        assert!(review.validate(1).is_err());
        review.schema_version = 2;
        review.validate(1).unwrap();
    }
    #[test]
    fn selected_revision_positions_map_stable_ids_and_reject_invalid_entries() {
        let mut review = Review::default();
        review.new_revision("Second").unwrap();
        review.new_revision("Third").unwrap();
        review.revisions[2].id = 42;
        review.current = 42;
        assert_eq!(
            review.filter_for_positions(" 3,1,3 ").unwrap(),
            Filter::Selected(vec![42, 1])
        );
        for invalid in ["", "0", "4", "1,no", "1,"] {
            assert!(review.filter_for_positions(invalid).is_err());
        }
        assert_eq!(review.filter, Filter::All);
        assert!(review.visible);
    }
    #[test]
    fn revisions_and_filters_remain_independent_and_invalid_add_is_atomic() {
        let mut review = Review::default();
        review
            .add(0, bounds(), Kind::Note, "Review note", 3)
            .unwrap();
        let second = review.new_revision("Revision 2").unwrap();
        review.add(1, bounds(), Kind::Underline, "", 3).unwrap();
        review.filter = Filter::Selected(vec![second]);
        assert!(!review.is_visible(&review.remarks[0]));
        assert!(review.is_visible(&review.remarks[1]));
        review.visible = false;
        assert!(!review.is_visible(&review.remarks[1]));
        let before = review.clone();
        assert!(
            review
                .add(4, bounds(), Kind::Note, "Outside document", 3)
                .is_err()
        );
        assert_eq!(review, before);
        assert!(review.new_revision(" Revision 2 ").is_err());
        assert_eq!(review, before);
        review.new_revision("Empty revision").unwrap();
        let decoded: Review =
            serde_json::from_slice(&serde_json::to_vec(&review).unwrap()).unwrap();
        assert_eq!(review, decoded);
    }
    #[test]
    fn namespace_ids_metadata_and_geometry_are_bounded() {
        let mut review = Review::default();
        review.revisions.push(review.revisions[0].clone());
        assert!(review.validate(1).is_err());
        review.revisions.pop();
        assert!(
            review
                .add(
                    0,
                    NormalizedRect {
                        x: f32::NAN,
                        ..bounds()
                    },
                    Kind::Highlight,
                    "",
                    1
                )
                .is_err()
        );
        assert!(
            review
                .add(0, bounds(), Kind::Note, &"x".repeat(4097), 1)
                .is_err()
        );
        assert!(review.remarks.is_empty());
        review.workspace = "invalid namespace".into();
        assert!(review.validate(1).is_err());
    }
}
