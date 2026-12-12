//! Isolated private GM note raster projection. Only exact supported Plate
//! image descriptors from the current focused owner are considered. The host
//! repository resolves and hash-verifies managed asset URLs on package open
//! and returns hydrated data URLs in accepted records. A residual managed URL
//! is deliberately a placeholder here: no filesystem or network resolver.
//!
//! The owning editor submits a bounded batch to its existing serial worker;
//! the renderer receives only Pixels and exact private scope/path/source
//! guards. It must drop the old batch on owner/package/structure changes.
//! This module never writes the document, fetches URLs or stages Presenter.
use crate::{
    note_image_authoring::{Owner, Scope},
    rich_notes::{BlockKind, DisplayWidth, ImageSource, NoteNode, NotePath, RichNoteDocument},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{
    DynamicImage, ImageDecoder, ImageFormat, Limits,
    codecs::{jpeg::JpegDecoder, png::PngDecoder, webp::WebPDecoder},
};
use rune::{El, Pixels, col, el, text};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    io::{self, Cursor, Write},
    sync::Arc,
};

// Four top-level session documents and at most one selected beat. Aggregate
// raster, slot and encoded-byte budgets remain unchanged.
const MAX_FIELDS: usize = 5;
const MAX_SLOTS: usize = 32;
const MAX_ENCODED_BYTES: usize = 24 * 1024 * 1024;
const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_DIMENSION: u32 = 4096;
const MAX_IMAGE_PIXELS: u64 = 4_000_000;
const MAX_TOTAL_PIXELS: u64 = 16_000_000;
const MAX_DECODE_ALLOC: u64 = 32 * 1024 * 1024;
const MAX_DOCUMENT_BYTES: usize = 16 * 1024 * 1024;
const MAX_DOCUMENT_VALUES: usize = 128 * 1024;
const MAX_DOCUMENT_DEPTH: usize = 128;

/// Immutable capture of one current accepted or materialized draft field.
/// The adapter captures source and scope together, not arbitrary individual
/// URLs. Scope is the existing authoring owner/epoch pair.
pub(crate) struct Request {
    scope: Scope,
    document: Arc<RichNoteDocument>,
}
impl Request {
    pub(crate) fn new(scope: Scope, document: Arc<RichNoteDocument>) -> Self {
        Self { scope, document }
    }
}

