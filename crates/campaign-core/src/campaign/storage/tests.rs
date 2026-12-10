use super::*;
use serde_json::json;

async fn example() -> Campaign {
    let mut session = Session::default();
    session
        .execute(
            "campaign.new",
            json!({"name":"Storage test","expectedRevision":0}),
        )
        .await
        .unwrap();
    session
        .execute("npc.create", json!({"name":"Scout","expectedRevision":1}))
        .await
        .unwrap();
    serde_json::from_value(session.inspect()["campaign"].clone()).unwrap()
}

#[tokio::test]
async fn shared_map_image_url_survives_turso_open_and_full_map_read() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("shared-map-image.campaign");
    const SOURCE_URL: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";
    let mut campaign = example().await;
    campaign.maps.push(
        serde_json::from_value(json!({
            "id":"map-image","name":"Atlas","kind":"Region",
            "image":{"type":"img","url":SOURCE_URL},
            "width":3,"height":2,"locationIds":[],"pins":[],"party":null
        }))
        .unwrap(),
    );
    let mut storage = Storage::open(&path, true).await.unwrap();
    storage.save(&campaign).await.unwrap();
    let loaded = storage.load().await.unwrap();
    assert_eq!(loaded.maps[0].image.url.as_str(), SOURCE_URL);
    let clone = loaded.clone();
    assert!(std::sync::Arc::ptr_eq(
        &loaded.maps[0].image.url.0,
        &clone.maps[0].image.url.0
    ));
    drop(storage);

    let mut session = Session::default();
    session
        .execute(
            "campaign.open",
            json!({"path":path,"expectedRevision":0,"responseView":"full"}),
        )
        .await
        .unwrap();
    let map = session
        .execute("map.get", json!({"mapId":"map-image"}))
        .await
        .unwrap();
    assert_eq!(map["map"]["image"]["url"], SOURCE_URL);
}

#[tokio::test]
async fn backup_reference_inventory_covers_schema_json_columns() {
    use std::collections::BTreeSet;

    let temp = tempfile::tempdir().unwrap();
    let storage = Storage::open(&temp.path().join("schema.campaign"), true)
        .await
        .unwrap();
    let mut actual = BTreeSet::new();
    for row in storage
        .rows("SELECT name FROM sqlite_master WHERE type='table'", ())
        .await
        .unwrap()
    {
        let table: String = row.get(0).unwrap();
        // Names are from our own freshly created fixture schema.
        for column in storage
            .rows(&format!("PRAGMA table_info({table})"), ())
            .await
            .unwrap()
        {
            let name: String = column.get(1).unwrap();
            if name.ends_with("_json") {
                actual.insert((table.clone(), name));
            }
        }
    }
    let expected: BTreeSet<_> = BACKUP_JSON_COLUMNS
        .iter()
        .flat_map(|(table, columns)| {
            columns
                .iter()
                .map(move |column| (table.to_string(), column.to_string()))
        })
        .collect();
    assert_eq!(actual, expected);
}

#[tokio::test]
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
async fn verified_copy_preserves_assets_in_raw_tolerated_legacy_workspace_fields() {
    let temp = tempfile::tempdir().unwrap();
    let source_path = temp.path().join("source.campaign");
    let destination = temp.path().join("copy.campaign");
    let mut source = Storage::open(&source_path, true).await.unwrap();
    source.save(&example().await).await.unwrap();
    let mut legacy_image = json!({
        "type":"img","url":"data:image/png;base64,bGVnYWN5LXByZXZpZXc="
    });
    transform_images(&mut legacy_image, &source.folder, true).unwrap();
    let url = legacy_image["url"].as_str().unwrap().to_owned();
    let mut extra_state_image = json!({
        "type":"img","url":"data:image/png;base64,ZXh0cmEtc3RhdGU="
    });
    transform_images(&mut extra_state_image, &source.folder, true).unwrap();
    let extra_url = extra_state_image["url"].as_str().unwrap().to_owned();
    let workspace_document = json!({
        "layout": {
            "grid":{"root":{"type":"branch","data":[]},"height":600,"width":800,"orientation":"HORIZONTAL"},
            "panels":{}
        },
        "panels":{},"nextId":3,"sidebarWidth":192,"collapsed":false,
        "history":{
            "entries":[{
                "workspaceId":"workspace-1","name":"legacy-character",
                "legacyPreview":legacy_image
            }],
            "index":0
        }
    });
    source
        .connection
        .execute(
            "INSERT INTO workspace_state (state_key,value_json) VALUES ('workspace',?1),('legacyExtra',?2)",
            params![workspace_document.to_string(), extra_state_image.to_string()],
        )
        .await
        .unwrap();

    // Normal open tolerates both the extra legacy destination field and
    // the additional workspace state row; typed serialization omits both.
    let normalized = serde_json::to_value(source.load().await.unwrap()).unwrap();
    assert!(normalized["workspace"]["history"]["entries"][0]["legacyPreview"].is_null());
    assert_eq!(
        normalized["workspace"]["history"]["entries"][0]["characterId"],
        "legacy-character"
    );
    let report = source.copy_committed(&destination).await.unwrap();
    assert_eq!(report.asset_count, 2);
    let copied = Storage::open(&destination, false).await.unwrap();
    assert_eq!(
        serde_json::to_value(copied.load().await.unwrap()).unwrap(),
        normalized
    );
    let documents = copied
        .rows(
            "SELECT value_json FROM workspace_state ORDER BY state_key",
            (),
        )
        .await
        .unwrap();
    assert_eq!(
        decode::<Value>(&documents[0], 0).unwrap(),
        extra_state_image
    );
    assert_eq!(
        decode::<Value>(&documents[1], 0).unwrap(),
        workspace_document
    );
    for image_url in [&url, &extra_url] {
        assert_eq!(
            assets::read_image_data_url(image_url, &copied.folder).unwrap(),
            assets::read_image_data_url(image_url, &source.folder).unwrap()
        );
    }

    // A broken reference in an ignored legacy field must still prevent
    // publication, even if normal typed campaign load continues to work.
    fs::remove_file(source.folder.join(&url)).unwrap();
    assert!(source.load().await.is_ok());
    let failed_destination = temp.path().join("failed.campaign");
    assert!(source.copy_committed(&failed_destination).await.is_err());
    assert!(!failed_destination.exists());
    assert!(assets::read_image_data_url(&url, &copied.folder).is_ok());
}

