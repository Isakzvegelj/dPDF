//! Generated-only PDFium region-replacement experiment. No arbitrary PDF input.
//! This does not enable production Secure Signature Block export.
use anyhow::{Context, Result, bail, ensure};
use pdfium_render::prelude::*;
use std::{
    collections::HashSet,
    io::Write,
    marker::PhantomData,
    os::raw::{c_int, c_ulong, c_void},
    path::PathBuf,
    ptr,
    rc::Rc,
};

const DEVICE_GRID: i32 = 1_000_000;
const BLOCK_DPI: u32 = 400;

const MAX_SAVED_BYTES: usize = 32 * 1024 * 1024;
const MAX_IMAGE_COMPARISON_BYTES: usize = 32 * 1024 * 1024;

struct Engine {
    api: Box<dyn PdfiumLibraryBindings>,
    _thread: PhantomData<Rc<()>>,
}
impl Engine {
    fn new() -> Result<Self> {
        let api = crate::pdf::bind_pdfium_library()?;
        // This explicit CLI path owns the sole engine in its process. It never
        // starts the reader worker or constructs a high-level Pdfium instance.
        unsafe {
            api.FPDF_InitLibrary();
        }
        Ok(Self {
            api,
            _thread: PhantomData,
        })
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        unsafe {
            self.api.FPDF_DestroyLibrary();
        }
    }
}

struct Document<'api, 'data> {
    api: &'api dyn PdfiumLibraryBindings,
    handle: FPDF_DOCUMENT,
    page: FPDF_PAGE,
    _data: PhantomData<&'data [u8]>,
}
impl<'api, 'data> Document<'api, 'data> {
    fn open(api: &'api dyn PdfiumLibraryBindings, bytes: &'data [u8]) -> Result<Self> {
        // The borrowed immutable input remains alive until this document closes.
        unsafe {
            let handle = api.FPDF_LoadMemDocument64(bytes, None);
            ensure!(!handle.is_null(), "Cannot load generated PDF");
            let page = api.FPDF_LoadPage(handle, 0);
            if page.is_null() {
                api.FPDF_CloseDocument(handle);
                bail!("Cannot load generated page");
            }
            Ok(Self {
                api,
                handle,
                page,
                _data: PhantomData,
            })
        }
    }

    fn geometry(&self) -> Result<Geometry> {
        let api = self.api;
        // Handles belong to this live document; all output pointers are local,
        // correctly sized values and remain valid for the duration of each call.
        unsafe {
            let points = [
                f64::from(api.FPDF_GetPageWidthF(self.page)),
                f64::from(api.FPDF_GetPageHeightF(self.page)),
            ];
            ensure!(
                points
                    .iter()
                    .all(|p| p.is_finite() && *p > 0.0 && *p <= 2000.0),
                "Unsupported page dimensions"
            );
            let mut devices = Vec::new();
            for (x, y) in [(90.0, 60.0), (280.0, 60.0), (90.0, 140.0), (280.0, 140.0)] {
                let (mut dx, mut dy) = (0, 0);
                ensure!(
                    api.FPDF_PageToDevice(
                        self.page,
                        0,
                        0,
                        DEVICE_GRID,
                        DEVICE_GRID,
                        0,
                        x,
                        y,
                        &mut dx,
                        &mut dy
                    ) != 0,
                    "Page mapping failed"
                );
                devices.push((dx, dy));
            }
            let x0 = devices.iter().map(|p| p.0).min().unwrap();
            let x1 = devices.iter().map(|p| p.0).max().unwrap();
            let y0 = devices.iter().map(|p| p.1).min().unwrap();
            let y1 = devices.iter().map(|p| p.1).max().unwrap();
            ensure!(
                0 <= x0 && x0 < x1 && x1 <= DEVICE_GRID && 0 <= y0 && y0 < y1 && y1 <= DEVICE_GRID,
                "Region does not fit displayed page"
            );
            let mut corners = Vec::new();
            for (x, y) in [(x0, y1), (x1, y1), (x0, y0), (x1, y0)] {
                let (mut px, mut py) = (0.0, 0.0);
                ensure!(
                    api.FPDF_DeviceToPage(
                        self.page,
                        0,
                        0,
                        DEVICE_GRID,
                        DEVICE_GRID,
                        0,
                        x,
                        y,
                        &mut px,
                        &mut py
                    ) != 0,
                    "Inverse page mapping failed"
                );
                ensure!(
                    px.is_finite() && py.is_finite(),
                    "Nonfinite inverse geometry"
                );
                corners.push((px, py));
            }
            let (bl, br, tl) = (corners[0], corners[1], corners[2]);
            Ok(Geometry {
                normalized: [
                    x0 as f64 / f64::from(DEVICE_GRID),
                    y0 as f64 / f64::from(DEVICE_GRID),
                    (x1 - x0) as f64 / f64::from(DEVICE_GRID),
                    (y1 - y0) as f64 / f64::from(DEVICE_GRID),
                ],
                bounds: [
                    corners.iter().map(|p| p.0).fold(f64::INFINITY, f64::min),
                    corners.iter().map(|p| p.1).fold(f64::INFINITY, f64::min),
                    corners
                        .iter()
                        .map(|p| p.0)
                        .fold(f64::NEG_INFINITY, f64::max),
                    corners
                        .iter()
                        .map(|p| p.1)
                        .fold(f64::NEG_INFINITY, f64::max),
                ],
                image_matrix: [
                    br.0 - bl.0,
                    br.1 - bl.1,
                    tl.0 - bl.0,
                    tl.1 - bl.1,
                    bl.0,
                    bl.1,
                ],
                points,
                block_points: [
                    (x1 - x0) as f64 / f64::from(DEVICE_GRID) * points[0],
                    (y1 - y0) as f64 / f64::from(DEVICE_GRID) * points[1],
                ],
            })
        }
    }

