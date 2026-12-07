//! Bounded public-only raster preparation. Called on the host worker, not
//! the Rune view thread. No filesystem, external URL or GM record lookup.

use crate::{
    client::{PublicBaseFrame, PublicFrame},
    player_layers_view::{PresenceEntry, Spotlight},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{
    DynamicImage, ImageDecoder, ImageFormat, Limits,
    codecs::{jpeg::JpegDecoder, png::PngDecoder, webp::WebPDecoder},
    metadata::Orientation,
};
use rune::Pixels;
use std::{collections::HashMap, io::Cursor, sync::Arc};

const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_ENCODED_BYTES: usize = 24 * 1024 * 1024;
const MAX_IMAGE_DIMENSION: u32 = 4096;
const MAX_IMAGE_PIXELS: u64 = 4_000_000;
const MAX_TOTAL_PIXELS: u64 = 16_000_000;
const MAX_SLOTS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ImageSlot {
    BaseCard,
    Directory(usize),
    Spotlight,
    Presence(usize),
}

#[derive(Clone)]
struct Cached {
    url: Arc<str>,
    pixels: Pixels,
}

/// Logical slots correspond only to the exact public frame passed to
/// update(). Failed/missing/over-budget images are absent, never stale.
#[derive(Clone, Default)]
pub(crate) struct PublicCardImages {
    entries: HashMap<ImageSlot, Cached>,
}

impl PublicCardImages {
    pub(crate) fn get(&self, slot: ImageSlot) -> Option<&Pixels> {
        self.entries.get(&slot).map(|image| &image.pixels)
    }

    pub(crate) fn update(&mut self, frame: &PublicFrame) {
        let mut next = Self::default();
        let mut remaining_encoded = MAX_ENCODED_BYTES;
        let mut remaining_pixels = MAX_TOTAL_PIXELS;
        let mut attempts = 0;
        let mut add = |slot, url: &str| {
            if attempts >= MAX_SLOTS || url.len() > remaining_encoded {
                return;
            }
            attempts += 1;
            remaining_encoded -= url.len();
            let reused = self
                .entries
                .get(&slot)
                .filter(|old| old.url.as_ref() == url)
                .or_else(|| next.entries.values().find(|old| old.url.as_ref() == url))
                .cloned();
            let cached = if let Some(cached) = reused {
                cached
            } else {
                let Ok(pixels) = decode_public_card(url, remaining_pixels) else {
                    return;
                };
                Cached {
                    url: Arc::from(url),
                    pixels,
                }
            };
            let (w, h) = cached.pixels.size();
            let area = u64::from(w) * u64::from(h);
            if area > remaining_pixels {
                return;
            }
            remaining_pixels -= area;
            next.entries.insert(slot, cached);
        };
        // Prioritize independent overlays before a potentially long base
        // directory. Every omitted raster has an explicit placeholder.
        if let PublicFrame::Composition(composition) = frame {
            if let Some(spotlight) = &composition.spotlight {
                let url = match spotlight {
                    Spotlight::Npc { portrait_url, .. } => portrait_url.as_deref(),
                    Spotlight::Location { image_url, .. }
                    | Spotlight::Faction { image_url, .. } => image_url.as_deref(),
                    Spotlight::Image { image_url, .. } => Some(image_url.as_str()),
                    Spotlight::Item { .. } | Spotlight::Thread { .. } => None,
                };
                if let Some(url) = url {
                    add(ImageSlot::Spotlight, url);
                }
            }
            if let Some(presence) = &composition.presence {
                for (index, entry) in presence.entries.iter().enumerate() {
                    if let PresenceEntry::Public {
                        portrait_url: Some(url),
                        ..
                    } = entry
                    {
                        add(ImageSlot::Presence(index), url);
                    }
                }
            }
        }
        match frame.base() {
            PublicBaseFrame::Npc {
                portrait_url: Some(url),
                ..
            }
            | PublicBaseFrame::Location {
                image_url: Some(url),
                ..
            }
            | PublicBaseFrame::Faction {
                image_url: Some(url),
                ..
            } => add(ImageSlot::BaseCard, url),
            PublicBaseFrame::Directory { entries, .. } => {
                // The same bounded mounted directory slice is used by the
                // view. No need to prepare undisplayed entries.
                for (index, entry) in entries.iter().take(MAX_SLOTS).enumerate() {
                    if let Some(url) = &entry.image_url {
                        add(ImageSlot::Directory(index), url);
                    }
                }
            }
            _ => {}
        }
        *self = next;
    }
}

/// Enforce physical RIFF chunk framing before the image library reads any
/// WebP metadata. Decoder allocation limits do not cover every chunk read.
fn bounded_webp_container(bytes: &[u8]) -> bool {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return false;
    }
    let declared = u32::from_le_bytes(bytes[4..8].try_into().expect("checked header")) as usize;
    if declared.checked_add(8) != Some(bytes.len()) {
        return false;
    }
    let mut offset = 12usize;
    let mut chunks = 0;
    while offset < bytes.len() {
        let Some(header_end) = offset.checked_add(8) else {
            return false;
        };
        if header_end > bytes.len() || chunks >= 1024 {
            return false;
        }
        let size = u32::from_le_bytes(
            bytes[offset + 4..header_end]
                .try_into()
                .expect("checked chunk header"),
        ) as usize;
        let Some(end) = header_end
            .checked_add(size)
            .and_then(|end| end.checked_add(size % 2))
        else {
            return false;
        };
        if end > bytes.len() {
            return false;
        }
        offset = end;
        chunks += 1;
    }
    offset == bytes.len() && chunks != 0
}