#[tokio::test]
async fn checkpoint_failure_rolls_back_campaign_and_previous_checkpoint() {
    use std::time::Instant;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("checkpoint-rollback.campaign");
    let mut storage = Storage::open(&path, true).await.unwrap();
    let original = example().await;
    storage.save(&original).await.unwrap();
    let now = Instant::now();
    let initial = presenter::Presenter::default()
        .transition(
            presenter::Action::Stage,
            Some(presenter::Selection::Npc {
                npc_id: original.npcs[0].id.clone(),
            }),
            &original,
            &path,
            now,
        )
        .unwrap();
    storage
        .save_checkpoint(&original.id, initial.checkpoint())
        .await
        .unwrap();
    storage.connection.execute(
        "CREATE TRIGGER fail_checkpoint BEFORE UPDATE ON presentation_checkpoint BEGIN SELECT RAISE(ABORT, 'fixture checkpoint failure'); END",
        (),
    ).await.unwrap();
    let mut changed = original.clone();
    changed.npcs[0].name = "Must roll back".into();
    let candidate = initial
        .transition(
            presenter::Action::Stage,
            Some(presenter::Selection::Npc {
                npc_id: original.npcs[0].id.clone(),
            }),
            &changed,
            &path,
            now,
        )
        .unwrap();
    assert_ne!(candidate.checkpoint(), initial.checkpoint());
    assert!(storage
        .save_with_checkpoint(&changed, Some(candidate.checkpoint()))
        .await
        .is_err());
    assert_eq!(
        storage.load().await.unwrap().npcs[0].name,
        original.npcs[0].name
    );
    assert_eq!(
        storage.load_checkpoint(&original.id).await.unwrap(),
        *initial.checkpoint()
    );

    storage
        .connection
        .execute("DROP TRIGGER fail_checkpoint", ())
        .await
        .unwrap();
    storage
        .save_with_checkpoint(&changed, Some(candidate.checkpoint()))
        .await
        .unwrap();
    assert_eq!(
        storage.load().await.unwrap().npcs[0].name,
        changed.npcs[0].name
    );
    assert_eq!(
        storage.load_checkpoint(&original.id).await.unwrap(),
        *candidate.checkpoint()
    );
}

#[tokio::test]
async fn workspace_checkpoint_failure_preserves_session_and_committed_records() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("workspace-rollback.campaign");
    let mut storage = Storage::open(&path, true).await.unwrap();
    let original = example().await;
    let initial = native_workspace::State::default();
    storage
        .save_with_state(&original, None, Some(&initial))
        .await
        .unwrap();
    storage.connection.execute(
        "CREATE TRIGGER fail_workspace BEFORE UPDATE ON native_workspace_state BEGIN SELECT RAISE(ABORT, 'fixture workspace failure'); END",
        (),
    ).await.unwrap();

    let mut candidate = initial.clone();
    candidate
        .apply(
            native_workspace::Action::Open {
                destination: native_workspace::Destination::Inventory {},
                pane_id: None,
            },
            |_| true,
        )
        .unwrap();
    let mut changed = original.clone();
    changed.npcs[0].name = "Must roll back".into();
    assert!(storage
        .save_with_state(&changed, None, Some(&candidate))
        .await
        .is_err());
    assert_eq!(
        storage.load().await.unwrap().npcs[0].name,
        original.npcs[0].name
    );
    assert_eq!(
        storage.load_workspace(&original.id).await.unwrap(),
        Some(initial.clone())
    );
    drop(storage);

    let mut session = Session::default();
    session
        .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
        .await
        .unwrap();
    session
        .execute(
            "npc.update",
            json!({
                "npcId":original.npcs[0].id,"name":"Unsaved edit","expectedRevision":1
            }),
        )
        .await
        .unwrap();
    let workspace_before = session
        .execute("workspace.status", json!({}))
        .await
        .unwrap();
    let campaign_before = session.inspect();
    let history_before = session.execute("history.status", json!({})).await.unwrap();
    let presenter_before = session
        .execute("presentation.status", json!({}))
        .await
        .unwrap();
    let request = json!({
        "campaignId":original.id,
        "expectedWorkspaceRevision":workspace_before["workspaceRevision"],
        "action":{"kind":"open","destination":{"kind":"inventory"}}
    });
    let error = session
        .execute("workspace.apply", request.clone())
        .await
        .unwrap_err();
    assert_eq!(error.code, "storage");
    assert_eq!(
        session
            .execute("workspace.status", json!({}))
            .await
            .unwrap(),
        workspace_before
    );
    assert_eq!(session.inspect(), campaign_before);
    assert_eq!(
        session.execute("history.status", json!({})).await.unwrap(),
        history_before
    );
    assert_eq!(
        session
            .execute("presentation.status", json!({}))
            .await
            .unwrap(),
        presenter_before
    );
    drop(session);

    let mut storage = Storage::open(&path, false).await.unwrap();
    assert_eq!(
        storage.load_workspace(&original.id).await.unwrap(),
        Some(initial)
    );
    assert_eq!(
        storage.load().await.unwrap().npcs[0].name,
        original.npcs[0].name
    );
    storage
        .connection
        .execute("DROP TRIGGER fail_workspace", ())
        .await
        .unwrap();
    storage
        .save_workspace(&original.id, &candidate)
        .await
        .unwrap();
    assert_eq!(
        storage.load_workspace(&original.id).await.unwrap(),
        Some(candidate)
    );
    assert_eq!(
        storage.load().await.unwrap().npcs[0].name,
        original.npcs[0].name
    );
}