    fn select(&self, geometry: &Geometry) -> Result<Vec<FPDF_PAGEOBJECT>> {
        unsafe {
            let api = self.api;
            ensure!(
                api.FPDFPage_GetAnnotCount(self.page) == 0,
                "REFUSED: annotations require independent review handling"
            );
            let count = api.FPDFPage_CountObjects(self.page);
            ensure!((1..=4000).contains(&count), "REFUSED: invalid object count");
            let [left, bottom, right, top] = geometry.bounds;
            let mut selected = Vec::new();
            let mut selected_images = Vec::new();
            let mut retained_images = Vec::new();
            for index in 0..count {
                let object = api.FPDFPage_GetObject(self.page, index);
                ensure!(!object.is_null(), "REFUSED: missing page object");
                let kind = api.FPDFPageObj_GetType(object);
                ensure!(
                    matches!(kind, 1..=3),
                    "REFUSED: form/shading or unsupported object"
                );
                ensure!(
                    api.FPDFPageObj_CountMarks(object) == 0,
                    "REFUSED: marked content / alternate extraction text"
                );
                if kind == 1 {
                    ensure!(
                        (0..=3).contains(&api.FPDFTextObj_GetTextRenderMode(object)),
                        "REFUSED: text clipping or unknown render mode"
                    );
                }
                let clip = api.FPDFPageObj_GetClipPath(object);
                ensure!(
                    clip.is_null() || api.FPDFClipPath_CountPaths(clip) < 0,
                    "REFUSED: clipping requires unsupported graphics-state handling"
                );
                let (mut x0, mut y0, mut x1, mut y1) = (0.0, 0.0, 0.0, 0.0);
                ensure!(
                    api.FPDFPageObj_GetBounds(object, &mut x0, &mut y0, &mut x1, &mut y1) != 0,
                    "REFUSED: missing object bounds"
                );
                ensure!(
                    [x0, y0, x1, y1].iter().all(|v| v.is_finite()),
                    "REFUSED: nonfinite bounds"
                );
                let (x0, y0, x1, y1) = (f64::from(x0), f64::from(y0), f64::from(x1), f64::from(y1));
                let intersects = x1 > left && x0 < right && y1 > bottom && y0 < top;
                ensure!(
                    !intersects || (x0 >= left && y0 >= bottom && x1 <= right && y1 <= top),
                    "REFUSED: object crosses region boundary"
                );
                if intersects {
                    selected.push(object);
                }
                if kind == 3 {
                    if intersects {
                        selected_images.push(object);
                    } else {
                        retained_images.push(object);
                    }
                }
            }
            ensure!(!selected.is_empty(), "REFUSED: empty block");
            self.reject_reused_images(&selected_images, &retained_images)?;
            Ok(selected)
        }
    }

    fn reject_reused_images(
        &self,
        selected: &[FPDF_PAGEOBJECT],
        retained: &[FPDF_PAGEOBJECT],
    ) -> Result<()> {
        if selected.is_empty() || retained.is_empty() {
            return Ok(());
        }
        let mut budget = MAX_IMAGE_COMPARISON_BYTES;
        // Inputs are live image objects on this page. Bound the total bytes and
        // compare the exact encoded payloads before removing any objects.
        let mut image_data = |object| unsafe {
            let size = self
                .api
                .FPDFImageObj_GetImageDataRaw(object, ptr::null_mut(), 0);
            let length = usize::try_from(size).context("REFUSED: invalid image data length")?;
            ensure!(
                (1..=budget).contains(&length),
                "REFUSED: image ownership comparison exceeds its byte budget"
            );
            budget -= length;
            let mut data = vec![0u8; length];
            ensure!(
                self.api
                    .FPDFImageObj_GetImageDataRaw(object, data.as_mut_ptr().cast(), size)
                    == size,
                "REFUSED: image data did not match its reported size"
            );
            Ok(data)
        };
        let originals = selected
            .iter()
            .copied()
            .map(&mut image_data)
            .collect::<Result<HashSet<_>>>()?;
        for image in retained.iter().copied() {
            ensure!(
                !originals.contains(&image_data(image)?),
                "REFUSED: a selected image remains drawn outside the region"
            );
        }
        Ok(())
    }

    fn bake(&self) -> Result<(Vec<u8>, Geometry, [i32; 2], usize)> {
        let geometry = self.geometry()?;
        let selected = self.select(&geometry)?;
        let width = (geometry.block_points[0] * f64::from(BLOCK_DPI) / 72.0).ceil() as i32;
        let height = (geometry.block_points[1] * f64::from(BLOCK_DPI) / 72.0).ceil() as i32;
        ensure!(
            (1..=4096).contains(&width)
                && (1..=4096).contains(&height)
                && i64::from(width) * i64::from(height) <= 8 * 1024 * 1024,
            "REFUSED: raster budget exceeded"
        );
        // Only generated inputs reach this method. RAII retains every handle and
        // the bitmap until the nonincremental save is complete. No file is mutated.
        unsafe {
            let api = self.api;
            let bitmap = Bitmap {
                api,
                handle: api.FPDFBitmap_CreateEx(width, height, 2, ptr::null_mut(), 0),
            };
            ensure!(!bitmap.handle.is_null(), "Cannot allocate opaque BGR block");
            ensure!(
                api.FPDFBitmap_FillRect(bitmap.handle, 0, 0, width, height, 0xffffffff) != 0,
                "Cannot fill block background"
            );
            let sx = f64::from(width) / geometry.block_points[0];
            let sy = f64::from(height) / geometry.block_points[1];
            let matrix = FS_MATRIX {
                a: sx as f32,
                b: 0.0,
                c: 0.0,
                d: sy as f32,
                e: (-geometry.normalized[0] * geometry.points[0] * sx) as f32,
                f: (-geometry.normalized[1] * geometry.points[1] * sy) as f32,
            };
            let clip = FS_RECTF {
                left: 0.0,
                top: 0.0,
                right: width as f32,
                bottom: height as f32,
            };
            api.FPDF_RenderPageBitmapWithMatrix(bitmap.handle, self.page, &matrix, &clip, 0);
            for object in &selected {
                ensure!(
                    api.FPDFPage_RemoveObject(self.page, *object) != 0,
                    "Object removal failed"
                );
                api.FPDFPageObj_Destroy(*object);
            }
            let mut image = PendingObject {
                api,
                handle: api.FPDFPageObj_NewImageObj(self.handle),
            };
            ensure!(!image.handle.is_null(), "Cannot create combined image");
            ensure!(
                api.FPDFImageObj_SetBitmap(ptr::null_mut(), 0, image.handle, bitmap.handle) != 0,
                "Cannot assign combined raster"
            );
            let [a, b, c, d, e, f] = geometry.image_matrix;
            api.FPDFPageObj_Transform(image.handle, a, b, c, d, e, f);
            api.FPDFPage_InsertObject(self.page, image.handle);
            let count = api.FPDFPage_CountObjects(self.page);
            let inserted =
                (0..count).any(|index| api.FPDFPage_GetObject(self.page, index) == image.handle);
            ensure!(inserted, "Combined image insertion failed");
            image.handle = ptr::null_mut(); // The page now owns it.
            ensure!(
                api.FPDFPage_GenerateContent(self.page) != 0,
                "Cannot regenerate affected page"
            );
            Ok((self.save()?, geometry, [width, height], selected.len()))
        }
    }

