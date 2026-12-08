use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

struct FixedClock;
impl Clock for FixedClock {
    fn now(&self) -> String {
        "2026-01-02T03:04:05Z".into()
    }
}

#[derive(Default)]
struct CounterIds(AtomicU64);
impl IdSource for CounterIds {
    fn next_id(&self) -> String {
        format!("id-{}", self.0.fetch_add(1, Ordering::SeqCst) + 1)
    }
}

fn session() -> Session {
    Session::with_dependencies(Box::new(FixedClock), Box::new(CounterIds::default()))
}

#[cfg(feature = "legacy-sqlite")]
#[tokio::test]
async fn compound_pin_legacy_adapter_retains_exact_parent_destination_and_records() {
    use std::{collections::VecDeque, sync::Mutex};
    struct FixtureIds(Mutex<VecDeque<String>>);
    impl IdSource for FixtureIds {
        fn next_id(&self) -> String {
            self.0.lock().unwrap().pop_front().expect("fixture ID")
        }
    }
    let ids = [
        "campaign",
        " parent ",
        " source map ",
        " destination map ",
        " new location ",
        " new pin ",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let mut session =
        Session::with_dependencies(Box::new(FixedClock), Box::new(FixtureIds(Mutex::new(ids))));
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("compound-legacy.campaign");
    session
        .execute(
            "campaign.new",
            json!({"name":"Atlas fixture","expectedRevision":0}),
        )
        .await
        .unwrap();
    session
        .execute(
            "location.create",
            json!({"name":"Parent","expectedRevision":1}),
        )
        .await
        .unwrap();
    for (revision, name) in [(2, "Source"), (3, "Destination")] {
        session.execute("map.create",json!({"name":name,"kind":"City",
            "image":{"type":"img","url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII="},
            "width":3,"height":2,"expectedRevision":revision})).await.unwrap();
    }
    let accepted = session
        .execute(
            "map.pin.createWithLocation",
            json!({
                "mapId":" source map ","location":{"name":"New place","parentId":" parent "},
                "pin":{"point":{"x":0.25,"y":0.75},"destinationMapId":" destination map "},
                "expectedRevision":4
            }),
        )
        .await
        .unwrap();
    assert_eq!(accepted["location"]["id"], " new location ");
    assert_eq!(accepted["location"]["parentId"], " parent ");
    assert_eq!(accepted["pin"]["id"], " new pin ");
    assert_eq!(accepted["pin"]["destinationMapId"], " destination map ");
    session
        .execute("campaign.save", json!({"path":path,"expectedRevision":5}))
        .await
        .unwrap();
    drop(session);
    let mut old = CampaignRepository::load(&path).unwrap();
    old.name = "Unrelated legacy name edit".into();
    CampaignRepository::save(&path, old).unwrap();
    let mut fresh = Session::default();
    fresh
        .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
        .await
        .unwrap();
    assert_eq!(
        fresh
            .execute("location.get", json!({"locationId":" new location "}))
            .await
            .unwrap()["location"],
        accepted["location"]
    );
    assert_eq!(
        fresh
            .execute("map.get", json!({"mapId":" source map "}))
            .await
            .unwrap()["map"],
        accepted["map"]
    );
}

#[tokio::test]
async fn failed_heartbeat_transaction_preserves_checkpoint_and_running_clock_anchor() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("heartbeat-failure.campaign");
    let mut session = session();
    session
        .execute(
            "campaign.new",
            json!({"name":"Heartbeat","expectedRevision":0}),
        )
        .await
        .unwrap();
    session
        .execute("campaign.save", json!({"path":path,"expectedRevision":1}))
        .await
        .unwrap();
    let campaign_id = session.campaign().unwrap().id.clone();
    let guard = || PresenterInput {
        campaign_id: campaign_id.clone(),
        expected_presentation_revision: 2,
    };
    // Establish known deterministic clock and durable initial checkpoint.
    let start = Instant::now();
    let campaign = session.saved_campaign.as_ref().unwrap();
    let initial = session
        .presenter
        .transition(presenter::Action::Play, None, campaign, &path, start)
        .unwrap();
    assert_eq!(initial.revision, guard().expected_presentation_revision);
    session
        .storage
        .as_mut()
        .unwrap()
        .save_checkpoint(&campaign_id, initial.checkpoint())
        .await
        .unwrap();
    session.presenter = initial;
    let before = session.presenter.checkpoint().clone();
    session
        .storage
        .as_ref()
        .unwrap()
        .test_fail_checkpoint(true)
        .await
        .unwrap();
    let at = start + std::time::Duration::from_secs(6);
    assert!(session.presenter_heartbeat(guard(), at).await.is_err());
    assert_eq!(session.presenter.checkpoint(), &before);
    assert_eq!(
        session.presenter.revision,
        guard().expected_presentation_revision
    );
    assert_eq!(session.presenter.elapsed_ms(at), 6_000);
    assert_eq!(
        session
            .storage
            .as_ref()
            .unwrap()
            .load_checkpoint(&campaign_id)
            .await
            .unwrap(),
        before
    );
    session
        .storage
        .as_ref()
        .unwrap()
        .test_fail_checkpoint(false)
        .await
        .unwrap();
    // Same timestamp remains due: failed transaction never adopted the
    // candidate anchor or delayed retry by another five seconds.
    let ack = session.presenter_heartbeat(guard(), at).await.unwrap();
    assert_eq!(ack["checkpointed"], true);
    assert_eq!(ack["elapsedMs"], 6_000);
    assert_eq!(
        session.presenter.revision,
        guard().expected_presentation_revision
    );
    assert_eq!(
        session
            .storage
            .as_ref()
            .unwrap()
            .load_checkpoint(&campaign_id)
            .await
            .unwrap(),
        *session.presenter.checkpoint()
    );
    let early = session
        .presenter_heartbeat(guard(), at + std::time::Duration::from_secs(1))
        .await
        .unwrap();
    assert_eq!(early["checkpointed"], false);
    assert_eq!(early["elapsedMs"], 7_000);
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
async fn first_save_draft() -> Session {
    let mut session = session();
    session
        .execute(
            "campaign.new",
            json!({"name":"Unsaved fixture","expectedRevision":0}),
        )
        .await
        .unwrap();
    let npc = session
        .execute("npc.create", json!({"name":"Scout","expectedRevision":1}))
        .await
        .unwrap();
    let npc_id = npc["npc"]["id"].clone();
    session
        .execute("npc.update", json!({
            "npcId":npc_id,"expectedRevision":2,
            "notes":[{"type":"img","url":"data:image/png;base64,Zmlyc3Qtc2F2ZS1maXh0dXJl","children":[{"text":""}]}]
        }))
        .await
        .unwrap();
    let workspace = session
        .execute("workspace.status", json!({}))
        .await
        .unwrap();
    session.execute("workspace.apply", json!({
        "campaignId":workspace["campaignId"],
        "expectedWorkspaceRevision":workspace["workspaceRevision"],
        "action":{"kind":"open","destination":{"kind":"record","recordKind":"npc","recordId":npc_id}}
    })).await.unwrap();
    session
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
async fn draft_snapshot(session: &mut Session) -> Value {
    json!({
        "campaign":session.inspect(),
        "history":session.execute("history.status",json!({})).await.unwrap(),
        "workspace":session.execute("workspace.status",json!({})).await.unwrap(),
        "presenter":session.execute("presentation.status",json!({})).await.unwrap(),
    })
}

#[tokio::test]
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
async fn first_save_rejected_stage_verification_and_destination_race_leave_draft_unchanged() {
    let folder = tempfile::tempdir().unwrap();
    let destination = folder.path().join("initial.campaign");
    let mut session = first_save_draft().await;
    let before = draft_snapshot(&mut session).await;
    let revision = session.revision;
    session.initial_save_hook = Some(Box::new(|phase, path| {
        if phase == storage::InitialSavePhase::AfterWrite {
            assert!(path.join("campaign.sqlite").is_file());
            let image = std::fs::read_dir(path.join("assets"))
                .map_err(|error| error.to_string())?
                .next()
                .ok_or("Fixture image missing.")?
                .map_err(|error| error.to_string())?;
            std::fs::remove_file(image.path()).map_err(|error| error.to_string())?;
        }
        Ok(())
    }));
    let error = session
        .execute(
            "campaign.save",
            json!({"path":destination,"expectedRevision":revision}),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, "storage");
    assert!(error.published_path.is_none());
    assert!(
        !destination.exists(),
        "a failed independent reopen cannot publish"
    );
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    assert_eq!(draft_snapshot(&mut session).await, before);

    session.initial_save_hook = Some(Box::new(|phase, path| {
        if phase == storage::InitialSavePhase::BeforePublish {
            // Even an empty directory appearing after validation must
            // win the race; a plain Unix rename could replace it.
            std::fs::create_dir(path).map_err(|error| error.to_string())?;
        }
        Ok(())
    }));
    let error = session
        .execute(
            "campaign.save",
            json!({"path":destination,"expectedRevision":revision}),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, "storage");
    assert!(error.published_path.is_none());
    assert!(destination.is_dir());
    assert_eq!(std::fs::read_dir(&destination).unwrap().count(), 0);
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    assert_eq!(draft_snapshot(&mut session).await, before);

    // A new destination succeeds without discarding or rebuilding the draft.
    let retry = folder.path().join("retry.campaign");
    let saved = session
        .execute(
            "campaign.save",
            json!({"path":retry,"expectedRevision":revision}),
        )
        .await
        .unwrap();
    assert_eq!(saved["revision"], revision + 1);
    assert_eq!(saved["dirty"], false);
    assert_eq!(saved["path"], json!(retry.canonicalize().unwrap()));
    assert_eq!(saved["campaign"], before["campaign"]["campaign"]);
    assert_eq!(
        session.workspace_status().unwrap()["state"],
        before["workspace"]["state"]
    );
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 2);
}

#[tokio::test]
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
async fn first_save_postpublication_lock_failure_reports_path_and_preserves_both_packages() {
    use std::sync::{Arc, Mutex};

    let folder = tempfile::tempdir().unwrap();
    let destination = folder.path().join("published.campaign");
    let mut session = first_save_draft().await;
    let before = draft_snapshot(&mut session).await;
    let revision = session.revision;
    let held_lock = Arc::new(Mutex::new(None));
    let competing_writer = Arc::clone(&held_lock);
    session.initial_save_hook = Some(Box::new(move |phase, path| {
        if phase == storage::InitialSavePhase::AfterPublish {
            *competing_writer.lock().unwrap() = Some(storage::lock_package(path)?);
        }
        Ok(())
    }));
    let error = session
        .execute(
            "campaign.save",
            json!({"path":destination,"expectedRevision":revision}),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, "published_not_adopted");
    assert_eq!(
        error.published_path.as_deref(),
        Some(destination.canonicalize().unwrap().as_path())
    );
    assert_eq!(
        serde_json::to_value(&error).unwrap()["publishedPath"],
        json!(destination.canonicalize().unwrap())
    );
    assert!(error.message.contains("draft remains unsaved"));
    assert_eq!(error.action.as_deref(), Some("campaign.save"));
    assert_eq!(draft_snapshot(&mut session).await, before);
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);

    drop(held_lock.lock().unwrap().take());
    let published = storage::Storage::open(&destination, false).await.unwrap();
    let records = published.load().await.unwrap();
    assert_eq!(
        serde_json::to_value(&records).unwrap(),
        before["campaign"]["campaign"]
    );
    assert_eq!(
        serde_json::to_value(
            published
                .load_workspace(&records.id)
                .await
                .unwrap()
                .unwrap()
        )
        .unwrap(),
        before["workspace"]["state"]
    );
    assert!(
        published.load_checkpoint(&records.id).await.unwrap() == presenter::Checkpoint::default()
    );
    drop(published);
    let error = session
        .execute(
            "campaign.save",
            json!({"path":destination,"expectedRevision":revision}),
        )
        .await
        .unwrap_err();
    assert_eq!(
        error.code, "storage",
        "retry may not overwrite a published package"
    );
    assert_eq!(draft_snapshot(&mut session).await, before);
    let retry = folder.path().join("another.campaign");
    session
        .execute(
            "campaign.save",
            json!({"path":retry,"expectedRevision":revision}),
        )
        .await
        .unwrap();
    assert!(destination.join("campaign.sqlite").is_file());
    assert!(retry.join("campaign.sqlite").is_file());
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 2);
}