#[tokio::test]
async fn presenter_sidebar_v26_read_default_and_v27_atomic_checkpoint() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("v26-presenter-sidebar.campaign");
    let mut storage = Storage::open(&path, true).await.unwrap();
    let campaign = example().await;
    let mut initial = native_workspace::State::default();
    initial
        .apply(
            native_workspace::Action::SetSidebar {
                open: false,
                width: 299.5,
            },
            |_| true,
        )
        .unwrap();
    storage
        .save_with_state(&campaign, None, Some(&initial))
        .await
        .unwrap();
    storage
        .connection
        .execute("PRAGMA user_version = 26", ())
        .await
        .unwrap();
    let saved = serde_json::to_value(storage.load().await.unwrap()).unwrap();
    let raw = serde_json::to_value(&initial).unwrap();
    assert!(raw.get("presenterSidebar").is_none());
    assert_eq!(
        storage.load_workspace(&campaign.id).await.unwrap(),
        Some(initial.clone())
    );
    assert_eq!(storage.version().await.unwrap(), 26);
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let copy = temp.path().join("untouched-v26.campaign");
        let report = storage.copy_committed(&copy).await.unwrap();
        assert_eq!(report.database_version, 26);
        let copied = Storage::open(&copy, false).await.unwrap();
        assert_eq!(
            copied.load_workspace(&campaign.id).await.unwrap(),
            Some(initial.clone())
        );
        assert_eq!(copied.version().await.unwrap(), 26);
    }
    let mut changed = initial.clone();
    changed
        .apply(
            native_workspace::Action::SetPresenterSidebar {
                open: false,
                width: 340.75,
            },
            |_| true,
        )
        .unwrap();
    let document = serde_json::to_string(&changed).unwrap();
    // A malformed pre-v27 package must not masquerade new fields under an old version.
    storage
        .connection
        .execute(
            "UPDATE native_workspace_state SET state_json=?1 WHERE campaign_id=?2",
            params![document.clone(), campaign.id.clone()],
        )
        .await
        .unwrap();
    assert!(storage.load_workspace(&campaign.id).await.is_err());
    storage
        .connection
        .execute(
            "UPDATE native_workspace_state SET state_json=?1 WHERE campaign_id=?2",
            params![
                serde_json::to_string(&initial).unwrap(),
                campaign.id.clone()
            ],
        )
        .await
        .unwrap();
    storage.connection.execute("CREATE TRIGGER fail_sidebar BEFORE UPDATE ON native_workspace_state BEGIN SELECT RAISE(ABORT, 'fixture failure'); END",()).await.unwrap();
    assert!(storage
        .save_workspace(&campaign.id, &changed)
        .await
        .is_err());
    assert_eq!(storage.version().await.unwrap(), 26);
    assert_eq!(
        storage.load_workspace(&campaign.id).await.unwrap(),
        Some(initial.clone())
    );
    assert_eq!(
        serde_json::to_value(storage.load().await.unwrap()).unwrap(),
        saved
    );
    storage
        .connection
        .execute("DROP TRIGGER fail_sidebar", ())
        .await
        .unwrap();
    storage
        .save_workspace(&campaign.id, &changed)
        .await
        .unwrap();
    assert_eq!(storage.version().await.unwrap(), 30);
    assert_eq!(
        storage.load_workspace(&campaign.id).await.unwrap(),
        Some(changed.clone())
    );
    assert_eq!(
        serde_json::to_value(storage.load().await.unwrap()).unwrap(),
        saved
    );
    drop(storage);
    let restored = Storage::open(&path, false).await.unwrap();
    assert_eq!(
        restored.load_workspace(&campaign.id).await.unwrap(),
        Some(changed.clone())
    );
    assert_eq!(restored.version().await.unwrap(), 30);
    drop(restored);
    #[cfg(feature = "legacy-sqlite")]
    {
        let mut legacy = CampaignRepository::load(&path).unwrap();
        legacy.name = "Synthetic legacy edit".into();
        CampaignRepository::save(&path, legacy).unwrap();
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(
            storage.load_workspace(&campaign.id).await.unwrap(),
            Some(changed)
        );
        assert_eq!(storage.version().await.unwrap(), 30);
        assert_eq!(storage.load().await.unwrap().name, "Synthetic legacy edit");
    }
}
#[tokio::test]
async fn invalid_native_workspace_row_rejects_open_without_replacing_working_session() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("workspace-invalid.campaign");
    let mut storage = Storage::open(&path, true).await.unwrap();
    let original = example().await;
    storage.save(&original).await.unwrap();
    let mut bad = serde_json::to_value(native_workspace::State::default()).unwrap();
    bad["working"]["focusedPane"] = json!(999);
    storage
        .connection
        .execute(
            "INSERT INTO native_workspace_state(campaign_id,state_json) VALUES (?1,?2)",
            params![original.id.clone(), bad.to_string()],
        )
        .await
        .unwrap();
    assert!(storage.load_workspace(&original.id).await.is_err());
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let destination = temp.path().join("invalid-copy.campaign");
        assert!(storage.copy_committed(&destination).await.is_err());
        assert!(!destination.exists());
    }
    drop(storage);
    let mut session = Session::default();
    session
        .execute(
            "campaign.new",
            json!({"name":"Current campaign","expectedRevision":0}),
        )
        .await
        .unwrap();
    let before = session.inspect();
    let workspace_before = session
        .execute("workspace.status", json!({}))
        .await
        .unwrap();
    let error = session
        .execute(
            "campaign.open",
            json!({
                "path":path,"expectedRevision":1,"discardChanges":true
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, "storage");
    assert_eq!(session.inspect(), before);
    assert_eq!(
        session
            .execute("workspace.status", json!({}))
            .await
            .unwrap(),
        workspace_before
    );
}

#[tokio::test]
async fn first_save_workspace_insert_failure_does_not_commit_campaign_records() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("workspace-first-save.campaign");
    let mut storage = Storage::open(&path, true).await.unwrap();
    let original = example().await;
    let workspace = native_workspace::State::default();
    storage.connection.execute(
        "CREATE TRIGGER fail_workspace BEFORE INSERT ON native_workspace_state BEGIN SELECT RAISE(ABORT, 'fixture first save failure'); END",
        (),
    ).await.unwrap();
    assert!(storage
        .save_with_state(&original, None, Some(&workspace))
        .await
        .is_err());
    assert!(storage
        .rows("SELECT id FROM campaign", ())
        .await
        .unwrap()
        .is_empty());
    assert!(storage
        .rows("SELECT id FROM npc", ())
        .await
        .unwrap()
        .is_empty());
    assert!(storage
        .load_workspace(&original.id)
        .await
        .unwrap()
        .is_none());
    storage
        .connection
        .execute("DROP TRIGGER fail_workspace", ())
        .await
        .unwrap();
    storage
        .save_with_state(&original, None, Some(&workspace))
        .await
        .unwrap();
    assert_eq!(storage.load().await.unwrap().id, original.id);
    assert_eq!(
        storage.load_workspace(&original.id).await.unwrap(),
        Some(workspace)
    );
}

