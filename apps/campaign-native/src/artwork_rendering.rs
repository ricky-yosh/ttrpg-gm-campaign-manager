//! Focused GM dossier images, entirely separate from public card/map rasters.
//! Never resolve a URL or load a package file: only exact accepted, hydrated
//! still-image descriptors are eligible. Center crop is a display operation.
use crate::{
    artwork_editor::{Kind, Scope as PackageScope, Slot},
    note_image_rendering::decode_private_rgba,
};
use rune::{El, Pixels, col, el, text};
use serde_json::Value;
use std::sync::Arc;

const MAX_ENCODED: usize = 24 * 1024 * 1024;
const MAX_ONE_ENCODED: usize = 4 * (10usize * 1024 * 1024).div_ceil(3) + 24;
const MAX_PIXELS: u64 = 16_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Scope {
    pub package: PackageScope,
    pub kind: Kind,
    pub record_id: String,
    pub mode_epoch: u64,
    pub mount_epoch: u64,
    pub mount: (u32, u32, u32),
}

fn source(record: &Value, slot: Slot) -> Option<&str> {
    let object = record.pointer(slot.pointer())?.as_object()?;
    if object.len() != 2 || object.get("type")?.as_str()? != "img" {
        return None;
    }
    object.get("url")?.as_str()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Focal {
    pub x: f64,
    pub y: f64,
}
impl Focal {
    pub(crate) fn field(slot: Slot) -> Option<&'static str> {
        match slot {
            Slot::NpcBanner => Some("gmBannerFocal"),
            Slot::NpcPortrait => Some("gmPortraitFocal"),
            _ => None,
        }
    }
    pub(crate) fn from_record(record: &Value, slot: Slot) -> Option<Self> {
        let v = record["presentation"].get(Self::field(slot)?)?;
        let (x, y) = (v["x"].as_f64()?, v["y"].as_f64()?);
        ((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)).then_some(Self { x, y })
    }
    pub(crate) fn value(self) -> Value {
        serde_json::json!({"x":self.x,"y":self.y})
    }
}
fn crop_at(rgba: image::RgbaImage, aspect: u32, focal: Focal) -> image::RgbaImage {
    let w = rgba
        .width()
        .min(rgba.height().saturating_mul(aspect))
        .max(1);
    let h = (w / aspect).max(1).min(rgba.height());
    // Focal point is a source-space anchor, clamped to the legal crop.
    let x = ((rgba.width() as f64 * focal.x - w as f64 / 2.).round() as i64)
        .clamp(0, (rgba.width() - w) as i64) as u32;
    let y = ((rgba.height() as f64 * focal.y - h as f64 / 2.).round() as i64)
        .clamp(0, (rgba.height() - h) as i64) as u32;
    image::imageops::crop_imm(&rgba, x, y, w, h).to_image()
}

pub(crate) struct Request {
    pub scope: Scope,
    inputs: Vec<(Slot, Arc<str>, Option<Focal>)>,
}
impl Request {
    pub(crate) fn capture(scope: Scope, record: &Value) -> Self {
        let mut remaining = MAX_ENCODED;
        let mut inputs = Vec::new();
        if record["id"].as_str() == Some(&scope.record_id) {
            for &slot in scope.kind.slots() {
                if let Some(url) = source(record, slot)
                    && url.len() <= remaining.min(MAX_ONE_ENCODED)
                    && matches!(
                        url.split_once(',').map(|(h, _)| h),
                        Some(
                            "data:image/png;base64"
                                | "data:image/jpeg;base64"
                                | "data:image/webp;base64"
                        )
                    )
                {
                    remaining -= url.len();
                    inputs.push((slot, Arc::from(url), Focal::from_record(record, slot)));
                }
            }
        }
        Self { scope, inputs }
    }

    pub(crate) fn has_inputs(&self) -> bool {
        !self.inputs.is_empty()
    }