struct ByteBudget(usize);
impl Write for ByteBudget {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self
            .0
            .checked_add(bytes.len())
            .filter(|n| *n <= MAX_DOCUMENT_BYTES)
            .ok_or_else(|| io::Error::other("Private note document exceeds rendering budget."))?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
/// Bound descriptor construction (including opaque values), not just decode.
fn bounded_document(value: &Value) -> bool {
    let mut stack = vec![(value, 0usize)];
    let mut visited = 0usize;
    while let Some((value, depth)) = stack.pop() {
        visited += 1;
        if depth > MAX_DOCUMENT_DEPTH || visited > MAX_DOCUMENT_VALUES {
            return false;
        }
        let count = match value {
            Value::Array(a) => a.len(),
            Value::Object(o) => o.len(),
            _ => 0,
        };
        if visited
            .checked_add(stack.len())
            .and_then(|n| n.checked_add(count))
            .is_none_or(|n| n > MAX_DOCUMENT_VALUES)
        {
            return false;
        }
        match value {
            Value::Array(a) => stack.extend(a.iter().map(|v| (v, depth + 1))),
            Value::Object(o) => stack.extend(o.values().map(|v| (v, depth + 1))),
            _ => {}
        }
    }
    serde_json::to_writer(ByteBudget(0), value).is_ok()
}
fn same_owner(a: &Scope, b: &Scope) -> bool {
    a.host_generation == b.host_generation
        && a.campaign_id == b.campaign_id
        && a.path == b.path
        && a.revision == b.revision
        && match (&a.owner, &b.owner) {
            (Owner::Npc { record_id: a }, Owner::Npc { record_id: b })
            | (Owner::Session { record_id: a, .. }, Owner::Session { record_id: b, .. })
            | (Owner::Session { record_id: a, .. }, Owner::SessionBeat { record_id: b, .. })
            | (Owner::SessionBeat { record_id: a, .. }, Owner::Session { record_id: b, .. })
            | (Owner::SessionBeat { record_id: a, .. }, Owner::SessionBeat { record_id: b, .. })
            | (Owner::Thread { record_id: a, .. }, Owner::Thread { record_id: b, .. }) => a == b,
            _ => false,
        }
}
#[derive(Clone)]
struct Entry {
    source: Arc<str>,
    pixels: Pixels,
}
#[derive(Clone)]
struct Field {
    scope: Scope,
    images: HashMap<NotePath, Entry>,
}
/// One bounded focused owner. No raw document, private note text, or package
/// asset URL is retained in the worker result. For each actual mounted
/// descriptor get() also compares the exact accepted source string, not just
/// card ID or index; text-only changes do not invalidate unaffected media.
#[derive(Default, Clone)]
pub(crate) struct PrivateNoteImages {
    fields: Vec<Field>,
}
struct Budget {
    slots: usize,
    encoded: usize,
    pixels: u64,
}
impl PrivateNoteImages {
    /// Worker only. Returns a complete replacement, never merges old caches.
    /// Even failed/over-budget image attempts count against the slot and
    /// encoded input budgets. Duplicate slots consume total displayed pixels.
    pub(crate) fn prepare(requests: Vec<Request>) -> Result<Self, String> {
        if requests.is_empty() {
            return Ok(Self::default());
        }
        if requests.len() > MAX_FIELDS {
            return Err("Too many private note fields.".into());
        }
        let first = &requests[0].scope;
        let mut fields = HashSet::new();
        if first.campaign_id.is_empty()
            || first.owner.id().is_empty()
            || requests
                .iter()
                .any(|r| !same_owner(first, &r.scope) || !fields.insert(r.scope.owner.field()))
        {
            return Err("Private note fields belong to different or duplicate owners.".into());
        }
        let mut result = Self::default();
        let mut budget = Budget {
            slots: MAX_SLOTS,
            encoded: MAX_ENCODED_BYTES,
            pixels: MAX_TOTAL_PIXELS,
        };
        for Request { scope, document } in requests {
            let mut images = HashMap::new();
            if budget.slots > 0 && budget.pixels > 0 && bounded_document(document.as_value()) {
                for node in document.nodes() {
                    extract(node, &mut images, &mut budget);
                    if budget.slots == 0 || budget.pixels == 0 {
                        break;
                    }
                }
            }
            result.fields.push(Field { scope, images });
        }
        Ok(result)
    }
    /// Check against a current owner field and mounted descriptor. A stale
    /// source, structure, campaign generation, package or revision renders a
    /// placeholder, never an older image or another note's pixels.
    pub(crate) fn get(
        &self,
        scope: &Scope,
        path: &NotePath,
        source: ImageSource<'_>,
    ) -> Option<&Pixels> {
        let ImageSource::EmbeddedRaster(url) = source else {
            return None;
        };
        let field = self.fields.iter().find(|field| &field.scope == scope)?;
        let image = field.images.get(path)?;
        (image.source.as_ref() == url).then_some(&image.pixels)
    }
}
fn extract(node: NoteNode<'_>, images: &mut HashMap<NotePath, Entry>, budget: &mut Budget) {
    if budget.slots == 0 || budget.pixels == 0 {
        return;
    }
    let NoteNode::Block(block) = node else {
        return;
    };
    match block.kind {
        BlockKind::Image { source, .. } => {
            // Do not descend into image captions/void children, nor opaque
            // unsupported nodes. The existing Plate descriptor defines scope.
            budget.slots -= 1;
            let ImageSource::EmbeddedRaster(url) = source else {
                return;
            };
            if url.len() > budget.encoded {
                return;
            }
            budget.encoded -= url.len();
            let Ok(pixels) = decode(url, budget.pixels) else {
                return;
            };
            let (w, h) = pixels.size();
            budget.pixels -= u64::from(w) * u64::from(h);
            images.insert(
                block.path,
                Entry {
                    source: Arc::from(url),
                    pixels,
                },
            );
        }
        _ => {
            for child in block.children {
                extract(child, images, budget);
            }
        }
    }
}
fn dimensions_allowed(w: u32, h: u32, remaining: u64) -> bool {
    w != 0
        && h != 0
        && w <= MAX_DIMENSION
        && h <= MAX_DIMENSION
        && u64::from(w) * u64::from(h) <= MAX_IMAGE_PIXELS.min(remaining)
}
/// Bound physical RIFF framing and coded dimensions before constructing a WebP
/// decoder or reading metadata. An extended canvas must agree with its sole
/// coded still frame. Unknown bounded ancillary chunks are harmless for this
/// private display; never reused as public media.
fn preflight_webp(bytes: &[u8], remaining: u64) -> bool {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return false;
    }
    let size = u32::from_le_bytes(bytes[4..8].try_into().expect("checked header")) as usize;
    if size.checked_add(8) != Some(bytes.len()) {
        return false;
    }
    let mut offset = 12usize;
    let mut canvas = None;
    let mut frame = None;
    let mut count = 0;
    while offset < bytes.len() {
        if count >= 1024 {
            return false;
        }
        let Some(header) = offset.checked_add(8).filter(|n| *n <= bytes.len()) else {
            return false;
        };
        let kind = &bytes[offset..offset + 4];
        let len = u32::from_le_bytes(bytes[offset + 4..header].try_into().expect("checked chunk"))
            as usize;
        let Some(end) = header.checked_add(len).filter(|n| *n <= bytes.len()) else {
            return false;
        };
        let chunk = &bytes[header..end];
        let Some(next) = end.checked_add(len & 1).filter(|n| *n <= bytes.len()) else {
            return false;
        };
        offset = next;
        count += 1;
        match kind {
            b"VP8X" => {
                if count != 1
                    || chunk.len() != 10
                    || chunk[0] & 0xc3 != 0
                    || chunk[1..4] != [0, 0, 0]
                {
                    return false;
                }
                let dim = |a: &[u8]| {
                    1 + u32::from(a[0]) + ((u32::from(a[1])) << 8) + ((u32::from(a[2])) << 16)
                };
                let dims = (dim(&chunk[4..7]), dim(&chunk[7..10]));
                if !dimensions_allowed(dims.0, dims.1, remaining) {
                    return false;
                }
                canvas = Some(dims);
            }
            b"VP8 " => {
                if frame.is_some()
                    || chunk.len() < 10
                    || chunk[0] & 1 != 0
                    || chunk[3..6] != [0x9d, 0x01, 0x2a]
                {
                    return false;
                }
                let w = u32::from(u16::from_le_bytes([chunk[6], chunk[7]]) & 0x3fff);
                let h = u32::from(u16::from_le_bytes([chunk[8], chunk[9]]) & 0x3fff);
                if !dimensions_allowed(w, h, remaining) {
                    return false;
                }
                frame = Some((w, h));
            }
            b"VP8L" => {
                if frame.is_some() || chunk.len() < 5 || chunk[0] != 0x2f || chunk[4] & 0xe0 != 0 {
                    return false;
                }
                let bits = u32::from_le_bytes(chunk[1..5].try_into().expect("checked VP8L header"));
                let w = 1 + (bits & 0x3fff);
                let h = 1 + ((bits >> 14) & 0x3fff);
                if !dimensions_allowed(w, h, remaining) {
                    return false;
                }
                frame = Some((w, h));
            }
            b"ANIM" | b"ANMF" => return false,
            _ => {}
        }
    }
    frame.is_some() && canvas.is_none_or(|canvas| Some(canvas) == frame)
}
fn decode(url: &str, remaining: u64) -> Result<Pixels, String> {
    let rgba = decode_private_rgba(url, remaining)?;
    Ok(Pixels::from_rgba(
        rgba.width(),
        rgba.height(),
        rgba.into_raw(),
    ))
}

