//! Typed client for the existing, newline-delimited campaign JSON-RPC host.
//! The backend remains the sole authority for validation and persistence.

use crate::host_path::{in_macos_bundle, resolve_host_path};
use crate::host_transport::{Limits, RpcError, Transport, TransportError};
use crate::inventory_editor::InventorySubmission;
use crate::location_faction::{DossierKind, DossierSubmission, LocationSummary, NamedSummary};
use crate::map_authoring::{
    CreateSubmission as MapCreateSubmission, UpdateSubmission as MapUpdateSubmission,
};
use crate::player_layers_view::{
    Composition, DirectoryEntry, DirectoryKind, Presence, Spotlight, ViewHint,
};
use crate::presenter_controls::{LayerControls, LayerRequest};
use crate::workspace::{Action as WorkspaceAction, WorkspaceStatus};
use crate::{
    map_canvas::TokenProposal,
    maps::{
        FogMode, FogRect, MapList, MapResponse, MoveResponse, PreviewResponse, TokenList,
        VisibilityTarget,
    },
};
use crate::{session_editor::SessionSubmission, thread_editor::ThreadSubmission};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    process::Command,
};

const MAX_DIRECTORY_RELATION_SUMMARIES: usize = 256;
// The core limits each serialized base frame to 32 MiB. Reserve room for the
// directory envelope while counting its escaped entry JSON without allocation.
const MAX_PUBLIC_DIRECTORY_JSON_BYTES: usize = 32 * 1024 * 1024 - 128;

