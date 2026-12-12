//! Typed GM map wire records and raster decoding. The player renderer uses the
//! distinct PublicFrame map shape and never reads a campaign asset path.

use crate::{
    client::{PublicBaseFrame, PublicFrame, PublicMarker},
    map_canvas::{Anchor, AnchorKey, AnchorKind, BackendPreview, Camera, MapCanvas, Point, Scene},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{
    DynamicImage, ImageDecoder, ImageFormat, Limits,
    codecs::{jpeg::JpegDecoder, png::PngDecoder, webp::WebPDecoder},
    metadata::Orientation,
};
use rune::{Pixels, TextEdit};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Cursor, Read},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_DIMENSION: u32 = 16_383;
const MAX_PIXELS: u64 = 40_000_000;

#[derive(Debug, Clone, Deserialize)]
pub struct MapSummary {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Deserialize)]
pub struct MapList {
    pub revision: u64,
    pub maps: Vec<MapSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RasterImage {
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MapPin {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub label: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkerVisibility {
    pub visible: bool,
    pub public_label: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapVisibility {
    #[serde(default)]
    pub pins: BTreeMap<String, MarkerVisibility>,
    #[serde(default)]
    pub tokens: BTreeMap<String, MarkerVisibility>,
    #[serde(default)]
    pub party_visible: bool,
    pub public_title: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapRecord {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub image: RasterImage,
    pub width: u32,
    pub height: u32,
    pub pins: Vec<MapPin>,
    pub party: Option<Point>,
    #[serde(default)]
    pub visibility: MapVisibility,
}

impl MapRecord {
    pub fn size(&self) -> [u32; 2] {
        [self.width, self.height]
    }
}

#[derive(Debug)]
pub struct MapResponse {
    pub revision: u64,
    pub map: MapRecord,
    pub raw_map: serde_json::Value,
}
impl<'de> Deserialize<'de> for MapResponse {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            revision: u64,
            map: serde_json::Value,
        }
        let wire = Wire::deserialize(deserializer)?;
        let map = serde_json::from_value(wire.map.clone()).map_err(serde::de::Error::custom)?;
        Ok(Self {
            revision: wire.revision,
            map,
            raw_map: wire.map,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Token {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub name: Option<String>,
    // The existing canvas accepts only its original positional projection.
    // Inspection additionally requires the exact closed, metadata-only wire
    // identity. Unknown/older shapes retain their generic marker but cannot
    // synthesize a private source card.
    pub(crate) inspection: Option<crate::creature_catalog_view::MarkerIdentity>,
}
impl<'de> Deserialize<'de> for Token {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Position {
            id: String,
            x: f64,
            y: f64,
            name: Option<String>,
        }
        let raw = serde_json::Value::deserialize(deserializer)?;
        let position: Position =
            serde_json::from_value(raw.clone()).map_err(serde::de::Error::custom)?;
        Ok(Self {
            id: position.id,
            x: position.x,
            y: position.y,
            name: position.name,
            inspection: serde_json::from_value(raw).ok(),
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenList {
    pub revision: u64,
    pub map_id: String,
    pub tokens: Vec<Token>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Movement {
    pub revision: u64,
    pub map_id: String,
    pub token_id: String,
    pub requested_points: Vec<Point>,
    pub points: Vec<Point>,
    pub ghost: Point,
    pub total: f64,
    pub units: String,
}

#[derive(Debug, Deserialize)]
pub struct PreviewResponse {
    pub revision: u64,
    pub movement: Movement,
}

impl PreviewResponse {
    pub fn into_preview(self) -> Result<BackendPreview, String> {
        let movement = self.movement;
        if self.revision != movement.revision || !movement.total.is_finite() {
            return Err("Inconsistent movement preview response.".into());
        }
        Ok(BackendPreview {
            map_id: movement.map_id,
            token_id: movement.token_id,
            revision: movement.revision,
            requested_points: movement.requested_points,
            effective_points: movement.points,
            ghost: movement.ghost,
            measurement_label: Some(format!(
                "Verified preview · {:.1} {}",
                movement.total, movement.units
            )),
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct MoveResponse {
    pub revision: u64,
    pub moved: bool,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FogMode {
    Reveal,
    Conceal,
}

#[derive(Clone, Copy, Serialize)]
pub struct FogRect {
    pub min: Point,
    pub max: Point,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum VisibilityTarget {
    Pin { pin_id: String },
    Token { token_id: String },
    Party {},
}

impl From<&AnchorKey> for VisibilityTarget {
    fn from(key: &AnchorKey) -> Self {
        match key.kind {
            AnchorKind::Pin => Self::Pin {
                pin_id: key.id.clone(),
            },
            AnchorKind::Token => Self::Token {
                token_id: key.id.clone(),
            },
            AnchorKind::Party => Self::Party {},
        }
    }
}

static MAP_MOUNT_EPOCH: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct ActiveMap {
    pub mount_epoch: u64,
    pub tab_id: u32,
    pub layout_id: u32,
    pub record: MapRecord,
    pub raw_record: serde_json::Value,
    pub(crate) tokens: Vec<Token>,
    pub canvas: MapCanvas,
    pub image: Option<Pixels>,
    pub image_error: Option<String>,
    pub public_label: TextEdit,
    label_target: Option<AnchorKey>,
}

impl ActiveMap {
    pub fn new(
        tab_id: u32,
        layout_id: u32,
        response: MapResponse,
        tokens: TokenList,
        package: Option<&Path>,
        camera: Option<Camera>,
    ) -> Result<Self, String> {
        let scene = scene(&response, &tokens)?;
        let (image, image_error) = match decode_gm_image(&response.map, package) {
            Ok(pixels) => (Some(pixels), None),
            Err(error) => (None, Some(error)),
        };
        let mount_epoch = MAP_MOUNT_EPOCH
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |old| {
                old.checked_add(1)
            })
            .map_err(|_| "Map mount identity exhausted.")?;
        Ok(Self {
            mount_epoch,
            tab_id,
            layout_id,
            record: response.map,
            raw_record: response.raw_map,
            tokens: tokens.tokens,
            canvas: MapCanvas::new(scene, camera),
            image,
            image_error,
            public_label: TextEdit::new(""),
            label_target: None,
        })
    }

    pub fn replace(
        &mut self,
        response: MapResponse,
        tokens: TokenList,
        package: Option<&Path>,
    ) -> Result<(), String> {
        let scene = scene(&response, &tokens)?;
        if self.record.image != response.map.image
            || self.record.size() != response.map.size()
            || self.image.is_none()
        {
            let decoded = decode_gm_image(&response.map, package);
            match decoded {
                Ok(pixels) => {
                    self.image = Some(pixels);
                    self.image_error = None;
                }
                Err(error) => {
                    self.image = None;
                    self.image_error = Some(error);
                }
            }
        }
        let dirty = self.label_dirty();
        self.canvas.replace_scene(scene, None);
        self.record = response.map;
        self.raw_record = response.raw_map;
        self.tokens = tokens.tokens;
        if !dirty {
            self.refresh_label();
        }
        Ok(())
    }

    pub fn selected_key(&self) -> Option<&AnchorKey> {
        self.canvas.selected()
    }

    pub fn selected_label(&self) -> Option<&str> {
        let key = self.selected_key()?;
        self.canvas
            .scene()
            .anchors()
            .iter()
            .find(|anchor| &anchor.key == key)
            .map(|anchor| anchor.label.as_str())
    }

    pub fn selected_visibility(&self) -> Option<(bool, Option<&str>)> {
        self.visibility_for(self.selected_key()?)
    }
    fn visibility_for(&self, key: &AnchorKey) -> Option<(bool, Option<&str>)> {
        let entries = match key.kind {
            AnchorKind::Pin => &self.record.visibility.pins,
            AnchorKind::Token => &self.record.visibility.tokens,
            AnchorKind::Party => return Some((self.record.visibility.party_visible, None)),
        };
        Some(entries.get(&key.id).map_or((false, None), |entry| {
            (entry.visible, entry.public_label.as_deref())
        }))
    }

    pub fn label_dirty(&self) -> bool {
        self.label_target.as_ref().is_some_and(|key| {
            self.public_label.text
                != self
                    .visibility_for(key)
                    .and_then(|(_, label)| label)
                    .unwrap_or("")
        })
    }

    pub fn refresh_label(&mut self) {
        self.label_target = self.selected_key().cloned();
        self.public_label = TextEdit::new(
            self.selected_visibility()
                .and_then(|(_, label)| label)
                .unwrap_or("")
                .to_owned(),
        );
    }
}

fn scene(response: &MapResponse, tokens: &TokenList) -> Result<Scene, String> {
    let map = &response.map;
    if tokens.map_id != map.id || tokens.revision != response.revision {
        return Err("Map and token list revisions do not agree.".into());
    }
    let mut anchors = Vec::new();
    for pin in &map.pins {
        anchors.push(Anchor {
            key: AnchorKey {
                kind: AnchorKind::Pin,
                id: pin.id.clone(),
            },
            point: Point::new(pin.x, pin.y),
            label: pin.label.clone(),
            draggable: true,
        });
    }
    if let Some(point) = map.party {
        anchors.push(Anchor {
            key: AnchorKey {
                kind: AnchorKind::Party,
                id: "party".into(),
            },
            point,
            label: "Party".into(),
            draggable: true,
        });
    }
    for token in &tokens.tokens {
        anchors.push(Anchor {
            key: AnchorKey {
                kind: AnchorKind::Token,
                id: token.id.clone(),
            },
            point: Point::new(token.x, token.y),
            label: token
                .name
                .clone()
                .unwrap_or_else(|| "Unavailable token".into()),
            draggable: true,
        });
    }
    Scene::new(map.id.clone(), response.revision, map.size(), anchors).map_err(str::to_owned)
}

fn format_for_mime(mime: &str) -> Result<ImageFormat, String> {
    match mime {
        "image/png" => Ok(ImageFormat::Png),
        "image/jpeg" => Ok(ImageFormat::Jpeg),
        "image/webp" => Ok(ImageFormat::WebP),
        _ => Err("Map raster must be a PNG, JPEG, or WebP image.".into()),
    }
}

fn decode_data_url(url: &str) -> Result<(Vec<u8>, ImageFormat), String> {
    let (header, encoded) = url.split_once(',').ok_or("Invalid raster data URL.")?;
    let mime = header
        .strip_prefix("data:")
        .and_then(|header| header.strip_suffix(";base64"))
        .ok_or("Invalid raster MIME encoding.")?;
    let format = format_for_mime(mime)?;
    if encoded.len() > MAX_IMAGE_BYTES.div_ceil(3) * 4 {
        return Err("Map raster exceeds the encoded size limit.".into());
    }
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| "Invalid map raster base64.")?;
    Ok((bytes, format))
}

fn read_asset(url: &str, package: &Path) -> Result<(Vec<u8>, ImageFormat), String> {
    let filename = url
        .strip_prefix("assets/")
        .ok_or("External map artwork URLs are unsupported.")?;
    let (hash, extension) = filename.split_once('.').ok_or("Invalid map asset path.")?;
    if hash.len() != 64
        || !hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err("Invalid map asset hash.".into());
    }
    let format = format_for_mime(match extension {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "webp" => "image/webp",
        _ => return Err("Unsupported map asset extension.".into()),
    })?;
    let root = package
        .canonicalize()
        .map_err(|_| "Campaign folder is unavailable.")?;
    let assets = root
        .join("assets")
        .canonicalize()
        .map_err(|_| "Campaign assets folder is unavailable.")?;
    let file = assets
        .join(filename)
        .canonicalize()
        .map_err(|_| "Map asset is unavailable.")?;
    if !assets.starts_with(&root) || !file.starts_with(&assets) || !file.is_file() {
        return Err("Map artwork resolves outside its campaign assets.".into());
    }
    let reader = File::open(file).map_err(|_| "Map artwork could not be opened.")?;
    let mut bytes = Vec::new();
    reader
        .take((MAX_IMAGE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "Map artwork could not be read.")?;
    if bytes.len() > MAX_IMAGE_BYTES || format!("{:x}", Sha256::digest(&bytes)) != hash {
        return Err("Map artwork hash or size does not match its asset reference.".into());
    }
    Ok((bytes, format))
}

fn decode_raster(bytes: &[u8], format: ImageFormat, expected: [u32; 2]) -> Result<Pixels, String> {
    if bytes.is_empty()
        || bytes.len() > MAX_IMAGE_BYTES
        || expected[0] == 0
        || expected[1] == 0
        || expected.iter().any(|dimension| *dimension > MAX_DIMENSION)
        || u64::from(expected[0]) * u64::from(expected[1]) > MAX_PIXELS
    {
        return Err("Map raster exceeds supported dimensions or size.".into());
    }
    if image::guess_format(bytes).ok() != Some(format) {
        return Err("Map artwork bytes do not match their MIME type.".into());
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(256 * 1024 * 1024);
    let cursor = Cursor::new(bytes);
    let bad_decode = |_| "Map artwork could not be decoded.".to_owned();
    let mut decoder: Box<dyn ImageDecoder> = match format {
        ImageFormat::Png => {
            let d = PngDecoder::with_limits(cursor, limits.clone()).map_err(bad_decode)?;
            if d.is_apng().map_err(bad_decode)? {
                return Err("Animated map artwork is unsupported.".into());
            }
            Box::new(d)
        }
        ImageFormat::Jpeg => Box::new(JpegDecoder::new(cursor).map_err(bad_decode)?),
        ImageFormat::WebP => {
            let d = WebPDecoder::new(cursor).map_err(bad_decode)?;
            if d.has_animation() {
                return Err("Animated map artwork is unsupported.".into());
            }
            Box::new(d)
        }
        _ => return Err("Unsupported map artwork.".into()),
    };
    decoder.set_limits(limits).map_err(bad_decode)?;
    let actual = decoder.dimensions();
    if actual != (expected[0], expected[1]) || decoder.total_bytes() > 256 * 1024 * 1024 {
        return Err("Map artwork dimensions do not match the normalized map geometry or exceed the allocation limit.".into());
    }
    // The core's map publication takes raw normalized coordinates. Reject
    // nonidentity orientation rather than silently remapping existing anchors.
    if decoder.orientation().map_err(bad_decode)? != Orientation::NoTransforms {
        return Err("Map artwork has rotation or reflection metadata; normalize it and remap its anchors before editing.".into());
    }
    let rgba = DynamicImage::from_decoder(decoder)
        .map_err(bad_decode)?
        .into_rgba8();
    if rgba.dimensions() != actual {
        return Err("Decoded map dimensions changed.".into());
    }
    Ok(Pixels::from_rgba(expected[0], expected[1], rgba.into_raw()))
}

pub(crate) fn decode_gm_image(map: &MapRecord, package: Option<&Path>) -> Result<Pixels, String> {
    if map.image.kind != "img" {
        return Err("Invalid map artwork node.".into());
    }
    let (bytes, format) = if map.image.url.starts_with("data:") {
        decode_data_url(&map.image.url)?
    } else {
        read_asset(
            &map.image.url,
            package.ok_or("Map asset requires a saved campaign.")?,
        )?
    };
    decode_raster(&bytes, format, map.size())
}

/// The public map contract contains a freshly encoded, lossless WebP data
/// URL only. Never accept a path, external URL, or fallback to GM artwork.
pub fn decode_public_map(url: &str, width: u32, height: u32) -> Result<Pixels, String> {
    let encoded = url
        .strip_prefix("data:image/webp;base64,")
        .ok_or("Unsupported public raster format.")?;
    // One strict checkpoint decode returns the exact verified opaque pixels.
    // Rune takes ownership of this buffer; no second base64/image decode.
    let rgba = campaign_media::decode_player_map_raster_base64(encoded, width, height)?;
    Ok(Pixels::from_rgba(width, height, rgba.into_raw()))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PublicRasterKind {
    Map,
    Scene,
}

/// Cache of strictly public raster bytes derived from a projection frame.
/// No campaign, package path or original GM artwork can enter this type.
/// Fixed decoded handles are shared only by cloning; never mutate, animate,
/// or replace their pixel data. Retain the original signature defensively to
/// avoid reusing a changed handle.
#[derive(Clone)]
pub struct PublicMapRaster {
    url: Arc<str>,
    size: [u32; 2],
    kind: PublicRasterKind,
    signature: (u64, u64),
    // Existing renderer API. These are static, validated source pixels only.
    pixels: Pixels,
}

#[derive(Clone, Copy)]
struct PublicRasterRequest<'a> {
    url: &'a str,
    size: [u32; 2],
    kind: PublicRasterKind,
}

impl PublicMapRaster {
    /// Static validated source pixels; renderer only. Rune handles are
    /// shared internally, so callers must never invoke a pixel mutator.
    pub(crate) fn pixels(&self) -> &Pixels {
        &self.pixels
    }

    fn new(request: PublicRasterRequest<'_>, pixels: Pixels) -> Self {
        Self {
            url: Arc::from(request.url),
            size: request.size,
            kind: request.kind,
            signature: pixels.signature(),
            pixels,
        }
    }

    fn matches(&self, request: PublicRasterRequest<'_>) -> bool {
        self.url.as_ref() == request.url
            && self.size == request.size
            && self.kind == request.kind
            && self.pixels.signature() == self.signature
            && self.pixels.size() == (request.size[0], request.size[1])
    }
}

fn canonical_public_text(text: &str) -> bool {
    !text.is_empty()
        && text.trim() == text
        && text.chars().count() <= 120
        && !text
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

/// Validate every frame's public metadata before consulting an existing
/// raster. Identical art does not authorize a changed title or marker.
fn public_raster_request(frame: &PublicFrame) -> Result<Option<PublicRasterRequest<'_>>, String> {
    match frame.base() {
        PublicBaseFrame::Scene {
            title,
            width,
            height,
            image_url,
        } => {
            if title
                .as_ref()
                .is_some_and(|title| title.trim().is_empty() || title.len() > 512)
            {
                return Err("Invalid public scene title.".into());
            }
            Ok(Some(PublicRasterRequest {
                url: image_url,
                size: [*width, *height],
                kind: PublicRasterKind::Scene,
            }))
        }
        PublicBaseFrame::Map {
            title,
            width,
            height,
            image_url,
            markers,
        } => {
            if !canonical_public_text(title) {
                return Err("Invalid public map title.".into());
            }
            for marker in markers {
                let (point, label) = match marker {
                    PublicMarker::Pin { x, y, label } | PublicMarker::Token { x, y, label } => {
                        (Point::new(*x, *y), label.as_deref())
                    }
                    PublicMarker::Party { x, y } => (Point::new(*x, *y), None),
                };
                if !point.in_map() || label.is_some_and(|label| !canonical_public_text(label)) {
                    return Err("Invalid public map marker.".into());
                }
            }
            Ok(Some(PublicRasterRequest {
                url: image_url,
                size: [*width, *height],
                kind: PublicRasterKind::Map,
            }))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
pub fn update_public_raster(
    cache: &mut Option<PublicMapRaster>,
    frame: &PublicFrame,
) -> Result<(), String> {
    update_public_raster_with_reuse(cache, frame, &[])
}

/// Independently validate both accepted public preview frames. Their raster
/// handles may be reused only within these static public slots; a changed
/// title or marker is still checked on every frame. Preserve both previous
/// slots as reuse candidates through a swap, but clear both on any failure.
pub(crate) fn update_public_raster_pair(
    live: &mut Option<PublicMapRaster>,
    next: &mut Option<PublicMapRaster>,
    live_frame: &PublicFrame,
    next_frame: &PublicFrame,
) -> Result<(), String> {
    let previous_live = live.clone();
    let result = (|| {
        let reuse: Vec<_> = next.as_ref().into_iter().collect();
        update_public_raster_with_reuse(live, live_frame, &reuse)?;
        let reuse: Vec<_> = live.iter().chain(previous_live.iter()).collect();
        update_public_raster_with_reuse(next, next_frame, &reuse)
    })();
    if result.is_err() {
        *live = None;
        *next = None;
    }
    result
}

/// Reuse another already validated, immutable *public* raster slot only on
/// exact URL, declared dimensions, kind, and unchanged pixel signature. This
/// does not cache any frame metadata, and introduces no global cache. Callers
/// should supply only their currently accepted slots, never GM/source art.
/// The player may use a GM Live raster candidate only after the independently
/// fetched complete player endpoint equals the accepted public Live frame.
pub fn update_public_raster_with_reuse(
    cache: &mut Option<PublicMapRaster>,
    frame: &PublicFrame,
    reuse: &[&PublicMapRaster],
) -> Result<(), String> {
    let request = match public_raster_request(frame) {
        Ok(Some(request)) => request,
        Ok(None) => {
            *cache = None;
            return Ok(());
        }
        Err(error) => {
            *cache = None;
            return Err(error);
        }
    };
    if cache.as_ref().is_some_and(|old| old.matches(request)) {
        return Ok(());
    }
    // Clear first: malformed input or failed decoding cannot retain stale art.
    *cache = None;
    if let Some(existing) = reuse.iter().find(|old| old.matches(request)) {
        *cache = Some((**existing).clone());
        return Ok(());
    }
    let [width, height] = request.size;
    let pixels = match request.kind {
        PublicRasterKind::Map => decode_public_map(request.url, width, height)?,
        PublicRasterKind::Scene => {
            let encoded = request
                .url
                .strip_prefix("data:image/webp;base64,")
                .ok_or("Unsupported public scene raster.")?;
            let prepared = campaign_media::validate_prepared_scene_base64(encoded)?;
            if prepared.data_url != request.url
                || (prepared.width, prepared.height) != (width, height)
            {
                return Err("Inconsistent public scene dimensions or bytes.".into());
            }
            let (bytes, format) = decode_data_url(request.url)?;
            decode_raster(&bytes, format, request.size)?
        }
    };
    *cache = Some(PublicMapRaster::new(request, pixels));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageEncoder;

    fn webp(alpha: u8) -> String {
        webp_rgba([20, 22, 27, alpha])
    }

    fn webp_rgba(rgba: [u8; 4]) -> String {
        let mut bytes = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
            .write_image(&rgba, 1, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
        format!("data:image/webp;base64,{}", STANDARD.encode(bytes))
    }

    fn map_frame(image_url: String) -> PublicFrame {
        PublicFrame::Base(PublicBaseFrame::Map {
            title: "Public map".into(),
            width: 1,
            height: 1,
            image_url,
            markers: vec![PublicMarker::Pin {
                x: 0.2,
                y: 0.3,
                label: Some("Landmark".into()),
            }],
        })
    }

    #[test]
    fn paired_preview_slots_reuse_both_old_handles_during_swap_and_clear_on_error() {
        let frame_a = map_frame(webp_rgba([20, 30, 40, 255]));
        let frame_b = map_frame(webp_rgba([50, 60, 70, 255]));
        let (mut live, mut next) = (None, None);
        update_public_raster_pair(&mut live, &mut next, &frame_a, &frame_a).unwrap();
        let a = live.as_ref().unwrap().pixels().signature();
        assert_eq!(next.as_ref().unwrap().pixels().signature(), a);
        update_public_raster_pair(&mut live, &mut next, &frame_a, &frame_b).unwrap();
        let b = next.as_ref().unwrap().pixels().signature();
        assert_ne!(a, b);
        update_public_raster_pair(&mut live, &mut next, &frame_b, &frame_a).unwrap();
        assert_eq!(live.as_ref().unwrap().pixels().signature(), b);
        assert_eq!(next.as_ref().unwrap().pixels().signature(), a);
        let mut invalid = frame_a;
        let PublicFrame::Base(PublicBaseFrame::Map { title, .. }) = &mut invalid else {
            unreachable!()
        };
        title.push('\n');
        assert!(update_public_raster_pair(&mut live, &mut next, &frame_b, &invalid).is_err());
        assert!(live.is_none() && next.is_none());
    }

    #[test]
    fn exact_public_raster_reuse_shares_pixels_but_validates_each_frames_metadata() {
        let mut live = None;
        let mut next = None;
        let frame = map_frame(webp(255));
        update_public_raster(&mut live, &frame).unwrap();
        let live = live.as_ref().unwrap();
        let mut changed = frame.clone();
        let PublicFrame::Base(PublicBaseFrame::Map { title, markers, .. }) = &mut changed else {
            unreachable!()
        };
        *title = "Another public title".into();
        *markers = vec![PublicMarker::Party { x: 0.8, y: 0.1 }];
        update_public_raster_with_reuse(&mut next, &changed, &[live]).unwrap();
        assert_eq!(
            next.as_ref().unwrap().pixels.signature(),
            live.pixels.signature()
        );
        assert_eq!(next.as_ref().unwrap().pixels.rgba(), vec![20, 22, 27, 255]);
        assert!(Arc::ptr_eq(&next.as_ref().unwrap().url, &live.url));
        let PublicFrame::Base(PublicBaseFrame::Map { title, .. }) = &mut changed else {
            unreachable!()
        };
        *title = "Untrusted\u{2028}title".into();
        assert!(update_public_raster_with_reuse(&mut next, &changed, &[live]).is_err());
        assert!(next.is_none());

        let mut malformed = frame.clone();
        let PublicFrame::Base(PublicBaseFrame::Map { markers, .. }) = &mut malformed else {
            unreachable!()
        };
        markers.push(PublicMarker::Token {
            x: 0.5,
            y: 0.5,
            label: Some("Private\u{2029}label".into()),
        });
        assert!(update_public_raster_with_reuse(&mut next, &malformed, &[live]).is_err());
        assert!(next.is_none());
        // A compatible candidate remains unchanged on either rejection.
        assert_eq!(live.pixels.rgba(), vec![20, 22, 27, 255]);
    }

    #[test]
    fn reuse_never_crosses_kind_size_url_or_changed_pixel_signature() {
        let url = webp(255);
        let map = map_frame(url.clone());
        let mut source = None;
        let mut destination = None;
        update_public_raster(&mut source, &map).unwrap();
        let source = source.as_ref().unwrap();
        let scene = PublicFrame::Base(PublicBaseFrame::Scene {
            title: Some("Scene".into()),
            width: 1,
            height: 1,
            image_url: url,
        });
        update_public_raster_with_reuse(&mut destination, &scene, &[source]).unwrap();
        let scene_signature = destination.as_ref().unwrap().pixels.signature();
        assert_ne!(scene_signature, source.pixels.signature());

        let mut bad_dimensions = map.clone();
        let PublicFrame::Base(PublicBaseFrame::Map { width, .. }) = &mut bad_dimensions else {
            unreachable!()
        };
        *width = 2;
        assert!(
            update_public_raster_with_reuse(&mut destination, &bad_dimensions, &[source]).is_err()
        );
        assert!(destination.is_none());

        let different = map_frame(webp_rgba([1, 2, 3, 255]));
        update_public_raster_with_reuse(&mut destination, &different, &[source]).unwrap();
        assert_ne!(
            destination.as_ref().unwrap().pixels.signature(),
            source.pixels.signature()
        );
        assert_eq!(
            destination.as_ref().unwrap().pixels.rgba(),
            vec![1, 2, 3, 255]
        );

        // Rune's handle is replaceable; an accidentally altered public slot
        // must not be reused merely because its cached URL metadata matches.
        source.pixels.set(1, 1, vec![90, 91, 92, 255]);
        update_public_raster_with_reuse(&mut destination, &map, &[source]).unwrap();
        assert_ne!(
            destination.as_ref().unwrap().pixels.signature(),
            source.pixels.signature()
        );
        assert_eq!(
            destination.as_ref().unwrap().pixels.rgba(),
            vec![20, 22, 27, 255]
        );
        update_public_raster_with_reuse(
            &mut destination,
            &PublicFrame::Base(PublicBaseFrame::Blank {}),
            &[source],
        )
        .unwrap();
        assert!(destination.is_none());
    }

    #[test]
    fn transparent_scene_candidate_cannot_satisfy_map_and_scene_titles_are_revalidated() {
        let url = webp(100);
        let scene = PublicFrame::Base(PublicBaseFrame::Scene {
            title: Some("Scene".into()),
            width: 1,
            height: 1,
            image_url: url.clone(),
        });
        let mut source = None;
        let mut destination = None;
        update_public_raster(&mut source, &scene).unwrap();
        let source = source.as_ref().unwrap();
        let invalid_map = map_frame(url);
        assert!(
            update_public_raster_with_reuse(&mut destination, &invalid_map, &[source]).is_err()
        );
        assert!(destination.is_none());
        update_public_raster_with_reuse(&mut destination, &scene, &[source]).unwrap();
        assert_eq!(
            destination.as_ref().unwrap().pixels.signature(),
            source.pixels.signature()
        );
        let mut invalid_scene = scene;
        let PublicFrame::Base(PublicBaseFrame::Scene { title, .. }) = &mut invalid_scene else {
            unreachable!()
        };
        *title = Some(" ".into());
        assert!(
            update_public_raster_with_reuse(&mut destination, &invalid_scene, &[source]).is_err()
        );
        assert!(destination.is_none());
    }

    #[test]
    fn public_scene_uses_verified_clean_raster_and_never_reuses_map_cache() {
        let mut cache = None;
        let image_url = webp(100);
        let scene = PublicFrame::Base(PublicBaseFrame::Scene {
            title: None,
            width: 1,
            height: 1,
            image_url: image_url.clone(),
        });
        update_public_raster(&mut cache, &scene).unwrap();
        assert!(cache.is_some());
        let map = PublicFrame::Base(PublicBaseFrame::Map {
            title: "Public".into(),
            width: 1,
            height: 1,
            image_url,
            markers: vec![],
        });
        assert!(update_public_raster(&mut cache, &map).is_err());
        assert!(cache.is_none());
        let invalid = PublicFrame::Base(PublicBaseFrame::Scene {
            title: None,
            width: 1,
            height: 1,
            image_url: "assets/private.webp".into(),
        });
        assert!(update_public_raster(&mut cache, &invalid).is_err());
        assert!(cache.is_none());
    }

    #[test]
    fn public_projection_rejects_paths_dimensions_and_private_marker_fields() {
        let image_url = webp(255);
        assert!(decode_public_map(&webp(100), 1, 1).is_err());
        assert!(decode_public_map("data:image/webp;base64,UklGRg==", 1, 1).is_err());
        assert!(decode_public_map(&image_url, 1, 1).is_ok());
        assert!(decode_public_map(&image_url, 2, 1).is_err());
        assert!(decode_public_map("assets/private.webp", 1, 1).is_err());
        assert!(decode_public_map("https://example.test/image.webp", 1, 1).is_err());
        assert!(
            serde_json::from_value::<PublicFrame>(serde_json::json!({
                "kind":"map","title":"Test","width":1,"height":1,"imageUrl": image_url,
                "markers":[{"kind":"token","x":0.5,"y":0.5,"label":"Scout","sourceId":"PRIVATE"}]
            }))
            .is_err()
        );
        let mut cache = None;
        let mut frame = PublicFrame::Base(PublicBaseFrame::Map {
            width: 1,
            height: 1,
            title: "Test".into(),
            image_url,
            markers: vec![PublicMarker::Token {
                x: 0.5,
                y: 0.5,
                label: Some("Scout".into()),
            }],
        });
        update_public_raster(&mut cache, &frame).unwrap();
        assert!(cache.is_some());
        let PublicFrame::Base(PublicBaseFrame::Map { markers, .. }) = &mut frame else {
            unreachable!()
        };
        markers.push(PublicMarker::Party { x: 1.1, y: 0.5 });
        assert!(update_public_raster(&mut cache, &frame).is_err());
        assert!(cache.is_none());
    }
}