#[tokio::test]
async fn legacy_dockview_import_is_lazy_and_native_checkpoint_preserves_original_row() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("workspace-v10.campaign");
    let mut storage = Storage::open(&path, true).await.unwrap();
    let mut original = example().await;
    let legacy = json!({
        "layout":{
            "grid":{"width":800,"height":600,"orientation":"HORIZONTAL","root":{
                "type":"leaf","data":{"id":"outer","views":["work"],"activeView":"work"}
            }},
            "panels":{"work":{"id":"work","contentComponent":"workspace","title":"Legacy Prep"}},
            "activeGroup":"outer"
        },
        "panels":{"work":{
            "grid":{"width":800,"height":600,"orientation":"HORIZONTAL","root":{
                "type":"leaf","data":{"id":"inner","views":["npc"],"activeView":"npc"}
            }},
            "panels":{"npc":{"id":"npc","contentComponent":"character","params":{
                "name":original.npcs[0].id,"scrollTop":97
            }}},
            "activeGroup":"inner"
        }},
        "nextId":2,"sidebarWidth":192,"collapsed":false,
        "history":{"entries":[{
            "kind":"character","workspaceId":"work","characterId":original.npcs[0].id,"section":"Characters"
        }],"index":0}
    });
    original.workspace = Some(serde_json::from_value(legacy).unwrap());
    storage.save(&original).await.unwrap();
    storage
        .connection
        .execute("DROP TABLE native_workspace_state", ())
        .await
        .unwrap();
    storage
        .connection
        .execute("PRAGMA user_version=10", ())
        .await
        .unwrap();
    let row = storage
        .rows(
            "SELECT value_json FROM workspace_state WHERE state_key='workspace'",
            (),
        )
        .await
        .unwrap();
    let mut raw_document: Value = decode(&row[0], 0).unwrap();
    raw_document["history"]["entries"][0]["legacyExtra"] = json!({"rendererOnly":"preserve"});
    let raw_legacy = raw_document.to_string();
    let extra_raw = json!({"otherRendererState":true}).to_string();
    storage
        .connection
        .execute(
            "UPDATE workspace_state SET value_json=?1 WHERE state_key='workspace'",
            [raw_legacy.clone()],
        )
        .await
        .unwrap();
    storage
        .connection
        .execute(
            "INSERT INTO workspace_state(state_key,value_json) VALUES ('legacyExtra',?1)",
            [extra_raw.clone()],
        )
        .await
        .unwrap();
    drop(storage);

    // Opening imports the old view for inspection without changing schema
    // or writing a native checkpoint.
    let mut session = Session::default();
    let opened = session
        .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
        .await
        .unwrap();
    let status = session
        .execute("workspace.status", json!({}))
        .await
        .unwrap();
    assert_eq!(status["persisted"], false);
    assert_eq!(status["state"]["layouts"][0]["name"], "Legacy Prep");
    assert_eq!(
        status["state"]["working"]["tree"]["tabs"][0]["destination"],
        json!({
            "kind":"record","recordKind":"npc","recordId":original.npcs[0].id
        })
    );
    assert_eq!(
        status["state"]["working"]["tree"]["tabs"][0]["position"]["scrollY"],
        97.0
    );
    drop(session);
    let storage = Storage::open(&path, false).await.unwrap();
    assert_eq!(storage.version().await.unwrap(), 10);
    assert!(!storage
        .table_exists("native_workspace_state")
        .await
        .unwrap());
    drop(storage);

    let mut session = Session::default();
    session
        .execute("campaign.open", json!({"path":path,"expectedRevision":0}))
        .await
        .unwrap();
    let status = session
        .execute("workspace.status", json!({}))
        .await
        .unwrap();
    let changed = session.execute("workspace.apply", json!({
        "campaignId":original.id,
        "expectedWorkspaceRevision":status["workspaceRevision"],
        "action":{"kind":"setPosition","tabId":status["state"]["working"]["tree"]["tabs"][0]["id"],
            "position":{"scrollY":123}}
    })).await.unwrap();
    assert_eq!(changed["persisted"], true);
    assert_eq!(session.inspect(), opened);
    session
        .execute(
            "npc.update",
            json!({
                "npcId":original.npcs[0].id,"name":"Native authoring edit","expectedRevision":1
            }),
        )
        .await
        .unwrap();
    session
        .execute("campaign.save", json!({"expectedRevision":2}))
        .await
        .unwrap();
    assert_eq!(
        session
            .execute("workspace.status", json!({}))
            .await
            .unwrap(),
        changed
    );
    drop(session);
    let storage = Storage::open(&path, false).await.unwrap();
    assert_eq!(storage.version().await.unwrap(), 30);
    let row = storage
        .rows(
            "SELECT value_json FROM workspace_state WHERE state_key='workspace'",
            (),
        )
        .await
        .unwrap();
    assert_eq!(row[0].get::<String>(0).unwrap(), raw_legacy);
    let extra = storage
        .rows(
            "SELECT value_json FROM workspace_state WHERE state_key='legacyExtra'",
            (),
        )
        .await
        .unwrap();
    assert_eq!(extra[0].get::<String>(0).unwrap(), extra_raw);
    assert_eq!(
        storage.load().await.unwrap().npcs[0].name,
        "Native authoring edit"
    );
    let native = storage.load_workspace(&original.id).await.unwrap().unwrap();
    assert_eq!(serde_json::to_value(&native).unwrap(), changed["state"]);
    drop(storage);

    #[cfg(feature = "legacy-sqlite")]
    {
        let mut campaign = CampaignRepository::load(&path).unwrap();
        campaign.name = "Legacy adapter edit".into();
        CampaignRepository::save(&path, campaign).unwrap();
        let storage = Storage::open(&path, false).await.unwrap();
        assert_eq!(
            storage.load_workspace(&original.id).await.unwrap(),
            Some(native)
        );
        assert_eq!(
            serde_json::to_value(storage.load().await.unwrap().workspace).unwrap(),
            serde_json::to_value(serde_json::from_str::<Workspace>(&raw_legacy).unwrap()).unwrap()
        );
    }
}

