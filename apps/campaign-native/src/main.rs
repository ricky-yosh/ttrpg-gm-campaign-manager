//! Incremental native Rune campaign manager: real package lifecycle, NPC
//! and map authoring, and the backend's persisted Presenter contract.
#![forbid(unsafe_code)]

mod artwork_editor;
mod artwork_rendering;
mod camera_checkpoint;
mod client;
mod command_palette;
mod comparison_image;
mod connected_sessions;
mod creature_catalog_view;
mod draft_navigation;
mod faction_members_view;
mod file_picker;
mod hierarchy_directory;
mod hint_animation;
mod host_path;
mod host_reconciliation;
mod host_transport;
mod host_worker;
mod image_jobs;
mod inventory_editor;
mod item_catalog_view;
mod item_editor;
mod launch_candidate;
mod location_faction;
mod map_annotation_view;
mod map_authoring;
mod map_canvas;
mod map_display_tools;
mod map_location_preview;
mod map_marker_preview;
mod map_pin_location_view;
mod map_thumbnail;
mod map_view;
mod maps;
mod note_image_authoring;
mod note_image_rendering;
mod note_mentions;
mod note_plain_copy;
mod note_spotlight_ui;
mod npc_identity_links;
mod npc_private_reference;
mod party_knowledge_view;
mod player_layers_view;
mod player_link_editor;
mod presenter_controls;
mod presenter_heartbeat;
mod presenter_navigation;
mod presenter_tabs;
mod projector_policy;
mod public_card_editor;
mod public_card_images;
mod record_lifecycle_view;
mod record_search_view;
mod recovery_view;
mod relationship_editor;
mod rich_note_structure;
mod rich_notes;
mod rich_notes_view;
mod scene_editor;
mod session_beats_view;
mod session_editor;
mod session_navigation;
mod session_places_view;
mod shell_shortcuts;
mod state;
mod story_directory;
mod thread_editor;
mod thread_origin_view;
mod visible_records;
mod workspace;
mod workspace_docking;
mod workspace_sidebar;
mod workspace_view;

use client::{Playback, PresenterAction, PublicBaseFrame, PublicFrame, StageSelection};
use player_layers_view::DirectoryKind;
use presenter_controls::ViewProps;
use public_card_images::{ImageSlot, PublicCardImages};
use rune::{
    AppSpec, CloseResponse, Cx, El, QuitResponse, ScrollSpec, TextEdit, WindowSpec, col,
    color::hex, row, text, text_input, tok::type_,
};
use rune_kit::{Button, ButtonVariant, Kit};
use state::{Decision, Model, PendingAction, PlayerWindow, PreviewMode, State};

fn tint(code: &str) -> rune::Color {
    hex(code).expect("static hex color")
}

fn heading(label: &str) -> El {
    text(label)
        .font(rune::TextStyle::new(20.0, 600.0))
        .color(tint("#e8e3d8"))
        .wrap()
}

fn muted(label: impl Into<String>) -> El {
    text(label).font(type_::LABEL).color(tint("#9ca8b0")).wrap()
}

fn action_button(
    kit: &Kit,
    key: &str,
    label: &str,
    primary: bool,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    Button::new(label)
        .variant(if primary {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .on_press(on_press)
        .build(kit)
        .key(key)
}

fn enabled_action_button(
    kit: &Kit,
    key: &str,
    label: &str,
    primary: bool,
    enabled: bool,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    Button::new(label)
        .variant(if primary {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .disabled(!enabled)
        .on_press(on_press)
        .build(kit)
        .key(key)
}
fn stage_button(
    kit: &Kit,
    key: &str,
    label: &str,
    primary: bool,
    intent: Option<state::StageIntent>,
) -> El {
    enabled_action_button(kit, key, label, primary, intent.is_some(), move |s| {
        if let Some(i) = &intent {
            s.apply_stage_intent(i.clone());
        }
    })
}
fn input(
    edit: &TextEdit,
    key: &str,
    label: &str,
    on_edit: impl for<'a> Fn(&'a mut State) -> &'a mut TextEdit + 'static,
) -> El {
    text_input(edit, type_::BODY)
        .key(key)
        .label(label)
        .placeholder(label, tint("#81949d"))
        .single_line()
        .w_full()
        .min_w(0.0)
        .min_h(32.0)
        .padding(8.0)
        .radius(6.0)
        .fill(tint("#263239"))
        .border(1.0, tint("#677b80"))
        .color(tint("#e8e3d8"))
        .on_edit(on_edit)
}

/// All display values come from the strict public frame. This function has no
/// access to any GM state or record lookup. Map textures and card images
/// come only from independently validated, worker-prepared public caches.
fn base_frame_view(
    frame: Option<&PublicBaseFrame>,
    pixels: Option<&rune::Pixels>,
    images: &PublicCardImages,
    key: &str,
    full: bool,
    framing: Option<presenter_tabs::Viewport>,
) -> El {
    if let Some(PublicBaseFrame::Map {
        title,
        width,
        height,
        markers,
        ..
    }) = frame
    {
        return map_view::public_map(
            title,
            [*width, *height],
            markers,
            pixels,
            key,
            full,
            framing,
        );
    }
    if let Some(PublicBaseFrame::Scene {
        title,
        width,
        height,
        ..
    }) = frame
    {
        return map_view::public_map(
            title.as_deref().unwrap_or(""),
            [*width, *height],
            &[],
            pixels,
            key,
            full,
            None,
        );
    }
    if let Some(PublicBaseFrame::Directory {
        directory_kind,
        entries,
    }) = frame
    {
        return framed_scroll(
            player_layers_view::directory_view(*directory_kind, entries, images, key, full),
            key,
            full,
            framing,
        );
    }
    let (kind, name, description) = match frame {
        Some(PublicBaseFrame::Npc {
            name, description, ..
        }) => ("NPC", name.as_str(), description.as_str()),
        Some(PublicBaseFrame::Location {
            name, description, ..
        }) => ("LOCATION", name.as_str(), description.as_str()),
        Some(PublicBaseFrame::Faction {
            name, description, ..
        }) => ("FACTION", name.as_str(), description.as_str()),
        Some(PublicBaseFrame::Item { title, description }) => {
            ("ITEM", title.as_str(), description.as_str())
        }
        Some(PublicBaseFrame::Thread { title, description }) => {
            ("STORY", title.as_str(), description.as_str())
        }
        Some(PublicBaseFrame::Inventory { .. }) => ("INVENTORY", "Party inventory", ""),
        Some(
            PublicBaseFrame::Map { .. }
            | PublicBaseFrame::Directory { .. }
            | PublicBaseFrame::Scene { .. },
        ) => unreachable!(),
        Some(PublicBaseFrame::Blank {}) | None => ("", "Blank screen", ""),
    };

    let mut card = col()
        .key(format!("{key}-card"))
        .w_full()
        .min_h(0.0)
        .gap(if full { 20.0 } else { 7.0 })
        .padding(if full { 28.0 } else { 12.0 })
        .radius(12.0)
        .fill(tint("#202d34"))
        .border(1.0, tint("#566c69"));
    if full {
        card = card.center();
    }
    if !kind.is_empty() {
        card = card.child(text(kind).font(type_::LABEL).color(tint("#edcf94")));
    }
    card = card.child(
        text(name)
            .key(format!("{key}-name"))
            .font(rune::TextStyle::new(if full { 28.0 } else { 17.0 }, 600.0))
            .color(tint("#f2e5cd"))
            .wrap(),
    );
    let has_image = match frame {
        Some(PublicBaseFrame::Npc { portrait_url, .. }) => portrait_url.is_some(),
        Some(
            PublicBaseFrame::Location { image_url, .. }
            | PublicBaseFrame::Faction { image_url, .. },
        ) => image_url.is_some(),
        _ => false,
    };
    if has_image {
        card = card.child(player_layers_view::card_image(
            images,
            ImageSlot::BaseCard,
            &format!("{key}-base-image"),
            full,
        ));
    }
    if !description.is_empty() {
        card = card.child(
            text(description)
                .key(format!("{key}-description"))
                .font(rune::TextStyle::new(if full { 18.0 } else { 13.0 }, 400.0))
                .color(tint("#e5ebe9"))
                .wrap(),
        );
    }
    if let Some(PublicBaseFrame::Location { links, .. } | PublicBaseFrame::Faction { links, .. }) =
        frame
        && !links.is_empty()
    {
        card = card.child(player_link_editor::summary_view(links, key, full));
    }
    if let Some(PublicBaseFrame::Inventory { inventory }) = frame {
        card = card.child(muted(format!("Gold: {}", inventory.gold)));
        for entry in &inventory.entries {
            let mut entry_view = col()
                .gap(3.)
                .child(
                    text(format!("{} × {}", entry.quantity, entry.name))
                        .font(type_::BODY)
                        .color(tint("#e5ebe9"))
                        .wrap(),
                )
                .child(muted(match entry.kind.as_str() {
                    "material" => "Material",
                    _ => "Item",
                }));
            if !entry.note.is_empty() {
                entry_view = entry_view.child(
                    text(&entry.note)
                        .font(type_::BODY)
                        .color(tint("#e5ebe9"))
                        .wrap(),
                );
            }
            card = card.child(entry_view);
        }
    }
    if matches!(frame, Some(PublicBaseFrame::Blank { .. }) | None) {
        card
    } else {
        framed_scroll(card, key, full, framing)
    }
}

fn framed_scroll(
    content: El,
    key: &str,
    full: bool,
    framing: Option<presenter_tabs::Viewport>,
) -> El {
    let viewport_key = format!("{key}-scroll-viewport");
    let content_key = format!("{key}-scroll-content");
    let fraction = match framing {
        Some(presenter_tabs::Viewport::Scroll { position }) => position as f32,
        _ => 0.0,
    };
    let height = if full { 350.0 } else { 205.0 };
    let offset = rune::memo::layout_size(&content_key)
        .map(|[_, h]| (h - height).max(0.0) * fraction)
        .unwrap_or(0.0);
    // Static clipping rather than a scrollable player control. Layout
    // measurement is a public-only render detail, not a GM viewport update.
    col()
        .key(viewport_key)
        .w_full()
        .h(height)
        .clip_soft(0.0)
        .child(
            col()
                .key(content_key)
                .w_full()
                .shrink_by(0.0)
                .offset(0.0, -offset)
                .child(content),
        )
}

fn frame_view(
    frame: Option<&PublicFrame>,
    pixels: Option<&rune::Pixels>,
    images: &PublicCardImages,
    key: &str,
    full: bool,
    hint_opacity: f32,
) -> El {
    match frame {
        Some(PublicFrame::Composition(composition)) => player_layers_view::composition_view(
            base_frame_view(
                Some(&composition.base),
                pixels,
                images,
                key,
                full,
                composition.viewport,
            ),
            composition,
            images,
            key,
            full,
            hint_opacity,
        ),
        _ => base_frame_view(
            frame.map(PublicFrame::base),
            pixels,
            images,
            key,
            full,
            None,
        ),
    }
}

pub(crate) fn player_view(state: &PlayerWindow, _: &mut Cx<PlayerWindow>) -> El {
    if state.projector_blank() {
        return rune::el()
            .key("projector-black")
            .w_full()
            .h_full()
            .fill(tint("#000000"));
    }
    // No campaign name, GM selectors or status structure is available here.
    col()
        .key("player-window")
        // The public frame is an atomic authoritative update, not a UI
        // navigation animation; only the explicit hint alpha is animated.
        .instant_changes()
        .instant_entrances()
        .w_full()
        .h_full()
        .padding(40.0)
        .gap(22.0)
        .fill(tint("#131b20"))
        .child(muted("PLAYER VIEW"))
        .child(frame_view(
            state.frame.as_ref(),
            state.map_image.as_ref(),
            &state.card_images,
            "public",
            true,
            state.hint_opacity(),
        ))
}

fn browse_button(kit: &Kit, key: &str, purpose: file_picker::Purpose) -> El {
    Button::new("Browse…")
        .variant(ButtonVariant::Ghost)
        .on_press_tx(move |s: &mut State, tx| s.browse(purpose, tx))
        .build(kit)
        .key(key)
}

fn lifecycle(state: &State, kit: &Kit) -> El {
    let current = state
        .campaign
        .as_ref()
        .map_or("No campaign open", |c| &c.name);
    let path = state
        .active_path
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "Not saved to a package".into());

    let name = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(5.0)
        .child(muted("New campaign name"))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    input(
                        &state.campaign_name,
                        "campaign-name",
                        "New campaign name",
                        |s| &mut s.campaign_name,
                    )
                    .grow(1.0)
                    .min_w(0.0),
                )
                .child(
                    action_button(kit, "new-campaign", "New", true, |s| {
                        s.report(Model::request_new)
                    })
                    .disabled(state.blocked()),
                ),
        );
    let open = col()
        .grow(2.0)
        .min_w(0.0)
        .gap(5.0)
        .child(muted("Open existing .campaign folder"))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    input(&state.open_path, "open-path", "Package folder path", |s| {
                        &mut s.open_path
                    })
                    .grow(1.0)
                    .min_w(0.0),
                )
                .child(
                    browse_button(kit, "browse-open", file_picker::Purpose::OpenCampaign)
                        .disabled(state.blocked()),
                )
                .child(
                    action_button(kit, "open-campaign", "Open", false, |s| {
                        s.report(Model::request_open)
                    })
                    .disabled(state.blocked()),
                ),
        );
    let save_field = if state.active_path.is_some() {
        muted("Saving always uses the active package.")
            .grow(1.0)
            .min_w(0.0)
    } else {
        input(
            &state.save_path,
            "save-path",
            "New package folder path",
            |s| &mut s.save_path,
        )
        .grow(1.0)
        .min_w(0.0)
    };
    let save_field = if state.active_path.is_none() {
        row()
            .grow(1.)
            .min_w(0.)
            .gap(4.)
            .center_y()
            .child(save_field)
            .child(
                browse_button(kit, "browse-save", file_picker::Purpose::FirstSave)
                    .disabled(state.blocked()),
            )
    } else {
        save_field
    };
    let save = col()
        .grow(2.0)
        .min_w(0.0)
        .gap(5.0)
        .child(muted(if state.active_path.is_some() {
            "Save active campaign"
        } else {
            "First save: unused .campaign folder"
        }))
        .child(
            row().w_full().gap(8.0).center_y().child(save_field).child(
                action_button(kit, "save-campaign", "Save", true, |s| s.save_with_draft())
                    .disabled(state.blocked()),
            ),
        );

    let mut toolbar = col()
        .key("campaign-toolbar")
        .w_full()
        .gap(12.0)
        .padding(16.0)
        .fill(tint("#101b22"))
        .child(
            row()
                .w_full()
                .center_y()
                .gap(16.0)
                .child(heading(current).key("campaign-title"))
                .child(
                    muted(if state.dirty() {
                        "UNSAVED CHANGES"
                    } else {
                        "NATIVE RUNE"
                    })
                    .key("dirty-indicator"),
                )
                .child(muted(path).grow(1.0).min_w(0.0).key("active-path"))
                .child(
                    action_button(
                        kit,
                        "close-campaign",
                        "Close campaign",
                        false,
                        State::request_close_campaign,
                    )
                    .disabled(state.campaign.is_none() || state.blocked()),
                )
                .child(
                    action_button(
                        kit,
                        "toggle-recovery",
                        if state.show_recovery {
                            "Hide Recovery"
                        } else {
                            "Recovery…"
                        },
                        false,
                        State::toggle_recovery_surface,
                    )
                    .disabled(state.blocked()),
                ),
        )
        .child(row().w_full().gap(18.0).child(name).child(open).child(save));
    if let Some(notice) = state.document_open_notice.as_ref() {
        toolbar = toolbar.child(
            row()
                .key("system-document-notice-row")
                .gap(8.)
                .center_y()
                .child(
                    muted(notice.clone())
                        .grow(1.)
                        .min_w(0.)
                        .key("system-document-notice"),
                )
                .child(action_button(
                    kit,
                    "dismiss-system-document-notice",
                    "Dismiss",
                    false,
                    |s| {
                        s.document_open_notice = None;
                    },
                )),
        );
    }
    if state.active_path.is_some() {
        toolbar = toolbar.child(
            row()
                .key("campaign-save-copy-toggle-row")
                .gap(8.)
                .center_y()
                .child(
                    action_button(
                        kit,
                        "toggle-save-copy",
                        if state.show_copy_controls {
                            "Hide Save Copy"
                        } else {
                            "Save Copy…"
                        },
                        false,
                        |s| s.show_copy_controls = !s.show_copy_controls,
                    )
                    .disabled(state.blocked()),
                )
                .child(muted(
                    "Verified copy of the last committed package; unsaved changes excluded.",
                )),
        );
        if state.show_copy_controls {
            toolbar = toolbar.child(
                row()
                    .key("campaign-save-copy-form-row")
                    .gap(8.)
                    .center_y()
                    .child(
                        input(
                            &state.copy_path,
                            "copy-path",
                            "Unused .campaign copy path",
                            |s| &mut s.copy_path,
                        )
                        .grow(1.)
                        .min_w(0.),
                    )
                    .child(
                        browse_button(kit, "browse-copy", file_picker::Purpose::SaveCopy)
                            .disabled(state.blocked()),
                    )
                    .child(
                        action_button(
                            kit,
                            "create-saved-copy",
                            "Create saved copy",
                            true,
                            State::create_saved_copy,
                        )
                        .disabled(state.blocked()),
                    ),
            );
        }
    }
    toolbar
}