    fn remove_combined(&self, geometry: &Geometry) -> Result<Vec<u8>> {
        let selected = self.select(geometry)?;
        ensure!(selected.len() == 1, "Expected one combined object");
        unsafe {
            ensure!(
                self.api.FPDFPageObj_GetType(selected[0]) == 3,
                "Combined object is not an image"
            );
            ensure!(
                self.api.FPDFPage_RemoveObject(self.page, selected[0]) != 0,
                "Cannot remove combined image"
            );
            self.api.FPDFPageObj_Destroy(selected[0]);
            ensure!(
                self.api.FPDFPage_GenerateContent(self.page) != 0,
                "Cannot regenerate removal probe"
            );
        }
        self.save()
    }

    fn save(&self) -> Result<Vec<u8>> {
        let mut writer = Writer {
            interface: FPDF_FILEWRITE {
                version: 1,
                WriteBlock: Some(write_block),
            },
            bytes: Vec::new(),
        };
        // Writer is repr(C), with the callback interface first. It stays pinned
        // on this stack for this synchronous call; callbacks cannot escape it.
        // Derive the pointer from the whole Writer, so the callback retains
        // provenance for its sibling byte-buffer field as well as the interface.
        let result = unsafe {
            self.api
                .FPDF_SaveAsCopy(self.handle, ptr::from_mut(&mut writer).cast(), 2)
        };
        ensure!(
            result != 0 && !writer.bytes.is_empty(),
            "Bounded nonincremental PDF save failed"
        );
        Ok(writer.bytes)
    }
}
impl Drop for Document<'_, '_> {
    fn drop(&mut self) {
        unsafe {
            self.api.FPDF_ClosePage(self.page);
            self.api.FPDF_CloseDocument(self.handle);
        }
    }
}
struct Bitmap<'a> {
    api: &'a dyn PdfiumLibraryBindings,
    handle: FPDF_BITMAP,
}
impl Drop for Bitmap<'_> {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                self.api.FPDFBitmap_Destroy(self.handle);
            }
        }
    }
}
struct PendingObject<'a> {
    api: &'a dyn PdfiumLibraryBindings,
    handle: FPDF_PAGEOBJECT,
}
impl Drop for PendingObject<'_> {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                self.api.FPDFPageObj_Destroy(self.handle);
            }
        }
    }
}

#[repr(C)]
struct Writer {
    interface: FPDF_FILEWRITE,
    bytes: Vec<u8>,
}
unsafe extern "C" fn write_block(
    this: *mut FPDF_FILEWRITE,
    data: *const c_void,
    size: c_ulong,
) -> c_int {
    if this.is_null() {
        return 0;
    }
    // PDFium passes the interface supplied to save(), which is the first field
    // of Writer. The buffer is borrowed only for this callback invocation.
    let writer = unsafe { &mut *this.cast::<Writer>() };
    let Ok(size) = usize::try_from(size) else {
        return 0;
    };
    if size == 0 {
        return 1;
    }
    if data.is_null()
        || size > MAX_SAVED_BYTES.saturating_sub(writer.bytes.len())
        || writer.bytes.try_reserve(size).is_err()
    {
        return 0;
    }
    writer
        .bytes
        .extend_from_slice(unsafe { std::slice::from_raw_parts(data.cast::<u8>(), size) });
    1
}

#[derive(serde::Serialize)]
struct Geometry {
    normalized: [f64; 4],
    bounds: [f64; 4],
    image_matrix: [f64; 6],
    points: [f64; 2],
    block_points: [f64; 2],
}

fn pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n%generated dPDF fixture\n".to_vec();
    let mut offsets = vec![0];
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets.iter().skip(1) {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}
fn stream(bytes: &[u8], extra: &str) -> Vec<u8> {
    let mut out = format!("<< /Length {} {extra} >>\nstream\n", bytes.len()).into_bytes();
    out.extend_from_slice(bytes);
    out.extend_from_slice(b"\nendstream");
    out
}

fn write_new(path: PathBuf, bytes: &[u8]) -> Result<()> {
    std::fs::File::options()
        .write(true)
        .create_new(true)
        .open(path)?
        .write_all(bytes)?;
    Ok(())
}

// Initial conservative catalog gate only. Page-tree/resource reachability and
// arbitrary-input qualification remain separate, unfinished work.
fn require_basic_catalog(document: &serde_json::Value) -> Result<()> {
    let objects = document["qpdf"][1]
        .as_object()
        .context("Missing catalog objects")?;
    let root = objects
        .get("trailer")
        .and_then(|record| record.get("value"))
        .and_then(|trailer| trailer.get("/Root"))
        .and_then(serde_json::Value::as_str)
        .context("Missing catalog reference")?;
    let catalog = objects
        .get(&format!("obj:{root}"))
        .and_then(|record| record.get("value"))
        .and_then(serde_json::Value::as_object)
        .context("Missing catalog dictionary")?;
    ensure!(
        catalog.get("/Type").and_then(serde_json::Value::as_str) == Some("/Catalog"),
        "REFUSED: unsupported catalog type"
    );
    ensure!(
        catalog
            .keys()
            .all(|key| matches!(key.as_str(), "/Type" | "/Pages")),
        "REFUSED: catalog references require unsupported reachability handling"
    );
    let pages = catalog
        .get("/Pages")
        .and_then(serde_json::Value::as_str)
        .context("Missing page-tree reference")?;
    ensure!(
        objects
            .get(&format!("obj:{pages}"))
            .and_then(|record| record.get("value"))
            .and_then(|value| value.get("/Type"))
            .and_then(serde_json::Value::as_str)
            == Some("/Pages"),
        "REFUSED: unsupported page-tree root"
    );
    Ok(())
}