#[cfg(feature = "legacy-sqlite")]
#[tokio::test]
async fn historical_checkpoint_migrates_and_survives_legacy_adapter_save() {
    use std::time::Instant;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("checkpoint-legacy.campaign");
    let mut storage = Storage::open(&path, true).await.unwrap();
    let mut original = example().await;
    original.npcs[0].presentation.portrait = Some(NpcImage {
        kind: "img".into(),
        url: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII=".into(),
    });
    storage.save(&original).await.unwrap();
    storage
        .connection
        .execute("DROP TABLE presentation_checkpoint", ())
        .await
        .unwrap();
    storage
        .connection
        .execute("DROP TABLE native_workspace_state", ())
        .await
        .unwrap();
    storage
        .connection
        .execute("PRAGMA user_version=9", ())
        .await
        .unwrap();
    assert_eq!(
        storage.load_checkpoint(&original.id).await.unwrap(),
        presenter::Checkpoint::default()
    );
    let now = Instant::now();
    let selected = presenter::Presenter::default()
        .transition(
            presenter::Action::Stage,
            Some(presenter::Selection::Npc {
                npc_id: original.npcs[0].id.clone(),
            }),
            &original,
            &path,
            now,
        )
        .unwrap();
    storage
        .save_checkpoint(&original.id, selected.checkpoint())
        .await
        .unwrap();
    assert_eq!(storage.version().await.unwrap(), 30);
    drop(storage);

    // The reference adapter can read/write campaign records without
    // knowing presentation runtime state; it must preserve the table.
    let mut legacy = CampaignRepository::load(&path).unwrap();
    legacy.npcs[0].presentation.portrait = None;
    legacy.npcs[0].name = "Legacy edit".into();
    CampaignRepository::save(&path, legacy).unwrap();
    let storage = Storage::open(&path, false).await.unwrap();
    assert_eq!(storage.version().await.unwrap(), 30);
    assert_eq!(storage.load().await.unwrap().npcs[0].name, "Legacy edit");
    assert_eq!(
        storage.load_checkpoint(&original.id).await.unwrap(),
        *selected.checkpoint()
    );
}

#[tokio::test]
async fn failed_write_rolls_back_and_next_save_can_succeed() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("rollback.campaign");
    let mut storage = Storage::open(&path, true).await.unwrap();
    let original = example().await;
    storage.save(&original).await.unwrap();
    // Fail late, after the campaign and NPC rows have already been written.
    storage.connection.execute(
        "CREATE TRIGGER fail_notes BEFORE INSERT ON npc_notes BEGIN SELECT RAISE(ABORT, 'fixture failure'); END",
        (),
    ).await.unwrap();
    let mut changed = original.clone();
    changed.name = "Must roll back".into();
    changed.npcs[0].name = "Must also roll back".into();
    assert!(storage.save(&changed).await.is_err());
    assert_eq!(
        serde_json::to_value(storage.load().await.unwrap()).unwrap(),
        serde_json::to_value(&original).unwrap()
    );
    storage
        .connection
        .execute("DROP TRIGGER fail_notes", ())
        .await
        .unwrap();
    storage.save(&changed).await.unwrap();
    assert_eq!(storage.load().await.unwrap().name, changed.name);
}

#[tokio::test]
async fn unknown_versions_and_existing_destinations_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("future.campaign");
    let storage = Storage::open(&path, true).await.unwrap();
    storage
        .connection
        .execute("PRAGMA user_version = 999", ())
        .await
        .unwrap();
    drop(storage);
    assert!(Storage::open(&path, false)
        .await
        .err()
        .unwrap()
        .contains("999"));
    assert!(Storage::open(&path, true).await.is_err());
}

