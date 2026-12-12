use super::*;

#[test]
fn exact_map_pin_selection_checkpoint_survives_open_back_and_preserves_position() {
    use crate::workspace::{Action, Direction};
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic map selection checkpoint");
    model.request_new().unwrap();
    model
        .create_dossier(DossierKind::Location, "Harbor".into())
        .unwrap();
    let location_id = model.campaign.as_ref().unwrap().locations[0].id.clone();
    let image = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==";
    let prepared: serde_json::Value = model
        .host()
        .unwrap()
        .call(
            "asset.prepareImage",
            serde_json::json!({"base64":image.split_once(',').unwrap().1}),
        )
        .unwrap();
    let revision = model.revision;
    let created: serde_json::Value = model.host().unwrap().call(
        "map.create",
        serde_json::json!({
            "expectedRevision":revision,"name":"Harbor map","kind":"City",
            "image":{"type":"img","url":prepared["dataUrl"]},"width":4,"height":4,
            "locationIds":[location_id.clone()],"pins":[{"id":"harbor-pin","locationId":location_id.clone(),"x":0.4,"y":0.6,"label":"Harbor","destinationMapId":null}],"party":null
        }),
    ).unwrap();
    let map_id = created["map"]["id"].as_str().unwrap().to_owned();
    let snapshot = model.host().unwrap().inspect().unwrap();
    model.accept_snapshot(snapshot, false);
    model.refresh_maps().unwrap();
    model
        .workspace_action(Action::Open {
            destination: Destination::Record {
                record_kind: RecordKind::Map,
                record_id: map_id.clone(),
            },
            pane_id: None,
        })
        .unwrap();
    let tab = model
        .workspace
        .as_ref()
        .unwrap()
        .focused_tab()
        .unwrap()
        .clone();
    let layout_id = model.workspace.as_ref().unwrap().state.active_layout;
    model.sync_map_focus(Some(&tab), layout_id).unwrap();
    let mut selected_position = tab.position.clone();
    selected_position.scroll_x = 12.0;
    selected_position.scroll_y = 34.0;
    selected_position.camera = Some(crate::map_canvas::Camera {
        x: 0.2,
        y: 0.7,
        zoom: 1.5,
    });
    selected_position.filter = "keep this map position".into();
    model
        .workspace_action(Action::SetPosition {
            tab_id: tab.id,
            position: selected_position.clone(),
        })
        .unwrap();
    model
        .active_map
        .as_mut()
        .unwrap()
        .canvas
        .select_accepted_pin(crate::map_canvas::AnchorKey {
            kind: crate::map_canvas::AnchorKind::Pin,
            id: "harbor-pin".into(),
        })
        .unwrap();
    model
        .workspace_action(Action::Open {
            destination: Destination::Record {
                record_kind: RecordKind::Location,
                record_id: location_id.clone(),
            },
            pane_id: None,
        })
        .unwrap();
    assert!(matches!(
        &model.workspace.as_ref().unwrap().focused_tab().unwrap().destination,
        Destination::Record { record_kind: RecordKind::Location, record_id } if record_id == &location_id
    ));
    model
        .workspace_action(Action::Navigate {
            direction: Direction::Back,
            disposition: None,
        })
        .unwrap();
    let reopened = model.workspace.as_ref().unwrap().focused_tab().unwrap();
    assert_eq!(reopened.destination.map_id(), Some(map_id.as_str()));
    let mut expected = selected_position;
    expected.selected_pin_id = Some("harbor-pin".into());
    assert_eq!(reopened.position, expected);
    assert_eq!(
        model
            .active_map
            .as_ref()
            .unwrap()
            .canvas
            .selected()
            .unwrap()
            .id,
        "harbor-pin"
    );
    let exact: serde_json::Value = model
        .host()
        .unwrap()
        .call("workspace.status", serde_json::json!({}))
        .unwrap();
    fn exact_map_tab<'a>(
        tree: &'a serde_json::Value,
        map_id: &str,
    ) -> Option<&'a serde_json::Value> {
        if tree["kind"] == "pane" {
            return tree["tabs"].as_array()?.iter().find(|tab| {
                tab["destination"]["kind"] == "record"
                    && tab["destination"]["recordKind"] == "map"
                    && tab["destination"]["recordId"] == map_id
            });
        }
        exact_map_tab(&tree["first"], map_id).or_else(|| exact_map_tab(&tree["second"], map_id))
    }
    let raw_tab = exact_map_tab(&exact["state"]["working"]["tree"], &map_id).unwrap();
    assert_eq!(raw_tab["position"]["selectedPinId"], "harbor-pin");
    assert_eq!(raw_tab["position"]["filter"], "keep this map position");
    assert_eq!(raw_tab["position"]["scrollX"], 12.0);
    assert_eq!(raw_tab["position"]["scrollY"], 34.0);
    assert_eq!(raw_tab["position"]["camera"]["x"], 0.2);
    assert_eq!(raw_tab["position"]["camera"]["y"], 0.7);
    assert_eq!(raw_tab["position"]["camera"]["zoom"], 1.5);
}

#[test]
fn actual_rune_player_hint_draws_only_public_subtree_and_holds_last_pixels() {
    let frame: PublicFrame = serde_json::from_value(serde_json::json!({
        "kind":"composition","base":{"kind":"blank"},
        "spotlight":null,"presence":null,
        "hint":{"views":["inventory","characters"],"current":"inventory"}
    }))
    .unwrap();
    let drawn = Arc::new(AtomicU32::new(f32::NAN.to_bits()));
    let mut player = PlayerWindow {
        drawn_hint_alpha: Some(drawn.clone()),
        ..Default::default()
    };
    player.adopt_projection(
        Some(frame.clone()),
        None,
        PublicCardImages::default(),
        HintTarget::Held(240),
    );
    let mut rt = rune::Runtime::new(
        player,
        crate::player_view,
        (900., 700.),
        rune::Env::new(true, 1.),
    );
    for _ in 0..20 {
        rt.frame(1. / 60.);
    }
    PlayerWindow::record_drawn(&rt);
    assert_eq!(rt.state.drawn_hint(), Some(0.5));
    let element = |rt: &rune::Runtime<PlayerWindow>, key: &str| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
            .unwrap()
    };
    assert_eq!(element(&rt, "public-hint-Inventory").opacity, 0.5);
    assert_eq!(element(&rt, "public-stage").opacity, 1.);
    assert!(!element(&rt, "public-hint-Inventory").focusable);
    rt.state.adopt_projection(
        Some(frame),
        None,
        PublicCardImages::default(),
        HintTarget::Held(4000),
    );
    rt.invalidate();
    for _ in 0..20 {
        rt.frame(1. / 60.);
    }
    PlayerWindow::record_drawn(&rt);
    assert_eq!(rt.state.drawn_hint(), Some(0.5));
    rt.state
        .adopt_projection(None, None, PublicCardImages::default(), HintTarget::Absent);
    rt.invalidate();
    rt.frame(1. / 60.);
    PlayerWindow::record_drawn(&rt);
    assert_eq!(rt.state.drawn_hint(), Some(0.));
    assert!(
        rt.elements()
            .iter()
            .all(|e| e.key.as_deref() != Some("public-hint"))
    );
    rt.state.clear();
    assert_eq!(rt.state.hint_opacity(), 0.);
}

#[test]
fn launch_candidate_prefill_requires_verified_initial_empty_host_and_never_restarts() {
    use crate::launch_candidate;
    fn candidate() -> launch_candidate::Candidate {
        launch_candidate::parse(&["/synthetic/ exact 旅 %.campaign".into()], None, false)
            .unwrap()
            .unwrap()
    }
    fn empty_ack(sequence: u64) -> Model {
        let mut model = Model::empty();
        model.host_baseline_ack = Some(reconciliation::Baseline {
            cursor: reconciliation::Cursor {
                host_epoch: "00000000-0000-0000-0000-000000000001".into(),
                sequence,
            },
            state: reconciliation::Vector::default(),
        });
        model
    }
    let mut ui = State::with_launch_candidate(Some(candidate()));
    assert!(ui.open_path.text.is_empty() && ui.starting && ui.campaign.is_none());
    ui.adopt_fresh_snapshot(success_outcome(empty_ack(0)));
    assert_eq!(ui.open_path.text, "/synthetic/ exact 旅 %.campaign");
    assert!(ui.campaign.is_none() && ui.active_path.is_none() && ui.model.player.is_none());
    assert!(
        !ui.starting
            && ui.launch_candidate.is_none()
            && ui.model.host.is_none()
            && ui.worker.is_none()
    );

    let mut rejected = State::with_launch_candidate(Some(candidate()));
    rejected.adopt_fresh_snapshot(success_outcome(empty_ack(1)));
    assert!(rejected.failed && rejected.open_path.text.is_empty());
    assert!(rejected.launch_candidate.is_some());
    // Explicit replacement starts empty, not a replay/prefill of the
    // initial failed launch selection.
    rejected.generation = 2;
    rejected.failed = false;
    rejected.adopt_fresh_snapshot(success_outcome(empty_ack(0)));
    assert!(rejected.launch_candidate.is_none() && rejected.open_path.text.is_empty());
    assert!(rejected.campaign.is_none() && rejected.active_path.is_none());
}

#[test]
fn native_document_ingress_is_cold_strict_warm_guarded_and_never_acts() {
    fn empty_ack(sequence: u64) -> Model {
        let mut model = Model::empty();
        model.host_baseline_ack = Some(reconciliation::Baseline {
            cursor: reconciliation::Cursor {
                host_epoch: "00000000-0000-0000-0000-000000000001".into(),
                sequence,
            },
            state: reconciliation::Vector::default(),
        });
        model
    }
    let first = PathBuf::from("/synthetic/ first 旅 %.campaign");
    let second = PathBuf::from("/synthetic/second.campaign");
    let mut cold = State::new();
    cold.native_open_documents(&[first.clone(), second.clone()]);
    assert!(cold.launch_candidate.is_none() && cold.open_path.text.is_empty());
    assert!(
        cold.document_open_notice
            .as_ref()
            .unwrap()
            .contains("exactly one")
    );
    cold.native_open_documents(std::slice::from_ref(&first));
    cold.native_open_documents(std::slice::from_ref(&first));
    cold.native_open_documents(std::slice::from_ref(&second));
    assert!(
        cold.document_open_notice
            .as_ref()
            .unwrap()
            .contains("already selected")
    );
    assert_eq!(cold.launch_candidate.as_ref().unwrap().path(), first);
    assert!(cold.open_path.text.is_empty());
    cold.adopt_fresh_snapshot(success_outcome(empty_ack(0)));
    assert_eq!(cold.open_path.text, first.to_str().unwrap());
    assert!(cold.launch_candidate.is_none());
    assert!(cold.campaign.is_none() && cold.active_path.is_none() && cold.worker.is_none());
    assert!(cold.model.pending.is_none() && cold.model.player.is_none());

    let mut rejected = State::new();
    rejected.native_open_documents(std::slice::from_ref(&first));
    rejected.adopt_fresh_snapshot(success_outcome(empty_ack(1)));
    assert!(rejected.failed && rejected.open_path.text.is_empty());
    rejected.native_open_documents(std::slice::from_ref(&second));
    assert!(rejected.open_path.text.is_empty());
    assert_eq!(rejected.launch_candidate.as_ref().unwrap().path(), first);
    rejected.generation = 2;
    rejected.failed = false;
    rejected.adopt_fresh_snapshot(success_outcome(empty_ack(0)));
    assert!(rejected.launch_candidate.is_none() && rejected.open_path.text.is_empty());

    // Warm selections update only the Open field. Keep other authoring state,
    // and reject path editing, modal/pending switches and invalid batches.
    cold.model.campaign_dirty = true;
    cold.model.description = TextEdit::new("working draft");
    cold.native_open_documents(std::slice::from_ref(&second));
    assert_eq!(cold.open_path.text, second.to_str().unwrap());
    assert!(cold.model.campaign_dirty && cold.model.description.text == "working draft");
    assert!(cold.model.pending.is_none() && cold.model.host.is_none());
    cold.model.open_path.mark_edited();
    cold.native_open_documents(std::slice::from_ref(&second));
    assert!(!cold.open_path.is_pristine());
    cold.native_open_documents(std::slice::from_ref(&first));
    assert_eq!(cold.open_path.text, second.to_str().unwrap());
    assert!(
        cold.document_open_notice
            .as_ref()
            .unwrap()
            .contains("local editing")
    );
    cold.model.open_path = TextEdit::new(second.to_str().unwrap());
    cold.model.pending = Some(PendingAction::Close);
    cold.native_open_documents(std::slice::from_ref(&first));
    assert!(matches!(cold.model.pending, Some(PendingAction::Close)));
    assert_eq!(cold.open_path.text, second.to_str().unwrap());
    cold.model.pending = None;
    cold.stop_requested = true;
    cold.native_open_documents(std::slice::from_ref(&first));
    assert!(cold.stop_requested);
    assert_eq!(cold.open_path.text, second.to_str().unwrap());
    cold.stop_requested = false;
    cold.native_open_documents(&[first.clone(), second.clone()]);
    assert_eq!(cold.open_path.text, second.to_str().unwrap());
    assert!(cold.campaign.is_none() && cold.model.host.is_none() && cold.worker.is_none());
}

#[test]
fn verified_host_check_row_is_stable_but_blocked_during_worker_and_recovery() {
    let mut ui = State::new();
    assert!(!ui.host_check_visible() && !ui.can_check_host());
    ui.starting = false;
    ui.host_baseline = Some(reconciliation::Baseline {
        cursor: reconciliation::Cursor {
            host_epoch: "00000000-0000-0000-0000-000000000001".into(),
            sequence: 0,
        },
        state: reconciliation::Vector::default(),
    });
    assert!(ui.host_check_visible() && ui.can_check_host());
    // Starting is part of the exact busy guard; ordinary outstanding
    // worker RPCs use the same guard, including elapsed-only checkpoints.
    ui.starting = true;
    assert!(ui.busy() && ui.host_check_visible() && !ui.can_check_host());
    ui.check_host_state(); // rejected before any worker/host access
    ui.starting = false;
    ui.failed = true;
    assert!(ui.host_check_visible() && !ui.can_check_host());
    ui.check_host_state();
    ui.failed = false;
    assert!(ui.host_check_visible() && ui.can_check_host());
}

#[test]
fn fresh_replacement_keeps_local_text_and_rejects_nonempty_or_reused_epoch() {
    fn baseline(epoch: &str) -> reconciliation::Baseline {
        reconciliation::Baseline {
            cursor: reconciliation::Cursor {
                host_epoch: epoch.into(),
                sequence: 0,
            },
            state: reconciliation::Vector::default(),
        }
    }
    fn completion(model: Model) -> Outcome {
        Outcome {
            model,
            error: None,
            uncertain: None,
            unavailable: None,
            unrecognized_ack: None,
            rejection: None,
            stopping: false,
            submitted_preview: PreviewMode::Live,
        }
    }
    let mut ui = State::new();
    ui.generation = 2;
    ui.host_baseline = Some(baseline("00000000-0000-0000-0000-000000000001"));
    ui.model.active_path = Some(PathBuf::from("/synthetic/prior.campaign"));
    ui.model.revision = 9;
    ui.model.description = TextEdit::new("retained composition text");
    ui.stale_description = TextEdit::new("detached exact text");
    ui.recovery_draft = Some("retained description".into());
    let mut invalid = Model::empty();
    invalid.host_baseline_ack = ui.host_baseline.clone();
    ui.adopt_fresh_snapshot(completion(invalid));
    assert!(ui.failed);
    assert_eq!(ui.revision, 9);
    // Only the verified replacement completion may replace the old model.
    ui.failed = false;
    ui.starting = true;
    let mut fresh = Model::empty();
    fresh.host_baseline_ack = Some(baseline("00000000-0000-0000-0000-000000000002"));
    ui.adopt_fresh_snapshot(completion(fresh));
    assert!(!ui.starting && !ui.failed);
    assert!(ui.campaign.is_none() && ui.active_path.is_none() && ui.presenter.is_none());
    assert!(
        ui.retired_host_notice
            .as_ref()
            .unwrap()
            .contains("/synthetic/prior.campaign")
    );
    assert!(
        ui.retired_host_texts
            .iter()
            .any(|(_, s)| s == "detached exact text")
    );
    assert!(ui.blocked());
}

#[test]
fn projector_disconnect_revokes_pending_generation_and_requires_explicit_reselection() {
    let target = Monitor {
        id: MonitorId::X11Crtc(1),
        origin: (0, 0),
        size: (1600, 1000),
        scale: 1.0,
        bounds: TopologyBounds::DesktopPixels,
    };
    let mut ui = State::new();
    ui.starting = false;
    ui.output_displays = vec![DisplayChoice {
        monitor: target.clone(),
        name: "Synthetic".into(),
        primary: true,
    }];
    ui.output_policy
        .choose_projector(target.clone(), std::slice::from_ref(&target))
        .unwrap();
    let ticket = ui
        .output_policy
        .start(std::slice::from_ref(&target))
        .unwrap();
    ui.output_ticket = Some(ticket);
    ui.projector_start = Some(ProjectorStart {
        ticket,
        guard: ui.guard(),
        startup: Startup::new(target.clone(), Instant::now()).unwrap(),
    });
    assert!(ui.busy() && ui.blocked());
    ui.display_event(vec![], Some(target.id));
    assert!(ui.stop_requested);
    assert!(ui.projector_start.is_none() && ui.output_ticket.is_none());
    assert_eq!(ui.output_policy.output(), &Output::Unavailable);
    assert_eq!(ui.output_policy.publication(ticket), OutputDecision::Stale);
    ui.display_event(
        vec![DisplayChoice {
            monitor: target,
            name: "Synthetic".into(),
            primary: true,
        }],
        None,
    );
    assert_eq!(ui.output_policy.output(), &Output::Unavailable);
}
#[test]
fn projector_power_events_revoke_pending_output_and_never_restore_on_wake() {
    let target = Monitor {
        id: MonitorId::MacOs(8),
        origin: (0, 0),
        size: (2880, 1800),
        scale: 2.0,
        bounds: TopologyBounds::MacGlobalPoints([0.0, 0.0, 1440.0, 900.0]),
    };
    for event in [
        rune::PowerEvent::WillSleep,
        rune::PowerEvent::ScreenLocked,
        rune::PowerEvent::SessionInactive,
    ] {
        let mut ui = State::new();
        ui.starting = false;
        ui.output_policy
            .choose_projector(target.clone(), std::slice::from_ref(&target))
            .unwrap();
        let ticket = ui
            .output_policy
            .start(std::slice::from_ref(&target))
            .unwrap();
        ui.output_ticket = Some(ticket);
        ui.projector_start = Some(ProjectorStart {
            ticket,
            guard: ui.guard(),
            startup: Startup::new(target.clone(), Instant::now()).unwrap(),
        });
        ui.projector_power_event(event);
        assert!(ui.stop_requested && ui.projector_start.is_none() && ui.output_ticket.is_none());
        assert_eq!(ui.output_policy.publication(ticket), OutputDecision::Stale);
        for resumed in [
            rune::PowerEvent::DidWake { user: true },
            rune::PowerEvent::ScreenUnlocked,
            rune::PowerEvent::SessionActive,
        ] {
            ui.projector_power_event(resumed);
            assert_eq!(ui.output_policy.output(), &Output::Unavailable);
        }
    }
    let mut ui = State::new();
    ui.output_policy
        .choose_projector(target.clone(), &[target])
        .unwrap();
    ui.projector_power_event(rune::PowerEvent::WillSleep);
    assert_eq!(ui.output_policy.output(), &Output::Unavailable);
    assert!(!ui.stop_requested);
}

#[test]
fn player_projector_gate_is_blank_until_both_placement_and_pixels_and_revoke_clears() {
    let valid = Arc::new(AtomicBool::new(true));
    let authorized = Arc::new(AtomicBool::new(false));
    let published = Arc::new(AtomicBool::new(false));
    let mut player = PlayerWindow {
        projector_target: Some(Monitor {
            id: MonitorId::X11Crtc(1),
            origin: (0, 0),
            size: (1600, 1000),
            scale: 1.0,
            bounds: TopologyBounds::DesktopPixels,
        }),
        output_valid: Some(valid.clone()),
        output_authorized: Some(authorized.clone()),
        output_published: Some(published.clone()),
        ..Default::default()
    };
    assert!(player.projector_blank());
    authorized.store(true, Ordering::Release);
    assert!(player.projector_blank());
    player.frame = Some(PublicFrame::Base(crate::client::PublicBaseFrame::Blank {}));
    published.store(true, Ordering::Release);
    assert!(!player.projector_blank());
    player.clear();
    assert!(player.projector_blank() && player.frame.is_none());
    assert!(
        !valid.load(Ordering::Acquire)
            && !authorized.load(Ordering::Acquire)
            && !published.load(Ordering::Acquire)
    );
}

#[test]
fn heartbeat_needs_accepted_projection_and_adopts_elapsed_only() {
    use serde_json::json;
    let mut ui = State::new();
    ui.model.campaign =
        Some(serde_json::from_value(json!({"id":"c","name":"Fixture","npcs":[]})).unwrap());
    ui.model.presenter=Some(serde_json::from_value(json!({
        "campaignId":"c","presentationRevision":4,"status":"paused","checkpointPaused":true,"elapsedMs":100,
        "liveSelection":{"kind":"blank"},"nextSelection":{"kind":"inventory"},
        "live":{"kind":"blank"},"next":{"kind":"inventory","inventory":{"gold":0,"entries":[]}}
    })).unwrap());
    ui.model.player = Some(PlayerProjection::default());
    assert!(!ui.model.has_accepted_player_frame());
    ui.model.player.as_mut().unwrap().frame =
        Some(PublicFrame::Base(crate::client::PublicBaseFrame::Blank {}));
    assert!(ui.model.has_accepted_player_frame());
    let start = Instant::now();
    ui.heartbeat.sync(
        Some((
            crate::presenter_heartbeat::Guard {
                host_generation: ui.generation,
                campaign_id: "c".into(),
                presentation_revision: 4,
            },
            100,
        )),
        start,
    );
    let attempt = ui
        .heartbeat
        .take_due(start + Duration::from_secs(5))
        .unwrap();
    ui.heartbeat_pending = Some(HeartbeatPending {
        ticket: crate::host_worker::Ticket {
            id: 1,
            guard: ui.guard(),
        },
        attempt: attempt.clone(),
        path: ui.active_path.clone(),
        mode_generation: ui.mode_generation,
    });
    ui.stop_requested = true;
    assert!(ui.workspace_input_blocked());
    ui.stop_requested = false;
    ui.editor_conflict = Some("Retained synthetic draft".into());
    assert!(ui.workspace_input_blocked());
    ui.editor_conflict = None;
    ui.heartbeat_pending = None;
    let mut outcome = success_outcome(Model::empty());
    outcome.model.heartbeat_ack = Some(
        serde_json::from_value(
            json!({"campaignId":"c","presentationRevision":4,"checkpointed":true,"elapsedMs":5100}),
        )
        .unwrap(),
    );
    let frame = ui.model.player.as_ref().unwrap().frame.clone();
    let prior_next = ui.model.presenter.as_ref().unwrap().next.clone();
    let prior_status = ui.model.status.clone();
    let guard = ui.guard();
    ui.model.description = TextEdit::new("Late local input");
    ui.editor_generation = ui.editor_generation.wrapping_add(1);
    ui.adopt_heartbeat(
        attempt,
        crate::host_worker::Ticket { id: 1, guard },
        outcome,
    );
    assert_eq!(ui.model.presenter.as_ref().unwrap().elapsed_ms, 5100);
    assert_eq!(ui.model.description.text, "Late local input");
    assert_eq!(ui.model.presenter.as_ref().unwrap().next, prior_next);
    assert_eq!(ui.model.player.as_ref().unwrap().frame, frame);
    assert_eq!(ui.model.status, prior_status);
    ui.model.blank_player();
    assert!(!ui.model.has_accepted_player_frame());
}

#[test]
fn saved_scene_catalog_retains_exact_saved_identity_and_blocks_unsaved_archived_stage() {
    use serde_json::json;
    let snapshot = |dirty: bool, archived: bool, id: &str, name: &str| {
        serde_json::from_value::<CampaignState>(json!({
            "revision":3,"dirty":dirty,"path":"/tmp/fixture.campaign","campaign":{
                "id":"c","name":"Fixture","npcs":[],"scenes":[{"id":id,"gmName":name,"publicTitle":null,"width":4,"height":4,"image":{"type":"img","url":"fixture"}}],
                "recordLifecycle":{"archived":if archived{json!([{"kind":"scene","id":id}])}else{json!([])}}
            }
        })).unwrap()
    };
    let mut model = Model::empty();
    model.accept_snapshot(snapshot(true, false, "new", "Unsaved"), true);
    assert!(model.saved_scene_sources().is_none());
    let sel = StageSelection::Scene {
        scene_id: "new".into(),
    };
    assert!(
        model
            .stage(sel.clone())
            .unwrap_err()
            .contains("saved Scene")
    );
    model.accept_snapshot(snapshot(false, false, "new", "Saved GM name"), false);
    assert_eq!(
        model.saved_scene_sources().unwrap()[0].gm_name,
        "Saved GM name"
    );
    model.accept_snapshot(snapshot(true, false, "new", "Changed GM name"), false);
    assert_eq!(
        model.saved_scene_sources().unwrap()[0].gm_name,
        "Saved GM name"
    );
    model.accept_snapshot(snapshot(true, true, "new", "Changed"), false);
    assert!(model.stage(sel.clone()).unwrap_err().contains("archived"));
    model.accept_snapshot(snapshot(false, true, "new", "Changed"), false);
    assert!(model.saved_scene_sources().unwrap().is_empty());
}

#[test]
fn scene_draft_guards_save_and_picker_scope() {
    let mut state = State::new();
    state.scene_editor.begin("c", 3, None).unwrap();
    assert!(state.external_dirty() && state.candidate_editor().is_err());
    let guard = state.picker_guard();
    assert!(guard.editor_target.as_ref().unwrap().starts_with("scene:"));
    state.scene_editor.discard();
    state.scene_editor.begin("c", 3, None).unwrap();
    assert_ne!(guard, state.picker_guard());
    state.scene_editor.discard();
    assert!(!state.external_dirty());
}

#[test]
fn explicit_card_saved_registry_never_uses_private_names_or_working_reveal() {
    use serde_json::json;
    let snapshot = |dirty: bool, revealed: bool, title: &str, archived: bool| {
        serde_json::from_value::<CampaignState>(json!({
            "revision":3,"dirty":dirty,"path":"/tmp/synthetic.campaign","campaign":{
                "id":"c","name":"Synthetic","npcs":[],
                "items":[{"id":"same","name":"PRIVATE_ITEM","publicCard":{"title":title,"description":"Public","revealed":revealed}},
                  {"id":"hidden","name":"PRIVATE_HIDDEN"}],
                "threads":[{"id":"same","title":"PRIVATE_THREAD","publicCard":{"title":"Public thread","description":"","revealed":true}}],
                "recordLifecycle":{"archived":if archived{json!([{"kind":"item","id":"same"}])}else{json!([])}}
            }
        })).unwrap()
    };
    let item = cards::Target {
        kind: cards::Kind::Item,
        id: "same".into(),
    };
    let thread = cards::Target {
        kind: cards::Kind::Thread,
        id: "same".into(),
    };
    let mut m = Model::empty();
    m.accept_snapshot(snapshot(true, true, "Working only", false), true);
    assert!(m.saved_card_title(&item).is_none() && m.saved_card_title(&thread).is_none());
    m.accept_snapshot(snapshot(false, true, "Saved item", false), false);
    assert_eq!(m.saved_card_title(&item), Some("Saved item"));
    assert_eq!(m.saved_card_title(&thread), Some("Public thread"));
    assert!(
        !m.saved_presenter_sources()
            .unwrap()
            .iter()
            .any(|s| s.name.contains("PRIVATE"))
    );
    m.accept_snapshot(snapshot(true, false, "Working text", false), false);
    assert_eq!(m.saved_card_title(&item), Some("Saved item"));
    m.accept_snapshot(snapshot(true, true, "Working text", true), false);
    assert!(m.saved_card_title(&item).is_none());
    m.accept_snapshot(snapshot(false, false, "Hidden saved", false), false);
    assert!(m.saved_card_title(&item).is_none());
    assert!(
        m.stage(StageSelection::Item {
            item_id: "same".into()
        })
        .unwrap_err()
        .contains("saved record")
    );
    assert!(
        m.validate_layer_sources(&LayerAction::SetSpotlight {
            selection: SpotlightSelection::Item {
                item_id: "same".into()
            }
        })
        .is_err()
    );
}
#[test]
fn creature_catalog_mount_guards_late_input_and_explicit_save_boundary() {
    use creatures::{FormEvent, FormField, FormKind};
    use serde_json::json;
    let mut ui = State::new();
    ui.starting = false;
    ui.model.campaign =
        Some(serde_json::from_value(json!({"id":"c","name":"Synthetic","npcs":[]})).unwrap());
    ui.model.revision = 7;
    ui.model.active_path = Some("/tmp/synthetic.campaign".into());
    ui.model.workspace=Some(serde_json::from_value(json!({
        "campaignId":"c","workspaceRevision":1,"persisted":true,"layoutDirty":false,"canGoBack":false,"canGoForward":false,
        "state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"}],"working":{"focusedPane":2,"sidebar":{"open":true,"width":240},
            "tree":{"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,"destination":{"kind":"directory","directory":"characters"},"position":{}}]}}}
    })).unwrap());
    let mount = ui.model.creature_mount().unwrap();
    let registry =
        creatures::Registry::new("c".into(), 7, vec![], vec![], vec![], Default::default())
            .unwrap();
    ui.model.creature_loaded = Some((mount, registry));
    ui.sync_creature_composer();
    let first = ui.creature_view_data().unwrap().0.guard();
    ui.creature_event(first.clone(), FormEvent::Open(FormKind::NewDefinition));
    let form = ui.creature_view_data().unwrap().0.guard();
    assert_ne!(first, form);
    ui.creature_input(&form, FormField::Name).text = "Fictional paper fox".into();
    assert!(ui.draft_dirty() && ui.candidate_editor().is_err());
    ui.creature_input(&first, FormField::Name).text = "Detached text".into();
    assert_eq!(ui.detached_creature_input().0, "Detached text");
    assert_eq!(
        ui.creature_view_data().unwrap().0.retained()[2].0,
        "Fictional paper fox"
    );
    ui.discard_detached_creature_input();
    ui.creature_event(form, FormEvent::Cancel);
    assert!(!ui.draft_dirty());
    ui.close_creatures();
    assert!(ui.creature_view_data().is_none());
}

fn public_card_fixture() -> State {
    use serde_json::json;
    let mut ui = State::new();
    ui.starting = false;
    ui.model.campaign = Some(
        serde_json::from_value(json!({"id":"c","name":"Synthetic","npcs":[],
        "items":[{"id":"item","name":"PRIVATE_ITEM"}]}))
        .unwrap(),
    );
    ui.model.revision = 7;
    ui.model.active_path = Some("/tmp/synthetic.campaign".into());
    ui.model.workspace=Some(serde_json::from_value(json!({
        "campaignId":"c","workspaceRevision":1,"persisted":true,"layoutDirty":false,"canGoBack":false,"canGoForward":false,
        "state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"}],"working":{"focusedPane":2,"sidebar":{"open":true,"width":240},
            "tree":{"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,"destination":{"kind":"record","recordKind":"item","recordId":"item"},"position":{}}]}}}
    })).unwrap());
    let raw = json!({"id":"item","name":"PRIVATE_ITEM","description":"PRIVATE_DESCRIPTION","gmNotes":"PRIVATE_NOTE","values":{},"image":null});
    ui.model.editor_record = Some(AcceptedEditor {
        campaign_id: "c".into(),
        target: EditorTarget::Item { id: "item".into() },
        revision: 7,
        record: raw,
        item_fields: Some(json!([])),
        origin_inspection: None,
        places_inspection: None,
        public_card_inspection: Some(
            serde_json::from_value(
                json!({"revision":7,"target":{"kind":"item","id":"item"},"publicCard":null}),
            )
            .unwrap(),
        ),
    });
    ui.sync_editors(false).unwrap();
    ui.toggle_public_card();
    assert!(ui.show_public_card);
    ui
}
#[test]
fn artwork_state_dirty_and_late_callback_guards() {
    let mut ui = public_card_fixture();
    ui.open_artwork(artwork::Slot::ItemImage);
    let old = ui.artwork_editor.guard().unwrap().clone();
    assert!(ui.artwork_lens().choose_path(&old, "candidate.png".into()));
    assert!(ui.artwork_dirty() && ui.candidate_editor().unwrap_err().contains("artwork"));
    ui.save_with_draft();
    assert!(ui.status.contains("artwork"));
    assert_eq!(
        ui.artwork_editor.retained_path().unwrap().0,
        "candidate.png"
    );
    ui.open_artwork(artwork::Slot::ItemImage);
    assert_eq!(ui.artwork_editor.guard(), Some(&old));
    ui.discard_artwork();
    assert!(!ui.artwork_dirty());
    ui.open_artwork(artwork::Slot::ItemImage);
    assert!(!ui.artwork_lens().choose_path(&old, "late.png".into()));
    let active = ui.artwork_editor.guard().unwrap().clone();
    ui.model.active_path = Some("/tmp/another.campaign".into());
    assert!(ui.artwork_lens().guard().is_none());
    assert!(!ui.artwork_lens().choose_path(&active, "wrong.png".into()));
    ui.artwork_input_lens().path_field(&active, false).text = "late retained.png".into();
    assert!(ui.detect_late_artwork());
    assert!(ui.editor_conflict.is_some() && ui.artwork_dirty());
    ui.discard_external_draft();
    assert!(!ui.artwork_dirty() && ui.editor_conflict.is_none());
}
#[test]
fn public_card_state_dynamic_guard_dirty_save_and_stale_input() {
    let mut ui = public_card_fixture();
    let g = ui.public_card_editor.as_ref().unwrap().guard();
    ui.public_card_input(&g, CardField::Title)
        .replace_text("Explicit title");
    assert!(
        ui.public_card_dirty()
            && ui
                .candidate_editor()
                .unwrap_err()
                .contains("separate public card")
    );
    ui.toggle_public_card();
    assert!(ui.show_public_card);
    ui.stop_requested = true;
    ui.public_card_event(g.clone(), CardAction::Cancel);
    assert!(ui.public_card_dirty());
    ui.stop_requested = false;
    ui.public_card_event(g.clone(), CardAction::Cancel);
    assert!(!ui.public_card_dirty());
    ui.toggle_public_card();
    assert!(!ui.show_public_card);
    ui.toggle_public_card();
    assert!(ui.show_public_card);
    ui.public_card_input(&g, CardField::Title)
        .replace_text("Late detached text");
    assert_eq!(
        ui.public_card_editor
            .as_ref()
            .unwrap()
            .text(CardField::Title),
        ""
    );
    assert_eq!(ui.retained_card_input().0, "Late detached text");
    assert!(ui.public_card_dirty());
    ui.discard_external_draft();
    assert!(!ui.public_card_dirty());
}

#[test]
fn saved_presenter_catalog_retains_saved_identity_until_acknowledged_save_and_revokes_archive() {
    use serde_json::json;
    let snapshot = |dirty: bool, archived: bool, path: Option<&str>, name: &str| {
        serde_json::from_value::<CampaignState>(json!({
            "revision":3,"dirty":dirty,"path":path,
            "campaign":{"id":"fixture","name":"Fixture",
                "npcs":[{"id":"npc","name":name,"notes":[],"presentation":{}}],
                "locations":[],"factions":[],
                "recordLifecycle":{"archived":if archived {json!([{"kind":"npc","id":"npc"}])}else{json!([])}}
            }
        })).unwrap()
    };
    let mut model = Model::empty();
    model.accept_snapshot(snapshot(true, false, None, "Unsaved"), true);
    assert!(model.saved_presenter_sources().is_none());
    model.accept_snapshot(
        snapshot(false, false, Some("/tmp/fixture.campaign"), "Saved"),
        false,
    );
    assert_eq!(model.saved_presenter_sources().unwrap()[0].name, "Saved");
    model.accept_snapshot(
        snapshot(true, true, Some("/tmp/fixture.campaign"), "Unsaved rename"),
        false,
    );
    assert_eq!(
        model.saved_presenter_sources().unwrap()[0].name,
        "Saved",
        "unsaved archive/rename must not change saved choices"
    );
    let action = LayerAction::SetSpotlight {
        selection: SpotlightSelection::Npc {
            npc_id: "npc".into(),
        },
    };
    assert!(model.validate_layer_sources(&action).is_ok());
    model.accept_snapshot(
        snapshot(false, true, Some("/tmp/fixture.campaign"), "Saved archive"),
        false,
    );
    assert!(model.saved_presenter_sources().unwrap().is_empty());
    assert!(model.validate_layer_sources(&action).is_err());
    assert!(
        model
            .validate_layer_sources(&LayerAction::DismissSpotlight {})
            .is_ok()
    );
}

fn inventory_editor_fixture() -> State {
    use serde_json::json;
    let mut ui = State::new();
    ui.starting = false;
    ui.model.campaign = Some(CampaignOverview {
        id: "campaign".into(),
        name: "Synthetic".into(),
        statblock_field_set: None,
        npcs: vec![],
        locations: vec![],
        factions: vec![],
        record_lifecycle: Default::default(),
        sessions: vec![],
        threads: vec![],
        items: vec![],
        maps: vec![],
        creature_definitions: vec![],
        creature_instances: vec![],
        scenes: vec![],
    });
    ui.model.revision = 7;
    ui.model.workspace=Some(serde_json::from_value(json!({
        "campaignId":"campaign","workspaceRevision":1,"persisted":true,"layoutDirty":false,"canGoBack":false,"canGoForward":false,
        "state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"}],"working":{"focusedPane":2,"sidebar":{"open":true,"width":240},
            "tree":{"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,"destination":{"kind":"inventory"},"position":{}}]}}}
    })).unwrap());
    ui.model.editor_record = Some(AcceptedEditor {
        campaign_id: "campaign".into(),
        target: EditorTarget::Inventory,
        revision: 7,
        record: json!({"gold":7,"entries":[]}),
        item_fields: None,
        origin_inspection: None,
        places_inspection: None,
        public_card_inspection: None,
    });
    ui.sync_editors(false).unwrap();
    ui
}

fn session_place_fixture() -> State {
    use serde_json::json;
    let mut ui = State::new();
    ui.starting = false;
    ui.model.campaign=Some(serde_json::from_value(json!({
        "id":"campaign","name":"Synthetic","npcs":[],"locations":[{"id":"loc","name":"Quay","parentId":null}],
        "sessions":[{"id":"session","title":"Market","beats":[]}],"maps":[]
    })).unwrap());
    ui.model.revision = 7;
    ui.model.workspace=Some(serde_json::from_value(json!({
        "campaignId":"campaign","workspaceRevision":1,"persisted":true,"layoutDirty":false,"canGoBack":false,"canGoForward":false,
        "state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"}],"working":{"focusedPane":2,"sidebar":{"open":true,"width":240},
            "tree":{"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,"destination":{"kind":"record","recordKind":"session","recordId":"session"},"position":{}}]}}}
    })).unwrap());
    let note = json!([{"type":"p","children":[{"text":""}]}]);
    let raw = json!({"id":"session","title":"Market","number":1,"date":"","previous":false,
        "whereLeftOff":note,"prep":note,"happened":note,"summary":note,"beats":[],"visits":[],"links":[]});
    ui.model.editor_record = Some(AcceptedEditor {
        campaign_id: "campaign".into(),
        target: EditorTarget::Session {
            id: "session".into(),
        },
        revision: 7,
        record: raw,
        item_fields: None,
        origin_inspection: None,
        places_inspection: Some(
            serde_json::from_value(
                json!({"revision":7,"sessionId":"session","planned":[],"visits":[]}),
            )
            .unwrap(),
        ),
        public_card_inspection: None,
    });
    ui.sync_editors(false).unwrap();
    ui.toggle_session_places();
    assert!(ui.show_session_places);
    ui
}
#[test]
fn session_ack_preserves_exact_retained_link_identity_and_label() {
    let mut ui = session_place_fixture();
    let mut record = ui.model.editor_record.clone().unwrap();
    record.record["links"] =
        serde_json::json!([{"kind":"npc","targetId":" exact ","label":"  historical  "}]);
    ui.session_editor.clear().unwrap();
    ui.session_editor
        .open(
            record.campaign_id.clone(),
            record.revision,
            record.record.clone(),
        )
        .unwrap();
    let submitted = EditorSubmission::Session(
        ui.session_editor
            .candidate(&record.campaign_id, record.revision)
            .unwrap(),
    );
    assert!(submitted.matches_ack(&record));
    record.revision += 1;
    assert!(!submitted.matches_ack(&record));
    record.revision -= 1;
    record.record["links"][0]["label"] = serde_json::json!("historical");
    assert!(!submitted.matches_ack(&record));
}
fn relationship_fixture() -> (State, RecordTarget) {
    let mut ui = session_place_fixture();
    ui.toggle_session_places();
    assert!(!ui.show_session_places);
    ui.toggle_relationship();
    assert!(ui.show_relationships && ui.relationship_scope().is_some());
    let target = RecordTarget::new(LifecycleKind::Location, "loc").unwrap();
    let kind = ui
        .relationship_draft
        .as_ref()
        .unwrap()
        .test_kind_event(LifecycleKind::Location);
    ui.relationship_event(kind);
    let add = ui
        .relationship_draft
        .as_ref()
        .unwrap()
        .test_add_event(target.clone());
    ui.relationship_event(add);
    let (draft, admitted) = ui.relationship_lens();
    assert!(admitted);
    draft.test_label_input(&target, admitted).text = "  Private link é  ".into();
    assert!(ui.relationship_dirty() && ui.candidate_editor().is_err());
    (ui, target)
}
#[test]
fn detached_relationship_input_after_hidden_panel_can_be_recovered() {
    let (mut ui, target) = relationship_fixture();
    ui.discard_relationship();
    assert!(!ui.show_relationships);
    let (draft, admitted) = ui.relationship_lens();
    assert!(!admitted);
    draft.test_label_input(&target, admitted).text = "Detached private relation".into();
    assert!(ui.detect_late_relationship());
    assert!(ui.relationship_dirty() && ui.editor_conflict.is_some());
    assert!(
        ui.retained_relationship_labels()
            .iter()
            .any(|row| row.1 == "Detached private relation")
    );
    ui.discard_external_draft();
    assert!(!ui.relationship_dirty() && ui.editor_conflict.is_none());
}
#[test]
fn relationship_mode_guard_and_verified_ack_preserve_late_private_input() {
    for late in [false, true] {
        let (mut ui, target) = relationship_fixture();
        let original = ui.loaded_editor.clone().unwrap();
        let scope = ui.relationship_scope().unwrap();
        let sent = ui
            .relationship_draft
            .as_ref()
            .unwrap()
            .submission(
                &scope,
                ui.relationship_index.as_ref().unwrap(),
                &original.record,
            )
            .unwrap()
            .unwrap();
        ui.toggle_relationship();
        assert!(ui.show_relationships, "dirty draft blocks leaving");
        ui.toggle_session_places();
        assert!(!ui.show_session_places);
        let ticket = crate::host_worker::Ticket {
            id: 1,
            guard: ui.guard(),
        };
        ui.relationship_pending = Some(sent.clone());
        if late {
            ui.starting = true;
            let (draft, admitted) = ui.relationship_lens();
            assert!(!admitted);
            draft.test_label_input(&target, admitted).text = "Late retained private value".into();
            ui.starting = false;
        }
        let mut model = ui.model.snapshot();
        model.revision = sent.revision();
        model.campaign_dirty = true;
        let mut accepted = original;
        accepted.revision = sent.revision();
        accepted.record = sent.expected_record().clone();
        accepted.places_inspection = Some(serde_json::from_value(serde_json::json!({"revision":accepted.revision,"sessionId":"session","planned":[],"visits":[]})).unwrap());
        model.editor_record = Some(accepted.clone());
        model.relationship_ack = Some((sent, true));
        ui.adopt(ticket, success_outcome(model));
        assert_eq!(ui.model.editor_record.as_ref(), Some(&accepted));
        assert!(ui.model.campaign_dirty);
        if late {
            assert!(
                ui.editor_conflict.is_some()
                    && ui.reconcile_required.is_some()
                    && ui.relationship_dirty()
            );
            assert!(
                ui.retained_relationship_labels()
                    .iter()
                    .any(|(_, text, _)| *text == "Late retained private value")
            );
        } else {
            assert!(
                ui.editor_conflict.is_none() && !ui.relationship_dirty() && ui.show_relationships
            );
            assert_eq!(ui.loaded_editor.as_ref(), Some(&accepted));
            assert!(ui.relationship_scope().is_some());
        }
    }
}
#[test]
fn fresh_host_retires_missing_old_relationship_ack_but_keeps_its_draft() {
    let (mut ui, _) = relationship_fixture();
    let original = ui.loaded_editor.clone().unwrap();
    let scope = ui.relationship_scope().unwrap();
    ui.relationship_pending = ui
        .relationship_draft
        .as_ref()
        .unwrap()
        .submission(
            &scope,
            ui.relationship_index.as_ref().unwrap(),
            &original.record,
        )
        .unwrap();
    assert!(ui.relationship_pending.is_some());
    ui.fail_closed("old worker exited without completion".into());
    ui.generation = 2;
    ui.failed = false;
    let mut fresh = Model::empty();
    fresh.host_baseline_ack = Some(reconciliation::Baseline {
        cursor: reconciliation::Cursor {
            host_epoch: "00000000-0000-0000-0000-000000000002".into(),
            sequence: 0,
        },
        state: reconciliation::Vector::default(),
    });
    ui.adopt_fresh_snapshot(success_outcome(fresh));
    assert!(ui.relationship_pending.is_none());
    assert!(ui.relationship_dirty() && ui.editor_conflict.is_some());
    assert!(
        ui.retained_relationship_labels()
            .iter()
            .any(|(_, text, _)| *text == "  Private link é  ")
    );
}

#[test]
fn relationship_missing_ack_requires_reconcile_without_clearing_draft() {
    let (mut ui, _) = relationship_fixture();
    let original = ui.loaded_editor.clone().unwrap();
    let scope = ui.relationship_scope().unwrap();
    let sent = ui
        .relationship_draft
        .as_ref()
        .unwrap()
        .submission(
            &scope,
            ui.relationship_index.as_ref().unwrap(),
            &original.record,
        )
        .unwrap()
        .unwrap();
    ui.relationship_pending = Some(sent);
    let ticket = crate::host_worker::Ticket {
        id: 1,
        guard: ui.guard(),
    };
    let model = ui.model.snapshot();
    ui.adopt(ticket, success_outcome(model));
    assert!(
        ui.editor_conflict.is_some() && ui.reconcile_required.is_some() && ui.relationship_dirty()
    );
    assert!(
        ui.retained_relationship_labels()
            .iter()
            .any(|(_, text, _)| *text == "  Private link é  ")
    );
}
#[test]
fn session_place_mode_dynamic_callbacks_and_dirty_guards() {
    let mut ui = session_place_fixture();
    let catalog = ui.session_places_catalog.clone().unwrap();
    let initial = ui.session_places.as_ref().unwrap().guard();
    ui.starting = true;
    ui.session_places_event(
        &initial,
        &catalog,
        PlaceEvent::Begin(places::FormKind::NewVisit),
    );
    assert!(!ui.session_places_dirty());
    ui.starting = false;
    ui.session_places_event(
        &initial,
        &catalog,
        PlaceEvent::Begin(places::FormKind::NewVisit),
    );
    assert!(ui.draft_dirty() && ui.candidate_editor().is_err());
    let current = ui.session_places.as_ref().unwrap().guard();
    ui.session_places_input(&initial, PlaceInput::Note).text = "stale".into();
    assert_eq!(
        ui.session_places.as_ref().unwrap().retained_note(),
        Some("")
    );
    let version = ui.editor_generation;
    ui.session_places_input(&current, PlaceInput::Note).text = "Private literal".into();
    assert_ne!(ui.editor_generation, version);
    assert_eq!(
        ui.session_places.as_ref().unwrap().retained_note(),
        Some("Private literal")
    );
    ui.toggle_session_places();
    assert!(ui.show_session_places);
    ui.stop_requested = true;
    ui.session_places_input(&current, PlaceInput::Note).text = "blocked".into();
    ui.session_places_event(&current, &catalog, PlaceEvent::Cancel);
    assert_eq!(
        ui.session_places.as_ref().unwrap().retained_note(),
        Some("Private literal")
    );
    ui.stop_requested = false;
    ui.session_places_event(&current, &catalog, PlaceEvent::Cancel);
    assert!(!ui.session_places_dirty());
    let old = ui.session_places.as_ref().unwrap().guard();
    ui.toggle_session_places();
    assert!(!ui.show_session_places);
    ui.toggle_session_places();
    assert!(ui.show_session_places);
    ui.session_places_event(
        &old,
        &catalog,
        PlaceEvent::Begin(places::FormKind::NewVisit),
    );
    assert!(!ui.session_places_dirty());
    let new = ui.session_places.as_ref().unwrap().guard();
    assert_ne!(old, new);
    let new_catalog = ui.session_places_catalog.clone().unwrap();
    ui.session_places_event(
        &new,
        &catalog,
        PlaceEvent::Begin(places::FormKind::NewVisit),
    );
    assert!(!ui.session_places_dirty());
    ui.session_places_event(
        &new,
        &new_catalog,
        PlaceEvent::Begin(places::FormKind::NewVisit),
    );
    assert!(ui.session_places_dirty());
    ui.discard_external_draft();
    assert!(!ui.session_places_dirty() && !ui.show_session_places);
}

#[test]
fn session_place_authorized_close_discard_and_late_input_are_distinct() {
    for late in [false, true] {
        let mut ui = session_place_fixture();
        ui.model.active_path = Some(PathBuf::from("/tmp/synthetic-old.campaign"));
        let cat = ui.session_places_catalog.clone().unwrap();
        let guard = ui.session_places.as_ref().unwrap().guard();
        ui.session_places_event(&guard, &cat, PlaceEvent::Begin(places::FormKind::NewVisit));
        let current = ui.session_places.as_ref().unwrap().guard();
        ui.session_places_input(&current, PlaceInput::Note).text = "Private draft".into();
        ui.submitted_editor_generation = ui.editor_generation;
        let ticket = crate::host_worker::Ticket {
            id: 1,
            guard: ui.guard(),
        };
        if late {
            ui.session_places_input(&current, PlaceInput::Note).text = "Late private draft".into();
        }
        let mut model = Model::empty();
        model.revision = 8;
        model.editor_discarded = true;
        ui.adopt(ticket, success_outcome(model));
        if late {
            assert!(ui.editor_conflict.is_some() && ui.session_places_dirty());
            assert_eq!(
                ui.session_places.as_ref().unwrap().retained_note(),
                Some("Late private draft")
            );
        } else {
            assert!(
                ui.editor_conflict.is_none()
                    && !ui.session_places_dirty()
                    && !ui.show_session_places
            );
        }
    }
}

// The real serial worker has an outstanding ticket, but the test
// operation has no host or persistence side effects.
fn hold_test_worker(ui: &mut State) -> std::sync::mpsc::Sender<()> {
    let (release, wait) = std::sync::mpsc::channel();
    let (wake, events) = std::sync::mpsc::channel();
    let mut worker = Worker::start(
        || Ok(()),
        move |_, task: Task| {
            wait.recv().expect("test releases worker");
            Ok(success_outcome(task.model))
        },
        move || {
            let _ = wake.send(());
        },
    )
    .unwrap();
    events.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(worker.poll().unwrap(), Some(Event::Ready)));
    worker
        .submit(
            ui.guard(),
            Task {
                model: ui.model.snapshot(),
                operation: Box::new(|_| Ok(())),
                stopping: false,
                submitted_preview: ui.preview_mode,
            },
        )
        .unwrap();
    ui.worker = Some(worker);
    release
}
fn release_test_worker(ui: &mut State, release: std::sync::mpsc::Sender<()>) {
    release.send(()).unwrap();
    let worker = ui.worker.as_mut().unwrap();
    worker.shutdown();
    let deadline = Instant::now() + Duration::from_secs(5);
    while worker.try_join().is_none() {
        assert!(Instant::now() < deadline, "test worker did not join");
        std::thread::yield_now();
    }
    ui.worker = None;
}
#[test]
fn busy_preview_is_local_only_with_exact_scope_and_fail_closed_guards() {
    use serde_json::json;
    let mut ui = State::new();
    ui.starting = false;
    ui.shell_mode = shell::Mode::Presenter;
    ui.model.campaign = Some(
        serde_json::from_value(json!({
            "id":"c","name":"Synthetic","npcs":[]
        }))
        .unwrap(),
    );
    ui.model.active_path = Some("/synthetic/preview.campaign".into());
    ui.model.revision = 2;
    ui.model.presenter = Some(
        serde_json::from_value(json!({
            "campaignId":"c","presentationRevision":3,"status":"stopped",
            "checkpointPaused":false,"elapsedMs":0,
            "liveSelection":{"kind":"blank"},"nextSelection":{"kind":"blank"},
            "live":{"kind":"blank"},"next":{"kind":"blank"}
        }))
        .unwrap(),
    );
    let release = hold_test_worker(&mut ui);
    let scope = ui.presenter_local_preview_scope().unwrap();
    assert!(ui.busy() && !ui.presenter_ready());
    assert!(!ui.presenter_action_enabled(PresenterAction::Play));
    let outstanding = ui.worker.as_ref().unwrap().outstanding().cloned().unwrap();
    fn view(s: &State, _: &mut rune::Cx<State>) -> rune::El {
        crate::presenter_view_choice(
            s,
            &rune_kit::Kit::neutral(true),
            "test-view-next",
            "View Next",
            PreviewMode::Next,
        )
    }
    let mut rt = rune::Runtime::new(ui, view, (600., 400.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    let (x, y) = rt.find("test-view-next").expect("preview control");
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    assert_eq!(rt.state.preview_mode, PreviewMode::Next);
    assert_eq!(
        rt.state.worker.as_ref().unwrap().outstanding(),
        Some(&outstanding)
    );
    assert!(rt.state.model.player.is_none());
    assert_eq!(
        rt.state.presenter_local_preview_scope().as_ref(),
        Some(&scope)
    );
    rt.state
        .model
        .presenter
        .as_mut()
        .unwrap()
        .presentation_revision += 1;
    assert_ne!(
        rt.state.presenter_local_preview_scope().as_ref(),
        Some(&scope)
    );
    rt.update(|s, tx| s.set_preview_selection(PreviewMode::Live, Some(&scope), tx));
    assert_eq!(rt.state.preview_mode, PreviewMode::Next);
    rt.state
        .model
        .presenter
        .as_mut()
        .unwrap()
        .presentation_revision -= 1;
    rt.state.model.active_path = Some("/synthetic/other.campaign".into());
    assert_ne!(
        rt.state.presenter_local_preview_scope().as_ref(),
        Some(&scope)
    );
    rt.state.model.active_path = Some("/synthetic/preview.campaign".into());
    rt.state.generation += 1;
    assert_ne!(
        rt.state.presenter_local_preview_scope().as_ref(),
        Some(&scope)
    );
    rt.state.generation -= 1;
    rt.state.mode_generation += 1;
    assert_ne!(
        rt.state.presenter_local_preview_scope().as_ref(),
        Some(&scope)
    );
    rt.state.mode_generation -= 1;
    rt.state.stop_requested = true;
    assert!(rt.state.presenter_local_preview_scope().is_none());
    rt.state.stop_requested = false;
    rt.state.reconcile_required = Some("uncertain".into());
    assert!(rt.state.presenter_local_preview_scope().is_none());
    rt.state.reconcile_required = None;
    rt.state.failed = true;
    assert!(rt.state.presenter_local_preview_scope().is_none());
    rt.state.failed = false;
    rt.state.starting = true;
    assert!(rt.state.presenter_local_preview_scope().is_none());
    rt.state.starting = false;
    release_test_worker(&mut rt.state, release);
    // Same accepted package/playback retains the local Next selection;
    // an unrelated path with the same campaign ID may not inherit it.
    let mut same = rt.state.model.snapshot();
    same.preview_mode = PreviewMode::Live;
    rt.state.adopt(outstanding, success_outcome(same));
    assert_eq!(rt.state.preview_mode, PreviewMode::Next);
    let ticket = crate::host_worker::Ticket {
        id: 2,
        guard: rt.state.guard(),
    };
    let mut other = rt.state.model.snapshot();
    other.active_path = Some("/synthetic/other.campaign".into());
    other.preview_mode = PreviewMode::Live;
    rt.state.adopt(ticket, success_outcome(other));
    assert_eq!(rt.state.preview_mode, PreviewMode::Live);
}
#[test]
fn stop_is_admitted_for_accepted_initial_open_worker_not_idle_empty_host() {
    let mut ui = State::new();
    ui.starting = false;
    assert!(ui.campaign.is_none() && ui.active_path.is_none());
    assert!(!ui.presenter_action_enabled(PresenterAction::Stop));
    let release = hold_test_worker(&mut ui);
    assert!(ui.presenter_action_enabled(PresenterAction::Stop));
    let ticket = ui.worker.as_ref().unwrap().outstanding().cloned().unwrap();
    ui.present(PresenterAction::Stop);
    assert!(ui.stop_requested && ui.model.player.is_none() && ui.player_window.is_none());
    assert_eq!(ui.worker.as_ref().unwrap().outstanding(), Some(&ticket));
    release_test_worker(&mut ui, release);
    // A known rejected initial Open leaves no campaign. The existing
    // guarded Stop reducer must succeed without even a host connection.
    assert!(ui.model.host.is_none() && ui.model.stop_if_active().is_ok());
}

fn inventory_test_view(state: &State, _: &mut rune::Cx<State>) -> rune::El {
    let scope = state.inventory_page_scope();
    let begin = scope.clone();
    let apply = scope.clone();
    let cancel = scope;
    crate::inventory_editor::inventory_view(
        &state.inventory_editor,
        &rune_kit::Kit::neutral(true),
        "test-inventory",
        crate::inventory_editor::PageView {
            editing: state.inventory_editing(),
            edit_entry: true,
            enabled: true,
            lens: State::inventory_lens,
            begin: Box::new(move |s: &mut State| {
                if let Some(scope) = begin.as_ref() {
                    s.begin_inventory_edit(scope)
                }
            }),
            apply: Box::new(move |s: &mut State| {
                if let Some(scope) = apply.as_ref() {
                    s.apply_inventory_edit(scope)
                }
            }),
            discard: Box::new(move |s: &mut State| {
                if let Some(scope) = cancel.as_ref() {
                    s.cancel_inventory_edit(scope)
                }
            }),
            undo: Box::new(|_| {}),
            redo: Box::new(|_| {}),
        },
    )
}
fn settle_inventory(runtime: &mut rune::Runtime<State>) {
    for _ in 0..300 {
        if !runtime.frame(1. / 60.) && !runtime.has_pending_input() {
            return;
        }
    }
    panic!("inventory test UI did not settle");
}
fn type_inventory(runtime: &mut rune::Runtime<State>, text: &str) {
    if !runtime.state.inventory_editing() {
        let scope = runtime
            .state
            .inventory_page_scope()
            .expect("accepted inventory scope");
        runtime.state.begin_inventory_edit(&scope);
        runtime.invalidate();
        settle_inventory(runtime);
    }
    let (x, y) = runtime.find("test-inventory-gold").expect("gold field");
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    settle_inventory(runtime);
    runtime.paste(text);
    settle_inventory(runtime);
}
fn success_outcome(model: Model) -> Outcome {
    Outcome {
        model,
        error: None,
        uncertain: None,
        unavailable: None,
        unrecognized_ack: None,
        rejection: None,
        stopping: false,
        submitted_preview: PreviewMode::Live,
    }
}

fn thread_reminder_live_editor() -> State {
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic private reminder recovery");
    model.request_new().unwrap();
    model
        .create_story(RecordKind::Thread, "Missing ship".into())
        .unwrap();
    model.refresh_record_controls().unwrap();
    // No host is present: these State-level tests can prove local recovery
    // without any path capable of sending a mutation.
    model.host = None;
    let mut accepted = model.editor_record.clone().unwrap();
    accepted.record["playerReminder"] = serde_json::json!("Existing GM reminder");
    model.editor_record = Some(accepted);
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();
    let read = ui.thread_page_scope().expect("focused clean Thread Read");
    ui.begin_thread_edit(&read);
    assert!(ui.thread_editing());
    ui
}

fn thread_reminder_recovery_fixture(text: &str) -> State {
    let mut ui = thread_reminder_live_editor();
    ui.thread_editor.test_set_reminder(text);
    let fields = ui
        .capture_thread_reminder_recovery()
        .expect("sole literal reminder");
    ui.thread_editor.discard();
    ui.thread_edit_scope = None;
    let source_revision = ui.revision;
    mark_recovered_text_review(&mut ui, fields);
    let campaign_id = ui.campaign.as_ref().unwrap().id.clone();
    ui.recovered_review_campaign = Some(campaign_id.clone());
    ui.model.presenter.as_mut().unwrap().campaign_id = campaign_id;
    ui.recovered_review_revision = Some(source_revision);
    ui
}

fn thread_note_leaf_live_editor(marked: bool) -> State {
    use serde_json::json;
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic private Thread leaf recovery");
    model.request_new().unwrap();
    model
        .create_story(RecordKind::Thread, "Missing ship".into())
        .unwrap();
    model.refresh_record_controls().unwrap();
    // This fixture deliberately retains no live worker/host mutation path.
    model.host = None;
    let mut accepted = model.editor_record.clone().unwrap();
    accepted.record["playerReminder"] = json!("Existing GM reminder");
    accepted.record["currentSituation"] = json!([
        {"type":"p","children":[{"text":"Accepted current clue"}]}
    ]);
    if marked {
        accepted.record["currentSituation"][0]["children"][0]["bold"] = json!(true);
    }
    accepted.record["gmPossibilities"] = json!([
        {"type":"p","children":[{"text":"Accepted possibility"}]}
    ]);
    model.editor_record = Some(accepted);
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();
    let scope = ui.thread_page_scope().expect("exact focused Thread Read");
    ui.begin_thread_edit(&scope);
    assert!(ui.thread_editing());
    ui
}

fn thread_note_leaf_recovery_fixture(index: usize, text: &str) -> State {
    let mut ui = thread_note_leaf_live_editor(false);
    ui.thread_editor
        .image_notes_mut(index)
        .unwrap()
        .test_set_first_leaf_text(text);
    let fields = ui
        .capture_thread_note_leaf_recovery()
        .expect("sole literal Thread leaf");
    ui.thread_editor.discard();
    ui.thread_edit_scope = None;
    let source_revision = ui.revision;
    mark_recovered_text_review(&mut ui, fields);
    let campaign_id = ui.campaign.as_ref().unwrap().id.clone();
    ui.recovered_review_campaign = Some(campaign_id.clone());
    ui.model.presenter.as_mut().unwrap().campaign_id = campaign_id;
    ui.recovered_review_revision = Some(source_revision);
    ui
}

#[test]
fn thread_note_leaf_recovery_captures_exact_current_and_rejects_mixed_drafts() {
    use sha2::Digest;
    let mut ui = thread_note_leaf_live_editor(false);
    let accepted = ui.loaded_editor.as_ref().unwrap().record.clone();
    let text = "Recovered private current 🐉";
    ui.thread_editor
        .image_notes_mut(0)
        .unwrap()
        .test_set_first_leaf_text(text);
    let fields = ui.capture_thread_note_leaf_recovery().unwrap();
    assert_eq!(fields.len(), 2);
    assert_eq!(
        fields[0].0,
        format!(
            "Thread {{ id: {:?} }}: Where things stand note leaf",
            accepted["id"].as_str().unwrap()
        )
    );
    assert_eq!(fields[0].1, text);
    assert!(State::is_thread_note_leaf_recovery_metadata(&fields[1].0));
    let envelope: serde_json::Value = serde_json::from_str(&fields[1].1).unwrap();
    assert_eq!(envelope["version"], 1);
    assert_eq!(envelope["threadId"], accepted["id"]);
    assert_eq!(envelope["capturedRevision"], ui.revision);
    assert_eq!(envelope["section"], "currentSituation");
    assert_eq!(envelope["root"], 0);
    assert_eq!(envelope["children"], serde_json::json!([0]));
    assert_eq!(envelope["baseline"], "Accepted current clue");
    assert_eq!(envelope["text"], text);
    assert_eq!(
        envelope["baselineRecordSha256"],
        format!(
            "{:x}",
            sha2::Sha256::digest(serde_json::to_vec(&accepted).unwrap())
        )
    );
    assert_eq!(ui.recovery_buffer_fields(), fields);
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted);
    assert!(ui.worker.is_none() && ui.model.host.is_none());

    ui.thread_editor
        .image_notes_mut(1)
        .unwrap()
        .test_set_first_leaf_text("Mixed second section");
    assert!(ui.capture_thread_note_leaf_recovery().is_none());
    ui.thread_editor
        .image_notes_mut(1)
        .unwrap()
        .test_set_first_leaf_text("Accepted possibility");
    ui.thread_editor.test_set_reminder("Mixed reminder");
    assert!(ui.capture_thread_note_leaf_recovery().is_none());
    ui.thread_editor.test_set_reminder("Existing GM reminder");
    ui.thread_editor.test_set_title("Mixed title");
    assert!(ui.capture_thread_note_leaf_recovery().is_none());
    ui.thread_editor.test_set_title("Missing ship");
    ui.thread_editor.test_change_status();
    assert!(ui.capture_thread_note_leaf_recovery().is_none());
    ui.thread_editor.test_reset_status();
    ui.thread_editor
        .test_set_detached_input("Detached private text");
    assert!(ui.capture_thread_note_leaf_recovery().is_none());
    ui.thread_editor.test_set_detached_input("");
    ui.stale_thread_editor
        .test_set_detached_input("Earlier owner callback");
    assert!(ui.capture_thread_note_leaf_recovery().is_none());
    ui.stale_thread_editor.test_set_detached_input("");
    assert_eq!(ui.capture_thread_note_leaf_recovery(), Some(fields));
    ui.thread_editor.test_preedit_reminder("未確定");
    assert!(ui.capture_thread_note_leaf_recovery().is_none());
}

#[test]
fn thread_note_leaf_recovery_captures_possibilities_restores_only_local_and_cancels() {
    let text = "Recovered possibility 🐉";
    let mut ui = thread_note_leaf_recovery_fixture(1, text);
    let accepted = ui.loaded_editor.as_ref().unwrap().record.clone();
    let fields = ui.retired_host_texts.clone();
    assert_eq!(
        fields[0].0,
        format!(
            "Thread {{ id: {:?} }}: GM possibilities note leaf",
            accepted["id"].as_str().unwrap()
        )
    );
    let envelope: serde_json::Value = serde_json::from_str(&fields[1].1).unwrap();
    assert_eq!(envelope["section"], "gmPossibilities");
    assert_eq!(envelope["baseline"], "Accepted possibility");
    let stale = ui.stale_thread_note_leaf_offer_for_test().unwrap();
    ui.restore_thread_note_leaf_draft(&stale);
    assert!(!ui.thread_editing());
    assert_eq!(ui.retired_host_texts, fields);
    let offer = ui.thread_note_leaf_recovery_offer().unwrap();
    ui.restore_thread_note_leaf_draft(&offer);
    assert!(ui.thread_editing());
    assert!(ui.retired_host_texts.is_empty());
    assert!(ui.recovered_review_campaign.is_none() && ui.recovered_review_revision.is_none());
    assert!(ui.worker.is_none() && ui.model.host.is_none());
    assert!(ui.player_window.is_none());
    assert_eq!(
        ui.presenter.as_ref().unwrap().live,
        PublicFrame::Base(crate::client::PublicBaseFrame::Blank {})
    );
    let current = ui
        .thread_editor
        .image_notes(0)
        .unwrap()
        .candidate()
        .unwrap();
    let possibilities = ui
        .thread_editor
        .image_notes(1)
        .unwrap()
        .candidate()
        .unwrap();
    assert_eq!(current.as_value(), &accepted["currentSituation"]);
    assert_eq!(possibilities.as_value()[0]["children"][0]["text"], text);
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted);
    assert_eq!(ui.model.editor_record.as_ref().unwrap().record, accepted);
    assert_eq!(ui.capture_thread_note_leaf_recovery().unwrap()[0].1, text);
    let scope = ui.thread_page_scope().unwrap();
    ui.cancel_thread_edit(&scope);
    assert!(!ui.thread_editing());
    assert!(!ui.draft_dirty());
    assert!(ui.recovery_buffer_fields().is_empty());
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted);
    assert_eq!(
        ui.thread_editor
            .image_notes(1)
            .unwrap()
            .document()
            .as_value(),
        &accepted["gmPossibilities"]
    );
}

#[test]
fn thread_note_leaf_recovery_rejects_stale_path_section_hash_and_replaced_review() {
    let mut ui = thread_note_leaf_recovery_fixture(0, "Recovered current");
    let fields = ui.retired_host_texts.clone();
    ui.retired_host_texts[1].1 = fields[1].1.replace("\"root\":0", "\"root\":1");
    assert!(ui.thread_note_leaf_recovery_offer().is_none());
    ui.retired_host_texts = fields.clone();
    ui.retired_host_texts[0].0 = fields[0]
        .0
        .replace("Where things stand", "GM possibilities");
    ui.retired_host_texts[1].1 = fields[1].1.replace("currentSituation", "gmPossibilities");
    assert!(ui.thread_note_leaf_recovery_offer().is_none());
    ui.retired_host_texts = fields.clone();
    let source_revision = ui.recovered_review_revision.unwrap();
    ui.recovered_review_revision = Some(source_revision.wrapping_add(1));
    assert!(ui.thread_note_leaf_recovery_offer().is_none());
    ui.recovered_review_revision = Some(source_revision);
    let envelope: serde_json::Value = serde_json::from_str(&fields[1].1).unwrap();
    ui.retired_host_texts[1].1 = fields[1].1.replace(
        envelope["baselineRecordSha256"].as_str().unwrap(),
        &"cd".repeat(32),
    );
    assert!(ui.thread_note_leaf_recovery_offer().is_none());
    ui.retired_host_texts = fields.clone();
    let offer = ui.thread_note_leaf_recovery_offer().unwrap();
    ui.retired_host_texts[0].1 = "Exact changed review".into();
    ui.retired_host_texts[1].1 = fields[1]
        .1
        .replace("Recovered current", "Exact changed review");
    assert!(ui.thread_note_leaf_recovery_offer().is_some());
    let replacement = ui.retired_host_texts.clone();
    ui.restore_thread_note_leaf_draft(&offer);
    assert!(!ui.thread_editing());
    assert_eq!(ui.retired_host_texts, replacement);
    ui.stale_thread_editor
        .test_set_detached_input("Late disconnected input");
    assert!(ui.thread_note_leaf_recovery_offer().is_none());
    assert_eq!(ui.retired_host_texts, replacement);
    ui.stale_thread_editor.test_set_detached_input("");
    let accepted = ui.loaded_editor.as_ref().unwrap().record.clone();
    let fresh = ui.thread_note_leaf_recovery_offer().unwrap();
    ui.restore_thread_note_leaf_draft(&fresh);
    assert!(ui.thread_editing());
    assert_eq!(
        ui.thread_editor
            .image_notes(0)
            .unwrap()
            .candidate()
            .unwrap()
            .as_value()[0]["children"][0]["text"],
        "Exact changed review"
    );
    assert_eq!(
        ui.thread_editor
            .image_notes(1)
            .unwrap()
            .candidate()
            .unwrap()
            .as_value(),
        &accepted["gmPossibilities"]
    );
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted);
    assert!(ui.worker.is_none() && ui.model.host.is_none());
}

#[test]
fn thread_note_leaf_recovery_rejects_wrong_owner_focus_and_archive() {
    let mut ui = thread_note_leaf_recovery_fixture(0, "Recovered current");
    let fields = ui.retired_host_texts.clone();
    let envelope: serde_json::Value = serde_json::from_str(&fields[1].1).unwrap();
    let thread_id = envelope["threadId"].as_str().unwrap();
    ui.retired_host_texts[0].0 = fields[0].0.replace(thread_id, "other-owner");
    ui.retired_host_texts[1].1 = fields[1].1.replace(thread_id, "other-owner");
    assert!(ui.thread_note_leaf_recovery_offer().is_none());
    ui.retired_host_texts = fields.clone();
    let prior_tree = ui
        .model
        .workspace
        .as_ref()
        .unwrap()
        .state
        .working
        .tree
        .clone();
    ui.model.workspace.as_mut().unwrap().state.working.tree = serde_json::from_value(serde_json::json!({
        "kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,"destination":{"kind":"record","recordKind":"thread","recordId":"other"},"position":{}}]
    })).unwrap();
    assert!(ui.thread_note_leaf_recovery_offer().is_none());
    ui.model.workspace.as_mut().unwrap().state.working.tree = prior_tree;
    assert!(ui.thread_note_leaf_recovery_offer().is_some());
    let campaign_id = ui.campaign.as_ref().unwrap().id.clone();
    ui.campaign = Some(serde_json::from_value(serde_json::json!({
        "id":campaign_id,"name":"Synthetic","npcs":[],"threads":[{"id":thread_id,"title":"Missing ship"}],
        "recordLifecycle":{"archived":[{"kind":"thread","id":thread_id}]}
    })).unwrap());
    assert!(ui.thread_note_leaf_recovery_offer().is_none());
    assert_eq!(ui.retired_host_texts, fields);
    assert!(!ui.thread_editing());
}

#[test]
fn thread_note_leaf_recovery_refuses_marked_leaf_and_nonsingle_line() {
    let mut ui = thread_note_leaf_live_editor(true);
    ui.thread_editor
        .image_notes_mut(0)
        .unwrap()
        .test_set_first_leaf_text("Changed marked leaf");
    assert!(ui.capture_thread_note_leaf_recovery().is_none());
    ui.thread_editor
        .image_notes_mut(0)
        .unwrap()
        .test_set_first_leaf_text("Accepted current clue");
    ui.thread_editor
        .image_notes_mut(1)
        .unwrap()
        .test_set_first_leaf_text("Two\nlines");
    assert!(ui.capture_thread_note_leaf_recovery().is_none());
    ui.thread_editor
        .image_notes_mut(1)
        .unwrap()
        .test_set_first_leaf_text("Changed literal possibility");
    assert!(ui.capture_thread_note_leaf_recovery().is_some());
    ui.thread_editor.test_change_origin();
    assert!(ui.capture_thread_note_leaf_recovery().is_none());
}

#[test]
fn state_thread_reminder_recovery_capture_is_exact_and_excludes_other_drafts() {
    use sha2::Digest;
    let mut ui = thread_reminder_live_editor();
    let accepted = ui.loaded_editor.as_ref().unwrap().record.clone();
    let source_revision = ui.revision;
    ui.thread_editor
        .test_set_reminder("  Read this privately 🐉\nREMINDER_CANARY  ");
    let fields = ui
        .capture_thread_reminder_recovery()
        .expect("exact reminder capture");
    assert_eq!(fields.len(), 2);
    assert_eq!(
        fields[0].0,
        format!(
            "Thread {{ id: {:?} }}: Player reminder",
            accepted["id"].as_str().unwrap()
        )
    );
    assert_eq!(fields[0].1, "  Read this privately 🐉\nREMINDER_CANARY  ");
    assert!(State::is_thread_reminder_recovery_metadata(&fields[1].0));
    let envelope: serde_json::Value = serde_json::from_str(&fields[1].1).unwrap();
    assert_eq!(envelope["version"], 1);
    assert_eq!(envelope["threadId"], accepted["id"]);
    assert_eq!(envelope["capturedRevision"], source_revision);
    assert_eq!(envelope["baselineReminder"], "Existing GM reminder");
    assert_eq!(envelope["text"], fields[0].1);
    assert_eq!(
        envelope["baselineRecordSha256"],
        format!(
            "{:x}",
            sha2::Sha256::digest(serde_json::to_vec(&accepted).unwrap())
        )
    );
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted);
    assert!(ui.worker.is_none() && ui.model.host.is_none());

    for disqualify in ["title", "status", "origin", "notes", "preedit", "too-long"] {
        let mut draft = thread_reminder_live_editor();
        draft.thread_editor.test_set_reminder("Local reminder");
        match disqualify {
            "title" => draft.thread_editor.test_set_title("Changed title"),
            "status" => draft.thread_editor.test_change_status(),
            "origin" => draft.thread_editor.test_change_origin(),
            "notes" => draft.thread_editor.test_make_current_notes_dirty(),
            "preedit" => draft.thread_editor.test_preedit_reminder("未確定"),
            "too-long" => draft.thread_editor.test_set_reminder(&"x".repeat(16_385)),
            _ => unreachable!(),
        }
        assert!(
            draft.capture_thread_reminder_recovery().is_none(),
            "admitted {disqualify}"
        );
    }
}

#[test]
fn state_thread_reminder_recovery_restores_locally_and_rejects_stale_or_changed_review() {
    let mut ui = thread_reminder_recovery_fixture("Recovered private 🐉\nexact");
    // The provenance revision describes the source checkpoint; the accepted
    // detached read is independently bound to its current revision.
    let source_revision = ui.revision.wrapping_add(1);
    ui.retired_host_texts[1].1 = ui.retired_host_texts[1].1.replace(
        &format!("\"capturedRevision\":{}", ui.revision),
        &format!("\"capturedRevision\":{source_revision}"),
    );
    ui.recovered_review_revision = Some(source_revision);
    let accepted = ui.loaded_editor.as_ref().unwrap().record.clone();
    let model_record = ui.model.editor_record.as_ref().unwrap().record.clone();
    let raw_review = ui.retired_host_texts.clone();
    let offer = ui
        .thread_reminder_recovery_offer()
        .expect("exact current clean Thread offer");
    let stale = ui.stale_thread_reminder_offer_for_test().unwrap();
    ui.restore_thread_reminder_draft(&stale);
    assert!(!ui.thread_editing());
    assert_eq!(ui.retired_host_texts, raw_review);
    ui.restore_thread_reminder_draft(&offer);
    assert!(ui.thread_editing());
    assert_eq!(
        ui.thread_editor.single_dirty_reminder(),
        Some((
            accepted["id"].as_str().unwrap().into(),
            "Existing GM reminder".into(),
            "Recovered private 🐉\nexact".into(),
        ))
    );
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted);
    assert_eq!(
        ui.model.editor_record.as_ref().unwrap().record,
        model_record
    );
    assert!(ui.retired_host_texts.is_empty());
    assert!(ui.recovered_review_campaign.is_none() && ui.recovered_review_revision.is_none());
    assert!(ui.worker.is_none() && ui.model.host.is_none());
    let detached = ui.capture_thread_reminder_recovery().unwrap();
    let detached_json: serde_json::Value = serde_json::from_str(&detached[1].1).unwrap();
    assert_eq!(detached_json["capturedRevision"], ui.revision);
    assert_eq!(detached_json["text"], "Recovered private 🐉\nexact");
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted);

    let mut changed = thread_reminder_recovery_fixture("Recovered reminder");
    let offer = changed.thread_reminder_recovery_offer().unwrap();
    changed.retired_host_texts[0].1.push('!');
    let retained_after_change = changed.retired_host_texts.clone();
    assert!(changed.thread_reminder_recovery_offer().is_none());
    changed.restore_thread_reminder_draft(&offer);
    assert!(!changed.thread_editing());
    assert_eq!(changed.retired_host_texts, retained_after_change);

    let mut digest_changed = thread_reminder_recovery_fixture("Recovered reminder");
    let stale_digest_offer = digest_changed.thread_reminder_recovery_offer().unwrap();
    let previous = digest_changed.retired_host_texts[0].1.clone();
    let replacement = "New exact recovered reminder";
    digest_changed.retired_host_texts[0].1 = replacement.into();
    digest_changed.retired_host_texts[1].1 = digest_changed.retired_host_texts[1].1.replace(
        &format!("\"text\":{}", serde_json::to_string(&previous).unwrap()),
        &format!("\"text\":{}", serde_json::to_string(&replacement).unwrap()),
    );
    let exact_new_review = digest_changed.retired_host_texts.clone();
    let fresh = digest_changed
        .thread_reminder_recovery_offer()
        .expect("updated complete envelope");
    digest_changed.restore_thread_reminder_draft(&stale_digest_offer);
    assert!(!digest_changed.thread_editing());
    assert_eq!(digest_changed.retired_host_texts, exact_new_review);
    digest_changed.restore_thread_reminder_draft(&fresh);
    assert!(digest_changed.thread_editing());
    assert_eq!(
        digest_changed
            .thread_editor
            .single_dirty_reminder()
            .unwrap()
            .2,
        replacement
    );
}

#[test]
fn state_thread_reminder_recovery_rejects_wrong_owner_revision_focus_archive_and_mixed_fields() {
    for scenario in [
        "wrong_owner",
        "stale_source",
        "stale_current",
        "changed_baseline",
        "wrong_focus",
        "archived",
        "mixed",
    ] {
        let mut ui = thread_reminder_recovery_fixture("Recovered reminder");
        match scenario {
            "wrong_owner" => {
                ui.retired_host_texts[0].0 =
                    "Thread { id: \"wrong-owner\" }: Player reminder".into();
            }
            "stale_source" => {
                ui.recovered_review_revision = Some(ui.revision.wrapping_add(1));
            }
            "stale_current" => {
                ui.revision = ui.revision.wrapping_add(1);
            }
            "changed_baseline" => {
                let mut changed = ui.loaded_editor.as_ref().unwrap().record.clone();
                changed["title"] = serde_json::json!("Changed elsewhere");
                ui.loaded_editor.as_mut().unwrap().record = changed.clone();
                ui.model.editor_record.as_mut().unwrap().record = changed;
            }
            "wrong_focus" => {
                ui.model.workspace.as_mut().unwrap().state.working.tree = serde_json::from_value(serde_json::json!({
        "kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,"destination":{"kind":"record","recordKind":"thread","recordId":"other"},"position":{}}]
    })).unwrap();
            }
            "archived" => {
                let id = ui.loaded_editor.as_ref().unwrap().target.clone();
                let thread_id = match id {
                    EditorTarget::Thread { id } => id,
                    _ => unreachable!(),
                };
                let campaign_id = ui.campaign.as_ref().unwrap().id.clone();
                ui.campaign = Some(serde_json::from_value(serde_json::json!({
        "id":campaign_id,"name":"Synthetic","npcs":[],"threads":[{"id":thread_id,"title":"Missing ship"}],
        "recordLifecycle":{"archived":[{"kind":"thread","id":thread_id}]}
    })).unwrap());
            }
            "mixed" => {
                ui.retired_host_texts
                    .push(("Thread composition".into(), "未確定".into()));
            }
            _ => unreachable!(),
        }
        assert!(
            ui.thread_reminder_recovery_offer().is_none(),
            "admitted {scenario}"
        );
    }
}

#[test]
fn thread_page_owner_ime_stale_and_compound_receipt() {
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic thread dossier");
    model.request_new().unwrap();
    model
        .create_story(RecordKind::Thread, "Synthetic thread".into())
        .unwrap();
    model.refresh_record_controls().unwrap();
    let original = model.editor_record.clone().unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();
    let read = ui.thread_page_scope().unwrap();
    assert!(!ui.thread_editing() && !ui.note_structure_allowed());
    let lease = ui.note_copy_epoch.issue();
    ui.begin_thread_edit(&read);
    assert!(ui.thread_editing() && ui.note_structure_allowed() && !lease.current());
    let old = ui.thread_page_scope().unwrap();
    ui.revoke_thread_callbacks();
    ui.cancel_thread_edit(&old);
    assert!(ui.thread_editing() && ui.thread_page_scope().as_ref() != Some(&old));
    fn view(s: &State, _: &mut rune::Cx<State>) -> rune::El {
        crate::thread_editor::thread_view(
            &s.thread_editor,
            &s.thread_index(),
            &rune_kit::Kit::neutral(true),
            "thread",
            State::thread_lens,
            crate::rich_notes_view::OwnerActions {
                apply: State::apply_thread_current,
                discard: State::cancel_thread_current,
                note_admission: State::note_structure_allowed,
            },
            crate::thread_editor::ThreadAdmission {
                commit_allowed: !s.blocked(),
                input_allowed: !s.workspace_input_blocked(),
                wide: false,
            },
        )
    }
    let mut rt = rune::Runtime::new(ui, view, (1100., 1500.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    let (x, y) = rt.find("thread-title").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    rt.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    settle_inventory(&mut rt);
    assert!(rt.state.draft_dirty() && rt.state.candidate_editor().is_err());
    assert!(
        rt.state
            .retained_thread_fields()
            .iter()
            .any(|(_, _, p)| p.as_deref() == Some("未確定"))
    );
    rt.ime(rune::Ime::Commit("確定".into()));
    settle_inventory(&mut rt);
    rt.state.save_with_draft();
    assert!(rt.state.status.contains("whole dossier draft before Save"));
    rt.state.model.save_path = TextEdit::new("/tmp/synthetic-not-written.campaign");
    rt.state.model.pending = Some(PendingAction::Close);
    rt.state.confirm_pending(Decision::Save);
    assert!(
        rt.state.status.contains("Host worker unavailable"),
        "{}",
        rt.state.status
    );
    assert!(rt.state.model.pending.is_some());
    rt.state.confirm_pending(Decision::Cancel);
    assert!(rt.state.thread_editing() && rt.state.thread_editor.is_dirty());
    let candidate = rt.state.candidate_editor().unwrap().unwrap();
    let ui = &mut rt.state;
    ui.model.apply_editor(candidate).unwrap();
    let ack = ui.model.editor_ack.take().unwrap();
    let scope = ui.thread_edit_scope.clone().unwrap();
    ui.accept_editor_ack(ack, "", scope.path.as_ref(), Some(scope.mount))
        .unwrap();
    assert!(!ui.thread_editor.is_dirty() && !ui.thread_editing());
    let rev = ui.revision;
    let _: serde_json::Value = ui.model.host().unwrap().history_step_for_test(false, rev);
    assert_eq!(
        ui.model
            .host()
            .unwrap()
            .thread(original.target.id().unwrap())
            .unwrap()
            .record,
        original.record
    );
}
#[test]
fn item_connected_scope_survives_render_but_revokes_on_edit_and_reselect() {
    use crate::workspace::Action;
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic item connections");
    model.request_new().unwrap();
    model
        .create_story(RecordKind::Item, "Twin item".into())
        .unwrap();
    let first = model
        .editor_record
        .as_ref()
        .unwrap()
        .target
        .id()
        .unwrap()
        .to_owned();
    model
        .create_story(RecordKind::Item, "Twin item".into())
        .unwrap();
    let second = model
        .editor_record
        .as_ref()
        .unwrap()
        .target
        .id()
        .unwrap()
        .to_owned();
    let destination = |record_id: String| Destination::Record {
        record_kind: RecordKind::Item,
        record_id,
    };
    model
        .workspace_action(Action::Open {
            destination: destination(first.clone()),
            pane_id: None,
        })
        .unwrap();
    model.refresh_record_controls().unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();

    let scope = ui.connected_scope().expect("accepted Item browser scope");
    assert_eq!(scope.owner.target.id, first);
    assert_eq!(scope.pane_epoch, ui.item_page_scope().unwrap().editor_epoch);
    ui.model.load_connected(scope.clone()).unwrap();
    for _ in 0..3 {
        // Item is not in the ordinary scroll mount list. Its browser
        // remains stable regardless of those unrelated render epochs.
        ui.begin_directory_scroll_render();
        assert_eq!(ui.connected_scope().as_ref(), Some(&scope));
        assert!(ui.connected_cache(&scope).is_some());
    }

    ui.begin_item_edit(&ui.item_page_scope().unwrap());
    assert!(ui.item_editing() && ui.connected_scope().is_none());
    ui.cancel_item_edit(&ui.item_page_scope().unwrap());
    let canceled = ui.connected_scope().expect("read mode after Cancel");
    assert_ne!(canceled, scope);
    assert!(ui.connected_cache(&canceled).is_none());

    ui.model
        .workspace_action(Action::Open {
            destination: destination(second),
            pane_id: None,
        })
        .unwrap();
    ui.model.refresh_record_controls().unwrap();
    ui.sync_editors(false).unwrap();
    assert_ne!(ui.connected_scope().unwrap().owner.target.id, first);
    ui.model
        .workspace_action(Action::Open {
            destination: destination(first),
            pane_id: None,
        })
        .unwrap();
    ui.model.refresh_record_controls().unwrap();
    ui.sync_editors(false).unwrap();
    let reselected = ui.connected_scope().unwrap();
    assert_ne!(reselected.pane_epoch, scope.pane_epoch);
    assert_ne!(reselected, canceled);
    assert!(ui.connected_cache(&reselected).is_none());
}

#[test]
fn item_compound_edit_is_one_undoable_host_mutation_and_rejects_wrong_defs() {
    use crate::workspace::{Action, DirectoryKind};
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic item history");
    model.request_new().unwrap();
    model
        .workspace_action(Action::Open {
            destination: Destination::Directory {
                directory: DirectoryKind::Items,
            },
            pane_id: None,
        })
        .unwrap();
    model
        .create_story(RecordKind::Item, "Lantern".into())
        .unwrap();
    model.refresh_record_controls().unwrap();
    let original = model.editor_record.clone().unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();
    let scope = ui.item_page_scope().expect("accepted item scope");
    ui.begin_item_edit(&scope);
    let old = ui.item_page_scope().unwrap();
    ui.revoke_item_callbacks();
    assert!(ui.item_editing() && ui.item_page_scope().as_ref() != Some(&old));
    ui.cancel_item_edit(&old);
    assert!(ui.item_editing());
    fn view(s: &State, _: &mut rune::Cx<State>) -> rune::El {
        crate::item_editor::item_view(
            &s.item_editor,
            &rune_kit::Kit::neutral(true),
            "item",
            State::item_lens,
            State::apply_external_draft,
            State::discard_external_draft,
            !s.blocked(),
        )
    }
    let mut rt = rune::Runtime::new(ui, view, (850., 1050.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    let (x, y) = rt.find("item-description").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    rt.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    settle_inventory(&mut rt);
    assert!(rt.state.draft_dirty() && rt.state.candidate_editor().is_err());
    assert!(rt.state.capture_item_recovery().is_none());
    assert!(
        rt.state
            .retained_item_fields()
            .iter()
            .any(|(_, _, p)| p.as_deref() == Some("未確定"))
    );
    rt.ime(rune::Ime::Commit("確定".into()));
    settle_inventory(&mut rt);
    type_npc(&mut rt, "item-new-label", "Charged");
    fn tap(rt: &mut rune::Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle_inventory(rt);
    }
    tap(&mut rt, "item-new-kind-checkbox");
    tap(&mut rt, "item-stage");
    tap(&mut rt, "item-field-0-set");
    assert!(rt.state.capture_item_recovery().is_none());
    let before = rt.state.revision;
    rt.state.save_with_draft();
    assert!(rt.state.status.contains("whole dossier draft before Save"));
    assert_eq!(rt.state.revision, before);
    rt.state.model.save_path = TextEdit::new("/tmp/synthetic-not-written.campaign");
    rt.state.model.pending = Some(PendingAction::Close);
    rt.state.confirm_pending(Decision::Save);
    assert!(
        rt.state.status.contains("Host worker unavailable"),
        "{}",
        rt.state.status
    );
    assert!(rt.state.model.pending.is_some());
    assert_eq!(rt.state.revision, before);
    assert!(rt.state.model.pending.is_some() && rt.state.item_editor.is_dirty());
    rt.state.confirm_pending(Decision::Cancel);
    assert!(rt.state.item_editing() && rt.state.item_editor.is_dirty());
    let submission = rt.state.candidate_editor().unwrap().unwrap();
    let EditorSubmission::Item(item) = &submission else {
        panic!("item candidate")
    };
    let params = item.params();
    assert_eq!(params["newFields"][0]["label"], "Charged");
    assert_eq!(params["item"]["values"]["native-field-1"], false);
    let ui = &mut rt.state;
    let mut fake = original.clone();
    fake.revision += 1;
    fake.record = params["item"].clone();
    assert!(!submission.matches_ack(&fake));
    ui.model.apply_editor(submission).unwrap();
    let ack = ui.model.editor_ack.take().unwrap();
    let scope = ui.item_edit_scope.clone().unwrap();
    ui.accept_editor_ack(ack, "", scope.path.as_ref(), Some(scope.mount))
        .unwrap();
    assert!(!ui.item_editor.is_dirty() && !ui.item_editing());
    let rev = ui.revision;
    let _: serde_json::Value = ui.model.host().unwrap().history_step_for_test(false, rev);
    let restored = ui
        .model
        .host()
        .unwrap()
        .item(original.target.id().unwrap())
        .unwrap();
    assert_eq!(restored.record, original.record);
    let list = ui.model.host().unwrap().item_catalog().unwrap();
    assert!(list.item_fields.is_empty());
    let _: serde_json::Value = ui
        .model
        .host()
        .unwrap()
        .history_step_for_test(true, restored.revision);
    let item = ui
        .model
        .host()
        .unwrap()
        .item(original.target.id().unwrap())
        .unwrap();
    assert_eq!(item.record, params["item"]);
    assert_eq!(
        serde_json::to_value(ui.model.host().unwrap().item_catalog().unwrap().item_fields).unwrap(),
        params["newFields"]
    );
    assert!(ui.model.stage_selected().is_err());
}
#[test]
fn ordinary_record_scroll_keeps_dirty_input_and_rejects_specialized_remounts() {
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic editor positions");
    model.request_new().unwrap();
    model.npc_name = TextEdit::new("Guide");
    model.create_npc().unwrap();
    model.refresh_record_controls().unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();
    let mut event = rune::ScrollPos::default();
    event.offset = [0., 270.];
    event.max = [0., 700.];
    event.source = rune::ScrollSource::Direct;
    ui.begin_directory_scroll_render();
    let w = ui.workspace.as_ref().unwrap();
    let pane = w.state.working.focused_pane;
    let tab = w.focused_tab().unwrap().clone();
    let (scope, key, _, _) = ui.directory_scroll_view(pane, &tab).unwrap();
    let observe = ui.directory_scroll_observer(scope.clone());
    observe(event);
    ui.toggle_relationship();
    assert!(!ui.show_relationships);
    assert!(!ui.directory_scroll.borrow().is_empty());
    let sent = ui.directory_scroll.borrow_mut().remove(&pane).unwrap();
    let prior = ui.workspace.as_ref().unwrap().clone();
    let guard = ui.guard();
    let ack = sent.apply(&prior, ui.model.host().unwrap()).unwrap();
    let rev = ui.revision;
    // A local edit racing the serial checkpoint must not be overwritten.
    let scope = ui.npc_reference_scope().unwrap();
    ui.begin_npc_edit(&scope);
    ui.npc_description_lens(ui.npc_epoch()).text = "Uncommitted local text".into();
    let mut outcome_model = Model::empty();
    outcome_model.workspace = Some(ack);
    ui.adopt_directory_checkpoint(
        sent,
        crate::host_worker::Ticket { id: 1, guard },
        success_outcome(outcome_model),
    );
    assert_eq!(ui.revision, rev);
    assert_eq!(ui.description.text, "Uncommitted local text");
    assert!(ui.draft_dirty());
    let tab = ui
        .workspace
        .as_ref()
        .unwrap()
        .focused_tab()
        .unwrap()
        .clone();
    let (scope, after_key, _, y) = ui.directory_scroll_view(pane, &tab).unwrap();
    assert_eq!((&after_key, y), (&key, 270.));
    let stale = ui.directory_scroll_observer(scope.clone());
    // Neither content-size changes nor caret-follow/programmatic motion
    // may replace the user's remembered position.
    event.offset[1] = 20.;
    for source in [
        rune::ScrollSource::None,
        rune::ScrollSource::Programmatic,
        rune::ScrollSource::EdgeReturn,
    ] {
        event.source = source;
        stale(event);
        assert!(ui.directory_scroll.borrow().is_empty());
    }
    ui.show_relationships = true;
    ui.begin_directory_scroll_render();
    assert!(ui.directory_scroll_view(pane, &tab).is_none());
    assert!(!ui.directory_scope_current(&scope));
    ui.show_relationships = false;
    ui.begin_directory_scroll_render();
    let (fresh, fresh_key, _, y) = ui.directory_scroll_view(pane, &tab).unwrap();
    assert_ne!(scope, fresh);
    assert_ne!(fresh_key, after_key);
    assert_eq!(y, 270.);
    let fresh = ui.directory_scroll_observer(fresh);
    event.source = rune::ScrollSource::Direct;
    stale(event);
    assert!(ui.directory_scroll.borrow().is_empty());
    fresh(event);
    assert_eq!(
        ui.directory_scroll
            .borrow()
            .get(&pane)
            .unwrap()
            .desired
            .scroll()
            .unwrap()
            .1,
        20.
    );
    ui.directory_scroll.borrow_mut().clear();
    // A top-level replacement view invalidates the active registry
    // even when the host and focused tab are unchanged.
    ui.invalidate_directory_scroll_mount();
    fresh(event);
    assert!(ui.directory_scroll.borrow().is_empty());
    ui.begin_directory_scroll_render();
    let (scope, _, _, _) = ui.directory_scroll_view(pane, &tab).unwrap();
    let remounted = ui.directory_scroll_observer(scope);
    fresh(event);
    assert!(ui.directory_scroll.borrow().is_empty());
    remounted(event);
    assert!(!ui.directory_scroll.borrow().is_empty());
}

fn dossier_test_view(state: &State, _: &mut rune::Cx<State>) -> rune::El {
    crate::location_faction::dossier_view(
        &state.dossier,
        &state.dossier_index(),
        &rune_kit::Kit::neutral(true),
        "dossier",
        crate::location_faction::PageView {
            editing: state.dossier_editing(),
            edit_entry: true,
            enabled: true,
            wide: true,
            banner: None,
            image: None,
            controls: rune::col(),
            navigation: None,
            lens: State::dossier_lens,
            begin: Box::new(|_| {}),
            apply: Box::new(|_| {}),
            discard: Box::new(|_| {}),
            undo: Box::new(|_| {}),
            redo: Box::new(|_| {}),
        },
    )
}
#[test]
fn actual_dossier_ime_preedit_blocks_candidate_and_artwork_open() {
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic dossier composition");
    model.request_new().unwrap();
    model
        .create_dossier(DossierKind::Location, "Synthetic place".into())
        .unwrap();
    model.refresh_record_controls().unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();
    let scope = ui.dossier_page_scope().unwrap();
    ui.begin_dossier_edit(&scope);
    let scope = ui.dossier_page_scope().unwrap();
    let mut runtime = rune::Runtime::new(
        ui,
        dossier_test_view,
        (1400., 1400.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut runtime);
    let (x, y) = runtime.find("dossier-name").unwrap();
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    settle_inventory(&mut runtime);
    runtime.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    settle_inventory(&mut runtime);
    assert!(runtime.state.dossier.has_composition());
    assert!(runtime.state.draft_dirty() && runtime.state.candidate_editor().is_err());
    assert!(runtime.state.capture_dossier_recovery().is_none());
    runtime
        .state
        .open_dossier_artwork(&scope, artwork::Slot::LocationBanner);
    assert!(runtime.state.artwork_editor.guard().is_none());
    assert!(
        runtime
            .state
            .retained_dossier_fields()
            .any(|(_, _, composition)| composition == Some("未確定"))
    );
    runtime.ime(rune::Ime::Commit("確定".into()));
    settle_inventory(&mut runtime);
    assert!(!runtime.state.dossier.has_composition());
    assert!(runtime.state.candidate_editor().unwrap().is_some());
}
#[test]
fn location_atlas_import_handoff_is_explicit_local_and_rejects_stale_receipt() {
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic location atlas");
    model.request_new().unwrap();
    model
        .create_dossier(DossierKind::Location, "Twin harbor".into())
        .unwrap();
    model.refresh_record_controls().unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();
    let owner = ui.dossier_page_scope().unwrap();
    let epoch = ui.location_link_epoch(&owner);
    let request = hierarchy::PrepareAtlasRequest {
        owner: owner.clone(),
        pane_epoch: epoch,
        chooser_epoch: ui.atlas_choice_epoch(),
        action: hierarchy::PrepareAtlas::Import,
    };
    assert!(ui.location_atlas_prepare_current(&request));
    ui.toggle_atlas_choices(&request);
    assert!(ui.atlas_choices_visible(&owner, epoch));
    assert!(!ui.location_atlas_prepare_current(&request));
    let mut latest = request.clone();
    latest.chooser_epoch = ui.atlas_choice_epoch();
    ui.toggle_atlas_choices(&latest);
    assert!(!ui.atlas_choices_visible(&owner, epoch));
    latest.chooser_epoch = ui.atlas_choice_epoch();
    ui.toggle_atlas_choices(&latest);
    assert!(ui.atlas_choices_visible(&owner, epoch));
    assert!(!ui.location_atlas_prepare_current(&request));
    ui.begin_dossier_edit(&owner);
    assert!(!ui.location_atlas_prepare_current(&request));
    let scope = ui.dossier_page_scope().unwrap();
    ui.cancel_dossier_edit(&scope);
    let owner = ui.dossier_page_scope().unwrap();
    let request = hierarchy::PrepareAtlasRequest {
        pane_epoch: ui.location_link_epoch(&owner),
        chooser_epoch: ui.atlas_choice_epoch(),
        owner,
        action: hierarchy::PrepareAtlas::Import,
    };
    let revision = ui.revision;
    ui.submitted_editor_generation = ui.editor_generation;
    ui.model.prepare_location_atlas(request).unwrap();
    let receipt = ui.model.atlas_prepared.take().unwrap();
    ui.sync_editors(false).unwrap();
    let mut stale = receipt.clone();
    stale.mount.2 += 1;
    assert!(ui.adopt_atlas_preparation(stale).is_err());
    assert!(!ui.map_create.is_dirty());
    ui.stop_requested = true;
    assert!(ui.adopt_atlas_preparation(receipt.clone()).is_err());
    ui.stop_requested = false;
    ui.adopt_atlas_preparation(receipt).unwrap();
    assert!(ui.map_create.is_dirty() && ui.model.maps_focused());
    assert_eq!(ui.revision, revision);
    assert!(ui.campaign.as_ref().unwrap().maps.is_empty());
    ui.discard_map_creation();
    assert!(!ui.map_create.is_dirty());
    assert_eq!(ui.revision, revision);
}

#[test]
fn explicit_dossier_owner_draft_artwork_and_stale_scope_guards() {
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic dossier edit");
    model.request_new().unwrap();
    model
        .create_dossier(DossierKind::Location, "Synthetic place".into())
        .unwrap();
    model.refresh_record_controls().unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();
    let scope = ui.dossier_page_scope().unwrap();
    assert!(!ui.dossier_editing());
    ui.open_dossier_artwork(&scope, artwork::Slot::LocationBanner);
    assert!(ui.artwork_editor.guard().is_none());
    ui.begin_dossier_edit(&scope);
    let status = ui.status.clone();
    ui.dossier_history(&scope, false);
    assert_eq!(ui.status, status);
    let scope = ui.dossier_page_scope().unwrap();
    assert!(ui.dossier_editing());
    ui.dossier_history(&scope, true);
    assert_eq!(ui.status, status);
    ui.dossier_lens()
        .test_name_input(scope.editor_epoch)
        .replace_text("Changed place");
    assert!(ui.draft_dirty());
    ui.open_dossier_artwork(&scope, artwork::Slot::LocationBanner);
    let guard = ui.artwork_editor.guard().unwrap().clone();
    assert!(ui.artwork_guard_current(&guard));
    ui.model.pending = Some(PendingAction::Close);
    assert!(!ui.artwork_guard_current(&guard));
    ui.model.pending = None;
    ui.stop_requested = true;
    assert!(!ui.artwork_guard_current(&guard));
    ui.stop_requested = false;
    assert!(ui.artwork_guard_current(&guard));
    ui.discard_artwork();
    assert!(ui.dossier_editing());
    let Some(EditorSubmission::Dossier(s)) = ui.candidate_editor().unwrap() else {
        panic!("expected whole dossier")
    };
    assert_eq!(s.record["name"], "Changed place");
    assert_eq!(s.scope.as_ref(), Some(&scope));
    ui.save_with_draft();
    assert!(ui.status.contains("before Save"));
    ui.cancel_dossier_edit(&scope);
    assert!(!ui.dossier_editing() && !ui.draft_dirty());
    ui.dossier_lens()
        .test_name_input(scope.editor_epoch)
        .replace_text("Stale input");
    assert!(ui.detect_late_dossier());
    assert!(ui.draft_dirty() && ui.candidate_editor().is_err());
    assert!(
        ui.retained_dossier_fields()
            .any(|(_, value, _)| value == "Stale input")
    );
    ui.discard_external_draft();
    assert!(!ui.draft_dirty());
}

#[test]
fn hierarchy_background_mount_remains_navigable_beside_catalog_without_scroll_checkpoint() {
    use crate::workspace::{Action, Axis, DirectoryKind, Side};
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic hierarchy background");
    model.request_new().unwrap();
    model
        .create_dossier(DossierKind::Location, "Synthetic place".into())
        .unwrap();
    let id = model.campaign.as_ref().unwrap().locations[0].id.clone();
    model
        .workspace_action(Action::Open {
            destination: Destination::Directory {
                directory: DirectoryKind::Locations,
            },
            pane_id: None,
        })
        .unwrap();
    let pane = model.workspace.as_ref().unwrap().state.working.focused_pane;
    let location_tab = model.workspace.as_ref().unwrap().focused_tab().unwrap().id;
    model
        .workspace_action(Action::Open {
            destination: Destination::Directory {
                directory: DirectoryKind::Items,
            },
            pane_id: None,
        })
        .unwrap();
    let item_tab = model.workspace.as_ref().unwrap().focused_tab().unwrap().id;
    model
        .workspace_action(Action::Split {
            tab_id: item_tab,
            target_pane_id: pane,
            axis: Axis::Horizontal,
            side: Side::After,
        })
        .unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();
    ui.begin_directory_scroll_render();
    let tab = ui
        .workspace
        .as_ref()
        .unwrap()
        .state
        .working
        .tree
        .active_tab(pane)
        .unwrap()
        .clone();
    assert_eq!(tab.id, location_tab);
    assert!(ui.directory_scroll_view(pane, &tab).is_none());
    let scope = ui
        .hierarchy_scope(pane, &tab, hierarchy::Kind::Location)
        .unwrap();
    assert!(!scope.focused);
    ui.model.open_hierarchy_record(scope, id.clone()).unwrap();
    assert_eq!(
        ui.workspace.as_ref().unwrap().state.working.focused_pane,
        pane
    );
    assert_eq!(
        ui.model.focused_editor_target(),
        Some(EditorTarget::Dossier {
            kind: DossierKind::Location,
            id
        })
    );
}

#[test]
fn hierarchy_directory_scope_admits_exact_registry_and_local_filter_only() {
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic hierarchy directory");
    model.request_new().unwrap();
    model
        .create_dossier(DossierKind::Location, "Synthetic place".into())
        .unwrap();
    let id = model.campaign.as_ref().unwrap().locations[0].id.clone();
    model
        .workspace_action(WorkspaceAction::Open {
            destination: Destination::Directory {
                directory: crate::workspace::DirectoryKind::Locations,
            },
            pane_id: None,
        })
        .unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();
    ui.begin_directory_scroll_render();
    let w = ui.workspace.as_ref().unwrap();
    let pane = w.state.working.focused_pane;
    let tab = w.focused_tab().unwrap().clone();
    let scope = ui
        .hierarchy_scope(pane, &tab, hierarchy::Kind::Location)
        .unwrap();
    let revision = ui.revision;
    let work = ui.workspace.as_ref().unwrap().workspace_revision;
    ui.hierarchy_search_lens(&scope).replace_text("Synthetic");
    assert!(!ui.hierarchy_scope_current(&scope, false));
    assert!(ui.hierarchy_scope_current(&scope, true));
    assert_eq!(
        ui.hierarchy_browser(hierarchy::Kind::Location).search.text,
        "Synthetic"
    );
    assert_eq!(ui.revision, revision);
    assert_eq!(ui.workspace.as_ref().unwrap().workspace_revision, work);
    assert!(
        ui.model
            .open_hierarchy_record(scope.clone(), "missing".into())
            .is_err()
    );
    assert_eq!(ui.workspace.as_ref().unwrap().workspace_revision, work);
    ui.model
        .open_hierarchy_record(scope.clone(), id.clone())
        .unwrap();
    ui.sync_editors(false).unwrap();
    ui.begin_directory_scroll_render();
    assert_eq!(
        ui.model.focused_editor_target(),
        Some(EditorTarget::Dossier {
            kind: DossierKind::Location,
            id
        })
    );
    ui.hierarchy_search_lens(&scope).replace_text("stale");
    assert_eq!(
        ui.hierarchy_browser(hierarchy::Kind::Location).search.text,
        "Synthetic"
    );
    assert_eq!(ui.revision, revision);
    assert!(
        ui.model
            .open_hierarchy_record(scope, "missing".into())
            .is_err()
    );
}

#[test]
fn session_navigation_exact_read_scope_and_stale_epoch_are_fail_closed() {
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic Session navigation");
    model.request_new().unwrap();
    model
        .create_story(RecordKind::Session, "Synthetic source".into())
        .unwrap();
    model.refresh_record_controls().unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();
    ui.begin_directory_scroll_render();
    let scope = ui.session_nav_scope().unwrap();
    let revision = ui.revision;
    let workspace = ui.workspace.as_ref().unwrap().workspace_revision;
    ui.model.load_session_nav(scope.clone()).unwrap();
    assert!(ui.session_nav_cache(&scope).is_some());
    assert!(ui.session_nav_scope_current(&scope));
    assert_eq!(ui.revision, revision);
    assert_eq!(ui.workspace.as_ref().unwrap().workspace_revision, workspace);
    ui.show_faction_panel = true;
    assert!(!ui.session_nav_scope_current(&scope));
    ui.show_faction_panel = false;
    ui.show_public_card = true;
    assert!(!ui.session_nav_scope_current(&scope));
    ui.show_public_card = false;
    ui.directory_pane_epochs.borrow_mut().remove(&scope.mount.1);
    assert!(!ui.session_nav_scope_current(&scope));
    assert!(
        !ui.directory_pane_epochs
            .borrow()
            .contains_key(&scope.mount.1)
    );
    ui.load_session_nav(&scope);
    assert!(
        !ui.directory_pane_epochs
            .borrow()
            .contains_key(&scope.mount.1)
    );
    assert_eq!(ui.revision, revision);
    assert_eq!(ui.workspace.as_ref().unwrap().workspace_revision, workspace);
}

#[test]
fn story_directory_local_filter_scope_and_retired_mount_never_open_wrong_row() {
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic story directory");
    model.request_new().unwrap();
    model
        .create_story(RecordKind::Session, "Synthetic session".into())
        .unwrap();
    let id = model.campaign.as_ref().unwrap().sessions[0].id.clone();
    model
        .workspace_action(WorkspaceAction::Open {
            destination: Destination::Directory {
                directory: crate::workspace::DirectoryKind::Sessions,
            },
            pane_id: None,
        })
        .unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();
    ui.begin_directory_scroll_render();
    let w = ui.workspace.as_ref().unwrap();
    let pane = w.state.working.focused_pane;
    let tab = w.focused_tab().unwrap().clone();
    let scope = ui
        .story_scope(pane, &tab, story_browser::Kind::Sessions)
        .unwrap();
    let rev = ui.revision;
    let wr = scope.workspace_revision;
    ui.story_search_lens(&scope).replace_text("No match");
    assert!(!ui.story_scope_current(&scope, false));
    assert!(!ui.story_open(&scope, &id));
    let no_match = ui
        .story_scope(pane, &tab, story_browser::Kind::Sessions)
        .unwrap();
    assert!(
        ui.model
            .open_story_directory_record(no_match.clone(), id.clone())
            .is_err()
    );
    assert_eq!(ui.workspace.as_ref().unwrap().workspace_revision, wr);
    ui.story_search_lens(&no_match).replace_text("Synthetic");
    let current = ui
        .story_scope(pane, &tab, story_browser::Kind::Sessions)
        .unwrap();
    assert!(
        ui.model
            .open_story_directory_record(current.clone(), id.clone())
            .is_ok()
    );
    ui.sync_editors(false).unwrap();
    ui.begin_directory_scroll_render();
    assert_eq!(ui.revision, rev);
    assert_eq!(
        ui.model.focused_editor_target(),
        Some(EditorTarget::Session { id: id.clone() })
    );
    ui.story_search_lens(&current).replace_text("stale input");
    assert_eq!(
        ui.story_browser(story_browser::Kind::Sessions).search.text,
        "Synthetic"
    );
    assert!(ui.model.open_story_directory_record(current, id).is_err());
    assert_eq!(ui.revision, rev);
}

#[test]
fn story_directory_title_preedit_rejects_retained_resolved_toggle() {
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic thread directory");
    model.request_new().unwrap();
    model
        .create_story(RecordKind::Thread, "Synthetic thread".into())
        .unwrap();
    model
        .workspace_action(WorkspaceAction::Open {
            destination: Destination::Directory {
                directory: crate::workspace::DirectoryKind::Threads,
            },
            pane_id: None,
        })
        .unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_editors(false).unwrap();
    let mut rt = rune::Runtime::new(ui, crate::view, (1360., 1000.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    let w = rt.state.workspace.as_ref().unwrap();
    let pane = w.state.working.focused_pane;
    let tab = w.focused_tab().unwrap().clone();
    let scope = rt
        .state
        .story_scope(pane, &tab, story_browser::Kind::Threads)
        .unwrap();
    let (x, y) = rt.find("new-story-title").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    rt.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    settle_inventory(&mut rt);
    assert!(rt.state.new_story_title.is_composing());
    rt.state.story_toggle_resolved(&scope);
    assert!(
        !rt.state
            .story_browser(story_browser::Kind::Threads)
            .resolved_open
    );
    assert!(rt.state.new_story_title.is_composing());
    rt.ime(rune::Ime::Commit("確定".into()));
    settle_inventory(&mut rt);
    assert_eq!(rt.state.new_story_title.text, "確定");
    rt.state.story_toggle_resolved(&scope);
    assert!(
        rt.state
            .story_browser(story_browser::Kind::Threads)
            .resolved_open
    );
}

#[test]
fn ordinary_story_and_dossier_scroll_admission_is_focused_and_active() {
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic editor positions");
    model.request_new().unwrap();
    let mut ui = State::new();
    ui.starting = false;
    for kind in [
        RecordKind::Session,
        RecordKind::Thread,
        RecordKind::Location,
        RecordKind::Faction,
    ] {
        match kind {
            RecordKind::Session | RecordKind::Thread => {
                model.create_story(kind, "Synthetic notes".into()).unwrap()
            }
            RecordKind::Location => model
                .create_dossier(DossierKind::Location, "Synthetic place".into())
                .unwrap(),
            RecordKind::Faction => model
                .create_dossier(DossierKind::Faction, "Synthetic association".into())
                .unwrap(),
            _ => unreachable!(),
        }
        model.refresh_record_controls().unwrap();
        ui.model = model;
        ui.sync_editors(false).unwrap();
        ui.begin_directory_scroll_render();
        let w = ui.workspace.as_ref().unwrap();
        let tab = w.focused_tab().unwrap();
        let pane = w.state.working.focused_pane;
        assert!(ui.directory_scroll_view(pane, tab).is_some(), "{kind:?}");
        assert!(ui.directory_scroll_view(pane + 1000, tab).is_none());
        model = std::mem::replace(&mut ui.model, Model::empty());
    }
}

#[test]
fn comparison_artwork_actual_rune_camera_only_and_exact_workspace_readback() {
    use crate::workspace::{Action, Axis, DirectoryKind, Side};
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic decorative comparison");
    model.request_new().unwrap();
    let image = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==";
    let prepared: serde_json::Value = model
        .host()
        .unwrap()
        .call(
            "asset.prepareImage",
            serde_json::json!({"base64":image.split_once(',').unwrap().1}),
        )
        .unwrap();
    let revision = model.revision;
    let raw: serde_json::Value = model
        .host()
        .unwrap()
        .call(
            "map.create",
            serde_json::json!({
                "expectedRevision":revision,"name":"Decorative artwork","kind":"City",
                "image":{"type":"img","url":prepared["dataUrl"]},"width":4,"height":4,
                "locationIds":[],"pins":[],"party":null
            }),
        )
        .unwrap();
    let map_id = raw["map"]["id"].as_str().unwrap().to_owned();
    let snapshot = model.host().unwrap().inspect().unwrap();
    model.accept_snapshot(snapshot, false);
    model.refresh_maps().unwrap();
    model
        .workspace_action(Action::Open {
            destination: Destination::Record {
                record_kind: RecordKind::Map,
                record_id: map_id,
            },
            pane_id: None,
        })
        .unwrap();
    let tab = model
        .workspace
        .as_ref()
        .unwrap()
        .focused_tab()
        .unwrap()
        .clone();
    let root = model.workspace.as_ref().unwrap().state.working.focused_pane;
    let mut remembered = tab.position.clone();
    remembered.scroll_x = 17.;
    remembered.scroll_y = 39.;
    remembered.filter = "opaque kept preference".into();
    model
        .workspace_action(Action::SetPosition {
            tab_id: tab.id,
            position: remembered.clone(),
        })
        .unwrap();
    model
        .workspace_action(Action::Open {
            destination: Destination::Directory {
                directory: DirectoryKind::Characters,
            },
            pane_id: None,
        })
        .unwrap();
    let focused = model.workspace.as_ref().unwrap().focused_tab().unwrap().id;
    model
        .workspace_action(Action::Split {
            tab_id: tab.id,
            target_pane_id: root,
            axis: Axis::Horizontal,
            side: Side::After,
        })
        .unwrap();
    let pane = model.workspace.as_ref().unwrap().state.working.focused_pane;
    model
        .workspace_action(Action::Focus { tab_id: focused })
        .unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    let tab = ui
        .workspace
        .as_ref()
        .unwrap()
        .state
        .working
        .tree
        .active_tab(pane)
        .unwrap()
        .clone();
    assert!(!ui.comparison_image_available(pane, &tab));
    let wanted = ui.model.comparison_scopes(ui.generation);
    let rev = ui.workspace.as_ref().unwrap().workspace_revision;
    ui.visible_records
        .refresh(ui.model.host().unwrap(), wanted, rev)
        .unwrap();
    assert!(ui.comparison_image_available(pane, &tab));
    assert!(ui.directory_scroll_view(pane, &tab).is_none());
    fn view(state: &State, _: &mut rune::Cx<State>) -> rune::El {
        state.begin_directory_scroll_render();
        let w = state.workspace.as_ref().unwrap();
        let p = state.model.comparison_scopes(state.generation)[0].pane;
        let tab = w.state.working.tree.active_tab(p).unwrap();
        rune::col()
            .w_full()
            .h_full()
            .child(state.visible_record_view(p, tab).unwrap_or_else(rune::el))
    }
    let mut rt = rune::Runtime::new(ui, view, (680., 500.), rune::Env::new(true, 1.));
    for _ in 0..30 {
        rt.frame(1. / 60.);
    }
    let scope = rt
        .state
        .directory_observer_scope
        .borrow()
        .get(&pane)
        .unwrap()
        .clone();
    let key = format!(
        "comparison-image-{}-{}-{}-{}-{}-{}-{}-{}",
        scope.host_generation,
        scope.mode_generation,
        scope.mount_epoch,
        scope.pane_epoch,
        scope.layout_id,
        scope.pane_id,
        scope.tab_id,
        scope.campaign_revision
    );
    let (x, y) = rt.find(&key).unwrap();
    assert!(rt.find(&format!("{key}-pixels")).is_some());
    assert!(rt.state.directory_scroll.borrow().is_empty());
    // Real middle click without movement does not stage a position.
    rt.button_down(x, y, rune::PointerButton::Middle);
    rt.button_up(x, y, rune::PointerButton::Middle);
    rt.frame(1. / 60.);
    assert!(rt.state.directory_scroll.borrow().is_empty());
    rt.wheel_event(rune::WheelEvent::new(0., 120.).at(x, y));
    for _ in 0..10 {
        rt.frame(1. / 60.);
    }
    let zoom = rt
        .state
        .directory_scroll
        .borrow()
        .get(&pane)
        .unwrap()
        .desired
        .camera()
        .unwrap();
    assert!(zoom.zoom > 1.);
    rt.button_down(x, y, rune::PointerButton::Middle);
    rt.pointer_move(x + 40., y + 25.);
    for _ in 0..3 {
        rt.frame(1. / 60.);
    }
    rt.button_up(x + 40., y + 25., rune::PointerButton::Middle);
    for _ in 0..8 {
        rt.frame(1. / 60.);
    }
    let sent = rt
        .state
        .directory_scroll
        .borrow_mut()
        .remove(&pane)
        .unwrap();
    let camera = sent.desired.camera().unwrap();
    assert_ne!(camera.x, zoom.x);
    assert_eq!(camera.zoom, zoom.zoom);
    let prior = rt.state.workspace.as_ref().unwrap().clone();
    let guard = rt.state.guard();
    let ack = sent.apply(&prior, rt.state.model.host().unwrap()).unwrap();
    let mut outcome = Model::empty();
    outcome.workspace = Some(ack);
    rt.state.adopt_directory_checkpoint(
        sent,
        crate::host_worker::Ticket { id: 1, guard },
        success_outcome(outcome),
    );
    let after = rt.state.workspace.as_ref().unwrap();
    let next = after.state.working.tree.active_tab(pane).unwrap();
    remembered.camera = Some(camera);
    assert_eq!(next.position, remembered);
    assert_eq!(after.state.working.focused_pane, root);
    assert_eq!(after.focused_tab().unwrap().id, focused);
    rt.invalidate();
    for _ in 0..8 {
        rt.frame(1. / 60.);
    }
    assert!(rt.state.directory_scroll.borrow().is_empty());
    assert!(!rt.state.comparison_image_exact(&scope));
    rt.state.visible_records.clear();
    rt.invalidate();
    rt.frame(1. / 60.);
    assert!(rt.state.directory_scroll.borrow().is_empty());
    assert!(!rt.state.comparison_image_available(pane, &tab));
}

#[test]
fn comparison_scroll_requires_exact_cache_and_effective_visual_motion() {
    use crate::workspace::{Action, Axis, DirectoryKind, Side};
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic comparison scroll");
    model.request_new().unwrap();
    model
        .create_story(RecordKind::Session, "Synthetic session".into())
        .unwrap();
    let tab = model
        .workspace
        .as_ref()
        .unwrap()
        .focused_tab()
        .unwrap()
        .clone();
    let focus = model.workspace.as_ref().unwrap().state.working.focused_pane;
    let mut remembered = tab.position.clone();
    remembered.scroll_x = 17.;
    remembered.scroll_y = 10_000.;
    remembered.filter = "retained preference".into();
    model
        .workspace_action(Action::SetPosition {
            tab_id: tab.id,
            position: remembered.clone(),
        })
        .unwrap();
    model
        .workspace_action(Action::Open {
            destination: Destination::Directory {
                directory: DirectoryKind::Characters,
            },
            pane_id: None,
        })
        .unwrap();
    let focused_id = model.workspace.as_ref().unwrap().focused_tab().unwrap().id;
    model
        .workspace_action(Action::Split {
            tab_id: tab.id,
            target_pane_id: focus,
            axis: Axis::Horizontal,
            side: Side::After,
        })
        .unwrap();
    let pane = model.workspace.as_ref().unwrap().state.working.focused_pane;
    model
        .workspace_action(Action::Focus { tab_id: focused_id })
        .unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.begin_directory_scroll_render();
    let tab = ui
        .workspace
        .as_ref()
        .unwrap()
        .state
        .working
        .tree
        .active_tab(pane)
        .unwrap()
        .clone();
    assert!(
        ui.directory_scroll_view(pane, &tab).is_none(),
        "Unavailable comparison must not mount preference observer"
    );
    let wanted = ui.model.comparison_scopes(ui.generation);
    assert_eq!(wanted.len(), 1);
    let rev = ui.workspace.as_ref().unwrap().workspace_revision;
    ui.visible_records
        .refresh(ui.model.host().unwrap(), wanted, rev)
        .unwrap();
    ui.begin_directory_scroll_render();
    let (scope, key, x, y) = ui.directory_scroll_view(pane, &tab).unwrap();
    assert!(!scope.focused);
    assert_eq!((x, y), (17., 10_000.));
    let observe = ui.directory_scroll_observer(scope.clone());
    let mut pos = rune::ScrollPos::default();
    pos.viewport = [400., 500.];
    pos.max = [0., 150.];
    pos.offset = [0., 150.];
    // Restore is locally clamped, yet neither it nor a no-movement
    // direct edge event is authorized to replace remembered y10000.
    for source in [
        rune::ScrollSource::None,
        rune::ScrollSource::Programmatic,
        rune::ScrollSource::EdgeReturn,
        rune::ScrollSource::Direct,
        rune::ScrollSource::Momentum,
    ] {
        pos.source = source;
        observe(pos);
        assert!(ui.directory_scroll.borrow().is_empty());
    }
    assert_eq!(tab.position, remembered);
    pos.source = rune::ScrollSource::Direct;
    pos.offset[1] = 149.8;
    observe(pos);
    assert!(ui.directory_scroll.borrow().is_empty());
    pos.offset[1] = 149.;
    observe(pos);
    assert_eq!(
        ui.directory_scroll
            .borrow()
            .get(&pane)
            .unwrap()
            .desired
            .scroll()
            .unwrap()
            .1,
        149.
    );
    ui.directory_scroll.borrow_mut().clear();
    // Content geometry change is not meaningful movement even if
    // the toolkit attributes the callback to a direct gesture.
    pos.max[1] = 200.;
    pos.offset[1] = 200.;
    observe(pos);
    assert!(ui.directory_scroll.borrow().is_empty());
    pos.offset[1] = 190.;
    observe(pos);
    let sent = ui.directory_scroll.borrow_mut().remove(&pane).unwrap();
    assert_eq!(sent.desired.scroll().unwrap(), (17., 190.));
    let prior = ui.workspace.as_ref().unwrap().clone();
    let guard = ui.guard();
    let ack = sent.apply(&prior, ui.model.host().unwrap()).unwrap();
    let mut outcome = Model::empty();
    outcome.workspace = Some(ack);
    ui.adopt_directory_checkpoint(
        sent,
        crate::host_worker::Ticket { id: 1, guard },
        success_outcome(outcome),
    );
    assert_eq!(
        ui.workspace.as_ref().unwrap().state.working.focused_pane,
        focus
    );
    let tab = ui
        .workspace
        .as_ref()
        .unwrap()
        .state
        .working
        .tree
        .active_tab(pane)
        .unwrap()
        .clone();
    remembered.scroll_y = 190.;
    assert_eq!(tab.position, remembered);
    // Same accepted immutable cache, new workspace revision, same visual mount.
    pos.offset[1] = 180.;
    observe(pos);
    assert!(ui.directory_scroll.borrow().is_empty());
    ui.begin_directory_scroll_render();
    let (fresh, stable, _, _) = ui.directory_scroll_view(pane, &tab).unwrap();
    assert_ne!(fresh, scope);
    assert_eq!(stable, key);
    let current = ui.directory_scroll_observer(fresh);
    pos.offset[1] = 190.;
    current(pos);
    assert!(ui.directory_scroll.borrow().is_empty());
    ui.visible_records.clear();
    ui.begin_directory_scroll_render();
    assert!(ui.directory_scroll_view(pane, &tab).is_none());
    pos.offset[1] = 160.;
    current(pos);
    assert!(ui.directory_scroll.borrow().is_empty());
    assert!(!ui.comparison_scroll_visual.borrow().contains_key(&pane));
}

#[test]
fn independent_nonfocused_directory_scrolls_rebase_only_verified_position() {
    use crate::workspace::{Action, Axis, DirectoryKind, Side};
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic independent directory positions");
    model.request_new().unwrap();
    let mut tabs = vec![];
    for directory in [
        DirectoryKind::Threads,
        DirectoryKind::Characters,
        DirectoryKind::Sessions,
    ] {
        model
            .workspace_action(Action::Open {
                destination: Destination::Directory { directory },
                pane_id: None,
            })
            .unwrap();
        tabs.push(model.workspace.as_ref().unwrap().focused_tab().unwrap().id);
    }
    let focus_pane = model.workspace.as_ref().unwrap().state.working.focused_pane;
    model
        .workspace_action(Action::Split {
            tab_id: tabs[2],
            target_pane_id: focus_pane,
            axis: Axis::Horizontal,
            side: Side::After,
        })
        .unwrap();
    let session_pane = model.workspace.as_ref().unwrap().state.working.focused_pane;
    model
        .workspace_action(Action::Split {
            tab_id: tabs[1],
            target_pane_id: session_pane,
            axis: Axis::Vertical,
            side: Side::After,
        })
        .unwrap();
    let character_pane = model.workspace.as_ref().unwrap().state.working.focused_pane;
    model
        .workspace_action(Action::Focus { tab_id: tabs[0] })
        .unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.begin_directory_scroll_render();
    let w = ui.workspace.as_ref().unwrap();
    let st = w
        .state
        .working
        .tree
        .active_tab(session_pane)
        .unwrap()
        .clone();
    let ct = w
        .state
        .working
        .tree
        .active_tab(character_pane)
        .unwrap()
        .clone();
    let (ss, sk, _, _) = ui.directory_scroll_view(session_pane, &st).unwrap();
    let (cs, ck, _, _) = ui.directory_scroll_view(character_pane, &ct).unwrap();
    assert!(!ss.focused && !cs.focused && sk != ck);
    let sobs = ui.directory_scroll_observer(ss.clone());
    let cobs = ui.directory_scroll_observer(cs.clone());
    let mut pos = rune::ScrollPos::default();
    pos.source = rune::ScrollSource::Direct;
    pos.max = [900., 900.];
    pos.offset = [120., 240.];
    sobs(pos);
    pos.offset = [360., 480.];
    cobs(pos);
    assert_eq!(ui.directory_scroll.borrow().len(), 2);
    let sent = ui
        .directory_scroll
        .borrow_mut()
        .remove(&session_pane)
        .unwrap();
    let prior = ui.workspace.as_ref().unwrap().clone();
    let guard = ui.guard();
    let ack = sent.apply(&prior, ui.model.host().unwrap()).unwrap();
    let mut result = Model::empty();
    result.workspace = Some(ack);
    ui.adopt_directory_checkpoint(
        sent,
        crate::host_worker::Ticket { id: 1, guard },
        success_outcome(result),
    );
    assert_eq!(
        ui.workspace.as_ref().unwrap().state.working.focused_pane,
        focus_pane
    );
    let rebased = ui
        .directory_scroll
        .borrow()
        .get(&character_pane)
        .unwrap()
        .clone();
    assert_eq!(
        rebased.scope.workspace_revision,
        prior.workspace_revision + 1
    );
    assert_eq!(rebased.desired.scroll().unwrap(), (360., 480.));
    pos.offset = [999., 999.];
    cobs(pos);
    assert_eq!(
        ui.directory_scroll
            .borrow()
            .get(&character_pane)
            .unwrap()
            .desired
            .scroll()
            .unwrap()
            .0,
        360.
    );
    ui.begin_directory_scroll_render();
    let (fresh, stable, x, y) = ui.directory_scroll_view(character_pane, &ct).unwrap();
    assert_eq!((stable, x, y), (ck.clone(), 360., 480.));
    assert_eq!(fresh, rebased.scope);
    let observe = ui.directory_scroll_observer(fresh);
    pos.offset = [400., 500.];
    observe(pos);
    let sent = ui
        .directory_scroll
        .borrow_mut()
        .remove(&character_pane)
        .unwrap();
    let prior = ui.workspace.as_ref().unwrap().clone();
    let guard = ui.guard();
    let ack = sent.apply(&prior, ui.model.host().unwrap()).unwrap();
    let mut result = Model::empty();
    result.workspace = Some(ack);
    ui.adopt_directory_checkpoint(
        sent,
        crate::host_worker::Ticket { id: 2, guard },
        success_outcome(result),
    );
    let w = ui.workspace.as_ref().unwrap();
    assert_eq!(w.state.working.focused_pane, focus_pane);
    let st = w.state.working.tree.active_tab(session_pane).unwrap();
    let ct = w.state.working.tree.active_tab(character_pane).unwrap();
    assert_eq!((st.position.scroll_x, st.position.scroll_y), (120., 240.));
    assert_eq!((ct.position.scroll_x, ct.position.scroll_y), (400., 500.));
    assert!(ui.directory_scroll.borrow().is_empty());
    assert_eq!(w.workspace_revision, prior.workspace_revision + 1);
    let st = st.clone();
    let ct = ct.clone();
    ui.begin_directory_scroll_render();
    let (ss, _, _, _) = ui.directory_scroll_view(session_pane, &st).unwrap();
    let (cs, _, _, _) = ui.directory_scroll_view(character_pane, &ct).unwrap();
    let sobs = ui.directory_scroll_observer(ss);
    let cobs = ui.directory_scroll_observer(cs.clone());
    pos.offset = [130., 250.];
    sobs(pos);
    pos.offset = [420., 520.];
    cobs(pos);
    let sent = ui
        .directory_scroll
        .borrow_mut()
        .remove(&session_pane)
        .unwrap();
    let guard = ui.guard();
    let mut rejection = success_outcome(Model::empty());
    rejection.error = Some("Synthetic unchanged storage rejection".into());
    ui.adopt_directory_checkpoint(sent, crate::host_worker::Ticket { id: 3, guard }, rejection);
    assert_eq!(ui.directory_scroll.borrow().len(), 1);
    assert_eq!(
        ui.directory_scroll
            .borrow()
            .get(&character_pane)
            .unwrap()
            .scope,
        cs
    );
    sobs(pos);
    assert_eq!(ui.directory_scroll.borrow().len(), 1);
    ui.begin_directory_scroll_render();
    let (restored, stable, _, _) = ui.directory_scroll_view(character_pane, &ct).unwrap();
    assert_eq!(restored, cs);
    assert_eq!(stable, ck);
    // A direct contradictory model switch (without the UI's preflush)
    // must never send the stale queued ordinary directory to a catalog.
    ui.model
        .workspace_action(Action::Open {
            destination: Destination::Directory {
                directory: DirectoryKind::Items,
            },
            pane_id: Some(focus_pane),
        })
        .unwrap();
    assert!(ui.directory_scroll_view(character_pane, &ct).is_none());
    assert!(ui.submit_directory_checkpoint());
    assert!(ui.directory_scroll.borrow().is_empty());
    assert!(ui.model.status.contains("Stale directory scroll"));
}

#[test]
fn directory_scroll_exact_tab_scope_and_position_only_checkpoint() {
    use crate::workspace::{Action, Direction, DirectoryKind};
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic directory view");
    model.request_new().unwrap();
    model
        .workspace_action(Action::Open {
            destination: Destination::Directory {
                directory: DirectoryKind::Sessions,
            },
            pane_id: None,
        })
        .unwrap();
    let w = model.workspace.as_ref().unwrap();
    let tab = w.focused_tab().unwrap().clone();
    let pane_id = w.state.working.focused_pane;
    let mut position = tab.position.clone();
    position.filter = "retained private filter".into();
    position.selected_record_id = Some("retained-selection".into());
    model
        .workspace_action(Action::SetPosition {
            tab_id: tab.id,
            position: position.clone(),
        })
        .unwrap();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    let tab = ui
        .workspace
        .as_ref()
        .unwrap()
        .focused_tab()
        .unwrap()
        .clone();
    let (scope, _, x, y) = ui.directory_scroll_view(pane_id, &tab).unwrap();
    assert_eq!((x, y), (0., 0.));
    let stale = ui.directory_scroll_observer(scope.clone());
    ui.directory_mount_epoch
        .set(ui.directory_mount_epoch.get() + 1);
    ui.begin_directory_scroll_render();
    let (fresh_scope, _, _, _) = ui.directory_scroll_view(pane_id, &tab).unwrap();
    let fresh = ui.directory_scroll_observer(fresh_scope.clone());
    let mut event = rune::ScrollPos::default();
    event.source = rune::ScrollSource::Direct;
    event.offset = [12., 50.];
    event.max = [200., 500.];
    fresh(event);
    event.offset = [100., 300.];
    stale(event);
    assert_eq!(
        ui.directory_scroll.borrow().get(&pane_id).unwrap().scope,
        fresh_scope
    );
    assert_eq!(
        ui.directory_scroll
            .borrow()
            .get(&pane_id)
            .unwrap()
            .desired
            .scroll()
            .unwrap()
            .1,
        50.
    );
    assert!(!ui.directory_scope_current(&scope));
    ui.directory_scroll
        .borrow_mut()
        .get_mut(&pane_id)
        .unwrap()
        .scope = scope.clone();
    assert!(ui.submit_directory_checkpoint());
    assert!(ui.directory_scroll.borrow().is_empty());
    assert!(ui.model.status.contains("Stale directory scroll"));
    ui.directory_scroll.borrow_mut().clear();
    ui.mode_generation += 1;
    ui.directory_observer_scope.borrow_mut().clear();
    ui.shell_mode = shell::Mode::Presenter;
    fresh(event);
    assert!(ui.directory_scroll.borrow().is_empty());
    assert!(!ui.directory_scope_current(&fresh_scope));
    ui.shell_mode = shell::Mode::Gm;
    ui.mode_generation += 1;
    ui.begin_directory_scroll_render();
    let (fresh_scope, _, _, _) = ui.directory_scroll_view(pane_id, &tab).unwrap();
    let scope = fresh_scope;
    let (_, key, _, _) = ui.directory_scroll_view(pane_id, &tab).unwrap();
    let old_ws = ui.workspace.as_ref().unwrap().clone();
    let scroll = DirectoryScroll {
        scope: scope.clone(),
        desired: OrdinaryPosition::Scroll { x: 24., y: 360. },
        due: Instant::now(),
    };
    #[cfg(unix)]
    let raw_before: serde_json::Value = ui
        .model
        .host()
        .unwrap()
        .call("workspace.status", serde_json::json!({}))
        .unwrap();
    ui.model
        .checkpoint_directory_scroll(scroll.clone())
        .unwrap();
    #[cfg(unix)]
    {
        // A real accepted mutation followed by ordinary query rejection
        // must not be interpreted as an unchanged validation failure.
        let raw_ack: serde_json::Value = ui
            .model
            .host()
            .unwrap()
            .call("workspace.status", serde_json::json!({}))
            .unwrap();
        let script = format!(
            "IFS= read -r line; printf '%s\n' '{}'\nIFS= read -r line; printf '%s\n' '{}'\nIFS= read -r line; printf '%s\n' '{}'\n",
            serde_json::json!({"jsonrpc":"2.0","id":1,"result":raw_before}),
            serde_json::json!({"jsonrpc":"2.0","id":2,"result":raw_ack}),
            serde_json::json!({"jsonrpc":"2.0","id":3,"error":{"code":-32000,"message":"Synthetic independent read failure","data":{"code":"validation"}}})
        );
        let mut scripted = Client::scripted_test_host(&script);
        assert!(scroll.apply(&old_ws, &mut scripted).is_err());
        assert_eq!(
            scripted.take_unrecognized_ack().as_deref(),
            Some("workspace.apply position checkpoint readback")
        );
    }
    position.scroll_x = 24.;
    position.scroll_y = 360.;
    let after = ui.workspace.as_ref().unwrap().clone();
    assert_eq!(after.focused_tab().unwrap().position, position);
    assert_eq!(after.workspace_revision, old_ws.workspace_revision + 1);
    assert_eq!(after.can_go_back, old_ws.can_go_back);
    assert_eq!(after.can_go_forward, old_ws.can_go_forward);
    assert!(
        ui.model
            .checkpoint_directory_scroll(scroll.clone())
            .is_err()
    );
    let (_, next_key, x, y) = ui
        .directory_scroll_view(pane_id, after.focused_tab().unwrap())
        .unwrap();
    assert_eq!(key, next_key);
    assert_eq!((x, y), (24., 360.));
    ui.model
        .workspace_action(Action::Open {
            destination: Destination::Directory {
                directory: DirectoryKind::Characters,
            },
            pane_id: None,
        })
        .unwrap();
    assert!(scope.tab(&ui.model).is_none());
    assert!(ui.model.checkpoint_directory_scroll(scroll).is_err());
    ui.model
        .workspace_action(Action::Navigate {
            direction: Direction::Back,
            disposition: None,
        })
        .unwrap();
    assert_eq!(
        ui.workspace
            .as_ref()
            .unwrap()
            .focused_tab()
            .unwrap()
            .position,
        position
    );
}

#[test]
fn catalog_search_input_survives_unrelated_ack_and_scroll_preserves_confirmation() {
    use crate::workspace::{Action, DirectoryKind};
    let mut model = Model::connect();
    model.campaign_name = TextEdit::new("Synthetic catalog");
    model.request_new().unwrap();
    model
        .workspace_action(Action::Open {
            destination: Destination::Directory {
                directory: DirectoryKind::Items,
            },
            pane_id: None,
        })
        .unwrap();
    let w = model.workspace.as_ref().unwrap();
    let scope = model
        .catalog_scope(w.state.working.focused_pane, w.focused_tab().unwrap().id)
        .unwrap();
    model.pending_workspace = Some(Action::RevertLayout {});
    model.status = "Confirm revert".into();
    model
        .checkpoint_catalog_scroll(CatalogScroll {
            scope: scope.clone(),
            x: 12.,
            y: 32.,
            due: Instant::now(),
        })
        .unwrap();
    assert!(matches!(
        model.pending_workspace,
        Some(Action::RevertLayout {})
    ));
    assert_eq!(model.status, "Confirm revert");
    assert_eq!(scope.tab(&model).unwrap().position.scroll_y, 32.);
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.filter_scope = Some(scope.clone());
    ui.catalog_filter = TextEdit::new("unfinished filter");
    let guard = ui.guard();
    let model = ui.model.snapshot();
    ui.adopt(
        crate::host_worker::Ticket { id: 1, guard },
        success_outcome(model),
    );
    assert_eq!(ui.catalog_filter.text, "unfinished filter");
    assert_eq!(scope.tab(&ui.model).unwrap().position.filter, "");
    assert!(matches!(
        ui.model.pending_workspace,
        Some(Action::RevertLayout {})
    ));
}

#[test]
fn inventory_page_default_scope_composition_and_stale_input_retention() {
    let mut rt = rune::Runtime::new(
        inventory_editor_fixture(),
        inventory_test_view,
        (850., 900.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut rt);
    assert!(!rt.state.inventory_editing());
    assert!(rt.find("test-inventory-edit").is_some());
    assert!(rt.find("test-inventory-gold").is_none());
    let read_scope = rt.state.inventory_page_scope().unwrap();
    rt.state.begin_inventory_edit(&read_scope);
    rt.invalidate();
    settle_inventory(&mut rt);
    let scope = rt.state.inventory_page_scope().unwrap();
    assert_ne!(read_scope, scope);
    let (x, y) = rt.find("test-inventory-gold").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    rt.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    settle_inventory(&mut rt);
    assert!(rt.state.draft_dirty() && rt.state.candidate_editor().is_err());
    assert!(
        rt.state
            .retained_inventory_fields()
            .iter()
            .any(|(_, _, p)| p.as_deref() == Some("未確定"))
    );
    // Cancel explicitly discards the active composition and returns read.
    rt.state.cancel_inventory_edit(&scope);
    rt.invalidate();
    settle_inventory(&mut rt);
    assert!(!rt.state.inventory_editing() && !rt.state.draft_dirty());
    assert!(rt.find("test-inventory-gold").is_none());
    let next = rt.state.inventory_page_scope().unwrap();
    rt.state.begin_inventory_edit(&next);
    assert!(rt.state.inventory_editing());
    // An old exact scope cannot act on the new incarnation.
    rt.state.cancel_inventory_edit(&scope);
    assert!(rt.state.inventory_editing());
    rt.invalidate();
    settle_inventory(&mut rt);
    type_inventory(&mut rt, "5");
    assert!(rt.state.candidate_editor().unwrap().is_some());
    rt.state.model.pending = Some(PendingAction::Close);
    assert!(!rt.state.inventory_editing() && rt.state.candidate_editor().is_err());
    assert!(matches!(
        rt.state.candidate_editor_for_confirmation(true).unwrap(),
        Some(EditorSubmission::Inventory(_))
    ));
    rt.state.confirm_pending(Decision::Cancel);
    assert!(rt.state.inventory_editing() && rt.state.draft_dirty());
    rt.invalidate();
    settle_inventory(&mut rt);
    type_inventory(&mut rt, "x");
    rt.state.model.save_path = TextEdit::new("/tmp/synthetic-not-written.campaign");
    rt.state.model.pending = Some(PendingAction::Close);
    rt.state.confirm_pending(Decision::Save);
    assert!(
        rt.state.status.contains("Gold must be a whole number"),
        "{}",
        rt.state.status
    );
    assert!(rt.state.model.pending.is_some() && rt.state.draft_dirty());
}

#[test]
fn inventory_confirm_save_ack_can_finish_exact_old_owner_before_switch() {
    use serde_json::json;
    let mut rt = rune::Runtime::new(
        inventory_editor_fixture(),
        inventory_test_view,
        (850., 900.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut rt);
    type_inventory(&mut rt, "5");
    let ui = &mut rt.state;
    ui.model.pending = Some(PendingAction::Close);
    let submission = ui.candidate_editor_for_confirmation(true).unwrap().unwrap();
    let ack = EditorAck {
        first_saved_path: None,
        submission,
        accepted: AcceptedEditor {
            campaign_id: "campaign".into(),
            target: EditorTarget::Inventory,
            revision: 8,
            record: json!({"gold":75,"entries":[]}),
            item_fields: None,
            origin_inspection: None,
            places_inspection: None,
            public_card_inspection: None,
        },
    };
    let guard = ui.guard();
    let mut model = ui.model.snapshot();
    model.editor_ack = Some(ack);
    model.editor_record = None;
    model.campaign = None;
    model.workspace = None;
    model.pending = None;
    model.revision = 9;
    ui.adopt(
        crate::host_worker::Ticket { id: 1, guard },
        success_outcome(model),
    );
    assert!(ui.editor_conflict.is_none() && !ui.draft_dirty());
    assert!(ui.inventory_editor.campaign_id().is_none());
}

#[test]
fn editor_ack_is_adopted_even_when_followup_fails_and_stale_ack_requires_reconcile() {
    use serde_json::json;
    let mut rt = rune::Runtime::new(
        inventory_editor_fixture(),
        inventory_test_view,
        (850., 650.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut rt);
    type_inventory(&mut rt, "5");
    let ui = &mut rt.state;
    assert!(ui.dirty());
    assert!(ui.model.validate_save_target().is_err());
    let submission = ui.candidate_editor().unwrap().unwrap();
    let guard = ui.guard();
    let mut model = ui.model.snapshot();
    model.editor_ack = Some(EditorAck {
        first_saved_path: None,
        submission: submission.clone(),
        accepted: AcceptedEditor {
            campaign_id: "campaign".into(),
            target: EditorTarget::Inventory,
            revision: 8,
            record: json!({"gold":75,"entries":[]}),
            item_fields: None,
            origin_inspection: None,
            places_inspection: None,
            public_card_inspection: None,
        },
    });
    model.editor_record = Some(model.editor_ack.as_ref().unwrap().accepted.clone());
    model.revision = 8;
    model.campaign_dirty = true;
    let mut outcome = success_outcome(model);
    outcome.error = Some("Follow-up refresh failed after accepted mutation".into());
    ui.adopt(crate::host_worker::Ticket { id: 1, guard }, outcome);
    assert_eq!(ui.revision, 8);
    assert!(ui.campaign_dirty);
    assert!(!ui.external_dirty());
    assert!(ui.status.contains("Follow-up refresh failed"));
    rt.invalidate();
    settle_inventory(&mut rt);
    type_inventory(&mut rt, "6");
    let ui = &mut rt.state;
    let submission = ui.candidate_editor().unwrap().unwrap();
    let guard = ui.guard();
    let mut model = ui.model.snapshot();
    model.editor_ack = Some(EditorAck {
        first_saved_path: None,
        submission,
        accepted: AcceptedEditor {
            campaign_id: "campaign".into(),
            target: EditorTarget::Inventory,
            revision: 9,
            record: json!({"gold":0,"entries":[]}),
            item_fields: None,
            origin_inspection: None,
            places_inspection: None,
            public_card_inspection: None,
        },
    });
    ui.adopt(
        crate::host_worker::Ticket { id: 2, guard },
        success_outcome(model),
    );
    assert!(ui.external_dirty());
    assert!(ui.editor_conflict.is_some());
    assert!(ui.reconcile_required.is_some());
    ui.discard_external_draft();
    assert!(ui.can_reconcile());
}

#[test]
fn late_editor_input_after_close_submission_requires_new_discard_decision() {
    let mut rt = rune::Runtime::new(
        inventory_editor_fixture(),
        inventory_test_view,
        (850., 650.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut rt);
    type_inventory(&mut rt, "5");
    let guard = rt.state.guard();
    rt.state.submitted_editor_generation = rt.state.editor_generation;
    let mut model = rt.state.model.snapshot();
    model.editor_discarded = true;
    model.exit_ready = Some(true);
    // A retained IME/input callback can race an inert frame. Simulate it
    // using real Rune text input, not by changing the accepted model.
    type_inventory(&mut rt, "6");
    rt.state.adopt(
        crate::host_worker::Ticket { id: 1, guard },
        success_outcome(model),
    );
    assert!(rt.state.external_dirty());
    assert!(rt.state.model.exit_ready.is_none());
    assert!(matches!(
        rt.state.pending,
        Some(PendingAction::Exit { quit: true })
    ));
}

#[test]
fn unsupported_optional_faction_catalog_does_not_block_ordinary_npc_editor() {
    use serde_json::json;
    let mut ui = npc_editor_fixture();
    let mut record = ui.loaded_editor.clone().unwrap();
    record.record["presentation"]["factions"] = json!([]);
    let npc: NpcRecord = serde_json::from_value(record.record.clone()).unwrap();
    ui.model.selected = Some(npc.clone());
    ui.model.campaign.as_mut().unwrap().npcs[0] = npc;
    ui.model.campaign.as_mut().unwrap().factions = vec![
        serde_json::from_value(
            json!({"id":"future","name":"Future faction","structure":{"futureHierarchy":true}}),
        )
        .unwrap(),
    ];
    ui.model.editor_record = Some(record);
    ui.loaded_editor = None;
    ui.sync_editors(false).unwrap();
    assert!(ui.faction_panel.is_none());
    assert!(ui.editor_ready(&Destination::Record {
        record_kind: RecordKind::Npc,
        record_id: "npc-1".into()
    }));
    let scope = ui.npc_reference_scope().unwrap();
    ui.begin_npc_edit(&scope);
    ui.description.text.push_str(" ordinary draft");
    assert!(ui.candidate_editor().unwrap().is_some());
}
#[test]
fn canonical_faction_late_input_retains_draft_after_acknowledged_mutation() {
    use serde_json::json;
    for late in [false, true] {
        let mut ui = npc_editor_fixture();
        let mut record = ui.loaded_editor.clone().unwrap();
        record.record["presentation"]["factions"] =
            json!([{"targetId":" faction ","label":"Member"}]);
        let npc: NpcRecord = serde_json::from_value(record.record.clone()).unwrap();
        ui.model.selected = Some(npc.clone());
        ui.model.campaign.as_mut().unwrap().npcs[0] = npc;
        ui.model.campaign.as_mut().unwrap().factions = vec![crate::client::FactionRegistryEntry {
            id: " faction ".into(),
            name: "Guild".into(),
            structure: None,
        }];
        ui.model.editor_record = Some(record.clone());
        ui.loaded_editor = None;
        ui.sync_editors(false).unwrap();
        ui.toggle_faction_panel();
        assert!(ui.show_faction_panel);
        let g = ui.faction_guard().unwrap();
        let e = ui
            .faction_panel
            .as_ref()
            .unwrap()
            .event(&g, affiliations::Action::SelectFaction(" faction ".into()));
        ui.faction_event(e);
        let g = ui.faction_guard().unwrap();
        let e = ui.faction_panel.as_ref().unwrap().event(
            &g,
            affiliations::Action::Classify(affiliations::ClassificationChoice::Member),
        );
        ui.faction_event(e);
        let g = ui.faction_guard().unwrap();
        let e = ui
            .faction_panel
            .as_ref()
            .unwrap()
            .event(&g, affiliations::Action::ApplyAffiliation);
        ui.faction_input(&e, affiliations::Input::MemberRole).text = "submitted role".into();
        let g = ui.faction_guard().unwrap();
        let e = ui
            .faction_panel
            .as_ref()
            .unwrap()
            .event(&g, affiliations::Action::ApplyAffiliation);
        let Some(affiliations::Intent::Mutation(m)) = ui
            .faction_panel
            .as_mut()
            .unwrap()
            .activate(&e, &g, ui.faction_panel_catalog.as_ref().unwrap())
            .unwrap()
        else {
            panic!()
        };
        ui.faction_pending = Some(m.clone());
        ui.submitted_editor_generation = ui.editor_generation;
        let worker_guard = ui.guard();
        let mut model = ui.model.snapshot();
        model.revision = m.revision();
        model.campaign_dirty = true;
        let mut accepted = record;
        accepted.revision = m.revision();
        accepted.record = m.expected_record().clone();
        let npc: NpcRecord = serde_json::from_value(accepted.record.clone()).unwrap();
        model.selected = Some(npc.clone());
        model.campaign.as_mut().unwrap().npcs[0] = npc;
        model.editor_record = Some(accepted);
        model.faction_ack = Some(FactionAck::Mutation(
            m.clone(),
            json!({"revision":m.revision(),"npc":m.expected_record()}),
            true,
        ));
        if late {
            ui.faction_input(&e, affiliations::Input::MemberRole)
                .text
                .push_str(" late");
        } else {
            ui.editor_generation = ui.editor_generation.wrapping_add(1);
        }
        ui.adopt(
            crate::host_worker::Ticket {
                id: 1,
                guard: worker_guard,
            },
            success_outcome(model),
        );
        assert_eq!(ui.revision, m.revision());
        if !late {
            assert!(
                !ui.draft_dirty()
                    && ui.editor_conflict.is_none()
                    && ui.reconcile_required.is_none()
            );
            assert!(
                ui.status
                    .contains("Private canonical faction relationship updated"),
                "{}",
                ui.status
            );
            continue;
        }
        assert!(ui.reconcile_required.is_some());
        assert!(ui.editor_conflict.is_some());
        assert!(ui.faction_dirty());
        assert!(
            ui.faction_panel
                .as_ref()
                .unwrap()
                .retained_fields()
                .iter()
                .any(|(label, text, _)| *label == "Member role" && *text == "submitted role late")
        );
        assert!(ui.candidate_editor().is_err());
        ui.discard_external_draft();
        assert!(!ui.faction_dirty());
        ui.faction_input(&e, affiliations::Input::MemberRole).text = "detached late".into();
        assert!(ui.faction_dirty());
        assert_eq!(ui.retained_faction_input().0, "detached late");
    }
}

fn npc_editor_fixture() -> State {
    use serde_json::json;
    let mut ui = State::new();
    ui.starting = false;
    let npc:NpcRecord=serde_json::from_value(json!({
        "id":"npc-1","name":"Scout","presentation":{"playerDescription":"Public"},
        "notes":[{"type":"p","children":[{"text":"Secret","bold":true,"futureMark":{"keep":true}}]},{"type":"widget","children":[{"text":"Opaque"}]}]
    })).unwrap();
    ui.model.campaign = Some(CampaignOverview {
        id: "campaign".into(),
        name: "Synthetic".into(),
        statblock_field_set: None,
        npcs: vec![npc.clone()],
        locations: vec![],
        factions: vec![],
        record_lifecycle: Default::default(),
        sessions: vec![],
        threads: vec![],
        items: vec![],
        maps: vec![],
        creature_definitions: vec![],
        creature_instances: vec![],
        scenes: vec![],
    });
    ui.model.revision = 7;
    ui.model.description = TextEdit::new(npc.public_description());
    ui.model.selected = Some(npc.clone());
    ui.model.workspace=Some(serde_json::from_value(json!({
        "campaignId":"campaign","workspaceRevision":1,"persisted":true,"layoutDirty":false,"canGoBack":false,"canGoForward":false,
        "state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"}],"working":{"focusedPane":2,"sidebar":{"open":true,"width":240},
            "tree":{"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,"destination":{"kind":"record","recordKind":"npc","recordId":"npc-1"},"position":{}}]}}}
    })).unwrap());
    ui.model.editor_record = Some(AcceptedEditor {
        campaign_id: "campaign".into(),
        target: EditorTarget::Npc { id: "npc-1".into() },
        revision: 7,
        record: serde_json::to_value(npc).unwrap(),
        item_fields: None,
        origin_inspection: None,
        places_inspection: None,
        public_card_inspection: None,
    });
    ui.sync_editors(false).unwrap();
    let lifecycle_scope = ui.focused_record_scope().unwrap();
    ui.model.lifecycle_panel = Some(
        LifecyclePanel::new(
            lifecycle_scope.clone(),
            LifecycleRecordResponse {
                revision: lifecycle_scope.revision,
                record: crate::record_lifecycle_view::LifecycleSummary {
                    target: lifecycle_scope.target,
                    name: "Scout".into(),
                    name_truncated: false,
                    status: RecordStatus::Active,
                },
            },
        )
        .unwrap(),
    );
    ui.npc_edit_scope = ui.npc_reference_scope();
    ui
}

#[test]
fn recent_gm_tabs_are_private_scoped_and_missing_targets_are_not_admitted() {
    let mut ui = npc_editor_fixture();
    let recent = |tab_id, destination| {
        serde_json::from_value(serde_json::json!({
            "layoutId":1,"paneId":2,"tab":{"id":tab_id,"destination":destination,"position":{}}
        }))
        .unwrap()
    };
    ui.model.workspace.as_mut().unwrap().state.recently_closed = vec![
        recent(
            4,
            serde_json::json!({"kind":"directory","directory":"characters"}),
        ),
        recent(
            5,
            serde_json::json!({"kind":"record","recordKind":"npc","recordId":"missing"}),
        ),
        recent(
            6,
            serde_json::json!({"kind":"directory","directory":"puzzles"}),
        ),
    ];
    let scope = ui.recent_gm_tabs_scope().unwrap();
    ui.toggle_recent_gm_tabs(&scope);
    assert!(ui.recent_gm_tabs_open());
    assert!(ui.recent_gm_tab_available(1, 4));
    assert!(!ui.recent_gm_tab_available(1, 5));
    assert!(!ui.recent_gm_tab_available(1, 6));
    assert!(!ui.recent_gm_tab_available(2, 4));
    {
        let visits = &mut ui.model.workspace.as_mut().unwrap().state.recently_closed;
        visits.push(visits[0].clone());
    }
    assert!(!ui.recent_gm_tab_available(1, 4));
    assert!(
        ui.model
            .workspace
            .as_mut()
            .unwrap()
            .state
            .recently_closed
            .pop()
            .is_some()
    );
    assert!(ui.recent_gm_tab_available(1, 4));
    let old_menu = ui.recent_gm_tabs_scope().unwrap();
    ui.toggle_recent_gm_tabs(&old_menu);
    let closed_menu = ui.recent_gm_tabs_scope().unwrap();
    ui.toggle_recent_gm_tabs(&closed_menu);
    assert!(ui.recent_gm_tabs_open());
    ui.reopen_recent_gm_tab(&old_menu, 1, 4);
    assert!(
        ui.recent_gm_tabs_open(),
        "old menu click cannot reopen a tab"
    );
    ui.generation += 1;
    assert!(!ui.recent_gm_tabs_open());
    ui.toggle_recent_gm_tabs(&scope);
    ui.reopen_recent_gm_tab(&scope, 1, 4);
    assert!(!ui.recent_gm_tabs_open());
    assert!(ui.draft_transition.is_none());
    let current = ui.recent_gm_tabs_scope().unwrap();
    ui.toggle_recent_gm_tabs(&current);
    assert!(ui.recent_gm_tabs_open());
    ui.shell_mode = shell::Mode::Presenter;
    ui.mode_generation += 1;
    assert!(!ui.recent_gm_tabs_open());
    assert!(ui.recent_gm_tabs_scope().is_none());
    ui.reopen_recent_gm_tab(&current, 1, 4);
    assert!(ui.draft_transition.is_none());
}

#[test]
fn campaign_settings_exact_scope_read_only_and_dirty_priority() {
    let mut ui = npc_editor_fixture();
    ui.model.campaign.as_mut().unwrap().statblock_field_set =
        Some(crate::client::CampaignFieldSet {
            id: "future exact tag".into(),
            version: 42,
        });
    let mut rt = rune::Runtime::new(ui, crate::view, (1200., 900.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    let scope = rt.state.settings_scope().unwrap();
    rt.update(|s, tx| s.open_settings(Some(&scope), tx));
    settle_inventory(&mut rt);
    assert_eq!(rt.presented_focus_key(), Some("settings-close"));
    let (epoch, field) = rt.state.settings_view().unwrap();
    assert_eq!(field.unwrap().id, "future exact tag");
    assert_eq!(field.unwrap().version, 42);
    assert_eq!(
        field.unwrap().label(),
        "Unrecognized field set (preserved as imported)"
    );
    assert!(rt.state.palette_scope().is_some());
    assert!(!rt.state.palette_allowed() && !rt.state.shell_mode_allowed());
    assert!(rt.state.current_note_scopes().is_empty());
    assert!(
        rt.state
            .submit(Box::new(|_| Ok(())), false)
            .unwrap_err()
            .contains("Close campaign settings")
    );
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    settle_inventory(&mut rt);
    assert!(rt.state.settings_view().is_none());
    assert_eq!(rt.presented_focus_key(), Some("settings-open"));

    rt.update(|s, tx| s.open_settings(Some(&scope), tx));
    rt.update(|s, tx| s.close_settings(epoch, tx));
    assert!(rt.state.settings_view().is_some(), "old close is rejected");
    rt.state
        .model
        .campaign
        .as_mut()
        .unwrap()
        .statblock_field_set
        .as_mut()
        .unwrap()
        .version += 1;
    assert!(
        rt.state.settings_view().is_none(),
        "changed accepted field tag invalidates before rendering"
    );
    rt.state.settings = None;
    rt.state.generation += 1;
    rt.update(|s, tx| s.open_settings(Some(&scope), tx));
    assert!(
        rt.state.settings_view().is_none(),
        "stale host trigger is rejected"
    );
    rt.state.shell_mode = shell::Mode::Presenter;
    assert!(rt.state.settings_scope().is_none());
    rt.state.shell_mode = shell::Mode::Gm;
    rt.state
        .model
        .description
        .replace_text("private dirty description");
    assert!(rt.state.settings_scope().is_none());
    // Native exit must close the transient settings surface before normal policy.
    let mut ui = npc_editor_fixture();
    let scope = ui.settings_scope().unwrap();
    ui.settings = Some((
        1,
        scope,
        ui.campaign.as_ref().unwrap().statblock_field_set.clone(),
    ));
    assert!(!ui.request_exit(false));
    assert!(ui.settings.is_none());
}
#[test]
fn campaign_settings_field_identity_is_exact_not_inferred_from_npc() {
    let known = crate::client::CampaignFieldSet {
        id: "dnd-5.5e".into(),
        version: 1,
    };
    assert_eq!(known.label(), "D&D 5.5e");
    for (id, version) in [("dnd-5.5e", 2), ("DND-5.5e", 1), (" dnd-5.5e ", 1)] {
        let tag = crate::client::CampaignFieldSet {
            id: id.into(),
            version,
        };
        assert_ne!(tag.label(), known.label());
    }
}
#[test]
fn palette_ime_stale_controls_and_background_submission_are_isolated() {
    let mut rt = rune::Runtime::new(
        npc_editor_fixture(),
        crate::view,
        (1200., 900.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut rt);
    rt.update(|s, tx| s.open_palette(palette::Kind::Search, tx));
    settle_inventory(&mut rt);
    assert_eq!(rt.presented_focus_key(), Some("palette-input"));
    let epoch = rt.state.palette.as_ref().expect("palette open").epoch;
    let (x, y) = rt.find("palette-input").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    rt.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    settle_inventory(&mut rt);
    assert!(rt.state.palette.as_ref().unwrap().field.is_composing());
    rt.update(|s, tx| {
        s.palette_choose(epoch, "", palette::Choice::New, tx);
        s.close_palette(epoch, tx);
    });
    assert_eq!(
        rt.state.palette.as_ref().unwrap().kind,
        palette::Kind::Search
    );
    assert!(
        rt.state
            .submit(Box::new(|_| Ok(())), false)
            .unwrap_err()
            .contains("Close the command palette")
    );
    rt.ime(rune::Ime::Commit("確定".into()));
    settle_inventory(&mut rt);
    assert!(!rt.state.palette.as_ref().unwrap().field.is_composing());
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    settle_inventory(&mut rt);
    assert!(rt.state.palette.is_none());
    assert_eq!(rt.presented_focus_key(), Some("command-search-open"));
    rt.update(|s, tx| s.open_palette(palette::Kind::Layout, tx));
    settle_inventory(&mut rt);
    rt.state.palette_input(epoch).replace_text("late old query");
    assert_eq!(rt.state.palette.as_ref().unwrap().field.text, "");
    assert_eq!(rt.state.stale_palette_text.text, "late old query");
    rt.state
        .model
        .workspace
        .as_mut()
        .unwrap()
        .workspace_revision += 1;
    let current = rt.state.palette.as_ref().unwrap().epoch;
    rt.state
        .palette_input(current)
        .replace_text("stale revision");
    assert!(rt.state.palette.as_ref().unwrap().field.text.is_empty());
}
fn held_edit_test_setup(ui: &mut State) {
    ui.model.active_path = Some("/synthetic/heartbeat.campaign".into());
    ui.model.presenter=Some(serde_json::from_value(serde_json::json!({
        "campaignId":"campaign","presentationRevision":4,"status":"paused","checkpointPaused":true,"elapsedMs":100,
        "liveSelection":{"kind":"blank"},"nextSelection":{"kind":"blank"},
        "live":{"kind":"blank"},"next":{"kind":"blank"}
    })).unwrap());
    ui.sync_editors(false).unwrap();
}

fn mark_test_elapsed(ui: &mut State) -> crate::host_worker::Ticket {
    let ticket = ui.worker.as_ref().unwrap().outstanding().unwrap().clone();
    let now = Instant::now();
    ui.heartbeat.sync(
        Some((
            crate::presenter_heartbeat::Guard {
                host_generation: ui.generation,
                campaign_id: "campaign".into(),
                presentation_revision: 4,
            },
            100,
        )),
        now,
    );
    let attempt = ui.heartbeat.take_due(now + Duration::from_secs(5)).unwrap();
    ui.heartbeat_pending = Some(HeartbeatPending {
        ticket: ticket.clone(),
        attempt,
        path: ui.active_path.clone(),
        mode_generation: ui.mode_generation,
    });
    assert!(ui.elapsed_heartbeat_only());
    ticket
}

#[test]
fn heartbeat_and_recovery_keep_only_local_layout_name_input_interactive_in_rune() {
    for recovery in [false, true] {
        let mut ui = npc_editor_fixture();
        if !recovery {
            held_edit_test_setup(&mut ui);
        }
        let release = hold_test_worker(&mut ui);
        let ticket = if recovery {
            let ticket = ui.worker.as_ref().unwrap().outstanding().unwrap().clone();
            ui.auto_recovery_pending = Some(ticket.clone());
            ticket
        } else {
            mark_test_elapsed(&mut ui)
        };
        assert!(ui.workspace_toolbar_name_input_only());
        assert!(!ui.workspace_action_controls_enabled());

        let mut rt = rune::Runtime::new(ui, crate::view, (1500., 1000.), rune::Env::new(true, 1.));
        settle_inventory(&mut rt);
        assert!(
            rt.find("layout-name").is_some(),
            "local name input remains mounted"
        );
        assert!(
            rt.find("workspace-search").is_some(),
            "toolbar remains mounted"
        );
        assert!(!rt.state.workspace_action_controls_enabled());
        let (x, y) = rt.find("layout-name").expect("layout name input");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle_inventory(&mut rt);
        rt.paste("held-checkpoint-layout-name");
        settle_inventory(&mut rt);
        assert_eq!(rt.state.layout_name.text, "held-checkpoint-layout-name");
        assert_eq!(
            rt.state.worker.as_ref().unwrap().outstanding(),
            Some(&ticket)
        );
        assert!(rt.state.pending.is_none() && rt.state.pending_workspace.is_none());

        rt.state
            .request_workspace_action(crate::workspace::Action::SaveLayoutAs {
                name: "must-not-dispatch".into(),
            });
        assert_eq!(
            rt.state.worker.as_ref().unwrap().outstanding(),
            Some(&ticket)
        );
        assert!(rt.state.pending.is_none() && rt.state.pending_workspace.is_none());
        assert!(
            rt.state
                .model
                .status
                .contains("Background checkpoint in progress")
        );

        rt.state.heartbeat_pending = None;
        rt.state.auto_recovery_pending = None;
        release_test_worker(&mut rt.state, release);
    }
}

#[test]
fn workspace_action_controls_disable_without_inerting_local_editor_during_heartbeat() {
    let mut ui = npc_editor_fixture();
    held_edit_test_setup(&mut ui);
    assert!(ui.workspace_action_controls_enabled());
    assert!(!ui.workspace_input_blocked());

    let release = hold_test_worker(&mut ui);
    let ticket = mark_test_elapsed(&mut ui);
    assert!(ui.blocked() && ui.elapsed_heartbeat_only());
    assert!(
        !ui.workspace_action_controls_enabled(),
        "focus/close/move/reorder buttons must match request_workspace_action's rejection gate"
    );
    assert!(
        !ui.workspace_input_blocked(),
        "the workspace must stay mounted so local text remains editable"
    );
    assert!(ui.local_edit_entry_allowed());

    let scope = ui.npc_reference_scope().expect("accepted NPC input scope");
    ui.begin_npc_edit(&scope);
    assert!(ui.npc_editing());
    ui.npc_description_scoped_lens(&scope)
        .replace_text("PRIVATE local during passive heartbeat");
    assert_eq!(
        ui.model.description.text,
        "PRIVATE local during passive heartbeat"
    );
    assert_eq!(ui.worker.as_ref().unwrap().outstanding(), Some(&ticket));

    ui.heartbeat_pending = None;
    release_test_worker(&mut ui, release);
}

#[test]
fn workspace_action_rejection_during_exact_checkpoint_is_visible_without_dispatch() {
    use crate::workspace::Action;

    for recovery in [false, true] {
        let mut ui = npc_editor_fixture();
        if !recovery {
            held_edit_test_setup(&mut ui);
        }
        let release = hold_test_worker(&mut ui);
        let ticket = if recovery {
            let ticket = ui.worker.as_ref().unwrap().outstanding().unwrap().clone();
            ui.auto_recovery_pending = Some(ticket.clone());
            assert!(ui.lifecycle_recovery_input_only());
            ticket
        } else {
            mark_test_elapsed(&mut ui)
        };
        assert_eq!(
            ui.worker.as_ref().and_then(|worker| worker.outstanding()),
            Some(&ticket)
        );
        assert!(!ui.workspace_action_controls_enabled());
        let before_workspace = format!("{:?}", ui.model.workspace);
        let before_revision = ui.model.revision;
        assert!(ui.pending_workspace.is_none());

        ui.request_workspace_action(Action::SaveLayoutAs {
            name: "Synthetic saved layout".into(),
        });

        assert_eq!(
            format!("{:?}", ui.model.workspace),
            before_workspace,
            "rejected action must not change accepted workspace"
        );
        assert_eq!(ui.model.revision, before_revision);
        assert!(ui.pending_workspace.is_none());
        assert_eq!(
            ui.worker.as_ref().and_then(|worker| worker.outstanding()),
            Some(&ticket)
        );
        assert_eq!(
            ui.model.status,
            "Background checkpoint in progress; workspace action not sent. Try again when it completes."
        );
        ui.heartbeat_pending = None;
        ui.auto_recovery_pending = None;
        release_test_worker(&mut ui, release);
    }
}

#[test]
fn workspace_action_feedback_does_not_mask_pending_workspace_decision() {
    use crate::workspace::Action;

    let mut ui = npc_editor_fixture();
    held_edit_test_setup(&mut ui);
    let release = hold_test_worker(&mut ui);
    mark_test_elapsed(&mut ui);
    ui.pending_workspace = Some(Action::SaveLayout {});
    ui.model.status = "Resolve the existing workspace decision first.".into();
    ui.request_workspace_action(Action::SaveLayoutAs {
        name: "Synthetic saved layout".into(),
    });
    assert_eq!(
        ui.model.status,
        "Resolve the existing workspace decision first."
    );
    assert!(ui.pending_workspace.is_some());
    ui.heartbeat_pending = None;
    ui.pending_workspace = None;
    release_test_worker(&mut ui, release);
}

#[test]
fn rune_pending_workspace_cancel_remains_available_without_host_dispatch() {
    use crate::workspace::Action;

    let mut ui = npc_editor_fixture();
    ui.pending_workspace = Some(Action::SaveLayout {});
    ui.model.status = "Replace this named layout with the working arrangement?".into();
    assert!(ui.model.host.is_none(), "fixture has no host connection");
    let (wake, events) = std::sync::mpsc::channel();
    let mut worker = Worker::start(
        || Ok(()),
        |_, mut task: Task| {
            (task.operation)(&mut task.model).unwrap();
            Ok(success_outcome(task.model))
        },
        move || {
            let _ = wake.send(());
        },
    )
    .unwrap();
    events.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(worker.poll().unwrap(), Some(Event::Ready)));
    ui.worker = Some(worker);
    let before_workspace = format!("{:?}", ui.model.workspace);
    let before_revision = ui.model.revision;

    let mut rt = rune::Runtime::new(ui, crate::view, (1500., 1000.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    assert!(rt.find("layout-confirm-cancel").is_some());
    assert!(rt.accessibility_action(
        "layout-confirm-cancel",
        rune::accesskit::Action::Click,
        None,
    ));
    settle_inventory(&mut rt);
    assert!(rt.state.worker.as_ref().unwrap().outstanding().is_some());
    events.recv_timeout(Duration::from_secs(5)).unwrap();
    let worker = rt.state.worker.as_mut().unwrap();
    let Some(Event::Completed(receipt)) = worker.poll().unwrap() else {
        panic!("expected local workspace decision result")
    };
    rt.state.adopt(receipt.ticket, receipt.result.unwrap());
    assert!(rt.state.pending_workspace.is_none());
    assert_eq!(format!("{:?}", rt.state.model.workspace), before_workspace);
    assert_eq!(rt.state.model.revision, before_revision);
    assert!(
        rt.state.model.host.is_none(),
        "Keep editing did not contact a host"
    );
    assert_eq!(
        rt.state.model.status,
        "Layout operation canceled; working arrangement retained."
    );
    let worker = rt.state.worker.as_mut().unwrap();
    worker.shutdown();
    let deadline = Instant::now() + Duration::from_secs(5);
    while worker.try_join().is_none() {
        assert!(Instant::now() < deadline, "synthetic worker did not join");
        std::thread::yield_now();
    }
}

// Exercise actual composed Rune session controls rather than only testing the
// State predicate. The held worker is a synthetic exact recovery/heartbeat;
// the local note/editor mount remains present but its mode action does not.
fn seed_session_mode_lifecycle(ui: &mut State) {
    let scope = ui.focused_record_scope().unwrap();
    ui.model.lifecycle_panel = Some(
        LifecyclePanel::new(
            scope.clone(),
            LifecycleRecordResponse {
                revision: scope.revision,
                record: crate::record_lifecycle_view::LifecycleSummary {
                    target: scope.target,
                    name: "Market".into(),
                    name_truncated: false,
                    status: RecordStatus::Active,
                },
            },
        )
        .unwrap(),
    );
}

fn assert_session_mode_control_held_then_available(editing: bool, recovery: bool) {
    let mut ui = session_place_fixture();
    ui.toggle_session_places();
    if editing {
        ui.edit_session_mode();
    }
    if !recovery {
        held_edit_test_setup(&mut ui);
    }
    seed_session_mode_lifecycle(&mut ui);
    assert_eq!(ui.session_editor.editing(), editing);
    assert!(ui.session_mode_change_allowed());
    let key = if editing {
        "session-read"
    } else {
        "session-edit"
    };
    let release = hold_test_worker(&mut ui);
    let ticket = if recovery {
        let ticket = ui.worker.as_ref().unwrap().outstanding().unwrap().clone();
        ui.auto_recovery_pending = Some(ticket.clone());
        assert!(ui.lifecycle_recovery_input_only());
        ticket
    } else {
        mark_test_elapsed(&mut ui)
    };
    assert!(ui.blocked() && !ui.workspace_input_blocked());
    assert!(!ui.session_mode_change_allowed());
    let mut rt = rune::Runtime::new(ui, crate::view, (1500., 1900.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    assert!(rt.find(key).is_some(), "mode control remains visible");
    let node = rt
        .accessibility_tree()
        .nodes
        .into_iter()
        .find(|(_, n)| n.author_id() == Some(key))
        .unwrap()
        .1;
    assert!(node.is_disabled());
    assert!(!node.supports_action(rune::accesskit::Action::Click));
    assert!(!rt.accessibility_action(key, rune::accesskit::Action::Click, None));
    settle_inventory(&mut rt);
    assert_eq!(rt.state.session_editor.editing(), editing);
    assert_eq!(
        rt.state.worker.as_ref().unwrap().outstanding(),
        Some(&ticket)
    );
    rt.update(|s, tx| {
        s.heartbeat_pending = None;
        s.auto_recovery_pending = None;
        release_test_worker(s, release);
        tx.instant();
    });
    settle_inventory(&mut rt);
    assert!(rt.state.session_mode_change_allowed());
    let node = rt
        .accessibility_tree()
        .nodes
        .into_iter()
        .find(|(_, n)| n.author_id() == Some(key))
        .unwrap()
        .1;
    assert!(!node.is_disabled());
    assert!(node.supports_action(rune::accesskit::Action::Click));
    assert!(rt.accessibility_action(key, rune::accesskit::Action::Click, None));
    settle_inventory(&mut rt);
    assert_eq!(rt.state.session_editor.editing(), !editing);
}

#[test]
fn session_mode_read_affordance_matches_held_automatic_recovery_gate() {
    assert_session_mode_control_held_then_available(true, true);
}

#[test]
fn session_mode_edit_affordance_matches_held_automatic_recovery_gate() {
    assert_session_mode_control_held_then_available(false, true);
}

#[test]
fn session_mode_read_affordance_matches_held_heartbeat_gate() {
    assert_session_mode_control_held_then_available(true, false);
}

#[test]
fn session_mode_edit_affordance_matches_held_heartbeat_gate() {
    assert_session_mode_control_held_then_available(false, false);
}

#[test]
fn session_mode_gate_refuses_dirty_capture_and_stale_read_epoch() {
    let mut ui = session_place_fixture();
    ui.toggle_session_places();
    ui.session_editor.test_set_capture("unsubmitted");
    assert!(!ui.session_mode_change_allowed());
    ui.edit_session_mode();
    assert!(!ui.session_editor.editing());
    ui.discard_capture();
    ui.edit_session_mode();
    assert!(ui.session_mode_change_allowed() && ui.session_editor.editing());
    let old = ui.session_editor.mode_epoch().unwrap();
    ui.session_editor.discard();
    let current = ui.session_editor.mode_epoch().unwrap();
    assert_ne!(old, current);
    ui.read_session_mode_for_epoch(old);
    assert!(ui.session_editor.editing());
    ui.read_session_mode_for_epoch(current);
    assert!(!ui.session_editor.editing());
}

#[test]
fn session_mode_gate_refuses_dirty_metadata_without_discarding_it() {
    let mut ui = session_place_fixture();
    ui.toggle_session_places();
    ui.edit_session_mode();
    ui.session_editor
        .test_set_metadata("Local title", "not a number", "", false);
    let before = ui.session_editor.dirty_metadata_changes().unwrap();
    let epoch = ui.session_editor.mode_epoch().unwrap();
    assert!(!ui.session_mode_change_allowed());
    ui.read_session_mode_for_epoch(epoch);
    assert!(ui.session_editor.editing());
    assert_eq!(ui.session_editor.dirty_metadata_changes(), Some(before));
    assert_eq!(ui.session_editor.mode_epoch(), Some(epoch));
    assert_eq!(
        ui.model.status,
        "Apply or discard the current draft before changing session mode."
    );
}

#[test]
fn session_mode_gate_matches_queued_directory_position_checkpoint() {
    let mut ui = session_place_fixture();
    ui.toggle_session_places();
    seed_session_mode_lifecycle(&mut ui);
    ui.begin_directory_scroll_render();
    let w = ui.workspace.as_ref().unwrap();
    let pane = w.state.working.focused_pane;
    let tab = w.focused_tab().unwrap().clone();
    let (scope, _, _, _) = ui.directory_scroll_view(pane, &tab).unwrap();
    let mut event = rune::ScrollPos::default();
    event.offset = [0., 180.];
    event.max = [0., 600.];
    event.source = rune::ScrollSource::Direct;
    ui.directory_scroll_observer(scope)(event);
    assert!(!ui.directory_scroll.borrow().is_empty());
    assert!(!ui.session_mode_change_allowed());
    ui.edit_session_mode();
    assert!(!ui.session_editor.editing());
    assert_eq!(
        ui.model.status,
        "Wait for the view position checkpoint before changing editor mode."
    );
    ui.directory_scroll.borrow_mut().clear();
    assert!(ui.session_mode_change_allowed());
    ui.edit_session_mode();
    assert!(ui.session_editor.editing());
}

#[test]
fn automatic_recovery_only_keeps_lifecycle_text_input_mounted() {
    let mut ui = npc_editor_fixture();
    let release = hold_test_worker(&mut ui);
    let ticket = ui.worker.as_ref().unwrap().outstanding().unwrap().clone();
    assert!(ui.blocked() && !ui.lifecycle_recovery_input_only());
    ui.auto_recovery_pending = Some(ticket.clone());
    assert!(ui.blocked() && ui.lifecycle_recovery_input_only());
    ui.save_path
        .replace_text("/tmp/synthetic-keystroke.campaign");
    ui.auto_recovery_pending.as_mut().unwrap().id += 1;
    assert!(!ui.lifecycle_recovery_input_only());
    ui.auto_recovery_pending = Some(ticket);
    ui.stop_requested = true;
    assert!(!ui.lifecycle_recovery_input_only());
    ui.stop_requested = false;
    ui.auto_recovery_pending = None;
    release_test_worker(&mut ui, release);
}

#[test]
fn exact_elapsed_local_edit_entry_admits_no_authoritative_action() {
    let mut ui = inventory_editor_fixture();
    held_edit_test_setup(&mut ui);
    let scope = ui.inventory_page_scope().unwrap();
    let release = hold_test_worker(&mut ui);
    assert!(!ui.local_edit_entry_allowed());
    ui.begin_inventory_edit(&scope);
    assert!(!ui.inventory_editing());
    let ticket = mark_test_elapsed(&mut ui);
    assert!(ui.local_edit_entry_allowed() && ui.blocked());
    ui.stop_requested = true;
    ui.begin_inventory_edit(&scope);
    assert!(!ui.inventory_editing());
    ui.stop_requested = false;
    ui.show_keyboard_help = true;
    ui.begin_inventory_edit(&scope);
    assert!(!ui.inventory_editing());
    ui.show_keyboard_help = false;
    let mut stale = scope.clone();
    stale.editor_epoch += 1;
    ui.begin_inventory_edit(&stale);
    assert!(!ui.inventory_editing());
    ui.begin_inventory_edit(&scope);
    assert!(ui.inventory_editing());
    let accepted = ui.inventory_page_scope().unwrap();
    // Even the exact accepted local editor cannot Apply/Cancel/history
    // while the same authoritative worker is outstanding.
    ui.apply_inventory_edit(&accepted);
    ui.cancel_inventory_edit(&accepted);
    ui.inventory_history(&accepted, false);
    assert!(ui.inventory_editing());
    assert_eq!(ui.worker.as_ref().unwrap().outstanding(), Some(&ticket));
    ui.heartbeat_pending = None;
    release_test_worker(&mut ui, release);

    let mut ui = npc_editor_fixture();
    held_edit_test_setup(&mut ui);
    ui.npc_edit_scope = None;
    let scope = ui.npc_reference_scope().unwrap();
    let release = hold_test_worker(&mut ui);
    let ticket = mark_test_elapsed(&mut ui);
    ui.begin_npc_edit(&scope);
    assert!(ui.npc_editing());
    ui.npc_description_scoped_lens(&scope)
        .replace_text("PRIVATE local during checkpoint");
    assert!(ui.draft_dirty());
    assert!(!ui.local_edit_entry_allowed());
    ui.apply_npc_edit(&scope);
    assert_eq!(ui.worker.as_ref().unwrap().outstanding(), Some(&ticket));
    assert_eq!(ui.model.description.text, "PRIVATE local during checkpoint");
    // Passive local Cancel has exact owner admission, never sends a new
    // task, and cannot be borrowed by a stale ticket or sticky Stop.
    let mut stale = scope.clone();
    stale.npc_epoch += 1;
    ui.cancel_npc_edit(&stale);
    assert!(ui.draft_dirty());
    ui.stop_requested = true;
    ui.cancel_npc_edit(&scope);
    assert!(ui.draft_dirty());
    ui.stop_requested = false;
    ui.heartbeat_pending.as_mut().unwrap().ticket.id += 1;
    ui.cancel_npc_edit(&scope);
    assert!(ui.draft_dirty());
    ui.heartbeat_pending.as_mut().unwrap().ticket.id -= 1;
    assert!(ui.npc_cancel_allowed());
    ui.discard_external_draft();
    assert!(ui.draft_dirty(), "generic discard must remain blocked");
    ui.cancel_npc_edit(&scope);
    assert!(!ui.draft_dirty() && !ui.npc_editing());
    assert_eq!(ui.worker.as_ref().unwrap().outstanding(), Some(&ticket));
    ui.heartbeat_pending = None;
    release_test_worker(&mut ui, release);
}

#[test]
fn exact_elapsed_dirty_layout_choice_is_local_prompt_only() {
    let mut ui = npc_editor_fixture();
    held_edit_test_setup(&mut ui);
    let w = ui.model.workspace.as_mut().unwrap();
    w.layout_dirty = true;
    w.state
        .layouts
        .push(serde_json::from_value(serde_json::json!({"id": 4, "name": "Alternate"})).unwrap());
    let mut rt = rune::Runtime::new(ui, crate::view, (1200., 900.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    rt.update(|s, tx| s.open_palette(palette::Kind::Layout, tx));
    settle_inventory(&mut rt);
    let epoch = rt.state.palette.as_ref().unwrap().epoch;
    rt.state.palette_input(epoch).replace_text("Alternate");
    rt.update(|_, _| {});
    settle_inventory(&mut rt);
    let release = hold_test_worker(&mut rt.state);
    assert!(
        !rt.state
            .palette_choice_allowed(epoch, &palette::Choice::Layout(4))
    );
    let ticket = mark_test_elapsed(&mut rt.state);
    assert!(
        rt.state
            .palette_choice_allowed(epoch, &palette::Choice::Layout(4))
    );
    assert!(
        !rt.state
            .palette_choice_allowed(epoch, &palette::Choice::Layout(1))
    );
    assert!(
        !rt.state
            .palette_choice_allowed(epoch, &palette::Choice::Manage)
    );
    rt.state.model.workspace.as_mut().unwrap().layout_dirty = false;
    assert!(
        !rt.state
            .palette_choice_allowed(epoch, &palette::Choice::Layout(4))
    );
    rt.state.model.workspace.as_mut().unwrap().layout_dirty = true;
    rt.state.stop_requested = true;
    assert!(
        !rt.state
            .palette_choice_allowed(epoch, &palette::Choice::Layout(4))
    );
    rt.state.stop_requested = false;
    rt.update(|s, tx| s.palette_choose(epoch, "wrong filter", palette::Choice::Layout(4), tx));
    assert!(rt.state.palette.as_ref().unwrap().confirm.is_none());
    rt.state.heartbeat_pending.as_mut().unwrap().ticket.id += 1;
    assert!(
        !rt.state
            .palette_choice_allowed(epoch, &palette::Choice::Layout(4))
    );
    rt.state.heartbeat_pending.as_mut().unwrap().ticket.id -= 1;
    rt.update(|_, _| {});
    settle_inventory(&mut rt);
    rt.key(rune::KeyEvent {
        key: rune::Key::Enter,
        mods: rune::Mods::default(),
    });
    settle_inventory(&mut rt);
    let p = rt.state.palette.as_ref().unwrap();
    assert!(p.confirm.as_ref().is_some_and(|c| matches!(
        c.action,
        WorkspaceAction::SwitchLayout {
            layout_id: 4,
            disposition: None
        }
    )));
    let confirm_epoch = p.epoch;
    rt.update(|s, tx| s.palette_confirm(confirm_epoch, Disposition::Save, tx));
    assert!(rt.state.palette.as_ref().unwrap().confirm.is_some());
    assert_eq!(
        rt.state.worker.as_ref().unwrap().outstanding(),
        Some(&ticket)
    );
    rt.update(|s, tx| s.palette_confirm(confirm_epoch, Disposition::KeepEditing, tx));
    assert!(rt.state.palette.as_ref().unwrap().confirm.is_none());
    rt.state.heartbeat_pending = None;
    release_test_worker(&mut rt.state, release);
}

#[test]
fn palette_trigger_retains_focus_during_exact_elapsed_worker_without_admitting_commands() {
    use serde_json::json;
    let mut ui = npc_editor_fixture();
    ui.model.active_path = Some("/synthetic/heartbeat.campaign".into());
    ui.model.presenter=Some(serde_json::from_value(json!({
        "campaignId":"campaign","presentationRevision":4,"status":"paused","checkpointPaused":true,"elapsedMs":100,
        "liveSelection":{"kind":"blank"},"nextSelection":{"kind":"blank"},
        "live":{"kind":"blank"},"next":{"kind":"blank"}
    })).unwrap());
    let mut rt = rune::Runtime::new(ui, crate::view, (1200., 900.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    rt.update(|s, tx| s.open_palette(palette::Kind::Search, tx));
    settle_inventory(&mut rt);
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    settle_inventory(&mut rt);
    assert_eq!(rt.presented_focus_key(), Some("command-search-open"));

    let release = hold_test_worker(&mut rt.state);
    assert!(
        !rt.state.palette_allowed(),
        "ordinary serial worker is still blocking"
    );
    let ticket = rt
        .state
        .worker
        .as_ref()
        .unwrap()
        .outstanding()
        .unwrap()
        .clone();
    let now = Instant::now();
    rt.state.heartbeat.sync(
        Some((
            crate::presenter_heartbeat::Guard {
                host_generation: rt.state.generation,
                campaign_id: "campaign".into(),
                presentation_revision: 4,
            },
            100,
        )),
        now,
    );
    let attempt = rt
        .state
        .heartbeat
        .take_due(now + Duration::from_secs(5))
        .unwrap();
    rt.state.heartbeat_pending = Some(HeartbeatPending {
        ticket: ticket.clone(),
        attempt,
        path: rt.state.active_path.clone(),
        mode_generation: rt.state.mode_generation,
    });
    // Force actual Rune re-render while worker stays outstanding.
    rt.update(|_, _| {});
    settle_inventory(&mut rt);
    assert!(rt.state.blocked() && rt.state.elapsed_heartbeat_only());
    assert!(rt.state.palette_allowed());
    assert_eq!(rt.presented_focus_key(), Some("command-search-open"));
    for _ in 0..30 {
        rt.frame(1. / 60.);
        assert_eq!(rt.presented_focus_key(), Some("command-search-open"));
    }
    // Exact elapsed-only exception cannot be borrowed by a stale ticket,
    // stale scope, modal, dirty record, uncertainty or Stop.
    rt.state.heartbeat_pending.as_mut().unwrap().ticket.id += 1;
    assert!(!rt.state.palette_allowed());
    rt.state.heartbeat_pending.as_mut().unwrap().ticket.id -= 1;
    rt.state.model.active_path = Some("/synthetic/other.campaign".into());
    assert!(!rt.state.palette_allowed());
    rt.state.model.active_path = Some("/synthetic/heartbeat.campaign".into());
    rt.state.mode_generation += 1;
    assert!(!rt.state.palette_allowed());
    rt.state.mode_generation -= 1;
    rt.state
        .model
        .workspace
        .as_mut()
        .unwrap()
        .workspace_revision += 1;
    assert!(!rt.state.palette_allowed());
    rt.state
        .model
        .workspace
        .as_mut()
        .unwrap()
        .workspace_revision -= 1;
    rt.state
        .model
        .presenter
        .as_mut()
        .unwrap()
        .presentation_revision += 1;
    assert!(!rt.state.palette_allowed());
    rt.state
        .model
        .presenter
        .as_mut()
        .unwrap()
        .presentation_revision -= 1;
    rt.state.stop_requested = true;
    assert!(!rt.state.palette_allowed());
    rt.state.stop_requested = false;
    rt.state.reconcile_required = Some("Synthetic uncertainty".into());
    assert!(!rt.state.palette_allowed());
    rt.state.reconcile_required = None;
    rt.state.show_recovery = true;
    assert!(!rt.state.palette_allowed());
    rt.state.show_recovery = false;
    rt.state.model.description.replace_text("Local dirty draft");
    assert!(!rt.state.palette_allowed());
    rt.state.model.description.replace_text("Public");
    assert!(rt.state.palette_allowed());
    // Actual trigger opens locally, but no query or choice may enter
    // the serial worker until the exact heartbeat returns. The native
    // X11 acceptance test independently exercises the global shortcut.
    let (x, y) = rt.find("command-search-open").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    assert_eq!(rt.presented_focus_key(), Some("palette-input"));
    let epoch = rt.state.palette.as_ref().unwrap().epoch;
    assert!(!rt.state.palette_admitted(epoch));
    rt.update(|s, tx| {
        s.palette_input(epoch).replace_text("new layout");
        s.palette_choose(epoch, "new layout", palette::Choice::New, tx);
        s.poll_palette(10.0, tx);
        s.poll_palette(11.0, tx);
    });
    settle_inventory(&mut rt);
    assert_eq!(rt.state.palette.as_ref().unwrap().field.text, "new layout");
    assert!(rt.state.palette.as_ref().unwrap().pending.is_none());
    assert_eq!(
        rt.state.palette.as_ref().unwrap().kind,
        palette::Kind::Search
    );
    assert_eq!(
        rt.state.worker.as_ref().unwrap().outstanding(),
        Some(&ticket)
    );
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    settle_inventory(&mut rt);
    assert_eq!(rt.presented_focus_key(), Some("command-search-open"));
    assert!(rt.state.palette.is_none() && rt.state.palette_allowed());
    rt.state.heartbeat_pending = None;
    release_test_worker(&mut rt.state, release);
}
#[test]
fn elapsed_navigation_retains_one_exact_intent_and_cancels_dirty_or_stale() {
    use crate::workspace::Direction;
    use serde_json::json;
    let mut ui = npc_editor_fixture();
    ui.model.active_path = Some("/synthetic/heartbeat.campaign".into());
    let w = ui.model.workspace.as_mut().unwrap();
    w.can_go_back = true;
    w.can_go_forward = true;
    ui.model.presenter = Some(serde_json::from_value(json!({
        "campaignId":"campaign","presentationRevision":4,"status":"paused","checkpointPaused":true,"elapsedMs":100,
        "liveSelection":{"kind":"blank"},"nextSelection":{"kind":"blank"},
        "live":{"kind":"blank"},"next":{"kind":"blank"}
    })).unwrap());
    let idle_scope = ui.gm_shell_nav_scope().unwrap();
    let release = hold_test_worker(&mut ui);
    let ticket = ui.worker.as_ref().unwrap().outstanding().unwrap().clone();
    assert!(!ui.gm_navigation_available());
    ui.gm_shell_nav(Some(&idle_scope), Direction::Back);
    assert!(
        !ui.gm_navigation_pending(),
        "ordinary worker cannot borrow the slot"
    );
    let now = Instant::now();
    ui.heartbeat.sync(
        Some((
            crate::presenter_heartbeat::Guard {
                host_generation: ui.generation,
                campaign_id: "campaign".into(),
                presentation_revision: 4,
            },
            100,
        )),
        now,
    );
    let attempt = ui.heartbeat.take_due(now + Duration::from_secs(5)).unwrap();
    ui.heartbeat_pending = Some(HeartbeatPending {
        ticket: ticket.clone(),
        attempt: attempt.clone(),
        path: ui.active_path.clone(),
        mode_generation: ui.mode_generation,
    });
    assert!(ui.gm_navigation_available());
    ui.gm_shell_nav(Some(&idle_scope), Direction::Back);
    assert!(ui.gm_navigation_pending());
    assert!(!ui.gm_navigation_available());
    ui.gm_shell_nav(Some(&idle_scope), Direction::Forward);
    let pending = ui.deferred_gm_navigation.as_ref().unwrap();
    assert!(matches!(
        pending.intent,
        GmNavigation::History(Direction::Back)
    ));
    assert_eq!(pending.heartbeat_ticket, ticket);
    assert_eq!(pending.heartbeat_attempt, attempt);
    assert!(ui.deferred_navigation_current(pending));
    assert!(!ui.cancel_stale_gm_navigation());
    assert_eq!(ui.worker.as_ref().unwrap().outstanding(), Some(&ticket));

    // The accepted edge and its mount are required even if the campaign
    // revision somehow remained unchanged. Never replace an old intent.
    ui.model.workspace.as_mut().unwrap().can_go_back = false;
    assert!(ui.cancel_stale_gm_navigation());
    assert!(!ui.gm_navigation_pending());
    ui.model.workspace.as_mut().unwrap().can_go_back = true;
    ui.gm_shell_nav(Some(&idle_scope), Direction::Back);
    ui.model
        .workspace
        .as_mut()
        .unwrap()
        .state
        .working
        .focused_pane += 1;
    assert!(ui.cancel_stale_gm_navigation());
    ui.model
        .workspace
        .as_mut()
        .unwrap()
        .state
        .working
        .focused_pane -= 1;
    ui.gm_shell_nav(Some(&idle_scope), Direction::Forward);
    ui.model.description.replace_text("Private draft");
    assert!(ui.cancel_stale_gm_navigation());
    assert_eq!(ui.model.description.text, "Private draft");
    ui.model.description.replace_text("Public");
    ui.gm_shell_nav(Some(&idle_scope), Direction::Back);
    assert!(ui.gm_navigation_pending());
    ui.editor_generation = ui.editor_generation.wrapping_add(1);
    assert!(
        ui.cancel_stale_gm_navigation(),
        "even clean local input incarnation changed"
    );
    ui.gm_shell_nav(Some(&idle_scope), Direction::Back);
    assert!(ui.gm_navigation_pending());
    ui.show_keyboard_help = true;
    assert!(ui.cancel_stale_gm_navigation());
    ui.show_keyboard_help = false;
    ui.gm_shell_nav(Some(&idle_scope), Direction::Back);
    assert!(ui.gm_navigation_pending());
    ui.stop_requested = true;
    assert!(ui.cancel_stale_gm_navigation());
    ui.stop_requested = false;
    ui.gm_shell_nav(Some(&idle_scope), Direction::Back);
    assert!(ui.gm_navigation_pending());
    ui.heartbeat_pending.as_mut().unwrap().ticket.id += 1;
    assert!(ui.cancel_stale_gm_navigation());
    ui.heartbeat_pending.as_mut().unwrap().ticket.id -= 1;
    ui.gm_shell_nav(Some(&idle_scope), Direction::Back);
    assert!(ui.gm_navigation_pending());
    ui.request_stop();
    assert!(!ui.gm_navigation_pending());
    assert!(ui.stop_requested);
    assert_eq!(ui.worker.as_ref().unwrap().outstanding(), Some(&ticket));
    ui.heartbeat_pending = None;
    release_test_worker(&mut ui, release);
}
fn npc_reference_fixture() -> State {
    use serde_json::json;
    let mut ui = npc_editor_fixture();
    let reference = json!({
        "background":"Original story","wants":"","ideals":"","bond":"","flaw":"","secrets":"PRIVATE_OLD",
        "reaction":"","personality":"","mannerisms":"","notableActions":"","voice":"","allies":"","enemies":"","other":""
    });
    let record = &mut ui.model.editor_record.as_mut().unwrap().record;
    record["presentation"] = json!({
        "playerDescription":"Public", "banner":null, "portrait":null,
        "gmReference":reference,"statblock":{"fieldSetId":"dnd-5.5e","fieldSetVersion":1,"tokenImage":null,
          "data":{"alignment":"Neutral", "languages":"Old", "opaque":{"keep":[0,false,null]}}},
        "relationships":[],"locations":[],"factions":[]
    });
    ui.model.selected = Some(serde_json::from_value(record.clone()).unwrap());
    ui.loaded_editor = None;
    ui.sync_editors(false).unwrap();
    ui
}

fn recovered_npc_text_fixture(fields: Vec<(String, String)>) -> State {
    let mut ui = npc_reference_fixture();
    ui.npc_edit_scope = None;
    mark_recovered_text_review(&mut ui, fields);
    ui
}

fn mark_recovered_text_review(ui: &mut State, fields: Vec<(String, String)>) {
    let campaign_id = ui.campaign.as_ref().unwrap().id.clone();
    ui.model.campaign_dirty = true;
    ui.model.workspace.as_mut().unwrap().persisted = false;
    ui.model.presenter = Some(
        serde_json::from_value(serde_json::json!({
            "campaignId":campaign_id,"presentationRevision":7,"status":"stopped",
            "checkpointPaused":false,"elapsedMs":0,"liveSelection":{"kind":"blank"},
            "nextSelection":{"kind":"blank"},"live":{"kind":"blank"},"next":{"kind":"blank"}
        }))
        .unwrap(),
    );
    ui.recovered_review_campaign = Some(campaign_id.clone());
    ui.recovered_review_source_campaign_id = Some(campaign_id);
    ui.recovered_review_revision = Some(7);
    ui.retired_host_texts = fields;
}

fn dossier_recovery_fixture() -> State {
    use serde_json::json;
    let mut ui = State::new();
    ui.starting = false;
    ui.model.revision = 7;
    ui.model.campaign = Some(
        serde_json::from_value(json!({
            "id":"campaign","name":"Fixture","npcs":[],
            "locations":[{"id":"harbor","name":"Harbor","parentId":null}]
        }))
        .unwrap(),
    );
    ui.model.workspace = Some(serde_json::from_value(json!({
        "campaignId":"campaign","workspaceRevision":1,"persisted":true,"layoutDirty":false,
        "canGoBack":false,"canGoForward":false,
        "state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"}],
            "working":{"focusedPane":2,"sidebar":{"open":true,"width":240},
                "tree":{"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,
                    "destination":{"kind":"record","recordKind":"location","recordId":"harbor"},"position":{}}]}}}
    })).unwrap());
    ui.model.editor_record = Some(AcceptedEditor {
        campaign_id: "campaign".into(),
        revision: 7,
        target: EditorTarget::Dossier {
            kind: DossierKind::Location,
            id: "harbor".into(),
        },
        record: json!({
            "id":"harbor","name":"Harbor","parentId":null,"locationType":"",
            "publicDescription":"Public place","gmNotes":"PRIVATE unchanged","image":null,
            "gmReference":{"opaque":{"retain":true}},"associatedNpcs":[],"associatedFactions":[]
        }),
        item_fields: None,
        origin_inspection: None,
        places_inspection: None,
        public_card_inspection: None,
    });
    ui.sync_editors(false).unwrap();
    let scope = ui.focused_record_scope().unwrap();
    ui.model.lifecycle_panel = Some(
        LifecyclePanel::new(
            scope.clone(),
            LifecycleRecordResponse {
                revision: scope.revision,
                record: crate::record_lifecycle_view::LifecycleSummary {
                    target: scope.target,
                    name: "Harbor".into(),
                    name_truncated: false,
                    status: RecordStatus::Active,
                },
            },
        )
        .unwrap(),
    );
    ui
}

fn captured_dossier_name_fields(name: &str) -> Vec<(String, String)> {
    let mut source = dossier_recovery_fixture();
    let scope = source.dossier_page_scope().unwrap();
    source.begin_dossier_edit(&scope);
    let epoch = source.dossier.epoch().unwrap();
    source.dossier.test_name_input(epoch).replace_text(name);
    source.recovery_buffer_fields()
}

fn item_recovery_fixture() -> State {
    use serde_json::json;
    let mut ui = State::new();
    ui.starting = false;
    ui.model.revision = 7;
    ui.model.campaign = Some(
        serde_json::from_value(json!({
            "id":"campaign","name":"Fixture","npcs":[],
            "items":[{"id":"item","name":"Original item","publicCard":null}]
        }))
        .unwrap(),
    );
    ui.model.workspace = Some(serde_json::from_value(json!({
        "campaignId":"campaign","workspaceRevision":1,"persisted":true,"layoutDirty":false,
        "canGoBack":false,"canGoForward":false,
        "state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"}],
            "working":{"focusedPane":2,"sidebar":{"open":true,"width":240},
                "tree":{"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,
                    "destination":{"kind":"record","recordKind":"item","recordId":"item"},"position":{}}]}}}
    })).unwrap());
    ui.model.editor_record = Some(AcceptedEditor {
        campaign_id: "campaign".into(),
        revision: 7,
        target: EditorTarget::Item { id: "item".into() },
        record: json!({
            "id":"item","name":"Original item","description":"Private description","gmNotes":"PRIVATE unchanged",
            "image":null,"values":{"cost":0},"publicCard":null
        }),
        item_fields: Some(json!([{"id":"cost","label":"Cost","kind":"number","options":[]} ])),
        origin_inspection: None,
        places_inspection: None,
        public_card_inspection: None,
    });
    ui.sync_editors(false).unwrap();
    let scope = ui.focused_record_scope().unwrap();
    ui.model.lifecycle_panel = Some(
        LifecyclePanel::new(
            scope.clone(),
            LifecycleRecordResponse {
                revision: scope.revision,
                record: crate::record_lifecycle_view::LifecycleSummary {
                    target: scope.target,
                    name: "Original item".into(),
                    name_truncated: false,
                    status: RecordStatus::Active,
                },
            },
        )
        .unwrap(),
    );
    ui
}

fn captured_item_name_fields(name: &str) -> Vec<(String, String)> {
    let mut source = item_recovery_fixture();
    let scope = source.item_page_scope().unwrap();
    source.begin_item_edit(&scope);
    let epoch = source.item_editor.epoch().unwrap();
    source
        .item_editor
        .test_recovery_name_input(epoch)
        .replace_text(name);
    source.recovery_buffer_fields()
}

#[test]
fn exact_item_recovery_rehydrates_only_local_fields_and_revokes_old_edit_epoch() {
    let fields = captured_item_name_fields("  Recovered item  ");
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0].1, "  Recovered item  ");
    assert!(State::is_item_recovery_metadata(&fields[1].0));
    assert!(!fields[1].1.contains("PRIVATE unchanged"));
    let mut ui = item_recovery_fixture();
    mark_recovered_text_review(&mut ui, fields);
    let accepted = ui.loaded_editor.clone().unwrap();
    let epoch = ui.item_editor.epoch().unwrap();
    let offer = ui.item_recovery_offer().expect("exact detached item offer");
    assert!(ui.npc_text_recovery_offer().is_none() && ui.dossier_recovery_offer().is_none());
    ui.restore_item_draft(&offer);
    assert!(ui.retired_host_texts.is_empty() && ui.recovered_review_campaign.is_none());
    assert!(ui.item_editing() && ui.draft_dirty() && !ui.blocked());
    assert_ne!(ui.item_editor.epoch().unwrap(), epoch);
    assert_eq!(ui.loaded_editor.as_ref(), Some(&accepted));
    assert_eq!(ui.revision, 7);
    assert_eq!(ui.workspace.as_ref().unwrap().workspace_revision, 1);
    assert_eq!(ui.presenter.as_ref().unwrap().presentation_revision, 7);
    assert_eq!(
        ui.presenter.as_ref().unwrap().live,
        PublicFrame::Base(crate::client::PublicBaseFrame::Blank {})
    );
    assert!(ui.player_window.is_none() && ui.model.saved_sources.is_none());
    assert!(ui.campaign_dirty && ui.active_path.is_none());
    let Some(EditorSubmission::Item(candidate)) = ui.candidate_editor().unwrap() else {
        panic!("ordinary explicit Item Apply candidate unavailable");
    };
    let mut expected = accepted.record.clone();
    expected["name"] = serde_json::json!("Recovered item");
    assert_eq!(candidate.params()["item"], expected);
    assert_eq!(candidate.params()["newFields"], serde_json::json!([]));
    assert_eq!(candidate.original, accepted.record);
    let scope = ui.item_page_scope().unwrap();
    ui.cancel_item_edit(&scope);
    assert!(!ui.item_editing() && !ui.draft_dirty());
    assert_eq!(ui.loaded_editor.as_ref(), Some(&accepted));
    assert!(ui.campaign_dirty);
}

#[test]
fn item_recovery_rejects_stale_offer_and_mixed_review_preserving_fields() {
    let fields = captured_item_name_fields("");
    let replacement = captured_item_name_fields("Replacement");
    let mut ui = item_recovery_fixture();
    mark_recovered_text_review(&mut ui, fields);
    let stale = ui.item_recovery_offer().unwrap();
    ui.retired_host_texts = replacement.clone();
    ui.restore_item_draft(&stale);
    assert_eq!(ui.retired_host_texts, replacement);
    assert!(!ui.item_editing());
    let fresh = ui.item_recovery_offer().unwrap();
    ui.retired_host_texts
        .insert(0, ("Mixed draft".into(), "PRIVATE other".into()));
    let mixed = ui.retired_host_texts.clone();
    assert!(ui.item_recovery_offer().is_none());
    ui.restore_item_draft(&fresh);
    assert_eq!(ui.retired_host_texts, mixed);
    assert!(!ui.item_editing());
}

#[test]
fn exact_dossier_recovery_rehydrates_local_owner_under_fresh_edit_epoch() {
    let fields = captured_dossier_name_fields("  New Harbor  ");
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0].1, "  New Harbor  ");
    assert!(State::is_dossier_recovery_metadata(&fields[1].0));
    assert!(!fields[1].1.contains("PRIVATE unchanged"));
    let mut ui = dossier_recovery_fixture();
    mark_recovered_text_review(&mut ui, fields);
    assert!(ui.npc_text_recovery_offer().is_none());
    let accepted = ui.loaded_editor.clone().unwrap();
    let epoch = ui.dossier.epoch().unwrap();
    let offer = ui
        .dossier_recovery_offer()
        .expect("exact detached dossier offer");
    ui.restore_dossier_draft(&offer);
    assert!(ui.retired_host_texts.is_empty() && ui.recovered_review_campaign.is_none());
    assert!(ui.dossier_editing() && ui.draft_dirty() && !ui.blocked());
    assert_ne!(ui.dossier.epoch().unwrap(), epoch);
    assert_eq!(ui.loaded_editor.as_ref(), Some(&accepted));
    assert_eq!(ui.revision, 7);
    assert_eq!(ui.workspace.as_ref().unwrap().workspace_revision, 1);
    assert_eq!(ui.presenter.as_ref().unwrap().presentation_revision, 7);
    assert_eq!(
        ui.presenter.as_ref().unwrap().live,
        PublicFrame::Base(crate::client::PublicBaseFrame::Blank {})
    );
    assert!(ui.player_window.is_none() && ui.model.saved_sources.is_none());
    assert!(ui.campaign_dirty && ui.active_path.is_none());
    let Some(EditorSubmission::Dossier(candidate)) = ui.candidate_editor().unwrap() else {
        panic!("ordinary explicit Apply candidate unavailable");
    };
    let mut expected = accepted.record.clone();
    expected["name"] = serde_json::json!("  New Harbor  ");
    assert_eq!(candidate.record, expected);
    assert_eq!(candidate.original, accepted.record);
    let scope = ui.dossier_page_scope().unwrap();
    ui.cancel_dossier_edit(&scope);
    assert!(!ui.dossier_editing() && !ui.draft_dirty());
    assert_eq!(ui.loaded_editor.as_ref(), Some(&accepted));
    assert!(ui.campaign_dirty);
}

#[test]
fn dossier_recovery_rejects_stale_digest_and_mixed_review_without_consuming_it() {
    let fields = captured_dossier_name_fields("");
    let replacement = captured_dossier_name_fields("Replacement");
    let mut ui = dossier_recovery_fixture();
    mark_recovered_text_review(&mut ui, fields);
    let stale = ui.dossier_recovery_offer().unwrap();
    ui.retired_host_texts = replacement.clone();
    ui.restore_dossier_draft(&stale);
    assert!(!ui.dossier_editing());
    assert_eq!(ui.retired_host_texts, replacement);
    let fresh = ui.dossier_recovery_offer().unwrap();
    ui.retired_host_texts
        .insert(0, ("Other draft".into(), "PRIVATE extra".into()));
    let mixed = ui.retired_host_texts.clone();
    assert!(ui.dossier_recovery_offer().is_none());
    ui.restore_dossier_draft(&fresh);
    assert_eq!(ui.retired_host_texts, mixed);
    assert!(!ui.dossier_editing());
    ui.retired_host_texts = replacement
        .iter()
        .map(|(label, value)| {
            (
                label.replace("harbor", "wrong"),
                value.replace("harbor", "wrong"),
            )
        })
        .collect();
    assert!(ui.dossier_recovery_offer().is_none());
}

#[test]
fn exact_npc_text_crash_recovery_rehydrates_only_local_fields() {
    let mut original = npc_reference_fixture();
    let scope = original.npc_reference_scope().unwrap();
    original.begin_npc_edit(&scope);
    let raw_name = "  Recovered Name  ";
    let raw_description = "Recovered description\nSecond line.";
    original
        .npc_name_draft
        .as_mut()
        .unwrap()
        .edit_mut()
        .unwrap()
        .replace_text(raw_name);
    original.model.description.replace_text(raw_description);
    let fields = original.recovery_buffer_fields();
    assert_eq!(fields.len(), 3);
    assert_eq!(fields[0].1, raw_description);
    assert_eq!(fields[1].1, raw_name);
    assert!(State::is_npc_text_recovery_metadata(&fields[2].0));
    assert!(!fields[2].1.contains("PRIVATE_OLD"));
    let mut ui = recovered_npc_text_fixture(fields);
    assert!(ui.blocked() && ui.draft_dirty());
    let accepted = ui.model.editor_record.clone().unwrap();
    let revision = ui.revision;
    let workspace_revision = ui.workspace.as_ref().unwrap().workspace_revision;
    let presentation_revision = ui.presenter.as_ref().unwrap().presentation_revision;
    let offer = ui
        .npc_text_recovery_offer()
        .expect("exact text recovery offer");
    ui.restore_npc_text_draft(&offer);
    assert!(ui.retired_host_texts.is_empty() && ui.recovered_review_campaign.is_none());
    assert!(ui.npc_editing() && ui.draft_dirty() && !ui.blocked());
    assert_eq!(ui.npc_name_input().unwrap().text, raw_name);
    assert_eq!(ui.description.text, raw_description);
    assert!(ui.npc_text_recovery_offer().is_none());
    assert_eq!(ui.model.editor_record.as_ref(), Some(&accepted));
    assert_eq!(ui.revision, revision);
    assert_eq!(
        ui.workspace.as_ref().unwrap().workspace_revision,
        workspace_revision
    );
    let presenter = ui.presenter.as_ref().unwrap();
    assert_eq!(presenter.presentation_revision, presentation_revision);
    assert_eq!(
        presenter.live,
        PublicFrame::Base(crate::client::PublicBaseFrame::Blank {})
    );
    assert!(ui.model.saved_sources.is_none() && ui.player_window.is_none());
    assert_eq!(ui.model.active_path, None);
    assert!(ui.model.campaign_dirty);
    let Some(EditorSubmission::Npc(candidate)) = ui.candidate_editor().unwrap() else {
        panic!("ordinary explicit Apply candidate unavailable");
    };
    assert_eq!(candidate.name_input, raw_name);
    let proposed = candidate.expected_record().unwrap();
    assert_eq!(proposed["name"], "Recovered Name");
    assert_eq!(
        proposed["presentation"]["playerDescription"],
        raw_description
    );
    assert_eq!(proposed["notes"], accepted.record["notes"]);
    assert_eq!(
        proposed["presentation"]["gmReference"],
        accepted.record["presentation"]["gmReference"]
    );
    // Cancel must still be the ordinary editor-local discard; accepted B is
    // untouched and remains unsaved, as it was before rehydration.
    let scope = ui.npc_reference_scope().unwrap();
    ui.cancel_npc_edit(&scope);
    assert!(!ui.npc_editing() && !ui.draft_dirty());
    assert_eq!(ui.model.editor_record.as_ref(), Some(&accepted));
    assert!(ui.model.campaign_dirty);
}

fn captured_npc_name_fields(raw_name: &str) -> Vec<(String, String)> {
    let mut original = npc_reference_fixture();
    let scope = original.npc_reference_scope().unwrap();
    original.begin_npc_edit(&scope);
    original
        .npc_name_draft
        .as_mut()
        .unwrap()
        .edit_mut()
        .unwrap()
        .replace_text(raw_name);
    original.recovery_buffer_fields()
}

fn npc_note_leaf_state(notes: serde_json::Value) -> State {
    let mut ui = npc_reference_fixture();
    let notes: Vec<serde_json::Value> = serde_json::from_value(notes).unwrap();
    ui.model.selected.as_mut().unwrap().notes = serde_json::Value::Array(notes.clone());
    ui.model.editor_record.as_mut().unwrap().record["notes"] = serde_json::json!(notes);
    ui.loaded_editor.as_mut().unwrap().record["notes"] = serde_json::json!(notes);
    ui.npc_notes.replace_document(
        crate::rich_notes::RichNoteDocument::from_value(serde_json::json!(notes)).unwrap(),
    );
    ui
}

fn npc_note_leaf_recovery_fields(text: &str) -> Vec<(String, String)> {
    let mut ui = npc_note_leaf_state(serde_json::json!([
        {"type":"p","children":[{"text":"Accepted private note"}]}
    ]));
    let scope = ui.npc_reference_scope().unwrap();
    ui.begin_npc_edit(&scope);
    ui.npc_notes.test_set_first_leaf_text(text);
    ui.capture_npc_note_leaf_recovery()
        .expect("sole exact private note leaf")
}

fn recovered_npc_note_leaf_fixture(fields: Vec<(String, String)>) -> State {
    let mut ui = npc_note_leaf_state(serde_json::json!([
        {"type":"p","children":[{"text":"Accepted private note"}]}
    ]));
    mark_recovered_text_review(&mut ui, fields);
    ui
}

#[test]
fn npc_private_note_leaf_recovery_captures_only_the_exact_single_leaf() {
    let mut ui = npc_note_leaf_state(serde_json::json!([
        {"type":"p","children":[{"text":"Accepted private note"}]}
    ]));
    let scope = ui.npc_reference_scope().unwrap();
    ui.begin_npc_edit(&scope);
    ui.npc_notes
        .test_set_first_leaf_text("Recovered GM clue 🐉");
    let fields = ui
        .capture_npc_note_leaf_recovery()
        .expect("sole exact note input");
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0].0, "Npc { id: \"npc-1\" }: NPC private note leaf");
    assert_eq!(fields[0].1, "Recovered GM clue 🐉");
    ui.npc_name_draft
        .as_mut()
        .unwrap()
        .edit_mut()
        .unwrap()
        .replace_text("Mixed NPC name");
    assert!(ui.capture_npc_note_leaf_recovery().is_none());
}

#[test]
fn npc_private_note_leaf_recovery_restores_only_local_input_and_retains_stale_review() {
    let fields = npc_note_leaf_recovery_fields("Recovered GM clue 🐉");
    let mut ui = recovered_npc_note_leaf_fixture(fields.clone());
    let stale = ui
        .stale_npc_note_leaf_offer_for_test()
        .expect("stale generation");
    ui.restore_npc_note_leaf_draft(&stale);
    assert_eq!(ui.retired_host_texts, fields);
    assert!(!ui.npc_editing());
    let offer = ui
        .npc_note_leaf_recovery_offer()
        .expect("current exact offer");
    let accepted_notes = ui.loaded_editor.as_ref().unwrap().record["notes"].clone();
    ui.restore_npc_note_leaf_draft(&offer);
    assert!(ui.npc_editing());
    assert!(ui.retired_host_texts.is_empty());
    assert_eq!(
        ui.npc_notes.candidate().unwrap().as_value()[0]["children"][0]["text"],
        "Recovered GM clue 🐉"
    );
    assert_eq!(
        ui.loaded_editor.as_ref().unwrap().record["notes"],
        accepted_notes
    );
    assert!(ui.worker.is_none());
    assert!(ui.player_window.is_none());
    assert_eq!(
        ui.presenter.as_ref().unwrap().live,
        PublicFrame::Base(crate::client::PublicBaseFrame::Blank {})
    );
}

#[test]
fn npc_private_note_leaf_recovery_rejects_wrong_path_and_retains_review() {
    let fields = npc_note_leaf_recovery_fields("Recovered GM clue");
    let mut ui = recovered_npc_note_leaf_fixture(fields);
    ui.retired_host_texts[1].1 = ui.retired_host_texts[1]
        .1
        .replace("\"root\":0", "\"root\":1");
    let retained = ui.retired_host_texts.clone();
    assert!(ui.npc_note_leaf_recovery_offer().is_none());
    assert_eq!(ui.retired_host_texts, retained);
}

#[test]
fn npc_private_note_leaf_recovery_rejects_stale_hash_revision_and_changed_review() {
    let fields = npc_note_leaf_recovery_fields("Recovered GM clue");
    let mut ui = recovered_npc_note_leaf_fixture(fields.clone());
    ui.retired_host_texts[1].1 = ui.retired_host_texts[1]
        .1
        .replace("\"capturedRevision\":7", "\"capturedRevision\":6");
    assert!(ui.npc_note_leaf_recovery_offer().is_none());
    ui.retired_host_texts = fields.clone();
    let envelope: serde_json::Value = serde_json::from_str(&ui.retired_host_texts[1].1).unwrap();
    let digest = envelope["baselineRecordSha256"].as_str().unwrap();
    ui.retired_host_texts[1].1 = fields[1].1.replace(digest, &"cd".repeat(32));
    assert!(ui.npc_note_leaf_recovery_offer().is_none());
    ui.retired_host_texts = fields.clone();
    let stale_offer = ui.npc_note_leaf_recovery_offer().unwrap();
    let mut replacement = fields.clone();
    replacement[0].1 = "Replacement private clue".into();
    replacement[1].1 = replacement[1]
        .1
        .replace("Recovered GM clue", "Replacement private clue");
    ui.retired_host_texts = replacement.clone();
    assert!(ui.npc_note_leaf_recovery_offer().is_some());
    ui.restore_npc_note_leaf_draft(&stale_offer);
    assert_eq!(ui.retired_host_texts, replacement);
    assert!(!ui.npc_editing());
}

#[test]
fn npc_text_recovery_rejects_stale_generation_and_preserves_empty_input() {
    // Empty intermediate name is a real local draft, even though ordinary
    // Apply is not valid. Restore preserves it exactly, not an inferred name.
    let fields = captured_npc_name_fields("");
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0].1, "");
    let mut ui = recovered_npc_text_fixture(fields.clone());
    let offer = ui.npc_text_recovery_offer().unwrap();
    ui.editor_generation += 1;
    ui.restore_npc_text_draft(&offer);
    assert_eq!(ui.retired_host_texts, fields);
    assert!(!ui.npc_editing());
    let offer = ui.npc_text_recovery_offer().unwrap();
    ui.restore_npc_text_draft(&offer);
    assert!(ui.npc_editing());
    assert_eq!(ui.npc_name_input().unwrap().text, "");
    assert!(ui.candidate_editor().is_err());
}

fn assert_npc_text_recovery_unqualified(
    fields: Vec<(String, String)>,
    change: impl FnOnce(&mut State),
) {
    // Keep only one large State fixture live per helper invocation. The
    // native application's many mounted editor buffers must not exhaust the
    // default Rust test-thread stack just to exercise independent cases.
    let mut ui = recovered_npc_text_fixture(fields.clone());
    change(&mut ui);
    assert!(ui.npc_text_recovery_offer().is_none());
    assert_eq!(ui.retired_host_texts, fields);
}

#[test]
fn npc_text_recovery_rejects_unqualified_review_and_owner() {
    let fields = captured_npc_name_fields("");
    let mut extra = fields.clone();
    extra.insert(0, ("Detached other draft".into(), "PRIVATE_OTHER".into()));
    let mut changed_value = fields.clone();
    changed_value[0].1 = "mismatched review text".into();
    let mut malformed = fields.clone();
    malformed[1].1 = malformed[1].1.replace("\"version\":1", "\"version\":9");
    for bad in [extra, changed_value, malformed, fields[..1].to_vec()] {
        assert_npc_text_recovery_unqualified(bad, |_| {});
    }
    assert_npc_text_recovery_unqualified(fields.clone(), |ui| {
        ui.recovered_review_campaign = Some("older-fork".into());
    });
    let wrong_owner = fields
        .iter()
        .map(|(label, value)| {
            (
                label.replace("npc-1", "npc-2"),
                value.replace("npc-1", "npc-2"),
            )
        })
        .collect();
    assert_npc_text_recovery_unqualified(wrong_owner, |_| {});
    assert_npc_text_recovery_unqualified(fields.clone(), |ui| {
        let selected = ui.model.selected.as_mut().unwrap();
        selected.name = "Changed accepted name".into();
        let changed = serde_json::to_value(selected).unwrap();
        ui.model.editor_record.as_mut().unwrap().record = changed.clone();
        ui.loaded_editor.as_mut().unwrap().record = changed;
    });
    assert_npc_text_recovery_unqualified(fields.clone(), |ui| {
        let selected = ui.model.selected.as_mut().unwrap();
        selected.presentation["playerDescription"] = serde_json::json!("Changed baseline");
        let changed = serde_json::to_value(selected).unwrap();
        ui.model.editor_record.as_mut().unwrap().record = changed.clone();
        ui.loaded_editor.as_mut().unwrap().record = changed;
        ui.model.description.replace_text("Changed baseline");
    });
    assert_npc_text_recovery_unqualified(fields, |ui| {
        ui.show_keyboard_help = true;
    });
}

#[test]
fn npc_text_recovery_rejects_replacement_digest() {
    let fields = captured_npc_name_fields("");
    let replacement = captured_npc_name_fields("Replacement");
    let mut changed_review = recovered_npc_text_fixture(fields);
    let stale_offer = changed_review.npc_text_recovery_offer().unwrap();
    changed_review.retired_host_texts = replacement.clone();
    assert!(changed_review.npc_text_recovery_offer().is_some());
    changed_review.restore_npc_text_draft(&stale_offer);
    assert_eq!(changed_review.retired_host_texts, replacement);
    assert!(!changed_review.npc_editing());
}

#[test]
fn npc_text_recovery_does_not_consume_mixed_or_composing_drafts() {
    let mut rt = rune::Runtime::new(
        npc_reference_fixture(),
        npc_test_view,
        (1500., 2200.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut rt);
    let scope = rt.state.npc_reference_scope().unwrap();
    rt.state.begin_npc_edit(&scope);
    rt.invalidate();
    settle_inventory(&mut rt);
    let (x, y) = rt.find("npc-identity-name").expect("explicit name field");
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    rt.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    settle_inventory(&mut rt);
    let fields = rt.state.recovery_buffer_fields();
    assert!(
        fields
            .iter()
            .any(|(label, value)| label.contains("composition") && value == "未確定")
    );
    assert!(
        !fields
            .iter()
            .any(|(label, _)| State::is_npc_text_recovery_metadata(label))
    );
    rt.ime(rune::Ime::Commit("確定".into()));
    settle_inventory(&mut rt);
    rt.state
        .stale_description
        .replace_text("Detached previous input");
    assert!(rt.state.capture_npc_text_recovery().is_none());
    rt.state
        .npc_name_draft
        .as_mut()
        .unwrap()
        .edit_mut()
        .unwrap()
        .replace_text("");
    let fields = rt.state.recovery_buffer_fields();
    assert!(
        fields
            .iter()
            .any(|(label, value)| label.ends_with(": NPC name") && value.is_empty())
    );
    assert!(
        !fields
            .iter()
            .any(|(label, _)| State::is_npc_text_recovery_metadata(label))
    );
}
#[test]
fn npc_page_artwork_staged_slots_share_one_exact_owner_candidate() {
    use artwork::Slot;
    use serde_json::json;
    let mut ui = npc_reference_fixture();
    let scope = ui.npc_reference_scope().unwrap();
    ui.open_npc_artwork(&scope, Slot::NpcBanner);
    assert!(ui.artwork_editor.guard().is_none());
    ui.begin_npc_edit(&scope);
    ui.npc_description_scoped_lens(&scope)
        .replace_text("New public description");
    let original = ui.loaded_editor.as_ref().unwrap().record.clone();
    let raw = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==";
    let prepared = campaign_media::prepare_image_base64(raw).unwrap();
    let stage = |ui: &mut State, slot: Slot, cancel: bool| {
        ui.open_npc_artwork(&scope, slot);
        let guard = ui.artwork_editor.guard().unwrap().clone();
        assert!(ui.artwork_guard_current(&guard));
        assert!(ui.artwork_dirty());
        assert!(
            ui.artwork_editor
                .choose_path(&guard, "synthetic.png".into())
        );
        let ticket = ui.artwork_editor.start_prepare(&guard).unwrap();
        let image = artwork::Prepared::verify(
            slot,
            prepared.data_url.clone(),
            prepared.width,
            prepared.height,
        )
        .unwrap();
        ui.artwork_editor
            .complete_prepare(&ticket, &guard.scope, Ok(image))
            .unwrap();
        if cancel {
            ui.discard_artwork();
        } else {
            ui.apply_artwork();
        }
        assert!(ui.artwork_editor.guard().is_none());
        assert!(ui.npc_editing());
        assert_eq!(ui.model.revision, scope.revision);
        assert_eq!(ui.model.editor_record.as_ref().unwrap().record, original);
        assert!(!ui.artwork_editor.choose_path(&guard, "stale.png".into()));
    };
    stage(&mut ui, Slot::NpcBanner, false);
    stage(&mut ui, Slot::NpcPortrait, true);
    stage(&mut ui, Slot::NpcToken, false);
    assert_eq!(ui.npc_artwork_slots.len(), 2);
    let Some(EditorSubmission::Npc(submission)) = ui.candidate_editor().unwrap() else {
        panic!("expected whole NPC submission");
    };
    let mut expected = original.clone();
    expected["presentation"]["playerDescription"] = json!("New public description");
    for slot in [Slot::NpcBanner, Slot::NpcToken] {
        *expected.pointer_mut(slot.pointer()).unwrap() =
            json!({"type":"img","url":prepared.data_url});
    }
    assert_eq!(submission.expected_record().unwrap(), expected);
    ui.save_with_draft();
    assert!(ui.status.contains("before Save"));
    assert_eq!(ui.npc_artwork_slots.len(), 2);
    ui.cancel_npc_edit(&scope);
    assert!(ui.npc_artwork_slots.is_empty());
    assert!(!ui.draft_dirty() && !ui.npc_editing());
    assert_eq!(ui.model.editor_record.as_ref().unwrap().record, original);
    assert!(ui.candidate_editor().unwrap().is_none());
}

#[test]
fn npc_artwork_open_preserves_composition_and_pending_private_note_image() {
    use artwork::Slot;
    let mut ui = npc_reference_fixture();
    let scope = ui.npc_reference_scope().unwrap();
    ui.begin_npc_edit(&scope);
    let mut rt = rune::Runtime::new(ui, npc_test_view, (1500., 2000.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    let tap = |rt: &mut rune::Runtime<State>, key: &str| {
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle_inventory(rt);
    };
    tap(&mut rt, "description-field");
    rt.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    settle_inventory(&mut rt);
    assert!(rt.state.description.is_composing());
    rt.state.open_npc_artwork(&scope, Slot::NpcBanner);
    assert!(rt.state.artwork_editor.guard().is_none());
    assert!(rt.state.description.is_composing());
    rt.ime(rune::Ime::Commit("確定".into()));
    settle_inventory(&mut rt);
    assert!(!rt.state.description.is_composing());
    let scopes = rt.state.current_note_scopes();
    rt.state.refresh_note_bindings(&scopes);
    rt.invalidate();
    settle_inventory(&mut rt);
    tap(&mut rt, "npc-notes-structure-toggle");
    tap(&mut rt, "npc-notes-select-block-0");
    tap(&mut rt, "npc-notes-image-after-0");
    assert!(rt.state.npc_notes.image_edit_pending());
    rt.state.open_npc_artwork(&scope, Slot::NpcPortrait);
    assert!(rt.state.artwork_editor.guard().is_none());
    assert!(rt.state.npc_notes.image_edit_pending());
}

#[test]
fn npc_artwork_subeditor_rejects_changed_mount_and_retains_late_path() {
    use artwork::Slot;
    let mut ui = npc_reference_fixture();
    let scope = ui.npc_reference_scope().unwrap();
    ui.begin_npc_edit(&scope);
    ui.open_npc_artwork(&scope, Slot::NpcPortrait);
    let guard = ui.artwork_editor.guard().unwrap().clone();
    assert!(ui.artwork_guard_current(&guard));
    ui.model.pending = Some(PendingAction::Close);
    assert!(!ui.artwork_guard_current(&guard));
    ui.apply_artwork();
    assert!(ui.npc_artwork_slots.is_empty());
    ui.model.pending = None;
    ui.stop_requested = true;
    assert!(!ui.artwork_guard_current(&guard));
    ui.stop_requested = false;
    assert!(ui.artwork_guard_current(&guard));
    ui.npc_epoch = ui.npc_epoch.wrapping_add(1);
    assert!(!ui.artwork_guard_current(&guard));
    assert!(ui.artwork_lens().guard().is_none());
    ui.artwork_input_lens().path_field(&guard, false).text = "retained-stale.png".into();
    assert!(ui.detect_late_artwork());
    assert!(ui.candidate_editor().is_err());
    assert!(
        ui.artwork_late_paths()
            .iter()
            .any(|(path, _)| *path == "retained-stale.png")
    );
    ui.discard_external_draft();
    assert!(ui.npc_artwork_subeditor.is_none());
    assert!(!ui.draft_dirty());
}

#[test]
fn npc_private_reference_combines_with_notes_and_description_and_ack_exactly() {
    use crate::npc_private_reference::ReferenceField;
    use serde_json::json;
    let mut ui = npc_reference_fixture();
    let scope = ui.npc_reference_scope().unwrap();
    assert!(!ui.npc_editing());
    ui.begin_npc_edit(&scope);
    assert!(ui.npc_editing());
    ui.npc_reference
        .as_mut()
        .unwrap()
        .test_show_optional(crate::npc_private_reference::Section::Narrative);
    let input = ui
        .npc_reference
        .as_ref()
        .unwrap()
        .test_narrative_input(ReferenceField::Voice);
    ui.npc_reference_input(&input)
        .replace_text("PRIVATE new voice");
    ui.model.description.replace_text("New public text");
    // Exact notes candidate may already contain local structural edits;
    // inject a changed private leaf through the existing Rune owner view.
    ui.dock_measurement(2, [0., 0., 1400., 2400.], 1.);
    let mut rt = rune::Runtime::new(ui, npc_test_view, (1400., 2400.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    type_npc(&mut rt, "npc-notes-leaf-0-c0", " appended");
    let ui = &mut rt.state;
    assert!(ui.npc_reference_dirty() && ui.draft_dirty());
    let submission = ui.candidate_editor().unwrap().unwrap();
    let EditorSubmission::Npc(s) = &submission else {
        panic!("one combined NPC candidate");
    };
    assert_eq!(s.description, "New public text");
    assert_eq!(s.notes[0]["children"][0]["text"], "Secret appended");
    let mut expected = s.original.presentation.clone();
    expected["playerDescription"] = json!("New public text");
    expected["gmReference"]["voice"] = json!("PRIVATE new voice");
    assert_eq!(s.presentation, expected);
    let mut raw = serde_json::to_value(&s.original).unwrap();
    raw["presentation"] = expected;
    raw["notes"] = s.notes.clone();
    let response = AcceptedEditor {
        campaign_id: "campaign".into(),
        target: EditorTarget::Npc { id: "npc-1".into() },
        revision: 8,
        record: raw,
        item_fields: None,
        origin_inspection: None,
        places_inspection: None,
        public_card_inspection: None,
    };
    assert!(submission.matches_ack(&response));
    let mut malformed = response.clone();
    malformed.record["presentation"]["statblock"]["data"]["opaque"] = json!("bad");
    assert!(!submission.matches_ack(&malformed));
    let mut wrong_revision = response.clone();
    wrong_revision.revision = 7;
    assert!(!submission.matches_ack(&wrong_revision));
    // A late local field after submission must not be erased by even an
    // exact host acknowledgement. Compare the actual local candidate.
    ui.npc_reference_input(&input)
        .replace_text("PRIVATE late voice");
    let ack = EditorAck {
        first_saved_path: None,
        submission,
        accepted: response,
    };
    assert!(
        ui.accept_editor_ack(ack, "New public text", None, None)
            .is_err()
    );
    assert!(ui.npc_reference_dirty() && ui.npc_notes.is_dirty());
    assert!(
        ui.npc_reference
            .as_ref()
            .unwrap()
            .retained_fields()
            .any(|(label, text, _)| label == "Voice" && text == "PRIVATE late voice")
    );
}
#[test]
fn npc_private_reference_stale_package_host_hidden_input_is_detached() {
    use crate::npc_private_reference::ReferenceField;
    let mut ui = npc_reference_fixture();
    let old = ui.npc_reference_scope().unwrap();
    ui.begin_npc_edit(&old);
    let input = ui
        .npc_reference
        .as_ref()
        .unwrap()
        .test_narrative_input(ReferenceField::Secrets);
    // Clean first Save/path change with same owner/revision must rebind.
    ui.model.active_path = Some("/tmp/new-synthetic.campaign".into());
    ui.sync_editors(false).unwrap();
    let new = ui.npc_reference_scope().unwrap();
    assert_ne!(old, new);
    assert_eq!(ui.npc_reference.as_ref().unwrap().scope(), &new);
    assert!(!ui.npc_editing());
    ui.npc_reference_input(&input)
        .replace_text("PRIVATE detached old package");
    assert!(ui.npc_reference_detached_dirty());
    assert!(ui.candidate_editor().is_err());
    assert!(ui.detect_late_reference());
    assert!(
        ui.retained_reference_input()
            .iter()
            .any(|(text, _)| *text == "PRIVATE detached old package")
    );
    ui.discard_external_draft();
    assert!(!ui.npc_reference_dirty());
    let mount_before = ui.npc_reference_scope().unwrap();
    if let crate::workspace::Node::Pane {
        active_tab, tabs, ..
    } = &mut ui.model.workspace.as_mut().unwrap().state.working.tree
    {
        tabs[0].id = 17;
        *active_tab = Some(17);
    } else {
        panic!("expected fixture pane");
    }
    ui.sync_editors(false).unwrap();
    let new = ui.npc_reference_scope().unwrap();
    assert_ne!(mount_before.mount, new.mount);
    assert_eq!(ui.npc_reference.as_ref().unwrap().scope(), &new);
    ui.begin_npc_edit(&new);
    ui.npc_reference
        .as_mut()
        .unwrap()
        .test_show_optional(crate::npc_private_reference::Section::Narrative);
    let input = ui
        .npc_reference
        .as_ref()
        .unwrap()
        .test_narrative_input(ReferenceField::Voice);
    ui.model.pending = Some(PendingAction::Close);
    assert!(!ui.npc_reference_panel_allowed());
    ui.model.pending = None;
    ui.shell_mode = shell::Mode::Presenter;
    ui.generation += 1;
    ui.npc_reference_input(&input)
        .replace_text("PRIVATE detached old host");
    assert!(ui.npc_reference_detached_dirty());
    assert!(
        ui.npc_reference
            .as_ref()
            .unwrap()
            .retained_fields()
            .next()
            .is_none()
    );
    assert!(ui.candidate_editor().is_err());
}

#[test]
fn private_artwork_render_yields_to_explicit_clipboard_selection() {
    use serde_json::json;
    let mut ui = npc_editor_fixture();
    ui.model.active_path = Some("/tmp/synthetic.campaign".into());
    let lifecycle_scope = ui.focused_record_scope().unwrap();
    ui.model.lifecycle_panel = Some(
        LifecyclePanel::new(
            lifecycle_scope.clone(),
            LifecycleRecordResponse {
                revision: lifecycle_scope.revision,
                record: crate::record_lifecycle_view::LifecycleSummary {
                    target: lifecycle_scope.target,
                    name: "Synthetic scout".into(),
                    name_truncated: false,
                    status: RecordStatus::Active,
                },
            },
        )
        .unwrap(),
    );
    let record = ui.model.editor_record.as_mut().unwrap();
    record.record["presentation"]["banner"] = json!({
        "type":"img", "url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="
    });
    let notes = record.record["notes"].clone();
    ui.loaded_editor = Some(record.clone());
    assert!(ui.private_artwork_scope().is_some());
    let scope = ui.current_note_scopes().pop().unwrap();
    let doc = crate::rich_notes::RichNoteDocument::from_value(notes).unwrap();
    let selection = note_media::Selection::new(
        scope.clone(),
        &doc,
        crate::rich_notes::NotePath::root(0),
        note_media::Edit::InsertAfter,
    )
    .unwrap();
    let mut clipboard = note_media::Draft::new(selection);
    let pending = clipboard.start_clipboard(&scope, &doc).unwrap();
    ui.note_clipboard_pending = Some(Box::new(pending));
    let (wake, events) = std::sync::mpsc::channel();
    let mut worker = Worker::start(
        || Ok(()),
        |_, mut task: Task| {
            (task.operation)(&mut task.model).unwrap();
            Ok(success_outcome(task.model))
        },
        move || {
            let _ = wake.send(());
        },
    )
    .unwrap();
    events.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(worker.poll().unwrap(), Some(Event::Ready)));
    ui.worker = Some(worker);
    assert!(!ui.process_artwork_render());
    assert!(ui.worker.as_ref().unwrap().outstanding().is_none());
    assert!(ui.artwork_render_attempt.is_none());
    ui.note_clipboard_pending = None;
    assert!(ui.process_artwork_render());
    assert!(matches!(
        ui.note_media_pending,
        Some(NoteMediaPending::Artwork(_))
    ));
    events.recv_timeout(Duration::from_secs(5)).unwrap();
    let worker = ui.worker.as_mut().unwrap();
    let Some(Event::Completed(receipt)) = worker.poll().unwrap() else {
        panic!("expected private artwork result")
    };
    ui.adopt(receipt.ticket, receipt.result.unwrap());
    assert!(ui.artwork_render_cache.is_some());
    let worker = ui.worker.as_mut().unwrap();
    worker.shutdown();
    let deadline = Instant::now() + Duration::from_secs(5);
    while worker.try_join().is_none() {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
}

#[test]
fn private_note_scope_requires_exact_active_owner_and_gm_mode() {
    let mut ui = npc_editor_fixture();
    ui.model.active_path = Some("/tmp/synthetic.campaign".into());
    let lifecycle_scope = ui.focused_record_scope().unwrap();
    let lifecycle = LifecyclePanel::new(
        lifecycle_scope.clone(),
        LifecycleRecordResponse {
            revision: lifecycle_scope.revision,
            record: crate::record_lifecycle_view::LifecycleSummary {
                target: lifecycle_scope.target,
                name: "Synthetic scout".into(),
                name_truncated: false,
                status: RecordStatus::Active,
            },
        },
    )
    .unwrap();
    ui.model.lifecycle_panel = Some(lifecycle.clone());
    let scopes = ui.current_note_scopes();
    assert_eq!(scopes.len(), 1);
    assert_eq!(scopes[0].owner.id(), "npc-1");
    assert!(ui.note_editors(&scopes[0].owner).is_some());
    let other = note_media::Owner::Npc {
        record_id: "different".into(),
    };
    assert!(ui.note_editors(&other).is_none());
    assert!(ui.note_editors_mut(&other).is_none());
    assert!(ui.refresh_note_bindings(&scopes));
    let artwork_scope = ui.artwork_scope().unwrap();
    ui.artwork_editor
        .begin(
            artwork_scope,
            artwork::Slot::NpcBanner,
            serde_json::json!({"id":"npc-1","presentation":{"banner":null}}),
            None,
        )
        .unwrap();
    let artwork_guard = ui.artwork_editor.guard().unwrap().clone();
    assert!(ui.current_note_scopes().is_empty());
    assert!(!ui.note_structure_allowed());
    assert!(ui.refresh_note_bindings(&[]));
    assert!(ui.artwork_editor.discard(&artwork_guard));
    assert_eq!(ui.current_note_scopes(), scopes);
    assert!(ui.refresh_note_bindings(&scopes));
    ui.model.lifecycle_panel = None;
    assert!(ui.current_note_scopes().is_empty());
    assert!(!ui.note_structure_allowed());
    assert!(ui.refresh_note_bindings(&[]));
    ui.model.lifecycle_panel = Some(lifecycle);
    assert_eq!(ui.current_note_scopes(), scopes);
    assert!(ui.refresh_note_bindings(&scopes));
    // Modal surfaces hide the focused owner; queued note image actions
    // and old field callbacks must not remain admitted beneath them.
    ui.show_keyboard_help = true;
    assert!(ui.current_note_scopes().is_empty());
    assert!(!ui.note_structure_allowed());
    ui.show_keyboard_help = false;
    ui.show_recovery = true;
    assert!(ui.current_note_scopes().is_empty());
    assert!(!ui.note_structure_allowed());
    ui.show_recovery = false;
    let palette_scope = ui.palette_scope().unwrap();
    ui.palette = Some(palette::Palette::new(
        palette_scope,
        1,
        palette::Kind::Search,
    ));
    assert!(ui.current_note_scopes().is_empty());
    assert!(!ui.note_structure_allowed());
    ui.palette = None;
    ui.model.pending = Some(PendingAction::Close);
    assert!(ui.current_note_scopes().is_empty());
    assert!(!ui.note_structure_allowed());
    ui.model.pending = None;
    ui.shell_mode = shell::Mode::Presenter;
    assert!(ui.current_note_scopes().is_empty());
    assert!(!ui.note_structure_allowed());
    assert!(ui.refresh_note_bindings(&[]));
    ui.shell_mode = shell::Mode::Gm;
    ui.model.active_path = Some("/tmp/new-synthetic.campaign".into());
    ui.generation += 1;
    assert_ne!(ui.current_note_scopes(), scopes);
}
#[test]
fn note_copy_authority_revokes_before_transient_modal_can_close_or_stop() {
    let ui = npc_editor_fixture();
    let mut rt = rune::Runtime::new(ui, crate::view, (1200., 900.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    let original = rt.state.note_copy_epoch.issue();
    assert!(original.current());
    // Deliberately open and close within one update, before any poll can
    // observe the modal. An old rendered selection provider must fail.
    rt.update(|s, tx| {
        s.open_palette(palette::Kind::Search, tx);
        let epoch = s.palette.as_ref().unwrap().epoch;
        assert!(!original.current());
        s.close_palette(epoch, tx);
        assert!(!original.current());
    });
    settle_inventory(&mut rt);
    let current = rt.state.note_copy_epoch.issue();
    assert!(current.current() && !original.current());
    rt.state.toggle_recovery_surface();
    assert!(!current.current());
    rt.state.toggle_recovery_surface();
    let stop = rt.state.note_copy_epoch.issue();
    rt.state.request_stop();
    assert!(!stop.current());

    // The session main-field editors survive an explicit read/edit
    // toggle, so the shared authority must retire synchronously.
    let mut session = session_place_fixture();
    session.toggle_session_places();
    assert!(!session.show_session_places && !session.session_editor.editing());
    let read = session.note_copy_epoch.issue();
    session.set_session_mode(true);
    assert!(session.session_editor.editing() && !read.current());
    let editing = session.note_copy_epoch.issue();
    session.set_session_mode(true);
    assert!(editing.current(), "no-op mode choice must not revoke");
    session.set_session_mode(false);
    assert!(!session.session_editor.editing() && !editing.current());
}
#[test]
fn docking_adapter_rejects_stale_geometry_and_hidden_mode_without_host_action() {
    let mut ui = npc_editor_fixture();
    if let crate::workspace::Node::Pane { tabs, .. } =
        &mut ui.model.workspace.as_mut().unwrap().state.working.tree
    {
        let mut other = tabs[0].clone();
        other.id = 4;
        other.destination = crate::workspace::Destination::Inventory {};
        tabs.push(other);
    } else {
        panic!("synthetic pane");
    }
    assert!(ui.dock_allowed());
    let scope = ui.dock_scope().unwrap();
    let pane = docking::Pane {
        id: 2,
        body: docking::Rect {
            x: 10.,
            y: 100.,
            width: 300.,
            height: 300.,
        },
        tabs: vec![3, 4],
    };
    let sequence = ui.dock_event_sequence;
    let status = ui.status.clone();
    let read = || DockRead {
        scope: scope.clone(),
        sequence,
        source: 2,
        index: 1,
        tab: 4,
        point: Some([304., 250.]),
        event: DockEvent::Hover,
        remaining: 0,
        panes: vec![pane.clone()],
        missing: false,
    };
    ui.finish_dock_read(read());
    assert!(matches!(
        ui.docking_preview(2),
        Some(docking::Intent::Split {
            edge: docking::Edge::Right,
            ..
        })
    ));
    assert_eq!(ui.status, status);
    ui.dock_measurement(2, [10., 100., 310., 300.], 1.);
    assert!(ui.docking_preview(2).is_none());
    let mut released = read();
    released.event = DockEvent::Release;
    ui.finish_dock_read(released);
    assert_eq!(ui.status, status);
    assert!(!ui.busy());
    ui.toggle_shell_mode();
    assert_eq!(ui.shell_mode, shell::Mode::Presenter);
    assert!(!ui.dock_allowed());
}
#[test]
fn gm_directory_controls_move_once_between_sidebar_and_toolbar_without_changing_dirty_admission() {
    use crate::{draft_navigation::Intent, workspace::DirectoryKind};
    let directory_keys = [
        "workspace-search",
        "workspace-archive",
        "workspace-characters",
        "workspace-maps",
        "workspace-locations",
        "workspace-factions",
        "workspace-items",
        "workspace-inventory",
        "workspace-sessions",
        "workspace-threads",
        "workspace-scenes",
    ];
    for open in [true, false] {
        let mut ui = npc_editor_fixture();
        ui.model
            .workspace
            .as_mut()
            .unwrap()
            .state
            .working
            .sidebar
            .open = open;
        // A click must still invoke the existing dirty navigation transition,
        // not dispatch an immediate host workspace action.
        ui.model
            .description
            .replace_text("Private unresolved local draft");
        assert!(ui.draft_dirty() && ui.workspace_action_controls_enabled());
        let mut rt = rune::Runtime::new(ui, crate::view, (1500., 1000.), rune::Env::new(true, 1.));
        settle_inventory(&mut rt);
        let elements = rt.elements();
        for key in directory_keys {
            assert_eq!(
                elements
                    .iter()
                    .filter(|e| e.key.as_deref() == Some(key) && !e.exiting)
                    .count(),
                1,
                "unique directory action {key}, sidebar open={open}"
            );
        }
        assert_eq!(rt.find("gm-sidebar-directories").is_some(), open);
        assert_eq!(rt.find("npc-name").is_some(), open);
        for key in [
            "workspace-reopen",
            "workspace-status",
            "layout-name",
            "new-layout",
        ] {
            assert!(
                rt.find(key).is_some(),
                "existing non-directory toolbar action {key}"
            );
        }

        let (x, y) = rt
            .find("workspace-characters")
            .expect("reachable directory navigation");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle_inventory(&mut rt);
        let transition = rt
            .state
            .draft_transition
            .as_ref()
            .expect("explicit dirty decision");
        assert!(matches!(
            &transition.intent,
            Intent::Workspace(WorkspaceAction::Open {
                destination: Destination::Directory {
                    directory: DirectoryKind::Characters
                },
                pane_id: None,
            })
        ));
        assert!(!transition.waiting());
        let epoch = transition.epoch;
        rt.state.confirm_draft_transition(epoch, Decision::Cancel);
        settle_inventory(&mut rt);
        assert!(rt.state.draft_transition.is_none());
        assert_eq!(rt.state.model.revision, 7);
        assert_eq!(rt.state.description.text, "Private unresolved local draft");
        assert_eq!(
            rt.state
                .model
                .workspace
                .as_ref()
                .unwrap()
                .workspace_revision,
            1
        );
    }
}

#[test]
fn gm_sidebar_directory_actions_stay_mounted_but_reject_during_passive_checkpoint() {
    let mut ui = npc_editor_fixture();
    held_edit_test_setup(&mut ui);
    let release = hold_test_worker(&mut ui);
    let ticket = mark_test_elapsed(&mut ui);
    assert!(!ui.workspace_action_controls_enabled());
    let mut rt = rune::Runtime::new(ui, crate::view, (1500., 1000.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    assert!(rt.find("gm-sidebar-directories").is_some());
    let (x, y) = rt
        .find("workspace-characters")
        .expect("mounted disabled sidebar action");
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    assert!(rt.state.draft_transition.is_none());
    assert_eq!(
        rt.state
            .model
            .workspace
            .as_ref()
            .unwrap()
            .workspace_revision,
        1
    );
    assert_eq!(
        rt.state.worker.as_ref().unwrap().outstanding(),
        Some(&ticket)
    );
    rt.state.heartbeat_pending = None;
    release_test_worker(&mut rt.state, release);
}

#[test]
fn sidebar_scope_rejects_stale_mode_and_dirty_text_and_uses_independent_default() {
    let mut ui = npc_editor_fixture();
    assert_eq!(ui.sidebar_preference().width, 240.);
    ui.model.workspace.as_mut().unwrap().can_go_back = true;
    let first_nav = ui.gm_shell_nav_scope().expect("GM navigation ready");
    let status = ui.status.clone();
    ui.model.active_path = Some("/synthetic/new.campaign".into());
    ui.gm_shell_nav(Some(&first_nav), crate::workspace::Direction::Back);
    assert_eq!(
        ui.status, status,
        "same revision and mode but different path cannot dispatch"
    );
    ui.model.active_path = None;
    ui.model.campaign.as_mut().unwrap().id = "new-campaign".into();
    ui.model.workspace.as_mut().unwrap().campaign_id = "new-campaign".into();
    ui.gm_shell_nav(Some(&first_nav), crate::workspace::Direction::Back);
    assert_eq!(
        ui.status, status,
        "same revision and mode but different campaign cannot dispatch"
    );
    ui.model.campaign.as_mut().unwrap().id = "campaign".into();
    ui.model.workspace.as_mut().unwrap().campaign_id = "campaign".into();
    let gm = ui.sidebar_scope().expect("GM sidebar ready");
    ui.sidebar_drag = Some(sidebar::DragState::new(gm.clone(), 1));
    assert!(!ui.shell_mode_allowed());
    assert!(!ui.palette_allowed());
    ui.sidebar_drag = None;
    ui.toggle_shell_mode();
    assert_eq!(ui.sidebar_preference(), Sidebar::default());
    let current = ui
        .sidebar_scope()
        .expect("Presenter default supported pending discovery");
    assert_ne!(current, gm);
    let status = ui.status.clone();
    ui.change_sidebar(
        Some(&gm),
        Sidebar {
            open: false,
            width: 240.,
        },
    );
    assert_eq!(ui.status, status);
    assert!(!ui.busy());
    ui.presenter_sidebar_support = Some(false);
    assert!(ui.sidebar_scope().is_none());
    assert_eq!(ui.sidebar_preference(), Sidebar::default());
    ui.toggle_shell_mode();
    assert_eq!(ui.sidebar_preference().width, 240.);
    assert!(
        ui.sidebar_scope().is_some(),
        "old host GM action unaffected"
    );
    ui.model.description.text = "retained private edit".into();
    assert!(ui.sidebar_scope().is_none());
    assert!(!ui.shell_mode_allowed());
}
#[test]
fn stopped_play_prompts_before_output_and_ack_mode_switch_never_discards_late_draft() {
    let mut ui = npc_editor_fixture();
    ui.model.active_path = Some("/tmp/synthetic.campaign".into());
    ui.model.presenter = Some(
        serde_json::from_value(serde_json::json!({
            "campaignId":"campaign","presentationRevision":7,"status":"stopped",
            "checkpointPaused":false,"elapsedMs":0,
            "liveSelection":{"kind":"blank"},"nextSelection":{"kind":"blank"},
            "live":{"kind":"blank"},"next":{"kind":"blank"}
        }))
        .unwrap(),
    );
    let workspace_revision = ui.workspace.as_ref().unwrap().workspace_revision;
    ui.model
        .description
        .replace_text("PRIVATE unresolved local description");
    assert!(ui.draft_dirty());
    assert!(ui.presenter_action_enabled(PresenterAction::Play));
    ui.present(PresenterAction::Play);
    let transition = ui.draft_transition.as_ref().unwrap();
    assert!(matches!(
        transition.intent,
        crate::draft_navigation::Intent::Play
    ));
    let epoch = transition.epoch;
    assert_eq!(ui.shell_mode, shell::Mode::Gm);
    assert!(ui.output_ticket.is_none() && ui.player_window.is_none());
    assert!(!ui.model.active());
    ui.confirm_draft_transition(epoch, Decision::Cancel);
    assert!(ui.draft_transition.is_none());
    assert_eq!(ui.description.text, "PRIVATE unresolved local description");
    // An accepted output may race a late editor callback: mode adoption is
    // still local and must not discard it. The actual Play acknowledgement
    // and window guards are exercised in the independent GUI proof.
    ui.model.status = "Accepted Play".into();
    ui.transition_shell_after_output(shell::Mode::Presenter);
    assert_eq!(ui.shell_mode, shell::Mode::Gm);
    assert_eq!(ui.description.text, "PRIVATE unresolved local description");
    assert!(ui.status.contains("Local draft retained"));
    ui.discard_external_draft();
    assert!(!ui.draft_dirty());
    ui.model.status = "Accepted Play".into();
    ui.transition_shell_after_output(shell::Mode::Presenter);
    assert_eq!(ui.shell_mode, shell::Mode::Presenter);
    assert_eq!(ui.status, "Accepted Play");
    ui.model.status = "Accepted Stop".into();
    ui.transition_shell_after_output(shell::Mode::Gm);
    assert_eq!(ui.shell_mode, shell::Mode::Gm);
    assert_eq!(ui.status, "Accepted Stop");
    assert_eq!(
        ui.workspace.as_ref().unwrap().workspace_revision,
        workspace_revision
    );
    assert_eq!(ui.presenter.as_ref().unwrap().presentation_revision, 7);
}

#[test]
fn sticky_stop_cancels_pending_play_prompt_and_drains_authorized_apply_or_save() {
    use crate::draft_navigation::{Intent, Phase};
    let mut ui = npc_editor_fixture();
    ui.model.active_path = Some("/tmp/synthetic-stop-pending-play.campaign".into());
    ui.model.presenter = Some(
        serde_json::from_value(serde_json::json!({
            "campaignId":"campaign","presentationRevision":7,"status":"stopped",
            "checkpointPaused":false,"elapsedMs":0,
            "liveSelection":{"kind":"blank"},"nextSelection":{"kind":"blank"},
            "live":{"kind":"blank"},"next":{"kind":"blank"}
        }))
        .unwrap(),
    );
    const DRAFT: &str = "PRIVATE retained despite Stop";
    ui.model.description.replace_text(DRAFT);
    ui.present(PresenterAction::Play);
    assert!(
        ui.draft_transition.as_ref().is_some_and(|t| {
            matches!(t.intent, Intent::Play) && matches!(t.phase, Phase::Prompt)
        })
    );
    ui.request_stop();
    assert!(ui.draft_transition.is_none());
    assert!(ui.stop_requested && ui.stop_canceled_play);
    assert_eq!(ui.description.text, DRAFT);
    assert!(ui.status.starts_with("Pending Play canceled."));
    assert!(ui.output_ticket.is_none() && ui.player_window.is_none());
    assert!(!ui.poll_draft_transition());

    // Simulate a fresh already-authorized transition in the fixture. A
    // real worker owns the accepted ticket and remains busy during Stop;
    // the test transport intentionally has no host or persistence side effect.
    for saving in [false, true] {
        ui.stop_requested = false;
        ui.stop_canceled_play = false;
        ui.present(PresenterAction::Play);
        assert!(ui.draft_transition.is_some());
        let release = hold_test_worker(&mut ui);
        let ticket = ui.worker.as_ref().unwrap().outstanding().unwrap().clone();
        ui.draft_transition.as_mut().unwrap().phase = if saving {
            Phase::Saving(ticket.clone())
        } else {
            Phase::Applying(ticket.clone())
        };
        ui.request_stop();
        assert!(ui.draft_transition.is_none());
        assert!(ui.stop_requested && ui.stop_canceled_play);
        assert_eq!(ui.worker.as_ref().unwrap().outstanding(), Some(&ticket));
        assert_eq!(ui.description.text, DRAFT);
        assert!(ui.output_ticket.is_none() && ui.player_window.is_none());
        release_test_worker(&mut ui, release);
        assert!(
            !ui.poll_draft_transition(),
            "drained phase cannot dispatch Play or Save"
        );
    }
}

#[test]
fn shell_modes_readiness_and_late_private_draft_stay_local() {
    use serde_json::json;
    let mut empty = State::new();
    empty.starting = false;
    for a in [
        PresenterAction::Play,
        PresenterAction::Pause,
        PresenterAction::Resume,
        PresenterAction::Discard,
        PresenterAction::New,
        PresenterAction::Stop,
    ] {
        assert!(!empty.presenter_action_enabled(a));
    }
    let mut ui = npc_editor_fixture();
    ui.model.active_path = Some("/tmp/synthetic.campaign".into());
    ui.model.presenter=Some(serde_json::from_value(json!({"campaignId":"campaign","presentationRevision":7,"status":"stopped","checkpointPaused":false,"elapsedMs":0,
        "liveSelection":{"kind":"blank"},"nextSelection":{"kind":"blank"},"live":{"kind":"blank"},"next":{"kind":"blank"}})).unwrap());
    assert!(ui.presenter_action_enabled(PresenterAction::Play));
    assert!(ui.presenter_action_enabled(PresenterAction::Stop));
    assert!(!ui.presenter_action_enabled(PresenterAction::Pause));
    assert!(!ui.presenter_action_enabled(PresenterAction::Resume));
    let intent = ui.stage_intent(StageSelection::Blank {}).unwrap();
    let workspace_revision = ui.workspace.as_ref().unwrap().workspace_revision;
    let revision = ui.presenter.as_ref().unwrap().presentation_revision;
    ui.toggle_shell_mode();
    assert_eq!(ui.shell_mode, shell::Mode::Presenter);
    assert_eq!(
        ui.workspace.as_ref().unwrap().workspace_revision,
        workspace_revision
    );
    assert_eq!(
        ui.presenter.as_ref().unwrap().presentation_revision,
        revision
    );
    let status = ui.status.clone();
    ui.apply_stage_intent(intent);
    assert_eq!(ui.status, status, "stale mode callback must not submit");
    ui.model.description.text = "late private draft".into();
    assert!(ui.reveal_late_gm_draft());
    assert_eq!(ui.shell_mode, shell::Mode::Gm);
    assert_eq!(ui.model.description.text, "late private draft");
    assert!(!ui.shell_mode_allowed());
    ui.toggle_shell_mode();
    assert_eq!(ui.shell_mode, shell::Mode::Gm);
}
fn npc_test_view(state: &State, _: &mut rune::Cx<State>) -> rune::El {
    let kit = rune_kit::Kit::neutral(true);
    if state.editor_conflict.is_some() {
        crate::workspace_view::recovery_editor(state, &kit)
    } else {
        crate::editor(state, &kit, 2, rune::col())
    }
}
fn type_npc(runtime: &mut rune::Runtime<State>, key: &str, text: &str) {
    let (x, y) = runtime.find(key).expect("mounted NPC field");
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    settle_inventory(runtime);
    runtime.paste(text);
    settle_inventory(runtime);
}
#[test]
fn retained_trait_and_detached_input_are_visible_and_captured_privately() {
    let mut ui = npc_reference_fixture();
    let scope = ui.npc_reference_scope().unwrap();
    ui.begin_npc_edit(&scope);
    let draft = ui.npc_reference.as_mut().unwrap();
    let id = draft.test_add_trait();
    let input = draft.test_trait_name_input(id);
    ui.npc_reference_input(&input)
        .replace_text("PRIVATE retained trait");
    ui.npc_reference.as_mut().unwrap().test_add_trait(); // retire old generation
    let stale = ui.npc_reference_input(&input);
    stale.replace_text("PRIVATE detached trait input");
    stale.ime(&rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    assert!(ui.npc_reference_dirty() && ui.npc_reference_detached_dirty());
    let fields = ui.recovery_buffer_fields();
    assert!(
        fields
            .iter()
            .any(|(label, value)| label.contains("Private trait")
                && value == "PRIVATE retained trait")
    );
    assert!(fields.iter().any(
        |(label, value)| label.contains("Detached private reference input")
            && value == "PRIVATE detached trait input"
    ));
    assert!(fields.iter().any(
        |(label, value)| label.contains("Detached private reference input")
            && label.contains("composition")
            && value == "未確定"
    ));
    let unique = fields
        .iter()
        .map(|(label, _)| label)
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(unique.len(), fields.len());
    ui.editor_conflict = Some("Retain private draft".into());
    let mut rt = rune::Runtime::new(ui, npc_test_view, (1450., 2400.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    assert!(rt.find("retained-npc-trait-0").is_some());
    assert!(
        rt.find("retained-npc-reference-detached-0").is_some()
            || rt.find("retained-npc-reference-detached-1").is_some()
    );
    assert!(
        rt.find("retained-npc-reference-detached-preedit-0")
            .is_some()
            || rt
                .find("retained-npc-reference-detached-preedit-1")
                .is_some()
    );
}

#[test]
fn npc_page_read_default_explicit_edit_cancel_and_pane_measurement() {
    let mut ui = npc_reference_fixture();
    assert!(!ui.npc_editing());
    // Actual pane geometry, not global runtime dimensions.
    ui.dock_measurement(2, [0., 0., 899., 2000.], 1.);
    let mut rt = rune::Runtime::new(ui, npc_test_view, (1500., 2000.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    assert!(rt.find("npc-stacked-dossier").is_some());
    assert!(rt.find("description-read").is_some());
    assert!(rt.find("npc-page-actions").is_some());
    assert!(rt.find("npc-name-edit-hint").is_none());
    assert!(rt.find("npc-edit").is_some());
    assert!(rt.find("apply").is_none());
    assert!(rt.find("description-field").is_none());
    assert!(rt.find("npc-reference-gm-background").is_none());
    assert!(rt.find("npc-notes-structure-toggle").is_none());
    rt.state.dock_measurement(2, [0., 0., 900., 2000.], 1.);
    rt.invalidate();
    settle_inventory(&mut rt);
    assert!(rt.find("npc-wide-dossier").is_some());
    assert!(rt.find("npc-narrative-column").is_some());
    assert!(rt.find("npc-links-column").is_some());
    let scope = rt.state.npc_reference_scope().unwrap();
    assert!(rt.accessibility_action("npc-edit", rune::accesskit::Action::Click, None));
    settle_inventory(&mut rt);
    assert!(rt.state.npc_editing());
    assert!(rt.find("description-field").is_some());
    assert!(rt.find("npc-page-actions").is_some());
    assert!(rt.find("npc-name-edit-hint").is_some());
    assert!(rt.find("npc-edit").is_none());
    assert!(rt.find("apply").is_some());
    assert!(rt.find("npc-reference-gm-background").is_some());
    assert!(rt.find("npc-reference-stat-languages").is_some());
    rt.state
        .npc_description_scoped_lens(&scope)
        .replace_text("Local edit");
    assert!(rt.state.draft_dirty());
    assert!(rt.accessibility_action("discard", rune::accesskit::Action::Click, None));
    settle_inventory(&mut rt);
    assert!(!rt.state.npc_editing());
    assert!(!rt.state.draft_dirty());
    assert!(rt.find("npc-page-actions").is_some());
    assert!(rt.find("npc-name-edit-hint").is_none());
    assert!(rt.find("npc-edit").is_some());
    assert!(rt.find("apply").is_none());
    assert_eq!(rt.state.description.text, "Public");
    // Old callback cannot target the newly opened exact owner either.
    let next = rt.state.npc_reference_scope().unwrap();
    assert_ne!(scope, next);
    assert!(rt.accessibility_action("npc-edit", rune::accesskit::Action::Click, None));
    settle_inventory(&mut rt);
    assert!(rt.state.npc_editing());
    assert!(rt.find("apply").is_some());
    rt.state
        .npc_description_scoped_lens(&scope)
        .replace_text("Retained stale");
    assert_eq!(rt.state.description.text, "Public");
    assert_eq!(rt.state.stale_description.text, "Retained stale");
}

#[test]
fn npc_name_page_draft_ime_cancel_exact_ack_and_stale_mount() {
    let mut rt = rune::Runtime::new(
        npc_reference_fixture(),
        npc_test_view,
        (1500., 2200.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut rt);
    assert!(rt.find("npc-identity-name").is_none());
    let scope = rt.state.npc_reference_scope().unwrap();
    rt.state.begin_npc_edit(&scope);
    rt.invalidate();
    settle_inventory(&mut rt);
    let (x, y) = rt.find("npc-identity-name").expect("explicit name field");
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    rt.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    settle_inventory(&mut rt);
    assert!(rt.state.draft_dirty());
    assert!(
        rt.state
            .candidate_editor()
            .unwrap_err()
            .contains("composing the NPC name")
    );
    rt.ime(rune::Ime::Commit("確定".into()));
    settle_inventory(&mut rt);
    let (mode, mount) = rt.state.npc_page_epochs(&scope);
    rt.state
        .npc_name_lens(&scope, mode, mount)
        .replace_text("  Renamed guide  ");
    rt.state
        .npc_description_scoped_lens(&scope)
        .replace_text("New public");
    let submission = rt.state.candidate_editor().unwrap().unwrap();
    let EditorSubmission::Npc(n) = &submission else {
        panic!("NPC candidate");
    };
    assert_eq!(n.name, "Renamed guide");
    assert_eq!(n.name_input, "  Renamed guide  ");
    let expected = n.expected_record().unwrap();
    assert_eq!(expected["name"], "Renamed guide");
    assert_eq!(expected["presentation"]["playerDescription"], "New public");
    assert_eq!(expected["notes"], n.original.notes);
    assert!(n.matches_receipt(8, &expected));
    let mut wrong = expected.clone();
    wrong["name"] = serde_json::json!("Wrong");
    assert!(!n.matches_receipt(8, &wrong));
    rt.state.cancel_npc_edit(&scope);
    assert!(!rt.state.draft_dirty());
    assert_eq!(rt.state.npc_name_input().unwrap().text, "Scout");
    let next = rt.state.npc_reference_scope().unwrap();
    rt.state.begin_npc_edit(&next);
    rt.state
        .npc_name_lens(&scope, mode, mount)
        .replace_text("Detached old name");
    assert_eq!(rt.state.npc_name_input().unwrap().text, "Scout");
    assert!(rt.state.detect_late_reference());
    assert_eq!(rt.state.retained_npc_name()[1].0, "Detached old name");
    assert!(rt.state.candidate_editor().is_err());
}

#[test]
fn combined_npc_first_save_only_accepts_exact_new_package_receipt() {
    for scenario in 0..6 {
        let mut ui = npc_editor_fixture();
        let scope = ui.npc_reference_scope().unwrap();
        ui.npc_description_scoped_lens(&scope)
            .replace_text("Saved combined draft");
        let submission = ui.candidate_editor().unwrap().unwrap();
        let EditorSubmission::Npc(npc) = &submission else {
            panic!("NPC candidate");
        };
        let raw = npc.expected_record().unwrap();
        let accepted = AcceptedEditor {
            campaign_id: "campaign".into(),
            target: EditorTarget::Npc { id: "npc-1".into() },
            revision: 8,
            record: raw.clone(),
            item_fields: None,
            origin_inspection: None,
            places_inspection: None,
            public_card_inspection: None,
        };
        assert!(submission.matches_ack(&accepted));
        let guard = ui.guard();
        let mut model = ui.model.snapshot();
        let path = PathBuf::from("/synthetic/first.campaign");
        model.active_path = Some(path.clone());
        model.campaign_dirty = false;
        model.revision = if scenario == 4 { 10 } else { 9 };
        model.description = TextEdit::new("Saved combined draft");
        let saved: NpcRecord = serde_json::from_value(raw).unwrap();
        model.selected = Some(saved.clone());
        model.campaign.as_mut().unwrap().npcs = vec![saved];
        let lifecycle_scope = model.focused_record_scope().unwrap();
        model.lifecycle_panel = Some(
            LifecyclePanel::new(
                lifecycle_scope.clone(),
                LifecycleRecordResponse {
                    revision: lifecycle_scope.revision,
                    record: crate::record_lifecycle_view::LifecycleSummary {
                        target: lifecycle_scope.target,
                        name: "Scout".into(),
                        name_truncated: false,
                        status: RecordStatus::Active,
                    },
                },
            )
            .unwrap(),
        );
        let mut post_save_owner = accepted.clone();
        post_save_owner.revision = model.revision;
        if scenario == 5 {
            post_save_owner.record["name"] = serde_json::json!("Unrelated host readback");
        }
        model.editor_record = Some(post_save_owner);
        model.editor_ack = Some(EditorAck {
            first_saved_path: match scenario {
                1 => None,
                2 => Some(PathBuf::from("/synthetic/other.campaign")),
                _ => Some(path.clone()),
            },
            submission,
            accepted,
        });
        if scenario == 3 {
            ui.npc_description_scoped_lens(&scope)
                .replace_text("Retain late input");
        }
        ui.adopt(
            crate::host_worker::Ticket { id: 1, guard },
            success_outcome(model),
        );
        assert_eq!(ui.active_path.as_ref(), Some(&path));
        if scenario == 0 {
            assert!(ui.editor_conflict.is_none(), "{:?}", ui.editor_conflict);
            assert!(!ui.draft_dirty());
            assert_eq!(ui.npc_reference_scope().unwrap().package_path, Some(path));
        } else {
            assert!(ui.editor_conflict.is_some(), "scenario {scenario}");
            if scenario == 3 {
                assert_eq!(ui.retained_npc_description(), Some("Retain late input"));
            }
        }
    }
}

#[test]
fn combined_npc_candidate_and_late_note_ack_preserve_raw_draft() {
    use serde_json::json;
    let mut rt = rune::Runtime::new(
        npc_editor_fixture(),
        npc_test_view,
        (850., 2000.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut rt);
    let name_scope = rt.state.npc_reference_scope().unwrap();
    let (mode, mount) = rt.state.npc_page_epochs(&name_scope);
    rt.state
        .npc_name_lens(&name_scope, mode, mount)
        .replace_text("Submitted name");
    type_npc(&mut rt, "description-field", " updated");
    type_npc(&mut rt, "npc-notes-leaf-0-c0", " clue");
    let ui = &mut rt.state;
    let submission = ui.candidate_editor().unwrap().unwrap();
    let EditorSubmission::Npc(npc) = &submission else {
        panic!("combined NPC candidate");
    };
    assert_eq!(npc.name, "Submitted name");
    assert_eq!(npc.description, "Public updated");
    assert_eq!(npc.notes[0]["children"][0]["text"], "Secret clue");
    assert_eq!(
        npc.notes[0]["children"][0]["futureMark"],
        json!({"keep":true})
    );
    assert_eq!(npc.notes[1], npc.original.notes[1]);
    let guard = ui.guard();
    let mut model = ui.model.snapshot();
    let mut accepted = serde_json::to_value(&npc.original).unwrap();
    accepted["name"] = json!(npc.name);
    accepted["presentation"]["playerDescription"] = json!(npc.description);
    accepted["notes"] = npc.notes.clone();
    let response = AcceptedEditor {
        campaign_id: "campaign".into(),
        target: EditorTarget::Npc { id: "npc-1".into() },
        revision: 8,
        record: accepted.clone(),
        item_fields: None,
        origin_inspection: None,
        places_inspection: None,
        public_card_inspection: None,
    };
    assert!(submission.matches_ack(&response));
    model.revision = 8;
    model.campaign_dirty = true;
    model.description = TextEdit::new(npc.description.clone());
    model.selected = Some(serde_json::from_value(accepted).unwrap());
    model.editor_record = Some(response.clone());
    model.editor_ack = Some(EditorAck {
        first_saved_path: None,
        submission,
        accepted: response,
    });
    rt.state
        .npc_name_lens(&name_scope, mode, mount)
        .replace_text("Submitted name later");
    type_npc(&mut rt, "description-field", " later");
    type_npc(&mut rt, "npc-notes-leaf-0-c0", " later");
    rt.state.adopt(
        crate::host_worker::Ticket { id: 1, guard },
        success_outcome(model),
    );
    assert_eq!(rt.state.revision, 8);
    assert!(rt.state.npc_notes.is_dirty());
    assert!(rt.state.editor_conflict.is_some());
    assert_eq!(rt.state.retained_npc_name()[0].0, "Submitted name later");
    assert_eq!(
        rt.state.npc_notes.candidate().unwrap().as_value()[0]["children"][0]["text"],
        "Secret clue later"
    );
    assert_eq!(
        rt.state.retained_npc_description(),
        Some("Public updated later")
    );
    rt.invalidate();
    settle_inventory(&mut rt);
    assert!(rt.find("retained-npc-name-0").is_some());
    assert!(rt.find("retained-npc-description").is_some());
    assert!(rt.find("retained-npc-notes-leaf-0-c0").is_some());
}

#[test]
fn stale_npc_description_callback_cannot_edit_new_record_when_note_mount_fails() {
    use serde_json::json;
    let mut ui = npc_editor_fixture();
    let epoch = ui.npc_epoch;
    let replacement:NpcRecord=serde_json::from_value(json!({"id":"npc-2","name":"Other","notes":[],"presentation":{"playerDescription":"Other public"}})).unwrap();
    ui.model.revision = 8;
    ui.model.selected = Some(replacement.clone());
    ui.model.description = TextEdit::new(replacement.public_description());
    let status=serde_json::to_value(json!({
        "campaignId":"campaign","workspaceRevision":2,"persisted":true,"layoutDirty":false,"canGoBack":true,"canGoForward":false,
        "state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"}],"working":{"focusedPane":2,"sidebar":{"open":true,"width":240},
            "tree":{"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,"destination":{"kind":"record","recordKind":"npc","recordId":"npc-2"},"position":{}}]}}}
    })).unwrap();
    // The old note editor remains if the new record has an invalid document.
    ui.model.workspace = Some(serde_json::from_value(status).unwrap());
    ui.model.editor_record = Some(AcceptedEditor {
        campaign_id: "campaign".into(),
        target: EditorTarget::Npc { id: "npc-2".into() },
        revision: 8,
        record: serde_json::to_value(replacement).unwrap(),
        item_fields: None,
        origin_inspection: None,
        places_inspection: None,
        public_card_inspection: None,
    });
    assert!(ui.sync_editors(false).is_err());
    ui.npc_description_lens(epoch).text = "late old callback".into();
    assert_eq!(ui.model.description.text, "Other public");
}

#[test]
fn confirmed_stop_then_exit_rechecks_late_npc_description_and_detached_recovery() {
    let mut rt = rune::Runtime::new(
        npc_editor_fixture(),
        npc_test_view,
        (850., 750.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut rt);
    let guard = rt.state.guard();
    rt.state.submitted_editor_generation = rt.state.editor_generation;
    rt.state.confirmed_exit_after_stop = Some(true);
    let mut model = rt.state.model.snapshot();
    model.exit_ready = None;
    let mut outcome = success_outcome(model);
    outcome.stopping = true;
    type_npc(&mut rt, "description-field", " late");
    rt.state
        .adopt(crate::host_worker::Ticket { id: 1, guard }, outcome);
    assert!(rt.state.model.exit_ready.is_none());
    assert!(matches!(
        rt.state.pending,
        Some(PendingAction::Exit { quit: true })
    ));
    assert_eq!(rt.state.retained_npc_description(), Some("Public late"));
    rt.state.model.pending = None;
    rt.state.recovery_draft = Some("Detached description".into());
    assert!(!rt.state.request_exit(true));
    assert!(matches!(
        rt.state.pending,
        Some(PendingAction::Exit { quit: true })
    ));
    assert_eq!(
        rt.state.retained_npc_description(),
        Some("Detached description")
    );
}

#[test]
fn obsolete_host_guard_never_adopts_stale_model_or_merges_cross_campaign_draft() {
    let mut ui = State::new();
    ui.model.campaign = Some(CampaignOverview {
        id: "current".into(),
        name: "Current".into(),
        statblock_field_set: None,
        npcs: vec![],
        locations: vec![],
        factions: vec![],
        record_lifecycle: Default::default(),
        sessions: vec![],
        threads: vec![],
        items: vec![],
        maps: vec![],
        creature_definitions: vec![],
        creature_instances: vec![],
        scenes: vec![],
    });
    ui.model.revision = 2;
    let mut guard = ui.guard();
    guard.host_generation += 1;
    let mut stale = Model::empty();
    stale.campaign = Some(CampaignOverview {
        id: "stale".into(),
        name: "Stale".into(),
        statblock_field_set: None,
        npcs: vec![],
        locations: vec![],
        factions: vec![],
        record_lifecycle: Default::default(),
        sessions: vec![],
        threads: vec![],
        items: vec![],
        maps: vec![],
        creature_definitions: vec![],
        creature_instances: vec![],
        scenes: vec![],
    });
    stale.revision = 99;
    ui.adopt(
        crate::host_worker::Ticket { id: 1, guard },
        Outcome {
            model: stale,
            error: None,
            uncertain: None,
            unavailable: None,
            unrecognized_ack: None,
            rejection: None,
            stopping: false,
            submitted_preview: PreviewMode::Live,
        },
    );
    assert_eq!(ui.model.campaign.as_ref().unwrap().id, "current");
    assert_eq!(ui.model.revision, 2);
    assert!(ui.failed);
    assert!(
        ui.model
            .status
            .contains("Stale host/campaign/revision result guard")
    );
}

#[test]
fn search_owner_stale_mode_layout_workspace_path_and_input_are_isolated() {
    use serde_json::json;
    let (mut model, _) = camera_model_fixture();
    model.active_map = None;
    model.workspace=Some(serde_json::from_value(json!({
        "campaignId":"test-campaign","workspaceRevision":9,"persisted":true,"layoutDirty":true,
        "canGoBack":false,"canGoForward":false,"state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"}],
        "working":{"focusedPane":2,"sidebar":{"open":true,"width":240},"tree":{"kind":"pane","id":2,
        "activeTab":3,"tabs":[{"id":3,"destination":{"kind":"directory","directory":"search"},"position":{}}]}}}
    })).unwrap());
    let mut state = State::new();
    state.starting = false;
    state.model = model;
    let owner = state.search_owner().unwrap();
    assert!(owner.matches_model(&state.model));
    state.mode_generation += 1;
    assert_ne!(state.search_owner().as_ref(), Some(&owner));
    state.search_lens(&owner, 0).replace_text("stale");
    assert_eq!(state.record_search.stale_input().text, "stale");
    let owner = state.search_owner().unwrap();
    state.model.workspace.as_mut().unwrap().workspace_revision += 1;
    assert!(!owner.matches_model(&state.model));
    let owner = state.search_owner().unwrap();
    state.model.active_path = Some(PathBuf::from("/tmp/another-synthetic.campaign"));
    assert!(!owner.matches_model(&state.model));
    let owner = state.search_owner().unwrap();
    state.shell_mode = shell::Mode::Presenter;
    assert!(state.search_owner().is_none());
    state.search_lens(&owner, 0).replace_text("detached");
    assert_eq!(state.record_search.stale_input().text, "detached");
}
fn camera_model_fixture() -> (Model, Camera) {
    use crate::maps::{MapRecord, MapVisibility, RasterImage, TokenList};
    use serde_json::json;
    let mut state = Model::empty();
    state.campaign = Some(CampaignOverview {
        id: "test-campaign".into(),
        name: "Synthetic".into(),
        statblock_field_set: None,
        npcs: vec![],
        locations: vec![],
        factions: vec![],
        record_lifecycle: Default::default(),
        sessions: vec![],
        threads: vec![],
        items: vec![],
        maps: vec![crate::client::MapRegistryEntry {
            id: "test-map".into(),
            name: "Synthetic".into(),
            location_ids: vec![],
            pins: vec![],
        }],
        creature_definitions: vec![],
        creature_instances: vec![],
        scenes: vec![],
    });
    state.revision = 1;
    let camera = Camera {
        x: 0.5,
        y: 0.5,
        zoom: 1.25,
    };
    let status:WorkspaceStatus=serde_json::from_value(json!({
        "campaignId":"test-campaign","workspaceRevision":1,"persisted":true,"layoutDirty":true,
        "canGoBack":false,"canGoForward":false,"state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"}],
        "working":{"focusedPane":2,"sidebar":{"open":true,"width":240},"tree":{"kind":"pane","id":2,
        "activeTab":3,"tabs":[{"id":3,"destination":{"kind":"record","recordKind":"map","recordId":"test-map"},
        "position":{"camera":camera}}]}}}
    })).unwrap();
    state.workspace = Some(status);
    state.active_map = Some(
        ActiveMap::new(
            3,
            1,
            MapResponse {
                revision: 1,
                raw_map: json!({}),
                map: MapRecord {
                    id: "test-map".into(),
                    name: "Synthetic".into(),
                    kind: "City".into(),
                    width: 4,
                    height: 4,
                    image: RasterImage {
                        kind: "img".into(),
                        url: "invalid-test-image".into(),
                    },
                    pins: vec![],
                    party: None,
                    visibility: MapVisibility::default(),
                },
            },
            TokenList {
                revision: 1,
                map_id: "test-map".into(),
                tokens: vec![],
            },
            None,
            Some(camera),
        )
        .unwrap(),
    );
    (state, camera)
}

#[test]
fn compound_atlas_mount_and_detached_input_cannot_bypass_explicit_draft() {
    use compound::{Choice, Event, Field};
    use serde_json::json;
    let (model, _) = camera_model_fixture();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    let mount = ui.model.creature_mount().unwrap();
    let scope = compound::Scope {
        host_generation: ui.generation,
        package_path: mount.path.clone(),
        campaign_id: mount.campaign_id.clone(),
        revision: ui.model.revision,
        layout_id: mount.layout,
        tab_id: mount.tab,
        map_id: mount.map_id.clone().unwrap(),
        mount_epoch: 1,
    };
    let catalog = compound::Catalog::new(
        scope.clone(),
        vec![],
        vec![Choice {
            id: "test-map".into(),
            name: "Synthetic".into(),
            archived: false,
        }],
        HashSet::from(["test-map".into()]),
    )
    .unwrap();
    let raw = json!({"id":"test-map","name":"Synthetic","width":4,"height":4,"pins":[],"visibility":{"pins":{}}});
    let accepted = compound::AcceptedMap::new(scope, raw, catalog).unwrap();
    ui.model.compound_loaded = Some((mount, accepted));
    ui.sync_compound_draft();
    let g = ui.compound_view_data().unwrap().guard();
    ui.compound_input(&g, Field::Name).text = "Private new garden".into();
    assert!(ui.draft_dirty() && ui.candidate_editor().is_err());
    ui.compound_event(g.clone(), Event::Cancel);
    assert!(!ui.draft_dirty() && ui.compound_view_data().is_none());
    ui.compound_input(&g, Field::Name).text = "Late detached private".into();
    assert!(
        ui.draft_dirty()
            && ui
                .retained_atlas_draft()
                .iter()
                .any(|v| v.contains("Late detached private"))
    );
    assert!(ui.candidate_editor().is_err());
    ui.discard_external_draft();
    assert!(!ui.compound_dirty());
}

#[test]
fn decoration_scope_and_local_incarnation_never_reuse_stale_callbacks() {
    use decorations::{AcceptedMap, Event, Field, Mode};
    use serde_json::json;
    let (model, _) = camera_model_fixture();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    let scope = ui.decoration_load_scope().unwrap();
    let mount = ui.model.creature_mount().unwrap();
    let raw = json!({"id":scope.map_id,"width":4,"height":4,"templates":[]});
    ui.model.active_map.as_mut().unwrap().raw_record = raw.clone();
    let list = serde_json::from_value(
        json!({"revision":scope.revision,"mapId":scope.map_id,"templates":[]}),
    )
    .unwrap();
    let accepted = AcceptedMap::new(
        scope.clone(),
        raw,
        list,
        HashSet::from(["test-map".into(), "   ".into()]),
        true,
    )
    .unwrap();
    ui.decoration_epoch = scope.mount_epoch;
    ui.model.decorations_loaded = Some((mount, accepted));
    ui.start_decoration(scope.clone(), Mode::Create);
    let old = ui.decoration_view_data().unwrap().guard();
    ui.decoration_event(old.clone(), Event::Cancel);
    ui.start_decoration(scope.clone(), Mode::Create);
    let current = ui.decoration_view_data().unwrap().guard();
    assert_ne!(current, old);
    ui.decoration_event(old.clone(), Event::Cancel);
    assert_eq!(ui.decoration_view_data().unwrap().guard(), current);
    ui.decoration_input(&old, Field::Size)
        .replace_text("Detached old input");
    assert!(ui.draft_dirty() && ui.candidate_editor().is_err());
    assert!(
        ui.retained_atlas_draft()
            .iter()
            .any(|v| v.contains("Detached old input"))
    );
    // Simulate a stale GM surface during a shell remount. No directory,
    // editable draft, prospective load, or late event can revive it.
    ui.shell_mode = shell::Mode::Presenter;
    ui.mode_generation += 1;
    assert!(ui.decoration_directory().is_none() && ui.decoration_load_scope().is_none());
    ui.decoration_event(current.clone(), Event::Cancel);
    assert!(ui.decoration_dirty());
    ui.shell_mode = shell::Mode::Gm;
    ui.mode_generation += 1;
    assert!(ui.decoration_directory().is_none());
    assert_ne!(ui.decoration_load_scope().unwrap(), scope);
    ui.discard_external_draft();
    assert!(!ui.decoration_dirty());
}

#[cfg(unix)]
#[test]
fn rejected_camera_checkpoint_reverts_and_null_position_resets_fit() {
    use crate::workspace::ViewPosition;
    let (mut state, camera) = camera_model_fixture();
    let tab = state
        .workspace
        .as_ref()
        .unwrap()
        .focused_tab()
        .unwrap()
        .clone();
    state.host = Some(Client::scripted_test_host(
        r#"IFS= read -r line
printf '%s\n' '{"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"Rejected synthetic position","data":{"code":"validation"}}}'
"#,
    ));
    state.zoom_map(1.25).unwrap();
    assert_ne!(state.active_map.as_ref().unwrap().canvas.camera(), camera);
    assert!(state.flush_map_camera().is_err());
    assert!(state.pending_camera.is_none());
    assert_eq!(state.active_map.as_ref().unwrap().canvas.camera(), camera);
    let reset = Tab {
        position: ViewPosition::default(),
        ..tab
    };
    state.sync_map_focus(Some(&reset), 1).unwrap();
    assert_eq!(
        state.active_map.as_ref().unwrap().canvas.camera(),
        Camera::default()
    );
}

#[test]
fn compact_camera_ack_keeps_newer_desire_and_in_progress_middle_pan() {
    use crate::map_canvas::{PointerMode, Viewport};
    use crate::workspace::Node;
    let (model, initial) = camera_model_fixture();
    let mut ui = State::new();
    ui.starting = false;
    ui.model = model;
    ui.sync_camera_queue().unwrap();
    let scope = ui.camera_scope().unwrap();
    let now = Instant::now();
    let first = Camera {
        zoom: 2.,
        ..initial
    };
    let second = Camera {
        zoom: 3.,
        ..initial
    };
    ui.record_camera(&scope, first, now).unwrap();
    let queue = ui.camera_queue.as_mut().unwrap();
    let attempt = queue
        .begin(&queue.accepted().clone(), now, true)
        .unwrap()
        .unwrap();
    ui.camera_pending = Some(attempt.clone());
    let ticket = crate::host_worker::Ticket {
        id: 1,
        guard: ui.guard(),
    };
    assert!(ui.camera_only_input());
    ui.record_camera(&scope, second, now + Duration::from_millis(10))
        .unwrap();
    let canvas = ui.camera_canvas_lens(&scope);
    canvas.set_viewport(Viewport::new(400., 300.));
    let start = Point::new(200., 150.);
    let at = Point::new(245., 170.);
    canvas.begin_drag(start, PointerMode::Pan);
    canvas.update_drag(at);
    let mid = canvas.camera();
    assert_ne!(mid, second);
    let mut ack = ui.model.workspace.clone().unwrap();
    ack.workspace_revision += 1;
    let Node::Pane { tabs, .. } = &mut ack.state.working.tree else {
        panic!("fixture pane")
    };
    tabs[0].position.camera = Some(first);
    let mut model = Model::empty();
    model.camera_ack = Some(ack);
    ui.adopt(ticket, success_outcome(model));
    assert_eq!(ui.model.active_map.as_ref().unwrap().canvas.camera(), mid);
    assert_eq!(ui.workspace.as_ref().unwrap().workspace_revision, 2);
    assert_eq!(
        ui.camera_queue.as_ref().unwrap().pending_camera(),
        Some(second)
    );
    let release = Point::new(260., 180.);
    let event = ui
        .camera_canvas_lens(&scope)
        .finish_drag(release, false)
        .unwrap();
    ui.camera_canvas_event(&scope, event);
    let latest = ui.model.active_map.as_ref().unwrap().canvas.camera();
    assert_ne!(latest, mid);
    assert_eq!(
        ui.camera_queue.as_ref().unwrap().pending_camera(),
        Some(latest)
    );
    let queue = ui.camera_queue.as_mut().unwrap();
    let attempt = queue
        .begin(&queue.accepted().clone(), now, true)
        .unwrap()
        .unwrap();
    ui.camera_pending = Some(attempt);
    let ticket = crate::host_worker::Ticket {
        id: 2,
        guard: ui.guard(),
    };
    let mut outcome = success_outcome(Model::empty());
    outcome.error = Some("Rejected".into());
    ui.adopt(ticket, outcome);
    assert_eq!(ui.model.active_map.as_ref().unwrap().canvas.camera(), first);
    assert!(
        ui.camera_queue.as_ref().unwrap().pending_camera().is_none()
            && ui.model.pending_camera.is_none()
    );
    assert!(ui.reconcile_required.is_none());
}

#[cfg(unix)]
#[test]
fn public_raster_sharing_requires_independent_exact_endpoint_and_keeps_held_pixels() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use image::ImageEncoder;
    use serde_json::{Value, json};
    fn frame(title: &str, pixel: [u8; 4]) -> Value {
        let mut bytes = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
            .write_image(&pixel, 1, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
        json!({"kind":"map","title":title,"width":1,"height":1,"markers":[],
            "imageUrl":format!("data:image/webp;base64,{}", STANDARD.encode(bytes))})
    }
    fn status(mode: &str, revision: u64, live: &Value, next: &Value) -> PresenterStatus {
        serde_json::from_value(json!({"campaignId":"raster-fixture","presentationRevision":revision,
            "status":mode,"checkpointPaused":mode=="paused","elapsedMs":0,
            "liveSelection":{"kind":"map","mapId":"map"},"nextSelection":{"kind":"map","mapId":"map"},
            "live":live,"next":next})).unwrap()
    }
    let first = frame("Public atlas", [20, 30, 40, 255]);
    let second = frame("Next atlas", [50, 60, 70, 255]);
    // A different title with identical raster bytes is NOT an equal
    // independent endpoint, even though the preview cache can reuse art.
    let mut inconsistent = first.clone();
    inconsistent["title"] = json!("Altered endpoint");
    let replies = [first.clone(), first.clone(), inconsistent];
    let script = replies.iter().enumerate().map(|(i, value)| format!(
        "IFS= read -r line; case \"$line\" in *'\"method\":\"presentation.live\"'*) ;; *) exit 91;; esac; printf '%s\\n' '{}'\n",
        json!({"jsonrpc":"2.0","id":i+1,"result":value})
    )).collect::<String>();
    let mut model = Model::empty();
    model.campaign = Some(
        serde_json::from_value(json!({"id":"raster-fixture","name":"Synthetic","npcs":[]}))
            .unwrap(),
    );
    model.host = Some(Client::scripted_test_host(&script));
    model
        .adopt_presenter(status("live", 1, &first, &first), true)
        .unwrap();
    let signature =
        |raster: &Option<PublicMapRaster>| raster.as_ref().unwrap().pixels().signature();
    let held = signature(&model.presenter_live_map);
    assert_eq!(signature(&model.presenter_next_map), held);
    assert_eq!(signature(&model.player.as_ref().unwrap().raster), held);
    model
        .adopt_presenter(status("paused", 2, &first, &second), false)
        .unwrap();
    assert_eq!(signature(&model.presenter_live_map), held);
    assert_eq!(signature(&model.player.as_ref().unwrap().raster), held);
    assert_ne!(signature(&model.presenter_next_map), held);
    assert!(
        model
            .adopt_presenter(status("paused", 3, &first, &second), false)
            .is_err()
    );
    assert!(!model.has_accepted_player_frame());
    assert!(model.player.as_ref().unwrap().raster.is_none());
}

#[cfg(unix)]
#[test]
fn unsupported_future_checkpoint_still_allows_stop_exit_and_reset() {
    // A protocol fixture is needed because the current real core cannot
    // emit a not-yet-supported future frame. Other tests exercise the
    // actual host and native OS-close journey.
    let script = r#"
set -eu
request() {
IFS= read -r line
case "$line" in *"\"method\":\"$1\""*) ;; *) exit 91;; esac
}
reply() {
printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$1" "$2"
}
active='{"campaignId":"future-campaign","presentationRevision":7,"status":"live","checkpointPaused":false,"elapsedMs":0,"liveSelection":{"kind":"future"},"nextSelection":{"kind":"future"},"live":{"kind":"future","opaque":"GM_PRIVATE"},"next":{"kind":"future","opaque":"GM_PRIVATE"}}'
stopped='{"campaignId":"future-campaign","presentationRevision":8,"status":"stopped","checkpointPaused":false,"elapsedMs":0,"liveSelection":{"kind":"future"},"nextSelection":{"kind":"future"},"live":{"kind":"future","opaque":"GM_PRIVATE"},"next":{"kind":"future","opaque":"GM_PRIVATE"}}'
reset='{"campaignId":"future-campaign","presentationRevision":9,"status":"stopped","checkpointPaused":false,"elapsedMs":0,"liveSelection":{"kind":"blank"},"nextSelection":{"kind":"blank"},"live":{"kind":"blank"},"next":{"kind":"blank"}}'
request presentation.status
reply 1 "$active"
request presentation.stop
case "$line" in *'"campaignId":"future-campaign"'*) ;; *) exit 92;; esac
case "$line" in *'"expectedPresentationRevision":7'*) ;; *) exit 92;; esac
reply 2 "$stopped"
request presentation.live
reply 3 null
request presentation.status
reply 4 "$stopped"
request presentation.status
reply 5 "$stopped"
request presentation.status
reply 6 "$stopped"
request presentation.new
case "$line" in *'"campaignId":"future-campaign"'*) ;; *) exit 93;; esac
case "$line" in *'"expectedPresentationRevision":8'*) ;; *) exit 93;; esac
reply 7 "$reset"
request presentation.status
reply 8 "$reset"
request presentation.live
reply 9 null
"#;
    let mut state = Model::empty();
    state.campaign = Some(CampaignOverview {
        id: "future-campaign".into(),
        name: "Synthetic future checkpoint".into(),
        statblock_field_set: None,
        npcs: Vec::new(),
        locations: vec![],
        factions: vec![],
        record_lifecycle: Default::default(),
        sessions: vec![],
        threads: vec![],
        items: vec![],
        maps: vec![],
        creature_definitions: vec![],
        creature_instances: vec![],
        scenes: vec![],
    });
    state.host = Some(Client::scripted_test_host(script));
    state.present(PresenterAction::Stop).unwrap();
    assert!(state.player.is_none());
    assert!(state.presenter.is_none());
    assert!(
        state
            .status
            .contains("Presentation stopped; unsupported checkpoint")
    );
    assert!(!state.status.contains("GM_PRIVATE"));
    assert!(state.request_exit(false));
    state.present(PresenterAction::New).unwrap();
    assert_eq!(
        state.presenter.as_ref().unwrap().live,
        PublicFrame::Base(crate::client::PublicBaseFrame::Blank {})
    );
    assert_eq!(
        state.presenter.as_ref().unwrap().next,
        PublicFrame::Base(crate::client::PublicBaseFrame::Blank {})
    );
    assert!(state.player.is_none());
}

#[test]
fn dirty_switch_rejection_and_pending_discard_preserve_work_on_failed_open() {
    let mut state = Model::connect();
    state.campaign_name = TextEdit::new("Synthetic");
    state.request_new().unwrap();
    state.npc_name = TextEdit::new("Mira");
    state.create_npc().unwrap();
    state.description = TextEdit::new("Unsaved draft");
    let folder = tempfile::tempdir().unwrap();
    let missing = folder.path().join("missing.campaign");
    state.open_path = TextEdit::new(missing.to_string_lossy().into_owned());
    state.request_open().unwrap();
    assert!(matches!(state.pending, Some(PendingAction::Open(_))));
    assert!(
        state
            .perform_switch(&PendingAction::Open(missing), true)
            .is_err()
    );
    assert_eq!(state.description.text.as_str(), "Unsaved draft");
    assert!(state.dirty());
    assert_eq!(state.campaign.as_ref().unwrap().name, "Synthetic");
    assert!(!state.request_exit(false));
    assert!(matches!(
        state.pending,
        Some(PendingAction::Exit { quit: false })
    ));
    assert_eq!(state.description.text.as_str(), "Unsaved draft");
}

#[test]
fn default_state_has_no_synthetic_campaign_and_fixture_never_overwrites() {
    let mut state = Model::connect();
    assert!(state.campaign.is_none());
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("already-exists.campaign");
    std::fs::create_dir(&path).unwrap();
    assert!(state.seed_fixture(&path).is_err());
    assert!(state.campaign.is_none());
}

#[test]
fn gm_preview_defaults_follow_playback_but_explicit_toggle_survives_save() {
    let folder = tempfile::tempdir().unwrap();
    let mut state = Model::connect();
    state
        .seed_fixture(&folder.path().join("preview.campaign"))
        .unwrap();
    assert_eq!(state.preview_mode, PreviewMode::Live);
    state.stage_selected().unwrap();
    let playing = state
        .presenter_operation(|host, status| host.presenter_action(status, PresenterAction::Play))
        .unwrap();
    // No real OS window in this unit test; the native/scripted proof
    // covers actual independent windows and input.
    state.adopt_presenter(playing, false).unwrap();
    state.present(PresenterAction::Pause).unwrap();
    assert_eq!(state.preview_mode, PreviewMode::Next);
    state.preview_mode = PreviewMode::Live;
    state.description = TextEdit::new("Edited saved description");
    state.save().unwrap();
    assert_eq!(state.preview_mode, PreviewMode::Live);
    let status = state.presenter.as_ref().unwrap();
    assert_ne!(status.live, status.next);
    state.preview_mode = PreviewMode::Next;
    state.present(PresenterAction::Resume).unwrap();
    assert_eq!(state.preview_mode, PreviewMode::Live);
    state.present(PresenterAction::Stop).unwrap();
}

#[test]
fn workspace_navigation_preserves_draft_and_projector_and_restores_named_split() {
    use crate::workspace::{Action, Axis, Direction, Node, Side};
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("workspace.campaign");
    let mut state = Model::connect();
    state.seed_fixture(&path).unwrap();
    let first_tab = state.workspace.as_ref().unwrap().focused_tab().unwrap().id;
    state.select(1).unwrap();
    let before = state.workspace.as_ref().unwrap();
    let second_tab = before.focused_tab().unwrap().id;
    let pane = before.state.working.focused_pane;
    state
        .workspace_action(Action::Split {
            tab_id: second_tab,
            target_pane_id: pane,
            axis: Axis::Horizontal,
            side: Side::After,
        })
        .unwrap();
    let split_id = match &state.workspace.as_ref().unwrap().state.working.tree {
        Node::Split { id, .. } => *id,
        _ => panic!("backend did not create a split"),
    };
    state
        .workspace_action(Action::Resize {
            split_id,
            ratio: 0.65,
        })
        .unwrap();
    state.stage_selected().unwrap();
    let playing = state
        .presenter_operation(|host, status| host.presenter_action(status, PresenterAction::Play))
        .unwrap();
    state.adopt_presenter(playing, false).unwrap();
    let live = state.host().unwrap().presenter_live().unwrap();
    let presentation_revision = state.presenter.as_ref().unwrap().presentation_revision;

    state.description = TextEdit::new("Uncommitted local draft");
    let workspace_revision = state.workspace.as_ref().unwrap().workspace_revision;
    assert!(
        state
            .workspace_action(Action::Focus { tab_id: first_tab })
            .is_err()
    );
    assert_eq!(state.description.text.as_str(), "Uncommitted local draft");
    assert_eq!(
        state.workspace.as_ref().unwrap().workspace_revision,
        workspace_revision
    );
    state.discard_draft();
    state
        .workspace_action(Action::Focus { tab_id: first_tab })
        .unwrap();
    assert_eq!(state.selected.as_ref().unwrap().name, "Mira of the Lantern");
    state
        .workspace_action(Action::Navigate {
            direction: Direction::Back,
            disposition: None,
        })
        .unwrap();
    assert_eq!(state.selected.as_ref().unwrap().name, "Ivo Reed");
    state
        .workspace_action(Action::Navigate {
            direction: Direction::Forward,
            disposition: None,
        })
        .unwrap();
    assert_eq!(state.selected.as_ref().unwrap().name, "Mira of the Lantern");
    assert_eq!(state.host().unwrap().presenter_live().unwrap(), live);
    assert_eq!(
        state
            .host()
            .unwrap()
            .presenter_status()
            .unwrap()
            .presentation_revision,
        presentation_revision
    );
    state
        .workspace_action(Action::SaveLayoutAs {
            name: "Session".into(),
        })
        .unwrap();
    assert!(!state.workspace.as_ref().unwrap().layout_dirty);
    state.present(PresenterAction::Stop).unwrap();
    drop(state);

    let mut reopened = Model::connect();
    reopened.open_path = TextEdit::new(path.to_string_lossy().into_owned());
    reopened.request_open().unwrap();
    let status = reopened.workspace.as_ref().unwrap();
    assert!(status.persisted);
    assert_eq!(
        status
            .state
            .layouts
            .iter()
            .find(|layout| layout.id == status.state.active_layout)
            .unwrap()
            .name,
        "Session"
    );
    assert_eq!(status.state.working.tree.split_ratio(split_id), Some(0.65));
    assert_eq!(
        reopened.selected.as_ref().unwrap().name,
        "Mira of the Lantern"
    );
}
#[test]
fn picker_answer_never_replaces_critical_host_failure_or_stale_path() {
    let mut state = State::new();
    state.model.open_path = TextEdit::new("  old.campaign");
    let guard = state.picker_guard();
    let ticket = state
        .file_picker
        .begin(Purpose::OpenCampaign, guard)
        .unwrap();
    state.fail_closed("Critical host failure; no retry".into());
    assert!(state.dialog_pending());
    state.complete_picker(ticket, Ok(Some(PathBuf::from("  new.campaign"))));
    assert!(!state.dialog_pending());
    assert_eq!(state.model.status, "Critical host failure; no retry");
    assert_eq!(state.model.open_path.text, "  old.campaign");

    let mut state = State::new();
    state.model.open_path = TextEdit::new("  old.campaign");
    let guard = state.picker_guard();
    let ticket = state
        .file_picker
        .begin(Purpose::OpenCampaign, guard)
        .unwrap();
    // The independent Stop path invalidates the guard without admitting
    // a second native dialog while the original modal remains open.
    state.request_stop();
    assert!(state.dialog_pending());
    state.complete_picker(ticket, Ok(Some(PathBuf::from("  new.campaign"))));
    assert!(!state.dialog_pending());
    assert_eq!(state.model.open_path.text, "  old.campaign");
}
#[test]
fn lifecycle_refresh_requires_exact_authoritative_identity_revision_and_status() {
    use crate::record_lifecycle_view::LifecycleKind as K;
    use serde_json::json;
    let target = RecordTarget::new(K::CreatureDefinition, " same ID ").unwrap();
    assert_eq!(
        Destination::from_target(target.clone()).record_target(),
        Some(target.clone())
    );
    let instance = RecordTarget::new(K::CreatureInstance, " same ID ").unwrap();
    assert_ne!(
        Destination::from_target(instance.clone()),
        Destination::from_target(target.clone())
    );
    assert_eq!(
        Destination::from_target(instance)
            .record_target()
            .unwrap()
            .kind,
        K::CreatureInstance
    );
    let scope = RecordScope::new("campaign", 4, target).unwrap();
    let snapshot = |id: &str,
                    revision: u64,
                    dirty: bool,
                    archived: bool,
                    keep_definition: bool,
                    path: Option<&str>| {
        serde_json::from_value::<CampaignState>(json!({
            "revision":revision,"dirty":dirty,"path":path,
            "campaign":{"id":id,"name":"Synthetic","npcs":[],
                "creatureDefinitions":if keep_definition {json!([{"id":" same ID ","name":"Definition"}])}else{json!([])},
                "creatureInstances":[{"id":" same ID ","name":"Instance"}],
                "recordLifecycle":{"archived":if archived {json!([{"kind":"creatureDefinition","id":" same ID "}])}else{json!([])}}
            }
        })).unwrap()
    };
    let validate = |s: &CampaignState, op| {
        Model::validate_lifecycle_refresh(
            s,
            &scope,
            5,
            Some(std::path::Path::new("synthetic.campaign")),
            op,
        )
    };
    assert!(
        validate(
            &snapshot("campaign", 5, true, true, true, Some("synthetic.campaign")),
            LifecycleOperation::Archive
        )
        .is_ok()
    );
    assert!(
        validate(
            &snapshot("campaign", 5, true, false, true, Some("synthetic.campaign")),
            LifecycleOperation::Restore
        )
        .is_ok()
    );
    assert!(
        validate(
            &snapshot(
                "campaign",
                5,
                true,
                false,
                false,
                Some("synthetic.campaign")
            ),
            LifecycleOperation::DeletePermanent
        )
        .is_ok()
    );
    for bad in [
        snapshot("other", 5, true, true, true, Some("synthetic.campaign")),
        snapshot("campaign", 4, true, true, true, Some("synthetic.campaign")),
        snapshot("campaign", 5, false, true, true, Some("synthetic.campaign")),
        snapshot("campaign", 5, true, false, true, Some("synthetic.campaign")),
        snapshot("campaign", 5, true, true, true, Some("other.campaign")),
        snapshot("campaign", 5, true, true, false, Some("synthetic.campaign")),
    ] {
        assert!(validate(&bad, LifecycleOperation::Archive).is_err());
    }
    assert!(
        validate(
            &snapshot("campaign", 5, true, false, true, Some("synthetic.campaign")),
            LifecycleOperation::DeletePermanent
        )
        .is_err()
    );
}
#[test]
fn display_gesture_ids_view_changes_and_stop_never_apply_fog_implicitly() {
    use crate::map_canvas::Viewport;
    use base64::Engine as _;
    use serde_json::json;
    let mut s = State::new();
    s.starting = false;
    s.model.campaign=Some(serde_json::from_value(json!({"id":"synthetic-display","name":"Display fixture","npcs":[],"maps":[{"id":"map","name":"Garden"}]})).unwrap());
    s.model.revision = 3;
    let raw = json!({"id":"map","name":"Garden","kind":"Region","image":{"type":"img","url":"invalid-test-image"},"width":400,"height":300,
      "locationIds":[],"pins":[],"party":null,"calibration":null,
      "grid":{"mode":"none","visible":false,"size":64.0,"offsetX":0.0,"offsetY":0.0,"orientation":"pointy"},"snap":false,"tokens":[],"templates":[],
      "visibility":{"fog":{"revealed":base64::engine::general_purpose::STANDARD.encode([0u8;8192])},"pins":{},"tokens":{},"partyVisible":false,"publicTitle":null}});
    let response: MapResponse =
        serde_json::from_value(json!({"revision":3,"map":raw.clone()})).unwrap();
    let tokens: crate::maps::TokenList =
        serde_json::from_value(json!({"revision":3,"mapId":"map","tokens":[]})).unwrap();
    s.model.active_map = Some(ActiveMap::new(3, 1, response, tokens, None, None).unwrap());
    s.model
        .active_map
        .as_mut()
        .unwrap()
        .canvas
        .set_viewport(Viewport::new(400., 300.));
    s.map_tools
        .open("synthetic-display", 3, raw.clone())
        .unwrap();
    s.map_editor
        .open("synthetic-display", 3, raw.clone())
        .unwrap();
    s.show_map_tools = true;
    s.map_tools.begin(DisplayTool::FogReveal).unwrap();
    let scope = s
        .map_tools
        .scope(Viewport::new(400., 300.), Camera::default())
        .unwrap();
    s.display_gesture(
        Some(&scope),
        101,
        DisplayPhase::Down,
        Point::new(100., 100.),
        false,
    );
    assert_eq!(s.map_tools.stroke_preview().len(), 1);
    s.display_gesture(
        Some(&scope),
        100,
        DisplayPhase::Down,
        Point::new(200., 200.),
        false,
    );
    s.display_gesture(
        Some(&scope),
        100,
        DisplayPhase::Up,
        Point::new(200., 200.),
        false,
    );
    assert_eq!(s.map_tools.stroke_preview().len(), 1);
    s.display_gesture(
        Some(&scope),
        101,
        DisplayPhase::Move,
        Point::new(110., 100.),
        false,
    );
    s.display_gesture(
        Some(&scope),
        101,
        DisplayPhase::Up,
        Point::new(110., 100.),
        false,
    );
    assert!(s.map_tools.can_confirm());
    s.save_with_draft();
    assert!(s.status.contains("Confirm or cancel"));
    assert_eq!(s.model.active_map.as_ref().unwrap().raw_record, raw);
    s.discard_map_tools();
    s.map_tools.begin(DisplayTool::FogReveal).unwrap();
    let scope = s
        .map_tools
        .scope(Viewport::new(400., 300.), Camera::default())
        .unwrap();
    s.display_gesture(
        Some(&scope),
        102,
        DisplayPhase::Down,
        Point::new(100., 100.),
        false,
    );
    s.model
        .active_map
        .as_mut()
        .unwrap()
        .canvas
        .set_viewport(Viewport::new(500., 300.));
    s.display_gesture(
        Some(&scope),
        102,
        DisplayPhase::Up,
        Point::new(100., 100.),
        false,
    );
    assert!(s.map_tools.stroke_preview().is_empty() && !s.map_tools.can_confirm());
    let current = s
        .map_tools
        .scope(Viewport::new(500., 300.), Camera::default())
        .unwrap();
    s.display_gesture(
        Some(&current),
        103,
        DisplayPhase::Down,
        Point::new(150., 100.),
        false,
    );
    assert!(!s.map_tools.stroke_preview().is_empty());
    s.request_stop();
    assert!(s.display_pointer.is_none() && !s.map_tools.can_confirm());
    assert_eq!(s.model.active_map.as_ref().unwrap().raw_record, raw);
}

const CAPTURE_RECOVERY_FIXTURE_TEXT: &str = "  exact local C draft 🐉\n  ";

fn session_capture_recovery_fixture(text: &str) -> State {
    let mut ui = session_place_fixture();
    ui.toggle_session_places();
    assert!(!ui.show_session_places);
    ui.session_editor.test_set_capture(text);
    let fields = ui.capture_session_capture_recovery().unwrap();
    ui.session_editor.discard_capture();
    mark_recovered_text_review(&mut ui, fields);
    ui.recovered_review_revision = Some(7);
    ui
}

fn session_beat_edit_recovery_view(state: &State, _: &mut rune::Cx<State>) -> rune::El {
    crate::session_editor::session_view(
        &state.session_editor,
        &rune_kit::Kit::neutral(true),
        "session",
        State::session_lens,
        crate::rich_notes_view::OwnerActions {
            apply: State::apply_external_draft,
            discard: State::discard_external_draft,
            // The explicit Runtime is a synthetic owner with no host worker.
            note_admission: |_| true,
        },
    )
}

fn session_beat_title_recovery_fixture(text: &str) -> State {
    use serde_json::json;
    let mut ui = session_place_fixture();
    ui.toggle_session_places();
    let mut accepted = ui.model.editor_record.clone().unwrap();
    accepted.record["beats"] = json!([{"id":"beat-1","title":"Existing accepted title","status":"planned",
        "notes":[{"type":"p","children":[{"text":"Private note"}]}],"place":null}]);
    ui.model.editor_record = Some(accepted);
    ui.session_editor.clear().unwrap();
    ui.loaded_editor = None;
    ui.sync_editors(false).unwrap();
    ui.edit_session_mode();
    assert!(ui.session_editor.editing());
    ui.session_editor.test_set_beat_title("beat-1", text);
    let fields = ui
        .capture_session_beat_title_recovery()
        .expect("sole exact beat title");
    ui.session_editor.discard();
    ui.read_session_mode();
    mark_recovered_text_review(&mut ui, fields);
    ui.recovered_review_revision = Some(7);
    ui
}

fn session_beat_note_leaf_fixture() -> State {
    let mut ui = session_place_fixture();
    ui.toggle_session_places();
    let mut accepted = ui.model.editor_record.clone().unwrap();
    accepted.record["beats"] = serde_json::json!([
        {"id":"beat-1","title":"Existing beat","status":"planned","notes":[{"type":"p","children":[{"text":"Accepted private"}]},{"type":"future","children":[{"text":"KEEP OPAQUE"}],"extra":{"exact":[false,0,null]}}],"place":null},
        {"id":"beat-2","title":"Twin beat","status":"happened","notes":[{"type":"p","children":[{"text":"Other private","bold":true}]}],"place":null}
    ]);
    ui.model.editor_record = Some(accepted);
    ui.session_editor.clear().unwrap();
    ui.loaded_editor = None;
    ui.sync_editors(false).unwrap();
    ui.edit_session_mode();
    assert!(ui.session_editor.editing());
    ui
}
fn recovered_session_beat_note_leaf_fixture() -> State {
    let mut ui = session_beat_note_leaf_fixture();
    ui.session_editor
        .test_set_beat_note_leaf("beat-1", "Recovered private");
    let fields = ui
        .capture_session_beat_note_leaf_recovery()
        .expect("sole private beat leaf");
    ui.session_editor.discard();
    ui.read_session_mode();
    mark_recovered_text_review(&mut ui, fields);
    ui.recovered_review_revision = Some(7);
    ui
}
#[test]
fn state_session_beat_note_leaf_recovery_only_one_literal_and_exact_local_restore() {
    let mut ui = recovered_session_beat_note_leaf_fixture();
    let accepted = ui.loaded_editor.as_ref().unwrap().record.clone();
    let fields = ui.retired_host_texts.clone();
    let stale = ui.stale_session_beat_note_leaf_offer_for_test().unwrap();
    ui.restore_session_beat_note_leaf_draft(&stale);
    assert_eq!(ui.retired_host_texts, fields);
    assert!(!ui.session_editor.editing());
    let offer = ui.session_beat_note_leaf_recovery_offer().unwrap();
    ui.restore_session_beat_note_leaf_draft(&offer);
    assert!(ui.session_editor.editing() && ui.retired_host_texts.is_empty());
    let mut expected = accepted.clone();
    expected["beats"][0]["notes"][0]["children"][0]["text"] =
        serde_json::json!("Recovered private");
    let candidate = ui
        .session_editor
        .candidate("campaign", ui.revision)
        .unwrap();
    assert_eq!(candidate.session(), &expected);
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted);
    assert!(ui.worker.is_none() && ui.model.host.is_none());
    let recaptured = ui.capture_session_beat_note_leaf_recovery().unwrap();
    assert_eq!(recaptured[0].1, "Recovered private");
}
#[test]
fn state_session_beat_note_leaf_recovery_rejects_mixed() {
    let mut mixed = session_beat_note_leaf_fixture();
    mixed
        .session_editor
        .test_set_beat_note_leaf("beat-1", "Recovered private");
    mixed
        .session_editor
        .test_set_beat_title("beat-1", "Changed title");
    assert!(mixed.capture_session_beat_note_leaf_recovery().is_none());
}
#[test]
fn state_session_beat_note_leaf_recovery_rejects_stale_mount() {
    // Capture may not combine a stale mounted accepted owner with a fresh
    // State raw record even when the exact target leaf itself is unchanged.
    let mut stale_mount = session_beat_note_leaf_fixture();
    stale_mount
        .session_editor
        .test_set_beat_note_leaf("beat-1", "Recovered private");
    stale_mount.loaded_editor.as_mut().unwrap().record["beats"][1]["title"] =
        serde_json::json!("Changed accepted sibling");
    assert!(
        stale_mount
            .capture_session_beat_note_leaf_recovery()
            .is_none()
    );
}
#[test]
fn state_session_beat_note_leaf_recovery_rejects_marked() {
    let mut marked = session_beat_note_leaf_fixture();
    marked
        .session_editor
        .test_set_beat_note_leaf("beat-2", "Changed marked leaf");
    assert!(marked.capture_session_beat_note_leaf_recovery().is_none());
}
#[test]
fn state_session_beat_note_leaf_recovery_rejects_changed_source() {
    let mut wrong = recovered_session_beat_note_leaf_fixture();
    let old = wrong.session_beat_note_leaf_recovery_offer().unwrap();
    wrong.loaded_editor.as_mut().unwrap().record["beats"][1]["title"] =
        serde_json::json!("Changed sibling");
    assert!(wrong.session_beat_note_leaf_recovery_offer().is_none());
    let retained = wrong.retired_host_texts.clone();
    wrong.restore_session_beat_note_leaf_draft(&old);
    assert_eq!(wrong.retired_host_texts, retained);
    assert!(!wrong.session_editor.editing());
}
#[test]
fn state_session_beat_note_leaf_recovery_rejects_wrong_revision() {
    let mut bad = recovered_session_beat_note_leaf_fixture();
    bad.recovered_review_revision = Some(6);
    assert!(bad.session_beat_note_leaf_recovery_offer().is_none());
}
#[test]
fn state_session_beat_note_leaf_recovery_actual_rune_input_and_ime_guard() {
    let ui = session_beat_note_leaf_fixture();
    let mut runtime = rune::Runtime::new(
        ui,
        session_beat_edit_recovery_view,
        (1200., 2200.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut runtime);
    for key in ["session-beats-row-0", "session-beats-notes-leaf-0-c0"] {
        let (x, y) = runtime.find(key).unwrap();
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        settle_inventory(&mut runtime);
    }
    runtime.paste(" recovered");
    settle_inventory(&mut runtime);
    assert!(
        runtime
            .state
            .capture_session_beat_note_leaf_recovery()
            .is_some()
    );
    runtime.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    settle_inventory(&mut runtime);
    assert!(
        runtime
            .state
            .capture_session_beat_note_leaf_recovery()
            .is_none()
    );
}

#[test]
fn state_session_beat_note_leaf_recovery_actual_review_restore_click() {
    let ui = recovered_session_beat_note_leaf_fixture();
    let accepted = ui.loaded_editor.as_ref().unwrap().record.clone();
    let mut runtime = rune::Runtime::new(ui, crate::view, (1500., 2200.), rune::Env::new(true, 1.));
    settle_inventory(&mut runtime);
    assert!(
        runtime
            .find("restore-session-beat-note-leaf-draft")
            .is_some()
    );
    assert!(runtime.accessibility_action(
        "restore-session-beat-note-leaf-draft",
        rune::accesskit::Action::Click,
        None
    ));
    settle_inventory(&mut runtime);
    assert!(runtime.state.session_editor.editing());
    assert!(runtime.state.retired_host_texts.is_empty());
    assert!(
        runtime
            .find("restore-session-beat-note-leaf-draft")
            .is_none()
    );
    let mut expected = accepted.clone();
    expected["beats"][0]["notes"][0]["children"][0]["text"] =
        serde_json::json!("Recovered private");
    assert_eq!(
        runtime
            .state
            .session_editor
            .candidate("campaign", runtime.state.revision)
            .unwrap()
            .session(),
        &expected
    );
    assert_eq!(
        runtime.state.loaded_editor.as_ref().unwrap().record,
        accepted
    );
    assert!(runtime.state.worker.is_none() && runtime.state.model.host.is_none());
}

#[test]
fn state_session_beat_note_leaf_recovery_aggregate_refusal_retains_review_exactly() {
    let mut ui = session_beat_note_leaf_fixture();
    ui.session_editor.discard();
    ui.read_session_mode();
    let mut accepted = ui.model.editor_record.clone().unwrap();
    accepted.record["future"] = serde_json::json!("");
    let overhead = serde_json::to_vec(&accepted.record).unwrap().len();
    // Match the existing whole-session envelope limit without exporting
    // unrelated editor constants. Leave only four extra encoded bytes.
    let limit = 16 * 1024 * 1024 - 1024;
    accepted.record["future"] = serde_json::json!("x".repeat(limit - overhead - 4));
    ui.model.editor_record = Some(accepted.clone());
    ui.session_editor.clear().unwrap();
    ui.loaded_editor = None;
    ui.sync_editors(false).unwrap();
    ui.edit_session_mode();
    ui.session_editor
        .test_set_beat_note_leaf("beat-1", "Recovered private text too long");
    // Capture preserves even an intermediate local value which ordinary
    // Apply would reject, but this specialized restore must not adopt it.
    let fields = ui
        .capture_session_beat_note_leaf_recovery()
        .expect("exact private recovery envelope");
    ui.session_editor.discard();
    ui.read_session_mode();
    mark_recovered_text_review(&mut ui, fields.clone());
    ui.recovered_review_revision = Some(7);
    let offer = ui
        .session_beat_note_leaf_recovery_offer()
        .expect("validated review before aggregate preflight");
    ui.restore_session_beat_note_leaf_draft(&offer);
    assert_eq!(ui.retired_host_texts, fields);
    assert!(!ui.session_editor.editing());
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted.record);
    assert!(ui.worker.is_none() && ui.model.host.is_none());
}

fn session_note_leaf_recovery_fixture(text: &str) -> State {
    use serde_json::json;
    let mut ui = session_place_fixture();
    ui.toggle_session_places();
    let mut accepted = ui.model.editor_record.clone().unwrap();
    accepted.record["whereLeftOff"] = json!([{"type":"p","children":[{"text":"Accepted note"}]}]);
    ui.model.editor_record = Some(accepted);
    ui.session_editor.clear().unwrap();
    ui.loaded_editor = None;
    ui.sync_editors(false).unwrap();
    ui.edit_session_mode();
    ui.session_editor.test_set_where_left_off_text(text);
    ui
}

fn session_place_note_recovery_fixture(text: &str) -> State {
    session_place_note_recovery_fixture_for_campaign(text, "campaign")
}

fn session_place_note_recovery_fixture_for_campaign(text: &str, campaign_id: &str) -> State {
    use serde_json::json;
    let mut ui = session_place_fixture();
    ui.toggle_session_places();
    if campaign_id != "campaign" {
        ui.model.campaign.as_mut().unwrap().id = campaign_id.into();
        ui.model.workspace.as_mut().unwrap().campaign_id = campaign_id.into();
        ui.model.editor_record.as_mut().unwrap().campaign_id = campaign_id.into();
    }
    let mut accepted = ui.model.editor_record.clone().unwrap();
    accepted.record["visits"] = json!([{
        "id":"visit-one","locationId":"loc","pin":null,"note":"Accepted private visit"
    }]);
    accepted.record["futureOpaque"] = json!({"keep":[false,0,null,"PRIVATE_OPAQUE"]});
    accepted.places_inspection = Some(serde_json::from_value(json!({
        "revision":7,"sessionId":"session","planned":[],"visits":[{
            "visit":{"id":"visit-one","locationId":"loc","pin":null,"note":"Accepted private visit"},
            "locationAvailable":true,"locationName":"Quay","pin":null
        }]
    })).unwrap());
    ui.model.editor_record = Some(accepted.clone());
    ui.session_editor.clear().unwrap();
    ui.loaded_editor = None;
    ui.sync_editors(false).unwrap();
    ui.toggle_session_places();
    assert!(ui.show_session_places);
    let catalog = ui.session_places_catalog.clone().unwrap();
    let guard = ui.session_places.as_ref().unwrap().guard();
    ui.session_places_event(
        &guard,
        &catalog,
        crate::session_places_view::ComposerEvent::Begin(
            crate::session_places_view::FormKind::EditVisit {
                visit_id: "visit-one".into(),
            },
        ),
    );
    let guard = ui.session_places.as_ref().unwrap().guard();
    ui.session_places_input(&guard, crate::session_places_view::FormInput::Note)
        .text = text.into();
    let fields = ui
        .capture_session_place_note_recovery()
        .expect("one exact existing visit note");
    ui.session_places_event(
        &guard,
        &catalog,
        crate::session_places_view::ComposerEvent::Cancel,
    );
    assert!(!ui.session_places_dirty());
    ui.toggle_session_places();
    assert!(!ui.show_session_places);
    mark_recovered_text_review(&mut ui, fields);
    ui.recovered_review_revision = Some(7);
    ui
}

fn detached_session_place_note_recovery_fixture(source_campaign_id: &str, text: &str) -> State {
    let detached_id = "detached-B";
    let mut ui = session_place_note_recovery_fixture_for_campaign(text, detached_id);
    let original_envelope = ui.retired_host_texts[1].1.clone();
    assert!(original_envelope.contains("\"campaignId\":\"detached-B\""));
    ui.retired_host_texts[1].1 = original_envelope.replace(
        "\"campaignId\":\"detached-B\"",
        &format!("\"campaignId\":\"{source_campaign_id}\""),
    );
    assert!(
        ui.retired_host_texts[1]
            .1
            .contains(&format!("\"campaignId\":\"{source_campaign_id}\""))
    );
    ui.recovered_review_campaign = Some(detached_id.into());
    ui.recovered_review_source_campaign_id = Some(source_campaign_id.into());
    ui
}

#[test]
fn session_place_note_recovery_is_exact_and_restores_only_a_local_existing_visit_form() {
    let mut ui = session_place_note_recovery_fixture("Recovered private visit note");
    let offer = ui.session_place_note_recovery_offer().unwrap();
    let accepted = ui.loaded_editor.as_ref().unwrap().record.clone();
    ui.restore_session_place_note_draft(&offer);
    assert!(ui.show_session_places && ui.session_places_dirty());
    assert!(ui.retired_host_texts.is_empty());
    assert!(ui.worker.is_none() && ui.places_pending.is_none());
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted);
    assert_eq!(
        ui.session_places.as_ref().unwrap().accepted().raw(),
        &accepted
    );
    assert_eq!(
        ui.session_places.as_ref().unwrap().retained_note(),
        Some("Recovered private visit note")
    );
    assert!(matches!(
        ui.session_places.as_ref().unwrap().single_dirty_existing_visit_note(),
        Some(ref note) if note.visit_id == "visit-one"
            && note.baseline == "Accepted private visit"
            && note.text == "Recovered private visit note"
    ));
    let guard = ui.session_places.as_ref().unwrap().guard();
    let catalog = ui.session_places_catalog.clone().unwrap();
    ui.session_places_event(
        &guard,
        &catalog,
        crate::session_places_view::ComposerEvent::Cancel,
    );
    assert!(!ui.session_places_dirty());
    assert_eq!(
        ui.session_places.as_ref().unwrap().accepted().raw(),
        &accepted
    );
    assert!(ui.worker.is_none() && ui.places_pending.is_none());
}

#[test]
fn session_place_note_recovery_rejects_wrong_hash_owner_and_stale_offer() {
    let mut wrong_hash = session_place_note_recovery_fixture("Recovered private visit note");
    let mut changed = wrong_hash.loaded_editor.clone().unwrap();
    changed.record["futureOpaque"]["keep"][0] = serde_json::json!(true);
    wrong_hash.model.editor_record = Some(changed.clone());
    wrong_hash.loaded_editor = Some(changed);
    assert!(wrong_hash.session_place_note_recovery_offer().is_none());

    let mut wrong_visit = session_place_note_recovery_fixture("Recovered private visit note");
    wrong_visit.retired_host_texts[0].1 = "Different visit note".into();
    assert!(wrong_visit.session_place_note_recovery_offer().is_none());

    let mut wrong_owner = session_place_note_recovery_fixture("Recovered private visit note");
    let mut envelope: serde_json::Value =
        serde_json::from_str(&wrong_owner.retired_host_texts[1].1).unwrap();
    envelope["campaignId"] = serde_json::json!("other-campaign");
    wrong_owner.retired_host_texts[1].1 = envelope.to_string();
    assert!(wrong_owner.session_place_note_recovery_offer().is_none());

    let mut stale = session_place_note_recovery_fixture("Recovered private visit note");
    let old = stale.stale_session_place_note_offer_for_test().unwrap();
    stale.restore_session_place_note_draft(&old);
    assert!(!stale.show_session_places && !stale.session_places_dirty());
    assert!(!stale.retired_host_texts.is_empty());
}

#[test]
fn session_place_note_recovery_keeps_source_identity_across_fresh_restore_and_recaptures_detached()
{
    let mut ui =
        detached_session_place_note_recovery_fixture("source-A", "Recovered private visit note");
    let offer = ui
        .session_place_note_recovery_offer()
        .expect("verified source A provenance for detached B");
    let accepted = ui.loaded_editor.as_ref().unwrap().record.clone();
    ui.restore_session_place_note_draft(&offer);
    assert!(ui.show_session_places && ui.session_places_dirty());
    assert!(ui.retired_host_texts.is_empty());
    assert!(ui.recovered_review_source_campaign_id.is_none());
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted);
    assert_eq!(
        ui.session_places.as_ref().unwrap().accepted().raw(),
        &accepted
    );
    assert!(ui.worker.is_none() && ui.places_pending.is_none());

    let recaptured = ui
        .capture_session_place_note_recovery()
        .expect("later local C checkpoint belongs to detached B");
    assert_eq!(recaptured.len(), 2);
    assert_eq!(recaptured[0].1, "Recovered private visit note");
    let parsed: serde_json::Value = serde_json::from_str(&recaptured[1].1).unwrap();
    assert_eq!(parsed["campaignId"], "detached-B");
    assert_eq!(parsed["sessionId"], "session");
    assert_eq!(parsed["visitId"], "visit-one");
    assert_eq!(parsed["baseline"], "Accepted private visit");
    assert_eq!(parsed["text"], "Recovered private visit note");
    assert_eq!(
        ui.session_places.as_ref().unwrap().accepted().raw(),
        &accepted
    );
    assert!(ui.worker.is_none() && ui.places_pending.is_none());
}

#[test]
fn session_place_note_recovery_rejects_unverified_source_identity() {
    let mut ui =
        detached_session_place_note_recovery_fixture("source-A", "Recovered private visit note");
    ui.recovered_review_source_campaign_id = Some("wrong-source".into());
    let retained = ui.retired_host_texts.clone();
    assert!(ui.session_place_note_recovery_offer().is_none());
    assert_eq!(ui.retired_host_texts, retained);
    assert!(!ui.show_session_places && !ui.session_places_dirty());
}

#[test]
fn state_session_note_leaf_recovery_captures_only_one_literal_where_left_off_leaf() {
    let ui = session_note_leaf_recovery_fixture("Recovered note 🐉");
    let fields = ui
        .capture_session_note_leaf_recovery()
        .expect("one exact leaf");
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0].1, "Recovered note 🐉");
    let mixed = session_note_leaf_recovery_fixture("line one\nline two");
    assert!(mixed.capture_session_note_leaf_recovery().is_none());
    let mut multiline = session_note_leaf_recovery_fixture("Recovered note");
    multiline.session_editor.test_set_capture("mixed capture");
    assert!(multiline.capture_session_note_leaf_recovery().is_none());
}

fn recovered_session_note_leaf_fixture(text: &str) -> State {
    let mut ui = session_note_leaf_recovery_fixture(text);
    let fields = ui
        .capture_session_note_leaf_recovery()
        .expect("exact note recovery");
    ui.session_editor.discard();
    ui.read_session_mode();
    mark_recovered_text_review(&mut ui, fields);
    ui.recovered_review_revision = Some(7);
    ui
}

#[test]
fn state_session_note_leaf_recovery_binds_revision_hash_path_and_stale_offer() {
    let mut ui = recovered_session_note_leaf_fixture("Recovered note");
    let fields = ui.retired_host_texts.clone();
    let stale_offer = ui
        .stale_session_note_leaf_offer_for_test()
        .expect("stale offer");
    ui.restore_session_note_leaf_draft(&stale_offer);
    assert_eq!(ui.retired_host_texts, fields);
    assert!(!ui.session_editor.editing());
    let offer = ui
        .session_note_leaf_recovery_offer()
        .expect("current exact offer");
    ui.restore_session_note_leaf_draft(&offer);
    assert!(ui.session_editor.editing());
    assert!(ui.retired_host_texts.is_empty());
    assert_eq!(
        ui.session_editor
            .candidate("campaign", ui.revision)
            .unwrap()
            .session()["whereLeftOff"],
        serde_json::json!([{"type":"p","children":[{"text":"Recovered note"}]}])
    );
    assert!(ui.worker.is_none());
}

#[test]
fn state_session_note_leaf_recovery_changed_offer() {
    let mut changed_review = recovered_session_note_leaf_fixture("Recovered note");
    let old_offer = changed_review.session_note_leaf_recovery_offer().unwrap();
    changed_review.retired_host_texts[0].1 = "Other valid text".into();
    changed_review.retired_host_texts[1].1 = changed_review.retired_host_texts[1]
        .1
        .replace(r#""text":"Recovered note""#, r#""text":"Other valid text""#);
    let changed_fields = changed_review.retired_host_texts.clone();
    assert!(changed_review.session_note_leaf_recovery_offer().is_some());
    changed_review.restore_session_note_leaf_draft(&old_offer);
    assert_eq!(changed_review.retired_host_texts, changed_fields);
    assert!(!changed_review.session_editor.editing());
}

#[test]
fn state_session_note_leaf_recovery_rejects_detached_input_after_offer() {
    let mut ui = recovered_session_note_leaf_fixture("Recovered note");
    let offer = ui.session_note_leaf_recovery_offer().unwrap();
    let fields = ui.retired_host_texts.clone();
    ui.session_editor.test_set_detached_input("late input");
    assert!(ui.session_note_leaf_recovery_offer().is_none());
    ui.restore_session_note_leaf_draft(&offer);
    assert_eq!(ui.retired_host_texts, fields);
    assert!(!ui.session_editor.editing());
    assert!(ui.session_editor.detached_input_dirty());
}

#[test]
fn state_session_note_leaf_recovery_wrong_path() {
    let mut wrong_path = recovered_session_note_leaf_fixture("Recovered note");
    wrong_path.retired_host_texts[1].1 = wrong_path.retired_host_texts[1]
        .1
        .replace("\"root\":0", "\"root\":1");
    let retained = wrong_path.retired_host_texts.clone();
    assert!(wrong_path.session_note_leaf_recovery_offer().is_none());
    assert_eq!(wrong_path.retired_host_texts, retained);
}

#[test]
fn state_session_note_leaf_recovery_wrong_revision() {
    let mut wrong_source_revision = recovered_session_note_leaf_fixture("Recovered note");
    wrong_source_revision.retired_host_texts[1].1 = wrong_source_revision.retired_host_texts[1]
        .1
        .replace("\"capturedRevision\":7", "\"capturedRevision\":6");
    let retained = wrong_source_revision.retired_host_texts.clone();
    assert!(
        wrong_source_revision
            .session_note_leaf_recovery_offer()
            .is_none()
    );
    assert_eq!(wrong_source_revision.retired_host_texts, retained);
}

#[test]
fn state_session_note_leaf_recovery_changed_record() {
    let mut changed_record = recovered_session_note_leaf_fixture("Recovered note");
    changed_record.loaded_editor.as_mut().unwrap().record["title"] =
        serde_json::json!("Changed accepted record");
    assert!(changed_record.session_note_leaf_recovery_offer().is_none());
}

#[test]
fn state_session_note_leaf_recovery_wrong_hash() {
    let mut wrong_hash = recovered_session_note_leaf_fixture("Recovered note");
    let envelope: serde_json::Value =
        serde_json::from_str(&wrong_hash.retired_host_texts[1].1).unwrap();
    let original = envelope["baselineRecordSha256"].as_str().unwrap();
    let mut bad = original.to_owned();
    bad.replace_range(..1, if original.starts_with("0") { "1" } else { "0" });
    wrong_hash.retired_host_texts[1].1 = wrong_hash.retired_host_texts[1].1.replace(original, &bad);
    let retained = wrong_hash.retired_host_texts.clone();
    assert!(wrong_hash.session_note_leaf_recovery_offer().is_none());
    assert_eq!(wrong_hash.retired_host_texts, retained);
}

fn session_note_sections_fixture(campaign_id: &str) -> State {
    use crate::session_editor::NoteSection;
    use serde_json::json;
    let mut ui = session_place_fixture();
    ui.toggle_session_places();
    ui.model.campaign.as_mut().unwrap().id = campaign_id.into();
    ui.model.workspace.as_mut().unwrap().campaign_id = campaign_id.into();
    let mut accepted = ui.model.editor_record.clone().unwrap();
    accepted.campaign_id = campaign_id.into();
    for section in NoteSection::ALL {
        let key = section.record_key();
        accepted.record[key] = json!([
            {"type":"p","children":[{"text":format!("Accepted {key}")}]},
            {"type":"future","children":[{"text":"KEEP OPAQUE"}],"extra":{"raw":[false,0,null]}}
        ]);
    }
    accepted.record["futureOpaque"] = json!({"keep":[false,0,null,"PRIVATE_OPAQUE"]});
    ui.model.editor_record = Some(accepted);
    ui.session_editor.clear().unwrap();
    ui.loaded_editor = None;
    ui.sync_editors(false).unwrap();
    ui
}

fn capture_session_metadata_fields() -> Vec<(String, String)> {
    let mut source = session_note_sections_fixture("source-A");
    source.edit_session_mode();
    source
        .session_editor
        .test_set_metadata("  New title 🐉  ", "not numeric", "Next week", true);
    source
        .capture_session_metadata_recovery()
        .expect("exact metadata recovery")
}

fn detached_session_metadata_fixture() -> State {
    let fields = capture_session_metadata_fields();
    let mut detached = session_note_sections_fixture("detached-B");
    mark_recovered_text_review(&mut detached, fields);
    detached.recovered_review_source_campaign_id = Some("source-A".into());
    detached
}

#[test]
fn session_metadata_recovery_is_exact_local_only_and_preserves_invalid_intermediate() {
    let mut ui = detached_session_metadata_fixture();
    let original = ui.loaded_editor.as_ref().unwrap().record.clone();
    let retained = ui.retired_host_texts.clone();
    let offer = ui
        .session_metadata_recovery_offer()
        .expect("exact metadata offer");
    ui.editor_generation = ui.editor_generation.wrapping_add(1);
    ui.restore_session_metadata_draft(&offer);
    assert!(!ui.session_editor.editing());
    assert_eq!(ui.retired_host_texts, retained);
    let offer = ui.session_metadata_recovery_offer().unwrap();
    ui.restore_session_metadata_draft(&offer);
    assert!(ui.session_editor.editing());
    assert!(ui.retired_host_texts.is_empty());
    let changes = ui.session_editor.dirty_metadata_changes().unwrap();
    assert_eq!(changes.len(), 4);
    assert!(
        ui.candidate_editor().is_err(),
        "invalid literal number must not become accepted"
    );
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, original);
    assert!(ui.worker.is_none() && ui.model.host.is_none());
    ui.session_editor
        .test_set_metadata("  New title 🐉  ", "3", "Next week", true);
    let mut expected = original.clone();
    expected["title"] = serde_json::json!("New title 🐉");
    expected["number"] = serde_json::json!(3);
    expected["date"] = serde_json::json!("Next week");
    expected["previous"] = serde_json::json!(true);
    assert_eq!(
        ui.session_editor
            .candidate("detached-B", ui.revision)
            .unwrap()
            .session(),
        &expected
    );
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, original);
    let fields = ui
        .capture_session_metadata_recovery()
        .expect("recapture under detached identity");
    let envelope: serde_json::Value = serde_json::from_str(&fields.last().unwrap().1).unwrap();
    assert_eq!(envelope["sourceCampaignId"], "detached-B");
    assert_eq!(envelope["capturedRevision"], ui.revision);
    ui.discard_external_draft();
    assert!(!ui.session_editor.is_dirty());
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, original);
    assert!(ui.worker.is_none() && ui.model.host.is_none());
}

#[test]
fn session_metadata_recovery_rejects_wrong_source() {
    let mut wrong_source = detached_session_metadata_fixture();
    wrong_source.recovered_review_source_campaign_id = Some("different".into());
    assert!(wrong_source.session_metadata_recovery_offer().is_none());
}

#[test]
fn session_metadata_recovery_rejects_wrong_revision() {
    let mut wrong_revision = detached_session_metadata_fixture();
    wrong_revision.recovered_review_revision = Some(6);
    assert!(wrong_revision.session_metadata_recovery_offer().is_none());
}

#[test]
fn session_metadata_recovery_rejects_changed_accepted_record() {
    let mut changed = detached_session_metadata_fixture();
    changed.loaded_editor.as_mut().unwrap().record["futureOpaque"] = serde_json::json!(null);
    assert!(changed.session_metadata_recovery_offer().is_none());
}

#[test]
fn session_metadata_recovery_rejects_mixed_review_fields() {
    let mut mixed = detached_session_metadata_fixture();
    let offer = mixed.session_metadata_recovery_offer().unwrap();
    mixed
        .retired_host_texts
        .push(("Other owner".into(), "late".into()));
    let fields = mixed.retired_host_texts.clone();
    mixed.restore_session_metadata_draft(&offer);
    assert_eq!(mixed.retired_host_texts, fields);
    assert!(!mixed.session_editor.editing());
}

#[test]
fn session_metadata_recovery_rejects_stale_workspace_offer() {
    let mut remount = detached_session_metadata_fixture();
    let old = remount.session_metadata_recovery_offer().unwrap();
    remount.model.workspace.as_mut().unwrap().workspace_revision += 1;
    assert!(remount.session_metadata_recovery_offer().is_some());
    remount.restore_session_metadata_draft(&old);
    assert!(!remount.session_editor.editing());
    assert!(!remount.retired_host_texts.is_empty());
}

#[test]
fn session_metadata_recovery_rejects_detached_input() {
    let mut detached_input = detached_session_metadata_fixture();
    detached_input
        .session_editor
        .test_set_detached_input("late input");
    assert!(detached_input.session_metadata_recovery_offer().is_none());
}

#[test]
fn session_metadata_recovery_rejects_wrong_focused_or_archived_owner() {
    let mut wrong = detached_session_metadata_fixture();
    let offer = wrong.session_metadata_recovery_offer().unwrap();
    let retained = wrong.retired_host_texts.clone();
    let original_tree = wrong
        .model
        .workspace
        .as_ref()
        .unwrap()
        .state
        .working
        .tree
        .clone();
    wrong.model.workspace.as_mut().unwrap().state.working.tree = serde_json::from_value(
        serde_json::json!({"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,
            "destination":{"kind":"record","recordKind":"session","recordId":"other"},"position":{}}]})
    ).unwrap();
    assert!(wrong.session_metadata_recovery_offer().is_none());
    wrong.restore_session_metadata_draft(&offer);
    assert_eq!(wrong.retired_host_texts, retained);
    wrong.model.workspace.as_mut().unwrap().state.working.tree = original_tree;
    wrong.model.campaign.as_mut().unwrap().record_lifecycle =
        serde_json::from_value(serde_json::json!({"archived":[{"kind":"session","id":"session"}]}))
            .unwrap();
    assert!(wrong.session_metadata_recovery_offer().is_none());
    wrong.restore_session_metadata_draft(&offer);
    assert_eq!(wrong.retired_host_texts, retained);
    assert!(!wrong.session_editor.editing());
}

#[test]
fn session_metadata_capture_rejects_stale_loaded_and_draft_versus_model_record() {
    let mut ui = session_note_sections_fixture("source-A");
    ui.edit_session_mode();
    ui.session_editor
        .test_set_metadata("Local title", "1", "", false);
    let accepted = ui.loaded_editor.as_ref().unwrap().clone();
    assert_eq!(ui.model.editor_record.as_ref(), Some(&accepted));
    assert!(ui.capture_session_metadata_recovery().is_some());
    ui.model.editor_record.as_mut().unwrap().record["futureOpaque"] = serde_json::json!(null);
    assert_eq!(ui.loaded_editor.as_ref(), Some(&accepted));
    assert!(ui.session_editor.matches_note_recovery_owner(
        "source-A",
        ui.revision,
        "session",
        &accepted.record,
    ));
    assert!(ui.capture_session_metadata_recovery().is_none());
    assert!(ui.session_editor.dirty_metadata_changes().is_some());
}

#[test]
fn session_metadata_offer_rejects_stale_loaded_and_draft_versus_model_record() {
    let mut ui = detached_session_metadata_fixture();
    let offer = ui.session_metadata_recovery_offer().unwrap();
    let fields = ui.retired_host_texts.clone();
    let accepted = ui.loaded_editor.as_ref().unwrap().clone();
    assert_eq!(ui.model.editor_record.as_ref(), Some(&accepted));
    ui.model.editor_record.as_mut().unwrap().record["futureOpaque"] = serde_json::json!(null);
    assert_eq!(ui.loaded_editor.as_ref(), Some(&accepted));
    assert!(ui.session_editor.matches_clean_capture_owner(
        "detached-B",
        ui.revision,
        "session",
        &accepted.record,
    ));
    assert!(ui.session_metadata_recovery_offer().is_none());
    ui.restore_session_metadata_draft(&offer);
    assert_eq!(ui.retired_host_texts, fields);
    assert!(!ui.session_editor.editing());
}

#[test]
fn session_metadata_capture_rejects_workspace_campaign_mismatch() {
    let mut ui = session_note_sections_fixture("source-A");
    ui.edit_session_mode();
    ui.session_editor
        .test_set_metadata("Local title", "1", "", false);
    assert!(ui.capture_session_metadata_recovery().is_some());
    ui.model.workspace.as_mut().unwrap().campaign_id = "other".into();
    assert!(ui.capture_session_metadata_recovery().is_none());
}

#[test]
fn session_metadata_recovery_refuses_live_ime_preedit() {
    let mut ui = session_note_sections_fixture("campaign");
    ui.edit_session_mode();
    let mut runtime = rune::Runtime::new(
        ui,
        session_beat_edit_recovery_view,
        (1200., 1900.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut runtime);
    let (x, y) = runtime.find("session-title").unwrap();
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    settle_inventory(&mut runtime);
    runtime.paste("Recovered title");
    settle_inventory(&mut runtime);
    assert!(runtime.state.capture_session_metadata_recovery().is_some());
    runtime.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    settle_inventory(&mut runtime);
    assert!(runtime.state.capture_session_metadata_recovery().is_none());
}

fn capture_session_note_section_fields(
    section: crate::session_editor::NoteSection,
    text: &str,
) -> Vec<(String, String)> {
    let mut source = session_note_sections_fixture("source-A");
    source.edit_session_mode();
    source.session_editor.test_set_note_leaf_text(section, text);
    source
        .capture_session_note_leaf_recovery()
        .expect("exact section recovery")
}

fn detached_session_note_section_fixture(
    section: crate::session_editor::NoteSection,
    text: &str,
) -> State {
    let fields = capture_session_note_section_fields(section, text);
    let mut detached = session_note_sections_fixture("detached-B");
    mark_recovered_text_review(&mut detached, fields);
    detached.recovered_review_source_campaign_id = Some("source-A".into());
    detached
}

#[test]
fn state_session_note_v2_restores_each_exact_detached_section_as_local_draft_only() {
    use crate::session_editor::NoteSection;
    for section in [
        NoteSection::Prep,
        NoteSection::Happened,
        NoteSection::Summary,
    ] {
        let mut ui = detached_session_note_section_fixture(section, "Recovered 🐉");
        let fields = ui.retired_host_texts.clone();
        let envelope: serde_json::Value = serde_json::from_str(&fields[1].1).unwrap();
        assert_eq!(envelope["version"], 2);
        assert_eq!(envelope["campaignId"], "source-A");
        assert_eq!(envelope["section"], section.record_key());
        assert!(
            fields[0]
                .0
                .ends_with(&format!("{} note leaf", section.label()))
        );
        let accepted = ui.loaded_editor.as_ref().unwrap().record.clone();
        let offer = ui
            .session_note_leaf_recovery_offer()
            .expect("exact detached offer");
        assert_eq!(offer.section_label(), section.label());
        let stale = ui.stale_session_note_leaf_offer_for_test().unwrap();
        ui.restore_session_note_leaf_draft(&stale);
        assert_eq!(ui.retired_host_texts, fields);
        assert!(!ui.session_editor.editing());
        ui.restore_session_note_leaf_draft(&offer);
        assert!(ui.session_editor.editing() && ui.retired_host_texts.is_empty());
        let mut expected = accepted.clone();
        expected[section.record_key()][0]["children"][0]["text"] =
            serde_json::json!("Recovered 🐉");
        assert_eq!(
            ui.session_editor
                .candidate("detached-B", ui.revision)
                .unwrap()
                .session(),
            &expected
        );
        assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted);
        assert!(ui.worker.is_none() && ui.player_window.is_none());
        assert!(!ui.model.active());
        // The same restarted local draft is recoverable with its own source ID,
        // never by reusing the earlier detached review provenance.
        let next = ui.capture_session_note_leaf_recovery().unwrap();
        let next_envelope: serde_json::Value = serde_json::from_str(&next[1].1).unwrap();
        assert_eq!(next_envelope["campaignId"], "detached-B");
        assert_eq!(next_envelope["section"], section.record_key());
        ui.session_editor.discard();
        ui.read_session_mode();
        assert!(!ui.session_editor.editing());
        assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted);
    }
}

#[test]
fn state_session_note_v2_rejects_wrong_source_without_consuming_review() {
    use crate::session_editor::NoteSection;
    let mut ui = detached_session_note_section_fixture(NoteSection::Prep, "Recovered private");
    let offer = ui.session_note_leaf_recovery_offer().unwrap();
    let fields = ui.retired_host_texts.clone();
    ui.recovered_review_source_campaign_id = Some("different-source".into());
    assert!(ui.session_note_leaf_recovery_offer().is_none());
    ui.restore_session_note_leaf_draft(&offer);
    assert_eq!(ui.retired_host_texts, fields);
    assert!(!ui.session_editor.editing());
}

#[test]
fn state_session_note_v2_rejects_wrong_section_without_consuming_review() {
    use crate::session_editor::NoteSection;
    let mut wrong = detached_session_note_section_fixture(NoteSection::Prep, "Recovered private");
    wrong.retired_host_texts[0].0 = wrong.retired_host_texts[0]
        .0
        .replace("Preparation note leaf", "What happened note leaf");
    wrong.retired_host_texts[1].1 = wrong.retired_host_texts[1]
        .1
        .replace(r#""section":"prep""#, r#""section":"happened""#);
    let fields = wrong.retired_host_texts.clone();
    // Both human and machine labels now agree, but the exact accepted
    // baseline leaf of the other typed section does not.
    assert!(wrong.session_note_leaf_recovery_offer().is_none());
    assert_eq!(wrong.retired_host_texts, fields);
    assert!(!wrong.session_editor.editing());
}

#[test]
fn state_session_note_v2_rejects_wrong_path() {
    use crate::session_editor::NoteSection;
    let mut wrong_path =
        detached_session_note_section_fixture(NoteSection::Happened, "Recovered private");
    wrong_path.retired_host_texts[1].1 = wrong_path.retired_host_texts[1]
        .1
        .replace(r#""root":0"#, r#""root":1"#);
    assert!(wrong_path.session_note_leaf_recovery_offer().is_none());
}

#[test]
fn state_session_note_v2_rejects_wrong_revision() {
    use crate::session_editor::NoteSection;
    let mut wrong_revision =
        detached_session_note_section_fixture(NoteSection::Summary, "Recovered private");
    wrong_revision.recovered_review_revision = Some(6);
    assert!(wrong_revision.session_note_leaf_recovery_offer().is_none());
}

#[test]
fn state_session_note_v2_rejects_changed_record() {
    use crate::session_editor::NoteSection;
    let mut changed_record =
        detached_session_note_section_fixture(NoteSection::Prep, "Recovered private");
    changed_record.loaded_editor.as_mut().unwrap().record["futureOpaque"] = serde_json::json!(42);
    assert!(changed_record.session_note_leaf_recovery_offer().is_none());
}

#[test]
fn state_session_note_sections_refuse_mixed_drafts_and_stale_accepted_owner() {
    use crate::session_editor::NoteSection;
    let mut mixed = session_note_sections_fixture("campaign");
    mixed.edit_session_mode();
    mixed
        .session_editor
        .test_set_note_leaf_text(NoteSection::Prep, "Changed prep");
    mixed
        .session_editor
        .test_set_note_leaf_text(NoteSection::Summary, "Changed summary");
    assert!(mixed.capture_session_note_leaf_recovery().is_none());

    let mut stale = session_note_sections_fixture("campaign");
    stale.edit_session_mode();
    stale
        .session_editor
        .test_set_note_leaf_text(NoteSection::Happened, "Recovered");
    stale.loaded_editor.as_mut().unwrap().record["futureOpaque"] = serde_json::json!(42);
    assert!(stale.capture_session_note_leaf_recovery().is_none());
}

#[test]
fn state_session_beat_title_recovery_refuses_live_rune_preedit() {
    let mut ui = session_place_fixture();
    ui.toggle_session_places();
    let mut accepted = ui.model.editor_record.clone().unwrap();
    accepted.record["beats"] = serde_json::json!([{"id":"beat-1","title":"Existing accepted title","status":"planned",
        "notes":[{"type":"p","children":[{"text":"Private note"}]}],"place":null}]);
    ui.model.editor_record = Some(accepted);
    ui.session_editor.clear().unwrap();
    ui.loaded_editor = None;
    ui.sync_editors(false).unwrap();
    ui.edit_session_mode();
    let mut runtime = rune::Runtime::new(
        ui,
        session_beat_edit_recovery_view,
        (1200., 1900.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut runtime);
    let (x, y) = runtime.find("session-beats-row-0").unwrap();
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    settle_inventory(&mut runtime);
    let (x, y) = runtime.find("session-beats-title").unwrap();
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    settle_inventory(&mut runtime);
    runtime.paste("Recovered title");
    settle_inventory(&mut runtime);
    assert!(
        runtime
            .state
            .capture_session_beat_title_recovery()
            .is_some()
    );
    runtime.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    settle_inventory(&mut runtime);
    assert!(
        runtime
            .state
            .session_editor
            .single_dirty_beat_title()
            .is_none()
    );
    assert!(
        runtime
            .state
            .capture_session_beat_title_recovery()
            .is_none()
    );
}

#[test]
fn state_session_beat_title_recovery_is_exact_local_only_and_source_revision_bound() {
    let mut ui = session_beat_title_recovery_fixture("Recovered exact beat title 🐉");
    let accepted = ui.loaded_editor.as_ref().unwrap().record.clone();
    let offer = ui
        .session_beat_title_recovery_offer()
        .expect("exact detached title offer");
    let stale = ui.stale_session_beat_title_offer_for_test().unwrap();
    ui.restore_session_beat_title_draft(&stale);
    assert!(!ui.session_editor.editing() && !ui.retired_host_texts.is_empty());
    ui.restore_session_beat_title_draft(&offer);
    assert!(ui.session_editor.editing());
    assert_eq!(
        ui.session_editor.single_dirty_beat_title(),
        Some((
            "beat-1".into(),
            "Existing accepted title".into(),
            "Recovered exact beat title 🐉".into()
        ))
    );
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, accepted);
    assert!(ui.retired_host_texts.is_empty());
    assert!(ui.worker.is_none() && ui.model.host.is_none());
    // The reviewed source revision is distinct from the fresh detached host revision.
    let mut fork = session_beat_title_recovery_fixture("Forked exact title");
    fork.retired_host_texts[1].1 = fork.retired_host_texts[1]
        .1
        .replace("\"capturedRevision\":7", "\"capturedRevision\":6");
    fork.recovered_review_revision = Some(6);
    let offer = fork
        .session_beat_title_recovery_offer()
        .expect("source revision 6 binds detached 7");
    fork.restore_session_beat_title_draft(&offer);
    assert_eq!(
        fork.session_editor.single_dirty_beat_title().unwrap().2,
        "Forked exact title"
    );
    // Detached accepted state is intentionally not explicitly saved. The
    // next automatic checkpoint must retain the exact local title with the
    // new current revision, without an authoring mutation.
    fork.model.campaign_dirty = true;
    let fields = fork.capture_session_beat_title_recovery().unwrap();
    let envelope: serde_json::Value = serde_json::from_str(&fields[1].1).unwrap();
    assert_eq!(envelope["capturedRevision"], 7);
    assert_eq!(envelope["text"], "Forked exact title");
    assert!(fork.worker.is_none() && fork.model.host.is_none());
}

#[test]
fn state_session_beat_title_recovery_rejects_mixed_fields() {
    let mut ui = session_beat_title_recovery_fixture("Recovered title");
    let offer = ui.session_beat_title_recovery_offer().unwrap();
    ui.retired_host_texts
        .push(("Session composition".into(), "preedit".into()));
    assert!(ui.session_beat_title_recovery_offer().is_none());
    ui.restore_session_beat_title_draft(&offer);
    assert!(!ui.session_editor.editing() && ui.retired_host_texts.len() == 3);
}

#[test]
fn state_session_beat_title_recovery_rejects_stale_field_digest() {
    let mut changed_digest = session_beat_title_recovery_fixture("Recovered title");
    let changed_offer = changed_digest.session_beat_title_recovery_offer().unwrap();
    let changed_field = changed_digest.retired_host_texts[0].1.clone();
    let new_title = "Replacement exact title";
    changed_digest.retired_host_texts[0].1 = new_title.into();
    changed_digest.retired_host_texts[1].1 = changed_digest.retired_host_texts[1].1.replace(
        &format!("\"text\":\"{changed_field}\""),
        &format!("\"text\":\"{new_title}\""),
    );
    changed_digest.restore_session_beat_title_draft(&changed_offer);
    assert!(
        !changed_digest.session_editor.editing()
            && changed_digest.retired_host_texts[0].1 == new_title
    );
    let fresh = changed_digest.session_beat_title_recovery_offer().unwrap();
    changed_digest.restore_session_beat_title_draft(&fresh);
    assert!(changed_digest.session_editor.editing());
}

#[test]
fn state_session_beat_title_recovery_rejects_places() {
    let mut places = session_beat_title_recovery_fixture("Recovered title");
    places.show_session_places = true;
    assert!(places.session_beat_title_recovery_offer().is_none());
    let mut places_dirty = session_beat_title_recovery_fixture("Recovered title");
    // Model a late dirty Places composer alongside retained review. The
    // ordinary UI gate correctly prevents starting it in this context.
    let catalog = places_dirty
        .session_places_catalog
        .as_ref()
        .unwrap()
        .clone();
    let composer = places_dirty.session_places.as_mut().unwrap();
    let guard = composer.guard();
    composer
        .event(
            &guard,
            &catalog,
            crate::session_places_view::ComposerEvent::Begin(
                crate::session_places_view::FormKind::NewVisit,
            ),
        )
        .unwrap();
    assert!(places_dirty.session_places_dirty());
    places_dirty.show_session_places = false;
    assert!(places_dirty.session_beat_title_recovery_offer().is_none());
}

#[test]
fn state_session_beat_title_recovery_rejects_wrong_beat_and_focus() {
    let mut wrong_beat = session_beat_title_recovery_fixture("Recovered title");
    wrong_beat.retired_host_texts[0].0 = wrong_beat.retired_host_texts[0]
        .0
        .replace("beat-1", "other-beat");
    assert!(wrong_beat.session_beat_title_recovery_offer().is_none());
    let mut wrong_focus = session_beat_title_recovery_fixture("Recovered title");
    let original_tree = wrong_focus
        .model
        .workspace
        .as_ref()
        .unwrap()
        .state
        .working
        .tree
        .clone();
    wrong_focus.model.workspace.as_mut().unwrap().state.working.tree=serde_json::from_value(serde_json::json!({
        "kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,"destination":{"kind":"record","recordKind":"session","recordId":"other"},"position":{}}]
    })).unwrap();
    assert!(wrong_focus.session_beat_title_recovery_offer().is_none());
    wrong_focus
        .model
        .workspace
        .as_mut()
        .unwrap()
        .state
        .working
        .tree = original_tree;
    wrong_focus.model.campaign = Some(
        serde_json::from_value(serde_json::json!({
            "id":"campaign","name":"Synthetic","npcs":[],
            "locations":[{"id":"loc","name":"Quay","parentId":null}],
            "sessions":[{"id":"session","title":"Market","number":1}],
            "recordLifecycle":{"archived":[{"kind":"session","id":"session"}]}
        }))
        .unwrap(),
    );
    assert!(wrong_focus.session_beat_title_recovery_offer().is_none());
}

#[test]
fn state_session_beat_title_recovery_rejects_stale_revision_and_baseline() {
    let mut ui = session_beat_title_recovery_fixture("Recovered title");
    ui.recovered_review_revision = Some(6);
    assert!(ui.session_beat_title_recovery_offer().is_none());
    ui.recovered_review_revision = Some(7);
    let mut changed = ui.loaded_editor.as_ref().unwrap().record.clone();
    changed["beats"][0]["title"] = serde_json::json!("Changed accepted baseline");
    ui.loaded_editor.as_mut().unwrap().record = changed.clone();
    ui.model.editor_record.as_mut().unwrap().record = changed;
    assert!(ui.session_beat_title_recovery_offer().is_none());
}

#[test]
fn state_session_capture_recovery_rejects_live_ime_composition() {
    let mut composing = session_place_fixture();
    composing.toggle_session_places();
    // Mount the actual Session Read surface directly. The synthetic State
    // fixture has no worker, so the full shell may hide owner controls.
    fn capture_view(state: &State, _: &mut rune::Cx<State>) -> rune::El {
        crate::session_editor::session_read_view(
            &state.session_editor,
            &rune_kit::Kit::neutral(true),
            "session",
            |state: &mut State| &mut state.session_editor,
            |_| {},
            |_| {},
            |_| {},
            |_| None,
            true,
            true,
            |_, _, _, _| {},
        )
    }
    let mut runtime = rune::Runtime::new(
        composing,
        capture_view,
        (1000., 1800.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut runtime);
    let (x, y) = runtime.find("session-capture-text").expect("capture input");
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    settle_inventory(&mut runtime);
    runtime.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    settle_inventory(&mut runtime);
    assert_eq!(
        runtime.state.session_editor.retained_capture_preedit(),
        Some("未確定")
    );
    assert!(runtime.state.capture_session_capture_recovery().is_none());
}

#[test]
fn state_session_capture_restore_requires_exact_detached_provenance_and_stays_local() {
    let mut ui = session_capture_recovery_fixture(CAPTURE_RECOVERY_FIXTURE_TEXT);
    let before_record = ui.loaded_editor.as_ref().unwrap().record.clone();
    let fields = ui.retired_host_texts.clone();
    let offer = ui.session_capture_recovery_offer().expect("exact offer");
    let stale = ui.stale_session_capture_offer_for_test().unwrap();
    ui.restore_session_capture_draft(&stale);
    assert_eq!(ui.retired_host_texts, fields);
    assert!(!ui.session_editor.capture_dirty());
    ui.restore_session_capture_draft(&offer);
    assert!(ui.retired_host_texts.is_empty());
    assert_eq!(
        ui.session_editor.retained_capture(),
        CAPTURE_RECOVERY_FIXTURE_TEXT
    );
    assert_eq!(ui.loaded_editor.as_ref().unwrap().record, before_record);
    assert!(ui.worker.is_none());
    assert!(ui.model.host.is_none());
    assert!(ui.session_editor.capture_candidate("campaign", 7).is_ok());
}

#[test]
fn state_session_capture_restore_distinguishes_source_and_detached_revision() {
    let mut ui = session_capture_recovery_fixture(CAPTURE_RECOVERY_FIXTURE_TEXT);
    // Preserve canonical field order; source revision 6 is independently
    // carried by the validated recovery summary, host/editor is at revision 7.
    assert!(
        ui.retired_host_texts[1]
            .1
            .contains("\"capturedRevision\":7")
    );
    ui.retired_host_texts[1].1 = ui.retired_host_texts[1]
        .1
        .replace("\"capturedRevision\":7", "\"capturedRevision\":6");
    ui.recovered_review_revision = Some(6);
    let offer = ui
        .session_capture_recovery_offer()
        .expect("source@6 on detached@7");
    ui.restore_session_capture_draft(&offer);
    assert_eq!(
        ui.session_editor.retained_capture(),
        CAPTURE_RECOVERY_FIXTURE_TEXT
    );
}

#[test]
fn state_session_capture_restore_rejects_changed_source_revision() {
    let mut ui = session_capture_recovery_fixture(CAPTURE_RECOVERY_FIXTURE_TEXT);
    let fields = ui.retired_host_texts.clone();
    ui.recovered_review_revision = Some(6);
    assert!(ui.session_capture_recovery_offer().is_none());
    assert_eq!(ui.retired_host_texts, fields);
}

#[test]
fn state_session_capture_restore_rejects_changed_loaded_owner() {
    let mut ui = session_capture_recovery_fixture(CAPTURE_RECOVERY_FIXTURE_TEXT);
    ui.loaded_editor.as_mut().unwrap().revision += 1;
    assert!(ui.session_capture_recovery_offer().is_none());
    ui.loaded_editor.as_mut().unwrap().revision -= 1;
    ui.loaded_editor.as_mut().unwrap().record["opaque"] = serde_json::json!(true);
    assert!(ui.session_capture_recovery_offer().is_none());
}

#[test]
fn state_session_capture_restore_rejects_wrong_focus_and_archived_owner() {
    let mut ui = session_capture_recovery_fixture(CAPTURE_RECOVERY_FIXTURE_TEXT);
    let original_tree = ui
        .model
        .workspace
        .as_ref()
        .unwrap()
        .state
        .working
        .tree
        .clone();
    ui.model.workspace.as_mut().unwrap().state.working.tree = serde_json::from_value(
        serde_json::json!({"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,
            "destination":{"kind":"record","recordKind":"session","recordId":"other"},"position":{}}]})
    ).unwrap();
    assert!(ui.session_capture_recovery_offer().is_none());
    ui.model.workspace.as_mut().unwrap().state.working.tree = original_tree;
    ui.model.campaign = Some(
        serde_json::from_value(serde_json::json!({
            "id":"campaign","name":"Synthetic","npcs":[],
            "locations":[{"id":"loc","name":"Quay","parentId":null}],
            "sessions":[{"id":"session","title":"Market","number":1}],
            "recordLifecycle":{"archived":[{"kind":"session","id":"session"}]}
        }))
        .unwrap(),
    );
    assert!(ui.session_capture_recovery_offer().is_none());
}

#[test]
fn state_session_capture_restore_rejects_mixed_and_changed_digest() {
    let mut ui = session_capture_recovery_fixture(CAPTURE_RECOVERY_FIXTURE_TEXT);
    let offer = ui.session_capture_recovery_offer().expect("exact offer");
    for extra in [
        ("Unrelated detached field", "private"),
        (
            "Session { id: \"session\" }: Session quick capture (composition)",
            "preedit",
        ),
    ] {
        ui.retired_host_texts.push((extra.0.into(), extra.1.into()));
        assert!(ui.session_capture_recovery_offer().is_none());
        let retained = ui.retired_host_texts.clone();
        ui.restore_session_capture_draft(&offer);
        assert_eq!(ui.retired_host_texts, retained);
        assert!(!ui.session_editor.capture_dirty());
        ui.retired_host_texts.pop();
    }
    let mut changed = session_capture_recovery_fixture("replacement exact C draft");
    let replacement = changed.retired_host_texts.clone();
    changed.restore_session_capture_draft(&offer);
    assert_eq!(changed.retired_host_texts, replacement);
    assert!(!changed.session_editor.capture_dirty());
}

#[test]
fn pending_resize_focus_scope_is_exact_and_stale_safe() {
    let scope = super::ResizeFocusScope {
        key: "split-handle-17".into(),
        campaign_id: "campaign-a".into(),
        workspace_revision: 4,
        layout_id: 2,
    };
    assert_eq!(scope.key, "split-handle-17");
    assert!(super::resize_focus_key_matches(
        true,
        Some("split-handle-17"),
        17
    ));
    assert!(!super::resize_focus_key_matches(
        false,
        Some("split-handle-17"),
        17
    ));
    assert!(!super::resize_focus_key_matches(true, None, 17));
    assert!(!super::resize_focus_key_matches(
        true,
        Some("split-handle-18"),
        17
    ));
    assert_ne!(scope.key, "split-handle-18");
    let changed_campaign = super::ResizeFocusScope {
        campaign_id: "campaign-b".into(),
        ..scope.clone()
    };
    let changed_revision = super::ResizeFocusScope {
        workspace_revision: 5,
        ..scope.clone()
    };
    let changed_layout = super::ResizeFocusScope {
        layout_id: 3,
        ..scope.clone()
    };
    assert_ne!(scope, changed_campaign);
    assert_ne!(scope, changed_revision);
    assert_ne!(scope, changed_layout);
    let current = || super::ResizeFocusCurrent {
        split_id: 17,
        focused_key: Some("split-handle-17"),
        gm_mode: true,
        camera_only: false,
        blocked: false,
        campaign_id: Some("campaign-a"),
        workspace_revision: Some(4),
        layout_id: Some(2),
        split_present: true,
    };
    let matches = |current| super::resize_focus_scope_is_current(&scope, current);
    assert!(matches(current()));
    assert!(!matches(super::ResizeFocusCurrent {
        gm_mode: false,
        ..current()
    }));
    assert!(!matches(super::ResizeFocusCurrent {
        camera_only: true,
        ..current()
    }));
    assert!(!matches(super::ResizeFocusCurrent {
        blocked: true,
        ..current()
    }));
    assert!(!matches(super::ResizeFocusCurrent {
        focused_key: Some("other-control"),
        ..current()
    }));
    assert!(!matches(super::ResizeFocusCurrent {
        campaign_id: Some("campaign-b"),
        ..current()
    }));
    assert!(!matches(super::ResizeFocusCurrent {
        workspace_revision: Some(5),
        ..current()
    }));
    assert!(!matches(super::ResizeFocusCurrent {
        layout_id: Some(3),
        ..current()
    }));
    assert!(!matches(super::ResizeFocusCurrent {
        split_present: false,
        ..current()
    }));
    assert!(!matches(super::ResizeFocusCurrent {
        split_id: 18,
        ..current()
    }));
}

#[test]
fn model_resize_records_keyboard_scope_and_pointer_or_invalid_handle_clears_it() {
    let mut model = Model::empty();
    model.workspace = Some(
        serde_json::from_value(serde_json::json!({
            "campaignId":"campaign-a","workspaceRevision":4,"persisted":true,"layoutDirty":false,
            "canGoBack":false,"canGoForward":false,
            "state":{"activeLayout":2,"layouts":[{"id":2,"name":"Default"}],
                "working":{"focusedPane":2,"sidebar":{"open":true,"width":240},
                    "tree":{"kind":"split","id":17,"axis":"horizontal","ratio":0.5,
                        "first":{"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,"destination":{"kind":"inventory"},"position":{}}]},
                        "second":{"kind":"pane","id":4,"activeTab":5,"tabs":[{"id":5,"destination":{"kind":"directory","directory":"characters"},"position":{}}]}}}}
        })).unwrap(),
    );
    model.preview_split_resize(17, 0.6, Some("split-handle-17".into()));
    let focus = model
        .pending_resize
        .as_ref()
        .unwrap()
        .keyboard_focus
        .as_ref()
        .unwrap();
    assert_eq!(focus.key, "split-handle-17");
    assert_eq!(focus.campaign_id, "campaign-a");
    assert_eq!(focus.workspace_revision, 4);
    assert_eq!(focus.layout_id, 2);

    // A pointer-origin update replaces the debounce and deliberately drops the
    // keyboard-origin focus lease.
    model.preview_split_resize(17, 0.65, None);
    assert!(
        model
            .pending_resize
            .as_ref()
            .unwrap()
            .keyboard_focus
            .is_none()
    );

    // A keyboard event cannot attach a focus lease to an absent/stale split.
    model.preview_split_resize(99, 0.7, Some("split-handle-99".into()));
    assert!(
        model
            .pending_resize
            .as_ref()
            .unwrap()
            .keyboard_focus
            .is_none()
    );
}

// Keep large Model/Outcome receipt temporaries out of the scenario's stack
// frame and out of Runtime::update's generic closure/transaction copies.
// Explicit invalidation is Rune's documented mechanism for an external
// state mutation; the next real frame rebuilds the captured separator scope.
#[inline(never)]
fn adopt_split_test_receipt(
    rt: &mut rune::Runtime<State>,
    events: &std::sync::mpsc::Receiver<()>,
    expected_ticket: &crate::host_worker::Ticket,
    comparison: bool,
) {
    events.recv_timeout(Duration::from_secs(5)).unwrap();
    let Some(Event::Completed(receipt)) = rt.state.worker.as_mut().unwrap().poll().unwrap() else {
        panic!("expected exact split test worker receipt, comparison={comparison}");
    };
    assert_eq!(&receipt.ticket, expected_ticket);
    let outcome = receipt.result.unwrap();
    assert_eq!(outcome.model.comparison_result.is_some(), comparison);
    assert_eq!(outcome.model.workspace.is_none(), comparison);
    rt.state.adopt(receipt.ticket, outcome);
    rt.invalidate();
}

#[test]
fn rune_split_pointer_held_past_debounce_commits_only_release_and_cancels_stale() {
    use crate::workspace::{Action, Axis, Node, Side};
    use rune::{Key, KeyEvent, Mods, Runtime};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("pointer-split.campaign");
    let mut model = Model::connect();
    model.seed_fixture(&path).unwrap();
    model.select(1).unwrap();
    let workspace = model.workspace.as_ref().unwrap();
    let tab_id = workspace.focused_tab().unwrap().id;
    let target_pane_id = workspace.state.working.focused_pane;
    model
        .workspace_action(Action::Split {
            tab_id,
            target_pane_id,
            axis: Axis::Horizontal,
            side: Side::After,
        })
        .unwrap();
    model.refresh_record_controls().unwrap();
    let initial = model.workspace.as_ref().unwrap().clone();
    let Node::Split { id: split_id, .. } = &initial.state.working.tree else {
        panic!("expected real host split");
    };
    let split_id = *split_id;
    let campaign_revision = model.revision;
    let mut ui = State::new();
    ui.starting = false;
    let host = model.host.take().expect("exact synthetic host");
    ui.model = model;
    ui.sync_editors(false).unwrap();

    // This is the same actual serial worker operation, executed against the
    // synthetic host. Count only independently verified authoritative resize
    // commits. Once a canceled local claim ends, the ordinary private
    // comparison observer may legitimately fetch the other visible dossier.
    let count = Arc::new(AtomicUsize::new(0));
    let comparison_count = Arc::new(AtomicUsize::new(0));
    let worker_count = Arc::clone(&count);
    let worker_comparison_count = Arc::clone(&comparison_count);
    let (wake, events) = std::sync::mpsc::channel();
    let mut worker = Worker::start(
        move || Ok(Some(host)),
        move |host, mut task: Task| {
            std::mem::swap(host, &mut task.model.host);
            let before: serde_json::Value = task
                .model
                .host()
                .unwrap()
                .call("workspace.status", serde_json::json!({}))
                .unwrap();
            let had_workspace = task.model.workspace.is_some();
            (task.operation)(&mut task.model).expect("exact real host operation");
            let after: serde_json::Value = task
                .model
                .host()
                .unwrap()
                .call("workspace.status", serde_json::json!({}))
                .unwrap();
            if had_workspace {
                // Only the exact genuine release is allowed to change the
                // host. Compare the complete raw workspace, not a task count.
                assert!(task.model.comparison_result.is_none());
                let before_revision = before["workspaceRevision"].as_u64().unwrap();
                let after_revision = after["workspaceRevision"].as_u64().unwrap();
                let accepted = task.model.workspace.as_ref().expect("accepted resize");
                let actual_ratio = after["state"]["working"]["tree"]["ratio"].as_f64().unwrap();
                assert_eq!(after_revision, before_revision + 1);
                assert_eq!(after_revision, accepted.workspace_revision);
                assert_eq!(
                    after["state"]["working"]["tree"]["id"],
                    serde_json::json!(split_id)
                );
                assert_ne!(
                    before["state"]["working"]["tree"]["ratio"],
                    serde_json::json!(actual_ratio)
                );
                assert_eq!(
                    accepted.state.working.tree.split_ratio(split_id),
                    Some(actual_ratio)
                );
                let mut expected = before;
                expected["workspaceRevision"] = serde_json::json!(after_revision);
                expected["state"]["working"]["tree"]["ratio"] = serde_json::json!(actual_ratio);
                assert_eq!(
                    after, expected,
                    "release changed non-resize workspace state"
                );
                worker_count.fetch_add(1, Ordering::SeqCst);
            } else {
                // poll_comparison deliberately uses Model::empty(); it is not
                // a second resize and must not be mistaken for one. Prove its
                // entire independent authoritative before/after readback.
                assert!(task.model.workspace.is_none());
                assert!(
                    task.model.comparison_result.is_some(),
                    "unexpected passive task"
                );
                assert_eq!(after, before, "comparison read mutated workspace");
                worker_comparison_count.fetch_add(1, Ordering::SeqCst);
            }
            std::mem::swap(host, &mut task.model.host);
            Ok(success_outcome(task.model))
        },
        move || {
            let _ = wake.send(());
        },
    )
    .unwrap();
    events.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(worker.poll().unwrap(), Some(Event::Ready)));
    ui.worker = Some(worker);

    let mut rt = Runtime::new(ui, crate::view, (1500., 1000.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    rt.window_focus(true);
    settle_inventory(&mut rt);
    let key = format!("split-handle-{split_id}");
    let press_and_move = |rt: &mut Runtime<State>, phase: &str, dx: f32| {
        assert!(rt.window_focused(), "{phase}: GM window focus");
        let current_scope = rt.state.split_pointer_scope(split_id).unwrap_or_else(|| {
            panic!("{phase}: no current split scope: {}", rt.state.model.status)
        });
        assert_eq!(
            current_scope.workspace_revision, initial.workspace_revision,
            "{phase}"
        );
        assert_eq!(
            current_scope.mode_generation, rt.state.mode_generation,
            "{phase}"
        );
        assert!(
            rt.state.worker.as_ref().unwrap().outstanding().is_none(),
            "{phase}: worker busy"
        );
        assert_eq!(
            rt.elements()
                .iter()
                .filter(|e| e.key.as_deref() == Some(key.as_str()) && !e.exiting)
                .count(),
            1,
            "{phase}: exact live separator",
        );
        let (x, y) = rt
            .find(&key)
            .unwrap_or_else(|| panic!("{phase}: actual mounted separator"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.0);
        assert!(
            rt.state.split_pointer_active(),
            "{phase}: real pointer Down did not claim current divider; scope={current_scope:?}"
        );
        rt.pointer_move(x + dx, y);
        settle_inventory(rt);
        assert!(
            rt.state.split_pointer_active(),
            "{phase}: actual held divider claim after Move"
        );
        assert!(
            rt.state.model.pending_resize.is_none(),
            "{phase}: pointer preview escaped into model"
        );
        assert_ne!(
            rt.state.split_render_ratio(split_id, 0.5),
            0.5,
            "{phase}: no local preview"
        );
        assert_eq!(
            rt.state.workspace.as_ref().unwrap().workspace_revision,
            initial.workspace_revision
        );
        (x + dx, y)
    };
    // Hold well beyond the old 150ms debounce, including multiple quiet
    // periods between physical moves; the model has no flushable preview.
    let (x, y) = press_and_move(&mut rt, "Escape", 45.);
    for clock in [0.25, 0.8, 1.5] {
        rt.update_if(|state, tx| state.poll(clock, tx));
        rt.frame(0.25);
        assert!(rt.state.split_pointer_active());
        assert!(rt.state.worker.as_ref().unwrap().outstanding().is_none());
        assert_eq!(count.load(Ordering::SeqCst), 0);
    }
    // Escape and subsequent late mouse-up are not a release commit.
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    assert!(!rt.state.split_pointer_active());
    assert_eq!(rt.state.split_render_ratio(split_id, 0.5), 0.5);
    assert_eq!(count.load(Ordering::SeqCst), 0);

    // System focus-loss cancellation is equally fail-closed.
    let (x, y) = press_and_move(&mut rt, "blur", 50.);
    rt.window_focus(false);
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    assert!(!rt.state.split_pointer_active());
    assert_eq!(count.load(Ordering::SeqCst), 0);
    rt.window_focus(true);
    settle_inventory(&mut rt);

    // An externally superseded mode generation invalidates this exact
    // claim. Even an actual late release cannot submit against the new scope.
    let (x, y) = press_and_move(&mut rt, "stale generation", 55.);
    rt.update(|state, _| state.mode_generation = state.mode_generation.wrapping_add(1));
    rt.update_if(|state, tx| state.poll(2.0, tx));
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    assert!(!rt.state.split_pointer_active());
    assert_eq!(count.load(Ordering::SeqCst), 0);
    assert_eq!(rt.state.split_render_ratio(split_id, 0.5), 0.5);
    // The exact stale cancellation poll clears the local claim and admits the
    // ordinary background Mira dossier read. Wait for that one closed,
    // read-only receipt before admitting the next actual pointer gesture.
    let comparison = rt
        .state
        .comparison_pending
        .as_ref()
        .expect("ordinary visible comparison after cancellation");
    let comparison_ticket = comparison.ticket.clone();
    assert_eq!(
        rt.state.worker.as_ref().unwrap().outstanding(),
        Some(&comparison_ticket)
    );
    adopt_split_test_receipt(&mut rt, &events, &comparison_ticket, true);
    assert!(rt.state.comparison_pending.is_none());
    assert!(rt.state.worker.as_ref().unwrap().outstanding().is_none());
    assert_eq!(comparison_count.load(Ordering::SeqCst), 1);
    assert_eq!(count.load(Ordering::SeqCst), 0);
    assert_eq!(
        rt.state.workspace.as_ref().unwrap().workspace_revision,
        initial.workspace_revision
    );
    assert_eq!(
        rt.state
            .workspace
            .as_ref()
            .unwrap()
            .state
            .working
            .tree
            .split_ratio(split_id),
        Some(0.5)
    );
    settle_inventory(&mut rt);

    // Fresh explicit gesture, then a genuine release. Only this operation
    // advances the exact authoritative workspace revision once.
    let (x, y) = press_and_move(&mut rt, "qualified release", 60.);
    rt.update_if(|state, tx| state.poll(3.0, tx));
    assert_eq!(count.load(Ordering::SeqCst), 0);
    rt.pointer_move(x + 20., y);
    settle_inventory(&mut rt);
    let preview = f64::from(rt.state.split_render_ratio(split_id, 0.5));
    rt.update_if(|state, tx| state.poll(4.0, tx));
    assert!(rt.state.split_pointer_active());
    assert_eq!(count.load(Ordering::SeqCst), 0);
    rt.pointer_up(x + 20., y);
    settle_inventory(&mut rt);
    assert!(!rt.state.split_pointer_active());
    let release_ticket = rt
        .state
        .worker
        .as_ref()
        .unwrap()
        .outstanding()
        .expect("exact release task")
        .clone();
    adopt_split_test_receipt(&mut rt, &events, &release_ticket, false);
    settle_inventory(&mut rt);
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert_eq!(comparison_count.load(Ordering::SeqCst), 1);
    let accepted = rt.state.workspace.as_ref().unwrap();
    assert_eq!(accepted.workspace_revision, initial.workspace_revision + 1);
    assert_eq!(
        accepted.state.working.tree.split_ratio(split_id),
        Some(preview)
    );
    assert_eq!(rt.state.revision, campaign_revision);
    assert!(rt.state.model.pending_resize.is_none());
}

#[test]
fn rune_waiting_split_focus_is_cancelled_by_user_key_and_pointer() {
    use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, col, el};

    #[derive(Default)]
    struct WaitingFocus {
        show_split: bool,
        workspace_inert: bool,
    }
    fn view(state: &WaitingFocus, _: &mut Cx<WaitingFocus>) -> El {
        let root = col().w_full().h_full().child(
            el().key("other-control")
                .size(100.0, 40.0)
                .role("button")
                .label("Other control")
                .focusable(true)
                .on_press(|_: &mut WaitingFocus| {}),
        );
        let root = if state.show_split {
            root.child(
                el().key("split-handle-17")
                    .size(100.0, 40.0)
                    .role("separator")
                    .label("Resize panes")
                    .focusable(true),
            )
        } else {
            root
        };
        if state.workspace_inert {
            root.inert()
        } else {
            root
        }
    }
    fn focused_key(state: &Runtime<WaitingFocus>) -> Option<String> {
        state
            .elements()
            .into_iter()
            .find(|element| element.focused)
            .and_then(|element| element.key)
    }
    fn make_runtime() -> Runtime<WaitingFocus> {
        let mut runtime = Runtime::new(
            WaitingFocus::default(),
            view,
            (240.0, 120.0),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        runtime.update(|_, tx| tx.focus_when_shown("split-handle-17", true));
        runtime.frame(0.0);
        runtime
    }

    // Positive control: the exact target exists beneath an inert workspace;
    // focus_when_shown waits until the workspace becomes interactive.
    let mut shown = Runtime::new(
        WaitingFocus {
            show_split: true,
            workspace_inert: true,
        },
        view,
        (240.0, 120.0),
        Env::new(true, 1.0),
    );
    shown.frame(0.0);
    shown.update(|_, tx| tx.focus_when_shown("split-handle-17", true));
    shown.frame(0.0);
    assert_ne!(focused_key(&shown).as_deref(), Some("split-handle-17"));
    shown.update(|state, _| state.workspace_inert = false);
    shown.frame(0.0);
    assert_eq!(focused_key(&shown).as_deref(), Some("split-handle-17"));

    let mut by_key = make_runtime();
    by_key.key(KeyEvent {
        key: Key::Tab,
        mods: Mods::default(),
    });
    by_key.frame(0.0);
    by_key.update(|state, _| state.show_split = true);
    by_key.frame(0.0);
    assert_ne!(focused_key(&by_key).as_deref(), Some("split-handle-17"));

    let mut by_pointer = make_runtime();
    by_pointer.pointer_down(10.0, 10.0);
    by_pointer.frame(0.0);
    by_pointer.pointer_up(10.0, 10.0);
    by_pointer.frame(0.0);
    by_pointer.update(|state, _| state.show_split = true);
    by_pointer.frame(0.0);
    assert_ne!(focused_key(&by_pointer).as_deref(), Some("split-handle-17"));
}

#[test]
fn state_resize_timer_only_restores_focus_for_current_scope_and_focus() {
    let mut state = State::new();
    state.starting = false;
    state.shell_mode = crate::shell_shortcuts::Mode::Gm;
    state.model.workspace = Some(
        serde_json::from_value(serde_json::json!({
            "campaignId":"campaign-a","workspaceRevision":4,"persisted":true,"layoutDirty":false,
            "canGoBack":false,"canGoForward":false,
            "state":{"activeLayout":2,"layouts":[{"id":2,"name":"Default"}],
                "working":{"focusedPane":2,"sidebar":{"open":true,"width":240},
                    "tree":{"kind":"split","id":17,"axis":"horizontal","ratio":0.5,
                        "first":{"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,"destination":{"kind":"inventory"},"position":{}}]},
                        "second":{"kind":"pane","id":4,"activeTab":5,"tabs":[{"id":5,"destination":{"kind":"directory","directory":"characters"},"position":{}}]}}}}
        })).unwrap(),
    );
    let pending = PendingResize {
        split_id: 17,
        ratio: 0.6,
        due: 1.0,
        keyboard_focus: Some(ResizeFocusScope {
            key: "split-handle-17".into(),
            campaign_id: "campaign-a".into(),
            workspace_revision: 4,
            layout_id: 2,
        }),
    };
    assert_eq!(
        state
            .pending_resize_focus_restore_key(&pending, Some("split-handle-17"))
            .as_deref(),
        Some("split-handle-17"),
    );
    assert!(
        state
            .pending_resize_focus_restore_key(&pending, Some("other-control"))
            .is_none()
    );

    state.model.workspace.as_mut().unwrap().workspace_revision += 1;
    assert!(
        state
            .pending_resize_focus_restore_key(&pending, Some("split-handle-17"))
            .is_none()
    );
    state.model.workspace.as_mut().unwrap().workspace_revision -= 1;
    state.model.workspace.as_mut().unwrap().state.active_layout += 1;
    assert!(
        state
            .pending_resize_focus_restore_key(&pending, Some("split-handle-17"))
            .is_none()
    );
}

fn map_image_prepare_fixture() -> State {
    let mut ui = inventory_editor_fixture();
    ui.model.editor_record = None;
    ui.model.workspace = Some(
        serde_json::from_value(serde_json::json!({
            "campaignId":"campaign","workspaceRevision":1,"persisted":true,
            "layoutDirty":false,"canGoBack":false,"canGoForward":false,
            "state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"}],
                "working":{"focusedPane":2,"sidebar":{"open":true,"width":240},
                    "tree":{"kind":"pane","id":2,"activeTab":3,"tabs":[
                        {"id":3,"destination":{"kind":"directory","directory":"maps"},"position":{}}]}}}
        }))
        .unwrap(),
    );
    ui.model.active_path = Some(PathBuf::from("/synthetic/exact.campaign"));
    ui.host_baseline = Some(reconciliation::Baseline {
        cursor: reconciliation::Cursor {
            host_epoch: "00000000-0000-0000-0000-000000000001".into(),
            sequence: 0,
        },
        state: reconciliation::Vector::default(),
    });
    ui.sync_editors(false).unwrap();
    ui.begin_map_creation();
    assert!(ui.map_create.is_dirty() && ui.model.maps_focused());
    ui
}

fn seed_pending_map_image(ui: &mut State) {
    let owner = ui.map_image_owner().unwrap();
    let ticket = ui.map_create.begin_prepare().unwrap();
    ui.pending_map_prepare = Some(PendingMapPrepare {
        ticket,
        path: ui.map_image_path.text.clone(),
        owner,
    });
}

#[test]
fn map_image_prepare_survives_sticky_stop_focus_sync_but_not_literal_edits() {
    fn view(ui: &State, _: &mut rune::Cx<State>) -> rune::El {
        let panel = crate::map_view::create_map_panel(ui, &rune_kit::Kit::neutral(true));
        if ui.workspace_input_blocked() {
            panel.inert()
        } else {
            panel
        }
    }
    const PATH: &str = "/synthetic/ exact artwork.png";
    let mut rt = rune::Runtime::new(
        map_image_prepare_fixture(),
        view,
        (1100., 1000.),
        rune::Env::new(true, 1.),
    );
    settle_inventory(&mut rt);
    let (x, y) = rt
        .find("map-image-path")
        .expect("actual artwork path input");
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle_inventory(&mut rt);
    rt.paste(PATH);
    settle_inventory(&mut rt);
    assert_eq!(rt.state.map_image_path.text, PATH);
    assert!(rt.state.map_image_path.focused);
    assert_ne!(rt.state.map_image_content_generation, 0);
    rt.update(|s, _| seed_pending_map_image(s));
    settle_inventory(&mut rt);
    let exact = rt.state.current_image_scope().unwrap();
    let prior_editor = rt.state.editor_generation;
    let prior_content = rt.state.map_image_content_generation;
    assert!(rt.state.map_create.preparing());
    // Sticky Stop intentionally makes the workspace inert until its ACK.
    // Real Rune focus synchronization invokes the mutable input lens even
    // when neither the artwork path nor its logical owner has changed.
    rt.update(|s, _| s.stop_requested = true);
    settle_inventory(&mut rt);
    assert!(rt.state.workspace_input_blocked());
    assert!(!rt.state.map_image_path.focused);
    assert_ne!(rt.state.editor_generation, prior_editor);
    assert_eq!(rt.state.map_image_content_generation, prior_content);
    assert_eq!(rt.state.current_image_scope().as_ref(), Some(&exact));
    assert_eq!(rt.state.map_image_path.text, PATH);
    rt.update(|s, _| s.stop_requested = false);
    settle_inventory(&mut rt);
    assert_eq!(rt.state.current_image_scope().as_ref(), Some(&exact));
    // Both native text input and accessibility replacement must still
    // invalidate the original job even if the same literal is restored.
    assert!(rt.accessibility_action(
        "map-image-path",
        rune::accesskit::Action::SetValue,
        Some(rune::accesskit::ActionData::Value(
            "/synthetic/changed.png".into()
        )),
    ));
    settle_inventory(&mut rt);
    assert_eq!(rt.state.map_image_path.text, "/synthetic/changed.png");
    assert!(rt.state.current_image_scope().is_none());
    assert!(rt.accessibility_action(
        "map-image-path",
        rune::accesskit::Action::SetValue,
        Some(rune::accesskit::ActionData::Value(PATH.into())),
    ));
    settle_inventory(&mut rt);
    assert_eq!(rt.state.map_image_path.text, PATH);
    assert_ne!(rt.state.map_image_content_generation, prior_content);
    assert_ne!(rt.state.current_image_scope().as_ref(), Some(&exact));
}

#[test]
fn map_image_prepare_scope_rejects_exact_owner_ticket_and_revision_changes() {
    let mut ui = map_image_prepare_fixture();
    ui.map_image_path = TextEdit::new("/synthetic/exact.png");
    seed_pending_map_image(&mut ui);
    let exact = ui.current_image_scope().unwrap();
    let epoch = ui.map_create.guard().unwrap().draft_epoch;
    let before = ui.map_image_content_generation;
    ui.map_image_path_changed(epoch.wrapping_add(1));
    assert_eq!(ui.map_image_content_generation, before);
    assert_eq!(ui.current_image_scope().as_ref(), Some(&exact));
    // A position-only workspace checkpoint does not change the owner.
    ui.model.workspace.as_mut().unwrap().workspace_revision += 1;
    assert_eq!(ui.current_image_scope().as_ref(), Some(&exact));
    ui.model.workspace.as_mut().unwrap().state.active_layout += 1;
    assert!(ui.current_image_scope().is_none());
    ui.model.workspace.as_mut().unwrap().state.active_layout -= 1;
    ui.model
        .workspace
        .as_mut()
        .unwrap()
        .state
        .working
        .focused_pane += 1;
    assert!(ui.current_image_scope().is_none());
    ui.model
        .workspace
        .as_mut()
        .unwrap()
        .state
        .working
        .focused_pane -= 1;
    let workspace = ui.model.workspace.as_ref().unwrap().clone();
    let crate::workspace::Node::Pane {
        active_tab, tabs, ..
    } = &mut ui.model.workspace.as_mut().unwrap().state.working.tree
    else {
        panic!("fixture must have one exact map pane");
    };
    *active_tab = Some(4);
    tabs[0].id = 4;
    assert!(ui.current_image_scope().is_none());
    ui.model.workspace = Some(workspace);
    ui.mode_generation += 1;
    assert!(ui.current_image_scope().is_none());
    ui.mode_generation -= 1;
    ui.model.workspace.as_mut().unwrap().campaign_id = "other".into();
    assert!(ui.current_image_scope().is_none());
    ui.model.workspace.as_mut().unwrap().campaign_id = "campaign".into();
    ui.model.revision += 1;
    assert!(ui.current_image_scope().is_none());
    ui.model.revision -= 1;
    ui.pending_map_prepare.as_mut().unwrap().ticket.request += 1;
    assert!(ui.current_image_scope().is_none());
    ui.pending_map_prepare.as_mut().unwrap().ticket.request -= 1;
    assert_eq!(ui.current_image_scope().as_ref(), Some(&exact));
    ui.map_image_path
        .ime(&rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    assert!(ui.current_image_scope().is_none());
    ui.map_image_path.cancel_composition();
    assert_eq!(ui.current_image_scope().as_ref(), Some(&exact));
    ui.model.active_path = Some(PathBuf::from("/synthetic/other.campaign"));
    assert_ne!(ui.current_image_scope().as_ref(), Some(&exact));
    ui.model.active_path = Some(PathBuf::from("/synthetic/exact.campaign"));
    ui.generation += 1;
    assert_ne!(ui.current_image_scope().as_ref(), Some(&exact));
}

fn map_title_owner_fixture() -> State {
    use base64::Engine as _;
    use serde_json::json;
    let mut ui = State::new();
    ui.starting = false;
    ui.shell_mode = shell::Mode::Gm;
    ui.model.revision = 3;
    ui.model.active_path = Some("/tmp/fictional-map.campaign".into());
    ui.model.campaign = Some(
        serde_json::from_value(json!({
            "id":"synthetic-display","name":"Display fixture","npcs":[],
            "maps":[{"id":"map","name":"PRIVATE garden"}]
        }))
        .unwrap(),
    );
    ui.model.workspace = Some(serde_json::from_value(json!({
        "campaignId":"synthetic-display","workspaceRevision":1,"persisted":true,"layoutDirty":false,
        "canGoBack":false,"canGoForward":false,
        "state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"}],
            "working":{"focusedPane":2,"sidebar":{"open":true,"width":240},
                "tree":{"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,
                    "destination":{"kind":"record","recordKind":"map","recordId":"map"},"position":{}}]}}}
    })).unwrap());
    let raw = json!({"id":"map","name":"PRIVATE garden","kind":"Region","image":{"type":"img","url":"invalid-test-image"},"width":400,"height":300,
      "locationIds":[],"pins":[],"party":null,"calibration":null,
      "grid":{"mode":"none","visible":false,"size":64.0,"offsetX":0.0,"offsetY":0.0,"orientation":"pointy"},"snap":false,"tokens":[],"templates":[],
      "visibility":{"fog":{"revealed":base64::engine::general_purpose::STANDARD.encode([0u8;8192])},"pins":{},"tokens":{},"partyVisible":false,"publicTitle":"Accepted title"}});
    let response: MapResponse =
        serde_json::from_value(json!({"revision":3,"map":raw.clone()})).unwrap();
    let tokens: crate::maps::TokenList =
        serde_json::from_value(json!({"revision":3,"mapId":"map","tokens":[]})).unwrap();
    ui.model.active_map = Some(ActiveMap::new(3, 1, response, tokens, None, None).unwrap());
    ui.model.editor_record = Some(AcceptedEditor {
        campaign_id: "synthetic-display".into(),
        revision: 3,
        target: EditorTarget::Map { id: "map".into() },
        record: raw.clone(),
        item_fields: None,
        origin_inspection: None,
        places_inspection: None,
        public_card_inspection: None,
    });
    ui.loaded_editor = ui.model.editor_record.clone();
    ui.map_tools
        .open("synthetic-display", 3, raw.clone())
        .unwrap();
    ui.map_editor.open("synthetic-display", 3, raw).unwrap();
    ui.show_map_tools = true;
    ui
}

#[test]
fn archived_map_lifecycle_root_identity_never_reuses_active_authoring_tree() {
    use serde_json::json;

    fn install_lifecycle(ui: &mut State, archived: bool) {
        let scope = ui.focused_record_scope().expect("exact map focus");
        ui.model.campaign.as_mut().unwrap().record_lifecycle =
            serde_json::from_value(json!({"archived":if archived {
                json!([{"kind":"map","id":"map"}])
            } else { json!([]) }}))
            .unwrap();
        ui.model.lifecycle_panel = Some(
            LifecyclePanel::new(
                scope.clone(),
                LifecycleRecordResponse {
                    revision: scope.revision,
                    record: crate::record_lifecycle_view::LifecycleSummary {
                        target: scope.target.clone(),
                        name: "PRIVATE garden".into(),
                        name_truncated: false,
                        status: if archived {
                            RecordStatus::Archived
                        } else {
                            RecordStatus::Active
                        },
                    },
                },
            )
            .unwrap(),
        );
        ui.model.read_only_record = if archived {
            let page = serde_json::from_value::<ConnectionPage>(json!({
                "revision":scope.revision,
                "record":{"kind":"map","id":"map","name":"PRIVATE garden",
                    "nameTruncated":false,"available":true,"archived":true},
                "offset":0,"limit":20,"total":0,"nextOffset":null,"edges":[]
            }))
            .unwrap();
            Some(ReadOnlyRecord {
                scope,
                detail: "Private immutable map summary".into(),
                references: page.clone(),
                backlinks: page,
            })
        } else {
            None
        };
    }

    fn path(rt: &rune::Runtime<State>, key: &str) -> String {
        let elements = rt.elements();
        let matching = elements
            .iter()
            .filter(|element| !element.exiting && element.key.as_deref() == Some(key))
            .collect::<Vec<_>>();
        assert_eq!(matching.len(), 1, "exact live map lifecycle surface: {key}");
        matching[0].path.clone()
    }

    // Isolate the view identity transition at the accepted map owner. The
    // independent host lifecycle test still owns exact Archive/Restore ACKs.
    let mut ui = map_title_owner_fixture();
    ui.show_map_tools = false;
    let raw = ui.model.active_map.as_ref().unwrap().raw_record.clone();
    let exact_editor = ui.loaded_editor.clone();
    install_lifecycle(&mut ui, true);
    let mut rt = rune::Runtime::new(ui, crate::view, (1600., 1500.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    let control = path(&rt, "record-lifecycle");
    let archived = path(&rt, "pane-2-lifecycle-read-only-3");
    let history = path(&rt, "pane-2-lifecycle-history-3");
    assert_ne!(archived, history);
    assert!(rt.find("record-restore").is_some());
    assert!(rt.find("gm-map-root").is_none());
    assert!(rt.find("toggle-map-tools").is_none());

    rt.update(|s, _| install_lifecycle(s, false));
    settle_inventory(&mut rt);
    let active = path(&rt, "gm-map-root");
    assert_ne!(active, archived);
    assert_ne!(active, history);
    assert_eq!(path(&rt, "record-lifecycle"), control);
    assert!(rt.find("pane-2-lifecycle-read-only-3").is_none());
    assert!(rt.find("pane-2-lifecycle-history-3").is_none());
    assert!(rt.find("record-archive").is_some());
    assert!(rt.find("record-restore").is_none());
    let map_tools = path(&rt, "toggle-map-tools");
    rt.update(|_, _| {});
    settle_inventory(&mut rt);
    assert_eq!(path(&rt, "gm-map-root"), active);
    assert_eq!(path(&rt, "toggle-map-tools"), map_tools);
    assert_eq!(rt.state.model.active_map.as_ref().unwrap().raw_record, raw);

    rt.update(|s, _| install_lifecycle(s, true));
    settle_inventory(&mut rt);
    assert_eq!(path(&rt, "record-lifecycle"), control);
    assert_eq!(path(&rt, "pane-2-lifecycle-read-only-3"), archived);
    assert_eq!(path(&rt, "pane-2-lifecycle-history-3"), history);
    assert!(rt.find("gm-map-root").is_none());
    assert!(rt.find("toggle-map-tools").is_none());
    assert!(rt.find("record-restore").is_some());
    assert_eq!(rt.state.model.active_map.as_ref().unwrap().raw_record, raw);
    assert_eq!(rt.state.loaded_editor, exact_editor);
    assert!(!rt.state.draft_dirty());
    assert_eq!(rt.state.revision, 3);
}

#[test]
fn map_details_root_identity_distinguishes_compound_authoring_and_ordinary_controls() {
    use compound::{Choice, Event};

    fn path(rt: &rune::Runtime<State>, key: &str) -> String {
        let elements = rt.elements();
        let matching = elements
            .iter()
            .filter(|element| !element.exiting && element.key.as_deref() == Some(key))
            .collect::<Vec<_>>();
        assert_eq!(matching.len(), 1, "exact live map surface: {key}");
        matching[0].path.clone()
    }

    let mut ui = map_title_owner_fixture();
    ui.show_map_tools = false;
    // The complete workspace view requires accepted lifecycle status before
    // showing editable record controls. Use the exact focused map scope.
    let lifecycle_scope = ui.focused_record_scope().expect("exact map focus");
    ui.model.lifecycle_panel = Some(
        LifecyclePanel::new(
            lifecycle_scope.clone(),
            LifecycleRecordResponse {
                revision: lifecycle_scope.revision,
                record: crate::record_lifecycle_view::LifecycleSummary {
                    target: lifecycle_scope.target.clone(),
                    name: "PRIVATE garden".into(),
                    name_truncated: false,
                    status: RecordStatus::Active,
                },
            },
        )
        .unwrap(),
    );

    let raw = ui.model.active_map.as_ref().unwrap().raw_record.clone();
    let owner = ui.loaded_editor.clone();
    let mount = ui.model.creature_mount().expect("exact map mount");
    let scope = compound::Scope {
        host_generation: ui.generation,
        package_path: mount.path.clone(),
        campaign_id: mount.campaign_id.clone(),
        revision: ui.model.revision,
        layout_id: mount.layout,
        tab_id: mount.tab,
        map_id: mount.map_id.clone().unwrap(),
        mount_epoch: 1,
    };
    let catalog = compound::Catalog::new(
        scope.clone(),
        vec![],
        vec![Choice {
            id: "map".into(),
            name: "PRIVATE garden".into(),
            archived: false,
        }],
        HashSet::from(["map".into()]),
    )
    .unwrap();
    let accepted = compound::AcceptedMap::new(scope, raw.clone(), catalog).unwrap();
    let mut rt = rune::Runtime::new(ui, crate::view, (1600., 1500.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    let details = path(&rt, "map-details");
    let fog = path(&rt, "map-fog-controls");
    let reveal = path(&rt, "map-reveal-left");

    rt.update(|s, _| {
        s.model.compound_loaded = Some((mount, accepted));
        s.sync_compound_draft();
    });
    settle_inventory(&mut rt);
    let compound = path(&rt, "map-compound-panel");
    assert_ne!(compound, details);
    assert!(rt.find("map-details").is_none());
    assert!(rt.find("map-reveal-left").is_none());
    rt.update(|s, _| {
        let guard = s.compound_view_data().unwrap().guard();
        s.compound_event(guard, Event::Cancel);
    });
    settle_inventory(&mut rt);
    assert!(rt.find("map-compound-panel").is_none());
    assert_eq!(path(&rt, "map-details"), details);
    assert_eq!(path(&rt, "map-fog-controls"), fog);
    assert_eq!(path(&rt, "map-reveal-left"), reveal);

    rt.update(|s, _| s.toggle_map_authoring());
    settle_inventory(&mut rt);
    assert_eq!(path(&rt, "map-details"), details);
    let history = path(&rt, "map-history-controls");
    let authoring = path(&rt, "map-authoring-panel");
    assert_ne!(history, fog);
    assert_ne!(authoring, fog);
    assert_ne!(authoring, history);
    assert!(rt.find("map-fog-controls").is_none());
    assert!(rt.find("map-reveal-left").is_none());
    assert!(rt.find("map-undo").is_some());
    rt.update(|_, _| {});
    settle_inventory(&mut rt);
    assert_eq!(path(&rt, "map-authoring-panel"), authoring);
    assert_eq!(path(&rt, "map-history-controls"), history);

    rt.update(|s, _| s.toggle_map_authoring());
    settle_inventory(&mut rt);
    assert_eq!(path(&rt, "map-details"), details);
    assert_eq!(path(&rt, "map-fog-controls"), fog);
    assert_eq!(path(&rt, "map-reveal-left"), reveal);
    assert!(rt.find("map-authoring-panel").is_none());
    assert!(rt.find("map-history-controls").is_none());
    assert_eq!(rt.state.model.active_map.as_ref().unwrap().raw_record, raw);
    assert_eq!(rt.state.loaded_editor, owner);
    assert!(!rt.state.draft_dirty());
    assert_eq!(rt.state.revision, 3);
}

#[test]
fn gm_recovery_root_keys_preserve_control_paths_focus_and_exact_owner() {
    fn path(rt: &rune::Runtime<State>, key: &str) -> Option<String> {
        let elements = rt.elements();
        let matches = elements
            .iter()
            .filter(|e| !e.exiting && e.key.as_deref() == Some(key))
            .collect::<Vec<_>>();
        assert!(matches.len() <= 1, "duplicate live control {key}");
        matches.first().map(|e| e.path.clone())
    }
    fn exact_panel(rt: &rune::Runtime<State>, root: &str, control: &str) -> String {
        let panel = path(rt, root).expect(root);
        let gm = path(rt, "gm-window").expect("exact GM root");
        assert_eq!(panel.rsplit_once('/').unwrap().0, gm.as_str());
        let child = path(rt, control).expect(control);
        assert!(
            child.starts_with(&format!("{panel}/")),
            "{control} must remain in {root}"
        );
        child
    }

    let mut ui = map_title_owner_fixture();
    let owner = ui.loaded_editor.clone().unwrap();
    let active = ui.model.active_path.clone();
    let revision = ui.model.revision;
    let workspace = format!("{:?}", ui.model.workspace.as_ref().unwrap());
    ui.recovery_draft = Some("Private retained description".into());
    let mut rt = rune::Runtime::new(ui, crate::view, (1500., 2200.), rune::Env::new(true, 1.));
    settle_inventory(&mut rt);
    rt.window_focus(true);
    rt.update(|_, tx| tx.focus_when_shown("dismiss-recovered-description", true));
    settle_inventory(&mut rt);
    assert_eq!(
        rt.presented_focus_key(),
        Some("dismiss-recovered-description")
    );
    let description = exact_panel(
        &rt,
        "recovered-description-panel",
        "dismiss-recovered-description",
    );
    let shell = path(&rt, "shell-mode-bar").unwrap();
    let workspace_path = path(&rt, "workspace").unwrap();

    // Reconciliation appears before the recovered description. Later
    // optional recovery roots also appear; neither may replace that
    // already-focused control, or change the exact accepted editor.
    rt.update(|s, _| {
        s.reconcile_required = Some("Synthetic uncertain acknowledgement".into());
        s.stale_compound_label
            .replace_text("Private detached pin label");
        s.editor_conflict = Some("Synthetic retained atlas owner conflict".into());
    });
    settle_inventory(&mut rt);
    exact_panel(&rt, "host-reconcile-row", "refresh-host");
    let atlas = exact_panel(&rt, "retained-atlas-review-panel", "discard-retained-atlas");
    let conflict = exact_panel(&rt, "editor-conflict-row", "discard-record-recovery");
    assert_eq!(
        exact_panel(
            &rt,
            "recovered-description-panel",
            "dismiss-recovered-description"
        ),
        description
    );
    assert_eq!(
        rt.presented_focus_key(),
        Some("dismiss-recovered-description")
    );
    assert_eq!(path(&rt, "shell-mode-bar"), Some(shell.clone()));
    assert_eq!(path(&rt, "workspace"), Some(workspace_path.clone()));
    assert!(rt.elements().iter().any(|e| {
        !e.exiting
            && e.text
                .as_deref()
                .is_some_and(|t| t.contains("Private detached pin label"))
    }));

    // Remove only the reconcile root. The still-retained panels and their
    // nested controls keep their identities; no discard callback is sent.
    rt.update(|s, _| s.reconcile_required = None);
    settle_inventory(&mut rt);
    assert!(path(&rt, "refresh-host").is_none());
    assert_eq!(
        exact_panel(&rt, "retained-atlas-review-panel", "discard-retained-atlas"),
        atlas
    );
    assert_eq!(
        exact_panel(&rt, "editor-conflict-row", "discard-record-recovery"),
        conflict
    );
    assert_eq!(
        exact_panel(
            &rt,
            "recovered-description-panel",
            "dismiss-recovered-description"
        ),
        description
    );
    assert_eq!(
        rt.presented_focus_key(),
        Some("dismiss-recovered-description")
    );
    assert_eq!(path(&rt, "shell-mode-bar"), Some(shell));
    assert_eq!(path(&rt, "workspace"), Some(workspace_path));
    assert_eq!(
        rt.state.recovery_draft.as_deref(),
        Some("Private retained description")
    );
    assert_eq!(
        rt.state.stale_compound_label.text,
        "Private detached pin label"
    );
    assert_eq!(rt.state.loaded_editor.as_ref(), Some(&owner));
    assert_eq!(rt.state.model.editor_record.as_ref(), Some(&owner));
    assert_eq!(rt.state.model.active_path, active);
    assert_eq!(rt.state.model.revision, revision);
    assert_eq!(
        format!("{:?}", rt.state.model.workspace.as_ref().unwrap()),
        workspace
    );
    assert!(rt.state.worker.is_none());
}

#[test]
fn map_title_draft_navigation_and_recovery_are_private_and_explicit() {
    let mut ui = map_title_owner_fixture();
    let accepted = ui.loaded_editor.clone().unwrap();
    let start = ui.map_title_start_guard().unwrap();
    ui.begin_map_title(&start);
    let guard = ui.map_tools.title_guard().unwrap();
    ui.map_title_input(&guard).replace_text("Draft title");
    ui.map_title_input(&guard)
        .ime(&rune::Ime::Preedit("未確定".into(), None, Vec::new()));
    assert!(ui.draft_dirty());
    assert!(ui.candidate_editor().is_err());
    let fields = ui.recovery_buffer_fields();
    assert!(fields.iter().any(|(label, value)| {
        label.contains("Public map title (GM-only review; map map; revision 3)")
            && value == "Draft title"
    }));
    assert!(fields.iter().any(|(label, value)| {
        label.contains("Public map title") && label.contains("composition") && value == "未確定"
    }));
    assert_eq!(ui.model.editor_record.as_ref(), Some(&accepted));
    ui.save_with_draft();
    assert!(ui.worker.is_none());
    assert!(ui.draft_dirty());
    assert!(ui.draft_navigation_prompt_available());
    let epoch = ui
        .begin_draft_transition(crate::draft_navigation::Intent::Mode(
            shell::Mode::Presenter,
        ))
        .unwrap();
    ui.confirm_draft_transition(epoch, Decision::Save);
    assert!(ui.draft_transition.is_some());
    assert!(ui.worker.is_none());
    ui.confirm_draft_transition(epoch, Decision::Cancel);
    assert!(ui.draft_transition.is_none());
    assert!(ui.draft_dirty());
    assert_eq!(ui.model.editor_record.as_ref(), Some(&accepted));
    ui.discard_map_title(&guard);
    assert!(!ui.draft_dirty());
    assert!(ui.recovery_buffer_fields().is_empty());
    assert_eq!(ui.model.editor_record.as_ref(), Some(&accepted));
}

#[test]
fn map_title_stale_owner_late_input_and_ack_retain_without_retry() {
    let mut ui = map_title_owner_fixture();
    let accepted = ui.loaded_editor.clone().unwrap();
    let start = ui.map_title_start_guard().unwrap();
    ui.begin_map_title(&start);
    let guard = ui.map_tools.title_guard().unwrap();
    ui.map_title_input(&guard).replace_text("Proposed title");
    let submission = ui.candidate_editor().unwrap().unwrap();
    let mut response = accepted.clone();
    response.revision = 4;
    response.record["visibility"]["publicTitle"] = serde_json::json!("Proposed title");
    // Changing mode generation retires the title mount without deleting
    // the local draft. An already queued callback must not target any map.
    ui.mode_generation = ui.mode_generation.wrapping_add(1);
    ui.map_title_input(&guard)
        .replace_text("Detached late title");
    ui.map_title_input(&guard)
        .ime(&rune::Ime::Preedit("遅延".into(), None, Vec::new()));
    assert_eq!(ui.map_tools.title_text().unwrap().text, "Proposed title");
    assert!(ui.map_tools.detached_title_dirty());
    assert!(ui.candidate_editor().is_err());
    let fields = ui.recovery_buffer_fields();
    assert!(fields.iter().any(|(label, value)| {
        label.contains("Detached public map title") && value == "Detached late title"
    }));
    assert!(fields.iter().any(|(label, value)| {
        label.contains("Detached public map title")
            && label.contains("composition")
            && value == "遅延"
    }));
    assert!(
        ui.retained_atlas_draft()
            .iter()
            .any(|v| v.contains("Proposed title"))
    );
    let path = ui.model.active_path.clone();
    let ack = EditorAck {
        first_saved_path: None,
        submission,
        accepted: response,
    };
    assert!(ui.accept_editor_ack(ack, "", path.as_ref(), None).is_err());
    assert_eq!(ui.model.editor_record.as_ref(), Some(&accepted));
    assert!(ui.draft_dirty());
    assert!(ui.worker.is_none());
    ui.discard_detached_map_title(Some(guard.epoch));
    assert!(!ui.draft_dirty());
    assert_eq!(ui.model.editor_record.as_ref(), Some(&accepted));
    // Even after explicit old-draft discard, a late callback is detached
    // and cannot re-open the previous title form.
    ui.map_title_input(&guard).replace_text("Later still");
    assert!(ui.map_tools.title_guard().is_none());
    assert!(ui.map_tools.detached_title_dirty());
    assert!(ui.candidate_editor().is_err());
    assert_eq!(ui.model.editor_record.as_ref(), Some(&accepted));
}
