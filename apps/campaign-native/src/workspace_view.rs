//! Native semantic workspace renderer over the host's accepted layout tree.

use crate::{
    action_button, editor, heading, input,
    inventory_editor::inventory_view,
    item_editor::item_view,
    location_faction::{DossierKind, dossier_view},
    muted,
    session_editor::{session_read_view, session_view},
    state::State,
    thread_editor::thread_view,
    tint,
    workspace::{
        Action, Axis, Destination, DirectoryKind, Disposition, Id, Node, RecordKind, Side, Tab,
    },
};
use rune::{El, ScrollSpec, col, el, row, text, tok::type_};
use rune_kit::{
    Button, ButtonVariant, Kit, TabStrip,
    shell::{TabItem, TabOrientation, TabOverflow, TearOutSpec},
};

fn button(
    state: &State,
    kit: &Kit,
    key: &str,
    label: &str,
    primary: bool,
    enabled: bool,
    action: Action,
) -> El {
    Button::new(label)
        .variant(if primary {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .disabled(!enabled || !state.workspace_action_controls_enabled())
        .on_press(move |state: &mut State| {
            let command = action.clone();
            state.request_workspace_action(command)
        })
        .build(kit)
        .key(key)
}

pub fn toolbar(state: &State, kit: &Kit) -> Option<El> {
    let status = state.workspace.as_ref()?;
    let active = status.state.active_layout;
    let recent_scope = state.recent_gm_tabs_scope();
    let recent_open = state.recent_gm_tabs_open();
    let mut layouts = row().gap(4.0).center_y().scroll_x();
    for layout in &status.state.layouts {
        layouts = layouts.child(button(
            state,
            kit,
            &format!("layout-{}", layout.id),
            &layout.name,
            layout.id == active,
            true,
            Action::SwitchLayout {
                layout_id: layout.id,
                disposition: None,
            },
        ));
        if layout.id != active {
            layouts = layouts.child(button(
                state,
                kit,
                &format!("delete-layout-{}", layout.id),
                &format!("Delete {}", layout.name),
                false,
                true,
                Action::DeleteLayout {
                    layout_id: layout.id,
                },
            ));
        }
    }

    let mut panel = col()
        .key("workspace-toolbar")
        .w_full()
        .gap(6.0)
        .padding(10.0)
        .fill(tint("#202c33"))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .scroll_x()
                .child(button(
                    state,
                    kit,
                    "workspace-reopen",
                    "Reopen closed tab",
                    false,
                    true,
                    Action::Reopen { disposition: None },
                ))
                .child(button(
                    state,
                    kit,
                    "workspace-search",
                    "Search",
                    false,
                    true,
                    Action::Open {
                        destination: Destination::Directory {
                            directory: DirectoryKind::Search,
                        },
                        pane_id: None,
                    },
                ))
                .child(button(
                    state,
                    kit,
                    "workspace-archive",
                    "Archive",
                    false,
                    true,
                    Action::Open {
                        destination: Destination::Directory {
                            directory: DirectoryKind::Archive,
                        },
                        pane_id: None,
                    },
                ))
                .child(button(
                    state,
                    kit,
                    "workspace-characters",
                    "Characters",
                    false,
                    true,
                    Action::Open {
                        destination: Destination::Directory {
                            directory: DirectoryKind::Characters,
                        },
                        pane_id: None,
                    },
                ))
                .child(button(
                    state,
                    kit,
                    "workspace-maps",
                    "Maps",
                    false,
                    true,
                    Action::Open {
                        destination: Destination::Directory {
                            directory: DirectoryKind::Maps,
                        },
                        pane_id: None,
                    },
                ))
                .child(button(
                    state,
                    kit,
                    "workspace-locations",
                    "Locations",
                    false,
                    true,
                    Action::Open {
                        destination: Destination::Directory {
                            directory: DirectoryKind::Locations,
                        },
                        pane_id: None,
                    },
                ))
                .child(button(
                    state,
                    kit,
                    "workspace-factions",
                    "Factions",
                    false,
                    true,
                    Action::Open {
                        destination: Destination::Directory {
                            directory: DirectoryKind::Factions,
                        },
                        pane_id: None,
                    },
                ))
                .child(button(
                    state,
                    kit,
                    "workspace-items",
                    "Item catalog",
                    false,
                    true,
                    Action::Open {
                        destination: Destination::Directory {
                            directory: DirectoryKind::Items,
                        },
                        pane_id: None,
                    },
                ))
                .child(button(
                    state,
                    kit,
                    "workspace-inventory",
                    "Inventory",
                    false,
                    true,
                    Action::Open {
                        destination: Destination::Inventory {},
                        pane_id: None,
                    },
                ))
                .child(button(
                    state,
                    kit,
                    "workspace-sessions",
                    "Sessions",
                    false,
                    true,
                    Action::Open {
                        destination: Destination::Directory {
                            directory: DirectoryKind::Sessions,
                        },
                        pane_id: None,
                    },
                ))
                .child(button(
                    state,
                    kit,
                    "workspace-threads",
                    "Story threads",
                    false,
                    true,
                    Action::Open {
                        destination: Destination::Directory {
                            directory: DirectoryKind::Threads,
                        },
                        pane_id: None,
                    },
                ))
                .child(button(
                    state,
                    kit,
                    "workspace-scenes",
                    "Scenes",
                    false,
                    true,
                    Action::Open {
                        destination: Destination::Directory {
                            directory: DirectoryKind::Scenes,
                        },
                        pane_id: None,
                    },
                ))
                .child(
                    muted(format!(
                        "Workspace {} · {} · revision {}",
                        if status.persisted {
                            "checkpointed"
                        } else {
                            "in memory"
                        },
                        if status.layout_dirty {
                            "unsaved named layout"
                        } else {
                            "named layout saved"
                        },
                        status.workspace_revision,
                    ))
                    .grow(1.0)
                    .min_w(0.0)
                    .key("workspace-status"),
                )
                .child(
                    Button::new(if recent_open {
                        "Hide recently closed".into()
                    } else {
                        format!("Recently closed ({})", status.state.recently_closed.len())
                    })
                    .variant(ButtonVariant::Ghost)
                    .disabled(
                        recent_scope.is_none()
                            || status.state.recently_closed.is_empty()
                            || !state.workspace_action_controls_enabled(),
                    )
                    .on_press(move |state: &mut State| {
                        if let Some(scope) = &recent_scope {
                            state.toggle_recent_gm_tabs(scope);
                        }
                    })
                    .build(kit)
                    .key("workspace-recent-menu"),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(muted("Layouts"))
                .child(layouts.grow(1.0).min_w(0.0))
                .child(
                    input(&state.layout_name, "layout-name", "Layout name", |state| {
                        &mut state.layout_name
                    })
                    .w(150.0),
                )
                .child(
                    action_button(kit, "new-layout", "New layout", false, |state| {
                        let name = state.layout_name.text.clone();
                        state.request_workspace_action(Action::CreateLayout {
                            name,
                            disposition: None,
                        });
                    })
                    .disabled(!state.workspace_action_controls_enabled()),
                )
                .child(button(
                    state,
                    kit,
                    "save-layout",
                    "Save layout",
                    true,
                    status.layout_dirty,
                    Action::SaveLayout {},
                ))
                .child(
                    action_button(kit, "save-layout-as", "Save as", false, |state| {
                        let name = state.layout_name.text.clone();
                        state.request_workspace_action(Action::SaveLayoutAs { name });
                    })
                    .disabled(!state.workspace_action_controls_enabled()),
                )
                .child(
                    action_button(kit, "rename-layout", "Rename", false, move |state| {
                        let name = state.layout_name.text.clone();
                        state.request_workspace_action(Action::RenameLayout {
                            layout_id: active,
                            name,
                        });
                    })
                    .disabled(!state.workspace_action_controls_enabled()),
                )
                .child(button(
                    state,
                    kit,
                    "revert-layout",
                    "Revert layout",
                    false,
                    status.layout_dirty,
                    Action::RevertLayout {},
                )),
        );
    if recent_open && let Some(scope) = state.recent_gm_tabs_scope() {
        let mut list = col().key("workspace-recent-list").gap(4.).w_full();
        let mut shown = std::collections::HashSet::new();
        for visit in status.state.recently_closed.iter().rev() {
            let layout_id = visit.layout_id;
            let tab_id = visit.tab.id;
            // A malformed older workspace can contain an ambiguous visit.
            // Show it once as unavailable; never mount duplicate action keys.
            if !shown.insert((layout_id, tab_id)) {
                continue;
            }
            let available = state.recent_gm_tab_available(layout_id, tab_id);
            let name = title(state, &visit.tab.destination)
                .chars()
                .take(90)
                .collect::<String>();
            let kind = match &visit.tab.destination {
                Destination::Record { record_kind, .. } => record_kind.label(),
                _ => "Workspace view",
            };
            let layout = status
                .state
                .layouts
                .iter()
                .find(|layout| layout.id == layout_id)
                .map(|layout| layout.name.chars().take(40).collect::<String>())
                .unwrap_or_else(|| "Unavailable layout".into());
            let label = format!(
                "{} {name} · {kind} · {layout} · tab {tab_id}",
                if available { "Reopen" } else { "Unavailable:" }
            );
            let scope = scope.clone();
            list = list.child(
                Button::new(label)
                    .variant(ButtonVariant::Ghost)
                    .disabled(
                        !available
                            || !state.direct_record_navigation_allowed()
                            || !state.workspace_action_controls_enabled(),
                    )
                    .on_press(move |state: &mut State| {
                        state.reopen_recent_gm_tab(&scope, layout_id, tab_id);
                    })
                    .build(kit)
                    .key(format!("workspace-recent-{layout_id}-{tab_id}")),
            );
        }
        panel = panel.child(
            col()
                .w_full()
                .gap(4.)
                .child(muted("Recently closed GM tabs (newest first)"))
                .child(list.max_h(180.).scroll(ScrollSpec::default())),
        );
    }
    if let Some(pending) = &state.pending_workspace {
        let decision = |key: &str, title: &str, value: Disposition, primary: bool| {
            action_button(kit, key, title, primary, move |state| {
                state.report(move |state| state.confirm_workspace(value))
            })
            .disabled(state.blocked())
        };
        let mut confirmation = row()
            .key("workspace-confirmation")
            .w_full()
            .gap(8.0)
            .padding(8.0)
            .center_y()
            .fill(tint("#433329"));
        if let Some(label) = pending.confirmation_label() {
            confirmation = confirmation
                .child(muted(label).grow(1.0).min_w(0.0))
                .child(decision(
                    "layout-confirm-confirm",
                    "Confirm",
                    Disposition::Save,
                    true,
                ))
                .child(decision(
                    "layout-confirm-cancel",
                    "Cancel",
                    Disposition::KeepEditing,
                    false,
                ));
        } else {
            confirmation = confirmation
                .child(
                    muted("Switching would leave an unsaved named layout.")
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(decision(
                    "layout-pending-save",
                    "Save and switch",
                    Disposition::Save,
                    true,
                ))
                .child(decision(
                    "layout-pending-discard",
                    "Discard and switch",
                    Disposition::Discard,
                    false,
                ))
                .child(decision(
                    "layout-pending-cancel",
                    "Keep editing",
                    Disposition::KeepEditing,
                    false,
                ));
        }
        panel = panel.child(confirmation);
    }
    Some(panel)
}

fn title(state: &State, destination: &Destination) -> String {
    if let Some(target) = destination.record_target()
        && let Some(record) = state
            .lifecycle_panel
            .as_ref()
            .and_then(|p| p.record())
            .filter(|r| r.target == target)
    {
        return record.display_name();
    }
    match destination {
        Destination::Record {
            record_kind,
            record_id,
        } => {
            if let Some(npc) = destination.npc_id().and_then(|id| {
                state
                    .campaign
                    .as_ref()?
                    .npcs
                    .iter()
                    .find(|npc| npc.id == id)
            }) {
                npc.name.clone()
            } else if let Some(id) = destination.map_id() {
                state
                    .map_directory
                    .iter()
                    .find(|map| map.id == id)
                    .map_or_else(|| "Unavailable map".into(), |map| map.name.clone())
            } else if destination.npc_id().is_some() {
                "Unavailable NPC".into()
            } else if *record_kind == RecordKind::Scene {
                state
                    .campaign
                    .as_ref()
                    .and_then(|c| c.scenes.iter().find(|s| s.id == *record_id))
                    .map_or_else(|| "Unavailable Scene".into(), |s| s.gm_name.clone())
            } else if *record_kind == RecordKind::Location {
                state
                    .campaign
                    .as_ref()
                    .and_then(|c| c.locations.iter().find(|r| r.id == *record_id))
                    .map_or_else(|| "Unavailable location".into(), |r| r.name.clone())
            } else if *record_kind == RecordKind::Faction {
                state
                    .campaign
                    .as_ref()
                    .and_then(|c| c.factions.iter().find(|r| r.id == *record_id))
                    .map_or_else(|| "Unavailable faction".into(), |r| r.name.clone())
            } else if *record_kind == RecordKind::Item {
                state
                    .item_catalog
                    .as_ref()
                    .filter(|c| c.revision == state.revision)
                    .and_then(|c| c.items.iter().find(|i| i.id == *record_id))
                    .map(|i| i.name.clone())
                    .or_else(|| {
                        state
                            .campaign
                            .as_ref()?
                            .items
                            .iter()
                            .find(|item| item.id == *record_id)
                            .map(|item| item.name.clone())
                    })
                    .unwrap_or_else(|| "Unavailable item".into())
            } else if *record_kind == RecordKind::Session || *record_kind == RecordKind::Thread {
                state
                    .campaign
                    .as_ref()
                    .and_then(|campaign| {
                        match record_kind {
                            RecordKind::Session => &campaign.sessions,
                            _ => &campaign.threads,
                        }
                        .iter()
                        .find(|record| record.id == *record_id)
                    })
                    .map_or_else(
                        || format!("Unavailable {}", record_kind.label()),
                        |record| record.title.clone(),
                    )
            } else {
                format!(
                    "{} · {}",
                    record_kind.label(),
                    record_id.chars().take(8).collect::<String>()
                )
            }
        }
        Destination::Directory { directory } => directory.label().into(),
        Destination::Inventory {} => "Inventory".into(),
        Destination::Settings {} => "Settings".into(),
    }
}

fn note_owner_actions() -> crate::rich_notes_view::OwnerActions<State> {
    crate::rich_notes_view::OwnerActions {
        apply: State::apply_external_draft,
        discard: State::discard_external_draft,
        note_admission: State::note_structure_allowed,
    }
}
pub fn recovery_editor(state: &State, kit: &Kit) -> El {
    let content = if state.artwork_dirty() {
        let mut panel=col().w_full().gap(6.).child(muted("Retained private artwork input. An earlier Apply may have been acknowledged. Never retry automatically."));
        if let Some(g) = state.artwork_editor.guard() {
            panel = panel.child(muted(g.slot.label()));
        }
        if let Some((path, preedit)) = state.artwork_editor.retained_path() {
            panel = panel.child(text(path).selectable(true).wrap());
            if let Some(p) = preedit {
                panel = panel
                    .child(muted("Uncommitted composition"))
                    .child(text(p).selectable(true).wrap());
            }
        }
        for (path, preedit) in state.artwork_late_paths() {
            if !path.is_empty() {
                panel = panel
                    .child(muted("Detached path"))
                    .child(text(path).selectable(true).wrap());
            }
            if let Some(p) = preedit {
                panel = panel
                    .child(muted("Detached composition"))
                    .child(text(p).selectable(true).wrap());
            }
        }
        panel.child(
            Button::new("Discard retained artwork")
                .variant(ButtonVariant::Ghost)
                .disabled(state.busy())
                .on_press(State::discard_external_draft)
                .build(kit),
        )
    } else if state.relationship_dirty() {
        let mut panel = col().w_full().gap(6.).child(muted("Retained private relationship draft. A submitted edit may already be acknowledged; never retry automatically."));
        for (name, value, preedit) in state.retained_relationship_labels() {
            panel = panel
                .child(muted(name))
                .child(text(value).selectable(true).wrap());
            if let Some(value) = preedit {
                panel = panel
                    .child(muted("Uncommitted composition"))
                    .child(text(value).selectable(true).wrap());
            }
        }
        panel.child(
            action_button(
                kit,
                "relationship-recover-discard",
                "Discard retained links",
                false,
                State::discard_relationship,
            )
            .disabled(state.busy()),
        )
    } else if state.faction_dirty() {
        let mut panel=col().w_full().gap(6.).child(muted("Retained private canonical faction draft. A submitted edit may already be acknowledged; never retry automatically."));
        if let Some(editor) = state.faction_panel.as_ref() {
            for (label, value, preedit) in editor.retained_fields() {
                panel = panel
                    .child(muted(label))
                    .child(text(value).selectable(true).wrap());
                if let Some(s) = preedit {
                    panel = panel
                        .child(muted("Uncommitted composition"))
                        .child(text(s).selectable(true).wrap());
                }
            }
        }
        let (late, preedit) = state.retained_faction_input();
        if !late.is_empty() {
            panel = panel
                .child(muted("Detached late input"))
                .child(text(late).selectable(true).wrap());
        }
        if let Some(s) = preedit {
            panel = panel
                .child(muted("Detached composition"))
                .child(text(s).selectable(true).wrap());
        }
        panel
    } else if state.public_card_dirty() {
        let mut panel=col().w_full().gap(6.).child(muted("Retained separate public-card draft (GM only). A submitted edit may already be acknowledged; never retry automatically."));
        if let Some(editor) = state.public_card_editor.as_ref() {
            for (name, field) in [
                ("Public title", crate::public_card_editor::Field::Title),
                (
                    "Public description",
                    crate::public_card_editor::Field::Description,
                ),
            ] {
                panel = panel
                    .child(muted(name))
                    .child(text(editor.text(field)).selectable(true).wrap());
                if let Some(composition) = editor.preedit(field) {
                    panel = panel
                        .child(muted("Uncommitted composition"))
                        .child(text(composition).selectable(true).wrap());
                }
            }
        }
        let (late, composition) = state.retained_card_input();
        if !late.is_empty() {
            panel = panel
                .child(muted("Detached late input"))
                .child(text(late).selectable(true).wrap());
        }
        if let Some(composition) = composition {
            panel = panel
                .child(muted("Detached composition"))
                .child(text(composition).selectable(true).wrap());
        }
        panel
    } else if state.session_places_dirty() {
        let mut panel=col().w_full().gap(6.).child(muted("Retained private session place draft. A submitted change may already be accepted; never resend automatically."));
        if let Some(composer) = state.session_places.as_ref() {
            if let Some(note) = composer.retained_note() {
                panel = panel.child(
                    text(note)
                        .key("retained-place-note")
                        .selectable(true)
                        .wrap(),
                );
            }
            if let Some(composition) = composer.retained_composition() {
                panel = panel.child(muted("Uncommitted input composition")).child(
                    text(composition)
                        .key("retained-place-composition")
                        .selectable(true)
                        .wrap(),
                );
            }
            if let Some(action) = composer.pending() {
                panel = panel.child(
                    text(crate::session_places_view::action_label(action))
                        .selectable(true)
                        .wrap(),
                );
                if let crate::session_places_view::Action::Record { note, .. }
                | crate::session_places_view::Action::Update {
                    note: Some(note), ..
                } = action
                {
                    panel = panel.child(
                        text(note)
                            .key("retained-place-submitted-note")
                            .selectable(true)
                            .wrap(),
                    );
                }
            }
        }
        panel
    } else if state.scene_editor.is_dirty() {
        let mut panel = col().w_full().gap(7.);
        if let Some((_, name, title, path)) = state.scene_editor.draft_fingerprint() {
            for (key, label, value) in [
                ("name", "Retained private GM name", name),
                ("title", "Retained public title", title),
                ("path", "Retained image path", path),
            ] {
                panel = panel.child(muted(label)).child(
                    text(value)
                        .key(format!("retained-scene-{key}"))
                        .selectable(true)
                        .wrap(),
                );
            }
        }
        panel.child(muted("The prepared image cannot be applied automatically. Reopen and explicitly prepare again after reconciliation."))
            .child(action_button(kit,"retained-scene-discard","Discard Scene draft",false,State::discard_external_draft).disabled(state.busy()))
    } else if state.map_tools.is_dirty() {
        crate::map_display_tools::display_tools_view(
            &state.map_tools,
            kit,
            "retained-map-tools",
            State::map_tools_lens,
            crate::map_display_tools::Actions::<State> {
                confirm: State::confirm_map_tools,
                measure: State::read_map_ruler,
                discard: State::discard_external_draft,
            },
        )
    } else if state.map_create.is_dirty() {
        crate::map_view::create_map_panel(state, kit)
    } else if state.map_editor.is_dirty() {
        crate::map_authoring::edit_view(
            &state.map_editor,
            &state.map_catalog(),
            kit,
            "retained-map",
            State::map_editor_lens,
            crate::map_authoring::EditActions::<State> {
                browse: State::map_editor_browse_lens,
                choice_owner: State::map_edit_choice_owner,
                choice_catalog_current: State::map_choice_catalog_current,
                rendered_owner: None,
                confirm: State::apply_external_draft,
                discard: State::discard_external_draft,
                cancel_placement: State::cancel_map_placement,
            },
        )
    } else if state.npc_notes.is_dirty() {
        let mut panel = col().w_full().gap(6.);
        if let Some(recovered) = state.retained_npc_description() {
            panel = panel.child(muted("Retained public description")).child(
                text(recovered)
                    .key("retained-npc-description")
                    .selectable(true)
                    .wrap(),
            );
        }
        panel.child(crate::rich_notes_view::retained_note_view(
            &state.npc_notes,
            "retained-npc-notes",
        ))
    } else if state.session_editor.capture_dirty() {
        let mut panel=col().w_full().gap(6.)
            .child(muted("Retained private Quick Capture text. A previously submitted note may already be accepted; never resend automatically."))
            .child(text(state.session_editor.retained_capture()).key("retained-session-capture").selectable(true).wrap());
        if let Some(composition) = state.session_editor.retained_capture_preedit() {
            panel = panel.child(muted("Uncommitted input composition")).child(
                text(composition)
                    .key("retained-session-capture-composition")
                    .selectable(true)
                    .wrap(),
            );
        }
        if state.session_editor.is_dirty() {
            panel = panel.child(session_view(
                &state.session_editor,
                kit,
                "retained-session",
                State::session_lens,
                note_owner_actions(),
            ));
        }
        panel
    } else if state.session_editor.is_dirty() {
        session_view(
            &state.session_editor,
            kit,
            "retained-session",
            State::session_lens,
            note_owner_actions(),
        )
    } else if state.thread_editor.is_dirty() || !state.retained_thread_fields().is_empty() {
        col().w_full().gap(6.).child(muted("Retained thread dossier draft; copy or discard explicitly. Never retry an uncertain acknowledgement."))
    } else if state.dossier.is_dirty() || state.retained_dossier_fields().next().is_some() {
        col().w_full().gap(6.).child(muted("Retained dossier draft; copy or discard explicitly. Never retry an uncertain acknowledgement."))
    } else if !state.retained_item_fields().is_empty() {
        col().w_full().gap(6.).child(muted("Retained item draft; copy or discard explicitly. Never retry an uncertain acknowledgement."))
    } else if !state.retained_inventory_fields().is_empty() {
        col().w_full().gap(6.).child(muted("Retained inventory draft; copy or discard explicitly. Never retry an uncertain acknowledgement."))
    } else if let Some(description) = state.retained_npc_description() {
        col()
            .gap(5.)
            .child(muted("Retained public description"))
            .child(
                text(description)
                    .key("retained-npc-description")
                    .selectable(true)
                    .wrap(),
            )
    } else {
        muted("The retained draft could not be mounted. Explicit refresh or discard is required.")
    };
    let mut recovered = content;
    for (label, value, preedit) in state.retained_thread_fields() {
        recovered = recovered
            .child(muted(label))
            .child(text(value).selectable(true).wrap());
        if let Some(preedit) = preedit {
            recovered = recovered
                .child(muted("Uncommitted thread composition"))
                .child(text(preedit).selectable(true).wrap());
        }
    }
    for (label, value, preedit) in state.retained_item_fields() {
        recovered = recovered
            .child(muted(label))
            .child(text(value).selectable(true).wrap());
        if let Some(preedit) = preedit {
            recovered = recovered
                .child(muted("Uncommitted item composition"))
                .child(text(preedit).selectable(true).wrap());
        }
    }
    for (label, value, preedit) in state.retained_inventory_fields() {
        recovered = recovered
            .child(muted(label))
            .child(text(value).selectable(true).wrap());
        if let Some(preedit) = preedit {
            recovered = recovered
                .child(muted("Uncommitted inventory composition"))
                .child(text(preedit).selectable(true).wrap());
        }
    }
    for (label, value, preedit) in state.retained_dossier_fields() {
        recovered = recovered
            .child(muted(label))
            .child(text(value).selectable(true).wrap());
        if let Some(preedit) = preedit {
            recovered = recovered
                .child(muted("Uncommitted composition"))
                .child(text(preedit).selectable(true).wrap());
        }
    }
    for (label, path) in state.dossier.retained_artwork() {
        recovered = recovered.child(muted(label)).child(
            text(path.unwrap_or("Removal staged"))
                .selectable(true)
                .wrap(),
        );
    }
    if let Some(parent) = state.dossier.retained_parent() {
        recovered = recovered
            .child(muted("Retained parent choice"))
            .child(text(parent).selectable(true).wrap());
    }
    if state.artwork_dirty() || state.retained_npc_artwork().next().is_some() {
        if let Some(description) = state.retained_npc_description() {
            recovered = recovered
                .child(muted("Retained NPC page public description"))
                .child(text(description).selectable(true).wrap());
        }
        if state.npc_notes.is_dirty() {
            recovered = recovered.child(crate::rich_notes_view::retained_note_view(
                &state.npc_notes,
                "retained-artwork-npc-notes",
            ));
        }
    }
    for (label, path) in state.retained_npc_artwork() {
        recovered = recovered.child(muted(format!("Retained NPC page artwork: {label}")));
        recovered = recovered.child(
            text(path.unwrap_or("Removal staged"))
                .selectable(true)
                .wrap(),
        );
    }
    for (i, (value, composition)) in state.retained_npc_name().into_iter().enumerate() {
        if !value.is_empty() || composition.is_some() {
            recovered = recovered
                .child(muted(
                    "Retained NPC name input · copy or discard explicitly",
                ))
                .child(
                    text(value)
                        .key(format!("retained-npc-name-{i}"))
                        .selectable(true)
                        .wrap(),
                );
            if let Some(composition) = composition {
                recovered = recovered
                    .child(muted("Uncommitted NPC name composition"))
                    .child(
                        text(composition)
                            .key(format!("retained-npc-name-preedit-{i}"))
                            .selectable(true)
                            .wrap(),
                    );
            }
        }
    }
    if state.npc_reference_dirty() {
        recovered = recovered.child(muted("Retained private NPC reference. Copy the literal text or explicitly discard; no automatic merge."));
        if let Some(draft) = &state.npc_reference {
            for (i, (label, value, composition)) in draft.retained_fields().enumerate() {
                recovered = recovered.child(muted(label)).child(
                    text(value)
                        .key(format!("retained-npc-reference-{i}"))
                        .selectable(true)
                        .wrap(),
                );
                if let Some(composition) = composition {
                    recovered = recovered
                        .child(muted("Uncommitted input composition"))
                        .child(
                            text(composition)
                                .key(format!("retained-npc-reference-preedit-{i}"))
                                .selectable(true)
                                .wrap(),
                        );
                }
            }
        }
        if let Some(draft) = &state.npc_reference {
            for (i, (label, value, composition)) in draft.retained_trait_fields().enumerate() {
                recovered = recovered.child(muted(&label)).child(
                    text(value)
                        .key(format!("retained-npc-trait-{i}"))
                        .selectable(true)
                        .wrap(),
                );
                if let Some(composition) = composition {
                    recovered = recovered
                        .child(muted("Uncommitted trait input composition"))
                        .child(
                            text(composition)
                                .key(format!("retained-npc-trait-preedit-{i}"))
                                .selectable(true)
                                .wrap(),
                        );
                }
            }
        }
        for (i, (value, composition)) in state.retained_reference_input().into_iter().enumerate() {
            if !value.is_empty() || composition.is_some() {
                recovered = recovered
                    .child(muted("Detached late private reference input"))
                    .child(
                        text(value)
                            .key(format!("retained-npc-reference-detached-{i}"))
                            .selectable(true)
                            .wrap(),
                    );
                if let Some(composition) = composition {
                    recovered = recovered.child(
                        text(composition)
                            .key(format!("retained-npc-reference-detached-preedit-{i}"))
                            .selectable(true)
                            .wrap(),
                    );
                }
            }
        }
    }
    if let Some(stale) = state.retained_stale_beat_title() {
        recovered = recovered.child(stale);
    }
    for (i, (label, note)) in state
        .session_editor
        .dirty_notes()
        .chain(state.thread_editor.dirty_notes())
        .enumerate()
    {
        recovered =
            recovered
                .child(muted(label))
                .child(crate::rich_notes_view::retained_note_view(
                    note,
                    &format!("retained-note-{i}"),
                ));
    }
    col().w_full().grow(1.).min_h(0.).min_w(0.).padding(8.).gap(6.)
        .child(heading("Retained record draft"))
        .child(muted("This local draft may belong to a different accepted revision or campaign. It cannot be applied automatically. Copy the retained text or discard explicitly."))
        .child(col().w_full().grow(1.).min_h(0.).scroll(ScrollSpec::default()).child(recovered))
}

fn connected_sessions_panel(state: &State, kit: &Kit) -> Option<El> {
    use crate::connected_sessions::Status;
    let scope = state.connected_scope()?;
    let cache = state.connected_cache(&scope);
    let load = scope.clone();
    let can_load = !state.blocked() && !state.draft_dirty() && state.gm_navigation_available();
    let mut panel = col()
        .key("connected-sessions-panel")
        .w_full()
        .min_w(0.)
        .padding(8.)
        .gap(6.)
        .child(
            row()
                .gap(6.)
                .center_y()
                .flex_wrap()
                .child(heading("Connected sessions · GM only"))
                .child(
                    action_button(
                        kit,
                        "connected-load",
                        if cache.is_some() {
                            "Reload accepted sessions"
                        } else {
                            "Load connected sessions"
                        },
                        false,
                        move |s| s.load_connected(&load),
                    )
                    .disabled(!can_load),
                ),
        );
    let Some(cache) = cache else {
        return Some(panel);
    };
    let offset = state.connected_offset();
    if cache.rows.is_empty() {
        return Some(panel.child(muted("No accepted connected sessions.")));
    }
    let end = (offset + State::CONNECTED_PAGE).min(cache.rows.len());
    if offset >= end {
        return Some(panel.child(muted("Connected session page unavailable; reload.")));
    }
    panel = panel.child(muted(format!(
        "{} accepted facts · showing {}–{} · Opens the whole session",
        cache.rows.len(),
        offset + 1,
        end
    )));
    let mut list = col().w_full().min_w(0.).gap(6.);
    for (index, entry) in cache
        .rows
        .iter()
        .enumerate()
        .skip(offset)
        .take(State::CONNECTED_PAGE)
    {
        let entry = entry.clone();
        let target = entry.clone();
        let request = scope.clone();
        let status = match entry.status {
            Status::Active => "Active",
            Status::Archived => "Archived · historical",
            Status::Missing => "Unavailable · historical",
        };
        list = list.child(
            col()
                .key(format!("connected-row-{index}"))
                .w_full()
                .min_w(0.)
                .gap(3.)
                .padding(4.)
                .child(
                    action_button(
                        kit,
                        &format!("connected-open-{index}"),
                        &entry.header.display(),
                        false,
                        move |s| s.open_connected(request.clone(), index, target.clone()),
                    )
                    .disabled(
                        entry.status != Status::Active
                            || !state.gm_navigation_available()
                            || state.draft_dirty(),
                    ),
                )
                .child(muted(format!("{status} · {}", entry.detail())))
                .child(
                    text(entry.provenance())
                        .font(rune::TextStyle::new(11., 400.))
                        .wrap()
                        .selectable(true)
                        .key(format!("connected-provenance-{index}")),
                ),
        );
    }
    panel = panel.child(list.max_h(400.).scroll(ScrollSpec::default()));
    let prev = scope.clone();
    let next = scope.clone();
    Some(
        panel.child(
            row()
                .gap(4.)
                .center_y()
                .child(
                    action_button(kit, "connected-prev", "Previous page", false, move |s| {
                        s.connected_page(
                            &prev,
                            offset,
                            offset.saturating_sub(State::CONNECTED_PAGE),
                        )
                    })
                    .disabled(state.blocked() || offset == 0),
                )
                .child(
                    action_button(kit, "connected-next", "Next page", false, move |s| {
                        s.connected_page(&next, offset, end)
                    })
                    .disabled(state.blocked() || end >= cache.rows.len()),
                ),
        ),
    )
}

pub(crate) fn pin_history_panel(state: &State, kit: &Kit) -> Option<El> {
    use crate::connected_sessions::Status;
    let scope = state.pin_history_scope()?;
    let cache = state.pin_history_cache(&scope);
    let load = scope.clone();
    let can_load = !state.blocked() && !state.draft_dirty() && state.gm_navigation_available();
    let mut panel = col()
        .key("pin-history-panel")
        .w_full()
        .min_w(0.)
        .padding(8.)
        .gap(6.)
        .child(
            row()
                .gap(6.)
                .center_y()
                .flex_wrap()
                .child(heading("Selected pin session history · GM only"))
                .child(
                    action_button(
                        kit,
                        "pin-history-load",
                        if cache.is_some() {
                            "Reload private pin history"
                        } else {
                            "Load private pin history"
                        },
                        false,
                        move |s| s.load_pin_history(&load),
                    )
                    .disabled(!can_load),
                ),
        );
    panel = panel.child(muted(format!(
        "Map ID: {} · Pin ID: {}",
        scope.camera.map_id, scope.pin_id
    )));
    let Some(cache) = cache else {
        return Some(panel);
    };
    let offset = state.pin_history_offset();
    if cache.rows.is_empty() {
        return Some(panel.child(muted("No accepted pin session history.")));
    }
    let end = (offset + State::CONNECTED_PAGE).min(cache.rows.len());
    if offset >= end {
        return Some(panel.child(muted("Pin session history page unavailable; reload.")));
    }
    panel = panel.child(muted(format!(
        "{} accepted facts · showing {}–{} · Opens the whole session",
        cache.rows.len(),
        offset + 1,
        end
    )));
    let mut list = col().w_full().min_w(0.).gap(6.);
    for (index, entry) in cache
        .rows
        .iter()
        .enumerate()
        .skip(offset)
        .take(State::CONNECTED_PAGE)
    {
        let entry = entry.clone();
        let target = entry.clone();
        let request = scope.clone();
        let status = match entry.status {
            Status::Active => "Active",
            Status::Archived => "Archived · historical",
            Status::Missing => "Unavailable · historical",
        };
        list = list.child(
            col()
                .key(format!("pin-history-row-{index}"))
                .w_full()
                .min_w(0.)
                .gap(3.)
                .padding(4.)
                .child(
                    action_button(
                        kit,
                        &format!("pin-history-open-{index}"),
                        &entry.header.display(),
                        false,
                        move |s| s.open_pin_history(request.clone(), index, target.clone()),
                    )
                    .disabled(
                        entry.status != Status::Active
                            || !state.gm_navigation_available()
                            || state.draft_dirty(),
                    ),
                )
                .child(muted(format!("{status} · {}", entry.detail())))
                .child(
                    text(entry.provenance())
                        .font(rune::TextStyle::new(11., 400.))
                        .wrap()
                        .selectable(true)
                        .key(format!("pin-history-provenance-{index}")),
                ),
        );
    }
    panel = panel.child(list.max_h(400.).scroll(ScrollSpec::default()));
    let prev = scope.clone();
    let next = scope.clone();
    Some(
        panel.child(
            row()
                .gap(4.)
                .center_y()
                .child(
                    action_button(kit, "pin-history-prev", "Previous page", false, move |s| {
                        s.pin_history_page(
                            &prev,
                            offset,
                            offset.saturating_sub(State::CONNECTED_PAGE),
                        )
                    })
                    .disabled(state.blocked() || offset == 0),
                )
                .child(
                    action_button(kit, "pin-history-next", "Next page", false, move |s| {
                        s.pin_history_page(&next, offset, end)
                    })
                    .disabled(state.blocked() || end >= cache.rows.len()),
                ),
        ),
    )
}

fn pane_content(state: &State, kit: &Kit, pane_id: Id, active: Option<&Tab>, focused: bool) -> El {
    let Some(tab) = active else {
        return pane_record_content(state, kit, pane_id, active, focused);
    };
    if !focused && crate::visible_records::supported(&tab.destination) {
        let panel = col()
            .key(format!("pane-{pane_id}-comparison-tab-{}", tab.id))
            .w_full()
            .min_w(0.);
        let panel = if state.comparison_image_available(pane_id, tab) {
            panel.grow(1.).min_h(0.)
        } else {
            panel
        };
        return panel
            .padding(12.)
            .gap(6.)
            .child(button(
                state,
                kit,
                &format!("focus-pane-{pane_id}"),
                if state.editor_archived(&tab.destination) {
                    "Focus archived record"
                } else {
                    "Focus to edit"
                },
                true,
                state.direct_record_navigation_allowed(),
                Action::Focus { tab_id: tab.id },
            ))
            .child(state.visible_record_view(pane_id, tab).unwrap_or_else(|| {
                col()
                    .w_full()
                    .gap(8.)
                    .child(heading(&title(state, &tab.destination)))
                    .child(muted(
                        "Accepted GM comparison unavailable; focus this tab to load its record.",
                    ))
            }));
    }
    if focused && let Some(target) = tab.destination.record_target() {
        if let Some(scope) = state.focused_record_scope()
            && scope.target == target
            && let Some(panel) = state
                .lifecycle_panel
                .as_ref()
                .filter(|p| p.scope() == &scope)
        {
            let control = crate::record_lifecycle_view::lifecycle_view(
                panel,
                kit,
                "record",
                &scope,
                state.blocked()
                    || state.draft_dirty()
                    || state.map_label_dirty()
                    || state.npc_editing()
                    || state.dossier_editing()
                    || state.item_editing()
                    || state.thread_editing(),
                State::lifecycle_event,
            );
            let read_only = !panel.may_edit(&scope);
            let content = if read_only {
                col()
                    .w_full()
                    .padding(12.)
                    .gap(8.)
                    .child(heading(&title(state, &tab.destination)))
                    .child(muted(if state.editor_archived(&tab.destination) {
                        "Archived record (read only). Restore explicitly before editing."
                    } else {
                        "Finish lifecycle review to return to editing."
                    }))
            } else {
                pane_record_content(state, kit, pane_id, active, focused)
            };
            let mut view = col()
                .w_full()
                .min_w(0.)
                .gap(8.)
                .child(if state.camera_only_input() {
                    control.inert()
                } else {
                    control
                });
            if let Some(connected) = connected_sessions_panel(state, kit) {
                view = view.child(connected);
            }
            if let Some(mentions) = state.note_mentions_panel(kit) {
                view = view.child(mentions);
            }
            if let Some(spotlight) = state.note_spotlight_panel(kit) {
                view = view.child(spotlight);
            }

            view = view.child(content);
            if let Some(record) = state.read_only_record.as_ref().filter(|r| r.scope == scope) {
                view = view.child(crate::record_lifecycle_view::read_only_record_view(record));
            }
            return view;
        }
        if state.focused_record_scope().is_none() {
            return col()
                .w_full()
                .padding(16.)
                .child(heading(&title(state, &tab.destination)))
                .child(muted("Record unavailable; historical tab may be closed."));
        }
        return col()
            .w_full()
            .padding(16.)
            .child(muted("Record status unavailable; refresh before editing."));
    }
    pane_record_content(state, kit, pane_id, active, focused)
}

/// Entire focused dossier mode; other authoring surfaces cannot remain
/// visible while this dedicated relationship draft is open.
fn relationship_record_panel(state: &State, kit: &Kit, regular: impl FnOnce() -> El) -> El {
    if state.show_relationships {
        let content = match (
            &state.relationship_draft,
            &state.relationship_index,
            state.relationship_scope(),
        ) {
            (Some(draft), Some(index), Some(scope)) => {
                crate::relationship_editor::relationship_view(
                    draft,
                    kit,
                    "relationship",
                    crate::relationship_editor::RelationshipViewContext {
                        current: &scope,
                        index,
                        busy: state.workspace_input_blocked(),
                        input_blocked: state.workspace_input_blocked(),
                    },
                    State::relationship_lens,
                    State::relationship_event,
                )
            }
            _ => muted("Accepted relationship editor unavailable; review or discard explicitly."),
        };
        col()
            .key("relationship-panel")
            .w_full()
            .gap(6.)
            .child(
                row()
                    .gap(5.)
                    .flex_wrap()
                    .child(
                        action_button(kit, "relationship-back", "Back to dossier", false, |s| {
                            s.request_owner_surface_close(
                                crate::draft_navigation::Surface::Relationship,
                            )
                        })
                        .disabled(!state.direct_record_navigation_allowed()),
                    )
                    .child(
                        action_button(
                            kit,
                            "relationship-apply",
                            "Apply private links",
                            true,
                            State::apply_relationship,
                        )
                        .disabled(state.blocked() || !state.relationship_dirty()),
                    )
                    .child(
                        action_button(
                            kit,
                            "relationship-discard",
                            "Discard links draft",
                            false,
                            State::discard_relationship,
                        )
                        .disabled(state.busy()),
                    ),
            )
            .child(content)
    } else if state.relationship_scope().is_some() {
        col()
            .key("relationship-ready-panel")
            .w_full()
            .gap(5.)
            .child(
                action_button(
                    kit,
                    "relationship-open",
                    "Private record links…",
                    false,
                    State::toggle_relationship,
                )
                .disabled(!state.relationship_open_allowed()),
            )
            .child(regular())
    } else {
        regular()
    }
}
pub(crate) fn faction_record_panel(state: &State, kit: &Kit, regular: impl FnOnce() -> El) -> El {
    if state.show_faction_panel {
        let body = match (
            &state.faction_panel,
            &state.faction_panel_catalog,
            state.faction_guard(),
        ) {
            (Some(panel), Some(catalog), Some(g)) => crate::faction_members_view::faction_view(
                panel,
                &g,
                catalog,
                kit,
                "faction",
                State::faction_input,
                State::faction_event,
            ),
            _ => muted("Accepted faction panel unavailable; refresh explicitly."),
        };
        col()
            .key("canonical-faction-mode")
            .w_full()
            .gap(5.)
            .padding(8.)
            .child(
                action_button(kit, "faction-back", "Back to dossier", false, |s| {
                    s.request_owner_surface_close(crate::draft_navigation::Surface::Faction)
                })
                .disabled(!state.direct_record_navigation_allowed()),
            )
            .child(body)
    } else {
        let panel = col()
            .key("private-faction-owner-mode")
            .w_full()
            .gap(5.)
            .child(
                action_button(
                    kit,
                    "faction-open",
                    "Faction affiliations / structure…",
                    false,
                    State::toggle_faction_panel,
                )
                .disabled(
                    state.blocked()
                        || state.draft_dirty()
                        || state.npc_editing()
                        || state.dossier_editing()
                        || state.faction_guard().is_none(),
                ),
            )
            .child(regular());
        if state.faction_guard().is_none() {
            panel.child(muted("Canonical faction editing unavailable for this accepted record; ordinary dossier unchanged."))
        } else {
            panel
        }
    }
}
fn artwork_knowledge_panel(
    state: &State,
    kit: &Kit,
    gallery: bool,
    regular: impl FnOnce() -> El,
) -> El {
    if state.artwork_editor.guard().is_some() {
        return col()
            .key("artwork-open-panel")
            .w_full()
            .padding(12.)
            .gap(8.)
            .child(crate::artwork_editor::view(
                &state.artwork_editor,
                kit,
                "record-artwork",
                crate::artwork_editor::Actions {
                    lens: State::artwork_lens,
                    input_lens: State::artwork_input_lens,
                    browse: State::browse_artwork,
                    prepare: State::prepare_artwork,
                    apply: State::apply_artwork,
                    discard: State::discard_artwork,
                    cancel: State::cancel_artwork_prepare,
                },
                state.blocked(),
                state.workspace_input_blocked(),
            ));
    }
    let mut controls = row().gap(5.).flex_wrap();
    for &slot in state.artwork_slots() {
        let npc_owner = state.npc_reference_scope();
        let dossier_owner = state.dossier_page_scope();
        controls = controls.child(
            Button::new(slot.label())
                .variant(ButtonVariant::Ghost)
                .disabled(
                    state.blocked()
                        || if slot.kind() == crate::artwork_editor::Kind::Npc {
                            !state.npc_editing()
                        } else if slot.kind() == crate::artwork_editor::Kind::Item {
                            state.draft_dirty() || state.item_editing() || state.thread_editing()
                        } else {
                            !state.dossier_editing()
                        },
                )
                .on_press(move |s: &mut State| {
                    if slot.kind() == crate::artwork_editor::Kind::Npc {
                        if let Some(owner) = npc_owner.as_ref() {
                            s.open_npc_artwork(owner, slot);
                        }
                    } else if slot.kind() == crate::artwork_editor::Kind::Item {
                        s.open_artwork(slot);
                    } else if let Some(owner) = dossier_owner.as_ref() {
                        s.open_dossier_artwork(owner, slot);
                    }
                })
                .build(kit)
                .key(format!("artwork-slot-{slot:?}")),
        );
    }
    let mut body = col()
        .key("artwork-closed-panel")
        .w_full()
        .gap(6.)
        .child(controls);
    if gallery && let Some(art) = state.private_artwork_view() {
        body = body.child(art);
    }
    if state.knowledge_available() {
        body = body
            .child(
                Button::new("Read party knowledge")
                    .variant(ButtonVariant::Ghost)
                    .disabled(
                        state.blocked()
                            || state.draft_dirty()
                            || state.dossier_editing()
                            || state.item_editing()
                            || state.thread_editing(),
                    )
                    .on_press(State::refresh_knowledge)
                    .build(kit)
                    .key("knowledge-refresh"),
            )
            .child(crate::party_knowledge_view::view(
                state.current_knowledge(),
                kit,
                "party-knowledge",
                state.blocked()
                    || state.draft_dirty()
                    || state.npc_editing()
                    || state.dossier_editing()
                    || state.item_editing()
                    || state.thread_editing(),
                State::apply_knowledge,
            ));
    }
    if state.player_links_available() && !state.show_faction_panel {
        body = body
            .child(
                Button::new("Read player-link permissions")
                    .variant(ButtonVariant::Ghost)
                    .disabled(
                        state.blocked()
                            || state.draft_dirty()
                            || state.dossier_editing()
                            || state.item_editing()
                            || state.thread_editing(),
                    )
                    .on_press(State::refresh_player_links)
                    .build(kit)
                    .key("player-link-refresh"),
            )
            .child(crate::player_link_editor::view(
                state.current_player_links(),
                kit,
                state.player_link_page,
                state.blocked()
                    || state.draft_dirty()
                    || state.npc_editing()
                    || state.dossier_editing()
                    || state.item_editing()
                    || state.thread_editing(),
                State::apply_player_link,
                State::set_player_link_page,
            ));
    }
    body.child(regular())
}
fn public_card_record_panel(state: &State, kit: &Kit, regular: impl FnOnce() -> El) -> El {
    if state.show_public_card {
        let body = state.public_card_editor.as_ref().map_or_else(
            || muted("Accepted card unavailable; refresh explicitly."),
            |editor| {
                crate::public_card_editor::editor_view(
                    editor,
                    kit,
                    "public-card",
                    state.blocked(),
                    state.workspace_input_blocked(),
                    State::public_card_input,
                    State::public_card_event,
                )
            },
        );
        col()
            .key("public-card-mode")
            .w_full()
            .gap(5.)
            .child(
                action_button(
                    kit,
                    "public-card-back",
                    "Back to private dossier",
                    false,
                    |s| s.request_owner_surface_close(crate::draft_navigation::Surface::PublicCard),
                )
                .disabled(!state.direct_record_navigation_allowed()),
            )
            .child(body)
    } else {
        col()
            .key("private-card-owner-mode")
            .w_full()
            .gap(5.)
            .child(
                action_button(
                    kit,
                    "public-card-open",
                    "Separate public card…",
                    false,
                    State::toggle_public_card,
                )
                .disabled(
                    state.blocked()
                        || state.draft_dirty()
                        || state.item_editing()
                        || state.thread_editing()
                        || state.public_card_editor.is_none(),
                ),
            )
            .child(regular())
    }
}
fn story_directory(
    state: &State,
    kit: &Kit,
    pane: Id,
    tab: &Tab,
    kind: crate::story_directory::Kind,
) -> El {
    use crate::story_directory::{self as story, Group};
    let scope = state.story_scope(pane, tab, kind);
    let browser = state.story_browser(kind);
    let mut body = col()
        .key(format!("directory-{pane}-story-browser"))
        .w_full()
        .min_w(0.)
        .gap(8.)
        .padding(16.)
        .child(heading(kind.directory().label()));
    if let Some(owner) = scope.as_ref().filter(|s| s.focused) {
        let title_scope = owner.clone();
        let create_scope = owner.clone();
        let query_scope = owner.clone();
        body = body
            .child(input(
                &state.new_story_title,
                "new-story-title",
                "New story record title",
                move |s| s.story_title_lens(&title_scope),
            ))
            .child(
                Button::new("Create record")
                    .variant(ButtonVariant::Contrast)
                    .disabled(
                        state.blocked()
                            || state.draft_dirty()
                            || state.map_label_dirty()
                            || browser.search.is_composing()
                            || state.new_story_title.is_composing(),
                    )
                    .on_press(move |s: &mut State| s.story_create(&create_scope))
                    .build(kit)
                    .key("create-story"),
            )
            .child(input(
                &browser.search,
                &format!("directory-{pane}-story-search"),
                kind.search_label(),
                move |s| s.story_search_lens(&query_scope),
            ));
    } else if !browser.search.text.is_empty() {
        body = body.child(muted(format!("Filter: {}", browser.search.text)));
    }
    let Some(c) = state.campaign.as_ref() else {
        return body;
    };
    let directory = match story::browse(c, kind, &browser.search.text, browser.resolved_open) {
        Ok(d) => d,
        Err(e) => return body.child(muted(e)),
    };
    let searching = !browser.search.text.trim().is_empty();
    let disabled = scope.is_none()
        || !state.direct_record_navigation_allowed()
        || browser.search.is_composing()
        || state.new_story_title.is_composing();
    for section in directory.sections {
        let group = section.group;
        let mut card = col()
            .key(format!("directory-{pane}-story-group-{}", group.key()))
            .w_full()
            .gap(5.);
        if group == Group::Resolved {
            let owner = scope.clone();
            card = card.child(
                Button::new(format!(
                    "{} {} · {}",
                    if section.expanded { "−" } else { "+" },
                    group.label(),
                    section.count
                ))
                .variant(ButtonVariant::Ghost)
                .disabled(
                    scope.is_none()
                        || state.blocked()
                        || browser.search.is_composing()
                        || searching
                        || state.new_story_title.is_composing(),
                )
                .on_press(move |s: &mut State| {
                    if let Some(owner) = owner.as_ref() {
                        s.story_toggle_resolved(owner)
                    }
                })
                .build(kit)
                .key(format!("directory-{pane}-story-resolved-toggle")),
            );
        } else {
            card = card.child(heading(&format!("{} · {}", group.label(), section.count)));
        }
        if section.count == 0 {
            card = card.child(muted(if searching {
                "No matches"
            } else {
                "No records in this group"
            }));
        }
        for entry in section.rows {
            let owner = scope.clone();
            let key_owner = owner.clone();
            let id = entry.id.clone();
            let keyboard_id = id.clone();
            let label = if entry.detail.is_empty() {
                entry.caption
            } else {
                format!("{} · {}", entry.caption, entry.detail)
            };
            let control = Button::new(label)
                .variant(ButtonVariant::Ghost)
                .disabled(disabled)
                .on_press(move |s: &mut State| {
                    if let Some(owner) = owner.as_ref() {
                        s.story_open(owner, &id);
                    }
                })
                .build(kit)
                .key(format!("directory-{pane}-story-{}", entry.active_index))
                .on_key_preview(move |s: &mut State, event, tx| {
                    if event.key != rune::Key::Enter
                        || event.mods.shift
                        || event.mods.cmd
                        || event.mods.alt
                        || event.mods.ctrl
                        || event.mods.logo
                        || tx.key_modifier_state().alt_graph()
                    {
                        return false;
                    }
                    if let Some(owner) = key_owner.as_ref() {
                        s.story_open(owner, &keyboard_id);
                        true
                    } else {
                        false
                    }
                });
            card = card.child(control);
        }
        body = body.child(card);
    }
    if directory.truncated {
        body = body.child(muted(
            "Showing bounded matching records; use global Search for additional records.",
        ));
    }
    body
}
fn hierarchy_directory(
    state: &State,
    kit: &Kit,
    pane: Id,
    tab: &Tab,
    kind: crate::hierarchy_directory::Kind,
) -> El {
    use crate::hierarchy_directory::{self as hierarchy, Status};
    let mut body = col()
        .key(format!("directory-{pane}-hierarchy"))
        .w_full()
        .min_w(0.)
        .gap(8.);
    let scope = state.hierarchy_scope(pane, tab, kind);
    let browser = state.hierarchy_browser(kind);
    if let Some(scope) = scope.as_ref().filter(|s| s.focused) {
        let captured = scope.clone();
        body = body.child(
            rune::text_input(&browser.search, type_::BODY)
                .key(format!("directory-{pane}-hierarchy-search"))
                .label("Search names or parent paths")
                .single_line()
                .w_full()
                .min_h(34.)
                .padding(7.)
                .radius(5.)
                .fill(tint("#263239"))
                .border(1., tint("#52686e"))
                .on_edit(move |s: &mut State| s.hierarchy_search_lens(&captured)),
        );
    } else if !browser.search.text.is_empty() {
        body = body.child(muted(format!("Filter: {}", browser.search.text)));
    }
    let searching = !browser.search.text.trim().is_empty();
    if searching {
        body = body.child(muted(
            "Matching accepted paths; ancestors shown for context.",
        ));
    }
    let Some(campaign) = state.campaign.as_ref() else {
        return body;
    };
    let tree = match hierarchy::tree(campaign, kind, browser) {
        Ok(t) => t,
        Err(e) => return body.child(muted(e)),
    };
    if tree.rows.is_empty() {
        body = body.child(muted("No matching active records."));
    }
    for (ordinal, entry) in tree.rows.into_iter().enumerate() {
        let mut line = row().w_full().min_w(0.).gap(6.).center_y();
        if entry.depth > 0 {
            line = line.child(
                rune::el()
                    .w((entry.depth.min(12) * 14) as f32)
                    .min_w((entry.depth.min(12) * 14) as f32),
            );
        }
        if entry.has_children && !searching {
            let owner = scope.clone();
            let id = entry.id.clone();
            let expanded = entry.expanded;
            line = line.child(
                Button::new(if expanded { "− Collapse" } else { "+ Expand" })
                    .variant(ButtonVariant::Ghost)
                    .disabled(owner.is_none() || state.blocked() || browser.search.is_composing())
                    .on_press(move |s: &mut State| {
                        if let Some(scope) = owner.as_ref() {
                            s.hierarchy_toggle(scope, &id, expanded)
                        }
                    })
                    .build(kit)
                    .key(entry.active_index.map_or_else(
                        || format!("directory-{pane}-hierarchy-toggle-context-{ordinal}"),
                        |i| format!("directory-{pane}-hierarchy-toggle-{i}"),
                    )),
            );
        }
        let owner = scope.clone();
        let id = entry.id.clone();
        let key = entry.active_index.map_or_else(
            || format!("directory-{pane}-dossier-disabled-{ordinal}"),
            |i| format!("directory-{pane}-dossier-{i}"),
        );
        let disabled = entry.status != Status::Active
            || owner.is_none()
            || !state.direct_record_navigation_allowed()
            || browser.search.is_composing();
        let caption = if entry.status == Status::Active {
            entry.caption
        } else {
            format!("{} — {}", entry.caption, entry.status.label())
        };
        line = line.child(
            Button::new(caption)
                .variant(ButtonVariant::Ghost)
                .disabled(disabled)
                .on_press(move |s: &mut State| {
                    if let Some(scope) = owner.as_ref() {
                        s.hierarchy_open(scope, &id)
                    }
                })
                .build(kit)
                .key(key)
                .grow(1.),
        );
        // A path label distinguishes matches even when equal names are in separate branches.
        let mut block = col().w_full().min_w(0.).gap(2.).child(line);
        if searching || entry.status != Status::Active {
            block = block.child(muted(entry.path));
        }
        body = body.child(block.key(format!("directory-{pane}-hierarchy-row-{ordinal}")));
    }
    if tree.truncated {
        body = body.child(muted(format!(
            "Showing first {} hierarchy rows. Refine the path search.",
            hierarchy::MAX_VISIBLE
        )));
    }
    body
}

fn session_nav_cards(state: &State, kit: &Kit) -> El {
    use crate::session_navigation::{self as nav, Status};
    let mut body=col().key("session-read-navigation").w_full().min_w(0.).gap(6.)
        .child(heading("Related records, planned places and recorded visits"))
        .child(muted("Private accepted Session facts. Open preserves the map view. Locate centers the current pin privately; it does not record or change a visit."));
    let Some(scope) = state.session_nav_scope() else {
        return body.child(muted("Accepted Session navigation unavailable."));
    };
    let load = scope.clone();
    body = body.child(
        Button::new("Load / refresh private Session links")
            .variant(ButtonVariant::Ghost)
            .disabled(state.blocked() || state.draft_dirty() || !state.gm_navigation_available())
            .on_press(move |s: &mut State| s.load_session_nav(&load))
            .build(kit)
            .key("session-nav-load"),
    );
    let Some(cache) = state.session_nav_cache(&scope) else {
        return body;
    };
    for section in nav::Section::ALL {
        let rows = &cache.rows[section.index()];
        let offset = state.session_nav_offset(section);
        let end = (offset + nav::PAGE).min(rows.len());
        let mut card = col()
            .key(format!("session-nav-{}", section.key()))
            .w_full()
            .min_w(0.)
            .gap(4.)
            .child(heading(&format!("{} · {}", section.title(), rows.len())));
        if rows.is_empty() {
            card = card.child(muted("None"));
        }
        for (index, entry) in rows.iter().enumerate().skip(offset).take(nav::PAGE) {
            let mut line = col()
                .key(format!("session-nav-{}-row-{index}", section.key()))
                .w_full()
                .min_w(0.)
                .gap(3.)
                .child(muted(entry.caption.clone()))
                .child(muted(entry.provenance.clone()));
            for (action_index, action) in entry.actions.iter().enumerate() {
                let req = nav::Open {
                    scope: scope.clone(),
                    section,
                    index,
                    action_index,
                    row: entry.clone(),
                };
                let key_req = req.clone();
                let disabled = action.status != Status::Active
                    || state.draft_dirty()
                    || !state.gm_navigation_available();
                line = line
                    .child(
                        Button::new(action.caption.clone())
                            .variant(ButtonVariant::Ghost)
                            .disabled(disabled)
                            .on_press(move |s: &mut State| s.open_session_nav(req.clone()))
                            .build(kit)
                            .key(format!(
                                "session-nav-{}-{index}-{action_index}",
                                section.key()
                            ))
                            .on_key_preview(move |s: &mut State, event, tx| {
                                if event.key != rune::Key::Enter
                                    || event.mods.cmd
                                    || event.mods.ctrl
                                    || event.mods.alt
                                    || event.mods.logo
                                    || event.mods.shift
                                    || tx.key_modifier_state().alt_graph()
                                {
                                    return false;
                                }
                                s.open_session_nav(key_req.clone());
                                true
                            }),
                    )
                    .child(muted(action.status.label()));
            }
            card = card.child(line);
        }
        if rows.len() > nav::PAGE {
            let prev = scope.clone();
            let next = scope.clone();
            card = card.child(
                row()
                    .gap(4.)
                    .center_y()
                    .child(
                        action_button(
                            kit,
                            &format!("session-nav-{}-prev", section.key()),
                            "Previous page",
                            false,
                            move |s| {
                                s.session_nav_page(
                                    &prev,
                                    section,
                                    offset,
                                    offset.saturating_sub(nav::PAGE),
                                )
                            },
                        )
                        .disabled(state.blocked() || state.draft_dirty() || offset == 0),
                    )
                    .child(muted(format!("{}–{} of {}", offset + 1, end, rows.len())))
                    .child(
                        action_button(
                            kit,
                            &format!("session-nav-{}-next", section.key()),
                            "Next page",
                            false,
                            move |s| s.session_nav_page(&next, section, offset, end),
                        )
                        .disabled(state.blocked() || state.draft_dirty() || end >= rows.len()),
                    ),
            );
        }
        body = body.child(card);
    }
    body
}
fn location_link_cards(state: &State, kit: &Kit, owner: &crate::location_faction::PageScope) -> El {
    use crate::hierarchy_directory::{self as hierarchy, Status};
    let epoch = state.location_link_epoch(owner);
    let mut body = col()
        .key("location-linked-navigation")
        .w_full()
        .min_w(0.)
        .gap(8.)
        .child(muted(
            "Accepted private links · opening a row never saves or publishes a record.",
        ));
    for section in hierarchy::Section::ALL {
        let mut card = col()
            .key(format!("location-links-{}", section.key()))
            .w_full()
            .min_w(0.)
            .gap(4.)
            .child(heading(section.title()));
        if section == hierarchy::Section::Children {
            card = card.child(state.child_location_view(kit, owner));
        }
        match state.location_link_card(section) {
            Err(e) => card = card.child(muted(e)),
            Ok(result) => {
                if result.rows.is_empty() {
                    card = card.child(muted(if section == hierarchy::Section::Breadcrumbs {
                        "Top level"
                    } else {
                        "None"
                    }));
                }
                let shown = result.rows.len();
                for (i, entry) in result.rows.into_iter().enumerate() {
                    let request = hierarchy::OpenLink {
                        owner: owner.clone(),
                        pane_epoch: epoch,
                        section,
                        target: entry.target,
                    };
                    let disabled = entry.status != Status::Active
                        || !(state.gm_navigation_available() && !state.dossier_editing()
                            || state.draft_dirty() && state.direct_record_navigation_allowed());
                    card = card
                        .child(
                            Button::new(entry.caption)
                                .variant(ButtonVariant::Ghost)
                                .disabled(disabled)
                                .on_press(move |s: &mut State| {
                                    s.open_location_link(request.clone())
                                })
                                .build(kit)
                                .key(format!("location-link-{}-{i}", section.key())),
                        )
                        .child(muted(format!(
                            "{}{}",
                            entry.status.label(),
                            if entry.label.is_empty() {
                                String::new()
                            } else {
                                format!(" — {}", entry.label)
                            }
                        )));
                }
                if result.total > shown {
                    card=card.child(muted(format!("Showing {shown} of {} accepted rows. Use record Search for additional active records.",result.total)));
                }
            }
        }
        body = body.child(card);
    }
    for (placements, key, title) in [
        (false, "maps-of", "Maps of this place"),
        (true, "appears-on", "Appears on"),
    ] {
        let mut card = col()
            .key(format!("location-{key}"))
            .w_full()
            .min_w(0.)
            .gap(4.)
            .child(heading(title));
        match state.location_map_card(placements) {
            Err(e) => card = card.child(muted(e)),
            Ok(result) => {
                let shown = result.rows.len();
                if shown == 0 {
                    card = card.child(muted("None"));
                }
                for (i, entry) in result.rows.into_iter().enumerate() {
                    let request = hierarchy::OpenMapLink {
                        owner: owner.clone(),
                        pane_epoch: epoch,
                        target: entry.target,
                    };
                    let preview = state.location_map_thumbnail(
                        owner,
                        epoch,
                        &request.target.map_id,
                        &format!("location-{key}-{i}-thumbnail"),
                    );
                    let links = col()
                        .min_w(0.)
                        .grow(1.)
                        .gap(2.)
                        .child(
                            Button::new(entry.caption)
                                .variant(ButtonVariant::Ghost)
                                .disabled(
                                    entry.status != Status::Active
                                        || !state.gm_navigation_available()
                                        || state.dossier_editing(),
                                )
                                .on_press(move |s: &mut State| s.open_location_map(request.clone()))
                                .build(kit)
                                .key(format!("location-{key}-{i}")),
                        )
                        .child(muted(entry.status.label()));
                    let mut link_row = rune::row().min_w(0.).w_full().gap(6.).center_y();
                    if let Some(preview) = preview {
                        link_row = link_row.child(preview);
                    }
                    card = card.child(link_row.child(links));
                }
                if shown < result.total {
                    card = card.child(muted(format!(
                        "Showing {shown} of {} accepted rows.",
                        result.total
                    )));
                }
            }
        }
        body = body.child(card);
    }
    if let Some(info) = state.location_thumbnail_page(owner, epoch) {
        let previous = owner.clone();
        let next = owner.clone();
        body = body.child(
            col()
                .key("location-map-thumbnails-page")
                .w_full()
                .gap(3.)
                .child(muted(format!(
                    "Private map artwork previews · {}–{} of {} unique maps",
                    info.offset + 1,
                    info.end,
                    info.total
                )))
                .child(
                    rune::row()
                        .gap(4.)
                        .flex_wrap()
                        .child(
                            action_button(
                                kit,
                                "location-map-thumbnails-prev",
                                "Previous previews",
                                false,
                                move |s| {
                                    s.location_thumbnail_page_navigate(
                                        &previous, epoch, info, false,
                                    )
                                },
                            )
                            .disabled(state.blocked() || info.offset == 0),
                        )
                        .child(
                            action_button(
                                kit,
                                "location-map-thumbnails-next",
                                "Next previews",
                                false,
                                move |s| {
                                    s.location_thumbnail_page_navigate(&next, epoch, info, true)
                                },
                            )
                            .disabled(state.blocked() || info.end >= info.total),
                        ),
                ),
        );
    }
    let enabled =
        state.gm_navigation_available() && !state.dossier_editing() && !state.draft_dirty();
    let request = hierarchy::PrepareAtlasRequest {
        owner: owner.clone(),
        pane_epoch: epoch,
        chooser_epoch: state.atlas_choice_epoch(),
        action: hierarchy::PrepareAtlas::Import,
    };
    let toggle = request.clone();
    let visible = state.atlas_choices_visible(owner, epoch);
    let mut prepare=col().key("location-atlas-preparation").w_full().gap(4.).min_w(0.)
        .child(heading("Prepare atlas · private drafts"))
        .child(muted("Opens the exact Maps directory or map and seeds only a local draft. Apply/Create or Discard separately."))
        .child(action_button(kit,"location-atlas-import","Import map for this location",false,move |s|s.prepare_location_atlas(request.clone())).disabled(!enabled));
    prepare = prepare.child(
        action_button(
            kit,
            "location-atlas-choose",
            if visible {
                "Hide map choices"
            } else {
                "Choose existing map"
            },
            false,
            move |s| s.toggle_atlas_choices(&toggle),
        )
        .disabled(!enabled),
    );
    if visible {
        match state.location_atlas_choices() {
            Err(e) => prepare = prepare.child(muted(e)),
            Ok((entries, total)) => {
                let shown = entries.len();
                for (index, row) in entries.into_iter().enumerate() {
                    let attach = hierarchy::PrepareAtlasRequest {
                        owner: owner.clone(),
                        pane_epoch: epoch,
                        chooser_epoch: state.atlas_choice_epoch(),
                        action: hierarchy::PrepareAtlas::Attach(row.id.clone()),
                    };
                    let place = hierarchy::PrepareAtlasRequest {
                        owner: owner.clone(),
                        pane_epoch: epoch,
                        chooser_epoch: state.atlas_choice_epoch(),
                        action: hierarchy::PrepareAtlas::Place(row.id),
                    };
                    prepare = prepare.child(
                        col()
                            .min_w(0.)
                            .gap(2.)
                            .child(muted(format!(
                                "{} · {}{}",
                                row.caption,
                                row.status.label(),
                                if row.attached {
                                    " · Already attached"
                                } else {
                                    ""
                                }
                            )))
                            .child(
                                rune::row()
                                    .gap(4.)
                                    .flex_wrap()
                                    .child(
                                        action_button(
                                            kit,
                                            &format!("location-atlas-attach-{index}"),
                                            &format!("Attach existing map · {}", row.caption),
                                            false,
                                            move |s| s.prepare_location_atlas(attach.clone()),
                                        )
                                        .disabled(
                                            !enabled
                                                || row.status != Status::Active
                                                || row.attached,
                                        ),
                                    )
                                    .child(
                                        action_button(
                                            kit,
                                            &format!("location-atlas-place-{index}"),
                                            &format!("Prepare new pin form · {}", row.caption),
                                            false,
                                            move |s| s.prepare_location_atlas(place.clone()),
                                        )
                                        .disabled(!enabled || row.status != Status::Active),
                                    ),
                            ),
                    );
                }
                if shown < total {
                    prepare=prepare.child(muted(format!("Showing {shown} of {total} accepted maps; use Maps directory for additional maps.")));
                }
            }
        }
    }
    body = body.child(prepare);

    body
}

fn pane_record_content(
    state: &State,
    kit: &Kit,
    pane_id: Id,
    active: Option<&Tab>,
    focused: bool,
) -> El {
    let Some(tab) = active else {
        return col()
            .w_full()
            .padding(18.0)
            .gap(12.0)
            .child(heading("Empty pane"))
            .child(muted(
                "Open a character or another supported destination from the sidebar.",
            ));
    };
    match &tab.destination {
        Destination::Directory{directory:DirectoryKind::Scenes}=>{
            if focused && let Some(c)=&state.campaign && let Some(directory)=&state.scene_directory{
                if state.scene_editor.guard().is_some_and(|g|g.scene_id.is_none()){
                    crate::scene_editor::editor_view(&state.scene_editor,kit,"scene",State::scene_lens,crate::scene_editor::Actions{
                        browse:State::browse_scene_image,prepare:State::prepare_scene_image,cancel:State::cancel_image_job,image_ticket:state.image_job_ticket(),image_available:state.image_job_available(),image_cancel_available:state.image_job_cancel_available(),image_status:state.image_job_status().into(),apply:State::apply_scene,discard:State::discard_scene
                    },state.blocked(),state.workspace_input_blocked())
                }else{
                    crate::scene_editor::directory_view(directory,&crate::scene_editor::DirectoryScope{campaign_id:c.id.clone(),revision:state.revision},kit,"scene-library",State::scene_directory_event,state.blocked()||state.draft_dirty())
                }
            }else{col().w_full().padding(12.).child(button(state, kit,&format!("focus-pane-{pane_id}"),"Focus Scenes",true,true,Action::Focus{tab_id:tab.id}))}
        }
        Destination::Record{record_kind:RecordKind::Scene,..}=>{
            if focused && state.editor_ready(&tab.destination){
                crate::scene_editor::editor_view(&state.scene_editor,kit,"scene",State::scene_lens,crate::scene_editor::Actions{
                    browse:State::browse_scene_image,prepare:State::prepare_scene_image,cancel:State::cancel_image_job,image_ticket:state.image_job_ticket(),image_available:state.image_job_available(),image_cancel_available:state.image_job_cancel_available(),image_status:state.image_job_status().into(),apply:State::apply_scene,discard:State::discard_scene
                },state.blocked(),state.workspace_input_blocked())
            }else{
                col().w_full().padding(12.).child(heading(&title(state,&tab.destination))).child(if focused{muted("Accepted Scene unavailable; refresh explicitly.")}else{button(state, kit,&format!("focus-pane-{pane_id}"),"Focus Scene",true,true,Action::Focus{tab_id:tab.id})})
            }
        }
        Destination::Directory{directory:DirectoryKind::Search}=>{
            if focused && let Some(context)=state.search_context() && let Some(owner)=state.search_owner() {
                let input_owner=owner.clone();
                crate::record_search_view::record_search_view(&state.record_search,kit,"record-search",&context,state.search_actions_blocked(),
                    move |s:&mut State,g|s.search_lens(&input_owner,g),move |s:&mut State,event|s.search_event(&owner,event))
            }else{
                col().w_full().padding(12.).child(button(state, kit,&format!("focus-pane-{pane_id}"),"Focus search",true,true,Action::Focus{tab_id:tab.id}))
            }
        }
        Destination::Directory{directory:DirectoryKind::Archive}=>{
            if focused && let Some(c)=&state.campaign && let Some(directory)=&state.archive_directory {
                crate::record_lifecycle_view::lifecycle_directory_view(directory,kit,"record-archive",&c.id,state.revision,state.blocked()||state.draft_dirty(),State::archive_event)
            }else{
                col().w_full().padding(12.).child(button(state, kit,&format!("focus-pane-{pane_id}"),"Focus archive",true,true,Action::Focus{tab_id:tab.id}))
            }
        }
        Destination::Record { .. } if tab.destination.npc_id().is_some() => {
            let id = tab.destination.npc_id().unwrap();
            if focused && state.editor_ready(&tab.destination) && state.selected.as_ref().is_some_and(|npc| npc.id == id) {
                if state.show_relationships || state.show_faction_panel || state.artwork_editor.guard().is_some() {
                    relationship_record_panel(state,kit,||artwork_knowledge_panel(state,kit,false,||faction_record_panel(state,kit,col)))
                } else {
                    let controls = relationship_record_panel(state,kit,||artwork_knowledge_panel(state,kit,false,||faction_record_panel(state,kit,col)));
                    editor(state, kit, pane_id, controls)
                }
            } else {
                let npc = state.campaign.as_ref().and_then(|campaign| campaign.npcs.iter().find(|npc| npc.id == id));
                let mut panel = col().w_full().padding(16.0).gap(12.0)
                    .child(heading(&title(state, &tab.destination)).key(format!("pane-{pane_id}-record-title")));
                if let Some(npc) = npc {
                    panel = panel
                        .child(muted("Read-only until this tab is focused."))
                        .child(text(npc.public_description()).font(type_::BODY).color(tint("#e8e3d8")).wrap())
                        .child(if state.editor_archived(&tab.destination){muted("Archived record (read only). Restore it explicitly before editing.")}else if focused{muted("Accepted NPC notes unavailable; reopen or refresh explicitly.")}else{button(state, kit, &format!("focus-pane-{pane_id}"), "Focus to edit", true, true, Action::Focus { tab_id: tab.id })});
                } else {
                    panel = panel.child(muted("This record is unavailable."));
                }
                panel
            }
        }
        Destination::Record { .. } if tab.destination.map_id().is_some() => {
            if focused && state.active_map.is_some() && state.editor_ready(&tab.destination) && !state.editor_archived(&tab.destination) { crate::map_view::gm_map(state, kit) } else { col().w_full().padding(16.0).gap(12.0).child(heading(&title(state, &tab.destination))).child(button(state, kit, &format!("focus-pane-{pane_id}"), "Focus map", true, true, Action::Focus { tab_id: tab.id })) }
        }
        Destination::Record {record_kind:RecordKind::Location|RecordKind::Faction,..} => {
            if focused && state.editor_ready(&tab.destination) {
                let faction=matches!(&tab.destination,Destination::Record{record_kind:RecordKind::Faction,..});
                if state.show_relationships || state.show_faction_panel || state.artwork_editor.guard().is_some() {
                    relationship_record_panel(state,kit,||artwork_knowledge_panel(state,kit,false,||if faction {faction_record_panel(state,kit,col)} else {col()}))
                } else {
                    let controls=relationship_record_panel(state,kit,||artwork_knowledge_panel(state,kit,false,||if faction {faction_record_panel(state,kit,col)} else {col()}));
                    let scope=state.dossier_page_scope();
                    let begin=scope.clone();
                    let apply=scope.clone();
                    let cancel=scope.clone();
                    let undo=scope.clone();
                    let redo=scope.clone();
                    let editing=state.dossier_editing();
                    dossier_view(&state.dossier,&state.dossier_index(),kit,"dossier",crate::location_faction::PageView {
                        editing, edit_entry: scope.is_some() && state.local_edit_entry_allowed(), enabled: scope.is_some() && !state.blocked() && (editing || !state.draft_dirty()),
                        wide: state.npc_wide_dossier(pane_id),
                        banner: state.private_artwork_slot_view(if faction {crate::artwork_editor::Slot::FactionBanner} else {crate::artwork_editor::Slot::LocationBanner}),
                        image: state.private_artwork_slot_view(if faction {crate::artwork_editor::Slot::FactionImage} else {crate::artwork_editor::Slot::LocationImage}),
                        navigation: if !faction&&!editing {scope.as_ref().map(|owner| location_link_cards(state,kit,owner))} else {None},
                        controls, lens: State::dossier_lens,
                        begin: Box::new(move |s: &mut State| if let Some(scope)=begin.as_ref() {s.begin_dossier_edit(scope)}),
                        apply: Box::new(move |s: &mut State| if let Some(scope)=apply.as_ref() {s.apply_dossier_edit(scope)}),
                        discard: Box::new(move |s: &mut State| if let Some(scope)=cancel.as_ref() {s.cancel_dossier_edit(scope)}),
                        undo: Box::new(move |s: &mut State| if let Some(scope)=undo.as_ref() {s.dossier_history(scope,false)}),
                        redo: Box::new(move |s: &mut State| if let Some(scope)=redo.as_ref() {s.dossier_history(scope,true)}),
                    })
                }
            } else {
                col().w_full().padding(16.).gap(12.).child(heading(&title(state,&tab.destination)))
                    .child(if state.editor_archived(&tab.destination) {muted("Archived record (read only). Restore it explicitly before editing.")} else if focused {muted("Accepted record unavailable; open or refresh explicitly.")} else {button(state, kit,&format!("focus-pane-{pane_id}"),"Focus to edit",true,true,Action::Focus{tab_id:tab.id})})
            }
        }
        Destination::Record {record_kind:RecordKind::Item,..} => {
            if focused && state.editor_ready(&tab.destination) {
                artwork_knowledge_panel(state,kit,true,||public_card_record_panel(state,kit,||{
                    let scope=state.item_page_scope();
                    if state.item_editing(){
                        let apply=scope.clone();let cancel=scope.clone();
                        item_view(&state.item_editor,kit,"item",State::item_lens,move|s: &mut State|if let Some(scope)=apply.as_ref(){s.apply_item_edit(scope)},move|s: &mut State|if let Some(scope)=cancel.as_ref(){s.cancel_item_edit(scope)},!state.blocked())
                    }else{
                        let edit=scope.clone();let undo=scope.clone();let redo=scope.clone();
                        crate::item_editor::item_read_view(&state.item_editor,kit,"item",crate::item_editor::ReadAdmission{edit_entry:scope.is_some()&&state.local_edit_entry_allowed(),history:scope.is_some()&&!state.blocked()&&!state.draft_dirty()},
                            move|s: &mut State|if let Some(scope)=edit.as_ref(){s.begin_item_edit(scope)},move|s: &mut State|if let Some(scope)=undo.as_ref(){s.item_history(scope,false)},move|s: &mut State|if let Some(scope)=redo.as_ref(){s.item_history(scope,true)})
                    }
                }))
            }else{
                col().w_full().padding(16.).gap(12.).child(heading(&title(state,&tab.destination)))
                    .child(if state.editor_archived(&tab.destination){muted("Archived item (read only). Restore it explicitly before editing.")}else if focused{muted("Accepted item unavailable; reopen or refresh explicitly.")}else{button(state, kit,&format!("focus-pane-{pane_id}"),"Focus to edit",true,true,Action::Focus{tab_id:tab.id})})
            }
        }
        Destination::Directory {directory:DirectoryKind::Items} => {
            crate::item_catalog_view::catalog_view(state,kit,pane_id,tab,focused)
        }
        Destination::Inventory {} => {
            if focused && state.editor_ready(&tab.destination) {
                let scope=state.inventory_page_scope();
                let begin=scope.clone();let apply=scope.clone();let cancel=scope.clone();let undo=scope.clone();let redo=scope.clone();
                let editing=state.inventory_editing();
                inventory_view(&state.inventory_editor,kit,"inventory",crate::inventory_editor::PageView {
                    editing, edit_entry: scope.is_some() && state.local_edit_entry_allowed(), enabled: scope.is_some() && !state.blocked() && (editing || !state.draft_dirty()),
                    lens:State::inventory_lens,
                    begin:Box::new(move |s:&mut State|if let Some(scope)=begin.as_ref(){s.begin_inventory_edit(scope)}),
                    apply:Box::new(move |s:&mut State|if let Some(scope)=apply.as_ref(){s.apply_inventory_edit(scope)}),
                    discard:Box::new(move |s:&mut State|if let Some(scope)=cancel.as_ref(){s.cancel_inventory_edit(scope)}),
                    undo:Box::new(move |s:&mut State|if let Some(scope)=undo.as_ref(){s.inventory_history(scope,false)}),
                    redo:Box::new(move |s:&mut State|if let Some(scope)=redo.as_ref(){s.inventory_history(scope,true)}),
                })
            } else {
                col().w_full().padding(16.).gap(12.).child(heading("Party inventory"))
                    .child(if focused{muted("Accepted inventory unavailable; reopen or refresh explicitly.")}else{button(state, kit,&format!("focus-pane-{pane_id}"),"Focus to edit",true,true,Action::Focus{tab_id:tab.id})})
            }
        }
        Destination::Directory { directory: directory_kind @ (DirectoryKind::Locations|DirectoryKind::Factions) } => {
            let kind=match directory_kind{DirectoryKind::Locations=>DossierKind::Location,_=>DossierKind::Faction};
            let mut directory=col().w_full().padding(16.).gap(10.).child(heading(directory_kind.label()));
            if focused {
                directory=directory.child(input(&state.new_dossier_name,"new-dossier-name","New record name",|s|&mut s.new_dossier_name))
                    .child(action_button(kit,"create-dossier","Create record",true,move|s|{
                        let name=s.new_dossier_name.text.clone();
                        s.report(move|model|model.create_dossier(kind,name));
                    }));
            }
            let hierarchy_kind=if kind==DossierKind::Location{crate::hierarchy_directory::Kind::Location}else{crate::hierarchy_directory::Kind::Faction};
            directory=directory.child(hierarchy_directory(state,kit,pane_id,tab,hierarchy_kind));
            directory
        }
        Destination::Record {record_kind:RecordKind::Session|RecordKind::Thread,..} => {
            if focused && state.editor_ready(&tab.destination){
                let is_thread=matches!(tab.destination,Destination::Record{record_kind:RecordKind::Thread,..});
                let history=if is_thread {
                    let undo=state.thread_page_scope();let redo=undo.clone();
                    row().gap(4.)
                       .child(action_button(kit,"story-history-undo","Undo campaign edit",false,move |s|if let Some(scope)=undo.as_ref(){s.thread_history(scope,false)}).disabled(state.blocked()||state.draft_dirty()||state.thread_editing()))
                       .child(action_button(kit,"story-history-redo","Redo campaign edit",false,move |s|if let Some(scope)=redo.as_ref(){s.thread_history(scope,true)}).disabled(state.blocked()||state.draft_dirty()||state.thread_editing()))
                }else{row().gap(4.).child(action_button(kit,"story-history-undo","Undo campaign edit",false,|s|s.step_map_history(false)).disabled(state.draft_dirty()))
                    .child(action_button(kit,"story-history-redo","Redo campaign edit",false,|s|s.step_map_history(true)).disabled(state.draft_dirty()))};
                let content=relationship_record_panel(state,kit,||if matches!(tab.destination,Destination::Record{record_kind:RecordKind::Session,..}){
                    if state.session_editor.editing(){
                        col().w_full().gap(4.).child(action_button(kit,"session-read","Read / Quick Capture",false,State::read_session_mode).disabled(state.session_editor.is_dirty()))
                            .child(session_view(&state.session_editor,kit,"session",State::session_lens,note_owner_actions()))
                    }else if state.show_session_places {
                        let panel=state.session_places.as_ref().zip(state.session_places_catalog.as_ref()).map_or_else(
                            ||muted("Accepted session place choices unavailable; refresh or reopen."),
                            |(composer,catalog)|crate::session_places_view::composer_view(
                                composer,catalog,kit,"session-places",
                                crate::session_places_view::ViewAdmission{actions_blocked:state.blocked(),input_blocked:state.workspace_input_blocked()},
                                crate::session_places_view::ViewActions::<State>{event:State::session_places_event,input:State::session_places_input}
                            ));
                        col().w_full().gap(4.).child(action_button(kit,"session-places-back","Read / Quick Capture",false,|s|s.request_owner_surface_close(crate::draft_navigation::Surface::SessionPlaces)).disabled(!state.direct_record_navigation_allowed())).child(panel)
                    }else{
                        col().w_full().gap(4.)
                            .child(action_button(kit,"session-places-open","Planned places / recorded visits",false,State::toggle_session_places)
                                .disabled(state.draft_dirty()||state.blocked()||state.session_places_catalog.is_none()))
                            .child(session_read_view(&state.session_editor,kit,"session",State::session_lens,State::capture_session_note,State::edit_session_mode,State::discard_capture,|field|state.mention_navigation(field),state.session_beat_read_allowed(),State::read_session_beat)).child(session_nav_cards(state,kit))
                    }
                }else{
                    public_card_record_panel(state,kit,||{
                        if state.thread_editing(){
                            thread_view(&state.thread_editor,&state.thread_index(),kit,"thread",State::thread_lens,crate::rich_notes_view::OwnerActions{
                                apply:State::apply_thread_current,discard:State::cancel_thread_current,note_admission:State::note_structure_allowed},
                                crate::thread_editor::ThreadAdmission{commit_allowed:!state.blocked(),input_allowed:!state.workspace_input_blocked(),wide:state.npc_wide_dossier(pane_id)})
                        }else{
                            let scope=state.thread_page_scope();let edit=scope.clone();
                            crate::thread_editor::thread_read_view(&state.thread_editor,&state.thread_index(),kit,"thread",scope.is_some()&&state.local_edit_entry_allowed(),state.npc_wide_dossier(pane_id),move |s: &mut State|if let Some(scope)=edit.as_ref(){s.begin_thread_edit(scope)},|field|state.mention_navigation(field))
                        }
                    })
                });
                col().w_full().gap(4.).child(history).child(content)
            }else{
                col().w_full().padding(16.).gap(12.).child(heading(&title(state,&tab.destination)))
                    .child(if state.editor_archived(&tab.destination){muted("Archived record (read only). Restore it explicitly before editing.")}else if focused{muted("Accepted story record unavailable; reopen or refresh explicitly.")}else{button(state, kit,&format!("focus-pane-{pane_id}"),"Focus to edit",true,true,Action::Focus{tab_id:tab.id})})
            }
        }
        Destination::Directory{directory:DirectoryKind::Sessions}=>story_directory(state,kit,pane_id,tab,crate::story_directory::Kind::Sessions),
        Destination::Directory{directory:DirectoryKind::Threads}=>story_directory(state,kit,pane_id,tab,crate::story_directory::Kind::Threads),
        Destination::Directory { directory: DirectoryKind::Maps } => {
            let mut directory = col().w_full().padding(16.0).gap(10.0).child(heading("Maps"));
            if focused {directory=directory.child(crate::map_view::create_map_panel(state,kit));}
            for (index,map) in state.map_directory.iter().enumerate() { directory = directory.child(button(state, kit, &format!("directory-{pane_id}-map-{index}"), &format!("{} · {} · {}×{}", map.name, map.kind, map.width,map.height), false, true, Action::Open { destination: Destination::map(map.id.clone()), pane_id: Some(pane_id) })); }
            directory
        }
        Destination::Directory { directory: DirectoryKind::Characters } => {
            let mut directory = col().w_full().padding(16.0).gap(10.0)
                .child(heading("Characters").key(format!("pane-{pane_id}-directory")));
            if focused {
                if let Some((composer, registry)) = state.creature_view_data() {
                    directory = directory.child(action_button(kit,"close-creature-catalog","Close fictional creature catalog",false,State::close_creatures).disabled(state.blocked()||state.draft_dirty()))
                        .child(crate::creature_catalog_view::composer_view(composer,registry,kit,"creature-catalog",crate::creature_catalog_view::ViewAdmission { actions_blocked:state.blocked(), input_blocked:state.workspace_input_blocked() },State::creature_input,State::creature_event));
                    return directory;
                }
                directory = directory.child(action_button(kit,"open-creature-catalog","Fictional creature catalog",false,State::load_creatures).disabled(state.blocked()||state.draft_dirty()));
            }
            if let Some(campaign) = &state.campaign {
                for (index, npc) in campaign.npcs.iter().enumerate().filter(|(_,npc)|!campaign.is_archived("npc",&npc.id)) {
                    directory = directory.child(button(
                        state,
                        kit, &format!("directory-{pane_id}-npc-{index}"), &npc.name, false, true,
                        Action::Open { destination: Destination::npc(npc.id.clone()), pane_id: Some(pane_id) },
                    ));
                }
            }
            directory
        }
        Destination::Record{record_kind:RecordKind::Creature|RecordKind::CreatureDefinition,..}=>col().w_full().padding(16.).child(heading(&title(state,&tab.destination))).child(muted("Creature catalog record (read only). Native creature editing remains separate.")),
        _ => col().w_full().padding(18.0).gap(12.0)
            .child(heading(&title(state, &tab.destination)))
            .child(muted("This semantic destination is preserved by the workspace. Its native editor has not been migrated yet.")),
    }
}

fn parse_tab(id: &str) -> Option<Id> {
    id.strip_prefix("tab-")?.parse().ok()
}

fn pane(
    state: &State,
    kit: &Kit,
    pane_id: Id,
    tabs: &[Tab],
    active_id: Option<Id>,
    focused_pane: Id,
    all_panes: &[Id],
) -> El {
    let focused = pane_id == focused_pane;
    let active = active_id.and_then(|active| tabs.iter().find(|tab| tab.id == active));
    let active_key = active_id.map(|id| format!("tab-{id}"));
    let items = tabs.iter().map(|tab| {
        TabItem::<State>::new(format!("tab-{}", tab.id), title(state, &tab.destination))
            .marked(!focused && Some(tab.id) == active_id)
    });
    let order_scope = state.dock_scope();
    let strip = TabStrip::<State>::new(format!("pane-{pane_id}-tabs"), TabOrientation::Horizontal)
        .tabs(items)
        // Clicking the active content in a background pane must still focus
        // that pane. Mark it visually, but let it behave as an unselected tab.
        .active(if focused { active_key.as_deref() } else { None })
        .label(format!("Pane {pane_id} tabs"))
        .overflow(TabOverflow::Scroll { fade_width: 12.0 })
        .tab_min_width(80.0)
        // Select on release: selecting on mouse-down would submit Focus and
        // make the workspace inert before an actual reorder completes. A
        // Move acknowledgement focuses the moved tab itself.
        .select_on_drag_start(false)
        .tear_out(Some(TearOutSpec {
            lone: true,
            ..TearOutSpec::default()
        }))
        .on_tear_move(move |state, event, tx| state.dock_hover(pane_id, event, tx))
        .on_tear_out(move |state, event, tx| state.dock_release(pane_id, event, tx))
        .on_select(|state, tab, _| {
            if let Some(tab_id) = parse_tab(tab) {
                state.request_workspace_action(Action::Focus { tab_id });
            }
        })
        .on_close(|state, tab, _| {
            if let Some(tab_id) = parse_tab(tab) {
                state.request_workspace_action(Action::Close { tab_id });
            }
        })
        .on_reorder(move |state, reorder, _| {
            state.dock_reorder(order_scope.as_ref(), pane_id, reorder)
        });
    let strip = if let Some(drag) = state.tab_drag.get(&pane_id) {
        strip.drag_state(drag, move |state| {
            state.tab_drag.entry(pane_id).or_default()
        })
    } else {
        strip
    };
    let strip = strip.build(kit).h(34.0).min_h(34.0).max_h(34.0).w_full();
    let strip = if state.workspace_action_controls_enabled() {
        strip
    } else {
        strip.inert().opacity(0.55)
    };

    let preview = state.docking_preview(pane_id);
    let dock_label = match preview {
        Some(crate::workspace_docking::Intent::Move { .. }) => "Dock here",
        Some(crate::workspace_docking::Intent::Split { edge, .. }) => match edge {
            crate::workspace_docking::Edge::Left => "Dock ←",
            crate::workspace_docking::Edge::Right => "Dock →",
            crate::workspace_docking::Edge::Top => "Dock ↑",
            crate::workspace_docking::Edge::Bottom => "Dock ↓",
        },
        None if focused => "Focused pane",
        None => "Background pane",
    };
    let focus_label = muted(dock_label).key(format!("pane-{pane_id}-focus-state"));
    let mut controls = row()
        .w_full()
        .min_w(0.0)
        .h(28.0)
        .min_h(28.0)
        .max_h(28.0)
        .gap(4.0)
        .center_y()
        .scroll_x();
    if let Some(tab) = active {
        if tabs.len() > 1 {
            controls = controls
                .child(button(
                    state,
                    kit,
                    &format!("split-right-{pane_id}"),
                    "Split →",
                    false,
                    true,
                    Action::Split {
                        tab_id: tab.id,
                        target_pane_id: pane_id,
                        axis: Axis::Horizontal,
                        side: Side::After,
                    },
                ))
                .child(button(
                    state,
                    kit,
                    &format!("split-down-{pane_id}"),
                    "Split ↓",
                    false,
                    true,
                    Action::Split {
                        tab_id: tab.id,
                        target_pane_id: pane_id,
                        axis: Axis::Vertical,
                        side: Side::After,
                    },
                ));
        }
        controls = controls.child(button(
            state,
            kit,
            &format!("close-tab-{}", tab.id),
            "Close",
            false,
            true,
            Action::Close { tab_id: tab.id },
        ));
        for target in all_panes.iter().filter(|candidate| **candidate != pane_id) {
            controls = controls.child(button(
                state,
                kit,
                &format!("move-tab-{}-to-{target}", tab.id),
                &format!("Move to {target}"),
                false,
                true,
                Action::Move {
                    tab_id: tab.id,
                    pane_id: *target,
                    index: 0,
                },
            ));
        }
    }

    let camera_only = state.camera_only_input();
    let pane = col()
        .key(format!("workspace-pane-{pane_id}"))
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .gap(4.0)
        .padding(6.0)
        .border(
            if focused { 1.5 } else { 1.0 },
            if preview.is_some() {
                tint("#e7be78")
            } else if focused {
                tint("#91a9a5")
            } else {
                tint("#3e5056")
            },
        )
        .radius(7.0)
        .fill(tint("#1c262d"))
        .child(if camera_only { strip.inert() } else { strip })
        .child(focus_label)
        .child(if camera_only {
            controls.inert()
        } else {
            controls
        })
        .child({
            let viewport = col()
                .key(format!("pane-{pane_id}-viewport"))
                .on_layout_tx(move |state: &mut State, rect, tx| {
                    state.dock_measurement(pane_id, rect, tx.scale())
                })
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .min_w(0.0);
            let content = pane_content(state, kit, pane_id, active, focused);
            if !focused && active.is_some_and(|tab| state.comparison_image_available(pane_id, tab))
            {
                // Wheel belongs to the decorative artwork viewport, not a
                // competing outer record scroll or the focused owner.
                viewport.child(content)
            } else if let Some((scope, key, x, y)) =
                active.and_then(|tab| state.directory_scroll_view(pane_id, tab))
            {
                let restore = key.clone();
                let inner = col().key(key).w_full().grow(1.).min_h(0.).min_w(0.);
                // Keep record editors wrapped to the available pane width;
                // a two-axis viewport measures natural width and would
                // change the existing text/IME layout.
                let inner = if active
                    .is_some_and(|tab| matches!(tab.destination, Destination::Record { .. }))
                {
                    inner.scroll(ScrollSpec::default())
                } else {
                    inner.scroll_xy()
                };
                viewport.child(
                    inner
                        .on_mount(move |_: &mut State, tx| {
                            tx.scroll_to_instant(restore.clone(), x, y)
                        })
                        .on_scroll_offset(state.directory_scroll_observer(scope))
                        .child(content),
                )
            } else if active.is_some_and(|tab| {
                matches!(
                    tab.destination,
                    Destination::Directory {
                        directory: DirectoryKind::Items | DirectoryKind::Search
                    }
                )
            }) {
                viewport.child(content)
            } else {
                viewport.scroll(ScrollSpec::default()).child(content)
            }
        });
    if camera_only && !focused {
        pane.inert()
    } else {
        pane
    }
}

/// The pinned Rune kit SplitPane exposes change callbacks but not pointer
/// release; its debounce can checkpoint while a divider remains pressed.
/// Keep the same pane/handle keys, geometry, separator and keyboard semantics,
/// with an app-owned explicit pointer lifecycle.
fn split_view(
    state: &State,
    kit: &Kit,
    split_id: Id,
    axis: Axis,
    accepted: f64,
    first: El,
    second: El,
) -> El {
    let key = format!("workspace-split-{split_id}");
    let horizontal = axis == Axis::Horizontal;
    let extent =
        rune::memo::layout_with(&key, move |rect| if horizontal { rect[2] } else { rect[3] })
            .unwrap_or(0.0);
    let available = (extent - 2.0).max(0.0);
    let (min, max) = state.split_bounds(available);
    let ratio = state.split_render_ratio(split_id, accepted).clamp(min, max);
    let scope = state.split_pointer_scope(split_id);
    let axis_row = || if horizontal { row() } else { col() };
    let slot = |key: &'static str, weight, child: El| {
        let slot = el()
            .key(key)
            .grow(weight)
            .min_w(0.0)
            .min_h(0.0)
            .child(child.w_full().h_full().min_w(0.0).min_h(0.0));
        if horizontal {
            slot.h_full()
        } else {
            slot.w_full()
        }
    };
    let spacer = |key: &'static str, weight| {
        let spacer = el()
            .key(key)
            .grow(weight)
            .min_w(0.0)
            .min_h(0.0)
            .a11y_hidden();
        if horizontal {
            spacer.h_full()
        } else {
            spacer.w_full()
        }
    };
    let divider_color = if state.split_pointer_active_for(split_id) {
        kit.c.border_focus
    } else {
        kit.c.border_muted
    };
    let divider = el().key("split-divider").fill(divider_color).a11y_hidden();
    let divider = if horizontal {
        divider.w(2.).min_w(2.).h_full()
    } else {
        divider.w_full().h(2.).min_h(2.)
    };
    let cursor = if horizontal {
        rune::Cursor::ResizeEw
    } else {
        rune::Cursor::ResizeNs
    };
    let orientation = if horizontal {
        rune::Orientation::Vertical
    } else {
        rune::Orientation::Horizontal
    };
    let current = move |state: &State| state.split_render_ratio(split_id, accepted).clamp(min, max);
    let adjust = move |state: &mut State, next: f32, tx: &mut rune::Tx| {
        let next = next.clamp(min, max);
        if (next - current(state)).abs() > f32::EPSILON {
            state.preview_split_resize(split_id, next, tx);
        } else {
            tx.live_only();
        }
    };
    let mut handle = el()
        .key(format!("split-handle-{split_id}"))
        .role("separator")
        .orientation(orientation)
        .label("Resize GM workspace panes")
        .range_value(f64::from(ratio), f64::from(min), f64::from(max))
        .range_step(0.02)
        .cursor(cursor)
        .fill(rune::Color::TRANSPARENT)
        .transition(rune::Transition::none())
        .on_drag(move |state: &mut State, drag, tx| {
            state.pointer_split_resize(scope.as_ref(), axis, available, drag, tx);
        })
        .on_step(move |state: &mut State, steps, tx| {
            let next = current(state) + steps as f32 * 0.02;
            adjust(state, next, tx);
        })
        .on_step_limit(move |state: &mut State, to_max, tx| {
            adjust(state, if to_max { max } else { min }, tx);
        })
        .on_set_value(move |state: &mut State, value, tx| {
            if value.is_finite() {
                adjust(state, value as f32, tx);
            } else {
                tx.live_only();
            }
        });
    if !state.camera_only_input()
        && (!state.split_pointer_active() || state.split_pointer_active_for(split_id))
    {
        handle = handle
            .focusable(true)
            .focus_ring(2., -2., kit.c.border_focus)
            .on_key(move |state: &mut State, ev, tx| {
                if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo {
                    return false;
                }
                let step = if ev.mods.shift { 0.1 } else { 0.02 };
                let ratio = current(state);
                let next = match (axis, &ev.key) {
                    (Axis::Horizontal, rune::Key::Left | rune::Key::Right) => {
                        let sign = if tx.key_direction() == rune::Direction::Rtl {
                            -1.0
                        } else {
                            1.0
                        };
                        ratio
                            + sign
                                * if ev.key == rune::Key::Right {
                                    step
                                } else {
                                    -step
                                }
                    }
                    (Axis::Vertical, rune::Key::Up | rune::Key::Down) => {
                        ratio
                            + if ev.key == rune::Key::Down {
                                step
                            } else {
                                -step
                            }
                    }
                    (_, rune::Key::Home) if !ev.mods.shift => min,
                    (_, rune::Key::End) if !ev.mods.shift => max,
                    _ => return false,
                };
                adjust(state, next, tx);
                true
            });
    } else {
        handle = handle.focusable(false);
    }
    let handle = if horizontal {
        handle.pin(Some(-2.), Some(0.), Some(-2.), Some(0.))
    } else {
        handle.pin(Some(0.), Some(-2.), Some(0.), Some(-2.))
    };
    let anchor = el().key("split-handle-anchor").child(handle);
    let anchor = if horizontal {
        anchor.w(2.).min_w(2.).h_full()
    } else {
        anchor.w_full().h(2.).min_h(2.)
    };
    el().key(key)
        .w_full()
        .h_full()
        .min_w(0.)
        .min_h(0.)
        .child(
            axis_row()
                .key("split-panes")
                .w_full()
                .h_full()
                .min_w(0.)
                .min_h(0.)
                .child(slot("split-first", ratio, first))
                .child(divider)
                .child(slot("split-second", 1.0 - ratio, second)),
        )
        .child(
            axis_row()
                .key("split-handle-track")
                .pin(Some(0.), Some(0.), Some(0.), Some(0.))
                .child(spacer("split-spacer-first", ratio))
                .child(anchor)
                .child(spacer("split-spacer-second", 1.0 - ratio)),
        )
}

fn render_node(state: &State, kit: &Kit, node: &Node, focused: Id, panes: &[Id]) -> El {
    match node {
        Node::Pane {
            id,
            tabs,
            active_tab,
        } => {
            let content = pane(state, kit, *id, tabs, *active_tab, focused, panes);
            // Keep other panes mounted and visible without allowing pointer or
            // keyboard actions to escape a held divider capture.
            if state.split_pointer_active() {
                content.inert()
            } else {
                content
            }
        }
        Node::Split {
            id,
            axis,
            ratio,
            first,
            second,
        } => split_view(
            state,
            kit,
            *id,
            *axis,
            *ratio,
            render_node(state, kit, first, focused, panes),
            render_node(state, kit, second, focused, panes),
        ),
    }
}

pub fn workspace(state: &State, kit: &Kit) -> El {
    state.begin_directory_scroll_render();
    let Some(status) = &state.workspace else {
        return el().key("workspace-empty").grow(1.0).min_w(0.0).h_full().padding(20.0)
            .child(
                col().gap(12.0)
                    .child(heading("Campaign workspace"))
                    .child(muted("Create or open a campaign, then add or select a character. Player output is controlled separately.")),
            );
    };
    let mut panes = Vec::new();
    let arrangement = &status.state.working;
    arrangement.tree.collect_panes(&mut panes);
    col()
        .key("workspace-tree")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .padding(6.0)
        .child(
            render_node(
                state,
                kit,
                &arrangement.tree,
                arrangement.focused_pane,
                &panes,
            )
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0),
        )
}
