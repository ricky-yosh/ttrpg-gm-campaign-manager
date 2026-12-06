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

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Token {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub name: Option<String>,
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

#[derive(Clone)]
pub struct ActiveMap {
    pub tab_id: u32,
    pub layout_id: u32,
    pub record: MapRecord,
    pub raw_record: serde_json::Value,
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
        Ok(Self {
            tab_id,
            layout_id,
            record: response.map,
            raw_record: response.raw_map,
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

fn decode_gm_image(map: &MapRecord, package: Option<&Path>) -> Result<Pixels, String> {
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
    // Reuse the exact core checkpoint validator (clean lossless, opaque,
    // dimensions, bounded container; no ancillary metadata or animation).
    campaign_media::validate_player_map_raster_base64(encoded, width, height)?;
    let (bytes, format) = decode_data_url(url)?;
    // This currently decodes a second time to get native Pixels. Worker and
    // allocation deduplication remain a follow-up rather than loosening checks.
    decode_raster(&bytes, format, [width, height])
}

/// Cache of strictly public raster bytes derived from a projection frame.
/// No campaign, package path or original GM artwork can enter this type.
#[derive(Clone)]
pub struct PublicMapRaster {
    url: String,
    size: [u32; 2],
    scene: bool,
    pub pixels: Pixels,
}

fn canonical_public_text(text: &str) -> bool {
    !text.is_empty()
        && text.trim() == text
        && text.chars().count() <= 120
        && !text
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

pub fn update_public_raster(
    cache: &mut Option<PublicMapRaster>,
    frame: &PublicFrame,
) -> Result<(), String> {
    if let PublicBaseFrame::Scene {
        title,
        width,
        height,
        image_url,
    } = frame.base()
    {
        let size = [*width, *height];
        if title
            .as_ref()
            .is_some_and(|title| title.trim().is_empty() || title.len() > 512)
        {
            *cache = None;
            return Err("Invalid public scene title.".into());
        }
        if cache
            .as_ref()
            .is_some_and(|old| old.scene && old.url == *image_url && old.size == size)
        {
            return Ok(());
        }
        *cache = None;
        let encoded = image_url
            .strip_prefix("data:image/webp;base64,")
            .ok_or("Unsupported public scene raster.")?;
        let prepared = campaign_media::validate_prepared_scene_base64(encoded)?;
        if prepared.data_url != *image_url || (prepared.width, prepared.height) != (*width, *height)
        {
            return Err("Inconsistent public scene dimensions or bytes.".into());
        }
        let (bytes, format) = decode_data_url(image_url)?;
        let pixels = decode_raster(&bytes, format, size)?;
        *cache = Some(PublicMapRaster {
            url: image_url.clone(),
            size,
            scene: true,
            pixels,
        });
        return Ok(());
    }
    let PublicBaseFrame::Map {
        title,
        width,
        height,
        image_url,
        markers,
    } = frame.base()
    else {
        *cache = None;
        return Ok(());
    };
    if !canonical_public_text(title) {
        *cache = None;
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
            *cache = None;
            return Err("Invalid public map marker.".into());
        }
    }
    let size = [*width, *height];
    if cache
        .as_ref()
        .is_some_and(|old| !old.scene && old.url == *image_url && old.size == size)
    {
        return Ok(());
    }
    // Clear first: a failed decode must never retain a previous raster.
    *cache = None;
    let pixels = decode_public_map(image_url, *width, *height)?;
    *cache = Some(PublicMapRaster {
        url: image_url.clone(),
        size,
        scene: false,
        pixels,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageEncoder;

    fn webp(alpha: u8) -> String {
        let mut bytes = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
            .write_image(&[20, 22, 27, alpha], 1, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
        format!("data:image/webp;base64,{}", STANDARD.encode(bytes))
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
