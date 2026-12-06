//! Separate GM editing canvas and projection-only player map renderer.
use crate::{
    action_button,
    client::PublicMarker,
    heading, input,
    map_canvas::{Camera, Geometry, Point, Viewport, map_canvas_view},
    maps::FogMode,
    muted,
    state::{Model, State},
    tint,
};
use rune::{El, Pixels, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Kit};

pub fn gm_map(state: &State, kit: &Kit) -> El {
    let Some(map) = &state.active_map else {
        return muted("No map opened.");
    };
    let action = |key, label, callback: fn(&mut Model) -> Result<(), String>| {
        action_button(kit, key, label, false, move |s| s.report(callback))
    };
    let camera = map.canvas.camera();
    let mut pane = col()
        .w_full()
        .gap(6.0)
        .padding(8.0)
        .child(heading(&map.record.name))
        .child(muted(format!(
            "{} · {:.2}× · public title: {}",
            map.record.kind,
            camera.zoom,
            map.record
                .visibility
                .public_title
                .as_deref()
                .unwrap_or("Map")
        )))
        .child(
            row()
                .w_full()
                .gap(4.0)
                .scroll_x()
                .child(action_button(kit, "map-fit", "Fit", false, State::fit_map))
                .child(action_button(kit, "map-zoom-in", "Zoom +", false, |s| {
                    s.zoom_map(1.25)
                }))
                .child(action_button(kit, "map-zoom-out", "Zoom −", false, |s| {
                    s.zoom_map(0.8)
                }))
                .child(
                    Button::new("Confirm movement")
                        .variant(ButtonVariant::Contrast)
                        .disabled(!map.canvas.can_commit())
                        .on_press(|s: &mut State| s.report(Model::commit_map_move))
                        .build(kit)
                        .key("map-commit"),
                )
                .child(action_button(
                    kit,
                    "map-cancel",
                    "Cancel",
                    false,
                    State::cancel_map_move,
                )),
        );
    if let Some(error) = &map.image_error {
        pane = pane.child(muted(error));
    }
    if map.image.is_some() {
        pane = pane.child(
            map_canvas_view(
                &map.canvas,
                map.image.as_ref(),
                "gm-map-canvas",
                |s: &mut State| &mut s.active_map.as_mut().expect("focused map").canvas,
                |s, event| s.map_event(event),
            )
            .h(270.0)
            .min_h(270.0)
            .max_h(270.0),
        );
    }
    pane = pane.child(
        row()
            .w_full()
            .gap(3.0)
            .scroll_x()
            .child(action("map-reveal-left", "Reveal left", |s| {
                s.paint_map_half(false, FogMode::Reveal)
            }))
            .child(action("map-reveal-right", "Reveal right", |s| {
                s.paint_map_half(true, FogMode::Reveal)
            }))
            .child(action("map-conceal-left", "Conceal left", |s| {
                s.paint_map_half(false, FogMode::Conceal)
            }))
            .child(action("map-conceal-right", "Conceal right", |s| {
                s.paint_map_half(true, FogMode::Conceal)
            })),
    );
    if let Some(label) = map.selected_label() {
        pane = pane
            .child(muted(format!(
                "Selected: {label} · {}",
                if map
                    .selected_visibility()
                    .is_some_and(|(visible, _)| visible)
                {
                    "visible when revealed"
                } else {
                    "private"
                }
            )))
            .child(input(
                &map.public_label,
                "map-public-label",
                "Optional public marker label",
                |s| &mut s.active_map.as_mut().unwrap().public_label,
            ))
            .child(
                row()
                    .gap(5.0)
                    .child(action("map-show-marker", "Show selected", |s| {
                        s.set_selected_map_visibility(true)
                    }))
                    .child(action("map-hide-marker", "Hide selected", |s| {
                        s.set_selected_map_visibility(false)
                    }))
                    .child(
                        action_button(
                            kit,
                            "map-discard-label",
                            "Discard label draft",
                            false,
                            |s| {
                                if !s.blocked()
                                    && let Some(map) = s.active_map.as_mut()
                                {
                                    map.refresh_label();
                                }
                            },
                        )
                        .disabled(!state.map_label_dirty() || state.blocked()),
                    ),
            );
    }
    pane
}

/// No GM state or coordinates enter this renderer. Raster, marker positions,
/// and labels must come from the validated independent public projection.
pub fn public_map(
    title: &str,
    size: [u32; 2],
    markers: &[PublicMarker],
    pixels: Option<&Pixels>,
    key: &str,
    full: bool,
) -> El {
    let surface_key = format!("{key}-map");
    let mut surface = el()
        .key(&surface_key)
        .w_full()
        .h(if full { 350.0 } else { 205.0 })
        .min_w(0.0)
        .clip_soft(0.0)
        .fill(tint("#152128"));
    if let (Some(pixels), Some([w, h])) = (pixels, rune::memo::layout_size(&surface_key))
        && let Some(g) = Geometry::new(size, Viewport::new(w.into(), h.into()), Camera::default())
    {
        let b = g.image_rect();
        debug_assert!(g.image_scale() > 0.0);
        surface = surface.child(
            el().key(format!("{key}-map-raster"))
                .absolute(b[0] as f32, b[1] as f32)
                .size(b[2] as f32, b[3] as f32)
                .pixels(pixels),
        );
        for (i, m) in markers.iter().enumerate() {
            let (x, y, label, color) = match m {
                PublicMarker::Pin { x, y, label } => (*x, *y, label.as_deref(), "#e7bc64"),
                PublicMarker::Token { x, y, label } => (*x, *y, label.as_deref(), "#86e0cf"),
                PublicMarker::Party { x, y } => (*x, *y, Some("Party"), "#edebdd"),
            };
            let p = g.map_to_screen(Point::new(x, y));
            surface = surface.child(
                el().key(format!("{key}-marker-{i}"))
                    .absolute(p.x as f32 - 5.0, p.y as f32 - 5.0)
                    .size(10.0, 10.0)
                    .radius(5.0)
                    .fill(tint(color))
                    .border(1.0, tint("#253239")),
            );
            if let Some(label) = label {
                surface = surface.child(
                    text(label)
                        .key(format!("{key}-marker-label-{i}"))
                        .absolute(p.x as f32 + 7.0, p.y as f32 - 6.0)
                        .font(rune::TextStyle::new(12.0, 600.0))
                        .color(tint("#f8f4e4")),
                );
            }
        }
    }
    col()
        .key(format!("{key}-card"))
        .w_full()
        .gap(10.0)
        .padding(10.0)
        .fill(tint("#202d34"))
        .radius(8.0)
        .child(
            text(if pixels.is_some() {
                title
            } else {
                "Blank screen"
            })
            .key(format!("{key}-name"))
            .font(rune::TextStyle::new(if full { 23.0 } else { 17.0 }, 600.0))
            .color(tint("#f2e5cd"))
            .wrap(),
        )
        .child(surface)
}