#[tokio::test]
async fn constraints_and_missing_assets_are_checked() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("constraints.campaign");
    let mut storage = Storage::open(&path, true).await.unwrap();
    assert!(storage.connection.execute(
        "INSERT INTO npc (id,campaign_id,name,sort_order) VALUES ('orphan','missing','Orphan',0)", ()
    ).await.is_err(), "foreign keys must actually be enforced");
    let mut campaign = example().await;
    campaign.npcs[0].notes =
        vec![json!({"type":"img","url":"data:image/png;base64,aW1hZ2U=","children":[{"text":""}]})];
    storage.save(&campaign).await.unwrap();
    assert_eq!(
        storage.load().await.unwrap().npcs[0].notes,
        campaign.npcs[0].notes
    );
    let asset = fs::read_dir(path.join("assets"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(&asset, b"corrupt").unwrap();
    assert!(storage
        .load()
        .await
        .err()
        .unwrap()
        .contains("hash mismatch"));
    fs::remove_file(asset).unwrap();
    assert!(storage
        .load()
        .await
        .err()
        .unwrap()
        .contains("Missing or unreadable"));
}

fn session_campaign() -> Campaign {
    let mut value = serde_json::to_value(version_seven_campaign()).unwrap();
    value["sessions"] = json!([{
        "id": "session-1", "title": "The Low Tide", "number": 8,
        "date": "2026-11-14", "previous": false,
        "whereLeftOff": [{"type":"p","children":[{"text":"The party reached the harbor."}]}],
        "prep": [{"type":"p","children":[{"text":"Meet Niya beneath the bell tower."}]}],
        "happened": [{"type":"p","children":[{"text":"The party chose the tunnel."}]}],
        "summary": [{"type":"p","children":[{"text":"A lantern waits below the seawall."}]},
            {"type":"img","url":"data:image/png;base64,c2Vzc2lvbg==","children":[{"text":""}]}],
        "beats": [
            {"id":"beat-1","title":"Meet Niya","notes":[{"type":"p","children":[{"text":"She has a tide chart."}]}],"status":"planned"},
            {"id":"beat-2","title":"Follow the lantern","notes":[{"type":"p","children":[{"text":"The tunnel is one route."}]}],"status":"happened"}
        ],
        "links": [
            {"kind":"npc","targetId":"missing-npc","label":"Witness"},
            {"kind":"location","targetId":"missing-place","label":"Last seen"}
        ]
    }]);
    serde_json::from_value(value).unwrap()
}

fn version_seven_campaign() -> Campaign {
    serde_json::from_value(json!({
        "format": "ttrpg-campaign", "schemaVersion": 1, "id": "v7-campaign",
        "name": "Version seven", "createdAt": "2026-11-07", "updatedAt": "2026-11-07",
        "section": null, "sidebar": {"width": 256, "open": true},
        "npcs": [], "locations": [], "factions": [], "maps": [],
        "threads": [{"id": "thread-1", "title": "A missing shipment", "status": "active",
            "playerReminder": "A crate vanished.", "origin": "A dock rumor", "sourceLabel": "Rumor",
            "currentSituation": [{"type": "p", "children": [{"text": "The crew is missing."}]},
                {"type": "img", "url": "data:image/png;base64,dGhyZWFk", "children": [{"text": ""}]}],
            "gmPossibilities": [{"type": "p", "children": [{"text": "A guild negotiator arrives."}]}],
            "people": [], "locations": [], "factions": []}],
        "inventory": {"gold": 12, "entries": [{"id": "rope", "name": "Rope", "kind": "item", "quantity": 2, "note": ""}]},
        "items": [{"id": "item-1", "name": "Compass", "image": {"type": "img", "url": "data:image/png;base64,aXRlbQ=="},
            "description": "Points north", "gmNotes": "Private", "values": {}}],
        "itemFields": [{"id": "tier", "label": "Tier", "kind": "choice",
            "options": [{"id": "c", "label": "C"}, {"id": "b", "label": "B"}]}],
        "workspace": null
    }))
    .unwrap()
}

#[tokio::test]
async fn version_seven_threads_items_and_assets_round_trip_through_turso() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("v7.campaign");
    let original = version_seven_campaign();
    let mut storage = Storage::open(&path, true).await.unwrap();
    storage.save(&original).await.unwrap();
    // The item/thread image bytes are installed as hashed assets.
    assert_eq!(fs::read_dir(path.join("assets")).unwrap().count(), 2);
    let stored: String = {
        let mut rows = storage
            .connection
            .query("SELECT items_json FROM item_catalog", ())
            .await
            .unwrap();
        rows.next().await.unwrap().unwrap().get(0).unwrap()
    };
    assert!(stored.contains("assets/"));
    assert!(!stored.contains("data:image"));
    let loaded = storage.load().await.unwrap();
    assert_eq!(loaded.threads.len(), 1);
    assert_eq!(loaded.threads[0].title, "A missing shipment");
    assert_eq!(loaded.items.len(), 1);
    assert_eq!(
        serde_json::to_value(&loaded.items).unwrap(),
        serde_json::to_value(&original.items).unwrap()
    );
    assert_eq!(
        serde_json::to_value(&loaded.item_fields).unwrap(),
        serde_json::to_value(&original.item_fields).unwrap()
    );
    assert_eq!(loaded.inventory.gold, 12);
    drop(storage);
    let moved = temp.path().join("moved.campaign");
    fs::rename(&path, &moved).unwrap();
    let mut reopened = Storage::open(&moved, false).await.unwrap();
    let loaded = reopened.load().await.unwrap();
    assert_eq!(
        serde_json::to_value(&loaded).unwrap(),
        serde_json::to_value(&original).unwrap()
    );
    // Saving a loaded package keeps the v7 catalog and threads.
    reopened.save(&loaded).await.unwrap();
    assert_eq!(
        serde_json::to_value(&reopened.load().await.unwrap().items).unwrap(),
        serde_json::to_value(&original.items).unwrap()
    );
}