    pub(crate) fn render(self) -> Cache {
        let mut remaining = MAX_PIXELS;
        let mut images = Vec::new();
        for (slot, url, focal) in self.inputs {
            if let Ok(rgba) = decode_private_rgba(&url, remaining) {
                remaining -= u64::from(rgba.width()) * u64::from(rgba.height());
                let rgba = match (slot, focal) {
                    (Slot::NpcBanner, Some(focal)) => crop_at(rgba, 4, focal),
                    (Slot::NpcPortrait, Some(focal)) => crop_at(rgba, 1, focal),
                    (Slot::LocationBanner | Slot::FactionBanner, _) => {
                        crop_at(rgba, 4, Focal { x: 0.5, y: 0.5 })
                    }
                    _ => rgba,
                };
                images.push((
                    slot,
                    url,
                    focal,
                    Pixels::from_rgba(rgba.width(), rgba.height(), rgba.into_raw()),
                ));
            }
        }
        Cache {
            scope: self.scope,
            images,
        }
    }
}

fn is_banner(slot: Slot) -> bool {
    matches!(
        slot,
        Slot::NpcBanner | Slot::LocationBanner | Slot::FactionBanner
    )
}

pub(crate) struct Cache {
    pub scope: Scope,
    images: Vec<(Slot, Arc<str>, Option<Focal>, Pixels)>,
}
impl Cache {
    fn get(&self, scope: &Scope, record: &Value, slot: Slot) -> Option<&Pixels> {
        if &self.scope != scope
            || scope.kind != slot.kind()
            || record["id"].as_str() != Some(&scope.record_id)
        {
            return None;
        }
        let url = source(record, slot)?;
        self.images
            .iter()
            .find(|(s, u, focal, _)| {
                *s == slot && u.as_ref() == url && *focal == Focal::from_record(record, slot)
            })
            .map(|(_, _, _, p)| p)
    }
}

/// Always GM-only; if a slot has no image, omit the region. Invalid or
/// unavailable images do not fall back to a different slot or card.
pub(crate) fn view(cache: Option<&Cache>, scope: &Scope, record: &Value) -> Option<El> {
    let mut has_art = false;
    let mut body = col().key("private-dossier-art").w_full().gap(5.);
    for &slot in scope.kind.slots() {
        if let Some(item) = view_slot(cache, scope, record, slot) {
            has_art = true;
            body = body.child(item);
        }
    }
    has_art.then_some(body)
}