pub(crate) fn decode_public_card(url: &str, remaining_pixels: u64) -> Result<Pixels, String> {
    let (header, encoded) = url.split_once(',').ok_or("Invalid public raster.")?;
    let format = match header {
        "data:image/png;base64" => ImageFormat::Png,
        "data:image/jpeg;base64" => ImageFormat::Jpeg,
        "data:image/webp;base64" => ImageFormat::WebP,
        _ => return Err("Only embedded public raster data is supported.".into()),
    };
    if encoded.is_empty() || encoded.len() > 4 * MAX_IMAGE_BYTES.div_ceil(3) {
        return Err("Public raster exceeds supported size.".into());
    }
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| "Invalid public raster encoding.")?;
    if bytes.is_empty()
        || bytes.len() > MAX_IMAGE_BYTES
        || image::guess_format(&bytes).ok() != Some(format)
    {
        return Err("Public raster format or size is invalid.".into());
    }
    if format == ImageFormat::WebP && !bounded_webp_container(&bytes) {
        return Err("Public WebP container framing is invalid.".into());
    }
    let cursor = Cursor::new(&bytes);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(32 * 1024 * 1024);
    let bad = |_| "Public raster could not be decoded.".to_owned();
    let mut decoder: Box<dyn ImageDecoder> = match format {
        ImageFormat::Png => {
            let d = PngDecoder::with_limits(cursor, limits.clone()).map_err(bad)?;
            if d.is_apng().map_err(bad)? {
                return Err("Animated public raster unsupported.".into());
            }
            Box::new(d)
        }
        ImageFormat::Jpeg => Box::new(JpegDecoder::new(cursor).map_err(bad)?),
        ImageFormat::WebP => {
            let d = WebPDecoder::new(cursor).map_err(bad)?;
            if d.has_animation() {
                return Err("Animated public raster unsupported.".into());
            }
            Box::new(d)
        }
        _ => return Err("Unsupported public raster.".into()),
    };
    decoder.set_limits(limits).map_err(bad)?;
    let (w, h) = decoder.dimensions();
    let area = u64::from(w) * u64::from(h);
    if w == 0
        || h == 0
        || w > MAX_IMAGE_DIMENSION
        || h > MAX_IMAGE_DIMENSION
        || area > MAX_IMAGE_PIXELS.min(remaining_pixels)
        || decoder.total_bytes() > 32 * 1024 * 1024
    {
        return Err("Public raster dimensions exceed display budget.".into());
    }
    if decoder.orientation().map_err(bad)? != Orientation::NoTransforms {
        return Err("Unnormalized public raster orientation.".into());
    }
    let rgba = DynamicImage::from_decoder(decoder)
        .map_err(bad)?
        .into_rgba8();
    if rgba.dimensions() != (w, h) {
        return Err("Public raster dimensions changed.".into());
    }
    Ok(Pixels::from_rgba(w, h, rgba.into_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn png() -> String {
        let image = image::RgbaImage::from_pixel(2, 3, image::Rgba([10, 80, 120, 255]));
        let mut data = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(image)
            .write_to(&mut data, ImageFormat::Png)
            .unwrap();
        format!(
            "data:image/png;base64,{}",
            STANDARD.encode(data.into_inner())
        )
    }
    #[test]
    fn only_public_embedded_rasters_and_current_slots_are_prepared() {
        let url = png();
        let mut frame: PublicFrame = serde_json::from_value(json!({
            "kind":"composition",
            "base":{"kind":"directory","directoryKind":"characters","entries":[
                {"name":"Guide","description":"","imageUrl":url},
                {"name":"Bad","description":"","imageUrl":"assets/hidden.png"}
            ]},
            "spotlight":{"kind":"npc","name":"Guide","description":"","portraitUrl":url},
            "presence":{"placement":"left","entries":[
                {"identity":"unknown","label":"Unknown","speaking":true},
                {"identity":"public","name":"Guide","speaking":false,"portraitUrl":url}
            ]},"hint":null
        }))
        .unwrap();
        let mut cache = PublicCardImages::default();
        cache.update(&frame);
        assert_eq!(cache.get(ImageSlot::Directory(0)).unwrap().size(), (2, 3));
        assert!(cache.get(ImageSlot::Directory(1)).is_none());
        assert!(cache.get(ImageSlot::Presence(0)).is_none());
        assert!(cache.get(ImageSlot::Presence(1)).is_some());
        assert!(cache.get(ImageSlot::Spotlight).is_some());
        let PublicFrame::Composition(composition) = &mut frame else {
            panic!()
        };
        composition.spotlight = None;
        composition.presence = None;
        if let PublicBaseFrame::Directory { entries, .. } = &mut composition.base {
            entries[0].image_url = Some("https://example.invalid/private.png".into());
        }
        cache.update(&frame);
        assert!(cache.entries.is_empty(), "no stale raster or URL retrieval");
        assert!(decode_public_card(&url, 5).is_err());
    }
    #[test]
    fn malformed_webp_framing_is_rejected_before_decoder() {
        let image = image::RgbaImage::from_pixel(2, 3, image::Rgba([10, 80, 120, 255]));
        let mut data = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(image)
            .write_to(&mut data, ImageFormat::WebP)
            .unwrap();
        let valid = data.into_inner();
        assert!(bounded_webp_container(&valid));
        let mut truncated = valid.clone();
        truncated.pop();
        assert!(!bounded_webp_container(&truncated));
        let url = format!("data:image/webp;base64,{}", STANDARD.encode(&truncated));
        assert!(decode_public_card(&url, MAX_TOTAL_PIXELS).is_err());

        // A complete RIFF byte count is not sufficient if the final chunk
        // itself is incomplete. Exercise the independent chunk bound too.
        let declared = u32::try_from(truncated.len() - 8).unwrap();
        truncated[4..8].copy_from_slice(&declared.to_le_bytes());
        assert!(!bounded_webp_container(&truncated));
        let url = format!("data:image/webp;base64,{}", STANDARD.encode(truncated));
        assert!(decode_public_card(&url, MAX_TOTAL_PIXELS).is_err());
    }
}