#[tokio::test]
async fn session_places_v12_default_upgrade_and_legacy_snapshot_retention() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("old-places.campaign");
    let original = session_campaign();
    let mut storage = Storage::open(&path, true).await.unwrap();
    storage.save(&original).await.unwrap();
    // An actual historical row omitted both additive fields.
    let row = storage
        .rows("SELECT record_json FROM session_record", ())
        .await
        .unwrap();
    let mut document: Value = decode(&row[0], 0).unwrap();
    document.as_object_mut().unwrap().remove("visits");
    for beat in document["beats"].as_array_mut().unwrap() {
        beat.as_object_mut().unwrap().remove("place");
    }
    storage
        .connection
        .execute(
            "UPDATE session_record SET record_json=?1",
            params![document.to_string()],
        )
        .await
        .unwrap();
    storage
        .connection
        .execute("PRAGMA user_version=12", ())
        .await
        .unwrap();
    drop(storage);
    let mut storage = Storage::open(&path, false).await.unwrap();
    assert_eq!(storage.version().await.unwrap(), 12);
    let mut loaded = storage.load().await.unwrap();
    assert!(loaded.sessions[0].visits.is_empty());
    assert!(loaded.sessions[0]
        .beats
        .iter()
        .all(|beat| beat.place.is_none()));
    // Historic unavailable references are deliberately valid storage.
    loaded.sessions[0].beats[0].place = Some(session_places::SessionPlaceRef::Pin {
        map_id: "old-map".into(),
        pin_id: "old-pin".into(),
    });
    loaded.sessions[0]
        .visits
        .push(session_places::SessionVisit {
            id: "visit-1".into(),
            location_id: "historic-location".into(),
            pin: None,
            note: "Private visit".into(),
        });
    storage.save(&loaded).await.unwrap();
    assert_eq!(storage.version().await.unwrap(), 30);
    drop(storage);
    #[cfg(feature = "legacy-sqlite")]
    {
        let original = CampaignRepository::load(&path).unwrap();
        let mut legacy = original.clone();
        legacy.sessions[0].beats.clear();
        legacy.sessions[0].visits.clear();
        legacy.sessions[0].title = "Stale title".into();
        CampaignRepository::save(&path, legacy).unwrap();
        let mut legacy = CampaignRepository::load(&path).unwrap();
        assert_eq!(
            serde_json::to_value(&legacy.sessions).unwrap(),
            serde_json::to_value(&original.sessions).unwrap()
        );
        legacy.sessions.clear();
        CampaignRepository::save(&path, legacy).unwrap();
        let retained = CampaignRepository::load(&path).unwrap();
        assert_eq!(
            serde_json::to_value(&retained.sessions).unwrap(),
            serde_json::to_value(&original.sessions).unwrap()
        );
        let new_path = temp.path().join("unsafe-copy.campaign");
        assert!(CampaignRepository::save(&new_path, original)
            .unwrap_err()
            .contains("campaign.saveCopy"));
        assert!(!new_path.exists());
    }
    let storage = Storage::open(&path, false).await.unwrap();
    let reopened = storage.load().await.unwrap();
    assert_eq!(reopened.sessions[0].visits, loaded.sessions[0].visits);
    assert_eq!(
        reopened.sessions[0].beats[0].place,
        loaded.sessions[0].beats[0].place
    );
    assert_eq!(reopened.sessions[0].title, loaded.sessions[0].title);
}

#[tokio::test]
async fn sessions_round_trip_and_v7_upgrade_adds_empty_session_table() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("sessions.campaign");
    let original = session_campaign();
    let mut storage = Storage::open(&path, true).await.unwrap();
    storage.save(&original).await.unwrap();
    assert_eq!(storage.version().await.unwrap(), 30);
    // Thread, item, and session summary images.
    assert_eq!(fs::read_dir(path.join("assets")).unwrap().count(), 3);
    let loaded = storage.load().await.unwrap();
    assert_eq!(loaded.sessions.len(), 1);
    assert_eq!(loaded.sessions[0].title, "The Low Tide");
    assert_eq!(loaded.sessions[0].beats.len(), 2);
    assert_eq!(loaded.sessions[0].beats[1].status, "happened");
    assert_eq!(loaded.sessions[0].links[1].target_id, "missing-place");
    assert_eq!(
        serde_json::to_value(&loaded).unwrap(),
        serde_json::to_value(&original).unwrap()
    );
    drop(storage);

    let moved = temp.path().join("moved-sessions.campaign");
    fs::rename(&path, &moved).unwrap();
    let mut storage = Storage::open(&moved, false).await.unwrap();
    let loaded = storage.load().await.unwrap();
    storage.save(&loaded).await.unwrap();
    assert_eq!(storage.version().await.unwrap(), 30);

    // A v7 package has no session table and loads with an empty collection.
    let v7_path = temp.path().join("v7-no-sessions.campaign");
    let mut v7 = Storage::open(&v7_path, true).await.unwrap();
    v7.save(&version_seven_campaign()).await.unwrap();
    v7.connection
        .execute("DROP TABLE session_record", ())
        .await
        .unwrap();
    v7.connection
        .execute("PRAGMA user_version=7", ())
        .await
        .unwrap();
    drop(v7);
    let mut v7 = Storage::open(&v7_path, false).await.unwrap();
    assert!(v7.load().await.unwrap().sessions.is_empty());
    v7.save(&version_seven_campaign()).await.unwrap();
    assert_eq!(v7.version().await.unwrap(), 30);
    assert!(v7.table_exists("session_record").await.unwrap());
}

#[tokio::test]
async fn version_six_loads_without_items_and_upgrades_on_save() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("v6.campaign");
    let original = version_seven_campaign();
    let mut storage = Storage::open(&path, true).await.unwrap();
    storage.save(&original).await.unwrap();
    storage
        .connection
        .execute("DROP TABLE item_catalog", ())
        .await
        .unwrap();
    storage
        .connection
        .execute("DROP TABLE session_record", ())
        .await
        .unwrap();
    storage
        .connection
        .execute("PRAGMA user_version=6", ())
        .await
        .unwrap();
    drop(storage);
    let mut storage = Storage::open(&path, false).await.unwrap();
    let loaded = storage.load().await.unwrap();
    assert!(loaded.items.is_empty() && loaded.item_fields.is_empty());
    assert!(loaded.sessions.is_empty());
    assert_eq!(loaded.threads.len(), 1);
    storage.save(&loaded).await.unwrap();
    assert_eq!(storage.version().await.unwrap(), 30);
    assert!(storage.table_exists("item_catalog").await.unwrap());
    assert!(storage.table_exists("session_record").await.unwrap());
}