fn pending_banner(state: &State, kit: &Kit) -> Option<El> {
    let action = state.pending.as_ref()?;
    let target = match action {
        PendingAction::New(name) => format!("Create campaign “{name}”?"),
        PendingAction::Open(path) => format!("Open {}?", path.display()),
        PendingAction::Close => "Close active campaign? The manager remains open.".into(),
        PendingAction::Exit { .. } => "Close campaign manager?".into(),
    };
    let decision_btn = |key: &str, label: &str, decision: Decision, primary: bool| {
        Button::new(label)
            .variant(if primary {
                ButtonVariant::Contrast
            } else {
                ButtonVariant::Ghost
            })
            .on_press(move |s: &mut State| s.confirm_pending(decision))
            .build(kit)
            .key(key)
    };
    Some(
        row()
            .key("unsaved-confirmation")
            .w_full()
            .gap(10.0)
            .padding(12.0)
            .center_y()
            .fill(tint("#433329"))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(4.0)
                    .child(text(target).font(type_::TITLE).color(tint("#f0dfc5")).wrap())
                    .child(muted("Unsaved changes will not be discarded unless you explicitly choose to do so.")),
            )
            .child(decision_btn("pending-save", "Save and continue", Decision::Save, true))
            .child(decision_btn("pending-discard", "Discard changes", Decision::Discard, false))
            .child(decision_btn("pending-cancel", "Cancel", Decision::Cancel, false)),
    )
}

fn roster(state: &State, kit: &Kit) -> El {
    let mut list = col().gap(6.0).w_full();
    if let Some(campaign) = &state.campaign {
        for (index, npc) in campaign
            .npcs
            .iter()
            .enumerate()
            .filter(|(_, npc)| !campaign.is_archived("npc", &npc.id))
        {
            let npc_id = npc.id.clone();
            list = list.child(action_button(
                kit,
                &format!("npc-{index}"),
                &npc.name,
                state
                    .selected
                    .as_ref()
                    .is_some_and(|selected| selected.id == npc.id),
                move |s| {
                    s.request_workspace_action(workspace::Action::Open {
                        destination: workspace::Destination::npc(npc_id.clone()),
                        pane_id: None,
                    })
                },
            ));
        }
    }
    // Directory actions keep the same true disabled state as their toolbar
    // fallback. Do not inert the whole sidebar: the authoritative navigation
    // button guard owns dirty draft prompts and checkpoint rejection.
    let guard_legacy = |element: El| {
        if state.blocked() {
            element.inert()
        } else {
            element
        }
    };
    let mut content = col().key("gm-sidebar-content").w_full().gap(12.);
    if let Some(directories) = workspace_view::sidebar_directories(state, kit) {
        content = content.child(directories);
    }
    content = content
        .child(heading("Characters"))
        .child(guard_legacy(
            col()
                .gap(6.0)
                .w_full()
                .child(input(&state.npc_name, "npc-name", "New NPC name", |s| {
                    &mut s.npc_name
                }))
                .child(action_button(kit, "create-npc", "Create NPC", true, |s| {
                    s.report(Model::create_npc)
                })),
        ))
        .child(guard_legacy(
            col().key("character-list").w_full().child(list),
        ));
    col()
        .key("roster")
        .w(state.sidebar_width())
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(12.0)
        .fill(tint("#172128"))
        .child(guard_legacy(sidebar_width_buttons(state, kit)))
        .child(content.grow(1.0).min_h(0.0).scroll(ScrollSpec::default()))
}

fn npc_private_reference_panel(
    state: &State,
    kit: &Kit,
    section: npc_private_reference::Section,
) -> El {
    use npc_private_reference::{ReferenceViewContext, private_reference_section_view};
    let Some(scope) = state.npc_reference_scope() else {
        return muted("Private reference unavailable for this NPC.");
    };
    let Some(draft) = state.npc_reference.as_ref() else {
        return muted(
            state
                .npc_reference_error
                .as_deref()
                .unwrap_or("Accepted private reference retained unchanged."),
        );
    };
    private_reference_section_view(
        draft,
        kit,
        "npc-reference",
        ReferenceViewContext {
            current: &scope,
            blocked: !state.npc_reference_panel_allowed(),
            editing: state.npc_editing(),
        },
        section,
        State::npc_reference_input,
        State::npc_reference_event,
    )
}

fn npc_link_cards(state: &State, kit: &Kit, scope: &npc_private_reference::ReferenceScope) -> El {
    use npc_identity_links::{LINK_PAGE_SIZE, LinkField, OpenLink};
    let (mode, mount_epoch) = state.npc_page_epochs(scope);
    let can_navigate = state.npc_reference_panel_allowed() && state.gm_navigation_available();
    let mut cards = col().w_full().min_w(0.).gap(8.).child(muted(
        "Accepted private links · dirty navigation asks Save, Discard or Cancel; no implicit publication.",
    ));
    for field in LinkField::ALL {
        let key = field.key();
        let offset = state.npc_link_page(field);
        let mut panel = col()
            .key(format!("npc-card-{key}"))
            .w_full()
            .min_w(0.)
            .padding(8.)
            .gap(5.)
            .fill(tint("#202c33"))
            .child(heading(field.title()));
        match state.npc_link_card(field) {
            Ok(card) => {
                if card.total == 0 {
                    panel = panel.child(muted("None"));
                }
                for (index, link) in card.rows.into_iter().enumerate() {
                    let request = OpenLink {
                        owner: scope.clone(),
                        mode_generation: mode,
                        mount_epoch,
                        field,
                        offset,
                        target: link.target.clone(),
                    };
                    panel = panel.child(
                        col()
                            .w_full()
                            .min_w(0.)
                            .gap(2.)
                            .child(
                                Button::new(link.caption())
                                    .variant(ButtonVariant::Ghost)
                                    .disabled(
                                        (!can_navigate
                                            && !(state.draft_dirty()
                                                && state.direct_record_navigation_allowed()
                                                && state.npc_reference_panel_allowed()))
                                            || !link.active,
                                    )
                                    .on_press(move |s: &mut State| s.open_npc_link(request.clone()))
                                    .build(kit)
                                    .key(format!("npc-link-{key}-{}", offset + index)),
                            )
                            .child(muted(link.status))
                            .child(muted(if link.label.is_empty() {
                                "No label".into()
                            } else {
                                link.label
                            })),
                    );
                }
                if card.total > LINK_PAGE_SIZE {
                    let a = scope.clone();
                    let b = scope.clone();
                    panel = panel
                        .child(muted(format!(
                            "Links {}–{} of {}",
                            offset + 1,
                            (offset + LINK_PAGE_SIZE).min(card.total),
                            card.total
                        )))
                        .child(
                            row()
                                .gap(5.)
                                .flex_wrap()
                                .child(
                                    Button::new("Previous links")
                                        .variant(ButtonVariant::Ghost)
                                        .disabled(
                                            offset == 0 || !state.npc_reference_panel_allowed(),
                                        )
                                        .on_press(move |s: &mut State| {
                                            s.npc_link_page_change(
                                                &a,
                                                mode,
                                                mount_epoch,
                                                field,
                                                offset,
                                                offset.saturating_sub(LINK_PAGE_SIZE),
                                            )
                                        })
                                        .build(kit)
                                        .key(format!("npc-links-{key}-prev")),
                                )
                                .child(
                                    Button::new("More links")
                                        .variant(ButtonVariant::Ghost)
                                        .disabled(
                                            offset + LINK_PAGE_SIZE >= card.total
                                                || !state.npc_reference_panel_allowed(),
                                        )
                                        .on_press(move |s: &mut State| {
                                            s.npc_link_page_change(
                                                &b,
                                                mode,
                                                mount_epoch,
                                                field,
                                                offset,
                                                offset + LINK_PAGE_SIZE,
                                            )
                                        })
                                        .build(kit)
                                        .key(format!("npc-links-{key}-next")),
                                ),
                        );
                }
            }
            Err(error) => panel = panel.child(muted(error)),
        }
        cards = cards.child(panel);
    }
    cards
}