/// Shared bounded private still-raster decoder; callers supply exact accepted sources.
pub(crate) fn decode_private_rgba(url: &str, remaining: u64) -> Result<image::RgbaImage, String> {
    let (header, encoded) = url.split_once(',').ok_or("Invalid private raster.")?;
    let format = match header {
        "data:image/png;base64" => ImageFormat::Png,
        "data:image/jpeg;base64" => ImageFormat::Jpeg,
        "data:image/webp;base64" => ImageFormat::WebP,
        _ => return Err("Private note preview supports only embedded PNG/JPEG/WebP.".into()),
    };
    if encoded.is_empty() || encoded.len() > 4 * MAX_IMAGE_BYTES.div_ceil(3) {
        return Err("Private note image exceeds size budget.".into());
    }
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| "Invalid private note raster encoding.")?;
    if bytes.is_empty()
        || bytes.len() > MAX_IMAGE_BYTES
        || image::guess_format(&bytes).ok() != Some(format)
    {
        return Err("Private note raster format or size is invalid.".into());
    }
    if format == ImageFormat::WebP && !preflight_webp(&bytes, remaining) {
        return Err("Private note WebP container or dimensions rejected.".into());
    }
    let cursor = Cursor::new(&bytes);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC);
    let bad = |_| "Private note image could not be decoded.".to_owned();
    let mut decoder: Box<dyn ImageDecoder> = match format {
        ImageFormat::Png => {
            let d = PngDecoder::with_limits(cursor, limits.clone()).map_err(bad)?;
            if d.is_apng().map_err(bad)? {
                return Err("Animated private note image unsupported.".into());
            }
            Box::new(d)
        }
        ImageFormat::Jpeg => Box::new(JpegDecoder::new(cursor).map_err(bad)?),
        ImageFormat::WebP => {
            let d = WebPDecoder::new(cursor).map_err(bad)?;
            if d.has_animation() {
                return Err("Animated private note image unsupported.".into());
            }
            Box::new(d)
        }
        _ => return Err("Unsupported private note raster.".into()),
    };
    decoder.set_limits(limits).map_err(bad)?;
    let (w, h) = decoder.dimensions();
    if !dimensions_allowed(w, h, remaining) || decoder.total_bytes() > MAX_DECODE_ALLOC {
        return Err("Private note image dimensions exceed preview budget.".into());
    }
    let orientation = decoder.orientation().map_err(bad)?;
    let mut raster = DynamicImage::from_decoder(decoder).map_err(bad)?;
    if raster.width() != w || raster.height() != h {
        return Err("Private note raster dimensions changed.".into());
    }
    raster.apply_orientation(orientation);
    let rgba = raster.into_rgba8();
    let (w, h) = rgba.dimensions();
    if !dimensions_allowed(w, h, remaining) {
        return Err("Private note raster orientation exceeds budget.".into());
    }
    Ok(rgba)
}

