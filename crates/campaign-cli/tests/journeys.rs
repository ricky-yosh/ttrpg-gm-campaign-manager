use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

#[cfg(unix)]
#[test]
fn asset_import_rejects_outside_directory_before_writing() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("assets.campaign");
    let outside = folder.path().join("outside");
    std::fs::create_dir(&outside).unwrap();
    let mut client = Client::new();
    client.ok(
        "campaign.new",
        json!({"name":"Assets","expectedRevision":0}),
    );
    client.ok("campaign.save", json!({"path":path,"expectedRevision":1}));
    std::fs::remove_dir(path.join("assets")).unwrap();
    std::os::unix::fs::symlink(&outside, path.join("assets")).unwrap();

    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let rejected = client.request(
        "asset.import",
        json!({"data":"data:image/png;base64,aW1hZ2U="}),
    );
    assert_eq!(rejected["error"]["data"]["code"], "storage");
    assert_eq!(
        std::fs::read_dir(&outside).unwrap().count(),
        0,
        "a rejected import must not write through the assets symlink"
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);
    let rejected_save = client.request("campaign.save", json!({"expectedRevision":2}));
    assert_eq!(rejected_save["error"]["data"]["code"], "storage");
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);

    // Removing the unsafe link permits a normal import, even when assets/ is
    // absent. Neither the rejection nor its retry changes campaign history.
    std::fs::remove_file(path.join("assets")).unwrap();
    let imported = client.ok(
        "asset.import",
        json!({"data":"data:image/png;base64,aW1hZ2U="}),
    );
    assert!(path.join(imported["url"].as_str().unwrap()).is_file());
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);
    client.close();
}

#[test]
fn cli_run_forwards_large_open_inspect_and_save_responses() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("large.campaign");
    let mut client = Client::new();
    client.ok("campaign.new", json!({"name":"Large","expectedRevision":0}));
    // Each request fits the input limit, but the combined image-bearing
    // campaign exceeds it. These are encoded-byte fixtures, not decoded images.
    let image = format!(
        "data:image/png;base64,{}",
        "AAAA".repeat(campaign_cli::MAX_MESSAGE_BYTES / 12 + 128)
    );
    let mut revision = 1;
    for name in ["One", "Two", "Three"] {
        let created = client.ok(
            "npc.create",
            json!({"name":name,"expectedRevision":revision}),
        );
        revision += 1;
        client.ok(
            "npc.update",
            json!({
                "npcId":created["npc"]["id"],"expectedRevision":revision,
                "notes":[{"type":"img","url":image,"children":[{"text":""}]}]
            }),
        );
        revision += 1;
    }
    client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision}),
    );
    client.close();

    let mut responses = tempfile::tempfile().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_campaign"))
        .arg("run")
        .stdin(Stdio::piped())
        .stdout(responses.try_clone().unwrap())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut input = child.stdin.take().unwrap();
        for command in [
            json!({"method":"campaign.open","params":{"path":path,"expectedRevision":0}}),
            json!({"method":"campaign.inspect"}),
            json!({"method":"campaign.save","params":{"expectedRevision":1}}),
        ] {
            writeln!(input, "{command}").unwrap();
        }
    }
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "run failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    std::io::Seek::rewind(&mut responses).unwrap();
    let mut reader = BufReader::new(responses);
    for id in 1..=3 {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(line.len() > campaign_cli::MAX_MESSAGE_BYTES);
        let response: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response["id"], id);
        assert!(response.get("error").is_none());
        let campaign = &response["result"]["campaign"];
        assert_eq!(campaign["npcs"].as_array().unwrap().len(), 3);
        assert_eq!(campaign["npcs"][2]["notes"][0]["url"], image);
        assert_eq!(response["result"]["dirty"], false);
    }
    let mut extra = String::new();
    assert_eq!(reader.read_line(&mut extra).unwrap(), 0);

    let mut reopened = Client::new();
    let state = reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(state["campaign"]["npcs"][2]["notes"][0]["url"], image);
    reopened.close();
}

struct Client {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Client {
    fn new() -> Self {
        Self::with_command(Command::new(env!("CARGO_BIN_EXE_campaign")))
    }

    fn with_command(mut command: Command) -> Self {
        let mut child = command
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        Self {
            input: child.stdin.take(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
            id: 0,
        }
    }

    fn raw(&mut self, line: &str) {
        writeln!(self.input.as_mut().unwrap(), "{line}").unwrap();
        self.input.as_mut().unwrap().flush().unwrap();
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        assert_ne!(
            self.output.read_line(&mut line).unwrap(),
            0,
            "host exited without response"
        );
        serde_json::from_str(&line).expect("stdout must contain only JSON-RPC")
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        self.raw(
            &json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params}).to_string(),
        );
        let response = self.read();
        assert_eq!(response["id"], self.id);
        response
    }

    fn ok(&mut self, method: &str, params: Value) -> Value {
        let response = self.request(method, params);
        assert!(response.get("error").is_none(), "{method}: {response}");
        response["result"].clone()
    }

    fn close(mut self) {
        drop(self.input.take());
        assert!(self.child.wait().unwrap().success());
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn author_validate_undo_save_and_reopen_through_real_host() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("journey.campaign");
    let mut client = Client::new();
    let description = client.ok("system.describe", json!({}));
    assert!(description["methods"]["npc.update"]["properties"]["expectedRevision"].is_object());
    let created = client.ok(
        "campaign.new",
        json!({"name":"Forest","expectedRevision":0}),
    );
    assert_eq!(created["revision"], 1);
    assert_eq!(created["dirty"], true);
    let npc = client.ok("npc.create", json!({"name":" Scout ","expectedRevision":1}));
    let id = npc["npc"]["id"].as_str().unwrap();
    assert_eq!(npc["npc"]["name"], "Scout");
    let before = client.ok("campaign.inspect", json!({}));
    let rejected = client.request(
        "npc.update",
        json!({"npcId":id,"name":" ","expectedRevision":2}),
    );
    assert_eq!(rejected["error"]["data"]["code"], "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    let conflict = client.request(
        "npc.update",
        json!({"npcId":id,"name":"Lost","expectedRevision":1}),
    );
    assert_eq!(conflict["error"]["data"]["code"], "conflict");
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    let history_before_no_op = client.ok("history.status", json!({}));
    let no_op = client.ok(
        "npc.update",
        json!({"npcId":id,"name":"Scout","expectedRevision":2}),
    );
    assert_eq!(no_op["revision"], 2);
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["length"],
        history_before_no_op["history"]["length"],
        "a no-op update must not add a history entry"
    );
    assert_eq!(no_op["history"]["canUndo"], true);
    let edit = client.ok(
        "npc.update",
        json!({"npcId":id,"name":"Ranger","expectedRevision":2,
        "notes":[{"type":"p","children":[{"text":"Private notes","bold":true}]},
            {"type":"img","url":"data:image/png;base64,aW1hZ2U=","children":[{"text":""}]}]}),
    );
    assert_eq!(edit["history"]["npc"]["name"], "Ranger");
    assert_eq!(edit["revision"], 3);
    let undo = client.ok("npc.undo", json!({"npcId":id,"expectedRevision":3}));
    assert_eq!(undo["history"]["npc"]["name"], "Scout");
    assert_eq!(undo["revision"], 4);
    let redo = client.ok("npc.redo", json!({"npcId":id,"expectedRevision":4}));
    assert_eq!(redo["history"]["npc"]["name"], "Ranger");
    assert_eq!(redo["revision"], 5);
    let saved = client.ok("campaign.save", json!({"path":path,"expectedRevision":5}));
    assert_eq!(saved["dirty"], false);
    assert_eq!(saved["revision"], 6);
    assert_eq!(std::fs::read_dir(path.join("assets")).unwrap().count(), 1);
    client.close();

    let mut reopened = Client::new();
    let loaded = reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(loaded["campaign"], saved["campaign"]);
    let list = reopened.ok("npc.list", json!({}));
    assert_eq!(list["npcs"][0]["name"], "Ranger");
    let no_history = reopened.request("npc.undo", json!({"npcId":id,"expectedRevision":1}));
    assert_eq!(no_history["error"]["data"]["code"], "conflict");
    reopened.close();
}

#[test]
fn failed_switch_and_busy_packages_preserve_working_session() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("locked.campaign");
    let mut first = Client::new();
    first.ok("campaign.new", json!({"name":"First","expectedRevision":0}));
    first.ok("campaign.save", json!({"path":path,"expectedRevision":1}));
    let mut second = Client::new();
    let original = second.ok(
        "campaign.new",
        json!({"name":"Second","expectedRevision":0}),
    );
    let dirty = second.request("campaign.open", json!({"path":path,"expectedRevision":1}));
    assert_eq!(dirty["error"]["data"]["code"], "unsaved_changes");
    let busy = second.request(
        "campaign.open",
        json!({"path":path,"expectedRevision":1,"discardChanges":true}),
    );
    assert_eq!(busy["error"]["data"]["code"], "storage");
    assert_eq!(second.ok("campaign.inspect", json!({})), original);
    let missing = second.request(
        "campaign.open",
        json!({"path":folder.path().join("missing.campaign"),
        "expectedRevision":1,"discardChanges":true}),
    );
    assert_eq!(missing["error"]["data"]["code"], "storage");
    assert_eq!(second.ok("campaign.inspect", json!({})), original);
    first.close();
    second.ok(
        "campaign.open",
        json!({"path":path,"expectedRevision":1,"discardChanges":true}),
    );
    second.close();
}

#[test]
fn protocol_errors_and_notifications_do_not_corrupt_stream() {
    let mut client = Client::new();
    client.raw("{");
    assert_eq!(client.read()["error"]["code"], -32700);
    client.raw("[]");
    assert_eq!(client.read()["error"]["code"], -32600);
    client.raw(r#"{"jsonrpc":"2.0","method":"campaign.new","params":{"name":"Notification","expectedRevision":0}}"#);
    let inspected = client.ok("campaign.inspect", json!({}));
    assert_eq!(inspected["campaign"]["name"], "Notification");
    assert_eq!(inspected["revision"], 1);
    assert_eq!(
        client.request("unknown", json!({}))["error"]["code"],
        -32601
    );
    assert_eq!(
        client.request(
            "npc.create",
            json!({"name":"Typo","expectedRevision":1,"typo":true})
        )["error"]["code"],
        -32602
    );
    assert_eq!(
        client.request("campaign.inspect", json!([]))["error"]["code"],
        -32602
    );
    client.close();
}

#[test]
fn cli_run_drives_child_host_and_returns_operation_exit_status() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("cli.campaign");
    let mut child = Command::new(env!("CARGO_BIN_EXE_campaign"))
        .arg("run")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for command in [
        json!({"method":"campaign.new","params":{"name":"CLI","expectedRevision":0}}),
        json!({"method":"npc.create","params":{"name":"Scout","expectedRevision":1}}),
        json!({"method":"campaign.save","params":{"path":path,"expectedRevision":2}}),
        json!({"method":"not.implemented"}),
        json!({"method":"campaign.inspect"}),
    ] {
        writeln!(input, "{command}").unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let responses: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(responses.len(), 5);
    assert_eq!(responses[4]["result"]["dirty"], false);
    let mut reopened = Client::new();
    let campaign = reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(campaign["campaign"]["npcs"][0]["name"], "Scout");
    reopened.close();
}

fn revision(response: &Value) -> u64 {
    response["revision"]
        .as_u64()
        .unwrap_or_else(|| panic!("missing revision in {response}"))
}

fn error_code(response: &Value) -> &str {
    response["error"]["data"]["code"]
        .as_str()
        .unwrap_or_else(|| panic!("missing structured error in {response}"))
}

fn gm_reference() -> Value {
    json!({
        "background": "Grew up among the rangers.",
        "wants": "Keep the forest safe.",
        "ideals": "Knowledge shared.",
        "bond": "Owes a life debt.",
        "flaw": "Trusts natural explanations.",
        "secrets": "Saw a pale lantern.",
        "reaction": "Steps between danger and bystanders.",
        "personality": "Patient and watchful.",
        "mannerisms": "Studies tracks while listening.",
        "notableActions": "Checks the wind before entering a clearing.",
        "voice": "Low and calm.",
        "allies": "The wardens.",
        "enemies": "Poachers.",
        "other": "Knows the hidden paths."
    })
}

#[test]
fn selected_npc_projects_only_public_fields_without_editing_campaign() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("presentation.campaign");
    let mut client = Client::new();
    let method = "presentation.npc";
    let description = client.ok("system.describe", json!({}));
    assert!(description["queries"]
        .as_array()
        .unwrap()
        .contains(&json!(method)));
    assert_eq!(
        description["methods"][method]["properties"]["npcId"]["type"],
        "string"
    );
    assert_eq!(
        error_code(&client.request(method, json!({"npcId":"missing-npc"}))),
        "no_campaign"
    );

    let created = client.ok(
        "campaign.new",
        json!({"name":"Presentation","expectedRevision":0}),
    );
    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&created)}),
    );
    let npc = client.ok(
        "npc.create",
        json!({"name":"Niya","expectedRevision":revision(&saved)}),
    );
    let npc_id = npc["npc"]["id"].as_str().unwrap();
    let selection = json!({"npcId":npc_id});
    assert_eq!(
        client.ok(method, selection.clone()),
        json!({"kind":"npc","name":"Niya","description":"","portraitUrl":null})
    );

    let namesake = client.ok(
        "npc.create",
        json!({"name":"Niya","expectedRevision":revision(&npc)}),
    );
    let portrait = concat!(
        "data:image/png;base64,",
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII="
    );
    let imported = client.ok("asset.import", json!({"data":portrait}));
    let portrait_path = imported["url"].as_str().unwrap();
    assert!(portrait_path.starts_with("assets/"));
    let mut presentation = npc["npc"]["presentation"].clone();
    presentation["playerDescription"] = json!("A courier with a silver scarf.");
    presentation["portrait"] = json!({"type":"img","url":portrait_path});
    presentation["banner"] = json!({"type":"img","url":"data:image/png;base64,YmFubmVy"});
    presentation["relationships"] =
        json!([{"targetId":namesake["npc"]["id"],"label":"Secret twin"}]);
    presentation["gmReference"] = gm_reference();
    presentation["statblock"]["data"] = json!({"armorClass":19});
    let updated = client.ok(
        "npc.update",
        json!({
            "npcId":npc_id,
            "notes":[{"type":"p","children":[{"text":"Private GM note: courier is a spy."}]}],
            "presentation":presentation,
            "expectedRevision":revision(&namesake)
        }),
    );

    let public_card = json!({
        "kind":"npc",
        "name":"Niya",
        "description":"A courier with a silver scarf.",
        "portraitUrl":portrait
    });
    let state = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let gm_record = client.ok("npc.get", selection.clone());
    assert_eq!(
        gm_record["npc"]["notes"][0]["children"][0]["text"],
        "Private GM note: courier is a spy."
    );
    assert_eq!(
        gm_record["npc"]["presentation"]["gmReference"]["secrets"],
        "Saw a pale lantern."
    );
    assert_eq!(client.ok(method, selection.clone()), public_card);
    assert_eq!(
        client.ok(method, json!({"npcId":namesake["npc"]["id"]})),
        json!({"kind":"npc","name":"Niya","description":"","portraitUrl":null})
    );
    assert_eq!(
        error_code(&client.request(method, json!({"npcId":"missing-npc"}))),
        "not_found"
    );
    assert_eq!(
        error_code(&client.request(method, json!({"npcId":npc_id,"includeNotes":true}))),
        "invalid_params"
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), state);
    assert_eq!(client.ok("history.status", json!({})), history);

    client.ok(
        "campaign.save",
        json!({"expectedRevision":revision(&updated)}),
    );
    client.close();

    let mut reopened = Client::new();
    reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    let state = reopened.ok("campaign.inspect", json!({}));
    let history = reopened.ok("history.status", json!({}));
    assert_eq!(reopened.ok(method, selection.clone()), public_card);
    let reloaded_npc = reopened.ok("npc.get", selection.clone());
    assert_eq!(reloaded_npc["npc"]["notes"], gm_record["npc"]["notes"]);
    assert_eq!(reopened.ok("campaign.inspect", json!({})), state);
    assert_eq!(reopened.ok("history.status", json!({})), history);

    let mut presentation = reloaded_npc["npc"]["presentation"].clone();
    presentation["portrait"]["url"] = json!("https://example.invalid/private-portrait.png");
    reopened.ok(
        "npc.update",
        json!({
            "npcId":npc_id,
            "presentation":presentation,
            "expectedRevision":revision(&state)
        }),
    );
    let mut without_portrait = public_card;
    without_portrait["portraitUrl"] = Value::Null;
    assert_eq!(reopened.ok(method, selection), without_portrait);
    reopened.close();
}

#[test]
fn selected_locations_factions_and_inventory_project_only_public_fields() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("public-views.campaign");
    let mut client = Client::new();
    let location_method = "presentation.location";
    let faction_method = "presentation.faction";
    let inventory_method = "presentation.inventory";

    let discovery = client.ok("system.describe", json!({}));
    for (method, params) in [
        (location_method, json!({"locationId":"missing"})),
        (faction_method, json!({"factionId":"missing"})),
        (inventory_method, json!({})),
    ] {
        assert!(discovery["queries"]
            .as_array()
            .unwrap()
            .contains(&json!(method)));
        assert!(!discovery["mutations"]
            .as_array()
            .unwrap()
            .contains(&json!(method)));
        assert_eq!(error_code(&client.request(method, params)), "no_campaign");
    }
    assert_eq!(
        discovery["methods"][location_method]["properties"]["locationId"]["type"],
        "string"
    );
    assert_eq!(
        discovery["methods"][faction_method]["properties"]["factionId"]["type"],
        "string"
    );

    let created = client.ok(
        "campaign.new",
        json!({"name":"Public views","expectedRevision":0}),
    );
    assert_eq!(
        client.ok(inventory_method, json!({})),
        json!({"kind":"inventory","inventory":{"gold":0,"entries":[]}})
    );
    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&created)}),
    );
    let private_parent = client.ok(
        "location.create",
        json!({"name":"GM-only parent","expectedRevision":revision(&saved)}),
    );
    let location = client.ok(
        "location.create",
        json!({
            "name":"Harbor",
            "parentId":private_parent["location"]["id"],
            "expectedRevision":revision(&private_parent)
        }),
    );
    let location_id = location["location"]["id"].as_str().unwrap();
    let location_selection = json!({"locationId":location_id});
    let location_namesake = client.ok(
        "location.create",
        json!({"name":"Harbor","expectedRevision":revision(&location)}),
    );
    let faction = client.ok(
        "faction.create",
        json!({"name":"Wardens","expectedRevision":revision(&location_namesake)}),
    );
    let faction_id = faction["faction"]["id"].as_str().unwrap();
    let faction_selection = json!({"factionId":faction_id});
    let faction_namesake = client.ok(
        "faction.create",
        json!({"name":"Wardens","expectedRevision":revision(&faction)}),
    );
    let private_contact = client.ok(
        "npc.create",
        json!({"name":"GM-only contact","expectedRevision":revision(&faction_namesake)}),
    );

    let image = concat!(
        "data:image/png;base64,",
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII="
    );
    let imported = client.ok("asset.import", json!({"data":image}));
    let image_path = imported["url"].as_str().unwrap();
    assert!(image_path.starts_with("assets/"));

    let mut location_record = location["location"].clone();
    location_record["publicDescription"] = json!("A bustling port.");
    location_record["image"] = json!({"type":"img","url":image_path});
    location_record["banner"] =
        json!({"type":"img","url":"data:image/png;base64,R00tb25seS1iYW5uZXI="});
    location_record["gmNotes"] = json!("GM-only dungeon entrance.");
    location_record["gmReference"] = json!({
        "atmosphere":"GM-only atmosphere",
        "background":"GM-only background",
        "currentSituation":"GM-only situation",
        "secrets":"GM-only secrets"
    });
    location_record["tags"] = json!(["GM-only tag"]);
    location_record["locationType"] = json!("GM-only type");
    location_record["associatedNpcs"] = json!([
        {"targetId":private_contact["npc"]["id"],"label":"GM-only contact"}
    ]);
    location_record["associatedFactions"] = json!([
        {"targetId":faction_id,"label":"GM-only affiliation"}
    ]);
    assert_eq!(location_record["partyKnowledge"], "unknown");
    let location_update = client.ok(
        "location.update",
        json!({"location":location_record,"expectedRevision":revision(&private_contact)}),
    );
    let mut faction_record = faction["faction"].clone();
    faction_record["description"] = json!("Protect the waterfront.");
    faction_record["image"] = json!({"type":"img","url":image_path});
    faction_record["gmNotes"] = json!("GM-only allegiance.");
    let faction_update = client.ok(
        "faction.update",
        json!({"faction":faction_record,"expectedRevision":revision(&location_update)}),
    );

    let item = client.ok(
        "item.create",
        json!({"name":"Compass","expectedRevision":revision(&faction_update)}),
    );
    let mut catalog_record = item["item"].clone();
    catalog_record["description"] = json!("GM-only catalog identity.");
    catalog_record["gmNotes"] = json!("GM-only curse.");
    catalog_record["image"] = json!({"type":"img","url":"data:image/png;base64,R00tb25seS1pdGVt"});
    catalog_record["values"] = json!({"curse":"GM-only property"});
    let catalog_update = client.ok(
        "item.update",
        json!({
            "item":catalog_record,
            "newFields":[{"id":"curse","label":"GM-only custom label","kind":"text","options":[]}],
            "expectedRevision":revision(&item)
        }),
    );
    let public_inventory = json!({
        "gold":25,
        "entries":[
            {"id":"compass","name":"Compass","kind":"item","quantity":1,"note":"Brass case"},
            {"id":"ore","name":"Iron ore","kind":"material","quantity":8,"note":""}
        ]
    });
    let inventory_update = client.ok(
        "inventory.update",
        json!({"inventory":public_inventory,"expectedRevision":revision(&catalog_update)}),
    );
    let public_location = json!({
        "kind":"location","name":"Harbor","description":"A bustling port.","imageUrl":image
    });
    let public_faction = json!({
        "kind":"faction","name":"Wardens","description":"Protect the waterfront.","imageUrl":image
    });
    let public_inventory_view = json!({"kind":"inventory","inventory":public_inventory});

    let state = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    assert_eq!(
        client.ok(location_method, location_selection.clone()),
        public_location
    );
    assert_eq!(
        client.ok(faction_method, faction_selection.clone()),
        public_faction
    );
    assert_eq!(
        client.ok(inventory_method, json!({})),
        public_inventory_view
    );
    assert_eq!(
        client.ok(
            location_method,
            json!({"locationId":location_namesake["location"]["id"]})
        ),
        json!({"kind":"location","name":"Harbor","description":"","imageUrl":null})
    );
    assert_eq!(
        client.ok(
            faction_method,
            json!({"factionId":faction_namesake["faction"]["id"]})
        ),
        json!({"kind":"faction","name":"Wardens","description":"","imageUrl":null})
    );
    for (method, params) in [
        (location_method, json!({"locationId":"missing"})),
        (faction_method, json!({"factionId":"missing"})),
    ] {
        assert_eq!(error_code(&client.request(method, params)), "not_found");
    }
    for (method, params) in [
        (
            location_method,
            json!({"locationId":location_id,"includeNotes":true}),
        ),
        (
            faction_method,
            json!({"factionId":faction_id,"includeNotes":true}),
        ),
        (inventory_method, json!({"includeCatalog":true})),
    ] {
        assert_eq!(
            error_code(&client.request(method, params)),
            "invalid_params"
        );
    }
    assert_eq!(client.ok("campaign.inspect", json!({})), state);
    assert_eq!(client.ok("history.status", json!({})), history);

    client.ok(
        "campaign.save",
        json!({"expectedRevision":revision(&inventory_update)}),
    );
    client.close();
    let moved_path = folder.path().join("moved-views.campaign");
    std::fs::rename(path, &moved_path).unwrap();

    let mut reopened = Client::new();
    reopened.ok(
        "campaign.open",
        json!({"path":moved_path,"expectedRevision":0}),
    );
    let state = reopened.ok("campaign.inspect", json!({}));
    let history = reopened.ok("history.status", json!({}));
    assert_eq!(
        reopened.ok(location_method, location_selection.clone()),
        public_location
    );
    assert_eq!(
        reopened.ok(faction_method, faction_selection.clone()),
        public_faction
    );
    assert_eq!(
        reopened.ok(inventory_method, json!({})),
        public_inventory_view
    );
    assert_eq!(
        reopened.ok("location.get", location_selection.clone())["location"]["partyKnowledge"],
        "unknown"
    );
    assert_eq!(
        reopened.ok("location.get", location_selection.clone())["location"]["gmNotes"],
        "GM-only dungeon entrance."
    );
    assert_eq!(
        reopened.ok("faction.get", faction_selection.clone())["faction"]["gmNotes"],
        "GM-only allegiance."
    );
    assert_eq!(reopened.ok("campaign.inspect", json!({})), state);
    assert_eq!(reopened.ok("history.status", json!({})), history);

    // Missing or external image references are omitted, never returned raw.
    let mut location_record =
        reopened.ok("location.get", location_selection.clone())["location"].clone();
    location_record["image"] = json!({"type":"img","url":"https://example.invalid/secret.png"});
    let location_update = reopened.ok(
        "location.update",
        json!({"location":location_record,"expectedRevision":revision(&state)}),
    );
    let mut faction_record =
        reopened.ok("faction.get", faction_selection.clone())["faction"].clone();
    faction_record["image"] = json!({
        "type":"img",
        "url":format!("assets/{}.png", "0".repeat(64))
    });
    reopened.ok(
        "faction.update",
        json!({"faction":faction_record,"expectedRevision":revision(&location_update)}),
    );
    let state = reopened.ok("campaign.inspect", json!({}));
    let history = reopened.ok("history.status", json!({}));
    let mut without_image = public_location;
    without_image["imageUrl"] = Value::Null;
    assert_eq!(
        reopened.ok(location_method, location_selection),
        without_image
    );
    let mut without_image = public_faction;
    without_image["imageUrl"] = Value::Null;
    assert_eq!(
        reopened.ok(faction_method, faction_selection),
        without_image
    );
    assert_eq!(reopened.ok("campaign.inspect", json!({})), state);
    assert_eq!(reopened.ok("history.status", json!({})), history);
    reopened.close();
}

#[test]
fn full_cross_record_authoring_journey_reopens_in_fresh_process() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("cross-record.campaign");
    let mut client = Client::new();

    let description = client.ok("system.describe", json!({}));
    assert!(description["methods"]["location.update"]["properties"]["location"].is_object());
    assert!(description["methods"]["map.create"]["properties"]["image"].is_object());
    assert!(description["methods"]["history.undo"]["properties"]["expectedRevision"].is_object());

    let mut revision = 0;
    let created = client.ok(
        "campaign.new",
        json!({"name":"Cross-record","expectedRevision":revision}),
    );
    revision = self::revision(&created);

    let region = client.ok(
        "location.create",
        json!({"name":"Northern Reach","expectedRevision":revision}),
    );
    revision = self::revision(&region);
    let region_id = region["location"]["id"].as_str().unwrap().to_owned();

    let city = client.ok(
        "location.create",
        json!({"name":"Greyhaven","parentId":region_id,"expectedRevision":revision}),
    );
    revision = self::revision(&city);
    let city_id = city["location"]["id"].as_str().unwrap().to_owned();
    let mut duplicate_city =
        client.ok("location.get", json!({"locationId":city_id}))["location"].clone();
    duplicate_city["associatedNpcs"] = json!([
        {"targetId":"npc-1","label":"Resident"},
        {"targetId":"npc-1","label":"Former resident"}
    ]);
    let before_duplicate = client.ok("campaign.inspect", json!({}));
    let duplicate_link = client.request(
        "location.update",
        json!({"location":duplicate_city,"expectedRevision":revision}),
    );
    assert_eq!(error_code(&duplicate_link), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), before_duplicate);
    let mut bad_image =
        client.ok("location.get", json!({"locationId":city_id}))["location"].clone();
    bad_image["image"] = json!({"type":"img","url":" "});
    let before_bad_image = client.ok("campaign.inspect", json!({}));
    let bad_image_response = client.request(
        "location.update",
        json!({"location":bad_image,"expectedRevision":revision}),
    );
    assert_eq!(error_code(&bad_image_response), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), before_bad_image);

    let faction = client.ok(
        "faction.create",
        json!({"name":"Harbor Wardens","expectedRevision":revision}),
    );
    revision = self::revision(&faction);
    let faction_id = faction["faction"]["id"].as_str().unwrap().to_owned();

    let scout = client.ok(
        "npc.create",
        json!({"name":"Scout","expectedRevision":revision}),
    );
    revision = self::revision(&scout);
    let scout_id = scout["npc"]["id"].as_str().unwrap().to_owned();
    let guide = client.ok(
        "npc.create",
        json!({"name":"Guide","expectedRevision":revision}),
    );
    revision = self::revision(&guide);
    let guide_id = guide["npc"]["id"].as_str().unwrap().to_owned();

    let thread = client.ok(
        "thread.create",
        json!({"title":"Missing cargo","expectedRevision":revision}),
    );
    revision = self::revision(&thread);
    let thread_id = thread["thread"]["id"].as_str().unwrap().to_owned();

    let inventory = client.ok(
        "inventory.update",
        json!({
            "inventory": {"gold": 25, "entries": [
                {"id": "rope", "name": "Rope", "kind": "item", "quantity": 2, "note": " 50 feet "},
                {"id": "ore", "name": "Iron ore", "kind": "material", "quantity": 8, "note": ""}
            ]},
            "expectedRevision": revision
        }),
    );
    revision = self::revision(&inventory);
    assert_eq!(inventory["inventory"]["entries"][0]["note"], "50 feet");

    let item = client.ok(
        "item.create",
        json!({"name":"Compass","expectedRevision":revision}),
    );
    revision = self::revision(&item);
    let item_id = item["item"]["id"].as_str().unwrap().to_owned();
    let mut item_value = item["item"].clone();
    item_value["image"] = json!({"type":"img","url":"data:image/png;base64,aXRlbQ=="});
    item_value["description"] = json!("Points north.");
    item_value["gmNotes"] = json!("A private note.");
    item_value["values"] = json!({
        "tier": "c", "weight": 2.5, "attune": true, "inscription": "To the harbor"
    });
    let item_updated = client.ok(
        "item.update",
        json!({
            "item": item_value,
            "newFields": [
                {"id":"tier","label":"Tier","kind":"choice","options":[
                    {"id":"c","label":"C"},{"id":"b","label":"B"}]},
                {"id":"weight","label":"Weight","kind":"number","options":[]},
                {"id":"attune","label":"Attunement","kind":"checkbox","options":[]},
                {"id":"inscription","label":"Inscription","kind":"text","options":[]}
            ],
            "expectedRevision": revision
        }),
    );
    revision = self::revision(&item_updated);

    let map_a = client.ok(
        "map.create",
        json!({
            "name":"City map", "kind":"City",
            "image":{"type":"img","url":"data:image/png;base64,bWFwLWE="},
            "width":1400, "height":900,
            "locationIds":[region_id, city_id],
            "pins":[{"id":"","x":0.56,"y":0.65,"locationId":city_id,"label":" Harbor ","destinationMapId":null}],
            "party":{"x":0.2,"y":0.8},
            "expectedRevision": revision
        }),
    );
    revision = self::revision(&map_a);
    let map_a_id = map_a["map"]["id"].as_str().unwrap().to_owned();
    let pin_id = map_a["map"]["pins"][0]["id"].as_str().unwrap();
    assert!(!pin_id.is_empty(), "empty pin IDs are generated");
    assert_eq!(map_a["map"]["pins"][0]["label"], "Harbor");

    let map_b = client.ok(
        "map.create",
        json!({
            "name":"Inn map", "kind":"Building",
            "image":{"type":"img","url":"data:image/png;base64,bWFwLWI="},
            "width":800, "height":600,
            "locationIds":[city_id],
            "pins":[{"id":"inn-pin","x":0.3,"y":0.7,"locationId":city_id,
                "label":"","destinationMapId":map_a_id}],
            "party":null,
            "expectedRevision": revision
        }),
    );
    revision = self::revision(&map_b);
    let map_b_id = map_b["map"]["id"].as_str().unwrap().to_owned();
    let mut map_b_value = map_b["map"].clone();
    map_b_value["name"] = json!("Inn map (updated)");
    map_b_value["party"] = json!({"x":0.4,"y":0.6});
    let map_b_updated = client.ok(
        "map.update",
        json!({"map":map_b_value,"expectedRevision":revision}),
    );
    revision = self::revision(&map_b_updated);
    assert_eq!(map_b_updated["map"]["name"], "Inn map (updated)");
    assert_eq!(map_b_updated["map"]["party"], json!({"x":0.4,"y":0.6}));

    let npc_updated = client.ok(
        "npc.update",
        json!({
            "npcId": scout_id,
            "name": " Scout ",
            "notes": [
                {"type":"p","children":[{"text":"Private","bold":true}]},
                {"type":"img","url":"data:image/png;base64,bm90ZQ==","children":[{"text":""}]},
                {"type":"custom-block","value":{"keep":true},"children":[{"text":"Unknown node"}]}
            ],
            "presentation": {
                "banner":{"type":"img","url":"data:image/png;base64,YmFubmVy"},
                "portrait":{"type":"img","url":"data:image/png;base64,cG9ydHJhaXQ="},
                "playerDescription":"A patient scout.",
                "relationships":[{"targetId":guide_id,"label":"Ally"}],
                "locations":[{"targetId":city_id,"label":"Home"}],
                "factions":[{"targetId":faction_id,"label":"Member"}],
                "gmReference": gm_reference(),
                "statblock":{
                    "fieldSetId":"dnd-5.5e","fieldSetVersion":1,
                    "tokenImage":{"type":"img","url":"data:image/webp;base64,dG9rZW4="},
                    "data":{"armorClass":15,"actions":[{"name":"Track","description":"Follow a trail."}]}
                }
            },
            "expectedRevision": revision
        }),
    );
    revision = self::revision(&npc_updated);
    assert_eq!(npc_updated["npc"]["name"], "Scout");
    assert_eq!(npc_updated["npc"]["notes"][2]["type"], "custom-block");
    assert_eq!(
        npc_updated["npc"]["presentation"]["playerDescription"],
        "A patient scout."
    );
    assert_eq!(
        npc_updated["npc"]["presentation"]["statblock"]["data"]["armorClass"],
        15
    );
    assert_eq!(
        npc_updated["history"]["npc"]["presentation"]["gmReference"]["secrets"],
        "Saw a pale lantern."
    );

    let thread_before = client.ok("thread.get", json!({"threadId":thread_id}))["thread"].clone();
    let mut thread_value = thread_before;
    thread_value["title"] = json!("The Missing Morrow");
    thread_value["status"] = json!("active");
    thread_value["playerReminder"] = json!("The Morrow vanished with a guild shipment.");
    thread_value["origin"] = json!("A request from the dockworkers' guild.");
    thread_value["sourceLabel"] = json!("Rumor");
    thread_value["currentSituation"] = json!([
        {"type":"p","children":[{"text":"The ledger points to the harbor."}]},
        {"type":"img","url":"data:image/png;base64,dGhyZWFk","caption":[{"text":"A clue"}],"children":[{"text":""}]}
    ]);
    thread_value["gmPossibilities"] = json!([
        {"type":"p","children":[{"text":"The guild sends a negotiator."}]}
    ]);
    thread_value["people"] = json!([{"targetId":scout_id,"label":"Witness"}]);
    thread_value["locations"] = json!([{"targetId":city_id,"label":"Last seen"}]);
    thread_value["factions"] = json!([{"targetId":faction_id,"label":"Involved"}]);
    let thread_updated = client.ok(
        "thread.update",
        json!({"thread":thread_value,"expectedRevision":revision}),
    );
    revision = self::revision(&thread_updated);

    let mut city_value =
        client.ok("location.get", json!({"locationId":city_id}))["location"].clone();
    city_value["locationType"] = json!("City");
    city_value["tags"] = json!(["Harbor", "Northern Reach"]);
    // Knowledge is independently authored, not part of the dossier update.
    city_value["publicDescription"] = json!("A harbor city.");
    city_value["gmNotes"] = json!("The old city was built over a drowned shrine.");
    city_value["gmReference"] = json!({
        "atmosphere":"Salt and bells","background":"Old harbor","currentSituation":"A festival",
        "secrets":"A drowned shrine"
    });
    city_value["banner"] = json!({"type":"img","url":"data:image/png;base64,Y2l0eS1iYW5uZXI="});
    city_value["image"] = json!({"type":"img","url":"data:image/png;base64,Y2l0eS1zY2VuZQ=="});
    city_value["associatedNpcs"] = json!([{"targetId":scout_id,"label":"Resident"}]);
    city_value["associatedFactions"] = json!([{"targetId":faction_id,"label":"Patrols"}]);
    let city_updated = client.ok(
        "location.update",
        json!({"location":city_value,"expectedRevision":revision}),
    );
    revision = self::revision(&city_updated);
    revision = self::revision(&client.ok("knowledge.set",json!({"target":{"kind":"location","id":city_id},"state":"known","expectedRevision":revision})));

    let mut faction_value =
        client.ok("faction.get", json!({"factionId":faction_id}))["faction"].clone();
    faction_value["description"] = json!("Protectors of the harbor.");
    faction_value["gmNotes"] = json!("Suspects a replaced cargo tally.");
    faction_value["image"] = json!({"type":"img","url":"data:image/png;base64,ZmFjdGlvbg=="});
    let faction_updated = client.ok(
        "faction.update",
        json!({"faction":faction_value,"expectedRevision":revision}),
    );
    revision = self::revision(&faction_updated);

    let deleted = client.ok(
        "record.deletePermanent", json!({"target":{"kind":"map","id":map_a_id},"expectedRevision":revision,"confirmation":{"target":{"kind":"map","id":map_a_id},"confirmed":true}}),
    );
    revision = self::revision(&deleted);
    let map_b_after_delete = client.ok("map.get", json!({"mapId":map_b_id}));
    assert_eq!(
        map_b_after_delete["map"]["pins"][0]["destinationMapId"],
        Value::Null
    );
    let undone = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undone);
    assert_eq!(undone["label"], "Delete map");
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_b_id}))["map"]["pins"][0]["destinationMapId"],
        map_a_id
    );
    let redone = client.ok("history.redo", json!({"expectedRevision":revision}));
    revision = self::revision(&redone);
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_b_id}))["map"]["pins"][0]["destinationMapId"],
        Value::Null
    );
    let undone_again = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undone_again);

    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision}),
    );
    assert_eq!(saved["dirty"], false);
    let saved_campaign = saved["campaign"].clone();
    let assets = std::fs::read_dir(path.join("assets")).unwrap().count();
    assert!(assets >= 10, "expected hashed assets, found {assets}");
    for entry in std::fs::read_dir(path.join("assets")).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        let (hash, extension) = name.split_once('.').unwrap();
        assert_eq!(hash.len(), 64, "asset {name} must be content-hashed");
        assert!(!extension.is_empty());
    }
    client.close();

    let mut reopened = Client::new();
    let loaded = reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    let reopen_revision = self::revision(&loaded);
    assert_eq!(loaded["campaign"], saved_campaign);
    assert_eq!(loaded["dirty"], false);
    assert_eq!(loaded["campaign"]["locations"].as_array().unwrap().len(), 2);
    assert_eq!(loaded["campaign"]["npcs"].as_array().unwrap().len(), 2);
    assert_eq!(loaded["campaign"]["threads"].as_array().unwrap().len(), 1);
    assert_eq!(loaded["campaign"]["items"].as_array().unwrap().len(), 1);
    assert_eq!(loaded["campaign"]["items"][0]["id"], item_id);
    assert_eq!(
        loaded["campaign"]["itemFields"].as_array().unwrap().len(),
        4
    );
    assert_eq!(loaded["campaign"]["maps"].as_array().unwrap().len(), 2);
    assert_eq!(loaded["campaign"]["inventory"]["gold"], 25);
    let loaded_scout = &loaded["campaign"]["npcs"][0];
    assert_eq!(
        loaded_scout["presentation"]["playerDescription"],
        "A patient scout."
    );
    assert_eq!(
        loaded_scout["presentation"]["relationships"][0]["targetId"],
        guide_id
    );
    assert_eq!(
        loaded_scout["presentation"]["locations"][0]["targetId"],
        city_id
    );
    assert_eq!(
        loaded_scout["presentation"]["factions"][0]["targetId"],
        faction_id
    );
    assert_eq!(
        loaded_scout["presentation"]["banner"]["url"],
        "data:image/png;base64,YmFubmVy"
    );
    assert_eq!(
        loaded_scout["presentation"]["statblock"]["tokenImage"]["url"],
        "data:image/webp;base64,dG9rZW4="
    );
    assert_eq!(loaded_scout["notes"][2]["type"], "custom-block");
    let loaded_thread = &loaded["campaign"]["threads"][0];
    assert_eq!(loaded_thread["title"], "The Missing Morrow");
    assert_eq!(loaded_thread["people"][0]["targetId"], scout_id);
    assert_eq!(
        loaded_thread["currentSituation"][1]["caption"][0]["text"],
        "A clue"
    );
    assert_eq!(
        loaded["campaign"]["items"][0]["values"],
        json!({"tier":"c","weight":2.5,"attune":true,"inscription":"To the harbor"})
    );
    let loaded_map_b = loaded["campaign"]["maps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|map| map["id"] == map_b_id)
        .unwrap();
    assert_eq!(loaded_map_b["pins"][0]["destinationMapId"], map_a_id);
    assert_eq!(loaded_map_b["name"], "Inn map (updated)");
    assert_eq!(loaded_map_b["party"], json!({"x":0.4,"y":0.6}));
    let loaded_city = loaded["campaign"]["locations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|location| location["id"] == city_id)
        .unwrap();
    assert_eq!(loaded_city["partyKnowledge"], "known");
    assert_eq!(loaded_city["associatedNpcs"][0]["targetId"], scout_id);
    assert_eq!(loaded_city["associatedFactions"][0]["targetId"], faction_id);
    assert_eq!(
        reopened.ok("history.status", json!({}))["history"]["canUndo"],
        false,
        "edit history must not survive a process restart"
    );
    let no_history = reopened.request("history.undo", json!({"expectedRevision":reopen_revision}));
    assert_eq!(error_code(&no_history), "conflict");

    // A second save with no path writes the same open package and reopens cleanly.
    let resaved = reopened.ok("campaign.save", json!({"expectedRevision":reopen_revision}));
    let resave_revision = self::revision(&resaved);
    assert_eq!(resaved["dirty"], false);
    reopened.close();

    let mut third = Client::new();
    let loaded_again = third.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(loaded_again["campaign"], resaved["campaign"]);
    assert_eq!(third.ok("campaign.inspect", json!({}))["dirty"], false);
    assert_eq!(
        third.ok("campaign.inspect", json!({}))["revision"],
        self::revision(&loaded_again)
    );
    let _ = resave_revision;
    third.close();
}

#[test]
fn rejected_actions_preserve_state_history_and_persisted_package() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("rejections.campaign");
    let mut client = Client::new();
    let mut revision = 0;
    let created = client.ok(
        "campaign.new",
        json!({"name":"Rejections","expectedRevision":revision}),
    );
    revision = self::revision(&created);

    let baseline = client.ok("campaign.inspect", json!({}));
    let history_baseline = client.ok("history.status", json!({}));
    let stale = client.request(
        "location.create",
        json!({"name":"Lost place","expectedRevision":0}),
    );
    assert_eq!(error_code(&stale), "conflict");
    assert_eq!(stale["error"]["data"]["expectedRevision"], 0);
    assert_eq!(stale["error"]["data"]["actualRevision"], revision);
    let invalid = client.request(
        "location.create",
        json!({"name":" ","expectedRevision":revision}),
    );
    assert_eq!(error_code(&invalid), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), baseline);
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["length"],
        history_baseline["history"]["length"]
    );

    let region = client.ok(
        "location.create",
        json!({"name":"Northern Reach","expectedRevision":revision}),
    );
    revision = self::revision(&region);
    let region_id = region["location"]["id"].as_str().unwrap().to_owned();
    let city = client.ok(
        "location.create",
        json!({"name":"Greyhaven","parentId":region_id,"expectedRevision":revision}),
    );
    revision = self::revision(&city);
    let city_id = city["location"]["id"].as_str().unwrap().to_owned();
    let mut region_value =
        client.ok("location.get", json!({"locationId":region_id}))["location"].clone();
    region_value["parentId"] = json!(city_id);
    let before_cycle = client.ok("campaign.inspect", json!({}));
    let cycle = client.request(
        "location.update",
        json!({"location":region_value,"expectedRevision":revision}),
    );
    assert_eq!(error_code(&cycle), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), before_cycle);

    let npc = client.ok(
        "npc.create",
        json!({"name":"Scout","expectedRevision":revision}),
    );
    revision = self::revision(&npc);
    let npc_id = npc["npc"]["id"].as_str().unwrap().to_owned();
    let mut npc_value = client.ok("npc.get", json!({"npcId":npc_id}))["npc"].clone();
    npc_value["presentation"]["relationships"] = json!([{"targetId":npc_id,"label":"Self"}]);
    let before_self_link = client.ok("campaign.inspect", json!({}));
    let history_before_self_link = client.ok("history.status", json!({}));
    let self_link = client.request(
        "npc.update",
        json!({"npcId":npc_id,"presentation":npc_value["presentation"].clone(),"expectedRevision":revision}),
    );
    assert_eq!(error_code(&self_link), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), before_self_link);
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["length"],
        history_before_self_link["history"]["length"]
    );

    let mut bad_notes = client.ok("npc.get", json!({"npcId":npc_id}))["npc"].clone();
    bad_notes["notes"] = json!([{"type":"img","url":" ","children":[{"text":""}]}]);
    let bad_note_image = client.request(
        "npc.update",
        json!({"npcId":npc_id,"notes":bad_notes["notes"].clone(),"expectedRevision":revision}),
    );
    assert_eq!(error_code(&bad_note_image), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), before_self_link);
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["length"],
        history_before_self_link["history"]["length"]
    );

    let bad_inventory = client.request(
        "inventory.update",
        json!({
            "inventory":{"gold":1,"entries":[{"id":"rope","name":"Rope","kind":"item","quantity":0,"note":""}]},
            "expectedRevision": revision
        }),
    );
    assert_eq!(error_code(&bad_inventory), "validation");

    let item = client.ok(
        "item.create",
        json!({"name":"Compass","expectedRevision":revision}),
    );
    revision = self::revision(&item);
    let item_id = item["item"]["id"].as_str().unwrap().to_owned();
    let mut item_value = item["item"].clone();
    item_value["values"] = json!({"unknown":"value"});
    let bad_item = client.request(
        "item.update",
        json!({"item":item_value,"newFields":[],"expectedRevision":revision}),
    );
    assert_eq!(error_code(&bad_item), "validation");
    assert_eq!(
        client.ok("item.get", json!({"itemId":item_id}))["item"]["name"],
        "Compass"
    );

    let bad_map = client.request(
        "map.create",
        json!({
            "name":"Bad map","kind":"City",
            "image":{"type":"img","url":"data:image/png;base64,bWFw"},
            "width":100,"height":100,
            "pins":[{"id":"pin","x":1.5,"y":0.5,"locationId":city_id,"label":"","destinationMapId":null}],
            "expectedRevision": revision
        }),
    );
    assert_eq!(error_code(&bad_map), "validation");

    let before_save = client.ok("campaign.inspect", json!({}));
    let blocked = folder.path().join("blocked.campaign");
    std::fs::create_dir(&blocked).unwrap();
    let failed_save = client.request(
        "campaign.save",
        json!({"path":blocked,"expectedRevision":revision}),
    );
    assert_eq!(error_code(&failed_save), "storage");
    assert_eq!(client.ok("campaign.inspect", json!({})), before_save);
    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision}),
    );
    revision = self::revision(&saved);
    assert_eq!(saved["dirty"], false);
    assert!(
        blocked.is_dir(),
        "the failed destination is not silently removed"
    );

    // Dirty switch protection, including preserving all state.
    let extra = client.ok(
        "location.create",
        json!({"name":"Harbor","expectedRevision":revision}),
    );
    revision = self::revision(&extra);
    let dirty = client.ok("campaign.inspect", json!({}));
    let dirty_switch = client.request(
        "campaign.new",
        json!({"name":"Should not replace","expectedRevision":revision}),
    );
    assert_eq!(error_code(&dirty_switch), "unsaved_changes");
    assert_eq!(client.ok("campaign.inspect", json!({})), dirty);

    // A future database version is rejected without replacing the active campaign.
    let future = folder.path().join("future.campaign");
    std::fs::create_dir(&future).unwrap();
    let db_path = future.join("campaign.sqlite");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let database = turso::Builder::new_local(db_path.to_str().unwrap())
            .build()
            .await
            .unwrap();
        let connection = database.connect().unwrap();
        connection
            .execute("PRAGMA user_version = 999", ())
            .await
            .unwrap();
    });
    let future_open = client.request(
        "campaign.open",
        json!({"path":future,"expectedRevision":revision,"discardChanges":true}),
    );
    assert_eq!(error_code(&future_open), "storage");
    assert_eq!(client.ok("campaign.inspect", json!({})), dirty);

    // Explicit discard allows the switch.
    let switched = client.ok(
        "campaign.new",
        json!({"name":"After discard","expectedRevision":revision,"discardChanges":true}),
    );
    assert_eq!(self::revision(&switched), revision + 1);
    assert_eq!(switched["campaign"]["name"], "After discard");
    assert_eq!(switched["campaign"]["locations"], json!([]));
    client.close();
}

#[test]
fn campaign_history_covers_creation_updates_deletion_and_noop_without_restart() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("history.campaign");
    let mut client = Client::new();
    let mut revision = 0;
    let created = client.ok(
        "campaign.new",
        json!({"name":"History","expectedRevision":revision}),
    );
    revision = self::revision(&created);

    let location = client.ok(
        "location.create",
        json!({"name":"Village","expectedRevision":revision}),
    );
    revision = self::revision(&location);
    let location_id = location["location"]["id"].as_str().unwrap().to_owned();
    let item = client.ok(
        "item.create",
        json!({"name":"Rope","expectedRevision":revision}),
    );
    revision = self::revision(&item);
    let item_id = item["item"]["id"].as_str().unwrap().to_owned();
    let thread = client.ok(
        "thread.create",
        json!({"title":"A rumor","expectedRevision":revision}),
    );
    revision = self::revision(&thread);

    let status = client.ok("history.status", json!({}));
    assert_eq!(status["history"]["length"], 3);
    assert_eq!(status["history"]["canUndo"], true);

    let undo_thread = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undo_thread);
    assert_eq!(undo_thread["label"], "Create story thread");
    assert_eq!(
        client.request("thread.get", json!({"threadId":thread["thread"]["id"]}))["error"]["data"]
            ["code"],
        "not_found"
    );
    let undo_item = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undo_item);
    assert_eq!(undo_item["label"], "Create item");
    let undo_location = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undo_location);
    assert_eq!(undo_location["label"], "Create location");
    let empty = client.ok("history.status", json!({}));
    assert_eq!(empty["history"]["canUndo"], false);
    assert_eq!(empty["history"]["canRedo"], true);
    assert_eq!(empty["history"]["redoLabel"], "Create location");

    for _ in 0..3 {
        let redone = client.ok("history.redo", json!({"expectedRevision":revision}));
        revision = self::revision(&redone);
    }
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["canRedo"],
        false
    );
    assert_eq!(
        client.ok("location.get", json!({"locationId":location_id}))["location"]["name"],
        "Village"
    );

    let mut location_value =
        client.ok("location.get", json!({"locationId":location_id}))["location"].clone();
    let noop = client.ok(
        "location.update",
        json!({"location":location_value.clone(),"expectedRevision":revision}),
    );
    assert_eq!(self::revision(&noop), revision);
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["length"],
        3,
        "a no-op update must not add history"
    );
    location_value["publicDescription"] = json!("A quiet village.");
    let updated = client.ok(
        "location.update",
        json!({"location":location_value,"expectedRevision":revision}),
    );
    revision = self::revision(&updated);
    assert_eq!(updated["location"]["publicDescription"], "A quiet village.");
    let undo_update = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undo_update);
    assert_eq!(undo_update["label"], "Edit location");
    assert_eq!(
        client.ok("location.get", json!({"locationId":location_id}))["location"]
            ["publicDescription"],
        ""
    );
    let redo_update = client.ok("history.redo", json!({"expectedRevision":revision}));
    revision = self::revision(&redo_update);
    assert_eq!(
        client.ok("location.get", json!({"locationId":location_id}))["location"]
            ["publicDescription"],
        "A quiet village."
    );

    let deleted = client.ok(
        "record.deletePermanent", json!({"target":{"kind":"item","id":item_id},"expectedRevision":revision,"confirmation":{"target":{"kind":"item","id":item_id},"confirmed":true}}),
    );
    revision = self::revision(&deleted);
    assert_eq!(
        client.request("item.get", json!({"itemId":item_id}))["error"]["data"]["code"],
        "not_found"
    );
    let undo_delete = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undo_delete);
    assert_eq!(undo_delete["label"], "Delete item");
    assert_eq!(
        client.ok("item.get", json!({"itemId":item_id}))["item"]["name"],
        "Rope"
    );
    let redo_delete = client.ok("history.redo", json!({"expectedRevision":revision}));
    revision = self::revision(&redo_delete);
    let undo_delete_again = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undo_delete_again);

    // A new edit after undo truncates the redo branch.
    let undone = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undone);
    let mut location_value =
        client.ok("location.get", json!({"locationId":location_id}))["location"].clone();
    location_value["publicDescription"] = json!("Changed after undo.");
    let new_edit = client.ok(
        "location.update",
        json!({"location":location_value,"expectedRevision":revision}),
    );
    revision = self::revision(&new_edit);
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["canRedo"],
        false
    );
    let stale_redo = client.request("history.redo", json!({"expectedRevision":revision}));
    assert_eq!(error_code(&stale_redo), "conflict");

    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision}),
    );
    revision = self::revision(&saved);
    client.close();

    let mut reopened = Client::new();
    let loaded = reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    let loaded_revision = self::revision(&loaded);
    assert_eq!(
        reopened.ok("history.status", json!({}))["history"]["canUndo"],
        false
    );
    assert_eq!(
        reopened.ok("history.status", json!({}))["history"]["canRedo"],
        false
    );
    let undo_without_history =
        reopened.request("history.undo", json!({"expectedRevision":loaded_revision}));
    assert_eq!(error_code(&undo_without_history), "conflict");
    assert_eq!(
        reopened.ok("location.get", json!({"locationId":location_id}))["location"]
            ["publicDescription"],
        "Changed after undo."
    );
    reopened.close();
    let _ = revision;
}

#[test]
fn asset_import_and_corrupt_or_missing_assets_keep_active_campaign() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("assets.campaign");
    let mut client = Client::new();
    let mut revision = 0;
    let created = client.ok(
        "campaign.new",
        json!({"name":"Assets","expectedRevision":revision}),
    );
    revision = self::revision(&created);

    let before_save = client.request(
        "asset.import",
        json!({"data":"data:image/png;base64,aW1hZ2U="}),
    );
    assert_eq!(error_code(&before_save), "no_storage");
    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision}),
    );
    revision = self::revision(&saved);

    let invalid_import =
        client.request("asset.import", json!({"data":"data:image/png;base64,!!!"}));
    assert_eq!(error_code(&invalid_import), "storage");
    let unsupported_import = client.request(
        "asset.import",
        json!({"data":"data:image/svg+xml;base64,PHN2Zy8+"}),
    );
    assert_eq!(error_code(&unsupported_import), "validation");
    assert_eq!(
        client.ok("campaign.inspect", json!({}))["dirty"],
        false,
        "a failed import is not a campaign edit"
    );
    let imported = client.ok(
        "asset.import",
        json!({"data":"data:image/png;base64,aW1hZ2U="}),
    );
    assert_eq!(self::revision(&imported), revision);
    let url = imported["url"].as_str().unwrap().to_owned();
    assert!(url.starts_with("assets/") && url.ends_with(".png"));
    assert!(path.join(&url).is_file());
    assert_eq!(
        client.ok("campaign.inspect", json!({}))["dirty"],
        false,
        "importing an asset is preparation, not a campaign edit"
    );

    let location = client.ok(
        "location.create",
        json!({"name":"Village","expectedRevision":revision}),
    );
    revision = self::revision(&location);
    let location_id = location["location"]["id"].as_str().unwrap().to_owned();
    let mut location_value =
        client.ok("location.get", json!({"locationId":location_id}))["location"].clone();
    location_value["image"] = json!({"type":"img","url":url});
    let updated = client.ok(
        "location.update",
        json!({"location":location_value,"expectedRevision":revision}),
    );
    revision = self::revision(&updated);
    let saved = client.ok("campaign.save", json!({"expectedRevision":revision}));
    revision = self::revision(&saved);
    client.close();

    let bytes = std::fs::read(path.join(&url)).unwrap();
    std::fs::write(path.join(&url), b"corrupt").unwrap();
    let mut observer = Client::new();
    let active = observer.ok(
        "campaign.new",
        json!({"name":"Keep me","expectedRevision":0}),
    );
    let active_revision = self::revision(&active);
    let corrupt = observer.request(
        "campaign.open",
        json!({"path":path,"expectedRevision":active_revision,"discardChanges":true}),
    );
    assert_eq!(error_code(&corrupt), "storage");
    assert_eq!(observer.ok("campaign.inspect", json!({})), active);
    std::fs::write(path.join(&url), &bytes).unwrap();
    let reopened = observer.ok(
        "campaign.open",
        json!({"path":path,"expectedRevision":active_revision,"discardChanges":true}),
    );
    let reopened_revision = self::revision(&reopened);
    assert_eq!(
        reopened["campaign"]["locations"][0]["image"]["url"],
        format!("data:image/png;base64,{}", "aW1hZ2U=")
    );
    observer.ok("campaign.new", json!({"name":"Second observer","expectedRevision":reopened_revision,"discardChanges":false}));
    std::fs::remove_file(path.join(&url)).unwrap();
    let missing = observer.request(
        "campaign.open",
        json!({"path":path,"expectedRevision":reopened_revision + 1,"discardChanges":true}),
    );
    assert_eq!(error_code(&missing), "storage");
    std::fs::write(path.join(&url), &bytes).unwrap();
    let reopened_again = observer.ok(
        "campaign.open",
        json!({"path":path,"expectedRevision":reopened_revision + 1,"discardChanges":true}),
    );
    assert_eq!(self::revision(&reopened_again), reopened_revision + 2);
    observer.close();
    let _ = revision;
}

#[test]
fn item_fields_and_inventory_history_restore_compound_values() {
    let mut client = Client::new();
    let mut revision = 0;
    let created = client.ok(
        "campaign.new",
        json!({"name":"Field history","expectedRevision":revision}),
    );
    revision = self::revision(&created);
    let item = client.ok(
        "item.create",
        json!({"name":"Compass","expectedRevision":revision}),
    );
    revision = self::revision(&item);
    let item_id = item["item"]["id"].as_str().unwrap().to_owned();
    let mut item_value = item["item"].clone();
    item_value["values"] = json!({"tier":"c"});
    let fields = json!([{"id":"tier","label":"Tier","kind":"choice","options":[
        {"id":"c","label":"C"},{"id":"b","label":"B"}]}]);
    let updated = client.ok(
        "item.update",
        json!({"item":item_value,"newFields":fields,"expectedRevision":revision}),
    );
    revision = self::revision(&updated);
    assert_eq!(updated["itemFields"].as_array().unwrap().len(), 1);
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["length"],
        2
    );

    let undone = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undone);
    assert_eq!(undone["label"], "Edit item");
    let after_undo = client.ok("item.get", json!({"itemId":item_id}));
    assert_eq!(after_undo["item"]["values"], json!({}));
    assert_eq!(
        client.ok("item.list", json!({}))["itemFields"],
        json!([]),
        "undo restores field definitions and values together"
    );
    let redone = client.ok("history.redo", json!({"expectedRevision":revision}));
    revision = self::revision(&redone);
    assert_eq!(
        client.ok("item.get", json!({"itemId":item_id}))["item"]["values"],
        json!({"tier":"c"})
    );
    assert_eq!(
        client.ok("item.list", json!({}))["itemFields"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let redone_item = client.ok("item.get", json!({"itemId":item_id}))["item"].clone();
    let noop_item = client.ok(
        "item.update",
        json!({"item":redone_item,"newFields":[],"expectedRevision":revision}),
    );
    assert_eq!(self::revision(&noop_item), revision);
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["length"],
        2
    );

    let inventory = client.ok(
        "inventory.update",
        json!({
            "inventory":{"gold":10,"entries":[
                {"id":"rope","name":"Rope","kind":"item","quantity":2,"note":""}]},
            "expectedRevision": revision
        }),
    );
    revision = self::revision(&inventory);
    let undo_inventory = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undo_inventory);
    assert_eq!(
        client.ok("inventory.get", json!({}))["inventory"],
        json!({"gold":0,"entries":[]})
    );
    let redo_inventory = client.ok("history.redo", json!({"expectedRevision":revision}));
    let revision_after_redo = self::revision(&redo_inventory);
    assert_eq!(
        client.ok("inventory.get", json!({}))["inventory"]["gold"],
        10
    );
    let redone_inventory = client.ok("inventory.get", json!({}))["inventory"].clone();
    let noop_inventory = client.ok(
        "inventory.update",
        json!({"inventory":redone_inventory,"expectedRevision":revision_after_redo}),
    );
    assert_eq!(self::revision(&noop_inventory), revision_after_redo);
    client.close();
}

fn assert_rejected(client: &mut Client, method: &str, params: Value, expected_code: &str) {
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let response = client.request(method, params);
    assert_eq!(
        error_code(&response),
        expected_code,
        "{method} returned {response}"
    );
    assert_eq!(
        client.ok("campaign.inspect", json!({})),
        before,
        "{method} changed campaign state"
    );
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["length"],
        history["history"]["length"],
        "{method} changed edit history"
    );
}

#[test]
fn validation_rejections_preserve_state_and_history() {
    let folder = tempfile::tempdir().unwrap();
    let mut client = Client::new();
    let mut revision = 0;
    let created = client.ok(
        "campaign.new",
        json!({"name":"Validation","expectedRevision":revision}),
    );
    revision = self::revision(&created);

    for (method, params) in [
        (
            "location.create",
            json!({"name":" ","expectedRevision":revision}),
        ),
        (
            "location.create",
            json!({"name":"Orphan","parentId":"missing","expectedRevision":revision}),
        ),
        (
            "faction.create",
            json!({"name":" ","expectedRevision":revision}),
        ),
        (
            "item.create",
            json!({"name":" ","expectedRevision":revision}),
        ),
        (
            "thread.create",
            json!({"title":" ","expectedRevision":revision}),
        ),
        (
            "npc.create",
            json!({"name":" ","expectedRevision":revision}),
        ),
        (
            "map.create",
            json!({
                "name":" ","kind":"City",
                "image":{"type":"img","url":"data:image/png;base64,bWFw"},
                "width":100,"height":100,
                "expectedRevision":revision
            }),
        ),
        (
            "map.create",
            json!({
                "name":"Bad kind","kind":"Village",
                "image":{"type":"img","url":"data:image/png;base64,bWFw"},
                "width":100,"height":100,
                "expectedRevision":revision
            }),
        ),
    ] {
        assert_rejected(&mut client, method, params, "validation");
    }

    let location = client.ok(
        "location.create",
        json!({"name":"Village","expectedRevision":revision}),
    );
    revision = self::revision(&location);
    let location_id = location["location"]["id"].as_str().unwrap().to_owned();
    let faction = client.ok(
        "faction.create",
        json!({"name":"Wardens","expectedRevision":revision}),
    );
    revision = self::revision(&faction);
    let faction_id = faction["faction"]["id"].as_str().unwrap().to_owned();
    let item = client.ok(
        "item.create",
        json!({"name":"Rope","expectedRevision":revision}),
    );
    revision = self::revision(&item);
    let item_id = item["item"]["id"].as_str().unwrap().to_owned();
    let thread = client.ok(
        "thread.create",
        json!({"title":"A rumor","expectedRevision":revision}),
    );
    revision = self::revision(&thread);
    let thread_id = thread["thread"]["id"].as_str().unwrap().to_owned();
    let npc = client.ok(
        "npc.create",
        json!({"name":"Scout","expectedRevision":revision}),
    );
    revision = self::revision(&npc);
    let npc_id = npc["npc"]["id"].as_str().unwrap().to_owned();
    let map = client.ok(
        "map.create",
        json!({
            "name":"City map","kind":"City",
            "image":{"type":"img","url":"data:image/png;base64,bWFw"},
            "width":100,"height":100,
            "pins":[{"id":"pin-1","x":0.5,"y":0.5,"locationId":location_id,
                "label":"","destinationMapId":null}],
            "expectedRevision": revision
        }),
    );
    revision = self::revision(&map);
    let map_id = map["map"]["id"].as_str().unwrap().to_owned();

    let mut faction_value =
        client.ok("faction.get", json!({"factionId":faction_id}))["faction"].clone();
    faction_value["name"] = json!(" ");
    assert_rejected(
        &mut client,
        "faction.update",
        json!({"faction":faction_value,"expectedRevision":revision}),
        "validation",
    );

    let item_value = client.ok("item.get", json!({"itemId":item_id}))["item"].clone();
    let duplicate_fields = json!([
        {"id":"tier","label":"Tier","kind":"choice","options":[{"id":"c","label":"C"}]},
        {"id":"tier","label":"Tier again","kind":"text","options":[]}
    ]);
    assert_rejected(
        &mut client,
        "item.update",
        json!({"item":item_value.clone(),"newFields":duplicate_fields,"expectedRevision":revision}),
        "validation",
    );
    let bad_choices = json!([
        {"id":"tier","label":"Tier","kind":"choice","options":[
            {"id":"c","label":"C"},{"id":"b","label":"c"}]}
    ]);
    assert_rejected(
        &mut client,
        "item.update",
        json!({"item":item_value,"newFields":bad_choices,"expectedRevision":revision}),
        "validation",
    );

    let mut thread_value = client.ok("thread.get", json!({"threadId":thread_id}))["thread"].clone();
    thread_value["status"] = json!("unknown");
    assert_rejected(
        &mut client,
        "thread.update",
        json!({"thread":thread_value.clone(),"expectedRevision":revision}),
        "validation",
    );
    thread_value["status"] = json!("active");
    thread_value["people"] = json!([
        {"targetId":npc_id,"label":"Witness"},
        {"targetId":npc_id,"label":"Again"}
    ]);
    assert_rejected(
        &mut client,
        "thread.update",
        json!({"thread":thread_value,"expectedRevision":revision}),
        "validation",
    );

    let mut map_value = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    map_value["pins"][0]["destinationMapId"] = json!("missing-map");
    assert_rejected(
        &mut client,
        "map.update",
        json!({"map":map_value.clone(),"expectedRevision":revision}),
        "validation",
    );
    map_value["pins"][0]["destinationMapId"] = Value::Null;
    map_value["pins"][0]["x"] = json!(1.5);
    assert_rejected(
        &mut client,
        "map.update",
        json!({"map":map_value,"expectedRevision":revision}),
        "validation",
    );

    let mut npc_value = client.ok("npc.get", json!({"npcId":npc_id}))["npc"].clone();
    npc_value["presentation"]["relationships"] = json!([
        {"targetId":"npc-2","label":"Ally"},
        {"targetId":"npc-2","label":"Friend"}
    ]);
    assert_rejected(
        &mut client,
        "npc.update",
        json!({"npcId":npc_id,"presentation":npc_value.clone()["presentation"],"expectedRevision":revision}),
        "validation",
    );
    npc_value["presentation"]["relationships"] = json!([]);
    npc_value["notes"] = json!([]);
    assert_rejected(
        &mut client,
        "npc.update",
        json!({"npcId":npc_id,"notes":npc_value["notes"],"expectedRevision":revision}),
        "validation",
    );

    let mut location_value =
        client.ok("location.get", json!({"locationId":location_id}))["location"].clone();
    location_value["associatedFactions"] = json!([
        {"targetId":faction_id,"label":"Patrols"},
        {"targetId":faction_id,"label":"Again"}
    ]);
    assert_rejected(
        &mut client,
        "location.update",
        json!({"location":location_value,"expectedRevision":revision}),
        "validation",
    );

    assert_rejected(
        &mut client,
        "inventory.update",
        json!({
            "inventory":{"gold":0,"entries":[
                {"id":"rope","name":"Rope","kind":"unknown","quantity":1,"note":""}]},
            "expectedRevision": revision
        }),
        "validation",
    );
    assert_rejected(
        &mut client,
        "record.deletePermanent",
        json!({"target":{"kind":"item","id":"missing"},"expectedRevision":revision,"confirmation":{"target":{"kind":"item","id":"missing"},"confirmed":true}}),
        "not_found",
    );
    assert_rejected(
        &mut client,
        "record.deletePermanent",
        json!({"target":{"kind":"map","id":"missing"},"expectedRevision":revision,"confirmation":{"target":{"kind":"map","id":"missing"},"confirmed":true}}),
        "not_found",
    );

    // Save Copy is explicitly rejected while the package is open.
    let path = folder.path().join("validation.campaign");
    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision}),
    );
    revision = self::revision(&saved);
    let other = folder.path().join("other.campaign");
    std::fs::create_dir(&other).unwrap();
    assert_rejected(
        &mut client,
        "campaign.save",
        json!({"path":other,"expectedRevision":revision}),
        "validation",
    );
    client.close();
}

#[test]
fn npc_creation_is_undoable_through_the_compatibility_endpoint() {
    let mut client = Client::new();
    let created = client.ok(
        "campaign.new",
        json!({"name":"NPC creation","expectedRevision":0}),
    );
    let revision = self::revision(&created);
    let npc = client.ok(
        "npc.create",
        json!({"name":"Scout","expectedRevision":revision}),
    );
    let mut revision = self::revision(&npc);
    let npc_id = npc["npc"]["id"].as_str().unwrap().to_owned();
    let undone = client.ok(
        "npc.undo",
        json!({"npcId":npc_id,"expectedRevision":revision}),
    );
    revision = self::revision(&undone);
    assert_eq!(undone["npc"], Value::Null);
    assert_eq!(undone["label"], "Create NPC");
    assert_eq!(
        client.ok("npc.list", json!({}))["npcs"],
        json!([]),
        "undoing creation removes the record"
    );
    let redone = client.ok(
        "npc.redo",
        json!({"npcId":npc_id,"expectedRevision":revision}),
    );
    assert_eq!(redone["npc"]["name"], "Scout");
    assert_eq!(client.ok("npc.list", json!({}))["npcs"][0]["name"], "Scout");
    client.close();
}

#[test]
fn session_creation_and_update_share_normalization_and_noop_behavior() {
    let mut client = Client::new();
    client.ok(
        "campaign.new",
        json!({"name":"Session normalization","expectedRevision":0}),
    );
    let npc = client.ok("npc.create", json!({"name":"Niya","expectedRevision":1}));
    let npc_id = npc["npc"]["id"].as_str().unwrap();
    let created = client.ok(
        "session.create",
        json!({
            "title":"  The Low Tide  ",
            "date":"  2026-11-14  ",
            "beats":[{
                "id":"beat-1","title":"  Meet Niya  ","status":"planned",
                "notes":[{"type":"p","children":[{"text":"  Preserve note whitespace  "}]}]
            }],
            "links":[{"kind":"npc","targetId":npc_id,"label":"  Contact  "}],
            "expectedRevision":2
        }),
    );
    assert_eq!(created["session"]["title"], "The Low Tide");
    assert_eq!(created["session"]["date"], "2026-11-14");
    assert_eq!(created["session"]["beats"][0]["title"], "Meet Niya");
    assert_eq!(created["session"]["links"][0]["targetId"], npc_id);
    assert_eq!(created["session"]["links"][0]["label"], "  Contact  ");
    assert_eq!(
        created["session"]["beats"][0]["notes"][0]["children"][0]["text"],
        "  Preserve note whitespace  "
    );
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));

    // Sending the accepted record back unchanged must not add another edit.
    let unchanged = client.ok(
        "session.update",
        json!({"session":created["session"],"expectedRevision":3}),
    );
    assert_eq!(unchanged, created);
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);

    let mut padded = created["session"].clone();
    padded["title"] = json!("  The Low Tide  ");
    padded["date"] = json!("  2026-11-14  ");
    padded["beats"][0]["title"] = json!("  Meet Niya  ");
    padded["links"][0]["label"] = json!("  Contact  ");
    let normalized = client.ok(
        "session.update",
        json!({"session":padded,"expectedRevision":3}),
    );
    assert_eq!(normalized, created);
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);

    // Identity is exact, not normalized to a different record. A padded
    // spelling of this generated ID is an unavailable new target.
    let mut altered = created["session"].clone();
    altered["links"][0]["targetId"] = json!(format!(" {npc_id} "));
    for (method, params) in [
        (
            "session.create",
            json!({"title":"Unknown exact ID","links":altered["links"],"expectedRevision":3}),
        ),
        (
            "session.update",
            json!({"session":altered,"expectedRevision":3}),
        ),
    ] {
        assert_eq!(error_code(&client.request(method, params)), "not_found");
    }
    let links = json!([
        {"kind":"npc","targetId":npc_id,"label":"First"},
        {"kind":"npc","targetId":npc_id,"label":"Second"}
    ]);
    let rejected_create = client.request(
        "session.create",
        json!({"title":"Duplicate exact links","links":links,"expectedRevision":3}),
    );
    assert_eq!(error_code(&rejected_create), "validation");
    let mut duplicate = created["session"].clone();
    duplicate["links"] = links;
    assert_eq!(
        error_code(&client.request(
            "session.update",
            json!({"session":duplicate,"expectedRevision":3})
        )),
        "validation"
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);
    client.close();
}

#[test]
fn session_preparation_and_review_persist_through_the_cli() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("sessions.campaign");
    let mut client = Client::new();

    let description = client.ok("system.describe", json!({}));
    assert!(description["methods"]["session.create"]["properties"]["expectedRevision"].is_object());
    assert!(description["queries"]
        .as_array()
        .unwrap()
        .contains(&json!("session.list")));
    assert!(description["mutations"]
        .as_array()
        .unwrap()
        .contains(&json!("session.update")));

    let created = client.ok(
        "campaign.new",
        json!({"name":"Session prep","expectedRevision":0}),
    );
    let mut revision = self::revision(&created);
    let before_invalid_create = client.ok("campaign.inspect", json!({}));
    let invalid_create = client.request(
        "session.create",
        json!({"title":" ","expectedRevision":revision}),
    );
    assert_eq!(error_code(&invalid_create), "validation");
    assert_eq!(
        client.ok("campaign.inspect", json!({})),
        before_invalid_create
    );
    let npc = client.ok(
        "npc.create",
        json!({"name":"Niya Jade","expectedRevision":revision}),
    );
    revision = self::revision(&npc);
    let npc_id = npc["npc"]["id"].as_str().unwrap().to_owned();
    let location = client.ok(
        "location.create",
        json!({"name":"Eastern Seawall","expectedRevision":revision}),
    );
    revision = self::revision(&location);
    let location_id = location["location"]["id"].as_str().unwrap().to_owned();
    let faction = client.ok(
        "faction.create",
        json!({"name":"Dockworkers' Guild","expectedRevision":revision}),
    );
    revision = self::revision(&faction);
    let faction_id = faction["faction"]["id"].as_str().unwrap().to_owned();
    let thread = client.ok(
        "thread.create",
        json!({"title":"The Missing Morrow","expectedRevision":revision}),
    );
    revision = self::revision(&thread);
    let thread_id = thread["thread"]["id"].as_str().unwrap().to_owned();
    let item = client.ok(
        "item.create",
        json!({"name":"Historical clue","expectedRevision":revision}),
    );
    revision = self::revision(&item);
    let historical_item = item["item"]["id"].clone();

    let session = client.ok(
        "session.create",
        json!({
            "title": " The Low Tide ",
            "number": 8,
            "date": " 2026-11-14 ",
            "previous": false,
            "expectedRevision": revision
        }),
    );
    revision = self::revision(&session);
    let session_id = session["session"]["id"].as_str().unwrap().to_owned();
    assert_eq!(session["session"]["title"], "The Low Tide");
    assert_eq!(session["session"]["date"], "2026-11-14");
    assert_eq!(session["session"]["beats"], json!([]));

    let mut draft = session["session"].clone();
    draft["whereLeftOff"] =
        json!([{"type":"p","children":[{"text":"A soaked manifest survived the fire."}]}]);
    draft["prep"] = json!([
        {"type":"p","children":[{"text":"Meet Niya beneath the bell tower."}]},
        {"type":"custom-block","value":{"keep":true},"children":[{"text":"Preserve unknown node"}]}
    ]);
    draft["happened"] = json!([{"type":"p","children":[{"text":"The party chose the tunnel."}]}]);
    draft["summary"] = json!([
        {"type":"p","children":[{"text":"A lantern waits below the seawall."}]},
        {"type":"img","url":"data:image/png;base64,c2Vzc2lvbg==","children":[{"text":""}]}
    ]);
    draft["beats"] = json!([
        {"id":"beat-1","title":"Meet Niya","notes":[{"type":"p","children":[{"text":"She has a tide chart."}]}],"status":"planned"},
        {"id":"beat-2","title":"Follow the lantern","notes":[{"type":"p","children":[{"text":"The tunnel is one route."}]}],"status":"happened"},
        {"id":"beat-3","title":"The three harbor bells","notes":[{"type":"p","children":[{"text":"The order matters."}]}],"status":"skipped"}
    ]);
    draft["links"] = json!([
        {"kind":"npc","targetId":npc_id,"label":"Contact"},
        {"kind":"location","targetId":location_id,"label":"Last seen"},
        {"kind":"faction","targetId":faction_id,"label":"Involved"},
        {"kind":"thread","targetId":thread_id,"label":"Related thread"},
        {"kind":"item","targetId":historical_item,"label":"Missing target retained"}
    ]);
    let updated = client.ok(
        "session.update",
        json!({"session":draft,"expectedRevision":revision}),
    );
    revision = self::revision(&updated);
    assert_eq!(updated["session"]["beats"][1]["status"], "happened");
    assert_eq!(updated["session"]["prep"][1]["type"], "custom-block");
    assert_eq!(updated["session"]["links"][4]["targetId"], historical_item);
    assert_eq!(updated["revision"], revision);
    assert_eq!(
        client.ok("session.list", json!({}))["sessions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let fetched = client.ok("session.get", json!({"sessionId":session_id}));
    assert_eq!(fetched["session"], updated["session"]);
    let history_after_update = client.ok("history.status", json!({}));
    let history_length = history_after_update["history"]["length"].clone();

    let no_op = client.ok(
        "session.update",
        json!({"session":updated["session"],"expectedRevision":revision}),
    );
    assert_eq!(self::revision(&no_op), revision);
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["length"],
        history_length,
        "a no-op session update must not add history"
    );

    let before_invalid = client.ok("campaign.inspect", json!({}));
    let mut invalid = updated["session"].clone();
    invalid["beats"][0]["status"] = json!("unknown");
    let rejected = client.request(
        "session.update",
        json!({"session":invalid,"expectedRevision":revision}),
    );
    assert_eq!(error_code(&rejected), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), before_invalid);
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["length"],
        history_length
    );

    let mut duplicate_beat = updated["session"].clone();
    duplicate_beat["beats"][1]["id"] = json!("beat-1");
    let duplicate_beat_response = client.request(
        "session.update",
        json!({"session":duplicate_beat,"expectedRevision":revision}),
    );
    assert_eq!(error_code(&duplicate_beat_response), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), before_invalid);

    let mut duplicate_link = updated["session"].clone();
    duplicate_link["links"] = json!([
        {"kind":"npc","targetId":npc_id,"label":"First"},
        {"kind":"npc","targetId":npc_id,"label":"Second"}
    ]);
    let duplicate_link_response = client.request(
        "session.update",
        json!({"session":duplicate_link,"expectedRevision":revision}),
    );
    assert_eq!(error_code(&duplicate_link_response), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), before_invalid);

    let mut unsupported_link = updated["session"].clone();
    unsupported_link["links"][0]["kind"] = json!("puzzle");
    let unsupported_link_response = client.request(
        "session.update",
        json!({"session":unsupported_link,"expectedRevision":revision}),
    );
    assert_eq!(error_code(&unsupported_link_response), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), before_invalid);

    let undone = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undone);
    assert_eq!(undone["label"], "Edit session");
    assert_eq!(
        client.ok("session.get", json!({"sessionId":session_id}))["session"]["beats"],
        json!([])
    );
    let redone = client.ok("history.redo", json!({"expectedRevision":revision}));
    revision = self::revision(&redone);
    assert_eq!(
        client.ok("session.get", json!({"sessionId":session_id}))["session"]["beats"]
            .as_array()
            .unwrap()
            .len(),
        3
    );

    let deleted = json!({"kind":"item","id":historical_item});
    revision = self::revision(&client.ok("record.deletePermanent",json!({
        "target":deleted,"confirmation":{"target":deleted,"confirmed":true},"expectedRevision":revision
    })));
    assert_eq!(
        client.ok("session.references", json!({"sessionId":session_id}))["references"][4]
            ["available"],
        false
    );
    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision}),
    );
    assert_eq!(saved["dirty"], false);
    assert_eq!(saved["campaign"]["sessions"].as_array().unwrap().len(), 1);
    assert_eq!(
        std::fs::read_dir(path.join("assets")).unwrap().count(),
        1,
        "the session summary image must be stored as one asset"
    );
    client.close();

    let mut reopened = Client::new();
    let loaded = reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    let loaded_revision = self::revision(&loaded);
    assert_eq!(loaded["campaign"]["sessions"].as_array().unwrap().len(), 1);
    let loaded_session = reopened.ok("session.get", json!({"sessionId":session_id}));
    assert_eq!(loaded_session["session"]["title"], "The Low Tide");
    assert_eq!(loaded_session["session"]["number"], 8);
    assert_eq!(loaded_session["session"]["date"], "2026-11-14");
    assert_eq!(
        loaded_session["session"]["beats"][2]["title"],
        "The three harbor bells"
    );
    assert_eq!(loaded_session["session"]["beats"][2]["status"], "skipped");
    assert_eq!(loaded_session["session"]["prep"][1]["type"], "custom-block");
    assert_eq!(loaded_session["session"]["links"][0]["targetId"], npc_id);
    assert_eq!(
        loaded_session["session"]["links"][4]["targetId"],
        historical_item
    );
    assert_eq!(loaded_session["session"]["summary"][1]["type"], "img");
    assert!(
        loaded_session["session"]["summary"][1]["url"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,"),
        "the session image URL must resolve back to its data URL"
    );
    assert_eq!(
        reopened.ok("history.status", json!({}))["history"]["canUndo"],
        false
    );
    let no_history = reopened.request("history.undo", json!({"expectedRevision":loaded_revision}));
    assert_eq!(error_code(&no_history), "conflict");
    reopened.close();
}

#[test]
fn session_references_and_backlinks_resolve_through_the_cli() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("references.campaign");
    let mut client = Client::new();

    let description = client.ok("system.describe", json!({}));
    assert!(description["queries"]
        .as_array()
        .unwrap()
        .contains(&json!("session.references")));
    assert!(description["queries"]
        .as_array()
        .unwrap()
        .contains(&json!("session.backlinks")));
    assert_eq!(
        description["methods"]["session.references"]["properties"]["sessionId"]["type"],
        "string"
    );
    assert_eq!(
        description["methods"]["session.backlinks"]["properties"]["kind"]["type"],
        "string"
    );
    assert_eq!(
        description["methods"]["session.backlinks"]["properties"]["targetId"]["type"],
        "string"
    );
    for (method, params) in [
        ("session.references", json!({"sessionId":"missing-session"})),
        (
            "session.backlinks",
            json!({"kind":"npc","targetId":"missing-npc"}),
        ),
    ] {
        let response = client.request(method, params);
        assert_eq!(error_code(&response), "no_campaign");
    }

    let created = client.ok(
        "campaign.new",
        json!({"name":"Reference journey","expectedRevision":0}),
    );
    let mut revision = self::revision(&created);
    let npc = client.ok(
        "npc.create",
        json!({"name":"Niya Jade","expectedRevision":revision}),
    );
    revision = self::revision(&npc);
    let npc_id = npc["npc"]["id"].as_str().unwrap().to_owned();
    // A second NPC with the same display name proves resolution is ID-based.
    let namesake = client.ok(
        "npc.create",
        json!({"name":"Niya Jade","expectedRevision":revision}),
    );
    revision = self::revision(&namesake);
    let namesake_id = namesake["npc"]["id"].as_str().unwrap().to_owned();
    let location = client.ok(
        "location.create",
        json!({"name":"Eastern Seawall","expectedRevision":revision}),
    );
    revision = self::revision(&location);
    let location_id = location["location"]["id"].as_str().unwrap().to_owned();
    let faction = client.ok(
        "faction.create",
        json!({"name":"Dockworkers' Guild","expectedRevision":revision}),
    );
    revision = self::revision(&faction);
    let faction_id = faction["faction"]["id"].as_str().unwrap().to_owned();
    let item = client.ok(
        "item.create",
        json!({"name":"Tide Chart","expectedRevision":revision}),
    );
    revision = self::revision(&item);
    let item_id = item["item"]["id"].as_str().unwrap().to_owned();
    let thread = client.ok(
        "thread.create",
        json!({"title":"The Missing Morrow","expectedRevision":revision}),
    );
    revision = self::revision(&thread);
    let thread_id = thread["thread"]["id"].as_str().unwrap().to_owned();
    let lost = client.ok(
        "thread.create",
        json!({"title":"Lost thread","expectedRevision":revision}),
    );
    revision = self::revision(&lost);
    let lost_id = lost["thread"]["id"].clone();
    let unused = client.ok(
        "npc.create",
        json!({"name":"Unused","expectedRevision":revision}),
    );
    revision = self::revision(&unused);
    let unused_id = unused["npc"]["id"].as_str().unwrap().to_owned();

    let first = client.ok(
        "session.create",
        json!({
            "title":"The Low Tide","number":8,"date":"2026-11-14","previous":false,
            "links":[
                {"kind":"npc","targetId":npc_id,"label":"Witness"},
                {"kind":"location","targetId":location_id,"label":"Last seen"},
                {"kind":"item","targetId":item_id,"label":"Clue"},
                {"kind":"thread","targetId":lost_id,"label":"Lost thread"}
            ],
            "expectedRevision":revision
        }),
    );
    revision = self::revision(&first);
    let first_id = first["session"]["id"].as_str().unwrap().to_owned();
    let second = client.ok(
        "session.create",
        json!({
            "title":"A Quiet Bargain","number":3,"previous":true,
            "links":[
                {"kind":"npc","targetId":npc_id,"label":"Ally"},
                {"kind":"npc","targetId":namesake_id,"label":"Namesake"},
                {"kind":"faction","targetId":faction_id,"label":"Employer"},
                {"kind":"thread","targetId":thread_id,"label":"Origin"}
            ],
            "expectedRevision":revision
        }),
    );
    revision = self::revision(&second);
    let second_id = second["session"]["id"].as_str().unwrap().to_owned();
    let third = client.ok(
        "session.create",
        json!({
            "title":"Bells at Dusk","number":5,
            "links":[{"kind":"location","targetId":location_id,"label":"Visited"}],
            "expectedRevision":revision
        }),
    );
    let third_id = third["session"]["id"].as_str().unwrap().to_owned();
    revision = self::revision(&third);

    let lost_target = json!({"kind":"thread","id":lost_id});
    revision = self::revision(&client.ok(
        "record.deletePermanent",
        json!({"target":lost_target,
        "confirmation":{"target":lost_target,"confirmed":true},"expectedRevision":revision}),
    ));
    let before_query = client.ok("campaign.inspect", json!({}));
    let history_before_query = client.ok("history.status", json!({}));
    assert_eq!(before_query["dirty"], true);
    let references = client.ok("session.references", json!({"sessionId":first_id}));
    assert_eq!(references["revision"], revision);
    assert_eq!(
        references["references"],
        json!([
            {"kind":"npc","targetId":npc_id,"label":"Witness","available":true,"name":"Niya Jade"},
            {"kind":"location","targetId":location_id,"label":"Last seen","available":true,"name":"Eastern Seawall"},
            {"kind":"item","targetId":item_id,"label":"Clue","available":true,"name":"Tide Chart"},
            {"kind":"thread","targetId":lost_id,"label":"Lost thread","available":false,"name":null}
        ])
    );
    let backlinks = client.ok("session.backlinks", json!({"kind":"npc","targetId":npc_id}));
    assert_eq!(backlinks["revision"], revision);
    assert_eq!(
        backlinks["sessions"],
        json!([
            {"id":first_id,"title":"The Low Tide","number":8,"date":"2026-11-14","previous":false,"label":"Witness"},
            {"id":second_id,"title":"A Quiet Bargain","number":3,"date":"","previous":true,"label":"Ally"}
        ])
    );
    assert_eq!(
        client.ok(
            "session.backlinks",
            json!({"kind":"npc","targetId":namesake_id}),
        )["sessions"],
        json!([
            {"id":second_id,"title":"A Quiet Bargain","number":3,"date":"","previous":true,"label":"Namesake"}
        ]),
        "duplicate display names must stay separated by stable target ID"
    );
    assert_eq!(
        client.ok(
            "session.backlinks",
            json!({"kind":"location","targetId":location_id}),
        )["sessions"],
        json!([
            {"id":first_id,"title":"The Low Tide","number":8,"date":"2026-11-14","previous":false,"label":"Last seen"},
            {"id":third_id,"title":"Bells at Dusk","number":5,"date":"","previous":false,"label":"Visited"}
        ])
    );
    assert_eq!(
        client.ok(
            "session.backlinks",
            json!({"kind":"npc","targetId":unused_id}),
        )["sessions"],
        json!([])
    );
    assert_eq!(
        client.ok(
            "session.backlinks",
            json!({"kind":"item","targetId":"never-existed"}),
        )["sessions"],
        json!([])
    );
    for params in [
        json!({"kind":"puzzle","targetId":npc_id}),
        json!({"kind":"npc","targetId":"   "}),
    ] {
        let rejected = client.request("session.backlinks", params);
        assert_eq!(error_code(&rejected), "validation");
    }
    let missing_session =
        client.request("session.references", json!({"sessionId":"missing-session"}));
    assert_eq!(error_code(&missing_session), "not_found");
    assert_eq!(client.ok("campaign.inspect", json!({})), before_query);
    assert_eq!(client.ok("history.status", json!({})), history_before_query);

    // Rename through the existing record action; session links stay unchanged.
    let renamed = client.ok(
        "npc.update",
        json!({"npcId":npc_id,"name":"Niya Jade Renamed","expectedRevision":revision}),
    );
    revision = self::revision(&renamed);
    let renamed_references = client.ok("session.references", json!({"sessionId":first_id}));
    assert_eq!(
        renamed_references["references"][0]["name"],
        "Niya Jade Renamed"
    );
    assert_eq!(renamed_references["references"][0]["label"], "Witness");
    assert_eq!(renamed_references["references"][0]["targetId"], npc_id);
    assert_eq!(
        client.ok("session.backlinks", json!({"kind":"npc","targetId":npc_id}),)["sessions"][0]
            ["label"],
        "Witness"
    );
    client.ok("history.undo", json!({"expectedRevision":revision}));
    revision += 1;
    assert_eq!(
        client.ok("session.references", json!({"sessionId":first_id}),)["references"][0]["name"],
        "Niya Jade"
    );
    client.ok("history.redo", json!({"expectedRevision":revision}));
    revision += 1;
    assert_eq!(
        client.ok("session.references", json!({"sessionId":first_id}),)["references"][0]["name"],
        "Niya Jade Renamed"
    );

    // Changing session-owned links updates backlinks and follows undo/redo.
    let mut second_record = second["session"].clone();
    second_record["links"] = json!([
        {"kind":"npc","targetId":namesake_id,"label":"Namesake"},
        {"kind":"faction","targetId":faction_id,"label":"Employer"},
        {"kind":"thread","targetId":thread_id,"label":"Origin"}
    ]);
    client.ok(
        "session.update",
        json!({"session":second_record,"expectedRevision":revision}),
    );
    revision += 1;
    assert_eq!(
        client.ok("session.backlinks", json!({"kind":"npc","targetId":npc_id}),)["sessions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    client.ok("history.undo", json!({"expectedRevision":revision}));
    revision += 1;
    assert_eq!(
        client.ok("session.backlinks", json!({"kind":"npc","targetId":npc_id}),)["sessions"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    client.ok("history.redo", json!({"expectedRevision":revision}));
    revision += 1;

    // Deleting a target keeps the authored reference and its backlink.
    client.ok(
        "record.deletePermanent", json!({"target":{"kind":"item","id":item_id},"expectedRevision":revision,"confirmation":{"target":{"kind":"item","id":item_id},"confirmed":true}}),
    );
    revision += 1;
    let deleted_references = client.ok("session.references", json!({"sessionId":first_id}));
    assert_eq!(deleted_references["references"][2]["available"], false);
    assert_eq!(deleted_references["references"][2]["name"], Value::Null);
    assert_eq!(deleted_references["references"][2]["label"], "Clue");
    assert_eq!(
        client.ok(
            "session.backlinks",
            json!({"kind":"item","targetId":item_id}),
        )["sessions"][0]["id"],
        first_id
    );
    client.ok("history.undo", json!({"expectedRevision":revision}));
    revision += 1;
    assert_eq!(
        client.ok("session.references", json!({"sessionId":first_id}),)["references"][2]["name"],
        "Tide Chart"
    );

    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision}),
    );
    assert_eq!(saved["dirty"], false);
    assert_eq!(self::revision(&saved), revision + 1);
    let links_before_save =
        client.ok("session.get", json!({"sessionId":first_id}))["session"]["links"].clone();
    client.close();

    let mut reopened = Client::new();
    let loaded = reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    let loaded_revision = self::revision(&loaded);
    assert_eq!(loaded["dirty"], false);
    assert_eq!(loaded["campaign"]["sessions"].as_array().unwrap().len(), 3);
    let database_before_queries = std::fs::read(path.join("campaign.sqlite")).unwrap();
    let wal_before_queries = std::fs::read(path.join("campaign.sqlite-wal")).ok();
    let before_reopen_queries = reopened.ok("campaign.inspect", json!({}));
    let history_before_reopen_queries = reopened.ok("history.status", json!({}));
    let loaded_references = reopened.ok("session.references", json!({"sessionId":first_id}));
    assert_eq!(loaded_references["revision"], loaded_revision);
    assert_eq!(
        loaded_references["references"][0]["name"],
        "Niya Jade Renamed"
    );
    assert_eq!(loaded_references["references"][3]["available"], false);
    assert_eq!(loaded_references["references"][3]["label"], "Lost thread");
    assert_eq!(
        reopened.ok("session.backlinks", json!({"kind":"npc","targetId":npc_id}),)["sessions"],
        json!([
            {"id":first_id,"title":"The Low Tide","number":8,"date":"2026-11-14","previous":false,"label":"Witness"}
        ])
    );
    assert_eq!(
        reopened.ok(
            "session.backlinks",
            json!({"kind":"npc","targetId":namesake_id}),
        )["sessions"][0]["title"],
        "A Quiet Bargain"
    );
    assert_eq!(
        reopened.ok("session.get", json!({"sessionId":first_id}))["session"]["links"],
        links_before_save,
        "renaming or querying must not rewrite the stored session links"
    );
    assert_eq!(
        reopened.ok("campaign.inspect", json!({})),
        before_reopen_queries
    );
    assert_eq!(
        reopened.ok("history.status", json!({})),
        history_before_reopen_queries
    );
    assert_eq!(
        reopened.ok("history.status", json!({}))["history"]["canUndo"],
        false
    );
    assert_eq!(
        std::fs::read(path.join("campaign.sqlite")).unwrap(),
        database_before_queries,
        "read-only reference queries must not rewrite the saved database"
    );
    assert_eq!(
        std::fs::read(path.join("campaign.sqlite-wal")).ok(),
        wal_before_queries,
        "read-only reference queries must not add or change a WAL sidecar"
    );

    // A different active campaign cannot see the first campaign's references.
    reopened.ok(
        "campaign.new",
        json!({"name":"Other campaign","expectedRevision":loaded_revision}),
    );
    let missing = reopened.request("session.references", json!({"sessionId":first_id}));
    assert_eq!(error_code(&missing), "not_found");
    assert_eq!(
        reopened.ok("session.backlinks", json!({"kind":"npc","targetId":npc_id}),)["sessions"],
        json!([])
    );
    reopened.close();
}

#[test]
fn map_geometry_numeric_failures_are_structured_and_read_only() {
    let mut client = Client::new();
    client.ok(
        "campaign.new",
        json!({"name":"Numeric limits","expectedRevision":0}),
    );
    let created = client.ok(
        "map.create",
        json!({
            "name":"Map","kind":"Battle","width":1000,"height":1000,
            "image":{"type":"img","url":"data:image/png;base64,bWFw"},
            "expectedRevision":1
        }),
    );
    let id = &created["map"]["id"];
    client.ok(
        "map.calibrate",
        json!({
            "mapId":id,"pointA":{"x":0,"y":0},"pointB":{"x":1,"y":0},
            "knownDistance":1.7e308,"units":"feet","expectedRevision":2
        }),
    );
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    for points in [
        json!([{"x":0,"y":0},{"x":1,"y":1}]),
        json!([{"x":0,"y":0},{"x":1,"y":0},{"x":0,"y":0}]),
    ] {
        let response = client.request("map.measure", json!({"mapId":id,"points":points}));
        assert_eq!(error_code(&response), "validation");
        assert!(response.get("result").is_none(), "{response}");
        assert!(response["error"]["message"]
            .as_str()
            .unwrap()
            .contains("numeric range"));
    }
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);

    let rejected = client.request(
        "map.configure",
        json!({
            "mapId":id,"expectedRevision":3,
            "grid":{"mode":"hex","visible":true,"size":1.7e308,
                "offsetX":0.0,"offsetY":0.0,"orientation":"pointy"}
        }),
    );
    assert_eq!(error_code(&rejected), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);

    client.ok(
        "map.configure",
        json!({
            "mapId":id,"expectedRevision":3,"snap":true,
            "grid":{"mode":"hex","visible":true,"size":1e-6,
                "offsetX":500.0,"offsetY":500.0,"orientation":"pointy"}
        }),
    );
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let snapped = client.ok("map.snap", json!({"mapId":id,"point":{"x":0.5,"y":0.5}}));
    assert_eq!(snapped["cell"], json!({"q":0,"r":0}));
    let repeated = client.ok("map.snap", json!({"mapId":id,"point":snapped["effective"]}));
    assert_eq!(snapped, repeated);
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);

    client.ok(
        "map.configure",
        json!({
            "mapId":id,"expectedRevision":4,
            "grid":{"mode":"hex","visible":true,"size":1e-20,
                "offsetX":0.0,"offsetY":0.0,"orientation":"pointy"}
        }),
    );
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let response = client.request("map.snap", json!({"mapId":id,"point":{"x":0.5,"y":0.5}}));
    assert_eq!(error_code(&response), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);
    client.close();
}

#[test]
fn map_alternating_diagonal_measurement_is_bounded_for_large_cell_counts() {
    let mut client = Client::new();
    client.ok(
        "campaign.new",
        json!({"name":"Large grid","expectedRevision":0}),
    );
    let created = client.ok(
        "map.create",
        json!({
            "name":"Map","kind":"Battle","width":1000,"height":1000,
            "image":{"type":"img","url":"data:image/png;base64,bWFw"},
            "expectedRevision":1
        }),
    );
    let id = &created["map"]["id"];
    client.ok(
        "map.configure",
        json!({
            "mapId":id,"expectedRevision":2,"snap":true,
            "grid":{"mode":"square","visible":true,"size":1e-9,
                "offsetX":0.0,"offsetY":0.0,"orientation":"pointy"}
        }),
    );
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    client.raw(
        &json!({
            "jsonrpc":"2.0","id":99,"method":"map.measure",
            "params":{"mapId":id,"metric":"square-alternating-diagonals",
                "points":[{"x":0.1,"y":0.1},{"x":0.9,"y":0.9}]}
        })
        .to_string(),
    );
    // Keep the host killable if a regression iterates over hundreds of
    // billions of cells. The deadline is a hang guard, not a timing benchmark.
    let response = std::thread::scope(|scope| {
        let (sender, receiver) = std::sync::mpsc::channel();
        let output = &mut client.output;
        scope.spawn(move || {
            let mut line = String::new();
            let result = output.read_line(&mut line).map(|_| line);
            let _ = sender.send(result);
        });
        match receiver.recv_timeout(std::time::Duration::from_secs(5)) {
            Ok(result) => result.map_err(|error| error.to_string()),
            Err(error) => {
                client.child.kill().unwrap();
                client.child.wait().unwrap();
                Err(format!(
                    "measurement did not complete within its deadline: {error}"
                ))
            }
        }
    })
    .expect("large-cell measurement must complete without iterating across cells");
    let response: Value = serde_json::from_str(&response).unwrap();
    assert_eq!(response["id"], 99);
    assert!(response.get("error").is_none(), "{response}");
    assert_eq!(response["result"]["total"], 1_200_000_000_000.0);
    assert_eq!(
        response["result"]["segments"][0]["diagonalSteps"],
        800_000_000_000_u64
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);
    client.close();
}

#[test]
fn map_calibration_grid_snap_and_measurement_resolve_through_the_cli() {
    fn close(value: &Value, expected: f64) {
        let actual = value
            .as_f64()
            .unwrap_or_else(|| panic!("missing number: {value}"));
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("map-geometry.campaign");
    let mut client = Client::new();

    let description = client.ok("system.describe", json!({}));
    for query in ["map.snap", "map.measure"] {
        assert!(description["queries"]
            .as_array()
            .unwrap()
            .contains(&json!(query)));
    }
    for mutation in ["map.calibrate", "map.configure"] {
        assert!(description["mutations"]
            .as_array()
            .unwrap()
            .contains(&json!(mutation)));
    }
    assert_eq!(
        description["methods"]["map.calibrate"]["properties"]["knownDistance"]["type"],
        "number"
    );
    assert_eq!(
        description["methods"]["map.measure"]["properties"]["points"]["type"],
        "array"
    );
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
        assert_eq!(error_code(&client.request(method, params)), "no_campaign");
    }

    let created = client.ok(
        "campaign.new",
        json!({"name":"Map geometry journey","expectedRevision":0}),
    );
    let mut revision = self::revision(&created);
    let location = client.ok(
        "location.create",
        json!({"name":"Harbor","expectedRevision":revision}),
    );
    revision = self::revision(&location);
    let location_id = location["location"]["id"].as_str().unwrap().to_owned();
    let map = client.ok(
        "map.create",
        json!({
            "name":"Harbor battle map", "kind":"Battle",
            "image":{"type":"img","url":"data:image/png;base64,bWFw"},
            "width":1000, "height":500,
            "pins":[{"id":"pin-1","x":0.56,"y":0.65,"locationId":location_id,
                "label":"Dock","destinationMapId":null}],
            "party":{"x":0.2,"y":0.8},
            "expectedRevision":revision
        }),
    );
    revision = self::revision(&map);
    let map_id = map["map"]["id"].as_str().unwrap().to_owned();
    assert_eq!(map["map"]["calibration"], Value::Null);
    assert_eq!(map["map"]["grid"]["mode"], "none");
    assert_eq!(map["map"]["grid"]["size"], 64.0);
    assert_eq!(map["map"]["snap"], false);
    let pin_before = map["map"]["pins"].clone();
    let party_before = map["map"]["party"].clone();

    let uncalibrated = client.ok(
        "map.measure",
        json!({"mapId":map_id,"points":[{"x":0.1,"y":0.5},{"x":0.35,"y":0.5}]}),
    );
    assert_eq!(uncalibrated["units"], "imagePixels");
    close(&uncalibrated["total"], 250.0);
    assert_eq!(uncalibrated["calibration"], Value::Null);
    let too_many_points = (0..257)
        .map(|_| json!({"x":0.5,"y":0.5}))
        .collect::<Vec<_>>();
    assert_eq!(
        error_code(&client.request(
            "map.measure",
            json!({"mapId":map_id,"points":too_many_points}),
        )),
        "validation"
    );

    for params in [
        json!({"mapId":map_id,"pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.1,"y":0.5},"knownDistance":10,"units":"feet","expectedRevision":revision}),
        json!({"mapId":map_id,"pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.2,"y":0.5},"knownDistance":0,"units":"feet","expectedRevision":revision}),
        json!({"mapId":map_id,"pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.2,"y":0.5},"knownDistance":10,"units":"yards","expectedRevision":revision}),
    ] {
        assert_eq!(
            error_code(&client.request("map.calibrate", params)),
            "validation"
        );
    }
    let stale = client.request(
        "map.calibrate",
        json!({"mapId":map_id,"pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.2,"y":0.5},"knownDistance":10,"units":"feet","expectedRevision":revision - 1}),
    );
    assert_eq!(error_code(&stale), "conflict");
    let after_rejections = client.ok("campaign.inspect", json!({}));
    assert_eq!(self::revision(&after_rejections), revision);
    assert_eq!(
        after_rejections["campaign"]["maps"][0]["calibration"],
        Value::Null
    );

    let calibrated = client.ok(
        "map.calibrate",
        json!({"mapId":map_id,"pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.2,"y":0.5},"knownDistance":10,"units":"feet","expectedRevision":revision}),
    );
    revision = self::revision(&calibrated);
    assert_eq!(calibrated["map"]["calibration"]["units"], "feet");
    close(&calibrated["map"]["calibration"]["pixelsPerUnit"], 10.0);

    let horizontal = client.ok(
        "map.measure",
        json!({"mapId":map_id,"points":[{"x":0.1,"y":0.5},{"x":0.35,"y":0.5}],"snap":false}),
    );
    assert_eq!(horizontal["units"], "feet");
    assert_eq!(horizontal["metric"], "straight");
    close(&horizontal["total"], 25.0);
    close(&horizontal["imageTotal"], 250.0);
    let vertical = client.ok(
        "map.measure",
        json!({"mapId":map_id,"points":[{"x":0.5,"y":0.2},{"x":0.5,"y":0.4}],"snap":false}),
    );
    close(&vertical["total"], 10.0);
    close(&vertical["imageTotal"], 100.0);
    let diagonal = client.ok(
        "map.measure",
        json!({"mapId":map_id,"points":[{"x":0.1,"y":0.1},{"x":0.4,"y":0.9}],"snap":false}),
    );
    close(&diagonal["total"], 50.0);
    close(&diagonal["imageTotal"], 500.0);
    let fractional = client.ok(
        "map.measure",
        json!({"mapId":map_id,"points":[{"x":0.1,"y":0.5},{"x":0.2234,"y":0.5}],"snap":false}),
    );
    close(&fractional["total"], 12.34);
    close(&fractional["imageTotal"], 123.4);
    let zero = client.ok(
        "map.measure",
        json!({"mapId":map_id,"points":[{"x":0.1,"y":0.5},{"x":0.1,"y":0.5}],"snap":false}),
    );
    close(&zero["total"], 0.0);
    close(&zero["imageTotal"], 0.0);
    let path_measure = client.ok(
        "map.measure",
        json!({"mapId":map_id,"points":[
            {"x":0.1,"y":0.1},{"x":0.2,"y":0.1},{"x":0.2,"y":0.3}
        ],"snap":false}),
    );
    close(&path_measure["total"], 20.0);
    close(&path_measure["imageTotal"], 200.0);
    close(&path_measure["segments"][0]["distance"], 10.0);
    close(&path_measure["segments"][1]["distance"], 10.0);
    assert_eq!(path_measure["segments"].as_array().unwrap().len(), 2);

    // Calibration participates in undo/redo.
    let undone_calibration = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undone_calibration);
    assert_eq!(undone_calibration["label"], "Calibrate map");
    let uncalibrated_again = client.ok(
        "map.measure",
        json!({"mapId":map_id,"points":[{"x":0.1,"y":0.5},{"x":0.35,"y":0.5}],"snap":false}),
    );
    assert_eq!(uncalibrated_again["units"], "imagePixels");
    let redone_calibration = client.ok("history.redo", json!({"expectedRevision":revision}));
    revision = self::revision(&redone_calibration);
    close(
        &client.ok(
            "map.measure",
            json!({"mapId":map_id,"points":[{"x":0.1,"y":0.5},{"x":0.35,"y":0.5}],"snap":false}),
        )["total"],
        25.0,
    );

    let square = client.ok(
        "map.configure",
        json!({"mapId":map_id,"grid":{"mode":"square","visible":true,"size":100.0,
            "offsetX":150.0,"offsetY":100.0,"orientation":"pointy"},"snap":true,
            "expectedRevision":revision}),
    );
    revision = self::revision(&square);
    let stored = client.ok("map.get", json!({"mapId":map_id}));
    assert_eq!(stored["map"]["pins"], pin_before);
    assert_eq!(stored["map"]["party"], party_before);
    assert_eq!(stored["map"]["grid"]["visible"], true);
    assert_eq!(stored["map"]["snap"], true);

    let snapped = client.ok(
        "map.snap",
        json!({"mapId":map_id,"point":{"x":0.24,"y":0.21}}),
    );
    assert_eq!(snapped["requested"], json!({"x":0.24,"y":0.21}));
    assert_eq!(snapped["effective"], json!({"x":0.25,"y":0.2}));
    close(&snapped["requestedImage"]["x"], 240.0);
    close(&snapped["requestedImage"]["y"], 105.0);
    close(&snapped["effectiveImage"]["x"], 250.0);
    close(&snapped["effectiveImage"]["y"], 100.0);
    assert_eq!(snapped["cell"], json!({"col":1,"row":0}));
    assert_eq!(snapped["snapped"], true);
    assert_eq!(snapped["grid"]["sizeMeaning"], "squareSideLength");
    close(&snapped["grid"]["centerSpacing"]["x"], 100.0);
    let tie = client.ok(
        "map.snap",
        json!({"mapId":map_id,"point":{"x":0.2,"y":0.2}}),
    );
    assert_eq!(tie["cell"], json!({"col":1,"row":0}));
    let unsnapped = client.ok(
        "map.snap",
        json!({"mapId":map_id,"point":{"x":0.24,"y":0.21},"snap":false}),
    );
    assert_eq!(unsnapped["effective"], json!({"x":0.24,"y":0.21}));
    assert_eq!(unsnapped["snapped"], false);
    assert_eq!(unsnapped["cell"], Value::Null);

    // Visibility is independent of snapping and grid topology.
    let hidden = client.ok(
        "map.configure",
        json!({"mapId":map_id,"grid":{"mode":"square","visible":false,"size":100.0,
            "offsetX":150.0,"offsetY":100.0,"orientation":"pointy"},
            "expectedRevision":revision}),
    );
    revision = self::revision(&hidden);
    assert_eq!(
        client.ok(
            "map.snap",
            json!({"mapId":map_id,"point":{"x":0.24,"y":0.21}}),
        )["cell"],
        json!({"col":1,"row":0})
    );
    assert_eq!(
        client.ok(
            "map.measure",
            json!({"mapId":map_id,"metric":"square-equal-diagonals","snap":false,
                "points":[{"x":0.15,"y":0.2},{"x":0.45,"y":1.0}]}),
        )["total"],
        4.0,
        "hidden grid topology still participates in measurement"
    );
    let snap_off = client.ok(
        "map.configure",
        json!({"mapId":map_id,"snap":false,"expectedRevision":revision}),
    );
    revision = self::revision(&snap_off);
    assert_eq!(
        client.ok(
            "map.snap",
            json!({"mapId":map_id,"point":{"x":0.24,"y":0.21}}),
        )["snapped"],
        false
    );
    assert_eq!(
        client.ok(
            "map.snap",
            json!({"mapId":map_id,"point":{"x":0.24,"y":0.21},"snap":true}),
        )["snapped"],
        true
    );
    let snap_on = client.ok(
        "map.configure",
        json!({"mapId":map_id,"snap":true,"expectedRevision":revision}),
    );
    revision = self::revision(&snap_on);

    let equal = client.ok(
        "map.measure",
        json!({"mapId":map_id,"metric":"square-equal-diagonals","snap":false,
            "points":[{"x":0.15,"y":0.2},{"x":0.45,"y":1.0}]}),
    );
    close(&equal["total"], 4.0);
    assert_eq!(equal["units"], "cells");
    let alternating = client.ok(
        "map.measure",
        json!({"mapId":map_id,"metric":"square-alternating-diagonals","snap":false,
            "points":[{"x":0.15,"y":0.2},{"x":0.45,"y":1.0}]}),
    );
    close(&alternating["total"], 5.0);
    let direct_diagonal = client.ok(
        "map.measure",
        json!({"mapId":map_id,"metric":"square-alternating-diagonals","snap":false,
            "points":[{"x":0.15,"y":0.2},{"x":0.35,"y":0.6}]}),
    );
    close(&direct_diagonal["total"], 3.0);
    let split_diagonal = client.ok(
        "map.measure",
        json!({"mapId":map_id,"metric":"square-alternating-diagonals","snap":false,
            "points":[{"x":0.15,"y":0.2},{"x":0.25,"y":0.4},{"x":0.35,"y":0.6}]}),
    );
    close(&split_diagonal["total"], 3.0);
    assert_eq!(split_diagonal["segments"][0]["nextDiagonalCost"], 2);
    assert_eq!(split_diagonal["segments"][1]["nextDiagonalCost"], 1);
    assert_eq!(
        error_code(&client.request(
            "map.measure",
            json!({"mapId":map_id,"metric":"square-equal-diagonals","snap":false,
                "points":[{"x":0.16,"y":0.21},{"x":0.45,"y":1.0}]}),
        )),
        "validation"
    );
    let snapped_cells = client.ok(
        "map.measure",
        json!({"mapId":map_id,"metric":"square-equal-diagonals","snap":true,
            "points":[{"x":0.16,"y":0.21},{"x":0.45,"y":1.0}]}),
    );
    close(&snapped_cells["total"], 4.0);
    assert_eq!(snapped_cells["snapped"], true);
    assert_eq!(
        error_code(&client.request(
            "map.measure",
            json!({"mapId":map_id,"metric":"hex-steps","snap":false,
                "points":[{"x":0.15,"y":0.2},{"x":0.45,"y":1.0}]}),
        )),
        "validation"
    );

    // Unit changes keep the same physical scale.
    let metres = client.ok(
        "map.configure",
        json!({"mapId":map_id,"units":"metres","expectedRevision":revision}),
    );
    revision = self::revision(&metres);
    close(
        &metres["map"]["calibration"]["pixelsPerUnit"],
        32.808_398_950_131_24,
    );
    let metres_measured = client.ok(
        "map.measure",
        json!({"mapId":map_id,"points":[{"x":0.1,"y":0.5},{"x":0.35,"y":0.5}],"snap":false}),
    );
    close(&metres_measured["total"], 7.62);
    assert_eq!(metres_measured["units"], "metres");
    let miles = client.ok(
        "map.configure",
        json!({"mapId":map_id,"units":"miles","expectedRevision":revision}),
    );
    revision = self::revision(&miles);
    close(&miles["map"]["calibration"]["pixelsPerUnit"], 52_800.0);
    let miles_measured = client.ok(
        "map.measure",
        json!({"mapId":map_id,"points":[{"x":0.1,"y":0.5},{"x":0.35,"y":0.5}],"snap":false}),
    );
    close(&miles_measured["total"], 25.0 / 5280.0);
    assert_eq!(miles_measured["units"], "miles");
    let feet = client.ok(
        "map.configure",
        json!({"mapId":map_id,"units":"feet","expectedRevision":revision}),
    );
    revision = self::revision(&feet);
    close(&feet["map"]["calibration"]["pixelsPerUnit"], 10.0);

    let before_noop = client.ok("campaign.inspect", json!({}));
    let history_before_noop = client.ok("history.status", json!({}));
    let noop_calibration = client.ok(
        "map.calibrate",
        json!({"mapId":map_id,"pointA":{"x":0.1,"y":0.5},"pointB":{"x":0.2,"y":0.5},"knownDistance":10,"units":"feet","expectedRevision":revision}),
    );
    assert_eq!(self::revision(&noop_calibration), revision);
    let noop_grid = client.ok(
        "map.configure",
        json!({"mapId":map_id,"grid":{"mode":"square","visible":false,"size":100.0,
            "offsetX":150.0,"offsetY":100.0,"orientation":"pointy"},"snap":true,
            "expectedRevision":revision}),
    );
    assert_eq!(self::revision(&noop_grid), revision);
    assert_eq!(client.ok("campaign.inspect", json!({})), before_noop);
    assert_eq!(client.ok("history.status", json!({})), history_before_noop);

    // Hex pointy-top centres and neighbours.
    let pointy = client.ok(
        "map.configure",
        json!({"mapId":map_id,"grid":{"mode":"hex","visible":true,"size":50.0,
            "offsetX":150.0,"offsetY":100.0,"orientation":"pointy"},
            "expectedRevision":revision}),
    );
    revision = self::revision(&pointy);
    let pointy_center = client.ok(
        "map.snap",
        json!({"mapId":map_id,"point":{"x":0.23660254037844385,"y":0.2}}),
    );
    assert_eq!(pointy_center["cell"], json!({"q":1,"r":0}));
    assert_eq!(pointy_center["snapped"], true);
    let pointy_south = client.ok(
        "map.snap",
        json!({"mapId":map_id,"point":{"x":0.1933012701892219,"y":0.35}}),
    );
    assert_eq!(pointy_south["cell"], json!({"q":0,"r":1}));
    let pointy_tie = client.ok(
        "map.snap",
        json!({"mapId":map_id,"point":{"x":0.1933012701892219,"y":0.2}}),
    );
    assert_eq!(pointy_tie["cell"], json!({"q":0,"r":0}));
    let pointy_steps = client.ok(
        "map.measure",
        json!({"mapId":map_id,"metric":"hex-steps","snap":false,
            "points":[{"x":0.15,"y":0.2},{"x":0.23660254037844385,"y":0.2}]}),
    );
    close(&pointy_steps["total"], 1.0);
    assert_eq!(pointy_steps["units"], "cells");
    assert_eq!(pointy_steps["grid"]["orientation"], "pointy");
    assert_eq!(pointy_steps["grid"]["sizeMeaning"], "hexCircumradius");
    close(
        &pointy_steps["grid"]["centerSpacing"]["x"],
        86.602_540_378_443_86,
    );
    close(&pointy_steps["grid"]["centerSpacing"]["y"], 75.0);
    assert_eq!(
        error_code(&client.request(
            "map.measure",
            json!({"mapId":map_id,"metric":"square-equal-diagonals","snap":false,
                "points":[{"x":0.15,"y":0.2},{"x":0.45,"y":1.0}]}),
        )),
        "validation"
    );

    // Flat-top hex centres and neighbours.
    let flat = client.ok(
        "map.configure",
        json!({"mapId":map_id,"grid":{"mode":"hex","visible":true,"size":50.0,
            "offsetX":150.0,"offsetY":100.0,"orientation":"flat"},
            "expectedRevision":revision}),
    );
    revision = self::revision(&flat);
    let flat_center = client.ok(
        "map.snap",
        json!({"mapId":map_id,"point":{"x":0.225,"y":0.28660254037844385}}),
    );
    assert_eq!(flat_center["cell"], json!({"q":1,"r":0}));
    let flat_steps = client.ok(
        "map.measure",
        json!({"mapId":map_id,"metric":"hex-steps","snap":false,
            "points":[{"x":0.15,"y":0.2},{"x":0.225,"y":0.28660254037844385}]}),
    );
    close(&flat_steps["total"], 1.0);
    assert_eq!(flat_steps["grid"]["orientation"], "flat");
    close(&flat_steps["grid"]["centerSpacing"]["x"], 75.0);
    close(
        &flat_steps["grid"]["centerSpacing"]["y"],
        86.602_540_378_443_86,
    );

    // Mode None disables snapping without changing straight measurement.
    let none = client.ok(
        "map.configure",
        json!({"mapId":map_id,"grid":{"mode":"none","visible":false,"size":64.0,
            "offsetX":0.0,"offsetY":0.0,"orientation":"pointy"},
            "expectedRevision":revision}),
    );
    revision = self::revision(&none);
    assert_eq!(
        client.ok(
            "map.snap",
            json!({"mapId":map_id,"point":{"x":0.24,"y":0.21}}),
        )["effective"],
        json!({"x":0.24,"y":0.21})
    );
    assert_eq!(
        error_code(&client.request(
            "map.measure",
            json!({"mapId":map_id,"metric":"square-equal-diagonals","snap":true,
                "points":[{"x":0.1,"y":0.1},{"x":0.2,"y":0.2}]}),
        )),
        "validation"
    );

    // Grid configuration follows undo/redo.
    let square_again = client.ok(
        "map.configure",
        json!({"mapId":map_id,"grid":{"mode":"square","visible":true,"size":100.0,
            "offsetX":150.0,"offsetY":100.0,"orientation":"pointy"},"snap":true,
            "expectedRevision":revision}),
    );
    revision = self::revision(&square_again);
    close(
        &client.ok(
            "map.measure",
            json!({"mapId":map_id,"metric":"square-equal-diagonals","snap":false,
                "points":[{"x":0.15,"y":0.2},{"x":0.45,"y":1.0}]}),
        )["total"],
        4.0,
    );
    let undo_grid = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undo_grid);
    assert_eq!(undo_grid["label"], "Configure map grid");
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["grid"]["mode"],
        "none"
    );
    assert_eq!(
        error_code(&client.request(
            "map.measure",
            json!({"mapId":map_id,"metric":"square-equal-diagonals","snap":false,
                "points":[{"x":0.1,"y":0.1},{"x":0.2,"y":0.2}]}),
        )),
        "validation"
    );
    let redo_grid = client.ok("history.redo", json!({"expectedRevision":revision}));
    revision = self::revision(&redo_grid);
    close(
        &client.ok(
            "map.measure",
            json!({"mapId":map_id,"metric":"square-equal-diagonals","snap":false,
                "points":[{"x":0.15,"y":0.2},{"x":0.45,"y":1.0}]}),
        )["total"],
        4.0,
    );

    // Queries do not change campaign state, history, or dirty status.
    let before_queries = client.ok("campaign.inspect", json!({}));
    let history_before_queries = client.ok("history.status", json!({}));
    assert_eq!(before_queries["dirty"], true);
    client.ok(
        "map.snap",
        json!({"mapId":map_id,"point":{"x":0.24,"y":0.21}}),
    );
    client.ok(
        "map.measure",
        json!({"mapId":map_id,"metric":"square-alternating-diagonals","snap":true,
            "points":[{"x":0.15,"y":0.2},{"x":0.45,"y":1.0}]}),
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), before_queries);
    assert_eq!(
        client.ok("history.status", json!({})),
        history_before_queries
    );

    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision}),
    );
    assert_eq!(saved["dirty"], false);
    assert_eq!(self::revision(&saved), revision + 1);
    let saved_map = saved["campaign"]["maps"][0].clone();
    let database_before_queries = std::fs::read(path.join("campaign.sqlite")).unwrap();
    let wal_before_queries = std::fs::read(path.join("campaign.sqlite-wal")).ok();
    client.close();

    let mut reopened = Client::new();
    let loaded = reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    let loaded_revision = self::revision(&loaded);
    assert_eq!(loaded["dirty"], false);
    assert_eq!(loaded["campaign"]["maps"][0], saved_map);
    assert_eq!(loaded["campaign"]["maps"][0]["pins"], pin_before);
    assert_eq!(loaded["campaign"]["maps"][0]["party"], party_before);
    assert_eq!(
        loaded["campaign"]["maps"][0]["calibration"]["units"],
        "feet"
    );
    assert_eq!(loaded["campaign"]["maps"][0]["grid"]["mode"], "square");
    assert_eq!(loaded["campaign"]["maps"][0]["snap"], true);
    assert_eq!(
        reopened.ok(
            "map.measure",
            json!({"mapId":map_id,"points":[{"x":0.1,"y":0.5},{"x":0.35,"y":0.5}],"snap":false}),
        )["total"],
        25.0
    );
    assert_eq!(
        reopened.ok(
            "map.snap",
            json!({"mapId":map_id,"point":{"x":0.24,"y":0.21}}),
        )["cell"],
        json!({"col":1,"row":0})
    );
    close(
        &reopened.ok(
            "map.measure",
            json!({"mapId":map_id,"metric":"square-equal-diagonals","snap":false,
                "points":[{"x":0.15,"y":0.2},{"x":0.45,"y":1.0}]}),
        )["total"],
        4.0,
    );
    close(
        &reopened.ok(
            "map.measure",
            json!({"mapId":map_id,"metric":"square-alternating-diagonals","snap":false,
                "points":[{"x":0.15,"y":0.2},{"x":0.45,"y":1.0}]}),
        )["total"],
        5.0,
    );
    let reopened_queries = reopened.ok("campaign.inspect", json!({}));
    assert_eq!(reopened_queries["revision"], loaded_revision);
    assert_eq!(
        reopened.ok("history.status", json!({}))["history"]["canUndo"],
        false
    );
    assert_eq!(
        std::fs::read(path.join("campaign.sqlite")).unwrap(),
        database_before_queries,
        "read-only map queries must not rewrite the saved database"
    );
    assert_eq!(
        std::fs::read(path.join("campaign.sqlite-wal")).ok(),
        wal_before_queries,
        "read-only map queries must not add or change a WAL sidecar"
    );

    reopened.ok(
        "campaign.new",
        json!({"name":"Other map campaign","expectedRevision":loaded_revision}),
    );
    assert_eq!(
        error_code(&reopened.request("map.get", json!({"mapId":map_id}),)),
        "not_found"
    );
    assert_eq!(
        error_code(&reopened.request(
            "map.snap",
            json!({"mapId":map_id,"point":{"x":0.5,"y":0.5}}),
        )),
        "not_found"
    );
    assert_eq!(
        error_code(&reopened.request(
            "map.measure",
            json!({"mapId":map_id,"points":[{"x":0.1,"y":0.5},{"x":0.2,"y":0.5}]}),
        )),
        "not_found"
    );
    reopened.close();
}

#[test]
fn creature_tokens_and_movement_resolve_through_the_cli() {
    fn close(value: &Value, expected: f64) {
        let actual = value
            .as_f64()
            .unwrap_or_else(|| panic!("missing number: {value}"));
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    let folder = tempfile::tempdir().unwrap();
    let first_path = folder.path().join("tokens.campaign");
    let moved_path = folder.path().join("moved-tokens.campaign");
    let mut client = Client::new();

    let description = client.ok("system.describe", json!({}));
    for query in [
        "creature.definition.list",
        "creature.definition.get",
        "creature.instance.list",
        "creature.instance.get",
        "token.list",
        "token.get",
        "token.previewMove",
    ] {
        assert!(
            description["queries"]
                .as_array()
                .unwrap()
                .contains(&json!(query)),
            "missing query {query}"
        );
    }
    for mutation in [
        "creature.definition.create",
        "creature.instance.create",
        "creature.instance.update",
        "token.create",
        "token.move",
        "token.remove",
    ] {
        assert!(
            description["mutations"]
                .as_array()
                .unwrap()
                .contains(&json!(mutation)),
            "missing mutation {mutation}"
        );
    }
    assert_eq!(
        description["methods"]["creature.definition.create"]["properties"]["sourceVersion"]["type"],
        "string"
    );
    assert_eq!(
        description["methods"]["token.create"]["properties"]["anchor"]["type"],
        json!(["string", "null"])
    );
    for (method, params) in [
        ("creature.definition.list", json!({})),
        ("creature.instance.list", json!({})),
        ("token.list", json!({"mapId":"missing"})),
        (
            "token.previewMove",
            json!({"mapId":"missing","tokenId":"missing",
                "points":[{"x":0.1,"y":0.1},{"x":0.2,"y":0.2}]}),
        ),
    ] {
        assert_eq!(error_code(&client.request(method, params)), "no_campaign");
    }

    let created = client.ok(
        "campaign.new",
        json!({"name":"Token journey","expectedRevision":0}),
    );
    let mut revision = self::revision(&created);
    let npc = client.ok(
        "npc.create",
        json!({"name":"Niya","expectedRevision":revision}),
    );
    revision = self::revision(&npc);
    let npc_id = npc["npc"]["id"].as_str().unwrap().to_owned();
    let mut presentation = npc["npc"]["presentation"].clone();
    presentation["statblock"]["tokenImage"] =
        json!({"type":"img","url":"data:image/png;base64,bml5YS10b2tlbg=="});
    presentation["statblock"]["data"] = json!({"armorClass":12});
    let npc = client.ok(
        "npc.update",
        json!({"npcId":npc_id,"presentation":presentation,"expectedRevision":revision}),
    );
    revision = self::revision(&npc);

    let definition = client.ok(
        "creature.definition.create",
        json!({
            "sourceId":"goblin", "sourceVersion":"2024", "name":"Goblin",
            "statblock":{"fieldSetId":"dnd-5.5e","fieldSetVersion":1,
                "tokenImage":{"type":"img","url":"data:image/png;base64,Z29ibGluLXRva2Vu"},
                "data":{"armorClass":15,"hitPoints":7}},
            "expectedRevision":revision
        }),
    );
    revision = self::revision(&definition);
    let definition_id = definition["definition"]["id"].as_str().unwrap().to_owned();
    assert_eq!(definition["definition"]["name"], "Goblin");
    assert_eq!(
        definition["definition"]["statblock"]["data"]["hitPoints"],
        7
    );
    let before_duplicate = client.ok("campaign.inspect", json!({}));
    let history_before_duplicate = client.ok("history.status", json!({}));
    let duplicate = client.request(
        "creature.definition.create",
        json!({
            "sourceId":"goblin", "sourceVersion":"2024", "name":"Other Goblin",
            "statblock":{"fieldSetId":"dnd-5.5e","fieldSetVersion":1,
                "tokenImage":null,"data":{}},
            "expectedRevision":revision
        }),
    );
    assert_eq!(error_code(&duplicate), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), before_duplicate);
    assert_eq!(
        client.ok("history.status", json!({})),
        history_before_duplicate
    );
    let definitions = client.ok("creature.definition.list", json!({}));
    assert_eq!(definitions["definitions"].as_array().unwrap().len(), 1);
    assert_eq!(
        client.ok(
            "creature.definition.get",
            json!({"definitionId":definition_id}),
        )["definition"]["sourceId"],
        "goblin"
    );

    let mut instance_ids = Vec::new();
    for name in ["Goblin A", "Goblin B", "Goblin C"] {
        let instance = client.ok(
            "creature.instance.create",
            json!({"definitionId":definition_id,"name":name,"expectedRevision":revision}),
        );
        revision = self::revision(&instance);
        assert_eq!(instance["instance"]["sourceVersion"], "2024");
        assert_eq!(instance["instance"]["statblock"]["data"]["hitPoints"], 7);
        instance_ids.push(instance["instance"]["id"].as_str().unwrap().to_owned());
    }
    assert_ne!(instance_ids[0], instance_ids[1]);
    assert_ne!(instance_ids[1], instance_ids[2]);
    let updated_a = client.ok(
        "creature.instance.update",
        json!({"instanceId":instance_ids[0],"name":"Goblin Alpha",
            "notes":"Carries a net.","expectedRevision":revision}),
    );
    revision = self::revision(&updated_a);
    assert_eq!(updated_a["instance"]["name"], "Goblin Alpha");
    assert_eq!(updated_a["instance"]["notes"], "Carries a net.");
    assert_eq!(
        client.ok(
            "creature.instance.get",
            json!({"instanceId":instance_ids[1]}),
        )["instance"]["name"],
        "Goblin B"
    );
    assert_eq!(
        client.ok(
            "creature.definition.get",
            json!({"definitionId":definition_id}),
        )["definition"]["name"],
        "Goblin"
    );

    // A pin without a location is rejected before any map/placement mutation.
    let rejected_map = client.request(
        "map.create",
        json!({
            "name":"Cave", "kind":"Battle",
            "image":{"type":"img","url":"data:image/png;base64,bWFw"},
            "width":1000, "height":500,
            "pins":[{"id":"pin-1","x":0.56,"y":0.65,"locationId":"missing","label":"Dock","destinationMapId":null}],
            "party":{"x":0.2,"y":0.8},
            "expectedRevision":revision
        }),
    );
    assert_eq!(error_code(&rejected_map), "validation");
    let map = client.ok(
        "map.create",
        json!({
            "name":"Cave", "kind":"Battle",
            "image":{"type":"img","url":"data:image/png;base64,bWFw"},
            "width":1000, "height":500,
            "party":{"x":0.2,"y":0.8},
            "expectedRevision":revision
        }),
    );
    revision = self::revision(&map);
    let map_id = map["map"]["id"].as_str().unwrap().to_owned();
    let grid = client.ok(
        "map.configure",
        json!({"mapId":map_id,"snap":true,
            "grid":{"mode":"square","visible":true,"size":100.0,
                "offsetX":150.0,"offsetY":100.0,"orientation":"pointy"},
            "expectedRevision":revision}),
    );
    revision = self::revision(&grid);
    let calibrated = client.ok(
        "map.calibrate",
        json!({"mapId":map_id,"pointA":{"x":0.1,"y":0.5},
            "pointB":{"x":0.2,"y":0.5},"knownDistance":10,"units":"feet",
            "expectedRevision":revision}),
    );
    revision = self::revision(&calibrated);
    assert_eq!(calibrated["map"]["calibration"]["pixelsPerUnit"], 10.0);

    let mut token_ids = Vec::new();
    for (kind, source, x, y) in [
        ("npc", npc_id.as_str(), 0.24, 0.21),
        ("creature", instance_ids[0].as_str(), 0.36, 0.29),
        ("creature", instance_ids[1].as_str(), 0.44, 0.29),
        ("creature", instance_ids[2].as_str(), 0.54, 0.29),
    ] {
        let token = client.ok(
            "token.create",
            json!({"mapId":map_id,"sourceKind":kind,"sourceId":source,
                "x":x,"y":y,"expectedRevision":revision}),
        );
        revision = self::revision(&token);
        assert_eq!(token["token"]["available"], true);
        assert_eq!(token["token"]["hasArtwork"], true);
        assert_eq!(token["token"]["anchor"], "center");
        assert_eq!(token["token"]["footprint"], 1);
        token_ids.push(token["token"]["id"].as_str().unwrap().to_owned());
    }
    let tokens = client.ok("token.list", json!({"mapId":map_id}));
    assert_eq!(tokens["tokens"].as_array().unwrap().len(), 4);
    assert_eq!(tokens["tokens"][0]["name"], "Niya");
    assert_eq!(tokens["tokens"][0]["x"], 0.25);
    assert_eq!(tokens["tokens"][0]["y"], 0.2);
    assert_eq!(tokens["tokens"][1]["name"], "Goblin Alpha");
    assert_eq!(tokens["tokens"][1]["definitionName"], "Goblin");
    assert_eq!(tokens["tokens"][1]["sourceVersion"], "2024");
    assert_eq!(tokens["tokens"][2]["name"], "Goblin B");
    assert_eq!(tokens["tokens"][3]["name"], "Goblin C");

    // Missing/invalid sources, anchors, footprints, tokens, and paths are rejected.
    let before_invalid_source = client.ok("campaign.inspect", json!({}));
    let history_before_invalid_source = client.ok("history.status", json!({}));
    for (method, params, expected) in [
        (
            "creature.definition.get",
            json!({"definitionId":"missing"}),
            "not_found",
        ),
        (
            "creature.instance.create",
            json!({"definitionId":"missing","expectedRevision":revision}),
            "not_found",
        ),
        (
            "token.create",
            json!({"mapId":map_id,"sourceKind":"monster","sourceId":instance_ids[0],
                "x":0.5,"y":0.5,"expectedRevision":revision}),
            "validation",
        ),
        (
            "token.create",
            json!({"mapId":map_id,"sourceKind":"npc","sourceId":"missing",
                "x":0.5,"y":0.5,"expectedRevision":revision}),
            "not_found",
        ),
        (
            "token.create",
            json!({"mapId":map_id,"sourceKind":"npc","sourceId":npc_id,
                "x":0.5,"y":0.5,"anchor":"corner","expectedRevision":revision}),
            "validation",
        ),
        (
            "token.create",
            json!({"mapId":map_id,"sourceKind":"npc","sourceId":npc_id,
                "x":0.5,"y":0.5,"footprint":2,"expectedRevision":revision}),
            "validation",
        ),
        (
            "token.get",
            json!({"mapId":map_id,"tokenId":"missing"}),
            "not_found",
        ),
        (
            "token.previewMove",
            json!({"mapId":map_id,"tokenId":"missing",
                "points":[{"x":0.25,"y":0.2},{"x":0.35,"y":0.2}]}),
            "not_found",
        ),
    ] {
        assert_eq!(error_code(&client.request(method, params)), expected);
    }
    let too_many_points = (0..257)
        .map(|_| json!({"x":0.25,"y":0.2}))
        .collect::<Vec<_>>();
    assert_eq!(
        error_code(&client.request(
            "token.previewMove",
            json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"],
                "points":too_many_points}),
        )),
        "validation"
    );
    assert_eq!(
        error_code(&client.request(
            "token.previewMove",
            json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"],
                "points":[{"x":0.25,"y":0.2},{"x":1.5,"y":0.2}]}),
        )),
        "validation"
    );
    assert_eq!(
        client.ok("campaign.inspect", json!({})),
        before_invalid_source
    );
    assert_eq!(
        client.ok("history.status", json!({})),
        history_before_invalid_source
    );

    // Re-placing an existing creature creates another placement, not another creature.
    let duplicate_placement = client.ok(
        "token.create",
        json!({"mapId":map_id,"sourceKind":"creature","sourceId":instance_ids[1],
            "x":0.64,"y":0.29,"expectedRevision":revision}),
    );
    revision = self::revision(&duplicate_placement);
    assert_ne!(
        duplicate_placement["token"]["id"],
        tokens["tokens"][2]["id"]
    );
    assert_eq!(duplicate_placement["token"]["sourceId"], instance_ids[1]);
    assert_eq!(
        client.ok("creature.instance.list", json!({}))["instances"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let removed_duplicate = client.ok(
        "token.remove",
        json!({"mapId":map_id,"tokenId":duplicate_placement["token"]["id"],
            "expectedRevision":revision}),
    );
    revision = self::revision(&removed_duplicate);

    // Identity is resolved live.
    let rename = client.ok(
        "npc.update",
        json!({"npcId":npc_id,"name":"Niya Jade","expectedRevision":revision}),
    );
    revision = self::revision(&rename);
    assert_eq!(
        client.ok(
            "token.get",
            json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"]})
        )["token"]["name"],
        "Niya Jade"
    );

    // Establish a saved package, then prove a dirty-campaign preview does not
    // touch the database/WAL and that a creature-instance move changes only its
    // own placement.
    let saved_before_dirty = client.ok(
        "campaign.save",
        json!({"path":first_path,"expectedRevision":revision}),
    );
    revision = self::revision(&saved_before_dirty);
    assert_eq!(saved_before_dirty["dirty"], false);
    let goblin_update = client.ok(
        "creature.instance.update",
        json!({"instanceId":instance_ids[0],"name":"Goblin Alpha",
            "notes":"Moving through the cave.","expectedRevision":revision}),
    );
    revision = self::revision(&goblin_update);
    assert_eq!(client.ok("campaign.inspect", json!({}))["dirty"], true);
    let goblin_a_token_id = tokens["tokens"][1]["id"].as_str().unwrap().to_owned();
    let goblin_b_before = client.ok(
        "creature.instance.get",
        json!({"instanceId":instance_ids[1]}),
    )["instance"]
        .clone();
    let goblin_c_before = client.ok(
        "creature.instance.get",
        json!({"instanceId":instance_ids[2]}),
    )["instance"]
        .clone();
    let definition_before_move = client.ok(
        "creature.definition.get",
        json!({"definitionId":definition_id}),
    )["definition"]
        .clone();
    let npc_before_move = client.ok("npc.get", json!({"npcId":npc_id}))["npc"].clone();
    let other_placements_before = client.ok("token.list", json!({"mapId":map_id}))["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|token| token["id"] != goblin_a_token_id)
        .cloned()
        .collect::<Vec<_>>();
    let map_before_move = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    let mut map_metadata_before = map_before_move.clone();
    map_metadata_before
        .as_object_mut()
        .unwrap()
        .remove("tokens");
    let other_raw_tokens_before = map_before_move["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|token| token["id"] != goblin_a_token_id)
        .cloned()
        .collect::<Vec<_>>();
    let database_before_dirty_preview = std::fs::read(first_path.join("campaign.sqlite")).unwrap();
    let wal_before_dirty_preview = std::fs::read(first_path.join("campaign.sqlite-wal")).ok();
    let goblin_preview = client.ok(
        "token.previewMove",
        json!({"mapId":map_id,"tokenId":goblin_a_token_id,
            "points":[{"x":0.35,"y":0.2},{"x":0.45,"y":0.2}],
            "snap":true,"metric":"straight"}),
    );
    assert_eq!(
        goblin_preview["movement"]["original"],
        json!({"x":0.35,"y":0.2})
    );
    assert_eq!(
        goblin_preview["movement"]["ghost"],
        json!({"x":0.45,"y":0.2})
    );
    close(&goblin_preview["movement"]["total"], 10.0);
    assert_eq!(goblin_preview["token"]["x"], 0.35);
    assert_eq!(
        std::fs::read(first_path.join("campaign.sqlite")).unwrap(),
        database_before_dirty_preview,
        "dirty-campaign preview must not rewrite the saved database"
    );
    assert_eq!(
        std::fs::read(first_path.join("campaign.sqlite-wal")).ok(),
        wal_before_dirty_preview,
        "dirty-campaign preview must not add or change a WAL sidecar"
    );

    let goblin_moved = client.ok(
        "token.move",
        json!({"mapId":map_id,"tokenId":goblin_a_token_id,
            "points":[{"x":0.35,"y":0.2},{"x":0.45,"y":0.2}],
            "snap":true,"metric":"straight","expectedRevision":revision}),
    );
    revision = self::revision(&goblin_moved);
    assert_eq!(goblin_moved["moved"], true);
    assert_eq!(goblin_moved["token"]["x"], 0.45);
    assert_eq!(goblin_moved["token"]["y"], 0.2);
    assert_eq!(
        client.ok(
            "creature.instance.get",
            json!({"instanceId":instance_ids[1]}),
        )["instance"],
        goblin_b_before
    );
    assert_eq!(
        client.ok(
            "creature.instance.get",
            json!({"instanceId":instance_ids[2]}),
        )["instance"],
        goblin_c_before
    );
    assert_eq!(
        client.ok(
            "creature.definition.get",
            json!({"definitionId":definition_id}),
        )["definition"],
        definition_before_move
    );
    assert_eq!(
        client.ok("npc.get", json!({"npcId":npc_id}))["npc"],
        npc_before_move
    );
    assert_eq!(
        client.ok("token.list", json!({"mapId":map_id}))["tokens"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|token| token["id"] != goblin_a_token_id)
            .cloned()
            .collect::<Vec<_>>(),
        other_placements_before
    );
    let map_after_move = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    let mut map_metadata_after = map_after_move.clone();
    map_metadata_after.as_object_mut().unwrap().remove("tokens");
    assert_eq!(map_metadata_after, map_metadata_before);
    assert_eq!(
        map_after_move["tokens"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|token| token["id"] != goblin_a_token_id)
            .cloned()
            .collect::<Vec<_>>(),
        other_raw_tokens_before
    );

    let undo_goblin = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undo_goblin);
    assert_eq!(undo_goblin["label"], "Move token");
    assert_eq!(
        client.ok(
            "token.get",
            json!({"mapId":map_id,"tokenId":goblin_a_token_id}),
        )["token"]["x"],
        0.35
    );
    let redo_goblin = client.ok("history.redo", json!({"expectedRevision":revision}));
    revision = self::revision(&redo_goblin);
    assert_eq!(
        client.ok(
            "token.get",
            json!({"mapId":map_id,"tokenId":goblin_a_token_id}),
        )["token"]["x"],
        0.45
    );
    let undo_goblin_again = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undo_goblin_again);
    assert_eq!(
        client.ok(
            "token.get",
            json!({"mapId":map_id,"tokenId":goblin_a_token_id}),
        )["token"]["x"],
        0.35
    );

    // Preview is read-only and reports the ghost separately from the placement.
    let before_preview = client.ok("campaign.inspect", json!({}));
    let history_before_preview = client.ok("history.status", json!({}));
    let preview = client.ok(
        "token.previewMove",
        json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"],
            "points":[{"x":0.25,"y":0.2},{"x":0.45,"y":0.2},{"x":0.45,"y":0.4}],
            "snap":true,"metric":"straight"}),
    );
    assert_eq!(preview["revision"], revision);
    assert_eq!(preview["token"]["x"], 0.25);
    assert_eq!(preview["token"]["y"], 0.2);
    assert_eq!(preview["movement"]["original"], json!({"x":0.25,"y":0.2}));
    assert_eq!(preview["movement"]["ghost"], json!({"x":0.45,"y":0.4}));
    close(&preview["movement"]["total"], 30.0);
    close(&preview["movement"]["imageTotal"], 300.0);
    assert_eq!(preview["movement"]["units"], "feet");
    assert_eq!(preview["movement"]["segments"].as_array().unwrap().len(), 2);
    assert_eq!(preview["movement"]["snapped"], true);
    assert_eq!(client.ok("campaign.inspect", json!({})), before_preview);
    assert_eq!(
        client.ok("history.status", json!({})),
        history_before_preview
    );

    // Alternating-diagonal state continues across preview segments.
    let alternating = client.ok(
        "token.previewMove",
        json!({"mapId":map_id,"tokenId":tokens["tokens"][1]["id"],
            "points":[{"x":0.35,"y":0.2},{"x":0.45,"y":0.4},{"x":0.55,"y":0.6}],
            "snap":true,"metric":"square-alternating-diagonals"}),
    );
    close(&alternating["movement"]["total"], 3.0);
    assert_eq!(alternating["movement"]["units"], "cells");
    assert_eq!(
        alternating["movement"]["segments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|segment| segment["nextDiagonalCost"].clone())
            .collect::<Vec<_>>(),
        vec![json!(2), json!(1)]
    );

    // Snap off preserves an off-centre start and destination.
    let off_centre = client.ok(
        "token.create",
        json!({"mapId":map_id,"sourceKind":"creature","sourceId":instance_ids[1],
            "x":0.33,"y":0.22,"snap":false,"expectedRevision":revision}),
    );
    revision = self::revision(&off_centre);
    assert_eq!(off_centre["token"]["x"], 0.33);
    assert_eq!(off_centre["token"]["y"], 0.22);
    let off_preview = client.ok(
        "token.previewMove",
        json!({"mapId":map_id,"tokenId":off_centre["token"]["id"],
            "points":[{"x":0.33,"y":0.22},{"x":0.43,"y":0.22}],
            "snap":false,"metric":"straight"}),
    );
    assert_eq!(off_preview["movement"]["snapped"], false);
    close(&off_preview["movement"]["total"], 10.0);
    client.ok(
        "token.remove",
        json!({"mapId":map_id,"tokenId":off_centre["token"]["id"],
            "expectedRevision":revision}),
    );
    revision += 1;

    // The stored source and siblings remain unchanged by instance edits.
    assert_eq!(
        client.ok(
            "creature.definition.get",
            json!({"definitionId":definition_id}),
        )["definition"]["statblock"]["data"]["hitPoints"],
        7
    );
    assert_eq!(
        client.ok(
            "creature.instance.get",
            json!({"instanceId":instance_ids[1]}),
        )["instance"]["name"],
        "Goblin B"
    );

    let moved = client.ok(
        "token.move",
        json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"],
            "points":[{"x":0.25,"y":0.2},{"x":0.45,"y":0.2},{"x":0.45,"y":0.4}],
            "snap":true,"metric":"straight","expectedRevision":revision}),
    );
    revision = self::revision(&moved);
    assert_eq!(moved["moved"], true);
    assert_eq!(moved["token"]["x"], 0.45);
    assert_eq!(moved["token"]["y"], 0.4);
    assert_eq!(moved["movement"]["ghost"], json!({"x":0.45,"y":0.4}));
    close(&moved["movement"]["total"], 30.0);
    let undo = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undo);
    assert_eq!(undo["label"], "Move token");
    assert_eq!(
        client.ok(
            "token.get",
            json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"]})
        )["token"]["x"],
        0.25
    );
    let redo = client.ok("history.redo", json!({"expectedRevision":revision}));
    revision = self::revision(&redo);
    assert_eq!(
        client.ok(
            "token.get",
            json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"]})
        )["token"]["y"],
        0.4
    );

    // No-op move, start mismatch, and stale commits do not change accepted state.
    let before_noop = client.ok("campaign.inspect", json!({}));
    let history_before_noop = client.ok("history.status", json!({}));
    let noop = client.ok(
        "token.move",
        json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"],
            "points":[{"x":0.45,"y":0.4},{"x":0.45,"y":0.4}],
            "snap":true,"expectedRevision":revision}),
    );
    assert_eq!(noop["moved"], false);
    assert_eq!(noop["revision"], revision);
    assert_eq!(client.ok("campaign.inspect", json!({})), before_noop);
    assert_eq!(client.ok("history.status", json!({})), history_before_noop);
    assert_eq!(
        error_code(&client.request(
            "token.previewMove",
            json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"],
                "points":[{"x":0.15,"y":0.2},{"x":0.35,"y":0.2}],"snap":true}),
        )),
        "validation"
    );
    assert_eq!(
        error_code(&client.request(
            "token.move",
            json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"],
                "points":[{"x":0.45,"y":0.4},{"x":0.35,"y":0.2}],
                "snap":true,"expectedRevision":revision - 1}),
        )),
        "conflict"
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), before_noop);
    assert_eq!(client.ok("history.status", json!({})), history_before_noop);

    // Grid changes make earlier proposals stale.
    let visibility = client.ok(
        "map.configure",
        json!({"mapId":map_id,"grid":{"mode":"square","visible":false,
            "size":100.0,"offsetX":150.0,"offsetY":100.0,"orientation":"pointy"},
            "expectedRevision":revision}),
    );
    revision = self::revision(&visibility);
    assert_eq!(
        error_code(&client.request(
            "token.move",
            json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"],
                "points":[{"x":0.45,"y":0.4},{"x":0.35,"y":0.2}],
                "snap":true,"expectedRevision":revision - 1}),
        )),
        "conflict"
    );

    // None-grid preview is continuous and cell metrics are rejected.
    let none = client.ok(
        "map.configure",
        json!({"mapId":map_id,"grid":{"mode":"none","visible":false,"size":64.0,
            "offsetX":0.0,"offsetY":0.0,"orientation":"pointy"},
            "expectedRevision":revision}),
    );
    revision = self::revision(&none);
    let none_preview = client.ok(
        "token.previewMove",
        json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"],
            "points":[{"x":0.45,"y":0.4},{"x":0.55,"y":0.4}],
            "snap":true,"metric":"straight"}),
    );
    assert_eq!(none_preview["movement"]["snapped"], false);
    assert_eq!(none_preview["movement"]["ghost"], json!({"x":0.55,"y":0.4}));
    assert_eq!(
        error_code(&client.request(
            "token.previewMove",
            json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"],
                "points":[{"x":0.45,"y":0.4},{"x":0.55,"y":0.4}],
                "metric":"square-equal-diagonals","snap":true}),
        )),
        "validation"
    );

    // Both hex orientations resolve centres and path steps.
    let pointy = client.ok(
        "map.configure",
        json!({"mapId":map_id,"grid":{"mode":"hex","visible":true,"size":50.0,
            "offsetX":150.0,"offsetY":100.0,"orientation":"pointy"},"snap":true,
            "expectedRevision":revision}),
    );
    revision = self::revision(&pointy);
    let pointy_unsnapped = client.ok(
        "token.previewMove",
        json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"],
            "points":[{"x":0.45,"y":0.4},{"x":0.55,"y":0.4}],
            "snap":false,"metric":"straight"}),
    );
    assert_eq!(pointy_unsnapped["movement"]["snapped"], false);
    close(&pointy_unsnapped["movement"]["total"], 10.0);
    let pointy_token = client.ok(
        "token.create",
        json!({"mapId":map_id,"sourceKind":"creature","sourceId":instance_ids[2],
            "x":0.23660254037844385,"y":0.2,"snap":true,"expectedRevision":revision}),
    );
    revision = self::revision(&pointy_token);
    let pointy_preview = client.ok(
        "token.previewMove",
        json!({"mapId":map_id,"tokenId":pointy_token["token"]["id"],
            "points":[{"x":0.23660254037844385,"y":0.2},
                {"x":0.1933012701892219,"y":0.35}],
            "snap":true,"metric":"hex-steps"}),
    );
    close(&pointy_preview["movement"]["total"], 1.0);
    assert_eq!(pointy_preview["movement"]["units"], "cells");
    assert_eq!(pointy_preview["movement"]["grid"]["orientation"], "pointy");
    client.ok(
        "token.remove",
        json!({"mapId":map_id,"tokenId":pointy_token["token"]["id"],
            "expectedRevision":revision}),
    );
    revision += 1;

    let flat = client.ok(
        "map.configure",
        json!({"mapId":map_id,"grid":{"mode":"hex","visible":true,"size":50.0,
            "offsetX":150.0,"offsetY":100.0,"orientation":"flat"},"snap":true,
            "expectedRevision":revision}),
    );
    revision = self::revision(&flat);
    let flat_unsnapped = client.ok(
        "token.previewMove",
        json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"],
            "points":[{"x":0.45,"y":0.4},{"x":0.55,"y":0.4}],
            "snap":false,"metric":"straight"}),
    );
    assert_eq!(flat_unsnapped["movement"]["snapped"], false);
    close(&flat_unsnapped["movement"]["total"], 10.0);
    let flat_token = client.ok(
        "token.create",
        json!({"mapId":map_id,"sourceKind":"creature","sourceId":instance_ids[2],
            "x":0.225,"y":0.28660254037844385,"snap":true,"expectedRevision":revision}),
    );
    revision = self::revision(&flat_token);
    let flat_preview = client.ok(
        "token.previewMove",
        json!({"mapId":map_id,"tokenId":flat_token["token"]["id"],
            "points":[{"x":0.225,"y":0.28660254037844385},
                {"x":0.15,"y":0.3732050807568877}],
            "snap":true,"metric":"hex-steps"}),
    );
    close(&flat_preview["movement"]["total"], 1.0);
    assert_eq!(flat_preview["movement"]["grid"]["orientation"], "flat");
    client.ok(
        "token.remove",
        json!({"mapId":map_id,"tokenId":flat_token["token"]["id"],
            "expectedRevision":revision}),
    );
    revision += 1;

    // Removal and map deletion leave creature identity intact; undo restores placements.
    let removed_token_id = tokens["tokens"][1]["id"].as_str().unwrap().to_owned();
    let removed = client.ok(
        "token.remove",
        json!({"mapId":map_id,"tokenId":removed_token_id,"expectedRevision":revision}),
    );
    revision = self::revision(&removed);
    assert_eq!(removed["removed"], true);
    assert_eq!(
        error_code(&client.request(
            "token.move",
            json!({"mapId":map_id,"tokenId":removed_token_id,
                "points":[{"x":0.35,"y":0.2},{"x":0.45,"y":0.2}],
                "expectedRevision":revision - 1}),
        )),
        "conflict"
    );
    assert_eq!(
        client.ok("creature.instance.list", json!({}))["instances"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        client.ok(
            "creature.definition.get",
            json!({"definitionId":definition_id})
        )["definition"]["name"],
        "Goblin"
    );
    let undo_remove = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undo_remove);
    assert_eq!(
        client.ok(
            "token.get",
            json!({"mapId":map_id,"tokenId":removed_token_id})
        )["token"]["id"],
        removed_token_id
    );

    // Delete/undo a map restores placements but never deletes creature identity.
    let deleted_map = client.ok(
        "record.deletePermanent", json!({"target":{"kind":"map","id":map_id},"expectedRevision":revision,"confirmation":{"target":{"kind":"map","id":map_id},"confirmed":true}}),
    );
    revision = self::revision(&deleted_map);
    assert_eq!(
        error_code(&client.request("token.list", json!({"mapId":map_id}))),
        "not_found"
    );
    assert_eq!(
        client.ok("creature.instance.list", json!({}))["instances"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let undo_map_delete = client.ok("history.undo", json!({"expectedRevision":revision}));
    revision = self::revision(&undo_map_delete);
    assert_eq!(
        client.ok("token.list", json!({"mapId":map_id}))["tokens"]
            .as_array()
            .unwrap()
            .len(),
        4
    );

    // Uncalibrated maps still preview image-space movement.
    let map_two = client.ok(
        "map.create",
        json!({"name":"Open field","kind":"Battle",
            "image":{"type":"img","url":"data:image/png;base64,bWFwMg=="},
            "width":1000,"height":500,"expectedRevision":revision}),
    );
    revision = self::revision(&map_two);
    let map_two_id = map_two["map"]["id"].as_str().unwrap().to_owned();
    let open_token = client.ok(
        "token.create",
        json!({"mapId":map_two_id,"sourceKind":"npc","sourceId":npc_id,
            "x":0.2,"y":0.2,"snap":false,"expectedRevision":revision}),
    );
    revision = self::revision(&open_token);
    let open_preview = client.ok(
        "token.previewMove",
        json!({"mapId":map_two_id,"tokenId":open_token["token"]["id"],
            "points":[{"x":0.2,"y":0.2},{"x":0.4,"y":0.2}],
            "snap":false,"metric":"straight"}),
    );
    assert_eq!(open_preview["movement"]["units"], "imagePixels");
    close(&open_preview["movement"]["total"], 200.0);
    let before_map_two_calibration = revision;
    let map_two_calibration = client.ok(
        "map.calibrate",
        json!({"mapId":map_two_id,"pointA":{"x":0.1,"y":0.5},
            "pointB":{"x":0.2,"y":0.5},"knownDistance":10,"units":"feet",
            "expectedRevision":revision}),
    );
    revision = self::revision(&map_two_calibration);
    assert_eq!(
        error_code(&client.request(
            "token.move",
            json!({"mapId":map_two_id,"tokenId":open_token["token"]["id"],
                "points":[{"x":0.2,"y":0.2},{"x":0.4,"y":0.2}],
                "snap":false,"expectedRevision":before_map_two_calibration}),
        )),
        "conflict"
    );
    let physical_open_preview = client.ok(
        "token.previewMove",
        json!({"mapId":map_two_id,"tokenId":open_token["token"]["id"],
            "points":[{"x":0.2,"y":0.2},{"x":0.4,"y":0.2}],
            "snap":false,"metric":"straight"}),
    );
    assert_eq!(physical_open_preview["movement"]["units"], "feet");
    close(&physical_open_preview["movement"]["total"], 20.0);
    let overflow_calibration = client.ok(
        "map.calibrate",
        json!({"mapId":map_two_id,"pointA":{"x":0.1,"y":0.5},
            "pointB":{"x":0.2,"y":0.5},"knownDistance":1e308,"units":"feet",
            "expectedRevision":revision}),
    );
    revision = self::revision(&overflow_calibration);
    let overflow_preview = client.request(
        "token.previewMove",
        json!({"mapId":map_two_id,"tokenId":open_token["token"]["id"],
            "points":[{"x":0.2,"y":0.2},{"x":0.4,"y":0.2}],
            "snap":false,"metric":"straight"}),
    );
    assert_eq!(error_code(&overflow_preview), "validation");
    assert!(
        overflow_preview["error"]["message"]
            .as_str()
            .unwrap()
            .contains("numeric range"),
        "{overflow_preview}"
    );

    // Missing token artwork is reported without mutating the source record.
    let artless = client.ok(
        "npc.create",
        json!({"name":"Artless","expectedRevision":revision}),
    );
    revision = self::revision(&artless);
    let artless_id = artless["npc"]["id"].as_str().unwrap().to_owned();
    let artless_token = client.ok(
        "token.create",
        json!({"mapId":map_two_id,"sourceKind":"npc","sourceId":artless_id,
            "x":0.6,"y":0.2,"snap":false,"expectedRevision":revision}),
    );
    revision = self::revision(&artless_token);
    assert_eq!(artless_token["token"]["available"], true);
    assert_eq!(artless_token["token"]["hasArtwork"], false);

    // Read-only previews do not alter clean or dirty state.
    let before_final_queries = client.ok("campaign.inspect", json!({}));
    let history_before_final_queries = client.ok("history.status", json!({}));
    client.ok(
        "token.previewMove",
        json!({"mapId":map_id,"tokenId":tokens["tokens"][2]["id"],
            "points":[{"x":0.45,"y":0.2},{"x":0.55,"y":0.2}],
            "snap":false,"metric":"straight"}),
    );
    assert_eq!(
        client.ok("campaign.inspect", json!({})),
        before_final_queries
    );
    assert_eq!(
        client.ok("history.status", json!({})),
        history_before_final_queries
    );

    let saved = client.ok(
        "campaign.save",
        json!({"path":first_path,"expectedRevision":revision}),
    );
    assert_eq!(saved["dirty"], false);
    assert_eq!(self::revision(&saved), revision + 1);
    let saved_campaign = saved["campaign"].clone();
    let database_before_queries = std::fs::read(first_path.join("campaign.sqlite")).unwrap();
    let wal_before_queries = std::fs::read(first_path.join("campaign.sqlite-wal")).ok();
    client.close();
    std::fs::rename(&first_path, &moved_path).unwrap();

    let mut reopened = Client::new();
    let loaded = reopened.ok(
        "campaign.open",
        json!({"path":moved_path,"expectedRevision":0}),
    );
    let loaded_revision = self::revision(&loaded);
    assert_eq!(loaded["dirty"], false);
    assert_eq!(
        loaded["campaign"]["creatureDefinitions"],
        saved_campaign["creatureDefinitions"]
    );
    assert_eq!(
        loaded["campaign"]["creatureInstances"],
        saved_campaign["creatureInstances"]
    );
    assert_eq!(loaded["campaign"]["maps"], saved_campaign["maps"]);
    assert_eq!(
        loaded["campaign"]["maps"][0]["tokens"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    let reopened_tokens = reopened.ok("token.list", json!({"mapId":map_id}));
    assert_eq!(reopened_tokens["tokens"][0]["name"], "Niya Jade");
    assert_eq!(reopened_tokens["tokens"][1]["name"], "Goblin Alpha");
    assert_eq!(reopened_tokens["tokens"][1]["hasArtwork"], true);
    assert_eq!(
        reopened.ok(
            "creature.definition.get",
            json!({"definitionId":definition_id})
        )["definition"]["statblock"]["data"]["hitPoints"],
        7
    );
    assert_eq!(
        reopened.ok("creature.instance.list", json!({}))["instances"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let before_reopen_queries = reopened.ok("campaign.inspect", json!({}));
    let history_before_reopen_queries = reopened.ok("history.status", json!({}));
    let reopened_preview = reopened.ok(
        "token.previewMove",
        json!({"mapId":map_id,"tokenId":tokens["tokens"][0]["id"],
            "points":[{"x":0.45,"y":0.4},{"x":0.55,"y":0.4}],
            "snap":false,"metric":"straight"}),
    );
    assert_eq!(reopened_preview["revision"], loaded_revision);
    assert_eq!(
        reopened_preview["movement"]["ghost"],
        json!({"x":0.55,"y":0.4})
    );
    assert_eq!(
        reopened.ok("campaign.inspect", json!({})),
        before_reopen_queries
    );
    assert_eq!(
        reopened.ok("history.status", json!({})),
        history_before_reopen_queries
    );
    assert_eq!(
        reopened.ok("history.status", json!({}))["history"]["canUndo"],
        false
    );
    assert_eq!(
        std::fs::read(moved_path.join("campaign.sqlite")).unwrap(),
        database_before_queries,
        "previews must not rewrite the saved database"
    );
    assert_eq!(
        std::fs::read(moved_path.join("campaign.sqlite-wal")).ok(),
        wal_before_queries,
        "previews must not add or change a WAL sidecar"
    );

    // Another campaign cannot see the first campaign's identities.
    reopened.ok(
        "campaign.new",
        json!({"name":"Other campaign","expectedRevision":loaded_revision}),
    );
    assert_eq!(
        reopened.ok("creature.definition.list", json!({}))["definitions"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        error_code(&reopened.request(
            "creature.instance.get",
            json!({"instanceId":instance_ids[0]}),
        )),
        "not_found"
    );
    assert_eq!(
        error_code(&reopened.request("token.list", json!({"mapId":map_id}),)),
        "not_found"
    );
    reopened.close();
}

fn presenter_params(client: &mut Client) -> Value {
    let status = client.ok("presentation.status", json!({}));
    json!({
        "campaignId":status["campaignId"],
        "expectedPresentationRevision":status["presentationRevision"]
    })
}

fn presenter_action(client: &mut Client, method: &str) -> Value {
    let params = presenter_params(client);
    client.ok(method, params)
}

fn presenter_stage(client: &mut Client, selection: Value) -> Value {
    let mut params = presenter_params(client);
    params["selection"] = selection;
    client.ok("presentation.stage", params)
}

fn workspace_params(status: &Value, action: Value) -> Value {
    json!({
        "campaignId":status["campaignId"],
        "expectedWorkspaceRevision":status["workspaceRevision"],
        "action":action,
    })
}

fn workspace_action(client: &mut Client, action: Value) -> Value {
    let status = client.ok("workspace.status", json!({}));
    client.ok("workspace.apply", workspace_params(&status, action))
}

fn active_workspace_tab(status: &Value) -> &Value {
    fn find(node: &Value, pane_id: u64) -> Option<&Value> {
        if node["kind"] == "pane" {
            return (node["id"].as_u64() == Some(pane_id))
                .then(|| {
                    node["tabs"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|tab| tab["id"] == node["activeTab"])
                })
                .flatten();
        }
        find(&node["first"], pane_id).or_else(|| find(&node["second"], pane_id))
    }
    let working = &status["state"]["working"];
    find(&working["tree"], working["focusedPane"].as_u64().unwrap()).expect("active tab")
}

#[test]
fn typed_gm_workspace_is_independently_checkpointed_and_restored() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("workspace.campaign");
    let mut client = Client::new();
    let discovery = client.ok("system.describe", json!({}));
    assert!(discovery["queries"]
        .as_array()
        .unwrap()
        .contains(&json!("workspace.status")));
    assert!(discovery["mutations"]
        .as_array()
        .unwrap()
        .contains(&json!("workspace.apply")));
    assert!(discovery["methods"]["workspace.apply"]["properties"]["action"].is_object());
    assert_eq!(
        error_code(&client.request("workspace.status", json!({}))),
        "no_campaign"
    );
    let created = client.ok(
        "campaign.new",
        json!({"name":"GM workspace","expectedRevision":0}),
    );
    let npc = client.ok(
        "npc.create",
        json!({"name":"Scout","expectedRevision":revision(&created)}),
    );
    let npc_id = npc["npc"]["id"].as_str().unwrap();
    let map = client.ok(
        "map.create",
        json!({
            "name":"Village","kind":"City","width":100,"height":100,
            "image":{"type":"img","url":"data:image/png;base64,bWFw"},"party":null,
            "expectedRevision":revision(&npc)
        }),
    );
    let map_id = map["map"]["id"].as_str().unwrap();
    let npc_destination = json!({"kind":"record","recordKind":"npc","recordId":npc_id});
    let map_destination = json!({"kind":"record","recordKind":"map","recordId":map_id});
    let items_destination = json!({"kind":"directory","directory":"items"});
    let initial = client.ok("workspace.status", json!({}));
    assert_eq!(initial["persisted"], false);
    let initial_layout = initial["state"]["activeLayout"].clone();
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let opened = workspace_action(
        &mut client,
        json!({"kind":"open","destination":npc_destination}),
    );
    let npc_tab = active_workspace_tab(&opened)["id"].clone();
    let npc_pane = opened["state"]["working"]["focusedPane"].clone();
    let opened = workspace_action(
        &mut client,
        json!({"kind":"open","destination":map_destination}),
    );
    let map_tab = active_workspace_tab(&opened)["id"].clone();
    let split = workspace_action(
        &mut client,
        json!({
            "kind":"split","tabId":map_tab,"targetPaneId":npc_pane,"axis":"horizontal","side":"after"
        }),
    );
    assert_eq!(split["state"]["working"]["tree"]["kind"], "split");
    let split_id = split["state"]["working"]["tree"]["id"].clone();
    workspace_action(
        &mut client,
        json!({"kind":"resize","splitId":split_id,"ratio":0.3}),
    );
    let positioned = workspace_action(
        &mut client,
        json!({
            "kind":"setPosition","tabId":map_tab,
            "position":{"camera":{"x":-0.2,"y":0.75,"zoom":2.5},"scrollY":90}
        }),
    );
    let map_position = active_workspace_tab(&positioned)["position"].clone();
    assert_eq!(positioned["state"]["history"].as_array().unwrap().len(), 2);
    assert_eq!(
        workspace_action(&mut client, json!({"kind":"focus","tabId":map_tab})),
        positioned
    );
    assert_eq!(
        error_code(&client.request(
            "workspace.apply",
            workspace_params(&initial, json!({"kind":"saveLayout"}))
        )),
        "conflict"
    );
    for (action, code) in [
        (json!({"kind":"saveLayout","hidden":true}), "invalid_params"),
        (
            json!({"kind":"resize","splitId":split_id,"ratio":5}),
            "validation",
        ),
        (
            json!({"kind":"open","destination":{"kind":"record","recordKind":"map","recordId":"missing"}}),
            "validation",
        ),
    ] {
        assert_eq!(
            error_code(&client.request("workspace.apply", workspace_params(&positioned, action))),
            code
        );
        assert_eq!(client.ok("workspace.status", json!({})), positioned);
    }
    let named = workspace_action(&mut client, json!({"kind":"saveLayout"}));
    assert_eq!(named["layoutDirty"], false);
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);
    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&before)}),
    );
    let persisted = client.ok("workspace.status", json!({}));
    assert_eq!(persisted["persisted"], true);
    assert_eq!(persisted["state"], named["state"]);
    assert_eq!(persisted["workspaceRevision"], named["workspaceRevision"]);
    client.close();

    let mut client = Client::new();
    let reopened = client.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(reopened["campaign"], saved["campaign"]);
    let restored = client.ok("workspace.status", json!({}));
    assert_eq!(restored["state"], persisted["state"]);
    assert_eq!(restored["persisted"], true);
    presenter_stage(&mut client, json!({"kind":"npc","npcId":npc_id}));
    let presenting = presenter_action(&mut client, "presentation.play");
    let live_before = client.ok("presentation.live", json!({}));
    client.ok(
        "npc.update",
        json!({"npcId":npc_id,"name":"Unsaved rename","expectedRevision":revision(&reopened)}),
    );
    let dirty = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    workspace_action(&mut client, json!({"kind":"focus","tabId":npc_tab}));
    let closed = workspace_action(&mut client, json!({"kind":"close","tabId":map_tab}));
    assert_eq!(closed["state"]["working"]["tree"]["kind"], "pane");
    assert_eq!(closed["state"]["history"].as_array().unwrap().len(), 3);
    let backed = workspace_action(&mut client, json!({"kind":"navigate","direction":"back"}));
    assert_eq!(
        active_workspace_tab(&backed)["destination"],
        map_destination
    );
    assert_eq!(active_workspace_tab(&backed)["position"], map_position);
    let new_visit = workspace_action(
        &mut client,
        json!({"kind":"open","destination":items_destination}),
    );
    assert_eq!(new_visit["canGoForward"], false);
    assert_eq!(new_visit["layoutDirty"], true);
    assert_eq!(
        error_code(&client.request(
            "workspace.apply",
            workspace_params(
                &new_visit,
                json!({
                    "kind":"createLayout","name":"Run"
                })
            )
        )),
        "validation"
    );
    assert_eq!(
        workspace_action(
            &mut client,
            json!({"kind":"createLayout","name":"Run","disposition":"keepEditing"})
        ),
        new_visit
    );
    let run = workspace_action(&mut client, json!({"kind":"saveLayoutAs","name":"Run"}));
    let run_id = run["state"]["activeLayout"].clone();
    assert_ne!(run_id, initial_layout);
    assert_eq!(run["layoutDirty"], false);
    workspace_action(
        &mut client,
        json!({"kind":"setSidebar","open":false,"width":320}),
    );
    let original = workspace_action(
        &mut client,
        json!({
            "kind":"switchLayout","layoutId":initial_layout,"disposition":"discard"
        }),
    );
    assert_eq!(original["state"]["working"], named["state"]["working"]);
    let run = workspace_action(
        &mut client,
        json!({"kind":"switchLayout","layoutId":run_id}),
    );
    assert_eq!(active_workspace_tab(&run)["destination"], items_destination);
    let final_state = workspace_action(
        &mut client,
        json!({"kind":"setSidebar","open":false,"width":300}),
    );
    assert_eq!(final_state["layoutDirty"], true);
    assert_eq!(client.ok("campaign.inspect", json!({})), dirty);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("presentation.live", json!({})), live_before);
    assert_eq!(
        client.ok("presentation.status", json!({}))["presentationRevision"],
        presenting["presentationRevision"]
    );

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    let copy = {
        let copy = folder.path().join("workspace-copy.campaign");
        client.ok(
            "campaign.saveCopy",
            json!({"path":copy,"expectedRevision":revision(&dirty)}),
        );
        copy
    };
    client.close(); // EOF discards authoring edits, but not the workspace checkpoint.
    let mut client = Client::new();
    let reopened = client.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(reopened["campaign"]["npcs"][0]["name"], "Scout");
    let status = client.ok("workspace.status", json!({}));
    assert_eq!(status["state"], final_state["state"]);
    assert_eq!(status["persisted"], true);
    assert_eq!(status["layoutDirty"], true); // package persistence does not overwrite named layout
    assert_eq!(client.ok("presentation.live", json!({})), Value::Null);
    let stale = workspace_params(&status, json!({"kind":"saveLayout"}));
    client.ok(
        "campaign.new",
        json!({"name":"Other","expectedRevision":revision(&reopened)}),
    );
    assert_eq!(
        error_code(&client.request("workspace.apply", stale)),
        "conflict"
    );
    let other = client.ok("workspace.status", json!({}));
    assert_eq!(other["state"]["layouts"].as_array().unwrap().len(), 1);
    assert_eq!(other["state"]["working"]["tree"]["tabs"], json!([]));
    assert!(
        other["workspaceRevision"].as_u64().unwrap()
            > status["workspaceRevision"].as_u64().unwrap()
    );
    client.close();
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let mut copied = Client::new();
        let result = copied.ok("campaign.open", json!({"path":copy,"expectedRevision":0}));
        assert_eq!(result["campaign"]["npcs"][0]["name"], "Scout");
        assert_eq!(
            copied.ok("workspace.status", json!({}))["state"],
            final_state["state"]
        );
        copied.close();
    }
}

#[test]
fn workspace_can_recover_when_an_unsaved_record_was_discarded() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("workspace-missing-record.campaign");
    let mut client = Client::new();
    client.ok(
        "campaign.new",
        json!({"name":"Unfinished","expectedRevision":0}),
    );
    let npc = client.ok(
        "npc.create",
        json!({"name":"Saved Scout","expectedRevision":1}),
    );
    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&npc)}),
    );
    let unsaved = client.ok(
        "npc.create",
        json!({"name":"Draft Scout","expectedRevision":revision(&saved)}),
    );
    let first_destination = json!({"kind":"record","recordKind":"npc","recordId":npc["npc"]["id"]});
    let missing_destination =
        json!({"kind":"record","recordKind":"npc","recordId":unsaved["npc"]["id"]});
    workspace_action(
        &mut client,
        json!({"kind":"open","destination":first_destination}),
    );
    let draft_tab = workspace_action(
        &mut client,
        json!({"kind":"open","destination":missing_destination}),
    );
    let draft_tab_id = active_workspace_tab(&draft_tab)["id"].clone();
    client.close();
    let mut client = Client::new();
    client.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(
        client.ok("npc.list", json!({}))["npcs"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let status = client.ok("workspace.status", json!({}));
    // Retain the unavailable view identity for explicit closure; never
    // manufacture the unsaved record or let navigation focus a missing one.
    assert_eq!(
        active_workspace_tab(&status)["destination"],
        missing_destination
    );
    assert_eq!(
        error_code(&client.request(
            "workspace.apply",
            workspace_params(
                &status,
                json!({
                    "kind":"focus","tabId":draft_tab_id
                })
            )
        )),
        "validation"
    );
    let backed = workspace_action(&mut client, json!({"kind":"navigate","direction":"back"}));
    assert_eq!(
        active_workspace_tab(&backed)["destination"],
        first_destination
    );
    assert_eq!(backed["canGoForward"], false);
    let closed = workspace_action(&mut client, json!({"kind":"close","tabId":draft_tab_id}));
    assert_eq!(
        closed["state"]["working"]["tree"]["tabs"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(client.ok("campaign.inspect", json!({}))["dirty"], false);
    client.close();
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn verified_save_copy_preserves_committed_campaign_and_checkpoint_without_touching_source() {
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("source.campaign");
    #[cfg(unix)]
    let backup_parent = folder.path().join("GM's \"quoted\" backups");
    #[cfg(not(unix))]
    let backup_parent = folder.path().join("GM's backups");
    std::fs::create_dir(&backup_parent).unwrap();
    let destination = backup_parent.join("copy.campaign");
    let method = "campaign.saveCopy";
    let mut client = Client::new();
    let discovery = client.ok("system.describe", json!({}));
    assert!(discovery["mutations"]
        .as_array()
        .unwrap()
        .contains(&json!(method)));
    assert_eq!(
        discovery["methods"][method]["properties"]["path"]["type"],
        "string"
    );
    assert_eq!(
        error_code(&client.request(method, json!({"path":destination,"expectedRevision":0}))),
        "no_campaign"
    );
    let created = client.ok(
        "campaign.new",
        json!({"name":"Backup fixture","expectedRevision":0}),
    );
    assert_eq!(
        error_code(&client.request(
            method,
            json!({"path":destination,"expectedRevision":revision(&created)})
        )),
        "no_storage"
    );
    assert!(!destination.exists());
    let saved = client.ok(
        "campaign.save",
        json!({"path":source,"expectedRevision":revision(&created)}),
    );
    let npc = client.ok(
        "npc.create",
        json!({"name":"Courier","expectedRevision":revision(&saved)}),
    );
    let npc_id = npc["npc"]["id"].as_str().unwrap();

    let portrait = concat!(
        "data:image/png;base64,",
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII="
    );
    let note_image = "data:image/png;base64,cHJpdmF0ZS1ub3Rl";
    let portrait_asset = client.ok("asset.import", json!({"data":portrait}));
    let portrait_url = portrait_asset["url"].as_str().unwrap();
    let note_asset = client.ok("asset.import", json!({"data":note_image}));
    let note_url = note_asset["url"].as_str().unwrap();
    let orphan_asset = client.ok(
        "asset.import",
        json!({"data":"data:image/png;base64,ZW1wdHktb3JwaGFu"}),
    );
    let orphan_url = orphan_asset["url"].as_str().unwrap();
    // Unreferenced files are not part of the backup; a corrupt orphan does
    // not prevent a verified backup of the actual committed records.
    std::fs::write(source.join(orphan_url), b"corrupt orphan").unwrap();

    let mut dossier = npc["npc"]["presentation"].clone();
    dossier["playerDescription"] = json!("An old portrait.");
    dossier["portrait"] = json!({"type":"img","url":portrait_url});
    // The note image is shared with the banner; copy it exactly once.
    dossier["banner"] = json!({"type":"img","url":note_url});
    let edited = client.ok(
        "npc.update",
        json!({
            "npcId":npc_id,
            "presentation":dossier,
            "notes":[
                {"type":"p","children":[{"text":"Private saved note"}]},
                {"type":"img","url":note_url,"children":[{"text":""}]}
            ],
            "expectedRevision":revision(&npc)
        }),
    );
    let saved = client.ok(
        "campaign.save",
        json!({"expectedRevision":revision(&edited)}),
    );
    presenter_stage(&mut client, json!({"kind":"npc","npcId":npc_id}));
    presenter_action(&mut client, "presentation.play");
    presenter_action(&mut client, "presentation.pause");
    let frozen = json!({
        "kind":"npc","name":"Courier","description":"An old portrait.","portraitUrl":portrait
    });
    assert_eq!(client.ok("presentation.live", json!({})), frozen);

    // After this Save, the old portrait is referenced only by the frozen
    // checkpoint, not by any campaign record. It must still be copied.
    dossier["portrait"] = Value::Null;
    dossier["playerDescription"] = json!("A newer public description.");
    let edited = client.ok(
        "npc.update",
        json!({"npcId":npc_id,"presentation":dossier,"expectedRevision":revision(&saved)}),
    );
    let saved = client.ok(
        "campaign.save",
        json!({"expectedRevision":revision(&edited)}),
    );
    let next = json!({
        "kind":"npc","name":"Courier","description":"A newer public description.","portraitUrl":null
    });
    assert_eq!(client.ok("presentation.status", json!({}))["next"], next);
    let dirty_asset = client.ok(
        "asset.import",
        json!({"data":"data:image/png;base64,ZGlydHktb25seQ=="}),
    );
    let dirty_url = dirty_asset["url"].as_str().unwrap();
    let edited = client.ok(
        "npc.update",
        json!({
            "npcId":npc_id,
            "name":"Unsaved name",
            "notes":[{"type":"img","url":dirty_url,"children":[{"text":""}]}],
            "expectedRevision":revision(&saved)
        }),
    );
    let state = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let presentation = client.ok("presentation.status", json!({}));
    assert_eq!(state["dirty"], true);
    assert_eq!(presentation["status"], "paused");
    // Paused presentation time continues to accrue; Save Copy cannot reset
    // or publish a frame, but time naturally advances between observations.
    let stable_presentation = |mut status: Value| {
        status.as_object_mut().unwrap().remove("elapsedMs");
        status
    };

    let revision = revision(&edited);
    assert_eq!(
        error_code(&client.request(
            method,
            json!({"path":destination,"expectedRevision":revision - 1})
        )),
        "conflict"
    );
    assert_eq!(
        error_code(&client.request(
            method,
            json!({"path":destination,"expectedRevision":revision,"includeUnsaved":true})
        )),
        "invalid_params"
    );
    let occupied = backup_parent.join("occupied.campaign");
    std::fs::write(&occupied, b"do not overwrite").unwrap();
    for invalid in [
        occupied.clone(),
        source.clone(),
        source.join("nested.campaign"),
        backup_parent.join("not-campaign"),
    ] {
        assert_eq!(
            error_code(
                &client.request(method, json!({"path":invalid,"expectedRevision":revision}))
            ),
            "storage"
        );
    }
    assert_eq!(std::fs::read(&occupied).unwrap(), b"do not overwrite");
    assert!(!source.join("nested.campaign").exists());

    let portrait_file = source.join(portrait_url);
    let original_bytes = std::fs::read(&portrait_file).unwrap();
    for corrupt in [false, true] {
        if corrupt {
            std::fs::write(&portrait_file, b"bad hash").unwrap();
        } else {
            std::fs::remove_file(&portrait_file).unwrap();
        }
        let response = client.request(
            method,
            json!({"path":destination,"expectedRevision":revision}),
        );
        assert_eq!(error_code(&response), "storage", "{response}");
        assert!(!destination.exists());
        assert_eq!(std::fs::read_dir(&backup_parent).unwrap().count(), 1);
        assert_eq!(client.ok("campaign.inspect", json!({})), state);
        assert_eq!(client.ok("history.status", json!({})), history);
        assert_eq!(
            stable_presentation(client.ok("presentation.status", json!({}))),
            stable_presentation(presentation.clone())
        );
        std::fs::write(&portrait_file, &original_bytes).unwrap();
    }

    let report = client.ok(
        method,
        json!({"path":destination,"expectedRevision":revision}),
    );
    assert_eq!(
        report,
        json!({
            "revision":revision,
            "copyPath":destination.canonicalize().unwrap(),
            "assetCount":2,
            "databaseVersion":30
        })
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), state);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(
        stable_presentation(client.ok("presentation.status", json!({}))),
        stable_presentation(presentation.clone())
    );
    assert_eq!(std::fs::read_dir(&backup_parent).unwrap().count(), 2);
    assert!(destination.join("campaign.sqlite").is_file());
    assert_eq!(
        std::fs::read(destination.join(portrait_url)).unwrap(),
        original_bytes
    );
    assert_eq!(
        std::fs::read(destination.join(note_url)).unwrap(),
        std::fs::read(source.join(note_url)).unwrap()
    );
    assert!(!destination.join(orphan_url).exists());
    assert!(!destination.join(dirty_url).exists());
    assert_eq!(
        std::fs::read_dir(destination.join("assets"))
            .unwrap()
            .count(),
        2
    );

    // The source is still locked. The moved copy opens independently.
    let mut reopened = Client::new();
    assert_eq!(
        error_code(&reopened.request("campaign.open", json!({"path":source,"expectedRevision":0}))),
        "storage"
    );
    let moved = folder.path().join("moved-copy.campaign");
    std::fs::rename(&destination, &moved).unwrap();
    let opened = reopened.ok("campaign.open", json!({"path":moved,"expectedRevision":0}));
    assert_eq!(opened["dirty"], false);
    assert_eq!(opened["campaign"]["id"], state["campaign"]["id"]);
    let record = reopened.ok("npc.get", json!({"npcId":npc_id}));
    assert_eq!(record["npc"]["name"], "Courier");
    assert_eq!(
        record["npc"]["notes"][0]["children"][0]["text"],
        "Private saved note"
    );
    assert_eq!(record["npc"]["notes"][1]["url"], note_image);
    assert_eq!(record["npc"]["presentation"]["portrait"], Value::Null);
    let restored = reopened.ok("presentation.status", json!({}));
    assert_eq!(restored["status"], "stopped");
    assert_eq!(restored["checkpointPaused"], true);
    assert_eq!(restored["live"], frozen);
    assert_eq!(restored["next"], next);
    assert!(restored["elapsedMs"].as_u64().unwrap() <= presentation["elapsedMs"].as_u64().unwrap());
    assert_eq!(
        presenter_action(&mut reopened, "presentation.play")["live"],
        frozen
    );
    assert_eq!(
        presenter_action(&mut reopened, "presentation.resume")["live"],
        next
    );
    reopened.close();
    client.close();

    // Unsaved source work was never saved by the copy; the original package
    // retains its saved records, hold frame and unreferenced preparation files.
    let mut original = Client::new();
    original.ok("campaign.open", json!({"path":source,"expectedRevision":0}));
    assert_eq!(
        original.ok("npc.get", json!({"npcId":npc_id}))["npc"],
        record["npc"]
    );
    assert_eq!(
        original.ok("presentation.status", json!({}))["live"],
        frozen
    );
    assert_eq!(
        std::fs::read(source.join(orphan_url)).unwrap(),
        b"corrupt orphan"
    );
    assert!(source.join(dirty_url).is_file());
    original.close();
}

#[test]
fn presentation_live_next_checkpoint_restore_is_saved_only_and_player_safe() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("presenter.campaign");
    let mut client = Client::new();
    let methods = client.ok("system.describe", json!({}));
    for method in [
        "presentation.stage",
        "presentation.layers.apply",
        "presentation.play",
        "presentation.pause",
        "presentation.resume",
        "presentation.discard",
        "presentation.stop",
        "presentation.new",
        "presentation.status",
        "presentation.live",
    ] {
        assert!(methods["methods"][method].is_object(), "{method}");
    }
    assert!(client.ok("presentation.live", json!({})).is_null());
    let created = client.ok(
        "campaign.new",
        json!({"name":"Presenter","expectedRevision":0}),
    );
    let params = presenter_params(&mut client);
    assert_eq!(
        error_code(&client.request("presentation.play", params)),
        "no_storage"
    );

    let npc = client.ok(
        "npc.create",
        json!({"name":"Niya","expectedRevision":revision(&created)}),
    );
    let npc_id = npc["npc"]["id"].as_str().unwrap();
    let selection = json!({"kind":"npc","npcId":npc_id});
    let location = client.ok(
        "location.create",
        json!({"name":"Harbor","expectedRevision":revision(&npc)}),
    );
    let faction = client.ok(
        "faction.create",
        json!({"name":"Wardens","expectedRevision":revision(&location)}),
    );
    let portrait = concat!(
        "data:image/png;base64,",
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII="
    );
    let mut dossier = npc["npc"]["presentation"].clone();
    dossier["playerDescription"] = json!("A courier.");
    dossier["portrait"] = json!({"type":"img","url":portrait});
    dossier["banner"] = json!({"type":"img","url":"data:image/png;base64,cHJpdmF0ZS1iYW5uZXI="});
    dossier["gmReference"] = gm_reference();
    dossier["statblock"]["data"] = json!({"armorClass":19});
    let updated = client.ok(
        "npc.update",
        json!({
            "npcId":npc_id,"presentation":dossier,
            "notes":[{"type":"p","children":[{"text":"PRIVATE SECRET"}]}],
            "expectedRevision":revision(&faction)
        }),
    );
    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&updated)}),
    );
    let state = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let first =
        json!({"kind":"npc","name":"Niya","description":"A courier.","portraitUrl":portrait});

    let staged = presenter_stage(&mut client, selection.clone());
    assert_eq!(staged["status"], "stopped");
    assert_eq!(staged["live"], first);
    assert!(client.ok("presentation.live", json!({})).is_null());
    let stale = presenter_params(&mut client);
    let playing = presenter_action(&mut client, "presentation.play");
    assert_eq!(playing["status"], "live");
    assert_eq!(client.ok("presentation.live", json!({})), first);
    assert_eq!(
        error_code(&client.request("presentation.pause", stale)),
        "conflict"
    );
    let mut wrong_campaign = presenter_params(&mut client);
    wrong_campaign["campaignId"] = json!("another-campaign");
    assert_eq!(
        error_code(&client.request("presentation.stop", wrong_campaign)),
        "conflict"
    );
    let mut invalid = presenter_params(&mut client);
    invalid["selection"] = json!({"kind":"npc","npcId":"missing"});
    assert_eq!(
        error_code(&client.request("presentation.stage", invalid)),
        "not_found"
    );
    let mut unsafe_params = presenter_params(&mut client);
    unsafe_params["selection"] = json!({"kind":"npc","npcId":npc_id,"includeNotes":true});
    assert_eq!(
        error_code(&client.request("presentation.stage", unsafe_params)),
        "invalid_params"
    );
    assert_eq!(client.ok("presentation.live", json!({})), first);
    assert_eq!(client.ok("campaign.inspect", json!({})), state);
    assert_eq!(client.ok("history.status", json!({})), history);

    // Authoring, including the stateless preview, cannot directly publish.
    dossier["playerDescription"] = json!("A trusted courier.");
    let edited = client.ok(
        "npc.update",
        json!({"npcId":npc_id,"presentation":dossier,
        "expectedRevision":revision(&saved)}),
    );
    assert_eq!(
        client.ok("presentation.npc", json!({"npcId":npc_id}))["description"],
        "A trusted courier."
    );
    assert_eq!(client.ok("presentation.live", json!({})), first);
    let saved = client.ok(
        "campaign.save",
        json!({"expectedRevision":revision(&edited)}),
    );
    let second = json!({"kind":"npc","name":"Niya","description":"A trusted courier.","portraitUrl":portrait});
    assert_eq!(client.ok("presentation.live", json!({})), second);
    let before_private =
        client.ok("presentation.status", json!({}))["presentationRevision"].clone();
    let private_edit = client.ok(
        "npc.update",
        json!({"npcId":npc_id,
        "notes":[{"type":"p","children":[{"text":"Changed PRIVATE SECRET"}]}],
        "expectedRevision":revision(&saved)}),
    );
    let saved = client.ok(
        "campaign.save",
        json!({"expectedRevision":revision(&private_edit)}),
    );
    assert_eq!(
        client.ok("presentation.status", json!({}))["presentationRevision"],
        before_private
    );
    assert_eq!(client.ok("presentation.live", json!({})), second);

    let paused = presenter_action(&mut client, "presentation.pause");
    assert_eq!(paused["status"], "paused");
    assert_eq!(paused["live"], second);
    assert_eq!(paused["next"], second);
    dossier["playerDescription"] = json!("A former courier.");
    dossier["portrait"] = Value::Null;
    let edited = client.ok(
        "npc.update",
        json!({"npcId":npc_id,"presentation":dossier,
        "expectedRevision":revision(&saved)}),
    );
    assert_eq!(client.ok("presentation.status", json!({}))["next"], second);
    let saved = client.ok(
        "campaign.save",
        json!({"expectedRevision":revision(&edited)}),
    );
    let third =
        json!({"kind":"npc","name":"Niya","description":"A former courier.","portraitUrl":null});
    assert_eq!(client.ok("presentation.status", json!({}))["next"], third);
    assert_eq!(client.ok("presentation.live", json!({})), second);

    // Discard really restores the held, old frame. An unrelated saved edit
    // cannot reconstruct it using the newer source record.
    let discarded = presenter_action(&mut client, "presentation.discard");
    assert_eq!(discarded["next"], second);
    let inventory = json!({"gold":7,"entries":[{"id":"loot","name":"Rope","kind":"item","quantity":1,"note":"Public"}]});
    let inv_edit = client.ok(
        "inventory.update",
        json!({"inventory":inventory,
        "expectedRevision":revision(&saved)}),
    );
    let saved = client.ok(
        "campaign.save",
        json!({"expectedRevision":revision(&inv_edit)}),
    );
    assert_eq!(client.ok("presentation.status", json!({}))["next"], second);
    assert_eq!(
        presenter_action(&mut client, "presentation.resume")["live"],
        second
    );
    presenter_action(&mut client, "presentation.pause");
    let location_frame = presenter_stage(
        &mut client,
        json!({"kind":"location","locationId":location["location"]["id"]}),
    );
    assert_eq!(
        location_frame["next"],
        json!({"kind":"location","name":"Harbor","description":"","imageUrl":null})
    );
    let faction_frame = presenter_stage(
        &mut client,
        json!({"kind":"faction","factionId":faction["faction"]["id"]}),
    );
    assert_eq!(
        faction_frame["next"],
        json!({"kind":"faction","name":"Wardens","description":"","imageUrl":null})
    );
    let inv_frame = json!({"kind":"inventory","inventory":inventory});
    assert_eq!(
        presenter_stage(&mut client, json!({"kind":"inventory"}))["next"],
        inv_frame
    );
    assert_eq!(client.ok("presentation.live", json!({})), second);
    assert_eq!(
        error_code(&client.request(
            "campaign.new",
            json!({"name":"Another","expectedRevision":revision(&saved)})
        )),
        "presentation_active"
    );

    // The process closes without stopping; only the last committed checkpoint
    // survives. Its old portrait is no longer referenced by the NPC record.
    client.close();
    let moved = folder.path().join("moved-presenter.campaign");
    std::fs::rename(path, &moved).unwrap();
    let mut reopened = Client::new();
    let opened = reopened.ok("campaign.open", json!({"path":moved,"expectedRevision":0}));
    let restored = reopened.ok("presentation.status", json!({}));
    assert_eq!(restored["status"], "stopped");
    assert_eq!(restored["checkpointPaused"], true);
    assert_eq!(restored["live"], second);
    assert_eq!(restored["next"], inv_frame);
    assert!(reopened.ok("presentation.live", json!({})).is_null());
    let restored_play = presenter_action(&mut reopened, "presentation.play");
    assert_eq!(restored_play["status"], "paused");
    assert_eq!(reopened.ok("presentation.live", json!({})), second);
    let resumed = presenter_action(&mut reopened, "presentation.resume");
    assert_eq!(resumed["status"], "live");
    assert_eq!(reopened.ok("presentation.live", json!({})), inv_frame);
    assert_eq!(
        presenter_action(&mut reopened, "presentation.stop")["status"],
        "stopped"
    );
    assert!(reopened.ok("presentation.live", json!({})).is_null());
    assert_eq!(
        presenter_action(&mut reopened, "presentation.play")["live"],
        inv_frame
    );
    let reset = presenter_action(&mut reopened, "presentation.new");
    assert_eq!(reset["status"], "live");
    assert_eq!(reset["live"], json!({"kind":"blank"}));
    presenter_action(&mut reopened, "presentation.stop");
    let old_params = presenter_params(&mut reopened);
    reopened.ok(
        "campaign.new",
        json!({"name":"Another","expectedRevision":revision(&opened)}),
    );
    assert_eq!(
        error_code(&reopened.request("presentation.play", old_params)),
        "conflict"
    );
    assert!(reopened.ok("presentation.live", json!({})).is_null());
    assert_eq!(
        reopened.ok("presentation.status", json!({}))["live"],
        json!({"kind":"blank"})
    );
    reopened.close();
}

#[test]
fn failed_presentation_checkpoint_write_preserves_live_and_authoring() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("failed-checkpoint.campaign");
    let mut client = Client::new();
    client.ok(
        "campaign.new",
        json!({"name":"Presenter","expectedRevision":0}),
    );
    let saved = client.ok("campaign.save", json!({"path":path,"expectedRevision":1}));
    let npc = client.ok(
        "npc.create",
        json!({"name":"Courier","expectedRevision":revision(&saved)}),
    );
    let npc_id = npc["npc"]["id"].as_str().unwrap();
    let portrait = concat!(
        "data:image/png;base64,",
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII="
    );
    let asset = client.ok("asset.import", json!({"data":portrait}));
    let mut dossier = npc["npc"]["presentation"].clone();
    dossier["portrait"] = json!({"type":"img","url":asset["url"]});
    let updated = client.ok(
        "npc.update",
        json!({"npcId":npc_id,"presentation":dossier,
        "expectedRevision":revision(&npc)}),
    );
    client.ok(
        "campaign.save",
        json!({"expectedRevision":revision(&updated)}),
    );
    presenter_stage(&mut client, json!({"kind":"npc","npcId":npc_id}));
    presenter_action(&mut client, "presentation.play");
    let before = client.ok("presentation.status", json!({}));
    let state = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let file = path.join(asset["url"].as_str().unwrap());
    let bytes = std::fs::read(&file).unwrap();
    std::fs::write(&file, b"corrupted asset").unwrap();

    // Attempting to checkpoint the same frozen image must detect the hash
    // mismatch before changing the in-memory presentation.
    let params = presenter_params(&mut client);
    assert_eq!(
        error_code(&client.request("presentation.pause", params)),
        "storage"
    );
    let after = client.ok("presentation.status", json!({}));
    assert_eq!(after["status"], "live");
    assert_eq!(
        after["presentationRevision"],
        before["presentationRevision"]
    );
    assert_eq!(after["live"], before["live"]);
    assert_eq!(after["next"], before["next"]);
    assert_eq!(client.ok("campaign.inspect", json!({})), state);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("presentation.live", json!({})), before["live"]);

    std::fs::write(file, bytes).unwrap();
    presenter_action(&mut client, "presentation.pause");
    presenter_action(&mut client, "presentation.stop");
    client.close();
    let mut reopened = Client::new();
    reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(
        presenter_action(&mut reopened, "presentation.play")["live"],
        before["live"]
    );
    assert_eq!(
        reopened.ok("presentation.status", json!({}))["status"],
        "paused"
    );
    reopened.close();
}

#[test]
fn prepare_real_image_files_without_campaign_mutation_and_reopen_map() {
    // Actual 3 x 2 still RGBA PNG, constructed from synthetic solid pixels.
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("prepared-map.campaign");
    let mut client = Client::new();

    let methods = client.ok("system.describe", json!({}));
    assert!(methods["queries"]
        .as_array()
        .unwrap()
        .contains(&json!("asset.prepareImage")));
    assert!(!methods["mutations"]
        .as_array()
        .unwrap()
        .contains(&json!("asset.prepareImage")));
    let empty = client.ok("campaign.inspect", json!({}));
    let prepared = client.ok("asset.prepareImage", json!({"base64":PNG}));
    assert_eq!(prepared["width"], 3);
    assert_eq!(prepared["height"], 2);
    let webp = prepared["dataUrl"].as_str().unwrap();
    let raw = webp.strip_prefix("data:image/webp;base64,").unwrap();
    assert_eq!(
        client.ok("asset.prepareImage", json!({"base64":raw})),
        prepared
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), empty);

    client.ok(
        "campaign.new",
        json!({"name":"Image fixture","expectedRevision":0}),
    );
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    assert_eq!(
        error_code(&client.request("asset.prepareImage", json!({"base64":"not valid base64"}))),
        "validation"
    );
    assert_eq!(
        error_code(&client.request("asset.prepareImage", json!({"base64":"PHN2Zy8+"}))),
        "validation"
    );
    assert_eq!(
        error_code(&client.request(
            "asset.prepareImage",
            json!({"base64":PNG,"expectedRevision":1})
        )),
        "invalid_params"
    );
    assert_eq!(
        client.ok("asset.prepareImage", json!({"base64":PNG})),
        prepared
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);

    let created = client.ok(
        "map.create",
        json!({"name":"Prepared map","kind":"City",
        "image":{"type":"img","url":webp},"width":prepared["width"],"height":prepared["height"],
        "expectedRevision":1}),
    );
    let map_id = created["map"]["id"].clone();
    client.ok("campaign.save", json!({"path":path,"expectedRevision":2}));
    let saved_state = client.ok("campaign.inspect", json!({}));
    let saved_history = client.ok("history.status", json!({}));
    let database = std::fs::read(path.join("campaign.sqlite")).unwrap();
    let assets = std::fs::read_dir(path.join("assets"))
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (entry.path(), std::fs::read(entry.path()).unwrap())
        })
        .collect::<Vec<_>>();
    assert_eq!(
        client.ok("asset.prepareImage", json!({"base64":PNG})),
        prepared
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), saved_state);
    assert_eq!(client.ok("history.status", json!({})), saved_history);
    assert_eq!(
        std::fs::read(path.join("campaign.sqlite")).unwrap(),
        database
    );
    assert_eq!(
        std::fs::read_dir(path.join("assets")).unwrap().count(),
        assets.len()
    );
    for (asset, bytes) in assets {
        assert_eq!(std::fs::read(asset).unwrap(), bytes);
    }
    client.close();

    assert_eq!(std::fs::read_dir(path.join("assets")).unwrap().count(), 1);
    let mut reopened = Client::new();
    reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    let map = reopened.ok("map.get", json!({"mapId":map_id}));
    assert_eq!(map["map"]["width"], 3);
    assert_eq!(map["map"]["height"], 2);
    assert_eq!(map["map"]["image"]["url"], webp);
    reopened.close();
}

// Actual asymmetric 4×4 PNG fixture: left half public blue, right half red.
// Media unit tests verify decoded pixels; this journey exercises the real host,
// immutable checkpoint assets, and the exact player-facing wire allowlist.
const MAP_FOG_FIXTURE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==";

fn edit_fixture_map(
    client: &mut Client,
    method: &str,
    map_id: &Value,
    rev: &mut u64,
    mut params: Value,
) -> Value {
    params["mapId"] = map_id.clone();
    params["expectedRevision"] = json!(*rev);
    let result = client.ok(method, params);
    *rev = revision(&result);
    result["map"].clone()
}

fn map_fog_fixture(client: &mut Client) -> (u64, Value, Value, Value, Value) {
    let mut rev = revision(&client.ok(
        "campaign.new",
        json!({"name":"Fog fixture","expectedRevision":0}),
    ));
    let location = client.ok(
        "location.create",
        json!({"name":"PRIVATE_LOCATION","expectedRevision":rev}),
    );
    rev = revision(&location);
    let npc = client.ok(
        "npc.create",
        json!({"name":"PRIVATE_NPC","expectedRevision":rev}),
    );
    rev = revision(&npc);
    let destination = client.ok("map.create", json!({"name":"PRIVATE_DESTINATION","kind":"Dungeon","image":{"type":"img","url":MAP_FOG_FIXTURE},"width":4,"height":4,"expectedRevision":rev}));
    rev = revision(&destination);
    let destination_id = destination["map"]["id"].clone();
    let map = client.ok("map.create", json!({
        "name":"PRIVATE_MAP_NAME","kind":"Dungeon",
        "image":{"type":"img","url":MAP_FOG_FIXTURE},"width":4,"height":4,
        "pins":[
            {"id":"PRIVATE_PIN_LEFT","x":0.25,"y":0.25,"label":"PRIVATE_PIN_LABEL","locationId":location["location"]["id"],"destinationMapId":destination_id},
            {"id":"PRIVATE_PIN_HIDDEN","x":0.125,"y":0.125,"label":"PRIVATE_HIDDEN_LABEL","locationId":location["location"]["id"],"destinationMapId":null},
            {"id":"PRIVATE_PIN_RIGHT","x":0.75,"y":0.25,"label":"PRIVATE_RIGHT_LABEL","locationId":location["location"]["id"],"destinationMapId":null}
        ],"party":{"x":0.25,"y":0.75},"expectedRevision":rev
    }));
    rev = revision(&map);
    let map_id = map["map"]["id"].clone();
    let left = client.ok("token.create", json!({"mapId":map_id,"sourceKind":"npc","sourceId":npc["npc"]["id"],"x":0.25,"y":0.5,"expectedRevision":rev}));
    rev = revision(&left);
    let right = client.ok("token.create", json!({"mapId":map_id,"sourceKind":"npc","sourceId":npc["npc"]["id"],"x":0.75,"y":0.5,"expectedRevision":rev}));
    rev = revision(&right);
    (
        rev,
        map_id,
        destination_id,
        left["token"]["id"].clone(),
        right["token"]["id"].clone(),
    )
}

#[test]
fn player_map_fog_visibility_and_frozen_checkpoint_are_private_and_persistent() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("fog.campaign");
    let mut client = Client::new();
    let (mut rev, map_id, destination_id, left_token, right_token) = map_fog_fixture(&mut client);
    rev = revision(&client.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    presenter_stage(&mut client, json!({"kind":"map","mapId":map_id}));
    presenter_action(&mut client, "presentation.play");
    let concealed = client.ok("presentation.live", json!({}));
    assert_eq!(
        concealed,
        json!({"kind":"map","title":"Map","width":4,"height":4,"imageUrl":concealed["imageUrl"],"markers":[]})
    );
    assert!(concealed["imageUrl"]
        .as_str()
        .unwrap()
        .starts_with("data:image/webp;base64,"));
    assert_ne!(concealed["imageUrl"], MAP_FOG_FIXTURE);
    let initial_map = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    let initial_history = client.ok("history.status", json!({}));
    let left_rect = json!({"min":{"x":0.0,"y":0.0},"max":{"x":0.5,"y":1.0}});
    assert_eq!(
        error_code(&client.request(
            "map.fog.paint",
            json!({"mapId":map_id,"mode":"reveal","rects":[left_rect],"expectedRevision":rev-1})
        )),
        "conflict"
    );
    assert_eq!(error_code(&client.request("map.fog.paint", json!({"mapId":map_id,"mode":"reveal","rects":[left_rect,{"min":{"x":0.0,"y":0.0},"max":{"x":2.0,"y":1.0}}],"expectedRevision":rev}))), "validation");
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"],
        initial_map
    );
    assert_eq!(client.ok("history.status", json!({})), initial_history);
    let revealed = edit_fixture_map(
        &mut client,
        "map.fog.paint",
        &map_id,
        &mut rev,
        json!({"mode":"reveal","rects":[left_rect]}),
    );
    let revealed_rev = rev;
    let revealed_history = client.ok("history.status", json!({}));
    assert_eq!(revealed_history["history"]["undoLabel"], "Reveal map fog");
    edit_fixture_map(
        &mut client,
        "map.fog.paint",
        &map_id,
        &mut rev,
        json!({"mode":"reveal","rects":[left_rect]}),
    );
    assert_eq!(rev, revealed_rev);
    assert_eq!(client.ok("history.status", json!({})), revealed_history);
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["visibility"],
        initial_map["visibility"]
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["visibility"],
        revealed["visibility"]
    );
    edit_fixture_map(
        &mut client,
        "map.visibility.setTitle",
        &map_id,
        &mut rev,
        json!({"publicTitle":"Lantern passage"}),
    );
    for (target, label) in [
        (
            json!({"kind":"pin","pinId":"PRIVATE_PIN_LEFT"}),
            json!("Door"),
        ),
        (
            json!({"kind":"pin","pinId":"PRIVATE_PIN_RIGHT"}),
            json!("Far door"),
        ),
        (json!({"kind":"token","tokenId":left_token}), Value::Null),
        (
            json!({"kind":"token","tokenId":right_token}),
            json!("Far marker"),
        ),
        (json!({"kind":"party"}), Value::Null),
    ] {
        edit_fixture_map(
            &mut client,
            "map.visibility.set",
            &map_id,
            &mut rev,
            json!({"target":target,"visible":true,"publicLabel":label}),
        );
    }
    // Neither unsaved changes nor reading a different map changes output.
    client.ok("map.get", json!({"mapId":destination_id}));
    assert_eq!(client.ok("presentation.live", json!({})), concealed);
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let partial = client.ok("presentation.live", json!({}));
    assert_eq!(
        partial,
        json!({
            "kind":"map","title":"Lantern passage","width":4,"height":4,"imageUrl":partial["imageUrl"],
            "markers":[{"kind":"pin","x":0.25,"y":0.25,"label":"Door"},
                {"kind":"token","x":0.25,"y":0.5,"label":null},{"kind":"party","x":0.25,"y":0.75}]
        })
    );
    assert_ne!(partial["imageUrl"], concealed["imageUrl"]);
    assert!(!partial.to_string().contains("PRIVATE_"));
    assert!(!partial
        .to_string()
        .contains(destination_id.as_str().unwrap()));
    assert!(!partial.to_string().contains(right_token.as_str().unwrap()));
    let presentation_revision =
        client.ok("presentation.status", json!({}))["presentationRevision"].clone();
    let mut private_edit = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    private_edit["pins"][1]["x"] = json!(0.2);
    private_edit["pins"][1]["label"] = json!("PRIVATE_CHANGED");
    rev = revision(&client.ok(
        "map.update",
        json!({"map":private_edit,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), partial);
    assert_eq!(
        client.ok("presentation.status", json!({}))["presentationRevision"],
        presentation_revision
    );

    presenter_action(&mut client, "presentation.pause");
    edit_fixture_map(
        &mut client,
        "map.fog.paint",
        &map_id,
        &mut rev,
        json!({"mode":"conceal","rects":[left_rect]}),
    );
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let next = client.ok("presentation.status", json!({}))["next"].clone();
    assert_eq!(
        next,
        json!({"kind":"map","title":"Lantern passage","width":4,"height":4,"imageUrl":concealed["imageUrl"],"markers":[]})
    );
    assert_eq!(client.ok("presentation.live", json!({})), partial);
    let expected_visibility =
        client.ok("map.get", json!({"mapId":map_id}))["map"]["visibility"].clone();
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    let backup = {
        let copy = folder.path().join("fog-copy.campaign");
        let result = client.ok(
            "campaign.saveCopy",
            json!({"path":copy,"expectedRevision":rev}),
        );
        assert_eq!(result["databaseVersion"], 30);
        // Shared original PNG plus frozen partial and fully concealed WebPs.
        assert_eq!(result["assetCount"], 3);
        copy
    };
    // EOF is not a new publication and must preserve the exact saved pause.
    assert_eq!(client.ok("campaign.inspect", json!({}))["revision"], rev);
    client.close();
    let moved = folder.path().join("moved-fog.campaign");
    std::fs::rename(path, &moved).unwrap();
    let mut reopen_paths = vec![moved];
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    reopen_paths.push(backup);
    for reopened_path in reopen_paths {
        let mut client = Client::new();
        client.ok(
            "campaign.open",
            json!({"path":reopened_path,"expectedRevision":0}),
        );
        assert_eq!(
            client.ok("map.get", json!({"mapId":map_id}))["map"]["visibility"],
            expected_visibility
        );
        let restored = client.ok("presentation.status", json!({}));
        assert_eq!(restored["status"], "stopped");
        assert_eq!(restored["checkpointPaused"], true);
        assert_eq!(restored["live"], partial);
        assert_eq!(restored["next"], next);
        assert_eq!(client.ok("presentation.live", json!({})), Value::Null);
        assert_eq!(
            presenter_action(&mut client, "presentation.play")["live"],
            partial
        );
        assert_eq!(
            presenter_action(&mut client, "presentation.resume")["live"],
            next
        );
        presenter_action(&mut client, "presentation.stop");
        client.close();
    }
}

#[test]
fn map_visibility_relink_cleanup_undo_and_failed_projection_are_atomic() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("fog-guard.campaign");
    let mut client = Client::new();
    let (mut rev, map_id, destination_id, left_token, _) = map_fog_fixture(&mut client);
    edit_fixture_map(
        &mut client,
        "map.fog.paint",
        &map_id,
        &mut rev,
        json!({"mode":"reveal","rects":[{"min":{"x":0.0,"y":0.0},"max":{"x":1.0,"y":1.0}}]}),
    );
    edit_fixture_map(
        &mut client,
        "map.visibility.set",
        &map_id,
        &mut rev,
        json!({"target":{"kind":"pin","pinId":"PRIVATE_PIN_LEFT"},"visible":true}),
    );
    edit_fixture_map(
        &mut client,
        "map.visibility.set",
        &map_id,
        &mut rev,
        json!({"target":{"kind":"token","tokenId":left_token},"visible":true}),
    );
    let original_map = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    let original_visibility = original_map["visibility"].clone();
    let mut tampered = original_map.clone();
    tampered["visibility"]["publicTitle"] = json!("Unauthorized");
    assert_eq!(
        error_code(&client.request("map.update", json!({"map":tampered,"expectedRevision":rev}))),
        "validation"
    );
    let mut art_change = original_map.clone();
    art_change["width"] = json!(5);
    assert_eq!(
        error_code(&client.request(
            "map.update",
            json!({"map":art_change,"expectedRevision":rev})
        )),
        "validation"
    );
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"],
        original_map
    );
    let mut legacy = original_map.clone();
    legacy.as_object_mut().unwrap().remove("visibility");
    legacy["name"] = json!("PRIVATE_RENAMED");
    rev = revision(&client.ok("map.update", json!({"map":legacy,"expectedRevision":rev})));
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["visibility"],
        original_visibility
    );
    let mut relink = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    relink["pins"][0]["destinationMapId"] = Value::Null;
    rev = revision(&client.ok("map.update", json!({"map":relink,"expectedRevision":rev})));
    assert!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["visibility"]["pins"]
            .as_object()
            .unwrap()
            .is_empty()
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["visibility"],
        original_visibility
    );
    rev = revision(&client.ok(
        "record.deletePermanent", json!({"target":{"kind":"map","id":destination_id},"expectedRevision":rev,"confirmation":{"target":{"kind":"map","id":destination_id},"confirmed":true}}),
    ));
    assert!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["visibility"]["pins"]
            .as_object()
            .unwrap()
            .is_empty()
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["visibility"],
        original_visibility
    );
    rev = revision(&client.ok(
        "token.remove",
        json!({"mapId":map_id,"tokenId":left_token,"expectedRevision":rev}),
    ));
    assert!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["visibility"]["tokens"]
            .as_object()
            .unwrap()
            .is_empty()
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["visibility"],
        original_visibility
    );
    rev = revision(&client.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    presenter_stage(&mut client, json!({"kind":"map","mapId":map_id}));
    presenter_action(&mut client, "presentation.play");
    let live = client.ok("presentation.live", json!({}));
    let preview_revision =
        client.ok("presentation.status", json!({}))["presentationRevision"].clone();
    let mut replacement = edit_fixture_map(
        &mut client,
        "map.visibility.reset",
        &map_id,
        &mut rev,
        json!({}),
    );
    // A legacy-compatible stored data URL need not be a decodable image; it
    // cannot be used for player output. The save and checkpoint are one commit.
    replacement["image"]["url"] = json!("data:image/png;base64,bWFw");
    rev = revision(&client.ok(
        "map.update",
        json!({"map":replacement,"expectedRevision":rev}),
    ));
    assert_eq!(client.ok("presentation.live", json!({})), live);
    let dirty = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let failed = client.request("campaign.save", json!({"expectedRevision":rev}));
    assert_eq!(error_code(&failed), "validation");
    assert_eq!(client.ok("campaign.inspect", json!({})), dirty);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("presentation.live", json!({})), live);
    assert_eq!(
        client.ok("presentation.status", json!({}))["presentationRevision"],
        preview_revision
    );
    client.close();
    let mut client = Client::new();
    client.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["visibility"],
        original_visibility
    );
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["image"]["url"],
        MAP_FOG_FIXTURE
    );
    assert_eq!(
        presenter_action(&mut client, "presentation.play")["live"],
        live
    );
    client.close();
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn first_save_atomically_publishes_verified_package_and_retries_without_losing_draft() {
    let folder = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    let parent = folder.path().join("GM's \"first campaign\" drafts");
    #[cfg(not(unix))]
    let parent = folder.path().join("GM's first campaign drafts");
    std::fs::create_dir(&parent).unwrap();
    let destination = parent.join("new.campaign");
    let occupied = parent.join("occupied.campaign");
    std::fs::write(&occupied, b"not a campaign; do not overwrite").unwrap();
    let empty = parent.join("empty.campaign");
    std::fs::create_dir(&empty).unwrap();
    #[cfg(unix)]
    let dangling = {
        let path = parent.join("dangling.campaign");
        std::os::unix::fs::symlink(parent.join("missing"), &path).unwrap();
        path
    };
    let initial_entries = std::fs::read_dir(&parent).unwrap().count();

    let mut client = Client::new();
    let created = client.ok(
        "campaign.new",
        json!({"name":"First save fixture","expectedRevision":0}),
    );
    let npc = client.ok(
        "npc.create",
        json!({"name":"Scout","expectedRevision":revision(&created)}),
    );
    let npc_id = npc["npc"]["id"].as_str().unwrap();
    let invalid_note = json!([
        {"type":"p","children":[{"text":"Private authored draft","bold":true}]},
        {"type":"img","url":format!("assets/{}.png","0".repeat(64)),"caption":[{"text":"Unresolved draft image"}],"children":[{"text":""}]}
    ]);
    let edited = client.ok(
        "npc.update",
        json!({
            "npcId":npc_id,"notes":invalid_note,"expectedRevision":revision(&npc)
        }),
    );
    workspace_action(
        &mut client,
        json!({
            "kind":"open","destination":{"kind":"record","recordKind":"npc","recordId":npc_id}
        }),
    );
    let state = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let workspace = client.ok("workspace.status", json!({}));
    let presenter = client.ok("presentation.status", json!({}));
    assert_eq!(state["dirty"], true);
    assert_eq!(state["path"], Value::Null);
    assert_eq!(workspace["persisted"], false);
    let expected_revision = revision(&edited);

    assert_eq!(
        error_code(&client.request(
            "campaign.save",
            json!({"path":destination,"expectedRevision":expected_revision-1})
        )),
        "conflict"
    );
    let invalid_paths = [
        occupied.clone(),
        empty.clone(),
        parent.join("wrong-extension"),
        parent.join("missing-parent").join("new.campaign"),
    ];
    for path in invalid_paths {
        assert_eq!(
            error_code(&client.request(
                "campaign.save",
                json!({"path":path,"expectedRevision":expected_revision})
            )),
            "storage"
        );
    }
    #[cfg(unix)]
    {
        assert_eq!(
            error_code(&client.request(
                "campaign.save",
                json!({"path":dangling,"expectedRevision":expected_revision})
            )),
            "storage"
        );
        assert!(dangling.is_symlink());
    }

    // This reaches the real staged DB save and fails on the unresolved asset.
    // Retry must remain possible at the same requested destination.
    let response = client.request(
        "campaign.save",
        json!({"path":destination,"expectedRevision":expected_revision}),
    );
    assert_eq!(error_code(&response), "storage");
    assert!(response["error"]["data"].get("publishedPath").is_none());
    assert!(!destination.exists());
    assert_eq!(std::fs::read_dir(&parent).unwrap().count(), initial_entries);
    assert_eq!(
        std::fs::read(&occupied).unwrap(),
        b"not a campaign; do not overwrite"
    );
    assert_eq!(std::fs::read_dir(&empty).unwrap().count(), 0);
    assert_eq!(client.ok("campaign.inspect", json!({})), state);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("workspace.status", json!({})), workspace);
    assert_eq!(client.ok("presentation.status", json!({})), presenter);

    // Correct the unresolved draft through the existing record edit; retain
    // rich note metadata and workspace rather than rebuilding the campaign.
    let mut corrected_note = invalid_note;
    corrected_note[1]["url"] = json!("data:image/png;base64,aW5pdGlhbC1zYXZlLWZpeHR1cmU=");
    let corrected = client.ok(
        "npc.update",
        json!({
            "npcId":npc_id,"notes":corrected_note,"expectedRevision":expected_revision
        }),
    );
    let before_save = client.ok("campaign.inspect", json!({}));
    let saved = client.ok(
        "campaign.save",
        json!({
            "path":destination,"expectedRevision":revision(&corrected)
        }),
    );
    assert_eq!(saved["revision"], revision(&corrected) + 1);
    assert_eq!(saved["path"], json!(destination.canonicalize().unwrap()));
    assert_eq!(saved["dirty"], false);
    assert_eq!(saved["campaign"], before_save["campaign"]);
    assert!(destination.join("campaign.sqlite").is_file());
    assert_eq!(
        std::fs::read_dir(destination.join("assets"))
            .unwrap()
            .count(),
        1
    );
    assert_eq!(
        std::fs::read_dir(&parent).unwrap().count(),
        initial_entries + 1
    );

    // Adoption transferred ownership to the normal open-package lock.
    let mut reopened = Client::new();
    assert_eq!(
        error_code(&reopened.request(
            "campaign.open",
            json!({"path":destination,"expectedRevision":0})
        )),
        "storage"
    );
    client.close();
    let persisted = reopened.ok(
        "campaign.open",
        json!({"path":destination,"expectedRevision":0}),
    );
    assert_eq!(persisted["campaign"], saved["campaign"]);
    assert_eq!(
        reopened.ok("npc.get", json!({"npcId":npc_id}))["npc"]["notes"],
        corrected_note
    );
    let restored_workspace = reopened.ok("workspace.status", json!({}));
    assert_eq!(restored_workspace["persisted"], true);
    assert_eq!(restored_workspace["state"], workspace["state"]);
    assert_eq!(reopened.ok("presentation.live", json!({})), Value::Null);
    reopened.close();
}

#[test]
fn session_places_are_explicit_ordered_historical_and_persistent() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("places.campaign");
    let mut client = Client::new();
    let (mut rev, map_id, other_map_id, token_id, _) = map_fog_fixture(&mut client);
    let map = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    let old_location = map["pins"][0]["locationId"].clone();
    let place = json!({"kind":"pin","mapId":map_id,"pinId":"PRIVATE_PIN_LEFT"});
    let old_place = json!({"kind":"location","locationId":old_location});
    let new_location = client.ok(
        "location.create",
        json!({"name":"Market","expectedRevision":rev}),
    );
    rev = revision(&new_location);
    let market = new_location["location"]["id"].clone();
    let market_place = json!({"kind":"location","locationId":market});
    let mut other = client.ok("map.get", json!({"mapId":other_map_id}))["map"].clone();
    other["pins"] = json!([{"id":"PRIVATE_PIN_LEFT","x":0.5,"y":0.5,"label":"Other map pin","locationId":market,"destinationMapId":null}]);
    rev = revision(&client.ok("map.update", json!({"map":other,"expectedRevision":rev})));
    let other_pin = json!({"kind":"pin","mapId":other_map_id,"pinId":"PRIVATE_PIN_LEFT"});
    let created = client.ok(
        "session.create",
        json!({
            "title":"Low Tide", "beats":[{"id":"beat","title":"Dock meeting","status":"planned",
            "notes":[{"type":"p","children":[{"text":"Private prep"}]}]}],"expectedRevision":rev
        }),
    );
    rev = revision(&created);
    let session_id = created["session"]["id"].clone();
    let query = json!({"sessionId":session_id});
    let blank = client.ok("session.places", query.clone());
    assert_eq!(blank["planned"], json!([]));
    assert_eq!(blank["visits"], json!([]));
    assert_rejected(
        &mut client,
        "session.visit.record",
        json!({"sessionId":session_id,"place":place,"expectedRevision":rev-1}),
        "conflict",
    );
    assert_rejected(
        &mut client,
        "session.visit.record",
        json!({"sessionId":session_id,"place":{"kind":"pin","mapId":map_id,"pinId":"missing"},"expectedRevision":rev}),
        "not_found",
    );
    assert_rejected(
        &mut client,
        "session.visit.record",
        json!({"sessionId":session_id,"place":{"kind":"location","locationId":old_location,"pinId":"injected"},"expectedRevision":rev}),
        "invalid_params",
    );
    assert_rejected(
        &mut client,
        "session.beat.setPlace",
        json!({"sessionId":session_id,"beatId":"beat","expectedRevision":rev}),
        "invalid_params",
    );
    rev = revision(&client.ok(
        "session.beat.setPlace",
        json!({"sessionId":session_id,"beatId":"beat","place":place,"expectedRevision":rev}),
    ));
    assert_eq!(
        client.ok("session.places", query.clone())["visits"],
        json!([])
    );
    let first = client.ok(
        "session.visit.record",
        json!({"sessionId":session_id,"place":place,"note":"PRIVATE_VISIT","expectedRevision":rev}),
    );
    rev = revision(&first);
    let first_id = first["session"]["visits"][0]["id"].clone();
    let second = client.ok(
        "session.visit.record",
        json!({"sessionId":session_id,"place":place,"note":"Returned","expectedRevision":rev}),
    );
    rev = revision(&second);
    let second_id = second["session"]["visits"][1]["id"].clone();
    assert_ne!(first_id, second_id);
    rev = revision(&client.ok(
        "session.visit.reorder",
        json!({"sessionId":session_id,"visitId":second_id,"index":0,"expectedRevision":rev}),
    ));
    let reordered = client.ok("session.get", query.clone())["session"].clone();
    assert_eq!(reordered["visits"][0]["id"], second_id);
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("session.get", query.clone())["session"]["visits"][0]["id"],
        first_id
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("session.get", query.clone())["session"],
        reordered
    );
    let mut omitted = reordered.clone();
    omitted.as_object_mut().unwrap().remove("visits");
    omitted["beats"][0].as_object_mut().unwrap().remove("place");
    omitted["title"] = json!("Low Tide, revised");
    let preserved = client.ok(
        "session.update",
        json!({"session":omitted,"expectedRevision":rev}),
    );
    rev = revision(&preserved);
    assert_eq!(preserved["session"]["visits"], reordered["visits"]);
    assert_eq!(preserved["session"]["beats"][0]["place"], place);
    let mut no_beats = preserved["session"].clone();
    no_beats.as_object_mut().unwrap().remove("beats");
    assert_eq!(
        revision(&client.ok(
            "session.update",
            json!({"session":no_beats,"expectedRevision":rev})
        )),
        rev
    );
    let mut delete_beat = preserved["session"].clone();
    delete_beat["beats"] = json!([]);
    rev = revision(&client.ok(
        "session.update",
        json!({"session":delete_beat,"expectedRevision":rev}),
    ));
    assert_eq!(
        client.ok("session.places", query.clone())["planned"],
        json!([])
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("session.get", query.clone())["session"]["beats"][0]["place"],
        place
    );
    // Explicit null is the typed plan-clear operation and is undoable.
    rev = revision(&client.ok(
        "session.beat.setPlace",
        json!({"sessionId":session_id,"beatId":"beat","place":null,"expectedRevision":rev}),
    ));
    assert_eq!(
        client.ok("session.places", query.clone())["planned"],
        json!([])
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("session.get", query.clone())["session"]["beats"][0]["place"],
        place
    );
    let mut injected = preserved["session"].clone();
    injected["visits"] = json!([]);
    assert_rejected(
        &mut client,
        "session.update",
        json!({"session":injected,"expectedRevision":rev}),
        "validation",
    );
    injected = preserved["session"].clone();
    injected["beats"][0]["place"] = Value::Null;
    assert_rejected(
        &mut client,
        "session.update",
        json!({"session":injected,"expectedRevision":rev}),
        "validation",
    );
    let mut changed_map = map;
    changed_map["party"] = json!({"x":0.5,"y":0.5});
    changed_map["pins"][0]["locationId"] = market.clone();
    rev = revision(&client.ok(
        "map.update",
        json!({"map":changed_map,"expectedRevision":rev}),
    ));
    // Movement and relinking do not invent visits or change historic location.
    let relinked = client.ok("session.places", query.clone());
    assert_eq!(relinked["planned"][0]["place"]["locationId"], market);
    assert_eq!(relinked["visits"].as_array().unwrap().len(), 2);
    assert_eq!(relinked["visits"][1]["visit"]["locationId"], old_location);
    assert_eq!(
        relinked["visits"][1]["pin"]["matchesRecordedLocation"],
        false
    );
    let old_links = client.ok("session.placeBacklinks", json!({"place":old_place}));
    assert_eq!(old_links["sessions"][0]["planned"], json!([]));
    assert_eq!(
        old_links["sessions"][0]["visits"].as_array().unwrap().len(),
        2
    );
    let market_links = client.ok("session.placeBacklinks", json!({"place":market_place}));
    assert_eq!(
        market_links["sessions"][0]["planned"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(market_links["sessions"][0]["visits"], json!([]));
    assert_eq!(
        client.ok("session.placeBacklinks", json!({"place":other_pin}))["sessions"],
        json!([])
    );
    let pin_links = client.ok("session.placeBacklinks", json!({"place":place}));
    assert_eq!(
        pin_links["sessions"][0]["visits"].as_array().unwrap().len(),
        2
    );
    rev = revision(&client.ok("session.visit.update", json!({"sessionId":session_id,"visitId":first_id,"note":"PRIVATE_VISIT amended","expectedRevision":rev})));
    let note_only = client.ok("session.places", query.clone());
    assert_eq!(note_only["visits"][1]["visit"]["locationId"], old_location);
    let mut removed = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    removed["pins"].as_array_mut().unwrap().remove(0);
    rev = revision(&client.ok("map.update", json!({"map":removed,"expectedRevision":rev})));
    let missing = client.ok("session.places", query.clone());
    assert_eq!(missing["planned"][0]["place"]["available"], false);
    assert_eq!(missing["visits"][1]["pin"]["place"]["available"], false);
    assert_eq!(missing["visits"][1]["visit"]["locationId"], old_location);
    // Typed explicit correction can still target an existing direct location.
    rev = revision(&client.ok("session.visit.update", json!({"sessionId":session_id,"visitId":second_id,"place":market_place,"expectedRevision":rev})));
    let corrected = client.ok("session.places", query.clone());
    assert_eq!(corrected["visits"][0]["visit"]["locationId"], market);
    assert_eq!(corrected["visits"][0]["visit"]["pin"], Value::Null);
    rev = revision(&client.ok(
        "session.visit.remove",
        json!({"sessionId":session_id,"visitId":second_id,"expectedRevision":rev}),
    ));
    assert_eq!(
        client.ok("session.places", query.clone())["visits"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    let expected = client.ok("session.places", query.clone());
    assert_eq!(expected["visits"], corrected["visits"]);
    rev = revision(&client.ok("knowledge.set", json!({"target":{"kind":"location","id":old_location},"state":"visited","expectedRevision":rev})));
    assert_eq!(
        client.ok("session.places", query.clone())["visits"],
        expected["visits"]
    );
    // Ordinary saved map output remains strict and does not include visits.
    rev = revision(&client.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    presenter_stage(&mut client, json!({"kind":"map","mapId":map_id}));
    presenter_action(&mut client, "presentation.play");
    let live = client.ok("presentation.live", json!({}));
    assert!(!live.to_string().contains("PRIVATE_VISIT"));
    assert_eq!(
        client.ok("session.places", query.clone())["visits"],
        expected["visits"]
    );
    let map_before = client.ok("map.get", json!({"mapId":map_id}));
    let knowledge_before = client.ok("location.get", json!({"locationId":old_location}));
    let workspace_before = client.ok("workspace.status", json!({}));
    let presenter_before = client.ok("presentation.status", json!({}));
    rev = revision(&client.ok("session.visit.record", json!({"sessionId":session_id,"place":market_place,"note":"PRIVATE_LIVE_VISIT","expectedRevision":rev})));
    let active_visit = client.ok("session.places", query.clone());
    assert_eq!(active_visit["visits"].as_array().unwrap().len(), 3);
    assert_eq!(client.ok("presentation.live", json!({})), live);
    let presenter_after = client.ok("presentation.status", json!({}));
    for field in ["presentationRevision", "status", "next", "live"] {
        assert_eq!(presenter_after[field], presenter_before[field]);
    }
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"],
        map_before["map"]
    );
    assert_eq!(
        client.ok("location.get", json!({"locationId":old_location}))["location"],
        knowledge_before["location"]
    );
    assert_eq!(client.ok("workspace.status", json!({})), workspace_before);
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("session.places", query.clone())["visits"],
        expected["visits"]
    );
    client.ok(
        "token.previewMove",
        json!({"mapId":map_id,"tokenId":token_id,"points":[{"x":0.25,"y":0.5},{"x":0.4,"y":0.5}]}),
    );
    assert_eq!(
        client.ok("session.places", query.clone())["visits"],
        expected["visits"]
    );
    // Token movement changes the working map only.
    rev = revision(&client.ok(
        "token.move",
        json!({"mapId":map_id,"tokenId":token_id,
        "points":[{"x":0.25,"y":0.5},{"x":0.4,"y":0.5}],"expectedRevision":rev}),
    ));
    assert_eq!(
        client.ok("session.places", query.clone())["visits"],
        expected["visits"]
    );
    assert_eq!(client.ok("presentation.live", json!({})), live);
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    let copy = {
        let copy = folder.path().join("places-copy.campaign");
        assert_eq!(
            client.ok(
                "campaign.saveCopy",
                json!({"path":copy,"expectedRevision":rev})
            )["databaseVersion"],
            30
        );
        copy
    };
    client.close();
    let mut paths = vec![path];
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    paths.push(copy);
    for path in paths {
        let mut fresh = Client::new();
        fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
        let loaded = fresh.ok("session.places", query.clone());
        assert_eq!(loaded["planned"], expected["planned"]);
        assert_eq!(loaded["visits"], expected["visits"]);
        assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
        fresh.close();
    }
}

#[test]
fn private_geometric_overlays_are_previewable_retained_and_not_projected() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("overlays.campaign");
    let mut client = Client::new();
    let description = client.ok("system.describe", json!({}));
    for method in ["template.preview", "template.list", "template.get"] {
        assert!(description["queries"]
            .as_array()
            .unwrap()
            .contains(&json!(method)));
    }
    for method in ["template.create", "template.update", "template.remove"] {
        assert!(description["mutations"]
            .as_array()
            .unwrap()
            .contains(&json!(method)));
    }
    let mut rev = revision(&client.ok(
        "campaign.new",
        json!({"name":"Overlay proof","expectedRevision":0}),
    ));
    let map = client.ok("map.create", json!({
        "name":"Drawing map","kind":"City",
        "image":{"type":"img","url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII="},
        "width":3,"height":2,"expectedRevision":rev
    }));
    rev = revision(&map);
    let map_id = map["map"]["id"].clone();
    let point = json!({"kind":"point","point":{"x":0.8,"y":0.5},"snap":false});
    let shape = json!({"kind":"circle","radius":0.5,"units":"feet"});
    let query = json!({"mapId":map_id,"origin":point,"shape":shape});
    assert_rejected(&mut client, "template.preview", query.clone(), "validation");
    rev = revision(&client.ok("map.calibrate", json!({"mapId":map_id,"pointA":{"x":0.0,"y":0.0},"pointB":{"x":1.0,"y":0.0},"knownDistance":3,"units":"feet","expectedRevision":rev})));
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let preview = client.ok("template.preview", query.clone());
    assert_eq!(preview["geometry"]["radialImagePixels"], 0.5);
    assert_eq!(preview["geometry"]["normalizedRadii"]["x"], 0.5 / 3.0);
    assert_eq!(preview["geometry"]["normalizedRadii"]["y"], 0.25);
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_rejected(
        &mut client,
        "template.create",
        json!({"mapId":map_id,"origin":point,"shape":shape,"expectedRevision":rev-1}),
        "conflict",
    );
    assert_rejected(
        &mut client,
        "template.preview",
        json!({"mapId":map_id,"origin":point,"shape":{"kind":"circle","radius":0,"units":"feet"}}),
        "validation",
    );
    assert_rejected(
        &mut client,
        "template.preview",
        json!({"mapId":map_id,"origin":point,"shape":{"kind":"circle","radius":1,"units":"feet","extra":true}}),
        "invalid_params",
    );
    let created = client.ok(
        "template.create",
        json!({"mapId":map_id,"origin":point,"shape":shape,"expectedRevision":rev}),
    );
    rev = revision(&created);
    let id = created["template"]["id"].clone();
    assert_eq!(created["geometry"], preview["geometry"]);
    assert_eq!(
        created["template"]["origin"],
        preview["origin"]["effective"]
    );
    let get = json!({"mapId":map_id,"templateId":id});
    let noop = client.ok(
        "template.update",
        json!({"mapId":map_id,"templateId":id,"expectedRevision":rev}),
    );
    assert_eq!(revision(&noop), rev);
    let npc = client.ok(
        "npc.create",
        json!({"name":"Sample marker","expectedRevision":rev}),
    );
    rev = revision(&npc);
    let token = client.ok("token.create", json!({"mapId":map_id,"sourceKind":"npc","sourceId":npc["npc"]["id"],"x":0.8,"y":0.3,"expectedRevision":rev}));
    rev = revision(&token);
    let token_id = token["token"]["id"].clone();
    let sector = client.ok("template.create", json!({"mapId":map_id,"origin":{"kind":"tokenSnapshot","tokenId":token_id},"shape":{"kind":"cone","range":1,"units":"imagePixels","directionDegrees":0,"apertureDegrees":90},"expectedRevision":rev}));
    rev = revision(&sector);
    let sector_id = sector["template"]["id"].clone();
    let sector_get = json!({"mapId":map_id,"templateId":sector_id});
    assert_eq!(sector["template"]["origin"], json!({"x":0.8,"y":0.3}));
    assert_eq!(sector["geometry"]["extendsOutsideMap"], true);
    assert!(!sector["template"]
        .to_string()
        .contains(token_id.as_str().unwrap()));
    rev = revision(&client.ok(
        "token.remove",
        json!({"mapId":map_id,"tokenId":token_id,"expectedRevision":rev}),
    ));
    assert_eq!(
        client.ok("template.get", sector_get.clone())["template"],
        sector["template"]
    );
    rev = revision(&client.ok("map.calibrate", json!({"mapId":map_id,"pointA":{"x":0.0,"y":0.0},"pointB":{"x":1.0,"y":0.0},"knownDistance":1.5,"units":"feet","expectedRevision":rev})));
    assert_eq!(
        client.ok("template.get", get.clone())["geometry"]["radialImagePixels"],
        1.0
    );
    assert_rejected(
        &mut client,
        "map.calibrate",
        json!({"mapId":map_id,"pointA":{"x":0.0,"y":0.0},"pointB":{"x":1.0,"y":0.0},"knownDistance":0.0001,"units":"feet","expectedRevision":rev}),
        "validation",
    );
    let mut edited = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    edited["name"] = json!("Edited drawing map");
    edited.as_object_mut().unwrap().remove("templates");
    rev = revision(&client.ok("map.update", json!({"map":edited,"expectedRevision":rev})));
    let echoed = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    assert_eq!(
        revision(&client.ok("map.update", json!({"map":echoed,"expectedRevision":rev}))),
        rev
    );
    let mut changed = echoed.clone();
    changed["templates"] = json!([]);
    assert_rejected(
        &mut client,
        "map.update",
        json!({"map":changed,"expectedRevision":rev}),
        "validation",
    );
    changed = echoed;
    changed["width"] = json!(4);
    assert_rejected(
        &mut client,
        "map.update",
        json!({"map":changed,"expectedRevision":rev}),
        "validation",
    );
    let expected = client.ok("template.list", json!({"mapId":map_id}))["templates"].clone();
    assert_eq!(expected.as_array().unwrap().len(), 2);
    rev = revision(&client.ok(
        "template.remove",
        json!({"mapId":map_id,"templateId":id,"expectedRevision":rev}),
    ));
    assert_eq!(
        client.ok("template.list", json!({"mapId":map_id}))["templates"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("template.list", json!({"mapId":map_id}))["templates"],
        expected
    );
    rev = revision(&client.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    presenter_stage(&mut client, json!({"kind":"map","mapId":map_id}));
    presenter_action(&mut client, "presentation.play");
    let live = client.ok("presentation.live", json!({}));
    assert!(!live.to_string().contains(id.as_str().unwrap()));
    assert!(live.get("templates").is_none());
    let presenter_before = client.ok("presentation.status", json!({}));
    rev = revision(&client.ok("template.update", json!({"mapId":map_id,"templateId":id,"shape":{"kind":"circle","radius":0.75,"units":"feet"},"expectedRevision":rev})));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), live);
    assert_eq!(
        client.ok("presentation.status", json!({}))["presentationRevision"],
        presenter_before["presentationRevision"]
    );
    let expected = client.ok("template.list", json!({"mapId":map_id}))["templates"].clone();
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    let copy = {
        let dest = folder.path().join("overlays-copy.campaign");
        assert_eq!(
            client.ok(
                "campaign.saveCopy",
                json!({"path":dest,"expectedRevision":rev})
            )["databaseVersion"],
            30
        );
        dest
    };
    client.close();
    let mut paths = vec![path];
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    paths.push(copy);
    for path in paths {
        let mut fresh = Client::new();
        fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
        assert_eq!(
            fresh.ok("template.list", json!({"mapId":map_id}))["templates"],
            expected
        );
        assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
        fresh.close();
    }
}

#[test]
fn persistent_knowledge_directories_are_saved_only_and_never_reexpose_revocations() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("knowledge.campaign");
    let mut client = Client::new();
    let mut rev = revision(&client.ok(
        "campaign.new",
        json!({"name":"Knowledge proof","expectedRevision":0}),
    ));
    let npc = client.ok(
        "npc.create",
        json!({"name":"Known scout","expectedRevision":rev}),
    );
    rev = revision(&npc);
    let npc_id = npc["npc"]["id"].clone();
    let unknown = client.ok(
        "npc.create",
        json!({"name":"PRIVATE_UNKNOWN_NAME","expectedRevision":rev}),
    );
    rev = revision(&unknown);
    let unknown_id = unknown["npc"]["id"].clone();
    let location = client.ok(
        "location.create",
        json!({"name":"Known village","expectedRevision":rev}),
    );
    rev = revision(&location);
    let location_id = location["location"]["id"].clone();
    let faction = client.ok(
        "faction.create",
        json!({"name":"Known society","expectedRevision":rev}),
    );
    rev = revision(&faction);
    let faction_id = faction["faction"]["id"].clone();
    let mut invalid = location["location"].clone();
    invalid["partyKnowledge"] = json!("published");
    assert_rejected(
        &mut client,
        "location.update",
        json!({"location":invalid,"expectedRevision":rev}),
        "validation",
    );
    let mut npc_presentation = npc["npc"]["presentation"].clone();
    npc_presentation["playerDescription"] = json!("Public scout description");
    npc_presentation["relationships"] =
        json!([{"targetId":unknown_id,"label":"PRIVATE_RELATIONSHIP_LABEL"}]);
    rev=revision(&client.ok("npc.update",json!({"npcId":npc_id,"presentation":npc_presentation,"notes":[{"type":"p","children":[{"text":"PRIVATE_SCOUT_NOTES"}]}],"expectedRevision":rev})));
    let mut loc = location["location"].clone();
    loc["publicDescription"] = json!("Public village description");
    loc["gmNotes"] = json!("PRIVATE_LOCATION_NOTES");
    loc["partyKnowledge"] = json!("known");
    let updated = client.ok(
        "location.update",
        json!({"location":loc,"expectedRevision":rev}),
    );
    rev = revision(&updated);
    assert_eq!(updated["location"]["partyKnowledge"], "unknown");
    let mut faction_value = faction["faction"].clone();
    faction_value["description"] = json!("Public society description");
    faction_value["gmNotes"] = json!("PRIVATE_FACTION_NOTES");
    rev = revision(&client.ok(
        "faction.update",
        json!({"faction":faction_value,"expectedRevision":rev}),
    ));
    let character = json!({"kind":"npc","id":npc_id});
    let village = json!({"kind":"location","id":location_id});
    let society = json!({"kind":"faction","id":faction_id});
    let directory = json!({"kind":"directory","directoryKind":"characters"});
    let discovery = client.ok("system.describe", json!({}));
    for method in ["knowledge.list", "knowledge.get"] {
        assert!(discovery["queries"]
            .as_array()
            .unwrap()
            .contains(&json!(method)));
    }
    assert!(discovery["mutations"]
        .as_array()
        .unwrap()
        .contains(&json!("knowledge.set")));
    let records = client.ok("knowledge.list", json!({"kind":"npc"}));
    assert_eq!(
        records["records"],
        json!([
          {"target":character,"name":"Known scout","state":"unknown"},
          {"target":{"kind":"npc","id":unknown_id},"name":"PRIVATE_UNKNOWN_NAME","state":"unknown"}
        ])
    );
    assert_eq!(
        client.ok("knowledge.get", json!({"target":character}))["state"],
        "unknown"
    );
    assert_rejected(
        &mut client,
        "knowledge.set",
        json!({"target":character,"state":"visited","expectedRevision":rev}),
        "validation",
    );
    assert_rejected(
        &mut client,
        "knowledge.set",
        json!({"target":{"kind":"npc","id":"missing"},"state":"known","expectedRevision":rev}),
        "not_found",
    );
    assert_rejected(
        &mut client,
        "knowledge.set",
        json!({"target":character,"state":"known","expectedRevision":rev-1}),
        "conflict",
    );
    rev = revision(&client.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    presenter_stage(&mut client, json!({"kind":"npc","npcId":npc_id}));
    presenter_action(&mut client, "presentation.play");
    assert_eq!(
        client.ok("presentation.live", json!({}))["name"],
        "Known scout"
    );
    assert_eq!(
        client.ok("knowledge.get", json!({"target":character}))["state"],
        "unknown"
    );
    presenter_stage(&mut client, directory.clone());
    let empty = json!({"kind":"directory","directoryKind":"characters","entries":[]});
    assert_eq!(client.ok("presentation.live", json!({})), empty);
    for (target, state) in [
        (character.clone(), "known"),
        (village.clone(), "visited"),
        (society.clone(), "known"),
    ] {
        rev = revision(&client.ok(
            "knowledge.set",
            json!({"target":target,"state":state,"expectedRevision":rev}),
        ));
    }
    assert_eq!(client.ok("presentation.live", json!({})), empty);
    assert_eq!(
        revision(&client.ok(
            "knowledge.set",
            json!({"target":character,"state":"known","expectedRevision":rev})
        )),
        rev
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("knowledge.get", json!({"target":society}))["state"],
        "unknown"
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let public = client.ok("presentation.live", json!({}));
    assert_eq!(
        public,
        json!({"kind":"directory","directoryKind":"characters","entries":[{"name":"Known scout","description":"Public scout description","imageUrl":null}]})
    );
    for secret in [
        npc_id.as_str().unwrap(),
        unknown_id.as_str().unwrap(),
        "PRIVATE_UNKNOWN_NAME",
        "PRIVATE_SCOUT_NOTES",
        "PRIVATE_RELATIONSHIP_LABEL",
    ] {
        assert!(!public.to_string().contains(secret));
    }
    presenter_stage(
        &mut client,
        json!({"kind":"directory","directoryKind":"locations"}),
    );
    assert_eq!(
        client.ok("presentation.live", json!({})),
        json!({"kind":"directory","directoryKind":"locations","entries":[{"name":"Known village","description":"Public village description","imageUrl":null}]})
    );
    presenter_stage(
        &mut client,
        json!({"kind":"directory","directoryKind":"factions"}),
    );
    assert_eq!(
        client.ok("presentation.live", json!({})),
        json!({"kind":"directory","directoryKind":"factions","entries":[{"name":"Known society","description":"Public society description","imageUrl":null}]})
    );
    presenter_stage(&mut client, directory.clone());
    presenter_action(&mut client, "presentation.pause");
    rev = revision(&client.ok(
        "knowledge.set",
        json!({"target":character,"state":"unknown","expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), public);
    assert_eq!(client.ok("presentation.status", json!({}))["next"], empty);
    presenter_action(&mut client, "presentation.discard");
    presenter_action(&mut client, "presentation.resume");
    assert_eq!(client.ok("presentation.live", json!({})), empty);
    // Restore a formerly known directory after stopping and saving a revocation.
    rev = revision(&client.ok(
        "knowledge.set",
        json!({"target":character,"state":"known","expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), public);
    presenter_action(&mut client, "presentation.pause");
    presenter_action(&mut client, "presentation.stop");
    rev = revision(&client.ok(
        "knowledge.set",
        json!({"target":character,"state":"unknown","expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    let copy = {
        let dest = folder.path().join("copy.campaign");
        assert_eq!(
            client.ok(
                "campaign.saveCopy",
                json!({"path":dest,"expectedRevision":rev})
            )["databaseVersion"],
            30
        );
        dest
    };
    client.close();
    let mut paths = vec![path];
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    paths.push(copy);
    for path in paths {
        let mut fresh = Client::new();
        fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
        assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
        assert_eq!(
            fresh.ok("knowledge.get", json!({"target":character}))["state"],
            "unknown"
        );
        assert_eq!(
            fresh.ok("knowledge.get", json!({"target":village}))["state"],
            "visited"
        );
        assert_eq!(
            fresh.ok("knowledge.get", json!({"target":society}))["state"],
            "known"
        );
        presenter_action(&mut fresh, "presentation.play");
        assert_eq!(fresh.ok("presentation.live", json!({})), empty);
        presenter_action(&mut fresh, "presentation.resume");
        assert_eq!(fresh.ok("presentation.live", json!({})), empty);
        fresh.close();
    }
}

#[test]
fn directional_record_connections_page_resolve_historical_targets_without_mutation() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("connections.campaign");
    let mut client = Client::new();
    let discovery = client.ok("system.describe", json!({}));
    for (method, field) in [
        ("record.references", "sourceId"),
        ("record.backlinks", "targetId"),
    ] {
        assert!(discovery["queries"]
            .as_array()
            .unwrap()
            .contains(&json!(method)));
        assert_eq!(
            discovery["methods"][method]["properties"][field]["type"],
            "string"
        );
        let required = discovery["methods"][method]["required"].as_array().unwrap();
        assert!(required.contains(&json!("kind")));
        assert!(required.contains(&json!(field)));
        assert_eq!(discovery["methods"][method]["additionalProperties"], false);
        assert!(!discovery["mutations"]
            .as_array()
            .unwrap()
            .contains(&json!(method)));
    }
    assert_eq!(
        error_code(&client.request("record.references", json!({"kind":"npc","sourceId":"none"}))),
        "no_campaign"
    );
    let (mut rev, map_id, other_map_id, _, _) = map_fog_fixture(&mut client);
    let map = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    let location_id = map["pins"][0]["locationId"].clone();
    let npc_id = map["tokens"][0]["sourceId"].clone();
    let place = json!({"kind":"pin","mapId":map_id,"pinId":"PRIVATE_PIN_LEFT"});
    let mut sibling = client.ok("map.get", json!({"mapId":other_map_id}))["map"].clone();
    sibling["pins"] = json!([{"id":"PRIVATE_PIN_LEFT","x":0.5,"y":0.5,"locationId":location_id,"label":"PRIVATE_SIBLING_PIN_LABEL","destinationMapId":null}]);
    rev = revision(&client.ok("map.update", json!({"map":sibling,"expectedRevision":rev})));
    let npc = client.ok("npc.get", json!({"npcId":npc_id}))["npc"].clone();
    let mut presentation = npc["presentation"].clone();
    presentation["locations"] = json!([{"targetId":location_id,"label":"Resident"}]);
    rev=revision(&client.ok("npc.update",json!({"npcId":npc_id,"presentation":presentation,"notes":[{"type":"p","children":[{"text":"PRIVATE_NPC_BODY"}]}],"expectedRevision":rev})));
    let mut location =
        client.ok("location.get", json!({"locationId":location_id}))["location"].clone();
    location["associatedNpcs"] = json!([{"targetId":npc_id,"label":"Witness"}]);
    location["gmNotes"] = json!("PRIVATE_LOCATION_BODY");
    rev = revision(&client.ok(
        "location.update",
        json!({"location":location,"expectedRevision":rev}),
    ));
    let item = client.ok(
        "item.create",
        json!({"name":"Historical clue","expectedRevision":rev}),
    );
    rev = revision(&item);
    let item_id = item["item"]["id"].clone();
    let session=client.ok("session.create",json!({
        "title":"Historical visit",
        "links":[{"kind":"npc","targetId":npc_id,"label":"Contact"},{"kind":"item","targetId":item_id,"label":"Clue"}],
        "beats":[{"id":"beat","title":"PRIVATE_BEAT_TITLE","status":"planned","notes":[{"type":"p","children":[{"text":"PRIVATE_BEAT_NOTES"}]}]}],
        "expectedRevision":rev
    }));
    rev = revision(&session);
    let session_id = session["session"]["id"].clone();
    rev = revision(&client.ok(
        "session.beat.setPlace",
        json!({"sessionId":session_id,"beatId":"beat","place":place,"expectedRevision":rev}),
    ));
    rev=revision(&client.ok("session.visit.record",json!({"sessionId":session_id,"place":place,"note":"PRIVATE_VISIT_BODY","expectedRevision":rev})));
    let session_q = json!({"kind":"session","sourceId":session_id});
    let npc_q = json!({"kind":"npc","targetId":npc_id});
    let map_q = json!({"kind":"map","targetId":map_id});
    let item_q = json!({"kind":"item","targetId":item_id});
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let workspace = client.ok("workspace.status", json!({}));
    let presenter = client.ok("presentation.status", json!({}));
    let outgoing = client.ok("record.references", session_q.clone());
    assert_eq!(outgoing["revision"], rev);
    assert_eq!(outgoing["total"], 5);
    let edges = outgoing["edges"].as_array().unwrap();
    assert_eq!(
        edges
            .iter()
            .map(|e| e["relation"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "sessionLink",
            "sessionLink",
            "sessionBeatPin",
            "sessionVisitLocation",
            "sessionVisitPin"
        ]
    );
    assert_eq!(edges[2]["context"]["mapId"], map_id);
    assert_eq!(edges[2]["context"]["pinAvailable"], true);
    assert_eq!(edges[3]["target"]["id"], location_id);
    assert_eq!(edges[4]["context"]["pinId"], "PRIVATE_PIN_LEFT");
    let incoming = client.ok("record.backlinks", npc_q.clone());
    assert_eq!(incoming["total"], 4); // Location, session, and two map placements.
    let first = client.ok(
        "record.backlinks",
        json!({"kind":"npc","targetId":npc_id,"limit":2}),
    );
    assert_eq!(first["nextOffset"], 2);
    let second = client.ok(
        "record.backlinks",
        json!({"kind":"npc","targetId":npc_id,"limit":2,"offset":2}),
    );
    assert_eq!(second["nextOffset"], Value::Null);
    let paged: Vec<_> = first["edges"]
        .as_array()
        .unwrap()
        .iter()
        .chain(second["edges"].as_array().unwrap())
        .cloned()
        .collect();
    assert_eq!(paged, *incoming["edges"].as_array().unwrap());
    let npc_out = client.ok("record.references", json!({"kind":"npc","sourceId":npc_id}));
    assert_eq!(npc_out["total"], 1);
    assert_eq!(npc_out["edges"][0]["relation"], "npcLocation");
    assert_eq!(npc_out["edges"][0]["label"], "Resident");
    assert_eq!(incoming["edges"][0]["relation"], "locationNpcAssociation");
    assert_eq!(incoming["edges"][0]["label"], "Witness");
    for result in [outgoing, incoming, npc_out] {
        let text = result.to_string();
        for canary in [
            "PRIVATE_NPC_BODY",
            "PRIVATE_LOCATION_BODY",
            "PRIVATE_BEAT_TITLE",
            "PRIVATE_BEAT_NOTES",
            "PRIVATE_VISIT_BODY",
            "PRIVATE_PIN_LABEL",
            "PRIVATE_SIBLING_PIN_LABEL",
        ] {
            assert!(!text.contains(canary));
        }
    }
    assert_rejected(
        &mut client,
        "record.references",
        json!({"kind":"npc","sourceId":npc_id,"limit":0}),
        "validation",
    );
    assert_rejected(
        &mut client,
        "record.backlinks",
        json!({"kind":"npc","targetId":npc_id,"limit":257}),
        "validation",
    );
    assert_rejected(
        &mut client,
        "record.backlinks",
        json!({"kind":"npc","targetId":npc_id,"extra":true}),
        "invalid_params",
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("workspace.status", json!({})), workspace);
    assert_eq!(client.ok("presentation.status", json!({})), presenter);
    // Renames resolve without modifying authored direction/label.
    let mut location =
        client.ok("location.get", json!({"locationId":location_id}))["location"].clone();
    location["name"] = json!("Renamed village");
    rev = revision(&client.ok(
        "location.update",
        json!({"location":location,"expectedRevision":rev}),
    ));
    let renamed = client.ok("record.references", json!({"kind":"npc","sourceId":npc_id}));
    assert_eq!(renamed["edges"][0]["target"]["name"], "Renamed village");
    assert_eq!(renamed["edges"][0]["label"], "Resident");
    rev = revision(&client.ok(
        "record.deletePermanent", json!({"target":{"kind":"item","id":item_id},"expectedRevision":rev,"confirmation":{"target":{"kind":"item","id":item_id},"confirmed":true}}),
    ));
    rev = revision(&client.ok("record.deletePermanent", json!({"target":{"kind":"map","id":map_id},"expectedRevision":rev,"confirmation":{"target":{"kind":"map","id":map_id},"confirmed":true}})));
    let removed = client.ok("record.backlinks", map_q.clone());
    assert_eq!(removed["record"]["available"], false);
    assert_eq!(removed["record"]["name"], Value::Null);
    assert_eq!(removed["total"], 2);
    for edge in removed["edges"].as_array().unwrap() {
        assert_eq!(edge["source"]["id"], session_id);
        assert_eq!(edge["context"]["mapId"], map_id);
        assert_eq!(edge["context"]["pinAvailable"], false);
        assert_eq!(edge["target"]["available"], false);
    }
    let missing = client.ok("record.backlinks", item_q.clone());
    assert_eq!(missing["record"]["available"], false);
    assert_eq!(missing["edges"][0]["label"], "Clue");
    let other = client.ok(
        "record.references",
        json!({"kind":"map","sourceId":other_map_id}),
    );
    assert_eq!(other["edges"][0]["context"]["pinId"], "PRIVATE_PIN_LEFT");
    assert_eq!(other["edges"][0]["context"]["mapId"], other_map_id);
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("record.backlinks", map_q.clone())["edges"][0]["context"]["pinAvailable"],
        true
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    client.ok("campaign.save", json!({"path":path,"expectedRevision":rev}));
    let expected = client.ok("record.references", session_q.clone())["edges"].clone();
    client.close();
    let mut fresh = Client::new();
    fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(fresh.ok("record.references", session_q)["edges"], expected);
    assert_eq!(
        fresh.ok("record.backlinks", map_q)["edges"],
        removed["edges"]
    );
    assert_eq!(
        fresh.ok("record.backlinks", item_q)["edges"],
        missing["edges"]
    );
    fresh.close();
}

#[test]
fn archive_first_lifecycle_preserves_history_and_requires_confirmed_permanent_deletion() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("archive.campaign");
    let mut client = Client::new();
    let (mut rev, map_id, destination_id, left_token, _) = map_fog_fixture(&mut client);
    let map = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    let location_id = map["pins"][0]["locationId"].clone();
    let npc_id = map["tokens"][0]["sourceId"].clone();
    let npc = json!({"kind":"npc","id":npc_id});
    let location = json!({"kind":"location","id":location_id});
    let mut location_record =
        client.ok("location.get", json!({"locationId":location_id}))["location"].clone();
    location_record["associatedNpcs"] = json!([{"targetId":npc_id,"label":"Historical contact"}]);
    rev = revision(&client.ok(
        "location.update",
        json!({"location":location_record,"expectedRevision":rev}),
    ));
    let child = client.ok(
        "location.create",
        json!({"name":"Child place","parentId":location_id,"expectedRevision":rev}),
    );
    rev = revision(&child);
    let child_id = child["location"]["id"].clone();
    let session = client.ok("session.create", json!({"title":"Previous adventure","links":[{"kind":"npc","targetId":npc_id,"label":"Witness"},{"kind":"location","targetId":location_id,"label":"Place"}],"expectedRevision":rev}));
    rev = revision(&session);
    let session_id = session["session"]["id"].clone();
    rev = revision(&client.ok("session.visit.record", json!({"sessionId":session_id,"place":{"kind":"pin","mapId":map_id,"pinId":"PRIVATE_PIN_LEFT"},"note":"Historical visit","expectedRevision":rev})));
    let historical = client.ok("session.get", json!({"sessionId":session_id}))["session"].clone();
    rev = revision(&client.ok(
        "knowledge.set",
        json!({"target":npc,"state":"known","expectedRevision":rev}),
    ));
    let npc_before = client.ok("npc.get", json!({"npcId":npc_id}))["npc"].clone();
    rev = revision(&client.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    presenter_stage(&mut client, json!({"kind":"npc","npcId":npc_id}));
    presenter_action(&mut client, "presentation.play");
    let held = client.ok("presentation.live", json!({}));
    assert_eq!(held["kind"], "npc");
    let before_archive = rev;
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":npc,"expectedRevision":rev}),
    ));
    assert_eq!(rev, before_archive + 1);
    let after_archive = client.ok("history.status", json!({}));
    assert_eq!(
        revision(&client.ok(
            "record.archive",
            json!({"target":npc,"expectedRevision":rev})
        )),
        rev
    );
    assert_eq!(client.ok("history.status", json!({})), after_archive);
    assert_eq!(client.ok("npc.list", json!({}))["npcs"], json!([]));
    assert_eq!(
        client.ok("npc.get", json!({"npcId":npc_id}))["npc"],
        npc_before
    );
    assert_eq!(
        client.ok("token.list", json!({"mapId":map_id}))["tokens"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let links = client.ok("record.backlinks", json!({"kind":"npc","targetId":npc_id}));
    assert_eq!(links["record"]["available"], true);
    assert_eq!(links["record"]["archived"], true);
    assert_eq!(
        client.ok(
            "record.lifecycle.list",
            json!({"status":"archived","limit":1})
        )["records"][0]["target"],
        npc
    );
    assert_eq!(
        client.ok("presentation.live", json!({})),
        held,
        "unsaved archive must not publish"
    );
    assert_rejected(
        &mut client,
        "npc.update",
        json!({"npcId":npc_id,"name":"Changed","expectedRevision":rev}),
        "archived_record",
    );
    assert_rejected(
        &mut client,
        "knowledge.set",
        json!({"target":npc,"state":"unknown","expectedRevision":rev}),
        "archived_record",
    );
    assert_rejected(
        &mut client,
        "token.create",
        json!({"mapId":map_id,"sourceKind":"npc","sourceId":npc_id,"x":0.1,"y":0.1,"expectedRevision":rev}),
        "archived_record",
    );
    assert_rejected(
        &mut client,
        "record.restore",
        json!({"target":npc,"expectedRevision":rev-1}),
        "conflict",
    );
    assert_rejected(
        &mut client,
        "session.create",
        json!({"title":"New archived link","links":[{"kind":"npc","targetId":npc_id}],"expectedRevision":rev}),
        "archived_record",
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("npc.list", json!({}))["npcs"],
        json!([npc_before])
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("npc.list", json!({}))["npcs"], json!([]));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("presentation.live", json!({})),
        json!({"kind":"blank"})
    );
    let mut stage = presenter_params(&mut client);
    stage["selection"] = json!({"kind":"npc","npcId":npc_id});
    assert_eq!(
        error_code(&client.request("presentation.stage", stage)),
        "validation"
    );
    presenter_stage(
        &mut client,
        json!({"kind":"directory","directoryKind":"characters"}),
    );
    assert_eq!(
        client.ok("presentation.live", json!({}))["entries"],
        json!([])
    );
    assert_eq!(
        client.ok("knowledge.get", json!({"target":npc}))["state"],
        "known"
    );
    rev = revision(&client.ok(
        "record.restore",
        json!({"target":npc,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("presentation.live", json!({}))["entries"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":location,"expectedRevision":rev}),
    ));
    assert_eq!(
        client.ok("location.get", json!({"locationId":child_id}))["location"]["parentId"],
        location_id
    );
    assert_rejected(
        &mut client,
        "location.create",
        json!({"name":"New child","parentId":location_id,"expectedRevision":rev}),
        "archived_record",
    );
    assert_rejected(
        &mut client,
        "session.visit.record",
        json!({"sessionId":session_id,"place":{"kind":"pin","mapId":map_id,"pinId":"PRIVATE_PIN_LEFT"},"note":"","expectedRevision":rev}),
        "validation",
    );
    let preview = client.ok("record.deletePreview", json!({"target":location}));
    assert_eq!(preview["record"]["status"], "archived");
    assert_eq!(preview["impact"]["detachedChildren"], 1);
    assert_eq!(preview["impact"]["mapPinsRemoved"], 3);
    assert_eq!(preview["impact"]["pinVisibilityTargetsReset"], 3);
    assert!(preview["confirmationMessage"]
        .as_str()
        .unwrap()
        .contains("backups"));
    assert_rejected(
        &mut client,
        "record.deletePermanent",
        json!({"target":location,"expectedRevision":rev-1,"confirmation":{"target":location,"confirmed":true}}),
        "conflict",
    );
    assert_rejected(
        &mut client,
        "record.deletePermanent",
        json!({"target":location,"expectedRevision":rev,"confirmation":{"target":npc,"confirmed":true}}),
        "validation",
    );
    assert_rejected(
        &mut client,
        "record.deletePermanent",
        json!({"target":location,"expectedRevision":rev,"confirmation":{"target":location,"confirmed":false}}),
        "validation",
    );
    assert_rejected(
        &mut client,
        "map.delete",
        json!({"mapId":destination_id,"expectedRevision":rev}),
        "confirmation_required",
    );
    let removed = client.ok("record.deletePermanent",json!({"target":location,"expectedRevision":rev,"confirmation":{"target":location,"confirmed":true}}));
    rev = revision(&removed);
    assert_eq!(removed["impact"], preview["impact"]);
    assert_eq!(
        client.ok("location.get", json!({"locationId":child_id}))["location"]["parentId"],
        Value::Null
    );
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["pins"],
        json!([])
    );
    assert_eq!(
        client.ok("session.get", json!({"sessionId":session_id}))["session"],
        historical
    );
    assert_eq!(
        client.ok(
            "record.backlinks",
            json!({"kind":"location","targetId":location_id})
        )["record"]["available"],
        false
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("record.lifecycle.get", json!({"target":location}))["record"]["status"],
        "archived"
    );
    assert_eq!(
        client.ok("map.get", json!({"mapId":map_id}))["map"]["pins"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":npc,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    presenter_action(&mut client, "presentation.stop");
    assert_eq!(
        client.ok("token.get", json!({"mapId":map_id,"tokenId":left_token}))["token"]["sourceId"],
        npc_id
    );
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    let copy = {
        let copy = folder.path().join("archive-copy.campaign");
        assert_eq!(
            client.ok(
                "campaign.saveCopy",
                json!({"path":copy,"expectedRevision":rev})
            )["databaseVersion"],
            30
        );
        copy
    };
    client.close();
    let mut reopen_paths = vec![path];
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    reopen_paths.push(copy);
    for path in reopen_paths {
        let mut reopened = Client::new();
        reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
        assert_eq!(
            reopened.ok("record.lifecycle.get", json!({"target":npc}))["record"]["status"],
            "archived"
        );
        assert_eq!(
            reopened.ok("session.get", json!({"sessionId":session_id}))["session"],
            historical
        );
        assert_eq!(reopened.ok("npc.list", json!({}))["npcs"], json!([]));
    }
}

#[test]
fn lifecycle_blocks_reexposure_of_historical_presenter_markers_and_deleted_records() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("archive-presenter.campaign");
    let mut client = Client::new();
    let (mut rev, map_id, _, left, right) = map_fog_fixture(&mut client);
    let map = client.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    let npc_id = map["tokens"][0]["sourceId"].clone();
    let npc = json!({"kind":"npc","id":npc_id});
    edit_fixture_map(
        &mut client,
        "map.fog.paint",
        &map_id,
        &mut rev,
        json!({"mode":"reveal","rects":[{"min":{"x":0,"y":0},"max":{"x":1,"y":1}}]}),
    );
    edit_fixture_map(
        &mut client,
        "map.visibility.set",
        &map_id,
        &mut rev,
        json!({"target":{"kind":"token","tokenId":left},"visible":true,"publicLabel":"Retired guide"}),
    );
    rev = revision(&client.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    presenter_stage(&mut client, json!({"kind":"map","mapId":map_id}));
    presenter_action(&mut client, "presentation.play");
    let held = client.ok("presentation.live", json!({}));
    assert_eq!(held["markers"].as_array().unwrap().len(), 1);
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":npc,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("presentation.live", json!({}))["markers"],
        json!([])
    );
    assert_eq!(
        client.ok("token.list", json!({"mapId":map_id}))["tokens"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    rev = revision(&client.ok(
        "record.restore",
        json!({"target":npc,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), held);
    presenter_action(&mut client, "presentation.pause");
    // Remove both placements on an ordinary save first, so the historical
    // held frame predates the saved map's latest placement identity.
    rev = revision(&client.ok(
        "token.remove",
        json!({"mapId":map_id,"tokenId":left,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok(
        "token.remove",
        json!({"mapId":map_id,"tokenId":right,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), held);
    assert_eq!(
        client.ok("presentation.status", json!({}))["next"]["markers"],
        json!([])
    );
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":npc,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("presentation.live", json!({})),
        held,
        "active Pause remains exactly held"
    );
    let discarded = presenter_action(&mut client, "presentation.discard");
    assert_eq!(discarded["live"], held);
    assert_eq!(
        discarded["next"]["markers"],
        json!([]),
        "cannot stage archived historical marker by Discard"
    );
    assert_eq!(
        presenter_action(&mut client, "presentation.resume")["live"]["markers"],
        json!([])
    );
    // Restore, place again, and delete permanently after an active pause.
    rev = revision(&client.ok(
        "record.restore",
        json!({"target":npc,"expectedRevision":rev}),
    ));
    let token=client.ok("token.create",json!({"mapId":map_id,"sourceKind":"npc","sourceId":npc_id,"x":0.25,"y":0.5,"expectedRevision":rev}));
    rev = revision(&token);
    edit_fixture_map(
        &mut client,
        "map.visibility.set",
        &map_id,
        &mut rev,
        json!({"target":{"kind":"token","tokenId":token["token"]["id"]},"visible":true,"publicLabel":"Temporary guide"}),
    );
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let live = client.ok("presentation.live", json!({}));
    assert_eq!(live["markers"].as_array().unwrap().len(), 1);
    presenter_action(&mut client, "presentation.pause");
    rev = revision(&client.ok(
        "record.deletePermanent",
        json!({"target":npc,"expectedRevision":rev,"confirmation":{"target":npc,"confirmed":true}}),
    ));
    client.ok("campaign.save", json!({"expectedRevision":rev}));
    assert_eq!(client.ok("presentation.live", json!({})), live);
    presenter_action(&mut client, "presentation.stop");
    client.close();
    let mut client = Client::new();
    rev = revision(&client.ok("campaign.open", json!({"path":path,"expectedRevision":0})));
    assert_eq!(
        presenter_action(&mut client, "presentation.play")["live"]["markers"],
        json!([])
    );
    presenter_action(&mut client, "presentation.resume");
    // Direct card deletion saved while stopped must not re-expose old card.
    let npc = client.ok(
        "npc.create",
        json!({"name":"Expired record","expectedRevision":rev}),
    );
    rev = revision(&npc);
    let id = npc["npc"]["id"].clone();
    let target = json!({"kind":"npc","id":id});
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    presenter_stage(&mut client, json!({"kind":"npc","npcId":id}));
    presenter_action(&mut client, "presentation.stop");
    rev=revision(&client.ok("record.deletePermanent",json!({"target":target,"expectedRevision":rev,"confirmation":{"target":target,"confirmed":true}})));
    client.ok("campaign.save", json!({"expectedRevision":rev}));
    client.close();
    let mut reopened = Client::new();
    reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(
        presenter_action(&mut reopened, "presentation.play")["live"],
        json!({"kind":"blank"})
    );
}

fn presenter_layers(client: &mut Client, action: Value) -> Value {
    let mut params = presenter_params(client);
    params["action"] = action;
    client.ok("presentation.layers.apply", params)
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn presenter_layers_are_saved_only_frozen_and_private_with_archive_copy_and_restore() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("layers.campaign");
    let copy_path = folder.path().join("layers-copy.campaign");
    let mut client = Client::new();
    let created = client.ok(
        "campaign.new",
        json!({"name":"Layer fixture","expectedRevision":0}),
    );
    let guide = client.ok(
        "npc.create",
        json!({"name":"Guide","expectedRevision":revision(&created)}),
    );
    let guide_id = guide["npc"]["id"].clone();
    let stranger = client.ok(
        "npc.create",
        json!({"name":"PRIVATE_UNKNOWN_NAME","expectedRevision":revision(&guide)}),
    );
    let stranger_id = stranger["npc"]["id"].clone();
    let portrait = concat!("data:image/png;base64,",
       "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII=");
    let mut dossier = guide["npc"]["presentation"].clone();
    dossier["playerDescription"] = json!("A familiar guide.");
    dossier["portrait"] = json!({"type":"img","url":portrait});
    let updated = client.ok(
        "npc.update",
        json!({
            "npcId":guide_id,"presentation":dossier,
            "notes":[{"type":"p","children":[{"text":"PRIVATE_GUIDE_NOTE"}]}],
            "expectedRevision":revision(&stranger)
        }),
    );
    let mut stranger_dossier = stranger["npc"]["presentation"].clone();
    stranger_dossier["playerDescription"] = json!("PRIVATE_UNREVEALED_DESCRIPTION");
    let private_portrait = "data:image/png;base64,iVBORw0KGgpQUklWQVRFX1VOS05PV05fUE9SVFJBSVQ=";
    stranger_dossier["portrait"] = json!({"type":"img","url":private_portrait});
    let updated = client.ok(
        "npc.update",
        json!({
            "npcId":stranger_id,"presentation":stranger_dossier,
            "notes":[{"type":"p","children":[{"text":"PRIVATE_UNKNOWN_NOTE"}]}],
            "expectedRevision":revision(&updated)
        }),
    );
    let mut rev = revision(&client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&updated)}),
    ));
    let history = client.ok("history.status", json!({}));
    let campaign = client.ok("campaign.inspect", json!({}));
    let workspace = client.ok("workspace.status", json!({}));
    presenter_stage(&mut client, json!({"kind":"inventory"}));
    presenter_action(&mut client, "presentation.play");
    assert_eq!(
        client.ok("presentation.live", json!({}))["kind"],
        "inventory"
    );
    let stale = presenter_params(&mut client);
    presenter_layers(
        &mut client,
        json!({
            "kind":"setPresence","settings":{"visible":true,"placement":"left","entries":[
              {"npcId":stranger_id,"speaking":true},
              {"npcId":guide_id,"identity":"public","speaking":false}
            ]}
        }),
    );
    presenter_layers(
        &mut client,
        json!({"kind":"setSpotlight","selection":{"kind":"npc","npcId":guide_id}}),
    );
    let status = presenter_layers(
        &mut client,
        json!({"kind":"configureHint","enabledViews":["inventory","characters"]}),
    );
    assert_eq!(
        status["liveLayers"]["presence"]["entries"][0]["npcId"],
        stranger_id
    );
    assert!(
        status["live"]["hint"].is_null(),
        "configuration itself does not show a hint"
    );
    let shown = presenter_layers(&mut client, json!({"kind":"showHint"}));
    let held = shown["live"].clone();
    assert_eq!(held["kind"], "composition");
    assert_eq!(held["base"]["kind"], "inventory");
    assert_eq!(held["spotlight"]["description"], "A familiar guide.");
    assert_eq!(
        held["presence"]["entries"][0],
        json!({"identity":"unknown","label":"Unknown","speaking":true})
    );
    assert_eq!(
        held["presence"]["entries"][1],
        json!({"identity":"public","name":"Guide","portraitUrl":portrait,"speaking":false})
    );
    assert_eq!(
        held["hint"],
        json!({"views":["inventory","characters"],"current":"inventory"})
    );
    assert_eq!(client.ok("presentation.live", json!({})), held);
    let serialized = serde_json::to_string(&held).unwrap();
    for canary in [
        "PRIVATE_UNKNOWN_NAME",
        "PRIVATE_UNKNOWN_NOTE",
        "PRIVATE_UNREVEALED_DESCRIPTION",
        "PRIVATE_GUIDE_NOTE",
        private_portrait,
        guide_id.as_str().unwrap(),
        stranger_id.as_str().unwrap(),
    ] {
        assert!(!serialized.contains(canary), "{canary}");
    }
    let mut stale = stale;
    stale["action"] = json!({"kind":"dismissSpotlight"});
    assert_eq!(
        error_code(&client.request("presentation.layers.apply", stale)),
        "conflict"
    );
    let mut invalid = presenter_params(&mut client);
    invalid["action"] = json!({"kind":"setPresence","settings":{"visible":true,"entries":[{"npcId":stranger_id,"identity":"unknown","name":"PRIVATE_INJECTED"}]}});
    assert_eq!(
        error_code(&client.request("presentation.layers.apply", invalid)),
        "invalid_params"
    );
    assert_eq!(client.ok("presentation.live", json!({})), held);
    assert_eq!(client.ok("campaign.inspect", json!({})), campaign);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("workspace.status", json!({})), workspace);

    presenter_action(&mut client, "presentation.pause");
    let paused = client.ok("presentation.status", json!({}));
    assert_eq!(paused["live"], held);
    let dismissed = presenter_layers(&mut client, json!({"kind":"dismissSpotlight"}));
    assert_eq!(dismissed["live"], held);
    assert!(dismissed["next"]["spotlight"].is_null());
    assert_eq!(dismissed["next"]["presence"], held["presence"]);
    assert_eq!(
        presenter_action(&mut client, "presentation.discard")["next"],
        held
    );

    // Saved public edits change Next only; the old portrait is now held only
    // by the paused checkpoint (not by any saved campaign record).
    dossier["portrait"] = Value::Null;
    dossier["playerDescription"] = json!("Updated saved guide.");
    rev = revision(&client.ok(
        "npc.update",
        json!({"npcId":guide_id,"presentation":dossier,"expectedRevision":rev}),
    ));
    assert_eq!(client.ok("presentation.live", json!({})), held);
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let after = client.ok("presentation.status", json!({}));
    assert_eq!(after["live"], held);
    assert_eq!(
        after["next"]["spotlight"]["description"],
        "Updated saved guide."
    );
    assert!(after["next"]["presence"]["entries"][1]["portraitUrl"].is_null());
    let tick = presenter_layers(&mut client, json!({"kind":"tickHint"}));
    assert_eq!(tick["presentationRevision"], after["presentationRevision"]);
    assert_eq!(tick["live"], held);
    presenter_action(&mut client, "presentation.stop");
    let stopped = client.ok("presentation.status", json!({}));
    assert_eq!(stopped["live"], held);
    assert!(client.ok("presentation.live", json!({})).is_null());
    let copy = client.ok(
        "campaign.saveCopy",
        json!({"path":copy_path,"expectedRevision":rev}),
    );
    assert_eq!(copy["databaseVersion"], 30);
    assert_eq!(
        copy["assetCount"], 2,
        "checkpoint-only portrait and authored private portrait must be copied"
    );
    let mut reopened = Client::new();
    reopened.ok(
        "campaign.open",
        json!({"path":copy_path,"expectedRevision":0}),
    );
    assert_eq!(
        presenter_action(&mut reopened, "presentation.play")["live"],
        held
    );
    let resumed = presenter_action(&mut reopened, "presentation.resume");
    assert_eq!(
        resumed["live"]["spotlight"]["description"],
        "Updated saved guide."
    );
    assert_eq!(resumed["live"]["hint"]["current"], "inventory");
    assert_eq!(resumed["live"], resumed["next"]);
    reopened.close();

    // Lifecycle changes are saved-only. Active pause retains the historical
    // held output, but discarded/stopped frames cannot re-expose an archive.
    presenter_action(&mut client, "presentation.play");
    assert_eq!(client.ok("presentation.live", json!({})), held);
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":{"kind":"npc","id":guide_id},"expectedRevision":rev}),
    ));
    assert_eq!(client.ok("presentation.live", json!({})), held);
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let archived = client.ok("presentation.status", json!({}));
    assert_eq!(archived["live"], held);
    assert!(archived["next"]["spotlight"].is_null());
    assert_eq!(
        archived["next"]["presence"]["entries"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let discarded = presenter_action(&mut client, "presentation.discard");
    assert!(discarded["next"]["spotlight"].is_null());
    assert_eq!(
        discarded["next"]["presence"]["entries"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let resumed = presenter_action(&mut client, "presentation.resume");
    assert!(resumed["live"]["spotlight"].is_null());
    assert_eq!(
        resumed["live"]["presence"]["entries"],
        json!([{"identity":"unknown","label":"Unknown","speaking":true}])
    );
    let mut reject = presenter_params(&mut client);
    reject["action"] = json!({"kind":"setSpotlight","selection":{"kind":"npc","npcId":guide_id}});
    assert_eq!(
        error_code(&client.request("presentation.layers.apply", reject)),
        "validation"
    );
    let moved_base = presenter_stage(
        &mut client,
        json!({"kind":"directory","directoryKind":"characters"}),
    );
    assert_eq!(moved_base["live"]["base"]["kind"], "directory");
    assert_eq!(moved_base["live"]["hint"]["current"], "characters");
    assert_eq!(moved_base["live"]["presence"], resumed["live"]["presence"]);
    let hidden = presenter_layers(
        &mut client,
        json!({"kind":"setPresence","settings":{"visible":false,"entries":[{"npcId":stranger_id}]}}),
    );
    assert!(hidden["live"]["presence"].is_null());
    let base = presenter_layers(&mut client, json!({"kind":"dismissHint"}));
    assert_eq!(
        base["live"],
        json!({"kind":"directory","directoryKind":"characters","entries":[]})
    );
    assert_eq!(client.ok("campaign.inspect", json!({}))["revision"], rev);
    let visible = presenter_layers(
        &mut client,
        json!({"kind":"setPresence","settings":{
            "visible":true,"entries":[{"npcId":stranger_id}]}
        }),
    );
    let held_unknown = visible["live"].clone();
    presenter_action(&mut client, "presentation.pause");
    let target = json!({"kind":"npc","id":stranger_id});
    rev = revision(&client.ok("record.deletePermanent", json!({"target":target,"expectedRevision":rev,"confirmation":{"target":target,"confirmed":true}})));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), held_unknown);
    presenter_action(&mut client, "presentation.stop");
    let replay = presenter_action(&mut client, "presentation.play");
    assert_eq!(
        replay["live"],
        json!({"kind":"directory","directoryKind":"characters","entries":[]})
    );
    assert_eq!(client.ok("campaign.inspect", json!({}))["revision"], rev);
    presenter_action(&mut client, "presentation.stop");
    client.close();
}

#[test]
fn global_record_search_filters_archives_resolves_paths_and_never_mutates() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("record-search.campaign");
    let mut client = Client::new();
    let discovery = client.ok("system.describe", json!({}));
    assert!(discovery["queries"]
        .as_array()
        .unwrap()
        .contains(&json!("record.search")));
    assert!(!discovery["mutations"]
        .as_array()
        .unwrap()
        .contains(&json!("record.search")));
    let schema = &discovery["methods"]["record.search"];
    assert_eq!(schema["properties"]["query"]["type"], "string");
    assert_eq!(schema["required"], json!(["query"]));
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(
        error_code(&client.request("record.search", json!({"query":""}))),
        "no_campaign"
    );
    let mut rev = revision(&client.ok(
        "campaign.new",
        json!({"name":"Search fixture","expectedRevision":0}),
    ));
    let first = client.ok(
        "npc.create",
        json!({"name":"Élodie Market","expectedRevision":rev}),
    );
    rev = revision(&first);
    let first_id = first["npc"]["id"].clone();
    let second = client.ok(
        "npc.create",
        json!({"name":"Élodie Market","expectedRevision":rev}),
    );
    rev = revision(&second);
    let second_id = second["npc"]["id"].clone();
    assert_ne!(first_id, second_id);
    rev=revision(&client.ok("npc.update",json!({"npcId":first_id,"notes":[{"type":"p","children":[{"text":"PRIVATE_BODY_CANARY"}]}],"expectedRevision":rev})));
    let root = client.ok(
        "location.create",
        json!({"name":"Northern Coast","expectedRevision":rev}),
    );
    rev = revision(&root);
    let root_id = root["location"]["id"].clone();
    let harbor = client.ok(
        "location.create",
        json!({"name":"Harbour","parentId":root_id,"expectedRevision":rev}),
    );
    rev = revision(&harbor);
    let harbor_id = harbor["location"]["id"].clone();
    let market = client.ok(
        "location.create",
        json!({"name":"Market","parentId":harbor_id,"expectedRevision":rev}),
    );
    rev = revision(&market);
    let market_id = market["location"]["id"].clone();
    let thread = client.ok(
        "thread.create",
        json!({"title":"Market Festival","expectedRevision":rev}),
    );
    rev = revision(&thread);
    let thread_id = thread["thread"]["id"].clone();
    let mut thread_record = thread["thread"].clone();
    thread_record["origin"] = json!("PRIVATE_ORIGIN_CANARY");
    rev = revision(&client.ok(
        "thread.update",
        json!({"thread":thread_record,"expectedRevision":rev}),
    ));
    let item = client.ok(
        "item.create",
        json!({"name":"Market Ledger","expectedRevision":rev}),
    );
    rev = revision(&item);
    let item_id = item["item"]["id"].clone();
    let target = json!({"kind":"npc","id":first_id});
    let all_query = json!({"query":" market ","scope":"all"});
    let active_query = json!({"query":"MARKET"});
    let initial = client.ok("record.search", active_query.clone());
    assert_eq!(initial["total"], 5);
    assert_eq!(
        initial["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|record| record["target"]["id"].clone())
            .collect::<Vec<_>>(),
        [
            first_id.clone(),
            second_id.clone(),
            market_id.clone(),
            thread_id.clone(),
            item_id.clone()
        ]
    );
    let initial_unicode = client.ok("record.search", json!({"query":"ÉLODIE","kind":"npc"}));
    assert_eq!(initial_unicode["total"], 2);
    assert_eq!(initial_unicode["records"][0]["target"], target);
    assert_eq!(initial_unicode["records"][1]["target"]["id"], second_id);
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":target,"expectedRevision":rev}),
    ));
    let archived = client.ok(
        "record.search",
        json!({"query":"Élodie","scope":"archived"}),
    );
    assert_eq!(archived["total"], 1);
    assert_eq!(
        archived["records"][0],
        json!({"target":target,"name":"Élodie Market","nameTruncated":false,"status":"archived","locationPath":null,"locationPathTruncated":false})
    );
    let active = client.ok("record.search", active_query.clone());
    assert_eq!(active["total"], 4);
    assert_eq!(active["records"][0]["target"]["id"], second_id);
    let full = client.ok("record.search", all_query.clone());
    assert_eq!(full["total"], 5);
    let first_page = client.ok(
        "record.search",
        json!({"query":"market","scope":"all","limit":2}),
    );
    assert_eq!(first_page["nextOffset"], 2);
    let second_page = client.ok(
        "record.search",
        json!({"query":"market","scope":"all","limit":2,"offset":2}),
    );
    assert_eq!(second_page["nextOffset"], 4);
    let third_page = client.ok(
        "record.search",
        json!({"query":"market","scope":"all","limit":2,"offset":4}),
    );
    assert_eq!(third_page["nextOffset"], Value::Null);
    let records: Vec<_> = [first_page, second_page, third_page]
        .into_iter()
        .flat_map(|page| {
            assert_eq!(page["revision"], rev);
            page["records"].as_array().unwrap().clone()
        })
        .collect();
    assert_eq!(records, *full["records"].as_array().unwrap());
    let path_query = json!({"query":"northern market","kind":"location"});
    let nested = client.ok("record.search", path_query.clone());
    assert_eq!(nested["total"], 1);
    assert_eq!(nested["records"][0]["target"]["id"], market_id);
    assert_eq!(
        nested["records"][0]["locationPath"],
        "Northern Coast › Harbour"
    );
    // Archived ancestors are still GM context; filtering applies to the hit.
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":{"kind":"location","id":root_id},"expectedRevision":rev}),
    ));
    assert_eq!(
        client.ok("record.search", path_query.clone())["records"],
        nested["records"]
    );
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let workspace = client.ok("workspace.status", json!({}));
    let presenter = client.ok("presentation.status", json!({}));
    for canary in ["PRIVATE_BODY_CANARY", "PRIVATE_ORIGIN_CANARY"] {
        assert_eq!(
            client.ok("record.search", json!({"query":canary,"scope":"all"}))["total"],
            0
        );
        assert!(!full.to_string().contains(canary));
    }
    for invalid in [
        json!({"query":"","limit":0}),
        json!({"query":"","limit":257}),
        json!({"query":"x".repeat(513)}),
        json!({"query":"x ".repeat(33)}),
    ] {
        assert_rejected(&mut client, "record.search", invalid, "validation");
    }
    for invalid in [
        json!({"query":"","scope":"known"}),
        json!({"query":"","kind":"pin"}),
        json!({"query":"","privateFields":true}),
        json!({"scope":"all"}),
    ] {
        assert_rejected(&mut client, "record.search", invalid, "invalid_params");
    }
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("workspace.status", json!({})), workspace);
    assert_eq!(client.ok("presentation.status", json!({})), presenter);
    rev = revision(&client.ok(
        "record.restore",
        json!({"target":target,"expectedRevision":rev}),
    ));
    assert_eq!(client.ok("record.search", active_query.clone())["total"], 5);
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("record.search", active_query.clone())["total"], 4);
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("record.search", active_query.clone())["total"], 5);
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":target,"expectedRevision":rev}),
    ));
    client.ok("campaign.save", json!({"path":path,"expectedRevision":rev}));
    let expected = client.ok("record.search", all_query.clone())["records"].clone();
    client.close();
    let mut fresh = Client::new();
    fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(fresh.ok("record.search", all_query)["records"], expected);
    assert_eq!(fresh.ok("record.search", active_query)["total"], 4);
    assert_eq!(
        fresh.ok("record.search", path_query)["records"],
        nested["records"]
    );
    fresh.close();
}

#[test]
fn thread_origin_preserves_exact_session_beat_history_and_dossier_atomicity() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("thread-origin.campaign");
    let mut client = Client::new();
    let discovery = client.ok("system.describe", json!({}));
    assert!(discovery["queries"]
        .as_array()
        .unwrap()
        .contains(&json!("thread.origin.get")));
    assert_eq!(
        discovery["methods"]["thread.origin.get"]["required"],
        json!(["threadId"])
    );
    assert_eq!(
        discovery["methods"]["thread.origin.get"]["additionalProperties"],
        false
    );
    assert_eq!(
        error_code(&client.request("thread.origin.get", json!({"threadId":"missing"}))),
        "no_campaign"
    );
    let mut rev = revision(&client.ok(
        "campaign.new",
        json!({"name":"Origin proof","expectedRevision":0}),
    ));
    let first=client.ok("session.create",json!({"title":"First visit","beats":[{"id":"same-beat","title":"First clue","status":"planned","notes":[{"type":"p","children":[{"text":"PRIVATE_BEAT_CONTENT"}]}]}],"expectedRevision":rev}));
    rev = revision(&first);
    let first_id = first["session"]["id"].clone();
    let second=client.ok("session.create",json!({"title":"Second visit","beats":[{"id":"same-beat","title":"Namesake clue","status":"planned","notes":[{"type":"p","children":[{"text":""}]}]},{"id":"only-second","title":"Other clue","status":"planned","notes":[{"type":"p","children":[{"text":""}]}]}],"expectedRevision":rev}));
    rev = revision(&second);
    let second_id = second["session"]["id"].clone();
    let thread = client.ok(
        "thread.create",
        json!({"title":"Missing ledger","expectedRevision":rev}),
    );
    rev = revision(&thread);
    let thread_id = thread["thread"]["id"].clone();
    let query = json!({"threadId":thread_id});
    let origin = json!({"kind":"beat","sessionId":first_id,"beatId":"same-beat"});
    assert_eq!(
        client.ok("thread.origin.get", query.clone())["originRef"],
        Value::Null
    );
    rev = revision(&client.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    presenter_stage(&mut client, json!({"kind":"inventory"}));
    presenter_action(&mut client, "presentation.play");
    let live = client.ok("presentation.live", json!({}));
    let presenter = client.ok("presentation.status", json!({}));
    let workspace = client.ok("workspace.status", json!({}));
    let session_before = client.ok("session.get", json!({"sessionId":first_id}))["session"].clone();
    let knowledge_before = client.ok("knowledge.list", json!({}))["records"].clone();
    let history_before = client.ok("history.status", json!({}));
    let mut dossier = thread["thread"].clone();
    dossier["originRef"] = origin.clone();
    dossier["origin"] = json!("PRIVATE_WRITTEN_ORIGIN");
    dossier["sourceLabel"] = json!("A rumor");
    dossier["title"] = json!("Ledger mystery");
    let saved = client.ok(
        "thread.update",
        json!({"thread":dossier,"expectedRevision":rev}),
    );
    rev = revision(&saved);
    assert_eq!(saved["thread"]["originRef"], origin);
    assert_eq!(saved["thread"]["origin"], "PRIVATE_WRITTEN_ORIGIN");
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["length"]
            .as_u64()
            .unwrap(),
        history_before["history"]["length"].as_u64().unwrap() + 1
    );
    assert_eq!(
        revision(&client.ok(
            "thread.update",
            json!({"thread":saved["thread"],"expectedRevision":rev})
        )),
        rev
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("thread.origin.get", query.clone())["originRef"],
        Value::Null
    );
    assert_eq!(
        client.ok("thread.get", query.clone())["thread"]["title"],
        "Missing ledger"
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("thread.origin.get", query.clone())["originRef"],
        origin
    );
    let resolved = client.ok("thread.origin.get", query.clone());
    assert_eq!(
        resolved["resolved"],
        json!({
            "sessionId":first_id,"sessionTitle":"First visit","sessionTitleTruncated":false,
            "sessionAvailable":true,"sessionArchived":false,"beatId":"same-beat",
            "beatTitle":"First clue","beatTitleTruncated":false,"beatAvailable":true
        })
    );
    assert_eq!(
        client.ok("session.get", json!({"sessionId":first_id}))["session"],
        session_before
    );
    assert_eq!(
        client.ok("knowledge.list", json!({}))["records"],
        knowledge_before
    );
    assert_eq!(client.ok("workspace.status", json!({})), workspace);
    assert_eq!(client.ok("presentation.live", json!({})), live);
    assert_eq!(
        client.ok("presentation.status", json!({}))["presentationRevision"],
        presenter["presentationRevision"]
    );
    let current = client.ok("thread.get", query.clone())["thread"].clone();
    for (invalid, code) in [
        (
            json!({"kind":"beat","sessionId":first_id,"beatId":"only-second"}),
            "not_found",
        ),
        (json!({"kind":"session","sessionId":"missing"}), "not_found"),
        (
            json!({"kind":"beat","sessionId":first_id,"beatId":" "}),
            "validation",
        ),
        (
            json!({"kind":"session","sessionId":first_id,"beatId":"same-beat"}),
            "invalid_params",
        ),
        (
            json!({"kind":"beat","sessionId":first_id}),
            "invalid_params",
        ),
    ] {
        let mut changed = current.clone();
        changed["originRef"] = invalid;
        assert_rejected(
            &mut client,
            "thread.update",
            json!({"thread":changed,"expectedRevision":rev}),
            code,
        );
    }
    assert_rejected(
        &mut client,
        "thread.update",
        json!({"thread":current,"expectedRevision":rev-1}),
        "conflict",
    );
    // Older clients omit the additive field; the accepted origin is preserved.
    let mut omitted = current.clone();
    omitted.as_object_mut().unwrap().remove("originRef");
    omitted["origin"] = json!("Revised written context");
    rev = revision(&client.ok(
        "thread.update",
        json!({"thread":omitted,"expectedRevision":rev}),
    ));
    assert_eq!(
        client.ok("thread.origin.get", query.clone())["originRef"],
        origin
    );
    let mut first_session =
        client.ok("session.get", json!({"sessionId":first_id}))["session"].clone();
    first_session["title"] = json!("Renamed visit");
    first_session["beats"][0]["title"] = json!("Renamed clue");
    rev = revision(&client.ok(
        "session.update",
        json!({"session":first_session,"expectedRevision":rev}),
    ));
    let renamed = client.ok("thread.origin.get", query.clone());
    assert_eq!(renamed["resolved"]["sessionTitle"], "Renamed visit");
    assert_eq!(renamed["resolved"]["beatTitle"], "Renamed clue");
    let outgoing = json!({"kind":"thread","sourceId":thread_id});
    let incoming = json!({"kind":"session","targetId":first_id});
    let edge = client.ok("record.references", outgoing.clone())["edges"][0].clone();
    assert_eq!(edge["relation"], "threadOriginBeat");
    assert_eq!(edge["target"]["id"], first_id);
    assert_eq!(edge["target"]["name"], "Renamed visit");
    assert_eq!(
        edge["context"],
        json!({"kind":"threadOriginBeat","sessionId":first_id,"beatId":"same-beat","beatAvailable":true})
    );
    assert_eq!(edge["label"], Value::Null);
    assert!(!edge.to_string().contains("Renamed clue"));
    assert!(!edge.to_string().contains("PRIVATE_BEAT_CONTENT"));
    assert!(!edge.to_string().contains("PRIVATE_WRITTEN_ORIGIN"));
    assert_eq!(
        client.ok("record.backlinks", incoming.clone())["edges"],
        json!([edge])
    );
    assert_eq!(
        client.ok(
            "record.backlinks",
            json!({"kind":"session","targetId":second_id})
        )["total"],
        0
    );
    let first_target = json!({"kind":"session","id":first_id});
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":first_target,"expectedRevision":rev}),
    ));
    assert_eq!(
        client.ok("thread.origin.get", query.clone())["resolved"]["sessionArchived"],
        true
    );
    assert_eq!(
        client.ok("record.backlinks", incoming.clone())["record"]["archived"],
        true
    );
    let other = client.ok(
        "thread.create",
        json!({"title":"Other origin","expectedRevision":rev}),
    );
    rev = revision(&other);
    let other_id = other["thread"]["id"].clone();
    let mut other_dossier = other["thread"].clone();
    other_dossier["originRef"] = origin.clone();
    assert_rejected(
        &mut client,
        "thread.update",
        json!({"thread":other_dossier,"expectedRevision":rev}),
        "archived_record",
    );
    let mut retained = client.ok("thread.get", query.clone())["thread"].clone();
    retained["sourceLabel"] = json!("Historical rumor");
    rev = revision(&client.ok(
        "thread.update",
        json!({"thread":retained,"expectedRevision":rev}),
    ));
    other_dossier["originRef"] = json!({"kind":"session","sessionId":second_id});
    rev = revision(&client.ok(
        "thread.update",
        json!({"thread":other_dossier,"expectedRevision":rev}),
    ));
    let session_only = client.ok("thread.origin.get", json!({"threadId":other_id}));
    assert_eq!(session_only["resolved"]["beatAvailable"], Value::Null);
    assert_eq!(
        client.ok(
            "record.references",
            json!({"kind":"thread","sourceId":other_id})
        )["edges"][0]["relation"],
        "threadOriginSession"
    );
    rev = revision(&client.ok(
        "record.restore",
        json!({"target":first_target,"expectedRevision":rev}),
    ));
    let mut first_session =
        client.ok("session.get", json!({"sessionId":first_id}))["session"].clone();
    first_session["beats"] = json!([]);
    rev = revision(&client.ok(
        "session.update",
        json!({"session":first_session,"expectedRevision":rev}),
    ));
    let missing_beat = client.ok("thread.origin.get", query.clone());
    assert_eq!(missing_beat["originRef"], origin);
    assert_eq!(missing_beat["resolved"]["sessionAvailable"], true);
    assert_eq!(missing_beat["resolved"]["beatAvailable"], false);
    assert_eq!(missing_beat["resolved"]["beatTitle"], Value::Null);
    assert_eq!(
        client.ok("record.backlinks", incoming.clone())["edges"][0]["context"]["beatAvailable"],
        false
    );
    rev=revision(&client.ok("record.deletePermanent",json!({"target":first_target,"expectedRevision":rev,"confirmation":{"target":first_target,"confirmed":true}})));
    let missing_session = client.ok("thread.origin.get", query.clone());
    assert_eq!(missing_session["originRef"], origin);
    assert_eq!(missing_session["resolved"]["sessionAvailable"], false);
    assert_eq!(missing_session["resolved"]["beatAvailable"], false);
    assert_eq!(
        client.ok("record.backlinks", incoming.clone())["record"]["available"],
        false
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("thread.origin.get", query.clone())["resolved"]["sessionAvailable"],
        true
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    let mut clear = client.ok("thread.get", query.clone())["thread"].clone();
    clear["originRef"] = Value::Null;
    rev = revision(&client.ok(
        "thread.update",
        json!({"thread":clear,"expectedRevision":rev}),
    ));
    assert_eq!(
        client.ok("thread.origin.get", query.clone())["originRef"],
        Value::Null
    );
    assert_eq!(client.ok("record.backlinks", incoming.clone())["total"], 0);
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("thread.origin.get", query.clone())["originRef"],
        origin
    );
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), live);
    assert_eq!(
        client.ok("presentation.status", json!({}))["presentationRevision"],
        presenter["presentationRevision"]
    );
    assert_eq!(
        client.ok("knowledge.list", json!({}))["records"],
        knowledge_before
    );
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    let copy = {
        let dest = folder.path().join("origin-copy.campaign");
        assert_eq!(
            client.ok(
                "campaign.saveCopy",
                json!({"path":dest,"expectedRevision":rev})
            )["databaseVersion"],
            30
        );
        dest
    };
    let expected = client.ok("thread.origin.get", query.clone());
    client.close();
    let mut paths = vec![path];
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    paths.push(copy);
    for path in paths {
        let mut fresh = Client::new();
        fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
        let restored = fresh.ok("thread.origin.get", query.clone());
        assert_eq!(restored["originRef"], expected["originRef"]);
        assert_eq!(restored["resolved"], expected["resolved"]);
        assert_eq!(
            fresh.ok("record.backlinks", incoming.clone())["edges"][0]["context"]["beatAvailable"],
            false
        );
        assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
        fresh.close();
    }
}

#[test]
fn presenter_base_budget_rejects_oversize_directory_and_failed_refresh_is_atomic() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("base-budget.campaign");
    let mut client = Client::new();
    let mut rev = revision(&client.ok(
        "campaign.new",
        json!({"name":"Base budget","expectedRevision":0}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    // Individually bounded, signature-bearing synthetic card raster bytes
    // under the existing card contract (not a renderer decode proof). A
    // shared immutable asset is only imported once, but each directory
    // entry would hydrate its own public URL; three exceed 32 MiB.
    let mut data = "data:image/png;base64,iVBORw0KGgoA".to_owned();
    data.push_str(&"AAAA".repeat((8 * 1024 * 1024 + 1 - 9) / 3));
    let portrait = client.ok("asset.import", json!({"data":data}))["url"].clone();
    let add_known = |client: &mut Client, rev: u64, index: u32| {
        let npc = client.ok(
            "npc.create",
            json!({"name":format!("Known {index}"),"expectedRevision":rev}),
        );
        let rev = revision(&npc);
        let npc_id = npc["npc"]["id"].clone();
        let mut presentation = npc["npc"]["presentation"].clone();
        presentation["portrait"] = json!({"type":"img","url":portrait});
        let rev = revision(&client.ok(
            "npc.update",
            json!({"npcId":npc_id,"presentation":presentation,"expectedRevision":rev}),
        ));
        revision(&client.ok(
            "knowledge.set",
            json!({"target":{"kind":"npc","id":npc_id},"state":"known","expectedRevision":rev}),
        ))
    };
    rev = add_known(&mut client, rev, 1);
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let selection = json!({"kind":"directory","directoryKind":"characters"});
    presenter_stage(&mut client, selection.clone());
    presenter_action(&mut client, "presentation.play");
    let held = client.ok("presentation.live", json!({}));
    assert_eq!(held["entries"].as_array().unwrap().len(), 1);
    let presenter_before =
        client.ok("presentation.status", json!({}))["presentationRevision"].clone();
    rev = add_known(&mut client, rev, 2);
    rev = add_known(&mut client, rev, 3);
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let failed = client.request("campaign.save", json!({"expectedRevision":rev}));
    assert_eq!(error_code(&failed), "validation");
    assert!(failed["error"]["message"]
        .as_str()
        .unwrap()
        .contains("32 MiB"));
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("presentation.live", json!({})), held);
    assert_eq!(
        client.ok("presentation.status", json!({}))["presentationRevision"],
        presenter_before
    );
    // Save Copy still sees the last committed one-record campaign, not the
    // failed refresh candidate, proving the save and checkpoint were atomic.
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let copy = folder.path().join("before-retry.campaign");
        client.ok(
            "campaign.saveCopy",
            json!({"path":copy,"expectedRevision":rev}),
        );
        let mut fresh = Client::new();
        fresh.ok("campaign.open", json!({"path":copy,"expectedRevision":0}));
        assert_eq!(
            fresh.ok("knowledge.list", json!({"kind":"npc"}))["records"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(fresh.ok("presentation.status", json!({}))["live"], held);
        fresh.close();
    }
    presenter_stage(&mut client, json!({"kind":"blank"}));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let blank = client.ok("presentation.live", json!({}));
    assert_eq!(blank, json!({"kind":"blank"}));
    let mut params = presenter_params(&mut client);
    params["selection"] = selection.clone();
    let rejected = client.request("presentation.stage", params);
    assert_eq!(error_code(&rejected), "validation");
    assert!(rejected["error"]["message"]
        .as_str()
        .unwrap()
        .contains("32 MiB"));
    assert_eq!(client.ok("presentation.live", json!({})), blank);
    assert_eq!(client.ok("campaign.inspect", json!({}))["revision"], rev);
    presenter_action(&mut client, "presentation.stop");
    client.close();
    let mut fresh = Client::new();
    fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(
        fresh.ok("knowledge.list", json!({"kind":"npc"}))["records"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let mut params = presenter_params(&mut fresh);
    params["selection"] = selection;
    assert_eq!(
        error_code(&fresh.request("presentation.stage", params)),
        "validation"
    );
    assert!(fresh.ok("presentation.live", json!({})).is_null());
    fresh.close();
}

#[test]
fn search_archive_and_creature_definition_workspace_destinations_are_exact_and_independent() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("search-workspace.campaign");
    let mut client = Client::new();
    let mut rev = revision(&client.ok(
        "campaign.new",
        json!({"name":"Search and archive workspace","expectedRevision":0}),
    ));
    let definition = client.ok(
        "creature.definition.create",
        json!({
            "sourceId":"catalog-source","sourceVersion":"1","name":"Lantern guide",
            "statblock":{"fieldSetId":"dnd-5.5e","fieldSetVersion":1,"data":{}},
            "expectedRevision":rev
        }),
    );
    rev = revision(&definition);
    let definition_id = definition["definition"]["id"].clone();
    let instance = client.ok(
        "creature.instance.create",
        json!({"definitionId":definition_id,"name":"Lantern guide","expectedRevision":rev}),
    );
    rev = revision(&instance);
    let instance_id = instance["instance"]["id"].clone();
    let target = json!({"kind":"creatureDefinition","id":definition_id});
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":target,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    presenter_stage(&mut client, json!({"kind":"inventory"}));
    let presenting = presenter_action(&mut client, "presentation.play");
    let live = client.ok("presentation.live", json!({}));
    let dirty = client.ok(
        "npc.create",
        json!({"name":"Unsaved private draft","expectedRevision":rev}),
    );
    rev = revision(&dirty);
    let dirty_snapshot = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let initial = client.ok("workspace.status", json!({}));
    let search = json!({"kind":"directory","directory":"search"});
    let archive = json!({"kind":"directory","directory":"archive"});
    let def = json!({"kind":"record","recordKind":"creatureDefinition","recordId":definition_id});
    let placed = json!({"kind":"record","recordKind":"creature","recordId":instance_id});

    // Search/list query targets map to the corresponding exact persistent
    // workspace destinations. The old creature wire still means instance.
    let results = client.ok(
        "record.search",
        json!({"query":"lantern guide","scope":"all"}),
    );
    assert_eq!(results["records"].as_array().unwrap().len(), 2);
    assert_eq!(results["records"][0]["target"], target);
    assert_eq!(results["records"][0]["status"], "archived");
    assert_eq!(
        results["records"][1]["target"],
        json!({"kind":"creatureInstance","id":instance_id})
    );
    assert_eq!(results["records"][1]["status"], "active");
    let archived = client.ok("record.lifecycle.list", json!({"status":"archived"}));
    assert_eq!(archived["records"][0]["target"], target);

    let mut tabs = Vec::new();
    for destination in [&search, &archive, &def, &placed] {
        let opened = workspace_action(
            &mut client,
            json!({"kind":"open","destination":destination}),
        );
        assert_eq!(active_workspace_tab(&opened)["destination"], *destination);
        tabs.push(active_workspace_tab(&opened)["id"].clone());
        assert_eq!(opened["persisted"], true);
    }
    assert_eq!(
        tabs.iter().collect::<std::collections::HashSet<_>>().len(),
        4
    );
    let before_rejected = client.ok("workspace.status", json!({}));
    for destination in [
        json!({"kind":"record","recordKind":"creature","recordId":definition_id}),
        json!({"kind":"record","recordKind":"creatureDefinition","recordId":instance_id}),
        json!({"kind":"record","recordKind":"creatureDefinition","recordId":"missing"}),
        json!({"kind":"record","recordKind":"creatureDefinition","recordId":"x".repeat(257)}),
    ] {
        let rejected = client.request(
            "workspace.apply",
            workspace_params(
                &before_rejected,
                json!({"kind":"open","destination":destination}),
            ),
        );
        assert_eq!(error_code(&rejected), "validation");
        assert_eq!(client.ok("workspace.status", json!({})), before_rejected);
    }
    let stale = client.request(
        "workspace.apply",
        workspace_params(&initial, json!({"kind":"open","destination":archive})),
    );
    assert_eq!(error_code(&stale), "conflict");
    assert_eq!(client.ok("workspace.status", json!({})), before_rejected);
    let back = workspace_action(&mut client, json!({"kind":"navigate","direction":"back"}));
    // Archived definitions are still real identities for read-only navigation.
    assert_eq!(active_workspace_tab(&back)["destination"], def);
    let forward = workspace_action(
        &mut client,
        json!({"kind":"navigate","direction":"forward"}),
    );
    assert_eq!(active_workspace_tab(&forward)["destination"], placed);
    workspace_action(&mut client, json!({"kind":"close","tabId":tabs[3]}));
    let reopened_tab = workspace_action(&mut client, json!({"kind":"reopen"}));
    assert_eq!(active_workspace_tab(&reopened_tab)["destination"], placed);
    let final_before_delete = reopened_tab["state"].clone();
    assert_eq!(client.ok("campaign.inspect", json!({})), dirty_snapshot);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("presentation.live", json!({})), live);
    assert_eq!(
        client.ok("presentation.status", json!({}))["presentationRevision"],
        presenting["presentationRevision"]
    );

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    let copy = {
        let copy = folder.path().join("workspace-copy.campaign");
        assert_eq!(
            client.ok(
                "campaign.saveCopy",
                json!({"path":copy,"expectedRevision":rev})
            )["databaseVersion"],
            30
        );
        copy
    };
    // Build a clear history segment Archive → definition → instance, then
    // remove the definition. Back skips precisely the unavailable record,
    // without clearing its old tab or its instance's historical provenance.
    for destination in [&archive, &def, &placed] {
        workspace_action(
            &mut client,
            json!({"kind":"open","destination":destination}),
        );
    }
    rev = revision(&client.ok(
        "record.deletePermanent",
        json!({
            "target":target,"expectedRevision":rev,"confirmation":{"target":target,"confirmed":true}
        }),
    ));
    let instance = client.ok("creature.instance.get", json!({"instanceId":instance_id}));
    assert_eq!(instance["instance"]["definitionId"], definition_id);
    assert_eq!(
        client.ok(
            "record.backlinks",
            json!({"kind":"creatureDefinition","targetId":definition_id})
        )["record"]["available"],
        false
    );
    let back = workspace_action(&mut client, json!({"kind":"navigate","direction":"back"}));
    assert_eq!(active_workspace_tab(&back)["destination"], archive);
    assert!(back["state"]["working"]["tree"]["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .any(|tab| tab["destination"] == def));
    let rejected = client.request(
        "workspace.apply",
        workspace_params(&back, json!({"kind":"open","destination":def})),
    );
    assert_eq!(error_code(&rejected), "validation");
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    let restored = workspace_action(&mut client, json!({"kind":"open","destination":def}));
    assert_eq!(active_workspace_tab(&restored)["destination"], def);
    assert_eq!(
        client.ok("record.lifecycle.get", json!({"target":target}))["record"]["status"],
        "archived"
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    let saved_workspace = client.ok("workspace.status", json!({}))["state"].clone();
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("workspace.status", json!({}))["state"],
        saved_workspace
    );
    assert_eq!(client.ok("presentation.live", json!({})), live);
    assert_eq!(client.ok("campaign.inspect", json!({}))["revision"], rev);
    client.close();

    let mut fresh = Client::new();
    fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(
        fresh.ok("workspace.status", json!({}))["state"],
        saved_workspace
    );
    assert_eq!(
        fresh.ok("creature.instance.get", json!({"instanceId":instance_id}))["instance"]
            ["definitionId"],
        definition_id
    );
    assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
    let skipped = workspace_action(&mut fresh, json!({"kind":"navigate","direction":"back"}));
    assert_ne!(active_workspace_tab(&skipped)["destination"], def);
    fresh.close();
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let mut copied = Client::new();
        let committed = copied.ok("campaign.open", json!({"path":copy,"expectedRevision":0}));
        assert!(committed["campaign"]["npcs"].as_array().unwrap().is_empty());
        assert_eq!(
            copied.ok("record.lifecycle.get", json!({"target":target}))["record"]["status"],
            "archived"
        );
        assert_eq!(
            copied.ok("workspace.status", json!({}))["state"],
            final_before_delete
        );
        copied.close();
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    let _ = final_before_delete;
}

#[test]
fn explicit_unsaved_recovery_is_immutable_and_restores_a_fresh_detached_draft() {
    let folder = tempfile::tempdir().unwrap();
    let snapshot = folder.path().join("draft.campaign-recovery.json");
    let destination = folder.path().join("recovered.campaign");
    let mut client = Client::new();
    let discovery = client.ok("system.describe", json!({}));
    for method in [
        "recovery.checkpoint",
        "recovery.inspect",
        "recovery.restore",
    ] {
        assert_eq!(discovery["methods"][method]["additionalProperties"], false);
    }
    assert!(discovery["queries"]
        .as_array()
        .unwrap()
        .contains(&json!("recovery.inspect")));
    let new = client.ok(
        "campaign.new",
        json!({"name":"Unsaved recovery","expectedRevision":0}),
    );
    let created = client.ok(
        "npc.create",
        json!({"name":"Private draft","expectedRevision":revision(&new)}),
    );
    let npc = created["npc"]["id"].clone();
    let notes = json!([
        {"type":"p","children":[{"text":"GM-only recovery note","bold":true}]},
        {"type":"img","url":"data:image/png;base64,aW1hZ2U=","children":[{"text":""}]},
        {"type":"opaqueCustom","children":[{"text":"Preserve opaque note"}]}
    ]);
    let updated = client.ok(
        "npc.update",
        json!({"npcId":npc,"notes":notes,"expectedRevision":revision(&created)}),
    );
    let rev = revision(&updated);
    let workspace = workspace_action(
        &mut client,
        json!({"kind":"open","destination":{"kind":"record","recordKind":"npc","recordId":npc}}),
    );
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let presenter = client.ok("presentation.status", json!({}));
    assert_eq!(
        error_code(&client.request(
            "recovery.checkpoint",
            json!({"path":snapshot,"expectedRevision":rev-1})
        )),
        "conflict"
    );
    assert_eq!(
        error_code(&client.request(
            "recovery.checkpoint",
            json!({"path":snapshot,"expectedRevision":rev,"overwrite":true})
        )),
        "invalid_params"
    );
    assert!(!snapshot.exists());
    let summary = client.ok(
        "recovery.checkpoint",
        json!({"path":snapshot,"expectedRevision":rev}),
    );
    assert_eq!(summary["campaignId"], before["campaign"]["id"]);
    assert_eq!(summary["capturedRevision"], rev);
    assert_eq!(summary["source"], Value::Null);
    assert_eq!(summary["integritySha256"].as_str().unwrap().len(), 64);
    let raw = std::fs::read(&snapshot).unwrap();
    assert_eq!(summary["bytes"], raw.len());
    assert_eq!(
        error_code(&client.request(
            "recovery.checkpoint",
            json!({"path":snapshot,"expectedRevision":rev})
        )),
        "storage"
    );
    assert_eq!(std::fs::read(&snapshot).unwrap(), raw);
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("workspace.status", json!({})), workspace);
    assert_eq!(client.ok("presentation.status", json!({})), presenter);
    assert_eq!(
        error_code(&client.request(
            "recovery.restore",
            json!({"path":snapshot,"expectedRevision":rev})
        )),
        "unsaved_changes"
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    client.close();

    let mut fresh = Client::new();
    assert_eq!(
        fresh.ok("recovery.inspect", json!({"path":snapshot})),
        summary
    );
    assert_eq!(
        fresh.ok("campaign.inspect", json!({}))["campaign"],
        Value::Null
    );
    let restored = fresh.ok(
        "recovery.restore",
        json!({"path":snapshot,"expectedRevision":0}),
    );
    assert_eq!(restored["revision"], 1);
    assert_eq!(restored["path"], Value::Null);
    assert_eq!(restored["dirty"], true);
    assert_ne!(restored["campaign"]["id"], before["campaign"]["id"]);
    assert_eq!(restored["campaign"]["npcs"], before["campaign"]["npcs"]);
    let restored_workspace = fresh.ok("workspace.status", json!({}));
    assert_eq!(restored_workspace["campaignId"], restored["campaign"]["id"]);
    assert_eq!(restored_workspace["state"], workspace["state"]);
    assert_eq!(restored_workspace["persisted"], false);
    assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
    assert_eq!(
        fresh.ok("history.status", json!({}))["history"]["canUndo"],
        false
    );
    let saved = fresh.ok(
        "campaign.save",
        json!({"path":destination,"expectedRevision":1}),
    );
    assert_eq!(saved["dirty"], false);
    assert_eq!(error_code(&fresh.request("recovery.checkpoint", json!({"path":folder.path().join("clean.campaign-recovery.json"),"expectedRevision":revision(&saved)}))), "validation");
    assert_eq!(std::fs::read(&snapshot).unwrap(), raw);
    fresh.close();

    let mut reopened = Client::new();
    let opened = reopened.ok(
        "campaign.open",
        json!({"path":destination,"expectedRevision":0}),
    );
    assert_eq!(opened["campaign"]["id"], restored["campaign"]["id"]);
    assert_eq!(opened["campaign"]["npcs"], restored["campaign"]["npcs"]);
    assert_eq!(
        reopened.ok("workspace.status", json!({}))["state"],
        workspace["state"]
    );
    reopened.close();
}

#[test]
fn recovery_from_saved_source_preserves_package_and_presenter_and_embeds_managed_images() {
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("source.campaign");
    let snapshot = folder.path().join("portable.campaign-recovery.json");
    let malformed = folder.path().join("malformed.campaign-recovery.json");
    let destination = folder.path().join("fork.campaign");
    let mut client = Client::new();
    let new = client.ok(
        "campaign.new",
        json!({"name":"Source","expectedRevision":0}),
    );
    let created = client.ok(
        "npc.create",
        json!({"name":"Committed name","expectedRevision":revision(&new)}),
    );
    let npc = created["npc"]["id"].clone();
    let saved = client.ok(
        "campaign.save",
        json!({"path":source,"expectedRevision":revision(&created)}),
    );
    let image = client.ok(
        "asset.import",
        json!({"data":"data:image/png;base64,aW1hZ2U="}),
    );
    let changed = client.ok("npc.update", json!({"npcId":npc,"name":"Dirty name","notes":[{"type":"img","url":image["url"],"children":[{"text":""}]}],"expectedRevision":revision(&saved)}));
    let rev = revision(&changed);
    presenter_stage(&mut client, json!({"kind":"npc","npcId":npc}));
    presenter_action(&mut client, "presentation.play");
    presenter_action(&mut client, "presentation.pause");
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let mut state = client.ok("presentation.status", json!({}));
    state.as_object_mut().unwrap().remove("elapsedMs");
    let live = client.ok("presentation.live", json!({}));
    let db = std::fs::read(source.join("campaign.sqlite")).unwrap();
    let summary = client.ok(
        "recovery.checkpoint",
        json!({"path":snapshot,"expectedRevision":rev}),
    );
    assert_eq!(
        summary["source"]["packagePath"],
        source.canonicalize().unwrap().to_str().unwrap()
    );
    assert_eq!(
        summary["source"]["savedAuthoringSha256"]
            .as_str()
            .unwrap()
            .len(),
        64
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("presentation.live", json!({})), live);
    let mut after = client.ok("presentation.status", json!({}));
    after.as_object_mut().unwrap().remove("elapsedMs");
    assert_eq!(after, state);
    assert_eq!(std::fs::read(source.join("campaign.sqlite")).unwrap(), db);
    assert_eq!(
        error_code(&client.request(
            "recovery.restore",
            json!({"path":snapshot,"expectedRevision":rev,"discardChanges":true})
        )),
        "presentation_active"
    );
    assert_eq!(client.ok("presentation.live", json!({})), live);
    presenter_action(&mut client, "presentation.stop");
    let mut raw: Value = serde_json::from_slice(&std::fs::read(&snapshot).unwrap()).unwrap();
    raw["data"]["campaign"]["name"] = json!("Altered bytes");
    std::fs::write(&malformed, serde_json::to_vec(&raw).unwrap()).unwrap();
    assert_eq!(
        error_code(&client.request(
            "recovery.restore",
            json!({"path":malformed,"expectedRevision":rev,"discardChanges":true})
        )),
        "storage"
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), before);
    client.close();

    let mut source_check = Client::new();
    let committed = source_check.ok("campaign.open", json!({"path":source,"expectedRevision":0}));
    assert_eq!(committed["campaign"]["npcs"][0]["name"], "Committed name");
    assert_eq!(committed["campaign"]["npcs"], saved["campaign"]["npcs"]);
    source_check.close();
    // Move the disposable source fixture away; restore has no source access.
    std::fs::rename(&source, folder.path().join("moved-original.campaign")).unwrap();
    let mut fresh = Client::new();
    assert_eq!(
        fresh.ok("recovery.inspect", json!({"path":snapshot})),
        summary
    );
    let restored = fresh.ok(
        "recovery.restore",
        json!({"path":snapshot,"expectedRevision":0}),
    );
    assert_ne!(restored["campaign"]["id"], before["campaign"]["id"]);
    assert_eq!(restored["campaign"]["npcs"][0]["name"], "Dirty name");
    assert_eq!(
        restored["campaign"]["npcs"][0]["notes"][0]["url"],
        "data:image/png;base64,aW1hZ2U="
    );
    assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
    assert_eq!(
        error_code(&fresh.request(
            "campaign.save",
            json!({"path":folder.path().join("moved-original.campaign"),"expectedRevision":1})
        )),
        "storage"
    );
    fresh.ok(
        "campaign.save",
        json!({"path":destination,"expectedRevision":1}),
    );
    fresh.close();
    let mut reopened = Client::new();
    let opened = reopened.ok(
        "campaign.open",
        json!({"path":destination,"expectedRevision":0}),
    );
    assert_eq!(opened["campaign"]["npcs"], restored["campaign"]["npcs"]);
    reopened.close();
}

#[test]
fn presenter_heartbeat_commits_elapsed_without_semantic_change_and_survives_abrupt_exit() {
    use std::time::Duration;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("heartbeat.campaign");
    let mut client = Client::new();
    let discovery = client.ok("system.describe", json!({}));
    assert_eq!(
        discovery["methods"]["presentation.heartbeat"]["additionalProperties"],
        false
    );
    let new = client.ok(
        "campaign.new",
        json!({"name":"Heartbeat","expectedRevision":0}),
    );
    let npc = client.ok(
        "npc.create",
        json!({"name":"Held card","expectedRevision":revision(&new)}),
    );
    let npc_id = npc["npc"]["id"].clone();
    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&npc)}),
    );
    presenter_stage(&mut client, json!({"kind":"npc","npcId":npc_id}));
    let stopped = presenter_action(&mut client, "presentation.heartbeat");
    assert_eq!(stopped["checkpointed"], false);
    let before = presenter_action(&mut client, "presentation.play");
    let live = client.ok("presentation.live", json!({}));
    let mut params = presenter_params(&mut client);
    params["expectedPresentationRevision"] = json!(0);
    assert_eq!(
        error_code(&client.request("presentation.heartbeat", params)),
        "conflict"
    );
    let mut params = presenter_params(&mut client);
    params["campaignId"] = json!("wrong-campaign");
    assert_eq!(
        error_code(&client.request("presentation.heartbeat", params)),
        "conflict"
    );
    let early = presenter_action(&mut client, "presentation.heartbeat");
    assert_eq!(early["checkpointed"], false);
    assert_eq!(
        early["presentationRevision"],
        before["presentationRevision"]
    );
    let mut layer = presenter_params(&mut client);
    layer["action"] = json!({"kind":"configureHint","enabledViews":["characters"]});
    client.ok("presentation.layers.apply", layer);
    let mut layer = presenter_params(&mut client);
    layer["action"] = json!({"kind":"showHint"});
    client.ok("presentation.layers.apply", layer);
    let live_with_hint = client.ok("presentation.live", json!({}));
    assert_ne!(live_with_hint, live);
    let before = client.ok("presentation.status", json!({}));
    let history = client.ok("history.status", json!({}));
    let workspace = client.ok("workspace.status", json!({}));
    std::thread::sleep(Duration::from_millis(5050));
    let persisted = presenter_action(&mut client, "presentation.heartbeat");
    assert_eq!(persisted["checkpointed"], true);
    assert_eq!(
        persisted["presentationRevision"],
        before["presentationRevision"]
    );
    assert!(persisted["elapsedMs"].as_u64().unwrap() >= 5000);
    assert_eq!(client.ok("presentation.live", json!({})), live_with_hint);
    let after = client.ok("presentation.status", json!({}));
    assert_eq!(after["liveHintRemainingMs"], 0);
    assert_eq!(after["nextHintRemainingMs"], 0);
    assert_eq!(after["live"], before["live"]);
    assert_eq!(after["next"], before["next"]);
    assert_eq!(
        presenter_action(&mut client, "presentation.heartbeat")["checkpointed"],
        false
    );
    let mut tick = presenter_params(&mut client);
    tick["action"] = json!({"kind":"tickHint"});
    let expired = client.ok("presentation.layers.apply", tick);
    assert_eq!(
        expired["presentationRevision"].as_u64().unwrap(),
        persisted["presentationRevision"].as_u64().unwrap() + 1
    );
    assert_eq!(client.ok("presentation.live", json!({})), live);
    // A separate held Pause/Next checkpoint remains byte-identical under heartbeat.
    presenter_action(&mut client, "presentation.pause");
    presenter_stage(&mut client, json!({"kind":"inventory"}));
    let held = client.ok("presentation.status", json!({}));
    let held_live = client.ok("presentation.live", json!({}));
    std::thread::sleep(Duration::from_millis(5050));
    let paused = presenter_action(&mut client, "presentation.heartbeat");
    assert_eq!(paused["checkpointed"], true);
    assert_eq!(paused["presentationRevision"], held["presentationRevision"]);
    assert!(paused["elapsedMs"].as_u64().unwrap() >= held["elapsedMs"].as_u64().unwrap() + 5000);
    let after_pause = client.ok("presentation.status", json!({}));
    for key in [
        "live",
        "next",
        "liveHintRemainingMs",
        "nextHintRemainingMs",
        "checkpointPaused",
    ] {
        assert_eq!(after_pause[key], held[key]);
    }
    assert_eq!(client.ok("presentation.live", json!({})), held_live);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("workspace.status", json!({})), workspace);
    assert_eq!(client.ok("campaign.inspect", json!({})), saved);
    // Kill without Stop/EOF; only the last committed heartbeat time survives.
    client.child.kill().unwrap();
    assert!(!client.child.wait().unwrap().success());
    drop(client);
    let mut fresh = Client::new();
    fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    let restored = fresh.ok("presentation.status", json!({}));
    assert_eq!(restored["status"], "stopped");
    assert_eq!(restored["checkpointPaused"], true);
    assert_eq!(restored["elapsedMs"], paused["elapsedMs"]);
    assert_eq!(restored["live"], held["live"]);
    assert_eq!(restored["next"], held["next"]);
    assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
    assert_eq!(
        presenter_action(&mut fresh, "presentation.heartbeat")["checkpointed"],
        false
    );
    let resumed = presenter_action(&mut fresh, "presentation.play");
    assert_eq!(resumed["status"], "paused");
    assert_eq!(fresh.ok("presentation.live", json!({})), held_live);
    assert!(resumed["elapsedMs"].as_u64().unwrap() >= paused["elapsedMs"].as_u64().unwrap());
    fresh.close();
}

fn presenter_tabs_action(client: &mut Client, action: Value) -> Value {
    let mut params = presenter_params(client);
    params["action"] = action;
    client.ok("presentation.tabs.apply", params)
}

#[test]
fn presenter_tabs_viewports_are_saved_only_independent_and_frozen_with_exact_resume() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tabs.campaign");
    let copy_path = folder.path().join("tabs-copy.campaign");
    let mut client = Client::new();
    let (rev, map_id, other_map, _, _) = map_fog_fixture(&mut client);
    let saved = client.ok("campaign.save", json!({"path":path,"expectedRevision":rev}));
    let mut rev = revision(&saved);
    let discovery = client.ok("system.describe", json!({}));
    assert_eq!(
        discovery["methods"]["presentation.tabs.apply"]["additionalProperties"],
        false
    );
    let workspace = client.ok("workspace.status", json!({}));
    let history = client.ok("history.status", json!({}));
    let map = json!({"kind":"map","mapId":map_id});
    let inventory = json!({"kind":"inventory"});
    let map_viewport = json!({"kind":"map","centerX":0.2,"centerY":0.7,"zoom":2.5});
    let inventory_viewport = json!({"kind":"scroll","position":0.25});
    let changed_scroll = json!({"kind":"scroll","position":0.85});

    let opened = presenter_tabs_action(&mut client, json!({"kind":"open","selection":map}));
    let map_tab = opened["tabs"]["activeTabId"].clone();
    assert_eq!(opened["tabs"]["tabs"][0]["selection"], map);
    assert_eq!(opened["next"]["kind"], "map"); // default legacy public wire
    assert!(opened["next"].get("viewport").is_none());
    presenter_action(&mut client, "presentation.play");
    let framed = presenter_tabs_action(
        &mut client,
        json!({"kind":"setViewport","viewport":map_viewport}),
    );
    assert_eq!(framed["live"]["viewport"], map_viewport);
    assert_eq!(framed["live"]["base"]["kind"], "map");
    assert_eq!(framed["next"], framed["live"]);
    let reset = presenter_tabs_action(&mut client, json!({"kind":"setViewport","viewport":null}));
    assert_eq!(reset["live"]["kind"], "map");
    assert!(reset["live"].get("viewport").is_none());
    let default = presenter_tabs_action(
        &mut client,
        json!({"kind":"setViewport","viewport":{"kind":"map","centerX":0.5,"centerY":0.5,"zoom":1.0}}),
    );
    assert_eq!(
        default["presentationRevision"],
        reset["presentationRevision"]
    );
    presenter_tabs_action(
        &mut client,
        json!({"kind":"setViewport","viewport":map_viewport}),
    );
    let held_map = client.ok("presentation.live", json!({}));
    let wire = held_map.to_string();
    for canary in [
        "activeTabId",
        "tabs",
        "mapId",
        "PRIVATE_PIN_HIDDEN",
        "PRIVATE_HIDDEN_LABEL",
        "PRIVATE_RIGHT_LABEL",
    ] {
        assert!(!wire.contains(canary), "player wire leaked {canary}");
    }
    let opened = presenter_tabs_action(&mut client, json!({"kind":"open","selection":inventory}));
    let inventory_tab = opened["tabs"]["activeTabId"].clone();
    assert_ne!(map_tab, inventory_tab);
    assert_eq!(opened["live"]["kind"], "inventory");
    let scrolled = presenter_tabs_action(
        &mut client,
        json!({"kind":"setViewport","viewport":inventory_viewport}),
    );
    assert_eq!(scrolled["live"]["viewport"], inventory_viewport);
    let ordered = presenter_tabs_action(
        &mut client,
        json!({"kind":"reorder","tabIds":[inventory_tab,map_tab]}),
    );
    assert_eq!(ordered["tabs"]["tabs"][0]["id"], inventory_tab);
    assert_eq!(ordered["live"], scrolled["live"]);
    let activated = presenter_tabs_action(&mut client, json!({"kind":"activate","tabId":map_tab}));
    assert_eq!(activated["tabs"]["activeTabId"], map_tab);
    assert_eq!(activated["live"], held_map);
    let before = client.ok("presentation.status", json!({}));
    let idempotent = presenter_tabs_action(&mut client, json!({"kind":"open","selection":map}));
    assert_eq!(
        idempotent["presentationRevision"],
        before["presentationRevision"]
    );
    assert_eq!(idempotent["tabs"], before["tabs"]);
    for action in [
        json!({"kind":"setViewport"}),
        json!({"kind":"setViewport","viewport":{"kind":"scroll","position":0.5}}),
        json!({"kind":"setViewport","viewport":{"kind":"map","centerX":1.1,"centerY":0.5,"zoom":2.0}}),
        json!({"kind":"setViewport","viewport":{"kind":"map","centerX":0.5,"centerY":0.5,"zoom":17.0}}),
        json!({"kind":"setViewport","viewport":{"kind":"map","centerX":0.5,"centerY":0.5,"zoom":2.0,"private":true}}),
        json!({"kind":"reorder","tabIds":[map_tab,map_tab]}),
        json!({"kind":"activate","tabId":999}),
        json!({"kind":"close","tabId":999}),
        json!({"kind":"open","selection":{"kind":"map","mapId":"missing"}}),
    ] {
        let mut params = presenter_params(&mut client);
        params["action"] = action;
        assert!(client
            .request("presentation.tabs.apply", params)
            .get("error")
            .is_some());
        let state = client.ok("presentation.status", json!({}));
        for key in ["presentationRevision", "live", "next", "tabs"] {
            assert_eq!(state[key], before[key]);
        }
    }
    let mut params = presenter_params(&mut client);
    params["expectedPresentationRevision"] = json!(0);
    params["action"] = json!({"kind":"close","tabId":map_tab});
    assert_eq!(
        error_code(&client.request("presentation.tabs.apply", params)),
        "conflict"
    );
    presenter_action(&mut client, "presentation.pause");
    let staged = presenter_tabs_action(
        &mut client,
        json!({"kind":"activate","tabId":inventory_tab}),
    );
    assert_eq!(staged["live"], held_map);
    assert_eq!(staged["next"]["viewport"], inventory_viewport);
    let staged = presenter_tabs_action(
        &mut client,
        json!({"kind":"setViewport","viewport":changed_scroll}),
    );
    assert_eq!(staged["next"]["viewport"], changed_scroll);
    assert_eq!(client.ok("presentation.live", json!({})), held_map);
    // Compatibility stage uses the matching tab's framing; same tab can stage
    // a different viewport without mutating the held Live frame.
    let map_staged = presenter_stage(&mut client, map.clone());
    assert_eq!(map_staged["tabs"]["activeTabId"], map_tab);
    assert_eq!(map_staged["next"], held_map);
    let map2 = json!({"kind":"map","centerX":0.8,"centerY":0.1,"zoom":4.0});
    presenter_tabs_action(&mut client, json!({"kind":"setViewport","viewport":map2}));
    assert_eq!(client.ok("presentation.live", json!({})), held_map);
    let discarded = presenter_action(&mut client, "presentation.discard");
    assert_eq!(discarded["next"], held_map);
    assert_eq!(discarded["tabs"]["activeTabId"], map_tab);
    assert_eq!(discarded["tabs"]["tabs"][1]["viewport"], map_viewport);
    let staged = presenter_tabs_action(
        &mut client,
        json!({"kind":"activate","tabId":inventory_tab}),
    );
    assert_eq!(staged["next"]["viewport"], changed_scroll);
    assert_eq!(staged["live"], held_map);
    let copy = client.ok(
        "campaign.saveCopy",
        json!({"path":copy_path,"expectedRevision":rev}),
    );
    assert_eq!(copy["databaseVersion"], 30);
    let resumed = presenter_action(&mut client, "presentation.resume");
    assert_eq!(resumed["live"]["viewport"], changed_scroll);
    assert_eq!(resumed["live"]["base"]["kind"], "inventory");
    assert_eq!(client.ok("campaign.inspect", json!({})), saved);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("workspace.status", json!({})), workspace);

    // Keep Blank open to prove lifecycle fallback does not navigate to it.
    let blank = presenter_tabs_action(
        &mut client,
        json!({"kind":"open","selection":{"kind":"blank"}}),
    );
    let blank_tab = blank["tabs"]["activeTabId"].clone();
    // A saved public change refreshes the same base without losing viewport.
    presenter_tabs_action(&mut client, json!({"kind":"activate","tabId":map_tab}));
    let edited = client.ok(
        "map.visibility.setTitle",
        json!({"mapId":map_id,"publicTitle":"Public updated title","expectedRevision":rev}),
    );
    rev = revision(&edited);
    assert_eq!(client.ok("presentation.live", json!({})), held_map);
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let refreshed = client.ok("presentation.live", json!({}));
    assert_eq!(refreshed["viewport"], map_viewport);
    assert_eq!(refreshed["base"]["title"], "Public updated title");
    presenter_action(&mut client, "presentation.pause");
    let archived = client.ok(
        "record.archive",
        json!({"target":{"kind":"map","id":map_id},"expectedRevision":rev}),
    );
    rev = revision(&archived);
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let invalidated = client.ok("presentation.status", json!({}));
    assert_eq!(invalidated["live"], refreshed);
    assert_eq!(invalidated["next"]["kind"], "blank");
    assert_eq!(invalidated["tabs"]["activeTabId"], Value::Null);
    assert_eq!(invalidated["tabs"]["tabs"].as_array().unwrap().len(), 3);
    let mut params = presenter_params(&mut client);
    params["action"] = json!({"kind":"activate","tabId":map_tab});
    assert!(client
        .request("presentation.tabs.apply", params)
        .get("error")
        .is_some());
    assert_eq!(client.ok("presentation.live", json!({})), refreshed);
    let discarded = presenter_action(&mut client, "presentation.discard");
    assert_eq!(discarded["next"]["kind"], "blank");
    assert_eq!(discarded["tabs"]["activeTabId"], Value::Null);
    assert_eq!(discarded["live"], refreshed);
    let resumed = presenter_action(&mut client, "presentation.resume");
    assert_eq!(resumed["live"]["kind"], "blank");
    presenter_tabs_action(&mut client, json!({"kind":"close","tabId":blank_tab}));
    presenter_tabs_action(
        &mut client,
        json!({"kind":"activate","tabId":inventory_tab}),
    );
    let closed = presenter_tabs_action(&mut client, json!({"kind":"close","tabId":inventory_tab}));
    assert_eq!(closed["tabs"]["activeTabId"], Value::Null);
    assert_eq!(closed["live"]["viewport"], changed_scroll);
    let reopened = presenter_tabs_action(&mut client, json!({"kind":"open","selection":inventory}));
    assert_ne!(reopened["tabs"]["activeTabId"], inventory_tab);
    assert_eq!(reopened["live"]["base"]["kind"], "inventory");
    assert_eq!(reopened["live"]["viewport"], changed_scroll);
    let direct = presenter_stage(&mut client, json!({"kind":"map","mapId":other_map}));
    assert_eq!(direct["tabs"]["activeTabId"], Value::Null);
    let reset = presenter_action(&mut client, "presentation.new");
    assert_eq!(reset["tabs"]["tabs"].as_array().unwrap().len(), 2);
    assert_eq!(reset["tabs"]["activeTabId"], Value::Null);
    assert_eq!(reset["live"]["kind"], "blank");
    let reset_tabs = reset["tabs"].clone();
    let stopped = presenter_action(&mut client, "presentation.stop");
    assert_eq!(stopped["tabs"], reset_tabs);
    assert_eq!(client.ok("campaign.inspect", json!({}))["revision"], rev);
    client.close();

    let mut fresh = Client::new();
    fresh.ok(
        "campaign.open",
        json!({"path":copy_path,"expectedRevision":0}),
    );
    let restored = fresh.ok("presentation.status", json!({}));
    assert_eq!(restored["status"], "stopped");
    assert_eq!(restored["checkpointPaused"], true);
    assert_eq!(restored["live"], held_map);
    assert_eq!(restored["next"]["viewport"], changed_scroll);
    assert_eq!(restored["tabs"]["activeTabId"], inventory_tab);
    assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
    let play = presenter_action(&mut fresh, "presentation.play");
    assert_eq!(play["status"], "paused");
    assert_eq!(fresh.ok("presentation.live", json!({})), held_map);
    fresh.close();

    let mut fresh = Client::new();
    fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(
        fresh.ok("presentation.status", json!({}))["tabs"],
        reset_tabs
    );
    fresh.close();
}

#[test]
fn explicitly_authored_scene_cues_are_saved_only_portable_and_archive_safe() {
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("scenes.campaign");
    let copy = folder.path().join("scenes-copy.campaign");
    let recovery = folder.path().join("scene-draft.campaign-recovery.json");
    let fork = folder.path().join("scene-recovered.campaign");
    let mut client = Client::new();
    let discovery = client.ok("system.describe", json!({}));
    for method in ["scene.list", "scene.get", "scene.create", "scene.update"] {
        assert_eq!(discovery["methods"][method]["additionalProperties"], false);
    }
    let first = client.ok("asset.prepareImage", json!({"base64":PNG}));
    let second = client.ok(
        "asset.prepareImage",
        json!({"base64":MAP_FOG_FIXTURE.split_once(',').unwrap().1}),
    );
    let first_url = first["dataUrl"].clone();
    let second_url = second["dataUrl"].clone();
    let new = client.ok(
        "campaign.new",
        json!({"name":"Scenes","expectedRevision":0}),
    );
    let saved = client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&new)}),
    );
    let mut rev = revision(&saved);
    let imported = client.ok("asset.import", json!({"data":second_url}));
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    for url in [
        json!("https://example.invalid/private-image.png"),
        json!("file:///tmp/private.png"),
        imported["url"].clone(),
        json!(format!("data:image/png;base64,{PNG}")),
        json!("data:image/webp;base64,aW1hZ2U="),
    ] {
        let rejected = client.request(
            "scene.create",
            json!({"gmName":"Rejected","imageUrl":url,"expectedRevision":rev}),
        );
        assert_eq!(error_code(&rejected), "validation");
        assert_eq!(client.ok("campaign.inspect", json!({})), before);
        assert_eq!(client.ok("history.status", json!({})), history);
    }
    let created = client.ok(
        "scene.create",
        json!({"gmName":"PRIVATE_SCENE_CUE","imageUrl":first_url,"expectedRevision":rev}),
    );
    rev = revision(&created);
    let scene = created["scene"]["id"].clone();
    let selection = json!({"kind":"scene","sceneId":scene});
    assert_eq!(created["scene"]["width"], 3);
    assert_eq!(created["scene"]["height"], 2);
    assert_eq!(created["scene"]["publicTitle"], Value::Null);
    assert_eq!(
        client.ok("scene.get", json!({"sceneId":scene}))["scene"],
        created["scene"]
    );
    let list = client.ok("scene.list", json!({}));
    assert_eq!(list["scenes"][0]["gmName"], "PRIVATE_SCENE_CUE");
    assert!(list["scenes"][0].get("image").is_none());
    let mut params = presenter_params(&mut client);
    params["selection"] = selection.clone();
    assert!(client
        .request("presentation.stage", params)
        .get("error")
        .is_some());
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert!(client.ok("scene.list", json!({}))["scenes"]
        .as_array()
        .unwrap()
        .is_empty());
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("scene.get", json!({"sceneId":scene}))["scene"],
        created["scene"]
    );
    let target = json!({"kind":"scene","id":scene});
    let search = client.ok(
        "record.search",
        json!({"query":"PRIVATE_SCENE_CUE","kind":"scene"}),
    );
    assert_eq!(search["records"][0]["target"], target);
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let opened = presenter_tabs_action(&mut client, json!({"kind":"open","selection":selection}));
    let tab = opened["tabs"]["activeTabId"].clone();
    presenter_action(&mut client, "presentation.play");
    let held = client.ok("presentation.live", json!({}));
    assert_eq!(
        held,
        json!({"kind":"scene","title":null,"width":3,"height":2,"imageUrl":first_url})
    );
    assert!(!held.to_string().contains("PRIVATE_SCENE_CUE"));
    assert!(!held.to_string().contains(scene.as_str().unwrap()));
    let status = client.ok("presentation.status", json!({}));
    let renamed=client.ok("scene.update",json!({"sceneId":scene,"gmName":"PRIVATE_RENAMED_CUE","imageUrl":first_url,"expectedRevision":rev}));
    rev = revision(&renamed);
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("presentation.status", json!({}))["presentationRevision"],
        status["presentationRevision"]
    );
    assert_eq!(client.ok("presentation.live", json!({})), held);
    presenter_action(&mut client, "presentation.pause");
    let changed=client.ok("scene.update",json!({"sceneId":scene,"gmName":"PRIVATE_RENAMED_CUE","publicTitle":"Moonlit courtyard","imageUrl":second_url,"expectedRevision":rev}));
    rev = revision(&changed);
    let status = client.ok("presentation.status", json!({}));
    assert_eq!(status["live"], held);
    assert_eq!(status["next"], held);
    let snapshot = client.ok(
        "recovery.checkpoint",
        json!({"path":recovery,"expectedRevision":rev}),
    );
    assert_eq!(snapshot["campaignId"], saved["campaign"]["id"]);
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let staged = client.ok("presentation.status", json!({}));
    let next = json!({"kind":"scene","title":"Moonlit courtyard","width":4,"height":4,"imageUrl":second_url});
    assert_eq!(staged["live"], held);
    assert_eq!(staged["next"], next);
    assert_eq!(staged["tabs"]["activeTabId"], tab);
    assert_eq!(
        client.ok(
            "campaign.saveCopy",
            json!({"path":copy,"expectedRevision":rev})
        )["databaseVersion"],
        30
    );
    let resumed = presenter_action(&mut client, "presentation.resume");
    assert_eq!(resumed["live"], next);
    presenter_action(&mut client, "presentation.pause");
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":target,"expectedRevision":rev}),
    ));
    assert!(client.ok("scene.list", json!({}))["scenes"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(client.request("scene.update",json!({"sceneId":scene,"gmName":"Rejected","imageUrl":second_url,"expectedRevision":rev})).get("error").is_some());
    assert_eq!(client.ok("presentation.live", json!({})), next);
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let invalid = client.ok("presentation.status", json!({}));
    assert_eq!(invalid["live"], next);
    assert_eq!(invalid["next"]["kind"], "blank");
    assert_eq!(invalid["tabs"]["activeTabId"], Value::Null);
    let mut params = presenter_params(&mut client);
    params["action"] = json!({"kind":"activate","tabId":tab});
    assert!(client
        .request("presentation.tabs.apply", params)
        .get("error")
        .is_some());
    let archived_search = client.ok(
        "record.search",
        json!({"query":"PRIVATE_RENAMED_CUE","kind":"scene","scope":"archived"}),
    );
    assert_eq!(archived_search["records"][0]["target"], target);
    let discarded = presenter_action(&mut client, "presentation.discard");
    assert_eq!(discarded["next"]["kind"], "blank");
    assert_eq!(discarded["live"], next);
    presenter_action(&mut client, "presentation.resume");
    assert_eq!(client.ok("presentation.live", json!({}))["kind"], "blank");
    rev = revision(&client.ok(
        "record.restore",
        json!({"target":target,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    presenter_tabs_action(&mut client, json!({"kind":"activate","tabId":tab}));
    assert_eq!(client.ok("presentation.live", json!({})), next);
    let preview = client.ok("record.deletePreview", json!({"target":target}));
    assert!(preview.is_object());
    assert!(client
        .request(
            "record.deletePermanent",
            json!({"target":target,"expectedRevision":rev,"confirmation":{"target":target,"confirmed":false}})
        )
        .get("error")
        .is_some());
    rev = revision(&client.ok(
        "record.deletePermanent",
        json!({"target":target,"expectedRevision":rev,"confirmation":{"target":target,"confirmed":true}}),
    ));
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("scene.get", json!({"sceneId":scene}))["scene"],
        changed["scene"]
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({}))["kind"], "blank");
    assert_eq!(
        error_code(&client.request("scene.get", json!({"sceneId":scene}))),
        "not_found"
    );
    assert_eq!(client.ok("campaign.inspect", json!({}))["revision"], rev);
    client.close();

    let mut copied = Client::new();
    copied.ok("campaign.open", json!({"path":copy,"expectedRevision":0}));
    let checkpoint = copied.ok("presentation.status", json!({}));
    assert_eq!(checkpoint["status"], "stopped");
    assert_eq!(checkpoint["live"], held);
    assert_eq!(checkpoint["next"], next);
    assert_eq!(checkpoint["tabs"]["activeTabId"], tab);
    assert_eq!(
        copied.ok("scene.get", json!({"sceneId":scene}))["scene"],
        changed["scene"]
    );
    assert_eq!(copied.ok("presentation.live", json!({})), Value::Null);
    presenter_action(&mut copied, "presentation.play");
    assert_eq!(copied.ok("presentation.live", json!({})), held);
    copied.close();

    let mut restored = Client::new();
    let draft = restored.ok(
        "recovery.restore",
        json!({"path":recovery,"expectedRevision":0}),
    );
    assert_eq!(draft["dirty"], true);
    assert_eq!(
        restored.ok("scene.get", json!({"sceneId":scene}))["scene"],
        changed["scene"]
    );
    assert_eq!(restored.ok("presentation.live", json!({})), Value::Null);
    restored.ok(
        "campaign.save",
        json!({"path":fork,"expectedRevision":revision(&draft)}),
    );
    restored.close();
    let mut reopened = Client::new();
    reopened.ok("campaign.open", json!({"path":fork,"expectedRevision":0}));
    assert_eq!(
        reopened.ok("scene.get", json!({"sceneId":scene}))["scene"],
        changed["scene"]
    );
    reopened.close();
}

#[test]
fn recovery_restore_guard_binds_exact_verified_snapshot_previously_inspected() {
    let folder = tempfile::tempdir().unwrap();
    let selected = folder.path().join("selected.campaign-recovery.json");
    let replacement = folder.path().join("replacement.campaign-recovery.json");
    let mut client = Client::new();
    let discovery = client.ok("system.describe", json!({}));
    let schema = &discovery["methods"]["recovery.restore"];
    assert_eq!(schema["additionalProperties"], false);
    let digest_schema = &schema["properties"]["expectedIntegritySha256"];
    assert_eq!(digest_schema["type"], "string");
    assert_eq!(digest_schema["pattern"], "^[0-9a-f]{64}$");
    assert!(digest_schema.get("default").is_none());
    assert!(!schema["required"]
        .as_array()
        .unwrap()
        .contains(&json!("expectedIntegritySha256")));
    let new = client.ok(
        "campaign.new",
        json!({"name":"Recovery guard","expectedRevision":0}),
    );
    let first = client.ok(
        "npc.create",
        json!({"name":"Inspected original","expectedRevision":revision(&new)}),
    );
    let npc = first["npc"]["id"].clone();
    let first_summary = client.ok(
        "recovery.checkpoint",
        json!({"path":selected,"expectedRevision":revision(&first)}),
    );
    let inspected = client.ok("recovery.inspect", json!({"path":selected}));
    assert_eq!(inspected, first_summary);
    let first_digest = inspected["integritySha256"].clone();
    let second = client.ok(
        "npc.update",
        json!({"npcId":npc,"name":"Replacement snapshot","expectedRevision":revision(&first)}),
    );
    let rev = revision(&second);
    let workspace = workspace_action(
        &mut client,
        json!({"kind":"open","destination":{"kind":"record","recordKind":"npc","recordId":npc}}),
    );
    let second_summary = client.ok(
        "recovery.checkpoint",
        json!({"path":replacement,"expectedRevision":rev}),
    );
    let second_digest = second_summary["integritySha256"].clone();
    assert_ne!(first_digest, second_digest);
    let before = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let presenter = client.ok("presentation.status", json!({}));
    let unchanged = |client: &mut Client| {
        assert_eq!(client.ok("campaign.inspect", json!({})), before);
        assert_eq!(client.ok("history.status", json!({})), history);
        assert_eq!(client.ok("workspace.status", json!({})), workspace);
        assert_eq!(client.ok("presentation.status", json!({})), presenter);
    };
    // An explicit malformed or null guard is rejected rather than silently
    // turning the guarded workflow into the legacy unguarded operation.
    for invalid in [
        Value::Null,
        json!(""),
        json!("0".repeat(63)),
        json!("A".repeat(64)),
        json!("g".repeat(64)),
        json!(17),
    ] {
        assert_eq!(error_code(&client.request("recovery.restore",json!({"path":selected,"expectedRevision":rev,"discardChanges":true,"expectedIntegritySha256":invalid}))),"invalid_params");
        unchanged(&mut client);
    }
    let raw = std::fs::read(&replacement).unwrap();
    // Simulate independent modification/replacement after the user's
    // inspection. This is a valid, independently captured recovery file.
    std::fs::write(&selected, &raw).unwrap();
    assert_eq!(
        client.ok("recovery.inspect", json!({"path":selected}))["integritySha256"],
        second_digest
    );
    assert_eq!(error_code(&client.request("recovery.restore",json!({"path":selected,"expectedRevision":rev,"discardChanges":true,"expectedIntegritySha256":first_digest}))),"recovery_changed");
    unchanged(&mut client);

    // A matching unverified envelope digest is not enough: actual content
    // must also pass corruption verification on the same parsed snapshot.
    let mut tampered: Value = serde_json::from_slice(&raw).unwrap();
    tampered["data"]["campaign"]["name"] = json!("Corrupted content");
    std::fs::write(&selected, serde_json::to_vec(&tampered).unwrap()).unwrap();
    assert_eq!(error_code(&client.request("recovery.restore",json!({"path":selected,"expectedRevision":rev,"discardChanges":true,"expectedIntegritySha256":second_digest}))),"storage");
    unchanged(&mut client);
    std::fs::write(&selected, &raw).unwrap();

    // The correct digest still honors dirty/revision guards.
    assert_eq!(
        error_code(&client.request(
            "recovery.restore",
            json!({"path":selected,"expectedRevision":rev,"expectedIntegritySha256":second_digest})
        )),
        "unsaved_changes"
    );
    assert_eq!(error_code(&client.request("recovery.restore",json!({"path":selected,"expectedRevision":rev-1,"discardChanges":true,"expectedIntegritySha256":second_digest}))),"conflict");
    unchanged(&mut client);
    let restored=client.ok("recovery.restore",json!({"path":selected,"expectedRevision":rev,"discardChanges":true,"expectedIntegritySha256":second_digest}));
    assert_eq!(restored["revision"], rev + 1);
    assert_eq!(restored["dirty"], true);
    assert_eq!(restored["path"], Value::Null);
    assert_ne!(restored["campaign"]["id"], before["campaign"]["id"]);
    assert_eq!(restored["campaign"]["npcs"], before["campaign"]["npcs"]);
    assert_eq!(
        client.ok("workspace.status", json!({}))["state"],
        workspace["state"]
    );
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["canUndo"],
        false
    );
    assert_eq!(client.ok("presentation.live", json!({})), Value::Null);
    client.close();
}

#[test]
fn session_quick_capture_appends_private_literal_note_without_saving_or_publishing() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("quick-capture.campaign");
    let copy = folder.path().join("quick-capture-committed.campaign");
    let mut client = Client::new();
    let (mut rev, map_id, _, _, _) = map_fog_fixture(&mut client);
    let location = client.ok("location.list", json!({}))["locations"][0]["id"].clone();
    let original_notes = json!([
        {"type":"p","children":[{"text":"Original marked note","bold":true}],"opaque":{"version":1}},
        {"type":"unknownPluginNode","children":[{"text":"Opaque private node"}],"metadata":{"retain":[false,0,""]}},
        {"type":"img","url":"data:image/png;base64,aW1hZ2U=","children":[{"text":""}],"caption":[{"text":"Original caption"}]}
    ]);
    let created=client.ok("session.create",json!({
        "title":"Run the session","whereLeftOff":[{"type":"p","children":[{"text":"Previous"}]}],
        "prep":[{"type":"p","children":[{"text":"Private prep"}]}],"happened":original_notes,
        "summary":[{"type":"p","children":[{"text":"Public summary stays separate"}]}],
        "beats":[{"id":"beat","title":"Visit harbor","status":"planned","notes":[{"type":"p","children":[{"text":"Beat notes"}]}]}],
        "links":[{"kind":"location","targetId":location,"label":"Relevant place"}],
        "expectedRevision":rev
    }));
    rev = revision(&created);
    let session = created["session"]["id"].clone();
    let place = json!({"kind":"location","locationId":location});
    rev = revision(&client.ok(
        "session.beat.setPlace",
        json!({"sessionId":session,"beatId":"beat","place":place,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok(
        "session.visit.record",
        json!({"sessionId":session,"place":place,"note":"Historical visit","expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    let workspace = workspace_action(
        &mut client,
        json!({"kind":"open","destination":{"kind":"record","recordKind":"session","recordId":session}}),
    );
    presenter_stage(&mut client, json!({"kind":"map","mapId":map_id}));
    presenter_action(&mut client, "presentation.play");
    presenter_action(&mut client, "presentation.pause");
    presenter_stage(&mut client, json!({"kind":"inventory"}));
    let live = client.ok("presentation.live", json!({}));
    let mut presenter = client.ok("presentation.status", json!({}));
    presenter.as_object_mut().unwrap().remove("elapsedMs");
    let before = client.ok("campaign.inspect", json!({}));
    let session_before = client.ok("session.get", json!({"sessionId":session}))["session"].clone();
    assert_eq!(session_before["happened"], original_notes);
    let history_before = client.ok("history.status", json!({}));
    let discovery = client.ok("system.describe", json!({}));
    let schema = &discovery["methods"]["session.capture"];
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(schema["properties"]["text"]["type"], "string");
    for name in ["sessionId", "text", "expectedRevision"] {
        assert!(schema["required"]
            .as_array()
            .unwrap()
            .contains(&json!(name)));
    }
    assert!(discovery["mutations"]
        .as_array()
        .unwrap()
        .contains(&json!("session.capture")));
    let unchanged = |client: &mut Client| {
        assert_eq!(client.ok("workspace.status", json!({})), workspace);
        assert_eq!(client.ok("presentation.live", json!({})), live);
        let mut after = client.ok("presentation.status", json!({}));
        after.as_object_mut().unwrap().remove("elapsedMs");
        assert_eq!(after, presenter);
    };
    for (params, code) in [
        (
            json!({"sessionId":session,"text":"  \n ","expectedRevision":rev}),
            "validation",
        ),
        (
            json!({"sessionId":session,"text":"é".repeat(32769),"expectedRevision":rev}),
            "validation",
        ),
        (
            json!({"sessionId":session,"text":12,"expectedRevision":rev}),
            "invalid_params",
        ),
        (
            json!({"sessionId":session,"text":"x","expectedRevision":rev,"public":true}),
            "invalid_params",
        ),
        (
            json!({"sessionId":"missing","text":"x","expectedRevision":rev}),
            "not_found",
        ),
        (
            json!({"sessionId":session,"text":"x","expectedRevision":rev-1}),
            "conflict",
        ),
    ] {
        assert_eq!(error_code(&client.request("session.capture", params)), code);
        assert_eq!(client.ok("campaign.inspect", json!({})), before);
        assert_eq!(client.ok("history.status", json!({})), history_before);
        unchanged(&mut client);
    }
    let cap1 =
        "PRIVATE_CAPTURE_CANARY <img src=\"file:///private\">\n**Literal markup**, not rendered.";
    let captured = client.ok(
        "session.capture",
        json!({"sessionId":session,"text":format!(" \n{cap1}\t "),"expectedRevision":rev}),
    );
    rev = revision(&captured);
    let mut expected = session_before.clone();
    expected["happened"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"p","children":[{"text":cap1}]}));
    assert_eq!(captured["session"], expected);
    let history = client.ok("history.status", json!({}));
    assert_eq!(
        history["history"]["length"].as_u64().unwrap(),
        history_before["history"]["length"].as_u64().unwrap() + 1
    );
    assert_eq!(
        history["history"]["undoLabel"],
        "Capture private session note"
    );
    // An old full-record editor draft cannot erase the accepted append.
    assert_eq!(
        error_code(&client.request(
            "session.update",
            json!({"session":session_before,"expectedRevision":rev-1})
        )),
        "conflict"
    );
    let cap2 = "Second private capture";
    let captured2 = client.ok(
        "session.capture",
        json!({"sessionId":session,"text":cap2,"expectedRevision":rev}),
    );
    rev = revision(&captured2);
    let mut expected2 = expected.clone();
    expected2["happened"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"p","children":[{"text":cap2}]}));
    assert_eq!(captured2["session"], expected2);
    assert_eq!(
        client.ok("history.status", json!({}))["history"]["length"]
            .as_u64()
            .unwrap(),
        history["history"]["length"].as_u64().unwrap() + 1
    );
    unchanged(&mut client);
    assert!(!client
        .ok("presentation.live", json!({}))
        .to_string()
        .contains("PRIVATE_CAPTURE_CANARY"));
    let mut after = client.ok("campaign.inspect", json!({}));
    assert_eq!(after["dirty"], true);
    // Only the designated session's happened document and authoring timestamp
    // differ; map movements, knowledge, other records remain exactly accepted.
    after["campaign"]["sessions"] = before["campaign"]["sessions"].clone();
    after["campaign"]["updatedAt"] = before["campaign"]["updatedAt"].clone();
    assert_eq!(after["campaign"], before["campaign"]);

    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("session.get", json!({"sessionId":session}))["session"],
        expected
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("session.get", json!({"sessionId":session}))["session"],
        session_before
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("session.get", json!({"sessionId":session}))["session"],
        expected2
    );
    unchanged(&mut client);
    client.ok(
        "campaign.saveCopy",
        json!({"path":copy,"expectedRevision":rev}),
    );
    let mut committed = Client::new();
    committed.ok("campaign.open", json!({"path":copy,"expectedRevision":0}));
    assert_eq!(
        committed.ok("session.get", json!({"sessionId":session}))["session"],
        session_before
    );
    committed.close();
    let saved = client.ok("campaign.save", json!({"expectedRevision":rev}));
    assert_eq!(saved["dirty"], false);
    unchanged(&mut client);
    presenter_action(&mut client, "presentation.stop");
    client.close();

    let mut reopened = Client::new();
    let opened = reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(
        reopened.ok("session.get", json!({"sessionId":session}))["session"],
        expected2
    );
    let archived = reopened.ok(
        "record.archive",
        json!({"target":{"kind":"session","id":session},"expectedRevision":revision(&opened)}),
    );
    let rev = revision(&archived);
    assert_rejected(
        &mut reopened,
        "session.capture",
        json!({"sessionId":session,"text":"Archived capture","expectedRevision":rev}),
        "archived_record",
    );
    reopened.close();
}

#[test]
fn guarded_campaign_close_releases_writer_without_saving_and_keeps_host_alive() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("close.campaign");
    let mut first = Client::new();
    let discovery = first.ok("system.describe", json!({}));
    let schema = &discovery["methods"]["campaign.close"];
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(schema["required"], json!(["expectedRevision"]));
    assert!(discovery["mutations"]
        .as_array()
        .unwrap()
        .contains(&json!("campaign.close")));
    let empty = first.ok("campaign.inspect", json!({}));
    assert_eq!(
        first.ok("campaign.close", json!({"expectedRevision":0})),
        empty
    );
    let unsaved = first.ok(
        "campaign.new",
        json!({"name":"Discard unsaved draft","expectedRevision":0}),
    );
    let draft = first.ok(
        "npc.create",
        json!({"name":"Unsaved record","expectedRevision":revision(&unsaved)}),
    );
    let draft_rev = revision(&draft);
    let draft_workspace = workspace_action(
        &mut first,
        json!({"kind":"open","destination":{"kind":"record","recordKind":"npc","recordId":draft["npc"]["id"]}}),
    );
    let before = first.ok("campaign.inspect", json!({}));
    assert_eq!(
        error_code(&first.request("campaign.close", json!({"expectedRevision":draft_rev}))),
        "unsaved_changes"
    );
    assert_eq!(first.ok("campaign.inspect", json!({})), before);
    let closed = first.ok(
        "campaign.close",
        json!({"expectedRevision":draft_rev,"discardChanges":true}),
    );
    assert_eq!(
        closed,
        json!({"revision":draft_rev+1,"dirty":false,"path":null,"campaign":null})
    );
    assert_eq!(
        first.ok("history.status", json!({}))["history"]["length"],
        0
    );
    assert_eq!(first.ok("presentation.live", json!({})), Value::Null);

    let new = first.ok(
        "campaign.new",
        json!({"name":"Saved source","expectedRevision":revision(&closed)}),
    );
    let npc = first.ok(
        "npc.create",
        json!({"name":"Committed name","expectedRevision":revision(&new)}),
    );
    let npc_id = npc["npc"]["id"].clone();
    let saved = first.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&npc)}),
    );
    let saved_campaign = saved["campaign"].clone();
    let workspace = workspace_action(
        &mut first,
        json!({"kind":"open","destination":{"kind":"record","recordKind":"npc","recordId":npc_id}}),
    );
    assert!(
        workspace["workspaceRevision"].as_u64().unwrap()
            > draft_workspace["workspaceRevision"].as_u64().unwrap()
    );
    presenter_stage(&mut first, json!({"kind":"npc","npcId":npc_id}));
    presenter_action(&mut first, "presentation.play");
    presenter_action(&mut first, "presentation.pause");
    presenter_stage(&mut first, json!({"kind":"inventory"}));
    let changed = first.ok(
        "npc.update",
        json!({"npcId":npc_id,"name":"Dirty discarded name","expectedRevision":revision(&saved)}),
    );
    let rev = revision(&changed);
    let before = first.ok("campaign.inspect", json!({}));
    let history = first.ok("history.status", json!({}));
    let mut presenter = first.ok("presentation.status", json!({}));
    presenter.as_object_mut().unwrap().remove("elapsedMs");
    let live = first.ok("presentation.live", json!({}));
    let mut second = Client::new();
    let second_empty = second.ok("campaign.inspect", json!({}));
    assert_eq!(
        error_code(&second.request("campaign.open", json!({"path":path,"expectedRevision":0}))),
        "storage"
    );
    assert_eq!(second.ok("campaign.inspect", json!({})), second_empty);
    for (params, code) in [
        (
            json!({"expectedRevision":rev-1,"discardChanges":true}),
            "conflict",
        ),
        (
            json!({"expectedRevision":rev,"discardChanges":true,"path":path}),
            "invalid_params",
        ),
        (
            json!({"expectedRevision":rev,"discardChanges":true}),
            "presentation_active",
        ),
        (json!({"expectedRevision":rev}), "presentation_active"),
    ] {
        assert_eq!(error_code(&first.request("campaign.close", params)), code);
        assert_eq!(first.ok("campaign.inspect", json!({})), before);
        assert_eq!(first.ok("history.status", json!({})), history);
        assert_eq!(first.ok("workspace.status", json!({})), workspace);
        assert_eq!(first.ok("presentation.live", json!({})), live);
        let mut after = first.ok("presentation.status", json!({}));
        after.as_object_mut().unwrap().remove("elapsedMs");
        assert_eq!(after, presenter);
    }
    let stopped = presenter_action(&mut first, "presentation.stop");
    assert_eq!(
        error_code(&first.request("campaign.close", json!({"expectedRevision":rev}))),
        "unsaved_changes"
    );
    assert_eq!(first.ok("campaign.inspect", json!({})), before);
    assert_eq!(first.ok("history.status", json!({})), history);
    assert_eq!(first.ok("workspace.status", json!({})), workspace);
    assert_eq!(
        error_code(&second.request("campaign.open", json!({"path":path,"expectedRevision":0}))),
        "storage"
    );
    let closed = first.ok(
        "campaign.close",
        json!({"expectedRevision":rev,"discardChanges":true}),
    );
    assert_eq!(
        closed,
        json!({"revision":rev+1,"dirty":false,"path":null,"campaign":null})
    );
    assert!(path.join("campaign.sqlite").is_file());
    assert_eq!(
        first.ok("history.status", json!({}))["history"]["length"],
        0
    );
    assert_eq!(first.ok("presentation.live", json!({})), Value::Null);
    assert_eq!(
        error_code(&first.request("workspace.status", json!({}))),
        "no_campaign"
    );
    assert_eq!(
        error_code(&first.request("presentation.status", json!({}))),
        "no_campaign"
    );
    assert_eq!(
        first.ok(
            "campaign.close",
            json!({"expectedRevision":revision(&closed)})
        ),
        closed
    );

    // The first process is still alive, but no longer owns the package lock.
    let opened = second.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(opened["campaign"], saved_campaign);
    assert_eq!(opened["dirty"], false);
    assert_eq!(
        second.ok("workspace.status", json!({}))["state"],
        workspace["state"]
    );
    let restored = second.ok("presentation.status", json!({}));
    for key in [
        "status",
        "checkpointPaused",
        "elapsedMs",
        "live",
        "next",
        "liveSelection",
        "nextSelection",
    ] {
        assert_eq!(restored[key], stopped[key]);
    }
    assert_eq!(second.ok("presentation.live", json!({})), Value::Null);
    assert_eq!(
        error_code(&first.request(
            "campaign.open",
            json!({"path":path,"expectedRevision":revision(&closed)})
        )),
        "storage"
    );
    assert_eq!(first.ok("campaign.inspect", json!({})), closed);
    let second_closed = second.ok(
        "campaign.close",
        json!({"expectedRevision":revision(&opened)}),
    );
    assert_eq!(second_closed["campaign"], Value::Null);
    assert_eq!(second_closed["revision"], revision(&opened) + 1);

    // Same campaign ID now reopens in the original host, with all three
    // revisions advanced. Stale workspace/Presenter callbacks cannot apply.
    let reopened = first.ok(
        "campaign.open",
        json!({"path":path,"expectedRevision":revision(&closed)}),
    );
    assert_eq!(reopened["campaign"], saved_campaign);
    assert_eq!(reopened["revision"], revision(&closed) + 1);
    let reopened_workspace = first.ok("workspace.status", json!({}));
    assert!(
        reopened_workspace["workspaceRevision"].as_u64().unwrap()
            > workspace["workspaceRevision"].as_u64().unwrap()
    );
    let reopened_presenter = first.ok("presentation.status", json!({}));
    assert!(
        reopened_presenter["presentationRevision"].as_u64().unwrap()
            > stopped["presentationRevision"].as_u64().unwrap()
    );
    assert_eq!(
        error_code(&first.request(
            "workspace.apply",
            workspace_params(
                &workspace,
                json!({"kind":"open","destination":{"kind":"settings"}})
            )
        )),
        "conflict"
    );
    assert_eq!(error_code(&first.request("presentation.play",json!({"campaignId":stopped["campaignId"],"expectedPresentationRevision":stopped["presentationRevision"]}))),"conflict");
    assert_eq!(first.ok("presentation.live", json!({})), Value::Null);
    let final_closed = first.ok(
        "campaign.close",
        json!({"expectedRevision":revision(&reopened)}),
    );
    assert_eq!(final_closed["campaign"], Value::Null);
    let new = first.ok(
        "campaign.new",
        json!({"name":"Host still alive","expectedRevision":revision(&final_closed)}),
    );
    assert_eq!(new["campaign"]["name"], "Host still alive");
    assert_eq!(new["revision"], revision(&final_closed) + 1);
    first.close();
    second.close();
}

#[test]
fn normalized_map_coordinates_roundtrip_exactly_through_cli_and_storage() {
    // These arbitrary normalized f64s reproduce a one-ULP parse drift with
    // serde_json's default non-roundtrip parser.
    let x = f64::from_bits(0x3fdeb851eb851eb9);
    let y = f64::from_bits(0x3fb7be310c285d48);
    let point = json!({"x":x,"y":y});
    let assert_exact = |value: &Value| {
        assert_eq!(value["x"].as_f64().unwrap().to_bits(), x.to_bits());
        assert_eq!(value["y"].as_f64().unwrap().to_bits(), y.to_bits());
    };
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("numeric-roundtrip.campaign");
    let mut client = Client::new();
    let new = client.ok(
        "campaign.new",
        json!({"name":"Exact normalized coordinates","expectedRevision":0}),
    );
    let created = client.ok(
        "map.create",
        json!({"name":"Map","kind":"World","image":{"type":"img","url":MAP_FOG_FIXTURE},
        "width":4,"height":4,"party":point,"expectedRevision":revision(&new)}),
    );
    let id = created["map"]["id"].clone();
    assert_exact(&created["map"]["party"]);
    let preview = client.ok("map.snap", json!({"mapId":id,"point":point,"snap":false}));
    assert_exact(&preview["requested"]);
    assert_exact(&preview["effective"]);
    assert_eq!(preview["snapped"], false);
    client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&created)}),
    );
    client.close();
    let mut fresh = Client::new();
    fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    let record = fresh.ok("map.get", json!({"mapId":id}));
    assert_exact(&record["map"]["party"]);
    fresh.close();
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn scenes_workspace_directory_and_record_persist_independently_of_campaign_and_presenter() {
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("scenes-workspace.campaign");
    let copy = folder.path().join("scenes-workspace-copy.campaign");
    let mut client = Client::new();
    let created = client.ok(
        "campaign.new",
        json!({"name":"Scenes workspace","expectedRevision":0}),
    );
    let image = client.ok("asset.prepareImage", json!({"base64":PNG}));
    let created = client.ok(
        "scene.create",
        json!({
            "gmName":"Private cue","imageUrl":image["dataUrl"],"expectedRevision":revision(&created)
        }),
    );
    let scene_id = created["scene"]["id"].clone();
    let rev = revision(&client.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&created)}),
    ));
    presenter_stage(&mut client, json!({"kind":"inventory"}));
    presenter_action(&mut client, "presentation.play");
    let paused = presenter_action(&mut client, "presentation.pause");
    let held = client.ok("presentation.live", json!({}));
    let campaign = client.ok("campaign.inspect", json!({}));
    let history = client.ok("history.status", json!({}));
    let initial = client.ok("workspace.status", json!({}));
    let directory = json!({"kind":"directory","directory":"scenes"});
    let record = json!({"kind":"record","recordKind":"scene","recordId":scene_id});
    let opened = workspace_action(&mut client, json!({"kind":"open","destination":directory}));
    assert_eq!(active_workspace_tab(&opened)["destination"], directory);
    assert_eq!(opened["persisted"], true);
    let tab = active_workspace_tab(&opened)["id"].clone();
    let opened_record = workspace_action(&mut client, json!({"kind":"open","destination":record}));
    assert_eq!(active_workspace_tab(&opened_record)["destination"], record);
    assert_ne!(active_workspace_tab(&opened_record)["id"], tab);
    let back = workspace_action(&mut client, json!({"kind":"navigate","direction":"back"}));
    assert_eq!(active_workspace_tab(&back)["destination"], directory);
    let forward = workspace_action(
        &mut client,
        json!({"kind":"navigate","direction":"forward"}),
    );
    assert_eq!(active_workspace_tab(&forward)["destination"], record);
    for (status, destination, code) in [
        (&initial, directory.clone(), "conflict"),
        (
            &forward,
            json!({"kind":"directory","directory":"scene"}),
            "invalid_params",
        ),
        (
            &forward,
            json!({"kind":"directory","directory":"scenes","id":"extra"}),
            "invalid_params",
        ),
        (
            &forward,
            json!({"kind":"record","recordKind":"scene","recordId":"missing"}),
            "validation",
        ),
    ] {
        let rejected = client.request(
            "workspace.apply",
            workspace_params(status, json!({"kind":"open","destination":destination})),
        );
        assert_eq!(error_code(&rejected), code);
        assert_eq!(client.ok("workspace.status", json!({})), forward);
    }
    workspace_action(&mut client, json!({"kind":"close","tabId":tab}));
    let reopened = workspace_action(&mut client, json!({"kind":"reopen"}));
    assert_eq!(active_workspace_tab(&reopened)["destination"], directory);
    assert_eq!(client.ok("campaign.inspect", json!({})), campaign);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("presentation.live", json!({})), held);
    let status = client.ok("presentation.status", json!({}));
    assert_eq!(
        status["presentationRevision"],
        paused["presentationRevision"]
    );
    assert_eq!(status["next"], paused["next"]);
    assert_eq!(status["status"], "paused");
    assert_eq!(
        client.ok(
            "campaign.saveCopy",
            json!({"path":copy,"expectedRevision":rev})
        )["databaseVersion"],
        30
    );
    let expected = reopened["state"].clone();
    client.close();
    for package in [path, copy] {
        let mut fresh = Client::new();
        fresh.ok(
            "campaign.open",
            json!({"path":package,"expectedRevision":0}),
        );
        assert_eq!(fresh.ok("workspace.status", json!({}))["state"], expected);
        assert_eq!(
            fresh.ok("scene.get", json!({"sceneId":scene_id}))["scene"]["gmName"],
            "Private cue"
        );
        assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
        let status = fresh.ok("presentation.status", json!({}));
        assert_eq!(status["checkpointPaused"], true);
        assert_eq!(status["live"], held);
        fresh.close();
    }
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn canonical_faction_membership_structure_and_history_are_private_and_portable() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("faction-relationships.campaign");
    let copy = folder.path().join("faction-relationships-copy.campaign");
    let mut client = Client::new();
    let mut rev = revision(&client.ok(
        "campaign.new",
        json!({"name":"Faction relationships","expectedRevision":0}),
    ));
    let mut factions = Vec::new();
    for name in ["Harbor", "PRIVATE_PARENT", "PRIVATE_ALLY", "PRIVATE_RIVAL"] {
        let created = client.ok(
            "faction.create",
            json!({"name":name,"expectedRevision":rev}),
        );
        rev = revision(&created);
        factions.push(created["faction"]["id"].clone());
    }
    let (faction, parent, ally, rival) = (&factions[0], &factions[1], &factions[2], &factions[3]);
    let mut npcs = Vec::new();
    for (name, label) in [
        ("PRIVATE_MEMBER", "  mEmBeR "),
        ("PRIVATE_FRIEND", "Friendly"),
        ("PRIVATE_ENEMY", "Enemy"),
        ("PRIVATE_CAPTAIN", "Captain"),
        ("PRIVATE_OTHER", ""),
    ] {
        let created = client.ok("npc.create", json!({"name":name,"expectedRevision":rev}));
        let npc = created["npc"]["id"].clone();
        let mut presentation = created["npc"]["presentation"].clone();
        presentation["factions"] = json!([{"targetId":faction,"label":label}]);
        rev = revision(&client.ok(
            "npc.update",
            json!({"npcId":npc,"presentation":presentation,"expectedRevision":revision(&created)}),
        ));
        npcs.push(npc);
    }
    let (member, friend, enemy, captain, other) =
        (&npcs[0], &npcs[1], &npcs[2], &npcs[3], &npcs[4]);
    let members = client.ok("faction.members", json!({"factionId":faction,"limit":1}));
    assert_eq!(
        members["members"],
        json!([{"npcId":member,"name":"PRIVATE_MEMBER","nameTruncated":false,
        "label":"  mEmBeR ","labelTruncated":false,"role":null,"archived":false}])
    );
    assert_eq!(members["total"], 1);
    assert_eq!(members["nextOffset"], Value::Null);
    let history = client.ok("history.status", json!({}));
    let snapshot = client.ok("campaign.inspect", json!({}));
    let workspace = client.ok("workspace.status", json!({}));
    let presenter = client.ok("presentation.status", json!({}));
    assert_eq!(
        client.ok("faction.members", json!({"factionId":faction,"offset":1}))["members"],
        json!([])
    );
    assert_eq!(client.ok("campaign.inspect", json!({})), snapshot);
    assert_eq!(client.ok("history.status", json!({})), history);
    assert_eq!(client.ok("workspace.status", json!({})), workspace);
    assert_eq!(client.ok("presentation.status", json!({})), presenter);
    assert_rejected(
        &mut client,
        "faction.members",
        json!({"factionId":faction,"limit":0}),
        "validation",
    );

    // The same guarded command serves both NPC and Faction member editors.
    let mut legacy_edit =
        client.ok("npc.get", json!({"npcId":other}))["npc"]["presentation"].clone();
    legacy_edit["factions"] = json!([{"targetId":"missing","label":"Member"}]);
    assert_rejected(
        &mut client,
        "npc.update",
        json!({"npcId":other,"presentation":legacy_edit,"expectedRevision":rev}),
        "not_found",
    );
    let classified = client.ok(
        "faction.affiliation.set",
        json!({"npcId":captain,"factionId":faction,
        "affiliation":{"label":"Captain","classification":{"kind":"member","role":"PRIVATE_ROLE"}},
        "expectedRevision":rev}),
    );
    rev = revision(&classified);
    assert_eq!(
        classified["npc"]["presentation"]["nativeFactionAffiliations"],
        true
    );
    let page = client.ok("faction.members", json!({"factionId":faction,"limit":1}));
    assert_eq!(page["total"], 2);
    assert_eq!(page["nextOffset"], 1);
    let page = client.ok(
        "faction.members",
        json!({"factionId":faction,"limit":1,"offset":1}),
    );
    assert_eq!(page["members"][0]["npcId"], *captain);
    assert_eq!(page["members"][0]["role"], "PRIVATE_ROLE");
    assert_eq!(
        client.ok("npc.get", json!({"npcId":captain}))["npc"],
        classified["npc"]
    );
    assert_eq!(revision(&client.ok("faction.affiliation.set",json!({"npcId":captain,"factionId":faction,
        "affiliation":{"label":"Captain","classification":{"kind":"member","role":"PRIVATE_ROLE"}},"expectedRevision":rev}))),rev);
    for bad in [
        json!({"npcId":friend,"factionId":faction,"affiliation":{"label":"Friendly","classification":{"kind":"member","role":null}},"expectedRevision":rev}),
        json!({"npcId":enemy,"factionId":faction,"affiliation":{"label":"Enemy","classification":{"kind":"member","role":null}},"expectedRevision":rev}),
        json!({"npcId":other,"factionId":"missing","affiliation":{"label":"Member","classification":{"kind":"member","role":null}},"expectedRevision":rev}),
    ] {
        let code = if bad["factionId"] == "missing" {
            "not_found"
        } else {
            "validation"
        };
        assert_rejected(&mut client, "faction.affiliation.set", bad, code);
    }
    assert_rejected(
        &mut client,
        "faction.affiliation.set",
        json!({"npcId":captain,"factionId":faction,"expectedRevision":rev}),
        "invalid_params",
    );
    assert_rejected(
        &mut client,
        "faction.affiliation.set",
        json!({"npcId":captain,"factionId":faction,"affiliation":null,"expectedRevision":rev-1}),
        "conflict",
    );
    let mut old_dossier = classified["npc"]["presentation"].clone();
    old_dossier
        .as_object_mut()
        .unwrap()
        .remove("nativeFactionAffiliations");
    old_dossier["factions"][0]
        .as_object_mut()
        .unwrap()
        .remove("classification");
    old_dossier["gmReference"]["other"] = json!("ordinary dossier update");
    let changed = client.ok(
        "npc.update",
        json!({"npcId":captain,"presentation":old_dossier,"expectedRevision":rev}),
    );
    rev = revision(&changed);
    assert_eq!(
        changed["npc"]["presentation"]["factions"],
        classified["npc"]["presentation"]["factions"]
    );
    let mut attempted = old_dossier.clone();
    attempted["factions"] = json!([]);
    assert_rejected(
        &mut client,
        "npc.update",
        json!({"npcId":captain,"presentation":attempted,"expectedRevision":rev}),
        "validation",
    );

    let removed = client.ok(
        "faction.affiliation.set",
        json!({"npcId":captain,"factionId":faction,"affiliation":null,"expectedRevision":rev}),
    );
    rev = revision(&removed);
    assert_eq!(removed["npc"]["presentation"]["factions"], json!([]));
    assert_eq!(
        removed["npc"]["presentation"]["nativeFactionAffiliations"],
        true
    );
    assert_rejected(
        &mut client,
        "npc.update",
        json!({"npcId":captain,"presentation":old_dossier,"expectedRevision":rev}),
        "validation",
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("faction.members", json!({"factionId":faction}))["total"],
        2
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("faction.members", json!({"factionId":faction}))["total"],
        1
    );
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":{"kind":"npc","id":member},"expectedRevision":rev}),
    ));
    assert_eq!(
        client.ok("faction.members", json!({"factionId":faction}))["total"],
        0
    );
    assert_eq!(
        client.ok(
            "faction.members",
            json!({"factionId":faction,"scope":"all"})
        )["members"][0]["archived"],
        true
    );
    assert_eq!(
        client.ok(
            "faction.members",
            json!({"factionId":faction,"scope":"archived"})
        )["total"],
        1
    );
    rev = revision(&client.ok(
        "record.restore",
        json!({"target":{"kind":"npc","id":member},"expectedRevision":rev}),
    ));

    let structure = json!({"parentId":parent,"allies":[{"targetId":ally,"label":"PRIVATE_ALLY_LABEL"}],
        "rivals":[{"targetId":rival,"label":"PRIVATE_RIVAL_LABEL"}]});
    let set = client.ok(
        "faction.structure.set",
        json!({"factionId":faction,"structure":structure,"expectedRevision":rev}),
    );
    rev = revision(&set);
    assert_eq!(
        client.ok("faction.get", json!({"factionId":faction}))["faction"]["structure"],
        structure
    );
    assert!(
        client.ok("faction.get", json!({"factionId":ally}))["faction"]
            .get("structure")
            .is_none()
    );
    let edges = client.ok(
        "record.references",
        json!({"kind":"faction","sourceId":faction}),
    );
    let relations: Vec<_> = edges["edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["relation"].as_str().unwrap())
        .collect();
    assert_eq!(relations, ["factionParent", "factionAlly", "factionRival"]);
    for (id, invalid, code) in [
        (
            parent,
            json!({"parentId":faction,"allies":[],"rivals":[]}),
            "validation",
        ),
        (
            faction,
            json!({"parentId":faction,"allies":[],"rivals":[]}),
            "validation",
        ),
        (
            faction,
            json!({"parentId":"missing","allies":[],"rivals":[]}),
            "not_found",
        ),
        (
            faction,
            json!({"parentId":parent,"allies":[{"targetId":ally,"label":"a"},{"targetId":ally,"label":"b"}],"rivals":[]}),
            "validation",
        ),
    ] {
        assert_rejected(
            &mut client,
            "faction.structure.set",
            json!({"factionId":id,"structure":invalid,"expectedRevision":rev}),
            code,
        );
    }
    let mut old_faction = set["faction"].clone();
    old_faction.as_object_mut().unwrap().remove("structure");
    old_faction["gmNotes"] = json!("PRIVATE_DOSSIER");
    let update = client.ok(
        "faction.update",
        json!({"faction":old_faction,"expectedRevision":rev}),
    );
    rev = revision(&update);
    assert_eq!(update["faction"]["structure"], structure);
    old_faction["structure"] = Value::Null;
    assert_rejected(
        &mut client,
        "faction.update",
        json!({"faction":old_faction,"expectedRevision":rev}),
        "validation",
    );

    rev = revision(&client.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    presenter_stage(&mut client, json!({"kind":"faction","factionId":faction}));
    presenter_action(&mut client, "presentation.play");
    let paused = presenter_action(&mut client, "presentation.pause");
    let held = client.ok("presentation.live", json!({}));
    assert_eq!(
        held,
        json!({"kind":"faction","name":"Harbor","description":"","imageUrl":null})
    );
    let private_before = client.ok("workspace.status", json!({}));
    rev = revision(&client.ok("record.deletePermanent",json!({"target":{"kind":"faction","id":parent},
        "expectedRevision":rev,"confirmation":{"target":{"kind":"faction","id":parent},"confirmed":true}})));
    assert_eq!(
        client.ok("faction.get", json!({"factionId":faction}))["faction"]["structure"],
        structure
    );
    let edges = client.ok(
        "record.references",
        json!({"kind":"faction","sourceId":faction}),
    );
    assert_eq!(edges["edges"][0]["target"]["available"], false);
    assert_eq!(edges["edges"][0]["target"]["id"], *parent);
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok(
            "record.references",
            json!({"kind":"faction","sourceId":faction})
        )["edges"][0]["target"]["available"],
        true
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), held);
    assert_eq!(
        client.ok("presentation.status", json!({}))["presentationRevision"],
        paused["presentationRevision"]
    );
    assert_eq!(client.ok("workspace.status", json!({})), private_before);
    let knowledge = client.ok(
        "knowledge.get",
        json!({"target":{"kind":"faction","id":faction}}),
    );
    assert_eq!(knowledge["state"], "unknown");
    assert_eq!(
        client.ok(
            "campaign.saveCopy",
            json!({"path":copy,"expectedRevision":rev})
        )["databaseVersion"],
        30
    );
    client.close();
    for package in [path, copy] {
        let mut fresh = Client::new();
        fresh.ok(
            "campaign.open",
            json!({"path":package,"expectedRevision":0}),
        );
        assert_eq!(
            fresh.ok("faction.get", json!({"factionId":faction}))["faction"]["structure"],
            structure
        );
        assert_eq!(
            fresh.ok("faction.members", json!({"factionId":faction}))["total"],
            1
        );
        let restored = fresh.ok("npc.get", json!({"npcId":captain}));
        assert_eq!(
            restored["npc"]["presentation"]["nativeFactionAffiliations"],
            true
        );
        assert_eq!(restored["npc"]["presentation"]["factions"], json!([]));
        assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
        assert_eq!(fresh.ok("presentation.status", json!({}))["live"], held);
        fresh.close();
    }
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn explicit_item_thread_public_cards_are_saved_only_and_revocation_cannot_reexpose_held_text() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("public-cards.campaign");
    let copy = folder.path().join("public-cards-copy.campaign");
    let held_copy = folder.path().join("public-cards-held-copy.campaign");
    let recovery = folder.path().join("public-cards.campaign-recovery.json");
    let mut client = Client::new();
    let mut rev = revision(&client.ok(
        "campaign.new",
        json!({"name":"Explicit public cards","expectedRevision":0}),
    ));
    let item = client.ok(
        "item.create",
        json!({"name":"PRIVATE_ITEM_NAME","expectedRevision":rev}),
    );
    let item_id = item["item"]["id"].clone();
    let mut item_dossier = item["item"].clone();
    item_dossier["description"] = json!("PRIVATE_CATALOG_DESCRIPTION");
    item_dossier["gmNotes"] = json!("PRIVATE_ITEM_NOTE");
    item_dossier["values"] = json!({"field":"PRIVATE_CUSTOM_VALUE"});
    rev = revision(&client.ok(
        "item.update",
        json!({"item":item_dossier,"newFields":[
        {"id":"field","label":"PRIVATE_FIELD_LABEL","kind":"text","options":[]}],
        "expectedRevision":revision(&item)}),
    ));
    let thread = client.ok(
        "thread.create",
        json!({"title":"PRIVATE_THREAD_TITLE","expectedRevision":rev}),
    );
    let thread_id = thread["thread"]["id"].clone();
    let mut thread_dossier = thread["thread"].clone();
    thread_dossier["playerReminder"] = json!("PRIVATE_REMINDER");
    thread_dossier["gmPossibilities"] =
        json!([{"type":"p","children":[{"text":"PRIVATE_THREAD_NOTE"}]}]);
    rev = revision(&client.ok(
        "thread.update",
        json!({"thread":thread_dossier,"expectedRevision":revision(&thread)}),
    ));
    let item_target = json!({"kind":"item","id":item_id});
    let thread_target = json!({"kind":"thread","id":thread_id});
    let item_selection = json!({"kind":"item","itemId":item_id});
    let thread_selection = json!({"kind":"thread","threadId":thread_id});
    let inventory = client.ok("inventory.get", json!({}))["inventory"].clone();
    let original_workspace = client.ok("workspace.status", json!({}));
    for target in [&item_target, &thread_target] {
        assert_eq!(
            client.ok("record.publicCard.get", json!({"target":target}))["publicCard"],
            Value::Null
        );
        assert_rejected(
            &mut client,
            "record.publicCard.reveal",
            json!({"target":target,"revealed":true,"expectedRevision":rev}),
            "validation",
        );
    }
    assert_rejected(
        &mut client,
        "record.publicCard.set",
        json!({"target":item_target,"expectedRevision":rev}),
        "invalid_params",
    );
    assert_rejected(
        &mut client,
        "record.publicCard.set",
        json!({"target":item_target,"card":{"title":"X","description":"","revealed":true},"expectedRevision":rev}),
        "invalid_params",
    );
    assert_rejected(
        &mut client,
        "record.publicCard.set",
        json!({"target":item_target,"card":{"title":" ","description":""},"expectedRevision":rev}),
        "validation",
    );
    assert_rejected(
        &mut client,
        "record.publicCard.set",
        json!({"target":{"kind":"npc","id":item_id},"card":null,"expectedRevision":rev}),
        "invalid_params",
    );
    let item_text =
        json!({"title":"Public object","description":"A separately written description."});
    let thread_text =
        json!({"title":"Public thread","description":"A separately written summary."});
    let configured = client.ok(
        "record.publicCard.set",
        json!({"target":item_target,"card":item_text,"expectedRevision":rev}),
    );
    rev = revision(&configured);
    assert_eq!(
        configured["publicCard"],
        json!({"title":"Public object","description":"A separately written description.","revealed":false})
    );
    assert_eq!(
        revision(&client.ok(
            "record.publicCard.set",
            json!({"target":item_target,"card":item_text,"expectedRevision":rev})
        )),
        rev
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("record.publicCard.get", json!({"target":item_target}))["publicCard"],
        Value::Null
    );
    rev = revision(&client.ok("history.redo", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("record.publicCard.get", json!({"target":item_target}))["publicCard"]["revealed"],
        false
    );
    rev = revision(&client.ok(
        "record.publicCard.set",
        json!({"target":thread_target,"card":thread_text,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    for selection in [&item_selection, &thread_selection] {
        let mut stage = presenter_params(&mut client);
        stage["selection"] = selection.clone();
        assert_eq!(
            error_code(&client.request("presentation.stage", stage)),
            "validation"
        );
    }
    for target in [&item_target, &thread_target] {
        rev = revision(&client.ok(
            "record.publicCard.reveal",
            json!({"target":target,"revealed":true,"expectedRevision":rev}),
        ));
    }
    // Reveal is a saved authoring permission, not an implicit stage.
    assert_eq!(client.ok("presentation.live", json!({})), Value::Null);
    let mut stage = presenter_params(&mut client);
    stage["selection"] = item_selection.clone();
    assert_eq!(
        error_code(&client.request("presentation.stage", stage)),
        "validation"
    );
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let item_frame = json!({"kind":"item","title":"Public object","description":"A separately written description."});
    let thread_frame = json!({"kind":"thread","title":"Public thread","description":"A separately written summary."});
    presenter_stage(&mut client, thread_selection.clone());
    presenter_action(&mut client, "presentation.play");
    assert_eq!(client.ok("presentation.live", json!({})), thread_frame);
    presenter_layers(
        &mut client,
        json!({"kind":"setSpotlight","selection":item_selection}),
    );
    assert_eq!(
        client.ok("presentation.live", json!({}))["spotlight"],
        item_frame
    );
    presenter_layers(&mut client, json!({"kind":"dismissSpotlight"}));
    presenter_stage(&mut client, item_selection.clone());
    assert_eq!(client.ok("presentation.live", json!({})), item_frame);
    presenter_layers(
        &mut client,
        json!({"kind":"setSpotlight","selection":thread_selection}),
    );
    let composition = json!({"kind":"composition","base":item_frame,"spotlight":thread_frame,"presence":null,"hint":null});
    assert_eq!(client.ok("presentation.live", json!({})), composition);
    assert!(!composition.to_string().contains("PRIVATE_"));

    // Old generic dossier updates omit the native card, but cannot change
    // reveal/text implicitly (including an explicitly injected null).
    item_dossier["gmNotes"] = json!("PRIVATE_CHANGED_NOTE");
    let update = client.ok(
        "item.update",
        json!({"item":item_dossier,"newFields":[],"expectedRevision":rev}),
    );
    rev = revision(&update);
    assert_eq!(update["item"]["publicCard"]["revealed"], true);
    let mut injection = update["item"].clone();
    injection["publicCard"] = Value::Null;
    assert_rejected(
        &mut client,
        "item.update",
        json!({"item":injection,"newFields":[],"expectedRevision":rev}),
        "validation",
    );
    thread_dossier["playerReminder"] = json!("PRIVATE_CHANGED_REMINDER");
    let update = client.ok(
        "thread.update",
        json!({"thread":thread_dossier,"expectedRevision":rev}),
    );
    rev = revision(&update);
    assert_eq!(update["thread"]["publicCard"]["revealed"], true);
    let mut injection = update["thread"].clone();
    injection["publicCard"]["title"] = json!("INJECTED");
    assert_rejected(
        &mut client,
        "thread.update",
        json!({"thread":injection,"expectedRevision":rev}),
        "validation",
    );
    let before = client.ok("presentation.status", json!({}));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), composition);
    assert_eq!(
        client.ok("presentation.status", json!({}))["presentationRevision"],
        before["presentationRevision"]
    );

    // Explicitly authored replacement retains prior reveal, but only Save
    // refreshes current projection; Pause still holds exact old Live.
    let revised_item = json!({"title":"Public object changed","description":"New explicit text."});
    rev = revision(&client.ok(
        "record.publicCard.set",
        json!({"target":item_target,"card":revised_item,"expectedRevision":rev}),
    ));
    assert_eq!(client.ok("presentation.live", json!({})), composition);
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let current = client.ok("presentation.live", json!({}));
    assert_eq!(current["base"]["title"], "Public object changed");
    presenter_action(&mut client, "presentation.pause");
    let held = client.ok("presentation.live", json!({}));
    let revised_thread = json!({"title":"Public thread changed","description":"New staged text."});
    rev = revision(&client.ok(
        "record.publicCard.set",
        json!({"target":thread_target,"card":revised_thread,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), held);
    assert_eq!(
        client.ok("presentation.status", json!({}))["next"]["spotlight"]["title"],
        "Public thread changed"
    );
    presenter_action(&mut client, "presentation.discard");
    assert_eq!(client.ok("presentation.status", json!({}))["next"], held);

    rev = revision(&client.ok(
        "record.publicCard.reveal",
        json!({"target":item_target,"revealed":false,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok(
        "record.publicCard.set",
        json!({"target":thread_target,"card":null,"expectedRevision":rev}),
    ));
    assert!(
        client.ok("thread.get", json!({"threadId":thread_id}))["thread"]
            .get("publicCard")
            .is_none()
    );
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), held);
    assert_eq!(
        client.ok("presentation.status", json!({}))["next"],
        json!({"kind":"blank"})
    );
    // Re-reveal after committed revocation still cannot re-expose the old
    // held card/spotlight through Discard or playback; explicit stage needed.
    rev = revision(&client.ok(
        "record.publicCard.reveal",
        json!({"target":item_target,"revealed":true,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok(
        "record.publicCard.set",
        json!({"target":thread_target,"card":revised_thread,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok(
        "record.publicCard.reveal",
        json!({"target":thread_target,"revealed":true,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), held);
    assert_eq!(
        client.ok(
            "campaign.saveCopy",
            json!({"path":held_copy,"expectedRevision":rev})
        )["databaseVersion"],
        30
    );
    let mut restored_held = Client::new();
    restored_held.ok(
        "campaign.open",
        json!({"path":held_copy,"expectedRevision":0}),
    );
    assert_eq!(
        restored_held.ok("presentation.status", json!({}))["live"],
        held
    );
    assert_eq!(
        restored_held.ok("presentation.live", json!({})),
        Value::Null
    );
    assert_eq!(
        presenter_action(&mut restored_held, "presentation.play")["live"],
        json!({"kind":"blank"})
    );
    restored_held.close();
    assert_eq!(
        presenter_action(&mut client, "presentation.discard")["next"],
        json!({"kind":"blank"})
    );
    assert_eq!(
        presenter_action(&mut client, "presentation.resume")["live"],
        json!({"kind":"blank"})
    );
    presenter_tabs_action(
        &mut client,
        json!({"kind":"open","selection":item_selection}),
    );
    presenter_tabs_action(
        &mut client,
        json!({"kind":"setViewport","viewport":{"kind":"scroll","position":0.25}}),
    );
    assert_eq!(
        client.ok("presentation.live", json!({}))["viewport"],
        json!({"kind":"scroll","position":0.25})
    );
    presenter_tabs_action(&mut client, json!({"kind":"setViewport","viewport":null}));
    presenter_layers(
        &mut client,
        json!({"kind":"setSpotlight","selection":thread_selection}),
    );
    let deliberate = client.ok("presentation.live", json!({}));
    assert_eq!(deliberate["base"]["title"], "Public object changed");
    assert_eq!(deliberate["spotlight"]["title"], "Public thread changed");
    assert!(!deliberate.to_string().contains("PRIVATE_"));

    // Archive + restore is also a saved revoke boundary while paused.
    presenter_action(&mut client, "presentation.pause");
    rev = revision(&client.ok(
        "record.archive",
        json!({"target":item_target,"expectedRevision":rev}),
    ));
    assert_rejected(
        &mut client,
        "record.publicCard.reveal",
        json!({"target":item_target,"revealed":false,"expectedRevision":rev}),
        "archived_record",
    );
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), deliberate);
    rev = revision(&client.ok(
        "record.restore",
        json!({"target":item_target,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let discarded = presenter_action(&mut client, "presentation.discard");
    assert_eq!(discarded["next"]["base"], json!({"kind":"blank"}));
    assert_eq!(discarded["next"]["spotlight"]["kind"], "thread");
    presenter_action(&mut client, "presentation.resume");
    presenter_stage(&mut client, item_selection.clone());
    let held_delete = client.ok("presentation.live", json!({}));
    presenter_action(&mut client, "presentation.pause");
    rev=revision(&client.ok("record.deletePermanent",json!({
        "target":thread_target,"expectedRevision":rev,"confirmation":{"target":thread_target,"confirmed":true}
    })));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(client.ok("presentation.live", json!({})), held_delete);
    assert_eq!(
        client.ok("presentation.status", json!({}))["next"]["kind"],
        "item"
    );
    rev = revision(&client.ok("history.undo", json!({"expectedRevision":rev})));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(
        presenter_action(&mut client, "presentation.discard")["next"]["kind"],
        "item"
    );
    assert_eq!(
        presenter_action(&mut client, "presentation.resume")["live"]["kind"],
        "item"
    );
    presenter_layers(
        &mut client,
        json!({"kind":"setSpotlight","selection":thread_selection}),
    );
    presenter_action(&mut client, "presentation.stop");

    // A stopped saved checkpoint has no audience hold. Hide/clear commits
    // sanitize both sides before future Play, including after restart.
    rev = revision(&client.ok(
        "record.publicCard.reveal",
        json!({"target":item_target,"revealed":false,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok(
        "record.publicCard.set",
        json!({"target":thread_target,"card":null,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    let stopped = client.ok("presentation.status", json!({}));
    assert_eq!(stopped["live"], json!({"kind":"blank"}));
    assert_eq!(stopped["next"], json!({"kind":"blank"}));
    rev = revision(&client.ok(
        "record.publicCard.reveal",
        json!({"target":item_target,"revealed":true,"expectedRevision":rev}),
    ));
    rev = revision(&client.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(
        client.ok("inventory.get", json!({}))["inventory"],
        inventory
    );
    assert_eq!(
        client.ok("workspace.status", json!({}))["state"],
        original_workspace["state"]
    );
    // Explicit text and reveal permission survive recovery, independent of
    // original package and no automatic public checkpoint in the fork.
    rev=revision(&client.ok("record.publicCard.set",json!({"target":item_target,
        "card":{"title":"Recovered unsaved public text","description":"Draft"},"expectedRevision":rev})));
    let draft = client.ok(
        "recovery.checkpoint",
        json!({"path":recovery,"expectedRevision":rev}),
    );
    assert_eq!(
        client.ok(
            "campaign.saveCopy",
            json!({"path":copy,"expectedRevision":rev})
        )["databaseVersion"],
        30
    );
    client.close();
    for package in [path, copy] {
        let mut fresh = Client::new();
        fresh.ok(
            "campaign.open",
            json!({"path":package,"expectedRevision":0}),
        );
        assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
        assert_eq!(
            presenter_action(&mut fresh, "presentation.play")["live"],
            json!({"kind":"blank"})
        );
        assert_eq!(
            fresh.ok("record.publicCard.get", json!({"target":item_target}))["publicCard"]["title"],
            "Public object changed"
        );
        assert_eq!(
            fresh.ok("record.publicCard.get", json!({"target":thread_target}))["publicCard"],
            Value::Null
        );
        presenter_stage(&mut fresh, item_selection.clone());
        assert_eq!(
            fresh.ok("presentation.live", json!({}))["title"],
            "Public object changed"
        );
        fresh.close();
    }
    let mut fresh = Client::new();
    let restored=fresh.ok("recovery.restore",json!({"path":recovery,"expectedRevision":0,"expectedIntegritySha256":draft["integritySha256"]}));
    assert!(restored["dirty"].as_bool().unwrap());
    assert_eq!(
        fresh.ok("record.publicCard.get", json!({"target":item_target}))["publicCard"]["revealed"],
        true
    );
    assert_eq!(
        fresh.ok("record.publicCard.get", json!({"target":item_target}))["publicCard"]["title"],
        "Recovered unsaved public text"
    );
    assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
    fresh.close();
}

#[test]
fn local_state_events_are_ordered_bounded_gap_aware_and_payload_free() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("Private path canary.campaign");
    let mut host = Client::new();
    let initial = host.ok("state.subscribe", json!({}));
    let epoch = initial["cursor"]["hostEpoch"].clone();
    assert_eq!(initial["cursor"]["sequence"], 0);
    assert_eq!(
        initial["state"],
        json!({"campaignRevision":0,"workspaceRevision":0,
        "presentationRevision":0,"active":false,"dirty":false,"saved":false})
    );
    host.raw(r#"{"jsonrpc":"2.0","method":"campaign.new","params":{"name":"Private name canary","expectedRevision":0}}"#);
    let created = host.ok("campaign.inspect", json!({}));
    let cid = created["campaign"]["id"].clone();
    // Queries and rejected mutations leave the event cursor unchanged.
    assert!(host.request(
        "npc.create",
        json!({"name":"Rejected","expectedRevision":0})
    )["error"]
        .is_object());
    let snapshot = host.ok("state.subscribe", json!({}));
    assert_eq!(snapshot["cursor"]["sequence"], 1);
    let workspace = host.ok("workspace.status", json!({}));
    host.ok(
        "workspace.apply",
        json!({"campaignId":cid,"expectedWorkspaceRevision":workspace["workspaceRevision"],
        "action":{"kind":"open","destination":{"kind":"directory","directory":"characters"}}}),
    );
    host.ok("campaign.save", json!({"path":path,"expectedRevision":1}));
    let presenter = host.ok("presentation.status", json!({}));
    let playing = host.ok(
        "presentation.play",
        json!({"campaignId":cid,
        "expectedPresentationRevision":presenter["presentationRevision"]}),
    );
    let heartbeat = host.ok(
        "presentation.heartbeat",
        json!({"campaignId":cid,
        "expectedPresentationRevision":playing["presentationRevision"]}),
    );
    assert_eq!(heartbeat["checkpointed"], false);
    let first = host.ok(
        "state.events",
        json!({"hostEpoch":epoch,"afterSequence":0,"limit":2}),
    );
    assert_eq!(first["resnapshotRequired"], false);
    assert_eq!(first["nextCursor"]["sequence"], 2);
    assert_eq!(first["baseline"]["cursor"]["sequence"], 4);
    assert_eq!(first["events"][0]["state"], snapshot["state"]);
    let second = host.ok(
        "state.events",
        json!({"hostEpoch":epoch,"afterSequence":2,"limit":128}),
    );
    assert_eq!(second["events"][0]["state"]["saved"], true);
    assert_eq!(second["events"][0]["state"]["dirty"], false);
    assert_eq!(
        second["events"][1]["state"]["presentationRevision"],
        playing["presentationRevision"]
    );
    for page in [&first, &second] {
        let wire = page.to_string();
        for canary in [
            "Private path canary",
            "Private name canary",
            cid.as_str().unwrap(),
        ] {
            assert!(!wire.contains(canary));
        }
    }
    let future = host.ok(
        "state.events",
        json!({"hostEpoch":epoch,"afterSequence":99,"limit":128}),
    );
    assert_eq!(future["resnapshotRequired"], true);
    assert_eq!(future["events"], json!([]));
    assert!(future["nextCursor"].is_null());
    for input in [
        json!({"hostEpoch":epoch,"afterSequence":0,"limit":0}),
        json!({"hostEpoch":"invalid","afterSequence":0,"limit":1}),
        json!({"hostEpoch":epoch,"afterSequence":0,"limit":129}),
    ] {
        assert!(host.request("state.events", input)["error"].is_object());
    }
    let stopped = host.ok(
        "presentation.stop",
        json!({"campaignId":cid,
        "expectedPresentationRevision":playing["presentationRevision"]}),
    );
    assert_eq!(stopped["status"], "stopped");
    host.ok("campaign.close", json!({"expectedRevision":2}));
    let closed = host.ok("state.subscribe", json!({}));
    assert_eq!(closed["state"]["active"], false);
    host.ok("campaign.close", json!({"expectedRevision":3}));
    assert_eq!(host.ok("state.subscribe", json!({})), closed);
    host.close();

    let mut next_host = Client::new();
    let gap = next_host.ok(
        "state.events",
        json!({"hostEpoch":epoch,"afterSequence":closed["cursor"]["sequence"],"limit":1}),
    );
    assert_eq!(gap["resnapshotRequired"], true);
    assert_ne!(gap["baseline"]["cursor"]["hostEpoch"], epoch);
    assert!(gap["nextCursor"].is_null());
    assert_eq!(gap["baseline"]["state"]["active"], false);
    let opened = next_host.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(opened["campaign"]["id"], cid);
    assert_eq!(next_host.ok("presentation.live", json!({})), Value::Null);
    next_host.ok("campaign.close", json!({"expectedRevision":1}));
    let fresh = next_host.ok("state.subscribe", json!({}));
    let epoch = fresh["cursor"]["hostEpoch"].clone();
    for revision in 2..=258 {
        next_host.ok(
            "campaign.new",
            json!({"name":"Overrun","expectedRevision":revision,"discardChanges":true}),
        );
    }
    let gap = next_host.ok(
        "state.events",
        json!({"hostEpoch":epoch,"afterSequence":0,"limit":128}),
    );
    assert_eq!(gap["resnapshotRequired"], true);
    assert_eq!(gap["oldestSequence"], 4);
    assert_eq!(gap["baseline"]["cursor"]["sequence"], 259);
    assert!(gap["nextCursor"].is_null());
    let retained = next_host.ok(
        "state.events",
        json!({"hostEpoch":epoch,"afterSequence":3,"limit":128}),
    );
    assert_eq!(retained["resnapshotRequired"], false);
    assert_eq!(retained["events"].as_array().unwrap().len(), 128);
    assert_eq!(retained["events"][0]["sequence"], 4);
    assert_eq!(retained["nextCursor"]["sequence"], 131);
    next_host.close();
}

#[test]
fn image_prepare_jobs_are_ephemeral_bounded_and_never_commit() {
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";
    fn wait(host: &mut Client, id: &Value) -> Value {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let status = host.ok("operation.status", id.clone());
            assert_eq!(status["operation"], *id);
            if !matches!(
                status["state"]["status"].as_str().unwrap(),
                "running" | "cancelRequested"
            ) {
                return status;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "image worker deadline"
            );
            std::thread::yield_now();
        }
    }
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("pure.campaign");
    let mut host = Client::new();
    let baseline = host.ok("state.subscribe", json!({}));
    let image = host.ok("asset.prepareImage", json!({"base64":PNG}));
    assert_eq!(image["width"], 3);
    assert_eq!(image["height"], 2);
    // Starting as an absent-id notification must not orphan the only slot.
    host.raw(&json!({"jsonrpc":"2.0","method":"operation.start","params":{"kind":"prepareImage","base64":PNG}}).to_string());
    let first = host.ok(
        "operation.start",
        json!({"kind":"prepareImage","base64":PNG}),
    );
    let id = first["operation"].clone();
    assert_eq!(id["hostEpoch"], baseline["cursor"]["hostEpoch"]);
    assert_eq!(first["state"], json!({"status":"running"}));
    assert_eq!(wait(&mut host, &id)["state"], json!({"status":"succeeded"}));
    assert_eq!(
        host.request(
            "operation.start",
            json!({"kind":"prepareImage","base64":PNG})
        )["error"]["data"]["code"],
        "operation_busy"
    );
    // Absent-id take must not silently consume the only result.
    host.raw(&json!({"jsonrpc":"2.0","method":"operation.takeResult","params":id}).to_string());
    let result = host.ok("operation.takeResult", id.clone());
    assert_eq!(result, json!({"operation":id,"image":image}));
    assert_eq!(
        host.request("operation.takeResult", id.clone())["error"]["data"]["code"],
        "operation_not_ready"
    );
    assert_eq!(
        host.ok("operation.status", id.clone())["state"],
        json!({"status":"taken"})
    );
    assert_eq!(host.ok("state.subscribe", json!({})), baseline);

    // Scope is host-local and pure, regardless of a campaign being open.
    host.ok(
        "campaign.new",
        json!({"name":"Pure preparation","expectedRevision":0}),
    );
    host.ok("campaign.save", json!({"path":path,"expectedRevision":1}));
    let before = host.ok("campaign.inspect", json!({}));
    let history = host.ok("history.status", json!({}));
    let workspace = host.ok("workspace.status", json!({}));
    let presenter = host.ok("presentation.status", json!({}));
    let state = host.ok("state.subscribe", json!({}));
    let assets_before = std::fs::read_dir(path.join("assets")).unwrap().count();

    let second = host.ok(
        "operation.start",
        json!({"kind":"prepareImage","base64":PNG}),
    )["operation"]
        .clone();
    assert_ne!(second, id);
    assert_eq!(
        host.request("operation.status", id.clone())["error"]["data"]["code"],
        "operation_not_found"
    );
    // Cancel is valid both before and after the codec finishes; no result is exposed.
    let canceled = host.ok("operation.cancel", second.clone());
    assert!(matches!(
        canceled["state"]["status"].as_str(),
        Some("cancelRequested" | "canceled")
    ));
    assert_eq!(
        wait(&mut host, &second)["state"],
        json!({"status":"canceled"})
    );
    assert_eq!(
        host.ok("operation.cancel", second.clone())["state"],
        json!({"status":"canceled"})
    );
    assert_eq!(
        host.request("operation.takeResult", second)["error"]["data"]["code"],
        "operation_not_ready"
    );

    for params in [
        json!({"kind":"save","base64":PNG}),
        json!({"kind":"prepareImage","base64":PNG,"path":path}),
        json!({"kind":"prepareImage","base64":""}),
    ] {
        assert!(host.request("operation.start", params)["error"].is_object());
    }
    let failed = host.ok(
        "operation.start",
        json!({"kind":"prepareImage","base64":"invalid"}),
    )["operation"]
        .clone();
    let failure = wait(&mut host, &failed);
    assert_eq!(failure["state"]["status"], "failed");
    assert!(failure["state"]["message"]
        .as_str()
        .is_some_and(|s| !s.is_empty() && s.len() <= 512));
    assert_eq!(
        host.request("operation.takeResult", failed.clone())["error"]["data"]["code"],
        "operation_not_ready"
    );
    assert_eq!(host.ok("operation.cancel", failed.clone()), failure);
    let mut wrong = failed.clone();
    wrong["hostEpoch"] = json!("00000000-0000-0000-0000-000000000000");
    assert_eq!(
        host.request("operation.status", wrong)["error"]["data"]["code"],
        "operation_not_found"
    );
    assert_eq!(
        host.request(
            "operation.status",
            json!({"hostEpoch":"bad","operationId":"bad"})
        )["error"]["data"]["code"],
        "validation"
    );
    assert_eq!(host.ok("campaign.inspect", json!({})), before);
    assert_eq!(host.ok("history.status", json!({})), history);
    assert_eq!(host.ok("workspace.status", json!({})), workspace);
    assert_eq!(host.ok("presentation.status", json!({})), presenter);
    assert_eq!(host.ok("state.subscribe", json!({})), state);
    assert_eq!(host.ok("presentation.live", json!({})), Value::Null);
    assert_eq!(
        std::fs::read_dir(path.join("assets")).unwrap().count(),
        assets_before
    );
    let retired = host.ok(
        "operation.start",
        json!({"kind":"prepareImage","base64":PNG}),
    )["operation"]
        .clone();
    // EOF discards the ephemeral worker/result; package remains untouched.
    host.close();
    let mut fresh = Client::new();
    assert_eq!(
        fresh.request("operation.status", retired)["error"]["data"]["code"],
        "operation_not_found"
    );
    let reopened = fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(reopened["campaign"], before["campaign"]);
    assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
    assert_eq!(
        std::fs::read_dir(path.join("assets")).unwrap().count(),
        assets_before
    );
    fresh.close();
}

#[test]
fn presenter_navigation_uses_saved_eligible_destinations_and_latest_viewports() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("presenter-history.campaign");
    let copy_path = folder.path().join("presenter-history-copy.campaign");
    let mut host = Client::new();
    let mut rev = revision(&host.ok(
        "campaign.new",
        json!({"name":"History","expectedRevision":0}),
    ));
    let mut ids = Vec::new();
    for name in ["Public A", "Public B", "Public C"] {
        let npc = host.ok("npc.create", json!({"name":name,"expectedRevision":rev}));
        rev = revision(&npc);
        ids.push(npc["npc"]["id"].clone());
    }
    let npc_a = json!({"kind":"npc","npcId":ids[0]});
    let npc_b = json!({"kind":"npc","npcId":ids[1]});
    let npc_c = json!({"kind":"npc","npcId":ids[2]});
    let item = host.ok(
        "item.create",
        json!({"name":"PRIVATE_CATALOG","expectedRevision":rev}),
    );
    rev = revision(&item);
    let item_id = item["item"]["id"].clone();
    let item_target = json!({"kind":"item","id":item_id});
    let item_selection = json!({"kind":"item","itemId":item_id});
    rev = revision(&host.ok("record.publicCard.set",json!({"target":item_target,"card":{"title":"Public item","description":"Separate"},"expectedRevision":rev})));
    rev = revision(&host.ok(
        "record.publicCard.reveal",
        json!({"target":item_target,"revealed":true,"expectedRevision":rev}),
    ));
    rev = revision(&host.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    fn nav(host: &mut Client) -> Value {
        host.ok("presentation.tabs.navigation", json!({}))
    }
    fn visit(host: &mut Client, selection: Value) -> Value {
        presenter_tabs_action(host, json!({"kind":"open","selection":selection}))
    }
    fn step(host: &mut Client, direction: &str) -> Value {
        presenter_tabs_action(host, json!({"kind":"navigate","direction":direction}))
    }
    let empty = nav(&mut host);
    assert_eq!(empty["historyIndex"], Value::Null);
    assert_eq!(empty["visitCount"], 0);
    let a = visit(&mut host, npc_a.clone())["tabs"]["activeTabId"].clone();
    let a_scroll = json!({"kind":"scroll","position":0.2});
    presenter_tabs_action(&mut host, json!({"kind":"setViewport","viewport":a_scroll}));
    let b = visit(&mut host, npc_b.clone())["tabs"]["activeTabId"].clone();
    let i = visit(&mut host, item_selection.clone())["tabs"]["activeTabId"].clone();
    let c = visit(&mut host, npc_c.clone())["tabs"]["activeTabId"].clone();
    assert_eq!(nav(&mut host)["visitCount"], 4);
    // No app-mode action is needed; the GM workspace stays independent.
    let gm = host.ok("workspace.status", json!({}));
    let author = host.ok("campaign.inspect", json!({}));
    let history = host.ok("history.status", json!({}));
    presenter_action(&mut host, "presentation.play");
    let held = host.ok("presentation.live", json!({}));
    presenter_action(&mut host, "presentation.pause");
    presenter_layers(&mut host, json!({"kind":"setSpotlight","selection":npc_a}));
    assert_eq!(step(&mut host, "back")["nextSelection"], item_selection);
    assert_eq!(step(&mut host, "back")["nextSelection"], npc_b);
    let b_scroll = json!({"kind":"scroll","position":0.7});
    presenter_tabs_action(&mut host, json!({"kind":"setViewport","viewport":b_scroll}));
    let closed = presenter_tabs_action(&mut host, json!({"kind":"close","tabId":b}));
    assert_eq!(closed["next"]["viewport"], b_scroll);
    assert!(closed["tabs"]["activeTabId"].is_null());
    assert_eq!(
        nav(&mut host)["recentlyClosed"][0],
        json!({"tab":{"id":b,"selection":npc_b,"viewport":b_scroll},"available":true})
    );
    let back = step(&mut host, "back");
    assert_eq!(back["nextSelection"], npc_a);
    assert_eq!(back["next"]["viewport"], a_scroll);
    let forward = step(&mut host, "forward");
    let b2 = forward["tabs"]["activeTabId"].clone();
    assert_ne!(b, b2);
    assert_eq!(forward["nextSelection"], npc_b);
    assert_eq!(forward["next"]["viewport"], b_scroll);
    assert_eq!(forward["next"]["spotlight"]["kind"], "npc");
    assert_eq!(nav(&mut host)["visitCount"], 4);
    assert_eq!(nav(&mut host)["recentlyClosed"], json!([]));
    let mut stale = presenter_params(&mut host);
    stale["action"] = json!({"kind":"activate","tabId":b});
    assert!(host.request("presentation.tabs.apply", stale)["error"].is_object());
    assert_eq!(step(&mut host, "forward")["nextSelection"], item_selection);
    assert_eq!(host.ok("presentation.live", json!({})), held);
    assert_eq!(host.ok("workspace.status", json!({})), gm);
    assert_eq!(host.ok("campaign.inspect", json!({})), author);
    assert_eq!(host.ok("history.status", json!({})), history);

    // An unsaved revocation does not affect saved eligibility; after save
    // archived, permanently missing and revoked selectors must all be skipped.
    rev = revision(&host.ok(
        "record.archive",
        json!({"target":{"kind":"npc","id":ids[1]},"expectedRevision":rev}),
    ));
    rev = revision(&host.ok(
        "record.publicCard.reveal",
        json!({"target":item_target,"revealed":false,"expectedRevision":rev}),
    ));
    let target = json!({"kind":"npc","id":ids[2]});
    rev = revision(&host.ok("record.deletePermanent",json!({"target":target,"expectedRevision":rev,"confirmation":{"target":target,"confirmed":true}})));
    assert!(nav(&mut host)["canGoForward"].as_bool().unwrap());
    rev = revision(&host.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(host.ok("presentation.live", json!({})), held);
    assert_eq!(nav(&mut host)["historyIndex"], 2);
    assert!(!nav(&mut host)["canGoForward"].as_bool().unwrap());
    let back = step(&mut host, "back");
    assert_eq!(back["nextSelection"], npc_a);
    assert_eq!(back["next"]["viewport"], a_scroll);
    let before = nav(&mut host);
    let no_op = step(&mut host, "forward");
    assert_eq!(
        no_op["presentationRevision"],
        before["presentationRevision"]
    );
    for tab in [b2, i, c, a.clone()] {
        presenter_tabs_action(&mut host, json!({"kind":"close","tabId":tab}));
    }
    let recent = nav(&mut host);
    assert_eq!(
        recent["recentlyClosed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["available"].as_bool().unwrap())
            .collect::<Vec<_>>(),
        vec![true, false, false, false]
    );
    let reopened = presenter_tabs_action(&mut host, json!({"kind":"reopen"}));
    assert_ne!(reopened["tabs"]["activeTabId"], a);
    assert_eq!(reopened["nextSelection"], npc_a);
    assert_eq!(reopened["next"]["viewport"], a_scroll);
    assert_eq!(nav(&mut host)["visitCount"], 4);
    let old = nav(&mut host);
    let mut invalid = presenter_params(&mut host);
    invalid["action"] = json!({"kind":"reopen","tabId":old["recentlyClosed"][0]["tab"]["id"]});
    assert!(host.request("presentation.tabs.apply", invalid)["error"].is_object());
    assert_eq!(nav(&mut host), old);
    // Explicit new destination after going back truncates the forward branch.
    visit(&mut host, json!({"kind":"blank"}));
    assert_eq!(nav(&mut host)["visitCount"], 2);
    assert_eq!(nav(&mut host)["historyIndex"], 1);
    assert_eq!(host.ok("presentation.live", json!({})), held);
    let expected = nav(&mut host);
    let saved_copy = host.ok(
        "campaign.saveCopy",
        json!({"path":copy_path,"expectedRevision":rev}),
    );
    assert_eq!(saved_copy["databaseVersion"], 30);
    // New resets frames, not workspace/history; Stop does not navigate.
    presenter_action(&mut host, "presentation.new");
    let after_new = nav(&mut host);
    for key in ["historyIndex", "visitCount", "recentlyClosed"] {
        assert_eq!(after_new[key], expected[key]);
    }
    presenter_action(&mut host, "presentation.stop");
    let after_stop = nav(&mut host);
    for key in ["historyIndex", "visitCount", "recentlyClosed"] {
        assert_eq!(after_stop[key], expected[key]);
    }
    host.close();
    for package in [path, copy_path] {
        let mut fresh = Client::new();
        fresh.ok(
            "campaign.open",
            json!({"path":package,"expectedRevision":0}),
        );
        let restored = nav(&mut fresh);
        for key in ["historyIndex", "visitCount", "recentlyClosed"] {
            assert_eq!(restored[key], expected[key]);
        }
        assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
        let back = step(&mut fresh, "back");
        assert_eq!(back["nextSelection"], npc_a);
        assert_eq!(back["next"]["viewport"], a_scroll);
        assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
        fresh.close();
    }
}

#[test]
fn legacy_session_links_preserve_exact_ids_labels_and_historical_targets() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("v24-exact-session-links.campaign");
    let mut host = Client::new();
    let mut rev = revision(&host.ok(
        "campaign.new",
        json!({"name":"Legacy exact links","expectedRevision":0}),
    ));
    for name in ["Unpadded item", "Padded item"] {
        let item = host.ok("item.create", json!({"name":name,"expectedRevision":rev}));
        rev = revision(&item);
    }
    let session = host.ok(
        "session.create",
        json!({"title":"Historical session","expectedRevision":rev}),
    );
    rev = revision(&session);
    let session_id = session["session"]["id"].clone();
    // Build an actual old on-disk fixture whose historic exact identities would
    // previously collapse to the same trimmed ID on generic metadata update.
    let saved = host.ok("campaign.save", json!({"path":path,"expectedRevision":rev}));
    let campaign_id = saved["campaign"]["id"].as_str().unwrap().to_owned();
    let mut items = saved["campaign"]["items"].clone();
    items[0]["id"] = json!("same");
    items[1]["id"] = json!(" same ");
    let mut historical = saved["campaign"]["sessions"][0].clone();
    let links = json!([
        {"kind":"item","targetId":"same","label":"  Plain label  "},
        {"kind":"item","targetId":" same ","label":"\t Padded label \n"},
        {"kind":"item","targetId":" removed ","label":"  Historical missing  "}
    ]);
    historical["links"] = links.clone();
    host.close();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let database = turso::Builder::new_local(path.join("campaign.sqlite").to_str().unwrap())
            .build()
            .await
            .unwrap();
        let connection = database.connect().unwrap();
        connection
            .execute(
                "UPDATE item_catalog SET items_json=?1 WHERE campaign_id=?2",
                turso::params![items.to_string(), campaign_id.clone()],
            )
            .await
            .unwrap();
        connection
            .execute(
                "UPDATE session_record SET record_json=?1 WHERE id=?2",
                turso::params![
                    historical.to_string(),
                    session_id.as_str().unwrap().to_owned()
                ],
            )
            .await
            .unwrap();
        connection
            .execute("PRAGMA user_version=24", ())
            .await
            .unwrap();
    });

    let mut host = Client::new();
    rev = revision(&host.ok("campaign.open", json!({"path":path,"expectedRevision":0})));
    let before = host.ok("campaign.inspect", json!({}));
    let history = host.ok("history.status", json!({}));
    let workspace = host.ok("workspace.status", json!({}));
    let presenter = host.ok("presentation.status", json!({}));
    let refs = host.ok("session.references", json!({"sessionId":session_id}));
    assert_eq!(
        refs["references"],
        json!([
            {"kind":"item","targetId":"same","label":"  Plain label  ","available":true,"name":"Unpadded item"},
            {"kind":"item","targetId":" same ","label":"\t Padded label \n","available":true,"name":"Padded item"},
            {"kind":"item","targetId":" removed ","label":"  Historical missing  ","available":false,"name":null}
        ])
    );
    for (exact, label) in [
        ("same", "  Plain label  "),
        (" same ", "\t Padded label \n"),
        (" removed ", "  Historical missing  "),
    ] {
        let backlinks = host.ok("session.backlinks", json!({"kind":"item","targetId":exact}));
        assert_eq!(backlinks["targetId"], exact);
        assert_eq!(backlinks["sessions"].as_array().unwrap().len(), 1);
        assert_eq!(backlinks["sessions"][0]["id"], session_id);
        assert_eq!(backlinks["sessions"][0]["label"], label);
    }
    assert_eq!(
        host.ok(
            "session.backlinks",
            json!({"kind":"item","targetId":"same "})
        )["sessions"],
        json!([])
    );
    assert_eq!(
        error_code(&host.request(
            "session.backlinks",
            json!({"kind":"item","targetId":" \t "})
        )),
        "validation"
    );
    assert_eq!(host.ok("campaign.inspect", json!({})), before);
    assert_eq!(host.ok("history.status", json!({})), history);
    assert_eq!(host.ok("workspace.status", json!({})), workspace);
    assert_eq!(host.ok("presentation.status", json!({})), presenter);

    let mut edited = host.ok("session.get", json!({"sessionId":session_id}))["session"].clone();
    edited["title"] = json!("  Revised historical title  ");
    let updated = host.ok(
        "session.update",
        json!({"session":edited,"expectedRevision":rev}),
    );
    rev = revision(&updated);
    assert_eq!(updated["session"]["title"], "Revised historical title");
    assert_eq!(updated["session"]["links"], links);
    let original_links = updated["session"]["links"].clone();
    edited = updated["session"].clone();
    edited["links"][2]["label"] = json!("  Relabeled missing \t");
    let updated = host.ok(
        "session.update",
        json!({"session":edited,"expectedRevision":rev}),
    );
    rev = revision(&updated);
    let changed_links = updated["session"]["links"].clone();
    assert_eq!(changed_links[2]["label"], "  Relabeled missing \t");
    rev = revision(&host.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        host.ok("session.get", json!({"sessionId":session_id}))["session"]["links"],
        original_links
    );
    rev = revision(&host.ok("history.redo", json!({"expectedRevision":rev})));
    assert_eq!(
        host.ok("session.get", json!({"sessionId":session_id}))["session"]["links"],
        changed_links
    );

    // Both exact distinct identities can be authored as active targets.
    let new = host.ok(
        "session.create",
        json!({"title":"Current session","links":[
        {"kind":"item","targetId":"same","label":" Plain "},
        {"kind":"item","targetId":" same ","label":" Padded "}
    ],"expectedRevision":rev}),
    );
    rev = revision(&new);
    assert_eq!(new["session"]["links"][1]["targetId"], " same ");
    assert_eq!(new["session"]["links"][1]["label"], " Padded ");
    rev = revision(&host.ok(
        "record.archive",
        json!({"target":{"kind":"item","id":" same "},"expectedRevision":rev}),
    ));
    // Existing exact archived association can be retained/relabelled.
    edited = host.ok("session.get", json!({"sessionId":session_id}))["session"].clone();
    edited["links"][1]["label"] = json!("  Archived label  ");
    let updated = host.ok(
        "session.update",
        json!({"session":edited,"expectedRevision":rev}),
    );
    rev = revision(&updated);
    assert_eq!(updated["session"]["links"][1]["targetId"], " same ");
    assert_eq!(
        updated["session"]["links"][1]["label"],
        "  Archived label  "
    );

    let stable = host.ok("campaign.inspect", json!({}));
    let stable_history = host.ok("history.status", json!({}));
    for (links, code) in [
        (
            json!([{"kind":"item","targetId":" same ","label":"new archived"}]),
            "archived_record",
        ),
        (
            json!([{"kind":"item","targetId":" removed ","label":"new missing"}]),
            "not_found",
        ),
        (
            json!([{"kind":"item","targetId":"same ","label":"different missing"}]),
            "not_found",
        ),
        (
            json!([{"kind":"item","targetId":" \t ","label":"empty target"}]),
            "validation",
        ),
        (
            json!([{"kind":"item","targetId":"same","label":"one"},{"kind":"item","targetId":"same","label":"two"}]),
            "validation",
        ),
    ] {
        assert_eq!(
            error_code(&host.request(
                "session.create",
                json!({"title":"Rejected","links":links,"expectedRevision":rev})
            )),
            code
        );
    }
    let mut other = updated["session"].clone();
    other["links"][2]["targetId"] = json!("removed");
    assert_eq!(
        error_code(&host.request(
            "session.update",
            json!({"session":other,"expectedRevision":rev})
        )),
        "not_found"
    );
    assert_eq!(host.ok("campaign.inspect", json!({})), stable);
    assert_eq!(host.ok("history.status", json!({})), stable_history);
    // Historical removal succeeds, but that missing ID cannot be newly authored.
    let mut removed = updated["session"].clone();
    removed["links"].as_array_mut().unwrap().pop();
    let removed_result = host.ok(
        "session.update",
        json!({"session":removed,"expectedRevision":rev}),
    );
    rev = revision(&removed_result);
    assert_eq!(
        error_code(&host.request(
            "session.update",
            json!({"session":updated["session"],"expectedRevision":rev})
        )),
        "not_found"
    );
    rev = revision(&host.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(
        host.ok("session.get", json!({"sessionId":session_id}))["session"]["links"],
        updated["session"]["links"]
    );
    let final_links = updated["session"]["links"].clone();
    host.ok("campaign.save", json!({"expectedRevision":rev}));
    host.close();
    let mut fresh = Client::new();
    fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(
        fresh.ok("session.get", json!({"sessionId":session_id}))["session"]["links"],
        final_links
    );
    assert_eq!(
        fresh.ok(
            "session.backlinks",
            json!({"kind":"item","targetId":" same "})
        )["sessions"][0]["label"],
        "  Archived label  "
    );
    assert_eq!(
        fresh.ok(
            "session.backlinks",
            json!({"kind":"item","targetId":" removed "})
        )["sessions"][0]["label"],
        "  Relabeled missing \t"
    );
    assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
    fresh.close();
}

#[test]
fn compound_new_location_pin_is_atomic_exact_private_and_portable() {
    const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("compound-pin.campaign");
    let copy = folder.path().join("compound-pin-copy.campaign");
    let mut host = Client::new();
    let mut rev = revision(&host.ok(
        "campaign.new",
        json!({"name":"Atlas compound","expectedRevision":0}),
    ));
    let parent = host.ok(
        "location.create",
        json!({"name":"Parent place","expectedRevision":rev}),
    );
    rev = revision(&parent);
    let parent_id = parent["location"]["id"].clone();
    let archived_parent = host.ok(
        "location.create",
        json!({"name":"Old place","expectedRevision":rev}),
    );
    rev = revision(&archived_parent);
    let archived_parent_id = archived_parent["location"]["id"].clone();
    let mut maps = Vec::new();
    for name in ["Atlas", "Detail", "Old map"] {
        let existing_pins = if name == "Atlas" {
            json!([{"id":"existing-pin","x":0.5,"y":0.5,"locationId":parent_id,"label":"Private existing label","destinationMapId":null}])
        } else {
            json!([])
        };
        let map=host.ok("map.create",json!({"name":name,"kind":"City","image":{"type":"img","url":PNG},
            "width":3,"height":2,"party":{"x":0.4,"y":0.5},"locationIds":[parent_id],"pins":existing_pins,"expectedRevision":rev}));
        rev = revision(&map);
        maps.push(map["map"]["id"].clone());
    }
    let source = &maps[0];
    let destination = &maps[1];
    let archived_map = &maps[2];
    rev=revision(&host.ok("map.configure",json!({"mapId":source,"expectedRevision":rev,
        "grid":{"mode":"square","visible":true,"size":1.0,"offsetX":0.0,"offsetY":0.0,"orientation":"pointy"},"snap":true})));
    rev = revision(&host.ok(
        "map.fog.paint",
        json!({"mapId":source,"mode":"reveal",
        "rects":[{"min":{"x":0.0,"y":0.0},"max":{"x":1.0,"y":1.0}}],"expectedRevision":rev}),
    ));
    rev = revision(&host.ok(
        "map.visibility.set",
        json!({"mapId":source,"target":{"kind":"pin","pinId":"existing-pin"},
        "visible":true,"publicLabel":"Public marker","expectedRevision":rev}),
    ));
    rev = revision(&host.ok(
        "record.archive",
        json!({"target":{"kind":"location","id":archived_parent_id},"expectedRevision":rev}),
    ));
    rev = revision(&host.ok(
        "record.archive",
        json!({"target":{"kind":"map","id":archived_map},"expectedRevision":rev}),
    ));
    rev = revision(&host.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    presenter_stage(&mut host, json!({"kind":"map","mapId":source}));
    presenter_action(&mut host, "presentation.play");
    presenter_action(&mut host, "presentation.pause");
    let held = host.ok("presentation.live", json!({}));
    assert_eq!(held["markers"].as_array().unwrap().len(), 1);
    assert_eq!(held["markers"][0]["label"], "Public marker");
    let before = host.ok("campaign.inspect", json!({}));
    let history = host.ok("history.status", json!({}));
    let workspace = host.ok("workspace.status", json!({}));
    let presenter = host.ok("presentation.status", json!({}));
    let journal = host.ok("state.subscribe", json!({}));
    let original_map = host.ok("map.get", json!({"mapId":source}))["map"].clone();
    let point = json!({"x":0.12345678901234567,"y":0.7654321098765432});
    // A user's canceled provisional placement sends no compound mutation.
    // Geometry preview is read-only and cannot leave a location orphan.
    let preview = host.ok("map.snap", json!({"mapId":source,"point":point}));
    assert_ne!(preview["effective"], point);
    assert_eq!(host.ok("campaign.inspect", json!({})), before);
    let valid = json!({"mapId":source,
        "location":{"name":"  PRIVATE_NEW_LOCATION  ","parentId":parent_id},
        "pin":{"point":point,"label":"  PRIVATE_NEW_PIN  ","destinationMapId":destination},
        "expectedRevision":rev});
    let mut rejects = Vec::new();
    for (field, bad, code) in [
        ("mapId", json!("missing"), "not_found"),
        ("mapId", archived_map.clone(), "archived_record"),
        ("expectedRevision", json!(rev - 1), "conflict"),
    ] {
        let mut v = valid.clone();
        v[field] = bad;
        rejects.push((v, code));
    }
    for (field, bad, code) in [
        ("name", json!(" \t "), "validation"),
        ("parentId", json!("missing"), "not_found"),
        (
            "parentId",
            json!(format!(" {} ", parent_id.as_str().unwrap())),
            "not_found",
        ),
        ("parentId", archived_parent_id.clone(), "archived_record"),
        ("partyKnowledge", json!("known"), "invalid_params"),
    ] {
        let mut v = valid.clone();
        v["location"][field] = bad;
        rejects.push((v, code));
    }
    for (field, bad, code) in [
        ("destinationMapId", json!("missing"), "not_found"),
        ("destinationMapId", archived_map.clone(), "archived_record"),
        ("destinationMapId", source.clone(), "validation"),
        ("point", json!({"x":-0.02,"y":0.5}), "validation"),
        ("point", json!({"x":0.5,"y":1.01}), "validation"),
        ("visible", json!(true), "invalid_params"),
    ] {
        let mut v = valid.clone();
        v["pin"][field] = bad;
        rejects.push((v, code));
    }
    for (params, code) in rejects {
        assert_eq!(
            error_code(&host.request("map.pin.createWithLocation", params)),
            code
        );
    }
    assert_eq!(host.ok("campaign.inspect", json!({})), before);
    assert_eq!(host.ok("history.status", json!({})), history);
    assert_eq!(host.ok("workspace.status", json!({})), workspace);
    assert_eq!(host.ok("state.subscribe", json!({})), journal);
    assert_eq!(host.ok("presentation.live", json!({})), held);

    let accepted = host.ok("map.pin.createWithLocation", valid);
    assert_eq!(accepted["revision"], rev + 1);
    rev = revision(&accepted);
    let location = accepted["location"].clone();
    let pin = accepted["pin"].clone();
    let map = accepted["map"].clone();
    let location_id = location["id"].clone();
    let pin_id = pin["id"].clone();
    assert_ne!(location_id, pin_id);
    assert_eq!(location["name"], "PRIVATE_NEW_LOCATION");
    assert_eq!(location["parentId"], parent_id);
    assert_eq!(location["partyKnowledge"], "unknown");
    assert_eq!(pin["locationId"], location_id);
    assert_eq!(pin["destinationMapId"], *destination);
    assert_eq!(pin["label"], "PRIVATE_NEW_PIN");
    assert_eq!(pin["x"], point["x"]);
    assert_eq!(pin["y"], point["y"]);
    assert_eq!(map["pins"], json!([original_map["pins"][0], pin]));
    let mut unchanged_map = map.clone();
    unchanged_map["pins"] = original_map["pins"].clone();
    assert_eq!(unchanged_map, original_map);
    assert_eq!(
        host.ok(
            "knowledge.get",
            json!({"target":{"kind":"location","id":location_id}})
        )["state"],
        "unknown"
    );
    let accepted_history = host.ok("history.status", json!({}));
    assert_eq!(
        accepted_history["history"]["length"].as_u64().unwrap(),
        history["history"]["length"].as_u64().unwrap() + 1
    );
    assert_eq!(
        accepted_history["history"]["undoLabel"],
        "Create location and place pin"
    );
    assert_eq!(
        host.ok("state.subscribe", json!({}))["cursor"]["sequence"]
            .as_u64()
            .unwrap(),
        journal["cursor"]["sequence"].as_u64().unwrap() + 1
    );
    assert_eq!(host.ok("workspace.status", json!({})), workspace);
    assert_eq!(host.ok("presentation.live", json!({})), held);
    assert_eq!(
        host.ok("presentation.status", json!({}))["presentationRevision"],
        presenter["presentationRevision"]
    );

    let undone = host.ok("history.undo", json!({"expectedRevision":rev}));
    rev = revision(&undone);
    assert_eq!(undone["label"], "Create location and place pin");
    assert_eq!(
        error_code(&host.request("location.get", json!({"locationId":location_id}))),
        "not_found"
    );
    assert_eq!(
        host.ok("map.get", json!({"mapId":source}))["map"],
        original_map
    );
    let redone = host.ok("history.redo", json!({"expectedRevision":rev}));
    rev = revision(&redone);
    assert_eq!(
        host.ok("location.get", json!({"locationId":location_id}))["location"],
        location
    );
    assert_eq!(host.ok("map.get", json!({"mapId":source}))["map"], map);
    rev = revision(&host.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(host.ok("presentation.live", json!({})), held);
    let status = host.ok("presentation.status", json!({}));
    for frame in [&status["live"], &status["next"]] {
        let text = frame.to_string();
        for canary in [
            "PRIVATE_NEW_LOCATION",
            "PRIVATE_NEW_PIN",
            location_id.as_str().unwrap(),
            pin_id.as_str().unwrap(),
        ] {
            assert!(!text.contains(canary), "Player frame leaked {canary}");
        }
    }
    assert_eq!(
        host.ok(
            "campaign.saveCopy",
            json!({"path":copy,"expectedRevision":rev})
        )["databaseVersion"],
        30
    );
    host.close();

    for package in [path, copy] {
        let mut fresh = Client::new();
        let loaded = fresh.ok(
            "campaign.open",
            json!({"path":package,"expectedRevision":0}),
        );
        assert_eq!(
            fresh.ok("location.get", json!({"locationId":location_id}))["location"],
            location
        );
        assert_eq!(fresh.ok("map.get", json!({"mapId":source}))["map"], map);
        assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
        assert_eq!(
            fresh.ok("history.status", json!({}))["history"]["canUndo"],
            false
        );
        // Removing a placed pin is a separate intentional map edit, not
        // deletion of the source location dossier.
        let mut without = map.clone();
        without["pins"] = original_map["pins"].clone();
        fresh.ok(
            "map.update",
            json!({"map":without,"expectedRevision":revision(&loaded)}),
        );
        assert_eq!(
            fresh.ok("location.get", json!({"locationId":location_id}))["location"],
            location
        );
        fresh.close();
    }
}

#[test]
fn generic_relationships_require_exact_active_new_targets_and_preserve_legacy_history() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("generic-v24-links.campaign");
    let mut host = Client::new();
    let mut rev = revision(&host.ok(
        "campaign.new",
        json!({"name":"Historical edges","expectedRevision":0}),
    ));
    let mut npcs = Vec::new();
    for name in ["Source NPC", "Target NPC", "Archive NPC", "Fresh NPC"] {
        let r = host.ok("npc.create", json!({"name":name,"expectedRevision":rev}));
        rev = revision(&r);
        npcs.push(r["npc"]["id"].clone());
    }
    let mut locations = Vec::new();
    for name in [
        "Source place",
        "Plain place",
        "Padded place",
        "Archive place",
    ] {
        let r = host.ok(
            "location.create",
            json!({"name":name,"expectedRevision":rev}),
        );
        rev = revision(&r);
        locations.push(r["location"]["id"].clone());
    }
    let mut factions = Vec::new();
    for name in ["Target faction", "Archive faction"] {
        let r = host.ok(
            "faction.create",
            json!({"name":name,"expectedRevision":rev}),
        );
        rev = revision(&r);
        factions.push(r["faction"]["id"].clone());
    }
    let r = host.ok(
        "thread.create",
        json!({"title":"Source thread","expectedRevision":rev}),
    );
    rev = revision(&r);
    let thread_id = r["thread"]["id"].clone();
    let saved = host.ok("campaign.save", json!({"path":path,"expectedRevision":rev}));
    let campaign = &saved["campaign"];
    let mut npc = campaign["npcs"][0]["presentation"].clone();
    let mut location = campaign["locations"][0].clone();
    let mut thread = campaign["threads"][0].clone();
    let target_npc = json!({"targetId":npcs[1],"label":"  Private NPC link  "});
    let missing_npc = json!({"targetId":" old npc ","label":"\t Historical missing NPC \n"});
    let target_faction = json!({"targetId":factions[0],"label":"  Private faction link  "});
    let missing_faction =
        json!({"targetId":" old faction ","label":"\t Historical missing faction \n"});
    let plain = json!({"targetId":"same","label":"  Plain place relationship  "});
    let padded = json!({"targetId":" same ","label":"\t Padded place relationship \n"});
    let missing_location = json!({"targetId":" old place ","label":"  Historical missing place  "});
    npc["relationships"] = json!([target_npc, missing_npc]);
    npc["locations"] = json!([plain, padded, missing_location]);
    location["associatedNpcs"] = json!([target_npc, missing_npc]);
    location["associatedFactions"] = json!([target_faction, missing_faction]);
    thread["people"] = json!([target_npc, missing_npc]);
    thread["locations"] = json!([plain, padded, missing_location]);
    thread["factions"] = json!([target_faction, missing_faction]);
    let mut plain_location = campaign["locations"][1].clone();
    plain_location["id"] = json!("same");
    let mut padded_location = campaign["locations"][2].clone();
    padded_location["id"] = json!(" same ");
    host.close();
    // Actual old v24 package: directional fields may already contain missing
    // historical targets; exact same-kind IDs with different surrounding bytes
    // must remain distinct. Raw fixture injection is confined to temp storage.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let database = turso::Builder::new_local(path.join("campaign.sqlite").to_str().unwrap())
            .build()
            .await
            .unwrap();
        let connection = database.connect().unwrap();
        for (old_id, new_id, record) in [
            (&locations[1], "same", &plain_location),
            (&locations[2], " same ", &padded_location),
        ] {
            connection
                .execute(
                    "UPDATE location SET id=?1,record_json=?2 WHERE id=?3",
                    turso::params![
                        new_id.to_owned(),
                        record.to_string(),
                        old_id.as_str().unwrap().to_owned()
                    ],
                )
                .await
                .unwrap();
        }
        connection
            .execute(
                "UPDATE npc_presentation SET presentation_json=?1 WHERE npc_id=?2",
                turso::params![npc.to_string(), npcs[0].as_str().unwrap().to_owned()],
            )
            .await
            .unwrap();
        connection
            .execute(
                "UPDATE location SET record_json=?1 WHERE id=?2",
                turso::params![
                    location.to_string(),
                    locations[0].as_str().unwrap().to_owned()
                ],
            )
            .await
            .unwrap();
        connection
            .execute(
                "UPDATE story_thread SET record_json=?1 WHERE id=?2",
                turso::params![thread.to_string(), thread_id.as_str().unwrap().to_owned()],
            )
            .await
            .unwrap();
        connection
            .execute("PRAGMA user_version=24", ())
            .await
            .unwrap();
    });

    fn owner(host: &mut Client, kind: &str, id: &Value) -> Value {
        match kind {
            "npc" => host.ok("npc.get", json!({"npcId":id}))["npc"].clone(),
            "location" => host.ok("location.get", json!({"locationId":id}))["location"].clone(),
            "thread" => host.ok("thread.get", json!({"threadId":id}))["thread"].clone(),
            _ => unreachable!(),
        }
    }
    fn edit(kind: &str, raw: &Value, rev: u64) -> (&'static str, Value) {
        match kind {
            "npc" => (
                "npc.update",
                json!({"npcId":raw["id"],"presentation":raw["presentation"],"expectedRevision":rev}),
            ),
            "location" => (
                "location.update",
                json!({"location":raw,"expectedRevision":rev}),
            ),
            "thread" => (
                "thread.update",
                json!({"thread":raw,"expectedRevision":rev}),
            ),
            _ => unreachable!(),
        }
    }
    fn links<'a>(raw: &'a mut Value, kind: &str, field: &str) -> &'a mut Vec<Value> {
        let field = if kind == "npc" {
            &mut raw["presentation"][field]
        } else {
            &mut raw[field]
        };
        field.as_array_mut().unwrap()
    }
    let mut host = Client::new();
    rev = revision(&host.ok("campaign.open", json!({"path":path,"expectedRevision":0})));
    assert_eq!(owner(&mut host, "npc", &npcs[0])["presentation"], npc);
    assert_eq!(owner(&mut host, "location", &locations[0]), location);
    assert_eq!(owner(&mut host, "thread", &thread_id), thread);
    let outgoing = host.ok(
        "record.references",
        json!({"kind":"npc","sourceId":npcs[0]}),
    );
    let edges = outgoing["edges"].as_array().unwrap();
    assert!(edges
        .iter()
        .any(|e| e["target"]["id"] == " old npc " && e["target"]["available"] == false));
    assert!(edges
        .iter()
        .any(|e| e["target"]["id"] == "same" && e["target"]["name"] == "Plain place"));
    assert!(edges
        .iter()
        .any(|e| e["target"]["id"] == " same " && e["target"]["name"] == "Padded place"));
    for exact in ["same", " same "] {
        assert_eq!(
            host.ok(
                "record.backlinks",
                json!({"kind":"location","targetId":exact})
            )["total"],
            2
        );
    }
    assert_eq!(
        host.ok(
            "record.backlinks",
            json!({"kind":"location","targetId":"same "})
        )["total"],
        0
    );
    assert_eq!(
        host.ok(
            "record.references",
            json!({"kind":"npc","sourceId":npcs[1]})
        )["total"],
        0
    );
    presenter_stage(&mut host, json!({"kind":"npc","npcId":npcs[0]}));
    presenter_action(&mut host, "presentation.play");
    presenter_action(&mut host, "presentation.pause");
    let held = host.ok("presentation.live", json!({}));
    // New exact active identity works even when the bare spelling is another
    // existing record; labels are not normalized.
    let mut fresh_npc = owner(&mut host, "npc", &npcs[3]);
    fresh_npc["presentation"]["locations"] = json!([plain, padded]);
    let (method, params) = edit("npc", &fresh_npc, rev);
    let created = host.ok(method, params);
    rev = revision(&created);
    assert_eq!(
        created["npc"]["presentation"]["locations"],
        json!([plain, padded])
    );

    for (kind, id) in [
        ("npc", &npcs[2]),
        ("location", &locations[3]),
        ("faction", &factions[1]),
    ] {
        rev = revision(&host.ok(
            "record.archive",
            json!({"target":{"kind":kind,"id":id},"expectedRevision":rev}),
        ));
    }
    let before = host.ok("campaign.inspect", json!({}));
    let history = host.ok("history.status", json!({}));
    let workspace = host.ok("workspace.status", json!({}));
    let journal = host.ok("state.subscribe", json!({}));
    // Exercise all seven generic directional arrays, not canonical NPC faction
    // membership or other separately authored relationships.
    for (kind, id, field, archive_id, active_id) in [
        ("npc", &npcs[0], "relationships", &npcs[2], &npcs[1]),
        ("npc", &npcs[0], "locations", &locations[3], &locations[3]),
        (
            "location",
            &locations[0],
            "associatedNpcs",
            &npcs[2],
            &npcs[1],
        ),
        (
            "location",
            &locations[0],
            "associatedFactions",
            &factions[1],
            &factions[0],
        ),
        ("thread", &thread_id, "people", &npcs[2], &npcs[1]),
        (
            "thread",
            &thread_id,
            "locations",
            &locations[3],
            &locations[3],
        ),
        ("thread", &thread_id, "factions", &factions[1], &factions[0]),
    ] {
        let raw = owner(&mut host, kind, id);
        for (new_id, code) in [
            (json!("new missing target"), "not_found"),
            (
                json!(format!(" {} ", active_id.as_str().unwrap())),
                "not_found",
            ),
            (archive_id.clone(), "archived_record"),
            (json!(" \t "), "validation"),
        ] {
            let mut changed = raw.clone();
            links(&mut changed, kind, field)
                .push(json!({"targetId":new_id,"label":"new rejected"}));
            let (method, params) = edit(kind, &changed, rev);
            assert_eq!(
                error_code(&host.request(method, params)),
                code,
                "{kind}.{field}"
            );
        }
        let mut duplicate = raw;
        links(&mut duplicate, kind, field).extend([
            json!({"targetId":"same unavailable","label":"one"}),
            json!({"targetId":"same unavailable","label":"two"}),
        ]);
        let (method, params) = edit(kind, &duplicate, rev);
        assert_eq!(error_code(&host.request(method, params)), "validation");
    }
    assert_eq!(host.ok("campaign.inspect", json!({})), before);
    assert_eq!(host.ok("history.status", json!({})), history);
    assert_eq!(host.ok("workspace.status", json!({})), workspace);
    assert_eq!(host.ok("state.subscribe", json!({})), journal);
    // Existing targets become archived without destroying outgoing history.
    for (kind, id) in [
        ("npc", &npcs[1]),
        ("location", &json!(" same ")),
        ("faction", &factions[0]),
    ] {
        rev = revision(&host.ok(
            "record.archive",
            json!({"target":{"kind":kind,"id":id},"expectedRevision":rev}),
        ));
    }
    let mut expected = Vec::new();
    for (kind, id, fields) in [
        ("npc", &npcs[0], &["relationships", "locations"][..]),
        (
            "location",
            &locations[0],
            &["associatedNpcs", "associatedFactions"][..],
        ),
        (
            "thread",
            &thread_id,
            &["people", "locations", "factions"][..],
        ),
    ] {
        let mut raw = owner(&mut host, kind, id);
        for field in fields {
            let list = links(&mut raw, kind, field);
            // Relabel both retained historical and currently archived edges;
            // don't normalize any target spelling, and don't recreate targets.
            list.last_mut().unwrap()["label"] = json!("  Retained missing relabel \t");
            let archived_index = if *field == "locations" { 1 } else { 0 };
            list[archived_index]["label"] = json!("  Retained archived relabel  ");
        }
        let (method, params) = edit(kind, &raw, rev);
        let accepted = host.ok(method, params);
        rev = revision(&accepted);
        assert_eq!(accepted[kind], raw);
        expected.push((kind, id.clone(), raw));
    }
    // Explicit removal is permitted. Undo restores exact historical identity,
    // while a new attempt after removal cannot create a missing association.
    let mut removed = expected[0].2.clone();
    links(&mut removed, "npc", "relationships").pop();
    let (method, params) = edit("npc", &removed, rev);
    rev = revision(&host.ok(method, params));
    let (method, params) = edit("npc", &expected[0].2, rev);
    assert_eq!(error_code(&host.request(method, params)), "not_found");
    rev = revision(&host.ok("history.undo", json!({"expectedRevision":rev})));
    assert_eq!(owner(&mut host, "npc", &npcs[0]), expected[0].2);
    rev = revision(&host.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(host.ok("presentation.live", json!({})), held);
    let status = host.ok("presentation.status", json!({}));
    assert_eq!(status["live"], held);
    assert_eq!(status["next"], held);
    let public = held.to_string();
    for canary in [
        "Retained missing",
        "Retained archived",
        " old npc ",
        " same ",
    ] {
        assert!(!public.contains(canary));
    }
    presenter_action(&mut host, "presentation.stop");
    assert_eq!(host.ok("campaign.inspect", json!({}))["revision"], rev);
    host.close();
    let mut fresh = Client::new();
    fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    for (kind, id, raw) in expected {
        assert_eq!(owner(&mut fresh, kind, &id), raw);
    }
    assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
    fresh.close();
}

#[test]
fn explicitly_revealed_player_links_are_saved_exact_and_never_resurrected() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("player-links.campaign");
    let copy = temp.path().join("player-links-copy.campaign");
    let mut host = Client::new();
    let (mut rev, map_id, destination, _, _) = map_fog_fixture(&mut host);
    let map = host.ok("map.get", json!({"mapId":map_id}))["map"].clone();
    let location = map["pins"][0]["locationId"].clone();
    let mut attached = map.clone();
    attached["locationIds"] = json!([location]);
    rev = revision(&host.ok("map.update", json!({"map":attached,"expectedRevision":rev})));
    let f = host.ok(
        "faction.create",
        json!({"name":"Harbor","expectedRevision":rev}),
    );
    rev = revision(&f);
    let faction = f["faction"]["id"].clone();
    let p = host.ok(
        "faction.create",
        json!({"name":"Guild","expectedRevision":rev}),
    );
    rev = revision(&p);
    let parent = p["faction"]["id"].clone();
    let n = host.ok("npc.create", json!({"name":"Scout","expectedRevision":rev}));
    rev = revision(&n);
    let npc = n["npc"]["id"].clone();
    let mut dossier = n["npc"]["presentation"].clone();
    dossier["factions"] = json!([{"targetId":faction,"label":" Member "}]);
    rev = revision(&host.ok(
        "npc.update",
        json!({"npcId":npc,"presentation":dossier,"expectedRevision":rev}),
    ));
    let structure = json!({"parentId":parent,"allies":[{"targetId":parent,"label":"PRIVATE_ALLY_LABEL"}],"rivals":[]});
    rev = revision(&host.ok(
        "faction.structure.set",
        json!({"factionId":faction,"structure":structure,"expectedRevision":rev}),
    ));
    let parent_link = json!({"kind":"factionParent","childId":faction,"parentId":parent});
    let member = json!({"kind":"factionMember","npcId":npc,"factionId":faction});
    let ally = json!({"kind":"factionAlly","sourceId":faction,"targetId":parent});
    let map_of = json!({"kind":"mapOf","locationId":location,"mapId":map_id});
    let appears =
        json!({"kind":"appearsOn","locationId":location,"mapId":map_id,"pinId":"PRIVATE_PIN_LEFT"});
    let set = |host: &mut Client, rev: &mut u64, link: &Value, revealed| {
        *rev = revision(&host.ok(
            "playerLink.set",
            json!({"link":link,"revealed":revealed,"expectedRevision":*rev}),
        ));
    };
    assert_eq!(host.ok("playerLink.list", json!({}))["links"], json!([]));
    assert_rejected(
        &mut host,
        "playerLink.set",
        json!({"link":parent_link,"revealed":true,"expectedRevision":rev}),
        "validation",
    );
    for (kind, id) in [
        ("faction", &faction),
        ("faction", &parent),
        ("npc", &npc),
        ("location", &location),
    ] {
        rev = revision(&host.ok(
            "knowledge.set",
            json!({"target":{"kind":kind,"id":id},"state":"known","expectedRevision":rev}),
        ));
    }
    assert_rejected(
        &mut host,
        "playerLink.set",
        json!({"link":map_of,"revealed":true,"expectedRevision":rev}),
        "validation",
    );
    edit_fixture_map(
        &mut host,
        "map.visibility.setTitle",
        &map_id,
        &mut rev,
        json!({"publicTitle":"Passage"}),
    );
    assert_rejected(
        &mut host,
        "playerLink.set",
        json!({"link":appears,"revealed":true,"expectedRevision":rev}),
        "validation",
    );
    edit_fixture_map(
        &mut host,
        "map.visibility.set",
        &map_id,
        &mut rev,
        json!({"target":{"kind":"pin","pinId":"PRIVATE_PIN_LEFT"},"visible":true,"publicLabel":"PRIVATE_PIN_LABEL"}),
    );
    assert_rejected(
        &mut host,
        "playerLink.set",
        json!({"link":appears,"revealed":true,"expectedRevision":rev}),
        "validation",
    );
    edit_fixture_map(
        &mut host,
        "map.fog.paint",
        &map_id,
        &mut rev,
        json!({"mode":"reveal","rects":[{"min":{"x":0.0,"y":0.0},"max":{"x":0.5,"y":0.5}}]}),
    );
    for link in [&parent_link, &member, &map_of, &appears] {
        set(&mut host, &mut rev, link, true);
    }
    let bad_composite = json!({"kind":"appearsOn","locationId":location,"mapId":destination,"pinId":"PRIVATE_PIN_LEFT"});
    assert_rejected(
        &mut host,
        "playerLink.set",
        json!({"link":bad_composite,"revealed":true,"expectedRevision":rev}),
        "validation",
    );
    assert!(host
        .ok("presentation.faction", json!({"factionId":faction}))
        .get("links")
        .is_none());
    rev = revision(&host.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    let selected = json!({"kind":"faction","factionId":faction});
    let outgoing = json!([{"kind":"parent","name":"Guild"},{"kind":"member","name":"Scout"}]);
    let incoming = json!([{"kind":"child","name":"Harbor"}]);
    assert_eq!(
        host.ok("presentation.faction", json!({"factionId":faction}))["links"],
        outgoing
    );
    assert_eq!(
        host.ok("presentation.faction", json!({"factionId":parent}))["links"],
        incoming
    );
    let map_links =
        json!([{"kind":"mapOf","name":"Passage"},{"kind":"appearsOn","name":"Passage"}]);
    assert_eq!(
        host.ok("presentation.location", json!({"locationId":location}))["links"],
        map_links
    );
    presenter_stage(&mut host, selected.clone());
    presenter_action(&mut host, "presentation.play");
    let held = host.ok("presentation.live", json!({}));
    assert_eq!(held["links"], outgoing);
    let serialized = held.to_string();
    for private in [
        "PRIVATE_ALLY_LABEL",
        "PRIVATE_PIN_LABEL",
        "targetId",
        "npcId",
        "factionId",
        "role",
    ] {
        assert!(!serialized.contains(private));
    }
    presenter_action(&mut host, "presentation.pause");
    set(&mut host, &mut rev, &ally, true);
    rev = revision(&host.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(host.ok("presentation.live", json!({})), held);
    assert_eq!(
        presenter_action(&mut host, "presentation.discard")["next"],
        held
    );
    assert_eq!(
        presenter_action(&mut host, "presentation.resume")["live"],
        held
    );
    presenter_action(&mut host, "presentation.pause");

    set(&mut host, &mut rev, &parent_link, false);
    assert_eq!(host.ok("presentation.live", json!({})), held);
    rev = revision(&host.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(host.ok("presentation.live", json!({})), held);
    let discarded = presenter_action(&mut host, "presentation.discard");
    assert_eq!(
        discarded["next"]["links"],
        json!([{"kind":"member","name":"Scout"}])
    );
    // A freshly reauthorized edge may appear in deliberate Next refresh,
    // but a historical held/discarded edge stays revoked.
    set(&mut host, &mut rev, &parent_link, true);
    rev = revision(&host.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(host.ok("presentation.live", json!({})), held);
    assert_eq!(
        presenter_action(&mut host, "presentation.discard")["next"]["links"],
        json!([{"kind":"member","name":"Scout"}])
    );
    set(&mut host, &mut rev, &parent_link, false);
    rev = revision(&host.ok("campaign.save", json!({"expectedRevision":rev})));
    // A later semantic membership removal prunes the approval in the same
    // undo entry, including the old generic dossier edit path.
    dossier["factions"] = json!([]);
    rev = revision(&host.ok(
        "npc.update",
        json!({"npcId":npc,"presentation":dossier,"expectedRevision":rev}),
    ));
    assert!(!host.ok("playerLink.list", json!({}))["links"]
        .as_array()
        .unwrap()
        .contains(&member));
    rev = revision(&host.ok("npc.undo", json!({"npcId":npc,"expectedRevision":rev})));
    assert!(host.ok("playerLink.list", json!({}))["links"]
        .as_array()
        .unwrap()
        .contains(&member));
    rev = revision(&host.ok("npc.redo", json!({"npcId":npc,"expectedRevision":rev})));
    dossier["factions"] = json!([{"targetId":faction,"label":" Member "}]);
    rev = revision(&host.ok(
        "npc.update",
        json!({"npcId":npc,"presentation":dossier,"expectedRevision":rev}),
    ));
    assert!(!host.ok("playerLink.list", json!({}))["links"]
        .as_array()
        .unwrap()
        .contains(&member));
    rev = revision(&host.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(host.ok("presentation.live", json!({})), held);
    let resumed = presenter_action(&mut host, "presentation.resume");
    assert_eq!(
        resumed["live"]["links"],
        json!([{"kind":"ally","name":"Guild"}])
    );
    let selected_location = json!({"kind":"location","locationId":location});
    presenter_stage(&mut host, selected_location.clone());
    let map_held = host.ok("presentation.live", json!({}));
    assert_eq!(map_held["links"], map_links);
    presenter_action(&mut host, "presentation.pause");
    edit_fixture_map(
        &mut host,
        "map.fog.paint",
        &map_id,
        &mut rev,
        json!({"mode":"conceal","rects":[{"min":{"x":0.0,"y":0.0},"max":{"x":0.5,"y":0.5}}]}),
    );
    rev = revision(&host.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(host.ok("presentation.live", json!({})), map_held);
    assert!(host.ok("playerLink.list", json!({}))["links"]
        .as_array()
        .unwrap()
        .contains(&appears));
    presenter_action(&mut host, "presentation.stop");
    // Re-eligibility while stopped must not resurrect a revoked historical
    // frame. A deliberate Stage after restart can show the fresh edge.
    edit_fixture_map(
        &mut host,
        "map.fog.paint",
        &map_id,
        &mut rev,
        json!({"mode":"reveal","rects":[{"min":{"x":0.0,"y":0.0},"max":{"x":0.5,"y":0.5}}]}),
    );
    let recovery = temp.path().join("links.campaign-recovery.json");
    let draft = host.ok(
        "recovery.checkpoint",
        json!({"path":recovery,"expectedRevision":rev}),
    );
    let permissions = host.ok("playerLink.list", json!({}))["links"].clone();
    let mut fork = Client::new();
    fork.ok("recovery.restore",json!({"path":recovery,"expectedRevision":0,"expectedIntegritySha256":draft["integritySha256"]}));
    assert_eq!(fork.ok("playerLink.list", json!({}))["links"], permissions);
    assert_eq!(fork.ok("presentation.live", json!({})), Value::Null);
    assert!(fork
        .ok("presentation.location", json!({"locationId":location}))
        .get("links")
        .is_none());
    fork.close();
    rev = revision(&host.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(
        host.ok(
            "campaign.saveCopy",
            json!({"path":copy,"expectedRevision":rev})
        )["databaseVersion"],
        30
    );
    host.close();
    for package in [path, copy] {
        let mut reopened = Client::new();
        reopened.ok(
            "campaign.open",
            json!({"path":package,"expectedRevision":0}),
        );
        assert_eq!(reopened.ok("presentation.live", json!({})), Value::Null);
        presenter_action(&mut reopened, "presentation.play");
        let frame = reopened.ok("presentation.live", json!({}));
        assert_eq!(frame["links"], json!([{"kind":"mapOf","name":"Passage"}]));
        assert!(!frame.to_string().contains("PRIVATE_PIN"));
        presenter_stage(&mut reopened, selected_location.clone());
        let resumed = presenter_action(&mut reopened, "presentation.resume");
        assert_eq!(resumed["live"]["links"], map_links);
        reopened.close();
    }
}

#[test]
fn historical_thread_beat_identity_cannot_be_reused_by_generic_session_update() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("v25-historical-beat.campaign");
    let mut host = Client::new();
    let mut rev = revision(&host.ok(
        "campaign.new",
        json!({"name":"Exact historical beat","expectedRevision":0}),
    ));
    let historical_beat = json!({"id":" same ","title":"Historical title","status":"planned","notes":[{"type":"p","children":[{"text":"PRIVATE_BEAT_NOTES"}]}]});
    let retained_beat = json!({"id":"retained","title":"Current title","status":"planned","notes":[{"type":"p","children":[{"text":""}]}]});
    let first = host.ok(
        "session.create",
        json!({"title":"First","beats":[historical_beat,retained_beat],"expectedRevision":rev}),
    );
    rev = revision(&first);
    let sid = first["session"]["id"].clone();
    let other = host.ok(
        "session.create",
        json!({"title":"Second","expectedRevision":rev}),
    );
    rev = revision(&other);
    let other_sid = other["session"]["id"].clone();
    let thread = host.ok(
        "thread.create",
        json!({"title":"Origin","expectedRevision":rev}),
    );
    let tid = thread["thread"]["id"].clone();
    let target = json!({"kind":"thread","id":tid});
    let origin = json!({"kind":"beat","sessionId":sid,"beatId":" same "});
    let mut dossier = thread["thread"].clone();
    dossier["originRef"] = origin.clone();
    rev = revision(&host.ok(
        "thread.update",
        json!({"thread":dossier,"expectedRevision":revision(&thread)}),
    ));
    let query = json!({"threadId":tid});
    assert_eq!(
        host.ok("thread.origin.get", query.clone())["resolved"]["beatTitle"],
        "Historical title"
    );
    let mut removed = first["session"].clone();
    removed["beats"] = json!([retained_beat]);
    rev = revision(&host.ok(
        "session.update",
        json!({"session":removed,"expectedRevision":rev}),
    ));
    let removed = host.ok("session.get", json!({"sessionId":sid}))["session"].clone();
    let mut attempted = removed.clone();
    let replacement = json!({"id":" same ","title":"Different authored beat","status":"planned","notes":[{"type":"p","children":[{"text":""}]}]});
    attempted["beats"]
        .as_array_mut()
        .unwrap()
        .push(replacement.clone());
    let reject = |host: &mut Client, rev: u64, record: &Value| {
        let history = host.ok("history.status", json!({}));
        let workspace = host.ok("workspace.status", json!({}));
        let presenter = host.ok("presentation.status", json!({}));
        assert_rejected(
            host,
            "session.update",
            json!({"session":record,"expectedRevision":rev}),
            "validation",
        );
        assert_eq!(host.ok("history.status", json!({})), history);
        assert_eq!(host.ok("workspace.status", json!({})), workspace);
        assert_eq!(host.ok("presentation.status", json!({})), presenter);
    };
    reject(&mut host, rev, &attempted);
    assert_eq!(
        host.ok("thread.origin.get", query.clone())["resolved"]["beatAvailable"],
        false
    );
    // Undo and redo restore the exact previously accepted history; the
    // generic edit guard never acts as a tombstone against history replay.
    rev = revision(&host.ok("history.undo", json!({"expectedRevision":rev})));
    let restored = host.ok("thread.origin.get", query.clone());
    assert_eq!(restored["originRef"], origin);
    assert_eq!(restored["resolved"]["beatTitle"], "Historical title");
    rev = revision(&host.ok("history.redo", json!({"expectedRevision":rev})));
    rev = revision(&host.ok(
        "record.archive",
        json!({"target":target,"expectedRevision":rev}),
    ));
    reject(&mut host, rev, &attempted);
    let committed = host.ok("campaign.save", json!({"path":path,"expectedRevision":rev}));
    assert_eq!(committed["campaign"]["threads"][0]["originRef"], origin);
    host.close();
    // Authentic v25 package with retained legacy exact whitespace identity
    // and no v26 table, not a constructed working-copy-only mock.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let db = turso::Builder::new_local(path.join("campaign.sqlite").to_str().unwrap())
            .build()
            .await
            .unwrap();
        let connection = db.connect().unwrap();
        connection
            .execute("DROP TABLE player_link_reveals", ())
            .await
            .unwrap();
        connection
            .execute("PRAGMA user_version=25", ())
            .await
            .unwrap();
    });
    let mut host = Client::new();
    rev = revision(&host.ok("campaign.open", json!({"path":path,"expectedRevision":0})));
    assert_eq!(
        host.ok("thread.origin.get", query.clone())["originRef"],
        origin
    );
    assert_eq!(
        host.ok("thread.origin.get", query.clone())["resolved"]["beatAvailable"],
        false
    );
    reject(&mut host, rev, &attempted);
    // Same raw beat ID in another session is a distinct composite; adding it
    // does not reactivate the historical reference in the first session.
    let mut second = host.ok("session.get", json!({"sessionId":other_sid}))["session"].clone();
    second["beats"] = json!([replacement]);
    rev = revision(&host.ok(
        "session.update",
        json!({"session":second,"expectedRevision":rev}),
    ));
    // Unpadded ID in the original owner is also a distinct exact identity;
    // reorder/edit an existing beat without disturbing historical provenance.
    let mut first = host.ok("session.get", json!({"sessionId":sid}))["session"].clone();
    first["beats"][0]["title"] = json!("Edited current title");
    first["beats"].as_array_mut().unwrap().insert(
        0,
        json!({"id":"same","title":"Unpadded current beat","status":"planned","notes":[{"type":"p","children":[{"text":""}]}]}),
    );
    rev = revision(&host.ok(
        "session.update",
        json!({"session":first,"expectedRevision":rev}),
    ));
    let resolved = host.ok("thread.origin.get", query.clone());
    assert_eq!(resolved["originRef"], origin);
    assert_eq!(resolved["resolved"]["beatAvailable"], false);
    let mut first = host.ok("session.get", json!({"sessionId":sid}))["session"].clone();
    first["beats"]
        .as_array_mut()
        .unwrap()
        .push(historical_beat.clone());
    reject(&mut host, rev, &first);
    // Explicitly clearing the last retained origin permits ordinary new
    // authoring; the guard does not introduce permanent tombstones.
    rev = revision(&host.ok(
        "record.restore",
        json!({"target":target,"expectedRevision":rev}),
    ));
    let mut thread = host.ok("thread.get", query.clone())["thread"].clone();
    thread["originRef"] = Value::Null;
    rev = revision(&host.ok(
        "thread.update",
        json!({"thread":thread,"expectedRevision":rev}),
    ));
    rev = revision(&host.ok(
        "session.update",
        json!({"session":first,"expectedRevision":rev}),
    ));
    assert_eq!(
        host.ok("thread.origin.get", query.clone())["originRef"],
        Value::Null
    );
    host.ok("campaign.save", json!({"expectedRevision":rev}));
    host.close();
    let mut fresh = Client::new();
    fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(
        fresh.ok("thread.origin.get", query)["originRef"],
        Value::Null
    );
    assert_eq!(
        fresh.ok("session.get", json!({"sessionId":sid}))["session"]["beats"][2]["id"],
        " same "
    );
    fresh.close();
}

/// Bounded cross-feature acceptance journey using a real default CLI host,
/// not a second implementation of the focused contract tests.
#[test]
fn gm_session_atlas_player_links_workspace_and_recovery_integrate_in_one_campaign() {
    const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("integrated.campaign");
    let copy = folder.path().join("committed-copy.campaign");
    let recovery = folder.path().join("accepted-draft.campaign-recovery.json");
    let mut host = Client::new();
    let initial = host.ok("state.subscribe", json!({}));
    let epoch = initial["cursor"]["hostEpoch"].clone();
    let mut rev = revision(&host.ok(
        "campaign.new",
        json!({"name":"PRIVATE_CAMPAIGN","expectedRevision":0}),
    ));
    let parent = host.ok(
        "location.create",
        json!({"name":"Harbor district","expectedRevision":rev}),
    );
    rev = revision(&parent);
    let parent_id = parent["location"]["id"].clone();
    let faction = host.ok(
        "faction.create",
        json!({"name":"Wardens","expectedRevision":rev}),
    );
    rev = revision(&faction);
    let faction_id = faction["faction"]["id"].clone();
    let npc = host.ok("npc.create", json!({"name":"Scout","expectedRevision":rev}));
    rev = revision(&npc);
    let npc_id = npc["npc"]["id"].clone();
    rev=revision(&host.ok("faction.affiliation.set",json!({"npcId":npc_id,"factionId":faction_id,"affiliation":{"label":"Member","classification":{"kind":"member","role":"PRIVATE_MEMBER_ROLE"}},"expectedRevision":rev})));
    let map=host.ok("map.create",json!({"name":"PRIVATE_ATLAS_NAME","kind":"City","image":{"type":"img","url":PNG},"width":3,"height":2,"locationIds":[parent_id],"party":null,"expectedRevision":rev}));
    rev = revision(&map);
    let map_id = map["map"]["id"].clone();
    let compound=host.ok("map.pin.createWithLocation",json!({"mapId":map_id,"location":{"name":"Lantern quay","parentId":parent_id},"pin":{"point":{"x":0.25,"y":0.25},"label":"PRIVATE_PIN_LABEL","destinationMapId":null},"expectedRevision":rev}));
    rev = revision(&compound);
    let location_id = compound["location"]["id"].clone();
    let pin_id = compound["pin"]["id"].clone();
    assert_eq!(compound["location"]["partyKnowledge"], "unknown");
    assert_eq!(compound["map"]["party"], Value::Null);
    let place = json!({"kind":"pin","mapId":map_id,"pinId":pin_id});
    let session=host.ok("session.create",json!({"title":"Low tide meeting","beats":[{"id":"meeting","title":"Meet Scout","status":"planned","notes":[{"type":"p","children":[{"text":"PRIVATE_BEAT"}]}]}],"links":[{"kind":"npc","targetId":npc_id,"label":"PRIVATE_SESSION_LINK"},{"kind":"location","targetId":location_id,"label":"Meeting place"}],"expectedRevision":rev}));
    rev = revision(&session);
    let session_id = session["session"]["id"].clone();
    rev = revision(&host.ok(
        "session.beat.setPlace",
        json!({"sessionId":session_id,"beatId":"meeting","place":place,"expectedRevision":rev}),
    ));
    let visit = host.ok(
        "session.visit.record",
        json!({"sessionId":session_id,"place":place,"note":"PRIVATE_VISIT","expectedRevision":rev}),
    );
    rev = revision(&visit);
    let recorded = visit["session"].clone();
    assert_eq!(recorded["visits"][0]["locationId"], location_id);
    assert_eq!(
        host.ok(
            "knowledge.get",
            json!({"target":{"kind":"location","id":location_id}})
        )["state"],
        "unknown"
    );
    let thread = host.ok(
        "thread.create",
        json!({"title":"Missing ledger","expectedRevision":rev}),
    );
    let mut thread_record = thread["thread"].clone();
    let thread_id = thread_record["id"].clone();
    let origin = json!({"kind":"beat","sessionId":session_id,"beatId":"meeting"});
    thread_record["originRef"] = origin.clone();
    thread_record["playerReminder"] = json!("PRIVATE_THREAD_REMINDER");
    rev = revision(&host.ok(
        "thread.update",
        json!({"thread":thread_record,"expectedRevision":revision(&thread)}),
    ));
    let member = json!({"kind":"factionMember","npcId":npc_id,"factionId":faction_id});
    let appears =
        json!({"kind":"appearsOn","locationId":location_id,"mapId":map_id,"pinId":pin_id});
    assert_rejected(
        &mut host,
        "playerLink.set",
        json!({"link":member,"revealed":true,"expectedRevision":rev}),
        "validation",
    );
    for (kind, id) in [
        ("npc", &npc_id),
        ("faction", &faction_id),
        ("location", &location_id),
    ] {
        rev = revision(&host.ok(
            "knowledge.set",
            json!({"target":{"kind":kind,"id":id},"state":"known","expectedRevision":rev}),
        ));
    }
    edit_fixture_map(
        &mut host,
        "map.visibility.setTitle",
        &map_id,
        &mut rev,
        json!({"publicTitle":"Public harbor atlas"}),
    );
    edit_fixture_map(
        &mut host,
        "map.fog.paint",
        &map_id,
        &mut rev,
        json!({"mode":"reveal","rects":[{"min":{"x":0.0,"y":0.0},"max":{"x":1.0,"y":1.0}}]}),
    );
    edit_fixture_map(
        &mut host,
        "map.visibility.set",
        &map_id,
        &mut rev,
        json!({"target":{"kind":"pin","pinId":pin_id},"visible":true,"publicLabel":"Public meeting"}),
    );
    for link in [&member, &appears] {
        rev = revision(&host.ok(
            "playerLink.set",
            json!({"link":link,"revealed":true,"expectedRevision":rev}),
        ));
    }
    assert!(host
        .ok("presentation.faction", json!({"factionId":faction_id}))
        .get("links")
        .is_none());
    assert!(host
        .ok("presentation.location", json!({"locationId":location_id}))
        .get("links")
        .is_none());
    let gm_session = json!({"kind":"record","recordKind":"session","recordId":session_id});
    let gm_location = json!({"kind":"record","recordKind":"location","recordId":location_id});
    workspace_action(&mut host, json!({"kind":"open","destination":gm_session}));
    workspace_action(&mut host, json!({"kind":"open","destination":gm_location}));
    rev = revision(&host.ok("campaign.save", json!({"path":path,"expectedRevision":rev})));
    let gm = host.ok("workspace.status", json!({}));
    let select_faction = json!({"kind":"faction","factionId":faction_id});
    let select_location = json!({"kind":"location","locationId":location_id});
    let faction_view =
        presenter_tabs_action(&mut host, json!({"kind":"open","selection":select_faction}));
    assert_eq!(
        faction_view["next"]["links"],
        json!([{"kind":"member","name":"Scout"}])
    );
    presenter_action(&mut host, "presentation.play");
    presenter_action(&mut host, "presentation.pause");
    let held_faction = host.ok("presentation.live", json!({}));
    let location_view = presenter_tabs_action(
        &mut host,
        json!({"kind":"open","selection":select_location}),
    );
    assert_eq!(
        location_view["next"]["links"],
        json!([{"kind":"appearsOn","name":"Public harbor atlas"}])
    );
    assert_eq!(
        presenter_tabs_action(&mut host, json!({"kind":"navigate","direction":"back"}))
            ["nextSelection"],
        select_faction
    );
    assert_eq!(
        presenter_tabs_action(&mut host, json!({"kind":"navigate","direction":"forward"}))
            ["nextSelection"],
        select_location
    );
    assert_eq!(host.ok("workspace.status", json!({})), gm);
    let gm_back = workspace_action(&mut host, json!({"kind":"navigate","direction":"back"}));
    assert_eq!(active_workspace_tab(&gm_back)["destination"], gm_session);
    assert_eq!(host.ok("presentation.live", json!({})), held_faction);
    let expected_gm = host.ok("workspace.status", json!({}));

    // Archive a linked NPC without removing the historical GM relationship
    // or mutating the session. The held public bytes stay exact until a new
    // exposure; Discard must filter stale member evidence.
    rev = revision(&host.ok(
        "record.archive",
        json!({"target":{"kind":"npc","id":npc_id},"expectedRevision":rev}),
    ));
    assert_eq!(
        host.ok("session.get", json!({"sessionId":session_id}))["session"],
        recorded
    );
    let historical = host.ok("record.backlinks", json!({"kind":"npc","targetId":npc_id}));
    assert_eq!(historical["record"]["archived"], true);
    assert!(historical["edges"]
        .as_array()
        .unwrap()
        .iter()
        .any(|edge| edge["source"]["id"] == session_id));
    assert!(host.ok("playerLink.list", json!({}))["links"]
        .as_array()
        .unwrap()
        .contains(&member));
    rev = revision(&host.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(host.ok("presentation.live", json!({})), held_faction);
    assert!(presenter_action(&mut host, "presentation.discard")["next"]
        .get("links")
        .is_none());
    assert!(presenter_action(&mut host, "presentation.resume")["live"]
        .get("links")
        .is_none());

    presenter_tabs_action(
        &mut host,
        json!({"kind":"open","selection":select_location}),
    );
    presenter_action(&mut host, "presentation.pause");
    let held_location = host.ok("presentation.live", json!({}));
    assert_eq!(
        held_location["links"],
        json!([{"kind":"appearsOn","name":"Public harbor atlas"}])
    );
    rev = revision(&host.ok(
        "playerLink.set",
        json!({"link":appears,"revealed":false,"expectedRevision":rev}),
    ));
    rev = revision(&host.ok("campaign.save", json!({"expectedRevision":rev})));
    assert_eq!(host.ok("presentation.live", json!({})), held_location);
    let resumed = presenter_action(&mut host, "presentation.resume");
    assert!(resumed["live"].get("links").is_none());
    assert_eq!(host.ok("workspace.status", json!({})), expected_gm);
    for frame in [&held_faction, &held_location, &resumed["live"]] {
        let wire = frame.to_string();
        for private in [
            "PRIVATE_",
            "targetId",
            "pinId",
            "npcId",
            "role",
            "mapId",
            "linkEvidence",
        ] {
            assert!(
                !wire.contains(private),
                "public frame exposed {private}: {wire}"
            );
        }
    }
    presenter_action(&mut host, "presentation.stop");
    let committed = host.ok("campaign.inspect", json!({}))["campaign"].clone();
    assert_eq!(committed["sessions"][0], recorded);
    let nav = host.ok("presentation.tabs.navigation", json!({}));
    let staged = host.ok("presentation.status", json!({}));
    let saved_cursor = host.ok("state.subscribe", json!({}));
    // Dirty accepted capture is recoverable but must not enter committed copy.
    rev = revision(&host.ok(
        "session.capture",
        json!({"sessionId":session_id,"text":"PRIVATE_UNSAVED_CAPTURE","expectedRevision":rev}),
    ));
    let dirty = host.ok("campaign.inspect", json!({}));
    assert!(dirty["dirty"].as_bool().unwrap());
    let cursor_before_copy = host.ok("state.subscribe", json!({}));
    assert_eq!(
        cursor_before_copy["cursor"]["sequence"].as_u64().unwrap(),
        saved_cursor["cursor"]["sequence"].as_u64().unwrap() + 1
    );
    assert_eq!(
        host.ok(
            "campaign.saveCopy",
            json!({"path":copy,"expectedRevision":rev})
        )["databaseVersion"],
        30
    );
    let checkpoint = host.ok(
        "recovery.checkpoint",
        json!({"path":recovery,"expectedRevision":rev}),
    );
    assert_eq!(host.ok("campaign.inspect", json!({})), dirty);
    let final_cursor = host.ok("state.subscribe", json!({}));
    assert_eq!(cursor_before_copy, final_cursor);
    let events = host.ok(
        "state.events",
        json!({"hostEpoch":epoch,"afterSequence":initial["cursor"]["sequence"],"limit":128}),
    );
    assert_eq!(events["resnapshotRequired"], false);
    assert_eq!(events["nextCursor"], final_cursor["cursor"]);
    assert_eq!(
        events["events"].as_array().unwrap().last().unwrap()["state"],
        final_cursor["state"]
    );
    for (index, event) in events["events"].as_array().unwrap().iter().enumerate() {
        assert_eq!(
            event["sequence"],
            initial["cursor"]["sequence"].as_u64().unwrap() + index as u64 + 1
        );
    }
    assert!(!events.to_string().contains("PRIVATE_"));
    assert!(!events.to_string().contains(session_id.as_str().unwrap()));
    host.close();

    let mut fork = Client::new();
    let detached=fork.ok("recovery.restore",json!({"path":recovery,"expectedRevision":0,"expectedIntegritySha256":checkpoint["integritySha256"]}));
    assert_ne!(detached["campaign"]["id"], committed["id"]);
    assert!(detached["path"].is_null() && detached["dirty"] == true);
    assert_eq!(
        detached["campaign"]["sessions"],
        dirty["campaign"]["sessions"]
    );
    assert_eq!(
        detached["campaign"]["playerLinkReveals"],
        committed["playerLinkReveals"]
    );
    assert_eq!(
        fork.ok("workspace.status", json!({}))["state"],
        expected_gm["state"]
    );
    assert_eq!(fork.ok("presentation.live", json!({})), Value::Null);
    fork.close();

    for package in [path, copy] {
        let mut fresh = Client::new();
        let opened = fresh.ok(
            "campaign.open",
            json!({"path":package,"expectedRevision":0}),
        );
        assert_eq!(opened["campaign"], committed);
        assert_eq!(
            fresh.ok("workspace.status", json!({}))["state"],
            expected_gm["state"]
        );
        assert_eq!(
            fresh.ok("thread.origin.get", json!({"threadId":thread_id}))["originRef"],
            origin
        );
        let state = fresh.ok("presentation.status", json!({}));
        assert_eq!(state["nextSelection"], staged["nextSelection"]);
        let fresh_nav = fresh.ok("presentation.tabs.navigation", json!({}));
        for key in ["historyIndex", "visitCount", "recentlyClosed"] {
            assert_eq!(fresh_nav[key], nav[key]);
        }
        assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
        let played = presenter_action(&mut fresh, "presentation.play");
        assert!(played["live"].get("links").is_none());
        assert_eq!(fresh.ok("state.events",json!({"hostEpoch":epoch,"afterSequence":final_cursor["cursor"]["sequence"],"limit":1}))["resnapshotRequired"],true);
        fresh.close();
    }
}

#[test]
fn presenter_sidebar_is_private_independent_workspace_checkpoint_and_v26_compatible() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("private-sidebar.campaign");
    let mut host = Client::new();
    let new = host.ok(
        "campaign.new",
        json!({"name":"PRIVATE_SIDEBAR_CAMPAIGN","expectedRevision":0}),
    );
    let npc = host.ok(
        "npc.create",
        json!({"name":"Public guide","expectedRevision":revision(&new)}),
    );
    let npc_id = npc["npc"]["id"].clone();
    let gm = workspace_action(
        &mut host,
        json!({"kind":"setSidebar","open":false,"width":290.5}),
    );
    assert!(gm["state"].get("presenterSidebar").is_none());
    let gm = workspace_action(&mut host, json!({"kind":"saveLayout"}));
    let saved = host.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&npc)}),
    );
    let committed = saved["campaign"].clone();
    host.close();
    // Exactly historical native state (no new optional field), with v26 DB marker.
    let db_path = path.join("campaign.sqlite");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let database = turso::Builder::new_local(db_path.to_str().unwrap())
            .build()
            .await
            .unwrap();
        let connection = database.connect().unwrap();
        connection
            .execute("PRAGMA user_version = 26", ())
            .await
            .unwrap();
    });
    let db_version = || {
        runtime.block_on(async {
            let database = turso::Builder::new_local(db_path.to_str().unwrap())
                .build()
                .await
                .unwrap();
            let connection = database.connect().unwrap();
            let mut rows = connection.query("PRAGMA user_version", ()).await.unwrap();
            rows.next().await.unwrap().unwrap().get::<i64>(0).unwrap()
        })
    };
    let mut host = Client::new();
    let reopened = host.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(reopened["campaign"], committed);
    let original = host.ok("workspace.status", json!({}));
    assert_eq!(original["state"], gm["state"]);
    assert!(original["state"].get("presenterSidebar").is_none());
    let before = host.ok("state.subscribe", json!({}));
    assert_eq!(
        workspace_action(
            &mut host,
            json!({"kind":"setPresenterSidebar","open":true,"width":256})
        ),
        original
    );
    assert_eq!(host.ok("state.subscribe", json!({})), before);
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let untouched = folder.path().join("untouched-v26.campaign");
        assert_eq!(
            host.ok(
                "campaign.saveCopy",
                json!({"path":untouched,"expectedRevision":revision(&reopened)})
            )["databaseVersion"],
            26
        );
        let mut copied = Client::new();
        copied.ok(
            "campaign.open",
            json!({"path":untouched,"expectedRevision":0}),
        );
        assert_eq!(
            copied.ok("workspace.status", json!({}))["state"],
            original["state"]
        );
        copied.close();
    }
    host.close();
    assert_eq!(db_version(), 26);
    let mut host = Client::new();
    let reopened = host.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    let original = host.ok("workspace.status", json!({}));
    let changed = workspace_action(
        &mut host,
        json!({"kind":"setPresenterSidebar","open":false,"width":340.75}),
    );
    let mut expected = original["state"].clone();
    expected["presenterSidebar"] = json!({"open":false,"width":340.75});
    assert_eq!(changed["state"], expected);
    assert_eq!(changed["layoutDirty"], original["layoutDirty"]);
    assert_eq!(host.ok("campaign.inspect", json!({})), reopened);
    assert_eq!(host.ok("presentation.live", json!({})), Value::Null);
    host.close();
    assert_eq!(db_version(), 30);
    let mut host = Client::new();
    let reopened = host.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(host.ok("workspace.status", json!({}))["state"], expected);
    presenter_stage(&mut host, json!({"kind":"npc","npcId":npc_id}));
    presenter_action(&mut host, "presentation.play");
    presenter_action(&mut host, "presentation.pause");
    let draft=host.ok("npc.update",json!({"npcId":npc_id,"name":"PRIVATE_UNSAVED_NAME","expectedRevision":revision(&reopened)}));
    let dirty = host.ok("campaign.inspect", json!({}));
    assert!(dirty["dirty"].as_bool().unwrap());
    let history = host.ok("history.status", json!({}));
    let live = host.ok("presentation.live", json!({}));
    let mut held = host.ok("presentation.status", json!({}));
    held.as_object_mut().unwrap().remove("elapsedMs");
    let initial = host.ok("workspace.status", json!({}));
    let cursor = host.ok("state.subscribe", json!({}));
    for (action, code) in [
        (
            json!({"kind":"setPresenterSidebar","open":true,"width":199.99}),
            "validation",
        ),
        (
            json!({"kind":"setPresenterSidebar","open":true,"width":400.01}),
            "validation",
        ),
        (
            json!({"kind":"setPresenterSidebar","open":true}),
            "invalid_params",
        ),
        (
            json!({"kind":"setPresenterSidebar","open":true,"width":300,"extra":"PRIVATE"}),
            "invalid_params",
        ),
    ] {
        assert_eq!(
            error_code(&host.request("workspace.apply", workspace_params(&initial, action))),
            code
        );
        assert_eq!(host.ok("workspace.status", json!({})), initial);
        assert_eq!(host.ok("state.subscribe", json!({})), cursor);
    }
    let changed = workspace_action(
        &mut host,
        json!({"kind":"setPresenterSidebar","open":true,"width":321.125}),
    );
    let mut expected = initial["state"].clone();
    expected["presenterSidebar"] = json!({"open":true,"width":321.125});
    assert_eq!(changed["state"], expected);
    let mut stale = workspace_params(
        &initial,
        json!({"kind":"setPresenterSidebar","open":false,"width":310}),
    );
    assert_eq!(
        error_code(&host.request("workspace.apply", stale.clone())),
        "conflict"
    );
    stale["expectedWorkspaceRevision"] = changed["workspaceRevision"].clone();
    stale["campaignId"] = json!("different-campaign");
    assert_eq!(
        error_code(&host.request("workspace.apply", stale)),
        "conflict"
    );
    assert_eq!(
        workspace_action(
            &mut host,
            json!({"kind":"setPresenterSidebar","open":true,"width":321.125})
        ),
        changed
    );
    let after = host.ok("state.subscribe", json!({}));
    let mut vector = cursor["state"].clone();
    vector["workspaceRevision"] = changed["workspaceRevision"].clone();
    assert_eq!(after["state"], vector);
    assert_eq!(
        after["cursor"]["sequence"].as_u64().unwrap(),
        cursor["cursor"]["sequence"].as_u64().unwrap() + 1
    );
    let events=host.ok("state.events",json!({"hostEpoch":cursor["cursor"]["hostEpoch"],"afterSequence":cursor["cursor"]["sequence"],"limit":128}));
    assert_eq!(events["events"].as_array().unwrap().len(), 1);
    assert_eq!(events["events"][0]["state"], vector);
    assert!(!events.to_string().contains("presenterSidebar"));
    let gm = workspace_action(
        &mut host,
        json!({"kind":"setSidebar","open":true,"width":225.5}),
    );
    assert_eq!(
        gm["state"]["presenterSidebar"],
        changed["state"]["presenterSidebar"]
    );
    assert!(gm["layoutDirty"].as_bool().unwrap());
    let gm = workspace_action(
        &mut host,
        json!({"kind":"createLayout","name":"Other","disposition":"discard"}),
    );
    assert_eq!(
        gm["state"]["presenterSidebar"],
        changed["state"]["presenterSidebar"]
    );
    assert_eq!(
        gm["state"]["working"]["sidebar"],
        json!({"open":true,"width":256.0})
    );
    assert!(!gm["layoutDirty"].as_bool().unwrap());
    assert_eq!(host.ok("campaign.inspect", json!({})), dirty);
    assert_eq!(host.ok("history.status", json!({})), history);
    assert_eq!(host.ok("presentation.live", json!({})), live);
    let mut after_held = host.ok("presentation.status", json!({}));
    after_held.as_object_mut().unwrap().remove("elapsedMs");
    assert_eq!(after_held, held);
    let recovery = folder.path().join("private.campaign-recovery.json");
    let checkpoint = host.ok(
        "recovery.checkpoint",
        json!({"path":recovery,"expectedRevision":revision(&draft)}),
    );
    let raw: Value = serde_json::from_slice(&std::fs::read(&recovery).unwrap()).unwrap();
    assert_eq!(raw["data"]["version"], 1);
    let mut gm_only = gm["state"].clone();
    gm_only.as_object_mut().unwrap().remove("presenterSidebar");
    assert_eq!(raw["data"]["workspace"], gm_only);
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    let copy = {
        let copy = folder.path().join("workspace-copy.campaign");
        assert_eq!(
            host.ok(
                "campaign.saveCopy",
                json!({"path":copy,"expectedRevision":revision(&draft)})
            )["databaseVersion"],
            30
        );
        copy
    };
    host.close();
    let mut fresh = Client::new();
    let reopened = fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(reopened["campaign"], committed);
    assert_eq!(
        fresh.ok("workspace.status", json!({}))["state"],
        gm["state"]
    );
    assert_eq!(fresh.ok("presentation.live", json!({})), Value::Null);
    assert_eq!(
        fresh.ok("presentation.status", json!({}))["live"],
        held["live"]
    );
    let mut recovered = Client::new();
    let fork=recovered.ok("recovery.restore",json!({"path":recovery,"expectedRevision":0,"expectedIntegritySha256":checkpoint["integritySha256"]}));
    assert_ne!(fork["campaign"]["id"], committed["id"]);
    assert_eq!(
        recovered.ok("workspace.status", json!({}))["state"],
        gm_only
    );
    assert_eq!(recovered.ok("presentation.live", json!({})), Value::Null);
    recovered.close();
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let mut copied = Client::new();
        let reopened = copied.ok("campaign.open", json!({"path":copy,"expectedRevision":0}));
        assert_eq!(reopened["campaign"], committed);
        assert_eq!(
            copied.ok("workspace.status", json!({}))["state"],
            gm["state"]
        );
        assert_eq!(copied.ok("presentation.live", json!({})), Value::Null);
        copied.close();
    }
    let defaulted = workspace_action(
        &mut fresh,
        json!({"kind":"setPresenterSidebar","open":true,"width":256}),
    );
    assert_eq!(defaulted["state"], gm_only);
    assert!(!defaulted["layoutDirty"].as_bool().unwrap());
    fresh.close();
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn automatic_recovery_retains_accepted_draft_after_abrupt_host_exit_without_saving_source() {
    let folder = tempfile::tempdir().unwrap();
    #[cfg(target_os = "linux")]
    let state = folder.path().join("isolated-state");
    #[cfg(target_os = "macos")]
    let home = folder.path().join("isolated-home");
    #[cfg(target_os = "macos")]
    let state = home.join("Library/Application Support");
    let source = folder.path().join("source.campaign");
    let fresh = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_campaign"));
        #[cfg(target_os = "linux")]
        command.env("XDG_STATE_HOME", &state);
        // Keep macOS automatic recovery in the disposable test profile, never
        // the tester's actual Library/Application Support directory.
        #[cfg(target_os = "macos")]
        command.env("HOME", &home);
        Client::with_command(command)
    };
    let mut host = fresh();
    assert_eq!(
        host.ok("recovery.autoList", json!({})),
        json!({"snapshots":[],"warnings":[]})
    );
    host.ok(
        "campaign.new",
        json!({"name":"Recovery","expectedRevision":0}),
    );
    let record = host.ok(
        "npc.create",
        json!({"name":"Committed","expectedRevision":1}),
    );
    let id = record["npc"]["id"].clone();
    let saved = host.ok(
        "campaign.save",
        json!({"path":source,"expectedRevision":revision(&record)}),
    );
    assert_eq!(
        error_code(&host.request(
            "recovery.autoCheckpoint",
            json!({"expectedRevision":revision(&saved)})
        )),
        "validation"
    );
    let mut rev = revision(&saved);
    for index in 1..=7 {
        let change = host.ok(
            "npc.update",
            json!({"npcId":id,"name":format!("Accepted {index}"),"expectedRevision":rev}),
        );
        rev = revision(&change);
        let before = host.ok("campaign.inspect", json!({}));
        let history = host.ok("history.status", json!({}));
        assert_eq!(
            error_code(&host.request("recovery.autoCheckpoint", json!({"expectedRevision":rev-1}))),
            "conflict"
        );
        let checkpoint = host.ok("recovery.autoCheckpoint", json!({"expectedRevision":rev}));
        assert_eq!(checkpoint["capturedRevision"], rev);
        assert_eq!(host.ok("campaign.inspect", json!({})), before);
        assert_eq!(host.ok("history.status", json!({})), history);
    }
    let accepted = host.ok("campaign.inspect", json!({}));
    let local_fields = json!([["NPC private note leaf [0,0]", "Private C not applied"]]);
    let newest = host.ok(
        "recovery.autoCheckpoint",
        json!({"expectedRevision":rev,"draftFields":local_fields}),
    );
    assert_eq!(newest["draftFieldCount"], 1);
    assert_eq!(host.ok("campaign.inspect", json!({})), accepted);
    assert!(!accepted.to_string().contains("Private C not applied"));
    let path = newest["path"].as_str().unwrap();
    // Recovery receipts resolve paths canonically; macOS TMPDIR may contain
    // a filesystem alias such as /var -> /private/var.
    let store = state
        .join("ttrpg-gm-campaign-manager-recovery-v1")
        .canonicalize()
        .unwrap();
    assert_eq!(std::path::Path::new(path).parent(), Some(store.as_path()));
    let forbidden_explicit = std::path::Path::new(path)
        .parent()
        .unwrap()
        .join("auto-00000000-0000-4000-8000-000000000000.campaign-recovery.json");
    assert_eq!(
        error_code(&host.request(
            "recovery.checkpoint",
            json!({"path":forbidden_explicit,"expectedRevision":rev})
        )),
        "storage"
    );
    assert!(!forbidden_explicit.exists());
    let listed = host.ok("recovery.autoList", json!({}));
    assert_eq!(listed["snapshots"].as_array().unwrap().len(), 5);
    assert!(listed["snapshots"].as_array().unwrap().contains(&newest));
    assert_eq!(listed["warnings"], json!([]));
    host.child.kill().unwrap();
    host.child.wait().unwrap();
    let mut next = fresh();
    let empty = next.ok("campaign.inspect", json!({}));
    assert!(empty["campaign"].is_null());
    assert_eq!(next.ok("recovery.autoList", json!({})), listed);
    assert_eq!(next.ok("campaign.inspect", json!({})), empty);
    assert_eq!(
        error_code(&next.request(
            "recovery.readDraft",
            json!({"path":path,"expectedIntegritySha256":"0".repeat(64)})
        )),
        "recovery_changed"
    );
    assert_eq!(
        next.ok(
            "recovery.readDraft",
            json!({"path":path,"expectedIntegritySha256":newest["integritySha256"]})
        ),
        json!({"fields":local_fields})
    );
    let restored = next.ok("recovery.restore", json!({"path":path,"expectedRevision":0,"expectedIntegritySha256":newest["integritySha256"]}));
    assert_eq!(restored["campaign"]["npcs"][0]["name"], "Accepted 7");
    assert!(!restored.to_string().contains("Private C not applied"));
    assert!(!next
        .ok("presentation.npc", json!({"npcId":id}))
        .to_string()
        .contains("Private C not applied"));
    assert_ne!(restored["campaign"]["id"], saved["campaign"]["id"]);
    assert_eq!(restored["dirty"], true);
    assert!(restored["path"].is_null());
    assert_eq!(
        next.ok("history.status", json!({}))["history"]["canUndo"],
        false
    );
    assert!(next.ok("presentation.live", json!({})).is_null());
    let retained_again = next.ok(
        "recovery.autoCheckpoint",
        json!({"expectedRevision":revision(&restored),"draftFields":local_fields}),
    );
    assert_eq!(retained_again["campaignId"], restored["campaign"]["id"]);
    assert_eq!(next.ok("recovery.readDraft",json!({"path":retained_again["path"],"expectedIntegritySha256":retained_again["integritySha256"]})),json!({"fields":local_fields}));
    assert_eq!(next.ok("campaign.inspect", json!({})), restored);
    let mut original = fresh();
    let reopened = original.ok("campaign.open", json!({"path":source,"expectedRevision":0}));
    assert_eq!(reopened["campaign"]["npcs"][0]["name"], "Committed");
    original.close();
    next.close();
}

#[test]
fn private_dossier_artwork_metadata_is_portable_and_never_changes_player_crop() {
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("private-artwork.campaign");
    let copy = folder.path().join("private-artwork-copy.campaign");
    let mut host = Client::new();
    let created = host.ok(
        "campaign.new",
        json!({"name":"Artwork","expectedRevision":0}),
    );
    let npc = host.ok(
        "npc.create",
        json!({"name":"Guide","expectedRevision":revision(&created)}),
    );
    let faction = host.ok(
        "faction.create",
        json!({"name":"Guild","expectedRevision":revision(&npc)}),
    );
    let npc_id = npc["npc"]["id"].clone();
    let faction_id = faction["faction"]["id"].clone();
    let portrait = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII=";
    let banner = json!({"type":"img","url":"data:image/png;base64,cHJpdmF0ZS1iYW5uZXItY2FuYXJ5"});
    let mut p = npc["npc"]["presentation"].clone();
    p["portrait"] = json!({"type":"img","url":portrait});
    p["banner"] = banner.clone();
    let updated = host.ok(
        "npc.update",
        json!({"npcId":npc_id,"presentation":p,"expectedRevision":revision(&faction)}),
    );
    let public_before = host.ok("presentation.npc", json!({"npcId":npc_id}));
    let mut p = updated["npc"]["presentation"].clone();
    p["gmBannerFocal"] = json!({"x":0.1,"y":0.9});
    p["gmPortraitFocal"] = json!({"x":1.0,"y":0.0});
    let edited = host.ok(
        "npc.update",
        json!({"npcId":npc_id,"presentation":p,"expectedRevision":revision(&updated)}),
    );
    assert_eq!(
        host.ok("presentation.npc", json!({"npcId":npc_id})),
        public_before
    );
    let mut invalid = p.clone();
    invalid["gmPortraitFocal"]["x"] = json!(1.01);
    let before = host.ok("campaign.inspect", json!({}));
    let history = host.ok("history.status", json!({}));
    assert_eq!(
        error_code(&host.request(
            "npc.update",
            json!({"npcId":npc_id,"presentation":invalid,"expectedRevision":revision(&edited)})
        )),
        "validation"
    );
    assert_eq!(host.ok("campaign.inspect", json!({})), before);
    assert_eq!(host.ok("history.status", json!({})), history);
    let mut older = p.clone();
    older.as_object_mut().unwrap().remove("gmBannerFocal");
    older.as_object_mut().unwrap().remove("gmPortraitFocal");
    let unchanged = host.ok(
        "npc.update",
        json!({"npcId":npc_id,"presentation":older,"expectedRevision":revision(&edited)}),
    );
    assert_eq!(unchanged["npc"], edited["npc"]);
    let public_faction = host.ok("presentation.faction", json!({"factionId":faction_id}));
    let mut f = faction["faction"].clone();
    f["gmBanner"] = banner.clone();
    let update = host.ok(
        "faction.update",
        json!({"faction":f,"expectedRevision":revision(&unchanged)}),
    );
    assert_eq!(
        host.ok("presentation.faction", json!({"factionId":faction_id})),
        public_faction
    );
    assert_eq!(update["faction"]["gmBanner"], banner);
    let undone = host.ok(
        "history.undo",
        json!({"expectedRevision":revision(&update)}),
    );
    assert!(
        host.ok("faction.get", json!({"factionId":faction_id}))["faction"]
            .get("gmBanner")
            .is_none()
    );
    let redone = host.ok(
        "history.redo",
        json!({"expectedRevision":revision(&undone)}),
    );
    let saved = host.ok(
        "campaign.save",
        json!({"path":source,"expectedRevision":revision(&redone)}),
    );
    let report = host.ok(
        "campaign.saveCopy",
        json!({"path":copy,"expectedRevision":revision(&saved)}),
    );
    assert_eq!(report["databaseVersion"], 30);
    host.close();
    for path in [source, copy] {
        let mut fresh = Client::new();
        let opened = fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
        let npc = fresh.ok("npc.get", json!({"npcId":npc_id}));
        assert_eq!(
            npc["npc"]["presentation"]["gmBannerFocal"],
            p["gmBannerFocal"]
        );
        assert_eq!(
            npc["npc"]["presentation"]["gmPortraitFocal"],
            p["gmPortraitFocal"]
        );
        assert_eq!(
            fresh.ok("faction.get", json!({"factionId":faction_id}))["faction"]["gmBanner"],
            banner
        );
        assert_eq!(
            fresh.ok("presentation.npc", json!({"npcId":npc_id})),
            public_before
        );
        assert_eq!(
            fresh.ok("presentation.faction", json!({"factionId":faction_id})),
            public_faction
        );
        // Changing the exact asset through an old client resets only its corresponding anchor.
        let mut replacement = npc["npc"]["presentation"].clone();
        replacement.as_object_mut().unwrap().remove("gmBannerFocal");
        replacement["banner"] = Value::Null;
        let changed = fresh.ok(
            "npc.update",
            json!({"npcId":npc_id,"presentation":replacement,"expectedRevision":revision(&opened)}),
        );
        assert!(changed["npc"]["presentation"]
            .get("gmBannerFocal")
            .is_none());
        assert_eq!(
            changed["npc"]["presentation"]["gmPortraitFocal"],
            p["gmPortraitFocal"]
        );
    }
}

#[test]
fn private_rich_note_mentions_compute_exact_backlinks_without_public_projection() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("rich-mentions.campaign");
    let mut c = Client::new();
    let created = c.ok(
        "campaign.new",
        json!({"name":"Mentions","expectedRevision":0}),
    );
    let owner = c.ok(
        "npc.create",
        json!({"name":"Owner","expectedRevision":revision(&created)}),
    );
    let target = c.ok(
        "faction.create",
        json!({"name":"Guild","expectedRevision":revision(&owner)}),
    );
    let same = c.ok(
        "faction.create",
        json!({"name":"Guild","expectedRevision":revision(&target)}),
    );
    let owner_id = owner["npc"]["id"].clone();
    let target_id = target["faction"]["id"].clone();
    let same_id = same["faction"]["id"].clone();
    let marker = json!({"type":"campaign-record-mention-v1","target":{"kind":"faction","id":target_id},"children":[{"text":"Private historical label"}]});
    let notes = json!([{"type":"p","children":[{"text":"Private note"},marker,marker,
        {"type":"a","url":"https://example.invalid/","children":[{"text":"external"}]}]},
        {"type":"futureWidget","children":[marker],"other":{"keep":true}}]);
    let edited = c.ok(
        "npc.update",
        json!({"npcId":owner_id,"notes":notes,"expectedRevision":revision(&same)}),
    );
    let reference = c.ok(
        "record.references",
        json!({"kind":"npc","sourceId":owner_id}),
    );
    assert_eq!(reference["total"], 1);
    assert_eq!(reference["edges"][0]["relation"], "noteMention");
    assert_eq!(reference["edges"][0]["target"]["id"], target_id);
    assert_eq!(
        reference["edges"][0]["context"],
        json!({"kind":"noteMention","field":"notes","beatId":null})
    );
    let backlink = |c: &mut Client, id: &Value| {
        c.ok("record.backlinks", json!({"kind":"faction","targetId":id}))
    };
    assert_eq!(backlink(&mut c, &target_id)["total"], 1);
    assert_eq!(backlink(&mut c, &same_id)["total"], 0);
    let public = c.ok("presentation.npc", json!({"npcId":owner_id}));
    assert!(!public.to_string().contains("Private historical label"));
    let mut invalid = notes.clone();
    invalid[0]["children"][1]["target"]["id"] = json!("forged");
    assert_eq!(
        error_code(&c.request(
            "npc.update",
            json!({"npcId":owner_id,"notes":invalid,"expectedRevision":revision(&edited)})
        )),
        "validation"
    );
    let mut f = target["faction"].clone();
    f["name"] = json!("Renamed guild");
    let renamed = c.ok(
        "faction.update",
        json!({"faction":f,"expectedRevision":revision(&edited)}),
    );
    assert_eq!(
        c.ok(
            "record.references",
            json!({"kind":"npc","sourceId":owner_id})
        )["edges"][0]["target"]["name"],
        "Renamed guild"
    );
    let archived = c.ok(
        "record.archive",
        json!({"target":{"kind":"faction","id":target_id},"expectedRevision":revision(&renamed)}),
    );
    assert_eq!(backlink(&mut c, &target_id)["total"], 1);
    assert_eq!(
        c.ok(
            "record.references",
            json!({"kind":"npc","sourceId":owner_id})
        )["edges"][0]["target"]["archived"],
        true
    );
    let mut extra = notes.clone();
    extra[0]["children"]
        .as_array_mut()
        .unwrap()
        .push(marker.clone());
    assert_eq!(
        error_code(&c.request(
            "npc.update",
            json!({"npcId":owner_id,"notes":extra,"expectedRevision":revision(&archived)})
        )),
        "validation"
    );
    let saved = c.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&archived)}),
    );
    c.close();
    let mut fresh = Client::new();
    let reopened = fresh.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(reopened["campaign"]["npcs"][0]["notes"], notes);
    assert_eq!(backlink(&mut fresh, &target_id)["total"], 1);
    assert_eq!(
        fresh.ok("presentation.npc", json!({"npcId":owner_id})),
        public
    );
    assert!(!saved["dirty"].as_bool().unwrap());
}

#[test]
fn private_note_mentions_distinguish_document_and_beat_context_and_history() {
    let mut host = Client::new();
    let new = host.ok(
        "campaign.new",
        json!({"name":"Private note contexts","expectedRevision":0}),
    );
    let faction = host.ok(
        "faction.create",
        json!({"name":"Guild","expectedRevision":revision(&new)}),
    );
    let id = faction["faction"]["id"].clone();
    let mention = json!([{"type":"p","children":[{"type":"campaign-record-mention-v1","target":{"kind":"faction","id":id},"children":[{"text":"Private guild"}]}]}]);
    let thread = host.ok(
        "thread.create",
        json!({"title":"Story","expectedRevision":revision(&faction)}),
    );
    let mut story = thread["thread"].clone();
    story["gmPossibilities"] = mention.clone();
    let story = host.ok(
        "thread.update",
        json!({"thread":story,"expectedRevision":revision(&thread)}),
    );
    let session=host.ok("session.create",json!({"title":"Game","prep":mention,"beats":[{"id":"beat-1","title":"Beat","status":"planned","notes":mention}],"links":[{"kind":"faction","targetId":id,"label":"Other link"}],"expectedRevision":revision(&story)}));
    let query = json!({"kind":"faction","targetId":id,"noteMentionsOnly":true});
    let page = host.ok("record.backlinks", query.clone());
    assert_eq!(page["total"], 3);
    assert_eq!(
        page["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["context"].clone())
            .collect::<Vec<_>>(),
        vec![
            json!({"kind":"noteMention","field":"gmPossibilities","beatId":null}),
            json!({"kind":"noteMention","field":"prep","beatId":null}),
            json!({"kind":"noteMention","field":"beatNotes","beatId":"beat-1"})
        ]
    );
    let target = json!({"kind":"faction","id":id});
    let removed=host.ok("record.deletePermanent",json!({"target":target,"expectedRevision":revision(&session),"confirmation":{"target":target,"confirmed":true}}));
    let missing = host.ok("record.backlinks", query.clone());
    assert_eq!(missing["total"], 3);
    assert_eq!(missing["record"]["available"], false);
    let restored = host.ok(
        "history.undo",
        json!({"expectedRevision":revision(&removed)}),
    );
    assert_eq!(
        host.ok("record.backlinks", query.clone())["record"]["available"],
        true
    );
    let undone = host.ok(
        "history.undo",
        json!({"expectedRevision":revision(&restored)}),
    );
    assert_eq!(host.ok("record.backlinks", query.clone())["total"], 1);
    host.ok(
        "history.redo",
        json!({"expectedRevision":revision(&undone)}),
    );
    assert_eq!(host.ok("record.backlinks", query)["total"], 3);
}

#[test]
fn confirmed_temporary_note_image_spotlight_preserves_frozen_live_and_checkpoints() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("temporary-spot.campaign");
    let mut host = Client::new();
    let c = host.ok(
        "campaign.new",
        json!({"name":"Private images","expectedRevision":0}),
    );
    let n = host.ok(
        "npc.create",
        json!({"name":"PRIVATE owner","expectedRevision":revision(&c)}),
    );
    let id = n["npc"]["id"].clone();
    let png="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";
    let notes = json!([{"type":"p","children":[{"text":"PRIVATE note content"}]},
        {"type":"img","url":png,"alt":"PRIVATE alt","caption":[{"text":"PRIVATE caption"}],"children":[{"text":""}]},
        {"type":"futureWidget","children":[{"type":"img","url":png,"children":[{"text":""}]}]}]);
    let edited = host.ok(
        "npc.update",
        json!({"npcId":id,"notes":notes,"expectedRevision":revision(&n)}),
    );
    let saved = host.ok(
        "campaign.save",
        json!({"path":path,"expectedRevision":revision(&edited)}),
    );
    let rev = revision(&saved);
    presenter_stage(&mut host, json!({"kind":"blank"}));
    presenter_action(&mut host, "presentation.play");
    let paused = presenter_action(&mut host, "presentation.pause");
    let held = host.ok("presentation.live", json!({}));
    let before = host.ok("campaign.inspect", json!({}));
    let history = host.ok("history.status", json!({}));
    let source = json!({"owner":{"kind":"npc","recordId":id},"path":[1]});
    let mut params = presenter_params(&mut host);
    params["expectedRevision"] = json!(rev);
    params["source"] = source.clone();
    let preview = host.ok("presentation.noteImage.preview", params.clone());
    let mut hidden = params.clone();
    hidden["source"]["path"] = json!([2, 0]);
    assert_eq!(
        error_code(&host.request("presentation.noteImage.preview", hidden)),
        "validation"
    );
    assert_eq!(preview.as_object().unwrap().len(), 4);
    assert!(!preview.to_string().contains("PRIVATE"));
    assert_eq!(host.ok("campaign.inspect", json!({})), before);
    assert_eq!(host.ok("history.status", json!({})), history);
    let status = host.ok("presentation.status", json!({}));
    assert_eq!(
        status["presentationRevision"],
        paused["presentationRevision"]
    );
    let action = json!({"kind":"setNoteImageSpotlight","source":source,"expectedSha256":preview["sha256"],"expectedRevision":rev,"confirmed":true});
    let mut rejected = presenter_params(&mut host);
    rejected["action"] = action.clone();
    rejected["action"]["confirmed"] = json!(false);
    assert_eq!(
        error_code(&host.request("presentation.layers.apply", rejected.clone())),
        "validation"
    );
    rejected["action"]["confirmed"] = json!(true);
    rejected["action"]["expectedSha256"] = json!("0".repeat(64));
    assert_eq!(
        error_code(&host.request("presentation.layers.apply", rejected)),
        "validation"
    );
    let staged = presenter_layers(&mut host, action.clone());
    assert_eq!(host.ok("presentation.live", json!({})), held);
    assert_eq!(
        staged["next"]["spotlight"],
        json!({"kind":"image","imageUrl":preview["imageUrl"],"width":preview["width"],"height":preview["height"]})
    );
    assert_eq!(staged["nextLayers"]["temporaryImageSpotlight"], true);
    assert!(!staged["next"].to_string().contains("PRIVATE"));
    assert_eq!(host.ok("campaign.inspect", json!({})), before);
    let resumed = presenter_action(&mut host, "presentation.resume");
    assert_eq!(resumed["live"], staged["next"]);
    let paused = presenter_action(&mut host, "presentation.pause");
    let cleared = presenter_layers(&mut host, json!({"kind":"dismissSpotlight"}));
    assert_eq!(cleared["live"], paused["live"]);
    assert!(cleared["next"].get("spotlight").is_none());
    assert_eq!(host.ok("campaign.inspect", json!({})), before);
    presenter_action(&mut host, "presentation.stop");
    host.close();
    let mut reopened = Client::new();
    let reopened_state = reopened.ok("campaign.open", json!({"path":path,"expectedRevision":0}));
    assert_eq!(reopened_state["campaign"], saved["campaign"]);
    assert!(reopened.ok("presentation.live", json!({})).is_null());
    let restored = presenter_action(&mut reopened, "presentation.play");
    assert_eq!(restored["live"], paused["live"]);
    assert_eq!(restored["next"], cleared["next"]);
    let cleared = presenter_action(&mut reopened, "presentation.resume");
    assert!(cleared["live"].get("spotlight").is_none());
    assert!(
        reopened.ok("campaign.inspect", json!({}))["campaign"]["scenes"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
}

#[test]
fn exact_recent_gm_tab_reopens_nonlatest_duplicate_name_without_public_or_authoring_changes() {
    let directory = tempfile::tempdir().unwrap();
    let package = directory.path().join("recent-gm.campaign");
    let mut host = Client::new();
    let created = host.ok(
        "campaign.new",
        json!({"name":"Recent tabs","expectedRevision":0}),
    );
    let first = host.ok(
        "npc.create",
        json!({"name":"PRIVATE same-name NPC","expectedRevision":revision(&created)}),
    );
    let second = host.ok(
        "npc.create",
        json!({"name":"PRIVATE same-name NPC","expectedRevision":revision(&first)}),
    );
    host.ok(
        "campaign.save",
        json!({"path":package,"expectedRevision":revision(&second)}),
    );
    presenter_stage(&mut host, json!({"kind":"inventory"}));
    presenter_action(&mut host, "presentation.play");
    let paused = presenter_action(&mut host, "presentation.pause");
    let held = host.ok("presentation.live", json!({}));
    let campaign = host.ok("campaign.inspect", json!({}));
    let history = host.ok("history.status", json!({}));
    let dest_a = json!({"kind":"record","recordKind":"npc","recordId":first["npc"]["id"]});
    let dest_b = json!({"kind":"record","recordKind":"npc","recordId":second["npc"]["id"]});
    assert_ne!(dest_a, dest_b);
    let opened_a = workspace_action(&mut host, json!({"kind":"open","destination":dest_a}));
    let layout = opened_a["state"]["activeLayout"].clone();
    let tab_a = active_workspace_tab(&opened_a)["id"].clone();
    let remembered_a = workspace_action(
        &mut host,
        json!({"kind":"setPosition","tabId":tab_a,"position":{"scrollY":137.5,"filter":"remembered"}}),
    );
    let saved_tab = active_workspace_tab(&remembered_a).clone();
    let opened_b = workspace_action(&mut host, json!({"kind":"open","destination":dest_b}));
    let tab_b = active_workspace_tab(&opened_b)["id"].clone();
    workspace_action(&mut host, json!({"kind":"close","tabId":tab_a}));
    let closed = workspace_action(&mut host, json!({"kind":"close","tabId":tab_b}));
    let recent = closed["state"]["recentlyClosed"].as_array().unwrap();
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0]["tab"], saved_tab);
    assert_eq!(recent[1]["tab"]["id"], tab_b);
    let exact = json!({"kind":"reopenRecent","layoutId":layout,"tabId":tab_a});
    let stale = host.request(
        "workspace.apply",
        workspace_params(&opened_b, exact.clone()),
    );
    assert_eq!(error_code(&stale), "conflict");
    assert_eq!(host.ok("workspace.status", json!({})), closed);

    let reopened = workspace_action(&mut host, exact.clone());
    assert_eq!(active_workspace_tab(&reopened), &saved_tab);
    assert_eq!(
        reopened["state"]["recentlyClosed"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(reopened["state"]["recentlyClosed"][0]["tab"]["id"], tab_b);
    let replay = host.request("workspace.apply", workspace_params(&reopened, exact));
    assert_eq!(error_code(&replay), "validation");
    assert_eq!(host.ok("workspace.status", json!({})), reopened);
    assert_eq!(host.ok("campaign.inspect", json!({})), campaign);
    assert_eq!(host.ok("history.status", json!({})), history);
    assert_eq!(host.ok("presentation.live", json!({})), held);
    let mut after = host.ok("presentation.status", json!({}));
    assert!(after["elapsedMs"].as_u64().unwrap() >= paused["elapsedMs"].as_u64().unwrap());
    after["elapsedMs"] = paused["elapsedMs"].clone();
    assert_eq!(after, paused);
    assert!(!held.to_string().contains("PRIVATE"));

    presenter_action(&mut host, "presentation.stop");
    host.close();
    let mut fresh = Client::new();
    fresh.ok(
        "campaign.open",
        json!({"path":package,"expectedRevision":0}),
    );
    assert_eq!(
        fresh.ok("workspace.status", json!({}))["state"],
        reopened["state"]
    );
    assert!(fresh.ok("presentation.live", json!({})).is_null());
    fresh.close();
}