fn npc_focal_controls(
    state: &State,
    kit: &Kit,
    scope: &npc_private_reference::ReferenceScope,
    slot: artwork_editor::Slot,
) -> Option<El> {
    use artwork_rendering::Focal;
    if !state.npc_editing() {
        return None;
    }
    let current = state.npc_focal(slot)?;
    let focal = current.unwrap_or(Focal { x: 0.5, y: 0.5 });
    let prefix = format!("npc-focal-{slot:?}");
    let epochs = state.npc_page_epochs(scope);
    let enabled = !state.blocked();
    let control = |key: &str, label: &str, value: Option<Focal>| {
        let scope = scope.clone();
        enabled_action_button(
            kit,
            &format!("{prefix}-{key}"),
            label,
            false,
            enabled,
            move |s| s.set_npc_focal(&scope, epochs, slot, value),
        )
    };
    let step = |v: f64, delta: f64| ((v * 10.0).round() + delta).clamp(0.0, 10.0) / 10.0;
    Some(
        col()
            .key(prefix.clone())
            .gap(4.)
            .child(muted(format!(
                "GM-only crop • {} · Apply page to preview; does not affect players.",
                current.map_or("Default".into(), |f| format!(
                    "{:.0}% horizontal, {:.0}% vertical",
                    f.x * 100.0,
                    f.y * 100.0
                ))
            )))
            .child(
                row()
                    .gap(4.)
                    .flex_wrap()
                    .child(control(
                        "left",
                        "Left",
                        Some(Focal {
                            x: step(focal.x, -1.0),
                            y: focal.y,
                        }),
                    ))
                    .child(control(
                        "right",
                        "Right",
                        Some(Focal {
                            x: step(focal.x, 1.0),
                            y: focal.y,
                        }),
                    ))
                    .child(control(
                        "up",
                        "Up",
                        Some(Focal {
                            x: focal.x,
                            y: step(focal.y, -1.0),
                        }),
                    ))
                    .child(control(
                        "down",
                        "Down",
                        Some(Focal {
                            x: focal.x,
                            y: step(focal.y, 1.0),
                        }),
                    ))
                    .child(control(
                        "center",
                        "Center crop",
                        Some(Focal { x: 0.5, y: 0.5 }),
                    ))
                    .child(control("reset", "Reset crop", None)),
            ),
    )
}

fn editor(state: &State, kit: &Kit, pane_id: workspace::Id, controls: El) -> El {
    use artwork_editor::Slot;
    use npc_private_reference::Section;
    let mut body = col()
        .key("npc-editor")
        .w_full()
        .min_w(0.)
        .min_h(0.)
        .padding(12.)
        .gap(14.);
    let Some(selection) = &state.selected else {
        return body.child(heading("Campaign workspace"));
    };
    let Some(scope) = state.npc_reference_scope() else {
        return body
            .child(heading(&selection.name))
            .child(muted("Accepted NPC unavailable; refresh explicitly."));
    };
    if let Some(banner) = state.private_artwork_slot_view(Slot::NpcBanner) {
        body = body.child(banner);
    }
    if let Some(controls) = npc_focal_controls(state, kit, &scope, Slot::NpcBanner) {
        body = body.child(controls);
    }
    let editing = state.npc_editing();
    body = body.child(heading(&selection.name).key("selected-npc"));
    if editing {
        let name_scope = scope.clone();
        let (mode, mount_epoch) = state.npc_page_epochs(&scope);
        body = body.child(
            muted("NPC name · used in the saved player-facing card").key("npc-name-edit-hint"),
        );
        if let Some(name) = state.npc_name_input() {
            body = body.child(
                text_input(name, type_::BODY)
                    .key("npc-identity-name")
                    .label("NPC name")
                    .single_line()
                    .w_full()
                    .min_h(34.)
                    .padding(7.)
                    .fill(tint("#263239"))
                    .border(1., tint("#677b80"))
                    .max_len(4096)
                    .on_edit(move |s: &mut State| s.npc_name_lens(&name_scope, mode, mount_epoch)),
            );
        } else {
            body = body.child(
                muted("Accepted name is retained read-only (editing limit).")
                    .key("npc-name-retained-readonly"),
            );
        }
    }
    let action_scope = scope.clone();
    if editing {
        let cancel_scope = scope.clone();
        body = body.child(
            row()
                .gap(6.)
                .flex_wrap()
                .child(
                    action_button(kit, "apply", "Apply to campaign", true, move |s| {
                        s.apply_npc_edit(&action_scope)
                    })
                    .disabled(state.blocked()),
                )
                .child(
                    action_button(kit, "discard", "Cancel", false, move |s| {
                        s.cancel_npc_edit(&cancel_scope)
                    })
                    .disabled(!state.npc_cancel_allowed()),
                )
                .key("npc-page-actions"),
        );
    } else {
        body = body.child(
            row()
                .gap(6.)
                .flex_wrap()
                .child(
                    action_button(kit, "npc-edit", "Edit NPC", true, move |s| {
                        s.begin_npc_edit(&action_scope)
                    })
                    .disabled(
                        !state.npc_reference_panel_allowed() || !state.local_edit_entry_allowed(),
                    ),
                )
                .child(
                    action_button(kit, "npc-history-undo", "Undo campaign edit", false, |s| {
                        s.step_map_history(false)
                    })
                    .disabled(state.blocked() || state.draft_dirty()),
                )
                .child(
                    action_button(kit, "npc-history-redo", "Redo campaign edit", false, |s| {
                        s.step_map_history(true)
                    })
                    .disabled(state.blocked() || state.draft_dirty()),
                )
                .key("npc-page-actions"),
        );
    }
    body = body.child(
        muted(if state.draft_dirty() {
            "Uncommitted draft — does not change the player window"
        } else if state.campaign_dirty {
            "Working campaign changed — save before publishing changes"
        } else if editing {
            "Editing a local NPC draft"
        } else {
            "Read-only NPC dossier"
        })
        .key("draft-status"),
    );
    let mut portrait = col()
        .w_full()
        .min_w(0.)
        .gap(5.)
        .key("npc-portrait-section")
        .child(heading("Portrait"))
        .child(
            state
                .private_artwork_slot_view(Slot::NpcPortrait)
                .unwrap_or_else(|| muted("No portrait selected.")),
        );
    if let Some(controls) = npc_focal_controls(state, kit, &scope, Slot::NpcPortrait) {
        portrait = portrait.child(controls);
    }
    let mut description = col()
        .w_full()
        .min_w(0.)
        .gap(6.)
        .key("npc-player-description")
        .child(heading("Description for Players").key("description-label"))
        .child(muted(
            "Player-safe only after applying and saving. Private notes never appear in Presenter.",
        ));
    if editing {
        let description_scope = scope.clone();
        description = description.child(
            text_input(&state.description, type_::BODY)
                .key("description-field")
                .label("Description for Players")
                .w_full()
                .min_h(110.)
                .padding(12.)
                .radius(8.)
                .fill(tint("#263239"))
                .border(1., tint("#677b80"))
                .color(tint("#f2e5cd"))
                .on_edit(move |s: &mut State| s.npc_description_scoped_lens(&description_scope)),
        );
    } else {
        let saved = selection.public_description();
        description = description.child(
            text(if saved.is_empty() {
                "No description for players.".to_owned()
            } else {
                saved.to_owned()
            })
            .key("description-read")
            .selectable(true)
            .font(type_::BODY)
            .color(tint("#f2e5cd"))
            .wrap(),
        );
    }
    let note_content = if editing {
        let note_scope = scope.clone();
        rich_notes_view::rich_notes_view(
            &state.npc_notes,
            "npc-notes",
            move |s: &mut State| s.npc_notes_scoped_lens(&note_scope),
            State::note_structure_allowed,
        )
    } else {
        rich_notes_view::rich_notes_read_with_navigation(
            &state.npc_notes,
            "npc-notes",
            state.mention_navigation("notes"),
        )
    };
    let notes = col()
        .key("gm-rich-notes")
        .w_full()
        .min_w(0.)
        .gap(8.)
        .padding(12.)
        .radius(8.)
        .fill(tint("#332d2c"))
        .child(
            text("PRIVATE GM NOTES")
                .font(type_::LABEL)
                .color(tint("#f0b59f"))
                .wrap(),
        )
        .child(note_content);
    let reference = npc_private_reference_panel(state, kit, Section::Narrative);
    let right = col().key("npc-linked-records").w_full().min_w(0.).gap(10.)
        .child(heading("Private tabletop token"))
        .child(state.private_artwork_slot_view(Slot::NpcToken).unwrap_or_else(|| muted("No token image selected.")))
        .child(npc_private_reference_panel(state, kit, Section::Statistics))
        .child(heading("Linked records & artwork"))
        .child(npc_link_cards(state,kit,&scope))
        .child(muted("Artwork belongs to the NPC page draft. Relationships, faction affiliations and knowledge have separate explicit commit controls."))
        .child(controls);
    if state.npc_wide_dossier(pane_id) {
        body.child(
            row()
                .key("npc-wide-dossier")
                .w_full()
                .min_w(0.)
                .gap(14.)
                .child(
                    col()
                        .key("npc-narrative-column")
                        .grow(1.)
                        .min_w(0.)
                        .gap(14.)
                        .child(portrait)
                        .child(description)
                        .child(reference)
                        .child(notes),
                )
                .child(
                    col()
                        .key("npc-links-column")
                        .grow(1.)
                        .min_w(0.)
                        .gap(14.)
                        .child(right),
                ),
        )
    } else {
        body.child(
            col()
                .key("npc-stacked-dossier")
                .w_full()
                .min_w(0.)
                .gap(14.)
                .child(portrait)
                .child(right)
                .child(description)
                .child(reference)
                .child(notes),
        )
    }
}