/// GM-only image element for the matching descriptor. Captions/unknown
/// children are still rendered by the owning note view; this helper doesn't
/// flatten or replace them. Bounded layout preserves intrinsic aspect.
pub(crate) fn image_view(
    cache: &PrivateNoteImages,
    scope: &Scope,
    path: &NotePath,
    source: ImageSource<'_>,
    width: Option<DisplayWidth>,
    alt: Option<&str>,
    key: &str,
) -> El {
    let label = alt
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(160).collect::<String>());
    if let Some(pixels) = cache.get(scope, path, source) {
        let (w, h) = pixels.size();
        let aspect = w as f32 / h as f32;
        let max_w = 700f32.min(420. * aspect);
        let mut image = el()
            .key(key)
            .pixels(pixels)
            .aspect_ratio(aspect)
            .max_w(max_w)
            .max_h(420.);
        image = match width {
            Some(DisplayWidth::Pixels(p)) => image.w((p as f32).clamp(1., max_w)),
            Some(DisplayWidth::Percent(p)) => image.w_frac((p as f32 / 100.).clamp(0.01, 1.)),
            None => image.w((w as f32).min(max_w)),
        };
        col().min_w(0.).w_full().child(image)
    } else {
        let status = match source {
            ImageSource::EmbeddedRaster(_) => "Private image preview unavailable",
            ImageSource::ManagedAsset(_) => "Managed image awaiting verified host content",
            ImageSource::Unsupported => "Unsupported image retained unchanged",
        };
        let message = match label {
            Some(label) => format!("{status}\n{label}"),
            None => status.into(),
        };
        col()
            .min_w(0.)
            .w_full()
            .min_h(54.)
            .padding(5.)
            .child(text(message).wrap())
            .key(format!("{key}-placeholder"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note_image_authoring::SessionField;
    use serde_json::json;

    fn scope() -> Scope {
        Scope {
            host_generation: 1,
            campaign_id: "campaign".into(),
            path: Some("/tmp/synthetic.campaign".into()),
            revision: 7,
            owner: Owner::Npc {
                record_id: "npc".into(),
            },
            editor_epoch: 2,
            structure_epoch: 3,
        }
    }
    fn data(format: ImageFormat, w: u32, h: u32, pixel: [u8; 4]) -> String {
        let image =
            DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(w, h, image::Rgba(pixel)));
        let mut cursor = Cursor::new(Vec::new());
        image.write_to(&mut cursor, format).unwrap();
        let mime = match format {
            ImageFormat::Png => "png",
            ImageFormat::WebP => "webp",
            ImageFormat::Jpeg => "jpeg",
            _ => panic!(),
        };
        format!(
            "data:image/{mime};base64,{}",
            STANDARD.encode(cursor.into_inner())
        )
    }
    fn image_node(url: &str) -> Value {
        json!({"type":"img","url":url,"caption":[{"text":"PRIVATE caption"}],"children":[{"text":""}],"future":{"opaque":true}})
    }
    fn doc(value: Value) -> Arc<RichNoteDocument> {
        Arc::new(RichNoteDocument::from_value(value).unwrap())
    }
    #[test]
    fn exact_supported_descriptors_only_no_opaque_or_external_resolution() {
        let url = data(ImageFormat::Png, 4, 3, [100, 20, 30, 255]);
        let other = data(ImageFormat::WebP, 2, 5, [10, 80, 90, 255]);
        let managed = format!("assets/{}.png", "a".repeat(64));
        let raw = json!([
            image_node(&url),
            {"type":"custom","children":[image_node(&other)]},
            {"type":"column_group","children":[{"type":"column","children":[image_node(&other)]}]},
            image_node("https://example.invalid/private.png"),
            image_node(&managed),
            image_node("file:///tmp/synthetic.png"),
            image_node("data:image/png;base64,broken"),
        ]);
        let doc = doc(raw.clone());
        let scope = scope();
        let cache = PrivateNoteImages::prepare(vec![Request::new(scope.clone(), Arc::clone(&doc))])
            .unwrap();
        assert_eq!(doc.as_value(), &raw);
        assert_eq!(
            cache
                .get(
                    &scope,
                    &NotePath::root(0),
                    ImageSource::EmbeddedRaster(&url)
                )
                .unwrap()
                .size(),
            (4, 3)
        );
        assert_eq!(
            cache
                .get(
                    &scope,
                    &NotePath::root(2).child(0).child(0),
                    ImageSource::EmbeddedRaster(&other)
                )
                .unwrap()
                .size(),
            (2, 5)
        );
        for path in [
            NotePath::root(1).child(0),
            NotePath::root(0).caption(0),
            NotePath::root(3),
            NotePath::root(5),
            NotePath::root(6),
        ] {
            assert!(
                cache
                    .get(&scope, &path, ImageSource::EmbeddedRaster(&other))
                    .is_none()
            );
        }
        assert!(
            cache
                .get(
                    &scope,
                    &NotePath::root(4),
                    ImageSource::ManagedAsset(&managed)
                )
                .is_none()
        );
        assert!(
            cache
                .get(
                    &scope,
                    &NotePath::root(0),
                    ImageSource::EmbeddedRaster(&other)
                )
                .is_none()
        );
        let mut stale = scope.clone();
        stale.structure_epoch += 1;
        assert!(
            cache
                .get(
                    &stale,
                    &NotePath::root(0),
                    ImageSource::EmbeddedRaster(&url)
                )
                .is_none()
        );
        stale = scope.clone();
        stale.path = Some("/different.campaign".into());
        assert!(
            cache
                .get(
                    &stale,
                    &NotePath::root(0),
                    ImageSource::EmbeddedRaster(&url)
                )
                .is_none()
        );
        stale = scope.clone();
        stale.host_generation += 1;
        assert!(
            cache
                .get(
                    &stale,
                    &NotePath::root(0),
                    ImageSource::EmbeddedRaster(&url)
                )
                .is_none()
        );
    }
    #[test]
    fn shared_budgets_and_owner_field_guards() {
        let url = data(ImageFormat::Png, 3, 3, [1, 2, 3, 255]);
        let mut a = scope();
        a.owner = Owner::Session {
            record_id: "session".into(),
            field: SessionField::Prep,
        };
        let mut b = a.clone();
        b.owner = Owner::Session {
            record_id: "session".into(),
            field: SessionField::Summary,
        };
        let first = doc(Value::Array((0..31).map(|_| image_node(&url)).collect()));
        let second = doc(json!([image_node(&url), image_node(&url)]));
        let cache = PrivateNoteImages::prepare(vec![
            Request::new(a.clone(), Arc::clone(&first)),
            Request::new(b.clone(), Arc::clone(&second)),
        ])
        .unwrap();
        assert!(
            cache
                .get(&b, &NotePath::root(0), ImageSource::EmbeddedRaster(&url))
                .is_some()
        );
        assert!(
            cache
                .get(&b, &NotePath::root(1), ImageSource::EmbeddedRaster(&url))
                .is_none()
        );
        assert!(
            PrivateNoteImages::prepare(vec![
                Request::new(a.clone(), Arc::clone(&first)),
                Request::new(a, Arc::clone(&second))
            ])
            .is_err()
        );
        assert!(
            PrivateNoteImages::prepare(vec![
                Request::new(scope(), Arc::clone(&first)),
                Request::new(b, second)
            ])
            .is_err()
        );
        let big = data(ImageFormat::Png, 2000, 2000, [1, 2, 3, 255]);
        assert!(decode(&big, 3_999_999).is_err());
        assert_eq!(decode(&big, 4_000_000).unwrap().size(), (2000, 2000));
    }
    #[test]
    fn selected_beat_private_cache_shares_session_budget_but_not_identity() {
        let url = data(ImageFormat::Png, 3, 3, [1, 2, 3, 255]);
        let image = doc(json!([image_node(&url)]));
        let mut beat = scope();
        beat.owner = Owner::SessionBeat {
            record_id: "session".into(),
            beat_id: " exact ".into(),
            selection_epoch: 2,
        };
        let mut requests = vec![];
        for field in [
            SessionField::WhereLeftOff,
            SessionField::Prep,
            SessionField::Happened,
            SessionField::Summary,
        ] {
            let mut session = beat.clone();
            session.owner = Owner::Session {
                record_id: "session".into(),
                field,
            };
            requests.push(Request::new(session, Arc::clone(&image)));
        }
        requests.push(Request::new(beat.clone(), Arc::clone(&image)));
        let cache = PrivateNoteImages::prepare(requests).unwrap();
        let get = |scope: &Scope| {
            cache
                .get(scope, &NotePath::root(0), ImageSource::EmbeddedRaster(&url))
                .is_some()
        };
        assert!(get(&beat));
        for owner in [
            Owner::SessionBeat {
                record_id: "session".into(),
                beat_id: "exact".into(),
                selection_epoch: 2,
            },
            Owner::SessionBeat {
                record_id: "other".into(),
                beat_id: " exact ".into(),
                selection_epoch: 2,
            },
            Owner::SessionBeat {
                record_id: "session".into(),
                beat_id: " exact ".into(),
                selection_epoch: 3,
            },
        ] {
            let mut stale = beat.clone();
            stale.owner = owner;
            assert!(!get(&stale));
            assert!(
                PrivateNoteImages::prepare(vec![
                    Request::new(beat.clone(), Arc::clone(&image)),
                    Request::new(stale, Arc::clone(&image))
                ])
                .is_err()
            );
        }
    }

    #[test]
    fn malformed_riff_and_other_decoders_fail_closed() {
        let png = data(ImageFormat::Png, 2, 3, [1, 2, 3, 255]);
        assert!(decode(&png.replace("image/png", "image/jpeg"), MAX_TOTAL_PIXELS).is_err());
        let webp = data(ImageFormat::WebP, 4, 3, [8, 9, 10, 255]);
        assert_eq!(decode(&webp, MAX_TOTAL_PIXELS).unwrap().size(), (4, 3));
        let encoded = webp.split_once(',').unwrap().1;
        let mut bytes = STANDARD.decode(encoded).unwrap();
        bytes.pop();
        let truncated = format!("data:image/webp;base64,{}", STANDARD.encode(&bytes));
        assert!(decode(&truncated, MAX_TOTAL_PIXELS).is_err());
        let mut bytes = STANDARD.decode(encoded).unwrap();
        bytes[..4].copy_from_slice(b"FAKE");
        assert!(
            decode(
                &format!("data:image/webp;base64,{}", STANDARD.encode(&bytes)),
                MAX_TOTAL_PIXELS
            )
            .is_err()
        );
        let jpeg = data(ImageFormat::Jpeg, 4, 3, [8, 9, 10, 255]);
        assert_eq!(decode(&jpeg, MAX_TOTAL_PIXELS).unwrap().size(), (4, 3));
    }
    #[test]
    fn actual_rune_image_mount_and_stale_placeholder() {
        struct Fixture {
            cache: PrivateNoteImages,
            scope: Scope,
            url: String,
        }
        fn view(f: &Fixture, _: &mut rune::Cx<Fixture>) -> El {
            image_view(
                &f.cache,
                &f.scope,
                &NotePath::root(0),
                ImageSource::EmbeddedRaster(&f.url),
                Some(DisplayWidth::Percent(50.)),
                Some("Sketch"),
                "note-raster",
            )
        }
        let url = data(ImageFormat::Png, 60, 30, [5, 170, 240, 255]);
        let scope = scope();
        let cache = PrivateNoteImages::prepare(vec![Request::new(
            scope.clone(),
            doc(json!([image_node(&url)])),
        )])
        .unwrap();
        let mut rt = rune::Runtime::new(
            Fixture { cache, scope, url },
            view,
            (400., 300.),
            rune::Env::new(true, 1.),
        );
        for _ in 0..20 {
            rt.frame(1. / 60.);
        }
        assert!(rt.find("note-raster").is_some());
        let painted = rt.capture_subtree_pixels("note-raster").unwrap();
        assert_eq!(painted.size(), (200, 100));
        let pixels = painted.rgba();
        let center = (50 * 200 + 100) * 4;
        assert_eq!(&pixels[center..center + 4], &[5, 170, 240, 255]);
        rt.update(|f, _tx| {
            f.scope.editor_epoch += 1;
        });
        for _ in 0..20 {
            rt.frame(1. / 60.);
        }
        assert!(rt.find("note-raster-placeholder").is_some());
    }
    /// Real headless package roundtrip. The core is the managed resolver:
    /// never ask the UI renderer to traverse the saved package itself.
    #[test]
    fn real_package_managed_hash_hydrates_before_private_render() {
        use sha2::{Digest, Sha256};
        use std::{
            io::{BufRead, BufReader, Write},
            process::{Command, Stdio},
        };
        let host = std::env::var_os("CAMPAIGN_HOST")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/campaign")
            });
        let root = tempfile::tempdir().unwrap();
        let package = root.path().join("private-note.campaign");
        let url = data(ImageFormat::Png, 12, 6, [10, 120, 220, 255]);
        let raw = json!([image_node(&url)]);
        fn session(
            host: &std::path::Path,
        ) -> (
            std::process::Child,
            std::process::ChildStdin,
            BufReader<std::process::ChildStdout>,
        ) {
            let mut child = Command::new(host)
                .arg("serve")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .expect("build campaign host or set CAMPAIGN_HOST");
            let input = child.stdin.take().unwrap();
            let output = BufReader::new(child.stdout.take().unwrap());
            (child, input, output)
        }
        fn call(
            input: &mut impl Write,
            output: &mut impl BufRead,
            id: u64,
            method: &str,
            params: Value,
        ) -> Value {
            writeln!(
                input,
                "{}",
                json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
            )
            .unwrap();
            input.flush().unwrap();
            let mut line = String::new();
            output.read_line(&mut line).unwrap();
            let row: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(row["id"], id);
            assert!(row.get("result").is_some(), "{method}: {row}");
            row["result"].clone()
        }
        let (mut child, mut input, mut output) = session(&host);
        let c = call(
            &mut input,
            &mut output,
            1,
            "campaign.new",
            json!({"name":"Synthetic note raster","expectedRevision":0}),
        );
        let n = call(
            &mut input,
            &mut output,
            2,
            "npc.create",
            json!({"name":"Guide","expectedRevision":c["revision"]}),
        );
        let npc_id = n["npc"]["id"].as_str().unwrap().to_owned();
        let u = call(
            &mut input,
            &mut output,
            3,
            "npc.update",
            json!({"npcId":npc_id,"notes":raw,"expectedRevision":n["revision"]}),
        );
        let save = call(
            &mut input,
            &mut output,
            4,
            "campaign.save",
            json!({"path":package,"expectedRevision":u["revision"]}),
        );
        drop(input);
        assert!(child.wait().unwrap().success());
        assert_eq!(save["path"], json!(package.canonicalize().unwrap()));
        let bytes = STANDARD.decode(url.split_once(',').unwrap().1).unwrap();
        let asset = package
            .join("assets")
            .join(format!("{:x}.png", Sha256::digest(&bytes)));
        assert_eq!(std::fs::read(asset).unwrap(), bytes);
        let (mut child, mut input, mut output) = session(&host);
        let opened = call(
            &mut input,
            &mut output,
            1,
            "campaign.open",
            json!({"path":package,"expectedRevision":0}),
        );
        let n = call(
            &mut input,
            &mut output,
            2,
            "npc.get",
            json!({"npcId":npc_id}),
        );
        assert_eq!(n["npc"]["notes"], raw);
        let public = call(
            &mut input,
            &mut output,
            3,
            "presentation.npc",
            json!({"npcId":npc_id}),
        );
        assert!(!public.to_string().contains("PRIVATE") && !public.to_string().contains(&url));
        let live = call(&mut input, &mut output, 4, "presentation.live", json!({}));
        assert!(live.is_null());
        drop(input);
        assert!(child.wait().unwrap().success());
        let scope = Scope {
            host_generation: 1,
            campaign_id: opened["campaign"]["id"].as_str().unwrap().into(),
            path: Some(package),
            revision: n["revision"].as_u64().unwrap(),
            owner: Owner::Npc { record_id: npc_id },
            editor_epoch: 1,
            structure_epoch: 1,
        };
        let cache = PrivateNoteImages::prepare(vec![Request::new(
            scope.clone(),
            doc(n["npc"]["notes"].clone()),
        )])
        .unwrap();
        assert_eq!(
            cache
                .get(
                    &scope,
                    &NotePath::root(0),
                    ImageSource::EmbeddedRaster(&url)
                )
                .unwrap()
                .size(),
            (12, 6)
        );
    }
}