struct BoundedJsonWriter {
    bytes: usize,
}
impl std::io::Write for BoundedJsonWriter {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.bytes = self
            .bytes
            .checked_add(buffer.len())
            .filter(|size| *size <= MAX_PUBLIC_DIRECTORY_JSON_BYTES)
            .ok_or_else(|| std::io::Error::other("public directory JSON limit exceeded"))?;
        Ok(buffer.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

mod overview;
use overview::{OverviewState, SummaryMapList};

pub struct Client {
    transport: Transport,
    uncertain: Option<String>,
    unrecognized_ack: Option<String>,
    rejection: Option<RpcError>,
    unavailable: Option<String>,
    presenter_sidebar_support: Option<bool>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum OverviewView {
    Overview,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum SummaryView {
    Summary,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NewCampaign<'a> {
    response_view: OverviewView,
    name: &'a str,
    expected_revision: u64,
    discard_changes: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenCampaign<'a> {
    response_view: OverviewView,
    path: &'a Path,
    expected_revision: u64,
    discard_changes: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveCampaign<'a> {
    response_view: OverviewView,
    expected_revision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<&'a Path>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveCampaignCopy<'a> {
    path: &'a Path,
    expected_revision: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CampaignCopy {
    pub revision: u64,
    pub copy_path: PathBuf,
    pub asset_count: usize,
    pub database_version: i64,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    presentation: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryStatus {
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_label: Option<String>,
    pub redo_label: Option<String>,
    pub length: usize,
    pub cursor: usize,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryResponse {
    pub revision: u64,
    pub history: HistoryStatus,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryStep {
    pub revision: u64,
    pub label: String,
    pub history: HistoryStatus,
}

fn required_nullable<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(deserializer)
}
#[derive(Debug, Deserialize)]
pub struct CampaignState {
    pub revision: u64,
    pub dirty: bool,
    #[serde(deserialize_with = "required_nullable")]
    pub path: Option<PathBuf>,
    #[serde(deserialize_with = "required_nullable")]
    pub campaign: Option<CampaignOverview>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignOverview {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub statblock_field_set: Option<CampaignFieldSet>,
    pub npcs: Vec<NpcRecord>,
    #[serde(default)]
    pub locations: Vec<LocationSummary>,
    #[serde(default)]
    pub factions: Vec<FactionRegistryEntry>,
    #[serde(default, rename = "recordLifecycle")]
    pub record_lifecycle: LifecycleOverview,
    #[serde(default)]
    pub sessions: Vec<StorySummary>,
    #[serde(default)]
    pub threads: Vec<StorySummary>,
    #[serde(default)]
    pub items: Vec<ItemRegistryEntry>,
    #[serde(default)]
    pub maps: Vec<MapRegistryEntry>,
    #[serde(default)]
    pub creature_definitions: Vec<NamedSummary>,
    #[serde(default)]
    pub creature_instances: Vec<NamedSummary>,
    #[serde(default)]
    pub scenes: Vec<SceneRegistryEntry>,
}
/// Exact accepted campaign default, independent of individual record tags.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct CampaignFieldSet {
    pub id: String,
    pub version: u32,
}
impl CampaignFieldSet {
    pub fn label(&self) -> &'static str {
        if self.id == "dnd-5.5e" && self.version == 1 {
            "D&D 5.5e"
        } else {
            "Unrecognized field set (preserved as imported)"
        }
    }
}
/// GM-only complete retained faction identities and hierarchy. No public projection.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FactionRegistryEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub(crate) structure: Option<Value>,
}
/// Accepted GM metadata; public card remains an explicitly authored typed field.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemRegistryEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub public_card: Option<crate::public_card_editor::Card>,
}
/// Accepted GM map metadata only; no artwork or player projection retained.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapRegistryEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub location_ids: Vec<String>,
    #[serde(default)]
    pub pins: Vec<SessionPlacePinRegistryEntry>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionPlacePinRegistryEntry {
    pub id: String,
    pub label: String,
    pub location_id: String,
}
/// Private registry metadata from full campaign.inspect. Never retains
/// arbitrary scene artwork in the registry; scene.get has its own verifier.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneRegistryEntry {
    pub id: String,
    pub gm_name: String,
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    pub public_title: Option<String>,
    pub width: u32,
    pub height: u32,
}
#[derive(Clone, Debug, Deserialize)]
pub struct StorySummary {
    #[serde(default)]
    pub(crate) number: Option<u32>,
    #[serde(default)]
    pub(crate) date: Option<String>,
    #[serde(default)]
    pub(crate) previous: Option<bool>,
    #[serde(default)]
    pub(crate) status: Option<String>,
    #[serde(default)]
    pub(crate) origin: Option<String>,
    #[serde(default, rename = "originRef")]
    pub(crate) origin_ref: Option<crate::thread_origin_view::OriginRef>,
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub beats: Vec<crate::thread_origin_view::BeatChoice>,
    #[serde(default, rename = "publicCard")]
    pub public_card: Option<crate::public_card_editor::Card>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct LifecycleOverview {
    #[serde(default)]
    archived: Vec<ArchivedIdentity>,
}
#[derive(Clone, Debug, Deserialize)]
struct ArchivedIdentity {
    kind: String,
    id: String,
}
impl CampaignOverview {
    pub(crate) fn contains_record(
        &self,
        target: &crate::record_lifecycle_view::RecordTarget,
    ) -> bool {
        use crate::record_lifecycle_view::LifecycleKind as K;
        let id = &target.id;
        match target.kind {
            K::Npc => self.npcs.iter().any(|r| &r.id == id),
            K::Location => self.locations.iter().any(|r| &r.id == id),
            K::Faction => self.factions.iter().any(|r| &r.id == id),
            K::Thread => self.threads.iter().any(|r| &r.id == id),
            K::Session => self.sessions.iter().any(|r| &r.id == id),
            K::Map => self.maps.iter().any(|r| &r.id == id),
            K::Item => self.items.iter().any(|r| &r.id == id),
            K::CreatureDefinition => self.creature_definitions.iter().any(|r| &r.id == id),
            K::CreatureInstance => self.creature_instances.iter().any(|r| &r.id == id),
            K::Scene => self.scenes.iter().any(|r| &r.id == id),
        }
    }

    pub fn is_archived(&self, kind: &str, id: &str) -> bool {
        self.record_lifecycle
            .archived
            .iter()
            .any(|record| record.kind == kind && record.id == id)
    }

    /// Collect one bounded lifecycle slice for read-only registry projections.
    /// Returning `None` keeps callers from repeatedly scanning a large archive list.
    pub(crate) fn archived_ids(&self, limit: usize) -> Option<HashSet<(&str, &str)>> {
        if self.record_lifecycle.archived.len() > limit {
            return None;
        }
        Some(
            self.record_lifecycle
                .archived
                .iter()
                .map(|record| (record.kind.as_str(), record.id.as_str()))
                .collect(),
        )
    }
}

/// Accepted GM record snapshots remain lossless JSON so an older native
/// editor does not erase fields it doesn't know. Envelope keys are typed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LocationResponse {
    revision: u64,
    location: Value,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FactionResponse {
    revision: u64,
    faction: Value,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InventoryResponse {
    revision: u64,
    inventory: Value,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionResponse {
    revision: u64,
    session: Value,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThreadResponse {
    revision: u64,
    thread: Value,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ItemCatalog {
    pub revision: u64,
    pub items: Vec<CatalogItem>,
    pub item_fields: Vec<crate::item_editor::Definition>,
}
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct CatalogItem {
    pub id: String,
    pub name: String,
    pub values: std::collections::HashMap<String, Value>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ItemResponse {
    revision: u64,
    item: Value,
    #[serde(default)]
    item_fields: Option<Value>,
}
pub(crate) struct EditorRecord {
    pub revision: u64,
    pub record: Value,
    pub item_fields: Option<Value>,
}
#[derive(Deserialize)]
pub struct NpcResponse {
    pub revision: u64,
    pub npc: NpcRecord,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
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

/// Closed nonrecursive base frame. No composition can be nested here.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum PublicBaseFrame {
    Scene {
        title: Option<String>,
        width: u32,
        height: u32,
        #[serde(rename = "imageUrl")]
        image_url: String,
    },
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
        #[serde(
            default,
            deserialize_with = "crate::player_link_editor::location_summaries"
        )]
        links: Vec<crate::player_link_editor::Summary>,
    },
    Faction {
        name: String,
        description: String,
        #[serde(rename = "imageUrl")]
        image_url: Option<String>,
        #[serde(
            default,
            deserialize_with = "crate::player_link_editor::faction_summaries"
        )]
        links: Vec<crate::player_link_editor::Summary>,
    },
    Item {
        #[serde(deserialize_with = "crate::public_card_editor::title")]
        title: String,
        #[serde(deserialize_with = "crate::public_card_editor::description")]
        description: String,
    },
    Thread {
        #[serde(deserialize_with = "crate::public_card_editor::title")]
        title: String,
        #[serde(deserialize_with = "crate::public_card_editor::description")]
        description: String,
    },
    Inventory {
        inventory: PublicInventory,
    },
    Directory {
        #[serde(rename = "directoryKind")]
        directory_kind: DirectoryKind,
        entries: Vec<DirectoryEntry>,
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

/// Only a strictly tagged composition or nonrecursive base is accepted.
/// GM status, selectors, unknown fields and nested compositions fail closed.
#[derive(Clone, Debug, PartialEq)]
pub enum PublicFrame {
    Base(PublicBaseFrame),
    Composition(Composition<PublicBaseFrame>),
}

impl<'de> Deserialize<'de> for PublicFrame {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        enum Tag {
            Composition,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Composed {
            kind: Tag,
            base: PublicBaseFrame,
            spotlight: Option<Spotlight>,
            presence: Option<Presence>,
            hint: Option<ViewHint>,
            #[serde(default)]
            viewport: Option<crate::presenter_tabs::Viewport>,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Wire {
            Base(PublicBaseFrame),
            Composition(Composed),
        }
        Ok(match Wire::deserialize(d)? {
            Wire::Base(base) => {
                Self::validate_directory(&base).map_err(serde::de::Error::custom)?;
                Self::Base(base)
            }
            Wire::Composition(Composed {
                kind: Tag::Composition,
                base,
                spotlight,
                presence,
                hint,
                viewport,
            }) => {
                Self::validate_directory(&base).map_err(serde::de::Error::custom)?;
                if spotlight.is_none() && presence.is_none() && hint.is_none() && viewport.is_none()
                {
                    return Err(serde::de::Error::custom(
                        "Empty composition must use the base frame shape.",
                    ));
                }
                if viewport.is_some_and(|v| !v.valid(&base)) {
                    return Err(serde::de::Error::custom("Invalid public viewport."));
                }
                Self::Composition(Composition {
                    base,
                    spotlight,
                    presence,
                    hint,
                    viewport,
                })
            }
        })
    }
}

impl PublicFrame {
    fn validate_directory(base: &PublicBaseFrame) -> Result<(), String> {
        if let PublicBaseFrame::Directory {
            directory_kind,
            entries,
        } = base
        {
            // Count escaped typed JSON without allocating a second directory
            // string. Reserve space for the small enclosing frame object.
            serde_json::to_writer(&mut BoundedJsonWriter { bytes: 0 }, entries)
                .map_err(|_| "Public directory JSON budget exceeded.".to_owned())?;
            let mut summaries = 0usize;
            for entry in entries {
                if entry.links.is_empty() {
                    continue;
                }
                for link in &entry.links {
                    let valid = match directory_kind {
                        DirectoryKind::Factions => !matches!(
                            link.kind,
                            crate::player_link_editor::Relation::MapOf
                                | crate::player_link_editor::Relation::AppearsOn
                        ),
                        DirectoryKind::Locations => matches!(
                            link.kind,
                            crate::player_link_editor::Relation::MapOf
                                | crate::player_link_editor::Relation::AppearsOn
                        ),
                        DirectoryKind::Characters => false,
                    };
                    if !valid {
                        return Err(
                            "Public directory relationship kind does not match its directory."
                                .into(),
                        );
                    }
                }
                summaries = summaries
                    .checked_add(entry.links.len())
                    .filter(|n| *n <= MAX_DIRECTORY_RELATION_SUMMARIES)
                    .ok_or("Directory relationship summary limit exceeded.")?;
            }
        }
        Ok(())
    }

    pub fn has_hint(&self) -> bool {
        matches!(self, Self::Composition(composition) if composition.hint.is_some())
    }

    pub(crate) fn viewport(&self) -> Option<crate::presenter_tabs::Viewport> {
        match self {
            Self::Composition(c) => c.viewport,
            _ => None,
        }
    }

    pub fn base(&self) -> &PublicBaseFrame {
        match self {
            Self::Base(base) => base,
            Self::Composition(composition) => &composition.base,
        }
    }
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
    Scene {
        #[serde(rename = "sceneId")]
        scene_id: String,
    },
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
    Item {
        #[serde(rename = "itemId")]
        item_id: String,
    },
    Thread {
        #[serde(rename = "threadId")]
        thread_id: String,
    },
    Inventory {},
    Directory {
        #[serde(rename = "directoryKind")]
        directory_kind: DirectoryKind,
    },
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

fn hint_remaining<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    let remaining = Option::<u64>::deserialize(d)?;
    if remaining.is_some_and(|ms| ms > 4000) {
        return Err(serde::de::Error::custom(
            "Invalid available-views countdown.",
        ));
    }
    Ok(remaining)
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
    #[serde(default)]
    pub(crate) tabs: crate::presenter_tabs::Tabs,
    #[serde(default)]
    pub live_layers: LayerControls,
    #[serde(default)]
    pub next_layers: LayerControls,
    #[serde(default, deserialize_with = "hint_remaining")]
    pub live_hint_remaining_ms: Option<u64>,
    #[serde(default, deserialize_with = "hint_remaining")]
    pub next_hint_remaining_ms: Option<u64>,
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
    #[cfg(test)]
    pub fn start() -> Result<Self, String> {
        Self::start_with(None)
    }

    pub(crate) fn start_monitored(
        permit: crate::host_transport::SpawnPermit,
    ) -> Result<Self, String> {
        Self::start_with(Some(permit))
    }

    fn start_with(permit: Option<crate::host_transport::SpawnPermit>) -> Result<Self, String> {
        let executable = format!("campaign{}", std::env::consts::EXE_SUFFIX);
        let current_exe = match std::env::current_exe() {
            Ok(path) => Some(path),
            Err(error) if cfg!(target_os = "macos") => {
                return Err(format!(
                    "Could not locate the current application executable: {error}"
                ));
            }
            // Retain historical unbundled Linux/Windows fallback when the
            // OS cannot report the process path.
            Err(_) => None,
        };
        let installed = current_exe.as_deref().is_some_and(in_macos_bundle);
        let path = resolve_host_path(
            current_exe.as_deref(),
            std::env::var_os("CAMPAIGN_HOST"),
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/debug")
                .join(&executable),
            &executable,
            |path| crate::host_path::is_host_file(path, installed),
        )?;
        let mut command = Command::new(&path);
        command.arg("serve");
        let transport = match permit {
            Some(permit) => Transport::spawn_monitored(&mut command, Limits::default(), permit),
            None => Transport::spawn(&mut command, Limits::default()),
        }
        .map_err(|error| {
            format!(
                "Could not start {}: {error:?}. {}",
                path.display(),
                if installed {
                    "Restore the original app bundle or rebuild it."
                } else {
                    "Build campaign-cli or set CAMPAIGN_HOST."
                }
            )
        })?;
        Ok(Self {
            transport,
            uncertain: None,
            unrecognized_ack: None,
            rejection: None,
            unavailable: None,
            presenter_sidebar_support: None,
        })
    }

    #[cfg(all(test, unix))]
    pub fn scripted_test_host(script: &str) -> Self {
        let mut command = Command::new("sh");
        command.arg("-c").arg(script);
        Self {
            transport: Transport::spawn(&mut command, Limits::default()).unwrap(),
            uncertain: None,
            unrecognized_ack: None,
            rejection: None,
            unavailable: None,
            presenter_sidebar_support: None,
        }
    }

    pub fn take_uncertain(&mut self) -> Option<String> {
        self.uncertain.take()
    }
    pub fn take_unavailable(&mut self) -> Option<String> {
        self.unavailable.take()
    }
    pub fn take_rejection(&mut self) -> Option<RpcError> {
        self.rejection.take()
    }
    pub(crate) fn last_rejection(&self) -> Option<&RpcError> {
        self.rejection.as_ref()
    }

    pub(crate) fn require_reconcile(&mut self, method: &str) {
        self.unrecognized_ack = Some(method.to_owned());
    }

    pub fn take_unrecognized_ack(&mut self) -> Option<String> {
        self.unrecognized_ack.take()
    }

    // Unknown methods conservatively require reconciliation after malformed
    // successful responses. Only the explicit discovery queries can safely
    // reject unsupported result shapes without treating them as mutations.
    fn mutation(method: &str) -> bool {
        !matches!(
            method,
            "system.describe"
                | "operation.status"
                | "state.subscribe"
                | "state.events"
                | "campaign.inspect"
                | "recovery.inspect"
                | "recovery.readDraft"
                | "recovery.autoList"
                | "workspace.status"
                | "asset.prepareImage"
                | "npc.list"
                | "npc.get"
                | "presentation.npc"
                | "location.list"
                | "location.get"
                | "presentation.location"
                | "knowledge.list"
                | "knowledge.get"
                | "playerLink.list"
                | "faction.list"
                | "faction.get"
                | "faction.members"
                | "presentation.faction"
                | "presentation.status"
                | "presentation.live"
                | "presentation.noteImage.preview"
                | "presentation.tabs.navigation"
                | "inventory.get"
                | "presentation.inventory"
                | "item.list"
                | "item.get"
                | "thread.list"
                | "thread.get"
                | "thread.origin.get"
                | "record.publicCard.get"
                | "session.list"
                | "session.get"
                | "session.references"
                | "session.backlinks"
                | "record.search"
                | "record.references"
                | "record.backlinks"
                | "record.lifecycle.get"
                | "record.lifecycle.list"
                | "record.deletePreview"
                | "session.places"
                | "session.placeBacklinks"
                | "map.list"
                | "map.get"
                | "map.thumbnail"
                | "map.snap"
                | "map.measure"
                | "template.preview"
                | "template.list"
                | "template.get"
                | "scene.list"
                | "scene.get"
                | "creature.definition.list"
                | "creature.definition.get"
                | "creature.instance.list"
                | "creature.instance.get"
                | "token.list"
                | "token.get"
                | "token.previewMove"
                | "history.status"
        )
    }

    pub(crate) fn call<P: Serialize, T: DeserializeOwned>(
        &mut self,
        method: &str,
        params: P,
    ) -> Result<T, String> {
        if let Some(error) = &self.uncertain {
            return Err(format!(
                "Host outcome uncertain: {error}. No automatic retry."
            ));
        }
        match self.transport.call::<_, Value>(method, params) {
            Ok(value) => serde_json::from_value(value).map_err(|error| {
                if Self::mutation(method) {
                    // The valid response envelope acknowledged a mutation.
                    // Its typed data is unsupported: require reconciliation,
                    // not replay. Read-only unknown public shapes do not
                    // poison the live control-only Stop path.
                    self.unrecognized_ack = Some(method.to_owned());
                    format!("Host acknowledged {method}, but its result is unsupported: {error}")
                } else {
                    format!("Unsupported response for {method}: {error}")
                }
            }),
            Err(TransportError::BeforeSend(error)) => {
                if self.transport.is_closed() {
                    self.unavailable = Some(error.clone());
                }
                Err(format!("{method}: {error}"))
            }
            Err(TransportError::Rejected(error)) => {
                let details = error.data.as_ref();
                let code = details
                    .and_then(|d| d.get("code"))
                    .and_then(Value::as_str)
                    .unwrap_or("rpc");
                let action = details
                    .and_then(|d| d.get("action"))
                    .and_then(Value::as_str);
                let expected = details
                    .and_then(|d| d.get("expectedRevision"))
                    .and_then(Value::as_u64);
                let actual = details
                    .and_then(|d| d.get("actualRevision"))
                    .and_then(Value::as_u64);
                let path = details
                    .and_then(|d| d.get("publishedPath"))
                    .and_then(Value::as_str);
                let mut message = format!("{method}: {} ({code}, {})", error.message, error.code);
                if let Some(action) = action {
                    message.push_str(&format!(" Action: {action}."));
                }
                if let (Some(expected), Some(actual)) = (expected, actual) {
                    message.push_str(&format!(" Expected revision {expected}; actual {actual}."));
                }
                if let Some(path) = path {
                    message.push_str(&format!(
                        " Published package: {path}. Draft remains unsaved."
                    ));
                }
                if self.rejection.is_none() {
                    self.rejection = Some(error);
                }
                Err(message)
            }
            Err(TransportError::Uncertain(error)) => {
                self.uncertain = Some(error.clone());
                Err(format!(
                    "Host outcome uncertain for {method}: {error}. No automatic retry."
                ))
            }
        }
    }

    pub(crate) fn image_job(
        &mut self,
        request: &crate::image_jobs::Request,
    ) -> Result<crate::image_jobs::Reply, crate::image_jobs::Failure> {
        use crate::image_jobs::Failure;
        if let Some(error) = &self.uncertain {
            return Err(Failure::Uncertain(error.clone()));
        }
        let params = if request.method() == "operation.start" {
            let bytes = crate::file_picker::read_image_for_prepare_literal(
                &std::path::PathBuf::from(&request.ticket().scope().source_path),
            )
            .map_err(Failure::BeforeSend)?;
            serde_json::to_value(request.start_params(&bytes).map_err(Failure::BeforeSend)?)
        } else {
            serde_json::to_value(
                request
                    .identity_params()
                    .ok_or_else(|| Failure::BeforeSend("Missing operation identity.".into()))?,
            )
        }
        .map_err(|e| Failure::BeforeSend(e.to_string()))?;
        match self.transport.call::<_, Value>(request.method(), params) {
            Ok(value) => request.decode(value).map_err(Failure::Unsupported),
            Err(TransportError::BeforeSend(error)) => {
                if self.transport.is_closed() {
                    self.unavailable = Some(error.clone());
                }
                Err(Failure::BeforeSend(error))
            }
            Err(TransportError::Rejected(error)) => {
                let code = error
                    .data
                    .as_ref()
                    .and_then(|d| d.get("code"))
                    .and_then(Value::as_str)
                    .unwrap_or("rpc")
                    .to_owned();
                Err(Failure::Rejected {
                    code,
                    message: error.message,
                })
            }
            Err(TransportError::Uncertain(error)) => {
                self.uncertain = Some(error.clone());
                Err(Failure::Uncertain(error))
            }
        }
    }

    pub fn inspect(&mut self) -> Result<CampaignState, String> {
        self.call::<_, OverviewState>(
            "campaign.inspect",
            json!({"responseView":OverviewView::Overview}),
        )
        .map(Into::into)
    }

    pub fn new_campaign(
        &mut self,
        name: &str,
        revision: u64,
        discard_changes: bool,
    ) -> Result<CampaignState, String> {
        self.call::<_, OverviewState>(
            "campaign.new",
            NewCampaign {
                response_view: OverviewView::Overview,
                name,
                expected_revision: revision,
                discard_changes,
            },
        )
        .map(Into::into)
    }

    pub fn open_campaign(
        &mut self,
        path: &Path,
        revision: u64,
        discard_changes: bool,
    ) -> Result<CampaignState, String> {
        self.call::<_, OverviewState>(
            "campaign.open",
            OpenCampaign {
                response_view: OverviewView::Overview,
                path,
                expected_revision: revision,
                discard_changes,
            },
        )
        .map(Into::into)
    }

    pub(crate) fn close_campaign(
        &mut self,
        revision: u64,
        discard_changes: bool,
    ) -> Result<CampaignState, String> {
        let raw: Value = self.call(
            "campaign.close",
            json!({"expectedRevision":revision,"discardChanges":discard_changes}),
        )?;
        if raw.as_object().is_none_or(|o| o.len() != 4)
            || raw.get("revision").and_then(Value::as_u64) != revision.checked_add(1)
            || raw.get("dirty") != Some(&Value::Bool(false))
            || raw.get("path") != Some(&Value::Null)
            || raw.get("campaign") != Some(&Value::Null)
        {
            self.require_reconcile("campaign.close");
            return Err(
                "Unexpected Close acknowledgement; refresh explicitly, never retry.".into(),
            );
        }
        serde_json::from_value(raw).map_err(|error| {
            self.require_reconcile("campaign.close");
            error.to_string()
        })
    }

    pub fn save_campaign(
        &mut self,
        path: Option<&Path>,
        revision: u64,
    ) -> Result<CampaignState, String> {
        self.call::<_, OverviewState>(
            "campaign.save",
            SaveCampaign {
                response_view: OverviewView::Overview,
                path,
                expected_revision: revision,
            },
        )
        .map(Into::into)
    }

    pub fn save_copy(&mut self, path: &Path, revision: u64) -> Result<CampaignCopy, String> {
        self.call(
            "campaign.saveCopy",
            SaveCampaignCopy {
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

    fn dossier_call(
        &mut self,
        kind: DossierKind,
        method: &str,
        params: Value,
    ) -> Result<EditorRecord, String> {
        match kind {
            DossierKind::Location => {
                let value: LocationResponse = self.call(method, params)?;
                Ok(EditorRecord {
                    revision: value.revision,
                    record: value.location,
                    item_fields: None,
                })
            }
            DossierKind::Faction => {
                let value: FactionResponse = self.call(method, params)?;
                Ok(EditorRecord {
                    revision: value.revision,
                    record: value.faction,
                    item_fields: None,
                })
            }
        }
    }

    pub(crate) fn dossier(&mut self, kind: DossierKind, id: &str) -> Result<EditorRecord, String> {
        let (method, params) = match kind {
            DossierKind::Location => ("location.get", json!({"locationId":id})),
            DossierKind::Faction => ("faction.get", json!({"factionId":id})),
        };
        self.dossier_call(kind, method, params)
    }

    pub(crate) fn create_dossier(
        &mut self,
        kind: DossierKind,
        name: &str,
        revision: u64,
    ) -> Result<EditorRecord, String> {
        let method = match kind {
            DossierKind::Location => "location.create",
            DossierKind::Faction => "faction.create",
        };
        self.dossier_call(
            kind,
            method,
            json!({"name":name,"expectedRevision":revision}),
        )
    }

    pub(crate) fn create_child_location(
        &mut self,
        parent_id: &str,
        name: &str,
        revision: u64,
    ) -> Result<EditorRecord, String> {
        self.dossier_call(
            DossierKind::Location,
            "location.create",
            json!({"name":name,"parentId":parent_id,"expectedRevision":revision}),
        )
    }

    pub(crate) fn update_dossier(
        &mut self,
        submission: &DossierSubmission,
    ) -> Result<EditorRecord, String> {
        self.dossier_call(
            submission.kind,
            submission.kind.update_method(),
            submission.params(),
        )
    }
    pub(crate) fn inventory(&mut self) -> Result<EditorRecord, String> {
        let value: InventoryResponse = self.call("inventory.get", json!({}))?;
        Ok(EditorRecord {
            revision: value.revision,
            record: value.inventory,
            item_fields: None,
        })
    }
    pub(crate) fn update_inventory(
        &mut self,
        submission: &InventorySubmission,
    ) -> Result<EditorRecord, String> {
        let value: InventoryResponse = self.call("inventory.update", submission.params())?;
        Ok(EditorRecord {
            revision: value.revision,
            record: value.inventory,
            item_fields: None,
        })
    }

    #[cfg(test)]
    pub(crate) fn history_step_for_test(&mut self, redo: bool, revision: u64) -> Value {
        self.call(
            if redo { "history.redo" } else { "history.undo" },
            json!({"expectedRevision":revision}),
        )
        .unwrap()
    }
    pub(crate) fn item_catalog(&mut self) -> Result<ItemCatalog, String> {
        self.call("item.list", json!({}))
    }
    fn item_call(&mut self, method: &str, params: Value) -> Result<EditorRecord, String> {
        let response: ItemResponse = self.call(method, params)?;
        Ok(EditorRecord {
            revision: response.revision,
            record: response.item,
            item_fields: response.item_fields,
        })
    }
    pub(crate) fn item(&mut self, id: &str) -> Result<EditorRecord, String> {
        self.item_call("item.get", json!({"itemId":id}))
    }
    pub(crate) fn create_item(
        &mut self,
        name: &str,
        revision: u64,
    ) -> Result<EditorRecord, String> {
        self.item_call(
            "item.create",
            json!({"name":name,"expectedRevision":revision}),
        )
    }
    pub(crate) fn update_item(
        &mut self,
        submission: &crate::item_editor::ItemSubmission,
    ) -> Result<EditorRecord, String> {
        self.item_call("item.update", submission.params())
    }
    fn session_call(&mut self, method: &str, params: Value) -> Result<EditorRecord, String> {
        let response: SessionResponse = self.call(method, params)?;
        Ok(EditorRecord {
            revision: response.revision,
            record: response.session,
            item_fields: None,
        })
    }
    fn thread_call(&mut self, method: &str, params: Value) -> Result<EditorRecord, String> {
        let response: ThreadResponse = self.call(method, params)?;
        Ok(EditorRecord {
            revision: response.revision,
            record: response.thread,
            item_fields: None,
        })
    }
    pub(crate) fn session(&mut self, id: &str) -> Result<EditorRecord, String> {
        self.session_call("session.get", json!({"sessionId":id}))
    }
    pub(crate) fn session_places(
        &mut self,
        id: &str,
    ) -> Result<Option<crate::session_places_view::PlacesInspection>, String> {
        let had_rejection = self.rejection.is_some();
        match self.call("session.places", json!({"sessionId":id})) {
            Ok(inspection) => Ok(Some(inspection)),
            Err(_)
                if !had_rejection && self.rejection.as_ref().is_some_and(|e| e.code == -32601) =>
            {
                self.rejection.take();
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }
    pub(crate) fn edit_session_place(
        &mut self,
        submission: &crate::session_places_view::Submission,
    ) -> Result<EditorRecord, String> {
        self.session_call(submission.method(), submission.params())
    }
    pub(crate) fn public_card(
        &mut self,
        target: &crate::public_card_editor::Target,
    ) -> Result<Option<crate::public_card_editor::Inspection>, String> {
        let had_rejection = self.rejection.is_some();
        match self.call("record.publicCard.get", json!({"target":target})) {
            Ok(inspection) => Ok(Some(inspection)),
            Err(_)
                if !had_rejection && self.rejection.as_ref().is_some_and(|e| e.code == -32601) =>
            {
                self.rejection.take();
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }
    pub(crate) fn edit_public_card(
        &mut self,
        submission: &crate::public_card_editor::Submission,
    ) -> Result<crate::public_card_editor::Inspection, String> {
        self.call(submission.method(), submission.params())
    }
    pub(crate) fn thread(&mut self, id: &str) -> Result<EditorRecord, String> {
        self.thread_call("thread.get", json!({"threadId":id}))
    }
    pub(crate) fn thread_origin(
        &mut self,
        id: &str,
    ) -> Result<Option<crate::thread_origin_view::OriginInspection>, String> {
        let had_rejection = self.rejection.is_some();
        match self.call("thread.origin.get", json!({"threadId":id})) {
            Ok(inspection) => Ok(Some(inspection)),
            Err(_error)
                if !had_rejection && self.rejection.as_ref().is_some_and(|e| e.code == -32601) =>
            {
                self.rejection.take();
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }
    pub(crate) fn capture_session(
        &mut self,
        submission: &crate::session_editor::CaptureSubmission,
    ) -> Result<EditorRecord, String> {
        self.session_call("session.capture", submission.params())
    }
    pub(crate) fn create_session(
        &mut self,
        title: &str,
        revision: u64,
    ) -> Result<EditorRecord, String> {
        self.session_call(
            "session.create",
            json!({"title":title,"expectedRevision":revision}),
        )
    }
    pub(crate) fn create_thread(
        &mut self,
        title: &str,
        revision: u64,
    ) -> Result<EditorRecord, String> {
        self.thread_call(
            "thread.create",
            json!({"title":title,"expectedRevision":revision}),
        )
    }
    pub(crate) fn update_session(
        &mut self,
        submission: &SessionSubmission,
    ) -> Result<EditorRecord, String> {
        self.session_call("session.update", submission.params())
    }
    pub(crate) fn update_thread(
        &mut self,
        submission: &ThreadSubmission,
    ) -> Result<EditorRecord, String> {
        self.thread_call("thread.update", submission.params())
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
        self.update_npc_presentation(&npc.id, revision, None, presentation, notes)
    }

    /// Full exact accepted NPC presentation candidate from the combined GM
    /// owner draft. The core validates typed values and revision normally.
    pub(crate) fn update_npc_presentation(
        &mut self,
        npc_id: &str,
        revision: u64,
        name: Option<&str>,
        presentation: Value,
        notes: Option<Value>,
    ) -> Result<NpcResponse, String> {
        if !presentation.is_object() {
            return Err("Invalid NPC presentation candidate.".into());
        }
        self.call(
            "npc.update",
            UpdateNpc {
                npc_id,
                expected_revision: revision,
                name,
                presentation,
                notes,
            },
        )
    }

    pub fn workspace_status(&mut self) -> Result<WorkspaceStatus, String> {
        self.call("workspace.status", json!({}))
    }

    pub fn history_status(&mut self) -> Result<HistoryResponse, String> {
        self.call("history.status", json!({}))
    }
    pub fn history_step(&mut self, redo: bool, revision: u64) -> Result<HistoryStep, String> {
        self.call(
            if redo { "history.redo" } else { "history.undo" },
            json!({"expectedRevision":revision}),
        )
    }
    pub fn map_display_edit(
        &mut self,
        submission: &crate::map_display_tools::Submission,
    ) -> Result<MapResponse, String> {
        self.call(submission.command.method(), submission.command.params())
    }
    pub fn map_measure_display(
        &mut self,
        request: &crate::map_display_tools::MeasureRequest,
    ) -> Result<crate::map_display_tools::MeasureResult, String> {
        self.call(
            crate::map_display_tools::MeasureRequest::METHOD,
            &request.params,
        )
    }
    pub fn create_map(&mut self, candidate: &MapCreateSubmission) -> Result<MapResponse, String> {
        self.call(MapCreateSubmission::METHOD, &candidate.params)
    }
    pub fn update_map(&mut self, candidate: &MapUpdateSubmission) -> Result<MapResponse, String> {
        self.call(MapUpdateSubmission::METHOD, &candidate.params)
    }
    pub fn map_list(&mut self) -> Result<MapList, String> {
        self.call::<_, SummaryMapList>("map.list", json!({"responseView":SummaryView::Summary}))
            .map(Into::into)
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

    /// Capability discovery is lazy on explicit sidebar action and cached
    /// only within this owned host process. Missing/malformed support never
    /// authorizes an unknown workspace action.
    pub(crate) fn supports_presenter_sidebar(&mut self) -> Result<bool, String> {
        if let Some(supported) = self.presenter_sidebar_support {
            return Ok(supported);
        }
        let described: Value = self.call("system.describe", json!({}))?;
        let supported = crate::workspace_sidebar::supported(&described);
        self.presenter_sidebar_support = Some(supported);
        Ok(supported)
    }
    pub(crate) fn workspace_apply_raw(
        &mut self,
        status: &WorkspaceStatus,
        action: WorkspaceAction,
    ) -> Result<Value, String> {
        self.call(
            "workspace.apply",
            WorkspaceInput {
                campaign_id: &status.campaign_id,
                expected_workspace_revision: status.workspace_revision,
                action,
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

    pub(crate) fn scenes(&mut self) -> Result<crate::scene_editor::Directory, String> {
        self.call("scene.list", json!({}))
    }
    pub(crate) fn scene(&mut self, id: &str) -> Result<crate::scene_editor::Response, String> {
        self.call("scene.get", json!({"sceneId":id}))
    }
    pub(crate) fn apply_scene(
        &mut self,
        submission: &crate::scene_editor::Submission,
    ) -> Result<crate::scene_editor::Response, String> {
        self.call(submission.method(), &submission.params)
    }

    pub fn presenter_status(&mut self) -> Result<PresenterStatus, String> {
        self.call("presentation.status", json!({}))
    }
    pub(crate) fn apply_tabs(
        &mut self,
        request: &crate::presenter_tabs::Request,
    ) -> Result<PresenterStatus, String> {
        self.call(crate::presenter_tabs::Request::METHOD, request)
    }
    pub(crate) fn heartbeat(
        &mut self,
        request: &crate::presenter_heartbeat::Request,
    ) -> Result<crate::presenter_heartbeat::Ack, String> {
        self.call(crate::presenter_heartbeat::Request::METHOD, request)
    }

    pub(crate) fn state_subscribe(
        &mut self,
    ) -> Result<crate::host_reconciliation::Baseline, String> {
        self.call("state.subscribe", json!({}))
    }

    pub(crate) fn state_events(
        &mut self,
        pull: &crate::host_reconciliation::Pull<'_>,
    ) -> Result<crate::host_reconciliation::Page, String> {
        self.call("state.events", pull)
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

    pub fn apply_layers(&mut self, request: &LayerRequest) -> Result<PresenterStatus, String> {
        self.call(LayerRequest::METHOD, request)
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
        let _ = self.transport.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_inspection_requires_explicit_nullable_path_and_campaign() {
        assert!(
            serde_json::from_value::<CampaignState>(
                json!({"revision":0,"dirty":false,"path":null,"campaign":null})
            )
            .is_ok()
        );
        assert!(
            serde_json::from_value::<CampaignState>(
                json!({"revision":0,"dirty":false,"campaign":null})
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<CampaignState>(
                json!({"revision":0,"dirty":false,"path":null})
            )
            .is_err()
        );
    }

    #[cfg(unix)]
    #[test]
    fn compact_response_requires_view_and_marks_unrecognized_mutation() {
        for wrong in [
            json!({"revision":0,"dirty":false,"path":null,"campaign":null}),
            json!({"view":"summary","revision":0,"dirty":false,"path":null,"campaign":null}),
            json!({"view":"overview","revision":0,"dirty":false,"path":null}),
            json!({"view":"overview","revision":0,"dirty":false,"path":null,
                "campaign":{"id":"missing-collections","name":"Synthetic","npcs":[]}}),
        ] {
            for mutation in [false, true] {
                let method = if mutation {
                    "campaign.new"
                } else {
                    "campaign.inspect"
                };
                let script = format!(
                    "IFS= read -r line; case \"$line\" in *'\"responseView\":\"overview\"'*) ;; *) exit 91;; esac; printf '%s\n' '{}'\n",
                    json!({"jsonrpc":"2.0","id":1,"result":wrong})
                );
                let mut client = Client::scripted_test_host(&script);
                let result = if mutation {
                    client.new_campaign("Synthetic", 0, false)
                } else {
                    client.inspect()
                };
                assert!(result.is_err(), "{method}: {wrong}");
                assert_eq!(
                    client.take_unrecognized_ack().as_deref(),
                    mutation.then_some(method)
                );
            }
        }
        let mut client = Client::scripted_test_host(
            r#"IFS= read -r line
case "$line" in *'"responseView":"summary"'*) ;; *) exit 91;; esac
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"view":"overview","revision":0,"maps":[]}}'
"#,
        );
        assert!(client.map_list().is_err());
        assert!(client.take_unrecognized_ack().is_none());
    }

    #[test]
    fn current_host_discovery_matches_conservative_mutation_classifier() {
        assert!(Client::mutation("future.unknown.method"));
        if std::env::var_os("CAMPAIGN_HOST").is_none() {
            return;
        }
        let mut client = Client::start().unwrap();
        let described: Value = client.call("system.describe", json!({})).unwrap();
        for method in described["queries"].as_array().unwrap() {
            assert!(!Client::mutation(method.as_str().unwrap()), "{method}");
        }
        for method in described["mutations"].as_array().unwrap() {
            assert!(Client::mutation(method.as_str().unwrap()), "{method}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn malformed_success_marks_mutations_but_not_explicit_read_only_queries() {
        for (method, mutating) in [
            ("recovery.autoList", false),
            ("recovery.autoCheckpoint", true),
            ("creature.definition.create", true),
            ("creature.instance.create", true),
            ("creature.instance.update", true),
            ("token.create", true),
            ("token.remove", true),
            ("future.unknown.method", true),
            ("presentation.live", false),
            ("creature.definition.list", false),
        ] {
            let mut c = Client::scripted_test_host(
                r#"IFS= read -r line
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"unsupported":true}}'
"#,
            );
            let result: Result<crate::creature_catalog_view::DefinitionReply, String> =
                c.call(method, json!({}));
            assert!(result.is_err());
            assert_eq!(
                c.take_unrecognized_ack().as_deref(),
                mutating.then_some(method)
            );
        }
    }

    #[test]
    fn explicit_item_thread_public_wire_is_text_only_and_bounded() {
        use serde_json::json;
        for kind in ["item", "thread"] {
            let valid =
                json!({"kind":kind,"title":"Public cue","description":"Literal <img>\ntext"});
            assert!(serde_json::from_value::<PublicFrame>(valid.clone()).is_ok());
            assert!(
                serde_json::from_value::<crate::player_layers_view::Spotlight>(valid.clone())
                    .is_ok()
            );
            for (key, value) in [
                ("imageUrl", json!("data:image/png;base64,private")),
                ("id", json!("private")),
                ("revealed", json!(true)),
                ("privateNotes", json!("secret")),
            ] {
                let mut bad = valid.clone();
                bad[key] = value;
                assert!(serde_json::from_value::<PublicFrame>(bad.clone()).is_err());
                assert!(
                    serde_json::from_value::<crate::player_layers_view::Spotlight>(bad).is_err()
                );
            }
            let mut bad = valid.clone();
            bad["title"] = json!("bad\nline");
            assert!(serde_json::from_value::<PublicFrame>(bad.clone()).is_err());
            assert!(serde_json::from_value::<crate::player_layers_view::Spotlight>(bad).is_err());
            let composed = json!({"kind":"composition","base":valid,"spotlight":null,"presence":null,"hint":null,"viewport":{"kind":"scroll","position":0.5}});
            assert!(serde_json::from_value::<PublicFrame>(composed).is_ok());
        }
    }
    #[cfg(unix)]
    #[test]
    fn published_not_adopted_rejection_preserves_structured_path_and_is_not_uncertain() {
        let mut client = Client::scripted_test_host(
            r#"IFS= read -r line
printf '%s\n' '{"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"Package published but not adopted","data":{"code":"published_not_adopted","message":"Draft remains unsaved","publishedPath":"/tmp/synthetic-published.campaign"}}}'
"#,
        );
        let error = client
            .save_campaign(Some(Path::new("/tmp/synthetic-published.campaign")), 2)
            .unwrap_err();
        assert!(error.contains("published_not_adopted"));
        assert!(error.contains("/tmp/synthetic-published.campaign"));
        assert!(error.contains("Draft remains unsaved"));
        let rejection = client.take_rejection().unwrap();
        assert_eq!(
            rejection.data.unwrap()["publishedPath"],
            "/tmp/synthetic-published.campaign"
        );
        assert!(client.take_uncertain().is_none());
    }

    #[test]
    fn combined_npc_description_and_notes_are_one_undoable_host_edit() {
        let mut client = Client::start().unwrap();
        let revision = client
            .new_campaign("Combined NPC synthetic", 0, false)
            .unwrap()
            .revision;
        let created = client.create_npc("Scout", revision).unwrap();
        let notes = json!([{"type":"p","children":[{"text":"Private clue","bold":true,"futureMark":{"keep":true}}]}]);
        let updated = client
            .update_description(
                &created.npc,
                created.revision,
                "Public clue",
                Some(notes.clone()),
            )
            .unwrap();
        assert_eq!(updated.revision, created.revision + 1);
        assert_eq!(updated.npc.public_description(), "Public clue");
        assert_eq!(updated.npc.notes, notes);
        let _: Value = client
            .call("history.undo", json!({"expectedRevision":updated.revision}))
            .unwrap();
        let restored = client.npc(&created.npc.id).unwrap();
        assert_eq!(restored.npc.notes, created.npc.notes);
        assert_eq!(restored.npc.presentation, created.npc.presentation);
        let _: Value = client
            .call(
                "history.redo",
                json!({"expectedRevision":restored.revision}),
            )
            .unwrap();
        let redone = client.npc(&created.npc.id).unwrap();
        assert_eq!(redone.npc.public_description(), "Public clue");
        assert_eq!(redone.npc.notes, notes);
    }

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
    fn public_directories_accept_safe_links_and_reject_wrong_scope_or_private_shapes() {
        for directory_kind in ["factions", "locations", "characters"] {
            let old = json!({
                "kind":"directory","directoryKind":directory_kind,"entries":[
                    {"name":"A","description":"","imageUrl":null}
                ]
            });
            let old_frame: PublicFrame = serde_json::from_value(old).unwrap();
            let PublicBaseFrame::Directory { entries, .. } = old_frame.base() else {
                panic!("expected directory")
            };
            assert!(entries[0].links.is_empty());
        }

        let safe = json!({
            "kind":"directory","directoryKind":"factions","entries":[
                {"name":"A","description":"","imageUrl":null,"links":[
                    {"kind":"ally","name":"B"},
                    {"kind":"member","name":"Guide"}
                ]}
            ]
        });
        assert!(serde_json::from_value::<PublicFrame>(safe).is_ok());
        let safe_location = json!({
            "kind":"directory","directoryKind":"locations","entries":[
                {"name":"Harbor","description":"","imageUrl":null,"links":[
                    {"kind":"mapOf","name":"Public Atlas"},
                    {"kind":"appearsOn","name":"Public Atlas"}
                ]}
            ]
        });
        assert!(serde_json::from_value::<PublicFrame>(safe_location).is_ok());
        let over_budget = json!({
            "kind":"directory","directoryKind":"locations","entries":
                (0..5).map(|i| json!({"name":format!("Harbor {i}"),"description":"","imageUrl":null,"links":
                    (0..64).map(|_| json!({"kind":"mapOf","name":"Public Atlas"})).collect::<Vec<_>>()
                })).collect::<Vec<_>>()
        });
        assert!(serde_json::from_value::<PublicFrame>(over_budget).is_err());
        for count in [0, 65] {
            let invalid = json!({
                "kind":"directory","directoryKind":"locations","entries":[
                    {"name":"Harbor","description":"","imageUrl":null,"links":
                        (0..count).map(|_| json!({"kind":"mapOf","name":"Public Atlas"})).collect::<Vec<_>>()
                    }
                ]
            });
            assert!(serde_json::from_value::<PublicFrame>(invalid).is_err());
        }
        let wrong_scope = json!({
            "kind":"directory","directoryKind":"characters","entries":[
                {"name":"A","description":"","imageUrl":null,"links":[{"kind":"ally","name":"B"}]}
            ]
        });
        assert!(serde_json::from_value::<PublicFrame>(wrong_scope).is_err());
        for (directory_kind, relation) in [
            ("factions", "mapOf"),
            ("locations", "ally"),
            ("characters", "member"),
        ] {
            let wrong_relation = json!({
                "kind":"directory","directoryKind":directory_kind,"entries":[
                    {"name":"A","description":"","imageUrl":null,"links":[{"kind":relation,"name":"Counterpart"}]}
                ]
            });
            assert!(serde_json::from_value::<PublicFrame>(wrong_relation).is_err());
        }
        for field in ["id", "role", "label", "privateNotes"] {
            let mut invalid = json!({
                "kind":"directory","directoryKind":"factions","entries":[
                    {"name":"A","description":"","imageUrl":null,"links":[{"kind":"member","name":"Guide"}]}
                ]
            });
            invalid["entries"][0]["links"][0][field] = json!("PRIVATE");
            assert!(
                serde_json::from_value::<PublicFrame>(invalid).is_err(),
                "{field}"
            );
        }
        let wrong_relation = json!({
            "kind":"directory","directoryKind":"factions","entries":[
                {"name":"A","description":"","imageUrl":null,"links":[{"kind":"mapOf","name":"Map"}]}
            ]
        });
        assert!(serde_json::from_value::<PublicFrame>(wrong_relation).is_err());
    }

    #[test]
    fn directory_json_writer_counts_escaped_bytes_and_rejects_excess() {
        let text = "\n\"";
        let exact = serde_json::to_vec(&text).unwrap().len();
        let mut accepted = BoundedJsonWriter {
            bytes: MAX_PUBLIC_DIRECTORY_JSON_BYTES - exact,
        };
        serde_json::to_writer(&mut accepted, &text).unwrap();
        assert_eq!(accepted.bytes, MAX_PUBLIC_DIRECTORY_JSON_BYTES);
        let mut rejected = BoundedJsonWriter {
            bytes: MAX_PUBLIC_DIRECTORY_JSON_BYTES - exact + 1,
        };
        assert!(serde_json::to_writer(&mut rejected, &text).is_err());
    }

    #[test]
    fn viewport_and_scene_wire_are_strictly_public() {
        let map = json!({"kind":"map","title":"Public","width":1,"height":1,"imageUrl":"fixture","markers":[]});
        let composed = |base: Value, viewport: Value| json!({"kind":"composition","base":base,"spotlight":null,"presence":null,"hint":null,"viewport":viewport});
        let framed = composed(
            map.clone(),
            json!({"kind":"map","centerX":0.2,"centerY":1.0,"zoom":16.0}),
        );
        assert!(serde_json::from_value::<PublicFrame>(framed).is_ok());
        for invalid in [
            composed(
                map.clone(),
                json!({"kind":"map","centerX":0.5,"centerY":0.5,"zoom":1.0}),
            ),
            composed(
                map.clone(),
                json!({"kind":"map","centerX":0.5,"centerY":0.5,"zoom":17.0}),
            ),
            composed(
                map.clone(),
                json!({"kind":"map","centerX":0.5,"centerY":0.5,"zoom":2.0,"mapId":"PRIVATE"}),
            ),
            composed(map.clone(), json!({"kind":"scroll","position":0.5})),
            composed(
                json!({"kind":"blank"}),
                json!({"kind":"scroll","position":0.5}),
            ),
            json!({"kind":"scene","title":"Public","width":1,"height":1,"imageUrl":"fixture","sceneId":"PRIVATE"}),
            json!({"kind":"scene","title":"Public","width":1,"height":1,"imageUrl":"fixture","gmName":"PRIVATE"}),
        ] {
            assert!(serde_json::from_value::<PublicFrame>(invalid).is_err());
        }
        assert!(
            serde_json::from_value::<PublicFrame>(
                json!({"kind":"scene","title":null,"width":1,"height":1,"imageUrl":"fixture"})
            )
            .is_ok()
        );
    }

    #[test]
    fn public_composition_and_directory_wire_reject_private_or_nested_shapes() {
        let valid = json!({
            "kind":"composition",
            "base":{"kind":"directory","directoryKind":"characters","entries":[{"name":"Guide","description":"Known","imageUrl":null}]},
            "spotlight":null,
            "presence":{"placement":"left","entries":[{"identity":"unknown","label":"Unknown","speaking":true}]},
            "hint":{"views":["characters"],"current":"characters"}
        });
        let accepted: PublicFrame = serde_json::from_value(valid.clone()).unwrap();
        assert!(accepted.has_hint());
        assert!(matches!(accepted.base(), PublicBaseFrame::Directory { .. }));
        for variant in [
            json!({"kind":"composition","base":{"kind":"blank"},"spotlight":null,"presence":null,"hint":null}),
            json!({"kind":"future","base":{"kind":"blank"},"presence":{"placement":"left","entries":[{"identity":"unknown","label":"Unknown","speaking":false}]}}),
            json!({"kind":"composition","base":valid,"spotlight":null}),
            json!({"kind":"composition","base":{"kind":"blank"},"presence":{"placement":"left","entries":[{"identity":"unknown","label":"PRIVATE_NAME","speaking":false}]}}),
            json!({"kind":"composition","base":{"kind":"blank"},"presence":{"placement":"left","entries":[{"identity":"unknown","label":"Unknown","speaking":false,"npcId":"PRIVATE_ID"}]}}),
            json!({"kind":"directory","directoryKind":"characters","entries":[{"id":"PRIVATE_ID","name":"Guide","description":"Known","imageUrl":null}]}),
        ] {
            assert!(serde_json::from_value::<PublicFrame>(variant).is_err());
        }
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

    /// Exercises the original 128 MiB native frame boundary with valid
    /// raster bytes and repeated managed references, not a mocked host.
    #[test]
    #[ignore = "large synthetic package; run explicitly for aggregate transport qualification"]
    fn real_host_large_image_campaign_open_inspect_and_save() {
        use base64::{Engine, engine::general_purpose::STANDARD};
        use image::ImageEncoder;

        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("large-synthetic.campaign");
        let mut pixels = vec![0; 1800 * 1800 * 3];
        let mut random = 0x1234_5678_u32;
        for byte in &mut pixels {
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            *byte = random as u8;
        }
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(&pixels, 1800, 1800, image::ExtendedColorType::Rgb8)
            .unwrap();
        assert!(png.len() < 10 * 1024 * 1024);
        let image = format!("data:image/png;base64,{}", STANDARD.encode(&png));
        const RECORDS: usize = 11;
        assert!(image.len() * RECORDS > 128 * 1024 * 1024);
        let mut client = Client::start().unwrap();
        let mut revision = client
            .new_campaign("Large synthetic", 0, false)
            .unwrap()
            .revision;
        let mut ids = Vec::new();
        let notes = json!([{"type":"img","url":image,"children":[{"text":""}]}]);
        for index in 0..RECORDS {
            let created = client
                .create_npc(&format!("Synthetic {index}"), revision)
                .unwrap();
            let changed: Value = client
                .call(
                    "npc.update",
                    json!({
                        "npcId":created.npc.id,"expectedRevision":created.revision,"notes":notes
                    }),
                )
                .unwrap();
            revision = changed["revision"].as_u64().unwrap();
            ids.push(created.npc.id);
        }
        let assert_exact = |state: CampaignState, expected_revision, dirty| {
            assert_eq!(state.revision, expected_revision);
            assert_eq!(state.dirty, dirty);
            let records = state.campaign.unwrap().npcs;
            assert_eq!(records.len(), RECORDS);
            for (record, id) in records.iter().zip(&ids) {
                assert_eq!(&record.id, id);
                assert_eq!(record.notes, notes);
            }
        };
        assert_exact(client.inspect().unwrap(), revision, true);
        assert_exact(
            client.save_campaign(Some(&path), revision).unwrap(),
            revision + 1,
            false,
        );
        revision += 1;
        // The same raster is deduplicated on disk yet repeated in full
        // inspection. Readbacks still preserve every reference exactly.
        assert_eq!(std::fs::read_dir(path.join("assets")).unwrap().count(), 1);
        let closed = client.close_campaign(revision, false).unwrap();
        assert!(closed.campaign.is_none());
        revision = closed.revision;
        assert_exact(
            client.open_campaign(&path, revision, false).unwrap(),
            revision + 1,
            false,
        );
        revision += 1;
        assert_exact(client.inspect().unwrap(), revision, false);
        assert_exact(
            client.save_campaign(None, revision).unwrap(),
            revision + 1,
            false,
        );
        revision += 1;
        assert_eq!(client.npc(&ids[0]).unwrap().npc.notes, notes);
        assert_eq!(client.history_status().unwrap().revision, revision);
        assert!(
            client
                .close_campaign(revision, false)
                .unwrap()
                .campaign
                .is_none()
        );
        let mut fresh = Client::start().unwrap();
        assert_exact(fresh.open_campaign(&path, 0, false).unwrap(), 1, false);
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