fn presenter_tab_panel(state: &State, kit: &Kit) -> El {
    use presenter_tabs::{Action, Request, Viewport};
    let Some(status) = state.presenter.as_ref() else {
        return muted("Save/open a campaign to manage Presenter tabs.");
    };
    let Some(guard) = state.layer_guard() else {
        return muted("Presenter unavailable.");
    };
    let button = |key: &str, label: &str, primary: bool, action: Action| {
        let request = Request {
            campaign_id: guard.campaign_id.clone(),
            expected_presentation_revision: guard.presentation_revision,
            action,
        };
        let enabled = state.presenter_ready()
            && !state.draft_dirty()
            && match &request.action {
                Action::Open { selection } => state.source_enabled(selection),
                Action::Activate { tab_id } => status
                    .tabs
                    .tabs
                    .iter()
                    .find(|t| t.id == *tab_id)
                    .is_some_and(|t| state.source_enabled(&t.selection)),
                _ => true,
            };
        let epoch = state.shell_epoch();
        enabled_action_button(kit, key, label, primary, enabled, move |s| {
            s.submit_tabs_guarded(epoch, request.clone())
        })
    };
    let label = |selection: &StageSelection| -> String {
        use presenter_controls::SpotlightSelection as S;
        let card = match selection {
            StageSelection::Npc { npc_id } => Some(S::Npc {
                npc_id: npc_id.clone(),
            }),
            StageSelection::Location { location_id } => Some(S::Location {
                location_id: location_id.clone(),
            }),
            StageSelection::Faction { faction_id } => Some(S::Faction {
                faction_id: faction_id.clone(),
            }),
            StageSelection::Item { item_id } => Some(S::Item {
                item_id: item_id.clone(),
            }),
            StageSelection::Thread { thread_id } => Some(S::Thread {
                thread_id: thread_id.clone(),
            }),
            _ => None,
        };
        if let Some(card) = card {
            return state
                .saved_presenter_sources()
                .and_then(|sources| sources.iter().find(|s| s.selection == card))
                .map_or("Unavailable saved cue".into(), |s| s.name.clone());
        }
        match selection {
            StageSelection::Map { map_id } => state
                .saved_map_sources()
                .and_then(|maps| maps.iter().find(|(id, _)| id == map_id))
                .map_or("Unavailable saved map".into(), |(_, name)| name.clone()),
            StageSelection::Scene { scene_id } => state
                .saved_scene_sources()
                .and_then(|scenes| scenes.iter().find(|s| s.id == *scene_id))
                .map_or("Unavailable Scene".into(), |s| s.gm_name.clone()),
            StageSelection::Blank {} => "Blank".into(),
            StageSelection::Inventory {} => "Inventory".into(),
            StageSelection::Directory { directory_kind } => format!("{directory_kind:?}"),
            _ => "Unavailable".into(),
        }
    };
    let mut panel = col()
        .key("presenter-tabs")
        .w_full()
        .gap(5.)
        .child(muted("Presenter tabs · Next"))
        .child(presenter_navigation::view(
            state.current_navigation(),
            kit,
            "presenter-nav",
            state.nav_admission(),
            |selection| Some(label(selection)),
            State::nav_event,
        ))
        .child(enabled_action_button(
            kit,
            "presenter-nav-refresh",
            "Refresh Presenter history",
            false,
            state.nav_admission().allowed(),
            State::refresh_nav,
        ))
        .child(button(
            "presenter-tab-open",
            "Keep Next as tab",
            false,
            Action::Open {
                selection: status.next_selection.clone(),
            },
        ));
    for (index, tab) in status.tabs.tabs.iter().enumerate() {
        let mut order = status.tabs.tabs.iter().map(|t| t.id).collect::<Vec<_>>();
        let id = tab.id;
        let mut line = row()
            .w_full()
            .gap(4.)
            .flex_wrap()
            .child(button(
                &format!("presenter-tab-activate-{id}"),
                &label(&tab.selection),
                status.tabs.active_tab_id == Some(id),
                Action::Activate { tab_id: id },
            ))
            .child(button(
                &format!("presenter-tab-close-{id}"),
                "×",
                false,
                Action::Close { tab_id: id },
            ));
        if index > 0 {
            order.swap(index - 1, index);
            line = line.child(button(
                &format!("presenter-tab-earlier-{id}"),
                "←",
                false,
                Action::Reorder { tab_ids: order },
            ));
        }
        panel = panel.child(line);
    }
    let set = |key: &str, label: &str, viewport: Option<Viewport>| {
        button(key, label, false, Action::SetViewport { viewport })
    };
    if matches!(status.next_selection, StageSelection::Map { .. }) {
        let (x, y, z) = match status.next.viewport() {
            Some(Viewport::Map {
                center_x,
                center_y,
                zoom,
            }) => (center_x, center_y, zoom),
            _ => (0.5, 0.5, 1.0),
        };
        let map = |x: f64, y: f64, z: f64| {
            Some(Viewport::Map {
                center_x: x.clamp(0., 1.),
                center_y: y.clamp(0., 1.),
                zoom: z.clamp(1., 16.),
            })
        };
        panel = panel
            .child(muted(format!(
                "Next framing: {:.0}% · {:.0}%, {:.0}%",
                z * 100.,
                x * 100.,
                y * 100.
            )))
            .child(
                row()
                    .gap(4.)
                    .flex_wrap()
                    .child(set("presenter-frame-fit", "Fit", None))
                    .child(set("presenter-frame-zoom-in", "Zoom +", map(x, y, z * 1.5)))
                    .child(set(
                        "presenter-frame-zoom-out",
                        "Zoom −",
                        map(x, y, z / 1.5),
                    ))
                    .child(set("presenter-frame-left", "←", map(x - 0.2 / z, y, z)))
                    .child(set("presenter-frame-right", "→", map(x + 0.2 / z, y, z)))
                    .child(set("presenter-frame-up", "↑", map(x, y - 0.2 / z, z)))
                    .child(set("presenter-frame-down", "↓", map(x, y + 0.2 / z, z))),
            );
    } else if matches!(
        status.next_selection,
        StageSelection::Npc { .. }
            | StageSelection::Location { .. }
            | StageSelection::Faction { .. }
            | StageSelection::Item { .. }
            | StageSelection::Thread { .. }
            | StageSelection::Inventory {}
            | StageSelection::Directory { .. }
    ) {
        let position = match status.next.viewport() {
            Some(Viewport::Scroll { position }) => position,
            _ => 0.,
        };
        panel = panel
            .child(muted(format!("Next scroll: {:.0}%", position * 100.)))
            .child(
                row()
                    .gap(4.)
                    .flex_wrap()
                    .child(set("presenter-frame-top", "Top", None))
                    .child(set(
                        "presenter-frame-scroll-up",
                        "Scroll up",
                        Some(Viewport::Scroll {
                            position: (position - 0.25).max(0.),
                        }),
                    ))
                    .child(set(
                        "presenter-frame-scroll-down",
                        "Scroll down",
                        Some(Viewport::Scroll {
                            position: (position + 0.25).min(1.),
                        }),
                    ))
                    .child(set(
                        "presenter-frame-bottom",
                        "Bottom",
                        Some(Viewport::Scroll { position: 1. }),
                    )),
            );
    }
    panel
}