#[tokio::test]
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
async fn first_save_rejects_adoption_if_a_competing_writer_edited_published_records() {
    let folder = tempfile::tempdir().unwrap();
    let destination = folder.path().join("edited.campaign");
    let mut session = first_save_draft().await;
    let before = draft_snapshot(&mut session).await;
    let revision = session.revision;
    session.initial_save_hook = Some(Box::new(|phase, path| {
        if phase == storage::InitialSavePhase::AfterPublish {
            // An independent runtime acts as a cooperating competing writer
            // between the rename and the first host's adoption attempt.
            let path = path.to_owned();
            std::thread::spawn(move || {
                tokio::runtime::Builder::new_current_thread()
                    .build()
                    .map_err(|error| error.to_string())?
                    .block_on(async {
                        let mut competing = storage::Storage::open(&path, false).await?;
                        let mut records = competing.load().await?;
                        records.npcs[0].name = "Competing edit".into();
                        competing.save_with_state(&records, None, None).await
                    })
            })
            .join()
            .map_err(|_| "Competing fixture writer panicked.".to_owned())??;
        }
        Ok(())
    }));
    let error = session
        .execute(
            "campaign.save",
            json!({"path":destination,"expectedRevision":revision}),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, "published_not_adopted");
    assert!(error
        .message
        .contains("changed before its writer could be adopted"));
    assert_eq!(
        error.published_path,
        Some(destination.canonicalize().unwrap())
    );
    assert_eq!(draft_snapshot(&mut session).await, before);
    let reopened = storage::Storage::open(&destination, false).await.unwrap();
    assert_eq!(
        reopened.load().await.unwrap().npcs[0].name,
        "Competing edit"
    );
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[tokio::test]
async fn injected_clock_and_ids_make_new_campaign_data_deterministic() {
    let mut session = session();
    let created = session
        .execute(
            "campaign.new",
            json!({"name":"Deterministic","expectedRevision":0}),
        )
        .await
        .unwrap();
    assert_eq!(created["campaign"]["id"], "id-1");
    assert_eq!(created["campaign"]["createdAt"], "2026-01-02T03:04:05Z");
    assert_eq!(created["campaign"]["updatedAt"], "2026-01-02T03:04:05Z");

    let npc = session
        .execute("npc.create", json!({"name":"Scout","expectedRevision":1}))
        .await
        .unwrap();
    assert_eq!(npc["npc"]["id"], "id-2");
    let location = session
        .execute(
            "location.create",
            json!({"name":"Village","expectedRevision":2}),
        )
        .await
        .unwrap();
    assert_eq!(location["location"]["id"], "id-3");
    let inspected = session
        .execute("campaign.inspect", json!({}))
        .await
        .unwrap();
    assert_eq!(inspected["campaign"]["updatedAt"], "2026-01-02T03:04:05Z");
    assert_eq!(inspected["revision"], 3);
}

#[tokio::test]
async fn no_campaign_queries_and_stale_writes_are_structured() {
    let mut session = session();
    let history = session.execute("history.status", json!({})).await.unwrap();
    assert_eq!(history["history"]["canUndo"], false);
    let missing = session.execute("npc.list", json!({})).await.unwrap_err();
    assert_eq!(missing.code, "no_campaign");
    session
        .execute(
            "campaign.new",
            json!({"name":"Campaign","expectedRevision":0}),
        )
        .await
        .unwrap();
    let stale = session
        .execute("npc.create", json!({"name":"Scout","expectedRevision":0}))
        .await
        .unwrap_err();
    assert_eq!(stale.code, "conflict");
    assert_eq!(stale.expected_revision, Some(0));
    assert_eq!(stale.actual_revision, Some(1));
}

#[tokio::test]
async fn sessions_persist_details_beats_notes_links_and_history() {
    let mut session = session();
    session
        .execute(
            "campaign.new",
            json!({"name":"Session test","expectedRevision":0}),
        )
        .await
        .unwrap();
    let npc = session
        .execute("npc.create", json!({"name":"Niya","expectedRevision":1}))
        .await
        .unwrap();
    let location = session
        .execute(
            "location.create",
            json!({"name":"Eastern Seawall","expectedRevision":2}),
        )
        .await
        .unwrap();
    let created = session
        .execute(
            "session.create",
            json!({"title":" The Low Tide ","number":8,"date":" 2026-11-14 ",
                "previous":false,"expectedRevision":3}),
        )
        .await
        .unwrap();
    let id = created["session"]["id"].as_str().unwrap().to_owned();
    assert_eq!(created["session"]["title"], "The Low Tide");
    assert_eq!(created["session"]["number"], 8);
    let automatically_numbered = session
        .execute(
            "session.create",
            json!({"title":"A Quiet Bargain","expectedRevision":4,
                "prep":[{"type":"p","children":[{"text":"Breakfast."}]}],
                "beats":[{"id":"bargain-1","title":"Talk","notes":[{"type":"p","children":[{"text":"Listen."}]}],"status":"planned"}]}),
        )
        .await
        .unwrap();
    assert_eq!(automatically_numbered["session"]["number"], 9);
    assert_eq!(automatically_numbered["session"]["prep"][0]["type"], "p");
    assert_eq!(
        automatically_numbered["session"]["beats"][0]["status"],
        "planned"
    );
    let mut draft = created["session"].clone();
    draft["prep"] = json!([{"type":"p","children":[{"text":"Meet Niya."}]}]);
    draft["happened"] = json!([{"type":"p","children":[{"text":"The party chose the tunnel."}]}]);
    draft["summary"] = json!([{"type":"p","children":[{"text":"A lantern waits below."}]},
        {"type":"custom-block","children":[{"text":"Keep unknown nodes"}]}]);
    draft["beats"] = json!([
        {"id":"beat-1","title":"Meet Niya","notes":[{"type":"p","children":[{"text":"Tide chart."}]}],"status":"planned"},
        {"id":"beat-2","title":"Follow the lantern","notes":[{"type":"p","children":[{"text":"One route."}]}],"status":"happened"}
    ]);
    draft["links"] = json!([
        {"kind":"npc","targetId":npc["npc"]["id"],"label":"Witness"},
        {"kind":"location","targetId":location["location"]["id"],"label":"Last seen"}
    ]);
    let updated = session
        .execute(
            "session.update",
            json!({"session":draft,"expectedRevision":5}),
        )
        .await
        .unwrap();
    assert_eq!(updated["session"]["beats"][1]["status"], "happened");
    assert_eq!(updated["session"]["summary"][1]["type"], "custom-block");
    assert_eq!(updated["revision"], 6);
    let listed = session.execute("session.list", json!({})).await.unwrap();
    assert_eq!(listed["sessions"].as_array().unwrap().len(), 2);
    let fetched = session
        .execute("session.get", json!({"sessionId":id}))
        .await
        .unwrap();
    assert_eq!(fetched["session"], updated["session"]);

    let before_invalid = session
        .execute("campaign.inspect", json!({}))
        .await
        .unwrap();
    let history_before_invalid = session.execute("history.status", json!({})).await.unwrap();
    let mut invalid = updated["session"].clone();
    invalid["beats"][0]["status"] = json!("unknown");
    let rejected = session
        .execute(
            "session.update",
            json!({"session":invalid,"expectedRevision":6}),
        )
        .await
        .unwrap_err();
    assert_eq!(rejected.code, "validation");
    assert_eq!(
        session
            .execute("campaign.inspect", json!({}))
            .await
            .unwrap(),
        before_invalid
    );
    assert_eq!(
        session.execute("history.status", json!({})).await.unwrap()["history"]["length"],
        history_before_invalid["history"]["length"]
    );

    let history_before_no_op = session.execute("history.status", json!({})).await.unwrap();
    let no_op = session
        .execute(
            "session.update",
            json!({"session":updated["session"],"expectedRevision":6}),
        )
        .await
        .unwrap();
    assert_eq!(no_op["revision"], 6);
    assert_eq!(
        session.execute("history.status", json!({})).await.unwrap()["history"]["length"],
        history_before_no_op["history"]["length"]
    );

    let undone = session
        .execute("history.undo", json!({"expectedRevision":6}))
        .await
        .unwrap();
    assert_eq!(undone["revision"], 7);
    assert_eq!(
        session
            .execute("session.get", json!({"sessionId":id}))
            .await
            .unwrap()["session"]["beats"],
        json!([])
    );
    let redone = session
        .execute("history.redo", json!({"expectedRevision":7}))
        .await
        .unwrap();
    assert_eq!(redone["revision"], 8);
    assert_eq!(
        session
            .execute("session.get", json!({"sessionId":id}))
            .await
            .unwrap()["session"]["beats"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let undone_update = session
        .execute("history.undo", json!({"expectedRevision":8}))
        .await
        .unwrap();
    assert_eq!(undone_update["revision"], 9);
    assert_eq!(
        session
            .execute("session.get", json!({"sessionId":id}))
            .await
            .unwrap()["session"]["beats"],
        json!([])
    );
    let removed = session
        .execute("history.undo", json!({"expectedRevision":9}))
        .await
        .unwrap();
    assert_eq!(removed["revision"], 10);
    assert_eq!(
        session.execute("session.list", json!({})).await.unwrap()["sessions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let restored = session
        .execute("history.redo", json!({"expectedRevision":10}))
        .await
        .unwrap();
    assert_eq!(restored["revision"], 11);
    assert_eq!(
        session
            .execute("session.get", json!({"sessionId":id}))
            .await
            .unwrap()["session"]["beats"],
        json!([])
    );
    let restored_update = session
        .execute("history.redo", json!({"expectedRevision":11}))
        .await
        .unwrap();
    assert_eq!(restored_update["revision"], 12);
    assert_eq!(
        session
            .execute("session.get", json!({"sessionId":id}))
            .await
            .unwrap()["session"]["beats"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn session_references_and_backlinks_follow_live_state_and_history() {
    let mut state = session();
    for (method, params) in [
        ("session.references", json!({"sessionId":"missing"})),
        (
            "session.backlinks",
            json!({"kind":"npc","targetId":"missing"}),
        ),
    ] {
        let error = state.execute(method, params).await.unwrap_err();
        assert_eq!(error.code, "no_campaign");
    }

    state
        .execute(
            "campaign.new",
            json!({"name":"Reference test","expectedRevision":0}),
        )
        .await
        .unwrap();
    let npc = state
        .execute(
            "npc.create",
            json!({"name":"Niya Jade","expectedRevision":1}),
        )
        .await
        .unwrap();
    let npc_id = npc["npc"]["id"].as_str().unwrap().to_owned();
    // Duplicate display name on another kind proves resolution is by ID.
    let location = state
        .execute(
            "location.create",
            json!({"name":"Niya Jade","expectedRevision":2}),
        )
        .await
        .unwrap();
    let location_id = location["location"]["id"].as_str().unwrap().to_owned();
    let faction = state
        .execute(
            "faction.create",
            json!({"name":"Dockworkers' Guild","expectedRevision":3}),
        )
        .await
        .unwrap();
    let faction_id = faction["faction"]["id"].as_str().unwrap().to_owned();
    let item = state
        .execute(
            "item.create",
            json!({"name":"Tide Chart","expectedRevision":4}),
        )
        .await
        .unwrap();
    let item_id = item["item"]["id"].as_str().unwrap().to_owned();
    let thread = state
        .execute(
            "thread.create",
            json!({"title":"The Missing Morrow","expectedRevision":5}),
        )
        .await
        .unwrap();
    let thread_id = thread["thread"]["id"].as_str().unwrap().to_owned();
    let unused = state
        .execute("npc.create", json!({"name":"Unused","expectedRevision":6}))
        .await
        .unwrap();
    let unused_id = unused["npc"]["id"].as_str().unwrap().to_owned();

    let lost = state
        .execute(
            "thread.create",
            json!({"title":"Lost thread","expectedRevision":7}),
        )
        .await
        .unwrap();
    let lost_id = lost["thread"]["id"].as_str().unwrap().to_owned();
    let first = state
        .execute(
            "session.create",
            json!({
                "title":"The Low Tide","number":8,"date":"2026-11-14","previous":false,
                "links":[
                    {"kind":"npc","targetId":npc_id,"label":"Witness"},
                    {"kind":"location","targetId":location_id,"label":"Last seen"},
                    {"kind":"item","targetId":item_id,"label":"Clue"},
                    {"kind":"thread","targetId":lost_id,"label":"Lost thread"}
                ],
                "expectedRevision":8
            }),
        )
        .await
        .unwrap();
    let first_id = first["session"]["id"].as_str().unwrap().to_owned();
    let second = state
        .execute(
            "session.create",
            json!({
                "title":"A Quiet Bargain","number":3,"previous":true,
                "links":[
                    {"kind":"npc","targetId":npc_id,"label":"Ally"},
                    {"kind":"faction","targetId":faction_id,"label":"Employer"},
                    {"kind":"thread","targetId":thread_id,"label":"Origin"}
                ],
                "expectedRevision":9
            }),
        )
        .await
        .unwrap();
    let second_id = second["session"]["id"].as_str().unwrap().to_owned();
    let third = state
        .execute(
            "session.create",
            json!({
                "title":"Bells at Dusk","number":5,
                "links":[{"kind":"location","targetId":location_id,"label":"Visited"}],
                "expectedRevision":10
            }),
        )
        .await
        .unwrap();
    let third_id = third["session"]["id"].as_str().unwrap().to_owned();

    let lost_target = json!({"kind":"thread","id":lost_id});
    state
        .execute(
            "record.deletePermanent",
            json!({"target":lost_target,
        "confirmation":{"target":lost_target,"confirmed":true},"expectedRevision":11}),
        )
        .await
        .unwrap();
    let before_query = state.execute("campaign.inspect", json!({})).await.unwrap();
    let history_before_query = state.execute("history.status", json!({})).await.unwrap();
    assert_eq!(before_query["dirty"], true);
    let references = state
        .execute("session.references", json!({"sessionId":first_id}))
        .await
        .unwrap();
    assert_eq!(references["revision"], 12);
    assert_eq!(
        references["references"],
        json!([
            {"kind":"npc","targetId":npc_id,"label":"Witness","available":true,"name":"Niya Jade"},
            {"kind":"location","targetId":location_id,"label":"Last seen","available":true,"name":"Niya Jade"},
            {"kind":"item","targetId":item_id,"label":"Clue","available":true,"name":"Tide Chart"},
            {"kind":"thread","targetId":lost_id,"label":"Lost thread","available":false,"name":null}
        ])
    );
    let backlinks = state
        .execute("session.backlinks", json!({"kind":"npc","targetId":npc_id}))
        .await
        .unwrap();
    assert_eq!(
        backlinks["sessions"],
        json!([
            {"id":first_id,"title":"The Low Tide","number":8,"date":"2026-11-14","previous":false,"label":"Witness"},
            {"id":second_id,"title":"A Quiet Bargain","number":3,"date":"","previous":true,"label":"Ally"}
        ])
    );
    assert_eq!(
        state
            .execute(
                "session.backlinks",
                json!({"kind":"location","targetId":location_id}),
            )
            .await
            .unwrap()["sessions"],
        json!([
            {"id":first_id,"title":"The Low Tide","number":8,"date":"2026-11-14","previous":false,"label":"Last seen"},
            {"id":third_id,"title":"Bells at Dusk","number":5,"date":"","previous":false,"label":"Visited"}
        ])
    );
    assert_eq!(
        state
            .execute(
                "session.backlinks",
                json!({"kind":"npc","targetId":unused_id}),
            )
            .await
            .unwrap()["sessions"],
        json!([])
    );
    assert_eq!(
        state
            .execute(
                "session.backlinks",
                json!({"kind":"item","targetId":"never-existed"}),
            )
            .await
            .unwrap()["sessions"],
        json!([])
    );
    for params in [
        json!({"kind":"puzzle","targetId":npc_id}),
        json!({"kind":"npc","targetId":"   "}),
    ] {
        let error = state
            .execute("session.backlinks", params)
            .await
            .unwrap_err();
        assert_eq!(error.code, "validation");
    }
    let missing_session = state
        .execute("session.references", json!({"sessionId":"missing"}))
        .await
        .unwrap_err();
    assert_eq!(missing_session.code, "not_found");
    assert_eq!(
        state.execute("campaign.inspect", json!({})).await.unwrap(),
        before_query
    );
    assert_eq!(
        state.execute("history.status", json!({})).await.unwrap(),
        history_before_query
    );

    // Rename through the public action; labels and order stay authored.
    state
        .execute(
            "npc.update",
            json!({"npcId":npc_id,"name":"Niya Jade Renamed","expectedRevision":12}),
        )
        .await
        .unwrap();
    let renamed = state
        .execute("session.references", json!({"sessionId":first_id}))
        .await
        .unwrap();
    assert_eq!(renamed["references"][0]["name"], "Niya Jade Renamed");
    assert_eq!(renamed["references"][0]["label"], "Witness");
    assert_eq!(renamed["references"][1]["name"], "Niya Jade");
    let undo = state
        .execute("history.undo", json!({"expectedRevision":13}))
        .await
        .unwrap();
    assert_eq!(undo["revision"], 14);
    assert_eq!(
        state
            .execute("session.references", json!({"sessionId":first_id}))
            .await
            .unwrap()["references"][0]["name"],
        "Niya Jade"
    );
    let redo = state
        .execute("history.redo", json!({"expectedRevision":14}))
        .await
        .unwrap();
    assert_eq!(redo["revision"], 15);
    assert_eq!(
        state
            .execute("session.references", json!({"sessionId":first_id}))
            .await
            .unwrap()["references"][0]["name"],
        "Niya Jade Renamed"
    );

    // Editing session-owned links updates backlinks immediately.
    let mut second_record = state
        .execute("session.get", json!({"sessionId":second_id}))
        .await
        .unwrap()["session"]
        .clone();
    second_record["links"] = json!([
        {"kind":"faction","targetId":faction_id,"label":"Employer"},
        {"kind":"thread","targetId":thread_id,"label":"Origin"}
    ]);
    state
        .execute(
            "session.update",
            json!({"session":second_record,"expectedRevision":15}),
        )
        .await
        .unwrap();
    assert_eq!(
        state
            .execute("session.backlinks", json!({"kind":"npc","targetId":npc_id}),)
            .await
            .unwrap()["sessions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    state
        .execute("history.undo", json!({"expectedRevision":16}))
        .await
        .unwrap();
    assert_eq!(
        state
            .execute("session.backlinks", json!({"kind":"npc","targetId":npc_id}),)
            .await
            .unwrap()["sessions"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    state
        .execute("history.redo", json!({"expectedRevision":17}))
        .await
        .unwrap();
    assert_eq!(
        state
            .execute("session.backlinks", json!({"kind":"npc","targetId":npc_id}),)
            .await
            .unwrap()["sessions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // Deleting a target makes it unavailable but preserves the reference.
    state
        .execute(
            "record.deletePermanent", json!({"target":{"kind":"item","id":item_id},"expectedRevision":18,"confirmation":{"target":{"kind":"item","id":item_id},"confirmed":true}}),
        )
        .await
        .unwrap();
    let deleted_references = state
        .execute("session.references", json!({"sessionId":first_id}))
        .await
        .unwrap();
    assert_eq!(deleted_references["references"][2]["available"], false);
    assert_eq!(deleted_references["references"][2]["name"], Value::Null);
    assert_eq!(deleted_references["references"][2]["label"], "Clue");
    assert_eq!(
        state
            .execute(
                "session.backlinks",
                json!({"kind":"item","targetId":item_id}),
            )
            .await
            .unwrap()["sessions"][0]["id"],
        first_id
    );
    state
        .execute("history.undo", json!({"expectedRevision":19}))
        .await
        .unwrap();
    assert_eq!(
        state
            .execute("session.references", json!({"sessionId":first_id}))
            .await
            .unwrap()["references"][2]["name"],
        "Tide Chart"
    );
}

#[test]
fn session_place_discovery_lists_actions_and_requires_nullable_beat_place() {
    let description = Session::discover();
    for (group, methods) in [
        ("queries", &["session.places", "session.placeBacklinks"][..]),
        (
            "mutations",
            &[
                "session.visit.record",
                "session.visit.update",
                "session.visit.remove",
                "session.visit.reorder",
                "session.beat.setPlace",
            ][..],
        ),
    ] {
        for method in methods {
            assert!(description[group]
                .as_array()
                .unwrap()
                .contains(&json!(method)));
            assert!(description["methods"][method].is_object());
        }
    }
    let schema = &description["methods"]["session.beat.setPlace"];
    assert!(
        schema["required"]
            .as_array()
            .unwrap()
            .contains(&json!("place")),
        "{schema}"
    );
    assert_eq!(
        schema["properties"]["place"]["$ref"],
        "#/$defs/RequiredPlace"
    );
    assert!(
        schema["$defs"]["RequiredPlace"]["anyOf"]
            .as_array()
            .unwrap()
            .contains(&json!({"type":"null"})),
        "{schema}"
    );
    assert!(parse::<SetSessionBeatPlace>(
        json!({"sessionId":"s","beatId":"b","expectedRevision":0,"place":null})
    )
    .is_ok());
    assert!(parse::<SetSessionBeatPlace>(
        json!({"sessionId":"s","beatId":"b","expectedRevision":0})
    )
    .is_err());
}

#[tokio::test]
async fn session_reference_lookup_isolates_equal_ids_across_kinds() {
    let mut state = session();
    state.campaign = Some(
        serde_json::from_value(json!({
            "format": "ttrpg-campaign", "schemaVersion": 1,
            "id": "campaign-shared", "name": "Shared IDs",
            "createdAt": "2026-01-01", "updatedAt": "2026-01-01",
            "section": null, "sidebar": {"width": 256, "open": true},
            "workspace": null,
            "npcs": [{"id": "shared", "name": "Shared NPC",
                "notes": [{"type": "p", "children": [{"text": ""}]}]}],
            "locations": [
                {"id": " shared ", "name": "Padded Location", "image": null, "publicDescription": "", "gmNotes": ""},
                {"id": "shared", "name": "Shared Location", "image": null, "publicDescription": "", "gmNotes": ""}
            ],
            "sessions": [{"id": "session-1", "title": "One", "number": 1,
                "links": [
                    {"kind": "npc", "targetId": "shared", "label": "NPC role"},
                    {"kind": "location", "targetId": " shared ", "label": "Padded place role"},
                    {"kind": "location", "targetId": "shared", "label": "Place role"}
                ]}]
        }))
        .unwrap(),
    );
    state.revision = 1;
    let references = state
        .execute("session.references", json!({"sessionId":"session-1"}))
        .await
        .unwrap();
    assert_eq!(
        references["references"],
        json!([
            {"kind":"npc","targetId":"shared","label":"NPC role","available":true,"name":"Shared NPC"},
            {"kind":"location","targetId":" shared ","label":"Padded place role","available":true,"name":"Padded Location"},
            {"kind":"location","targetId":"shared","label":"Place role","available":true,"name":"Shared Location"}
        ])
    );
    assert_eq!(
        state
            .execute(
                "session.backlinks",
                json!({"kind":"npc","targetId":"shared"}),
            )
            .await
            .unwrap()["sessions"][0]["label"],
        "NPC role"
    );
    assert_eq!(
        state
            .execute(
                "session.backlinks",
                json!({"kind":"location","targetId":"shared"}),
            )
            .await
            .unwrap()["sessions"][0]["label"],
        "Place role"
    );
    assert_eq!(
        state
            .execute(
                "session.backlinks",
                json!({"kind":"location","targetId":" shared "}),
            )
            .await
            .unwrap()["sessions"][0]["label"],
        "Padded place role"
    );
    assert_eq!(
        state
            .execute(
                "session.backlinks",
                json!({"kind":"location","targetId":"shared "})
            )
            .await
            .unwrap()["sessions"],
        json!([])
    );
    assert_eq!(
        state
            .execute("session.get", json!({"sessionId":"session-1"}))
            .await
            .unwrap()["session"]["links"][1]["targetId"],
        " shared ",
        "queries must not rewrite stored target IDs"
    );
}

#[tokio::test]
async fn map_geometry_queries_follow_configuration_history_and_read_only_state() {
    let mut state = session();
    for (method, params) in [
        (
            "map.snap",
            json!({"mapId":"missing","point":{"x":0.5,"y":0.5}}),
        ),
        (
            "map.measure",
            json!({"mapId":"missing","points":[{"x":0.1,"y":0.5},{"x":0.2,"y":0.5}]}),
        ),
        (
            "map.calibrate",
            json!({"mapId":"missing","pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.2,"y":0.5},"knownDistance":10,"units":"feet","expectedRevision":0}),
        ),
        (
            "map.configure",
            json!({"mapId":"missing","snap":true,"expectedRevision":0}),
        ),
    ] {
        let error = state.execute(method, params).await.unwrap_err();
        assert_eq!(error.code, "no_campaign");
    }

    let mut revision = state
        .execute(
            "campaign.new",
            json!({"name":"Map geometry test","expectedRevision":0}),
        )
        .await
        .unwrap()["revision"]
        .as_u64()
        .unwrap();
    let location = state
        .execute(
            "location.create",
            json!({"name":"Dock","expectedRevision":revision}),
        )
        .await
        .unwrap();
    revision = location["revision"].as_u64().unwrap();
    let location_id = location["location"]["id"].as_str().unwrap().to_owned();
    let map = state
        .execute(
            "map.create",
            json!({
                "name":"Harbor battle map", "kind":"Battle",
                "image":{"type":"img","url":"data:image/png;base64,bWFw"},
                "width":1000, "height":500,
                "pins":[{"id":"pin-1","x":0.56,"y":0.65,"locationId":location_id,"label":"Dock","destinationMapId":null}],
                "party":{"x":0.2,"y":0.8},
                "expectedRevision":revision
            }),
        )
        .await
        .unwrap();
    revision = map["revision"].as_u64().unwrap();
    let map_id = map["map"]["id"].as_str().unwrap().to_owned();
    let image_before = map["map"]["image"].clone();
    assert_eq!(map["map"]["calibration"], Value::Null);
    assert_eq!(map["map"]["grid"]["mode"], "none");
    assert_eq!(map["map"]["snap"], false);

    let uncalibrated = state
        .execute(
            "map.measure",
            json!({"mapId":map_id,"points":[{"x":0.1,"y":0.5},{"x":0.35,"y":0.5}]}),
        )
        .await
        .unwrap();
    assert_eq!(uncalibrated["units"], "imagePixels");
    assert_eq!(uncalibrated["total"], 250.0);

    let stale = state
        .execute(
            "map.calibrate",
            json!({"mapId":map_id,"pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.2,"y":0.5},"knownDistance":10,"units":"feet","expectedRevision":revision - 1}),
        )
        .await
        .unwrap_err();
    assert_eq!(stale.code, "conflict");
    let calibrated = state
        .execute(
            "map.calibrate",
            json!({"mapId":map_id,"pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.2,"y":0.5},"knownDistance":10,"units":"feet","expectedRevision":revision}),
        )
        .await
        .unwrap();
    revision = calibrated["revision"].as_u64().unwrap();
    assert_eq!(calibrated["map"]["calibration"]["units"], "feet");
    assert_eq!(calibrated["map"]["calibration"]["pixelsPerUnit"], 10.0);
    let equivalent_calibration = state
        .execute(
            "map.calibrate",
            json!({"mapId":map_id,"pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.3,"y":0.5},"knownDistance":20,"units":"feet","expectedRevision":revision}),
        )
        .await
        .unwrap();
    assert_eq!(equivalent_calibration["revision"], revision);
    let measured = state
        .execute(
            "map.measure",
            json!({"mapId":map_id,"points":[{"x":0.1,"y":0.5},{"x":0.35,"y":0.5}]}),
        )
        .await
        .unwrap();
    assert_eq!(measured["total"], 25.0);
    assert_eq!(measured["units"], "feet");

    let configured = state
        .execute(
            "map.configure",
            json!({"mapId":map_id,"grid":{"mode":"square","visible":true,"size":100.0,"offsetX":150.0,"offsetY":100.0,"orientation":"pointy"},"snap":true,"expectedRevision":revision}),
        )
        .await
        .unwrap();
    revision = configured["revision"].as_u64().unwrap();
    let stored = state
        .execute("map.get", json!({"mapId":map_id}))
        .await
        .unwrap();
    assert_eq!(stored["map"]["pins"][0]["x"], 0.56);
    assert_eq!(stored["map"]["party"], json!({"x":0.2,"y":0.8}));
    assert_eq!(stored["map"]["grid"]["visible"], true);
    assert_eq!(stored["map"]["snap"], true);

    // Older map-update payloads that omit the new settings preserve them.
    let legacy_update = state
        .execute(
            "map.update",
            json!({
                "map":{"id":map_id,"name":"Harbor battle map renamed","kind":"Battle",
                    "image":{"type":"img","url":"data:image/png;base64,bWFw"},
                    "width":1000,"height":500,"locationIds":[],"pins":[],"party":null},
                "expectedRevision":revision
            }),
        )
        .await
        .unwrap();
    revision = legacy_update["revision"].as_u64().unwrap();
    assert_eq!(legacy_update["map"]["name"], "Harbor battle map renamed");
    assert_eq!(legacy_update["map"]["calibration"]["units"], "feet");
    assert_eq!(legacy_update["map"]["grid"]["mode"], "square");
    assert_eq!(legacy_update["map"]["snap"], true);

    let snapped = state
        .execute(
            "map.snap",
            json!({"mapId":map_id,"point":{"x":0.24,"y":0.21}}),
        )
        .await
        .unwrap();
    assert_eq!(snapped["requested"], json!({"x":0.24,"y":0.21}));
    assert_eq!(snapped["effective"], json!({"x":0.25,"y":0.2}));
    assert_eq!(snapped["cell"], json!({"col":1,"row":0}));
    assert_eq!(snapped["snapped"], true);
    let tie = state
        .execute(
            "map.snap",
            json!({"mapId":map_id,"point":{"x":0.2,"y":0.2}}),
        )
        .await
        .unwrap();
    assert_eq!(tie["cell"], json!({"col":1,"row":0}));
    let unsnapped = state
        .execute(
            "map.snap",
            json!({"mapId":map_id,"point":{"x":0.24,"y":0.21},"snap":false}),
        )
        .await
        .unwrap();
    assert_eq!(unsnapped["effective"], json!({"x":0.24,"y":0.21}));
    assert_eq!(unsnapped["snapped"], false);

    let equal = state
        .execute(
            "map.measure",
            json!({"mapId":map_id,"metric":"square-equal-diagonals","points":[{"x":0.15,"y":0.2},{"x":0.45,"y":1.0}]}),
        )
        .await
        .unwrap();
    assert_eq!(equal["total"], 4.0);
    assert_eq!(equal["units"], "cells");
    let alternating = state
        .execute(
            "map.measure",
            json!({"mapId":map_id,"metric":"square-alternating-diagonals","points":[{"x":0.15,"y":0.2},{"x":0.45,"y":1.0}]}),
        )
        .await
        .unwrap();
    assert_eq!(alternating["total"], 5.0);
    let off_centre = state
        .execute(
            "map.measure",
            json!({"mapId":map_id,"metric":"square-equal-diagonals","points":[{"x":0.16,"y":0.21},{"x":0.45,"y":1.0}],"snap":false}),
        )
        .await
        .unwrap_err();
    assert_eq!(off_centre.code, "validation");

    let converted = state
        .execute(
            "map.configure",
            json!({"mapId":map_id,"units":"metres","expectedRevision":revision}),
        )
        .await
        .unwrap();
    revision = converted["revision"].as_u64().unwrap();
    assert!(
        (converted["map"]["calibration"]["pixelsPerUnit"]
            .as_f64()
            .unwrap()
            - 32.808_398_950_131_24)
            .abs()
            < 1e-9
    );
    assert_eq!(converted["map"]["grid"]["mode"], "square");
    assert_eq!(converted["map"]["grid"]["offsetX"], 150.0);
    assert_eq!(converted["map"]["grid"]["offsetY"], 100.0);
    assert_eq!(converted["map"]["image"], image_before);
    let metric = state
        .execute(
            "map.measure",
            json!({"mapId":map_id,"points":[{"x":0.1,"y":0.5},{"x":0.35,"y":0.5}],"snap":false}),
        )
        .await
        .unwrap();
    assert!((metric["total"].as_f64().unwrap() - 7.62).abs() < 1e-9);
    assert_eq!(metric["units"], "metres");

    let before_queries = state.execute("campaign.inspect", json!({})).await.unwrap();
    let history_before = state.execute("history.status", json!({})).await.unwrap();
    state
        .execute(
            "map.snap",
            json!({"mapId":map_id,"point":{"x":0.24,"y":0.21}}),
        )
        .await
        .unwrap();
    state
        .execute(
            "map.measure",
            json!({"mapId":map_id,"metric":"hex-steps","points":[{"x":0.1,"y":0.1},{"x":0.2,"y":0.2}]}),
        )
        .await
        .unwrap_err();
    assert_eq!(
        state.execute("campaign.inspect", json!({})).await.unwrap(),
        before_queries
    );
    assert_eq!(
        state.execute("history.status", json!({})).await.unwrap(),
        history_before
    );

    let undo_units = state
        .execute("history.undo", json!({"expectedRevision":revision}))
        .await
        .unwrap();
    revision = undo_units["revision"].as_u64().unwrap();
    assert_eq!(undo_units["label"], "Change map units");
    assert_eq!(
        state
            .execute("map.get", json!({"mapId":map_id}))
            .await
            .unwrap()["map"]["calibration"]["units"],
        "feet"
    );
    let redo_units = state
        .execute("history.redo", json!({"expectedRevision":revision}))
        .await
        .unwrap();
    revision = redo_units["revision"].as_u64().unwrap();
    assert_eq!(
        state
            .execute("map.get", json!({"mapId":map_id}))
            .await
            .unwrap()["map"]["calibration"]["units"],
        "metres"
    );

    let state_before_invalid = state.execute("campaign.inspect", json!({})).await.unwrap();
    let history_before_invalid = state.execute("history.status", json!({})).await.unwrap();
    let stale_config = state
        .execute(
            "map.configure",
            json!({"mapId":map_id,"snap":false,"expectedRevision":revision - 1}),
        )
        .await
        .unwrap_err();
    assert_eq!(stale_config.code, "conflict");
    for (method, params) in [
        (
            "map.calibrate",
            json!({"mapId":map_id,"pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.1,"y":0.5},"knownDistance":10,"units":"feet","expectedRevision":revision}),
        ),
        (
            "map.calibrate",
            json!({"mapId":map_id,"pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.2,"y":0.5},"knownDistance":0,"units":"feet","expectedRevision":revision}),
        ),
        (
            "map.configure",
            json!({"mapId":map_id,"grid":{"mode":"triangle","visible":true,"size":100.0,"offsetX":0.0,"offsetY":0.0,"orientation":"pointy"},"expectedRevision":revision}),
        ),
        (
            "map.configure",
            json!({"mapId":map_id,"units":"yards","expectedRevision":revision}),
        ),
        (
            "map.measure",
            json!({"mapId":map_id,"points":[{"x":-0.1,"y":0.5},{"x":0.2,"y":0.5}]}),
        ),
        (
            "map.measure",
            json!({"mapId":map_id,"metric":"hex-steps","points":[{"x":0.15,"y":0.2},{"x":0.45,"y":1.0}]}),
        ),
        (
            "map.snap",
            json!({"mapId":"missing","point":{"x":0.5,"y":0.5}}),
        ),
        (
            "map.measure",
            json!({"mapId":"missing","points":[{"x":0.1,"y":0.5},{"x":0.2,"y":0.5}]}),
        ),
    ] {
        state.execute(method, params).await.unwrap_err();
    }
    assert_eq!(
        state.execute("campaign.inspect", json!({})).await.unwrap(),
        state_before_invalid
    );
    assert_eq!(
        state.execute("history.status", json!({})).await.unwrap(),
        history_before_invalid
    );
    assert_eq!(revision, state.inspect()["revision"]);
}

#[tokio::test]
async fn creature_tokens_and_movement_preview_follow_identity_history_and_ownership() {
    let mut state = session();
    for (method, params) in [
        ("creature.definition.list", json!({})),
        ("creature.instance.list", json!({})),
        ("token.list", json!({"mapId":"missing"})),
        (
            "token.previewMove",
            json!({"mapId":"missing","tokenId":"missing","points":[{"x":0.1,"y":0.1},{"x":0.2,"y":0.2}]}),
        ),
    ] {
        assert_eq!(
            state.execute(method, params).await.unwrap_err().code,
            "no_campaign"
        );
    }

    let mut revision = state
        .execute(
            "campaign.new",
            json!({"name":"Token workflow","expectedRevision":0}),
        )
        .await
        .unwrap()["revision"]
        .as_u64()
        .unwrap();
    let npc = state
        .execute(
            "npc.create",
            json!({"name":"Niya","expectedRevision":revision}),
        )
        .await
        .unwrap();
    revision = npc["revision"].as_u64().unwrap();
    let npc_id = npc["npc"]["id"].as_str().unwrap().to_owned();
    let mut npc_value = npc["npc"].clone();
    npc_value["presentation"]["statblock"]["tokenImage"] =
        json!({"type":"img","url":"data:image/png;base64,bml5YQ=="});
    npc_value["presentation"]["statblock"]["data"] = json!({"armorClass":12});
    let npc = state
        .execute(
            "npc.update",
            json!({"npcId":npc_id,"presentation":npc_value["presentation"],"expectedRevision":revision}),
        )
        .await
        .unwrap();
    revision = npc["revision"].as_u64().unwrap();

    let definition = state
        .execute(
            "creature.definition.create",
            json!({
                "sourceId":"goblin", "sourceVersion":"2024", "name":"Goblin",
                "statblock":{"fieldSetId":"dnd-5.5e","fieldSetVersion":1,
                    "tokenImage":{"type":"img","url":"data:image/png;base64,Z29ibGlu"},
                    "data":{"armorClass":15,"hitPoints":7}},
                "expectedRevision":revision
            }),
        )
        .await
        .unwrap();
    revision = definition["revision"].as_u64().unwrap();
    let definition_id = definition["definition"]["id"].as_str().unwrap().to_owned();
    assert_eq!(definition["definition"]["sourceId"], "goblin");
    let before_duplicate = state.execute("campaign.inspect", json!({})).await.unwrap();
    let history_before_duplicate = state.execute("history.status", json!({})).await.unwrap();
    let duplicate = state
        .execute(
            "creature.definition.create",
            json!({
                "sourceId":"goblin", "sourceVersion":"2024", "name":"Other Goblin",
                "statblock":{"fieldSetId":"dnd-5.5e","fieldSetVersion":1,"tokenImage":null,"data":{}},
                "expectedRevision":revision
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(duplicate.code, "validation");
    assert_eq!(
        state.execute("campaign.inspect", json!({})).await.unwrap(),
        before_duplicate
    );
    assert_eq!(
        state.execute("history.status", json!({})).await.unwrap(),
        history_before_duplicate
    );
    let undo_definition = state
        .execute("history.undo", json!({"expectedRevision":revision}))
        .await
        .unwrap();
    revision = undo_definition["revision"].as_u64().unwrap();
    assert_eq!(
        state
            .execute("creature.definition.list", json!({}))
            .await
            .unwrap()["definitions"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    let redo_definition = state
        .execute("history.redo", json!({"expectedRevision":revision}))
        .await
        .unwrap();
    revision = redo_definition["revision"].as_u64().unwrap();
    assert_eq!(
        state
            .execute("creature.definition.list", json!({}))
            .await
            .unwrap()["definitions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let mut instances = Vec::new();
    for name in ["Goblin A", "Goblin B", "Goblin C"] {
        let instance = state
            .execute(
                "creature.instance.create",
                json!({"definitionId":definition_id,"name":name,"expectedRevision":revision}),
            )
            .await
            .unwrap();
        revision = instance["revision"].as_u64().unwrap();
        instances.push(instance["instance"].clone());
    }
    assert_ne!(instances[0]["id"], instances[1]["id"]);
    assert_ne!(instances[1]["id"], instances[2]["id"]);
    let instance_a = instances[0]["id"].as_str().unwrap().to_owned();
    let instance_b = instances[1]["id"].as_str().unwrap().to_owned();
    let instance_c = instances[2]["id"].as_str().unwrap().to_owned();
    let updated_a = state
        .execute(
            "creature.instance.update",
            json!({"instanceId":instance_a,"name":"Goblin Alpha","notes":"Carries a net.","expectedRevision":revision}),
        )
        .await
        .unwrap();
    revision = updated_a["revision"].as_u64().unwrap();
    assert_eq!(updated_a["instance"]["name"], "Goblin Alpha");
    let before_instance_noop = state.execute("campaign.inspect", json!({})).await.unwrap();
    let history_before_instance_noop = state.execute("history.status", json!({})).await.unwrap();
    let instance_noop = state
        .execute(
            "creature.instance.update",
            json!({"instanceId":instance_a,"name":"Goblin Alpha","notes":"Carries a net.","expectedRevision":revision}),
        )
        .await
        .unwrap();
    assert_eq!(instance_noop["revision"], revision);
    assert_eq!(
        state.execute("campaign.inspect", json!({})).await.unwrap(),
        before_instance_noop
    );
    assert_eq!(
        state.execute("history.status", json!({})).await.unwrap(),
        history_before_instance_noop
    );
    assert_eq!(
        state
            .execute(
                "creature.definition.get",
                json!({"definitionId":definition_id})
            )
            .await
            .unwrap()["definition"]["name"],
        "Goblin"
    );
    assert_eq!(
        state
            .execute("creature.instance.get", json!({"instanceId":instance_b}))
            .await
            .unwrap()["instance"]["name"],
        "Goblin B"
    );

    let map = state
        .execute(
            "map.create",
            json!({
                "name":"Cave", "kind":"Battle",
                "image":{"type":"img","url":"data:image/png;base64,bWFw"},
                "width":1000, "height":500,
                "expectedRevision":revision
            }),
        )
        .await
        .unwrap();
    revision = map["revision"].as_u64().unwrap();
    let map_id = map["map"]["id"].as_str().unwrap().to_owned();
    let grid = state
        .execute(
            "map.configure",
            json!({"mapId":map_id,"snap":true,
                "grid":{"mode":"square","visible":true,"size":100.0,
                    "offsetX":150.0,"offsetY":100.0,"orientation":"pointy"},
                "expectedRevision":revision}),
        )
        .await
        .unwrap();
    revision = grid["revision"].as_u64().unwrap();
    let calibrated = state
        .execute(
            "map.calibrate",
            json!({"mapId":map_id,"pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.2,"y":0.5},
                "knownDistance":10,"units":"feet","expectedRevision":revision}),
        )
        .await
        .unwrap();
    revision = calibrated["revision"].as_u64().unwrap();

    for (kind, source, x, y) in [
        ("npc", npc_id.as_str(), 0.24, 0.21),
        ("creature", instance_a.as_str(), 0.36, 0.29),
        ("creature", instance_b.as_str(), 0.44, 0.29),
        ("creature", instance_c.as_str(), 0.54, 0.29),
    ] {
        let token = state
            .execute(
                "token.create",
                json!({"mapId":map_id,"sourceKind":kind,"sourceId":source,
                    "x":x,"y":y,"expectedRevision":revision}),
            )
            .await
            .unwrap();
        revision = token["revision"].as_u64().unwrap();
        assert_eq!(token["token"]["available"], true);
        assert_eq!(token["token"]["anchor"], "center");
        assert_eq!(token["token"]["footprint"], 1);
        assert_eq!(token["token"]["hasArtwork"], true);
    }
    let tokens = state
        .execute("token.list", json!({"mapId":map_id}))
        .await
        .unwrap();
    assert_eq!(tokens["tokens"][0]["name"], "Niya");
    assert_eq!(tokens["tokens"][1]["name"], "Goblin Alpha");
    assert_eq!(tokens["tokens"][2]["name"], "Goblin B");
    assert_eq!(tokens["tokens"][3]["name"], "Goblin C");
    assert_eq!(tokens["tokens"][1]["definitionName"], "Goblin");
    assert_eq!(tokens["tokens"][1]["sourceVersion"], "2024");
    let npc_token_id = tokens["tokens"][0]["id"].as_str().unwrap().to_owned();
    let creature_token_id = tokens["tokens"][1]["id"].as_str().unwrap().to_owned();
    assert_eq!(tokens["tokens"][0]["x"], 0.25);
    assert_eq!(tokens["tokens"][0]["y"], 0.2);

    // Whole-map updates preserve placements when older payloads omit them,
    // but cannot author placement changes behind token.* validation.
    let mut legacy_map = state
        .execute("map.get", json!({"mapId":map_id}))
        .await
        .unwrap()["map"]
        .clone();
    legacy_map.as_object_mut().unwrap().remove("tokens");
    legacy_map["name"] = json!("Cave Renamed");
    let legacy_updated = state
        .execute(
            "map.update",
            json!({"map":legacy_map,"expectedRevision":revision}),
        )
        .await
        .unwrap();
    revision = legacy_updated["revision"].as_u64().unwrap();
    assert_eq!(legacy_updated["map"]["tokens"].as_array().unwrap().len(), 4);
    let before_map_tamper = state.execute("campaign.inspect", json!({})).await.unwrap();
    let history_before_map_tamper = state.execute("history.status", json!({})).await.unwrap();
    let mut tampered_map = state
        .execute("map.get", json!({"mapId":map_id}))
        .await
        .unwrap()["map"]
        .clone();
    tampered_map["tokens"] = json!([]);
    let tampered = state
        .execute(
            "map.update",
            json!({"map":tampered_map,"expectedRevision":revision}),
        )
        .await
        .unwrap_err();
    assert_eq!(tampered.code, "validation");
    assert_eq!(
        state.execute("campaign.inspect", json!({})).await.unwrap(),
        before_map_tamper
    );
    assert_eq!(
        state.execute("history.status", json!({})).await.unwrap(),
        history_before_map_tamper
    );

    // Identity is resolved live, not copied into the placement.
    let renamed = state
        .execute(
            "npc.update",
            json!({"npcId":npc_id,"name":"Niya Jade","expectedRevision":revision}),
        )
        .await
        .unwrap();
    revision = renamed["revision"].as_u64().unwrap();
    assert_eq!(
        state
            .execute("token.get", json!({"mapId":map_id,"tokenId":npc_token_id}))
            .await
            .unwrap()["token"]["name"],
        "Niya Jade"
    );

    // Source records remain untouched by placement and instance edits.
    assert_eq!(
        state
            .execute(
                "creature.definition.get",
                json!({"definitionId":definition_id})
            )
            .await
            .unwrap()["definition"]["statblock"]["data"]["hitPoints"],
        7
    );
    assert_eq!(
        state
            .execute("creature.definition.list", json!({}))
            .await
            .unwrap()["definitions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        state
            .execute("creature.instance.list", json!({}))
            .await
            .unwrap()["instances"]
            .as_array()
            .unwrap()
            .len(),
        3
    );

    let before_preview = state.execute("campaign.inspect", json!({})).await.unwrap();
    let history_before_preview = state.execute("history.status", json!({})).await.unwrap();
    let preview = state
        .execute(
            "token.previewMove",
            json!({"mapId":map_id,"tokenId":creature_token_id,
                "points":[{"x":0.35,"y":0.2},{"x":0.45,"y":0.2},{"x":0.45,"y":0.4}],
                "snap":true,"metric":"straight"}),
        )
        .await
        .unwrap();
    assert_eq!(preview["revision"], revision);
    assert_eq!(preview["token"]["x"], 0.35);
    assert_eq!(preview["movement"]["original"], json!({"x":0.35,"y":0.2}));
    assert_eq!(preview["movement"]["ghost"], json!({"x":0.45,"y":0.4}));
    assert_eq!(preview["movement"]["total"], 20.0);
    assert_eq!(preview["movement"]["segments"].as_array().unwrap().len(), 2);
    assert_eq!(preview["movement"]["snapped"], true);
    assert_eq!(
        state.execute("campaign.inspect", json!({})).await.unwrap(),
        before_preview
    );
    assert_eq!(
        state.execute("history.status", json!({})).await.unwrap(),
        history_before_preview
    );

    let moved = state
        .execute(
            "token.move",
            json!({"mapId":map_id,"tokenId":creature_token_id,
                "points":[{"x":0.35,"y":0.2},{"x":0.45,"y":0.2},{"x":0.45,"y":0.4}],
                "snap":true,"metric":"straight","expectedRevision":revision}),
        )
        .await
        .unwrap();
    revision = moved["revision"].as_u64().unwrap();
    assert_eq!(moved["moved"], true);
    assert_eq!(moved["token"]["x"], 0.45);
    assert_eq!(moved["token"]["y"], 0.4);
    assert_eq!(moved["movement"]["ghost"], json!({"x":0.45,"y":0.4}));
    let undo = state
        .execute("history.undo", json!({"expectedRevision":revision}))
        .await
        .unwrap();
    revision = undo["revision"].as_u64().unwrap();
    assert_eq!(undo["label"], "Move token");
    assert_eq!(
        state
            .execute(
                "token.get",
                json!({"mapId":map_id,"tokenId":creature_token_id})
            )
            .await
            .unwrap()["token"]["x"],
        0.35
    );
    let redo = state
        .execute("history.redo", json!({"expectedRevision":revision}))
        .await
        .unwrap();
    revision = redo["revision"].as_u64().unwrap();
    assert_eq!(
        state
            .execute(
                "token.get",
                json!({"mapId":map_id,"tokenId":creature_token_id})
            )
            .await
            .unwrap()["token"]["y"],
        0.4
    );

    // Repeating a proposal at the accepted endpoint is a no-op.
    let before_noop = state.execute("campaign.inspect", json!({})).await.unwrap();
    let history_before_noop = state.execute("history.status", json!({})).await.unwrap();
    let noop = state
        .execute(
            "token.move",
            json!({"mapId":map_id,"tokenId":creature_token_id,
                "points":[{"x":0.45,"y":0.4},{"x":0.45,"y":0.4}],
                "snap":true,"expectedRevision":revision}),
        )
        .await
        .unwrap();
    assert_eq!(noop["moved"], false);
    assert_eq!(noop["revision"], revision);
    assert_eq!(
        state.execute("campaign.inspect", json!({})).await.unwrap(),
        before_noop
    );
    assert_eq!(
        state.execute("history.status", json!({})).await.unwrap(),
        history_before_noop
    );

    // Start mismatch and stale writes preserve accepted state/history.
    let mismatch = state
        .execute(
            "token.previewMove",
            json!({"mapId":map_id,"tokenId":creature_token_id,
                "points":[{"x":0.15,"y":0.2},{"x":0.35,"y":0.2}],"snap":true}),
        )
        .await
        .unwrap_err();
    assert_eq!(mismatch.code, "validation");
    let stale = state
        .execute(
            "token.move",
            json!({"mapId":map_id,"tokenId":creature_token_id,
                "points":[{"x":0.45,"y":0.4},{"x":0.35,"y":0.2}],
                "snap":true,"expectedRevision":revision - 1}),
        )
        .await
        .unwrap_err();
    assert_eq!(stale.code, "conflict");
    assert_eq!(
        state.execute("campaign.inspect", json!({})).await.unwrap(),
        before_noop
    );
    assert_eq!(
        state.execute("history.status", json!({})).await.unwrap(),
        history_before_noop
    );

    // Removing a placement leaves its instance and definition intact.
    let removed = state
        .execute(
            "token.remove",
            json!({"mapId":map_id,"tokenId":npc_token_id,"expectedRevision":revision}),
        )
        .await
        .unwrap();
    revision = removed["revision"].as_u64().unwrap();
    assert_eq!(removed["removed"], true);
    assert!(state
        .execute("token.list", json!({"mapId":map_id}))
        .await
        .unwrap()["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .all(|token| token["id"] != npc_token_id));
    assert!(state
        .execute("npc.get", json!({"npcId":npc_id}))
        .await
        .is_ok());
    let undo_remove = state
        .execute("history.undo", json!({"expectedRevision":revision}))
        .await
        .unwrap();
    revision = undo_remove["revision"].as_u64().unwrap();
    assert_eq!(
        state
            .execute("token.get", json!({"mapId":map_id,"tokenId":npc_token_id}))
            .await
            .unwrap()["token"]["id"],
        npc_token_id
    );

    let deleted = state
        .execute(
            "record.deletePermanent", json!({"target":{"kind":"map","id":map_id},"expectedRevision":revision,"confirmation":{"target":{"kind":"map","id":map_id},"confirmed":true}}),
        )
        .await
        .unwrap();
    revision = deleted["revision"].as_u64().unwrap();
    assert_eq!(
        state
            .execute("creature.instance.list", json!({}))
            .await
            .unwrap()["instances"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let undo_delete = state
        .execute("history.undo", json!({"expectedRevision":revision}))
        .await
        .unwrap();
    revision = undo_delete["revision"].as_u64().unwrap();
    assert_eq!(
        state
            .execute("token.list", json!({"mapId":map_id}))
            .await
            .unwrap()["tokens"]
            .as_array()
            .unwrap()
            .len(),
        4
    );

    // A stored dangling source remains inspectable rather than disappearing.
    state
        .campaign
        .as_mut()
        .unwrap()
        .npcs
        .retain(|npc| npc.id != npc_id);
    let dangling = state
        .execute("token.list", json!({"mapId":map_id}))
        .await
        .unwrap();
    let dangling = dangling["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .find(|token| token["id"] == npc_token_id)
        .unwrap();
    assert_eq!(dangling["available"], false);
    assert_eq!(dangling["name"], Value::Null);
    assert_eq!(dangling["sourceId"], npc_id);
    assert_eq!(dangling["x"], 0.25);
    assert_eq!(revision, state.inspect()["revision"]);
}

#[tokio::test]
async fn failed_open_preserves_active_campaign_and_history() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("missing.campaign");
    let mut session = session();
    session
        .execute(
            "campaign.new",
            json!({"name":"Keep me","expectedRevision":0}),
        )
        .await
        .unwrap();
    session
        .execute("npc.create", json!({"name":"Scout","expectedRevision":1}))
        .await
        .unwrap();
    let before = session
        .execute("campaign.inspect", json!({}))
        .await
        .unwrap();
    let error = session
        .execute(
            "campaign.open",
            json!({"path":path,"expectedRevision":2,"discardChanges":true}),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, "storage");
    assert_eq!(
        session
            .execute("campaign.inspect", json!({}))
            .await
            .unwrap(),
        before
    );
}
