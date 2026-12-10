//! Separate GM editing canvas and projection-only player map renderer.
use crate::{
    action_button,
    client::PublicMarker,
    heading, input,
    map_authoring::{self, PlacementMode},
    map_canvas::{Camera, CanvasDecorations, Geometry, Point, Viewport, map_canvas_authoring_view},
    map_display_tools::{self, Tool as DisplayTool},
    maps::FogMode,
    muted,
    state::{Model, State},
    tint,
    workspace::RecordKind,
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
    let camera_only = state.camera_only_input();
    let marker_view = state.marker_view_data();
    let marker_open = marker_view.is_some();
    let compound_view = state.compound_view_data();
    let compound_open = compound_view.is_some();
    let decoration_directory = state.decoration_directory();
    let decoration_view = state.decoration_view_data();
    let decoration_open = decoration_directory.is_some();
    let mut pane = col()
        .key("gm-map-root")
        .w_full()
        .gap(6.0)
        .padding(8.0)
        .child({
            let header = row()
                .gap(5.)
                .center_y()
                .child(heading(&map.record.name).grow(1.))
                .child(
                    action_button(
                        kit,
                        "toggle-map-authoring",
                        if state.show_map_authoring {
                            "Close map editing"
                        } else {
                            "Edit map"
                        },
                        false,
                        State::toggle_map_authoring,
                    )
                    .disabled(marker_open || compound_open || decoration_open),
                )
                .child(
                    action_button(
                        kit,
                        "toggle-map-tools",
                        if state.show_map_tools {
                            "Close display tools"
                        } else {
                            "Display tools"
                        },
                        false,
                        State::toggle_map_tools,
                    )
                    .disabled(marker_open || compound_open || decoration_open),
                )
                .child(
                    action_button(
                        kit,
                        "map-markers",
                        if marker_open {
                            "Close markers"
                        } else {
                            "Private markers"
                        },
                        false,
                        if marker_open {
                            State::close_markers
                        } else {
                            State::load_markers
                        },
                    )
                    .disabled(
                        compound_open || decoration_open || state.blocked() || state.draft_dirty(),
                    ),
                )
                .child(
                    action_button(
                        kit,
                        "map-compound",
                        "New location + pin",
                        false,
                        State::load_compound,
                    )
                    .disabled(
                        marker_open
                            || compound_open
                            || decoration_open
                            || state.blocked()
                            || state.draft_dirty(),
                    ),
                );
            let scope = decoration_directory
                .map(|a| a.scope().clone())
                .or_else(|| state.decoration_load_scope());
            let available = scope.is_some();
            let header = header.child(
                action_button(
                    kit,
                    "map-decorations",
                    if decoration_open {
                        "Close outlines"
                    } else {
                        "Private outlines"
                    },
                    false,
                    move |s| {
                        if let Some(captured) = scope.clone() {
                            if decoration_open {
                                s.close_decorations(captured);
                            } else {
                                s.load_decorations(captured);
                            }
                        }
                    },
                )
                .disabled(
                    !available
                        || marker_open
                        || compound_open
                        || state.blocked()
                        || state.draft_dirty(),
                ),
            );
            if camera_only { header.inert() } else { header }
        })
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
                        .disabled(
                            compound_open
                                || marker_open
                                || decoration_open
                                || camera_only
                                || !map.canvas.can_commit(),
                        )
                        .on_press(|s: &mut State| s.report(Model::commit_map_move))
                        .build(kit)
                        .key("map-commit"),
                )
                .child(
                    action_button(kit, "map-cancel", "Cancel", false, State::cancel_map_move)
                        .disabled(compound_open || marker_open || decoration_open || camera_only),
                ),
        );
    if let Some(error) = &map.image_error {
        pane = pane.child(muted(error));
    }
    if map.image.is_some()
        && let Some(identity) = state.map_editor.identity().cloned()
        && let Some(camera_scope) = state.camera_scope()
    {
        let scope = state
            .map_editor
            .canvas_scope(map.canvas.viewport(), map.canvas.camera())
            .ok();
        let display_scope = state
            .map_tools
            .scope(map.canvas.viewport(), map.canvas.camera())
            .ok();
        let overlay = display_scope
            .as_ref()
            .and_then(|scope| state.map_tools.geometry_overlay(scope).ok());
        let grid_error = overlay
            .as_ref()
            .and_then(|o| o.grid_error.as_deref())
            .map(str::to_owned);
        let show_fog = state.show_gm_fog
            || matches!(
                state.map_tools.tool(),
                DisplayTool::FogReveal | DisplayTool::FogConceal
            );
        let display_needed = state.map_tools.accepted_grid().is_some_and(|g| g.visible)
            || !state.map_tools.points().is_empty()
            || !state.map_tools.stroke_preview().is_empty();
        let lens_identity = identity.clone();
        let camera_lens_scope = camera_scope.clone();
        let tab = map.tab_id;
        let layout = map.layout_id;
        let compound_guard = compound_view.and_then(|d| d.canvas_guard().cloned());
        let decoration_guard = decoration_view.and_then(|d| d.canvas_guard().cloned());
        let decoration_lens_guard = decoration_guard.clone();
        let decoration_lens_scope = decoration_directory.map(|a| a.scope().clone());
        let placement_armed = decoration_open
            || compound_guard.is_some()
            || state.marker_armed()
            || state.map_editor.mode() != PlacementMode::Select;
        let marker_guard = marker_view.map(|(d, _, _)| d.guard());
        // Each accepted map tab owns a distinct surface mount. Reusing a
        // same-size canvas key across map-to-map navigation can skip Rune's
        // layout callback and leave the new renderer without a viewport.
        let mount = format!(
            "gm-map-scope-{layout}-{tab}-{}-{}",
            identity.map_id, map.mount_epoch
        );
        pane = pane.child(
            col()
                .key(mount)
                .w_full()
                .h(270.)
                .min_h(270.)
                .max_h(270.)
                .child(
                    map_canvas_authoring_view(
                        &map.canvas,
                        map.image.as_ref(),
                        "gm-map-canvas",
                        CanvasDecorations {
                            placement_armed,
                            authoring_ghost: compound_view
                                .and_then(|d| d.ghost_point())
                                .or_else(|| state.marker_ghost())
                                .or_else(|| state.map_editor.ghost().and_then(|g| g.point())),
                            private_decorative_shapes: {
                                use crate::map_annotation_view::{ColorChoice, draw_annotation};
                                let mut shapes = Vec::new();
                                if let Some(geometry) = map.canvas.geometry() {
                                    if let Some(a) = decoration_directory {
                                        for r in a.retained().iter().filter(|r| r.editable()) {
                                            if let Some(g) = r.geometry() {
                                                shapes.push(draw_annotation(
                                                    g,
                                                    geometry,
                                                    ColorChoice::Mint,
                                                ));
                                            }
                                        }
                                    }
                                    if let Some(d) = decoration_view
                                        && let Some(g) = d.preview_geometry()
                                    {
                                        shapes.push(draw_annotation(g, geometry, d.color()));
                                    }
                                }
                                shapes
                            },
                            display_armed: state.show_map_tools,
                            display_shape: if display_needed {
                                overlay.map(|o| o.shape)
                            } else {
                                None
                            },
                            fog_overlay: if show_fog {
                                state.map_tools.accepted_fog_overlay()
                            } else {
                                None
                            },
                        },
                        (
                            move |s: &mut State| {
                                s.map_canvas_lens(
                                    &lens_identity,
                                    tab,
                                    layout,
                                    decoration_lens_scope.as_ref(),
                                    decoration_lens_guard.as_ref(),
                                )
                            },
                            move |s, event| {
                                if s.decoration_canvas_event(
                                    decoration_open,
                                    decoration_guard.as_ref(),
                                    &event,
                                ) {
                                    return;
                                }
                                if s.compound_canvas_event(
                                    compound_open,
                                    compound_guard.as_ref(),
                                    &event,
                                ) {
                                    return;
                                }
                                if s.marker_canvas_event(
                                    marker_guard.as_ref(),
                                    scope.as_ref(),
                                    &event,
                                ) {
                                    return;
                                }
                                s.map_canvas_event(
                                    &identity,
                                    tab,
                                    layout,
                                    scope.as_ref(),
                                    display_scope.as_ref(),
                                    event,
                                )
                            },
                        ),
                        (
                            move |s: &mut State| s.camera_canvas_lens(&camera_lens_scope),
                            move |s, event| s.camera_canvas_event(&camera_scope, event),
                        ),
                    )
                    .h(270.0)
                    .min_h(270.0)
                    .max_h(270.0),
                ),
        );
        if let Some(error) = grid_error {
            pane = pane.child(muted(error));
        }
    }
    if let Some(draft) = decoration_view {
        return pane.child(crate::map_annotation_view::draft_view(
            draft,
            kit,
            "artwork-outline",
            crate::map_annotation_view::Admission {
                actions_blocked: state.blocked(),
                input_blocked: state.workspace_input_blocked(),
            },
            crate::map_annotation_view::ViewActions {
                event: State::decoration_event,
                input: State::decoration_input,
            },
        ));
    }
    if let Some(directory) = decoration_directory {
        return pane.child(crate::map_annotation_view::directory_view(
            directory,
            kit,
            "artwork-outlines",
            state.blocked(),
            State::start_decoration,
        ));
    }
    if let Some(draft) = compound_view {
        return pane.child(
            crate::map_pin_location_view::composer_view(
                draft,
                kit,
                "compound-pin",
                crate::map_pin_location_view::Admission {
                    actions_blocked: state.blocked(),
                    input_blocked: state.workspace_input_blocked(),
                },
                crate::map_pin_location_view::ViewActions {
                    event: State::compound_event,
                    input: State::compound_input,
                },
            )
            .key("map-compound-panel"),
        );
    }
    if let Some((draft, registry, map)) = marker_view {
        return pane.child(crate::creature_catalog_view::marker_view(
            draft,
            registry,
            map,
            kit,
            crate::creature_catalog_view::MarkerAdmission {
                armed: state.marker_armed(),
                pages: state.marker_pages(),
                blocked: state.blocked(),
                dirty: state.draft_dirty(),
            },
        ));
    }
    let mut details = col().key("map-details").w_full().gap(6.);
    if state.show_map_tools {
        details = details.child(action_button(
            kit,
            "map-toggle-gm-fog",
            if state.show_gm_fog {
                "Hide accepted fog overlay"
            } else {
                "Show accepted fog overlay"
            },
            false,
            State::toggle_gm_fog_overlay,
        ));
        if let Some(guard) = state.map_tools.title_guard() {
            let edit = state.map_tools.title_text().expect("guarded title");
            let input_guard = guard.clone();
            let apply_guard = guard.clone();
            details = details
                .child(heading("Public map title"))
                .child(muted("This exact title may appear to players after explicit Save and normal presentation actions. Leave blank to clear; the private map name is never used."))
                .child(input(edit, "map-public-title", "Public map title", move |s| s.map_title_input(&input_guard)))
                .child(action_button(kit, "map-public-title-apply", "Apply title", true, move |s| s.confirm_map_title(&apply_guard))
                    .disabled(state.blocked() || !state.map_tools.can_confirm()))
                .child(action_button(kit, "map-public-title-cancel", "Cancel title draft", false, move |s| s.discard_map_title(&guard))
                    .disabled(state.blocked()));
        } else if !state.map_tools.detached_title_dirty() {
            if let Some(guard) = state.map_title_start_guard() {
                details = details.child(
                    action_button(
                        kit,
                        "map-tools-public-title",
                        "Edit public map title",
                        false,
                        move |s| s.begin_map_title(&guard),
                    )
                    .disabled(state.blocked() || state.draft_dirty()),
                );
            }
            details = details.child(map_display_tools::display_tools_view(
                &state.map_tools,
                kit,
                "map-tools",
                State::map_tools_lens,
                map_display_tools::Actions::<State> {
                    confirm: State::confirm_map_tools,
                    measure: State::read_map_ruler,
                    discard: State::discard_map_tools,
                },
            ));
        }
        if state.map_tools.detached_title_dirty() {
            let edit = state.map_tools.detached_title_text();
            let epoch = state.map_tools.identity().map(|i| i.epoch);
            details = details.child(muted(format!(
                "Detached public title input (GM only): {}",
                edit.text
            )));
            if let Some((composition, _)) = edit.preedit() {
                details =
                    details.child(muted(format!("Detached title composition: {composition}")));
            }
            details = details.child(
                action_button(
                    kit,
                    "map-public-title-discard-detached",
                    "Discard detached title input and draft",
                    false,
                    move |s| s.discard_detached_map_title(epoch),
                )
                .disabled(state.blocked()),
            );
        }
        return pane.child(if camera_only {
            details.inert()
        } else {
            details
        });
    }
    if let Some(pin) = state.map_editor.selected_pin()
        && let Some(identity) = state.map_editor.identity().cloned()
        && state.direct_record_navigation_allowed()
    {
        let mut preview = col()
            .key("map-selected-location-preview")
            .w_full()
            .min_w(0.)
            .gap(3.)
            .child(heading("Selected location"));
        let target_preview = state.selected_location_pin_preview();
        match target_preview {
            Ok(target) => {
                preview = preview.child(muted(target.location_name));
                preview = preview.child(muted(format!(
                    "Parent: {}",
                    target.parent_name.as_deref().unwrap_or("Top-level place")
                )));
                if target.child_names.is_empty() {
                    preview = preview.child(muted("Places within: None"));
                } else {
                    preview = preview.child(muted(format!(
                        "Places within: {}{}",
                        target.child_names.join(", "),
                        if target.more_children == 0 {
                            String::new()
                        } else {
                            format!(" · and {} more", target.more_children)
                        }
                    )));
                }
            }
            Err(_) if state.draft_dirty() => {
                preview = preview.child(muted(
                    "Selected location preview is unavailable while a draft is open.",
                ));
            }
            Err(_) => preview = preview.child(muted("Linked location is unavailable or archived.")),
        }
        details = details.child(preview);

        let location = pin.location_id.clone();
        let pin_id = pin.id.clone();
        let location_scope = identity.clone();
        let location_pin = pin_id.clone();
        let mut links = row()
            .key("map-pin-links")
            .gap(5.)
            .scroll_x()
            .child(action_button(
                kit,
                "map-open-pin-location",
                "Open linked location",
                false,
                move |s| {
                    s.open_map_link(
                        location_scope.clone(),
                        location_pin.clone(),
                        RecordKind::Location,
                        location.clone(),
                    )
                },
            ));
        if let Some(destination) = pin.destination_map_id.clone() {
            links = links.child(action_button(
                kit,
                "map-open-pin-map",
                "Open linked map",
                false,
                move |s| {
                    s.open_map_link(
                        identity.clone(),
                        pin_id.clone(),
                        RecordKind::Map,
                        destination.clone(),
                    )
                },
            ));
        }
        details = details.child(links);
    }
    if state.show_map_authoring {
        details = details.child(
            row()
                .key("map-history-controls")
                .gap(5.)
                .scroll_x()
                .child(
                    action_button(kit, "map-undo", "Undo last campaign edit", false, |s| {
                        s.step_map_history(false)
                    })
                    .disabled(state.draft_dirty()),
                )
                .child(
                    action_button(kit, "map-redo", "Redo last campaign edit", false, |s| {
                        s.step_map_history(true)
                    })
                    .disabled(state.draft_dirty()),
                ),
        );
        details = details.child(
            map_authoring::edit_view(
                &state.map_editor,
                &state.map_catalog(),
                kit,
                "map-edit",
                State::map_editor_lens,
                crate::map_authoring::EditActions::<State> {
                    browse: State::map_editor_browse_lens,
                    choice_owner: State::map_edit_choice_owner,
                    choice_catalog_current: State::map_choice_catalog_current,
                    rendered_owner: state.map_edit_choice_owner(),
                    confirm: State::apply_external_draft,
                    discard: State::discard_external_draft,
                    cancel_placement: State::cancel_map_placement,
                },
            )
            .key("map-authoring-panel"),
        );
        return pane.child(if camera_only {
            details.inert()
        } else {
            details
        });
    }
    details = details.child(
        row()
            .key("map-fog-controls")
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
        details = details
            .child(
                muted(format!(
                    "Selected: {label} · {}",
                    if map
                        .selected_visibility()
                        .is_some_and(|(visible, _)| visible)
                    {
                        "visible when revealed"
                    } else {
                        "private"
                    }
                ))
                .key("map-selected-label"),
            )
            .child(input(
                &map.public_label,
                "map-public-label",
                "Optional public marker label",
                |s| &mut s.active_map.as_mut().unwrap().public_label,
            ))
            .child(
                row()
                    .key("map-marker-controls")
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
    if map
        .selected_key()
        .is_some_and(|key| key.kind == crate::map_canvas::AnchorKind::Token)
    {
        let mut inspection = col()
            .key("map-selected-marker-preview")
            .w_full()
            .min_w(0.)
            .gap(3.)
            .child(heading("Selected private marker"));
        match state.selected_marker_preview() {
            Ok(value) => {
                inspection = inspection
                    .child(
                        muted(format!("Placement: {}", value.placement_id))
                            .key("marker-preview-placement"),
                    )
                    .child(
                        muted(format!(
                            "Source: {} · {}",
                            value.source_kind, value.source_id
                        ))
                        .key("marker-preview-source"),
                    )
                    .child(
                        muted(
                            value
                                .source_name
                                .unwrap_or_else(|| "Unavailable source".into()),
                        )
                        .key("marker-preview-name"),
                    )
                    .child(muted(value.source_status.label()).key("marker-preview-status"));
                if let Some(artwork) = value.has_artwork {
                    inspection = inspection.child(
                        muted(if artwork {
                            "Token artwork on source record"
                        } else {
                            "No token artwork on source record"
                        })
                        .key("marker-preview-artwork-status"),
                    );
                }
                if let Some(definition) = value.definition {
                    inspection = inspection
                        .child(
                            muted(format!(
                                "Definition: {} · {}",
                                definition.id,
                                definition
                                    .name
                                    .unwrap_or_else(|| "Unavailable definition".into())
                            ))
                            .key("marker-preview-definition"),
                        )
                        .child(
                            muted(definition.status.label())
                                .key("marker-preview-definition-status"),
                        )
                        .child(
                            muted(format!("Source version: {}", definition.source_version))
                                .key("marker-preview-version"),
                        );
                }
            }
            Err(_) => {
                inspection = inspection.child(
                    muted("Selected marker inspection is unavailable.")
                        .key("marker-preview-unavailable"),
                )
            }
        }
        details = details.child(inspection);
    }
    // Append private browsing after existing map controls so selecting a pin
    // does not move legacy reveal and marker controls below a history panel.
    if let Some(panel) = crate::workspace_view::pin_history_panel(state, kit) {
        details = details.child(panel);
    }
    pane.child(if camera_only {
        details.inert()
    } else {
        details
    })
}

pub fn create_map_panel(state: &State, kit: &Kit) -> El {
    if !state.map_create.is_dirty() {
        return action_button(kit, "new-map", "New map", true, State::begin_map_creation);
    }
    let epoch = state
        .map_create
        .guard()
        .expect("active map draft")
        .draft_epoch;
    col()
        .gap(6.)
        .w_full()
        .child(
            row()
                .gap(5.)
                .center_y()
                .child(
                    input(
                        &state.map_image_path,
                        "map-image-path",
                        "Artwork file path",
                        move |s| s.map_image_path_lens(epoch),
                    )
                    .on_input_change(move |s: &mut State, _| s.map_image_path_changed(epoch))
                    .grow(1.)
                    .min_w(0.),
                )
                .child(if state.map_create.preparing() {
                    text("Image path held during preparation")
                } else {
                    crate::browse_button(
                        kit,
                        "browse-map-image",
                        crate::file_picker::Purpose::Image,
                    )
                }),
        )
        .child(text(state.image_job_status()))
        .child(map_authoring::create_view(
            &state.map_create,
            &state.map_catalog(),
            kit,
            "new-map",
            State::map_create_lens,
            map_authoring::CreateActions {
                browse: State::map_create_browse_lens,
                choice_owner: State::map_create_choice_owner,
                choice_catalog_current: State::map_choice_catalog_current,
                rendered_owner: state.map_create_choice_owner(),
                choose_image: State::prepare_map_image,
                cancel_image: State::cancel_image_job,
                image_ticket: state.image_job_ticket(),
                image_available: state.image_job_available() && !state.blocked(),
                image_cancel_available: state.image_job_cancel_available(),
                confirm: State::confirm_map_creation,
                discard: State::discard_map_creation,
            },
        ))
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
    framing: Option<crate::presenter_tabs::Viewport>,
) -> El {
    let surface_key = format!("{key}-map");
    let mut surface = el()
        .key(&surface_key)
        .w_full()
        .h(if full { 350.0 } else { 205.0 })
        .min_w(0.0)
        .clip_soft(0.0)
        .fill(tint("#152128"));
    let camera = match framing {
        Some(crate::presenter_tabs::Viewport::Map {
            center_x,
            center_y,
            zoom,
        }) => Camera {
            x: center_x,
            y: center_y,
            zoom,
        },
        _ => Camera::default(),
    };
    if let (Some(pixels), Some([w, h])) = (pixels, rune::memo::layout_size(&surface_key))
        && let Some(g) = Geometry::new_public(size, Viewport::new(w.into(), h.into()), camera)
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