fn presenter_display_choice(
    state: &State,
    kit: &Kit,
    key: &str,
    label: &str,
    pressed: bool,
    composition: bool,
) -> El {
    let epoch = state.shell_epoch();
    Button::new(label)
        .variant(ButtonVariant::Ghost)
        .pressed(pressed)
        .disabled(!state.presenter_ready())
        .on_press_tx(move |s: &mut State, tx| s.set_preview_composition(composition, epoch, tx))
        .build(kit)
        .key(key)
}
fn presenter_view_choice(
    state: &State,
    kit: &Kit,
    key: &str,
    label: &str,
    preview: PreviewMode,
) -> El {
    let scope = state.presenter_local_preview_scope();
    Button::new(label)
        .variant(ButtonVariant::Ghost)
        .pressed(state.preview_mode == preview)
        .disabled(scope.is_none())
        .on_press_tx(move |s: &mut State, tx| s.set_preview_selection(preview, scope.as_ref(), tx))
        .build(kit)
        .key(key)
}
fn presenter_panel(state: &State, kit: &Kit) -> El {
    let status = state.presenter.as_ref();
    let (preview_label, preview_frame) = match state.preview_mode {
        PreviewMode::Live => ("LIVE • checkpoint", status.map(|s| &s.live)),
        PreviewMode::Next => ("NEXT • staged", status.map(|s| &s.next)),
    };
    let action = |key: &str, label: &str, primary: bool, action| {
        enabled_action_button(
            kit,
            key,
            label,
            primary,
            state.presenter_action_enabled(action),
            move |s| s.present(action),
        )
    };
    let lifecycle_gm_only = state
        .workspace
        .as_ref()
        .and_then(|w| w.focused_tab())
        .is_some_and(|tab| {
            state.editor_archived(&tab.destination)
                || matches!(
                    tab.destination,
                    workspace::Destination::Directory { .. }
                        | workspace::Destination::Settings {}
                        | workspace::Destination::Record {
                            record_kind: workspace::RecordKind::Creature
                                | workspace::RecordKind::CreatureDefinition,
                            ..
                        }
                )
                || (tab.destination.record_target().is_some()
                    && state.focused_record_scope().is_none())
        });
    let story_focused = state
        .workspace
        .as_ref()
        .and_then(|w| w.focused_tab())
        .is_some_and(|tab| {
            matches!(
                tab.destination,
                workspace::Destination::Record {
                    record_kind: workspace::RecordKind::Session,
                    ..
                } | workspace::Destination::Directory {
                    directory: workspace::DirectoryKind::Items
                }
            )
        });
    let selected_archived = state
        .workspace
        .as_ref()
        .and_then(|w| w.focused_tab())
        .is_some_and(|tab| state.editor_archived(&tab.destination));
    let (stage_key, stage_label) = if selected_archived {
        ("stage-archived-disabled", "Archived · restore to stage")
    } else {
        match state
            .workspace
            .as_ref()
            .and_then(|w| w.focused_tab())
            .map(|tab| &tab.destination)
        {
            Some(workspace::Destination::Inventory {}) => {
                ("stage-inventory", "Stage saved inventory")
            }
            Some(workspace::Destination::Record {
                record_kind: workspace::RecordKind::Scene,
                record_id,
            }) => {
                if state
                    .saved_scene_sources()
                    .is_some_and(|s| s.iter().any(|s| s.id == *record_id))
                {
                    ("stage-scene", "Stage saved Scene")
                } else {
                    ("stage-scene-unsaved", "Save Scene before staging")
                }
            }
            Some(workspace::Destination::Record {
                record_kind: workspace::RecordKind::Location,
                ..
            }) => ("stage-location", "Stage saved location"),
            Some(workspace::Destination::Record {
                record_kind: workspace::RecordKind::Faction,
                ..
            }) => ("stage-faction", "Stage saved faction"),
            Some(workspace::Destination::Record {
                record_kind: workspace::RecordKind::Session,
                ..
            }) => ("stage-story-disabled", "GM-only session"),
            Some(workspace::Destination::Record {
                record_kind: workspace::RecordKind::Item,
                record_id,
            }) => {
                if state
                    .saved_card_title(&public_card_editor::Target {
                        kind: public_card_editor::Kind::Item,
                        id: record_id.clone(),
                    })
                    .is_some()
                {
                    ("stage-item-card", "Stage saved item card")
                } else {
                    ("stage-card-unavailable", "Configure, reveal and Save card")
                }
            }
            Some(workspace::Destination::Record {
                record_kind: workspace::RecordKind::Thread,
                record_id,
            }) => {
                if state
                    .saved_card_title(&public_card_editor::Target {
                        kind: public_card_editor::Kind::Thread,
                        id: record_id.clone(),
                    })
                    .is_some()
                {
                    ("stage-thread-card", "Stage saved story card")
                } else {
                    ("stage-card-unavailable", "Configure, reveal and Save card")
                }
            }
            Some(workspace::Destination::Directory {
                directory: workspace::DirectoryKind::Items,
            }) => ("stage-item-disabled", "GM-only item catalog"),
            _ if state.active_map.is_some() => ("stage-map", "Stage saved map"),
            _ => ("stage-npc", "Stage saved NPC"),
        }
    };
    let can_stage = state.stage_enabled()
        && !story_focused
        && !lifecycle_gm_only
        && stage_key != "stage-scene-unsaved"
        && stage_key != "stage-card-unavailable"
        && !(matches!(stage_key, "stage-item-card" | "stage-thread-card")
            && state.public_card_dirty());
    if state.shell_mode == shell_shortcuts::Mode::Gm {
        return row()
            .key("presenter-panel")
            .w_full()
            .min_h(32.)
            .gap(6.)
            .padding(6.)
            .center_y()
            .flex_wrap()
            .child(stage_button(
                kit,
                stage_key,
                stage_label,
                true,
                if can_stage {
                    state.stage_current_intent()
                } else {
                    None
                },
            ))
            .child(stage_button(
                kit,
                "stage-blank",
                "Stage blank",
                false,
                state.stage_intent(StageSelection::Blank {}),
            ));
    }
    let mut body = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(5.)
                .child(heading("Presenter").grow(1.0))
                .child(action_button(
                    kit,
                    "presenter-output-toggle",
                    state.output_label(),
                    false,
                    State::toggle_output_controls,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.)
                .flex_wrap()
                .child(stage_button(
                    kit,
                    "stage-blank",
                    "Stage blank",
                    false,
                    state.stage_intent(StageSelection::Blank {}),
                ))
                .child(stage_button(
                    kit,
                    "stage-directory-characters",
                    "Characters",
                    false,
                    state.stage_intent(StageSelection::Directory {
                        directory_kind: DirectoryKind::Characters,
                    }),
                ))
                .child(stage_button(
                    kit,
                    "stage-directory-locations",
                    "Locations",
                    false,
                    state.stage_intent(StageSelection::Directory {
                        directory_kind: DirectoryKind::Locations,
                    }),
                ))
                .child(stage_button(
                    kit,
                    "stage-directory-factions",
                    "Factions",
                    false,
                    state.stage_intent(StageSelection::Directory {
                        directory_kind: DirectoryKind::Factions,
                    }),
                ))
                .child(stage_button(
                    kit,
                    "stage-saved-inventory",
                    "Inventory",
                    false,
                    state.stage_intent(StageSelection::Inventory {}),
                )),
        )
        .child(
            row()
                .gap(8.0)
                .child(action(
                    "discard-next",
                    "Discard Next",
                    false,
                    PresenterAction::Discard,
                ))
                .child(action(
                    "new-presentation",
                    "New presentation",
                    false,
                    PresenterAction::New,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(4.)
                .child(presenter_display_choice(
                    state,
                    kit,
                    "presenter-preview-mode",
                    "Preview",
                    !state.show_layer_controls,
                    false,
                ))
                .child(presenter_display_choice(
                    state,
                    kit,
                    "presenter-compose-mode",
                    "Composition",
                    state.show_layer_controls,
                    true,
                )),
        );
    if state.show_output_controls {
        let mut outputs=col().key("presenter-output-controls").w_full().gap(5.)
            .child(muted("Choose output explicitly while stopped. A projector stays blank until its actual monitor and fullscreen are verified. Fullscreen may cover this GM window; Escape stops the projector."))
            .child(action_button(kit,"presenter-output-windowed","Windowed preview",matches!(state.output_policy(),projector_policy::Output::Windowed),State::choose_windowed_output).disabled(!state.output_selectable()));
        for (index, display) in state.output_displays().iter().enumerate() {
            let target = display.monitor.clone();
            let label = display.label();
            let supported = state.can_choose_monitor(&target);
            outputs=outputs.child(action_button(kit,&format!("presenter-output-monitor-{index}"),&label,
                matches!(state.output_policy(),projector_policy::Output::Projector(chosen) if chosen==&target),
                move|s|s.choose_projector_output(target.clone())).disabled(!supported));
        }
        body = body.child(outputs);
    }
    if let Some(notice) = state.output_notice() {
        body = body.child(muted(notice).key("presenter-output-notice"));
    }
    body = body.child(presenter_tab_panel(state, kit));
    if state.heartbeat_suppressed() {
        body = body.child(
            action_button(
                kit,
                "presenter-heartbeat-rearm",
                "Retry time checkpoint scheduling",
                false,
                State::rearm_heartbeat,
            )
            .disabled(state.blocked()),
        );
    }
    if state.show_layer_controls {
        if let (Some(status), Some(guard)) = (status, state.layer_guard()) {
            body = body.child(presenter_controls::presenter_controls_view(
                ViewProps {
                    guard: &guard,
                    next: &status.next_layers,
                    saved_sources: state.saved_presenter_sources(),
                    filter: &state.presenter_source_filter,
                    hint_remaining_ms: status.next_hint_remaining_ms,
                    blocked: state.blocked(),
                    prefix: "presenter-layer",
                    kit,
                },
                |s: &mut State| &mut s.presenter_source_filter,
                State::submit_layer_request,
            ));
        } else {
            body = body.child(muted(
                "Save/open a campaign and refresh Presenter before preparing composition.",
            ));
        }
    } else {
        body = body.child(
            col()
                .key("presenter-preview-content")
                .w_full()
                .gap(10.0)
                .child(muted("GM PREVIEW • Only one view is shown at a time"))
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(presenter_view_choice(
                            state,
                            kit,
                            "preview-live",
                            "View Live",
                            PreviewMode::Live,
                        ))
                        .child(presenter_view_choice(
                            state,
                            kit,
                            "preview-next",
                            "View Next",
                            PreviewMode::Next,
                        )),
                )
                .child(muted(preview_label).key("preview-mode"))
                .child(frame_view(
                    preview_frame,
                    match state.preview_mode {
                        PreviewMode::Live => state.presenter_live_map.as_ref(),
                        PreviewMode::Next => state.presenter_next_map.as_ref(),
                    }
                    .map(|r| r.pixels()),
                    match state.preview_mode {
                        PreviewMode::Live => &state.presenter_live_images,
                        PreviewMode::Next => &state.presenter_next_images,
                    },
                    "gm-preview",
                    false,
                    state.preview_hint_opacity(),
                )),
        );
    }

    if let Some(status) = status {
        body = body.child(
            muted(format!(
                "Presentation revision {} · {}s elapsed",
                status.presentation_revision,
                status.elapsed_ms / 1000
            ))
            .key("presenter-revision-detail"),
        );
        // Selectors are part of GM checkpoint state only. Showing whether the
        // selections agree helps distinguish a staged record from a held one.
        body = body.child(muted(
            if status.live_selection == status.next_selection
                && status.live_layers == status.next_layers
            {
                "Live and Next use the same base and composition settings."
            } else {
                "Next differs from the held Live selection or composition."
            },
        ));
    }
    col()
        .key("presenter-panel")
        .grow(1.)
        .min_w(0.)
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .fill(tint("#172128"))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .key("presenter-scroll")
                .scroll(ScrollSpec::default())
                .child(body),
        )
}