pub(crate) fn view_slot(
    cache: Option<&Cache>,
    scope: &Scope,
    record: &Value,
    slot: Slot,
) -> Option<El> {
    if slot.kind() != scope.kind
        || record["id"].as_str() != Some(&scope.record_id)
        || record.pointer(slot.pointer()).is_none_or(Value::is_null)
    {
        return None;
    }
    let label = format!("{} — GM dossier", slot.label());
    let mut item = col()
        .key(format!("private-art-{slot:?}"))
        .w_full()
        .gap(3.)
        .child(text(label.clone()));
    if let Some(pixels) = cache.and_then(|c| c.get(scope, record, slot)) {
        if slot == Slot::NpcBanner {
            // The actual dossier width, including a split pane or resized
            // window, determines cover crop. Keep the accepted pixels intact.
            return Some(
                item.child(
                    el().key(format!("private-art-raster-{slot:?}"))
                        .pixels_fit(pixels, rune::SurfaceFit::Fill)
                        .role("image")
                        .label(label)
                        .w_full()
                        .aspect_ratio(4.)
                        .max_h(180.),
                ),
            );
        }
        let (w, h) = pixels.size();
        let aspect = w as f32 / h as f32;
        let cap = if is_banner(slot) {
            180. * aspect
        } else {
            let cap_h = if slot == Slot::NpcToken { 96. } else { 190. };
            (cap_h * aspect).min(280.)
        };
        item = item.child(
            el().key(format!("private-art-raster-{slot:?}"))
                .pixels(pixels)
                .role("image")
                .label(label)
                .w_full()
                .max_w(cap)
                .aspect_ratio(aspect),
        );
    } else {
        item = item.child(text("Private artwork preview unavailable."));
    }
    Some(item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    fn scope() -> Scope {
        Scope {
            package: PackageScope {
                host_generation: 1,
                campaign_id: "synthetic".into(),
                path: None,
                revision: 2,
            },
            kind: Kind::Npc,
            record_id: "npc-1".into(),
            mode_epoch: 3,
            mount_epoch: 4,
            mount: (1, 2, 3),
        }
    }
    fn image_url() -> String {
        let mut bytes = Vec::new();
        let img = image::RgbaImage::from_fn(32, 32, |_, y| {
            if (12..20).contains(&y) {
                image::Rgba([33, 55, 77, 255])
            } else {
                image::Rgba([10, 20, 30, 255])
            }
        });
        image::DynamicImage::ImageRgba8(img)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        )
    }
    #[test]
    fn exact_owner_scope_slot_source_and_display_crop() {
        let url = image_url();
        let record = serde_json::json!({"id":"npc-1","presentation":{"banner":{"type":"img","url":url},"portrait":{"type":"img","url":url},"statblock":{"tokenImage":null}}});
        let mut s = scope();
        let c = Request::capture(s.clone(), &record).render();
        assert_eq!(
            c.get(&s, &record, Slot::NpcBanner).unwrap().size(),
            (32, 32)
        );
        assert!(
            c.get(&s, &record, Slot::NpcBanner)
                .unwrap()
                .rgba()
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| **p == [33, 55, 77, 255])
                .count()
                == 32 * 8
        );
        assert_eq!(
            c.get(&s, &record, Slot::NpcPortrait).unwrap().size(),
            (32, 32)
        );
        assert!(c.get(&s, &record, Slot::NpcToken).is_none());
        assert!(c.get(&s, &record, Slot::FactionImage).is_none());
        s.mount_epoch += 1;
        assert!(c.get(&s, &record, Slot::NpcBanner).is_none());
        s.mount_epoch -= 1;
        s.package.revision += 1;
        assert!(c.get(&s, &record, Slot::NpcBanner).is_none());
        let mut record = record;
        s.package.revision -= 1;
        record["presentation"]["banner"]["url"] = serde_json::json!("data:image/png;base64,AA==");
        assert!(c.get(&s, &record, Slot::NpcBanner).is_none());
        record["id"] = serde_json::json!("other");
        assert!(c.get(&s, &record, Slot::NpcPortrait).is_none());
    }
    #[test]
    fn private_focal_crop_moves_only_the_exact_slot_and_preserves_source() {
        let url = image_url();
        let mut record = serde_json::json!({"id":"npc-1","presentation":{
            "banner":{"type":"img","url":url},"portrait":{"type":"img","url":url},
            "gmBannerFocal":{"x":0.5,"y":0.5},"statblock":{"tokenImage":null}
        }});
        let scope = scope();
        let center = Request::capture(scope.clone(), &record).render();
        let pixels = center.get(&scope, &record, Slot::NpcBanner).unwrap();
        assert_eq!(pixels.size(), (32, 8));
        assert!(
            pixels
                .rgba()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == [33, 55, 77, 255])
        );
        record["presentation"]["gmBannerFocal"]["y"] = serde_json::json!(0.0);
        assert!(center.get(&scope, &record, Slot::NpcBanner).is_none());
        let top = Request::capture(scope.clone(), &record).render();
        assert!(
            top.get(&scope, &record, Slot::NpcBanner)
                .unwrap()
                .rgba()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == [10, 20, 30, 255])
        );
        assert_eq!(
            top.get(&scope, &record, Slot::NpcPortrait).unwrap().size(),
            (32, 32)
        );
    }
    #[test]
    fn no_external_managed_path_or_malformed_fallback() {
        let record = serde_json::json!({"id":"npc-1","presentation":{"banner":{"type":"img","url":"assets/abc.webp"},"portrait":{"type":"img","url":"https://example.invalid/a.png"},"statblock":{"tokenImage":{"type":"img","url":"data:image/webp;base64,AA=="}}}});
        let s = scope();
        let c = Request::capture(s.clone(), &record).render();
        for &slot in Kind::Npc.slots() {
            assert!(c.get(&s, &record, slot).is_none());
        }
    }
    #[test]
    fn admission_bounds_encoded_input_before_copy_and_exact_descriptor() {
        let oversized = format!("data:image/png;base64,{}", "A".repeat(MAX_ONE_ENCODED));
        let record = serde_json::json!({"id":"npc-1","presentation":{"banner":{"type":"img","url":oversized},"portrait":{"type":"img","url":image_url(),"unexpected":1},"statblock":{"tokenImage":{"type":"other","url":image_url()}}}});
        let s = scope();
        assert!(!Request::capture(s.clone(), &record).has_inputs());
        let large = format!("data:image/png;base64,{}", "A".repeat(MAX_ENCODED / 2));
        let record = serde_json::json!({"id":"npc-1","presentation":{"banner":{"type":"img","url":large},"portrait":{"type":"img","url":large}}});
        let request = Request::capture(s, &record);
        assert_eq!(request.inputs.len(), 1);
    }
}
