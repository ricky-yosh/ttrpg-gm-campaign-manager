//! Typed client for the existing, newline-delimited campaign JSON-RPC host.
//! The backend remains the sole authority for validation and persistence.

use crate::workspace::{Action as WorkspaceAction, WorkspaceStatus};
use crate::{
    map_canvas::TokenProposal,
    maps::{
        FogMode, FogRect, MapList, MapResponse, MoveResponse, PreviewResponse, TokenList,
        VisibilityTarget,
    },
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

pub struct Client {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next_id: u64,
}

#[derive(Deserialize)]
struct Response {
    jsonrpc: String,
    id: u64,
    #[serde(flatten)]
    body: Map<String, Value>,
}

#[derive(Deserialize)]
struct RpcError {
    code: i64,
    message: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NewCampaign<'a> {
    name: &'a str,
    expected_revision: u64,
    discard_changes: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenCampaign<'a> {
    path: &'a Path,
    expected_revision: u64,
    discard_changes: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveCampaign<'a> {
    expected_revision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<&'a Path>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CreateNpc<'a> {
    name: &'a str,
    expected_revision: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SelectNpc<'a> {
    npc_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateNpc<'a> {
    npc_id: &'a str,
    expected_revision: u64,
    presentation: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct CampaignState {
    pub revision: u64,
    pub dirty: bool,
    pub path: Option<PathBuf>,
    pub campaign: Option<CampaignOverview>,
}

#[derive(Debug, Deserialize)]
pub struct CampaignOverview {
    pub id: String,
    pub name: String,
    pub npcs: Vec<NpcRecord>,
}

#[derive(Deserialize)]
pub struct NpcResponse {
    pub revision: u64,
    pub npc: NpcRecord,
}

#[derive(Clone, Debug, Deserialize)]
pub struct NpcRecord {
    pub id: String,
    pub name: String,
    pub notes: Value,
    pub presentation: Value,
}

impl NpcRecord {
    pub fn public_description(&self) -> &str {
        self.presentation["playerDescription"]
            .as_str()
            .unwrap_or("")
    }
}

/// Owned, strict player frame. This enum is the only domain data accepted by
/// the independent player window, and future/unknown field shapes fail closed.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum PublicFrame {
    Blank {},
    Npc {
        name: String,
        description: String,
        #[serde(rename = "portraitUrl")]
        portrait_url: Option<String>,
    },
    Location {
        name: String,
        description: String,
        #[serde(rename = "imageUrl")]
        image_url: Option<String>,
    },
    Faction {
        name: String,
        description: String,
        #[serde(rename = "imageUrl")]
        image_url: Option<String>,
    },
    Inventory {
        inventory: PublicInventory,
    },
    Map {
        title: String,
        width: u32,
        height: u32,
        #[serde(rename = "imageUrl")]
        image_url: String,
        markers: Vec<PublicMarker>,
    },
}

/// Strict allowlist from the saved, redacted player map projection. There
/// are no source IDs, linked record names, private labels, or asset paths.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum PublicMarker {
    Pin {
        x: f64,
        y: f64,
        label: Option<String>,
    },
    Token {
        x: f64,
        y: f64,
        label: Option<String>,
    },
    Party {
        x: f64,
        y: f64,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PublicInventory {
    pub gold: u64,
    pub entries: Vec<PublicInventoryEntry>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PublicInventoryEntry {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub quantity: u64,
    pub note: String,
}

/// GM-only selectors. Never put these into PlayerWindow.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum StageSelection {
    Blank {},
    Npc {
        #[serde(rename = "npcId")]
        npc_id: String,
    },
    Location {
        #[serde(rename = "locationId")]
        location_id: String,
    },
    Faction {
        #[serde(rename = "factionId")]
        faction_id: String,
    },
    Inventory {},
    Map {
        #[serde(rename = "mapId")]
        map_id: String,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Playback {
    Stopped,
    Live,
    Paused,
}

/// Control metadata can still be decoded to Stop or close an unsupported
/// future checkpoint. This deliberately does not deserialize any frame data.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenterControl {
    pub campaign_id: String,
    pub presentation_revision: u64,
    pub status: Playback,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresenterStatus {
    pub campaign_id: String,
    pub presentation_revision: u64,
    pub status: Playback,
    pub checkpoint_paused: bool,
    pub elapsed_ms: u64,
    pub live_selection: StageSelection,
    pub next_selection: StageSelection,
    pub live: PublicFrame,
    pub next: PublicFrame,
}

#[derive(Clone, Copy)]
pub enum PresenterAction {
    Play,
    Pause,
    Resume,
    Discard,
    Stop,
    New,
}

impl PresenterAction {
    fn method(self) -> &'static str {
        match self {
            Self::Play => "presentation.play",
            Self::Pause => "presentation.pause",
            Self::Resume => "presentation.resume",
            Self::Discard => "presentation.discard",
            Self::Stop => "presentation.stop",
            Self::New => "presentation.new",
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceInput<'a> {
    campaign_id: &'a str,
    expected_workspace_revision: u64,
    action: WorkspaceAction,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MapInput<'a> {
    map_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FogInput<'a> {
    map_id: &'a str,
    mode: FogMode,
    rects: Vec<FogRect>,
    expected_revision: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MarkerInput<'a> {
    map_id: &'a str,
    target: VisibilityTarget,
    visible: bool,
    public_label: Option<String>,
    expected_revision: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PresenterInput<'a> {
    expected_presentation_revision: u64,
    campaign_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StageInput<'a> {
    expected_presentation_revision: u64,
    campaign_id: &'a str,
    selection: StageSelection,
}

impl Client {
    pub fn start() -> Result<Self, String> {
        let executable = format!("campaign{}", std::env::consts::EXE_SUFFIX);
        let path = std::env::var_os("CAMPAIGN_HOST")
            .map(PathBuf::from)
            .or_else(|| {
                // A packaged GM executable can have the general host beside it.
                let sibling = std::env::current_exe().ok()?.with_file_name(&executable);
                sibling.is_file().then_some(sibling)
            })
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../target/debug")
                    .join(executable)
            });
        let child = Command::new(&path)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| {
                format!(
                    "Could not start {}: {error}. Build campaign-cli or set CAMPAIGN_HOST.",
                    path.display()
                )
            })?;
        Ok(Self::from_piped_child(child))
    }

    fn from_piped_child(mut child: Child) -> Self {
        let input = child.stdin.take().expect("piped stdin");
        let output = child.stdout.take().expect("piped stdout");
        Self {
            child,
            input: Some(input),
            output: BufReader::new(output),
            next_id: 1,
        }
    }

    #[cfg(all(test, unix))]
    pub fn scripted_test_host(script: &str) -> Self {
        // Protocol-only fixture for a future response shape the current real
        // core cannot produce. Not part of any executable or debug feature.
        Self::from_piped_child(
            Command::new("sh")
                .arg("-c")
                .arg(script)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()
                .unwrap(),
        )
    }

    fn call<P: Serialize, T: DeserializeOwned>(
        &mut self,
        method: &str,
        params: P,
    ) -> Result<T, String> {
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or("Request identifier overflow.")?;
        let request = json!({"jsonrpc":"2.0", "id":id, "method":method, "params":params});
        let input = self.input.as_mut().ok_or("Host input is closed.")?;
        writeln!(input, "{request}").map_err(|error| error.to_string())?;
        input.flush().map_err(|error| error.to_string())?;
        let mut line = String::new();
        if self
            .output
            .read_line(&mut line)
            .map_err(|error| error.to_string())?
            == 0
        {
            return Err("Campaign host closed unexpectedly.".into());
        }
        let mut response: Response = serde_json::from_str(&line)
            .map_err(|error| format!("Invalid response for {method}: {error}"))?;
        if response.id != id || response.jsonrpc != "2.0" {
            return Err(format!("Unexpected response envelope for {method}."));
        }
        let result = response.body.remove("result");
        let error = response.body.remove("error");
        match (result, error, response.body.is_empty()) {
            (Some(result), None, true) => serde_json::from_value(result)
                .map_err(|error| format!("Unsupported response for {method}: {error}")),
            (None, Some(error), true) => {
                let error: RpcError = serde_json::from_value(error)
                    .map_err(|error| format!("Malformed error for {method}: {error}"))?;
                Err(format!("{method}: {} ({})", error.message, error.code))
            }
            _ => Err(format!("Invalid response result/error for {method}.")),
        }
    }

    pub fn inspect(&mut self) -> Result<CampaignState, String> {
        self.call("campaign.inspect", json!({}))
    }

    pub fn new_campaign(
        &mut self,
        name: &str,
        revision: u64,
        discard_changes: bool,
    ) -> Result<CampaignState, String> {
        self.call(
            "campaign.new",
            NewCampaign {
                name,
                expected_revision: revision,
                discard_changes,
            },
        )
    }

    pub fn open_campaign(
        &mut self,
        path: &Path,
        revision: u64,
        discard_changes: bool,
    ) -> Result<CampaignState, String> {
        self.call(
            "campaign.open",
            OpenCampaign {
                path,
                expected_revision: revision,
                discard_changes,
            },
        )
    }

    pub fn save_campaign(
        &mut self,
        path: Option<&Path>,
        revision: u64,
    ) -> Result<CampaignState, String> {
        self.call(
            "campaign.save",
            SaveCampaign {
                path,
                expected_revision: revision,
            },
        )
    }

    pub fn create_npc(&mut self, name: &str, revision: u64) -> Result<NpcResponse, String> {
        self.call(
            "npc.create",
            CreateNpc {
                name,
                expected_revision: revision,
            },
        )
    }

    pub fn npc(&mut self, id: &str) -> Result<NpcResponse, String> {
        self.call("npc.get", SelectNpc { npc_id: id })
    }

    pub fn update_description(
        &mut self,
        npc: &NpcRecord,
        revision: u64,
        description: &str,
        notes: Option<Value>,
    ) -> Result<NpcResponse, String> {
        // Preserve backend-owned presentation fields, changing only the
        // public description. Revision checks/validation stay in the core.
        let mut presentation = npc.presentation.clone();
        let fields = presentation
            .as_object_mut()
            .ok_or("Invalid NPC presentation returned by host.")?;
        fields.insert("playerDescription".into(), json!(description));
        self.call(
            "npc.update",
            UpdateNpc {
                npc_id: &npc.id,
                expected_revision: revision,
                presentation,
                notes,
            },
        )
    }

    pub fn workspace_status(&mut self) -> Result<WorkspaceStatus, String> {
        self.call("workspace.status", json!({}))
    }

    pub fn map_list(&mut self) -> Result<MapList, String> {
        self.call("map.list", json!({}))
    }

    pub fn map(&mut self, map_id: &str) -> Result<MapResponse, String> {
        self.call("map.get", MapInput { map_id })
    }

    pub fn tokens(&mut self, map_id: &str) -> Result<TokenList, String> {
        self.call("token.list", MapInput { map_id })
    }

    pub fn token_preview(&mut self, proposal: &TokenProposal) -> Result<PreviewResponse, String> {
        self.call("token.previewMove", proposal.preview_request())
    }

    pub fn move_token(&mut self, proposal: TokenProposal) -> Result<MoveResponse, String> {
        self.call("token.move", proposal)
    }

    pub fn paint_fog(
        &mut self,
        map_id: &str,
        revision: u64,
        mode: FogMode,
        rects: Vec<FogRect>,
    ) -> Result<MapResponse, String> {
        self.call(
            "map.fog.paint",
            FogInput {
                map_id,
                mode,
                rects,
                expected_revision: revision,
            },
        )
    }

    pub fn set_visibility(
        &mut self,
        map_id: &str,
        revision: u64,
        target: VisibilityTarget,
        visible: bool,
        public_label: Option<String>,
    ) -> Result<MapResponse, String> {
        self.call(
            "map.visibility.set",
            MarkerInput {
                map_id,
                target,
                visible,
                public_label,
                expected_revision: revision,
            },
        )
    }

    pub fn workspace_apply(
        &mut self,
        status: &WorkspaceStatus,
        action: WorkspaceAction,
    ) -> Result<WorkspaceStatus, String> {
        self.call(
            "workspace.apply",
            WorkspaceInput {
                campaign_id: &status.campaign_id,
                expected_workspace_revision: status.workspace_revision,
                action,
            },
        )
    }

    pub fn presenter_status(&mut self) -> Result<PresenterStatus, String> {
        self.call("presentation.status", json!({}))
    }

    pub fn presenter_live(&mut self) -> Result<Option<PublicFrame>, String> {
        self.call("presentation.live", json!({}))
    }

    pub fn presenter_control(&mut self) -> Result<PresenterControl, String> {
        self.call("presentation.status", json!({}))
    }

    pub fn stop_presenter(
        &mut self,
        status: &PresenterControl,
    ) -> Result<PresenterControl, String> {
        self.presenter_control_action(status, PresenterAction::Stop)
    }

    pub fn new_presenter(&mut self, status: &PresenterControl) -> Result<PresenterControl, String> {
        self.presenter_control_action(status, PresenterAction::New)
    }

    fn presenter_control_action(
        &mut self,
        status: &PresenterControl,
        action: PresenterAction,
    ) -> Result<PresenterControl, String> {
        self.call(
            action.method(),
            PresenterInput {
                expected_presentation_revision: status.presentation_revision,
                campaign_id: &status.campaign_id,
            },
        )
    }

    pub fn presenter_action(
        &mut self,
        status: &PresenterStatus,
        action: PresenterAction,
    ) -> Result<PresenterStatus, String> {
        self.call(
            action.method(),
            PresenterInput {
                expected_presentation_revision: status.presentation_revision,
                campaign_id: &status.campaign_id,
            },
        )
    }

    pub fn stage(
        &mut self,
        status: &PresenterStatus,
        selection: StageSelection,
    ) -> Result<PresenterStatus, String> {
        self.call(
            "presentation.stage",
            StageInput {
                expected_presentation_revision: status.presentation_revision,
                campaign_id: &status.campaign_id,
                selection,
            },
        )
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // This host is exclusively owned by the app; closing stdin ends
        // its working session. Never attach to or stop another GM process.
        self.input.take();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_player_dto_rejects_private_and_unknown_frames() {
        for value in [
            json!({"kind":"npc","name":"Public","description":"Public","portraitUrl":null,"notes":"Private"}),
            json!({"kind":"blank","private":"invalid"}),
            json!({"kind":"future","arbitrary":"invalid"}),
        ] {
            assert!(serde_json::from_value::<PublicFrame>(value).is_err());
        }
        let future_status = json!({
            "campaignId":"synthetic","presentationRevision":2,"status":"live",
            "live":{"kind":"future","unknown":"frame"}
        });
        // Stop/close remains available without allowing unknown data into the player.
        let control: PresenterControl = serde_json::from_value(future_status.clone()).unwrap();
        assert_eq!(control.status, Playback::Live);
        assert!(serde_json::from_value::<PresenterStatus>(future_status).is_err());
    }

    #[test]
    fn typed_map_preview_is_read_only_and_confirmation_is_one_undoable_move() {
        use crate::map_canvas::Point;
        let mut client = Client::start().unwrap();
        let revision = client
            .new_campaign("Map movement synthetic", 0, false)
            .unwrap()
            .revision;
        let npc = client.create_npc("Private token", revision).unwrap();
        let map: MapResponse = client.call("map.create", json!({
            "name":"Private map","kind":"City",
            "image":{"type":"img","url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="},
            "width":4,"height":4,"expectedRevision":npc.revision
        })).unwrap();
        let token: Value = client
            .call(
                "token.create",
                json!({
                    "mapId":map.map.id,"sourceKind":"npc","sourceId":npc.npc.id,
                    "x":0.25,"y":0.35,"expectedRevision":map.revision
                }),
            )
            .unwrap();
        let token_id = token["token"]["id"].as_str().unwrap().to_owned();
        let revision = token["revision"].as_u64().unwrap();
        let proposal = TokenProposal {
            map_id: map.map.id.clone(),
            token_id,
            expected_revision: revision,
            points: vec![Point::new(0.25, 0.35), Point::new(0.4, 0.5)],
        };
        let before: Value = client.call("history.status", json!({})).unwrap();
        let preview = client
            .token_preview(&proposal)
            .unwrap()
            .into_preview()
            .unwrap();
        assert_eq!(preview.ghost, Point::new(0.4, 0.5));
        let after_preview: Value = client.call("history.status", json!({})).unwrap();
        assert_eq!(before, after_preview);
        let result = client.move_token(proposal).unwrap();
        assert!(result.moved);
        assert_eq!(result.revision, revision + 1);
        let history: Value = client.call("history.status", json!({})).unwrap();
        assert_eq!(history["history"]["undoLabel"], "Move token");
        let _: Value = client
            .call("history.undo", json!({"expectedRevision":result.revision}))
            .unwrap();
        let tokens = client.tokens(&map.map.id).unwrap();
        assert_eq!((tokens.tokens[0].x, tokens.tokens[0].y), (0.25, 0.35));
        let shown = client
            .set_visibility(
                &map.map.id,
                tokens.revision,
                VisibilityTarget::Token {
                    token_id: tokens.tokens[0].id.clone(),
                },
                true,
                Some("Scout".into()),
            )
            .unwrap();
        let visibility = &shown.map.visibility.tokens[&tokens.tokens[0].id];
        assert!(visibility.visible);
        assert_eq!(visibility.public_label.as_deref(), Some("Scout"));
    }

    #[test]
    fn real_host_lifecycle_rejects_dirty_switch_and_restores_saved_package() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("synthetic.campaign");
        let mut client = Client::start().unwrap();
        assert!(client.inspect().unwrap().campaign.is_none());
        let created = client.new_campaign("Synthetic", 0, false).unwrap();
        let npc = client.create_npc("Mira", created.revision).unwrap();
        assert!(
            client
                .new_campaign("Rejected", npc.revision, false)
                .is_err()
        );
        assert!(client.inspect().unwrap().dirty);
        let saved = client.save_campaign(Some(&path), npc.revision).unwrap();
        assert!(!saved.dirty);
        let new = client.new_campaign("Other", saved.revision, false).unwrap();
        let reopened = client.open_campaign(&path, new.revision, true).unwrap();
        assert_eq!(reopened.campaign.unwrap().npcs[0].name, "Mira");
        assert!(!reopened.dirty);
    }

    #[test]
    fn real_host_presenter_holds_live_while_next_refreshes_and_restores() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("synthetic.campaign");
        let mut client = Client::start().unwrap();
        let created = client.new_campaign("Synthetic", 0, false).unwrap();
        let npc = client.create_npc("Mira", created.revision).unwrap();
        let updated = client
            .update_description(
                &npc.npc,
                npc.revision,
                "First public description",
                Some(json!([{"type":"p","children":[{"text":"PRIVATE_FIXTURE"}]}])),
            )
            .unwrap();
        let saved = client.save_campaign(Some(&path), updated.revision).unwrap();
        let status = client.presenter_status().unwrap();
        assert_eq!(client.presenter_live().unwrap(), None);
        let staged = client
            .stage(
                &status,
                StageSelection::Npc {
                    npc_id: updated.npc.id.clone(),
                },
            )
            .unwrap();
        let playing = client
            .presenter_action(&staged, PresenterAction::Play)
            .unwrap();
        let held = client.presenter_live().unwrap().unwrap();
        assert_eq!(held, playing.live);
        let paused = client
            .presenter_action(&playing, PresenterAction::Pause)
            .unwrap();
        assert_eq!(paused.status, Playback::Paused);
        assert!(
            client
                .update_description(&updated.npc, updated.revision, "Stale", None)
                .is_err()
        );
        let edited = client
            .update_description(
                &updated.npc,
                saved.revision,
                "Next public description",
                None,
            )
            .unwrap();
        let saved = client.save_campaign(None, edited.revision).unwrap();
        let paused = client.presenter_status().unwrap();
        assert_eq!(paused.live, held);
        assert_ne!(paused.next, held);
        assert_eq!(client.presenter_live().unwrap(), Some(held.clone()));
        let stopped = client
            .presenter_action(&paused, PresenterAction::Stop)
            .unwrap();
        assert_eq!(stopped.status, Playback::Stopped);
        assert_eq!(client.presenter_live().unwrap(), None);
        let other = client.new_campaign("Other", saved.revision, false).unwrap();
        let reopened = client.open_campaign(&path, other.revision, true).unwrap();
        assert_eq!(reopened.campaign.unwrap().npcs[0].notes, updated.npc.notes);
        let restored = client.presenter_status().unwrap();
        assert!(restored.checkpoint_paused);
        let played = client
            .presenter_action(&restored, PresenterAction::Play)
            .unwrap();
        assert_eq!(client.presenter_live().unwrap(), Some(held));
        let resumed = client
            .presenter_action(&played, PresenterAction::Resume)
            .unwrap();
        assert_eq!(resumed.live, paused.next);
        assert_eq!(client.presenter_live().unwrap(), Some(resumed.live.clone()));
        client
            .presenter_action(&resumed, PresenterAction::Stop)
            .unwrap();
    }
}