fn presenter_sources(state: &State, kit: &Kit) -> El {
    use presenter_controls::SpotlightSelection as S;
    let mut list = col()
        .key("presenter-saved-sources")
        .w_full()
        .gap(5.)
        .child(heading("Saved cues"));
    for (index, source) in state
        .saved_presenter_sources()
        .unwrap_or(&[])
        .iter()
        .enumerate()
    {
        let selection = match &source.selection {
            S::Npc { npc_id } => StageSelection::Npc {
                npc_id: npc_id.clone(),
            },
            S::Location { location_id } => StageSelection::Location {
                location_id: location_id.clone(),
            },
            S::Faction { faction_id } => StageSelection::Faction {
                faction_id: faction_id.clone(),
            },
            S::Item { item_id } => StageSelection::Item {
                item_id: item_id.clone(),
            },
            S::Thread { thread_id } => StageSelection::Thread {
                thread_id: thread_id.clone(),
            },
        };
        list = list.child(stage_button(
            kit,
            &format!("presenter-source-{index}"),
            &source.name,
            false,
            state.stage_intent(selection),
        ));
    }
    for (index, scene) in state
        .saved_scene_sources()
        .unwrap_or(&[])
        .iter()
        .enumerate()
    {
        let selection = StageSelection::Scene {
            scene_id: scene.id.clone(),
        };
        list = list.child(stage_button(
            kit,
            &format!("presenter-scene-{index}"),
            &scene.gm_name,
            false,
            state.stage_intent(selection),
        ));
    }
    for (index, (id, name)) in state.saved_map_sources().unwrap_or(&[]).iter().enumerate() {
        let selection = StageSelection::Map { map_id: id.clone() };
        list = list.child(stage_button(
            kit,
            &format!("presenter-map-{index}"),
            name,
            false,
            state.stage_intent(selection),
        ));
    }
    col()
        .key("presenter-sidebar")
        .w(state.sidebar_width())
        .fill(tint("#172128"))
        .h_full()
        .min_h(0.)
        .padding(12.)
        .scroll(ScrollSpec::default())
        .child(sidebar_width_buttons(state, kit))
        .child(list)
}
fn sidebar_width_buttons(state: &State, kit: &Kit) -> El {
    let preference = state.sidebar_preference();
    let prefix = if state.shell_mode == shell_shortcuts::Mode::Gm {
        "gm"
    } else {
        "presenter"
    };
    let button = |suffix: &str, label: &str, delta: f64| {
        let scope = state.sidebar_scope();
        let proposal = workspace::Sidebar {
            open: preference.open,
            width: (preference.width + delta).clamp(200., 400.),
        };
        enabled_action_button(
            kit,
            &format!("{prefix}-sidebar-{suffix}"),
            label,
            false,
            scope.is_some() && preference != proposal,
            move |s| s.change_sidebar(scope.as_ref(), proposal),
        )
    };
    row()
        .key(format!("{prefix}-sidebar-width-controls"))
        .gap(4.)
        .center_y()
        .child(button("narrower", "Narrower", -24.))
        .child(button("wider", "Wider", 24.))
}
fn sidebar_handle(state: &State) -> El {
    let scope = state.sidebar_scope();
    let prefix = if state.shell_mode == shell_shortcuts::Mode::Gm {
        "gm"
    } else {
        "presenter"
    };
    let handle = rune::el()
        .key(format!("{prefix}-sidebar-resize"))
        .label("Resize sidebar")
        .w(6.)
        .h_full()
        .fill(tint("#34454e"));
    if scope.is_some() {
        handle
            .pointer_buttons([rune::PointerButton::Primary])
            .on_drag(move |s: &mut State, drag, _| s.sidebar_drag(scope.as_ref(), drag))
    } else {
        handle.inert()
    }
}
fn shell_bar(state: &State, kit: &Kit) -> El {
    let gm = state.shell_mode == shell_shortcuts::Mode::Gm;
    let mode_button = |mode, key, label| {
        Button::new(label)
            .variant(ButtonVariant::Ghost)
            .pressed(state.shell_mode == mode)
            .disabled(!state.mode_navigation_allowed())
            .on_press_tx(move |s: &mut State, tx| s.set_shell_mode(mode, tx))
            .build(kit)
            .key(key)
    };
    let sidebar_scope = state.sidebar_scope();
    let sidebar = state.sidebar_preference();
    let mut left = row()
        .key("shell-nav-cluster")
        .w(0.)
        .grow(1.)
        .min_w(0.)
        .gap(4.)
        .center_y()
        .flex_wrap()
        .child(enabled_action_button(
            kit,
            if gm {
                "workspace-sidebar"
            } else {
                "presenter-sidebar-toggle"
            },
            if sidebar.open {
                "Hide sidebar"
            } else {
                "Show sidebar"
            },
            false,
            sidebar_scope.is_some(),
            move |s| {
                s.change_sidebar(
                    sidebar_scope.as_ref(),
                    workspace::Sidebar {
                        open: !sidebar.open,
                        width: sidebar.width,
                    },
                )
            },
        ));
    if gm {
        let ws = state.workspace.as_ref();
        for (key, label, direction, available) in [
            (
                "workspace-back",
                "Back",
                workspace::Direction::Back,
                ws.is_some_and(|w| w.can_go_back),
            ),
            (
                "workspace-forward",
                "Forward",
                workspace::Direction::Forward,
                ws.is_some_and(|w| w.can_go_forward),
            ),
        ] {
            let scope = state.gm_shell_nav_scope();
            left = left.child(enabled_action_button(
                kit,
                key,
                label,
                false,
                available
                    && (scope.is_some()
                        || state.draft_dirty() && state.draft_navigation_prompt_available()),
                move |s| s.gm_shell_nav(scope.as_ref(), direction),
            ));
        }
        if state.gm_navigation_pending() {
            left = left.child(muted("Navigation waiting…").key("gm-navigation-pending"));
        }
        left = left.child(
            Button::new(
                ws.and_then(|w| {
                    w.state
                        .layouts
                        .iter()
                        .find(|l| l.id == w.state.active_layout)
                        .map(|l| {
                            format!(
                                "{}{} ⌄",
                                l.name.chars().take(20).collect::<String>(),
                                if w.layout_dirty { " *" } else { "" }
                            )
                        })
                })
                .unwrap_or_else(|| "Layouts ⌄".into()),
            )
            .variant(ButtonVariant::Ghost)
            .disabled(!state.palette_allowed())
            .on_press_tx(|s: &mut State, tx| s.open_palette(command_palette::Kind::Layout, tx))
            .build(kit)
            .key("layout-switcher-open"),
        );
    } else {
        for (key, label, direction) in [
            (
                "presenter-nav-back",
                "Back",
                presenter_navigation::Direction::Back,
            ),
            (
                "presenter-nav-forward",
                "Forward",
                presenter_navigation::Direction::Forward,
            ),
        ] {
            left = left.child(presenter_navigation::navigation_button(
                state.current_navigation(),
                kit,
                key,
                label,
                state.nav_admission(),
                presenter_navigation::Action::Navigate { direction },
                State::nav_event,
            ));
        }
    }
    let center = Button::new("Search…")
        .variant(ButtonVariant::Ghost)
        .disabled(!state.palette_allowed())
        .on_press_tx(|s: &mut State, tx| s.open_palette(command_palette::Kind::Search, tx))
        .build(kit)
        .key("command-search-open");
    let status = state.presenter.as_ref();
    let label = if state.output_cleared_pending_stop() {
        "Output cleared • Stop unconfirmed"
    } else {
        match status {
            None => "No Presenter state",
            Some(s) => match s.status {
                Playback::Stopped if s.checkpoint_paused => "Stopped • paused checkpoint",
                Playback::Stopped => "Stopped • saved checkpoint",
                Playback::Live => "Live",
                Playback::Paused => "Paused • Live held",
            },
        }
    };
    let action = |key, label, primary, action| {
        enabled_action_button(
            kit,
            key,
            label,
            primary,
            state.presenter_action_enabled(action),
            move |s| s.present(action),
        )
    };
    let settings_scope = state.settings_scope();
    let right = row()
        .key("shell-presentation-cluster")
        .w(0.)
        .grow(1.)
        .min_w(0.)
        .gap(4.)
        .center_y()
        .flex_wrap()
        .justify_end()
        .child(mode_button(
            shell_shortcuts::Mode::Gm,
            "shell-mode-gm",
            "GM workspace",
        ))
        .child(mode_button(
            shell_shortcuts::Mode::Presenter,
            "shell-mode-presenter",
            "Presenter workspace",
        ))
        .child(action("play", "Play", true, PresenterAction::Play))
        .child(action("pause", "Pause", false, PresenterAction::Pause))
        .child(action("resume", "Resume", false, PresenterAction::Resume))
        .child(action("stop", "Stop", false, PresenterAction::Stop))
        .child(muted(label).key("presenter-status"))
        .child(
            muted(format!(
                "Checkpoint elapsed: {} s",
                status.map(|s| s.elapsed_ms / 1000).unwrap_or(0)
            ))
            .key("presenter-elapsed"),
        )
        .child(enabled_action_button(
            kit,
            "keyboard-help-open",
            "Keyboard help",
            false,
            state.shell_mode_allowed() || state.show_keyboard_help,
            State::toggle_keyboard_help,
        ))
        .child(
            Button::new("Settings")
                .variant(ButtonVariant::Ghost)
                .disabled(settings_scope.is_none())
                .on_press_tx(move |s: &mut State, tx| s.open_settings(settings_scope.as_ref(), tx))
                .build(kit)
                .key("settings-open"),
        );
    row()
        .key("shell-mode-bar")
        .w_full()
        .padding(6.)
        .gap(6.)
        .center_y()
        .child(left)
        .child(center)
        .child(right)
}
fn keyboard_help(state: &State, kit: &Kit) -> El {
    let mut panel = col()
        .key("keyboard-help")
        .w_full()
        .padding(8.)
        .gap(4.)
        .child(heading("Keyboard help"));
    for line in shell_shortcuts::help(
        rune::KeyPlatform::current(),
        state.shell_mode,
        State::shell_features(),
    ) {
        panel = panel.child(muted(format!("{} · {}", line.keys, line.description)));
    }
    panel.child(enabled_action_button(
        kit,
        "keyboard-help-close",
        "Close help",
        false,
        true,
        State::toggle_keyboard_help,
    ))
}
fn palette_view(state: &State, kit: &Kit, p: &command_palette::Palette) -> El {
    use command_palette::{Choice, Kind, Manage};
    use workspace::Disposition;
    let epoch = p.epoch;
    let w = state.workspace.as_ref().expect("current palette workspace");
    let mut dialog = col()
        .key("command-palette")
        .w_full()
        .max_w(800.)
        .gap(10.)
        .padding(18.)
        .fill(tint("#202c33"));
    let title = match p.kind {
        Kind::Search => "Global search and commands",
        Kind::Layout => "Switch named layout",
        Kind::Manager => "Manage named layouts",
    };
    dialog = dialog
        .child(heading(title))
        .child(muted("GM only · Player output is unchanged"));
    if let Some(c) = &p.confirm {
        dialog = dialog.child(text(&c.label).wrap().key("palette-confirm-label"));
        if state.blocked() {
            dialog = dialog.child(
                muted("Wait for the outstanding Host checkpoint before confirming.")
                    .key("palette-confirm-busy"),
            );
        }
        let decision = |key: &str, label: &str, d| {
            Button::new(label)
                .variant(ButtonVariant::Contrast)
                .disabled(state.blocked())
                .on_press_tx(move |s: &mut State, tx| s.palette_confirm(epoch, d, tx))
                .build(kit)
                .key(key)
        };
        let mut choices = row().gap(8.);
        if c.switch {
            choices = choices
                .child(decision(
                    "palette-confirm-save",
                    "Save and switch",
                    Disposition::Save,
                ))
                .child(decision(
                    "palette-confirm-discard",
                    "Discard and switch",
                    Disposition::Discard,
                ));
        } else {
            choices = choices.child(decision(
                "palette-confirm-yes",
                "Confirm",
                Disposition::Save,
            ));
        }
        dialog = dialog.child(choices.child(decision(
            "palette-confirm-cancel",
            if c.switch { "Keep editing" } else { "Cancel" },
            Disposition::KeepEditing,
        )));
    } else {
        let field_label = if p.kind == Kind::Manager {
            "Layout name"
        } else {
            "Search"
        };
        dialog = dialog.child(input(&p.field, "palette-input", field_label, move |s| {
            s.palette_input(epoch)
        }));
        if let Some(err) = &p.error {
            dialog = dialog.child(text(err).key("palette-error").wrap());
        }
        if p.kind == Kind::Manager {
            let active = w
                .state
                .layouts
                .iter()
                .find(|l| l.id == w.state.active_layout)
                .map(|l| l.name.as_str())
                .unwrap_or("");
            dialog = dialog.child(
                muted(format!(
                    "Active layout: {active}{}",
                    if w.layout_dirty {
                        " · unsaved changes"
                    } else {
                        " · saved"
                    }
                ))
                .key("palette-active-layout"),
            );
            let action = |key: &str, label: &str, a: Manage, enabled: bool| {
                let expected = p.field.text.clone();
                Button::new(label)
                    .variant(ButtonVariant::Ghost)
                    .disabled(!enabled || state.blocked())
                    .on_press_tx(move |s: &mut State, tx| s.palette_manage(epoch, &expected, a, tx))
                    .build(kit)
                    .key(key)
            };
            dialog = dialog.child(
                row()
                    .gap(4.)
                    .flex_wrap()
                    .child(action("palette-create", "New layout", Manage::Create, true))
                    .child(action(
                        "palette-save",
                        "Save changes",
                        Manage::Save,
                        w.layout_dirty,
                    ))
                    .child(action(
                        "palette-save-as",
                        "Save as new",
                        Manage::SaveAs,
                        true,
                    ))
                    .child(action(
                        "palette-rename",
                        "Rename active",
                        Manage::Rename,
                        true,
                    ))
                    .child(action(
                        "palette-revert",
                        "Revert to saved",
                        Manage::Revert,
                        w.layout_dirty,
                    )),
            );
            let mut list = col().gap(4.);
            for l in &w.state.layouts {
                if l.id != w.state.active_layout {
                    list = list.child(action(
                        &format!("palette-delete-{}", l.id),
                        &format!("Delete {}", l.name),
                        Manage::Delete(l.id),
                        true,
                    ));
                }
            }
            dialog = dialog.child(list.max_h(280.).scroll(ScrollSpec::default()));
        } else {
            if p.pending.is_some() {
                dialog = dialog.child(muted("Searching…"));
            }
            if let Some((q, page)) = &p.page
                && q.query.query == p.field.text
                && page.next_offset.is_some()
            {
                dialog=dialog.child(muted(format!("Showing first {} of {} matches. Narrow your query or use the Search directory for more results.",page.records.len(),page.total)));
            }
            let choices = p.choices(w);
            if choices.is_empty() && p.pending.is_none() {
                dialog = dialog.child(muted("No matching commands or records."));
            }
            let mut list = col().gap(4.);
            for (i, c) in choices.into_iter().enumerate() {
                let label = match &c {
                    Choice::Layout(id) => w
                        .state
                        .layouts
                        .iter()
                        .find(|l| l.id == *id)
                        .map(|l| {
                            format!(
                                "{}{}",
                                l.name,
                                if *id == w.state.active_layout {
                                    if w.layout_dirty {
                                        " · current, unsaved"
                                    } else {
                                        " · current"
                                    }
                                } else {
                                    ""
                                }
                            )
                        })
                        .unwrap_or_default(),
                    Choice::New => "Create new layout…".into(),
                    Choice::Manage => "Manage layouts".into(),
                    Choice::Record(h) => format!(
                        "{} · {}{}",
                        h.display_name(),
                        h.target.kind.wire(),
                        h.display_path()
                            .map(|s| format!(" · {s}"))
                            .unwrap_or_default()
                    ),
                };
                let expected = p.field.text.clone();
                list = list.child(
                    Button::new(label)
                        .variant(if i == p.selected {
                            ButtonVariant::Contrast
                        } else {
                            ButtonVariant::Ghost
                        })
                        .pressed(i == p.selected)
                        .disabled(!state.palette_choice_allowed(epoch, &c))
                        .on_press_tx(move |s: &mut State, tx| {
                            s.palette_choose(epoch, &expected, c.clone(), tx)
                        })
                        .build(kit)
                        .key(format!("palette-result-{i}")),
                );
            }
            dialog = dialog.child(
                list.key("palette-results")
                    .max_h(440.)
                    .scroll(ScrollSpec::default()),
            );
        }
    }
    dialog = dialog.child(
        Button::new("Close palette")
            .variant(ButtonVariant::Ghost)
            .on_press_tx(move |s: &mut State, tx| s.close_palette(epoch, tx))
            .build(kit)
            .key("palette-close"),
    );
    col()
        .key("gm-palette-window")
        .w_full()
        .h_full()
        .padding(16.)
        .gap(12.)
        .fill(tint("#1c262d"))
        .child(
            row()
                .w_full()
                .gap(8.)
                .child(heading("Campaign Manager").grow(1.))
                .child(enabled_action_button(
                    kit,
                    "palette-stop",
                    "Stop presentation",
                    false,
                    state.presenter_action_enabled(PresenterAction::Stop),
                    |s| s.present(PresenterAction::Stop),
                )),
        )
        .child(
            dialog.on_key_preview(move |s: &mut State, event, tx| s.palette_key(epoch, event, tx)),
        )
}
fn settings_view(
    state: &State,
    kit: &Kit,
    epoch: u64,
    field: Option<&client::CampaignFieldSet>,
) -> El {
    let mut panel = col()
        .key("campaign-settings")
        .w_full()
        .max_w(800.)
        .gap(12.)
        .padding(18.)
        .fill(tint("#202c33"))
        .child(heading("Campaign settings"))
        .child(heading("Current statblock field set"));
    if let Some(field) = field {
        panel = panel
            .child(text(field.label()).key("settings-field-name"))
            .child(
                text(format!("Field-set ID: {}", field.id))
                    .wrap()
                    .key("settings-field-id"),
            )
            .child(text(format!("Version: {}", field.version)).key("settings-field-version"));
    } else {
        panel = panel.child(
            text("Field-set identity unavailable from this host.").key("settings-field-name"),
        );
    }
    panel = panel
        .child(muted(
            "Read only · v1 does not support changing the field set.",
        ))
        .child(
            Button::new("Close settings")
                .variant(ButtonVariant::Ghost)
                .on_press_tx(move |s: &mut State, tx| s.close_settings(epoch, tx))
                .build(kit)
                .key("settings-close"),
        );
    col()
        .key("gm-settings-window")
        .w_full()
        .h_full()
        .padding(16.)
        .gap(12.)
        .fill(tint("#1c262d"))
        .child(
            row()
                .w_full()
                .gap(8.)
                .child(heading("Campaign Manager").grow(1.))
                .child(enabled_action_button(
                    kit,
                    "settings-stop",
                    "Stop presentation",
                    false,
                    state.presenter_action_enabled(PresenterAction::Stop),
                    |s| s.present(PresenterAction::Stop),
                )),
        )
        .child(
            panel.on_key_preview(move |s: &mut State, event, tx| s.settings_key(epoch, event, tx)),
        )
}
fn view(state: &State, _: &mut Cx<State>) -> El {
    let kit = Kit::neutral(true);
    if let Some((epoch, field)) = state.settings_view() {
        state.invalidate_directory_scroll_mount();
        return settings_view(state, &kit, epoch, field);
    }
    if let Some(p) = state.palette.as_ref()
        && state.workspace.is_some()
    {
        state.invalidate_directory_scroll_mount();
        return palette_view(state, &kit, p);
    }
    let mut layout = col()
        .key("gm-window")
        .w_full()
        .h_full()
        .fill(tint("#1c262d"))
        .child(
            if state.blocked() && !state.lifecycle_recovery_input_only() {
                lifecycle(state, &kit).inert()
            } else {
                lifecycle(state, &kit)
            },
        );
    if state.show_recovery {
        let mut automatic = col().gap(4.).padding(8.)
            .child(text("Automatic crash recovery"))
            .child(muted("Private snapshots of accepted unsaved authoring and bounded local editor fields. Choose a snapshot, then inspect and explicitly restore it as a detached draft."))
            .child(enabled_action_button(&kit, "recovery-auto-list", "Find automatic snapshots", false, !state.recovery_guard(false).blocked, State::list_auto_recovery));
        if let Some(list) = state.auto_recovery_list() {
            if list.snapshots.is_empty() {
                automatic = automatic.child(muted("No automatic snapshots found."));
            }
            for (i, summary) in list.snapshots.iter().enumerate() {
                let path = summary.path.clone();
                automatic = automatic.child(enabled_action_button(
                    &kit,
                    &format!("recovery-auto-{i}"),
                    &format!(
                        "{} · {} · revision {}",
                        summary.campaign_name, summary.captured_at, summary.captured_revision
                    ),
                    false,
                    !state.recovery_guard(false).blocked,
                    move |s| s.select_auto_recovery(&path),
                ));
            }
            for warning in &list.warnings {
                automatic = automatic.child(muted(warning.clone()));
            }
        }
        layout = layout.child(automatic);
        let panel = recovery_view::recovery_view(
            &state.recovery_view,
            &state.recovery_guard(false),
            &kit,
            "recovery",
            State::recovery_input,
            State::recovery_action,
        )
        .key("recovery-panel");
        // Elapsed-only heartbeat blocks authoritative actions but must not
        // unmount or inert the local focused filename/IME field.
        layout = layout.child(if state.workspace_input_blocked() {
            panel.inert()
        } else {
            panel
        });
    }
    if let Some(draft) = state.draft_transition_view(&kit) {
        layout = layout.child(draft);
    }
    if let Some(banner) = pending_banner(state, &kit) {
        layout = layout.child(if state.busy() || state.dialog_pending() {
            banner.inert()
        } else {
            banner
        });
    }
    if let Some(path) = state.published_path() {
        layout = layout.child(
            row()
                .padding(6.)
                .gap(6.)
                .child(muted(format!("Published but not adopted: {path}")).grow(1.0))
                .child(action_button(
                    &kit,
                    "published-open-path",
                    "Use published folder",
                    false,
                    State::use_published_path,
                )),
        );
    }
    if state.host_check_visible() {
        // Keep the accepted-host row stationary through transient worker activity.
        layout = layout.child(row().key("host-check-row").padding(6.).child(
            enabled_action_button(
                &kit,
                "check-host-state",
                "Check host state",
                false,
                state.can_check_host(),
                State::check_host_state,
            ),
        ));
    }
    if let Some(message) = state.restart_waiting_message() {
        layout = layout.child(muted(message).key("host-restart-wait").wrap());
    }
    if state.can_restart() {
        let controls = if state.restart_armed() {
            row()
                .gap(6.)
                .child(
                    muted("Start a new empty owned host? Uncertain changes will not be replayed.")
                        .grow(1.0),
                )
                .child(action_button(
                    &kit,
                    "cancel-host-restart",
                    "Cancel",
                    false,
                    State::cancel_restart,
                ))
                .child(action_button(
                    &kit,
                    "confirm-host-restart",
                    "Confirm restart",
                    true,
                    State::confirm_restart,
                ))
        } else {
            row().child(action_button(
                &kit,
                "review-host-restart",
                "Review host restart",
                true,
                State::review_restart,
            ))
        };
        layout = layout.child(controls.key("host-restart-controls").padding(6.));
    }
    if let Some(notice) = &state.retired_host_notice {
        layout = layout.child(
            text(notice.clone())
                .key("retired-host-notice")
                .selectable(true)
                .wrap(),
        );
    }
    if !state.retired_host_texts.is_empty() {
        let npc_recovery = state.npc_text_recovery_offer();
        let npc_note_leaf_recovery = state.npc_note_leaf_recovery_offer();
        let dossier_recovery = state.dossier_recovery_offer();
        let item_recovery = state.item_recovery_offer();
        let session_capture_recovery = state.session_capture_recovery_offer();
        let session_metadata_recovery = state.session_metadata_recovery_offer();
        let session_beat_title_recovery = state.session_beat_title_recovery_offer();
        let session_beat_note_leaf_recovery = state.session_beat_note_leaf_recovery_offer();
        let session_note_leaf_recovery = state.session_note_leaf_recovery_offer();
        let session_place_note_recovery = state.session_place_note_recovery_offer();
        let thread_reminder_recovery = state.thread_reminder_recovery_offer();
        let thread_note_leaf_recovery = state.thread_note_leaf_recovery_offer();
        let mut drafts = col()
            .padding(8.)
            .child(muted("Retained local text (copy before explicit discard)"));
        for (index, (label, value)) in state.retired_host_texts.iter().enumerate() {
            if (npc_recovery.is_some() && State::is_npc_text_recovery_metadata(label))
                || (npc_note_leaf_recovery.is_some()
                    && State::is_npc_note_leaf_recovery_metadata(label))
                || (dossier_recovery.is_some() && State::is_dossier_recovery_metadata(label))
                || (item_recovery.is_some() && State::is_item_recovery_metadata(label))
                || (session_capture_recovery.is_some()
                    && State::is_session_capture_recovery_metadata(label))
                || (session_metadata_recovery.is_some()
                    && State::is_session_metadata_recovery_metadata(label))
                || (session_beat_title_recovery.is_some()
                    && State::is_session_beat_title_recovery_metadata(label))
                || (session_beat_note_leaf_recovery.is_some()
                    && State::is_session_beat_note_leaf_recovery_metadata(label))
                || (session_note_leaf_recovery.is_some()
                    && State::is_session_note_leaf_recovery_metadata(label))
                || (session_place_note_recovery.is_some()
                    && State::is_session_place_note_recovery_metadata(label))
                || (thread_reminder_recovery.is_some()
                    && State::is_thread_reminder_recovery_metadata(label))
                || (thread_note_leaf_recovery.is_some()
                    && State::is_thread_note_leaf_recovery_metadata(label))
            {
                continue;
            }
            let preview: String = value.chars().take(2048).collect();
            drafts = drafts
                .child(muted(label.clone()))
                .child(text(preview.clone()).selectable(true).wrap());
            if preview.len() < value.len() {
                // Avoid making the text renderer shape multi-megabyte JSON.
                // Copy remains an explicit private GM gesture, never automatic.
                let owner = label.clone();
                let expected = crate::state::recovery_text_fingerprint(value);
                drafts = drafts
                    .child(muted(
                        "Preview truncated; the full recovery field is retained.",
                    ))
                    .child(
                        Button::new("Copy full retained field")
                            .on_press_tx(move |s: &mut State, tx| {
                                if let Some((label, value)) = s.retired_host_texts.get(index)
                                    && label == &owner
                                    && crate::state::recovery_text_fingerprint(value) == expected
                                {
                                    tx.copy_then(value.clone(), |s: &mut State, result, _| {
                                        s.status = if result.is_ok() {
                                            "Private retained field copied."
                                        } else {
                                            "Clipboard copy failed; retained field unchanged."
                                        }
                                        .into();
                                    });
                                }
                            })
                            .build(&kit)
                            .key(format!("copy-retained-field-{index}")),
                    );
            }
        }
        let mut review = col()
            .key("retired-host-texts")
            .child(drafts.max_h(170.).scroll(ScrollSpec::default()));
        if let Some(offer) = npc_recovery {
            review = review.child(action_button(
                &kit,
                "restore-npc-text-draft",
                "Restore NPC text draft",
                true,
                move |s| s.restore_npc_text_draft(&offer),
            ));
        }
        if let Some(offer) = npc_note_leaf_recovery {
            review = review.child(action_button(
                &kit,
                "restore-npc-note-leaf-draft",
                "Restore NPC private note leaf",
                true,
                move |s| s.restore_npc_note_leaf_draft(&offer),
            ));
        }
        if let Some(offer) = dossier_recovery {
            review = review.child(action_button(
                &kit,
                "restore-dossier-text-draft",
                "Restore dossier text draft",
                true,
                move |s| s.restore_dossier_draft(&offer),
            ));
        }
        if let Some(offer) = item_recovery {
            review = review.child(action_button(
                &kit,
                "restore-item-typed-draft",
                "Restore item draft",
                true,
                move |s| s.restore_item_draft(&offer),
            ));
        }
        if let Some(offer) = session_capture_recovery {
            review = review.child(action_button(
                &kit,
                "restore-session-capture-draft",
                "Restore session Quick Capture",
                true,
                move |s| s.restore_session_capture_draft(&offer),
            ));
        }
        if let Some(offer) = session_metadata_recovery {
            review = review.child(action_button(
                &kit,
                "restore-session-metadata-draft",
                "Restore Session metadata",
                true,
                move |s| s.restore_session_metadata_draft(&offer),
            ));
        }
        if let Some(offer) = session_beat_title_recovery {
            review = review.child(action_button(
                &kit,
                "restore-session-beat-title-draft",
                "Restore Session beat title",
                true,
                move |s| s.restore_session_beat_title_draft(&offer),
            ));
        }
        if let Some(offer) = session_beat_note_leaf_recovery {
            review = review.child(action_button(
                &kit,
                "restore-session-beat-note-leaf-draft",
                "Restore Session beat private note leaf",
                true,
                move |s| s.restore_session_beat_note_leaf_draft(&offer),
            ));
        }
        if let Some(offer) = session_note_leaf_recovery {
            review = review.child(action_button(
                &kit,
                "restore-session-note-leaf-draft",
                &format!("Restore Session {} note", offer.section_label()),
                true,
                move |s| s.restore_session_note_leaf_draft(&offer),
            ));
        }
        if let Some(offer) = session_place_note_recovery {
            review = review.child(action_button(
                &kit,
                "restore-session-place-note-draft",
                "Restore Session place note",
                true,
                move |s| s.restore_session_place_note_draft(&offer),
            ));
        }
        if let Some(offer) = thread_reminder_recovery {
            review = review.child(action_button(
                &kit,
                "restore-thread-player-reminder-draft",
                "Restore Thread player reminder",
                true,
                move |s| s.restore_thread_reminder_draft(&offer),
            ));
        }
        if let Some(offer) = thread_note_leaf_recovery {
            review = review.child(action_button(
                &kit,
                "restore-thread-note-leaf-draft",
                "Restore Thread private note leaf",
                true,
                move |s| s.restore_thread_note_leaf_draft(&offer),
            ));
        }
        layout = layout.child(
            review.child(
                action_button(
                    &kit,
                    "discard-retired-host-text",
                    "Discard retained text",
                    false,
                    State::discard_retired_host_texts,
                )
                .disabled(state.busy()),
            ),
        );
    }
    if state.can_reconcile() {
        layout = layout.child(
            row()
                .key("host-reconcile-row")
                .padding(6.)
                .child(action_button(
                    &kit,
                    "refresh-host",
                    "Refresh host state",
                    true,
                    State::reconcile,
                )),
        );
    }
    if let Some(draft) = &state.recovery_draft {
        layout = layout.child(
            col()
                .key("recovered-description-panel")
                .padding(8.)
                .child(muted(
                    "Recovered local description draft (copy before closing)",
                ))
                .child(text(draft).selectable(true).wrap())
                .child(
                    action_button(
                        &kit,
                        "dismiss-recovered-description",
                        "Discard recovered description",
                        false,
                        State::discard_recovered_description,
                    )
                    .disabled(state.busy() || state.dialog_pending()),
                ),
        );
    }
    let retained_atlas = state.retained_atlas_draft();
    if !retained_atlas.is_empty() {
        let mut panel = col().w_full().padding(8.).gap(6.).child(muted(
            "Retained private atlas input · copy before discarding; never retry an uncertain edit.",
        ));
        for value in retained_atlas {
            panel = panel.child(text(value).selectable(true).wrap());
        }
        layout = layout.child(
            col()
                .key("retained-atlas-review-panel")
                .w_full()
                .child(panel.max_h(170.).scroll(ScrollSpec::default()))
                .child(
                    action_button(
                        &kit,
                        "discard-retained-atlas",
                        "Discard retained atlas draft",
                        false,
                        State::discard_external_draft,
                    )
                    .disabled(!state.atlas_recovery_discard_allowed()),
                ),
        );
    }
    let (detached_creature, composition) = state.detached_creature_input();
    if !detached_creature.is_empty() || composition.is_some() {
        layout = layout.child(
            col()
                .w_full()
                .padding(8.)
                .gap(6.)
                .child(muted(
                    "Detached private fictional creature input · copy or discard explicitly.",
                ))
                .child(text(detached_creature).selectable(true).wrap())
                .child(text(composition.unwrap_or("")).selectable(true).wrap())
                .child(
                    action_button(
                        &kit,
                        "discard-detached-creature-input",
                        "Discard detached creature input",
                        false,
                        State::discard_detached_creature_input,
                    )
                    .disabled(state.busy() || state.dialog_pending()),
                ),
        );
    }
    if state.detached_notes().next().is_some() || state.detached_beat_titles().next().is_some() {
        let mut panel=col().w_full().gap(6.).padding(8.).child(muted("Detached late private note input · copy or discard explicitly. Never merged into a different note."));
        for (i, (title, preedit)) in state.detached_beat_titles().enumerate() {
            panel = panel.child(
                text(title)
                    .key(format!("detached-beat-title-{i}"))
                    .selectable(true)
                    .wrap(),
            );
            if let Some(p) = preedit {
                panel = panel.child(
                    text(p)
                        .key(format!("detached-beat-title-ime-{i}"))
                        .selectable(true)
                        .wrap(),
                );
            }
        }
        for (i, note) in state.detached_notes().enumerate() {
            let (value, composition) = note.retained_detached();
            if !value.is_empty() {
                panel = panel.child(
                    text(value)
                        .selectable(true)
                        .wrap()
                        .key(format!("detached-note-{i}")),
                );
            }
            if let Some(s) = composition {
                panel = panel.child(muted("Uncommitted composition")).child(
                    text(s)
                        .selectable(true)
                        .wrap()
                        .key(format!("detached-note-ime-{i}")),
                );
            }
        }
        layout = layout.child(
            col()
                .w_full()
                .gap(4.)
                .child(panel.max_h(160.).scroll(ScrollSpec::default()))
                .child(
                    action_button(
                        &kit,
                        "discard-detached-notes",
                        "Discard detached note input",
                        false,
                        State::discard_detached_notes,
                    )
                    .disabled(state.busy() || state.dialog_pending()),
                ),
        );
    }
    if let Some(error) = &state.editor_conflict {
        layout = layout.child(
            row()
                .key("editor-conflict-row")
                .padding(8.)
                .gap(8.)
                .child(muted(format!("Retained record draft: {error}")).grow(1.))
                .child(
                    action_button(
                        &kit,
                        "discard-record-recovery",
                        "Discard retained draft",
                        false,
                        State::discard_external_draft,
                    )
                    .disabled(state.busy() || state.dialog_pending()),
                ),
        );
    }
    layout = layout.child(shell_bar(state, &kit));
    if state.show_keyboard_help {
        layout = layout.child(keyboard_help(state, &kit));
    }
    let gm = state.shell_mode == shell_shortcuts::Mode::Gm || state.editor_conflict.is_some();
    if gm {
        if let Some(toolbar) = workspace_view::toolbar(state, &kit) {
            layout = layout.child(
                if state.blocked() && !state.workspace_toolbar_name_input_only() {
                    toolbar.inert()
                } else {
                    toolbar
                },
            );
        }
        layout = layout.child(presenter_panel(state, &kit));
    }
    let mut body = row().key("workspace").w_full().grow(1.).min_h(0.);
    if gm {
        if state.sidebar_preference().open {
            body = body.child(roster(state, &kit)).child(sidebar_handle(state));
        }
        body = body.child(if state.editor_conflict.is_some() {
            state.invalidate_directory_scroll_mount();
            let recovery = workspace_view::recovery_editor(state, &kit);
            if state.busy() || state.dialog_pending() {
                recovery.inert()
            } else {
                recovery
            }
        } else if state.workspace_input_blocked() && !state.camera_only_input() {
            workspace_view::workspace(state, &kit).inert()
        } else {
            workspace_view::workspace(state, &kit)
        });
    } else {
        state.invalidate_directory_scroll_mount();
        if state.sidebar_preference().open {
            body = body
                .child(presenter_sources(state, &kit))
                .child(sidebar_handle(state));
        }
        body = body.child(presenter_panel(state, &kit));
    }
    layout.child(body).child(
        row()
            .key("status-footer")
            .w_full()
            .padding(12.0)
            .fill(tint("#101b22"))
            .gap(15.0)
            .child(muted(format!("Campaign revision {}", state.revision)))
            .child(if state.artwork_prepare_pending() {
                Button::new("Cancel image preparation")
                    .variant(ButtonVariant::Ghost)
                    .on_press(State::cancel_pending_artwork)
                    .build(&kit)
                    .key("cancel-pending-artwork")
            } else {
                row().key("no-artwork-preparation")
            })
            .child(
                muted(state.status.clone())
                    .grow(1.0)
                    .min_w(0.0)
                    .key("status"),
            ),
    )
}