#[tokio::test]
async fn version_five_loads_without_threads_and_upgrades_on_save() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("v5.campaign");
    let mut storage = Storage::open(&path, true).await.unwrap();
    storage.save(&version_seven_campaign()).await.unwrap();
    for sql in [
        "DROP TABLE story_thread",
        "DROP TABLE item_catalog",
        "DROP TABLE session_record",
        "PRAGMA user_version=5",
    ] {
        storage.connection.execute(sql, ()).await.unwrap();
    }
    drop(storage);
    let mut storage = Storage::open(&path, false).await.unwrap();
    let loaded = storage.load().await.unwrap();
    assert!(loaded.threads.is_empty());
    assert!(loaded.items.is_empty());
    assert!(loaded.sessions.is_empty());
    storage.save(&loaded).await.unwrap();
    assert_eq!(storage.version().await.unwrap(), 30);
}

#[cfg(feature = "legacy-sqlite")]
#[tokio::test]
async fn legacy_sqlite_and_turso_round_trip_same_package() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("compatibility.campaign");
    let original = example().await;
    CampaignRepository::save(&path, original.clone()).unwrap();
    let mut storage = Storage::open(&path, false).await.unwrap();
    let mut loaded = storage.load().await.unwrap();
    assert_eq!(
        serde_json::to_value(&loaded).unwrap(),
        serde_json::to_value(&original).unwrap()
    );
    // Legacy and headless adapters honor the same package lock.
    assert!(CampaignRepository::save(&path, original).is_err());
    loaded.npcs[0].name = "Written by Turso".into();
    storage.save(&loaded).await.unwrap();
    drop(storage);
    let legacy = CampaignRepository::load(&path).unwrap();
    assert_eq!(
        serde_json::to_value(legacy).unwrap(),
        serde_json::to_value(loaded).unwrap()
    );
}

#[cfg(feature = "legacy-sqlite")]
#[tokio::test]
async fn legacy_sqlite_v7_threads_items_and_workspace_round_trip_through_turso() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("v7-compatibility.campaign");
    let original = version_seven_campaign();
    CampaignRepository::save(&path, original.clone()).unwrap();
    let mut storage = Storage::open(&path, false).await.unwrap();
    let mut loaded = storage.load().await.unwrap();
    assert_eq!(
        serde_json::to_value(&loaded).unwrap(),
        serde_json::to_value(&original).unwrap()
    );
    loaded.threads[0].status = "resolved".into();
    storage.save(&loaded).await.unwrap();
    drop(storage);
    let legacy = CampaignRepository::load(&path).unwrap();
    assert_eq!(
        serde_json::to_value(&legacy).unwrap(),
        serde_json::to_value(&loaded).unwrap()
    );
}

#[tokio::test]
async fn repeated_and_unique_storage_assets_remain_exact_and_reverify_after_tampering() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("synthetic-repeated-assets.campaign");
    let mut storage = Storage::open(&path, true).await.unwrap();
    let mut campaign = example().await;
    // Two valid synthetic raster URLs, with a repeated reference inside
    // opaque nested note content that must survive byte-for-byte.
    let duplicate = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";
    let unique = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/l1sAAAAASUVORK5CYII=";
    let note_image = |url: &str| json!({"type":"img","url":url,"children":[{"text":""}]});
    campaign.npcs[0].notes = vec![
        note_image(duplicate),
        json!({"type":"futureOpaqueContainer","children":[note_image(unique),note_image(duplicate)]}),
        note_image(duplicate),
    ];
    storage.save(&campaign).await.unwrap();
    let expected = serde_json::to_value(&campaign).unwrap();
    assert_eq!(
        serde_json::to_value(storage.load().await.unwrap()).unwrap(),
        expected
    );

    let managed_asset = |data: &str| {
        let (bytes, extension) = assets::decode_image_data_url(data).unwrap();
        use sha2::{Digest, Sha256};
        let filename = format!("{:x}.{extension}", Sha256::digest(&bytes));
        (path.join("assets").join(filename), bytes)
    };
    assert_eq!(fs::read_dir(path.join("assets")).unwrap().count(), 2);
    for image in [duplicate, unique] {
        let (file, bytes) = managed_asset(image);
        assert_eq!(fs::read(&file).unwrap(), bytes);
        fs::write(&file, b"tampered synthetic asset").unwrap();
        assert!(storage
            .load()
            .await
            .unwrap_err()
            .contains("Image hash mismatch"));
        fs::write(&file, &bytes).unwrap();
        assert_eq!(
            serde_json::to_value(storage.load().await.unwrap()).unwrap(),
            expected
        );
    }
    // A missing duplicate and a missing unique reference are also rejected.
    for image in [unique, duplicate] {
        let (file, bytes) = managed_asset(image);
        fs::remove_file(&file).unwrap();
        assert!(storage
            .load()
            .await
            .unwrap_err()
            .contains("Missing or unreadable image"));
        fs::write(&file, bytes).unwrap();
    }
    #[cfg(unix)]
    {
        // A matching hash alone is insufficient: even a repeated asset's
        // first verified read must reject a symlink escaping this package.
        let (file, bytes) = managed_asset(duplicate);
        let outside = temp.path().join("outside-identical.png");
        fs::write(&outside, &bytes).unwrap();
        fs::remove_file(&file).unwrap();
        std::os::unix::fs::symlink(&outside, &file).unwrap();
        assert!(storage
            .load()
            .await
            .unwrap_err()
            .contains("Image resolves outside the campaign folder."));
        fs::remove_file(&file).unwrap();
        fs::write(&file, bytes).unwrap();
    }
    drop(storage);
    let reopened = Storage::open(&path, false).await.unwrap();
    assert_eq!(
        serde_json::to_value(reopened.load().await.unwrap()).unwrap(),
        expected
    );
}