// Catalog/page/resource keys are intentionally conservative until production
// handling is qualified. Alias checks also reject content retained through known keys.
fn preflight_graph(document: &serde_json::Value) -> Result<()> {
    use serde_json::Value;
    use std::collections::HashMap;
    require_basic_catalog(document)?;
    let objects = document["qpdf"][1]
        .as_object()
        .context("Missing source objects")?;
    let pages = document["pages"]
        .as_array()
        .context("Missing source pages")?;
    // A Form on an untouched page can keep a selected page's image reachable.
    // Direct page-resource ownership is insufficient for referenced Forms.
    let form_streams: HashSet<_> = objects
        .iter()
        .filter(|(_, record)| record["stream"]["dict"]["/Subtype"].as_str() == Some("/Form"))
        .filter_map(|(key, _)| key.strip_prefix("obj:"))
        .collect();
    let mut owners = HashMap::new();
    for page in pages {
        let owner = page["object"].as_str().context("Missing source page")?;
        for content in page["contents"]
            .as_array()
            .context("Missing source contents")?
        {
            let reference = content
                .as_str()
                .context("Invalid source content reference")?;
            ensure!(
                objects
                    .get(&format!("obj:{reference}"))
                    .and_then(|record| record.get("stream"))
                    .and_then(Value::as_object)
                    .is_some(),
                "REFUSED: indirect content ownership is unsupported"
            );
            ensure!(
                owners.insert(reference, (owner, "/Contents")).is_none(),
                "REFUSED: shared page content requires unsupported ownership handling"
            );
        }
    }
    fn resolve<'a>(
        mut value: &'a Value,
        objects: &'a serde_json::Map<String, Value>,
    ) -> Result<&'a Value> {
        let mut seen = HashSet::new();
        while let Some(reference) = value.as_str().filter(|text| !text.starts_with('/')) {
            ensure!(
                seen.len() < 16 && seen.insert(reference),
                "REFUSED: cyclic/deep resource reference"
            );
            value = objects
                .get(&format!("obj:{reference}"))
                .and_then(|record| record.get("value"))
                .context("REFUSED: unresolved source dictionary")?;
        }
        Ok(value)
    }
    fn effective_resources<'a>(
        page: &'a Value,
        objects: &'a serde_json::Map<String, Value>,
    ) -> Result<Option<&'a Value>> {
        let mut ancestor = page;
        let mut seen = HashSet::new();
        loop {
            let reference = ancestor
                .as_str()
                .context("REFUSED: invalid page resource owner")?;
            ensure!(
                seen.len() < 64 && seen.insert(reference),
                "REFUSED: cyclic/deep page ancestry"
            );
            let dictionary = resolve(ancestor, objects)?
                .as_object()
                .context("REFUSED: invalid page resource owner")?;
            if let Some(resources) = dictionary.get("/Resources") {
                return resolve(resources, objects).map(Some);
            }
            let Some(parent) = dictionary.get("/Parent") else {
                return Ok(None);
            };
            ancestor = parent;
        }
    }
    for record in objects.values() {
        let Some(dictionary) = record.get("value").and_then(Value::as_object) else {
            continue;
        };
        let kind = dictionary.get("/Type").and_then(Value::as_str);
        if matches!(kind, Some("/Page" | "/Pages")) {
            let allowed: &[&str] = if kind == Some("/Pages") {
                &[
                    "/Type",
                    "/Parent",
                    "/Kids",
                    "/Count",
                    "/MediaBox",
                    "/CropBox",
                    "/Rotate",
                    "/Resources",
                ]
            } else {
                &[
                    "/Type",
                    "/Parent",
                    "/MediaBox",
                    "/CropBox",
                    "/Rotate",
                    "/Resources",
                    "/Contents",
                ]
            };
            ensure!(
                dictionary.keys().all(|key| allowed.contains(&key.as_str())),
                "REFUSED: page/tree properties require unsupported reachability handling"
            );
            if let Some(resources) = dictionary.get("/Resources") {
                let resources = resolve(resources, objects)?
                    .as_object()
                    .context("REFUSED: invalid resource dictionary")?;
                ensure!(
                    resources.keys().all(|key| matches!(
                        key.as_str(),
                        "/Font" | "/XObject" | "/ExtGState" | "/ProcSet"
                    )),
                    "REFUSED: resource properties require unsupported reachability handling"
                );
                for name in ["/Font", "/XObject", "/ExtGState"] {
                    if let Some(table) = resources.get(name) {
                        let entries = resolve(table, objects)?
                            .as_object()
                            .context("REFUSED: invalid resource table")?;
                        if name == "/Font" {
                            for font in entries.values() {
                                // An untouched page may keep character procedures
                                // for glyphs it does not draw.
                                let subtype = &resolve(font, objects)?["/Subtype"];
                                ensure!(
                                    resolve(subtype, objects)?.as_str() != Some("/Type3"),
                                    "REFUSED: Type 3 font glyph procedures require ownership handling"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    // Copying an untouched page would keep a shared image extractable, even
    // when the replacement page itself has no independent image of that mark.
    let mut xobjects = HashMap::new();
    let stream_dictionary = |reference: &str| {
        objects
            .get(&format!("obj:{reference}"))
            .and_then(|record| record.get("stream"))
            .and_then(|stream| stream.get("dict"))
            .and_then(Value::as_object)
    };
    for page in pages {
        let Some(table) = effective_resources(&page["object"], objects)?
            .and_then(|resources| resources.get("/XObject"))
        else {
            continue;
        };
        let entries = resolve(table, objects)?
            .as_object()
            .context("REFUSED: invalid XObject resource table")?;
        for value in entries.values() {
            let reference = value
                .as_str()
                .context("REFUSED: invalid XObject resource reference")?;
            ensure!(
                stream_dictionary(reference).is_some(),
                "REFUSED: indirect XObject ownership is unsupported"
            );
            ensure!(
                xobjects.insert(reference, 0).is_none(),
                "REFUSED: an XObject is shared across page resource entries"
            );
        }
    }
    // An image kept elsewhere can retain the same alpha or explicit image mask
    // even if its main color stream and resource name are different.
    for &reference in xobjects.keys() {
        let dictionary =
            stream_dictionary(reference).context("REFUSED: unresolved image stream")?;
        if dictionary.get("/Subtype").and_then(Value::as_str) != Some("/Image") {
            continue;
        }
        for name in ["/SMask", "/Mask"] {
            let Some(value) = dictionary.get(name) else {
                continue;
            };
            if name == "/Mask" && value.is_array() {
                continue; // A color-key mask has no separate stream.
            }
            let mask = value
                .as_str()
                .context("REFUSED: invalid image mask reference")?;
            ensure!(
                !xobjects.contains_key(mask) && owners.insert(mask, (reference, name)).is_none(),
                "REFUSED: an image mask is shared or cyclic"
            );
            let mask_dictionary =
                stream_dictionary(mask).context("REFUSED: unresolved image mask stream")?;
            ensure!(
                mask_dictionary.get("/Subtype").and_then(Value::as_str) == Some("/Image")
                    && !mask_dictionary.contains_key("/SMask")
                    && !mask_dictionary.contains_key("/Mask"),
                "REFUSED: invalid or nested image mask stream"
            );
        }
    }
    fn references(
        value: &Value,
        permitted: Option<(&str, &str)>,
        owners: &HashMap<&str, (&str, &str)>,
        form_streams: &HashSet<&str>,
        xobjects: &mut HashMap<&str, usize>,
        budget: &mut usize,
    ) -> Result<()> {
        ensure!(
            *budget > 0,
            "REFUSED: reference graph exceeds its metadata budget"
        );
        *budget -= 1;
        if let Some(reference) = value.as_str() {
            ensure!(
                !form_streams.contains(reference),
                "REFUSED: referenced Form XObjects require nested ownership handling"
            );
            if let Some(count) = xobjects.get_mut(reference) {
                *count += 1;
            }
            if let Some(owner) = owners.get(reference) {
                let description = if owner.1 == "/Contents" {
                    "page content"
                } else {
                    "an image mask"
                };
                ensure!(
                    permitted == Some(*owner),
                    "REFUSED: {description} is retained beyond its owner"
                );
            }
        }
        match value {
            Value::Array(items) => {
                for item in items {
                    references(item, permitted, owners, form_streams, xobjects, budget)?;
                }
            }
            Value::Object(items) => {
                for item in items.values() {
                    references(item, permitted, owners, form_streams, xobjects, budget)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    let mut budget = 1_000_000;
    for (key, record) in objects {
        let value = record
            .get("value")
            .or_else(|| record.get("stream").and_then(|stream| stream.get("dict")));
        let Some(value) = value else {
            continue;
        };
        if let Some(dictionary) = value.as_object() {
            for (field, value) in dictionary {
                let permitted = key
                    .strip_prefix("obj:")
                    .map(|object| (object, field.as_str()));
                references(
                    value,
                    permitted,
                    &owners,
                    &form_streams,
                    &mut xobjects,
                    &mut budget,
                )?;
            }
        } else {
            references(
                value,
                None,
                &owners,
                &form_streams,
                &mut xobjects,
                &mut budget,
            )?;
        }
    }
    // The walk first reports unsupported Forms and invalid stream owners.
    // Each remaining XObject has one resource entry. A second reference,
    // such as an image alternate, can retain it.
    ensure!(
        xobjects.values().all(|&count| count <= 1),
        "REFUSED: an XObject is retained beyond its page resource entry"
    );
    Ok(())
}

fn fixture(case: &str) -> Result<Vec<u8>> {
    let index = case.parse::<u8>().ok().filter(|n| *n < 32);
    ensure!(
        index.is_some()
            || matches!(
                case,
                "crossing-path"
                    | "crossing-text"
                    | "marked"
                    | "text-clip"
                    | "path-clip"
                    | "annotation"
                    | "form"
                    | "empty"
                    | "catalog-stream"
                    | "catalog-attachment"
                    | "catalog-associated-file"
                    | "hidden-layer"
                    | "page-tree-stream"
                    | "untouched-page-annotation"
                    | "untouched-page-pieceinfo"
                    | "untouched-page-resources"
                    | "custom-user-unit"
                    | "shared-contents"
                    | "shared-image"
                    | "inherited-shared-image"
                    | "same-page-image-reuse"
                    | "shared-soft-mask"
                    | "untouched-page-nested-image"
                    | "untouched-page-alternate-image"
                    | "shared-type3-glyphs"
                    | "indirect-resources"
            ),
        "Choose a generated case 0..31 or a documented fixture"
    );
    let id = index.unwrap_or(0);
    let media = if id & 16 != 0 {
        "[-30 -20 370 280]"
    } else {
        "[0 0 400 300]"
    };
    let crop = if id & 8 != 0 {
        if id & 16 != 0 {
            "/CropBox [-10 0 350 260]"
        } else {
            "/CropBox [20 20 380 280]"
        }
    } else {
        ""
    };
    let boxes = format!(
        "/MediaBox {media} {crop} /Rotate {}",
        u16::from(id % 4) * 90
    );
    let inherited = id & 4 != 0;
    let standard=b"BT /F1 16 Tf 30 240 Td (OUTSIDE searchable text) Tj ET\nBT /F1 10 Tf 100 105 Td (BAKE_LABEL Authorized person:) Tj ET\n100 90 m 270 90 l S\nBT /F1 10 Tf 100 70 Td (BAKE_DATE 2026) Tj ET\nq 70 0 0 20 125 95 cm /Sig Do Q\nq 40 0 0 50 205 75 cm /Stamp Do Q\n";
    let content=match case {
        "crossing-path"=>b"20 90 m 380 90 l S".to_vec(),
        "crossing-text"=>b"BT /F1 10 Tf 20 100 Td (OUTSIDE BEFORE LABEL AFTER OUTSIDE) Tj ET".to_vec(),
        "text-clip"=>b"BT /F1 16 Tf 30 240 Td (OUTSIDE) Tj ET q BT /F1 20 Tf 100 100 Td 7 Tr (HIDDEN_CLIP) Tj ET 30 240 10 10 re f 100 80 100 50 re f Q".to_vec(),
        "path-clip"=>b"q 90 60 190 80 re W n 0 0 400 300 re f Q".to_vec(),
        "marked"=>[b"/Span << /ActualText (OUTSIDE BAKE_LABEL) >> BDC ".as_slice(),standard,b" EMC"].concat(),
        "same-page-image-reuse"=>[standard.as_slice(),b"q 25 0 0 20 30 190 cm /Sig Do Q\n"].concat(),
        "hidden-layer"=>[standard.as_slice(),b"/OC /Hidden BDC BT /F1 10 Tf 100 80 Td (HIDDEN BLOCK LABEL) Tj ET EMC"].concat(),
        "form"=>b"q 1 0 0 1 100 80 cm /Fm Do Q".to_vec(),
        "empty"=>b"BT /F1 16 Tf 30 240 Td (OUTSIDE only) Tj ET".to_vec(),
        _=>standard.to_vec(),
    };
    let resources = format!(
        "/Resources << /Font << /F1 4 0 R >> /XObject << /Sig 8 0 R /Stamp 10 0 R {} >> >>",
        if case == "form" { "/Fm 12 0 R" } else { "" }
    );
    let mut objects=vec![b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Count 2 /Kids [3 0 R 6 0 R] {} >>",if inherited {boxes.as_str()} else {""}).into_bytes(),
        format!("<< /Type /Page /Parent 2 0 R {} {resources} /Contents 5 0 R {} >>",if inherited {""} else {boxes.as_str()},if case=="annotation" {"/Annots [13 0 R]"} else {""}).into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),stream(&content,""),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] /CropBox [0 0 400 300] /Rotate 0 /Resources << /Font << /F1 4 0 R >> >> /Contents 7 0 R >>".to_vec(),
        stream(b"BT /F1 16 Tf 30 240 Td (UNTOUCHED second page) Tj ET",""),];
    for (stamp, color) in [(false, [20, 70, 160]), (true, [170, 25, 35])] {
        let mut rgb = Vec::new();
        let mut alpha = Vec::new();
        for y in 0i32..32 {
            for x in 0i32..32 {
                rgb.extend_from_slice(&color);
                let ink = if stamp {
                    let d = (x - 16).pow(2) + (y - 16).pow(2);
                    (140..200).contains(&d)
                } else {
                    (y - x / 2 - 5).abs() < 2 || (y + x / 2 - 24).abs() < 2
                };
                alpha.push(if ink { 170 } else { 0 });
            }
        }
        let mask = objects.len() + 2;
        objects.push(stream(&rgb,&format!("/Type /XObject /Subtype /Image /Width 32 /Height 32 /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask {mask} 0 R")));
        objects.push(stream(&alpha,"/Type /XObject /Subtype /Image /Width 32 /Height 32 /ColorSpace /DeviceGray /BitsPerComponent 8"));
    }
    objects.push(stream(
        b"BT /F1 10 Tf 0 0 Td (BAKE_LABEL) Tj ET",
        "/Type /XObject /Subtype /Form /BBox [0 -20 100 20] /Resources << /Font << /F1 4 0 R >> >>",
    ));
    objects.push(
        b"<< /Type /Annot /Subtype /Text /Rect [100 80 120 100] /Contents (Independent review) >>"
            .to_vec(),
    );
    if case == "catalog-stream" {
        objects[0] = b"<< /Type /Catalog /Pages 2 0 R /DPDFProbeRetainedContent 5 0 R >>".to_vec();
    } else if case == "catalog-attachment" {
        objects[0] = b"<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(backup) 14 0 R] >> >> >>".to_vec();
        objects.push(b"<< /Type /Filespec /F (block-backup.txt) /EF << /F 15 0 R >> >>".to_vec());
        objects.push(stream(&content, "/Type /EmbeddedFile"));
    } else if case == "catalog-associated-file" {
        objects[0] = b"<< /Type /Catalog /Pages 2 0 R /AF [14 0 R] >>".to_vec();
        objects.push(
            b"<< /Type /Filespec /F (block-backup.txt) /AFRelationship /Source /EF << /F 15 0 R >> >>"
                .to_vec(),
        );
        objects.push(stream(
            &content,
            "/Type /EmbeddedFile /Subtype /text#2Fplain",
        ));
    } else if case == "hidden-layer" {
        objects[0] = b"<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [14 0 R] /D << /BaseState /ON /OFF [14 0 R] >> >> >>".to_vec();
        objects[2] = String::from_utf8(objects[2].clone())?
            .replacen(
                "/Resources << ",
                "/Resources << /Properties << /Hidden 14 0 R >> ",
                1,
            )
            .into_bytes();
        objects.push(b"<< /Type /OCG /Name (Hidden block labels) >>".to_vec());
    }
    if case == "page-tree-stream" {
        objects[1] = [
            b"<< /DPDFProbeRetainedContent 5 0 R ".as_slice(),
            &objects[1][3..],
        ]
        .concat();
    } else if case == "untouched-page-annotation" {
        objects[5] = [b"<< /Annots [13 0 R] ".as_slice(), &objects[5][3..]].concat();
    } else if case == "untouched-page-pieceinfo" {
        objects[5] = [
            b"<< /PieceInfo << /Probe << /LastModified (D:20261030000000Z) /Private 5 0 R >> >> "
                .as_slice(),
            &objects[5][3..],
        ]
        .concat();
    } else if case == "untouched-page-resources" {
        objects[5] = String::from_utf8(objects[5].clone())?
            .replacen(
                "/Resources << ",
                "/Resources << /DPDFProbeRetainedContent 5 0 R ",
                1,
            )
            .into_bytes();
    } else if case == "shared-contents" {
        objects[5] = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] {resources} /Contents 5 0 R >>"
        )
        .into_bytes();
    } else if matches!(case, "shared-image" | "inherited-shared-image") {
        let shared = "/Resources << /Font << /F1 4 0 R >> /XObject << /SameSignature 8 0 R >> >>";
        let page_resources = if case == "shared-image" {
            shared
        } else {
            objects[1] =
                format!("<< /Type /Pages /Count 2 /Kids [3 0 R 6 0 R] {shared} >>").into_bytes();
            ""
        };
        objects[5] = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] /Contents 7 0 R {page_resources} >>"
        )
        .into_bytes();
        objects[6] = stream(
            b"BT /F1 16 Tf 30 240 Td (UNTOUCHED second page) Tj ET\nq 70 0 0 20 30 120 cm /SameSignature Do Q",
            "",
        );
    } else if case == "shared-soft-mask" {
        // Different RGB streams on different pages retain the same alpha stream.
        objects[5] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] /Resources << /Font << /F1 4 0 R >> /XObject << /MaskPeer 14 0 R >> >> /Contents 7 0 R >>".to_vec();
        objects[6] = stream(
            b"BT /F1 16 Tf 30 240 Td (UNTOUCHED second page) Tj ET\nq 70 0 0 20 30 120 cm /MaskPeer Do Q",
            "",
        );
        objects.push(stream(
            &[190u8, 50, 20].repeat(32 * 32),
            "/Type /XObject /Subtype /Image /Width 32 /Height 32 /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask 9 0 R",
        ));
    } else if case == "untouched-page-nested-image" {
        objects[5] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] /Resources << /Font << /F1 4 0 R >> /XObject << /RetainedForm 14 0 R >> >> /Contents 7 0 R >>".to_vec();
        objects[6] = stream(
            b"BT /F1 16 Tf 30 240 Td (UNTOUCHED second page) Tj ET\nq 1 0 0 1 30 120 cm /RetainedForm Do Q",
            "",
        );
        objects.push(stream(
            b"q 70 0 0 20 0 0 cm /RetainedImage Do Q",
            "/Type /XObject /Subtype /Form /BBox [0 0 70 20] /Resources << /XObject << /RetainedImage 8 0 R >> >>",
        ));
    } else if case == "untouched-page-alternate-image" {
        objects[5] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] /Resources << /Font << /F1 4 0 R >> /XObject << /PrintImage 14 0 R >> >> /Contents 7 0 R >>".to_vec();
        objects[6] = stream(
            b"BT /F1 16 Tf 30 240 Td (UNTOUCHED second page) Tj ET\nq 70 0 0 20 30 120 cm /PrintImage Do Q",
            "",
        );
        // Page 2's screen image retains page 1's higher-resolution image for printing.
        let color = [20u8, 70, 160];
        objects[7] = stream(
            &color.repeat(32 * 32),
            "/Type /XObject /Subtype /Image /Width 32 /Height 32 /ColorSpace /DeviceRGB /BitsPerComponent 8",
        );
        objects.push(stream(
            &color.repeat(16 * 16),
            "/Type /XObject /Subtype /Image /Width 16 /Height 16 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Alternates [<< /Image 8 0 R /DefaultForPrinting true >>]",
        ));
    } else if case == "shared-type3-glyphs" {
        // The two pages draw different characters from one inherited font.
        // The untouched page can retain the entire CharProcs dictionary.
        objects[1] = b"<< /Type /Pages /Count 2 /Kids [3 0 R 6 0 R] /Resources 17 0 R >>".to_vec();
        objects[2] =
            format!("<< /Type /Page /Parent 2 0 R {boxes} /Contents 5 0 R >>").into_bytes();
        objects[4] = stream(b"BT /Badge 30 Tf 140 100 Td (A) Tj ET", "");
        objects[5] =
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] /Contents 7 0 R >>".to_vec();
        objects[6] = stream(b"BT /Badge 30 Tf 30 190 Td (B) Tj ET", "");
        objects.push(b"<< /Type /Font /Subtype /Type3 /FontBBox [0 0 500 500] /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 65 /LastChar 66 /Widths [600 600] /Encoding << /Type /Encoding /Differences [65 /SelectedMark /UnchangedMark] >> /Resources << >> /CharProcs << /SelectedMark 15 0 R /UnchangedMark 16 0 R >> >>".to_vec());
        objects.push(stream(
            b"600 0 0 0 500 500 d1\n0 0 m 180 500 l 500 0 l 360 0 l 180 340 l 40 0 l h f",
            "",
        ));
        objects.push(stream(b"600 0 0 0 500 500 d1\n30 30 400 400 re S", ""));
        objects.push(b"<< /Font 18 0 R >>".to_vec());
        objects.push(b"<< /Badge 14 0 R >>".to_vec());
    } else if case == "custom-user-unit" {
        objects[2] = [b"<< /UserUnit 2 ".as_slice(), &objects[2][3..]].concat();
    } else if case == "indirect-resources" {
        objects[2] =
            format!("<< /Type /Page /Parent 2 0 R {boxes} /Resources 14 0 R /Contents 5 0 R >>")
                .into_bytes();
        objects.push(
            resources
                .strip_prefix("/Resources ")
                .unwrap()
                .as_bytes()
                .to_vec(),
        );
    }
    Ok(pdf(&objects))
}

pub fn run_cli(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<()> {
    let output = PathBuf::from(
        args.next()
            .context("--probe-block NEW_DIRECTORY GENERATED_CASE")?,
    );
    let case = args
        .next()
        .context("Choose a generated case")?
        .into_string()
        .map_err(|_| anyhow::anyhow!("Case must be Unicode"))?;
    ensure!(
        args.next().is_none(),
        "--probe-block accepts no PDF/image input paths"
    );
    let bytes = fixture(&case)?;
    std::fs::create_dir(&output)
        .context("Choose a new directory; existing output is never overwritten")?;
    write_new(output.join("source.pdf"), &bytes)?;
    let mut report = serde_json::json!({"scope":"generated_rust_block_probe_only","qualified_for_secure_export":false,"dPDF_secure_export_enabled":false,"case":case,"status":"INCOMPLETE","binary_version":env!("CARGO_PKG_VERSION")});
    let report_path = output.join("report.json");
    crate::storage::atomic_write(&serde_json::to_vec_pretty(&report)?, &report_path)?;
    let engine = Engine::new()?;
    let document = Document::open(engine.api.as_ref(), &bytes)?;
    let metadata = crate::assembly::inspect_metadata(&output.join("source.pdf"))?;
    match preflight_graph(&metadata).and_then(|()| document.bake()) {
        Ok((baked, geometry, pixels, removed)) => {
            write_new(output.join("raw.pdf"), &baked)?;
            let clean = Document::open(engine.api.as_ref(), &baked)?;
            let mut removal_geometry = clean.geometry()?;
            for (index, bound) in removal_geometry.bounds.iter_mut().enumerate() {
                *bound += if index < 2 { -0.02 } else { 0.02 };
            }
            write_new(
                output.join("removed.pdf"),
                &clean.remove_combined(&removal_geometry)?,
            )?;
            report["status"] = "PROBE_COMPLETED".into();
            report["geometry"] = serde_json::to_value(geometry)?;
            report["block_pixels"] = serde_json::json!(pixels);
            report["removed_objects"] = removed.into();
            report["nominal_dpi"] = BLOCK_DPI.into();
        }
        Err(error) if error.to_string().starts_with("REFUSED:") => {
            report["status"] = "REFUSED".into();
            report["reason"] = error.to_string().into();
        }
        Err(error) => return Err(error),
    }
    ensure!(
        std::fs::read(output.join("source.pdf"))? == bytes,
        "Generated source changed"
    );
    report["source_unchanged"] = true.into();
    crate::storage::atomic_write(&serde_json::to_vec_pretty(&report)?, &report_path)?;
    println!("{}", serde_json::to_string(&report)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph_metadata() -> serde_json::Value {
        serde_json::json!({"pages":[{"object":"3 0 R","contents":["4 0 R"]}],"qpdf":[{}, {
            "trailer":{"value":{"/Root":"1 0 R"}},
            "obj:1 0 R":{"value":{"/Type":"/Catalog","/Pages":"2 0 R"}},
            "obj:2 0 R":{"value":{"/Type":"/Pages","/Count":1,"/Kids":["3 0 R"]}},
            "obj:3 0 R":{"value":{"/Type":"/Page","/Parent":"2 0 R","/Contents":"4 0 R","/Resources":{"/Font":{"/F1":"5 0 R"}}}},
            "obj:4 0 R":{"stream":{"dict":{"/Length":0}}},
            "obj:5 0 R":{"value":{"/Type":"/Font","/Subtype":"/Type1","/BaseFont":"/Helvetica"}}
        }]})
    }

    #[test]
    fn content_aliases_under_known_resource_keys_are_refused() {
        let mut metadata = graph_metadata();
        assert!(preflight_graph(&metadata).is_ok());
        metadata["qpdf"][1]["obj:3 0 R"]["value"]["/Resources"]["/ExtGState"] =
            serde_json::json!({"/Unused":"4 0 R"});
        assert!(
            preflight_graph(&metadata)
                .unwrap_err()
                .to_string()
                .contains("beyond its owner")
        );
    }

    #[test]
    fn image_mask_alias_outside_its_owning_stream_is_refused() {
        let mut metadata = graph_metadata();
        let objects = metadata["qpdf"][1].as_object_mut().unwrap();
        objects.get_mut("obj:3 0 R").unwrap()["value"]["/Resources"]["/XObject"] =
            serde_json::json!({"/Image":"6 0 R"});
        objects.insert(
            "obj:6 0 R".into(),
            serde_json::json!({"stream":{"dict":{"/Subtype":"/Image","/SMask":"7 0 R"}}}),
        );
        objects.insert(
            "obj:7 0 R".into(),
            serde_json::json!({"stream":{"dict":{"/Subtype":"/Image"}}}),
        );
        assert!(preflight_graph(&metadata).is_ok());
        metadata["qpdf"][1]["obj:5 0 R"]["value"]["/ProbeMaskAlias"] = "7 0 R".into();
        assert_eq!(
            preflight_graph(&metadata).unwrap_err().to_string(),
            "REFUSED: an image mask is retained beyond its owner"
        );
    }

    #[test]
    fn cyclic_resource_dictionaries_are_refused_without_recursing_forever() {
        let mut metadata = graph_metadata();
        metadata["qpdf"][1]["obj:3 0 R"]["value"]["/Resources"] = "6 0 R".into();
        metadata["qpdf"][1]["obj:6 0 R"] = serde_json::json!({"value":"6 0 R"});
        assert!(
            preflight_graph(&metadata)
                .unwrap_err()
                .to_string()
                .contains("cyclic/deep")
        );
    }

    #[test]
    fn save_callback_bounds_and_generated_input_contract_are_enforced() {
        let mut writer = Writer {
            interface: FPDF_FILEWRITE {
                version: 1,
                WriteBlock: Some(write_block),
            },
            bytes: vec![],
        };
        let bytes = [17u8, 42];
        unsafe {
            assert_eq!(
                write_block(ptr::from_mut(&mut writer).cast(), bytes.as_ptr().cast(), 2),
                1
            );
            assert_eq!(writer.bytes, bytes);
            assert_eq!(write_block(ptr::null_mut(), bytes.as_ptr().cast(), 2), 0);
            assert_eq!(
                write_block(ptr::from_mut(&mut writer).cast(), ptr::null(), 1),
                0
            );
            assert_eq!(
                write_block(
                    ptr::from_mut(&mut writer).cast(),
                    bytes.as_ptr().cast(),
                    (MAX_SAVED_BYTES + 1) as c_ulong
                ),
                0
            );
            assert_eq!(writer.bytes, bytes);
        }
        assert!(fixture("some-contract.pdf").is_err());
        assert!(fixture("32").is_err());
        for case in 0..32 {
            assert!(fixture(&case.to_string()).unwrap().starts_with(b"%PDF-1.7"));
        }
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("retained.pdf");
        std::fs::write(&path, b"original").unwrap();
        assert!(write_new(path.clone(), b"replacement").is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"original");
    }
}