fn main() {
    // Never pass application path tokens through Rune's CLI parser. Its
    // enabled flag list is empty in a normal optimized release; debug
    // headless AND real-window tooling still use their exact own arguments.
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let cwd = std::env::current_dir().ok();
    let invocation = launch_candidate::route(&args, cwd.as_deref(), |arg| {
        rune::tooling::flags()
            .iter()
            .any(|flag| arg == flag.name || flag.short == Some(arg))
    });
    let (candidate, tooling_args) = match invocation {
        Ok(launch_candidate::Invocation::Application(candidate)) => (candidate, Vec::new()),
        Ok(launch_candidate::Invocation::Tooling(args)) => (None, args),
        Err(error) => {
            eprintln!("Campaign Manager: {error}");
            std::process::exit(2);
        }
    };
    rune::run_windows_with_args(rune::RunOptions::default(), tooling_args, move |_| {
        let spec = AppSpec::<State> {
            min_size: Some((980.0, 620.0)),
            setup: Some(State::setup),
            poll: Some(|state, now, tx| state.poll(now, tx)),
            on_key: Some(State::shell_key),
            ..AppSpec::new("Campaign Manager", (1200.0, 760.0), State::new, view)
        };
        // Only the GM window receives document ingress. Player output never
        // accepts open-file events, and the hook only selects a literal path.
        let app = rune::App::new(spec)
            .init(move || State::with_launch_candidate(candidate))
            .on_open_files(|state, paths, _| state.native_open_documents(paths))
            .on_power(|state, event, _| state.projector_power_event(event));
        let handle = app.handle();
        let app = app.on_displays(move |event, displays| {
            let choices = State::display_choices(displays);
            let removed = match event {
                rune::DisplayEvent::Removed(display) => Some(State::monitor_identity(display)),
                _ => None,
            };
            handle.update(move |state, _| state.display_event(choices, removed));
        });
        vec![
            WindowSpec::from_app("gm", app)
                .on_focus(|state, focused, _| {
                    if !focused {
                        state.cancel_docking();
                    }
                })
                .on_close_request(|state, _| {
                    if state.request_exit(false) {
                        CloseResponse::Close
                    } else {
                        CloseResponse::Defer
                    }
                })
                .on_quit_request(|state, _| {
                    if state.request_exit(true) {
                        QuitResponse::Quit
                    } else {
                        QuitResponse::Defer
                    }
                })
                .on_close(|state, _| state.on_close())
                .on_quit(|state, _| state.on_close()),
        ]
    });
}

#[cfg(test)]
mod framing_tests {
    use super::*;
    use rune::{Env, Runtime, el};

    #[test]
    fn static_scroll_framing_changes_rendered_position() {
        fn view(pos: &f64, _: &mut Cx<f64>) -> El {
            let mut content = col().w_full();
            for i in 0..8 {
                content = content.child(
                    el().key(format!("row-{i}"))
                        .w_full()
                        .h(80.)
                        .fill(tint("#cfcbcc")),
                );
            }
            framed_scroll(
                content,
                "scroll-fixture",
                false,
                Some(presenter_tabs::Viewport::Scroll { position: *pos }),
            )
        }
        let mut runtime = Runtime::new(0.0, view, (400., 300.), Env::new(true, 1.));
        for _ in 0..30 {
            runtime.frame(1. / 60.);
        }
        let top = runtime.presented("row-0").unwrap().0[1];
        runtime.state = 1.0;
        runtime.invalidate();
        for _ in 0..30 {
            runtime.frame(1. / 60.);
        }
        let bottom = runtime.presented("row-0").unwrap().0[1];
        assert!(
            (top - bottom - 435.).abs() < 2.,
            "top={top} bottom={bottom}"
        );
    }
}
