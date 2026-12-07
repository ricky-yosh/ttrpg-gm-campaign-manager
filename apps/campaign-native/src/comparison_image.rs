//! A private, decorative image viewer. It only draws accepted immutable
//! artwork pixels; no record, marker, grid, actor, or authoring state enters
//! the view. Camera coordinates describe generic image placement.

use crate::map_canvas::{Camera, Geometry, Point, Viewport};
use rune::{Drag, El, Pixels, PointerButton, Tx, WheelEvent, el};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DRAG: AtomicU64 = AtomicU64::new(1);

pub(crate) fn drag_identity(drag: &mut Drag) -> Option<u64> {
    if drag.phase == rune::Phase::Down {
        let id = NEXT_DRAG.fetch_add(1, Ordering::Relaxed);
        if id == 0 {
            return None;
        }
        drag.set_data_rect(std::array::from_fn(|i| ((id >> (i * 16)) & 0xffff) as f32));
        return Some(id);
    }
    let parts = drag.data_rect();
    if parts
        .iter()
        .any(|v| !v.is_finite() || *v < 0. || *v > 65535. || v.fract() != 0.)
    {
        return None;
    }
    let id = parts
        .into_iter()
        .enumerate()
        .fold(0u64, |id, (i, v)| id | ((v as u64) << (i * 16)));
    (id != 0).then_some(id)
}

pub(crate) fn geometry(size: (u32, u32), viewport: Viewport, camera: Camera) -> Option<Geometry> {
    if u64::from(size.0) * u64::from(size.1) > 1_000_000 || camera.normalized() != Some(camera) {
        return None;
    }
    Geometry::new([size.0, size.1], viewport, camera)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pan {
    pub id: u64,
    pub start: Camera,
    pub preview: Camera,
    pub viewport: Viewport,
}
impl Pan {
    pub(crate) fn new(id: u64, camera: Camera, viewport: Viewport) -> Self {
        Self {
            id,
            start: camera,
            preview: camera,
            viewport,
        }
    }
    pub(crate) fn update(&mut self, size: (u32, u32), dx: f32, dy: f32) -> bool {
        if !dx.is_finite() || !dy.is_finite() {
            return false;
        }
        let next = geometry(size, self.viewport, self.start)
            .and_then(|g| g.pan(Point::new(f64::from(dx), f64::from(dy))));
        if let Some(next) = next {
            self.preview = next;
            true
        } else {
            false
        }
    }
}

pub(crate) fn wheel(
    size: (u32, u32),
    viewport: Viewport,
    camera: Camera,
    event: WheelEvent,
) -> Option<Camera> {
    let g = geometry(size, viewport, camera)?;
    let x = f64::from(event.x);
    let y = f64::from(event.y);
    if !(0. ..=viewport.width).contains(&x)
        || !(0. ..=viewport.height).contains(&y)
        || !event.dx.is_finite()
        || !event.dy.is_finite()
        || event.momentum
    {
        return None;
    }
    if event.precise || event.touch {
        return g.pan(Point::new(f64::from(event.dx), f64::from(event.dy)));
    }
    let factor = event
        .ticks
        .map(|ticks| 1.2f64.powf(f64::from(ticks).clamp(-12., 12.)))
        .unwrap_or_else(|| (f64::from(event.dy) / 200.).clamp(-4., 4.).exp());
    g.zoom_about(Point::new(x, y), factor)
}

pub(crate) struct ViewContext {
    pub viewport: Option<Viewport>,
    pub camera: Camera,
    pub enabled: bool,
}

pub(crate) fn view<S: 'static>(
    pixels: &Pixels,
    key: &str,
    context: ViewContext,
    measure: impl Fn(&mut S, [f32; 4]) + 'static,
    wheel: impl Fn(&mut S, WheelEvent, &mut Tx) + 'static,
    pan: impl Fn(&mut S, &mut Drag, &mut Tx) + 'static,
) -> El {
    let mut image = el()
        .key(key)
        .label("Private comparison artwork")
        .w_full()
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .fill(rune::color::hex("#152128").expect("static artwork backdrop"))
        .clip_soft(0.)
        .instant_changes()
        .on_layout(measure);
    if context.enabled {
        image = image
            .pointer_buttons([PointerButton::Middle])
            .on_wheel(move |state, event, tx| {
                wheel(state, event, tx);
                true
            })
            .on_drag(pan);
    }
    if let Some(rect) = context
        .viewport
        .and_then(|vp| geometry(pixels.size(), vp, context.camera))
        .map(Geometry::image_rect)
    {
        image = image.child(
            el().key(format!("{key}-pixels"))
                .absolute(rect[0] as f32, rect[1] as f32)
                .size(rect[2] as f32, rect[3] as f32)
                .pixels(pixels),
        );
    }
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pure_artwork_pan_uses_down_baseline_and_rejects_invalid_geometry() {
        let vp = Viewport::new(400., 200.);
        let mut p = Pan::new(1, Camera::default(), vp);
        assert!(p.update((800, 400), 40., 20.));
        assert_eq!(
            p.preview,
            Camera {
                x: 0.4,
                y: 0.4,
                zoom: 1.
            }
        );
        assert!(p.update((800, 400), 80., 40.));
        assert_eq!(
            p.preview,
            Camera {
                x: 0.3,
                y: 0.3,
                zoom: 1.
            }
        );
        assert!(!p.update((800, 400), f32::NAN, 0.));
        assert!(geometry((1024, 1024), vp, Camera::default()).is_none());
        assert!(geometry((0, 400), vp, Camera::default()).is_none());
        assert!(geometry((800, 400), Viewport::new(0., 200.), Camera::default()).is_none());
        assert!(
            geometry(
                (800, 400),
                vp,
                Camera {
                    x: 0.5,
                    y: 0.5,
                    zoom: 999.
                }
            )
            .is_none()
        );
    }

    #[test]
    fn generic_wheel_changes_only_artwork_camera_and_validates_pointer() {
        let vp = Viewport::new(400., 200.);
        let camera = Camera::default();
        let event = WheelEvent::new(0., 120.).at(200., 100.);
        let next = wheel((800, 400), vp, camera, event).unwrap();
        assert!(next.zoom > 1.);
        assert_eq!((next.x, next.y), (camera.x, camera.y));
        assert!(wheel((800, 400), vp, camera, event.at(-1., 100.)).is_none());
    }
}
