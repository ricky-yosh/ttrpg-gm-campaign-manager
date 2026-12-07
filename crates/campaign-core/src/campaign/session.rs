//! Single-writer in-memory application session. No transport or UI imports.
use super::history::{CampaignHistory, HistoryStatus, RecordChange, RecordKind, RecordTarget};
use super::image_operations::PreparedImageResult;
use super::items;
use super::map_geometry::{self, image_point, GridCell, Measurement, MeasurementMetric};
use super::map_templates::{MapTemplate, TemplateOrigin, TemplateShape, MAX_TEMPLATES_PER_MAP};
use super::party_knowledge::{KnowledgeKind, KnowledgeState, KnowledgeTarget};
use super::record_connections::RecordKind as LifecycleKind;
use super::record_lifecycle::{DeleteConfirmation, LifecycleList, RecordIdentity, RecordStatus};
use super::session_places::{PlaceError, SessionPlaceRef, SessionVisit, MAX_VISITS};
use super::*;
use schemars::{generate::SchemaSettings, schema_for, JsonSchema};
use serde_json::{json, Value};
use std::{collections::HashSet, path::PathBuf, time::Instant};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreError {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_revision: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actual_revision: Option<u64>,
    /// A first save published this package but could not acquire/verify its
    /// writer after publication. The original draft remains unsaved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published_path: Option<PathBuf>,
}

impl CoreError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            action: None,
            expected_revision: None,
            actual_revision: None,
            published_path: None,
        }
    }

    fn with_revisions(
        code: &'static str,
        message: impl Into<String>,
        expected: u64,
        actual: u64,
    ) -> Self {
        Self {
            code,
            message: message.into(),
            action: None,
            expected_revision: Some(expected),
            actual_revision: Some(actual),
            published_path: None,
        }
    }
}

fn image_operation_error(error: image_operations::Error) -> CoreError {
    use image_operations::Error::*;
    match error {
        Invalid => CoreError::new(
            "validation",
            "Invalid operation identity or image input size.",
        ),
        Busy => CoreError::new(
            "operation_busy",
            "An image operation is running or has an unconsumed result.",
        ),
        Unknown => CoreError::new(
            "operation_not_found",
            "Operation is not retained in this host.",
        ),
        NotReady => CoreError::new("operation_not_ready", "Operation has no available result."),
        Unavailable => CoreError::new(
            "operation_unavailable",
            "Could not start the image preparation worker.",
        ),
    }
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for CoreError {}

impl From<String> for CoreError {
    fn from(message: String) -> Self {
        Self::new("storage", message)
    }
}

impl From<storage::InitialSaveError> for CoreError {
    fn from(error: storage::InitialSaveError) -> Self {
        match error {
            storage::InitialSaveError::BeforePublish(reason) => Self::new("storage", reason),
            storage::InitialSaveError::PublishedNotAdopted { path, reason } => {
                let mut error = Self::new(
                    "published_not_adopted",
                    format!(
                        "A verified campaign was published to {} but could not be adopted: {reason}. Your draft remains unsaved; open the published package explicitly or choose a new save destination.",
                        path.display()
                    ),
                );
                error.published_path = Some(path);
                error
            }
        }
    }
}

impl From<service::CampaignOperationError> for CoreError {
    fn from(error: service::CampaignOperationError) -> Self {
        use service::CampaignOperationError::*;
        match error {
            Validation(message) => Self::new("validation", message),
            NpcNotFound(message) => Self::new("not_found", message),
            Conflict(message) => Self::new("conflict", message),
            Internal(message) => Self::new("internal", message),
        }
    }
}

fn json_error(error: serde_json::Error) -> CoreError {
    CoreError::new("internal", error.to_string())
}

/// Injected time source. The host uses the system clock; tests can use a fixed one.
pub trait Clock: Send + Sync {
    fn now(&self) -> String;
}

/// Injected ID source. The host uses UUIDs; tests can use a deterministic counter.
pub trait IdSource: Send + Sync {
    fn next_id(&self) -> String;
}

struct SystemClock;
impl Clock for SystemClock {
    fn now(&self) -> String {
        chrono::Utc::now().to_rfc3339()
    }
}

struct UuidSource;
impl IdSource for UuidSource {
    fn next_id(&self) -> String {
        uuid::Uuid::new_v4().to_string()
    }
}

// The same typed definitions drive decoding and discovery. Unknown keys are errors.
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NewCampaign {
    name: String,
    expected_revision: u64,
    #[serde(default)]
    discard_changes: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OpenCampaign {
    path: PathBuf,
    expected_revision: u64,
    #[serde(default)]
    discard_changes: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CloseCampaign {
    expected_revision: u64,
    #[serde(default)]
    discard_changes: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SaveCampaign {
    expected_revision: u64,
    path: Option<PathBuf>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SaveCampaignCopy {
    expected_revision: u64,
    path: PathBuf,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoveryCheckpointInput {
    expected_revision: u64,
    path: PathBuf,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AutoRecoveryCheckpointInput {
    expected_revision: u64,
    #[serde(default)]
    draft_fields: Vec<(String, String)>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoveryReadDraftInput {
    path: PathBuf,
    expected_integrity_sha256: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoveryInspectInput {
    path: PathBuf,
}

fn deserialize_recovery_digest<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    // Omission is the compatibility path. An explicitly supplied value
    // must be a canonical digest; null is not equivalent to omission.
    let digest = String::deserialize(deserializer)?;
    if !recovery::valid_sha256(&digest) {
        return Err(serde::de::Error::custom(
            "Expected recovery integrity SHA-256 must be 64 lowercase hexadecimal characters.",
        ));
    }
    Ok(Some(digest))
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoveryRestoreInput {
    path: PathBuf,
    expected_revision: u64,
    #[serde(default)]
    discard_changes: bool,
    #[serde(
        default,
        deserialize_with = "deserialize_recovery_digest",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "String", regex(pattern = "^[0-9a-f]{64}$"))]
    expected_integrity_sha256: Option<String>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CampaignCopyResult {
    revision: u64,
    copy_path: PathBuf,
    asset_count: usize,
    database_version: i64,
}

/// Successful result DTOs are serialized by the same structures advertised
/// in discovery; transport still owns the JSON-RPC envelope and errors.
/// Complete GM-only campaign inspection, including deliberately opaque raw
/// editor/statblock/custom-field JSON carried by the actual domain records.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CampaignInspection<'a> {
    revision: u64,
    dirty: bool,
    path: Option<&'a PathBuf>,
    campaign: Option<&'a Campaign>,
}

// Record queries serialize the same domain structs used by the actual
// campaign aggregate. Lists retain their existing field names and ordering;
// no broad Value envelope is advertised as a typed result.
macro_rules! record_reply {
    ($name:ident, $field:ident, $record:path) => {
        #[derive(Serialize, JsonSchema)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct $name<'a> {
            revision: u64,
            $field: &'a $record,
        }
    };
}
macro_rules! record_list_reply {
    ($name:ident, $field:ident, $record:path) => {
        #[derive(Serialize, JsonSchema)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct $name<'a> {
            revision: u64,
            $field: Vec<&'a $record>,
        }
    };
}

record_reply!(NpcResult, npc, Npc);
record_list_reply!(NpcListResult, npcs, Npc);
record_reply!(LocationResult, location, Location);
record_list_reply!(LocationListResult, locations, Location);
record_reply!(FactionResult, faction, Faction);
record_list_reply!(FactionListResult, factions, Faction);
record_reply!(ItemResult, item, CampaignItem);
record_reply!(ThreadResult, thread, StoryThread);
record_list_reply!(ThreadListResult, threads, StoryThread);
record_reply!(SessionResult, session, CampaignSession);
record_list_reply!(SessionListResult, sessions, CampaignSession);
record_reply!(MapResult, map, CampaignMap);

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateLocationPinResult<'a> {
    revision: u64,
    location: &'a Location,
    pin: &'a MapPin,
    map: &'a CampaignMap,
}

record_list_reply!(MapListResult, maps, CampaignMap);
record_reply!(SceneResult, scene, scene::SceneCue);
record_reply!(DefinitionResult, definition, CreatureDefinition);
record_list_reply!(DefinitionListResult, definitions, CreatureDefinition);
record_reply!(InstanceResult, instance, CreatureInstance);
record_list_reply!(InstanceListResult, instances, CreatureInstance);
record_reply!(InventoryResult, inventory, PartyInventory);

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ItemListResult<'a> {
    revision: u64,
    items: Vec<&'a CampaignItem>,
    item_fields: &'a [ItemFieldDefinition],
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ItemEditResult<'a> {
    revision: u64,
    item: &'a CampaignItem,
    item_fields: &'a [ItemFieldDefinition],
}

/// The compatibility NPC history result deliberately repeats the selected
/// record. A creation undo can remove that record, so the action result
/// uses required nullable NPC fields while a dossier update does not.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NpcHistorySnapshot<'a, N> {
    npc: N,
    can_undo: bool,
    can_redo: bool,
    undo_label: Option<&'a str>,
    redo_label: Option<&'a str>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NpcEditResult<'a> {
    revision: u64,
    npc: &'a Npc,
    history: NpcHistorySnapshot<'a, &'a Npc>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NpcHistoryActionResult<'a> {
    revision: u64,
    npc: Option<&'a Npc>,
    label: &'a str,
    history: NpcHistorySnapshot<'a, Option<&'a Npc>>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SceneListResult<'a> {
    revision: u64,
    scenes: Vec<scene::SceneSummary<'a>>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WorkspaceResult<'a> {
    campaign_id: &'a str,
    workspace_revision: u64,
    persisted: bool,
    layout_dirty: bool,
    can_go_back: bool,
    can_go_forward: bool,
    state: &'a native_workspace::State,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KnowledgeResult {
    revision: u64,
    target: KnowledgeTarget,
    state: KnowledgeState,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KnowledgeListResult<'a> {
    revision: u64,
    records: Vec<party_knowledge::KnowledgeRecord<'a>>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HistoryActionResult {
    revision: u64,
    label: String,
    history: HistoryStatus,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionReferenceRow<'a> {
    kind: &'a str,
    target_id: &'a str,
    label: &'a str,
    available: bool,
    name: Option<String>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionReferencesResult<'a> {
    revision: u64,
    session_id: &'a str,
    references: Vec<SessionReferenceRow<'a>>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionBacklinkRow<'a> {
    id: &'a str,
    title: &'a str,
    number: u32,
    date: &'a str,
    previous: bool,
    label: &'a str,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionBacklinksResult<'a> {
    revision: u64,
    kind: &'a str,
    target_id: &'a str,
    sessions: Vec<SessionBacklinkRow<'a>>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlannedPlaceRow<'a> {
    beat_id: &'a str,
    title: &'a str,
    status: &'a str,
    place: session_places::PlaceResolution,
}
impl<'a> PlannedPlaceRow<'a> {
    fn new(beat: &'a SessionBeat, place: &SessionPlaceRef, campaign: &Campaign) -> Self {
        Self {
            beat_id: &beat.id,
            title: &beat.title,
            status: &beat.status,
            place: place.describe(campaign),
        }
    }
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionPlacesResult<'a> {
    revision: u64,
    session_id: &'a str,
    planned: Vec<PlannedPlaceRow<'a>>,
    visits: Vec<session_places::VisitResolution>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionPlaceBacklinkRow<'a> {
    id: &'a str,
    title: &'a str,
    number: u32,
    date: &'a str,
    previous: bool,
    planned: Vec<PlannedPlaceRow<'a>>,
    visits: Vec<session_places::VisitResolution>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionPlaceBacklinksResult<'a> {
    revision: u64,
    place: SessionPlaceRef,
    sessions: Vec<SessionPlaceBacklinkRow<'a>>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TemplatePreviewResult<'a> {
    revision: u64,
    map_id: &'a str,
    origin: map_templates::ResolvedOrigin,
    geometry: map_templates::TemplateGeometry,
}

#[derive(Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct TemplateListRow<'a> {
    template: &'a MapTemplate,
    geometry: map_templates::TemplateGeometry,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TemplateListResult<'a> {
    revision: u64,
    map_id: &'a str,
    templates: Vec<TemplateListRow<'a>>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TemplateGetResult<'a> {
    revision: u64,
    map_id: &'a str,
    template: &'a MapTemplate,
    geometry: map_templates::TemplateGeometry,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TemplateEditResult<'a, O> {
    revision: u64,
    map_id: &'a str,
    template: MapTemplate,
    origin: O,
    geometry: map_templates::TemplateGeometry,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TemplateRemoveResult<'a> {
    revision: u64,
    map_id: &'a str,
    removed: bool,
    template: MapTemplate,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapSnapResult<'a> {
    revision: u64,
    map_id: &'a str,
    requested: MapPoint,
    effective: MapPoint,
    requested_image: MapPoint,
    effective_image: MapPoint,
    snap_requested: bool,
    snapped: bool,
    cell: Option<GridCell>,
    grid: map_geometry::GridDisplay<'a>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MeasurementSegmentResult<'a> {
    from: &'a MapPoint,
    to: &'a MapPoint,
    image_distance: f64,
    distance: f64,
    units: &'a str,
    from_cell: Option<&'a GridCell>,
    to_cell: Option<&'a GridCell>,
    diagonal_steps: Option<u64>,
    next_diagonal_cost: Option<u8>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapMeasureResult<'a> {
    revision: u64,
    map_id: &'a str,
    metric: MeasurementMetric,
    units: &'a str,
    snap_requested: bool,
    snapped: bool,
    calibration: Option<&'a MapCalibration>,
    grid: map_geometry::GridDisplay<'a>,
    points: &'a [MapPoint],
    segments: Vec<MeasurementSegmentResult<'a>>,
    image_total: f64,
    total: f64,
}

/// Existing GM token identity projection: never includes art bytes/statblock.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TokenIdentity {
    id: String,
    map_id: String,
    source_kind: String,
    source_id: String,
    name: Option<String>,
    available: bool,
    has_artwork: bool,
    x: f64,
    y: f64,
    anchor: String,
    footprint: u32,
    definition_id: Option<String>,
    definition_name: Option<String>,
    definition_available: Option<bool>,
    source_version: Option<String>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TokenResult {
    revision: u64,
    token: TokenIdentity,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TokenListResult<'a> {
    revision: u64,
    map_id: &'a str,
    tokens: Vec<TokenIdentity>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TokenRemoveResult {
    revision: u64,
    removed: bool,
    token: TokenIdentity,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MovementResult<'a> {
    revision: u64,
    map_id: &'a str,
    token_id: &'a str,
    original: MapPoint,
    requested_points: &'a [MapPoint],
    points: &'a [MapPoint],
    ghost: Option<&'a MapPoint>,
    metric: MeasurementMetric,
    units: &'a str,
    snap_requested: bool,
    snapped: bool,
    calibration: Option<&'a MapCalibration>,
    grid: map_geometry::GridDisplay<'a>,
    segments: Vec<MeasurementSegmentResult<'a>>,
    image_total: f64,
    total: f64,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TokenPreviewResult<'a> {
    revision: u64,
    token: TokenIdentity,
    movement: MovementResult<'a>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TokenMoveResult<'a> {
    revision: u64,
    moved: bool,
    token: TokenIdentity,
    movement: MovementResult<'a>,
}

#[derive(Serialize, JsonSchema)]
enum DiscoveryTransport {
    #[serde(rename = "json-rpc-2.0-ndjson")]
    JsonRpcNdjson,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DiscoveryResult {
    protocol_version: u32,
    transport: DiscoveryTransport,
    queries: &'static [&'static str],
    mutations: &'static [&'static str],
    // The values are schema documents, not arbitrary application records.
    // Their own schema is the JSON Schema object/boolean representation.
    methods: std::collections::BTreeMap<String, schemars::Schema>,
    output_schemas: std::collections::BTreeMap<String, schemars::Schema>,
    limitations: &'static [&'static str],
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ClosedCampaignResult {
    revision: u64,
    dirty: bool,
    path: (),
    campaign: (),
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LifecycleRecordResult {
    revision: u64,
    record: record_lifecycle::LifecycleSummary,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DeletePreviewResult {
    revision: u64,
    record: record_lifecycle::LifecycleSummary,
    impact: record_lifecycle::DeleteImpact,
    confirmation_message: &'static str,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DeleteRecordResult {
    revision: u64,
    deleted: bool,
    impact: record_lifecycle::DeleteImpact,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DeleteAck {
    revision: u64,
    deleted: bool,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HistoryStatusResult {
    revision: u64,
    history: HistoryStatus,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HeartbeatResult<'a> {
    campaign_id: &'a str,
    presentation_revision: u64,
    checkpointed: bool,
    elapsed_ms: u64,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AssetImportResult {
    revision: u64,
    url: String,
}

fn output_schema<T: Serialize + JsonSchema>() -> schemars::Schema {
    // Serialization rather than deserialization contract: a nullable field
    // without skip_serializing_if is required in successful results.
    SchemaSettings::draft2020_12()
        .for_serialize()
        .into_generator()
        .into_root_schema_for::<T>()
}

fn encode_output<T: Serialize + JsonSchema>(result: T) -> Result<Value, CoreError> {
    serde_json::to_value(result).map_err(json_error)
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PrepareImage {
    base64: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AssetImport {
    data: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateNpc {
    name: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EditNpc {
    npc_id: String,
    expected_revision: u64,
    name: Option<String>,
    notes: Option<Vec<Value>>,
    presentation: Option<NpcPresentation>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HistoryStep {
    npc_id: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HistoryInput {
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecordLifecycleGet {
    target: RecordIdentity,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SetRecordLifecycle {
    target: RecordIdentity,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PermanentDeleteRecord {
    target: RecordIdentity,
    expected_revision: u64,
    confirmation: DeleteConfirmation,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetNpc {
    npc_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateLocation {
    name: String,
    parent_id: Option<String>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateLocation {
    location: Location,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetLocation {
    location_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateFaction {
    name: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateFaction {
    faction: Faction,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(untagged)]
enum RequiredNullableEdit<T> {
    Set(T),
    Clear(()),
}
impl<T> RequiredNullableEdit<T> {
    fn into_option(self) -> Option<T> {
        match self {
            Self::Set(value) => Some(value),
            Self::Clear(()) => None,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SetFactionAffiliation {
    npc_id: String,
    faction_id: String,
    affiliation: RequiredNullableEdit<faction_relationships::AffiliationEdit>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SetFactionStructure {
    faction_id: String,
    structure: RequiredNullableEdit<faction_relationships::Structure>,
    expected_revision: u64,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AffiliationResult {
    revision: u64,
    npc: Npc,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FactionStructureResult {
    revision: u64,
    faction: Faction,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SetPlayerLink {
    expected_revision: u64,
    link: player_links::Link,
    revealed: bool,
}
#[derive(Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlayerLinksResult<'a> {
    revision: u64,
    links: &'a [player_links::Link],
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PublicCardTargetInput {
    target: public_card::Target,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SetPublicCard {
    target: public_card::Target,
    card: RequiredNullableEdit<public_card::CardText>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RevealPublicCard {
    target: public_card::Target,
    revealed: bool,
    expected_revision: u64,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PublicCardResult {
    revision: u64,
    target: public_card::Target,
    public_card: Option<public_card::PublicCard>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetFaction {
    faction_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateInventory {
    inventory: PartyInventory,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateItem {
    name: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateItem {
    item: CampaignItem,
    #[serde(default)]
    new_fields: Vec<ItemFieldDefinition>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetItem {
    item_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DeleteItem {
    #[serde(default)]
    confirmed: bool,
    item_id: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateThread {
    title: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateThread {
    thread: StoryThread,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetThread {
    thread_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateSession {
    title: String,
    number: Option<u32>,
    #[serde(default)]
    date: String,
    #[serde(default)]
    previous: bool,
    #[serde(default, alias = "whereWeLeftOff")]
    where_left_off: Option<Vec<Value>>,
    #[serde(default, alias = "prepNotes")]
    prep: Option<Vec<Value>>,
    #[serde(default, alias = "runningNotes")]
    happened: Option<Vec<Value>>,
    #[serde(default, alias = "recap", alias = "playerSummary")]
    summary: Option<Vec<Value>>,
    #[serde(default)]
    beats: Vec<SessionBeat>,
    #[serde(default)]
    links: Vec<SessionLink>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateSession {
    session: CampaignSession,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CaptureSessionNote {
    session_id: String,
    /// Private literal text; at most 64 KiB of UTF-8 before trimming.
    text: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetSession {
    session_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetSessionReferences {
    session_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetSessionBacklinks {
    kind: String,
    target_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecordSessionVisit {
    session_id: String,
    place: SessionPlaceRef,
    #[serde(default)]
    note: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateSessionVisit {
    session_id: String,
    visit_id: String,
    place: Option<SessionPlaceRef>,
    note: Option<String>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RemoveSessionVisit {
    session_id: String,
    visit_id: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReorderSessionVisit {
    session_id: String,
    visit_id: String,
    index: usize,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(untagged)]
enum RequiredPlace {
    Set(SessionPlaceRef),
    Clear(()),
}

impl RequiredPlace {
    fn into_option(self) -> Option<SessionPlaceRef> {
        match self {
            Self::Set(place) => Some(place),
            Self::Clear(()) => None,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SetSessionBeatPlace {
    session_id: String,
    beat_id: String,
    // Explicit null clears a plan; the required field cannot be omitted.
    place: RequiredPlace,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetSessionPlaceBacklinks {
    place: SessionPlaceRef,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateMap {
    name: String,
    kind: String,
    image: NpcImage,
    width: u32,
    height: u32,
    #[serde(default)]
    location_ids: Vec<String>,
    #[serde(default)]
    pins: Vec<MapPin>,
    party: Option<MapPoint>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateMap {
    map: MapUpdate,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapUpdate {
    id: String,
    name: String,
    kind: String,
    image: NpcImage,
    width: u32,
    height: u32,
    #[serde(default)]
    location_ids: Vec<String>,
    #[serde(default)]
    pins: Vec<MapPin>,
    #[serde(default)]
    party: Option<MapPoint>,
    #[serde(default)]
    calibration: Option<MapCalibration>,
    #[serde(default)]
    grid: Option<MapGridInput>,
    #[serde(default)]
    snap: Option<bool>,
    #[serde(default)]
    tokens: Option<Vec<MapToken>>,
    #[serde(default)]
    visibility: Option<map_visibility::MapVisibility>,
    #[serde(default)]
    templates: Option<Vec<MapTemplate>>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapGridInput {
    mode: String,
    visible: bool,
    size: f64,
    offset_x: f64,
    offset_y: f64,
    orientation: String,
}

impl MapGridInput {
    fn into_grid(self) -> MapGrid {
        MapGrid {
            mode: self.mode,
            visible: self.visible,
            size: self.size,
            offset_x: self.offset_x,
            offset_y: self.offset_y,
            orientation: self.orientation,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KnowledgeList {
    #[serde(default)]
    kind: Option<KnowledgeKind>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KnowledgeGet {
    target: KnowledgeTarget,
}
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KnowledgeSet {
    target: KnowledgeTarget,
    state: KnowledgeState,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetMap {
    map_id: String,
}

/// An atlas-only compound edit: the new location is created only with its pin.
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateLocationPin {
    map_id: String,
    location: NewPinLocation,
    pin: NewLocationPlacement,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NewPinLocation {
    name: String,
    parent_id: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NewLocationPlacement {
    point: MapPoint,
    #[serde(default)]
    label: String,
    destination_map_id: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreviewTemplate {
    map_id: String,
    origin: TemplateOrigin,
    shape: TemplateShape,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetTemplate {
    map_id: String,
    template_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateTemplate {
    map_id: String,
    origin: TemplateOrigin,
    shape: TemplateShape,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateTemplate {
    map_id: String,
    template_id: String,
    // Omitted origin retains the accepted point without resnapping.
    origin: Option<TemplateOrigin>,
    shape: Option<TemplateShape>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RemoveTemplate {
    map_id: String,
    template_id: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PaintMapFog {
    map_id: String,
    mode: map_visibility::FogMode,
    rects: Vec<map_visibility::FogRect>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SetMapVisibility {
    map_id: String,
    target: map_visibility::VisibilityTarget,
    visible: bool,
    #[serde(default)]
    public_label: Option<String>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SetMapPublicTitle {
    map_id: String,
    #[serde(default)]
    public_title: Option<String>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ResetMapVisibility {
    map_id: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DeleteMap {
    #[serde(default)]
    confirmed: bool,
    map_id: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CalibrateMap {
    map_id: String,
    point_a: MapPoint,
    point_b: MapPoint,
    known_distance: f64,
    units: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ConfigureMap {
    map_id: String,
    #[serde(default)]
    units: Option<String>,
    #[serde(default)]
    grid: Option<MapGridInput>,
    #[serde(default)]
    snap: Option<bool>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SnapMap {
    map_id: String,
    point: MapPoint,
    #[serde(default)]
    snap: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MeasureMap {
    map_id: String,
    points: Vec<MapPoint>,
    #[serde(default)]
    metric: Option<String>,
    #[serde(default)]
    snap: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateCreatureDefinition {
    source_id: String,
    source_version: String,
    name: String,
    statblock: NpcStatblock,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetCreatureDefinition {
    definition_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateScene {
    gm_name: String,
    public_title: Option<String>,
    image_url: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateScene {
    scene_id: String,
    gm_name: String,
    public_title: Option<String>,
    image_url: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetScene {
    scene_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateCreatureInstance {
    definition_id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    notes: Option<String>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetCreatureInstance {
    instance_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateCreatureInstance {
    instance_id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    notes: Option<String>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateToken {
    map_id: String,
    source_kind: String,
    source_id: String,
    x: f64,
    y: f64,
    #[serde(default)]
    snap: Option<bool>,
    #[serde(default)]
    anchor: Option<String>,
    #[serde(default)]
    footprint: Option<u32>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetToken {
    map_id: String,
    token_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ListTokens {
    map_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RemoveToken {
    map_id: String,
    token_id: String,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreviewTokenMove {
    map_id: String,
    token_id: String,
    points: Vec<MapPoint>,
    #[serde(default)]
    metric: Option<String>,
    #[serde(default)]
    snap: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MoveToken {
    map_id: String,
    token_id: String,
    points: Vec<MapPoint>,
    #[serde(default)]
    metric: Option<String>,
    #[serde(default)]
    snap: Option<bool>,
    expected_revision: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Empty {}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PresenterInput {
    expected_presentation_revision: u64,
    campaign_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StagePresenter {
    expected_presentation_revision: u64,
    campaign_id: String,
    selection: presenter::Selection,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PresenterTabsInput {
    expected_presentation_revision: u64,
    campaign_id: String,
    action: presenter::TabsAction,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PresenterLayersInput {
    expected_presentation_revision: u64,
    campaign_id: String,
    action: presenter::LayerAction,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NoteImagePreviewInput {
    campaign_id: String,
    expected_revision: u64,
    expected_presentation_revision: u64,
    source: note_image_spotlight::Source,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WorkspaceInput {
    campaign_id: String,
    expected_workspace_revision: u64,
    action: native_workspace::Action,
}

#[cfg(test)]
type InitialSaveHook =
    Box<dyn FnMut(storage::InitialSavePhase, &std::path::Path) -> Result<(), String> + Send>;

/// One campaign per host. Revision is monotonic across campaign switches.
pub struct Session {
    campaign: Option<Campaign>,
    // Distinct committed snapshot: authoring edits and undo cannot accidentally
    // publish data that has not been successfully saved.
    saved_campaign: Option<Campaign>,
    presenter: presenter::Presenter,
    // GM workspace navigation is checkpointed independently of authoring
    // revisions/history and must never select or publish a Presenter view.
    native_workspace: native_workspace::State,
    workspace_revision: u64,
    workspace_persisted: bool,
    storage: Option<storage::Storage>,
    history: CampaignHistory,
    state_events: state_events::Journal,
    image_operations: image_operations::Operations,
    revision: u64,
    dirty: bool,
    clock: Box<dyn Clock>,
    ids: Box<dyn IdSource>,
    #[cfg(test)]
    initial_save_hook: Option<InitialSaveHook>,
}

impl Default for Session {
    fn default() -> Self {
        Self::with_dependencies(Box::new(SystemClock), Box::new(UuidSource))
    }
}

impl Session {
    pub fn with_dependencies(clock: Box<dyn Clock>, ids: Box<dyn IdSource>) -> Self {
        Self {
            campaign: None,
            saved_campaign: None,
            presenter: presenter::Presenter::default(),
            native_workspace: native_workspace::State::default(),
            workspace_revision: 0,
            workspace_persisted: false,
            storage: None,
            history: CampaignHistory::default(),
            state_events: state_events::Journal::default(),
            image_operations: image_operations::Operations::default(),
            revision: 0,
            dirty: false,
            clock,
            ids,
            #[cfg(test)]
            initial_save_hook: None,
        }
    }

    pub fn discover() -> Value {
        let mut methods = std::collections::BTreeMap::new();
        let mut output_schemas = std::collections::BTreeMap::new();
        macro_rules! method {
            ($name:literal => $ty:ty) => {
                methods.insert(
                    $name.into(),
                    schema_for!($ty),
                );
            };
            ($name:literal => $input:ty, $output:ty) => {
                method!($name => $input);
                output_schemas.insert($name.into(), output_schema::<$output>());
            };
        }
        method!("system.describe" => Empty, DiscoveryResult);
        method!("campaign.inspect" => Empty, CampaignInspection<'static>);
        method!("campaign.new" => NewCampaign, CampaignInspection<'static>);
        method!("campaign.open" => OpenCampaign, CampaignInspection<'static>);
        method!("campaign.close" => CloseCampaign, ClosedCampaignResult);
        method!("campaign.save" => SaveCampaign, CampaignInspection<'static>);
        method!("campaign.saveCopy" => SaveCampaignCopy, CampaignCopyResult);
        method!("recovery.checkpoint" => RecoveryCheckpointInput, recovery::RecoverySummary);
        method!("recovery.autoCheckpoint" => AutoRecoveryCheckpointInput, recovery::RecoverySummary);
        method!("recovery.autoList" => Empty, recovery::AutoRecoveryList);
        method!("recovery.inspect" => RecoveryInspectInput, recovery::RecoverySummary);
        method!("recovery.readDraft" => RecoveryReadDraftInput, recovery::RecoveryDraftReadback);
        method!("recovery.restore" => RecoveryRestoreInput, CampaignInspection<'static>);
        method!("workspace.status" => Empty, WorkspaceResult<'static>);
        method!("workspace.apply" => WorkspaceInput, WorkspaceResult<'static>);
        method!("asset.import" => AssetImport, AssetImportResult);
        method!("asset.prepareImage" => PrepareImage, PreparedImageResult);
        method!("npc.list" => Empty, NpcListResult<'static>);
        method!("npc.get" => GetNpc, NpcResult<'static>);
        method!("presentation.npc" => GetNpc, presentation::NpcCard<'static>);
        method!("npc.create" => CreateNpc, NpcResult<'static>);
        method!("npc.update" => EditNpc, NpcEditResult<'static>);
        method!("npc.undo" => HistoryStep, NpcHistoryActionResult<'static>);
        method!("npc.redo" => HistoryStep, NpcHistoryActionResult<'static>);
        method!("knowledge.list" => KnowledgeList, KnowledgeListResult<'static>);
        method!("knowledge.get" => KnowledgeGet, KnowledgeResult);
        method!("knowledge.set" => KnowledgeSet, KnowledgeResult);
        method!("location.list" => Empty, LocationListResult<'static>);
        method!("location.get" => GetLocation, LocationResult<'static>);
        method!("presentation.location" => GetLocation, presentation::LocationCard<'static>);
        method!("location.create" => CreateLocation, LocationResult<'static>);
        method!("location.update" => UpdateLocation, LocationResult<'static>);
        method!("faction.list" => Empty, FactionListResult<'static>);
        method!("faction.get" => GetFaction, FactionResult<'static>);
        method!("presentation.faction" => GetFaction, presentation::FactionCard<'static>);
        method!("faction.create" => CreateFaction, FactionResult<'static>);
        method!("faction.update" => UpdateFaction, FactionResult<'static>);
        method!("playerLink.list" => Empty, PlayerLinksResult<'static>);
        method!("playerLink.set" => SetPlayerLink, PlayerLinksResult<'static>);
        method!("faction.members" => faction_relationships::MemberQuery, faction_relationships::MemberPage<'static>);
        method!("faction.affiliation.set" => SetFactionAffiliation, AffiliationResult);
        method!("faction.structure.set" => SetFactionStructure, FactionStructureResult);
        method!("inventory.get" => Empty, InventoryResult<'static>);
        method!("presentation.inventory" => Empty, presentation::InventoryView<'static>);
        method!("presentation.status" => Empty, presenter::PresenterStatus<'static>);
        method!("presentation.live" => Empty, presenter::LiveResult<'static>);
        method!("presentation.stage" => StagePresenter, presenter::PresenterStatus<'static>);
        method!("presentation.layers.apply" => PresenterLayersInput, presenter::PresenterStatus<'static>);
        method!("presentation.noteImage.preview" => NoteImagePreviewInput, note_image_spotlight::Preview);
        method!("presentation.tabs.navigation" => Empty, presenter::NavigationView<'static>);
        method!("presentation.tabs.apply" => PresenterTabsInput, presenter::PresenterStatus<'static>);
        method!("presentation.play" => PresenterInput, presenter::PresenterStatus<'static>);
        method!("presentation.pause" => PresenterInput, presenter::PresenterStatus<'static>);
        method!("presentation.resume" => PresenterInput, presenter::PresenterStatus<'static>);
        method!("presentation.discard" => PresenterInput, presenter::PresenterStatus<'static>);
        method!("presentation.stop" => PresenterInput, presenter::PresenterStatus<'static>);
        method!("presentation.new" => PresenterInput, presenter::PresenterStatus<'static>);
        method!("presentation.heartbeat" => PresenterInput, HeartbeatResult<'static>);
        method!("inventory.update" => UpdateInventory, InventoryResult<'static>);
        method!("item.list" => Empty, ItemListResult<'static>);
        method!("item.get" => GetItem, ItemResult<'static>);
        method!("item.create" => CreateItem, ItemResult<'static>);
        method!("item.update" => UpdateItem, ItemEditResult<'static>);
        method!("item.delete" => DeleteItem, DeleteAck);
        method!("thread.list" => Empty, ThreadListResult<'static>);
        method!("thread.get" => GetThread, ThreadResult<'static>);
        method!("thread.origin.get" => GetThread, thread_origin::OriginInspection<'static>);
        method!("record.publicCard.get" => PublicCardTargetInput, PublicCardResult);
        method!("record.publicCard.set" => SetPublicCard, PublicCardResult);
        method!("record.publicCard.reveal" => RevealPublicCard, PublicCardResult);
        method!("thread.create" => CreateThread, ThreadResult<'static>);
        method!("thread.update" => UpdateThread, ThreadResult<'static>);
        method!("session.list" => Empty, SessionListResult<'static>);
        method!("session.get" => GetSession, SessionResult<'static>);
        method!("record.search" => record_search::SearchQuery, record_search::SearchPage);
        method!("record.references" => record_connections::ReferenceQuery, record_connections::ConnectionPage);
        method!("record.backlinks" => record_connections::BacklinkQuery, record_connections::ConnectionPage);
        method!("record.lifecycle.get" => RecordLifecycleGet, LifecycleRecordResult);
        method!("record.lifecycle.list" => LifecycleList, record_lifecycle::LifecyclePage);
        method!("record.archive" => SetRecordLifecycle, LifecycleRecordResult);
        method!("record.restore" => SetRecordLifecycle, LifecycleRecordResult);
        method!("record.deletePreview" => RecordLifecycleGet, DeletePreviewResult);
        method!("record.deletePermanent" => PermanentDeleteRecord, DeleteRecordResult);
        method!("session.references" => GetSessionReferences, SessionReferencesResult<'static>);
        method!("session.backlinks" => GetSessionBacklinks, SessionBacklinksResult<'static>);
        method!("session.create" => CreateSession, SessionResult<'static>);
        method!("session.update" => UpdateSession, SessionResult<'static>);
        method!("session.capture" => CaptureSessionNote, SessionResult<'static>);
        method!("session.places" => GetSession, SessionPlacesResult<'static>);
        method!("session.placeBacklinks" => GetSessionPlaceBacklinks, SessionPlaceBacklinksResult<'static>);
        method!("session.visit.record" => RecordSessionVisit, SessionResult<'static>);
        method!("session.visit.update" => UpdateSessionVisit, SessionResult<'static>);
        method!("session.visit.remove" => RemoveSessionVisit, SessionResult<'static>);
        method!("session.visit.reorder" => ReorderSessionVisit, SessionResult<'static>);
        method!("session.beat.setPlace" => SetSessionBeatPlace, SessionResult<'static>);
        method!("map.list" => Empty, MapListResult<'static>);
        method!("map.get" => GetMap, MapResult<'static>);
        method!("template.preview" => PreviewTemplate, TemplatePreviewResult<'static>);
        method!("template.list" => GetMap, TemplateListResult<'static>);
        method!("template.get" => GetTemplate, TemplateGetResult<'static>);
        method!("template.create" => CreateTemplate, TemplateEditResult<'static, map_templates::ResolvedOrigin>);
        method!("template.update" => UpdateTemplate, TemplateEditResult<'static, Option<map_templates::ResolvedOrigin>>);
        method!("template.remove" => RemoveTemplate, TemplateRemoveResult<'static>);
        method!("map.snap" => SnapMap, MapSnapResult<'static>);
        method!("map.measure" => MeasureMap, MapMeasureResult<'static>);
        method!("map.create" => CreateMap, MapResult<'static>);
        method!("map.pin.createWithLocation" => CreateLocationPin, CreateLocationPinResult<'static>);
        method!("map.update" => UpdateMap, MapResult<'static>);
        method!("map.calibrate" => CalibrateMap, MapResult<'static>);
        method!("map.configure" => ConfigureMap, MapResult<'static>);
        method!("map.delete" => DeleteMap, DeleteAck);
        method!("map.fog.paint" => PaintMapFog, MapResult<'static>);
        method!("map.visibility.set" => SetMapVisibility, MapResult<'static>);
        method!("map.visibility.setTitle" => SetMapPublicTitle, MapResult<'static>);
        method!("map.visibility.reset" => ResetMapVisibility, MapResult<'static>);
        method!("creature.definition.list" => Empty, DefinitionListResult<'static>);
        method!("creature.definition.get" => GetCreatureDefinition, DefinitionResult<'static>);
        method!("creature.definition.create" => CreateCreatureDefinition, DefinitionResult<'static>);
        method!("scene.list" => Empty, SceneListResult<'static>);
        method!("scene.get" => GetScene, SceneResult<'static>);
        method!("scene.create" => CreateScene, SceneResult<'static>);
        method!("scene.update" => UpdateScene, SceneResult<'static>);
        method!("creature.instance.list" => Empty, InstanceListResult<'static>);
        method!("creature.instance.get" => GetCreatureInstance, InstanceResult<'static>);
        method!("creature.instance.create" => CreateCreatureInstance, InstanceResult<'static>);
        method!("creature.instance.update" => UpdateCreatureInstance, InstanceResult<'static>);
        method!("token.list" => ListTokens, TokenListResult<'static>);
        method!("token.get" => GetToken, TokenResult);
        method!("token.previewMove" => PreviewTokenMove, TokenPreviewResult<'static>);
        method!("token.create" => CreateToken, TokenResult);
        method!("token.move" => MoveToken, TokenMoveResult<'static>);
        method!("token.remove" => RemoveToken, TokenRemoveResult);
        method!("operation.start" => image_operations::StartInput, image_operations::Snapshot);
        method!("operation.status" => image_operations::Identity, image_operations::Snapshot);
        method!("operation.cancel" => image_operations::Identity, image_operations::Snapshot);
        method!("operation.takeResult" => image_operations::Identity, image_operations::TakenResult);
        method!("state.subscribe" => Empty, state_events::Baseline);
        method!("state.events" => state_events::EventsInput, state_events::EventPage);
        method!("history.status" => Empty, HistoryStatusResult);
        method!("history.undo" => HistoryInput, HistoryActionResult);
        method!("history.redo" => HistoryInput, HistoryActionResult);
        serde_json::to_value(DiscoveryResult {
            protocol_version: 1,
            transport: DiscoveryTransport::JsonRpcNdjson,
            queries: &[
                "system.describe", "operation.status", "state.subscribe", "state.events", "campaign.inspect", "recovery.inspect", "recovery.readDraft", "recovery.autoList", "workspace.status", "asset.prepareImage", "npc.list", "npc.get", "presentation.npc",
                "location.list", "location.get", "presentation.location", "knowledge.list", "knowledge.get", "playerLink.list",
                "faction.list", "faction.get", "faction.members", "presentation.faction",
                "presentation.status", "presentation.live", "presentation.noteImage.preview", "presentation.tabs.navigation",
                "inventory.get", "presentation.inventory", "item.list", "item.get", "thread.list", "thread.get", "thread.origin.get", "record.publicCard.get",
                "session.list", "session.get", "session.references", "session.backlinks",
                "record.search", "record.references", "record.backlinks", "record.lifecycle.get", "record.lifecycle.list", "record.deletePreview",
                "session.places", "session.placeBacklinks",
                "map.list", "map.get", "map.snap", "map.measure",
                "template.preview", "template.list", "template.get",
                "scene.list", "scene.get", "creature.definition.list", "creature.definition.get",
                "creature.instance.list", "creature.instance.get",
                "token.list", "token.get", "token.previewMove",
                "history.status"
            ],
            mutations: &[
                "operation.start", "operation.cancel", "operation.takeResult", "campaign.new", "campaign.open", "campaign.close", "campaign.save", "campaign.saveCopy", "recovery.checkpoint", "recovery.autoCheckpoint", "recovery.restore", "workspace.apply", "asset.import",
                "presentation.stage", "presentation.layers.apply", "presentation.tabs.apply", "presentation.play", "presentation.pause",
                "presentation.resume", "presentation.discard", "presentation.stop", "presentation.new", "presentation.heartbeat",
                "npc.create", "npc.update", "npc.undo", "npc.redo",
                "location.create", "location.update", "knowledge.set", "playerLink.set",
                "faction.create", "faction.update", "faction.affiliation.set", "faction.structure.set", "inventory.update",
                "item.create", "item.update", "item.delete",
                "thread.create", "thread.update", "record.publicCard.set", "record.publicCard.reveal",
                "session.create", "session.update", "session.capture", "session.visit.record", "session.visit.update",
                "session.visit.remove", "session.visit.reorder", "session.beat.setPlace",
                "map.create", "map.pin.createWithLocation", "map.update", "map.calibrate", "map.configure", "map.delete",
                "template.create", "template.update", "template.remove",
                "map.fog.paint", "map.visibility.set", "map.visibility.setTitle", "map.visibility.reset",
                "scene.create", "scene.update", "creature.definition.create", "creature.instance.create",
                "creature.instance.update", "token.create", "token.move", "token.remove",
                "record.archive", "record.restore", "record.deletePermanent", "history.undo", "history.redo"
            ],
            methods,
            output_schemas,
            limitations: &[
                "One independent campaign session per host; no desktop attachment.",
                "operation.start/status/cancel/takeResult manage one ephemeral pure image preparation worker/result per host. Start and takeResult require a response-bearing request. Cancellation discards the result, not a codec interrupt; no campaign or filesystem effects, no automatic retries or cancellation of persisted writes.",
                "state.subscribe and state.events provide a bounded GM-only pull journal of semantic state changes within one host epoch. Explicitly resnapshot on a gap or new host. No unsolicited messages, durable event log, reconnect attachment or mutation retry.",
                "Authoring changes require explicit save; GM workspace and Presenter checkpoints are independent. campaign.close requires stopped Presenter and explicit discard of dirty authoring, releases the package lock without saving/deleting, and keeps the host alive. EOF discards unsaved authoring work.",
                "Edit history is one in-memory stream per campaign session, bounded to 100 entries and 16 MiB; it is not persisted.",
                "campaign.inspect returns complete GM data and is not a player-safe endpoint.",
                "Records archive by default. Archived records are read-only until restoration; historical links remain. Permanent deletion is an undoable destructive edit and requires explicit confirmation, not a privacy purge. Deprecated item.delete/map.delete require confirmed:true; prefer record.deletePreview and record.deletePermanent.",
                "Map calibration, grids, movement previews and raw map records are GM-only. Fog uses a normalized 256×256 mask; visibility and public labels are explicit, private by default. The Presenter publishes saved maps using fresh redacted raster images and visible generic markers only. Private geometric circle/sector overlay previews and retained edits do not target actors, publish player data, or apply any game rules. No combat engine or map renderer is implemented.",
                "Stateless presentation cards project explicitly selected NPC, location, and faction cards and party inventory from the working copy; they do not publish or alter party knowledge. Stateful playback publishes saved records only and checkpoints Live/Next, pause, elapsed time, independent spotlight/presence and opt-in available-view hints, private view tabs and normalized public viewport framing. Hint expiry requires an explicit guarded tick. Active elapsed time checkpoints through guarded heartbeat at a five-second minimum cadence, without a semantic revision or frame change. The host must stay under GM control; forward only presentation.live to the player.",
                "First campaign.save verifies a privately staged package, publishes without replacement, and adopts it under a writer lock. published_not_adopted reports a publishedPath when adoption fails; the draft remains unsaved.",
                "campaign.saveCopy creates a verified copy of the last committed database and referenced assets, including committed workspace and presentation checkpoints. Unsaved authoring changes are excluded; the source session is unchanged.",
                "workspace.apply manages typed single-window GM layouts, tabs, view positions, and navigation. Saved-package changes checkpoint immediately without saving authoring edits or publishing to the projector; legacy Dockview state is preserved separately.",
                "Game-session preparation, explicit visits and planned beat places are persistent GM data. Movement, navigation and playback never record visits. Remaining native UI integration is deferred.",
                "recovery.checkpoint explicitly captures accepted dirty GM authoring and workspace state to a verified immutable portable file outside campaign packages. recovery.inspect verifies and summarizes it. recovery.restore optionally guards the inspected integrity digest and creates a new unsaved campaign identity with no history, saved package or Presenter state; it never opens or merges the source. recovery.autoCheckpoint captures the accepted state plus optional private unapplied editor fields into an app-owned private store with five retained snapshots; recovery.autoList lists verified candidates; recovery.readDraft returns the private review fields only with the inspected exact integrity digest. No implicit restore or authoring Save.",
                "asset.prepareImage validates and converts compact base64 PNG/JPEG/still WebP input, returns a WebP data URL and actual output dimensions, requires no campaign and does not write anything. asset.import installs already-encoded PNG/JPEG/WebP data URLs into an open saved package; no expectedRevision or conversion.",
                "outputSchemas describes successful results for every advertised method, generated from the actual serialization DTOs. Schema documents are typed object/boolean JSON Schema values; structured errors are separate."
            ]
        }).expect("discovery serializes")
    }

    pub fn inspect(&self) -> Value {
        serde_json::to_value(CampaignInspection {
            revision: self.revision,
            dirty: self.dirty,
            path: self.storage.as_ref().map(|storage| &storage.folder),
            campaign: self.campaign.as_ref(),
        })
        .expect("campaign inspection serializes")
    }

    /// Builds a display card for a GM-selected NPC from the current working campaign.
    ///
    /// # Errors
    ///
    /// Returns an error if no campaign is active or the NPC ID is unknown.
    pub fn npc_card(&self, npc_id: &str) -> Result<presentation::NpcCard<'_>, CoreError> {
        require_active(self.campaign()?, LifecycleKind::Npc, npc_id)?;
        let npc = self.find_npc(npc_id)?;
        let package = self
            .storage
            .as_ref()
            .map(|storage| storage.folder.as_path());
        Ok(presentation::NpcCard {
            kind: presentation::NpcCardKind::Npc,
            name: &npc.name,
            description: &npc.presentation.player_description,
            portrait_url: npc
                .presentation
                .portrait
                .as_ref()
                .and_then(|image| presentation::image_url(&image.url, package)),
        })
    }

    /// Builds a display card for a GM-selected location. This does not reveal
    /// the location to the party or include its hierarchy, banner or GM notes.
    ///
    /// # Errors
    /// Returns an error if no campaign is active or the location ID is unknown.
    pub fn location_card(
        &self,
        location_id: &str,
    ) -> Result<presentation::LocationCard<'_>, CoreError> {
        require_active(self.campaign()?, LifecycleKind::Location, location_id)?;
        let location = self
            .campaign()?
            .locations
            .iter()
            .find(|location| location.id == location_id)
            .ok_or_else(|| CoreError::new("not_found", "Location not found."))?;
        let package = self
            .storage
            .as_ref()
            .map(|storage| storage.folder.as_path());
        Ok(presentation::LocationCard {
            kind: presentation::LocationCardKind::Location,
            name: &location.name,
            description: &location.public_description,
            image_url: location
                .image
                .as_ref()
                .and_then(|image| presentation::image_url(&image.url, package)),
            links: self
                .saved_campaign
                .as_ref()
                .map(|saved| {
                    saved.player_link_reveals.summaries(
                        saved,
                        party_knowledge::KnowledgeKind::Location,
                        location_id,
                    )
                })
                .transpose()
                .map_err(|e| CoreError::new("validation", e))?
                .unwrap_or_default(),
        })
    }

    /// Builds a display card for a GM-selected faction from its public fields.
    ///
    /// # Errors
    /// Returns an error if no campaign is active or the faction ID is unknown.
    pub fn faction_card(
        &self,
        faction_id: &str,
    ) -> Result<presentation::FactionCard<'_>, CoreError> {
        require_active(self.campaign()?, LifecycleKind::Faction, faction_id)?;
        let faction = self
            .campaign()?
            .factions
            .iter()
            .find(|faction| faction.id == faction_id)
            .ok_or_else(|| CoreError::new("not_found", "Faction not found."))?;
        let package = self
            .storage
            .as_ref()
            .map(|storage| storage.folder.as_path());
        Ok(presentation::FactionCard {
            kind: presentation::FactionCardKind::Faction,
            name: &faction.name,
            description: &faction.description,
            image_url: faction
                .image
                .as_ref()
                .and_then(|image| presentation::image_url(&image.url, package)),
            links: self
                .saved_campaign
                .as_ref()
                .map(|saved| {
                    saved.player_link_reveals.summaries(
                        saved,
                        party_knowledge::KnowledgeKind::Faction,
                        faction_id,
                    )
                })
                .transpose()
                .map_err(|e| CoreError::new("validation", e))?
                .unwrap_or_default(),
        })
    }

    /// Builds the public party inventory without consulting the item catalog.
    ///
    /// # Errors
    /// Returns an error if no campaign is active.
    pub fn inventory_view(&self) -> Result<presentation::InventoryView<'_>, CoreError> {
        let inventory = &self.campaign()?.inventory;
        Ok(presentation::InventoryView {
            kind: presentation::InventoryViewKind::Inventory,
            inventory: presentation::PublicInventory {
                gold: inventory.gold,
                entries: inventory
                    .entries
                    .iter()
                    .map(|entry| presentation::PublicInventoryEntry {
                        id: &entry.id,
                        name: &entry.name,
                        kind: &entry.kind,
                        quantity: entry.quantity,
                        note: &entry.note,
                    })
                    .collect(),
            },
        })
    }

    fn campaign(&self) -> Result<&Campaign, CoreError> {
        self.campaign
            .as_ref()
            .ok_or_else(|| CoreError::new("no_campaign", "Create or open a campaign first."))
    }

    fn check_revision(&self, expected: u64) -> Result<(), CoreError> {
        if expected != self.revision {
            return Err(CoreError::with_revisions(
                "conflict",
                format!(
                    "Expected revision {expected}, current revision is {}.",
                    self.revision
                ),
                expected,
                self.revision,
            ));
        }
        Ok(())
    }

    fn check_switch(&self, discard: bool) -> Result<(), CoreError> {
        if self.presenter.active() {
            return Err(CoreError::new(
                "presentation_active",
                "Stop the presentation before switching campaigns.",
            ));
        }
        if self.dirty && !discard {
            return Err(CoreError::new(
                "unsaved_changes",
                "Save first, or explicitly set discardChanges.",
            ));
        }
        Ok(())
    }

    fn replace(&mut self, campaign: Campaign) {
        self.campaign = Some(campaign);
        self.history.clear();
        self.revision += 1;
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.dirty = true;
        if let Some(campaign) = &mut self.campaign {
            campaign.updated_at = self.clock.now();
        }
    }

    fn commit(
        &mut self,
        current: Campaign,
        mut next: Campaign,
        label: &str,
        mut changes: Vec<RecordChange>,
    ) -> Result<bool, CoreError> {
        player_links::prune_campaign(&mut next);
        if let Some(change) = player_links::history_change(&current, &next).map_err(json_error)? {
            changes.push(change);
        }
        if changes.is_empty() {
            return Ok(false);
        }
        note_mentions::validate_new(&current, &next)
            .map_err(|error| CoreError::new("validation", error))?;
        next.validate()
            .map_err(|error| CoreError::new("validation", error))?;
        let recorded = self
            .history
            .record(&current.id, label, changes)
            .map_err(CoreError::from)?;
        if !recorded {
            return Ok(false);
        }
        self.campaign = Some(next);
        self.changed();
        Ok(true)
    }

    fn revision_vector(&self) -> state_events::RevisionVector {
        state_events::RevisionVector {
            campaign_revision: self.revision,
            workspace_revision: self.workspace_revision,
            presentation_revision: self.presenter.revision,
            active: self.campaign.is_some(),
            dirty: self.dirty,
            saved: self.storage.is_some(),
        }
    }

    pub async fn execute(&mut self, method: &str, params: Value) -> Result<Value, CoreError> {
        let action = method.to_owned();
        let before = self.revision_vector();
        let result = self.dispatch(method, params).await;
        // Observe actual state even if a future post-commit response failure
        // prevents a success acknowledgement. Rejected unchanged requests
        // remain absent from the journal.
        self.state_events.observe(before, self.revision_vector());
        result.map_err(|mut error| {
            if error.action.is_none() {
                error.action = Some(action);
            }
            error
        })
    }

    async fn dispatch(&mut self, method: &str, params: Value) -> Result<Value, CoreError> {
        match method {
            "system.describe" => {
                parse::<Empty>(params)?;
                Ok(Self::discover())
            }
            "state.subscribe" => {
                parse::<Empty>(params)?;
                encode_output(self.state_events.baseline(self.revision_vector()))
            }
            "state.events" => {
                let input = parse::<state_events::EventsInput>(params)?;
                encode_output(
                    self.state_events
                        .events(input, self.revision_vector())
                        .map_err(|error| CoreError::new("validation", error))?,
                )
            }
            "campaign.inspect" => {
                parse::<Empty>(params)?;
                Ok(self.inspect())
            }
            "workspace.status" => {
                parse::<Empty>(params)?;
                self.workspace_status()
            }
            "workspace.apply" => self.workspace_apply(parse::<WorkspaceInput>(params)?).await,
            "presentation.heartbeat" => {
                self.presenter_heartbeat(parse::<PresenterInput>(params)?, Instant::now())
                    .await
            }
            "presentation.tabs.navigation" => {
                parse::<Empty>(params)?;
                encode_output(
                    self.presenter
                        .navigation_view(&self.campaign()?.id, self.saved_campaign.as_ref())
                        .map_err(|error| CoreError::new("validation", error))?,
                )
            }
            "presentation.status" => {
                parse::<Empty>(params)?;
                self.presenter_status()
            }
            "presentation.live" => {
                parse::<Empty>(params)?;
                Ok(self.presenter.live())
            }
            "presentation.stage" => {
                let stage = parse::<StagePresenter>(params)?;
                self.presenter_action(
                    presenter::Action::Stage,
                    PresenterInput {
                        expected_presentation_revision: stage.expected_presentation_revision,
                        campaign_id: stage.campaign_id,
                    },
                    Some(stage.selection),
                )
                .await
            }
            "presentation.tabs.apply" => {
                let input = parse::<PresenterTabsInput>(params)?;
                self.presenter_action(
                    presenter::Action::Tabs(input.action),
                    PresenterInput {
                        campaign_id: input.campaign_id,
                        expected_presentation_revision: input.expected_presentation_revision,
                    },
                    None,
                )
                .await
            }
            "presentation.noteImage.preview" => {
                let input = parse::<NoteImagePreviewInput>(params)?;
                self.check_revision(input.expected_revision)?;
                self.check_presenter_guard(&PresenterInput {
                    campaign_id: input.campaign_id,
                    expected_presentation_revision: input.expected_presentation_revision,
                })?;
                if self.dirty {
                    return Err(CoreError::new(
                        "validation",
                        "Save accepted note authoring before previewing a spotlight.",
                    ));
                }
                let campaign = self.saved_campaign.as_ref().ok_or_else(|| {
                    CoreError::new("no_storage", "Save campaign before presenting.")
                })?;
                let storage = self.storage.as_ref().ok_or_else(|| {
                    CoreError::new("no_storage", "Save campaign before presenting.")
                })?;
                let preview =
                    note_image_spotlight::preview(campaign, &storage.folder, &input.source)
                        .map_err(|e| CoreError::new("validation", e))?;
                encode_output(preview)
            }
            "presentation.layers.apply" => {
                let layers = parse::<PresenterLayersInput>(params)?;
                if let presenter::LayerAction::SetNoteImageSpotlight {
                    expected_revision,
                    confirmed,
                    ..
                } = &layers.action
                {
                    self.check_revision(*expected_revision)?;
                    if self.dirty || !*confirmed {
                        return Err(CoreError::new(
                            "validation",
                            "Save and explicitly confirm the reviewed note image first.",
                        ));
                    }
                }

                self.presenter_action(
                    presenter::Action::Layer(layers.action),
                    PresenterInput {
                        expected_presentation_revision: layers.expected_presentation_revision,
                        campaign_id: layers.campaign_id,
                    },
                    None,
                )
                .await
            }
            "presentation.play"
            | "presentation.pause"
            | "presentation.resume"
            | "presentation.discard"
            | "presentation.stop"
            | "presentation.new" => {
                let action = match method {
                    "presentation.play" => presenter::Action::Play,
                    "presentation.pause" => presenter::Action::Pause,
                    "presentation.resume" => presenter::Action::Resume,
                    "presentation.discard" => presenter::Action::Discard,
                    "presentation.stop" => presenter::Action::Stop,
                    _ => presenter::Action::New,
                };
                self.presenter_action(action, parse::<PresenterInput>(params)?, None)
                    .await
            }
            "campaign.new" => self.campaign_new(parse::<NewCampaign>(params)?),
            "campaign.open" => self.campaign_open(parse::<OpenCampaign>(params)?).await,
            "campaign.close" => self.campaign_close(parse::<CloseCampaign>(params)?),
            "campaign.save" => self.campaign_save(parse::<SaveCampaign>(params)?).await,
            "campaign.saveCopy" => {
                self.campaign_save_copy(parse::<SaveCampaignCopy>(params)?)
                    .await
            }
            "recovery.checkpoint" => {
                self.recovery_checkpoint(parse::<RecoveryCheckpointInput>(params)?)
            }
            "recovery.autoCheckpoint" => {
                self.recovery_auto_checkpoint(parse::<AutoRecoveryCheckpointInput>(params)?)
            }
            "recovery.autoList" => {
                let _: Empty = parse(params)?;
                encode_output(
                    recovery::auto_list().map_err(|error| CoreError::new("storage", error))?,
                )
            }
            "recovery.inspect" => {
                let input = parse::<RecoveryInspectInput>(params)?;
                let summary = recovery::inspect(&input.path)
                    .map_err(|error| CoreError::new("storage", error))?;
                encode_output(summary)
            }
            "recovery.readDraft" => {
                let input = parse::<RecoveryReadDraftInput>(params)?;
                let recovered =
                    recovery::restore(&input.path).map_err(|e| CoreError::new("storage", e))?;
                if recovered.summary.integrity_sha256() != input.expected_integrity_sha256 {
                    return Err(CoreError::new(
                        "recovery_changed",
                        "Recovery snapshot differs from the inspected digest.",
                    ));
                }
                encode_output(recovery::RecoveryDraftReadback {
                    fields: recovered.draft_fields,
                })
            }
            "recovery.restore" => self.recovery_restore(parse::<RecoveryRestoreInput>(params)?),
            "asset.import" => self.asset_import(parse::<AssetImport>(params)?),
            "operation.start" => encode_output(
                self.image_operations
                    .start(self.state_events.epoch(), parse(params)?)
                    .map_err(image_operation_error)?,
            ),
            "operation.status" => encode_output(
                self.image_operations
                    .status(parse(params)?)
                    .map_err(image_operation_error)?,
            ),
            "operation.cancel" => encode_output(
                self.image_operations
                    .cancel(parse(params)?)
                    .map_err(image_operation_error)?,
            ),
            "operation.takeResult" => encode_output(
                self.image_operations
                    .take(parse(params)?)
                    .map_err(image_operation_error)?,
            ),
            "asset.prepareImage" => {
                let input = parse::<PrepareImage>(params)?;
                if self.image_operations.worker_running() {
                    return Err(image_operation_error(image_operations::Error::Busy));
                }
                let prepared = campaign_media::prepare_image_base64(&input.base64)
                    .map_err(|error| CoreError::new("validation", error))?;
                encode_output(PreparedImageResult {
                    data_url: prepared.data_url,
                    width: prepared.width,
                    height: prepared.height,
                })
            }
            "record.lifecycle.get" => {
                let input = parse::<RecordLifecycleGet>(params)?;
                let campaign = self.campaign()?;
                let record = campaign
                    .record_lifecycle
                    .describe(campaign, &input.target)
                    .map_err(lifecycle_error)?;
                encode_output(LifecycleRecordResult {
                    revision: self.revision,
                    record,
                })
            }
            "record.lifecycle.list" => {
                let input = parse::<LifecycleList>(params)?;
                let campaign = self.campaign()?;
                encode_output(
                    campaign
                        .record_lifecycle
                        .list(campaign, self.revision, input)
                        .map_err(lifecycle_error)?,
                )
            }
            "record.archive" => self
                .set_record_lifecycle(parse::<SetRecordLifecycle>(params)?, RecordStatus::Archived),
            "record.restore" => self
                .set_record_lifecycle(parse::<SetRecordLifecycle>(params)?, RecordStatus::Active),
            "record.deletePreview" => {
                let input = parse::<RecordLifecycleGet>(params)?;
                let campaign = self.campaign()?;
                let record = campaign
                    .record_lifecycle
                    .describe(campaign, &input.target)
                    .map_err(lifecycle_error)?;
                let impact = record_lifecycle::delete_impact(campaign, &input.target)
                    .map_err(lifecycle_error)?;
                encode_output(DeletePreviewResult {revision:self.revision,record,impact,
                    confirmation_message:"Permanently remove this record from the working campaign? Undo may restore it; history and existing backups may retain it. Operational placements are cleaned up; historical links remain."})
            }
            "record.deletePermanent" => {
                let input = parse::<PermanentDeleteRecord>(params)?;
                self.check_revision(input.expected_revision)?;
                record_lifecycle::validate_confirmation(
                    self.campaign()?,
                    &input.target,
                    &input.confirmation,
                )
                .map_err(lifecycle_error)?;
                self.delete_record(input.target)
            }
            "npc.list" => {
                parse::<Empty>(params)?;
                let campaign = self.campaign()?;
                encode_output(NpcListResult {
                    revision: self.revision,
                    npcs: campaign
                        .npcs
                        .iter()
                        .filter(|r| {
                            !campaign
                                .record_lifecycle
                                .is_archived(LifecycleKind::Npc, &r.id)
                        })
                        .collect(),
                })
            }
            "npc.get" => self.npc_get(parse::<GetNpc>(params)?),
            "presentation.npc" => {
                let input = parse::<GetNpc>(params)?;
                encode_output(self.npc_card(&input.npc_id)?)
            }
            "npc.create" => self.npc_create(parse::<CreateNpc>(params)?),
            "npc.update" => self.npc_update(params),
            "npc.undo" => self.npc_history(parse::<HistoryStep>(params)?, false),
            "npc.redo" => self.npc_history(parse::<HistoryStep>(params)?, true),
            "knowledge.list" => {
                let input = parse::<KnowledgeList>(params)?;
                let campaign = self.campaign()?;
                let records = campaign
                    .party_knowledge
                    .records(campaign, input.kind)
                    .map_err(knowledge_error)?;
                encode_output(KnowledgeListResult {
                    revision: self.revision,
                    records,
                })
            }
            "knowledge.get" => {
                let input = parse::<KnowledgeGet>(params)?;
                let campaign = self.campaign()?;
                let state = campaign
                    .party_knowledge
                    .state(campaign, &input.target)
                    .map_err(knowledge_error)?;
                encode_output(KnowledgeResult {
                    revision: self.revision,
                    target: input.target,
                    state,
                })
            }
            "knowledge.set" => self.knowledge_set(parse::<KnowledgeSet>(params)?),
            "location.list" => {
                parse::<Empty>(params)?;
                let campaign = self.campaign()?;
                encode_output(LocationListResult {
                    revision: self.revision,
                    locations: campaign
                        .locations
                        .iter()
                        .filter(|r| {
                            !campaign
                                .record_lifecycle
                                .is_archived(LifecycleKind::Location, &r.id)
                        })
                        .collect(),
                })
            }
            "playerLink.list" => {
                parse::<Empty>(params)?;
                encode_output(PlayerLinksResult {
                    revision: self.revision,
                    links: self.campaign()?.player_link_reveals.links(),
                })
            }
            "playerLink.set" => {
                let input = parse::<SetPlayerLink>(params)?;
                self.check_revision(input.expected_revision)?;
                let current = self.campaign()?.clone();
                let mut next = current.clone();
                next.player_link_reveals
                    .set(&current, input.link, input.revealed)
                    .map_err(|e| CoreError::new("validation", e))?;
                self.commit(current, next, "Set player link visibility", vec![])?;
                encode_output(PlayerLinksResult {
                    revision: self.revision,
                    links: self.campaign()?.player_link_reveals.links(),
                })
            }
            "location.get" => self.location_get(parse::<GetLocation>(params)?),
            "presentation.location" => {
                let input = parse::<GetLocation>(params)?;
                encode_output(self.location_card(&input.location_id)?)
            }
            "location.create" => self.location_create(parse::<CreateLocation>(params)?),
            "location.update" => self.location_update(parse::<UpdateLocation>(params)?),
            "faction.list" => {
                parse::<Empty>(params)?;
                let campaign = self.campaign()?;
                encode_output(FactionListResult {
                    revision: self.revision,
                    factions: campaign
                        .factions
                        .iter()
                        .filter(|r| {
                            !campaign
                                .record_lifecycle
                                .is_archived(LifecycleKind::Faction, &r.id)
                        })
                        .collect(),
                })
            }
            "faction.get" => self.faction_get(parse::<GetFaction>(params)?),
            "presentation.faction" => {
                let input = parse::<GetFaction>(params)?;
                encode_output(self.faction_card(&input.faction_id)?)
            }
            "faction.create" => self.faction_create(parse::<CreateFaction>(params)?),
            "faction.update" => self.faction_update(params),
            "faction.members" => {
                self.faction_members(parse::<faction_relationships::MemberQuery>(params)?)
            }
            "faction.affiliation.set" => {
                self.faction_affiliation_set(parse::<SetFactionAffiliation>(params)?)
            }
            "faction.structure.set" => {
                self.faction_structure_set(parse::<SetFactionStructure>(params)?)
            }
            "inventory.get" => {
                parse::<Empty>(params)?;
                encode_output(InventoryResult {
                    revision: self.revision,
                    inventory: &self.campaign()?.inventory,
                })
            }
            "presentation.inventory" => {
                parse::<Empty>(params)?;
                encode_output(self.inventory_view()?)
            }
            "inventory.update" => self.inventory_update(parse::<UpdateInventory>(params)?),
            "item.list" => {
                parse::<Empty>(params)?;
                let campaign = self.campaign()?;
                encode_output(ItemListResult {
                    revision: self.revision,
                    items: campaign
                        .items
                        .iter()
                        .filter(|r| {
                            !campaign
                                .record_lifecycle
                                .is_archived(LifecycleKind::Item, &r.id)
                        })
                        .collect(),
                    item_fields: &campaign.item_fields,
                })
            }
            "item.get" => self.item_get(parse::<GetItem>(params)?),
            "item.create" => self.item_create(parse::<CreateItem>(params)?),
            "item.update" => self.item_update(params),
            "record.publicCard.get" => {
                self.public_card_get(parse::<PublicCardTargetInput>(params)?)
            }
            "record.publicCard.set" => self.public_card_set(parse::<SetPublicCard>(params)?),
            "record.publicCard.reveal" => {
                self.public_card_reveal(parse::<RevealPublicCard>(params)?)
            }
            "item.delete" => self.item_delete(parse::<DeleteItem>(params)?),
            "thread.list" => {
                parse::<Empty>(params)?;
                let campaign = self.campaign()?;
                encode_output(ThreadListResult {
                    revision: self.revision,
                    threads: campaign
                        .threads
                        .iter()
                        .filter(|r| {
                            !campaign
                                .record_lifecycle
                                .is_archived(LifecycleKind::Thread, &r.id)
                        })
                        .collect(),
                })
            }
            "thread.get" => self.thread_get(parse::<GetThread>(params)?),
            "thread.create" => self.thread_create(parse::<CreateThread>(params)?),
            "thread.update" => self.thread_update(params),
            "thread.origin.get" => {
                let input = parse::<GetThread>(params)?;
                self.thread_origin_get(input)
            }
            "session.list" => {
                parse::<Empty>(params)?;
                let campaign = self.campaign()?;
                encode_output(SessionListResult {
                    revision: self.revision,
                    sessions: campaign
                        .sessions
                        .iter()
                        .filter(|r| {
                            !campaign
                                .record_lifecycle
                                .is_archived(LifecycleKind::Session, &r.id)
                        })
                        .collect(),
                })
            }
            "session.get" => self.session_get(parse::<GetSession>(params)?),
            "record.search" => {
                let input = parse::<record_search::SearchQuery>(params)?;
                let campaign = self.campaign()?;
                let page = record_search::search(campaign, self.revision, input, |kind, id| {
                    campaign.record_lifecycle.is_archived(kind, id)
                })
                .map_err(|error| CoreError::new("validation", error))?;
                encode_output(page)
            }
            "record.references" => {
                let input = parse::<record_connections::ReferenceQuery>(params)?;
                let page = record_connections::references(self.campaign()?, self.revision, input)
                    .map_err(|e| CoreError::new("validation", e))?;
                encode_output(page)
            }
            "record.backlinks" => {
                let input = parse::<record_connections::BacklinkQuery>(params)?;
                let page = record_connections::backlinks(self.campaign()?, self.revision, input)
                    .map_err(|e| CoreError::new("validation", e))?;
                encode_output(page)
            }
            "session.references" => self.session_references(parse::<GetSessionReferences>(params)?),
            "session.backlinks" => self.session_backlinks(parse::<GetSessionBacklinks>(params)?),
            "session.create" => self.session_create(parse::<CreateSession>(params)?),
            "session.update" => self.session_update(params),
            "session.capture" => self.session_capture(parse::<CaptureSessionNote>(params)?),
            "session.places" => self.session_places(parse::<GetSession>(params)?),
            "session.placeBacklinks" => {
                self.session_place_backlinks(parse::<GetSessionPlaceBacklinks>(params)?)
            }
            "session.visit.record" => {
                self.session_visit_record(parse::<RecordSessionVisit>(params)?)
            }
            "session.visit.update" => {
                self.session_visit_update(parse::<UpdateSessionVisit>(params)?)
            }
            "session.visit.remove" => {
                self.session_visit_remove(parse::<RemoveSessionVisit>(params)?)
            }
            "session.visit.reorder" => {
                self.session_visit_reorder(parse::<ReorderSessionVisit>(params)?)
            }
            "session.beat.setPlace" => {
                self.session_beat_set_place(parse::<SetSessionBeatPlace>(params)?)
            }
            "map.list" => {
                parse::<Empty>(params)?;
                let campaign = self.campaign()?;
                encode_output(MapListResult {
                    revision: self.revision,
                    maps: campaign
                        .maps
                        .iter()
                        .filter(|r| {
                            !campaign
                                .record_lifecycle
                                .is_archived(LifecycleKind::Map, &r.id)
                        })
                        .collect(),
                })
            }
            "map.get" => self.map_get(parse::<GetMap>(params)?),
            "template.preview" => self.template_preview(parse::<PreviewTemplate>(params)?),
            "template.list" => self.template_list(parse::<GetMap>(params)?),
            "template.get" => self.template_get(parse::<GetTemplate>(params)?),
            "template.create" => self.template_create(parse::<CreateTemplate>(params)?),
            "template.update" => self.template_update(parse::<UpdateTemplate>(params)?),
            "template.remove" => self.template_remove(parse::<RemoveTemplate>(params)?),
            "map.snap" => self.map_snap(parse::<SnapMap>(params)?),
            "map.measure" => self.map_measure(parse::<MeasureMap>(params)?),
            "map.create" => self.map_create(parse::<CreateMap>(params)?),
            "map.pin.createWithLocation" => self.map_pin_create_with_location(parse(params)?),
            "map.update" => self.map_update(parse::<UpdateMap>(params)?),
            "map.calibrate" => self.map_calibrate(parse::<CalibrateMap>(params)?),
            "map.configure" => self.map_configure(parse::<ConfigureMap>(params)?),
            "map.delete" => self.map_delete(parse::<DeleteMap>(params)?),
            "map.fog.paint" => {
                let input = parse::<PaintMapFog>(params)?;
                let label = match input.mode {
                    map_visibility::FogMode::Reveal => "Reveal map fog",
                    map_visibility::FogMode::Conceal => "Conceal map fog",
                };
                self.edit_map_visibility(&input.map_id, input.expected_revision, label, |map| {
                    map.visibility.fog.paint(input.mode, &input.rects)
                })
            }
            "map.visibility.set" => {
                let input = parse::<SetMapVisibility>(params)?;
                self.edit_map_visibility(
                    &input.map_id,
                    input.expected_revision,
                    "Set map visibility",
                    |map| {
                        map.visibility.set_marker(
                            &input.target,
                            input.visible,
                            input.public_label,
                            &map.pins,
                            &map.tokens,
                            map.party.as_ref(),
                        )
                    },
                )
            }
            "map.visibility.setTitle" => {
                let input = parse::<SetMapPublicTitle>(params)?;
                self.edit_map_visibility(
                    &input.map_id,
                    input.expected_revision,
                    "Set public map title",
                    |map| map.visibility.set_title(input.public_title),
                )
            }
            "map.visibility.reset" => {
                let input = parse::<ResetMapVisibility>(params)?;
                self.edit_map_visibility(
                    &input.map_id,
                    input.expected_revision,
                    "Reset map visibility",
                    |map| {
                        if map.visibility.is_default_hidden() {
                            return Ok(false);
                        }
                        map.visibility = map_visibility::MapVisibility::default();
                        Ok(true)
                    },
                )
            }
            "creature.definition.list" => {
                parse::<Empty>(params)?;
                let campaign = self.campaign()?;
                encode_output(DefinitionListResult {
                    revision: self.revision,
                    definitions: campaign
                        .creature_definitions
                        .iter()
                        .filter(|r| {
                            !campaign
                                .record_lifecycle
                                .is_archived(LifecycleKind::CreatureDefinition, &r.id)
                        })
                        .collect(),
                })
            }
            "scene.list" => {
                parse::<Empty>(params)?;
                let campaign = self.campaign()?;
                encode_output(SceneListResult {
                    revision: self.revision,
                    scenes: campaign
                        .scenes
                        .iter()
                        .filter(|scene| {
                            !campaign
                                .record_lifecycle
                                .is_archived(LifecycleKind::Scene, &scene.id)
                        })
                        .map(scene::SceneCue::summary)
                        .collect(),
                })
            }
            "scene.get" => {
                let input = parse::<GetScene>(params)?;
                let scene = self
                    .campaign()?
                    .scenes
                    .iter()
                    .find(|scene| scene.id == input.scene_id)
                    .ok_or_else(|| CoreError::new("not_found", "Scene not found."))?;
                encode_output(SceneResult {
                    revision: self.revision,
                    scene,
                })
            }
            "scene.create" => self.scene_create(parse::<CreateScene>(params)?),
            "scene.update" => self.scene_update(parse::<UpdateScene>(params)?),
            "creature.definition.get" => {
                self.creature_definition_get(parse::<GetCreatureDefinition>(params)?)
            }
            "creature.definition.create" => {
                self.creature_definition_create(parse::<CreateCreatureDefinition>(params)?)
            }
            "creature.instance.list" => {
                parse::<Empty>(params)?;
                let campaign = self.campaign()?;
                encode_output(InstanceListResult {
                    revision: self.revision,
                    instances: campaign
                        .creature_instances
                        .iter()
                        .filter(|r| {
                            !campaign
                                .record_lifecycle
                                .is_archived(LifecycleKind::CreatureInstance, &r.id)
                        })
                        .collect(),
                })
            }
            "creature.instance.get" => {
                self.creature_instance_get(parse::<GetCreatureInstance>(params)?)
            }
            "creature.instance.create" => {
                self.creature_instance_create(parse::<CreateCreatureInstance>(params)?)
            }
            "creature.instance.update" => {
                self.creature_instance_update(parse::<UpdateCreatureInstance>(params)?)
            }
            "token.list" => self.token_list(parse::<ListTokens>(params)?),
            "token.get" => self.token_get(parse::<GetToken>(params)?),
            "token.previewMove" => self.token_preview_move(parse::<PreviewTokenMove>(params)?),
            "token.create" => self.token_create(parse::<CreateToken>(params)?),
            "token.move" => self.token_move(parse::<MoveToken>(params)?),
            "token.remove" => self.token_remove(parse::<RemoveToken>(params)?),
            "history.status" => self.history_status(),
            "history.undo" => self.history_step(parse::<HistoryInput>(params)?, false),
            "history.redo" => self.history_step(parse::<HistoryInput>(params)?, true),
            _ => Err(CoreError::new(
                "method_not_found",
                format!("Unknown method: {method}"),
            )),
        }
    }

    fn campaign_new(&mut self, input: NewCampaign) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        self.check_switch(input.discard_changes)?;
        let now = self.clock.now();
        let campaign = Campaign {
            format: "ttrpg-campaign".into(),
            schema_version: 1,
            id: self.ids.next_id(),
            name: input.name.trim().into(),
            created_at: now.clone(),
            updated_at: now,
            statblock_field_set: StatblockFieldSet::default(),
            party_knowledge: Default::default(),
            record_lifecycle: Default::default(),
            player_link_reveals: Default::default(),
            npcs: Vec::new(),
            locations: Vec::new(),
            factions: Vec::new(),
            maps: Vec::new(),
            threads: Vec::new(),
            sessions: Vec::new(),
            creature_definitions: Vec::new(),
            creature_instances: Vec::new(),
            scenes: Vec::new(),
            inventory: PartyInventory::default(),
            items: Vec::new(),
            item_fields: Vec::new(),
            workspace: None,
            section: None,
            sidebar: Sidebar {
                width: 256.0,
                open: true,
            },
        };
        campaign
            .validate()
            .map_err(|error| CoreError::new("validation", error))?;
        self.storage = None;
        self.saved_campaign = None;
        self.presenter.restore(presenter::Checkpoint::default());
        self.native_workspace = native_workspace::State::default();
        self.workspace_revision += 1;
        self.workspace_persisted = false;
        self.replace(campaign);
        self.dirty = true;
        Ok(self.inspect())
    }

    async fn campaign_open(&mut self, input: OpenCampaign) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        self.check_switch(input.discard_changes)?;
        // Build and validate before replacing any working state or history.
        let storage = storage::Storage::open(&input.path, false).await?;
        let campaign = storage.load().await?;
        let checkpoint = storage.load_checkpoint(&campaign.id).await?;
        let native = storage.load_workspace(&campaign.id).await?;
        let workspace_persisted = native.is_some();
        let native_workspace = match native {
            Some(workspace) => workspace,
            None => native_workspace::State::import_legacy(
                &serde_json::to_value(&campaign.workspace).map_err(json_error)?,
                campaign.sidebar.open,
                campaign.sidebar.width,
                |destination| workspace_destination_available(&campaign, destination),
            ),
        };
        self.saved_campaign = Some(campaign.clone());
        self.presenter.restore(checkpoint);
        self.native_workspace = native_workspace;
        self.workspace_revision += 1;
        self.workspace_persisted = workspace_persisted;
        self.storage = Some(storage);
        self.replace(campaign);
        self.dirty = false;
        Ok(self.inspect())
    }

    /// Explicitly end the active campaign session while leaving the host
    /// alive. The committed package and independently saved checkpoints are
    /// untouched; Stop/Save/Discard remain explicit decisions by the GM.
    fn campaign_close(&mut self, input: CloseCampaign) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        self.check_switch(input.discard_changes)?;
        if self.campaign.is_none() {
            return encode_output(ClosedCampaignResult {
                revision: self.revision,
                dirty: false,
                path: (),
                campaign: (),
            });
        }
        self.storage = None;
        self.campaign = None;
        self.saved_campaign = None;
        self.presenter.restore(presenter::Checkpoint::default());
        self.native_workspace = native_workspace::State::default();
        self.workspace_revision += 1;
        self.workspace_persisted = false;
        self.history.clear();
        self.revision += 1;
        self.dirty = false;
        encode_output(ClosedCampaignResult {
            revision: self.revision,
            dirty: false,
            path: (),
            campaign: (),
        })
    }

    fn recovery_checkpoint(&self, input: RecoveryCheckpointInput) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let campaign = self.campaign()?;
        if !self.dirty {
            return Err(CoreError::new(
                "validation",
                "No accepted unsaved authoring changes to recover.",
            ));
        }
        let source = match (&self.storage, &self.saved_campaign) {
            (Some(storage), Some(saved)) => Some((storage.folder.as_path(), saved)),
            (None, None) => None,
            _ => {
                return Err(CoreError::new(
                    "storage",
                    "Recovery source state is inconsistent.",
                ))
            }
        };
        let summary = recovery::checkpoint(
            &input.path,
            campaign,
            &self.native_workspace,
            source,
            &self.clock.now(),
            self.revision,
        )
        .map_err(|error| CoreError::new("storage", error))?;
        encode_output(summary)
    }

    fn recovery_auto_checkpoint(
        &self,
        input: AutoRecoveryCheckpointInput,
    ) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let campaign = self.campaign()?;
        if !self.dirty && input.draft_fields.is_empty() {
            return Err(CoreError::new(
                "validation",
                "No accepted unsaved authoring changes to recover.",
            ));
        }
        let source = match (&self.storage, &self.saved_campaign) {
            (Some(storage), Some(saved)) => Some((storage.folder.as_path(), saved)),
            (None, None) => None,
            _ => {
                return Err(CoreError::new(
                    "storage",
                    "Recovery source state is inconsistent.",
                ))
            }
        };
        encode_output(
            recovery::auto_checkpoint(
                campaign,
                &self.native_workspace,
                source,
                &self.clock.now(),
                self.revision,
                &input.draft_fields,
            )
            .map_err(|error| CoreError::new("storage", error))?,
        )
    }

    fn recovery_restore(&mut self, input: RecoveryRestoreInput) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        self.check_switch(input.discard_changes)?;
        let recovered =
            recovery::restore(&input.path).map_err(|error| CoreError::new("storage", error))?;
        // Compare the digest of the very same verified parsed snapshot that
        // will be adopted; never perform a second path read or trust an
        // unverified envelope digest. Rejection happens before ID generation
        // or any active campaign/workspace/Presenter change.
        if input
            .expected_integrity_sha256
            .as_deref()
            .is_some_and(|expected| expected != recovered.summary.integrity_sha256())
        {
            return Err(CoreError::new("recovery_changed", "Recovery snapshot differs from the inspected integrity digest. Inspect the file again before restoring."));
        }
        let mut campaign = recovered.campaign;
        // A recovery is a detached fork, not the original campaign identity.
        // Record IDs and historical links are preserved together.
        let new_id = self.ids.next_id();
        if new_id == campaign.id
            || self
                .campaign
                .as_ref()
                .is_some_and(|current| current.id == new_id)
        {
            return Err(CoreError::new(
                "validation",
                "Could not assign a fresh recovered campaign identity.",
            ));
        }
        campaign.id = new_id;
        let now = self.clock.now();
        campaign.created_at = now.clone();
        campaign.updated_at = now;
        campaign
            .validate()
            .map_err(|error| CoreError::new("validation", error))?;
        self.storage = None;
        self.saved_campaign = None;
        self.presenter.restore(presenter::Checkpoint::default());
        self.native_workspace = recovered.workspace;
        self.workspace_revision += 1;
        self.workspace_persisted = false;
        self.replace(campaign);
        self.dirty = true;
        Ok(self.inspect())
    }

    async fn campaign_save(&mut self, input: SaveCampaign) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let campaign = self.campaign()?.clone();
        if let Some(storage) = &mut self.storage {
            if let Some(path) = input.path {
                if path
                    .canonicalize()
                    .map_err(|error| CoreError::new("storage", error.to_string()))?
                    != storage.folder
                {
                    return Err(CoreError::new(
                        "validation",
                        "Use campaign.saveCopy for a different destination; omit path when saving an open campaign.",
                    ));
                }
            }
            // Project only changed public fields, and write the candidate
            // checkpoint in the SAME transaction as its source record save.
            let previous = self
                .saved_campaign
                .as_ref()
                .ok_or_else(|| CoreError::new("internal", "Open storage has no saved campaign."))?;
            let candidate = self
                .presenter
                .refresh(previous, &campaign, &storage.folder, Instant::now())
                .map_err(|error| CoreError::new("validation", error))?;
            let checkpoint_changed = candidate.revision != self.presenter.revision;
            storage
                .save_with_state(
                    &campaign,
                    checkpoint_changed.then(|| candidate.checkpoint()),
                    (!self.workspace_persisted).then_some(&self.native_workspace),
                )
                .await?;
            self.presenter = candidate;
        } else {
            let path = input
                .path
                .ok_or_else(|| CoreError::new("invalid_params", "First save requires path."))?;
            let adopted = self.create_initial_storage(&path, &campaign).await?;
            self.storage = Some(adopted);
        }
        self.saved_campaign = Some(campaign);
        self.workspace_persisted = true;
        self.dirty = false;
        self.revision += 1;
        Ok(self.inspect())
    }

    async fn create_initial_storage(
        &mut self,
        path: &std::path::Path,
        campaign: &Campaign,
    ) -> Result<storage::Storage, CoreError> {
        #[cfg(test)]
        if let Some(hook) = self.initial_save_hook.take() {
            return Ok(storage::Storage::create_committed_with_hook(
                path,
                campaign,
                &self.native_workspace,
                hook,
            )
            .await?);
        }
        Ok(storage::Storage::create_committed(path, campaign, &self.native_workspace).await?)
    }

    fn workspace_status(&self) -> Result<Value, CoreError> {
        let campaign = self.campaign()?;
        let available = |destination: &native_workspace::Destination| {
            workspace_destination_available(campaign, destination)
        };
        encode_output(WorkspaceResult {
            campaign_id: &campaign.id,
            workspace_revision: self.workspace_revision,
            persisted: self.workspace_persisted,
            layout_dirty: self.native_workspace.layout_dirty(),
            can_go_back: self
                .native_workspace
                .can_navigate(native_workspace::Direction::Back, &available),
            can_go_forward: self
                .native_workspace
                .can_navigate(native_workspace::Direction::Forward, &available),
            state: &self.native_workspace,
        })
    }

    async fn workspace_apply(&mut self, input: WorkspaceInput) -> Result<Value, CoreError> {
        let campaign = self.campaign()?;
        if campaign.id != input.campaign_id {
            return Err(CoreError::new(
                "conflict",
                "Workspace belongs to a different campaign.",
            ));
        }
        if self.workspace_revision != input.expected_workspace_revision {
            return Err(CoreError::with_revisions(
                "conflict",
                "Workspace revision does not match.",
                input.expected_workspace_revision,
                self.workspace_revision,
            ));
        }
        let mut candidate = self.native_workspace.clone();
        let changed = candidate
            .apply(input.action, |destination| {
                workspace_destination_available(campaign, destination)
            })
            .map_err(|error| CoreError::new("validation", error))?;
        if changed {
            // Never save the dirty authoring snapshot to checkpoint workspace
            // navigation. The new state becomes visible only after persistence
            // succeeds (or immediately in an unsaved new campaign).
            if let Some(storage) = &mut self.storage {
                storage
                    .save_workspace(&input.campaign_id, &candidate)
                    .await?;
                self.workspace_persisted = true;
            }
            self.native_workspace = candidate;
            self.workspace_revision += 1;
        }
        self.workspace_status()
    }

    async fn campaign_save_copy(&self, input: SaveCampaignCopy) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        self.campaign()?;
        let storage = self.storage.as_ref().ok_or_else(|| {
            CoreError::new("no_storage", "Save the campaign before creating a copy.")
        })?;
        let copied = storage.copy_committed(&input.path).await?;
        encode_output(CampaignCopyResult {
            revision: self.revision,
            copy_path: copied.path,
            asset_count: copied.asset_count,
            database_version: copied.database_version,
        })
    }

    fn presenter_status(&self) -> Result<Value, CoreError> {
        let campaign = self.campaign()?;
        self.presenter
            .status_for_campaign(&campaign.id, Instant::now())
            .map_err(|error| CoreError::new("validation", error))
    }

    async fn presenter_heartbeat(
        &mut self,
        input: PresenterInput,
        now: Instant,
    ) -> Result<Value, CoreError> {
        self.check_presenter_guard(&input)?;
        let campaign = self
            .saved_campaign
            .as_ref()
            .ok_or_else(|| CoreError::new("no_storage", "Save the campaign before presenting."))?;
        let storage = self
            .storage
            .as_mut()
            .ok_or_else(|| CoreError::new("no_storage", "Save the campaign before presenting."))?;
        let candidate = self
            .presenter
            .heartbeat(&campaign.id, now)
            .map_err(|error| CoreError::new("validation", error))?;
        let checkpointed = candidate.is_some();
        if let Some(candidate) = candidate {
            storage
                .save_checkpoint(&campaign.id, candidate.checkpoint())
                .await?;
            self.presenter = candidate;
        }
        encode_output(HeartbeatResult {
            campaign_id: &campaign.id,
            presentation_revision: self.presenter.revision,
            checkpointed,
            elapsed_ms: self.presenter.elapsed_ms(now),
        })
    }

    fn check_presenter_guard(&self, input: &PresenterInput) -> Result<(), CoreError> {
        let active_campaign_id = &self.campaign()?.id;
        if *active_campaign_id != input.campaign_id {
            return Err(CoreError::new(
                "conflict",
                "Presentation belongs to a different campaign.",
            ));
        }
        if self.presenter.revision != input.expected_presentation_revision {
            return Err(CoreError::with_revisions(
                "conflict",
                "Presentation revision does not match.",
                input.expected_presentation_revision,
                self.presenter.revision,
            ));
        }
        Ok(())
    }

    async fn presenter_action(
        &mut self,
        action: presenter::Action,
        input: PresenterInput,
        selection: Option<presenter::Selection>,
    ) -> Result<Value, CoreError> {
        self.check_presenter_guard(&input)?;
        let campaign = self
            .saved_campaign
            .as_ref()
            .ok_or_else(|| CoreError::new("no_storage", "Save the campaign before presenting."))?;
        let storage = self
            .storage
            .as_mut()
            .ok_or_else(|| CoreError::new("no_storage", "Save the campaign before presenting."))?;
        let candidate = self
            .presenter
            .transition(action, selection, campaign, &storage.folder, Instant::now())
            .map_err(|error| {
                let code = if error.ends_with("not found in saved campaign.") {
                    "not_found"
                } else {
                    "validation"
                };
                CoreError::new(code, error)
            })?;
        if candidate.revision != self.presenter.revision {
            storage
                .save_checkpoint(&campaign.id, candidate.checkpoint())
                .await?;
            self.presenter = candidate;
        }
        self.presenter_status()
    }

    fn asset_import(&mut self, input: AssetImport) -> Result<Value, CoreError> {
        let storage = self.storage.as_ref().ok_or_else(|| {
            CoreError::new(
                "no_storage",
                "Save or open the campaign before importing an asset.",
            )
        })?;
        let mime = input
            .data
            .strip_prefix("data:")
            .and_then(|rest| rest.split_once(';'))
            .map(|(mime, _)| mime);
        if !matches!(mime, Some("image/png" | "image/jpeg" | "image/webp")) {
            return Err(CoreError::new(
                "validation",
                "asset.import accepts PNG, JPEG, or WebP image data URLs.",
            ));
        }
        let mut node = json!({"type": "img", "url": input.data});
        assets::transform_images(&mut node, &storage.folder, true)?;
        let url = node["url"]
            .as_str()
            .ok_or_else(|| CoreError::new("internal", "Imported asset has no URL."))?
            .to_owned();
        encode_output(AssetImportResult {
            revision: self.revision,
            url,
        })
    }

    fn find_npc(&self, npc_id: &str) -> Result<&Npc, CoreError> {
        self.campaign()?
            .npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .ok_or_else(|| CoreError::new("not_found", "NPC not found."))
    }

    fn npc_get(&self, input: GetNpc) -> Result<Value, CoreError> {
        let npc = self.find_npc(&input.npc_id)?;
        encode_output(NpcResult {
            revision: self.revision,
            npc,
        })
    }

    fn npc_create(&mut self, input: CreateNpc) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let npc = Npc {
            id: self.ids.next_id(),
            name: input.name.trim().into(),
            notes: vec![json!({"type":"p","children":[{"text":""}]})],
            presentation: NpcPresentation::default(),
        };
        let position = current.npcs.len();
        let mut next = current.clone();
        next.npcs.push(npc.clone());
        let change = RecordChange::create(
            RecordTarget::new(RecordKind::Npc, npc.id.clone()),
            serde_json::to_value(&npc).map_err(json_error)?,
            Some(position),
        );
        self.commit(current, next, "Create NPC", vec![change])?;
        encode_output(NpcResult {
            revision: self.revision,
            npc: &npc,
        })
    }

    fn npc_update(&mut self, params: Value) -> Result<Value, CoreError> {
        let mut input = parse::<EditNpc>(params.clone())?;
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Npc, &input.npc_id)?;
        let npc = current
            .npcs
            .iter()
            .find(|npc| npc.id == input.npc_id)
            .cloned()
            .ok_or_else(|| CoreError::new("not_found", "NPC not found."))?;
        if let Some(presentation) = &mut input.presentation {
            // Old clients may omit native-only fields. Keep the anchor only
            // for the exact retained image; explicit null resets it.
            let supplied = &params["presentation"];
            if supplied.get("gmBannerFocal").is_none() {
                presentation.gm_banner_focal = (presentation.banner == npc.presentation.banner)
                    .then_some(npc.presentation.gm_banner_focal)
                    .flatten();
            }
            if supplied.get("gmPortraitFocal").is_none() {
                presentation.gm_portrait_focal = (presentation.portrait
                    == npc.presentation.portrait)
                    .then_some(npc.presentation.gm_portrait_focal)
                    .flatten();
            }

            require_new_relationships(
                &current,
                LifecycleKind::Npc,
                &npc.presentation.relationships,
                &presentation.relationships,
            )?;
            require_new_relationships(
                &current,
                LifecycleKind::Location,
                &npc.presentation.locations,
                &presentation.locations,
            )?;
            faction_relationships::preserve_rpc_affiliations(&npc.presentation, presentation)
                .map_err(|error| CoreError::new("validation", error))?;
            let old: std::collections::HashSet<_> = npc
                .presentation
                .factions
                .iter()
                .map(|link| (link.target_id.as_str(), link.label.as_str()))
                .collect();
            for link in &presentation.factions {
                if !old.contains(&(link.target_id.as_str(), link.label.as_str())) {
                    require_active_faction_target(&current, &link.target_id)?;
                }
            }
        }
        if let Some(notes) = &input.notes {
            note_mentions::validate_new_document(&current, &npc.notes, notes)
                .map_err(|error| CoreError::new("validation", error))?;
        }
        let change = service::UpdateNpc {
            npc_id: input.npc_id,
            name: input.name.unwrap_or_else(|| npc.name.clone()),
            notes: input.notes.unwrap_or_else(|| npc.notes.clone()),
            presentation: input
                .presentation
                .unwrap_or_else(|| npc.presentation.clone()),
        };
        let result = self.history.update(current.clone(), change)?;
        let changed = serde_json::to_value(&result.npc).map_err(json_error)?
            != serde_json::to_value(&npc).map_err(json_error)?;
        if changed {
            let mut next = current;
            let index = next
                .npcs
                .iter()
                .position(|current| current.id == result.npc.id)
                .ok_or_else(|| CoreError::new("not_found", "NPC not found."))?;
            next.npcs[index] = result.npc.clone();
            player_links::prune_campaign(&mut next);
            next.validate()
                .map_err(|error| CoreError::new("validation", error))?;
            self.campaign = Some(next);
            self.changed();
        }
        encode_output(NpcEditResult {
            revision: self.revision,
            npc: &result.npc,
            history: NpcHistorySnapshot {
                npc: &result.npc,
                can_undo: result.can_undo,
                can_redo: result.can_redo,
                undo_label: result.undo_label.as_deref(),
                redo_label: result.redo_label.as_deref(),
            },
        })
    }

    fn npc_history(&mut self, input: HistoryStep, redo: bool) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Npc, &input.npc_id)?;
        let outcome = if redo {
            self.history.redo_npc(current, &input.npc_id)?
        } else {
            self.history.undo_npc(current, &input.npc_id)?
        };
        let npc = outcome
            .campaign
            .npcs
            .iter()
            .find(|npc| npc.id == input.npc_id)
            .cloned();
        self.campaign = Some(outcome.campaign);
        self.changed();
        encode_output(NpcHistoryActionResult {
            revision: self.revision,
            npc: npc.as_ref(),
            label: &outcome.label,
            history: NpcHistorySnapshot {
                npc: npc.as_ref(),
                can_undo: outcome.status.can_undo,
                can_redo: outcome.status.can_redo,
                undo_label: outcome.status.undo_label.as_deref(),
                redo_label: outcome.status.redo_label.as_deref(),
            },
        })
    }

    fn knowledge_set(&mut self, input: KnowledgeSet) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let kind = match input.target.kind {
            KnowledgeKind::Npc => LifecycleKind::Npc,
            KnowledgeKind::Location => LifecycleKind::Location,
            KnowledgeKind::Faction => LifecycleKind::Faction,
        };
        require_active(&current, kind, &input.target.id)?;
        let mut next = current.clone();
        let mut membership = next.party_knowledge.clone();
        if membership
            .set(&mut next, &input.target, input.state)
            .map_err(knowledge_error)?
        {
            next.party_knowledge = membership;
            let change = if input.target.kind == KnowledgeKind::Location {
                let before = current
                    .locations
                    .iter()
                    .find(|l| l.id == input.target.id)
                    .ok_or_else(|| CoreError::new("not_found", "Location not found."))?;
                let after = next
                    .locations
                    .iter()
                    .find(|l| l.id == input.target.id)
                    .ok_or_else(|| CoreError::new("not_found", "Location not found."))?;
                update_change(
                    RecordTarget::new(RecordKind::Location, &input.target.id),
                    before,
                    after,
                )?
            } else {
                update_change(
                    RecordTarget::new(RecordKind::PartyKnowledge, &current.id),
                    &current.party_knowledge,
                    &next.party_knowledge,
                )?
            }
            .ok_or_else(|| CoreError::new("internal", "Knowledge change missing."))?;
            self.commit(current, next, "Set party knowledge", vec![change])?;
        }
        encode_output(KnowledgeResult {
            revision: self.revision,
            target: input.target,
            state: input.state,
        })
    }

    fn location_get(&self, input: GetLocation) -> Result<Value, CoreError> {
        let location = self
            .campaign()?
            .locations
            .iter()
            .find(|location| location.id == input.location_id)
            .ok_or_else(|| CoreError::new("not_found", "Location not found."))?;
        encode_output(LocationResult {
            revision: self.revision,
            location,
        })
    }

    fn location_create(&mut self, input: CreateLocation) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        if let Some(parent_id) = &input.parent_id {
            require_active(&current, LifecycleKind::Location, parent_id)?;
        }
        let location = Location {
            id: self.ids.next_id(),
            name: input.name.trim().into(),
            parent_id: input.parent_id,
            party_knowledge: unknown_party_knowledge(),
            ..Default::default()
        };
        let position = current.locations.len();
        let mut next = current.clone();
        next.locations.push(location.clone());
        let change = RecordChange::create(
            RecordTarget::new(RecordKind::Location, location.id.clone()),
            serde_json::to_value(&location).map_err(json_error)?,
            Some(position),
        );
        self.commit(current, next, "Create location", vec![change])?;
        encode_output(LocationResult {
            revision: self.revision,
            location: &location,
        })
    }

    fn location_update(&mut self, input: UpdateLocation) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Location, &input.location.id)?;
        let index = current
            .locations
            .iter()
            .position(|location| location.id == input.location.id)
            .ok_or_else(|| CoreError::new("not_found", "Location not found."))?;
        let mut location = input.location;
        location.name = location.name.trim().into();
        let before = current.locations[index].clone();
        if location.parent_id != before.parent_id {
            if let Some(parent_id) = &location.parent_id {
                require_active(&current, LifecycleKind::Location, parent_id)?;
            }
        }
        require_new_relationships(
            &current,
            LifecycleKind::Npc,
            &before.associated_npcs,
            &location.associated_npcs,
        )?;
        require_new_relationships(
            &current,
            LifecycleKind::Faction,
            &before.associated_factions,
            &location.associated_factions,
        )?;
        if !["unknown", "known", "visited"].contains(&location.party_knowledge.as_str()) {
            return Err(CoreError::new(
                "validation",
                "Invalid location party knowledge.",
            ));
        }
        location.party_knowledge = before.party_knowledge.clone();
        let label = rename_label("location", "name", &before, &location)?;
        let mut next = current.clone();
        next.locations[index] = location.clone();
        let Some(change) = update_change(
            RecordTarget::new(RecordKind::Location, location.id.clone()),
            &before,
            &location,
        )?
        else {
            return encode_output(LocationResult {
                revision: self.revision,
                location: &location,
            });
        };
        self.commit(current, next, &label, vec![change])?;
        encode_output(LocationResult {
            revision: self.revision,
            location: &location,
        })
    }

    fn faction_get(&self, input: GetFaction) -> Result<Value, CoreError> {
        let faction = self
            .campaign()?
            .factions
            .iter()
            .find(|faction| faction.id == input.faction_id)
            .ok_or_else(|| CoreError::new("not_found", "Faction not found."))?;
        encode_output(FactionResult {
            revision: self.revision,
            faction,
        })
    }

    fn faction_create(&mut self, input: CreateFaction) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let faction = Faction {
            gm_banner: None,
            id: self.ids.next_id(),
            name: input.name.trim().into(),
            image: None,
            description: String::new(),
            gm_notes: String::new(),
            structure: None,
        };
        let position = current.factions.len();
        let mut next = current.clone();
        next.factions.push(faction.clone());
        let change = RecordChange::create(
            RecordTarget::new(RecordKind::Faction, faction.id.clone()),
            serde_json::to_value(&faction).map_err(json_error)?,
            Some(position),
        );
        self.commit(current, next, "Create faction", vec![change])?;
        encode_output(FactionResult {
            revision: self.revision,
            faction: &faction,
        })
    }

    fn faction_update(&mut self, params: Value) -> Result<Value, CoreError> {
        let input = parse::<UpdateFaction>(params.clone())?;
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Faction, &input.faction.id)?;
        let index = current
            .factions
            .iter()
            .position(|faction| faction.id == input.faction.id)
            .ok_or_else(|| CoreError::new("not_found", "Faction not found."))?;
        let mut faction = input.faction;
        faction.name = faction.name.trim().into();
        let before = current.factions[index].clone();
        if params["faction"].get("gmBanner").is_none() {
            faction.gm_banner.clone_from(&before.gm_banner);
        }
        if params["faction"].get("structure").is_some() && faction.structure != before.structure {
            return Err(CoreError::new(
                "validation",
                "Use faction.structure.set to edit faction structure.",
            ));
        }
        faction.structure.clone_from(&before.structure);
        let label = rename_label("faction", "name", &before, &faction)?;
        let mut next = current.clone();
        next.factions[index] = faction.clone();
        let Some(change) = update_change(
            RecordTarget::new(RecordKind::Faction, faction.id.clone()),
            &before,
            &faction,
        )?
        else {
            return encode_output(FactionResult {
                revision: self.revision,
                faction: &faction,
            });
        };
        self.commit(current, next, &label, vec![change])?;
        encode_output(FactionResult {
            revision: self.revision,
            faction: &faction,
        })
    }

    fn faction_members(
        &self,
        query: faction_relationships::MemberQuery,
    ) -> Result<Value, CoreError> {
        let campaign = self.campaign()?;
        let page = query.execute(campaign, self.revision).map_err(|error| {
            let code = if error == "Faction not found." {
                "not_found"
            } else {
                "validation"
            };
            CoreError::new(code, error)
        })?;
        encode_output(page)
    }

    fn faction_affiliation_set(
        &mut self,
        input: SetFactionAffiliation,
    ) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        if input.faction_id.trim().is_empty() {
            return Err(CoreError::new(
                "validation",
                "Faction affiliation needs a nonempty exact ID.",
            ));
        }
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Npc, &input.npc_id)?;
        let index = current
            .npcs
            .iter()
            .position(|npc| npc.id == input.npc_id)
            .ok_or_else(|| CoreError::new("not_found", "NPC not found."))?;
        let before = current.npcs[index].clone();
        let mut npc = before.clone();
        let position = npc
            .presentation
            .factions
            .iter()
            .position(|link| link.target_id == input.faction_id);
        match input.affiliation.into_option() {
            Some(edit) => {
                let link = edit.into_link(input.faction_id);
                link.validate_authored(position.map(|i| &npc.presentation.factions[i]))
                    .map_err(|error| CoreError::new("validation", error))?;
                // Missing/archived historical targets may be removed but not
                // assigned or re-authored. Existing exact no-op remains valid.
                if position.is_some_and(|i| npc.presentation.factions[i] == link) {
                    return encode_output(AffiliationResult {
                        revision: self.revision,
                        npc,
                    });
                }
                require_active_faction_target(&current, &link.target_id)?;
                if let Some(i) = position {
                    npc.presentation.factions[i] = link;
                } else {
                    npc.presentation.factions.push(link);
                }
            }
            None => {
                if let Some(i) = position {
                    npc.presentation.factions.remove(i);
                } else {
                    return encode_output(AffiliationResult {
                        revision: self.revision,
                        npc,
                    });
                }
            }
        }
        npc.presentation.native_faction_affiliations = true;
        let mut next = current.clone();
        next.npcs[index] = npc.clone();
        let change = update_change(
            RecordTarget::new(RecordKind::Npc, npc.id.clone()),
            &before,
            &npc,
        )?;
        self.commit(
            current,
            next,
            "Edit faction affiliation",
            change.into_iter().collect(),
        )?;
        encode_output(AffiliationResult {
            revision: self.revision,
            npc,
        })
    }

    fn faction_structure_set(&mut self, input: SetFactionStructure) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Faction, &input.faction_id)?;
        let index = current
            .factions
            .iter()
            .position(|faction| faction.id == input.faction_id)
            .ok_or_else(|| CoreError::new("not_found", "Faction not found."))?;
        let before = current.factions[index].clone();
        let mut faction = before.clone();
        let structure = input.structure.into_option();
        if structure == before.structure {
            return encode_output(FactionStructureResult {
                revision: self.revision,
                faction,
            });
        }
        if let Some(value) = &structure {
            value
                .validate(&faction.id)
                .map_err(|error| CoreError::new("validation", error))?;
            let old = before.structure.as_ref();
            if let Some(parent) = &value.parent_id {
                if old.and_then(|s| s.parent_id.as_ref()) != Some(parent) {
                    require_active_faction_target(&current, parent)?;
                }
            }
            for (links, previous) in [
                (&value.allies, old.map(|s| &s.allies)),
                (&value.rivals, old.map(|s| &s.rivals)),
            ] {
                for link in links {
                    if !previous.is_some_and(|old| old.contains(link)) {
                        require_active_faction_target(&current, &link.target_id)?;
                    }
                }
            }
        }
        faction.structure = structure;
        let mut next = current.clone();
        next.factions[index] = faction.clone();
        let change = update_change(
            RecordTarget::new(RecordKind::Faction, faction.id.clone()),
            &before,
            &faction,
        )?;
        self.commit(
            current,
            next,
            "Edit faction structure",
            change.into_iter().collect(),
        )?;
        encode_output(FactionStructureResult {
            revision: self.revision,
            faction,
        })
    }

    fn inventory_update(&mut self, input: UpdateInventory) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let mut inventory = input.inventory;
        for entry in &mut inventory.entries {
            entry.name = entry.name.trim().into();
            entry.note = entry.note.trim().into();
        }
        let before = serde_json::to_value(&current.inventory).map_err(json_error)?;
        let after = serde_json::to_value(&inventory).map_err(json_error)?;
        if before == after {
            return encode_output(InventoryResult {
                revision: self.revision,
                inventory: &inventory,
            });
        }
        let mut next = current.clone();
        next.inventory = inventory.clone();
        let change = RecordChange::update(
            RecordTarget::new(RecordKind::Inventory, "party"),
            before,
            after,
        );
        self.commit(current, next, "Update inventory", vec![change])?;
        encode_output(InventoryResult {
            revision: self.revision,
            inventory: &inventory,
        })
    }

    fn item_get(&self, input: GetItem) -> Result<Value, CoreError> {
        let item = self
            .campaign()?
            .items
            .iter()
            .find(|item| item.id == input.item_id)
            .ok_or_else(|| CoreError::new("not_found", "Item not found."))?;
        encode_output(ItemResult {
            revision: self.revision,
            item,
        })
    }

    fn item_create(&mut self, input: CreateItem) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let item = items::new_item(self.ids.next_id(), input.name.trim().to_owned());
        let position = current.items.len();
        let mut next = current.clone();
        next.items.push(item.clone());
        let change = RecordChange::create(
            RecordTarget::new(RecordKind::Item, item.id.clone()),
            serde_json::to_value(&item).map_err(json_error)?,
            Some(position),
        );
        self.commit(current, next, "Create item", vec![change])?;
        encode_output(ItemResult {
            revision: self.revision,
            item: &item,
        })
    }

    fn item_update(&mut self, params: Value) -> Result<Value, CoreError> {
        let input = parse::<UpdateItem>(params.clone())?;
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Item, &input.item.id)?;
        let index = current
            .items
            .iter()
            .position(|item| item.id == input.item.id)
            .ok_or_else(|| CoreError::new("not_found", "Item not found."))?;
        let mut item = input.item;
        item.name = item.name.trim().into();
        let before_item = current.items[index].clone();
        if params["item"].get("publicCard").is_some() && item.public_card != before_item.public_card
        {
            return Err(CoreError::new(
                "validation",
                "Use record.publicCard.set or reveal to edit the public card.",
            ));
        }
        item.public_card.clone_from(&before_item.public_card);
        let before_fields = serde_json::to_value(&current.item_fields).map_err(json_error)?;
        let label = rename_label("item", "name", &before_item, &item)?;
        let mut next = current.clone();
        next.items[index] = item.clone();
        next.item_fields.extend(input.new_fields);
        let after_fields = serde_json::to_value(&next.item_fields).map_err(json_error)?;
        let mut changes = Vec::new();
        if let Some(change) = update_change(
            RecordTarget::new(RecordKind::Item, item.id.clone()),
            &before_item,
            &item,
        )? {
            changes.push(change);
        }
        if before_fields != after_fields {
            changes.push(RecordChange::update(
                RecordTarget::new(RecordKind::ItemFields, "catalog"),
                before_fields,
                after_fields,
            ));
        }
        if changes.is_empty() {
            return encode_output(ItemEditResult {
                revision: self.revision,
                item: &item,
                item_fields: &next.item_fields,
            });
        }
        self.commit(current, next.clone(), &label, changes)?;
        encode_output(ItemEditResult {
            revision: self.revision,
            item: &item,
            item_fields: &next.item_fields,
        })
    }

    fn public_card_get(&self, input: PublicCardTargetInput) -> Result<Value, CoreError> {
        let card = public_card::get(self.campaign()?, input.target.kind, &input.target.id)
            .ok_or_else(|| CoreError::new("not_found", "Public card source record not found."))?;
        encode_output(PublicCardResult {
            revision: self.revision,
            target: input.target,
            public_card: card.clone(),
        })
    }

    fn public_card_set(&mut self, input: SetPublicCard) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let before = self.require_public_card_source(&current, &input.target)?;
        let card = input
            .card
            .into_option()
            .map(|text| public_card::PublicCard::configure(text, before.as_ref()))
            .transpose()
            .map_err(|error| CoreError::new("validation", error))?;
        self.commit_public_card(current, input.target, card, "Configure public card")
    }

    fn public_card_reveal(&mut self, input: RevealPublicCard) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let mut card = self
            .require_public_card_source(&current, &input.target)?
            .clone();
        if let Some(card) = &mut card {
            card.revealed = input.revealed;
        } else if input.revealed {
            return Err(CoreError::new(
                "validation",
                "Configure separate public card text before revealing it.",
            ));
        }
        self.commit_public_card(
            current,
            input.target,
            card,
            if input.revealed {
                "Reveal public card"
            } else {
                "Hide public card"
            },
        )
    }

    fn require_public_card_source<'a>(
        &self,
        campaign: &'a Campaign,
        target: &public_card::Target,
    ) -> Result<&'a Option<public_card::PublicCard>, CoreError> {
        require_active(campaign, target.kind.record_kind(), &target.id)?;
        public_card::get(campaign, target.kind, &target.id)
            .ok_or_else(|| CoreError::new("not_found", "Public card source record not found."))
    }

    fn commit_public_card(
        &mut self,
        current: Campaign,
        target: public_card::Target,
        card: Option<public_card::PublicCard>,
        label: &str,
    ) -> Result<Value, CoreError> {
        let mut next = current.clone();
        let change = match target.kind {
            public_card::Kind::Item => {
                let index = current
                    .items
                    .iter()
                    .position(|record| record.id == target.id)
                    .ok_or_else(|| CoreError::new("not_found", "Item not found."))?;
                next.items[index].public_card = card.clone();
                update_change(
                    RecordTarget::new(RecordKind::Item, target.id.clone()),
                    &current.items[index],
                    &next.items[index],
                )?
            }
            public_card::Kind::Thread => {
                let index = current
                    .threads
                    .iter()
                    .position(|record| record.id == target.id)
                    .ok_or_else(|| CoreError::new("not_found", "Story thread not found."))?;
                next.threads[index].public_card = card.clone();
                update_change(
                    RecordTarget::new(RecordKind::Thread, target.id.clone()),
                    &current.threads[index],
                    &next.threads[index],
                )?
            }
        };
        self.commit(current, next, label, change.into_iter().collect())?;
        encode_output(PublicCardResult {
            revision: self.revision,
            target,
            public_card: card,
        })
    }

    fn set_record_lifecycle(
        &mut self,
        input: SetRecordLifecycle,
        status: RecordStatus,
    ) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let mut lifecycle = current.record_lifecycle.clone();
        let changed = lifecycle
            .set(&current, &input.target, status)
            .map_err(lifecycle_error)?;
        let record = lifecycle
            .describe(&current, &input.target)
            .map_err(lifecycle_error)?;
        if changed {
            let mut next = current.clone();
            next.record_lifecycle = lifecycle;
            let change = update_change(
                RecordTarget::new(RecordKind::RecordLifecycle, &current.id),
                &current.record_lifecycle,
                &next.record_lifecycle,
            )?
            .ok_or_else(|| {
                CoreError::new("internal", "Record lifecycle changed without history diff.")
            })?;
            let label = match status {
                RecordStatus::Active => "Restore record",
                RecordStatus::Archived => "Archive record",
            };
            self.commit(current, next, label, vec![change])?;
        }
        encode_output(LifecycleRecordResult {
            revision: self.revision,
            record,
        })
    }

    fn delete_record(&mut self, target: RecordIdentity) -> Result<Value, CoreError> {
        let current = self.campaign()?.clone();
        let mut plan = record_lifecycle::plan_delete(&current, &target).map_err(lifecycle_error)?;
        plan.campaign.record_lifecycle.forget(&target);
        if let Some(change) = update_change(
            RecordTarget::new(RecordKind::RecordLifecycle, &current.id),
            &current.record_lifecycle,
            &plan.campaign.record_lifecycle,
        )? {
            plan.changes.push(change);
        }
        let label = match target.kind {
            LifecycleKind::Item => "Delete item",
            LifecycleKind::Map => "Delete map",
            _ => "Permanently delete record",
        };
        self.commit(current, plan.campaign, label, plan.changes)?;
        encode_output(DeleteRecordResult {
            revision: self.revision,
            deleted: true,
            impact: plan.impact,
        })
    }

    fn item_delete(&mut self, input: DeleteItem) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        if !input.confirmed {
            return Err(CoreError::new("confirmation_required", "This destructive compatibility action requires confirmed: true. Use record.archive by default or record.deletePreview and record.deletePermanent."));
        }
        let target = RecordIdentity {
            kind: LifecycleKind::Item,
            id: input.item_id,
        };
        require_active(self.campaign()?, target.kind, &target.id)?;
        self.delete_record(target)?;
        encode_output(DeleteAck {
            revision: self.revision,
            deleted: true,
        })
    }

    fn thread_get(&self, input: GetThread) -> Result<Value, CoreError> {
        let thread = self
            .campaign()?
            .threads
            .iter()
            .find(|thread| thread.id == input.thread_id)
            .ok_or_else(|| CoreError::new("not_found", "Story thread not found."))?;
        encode_output(ThreadResult {
            revision: self.revision,
            thread,
        })
    }

    fn thread_create(&mut self, input: CreateThread) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let notes = blank_notes();
        let thread = StoryThread {
            id: self.ids.next_id(),
            title: input.title.trim().into(),
            status: "idea".into(),
            player_reminder: String::new(),
            origin: String::new(),
            origin_ref: None,
            public_card: None,
            source_label: String::new(),
            current_situation: notes.clone(),
            gm_possibilities: notes,
            people: Vec::new(),
            locations: Vec::new(),
            factions: Vec::new(),
        };
        let position = current.threads.len();
        let mut next = current.clone();
        next.threads.push(thread.clone());
        let change = RecordChange::create(
            RecordTarget::new(RecordKind::Thread, thread.id.clone()),
            serde_json::to_value(&thread).map_err(json_error)?,
            Some(position),
        );
        self.commit(current, next, "Create story thread", vec![change])?;
        encode_output(ThreadResult {
            revision: self.revision,
            thread: &thread,
        })
    }

    fn thread_origin_get(&self, input: GetThread) -> Result<Value, CoreError> {
        let campaign = self.campaign()?;
        let thread = campaign
            .threads
            .iter()
            .find(|thread| thread.id == input.thread_id)
            .ok_or_else(|| CoreError::new("not_found", "Story thread not found."))?;
        thread_origin::inspect(campaign, thread, self.revision)
            .map_err(|error| CoreError::new("validation", error))
    }

    fn thread_update(&mut self, params: Value) -> Result<Value, CoreError> {
        let input = parse::<UpdateThread>(params.clone())?;
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Thread, &input.thread.id)?;
        let index = current
            .threads
            .iter()
            .position(|thread| thread.id == input.thread.id)
            .ok_or_else(|| CoreError::new("not_found", "Story thread not found."))?;
        let mut thread = input.thread;
        thread.title = thread.title.trim().into();
        let before = current.threads[index].clone();
        if params["thread"].get("publicCard").is_some() && thread.public_card != before.public_card
        {
            return Err(CoreError::new(
                "validation",
                "Use record.publicCard.set or reveal to edit the public card.",
            ));
        }
        thread.public_card.clone_from(&before.public_card);
        // Omission from an older full-dossier client is not an explicit
        // clear. A supplied null clears; a changed nonnull link must resolve.
        if params["thread"].get("originRef").is_none() {
            thread.origin_ref = before.origin_ref.clone();
        } else if thread.origin_ref != before.origin_ref {
            if let Some(origin) = &thread.origin_ref {
                origin
                    .ensure_active(&current)
                    .map_err(|error| CoreError::new(error.code(), error.message()))?;
            }
        }
        require_new_relationships(&current, LifecycleKind::Npc, &before.people, &thread.people)?;
        require_new_relationships(
            &current,
            LifecycleKind::Location,
            &before.locations,
            &thread.locations,
        )?;
        require_new_relationships(
            &current,
            LifecycleKind::Faction,
            &before.factions,
            &thread.factions,
        )?;
        let label = rename_label("story thread", "title", &before, &thread)?;
        let mut next = current.clone();
        next.threads[index] = thread.clone();
        let Some(change) = update_change(
            RecordTarget::new(RecordKind::Thread, thread.id.clone()),
            &before,
            &thread,
        )?
        else {
            return encode_output(ThreadResult {
                revision: self.revision,
                thread: &thread,
            });
        };
        self.commit(current, next, &label, vec![change])?;
        encode_output(ThreadResult {
            revision: self.revision,
            thread: &thread,
        })
    }

    fn session_get(&self, input: GetSession) -> Result<Value, CoreError> {
        let session = self
            .campaign()?
            .sessions
            .iter()
            .find(|session| session.id == input.session_id)
            .ok_or_else(|| CoreError::new("not_found", "Game session not found."))?;
        encode_output(SessionResult {
            revision: self.revision,
            session,
        })
    }

    fn session_references(&self, input: GetSessionReferences) -> Result<Value, CoreError> {
        let campaign = self.campaign()?;
        let session = campaign
            .sessions
            .iter()
            .find(|session| session.id == input.session_id)
            .ok_or_else(|| CoreError::new("not_found", "Game session not found."))?;
        let references = session
            .links
            .iter()
            .map(|link| {
                let name = session_link_name(campaign, &link.kind, &link.target_id);
                SessionReferenceRow {
                    kind: &link.kind,
                    target_id: &link.target_id,
                    label: &link.label,
                    available: name.is_some(),
                    name,
                }
            })
            .collect::<Vec<_>>();
        encode_output(SessionReferencesResult {
            revision: self.revision,
            session_id: &session.id,
            references,
        })
    }

    fn session_backlinks(&self, input: GetSessionBacklinks) -> Result<Value, CoreError> {
        let kind = input.kind.trim();
        if !SESSION_LINK_KINDS.contains(&kind) {
            return Err(CoreError::new(
                "validation",
                "Unsupported session reference kind.",
            ));
        }
        let target_id = input.target_id.as_str();
        if target_id.trim().is_empty() {
            return Err(CoreError::new(
                "validation",
                "Session reference target ID must not be empty.",
            ));
        }
        let campaign = self.campaign()?;
        let sessions = campaign
            .sessions
            .iter()
            .filter_map(|session| {
                session
                    .links
                    .iter()
                    .find(|link| link.kind == kind && link.target_id == target_id)
                    .map(|link| SessionBacklinkRow {
                        id: &session.id,
                        title: &session.title,
                        number: session.number,
                        date: &session.date,
                        previous: session.previous,
                        label: &link.label,
                    })
            })
            .collect::<Vec<_>>();
        encode_output(SessionBacklinksResult {
            revision: self.revision,
            kind,
            target_id,
            sessions,
        })
    }

    fn session_create(&mut self, input: CreateSession) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let number = match input.number {
            Some(number) => number,
            None => current
                .sessions
                .iter()
                .map(|session| session.number)
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or_else(|| {
                    CoreError::new("validation", "No next session number is available.")
                })?,
        };
        if input.beats.iter().any(|beat| beat.place.is_some()) {
            return Err(CoreError::new(
                "validation",
                "Use session.beat.setPlace to author a beat place.",
            ));
        }
        let mut session = CampaignSession {
            id: self.ids.next_id(),
            title: input.title,
            number,
            date: input.date,
            previous: input.previous,
            where_left_off: input.where_left_off.unwrap_or_else(blank_notes),
            prep: input.prep.unwrap_or_else(blank_notes),
            happened: input.happened.unwrap_or_else(blank_notes),
            summary: input.summary.unwrap_or_else(blank_notes),
            beats: input.beats,
            links: input.links,
            visits: Vec::new(),
        };
        normalize_session(&mut session);
        require_new_session_links(&current, &[], &session.links)?;
        let position = current.sessions.len();
        let mut next = current.clone();
        next.sessions.push(session.clone());
        let change = RecordChange::create(
            RecordTarget::new(RecordKind::Session, session.id.clone()),
            serde_json::to_value(&session).map_err(json_error)?,
            Some(position),
        );
        self.commit(current, next, "Create session", vec![change])?;
        encode_output(SessionResult {
            revision: self.revision,
            session: &session,
        })
    }

    fn session_update(&mut self, params: Value) -> Result<Value, CoreError> {
        let input = parse::<UpdateSession>(params.clone())?;
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Session, &input.session.id)?;
        let index = current
            .sessions
            .iter()
            .position(|session| session.id == input.session.id)
            .ok_or_else(|| CoreError::new("not_found", "Game session not found."))?;
        let mut session = input.session;
        normalize_session(&mut session);
        let before = current.sessions[index].clone();
        require_new_session_links(&current, &before.links, &session.links)?;
        let supplied = &params["session"];
        if supplied.get("visits").is_some() && session.visits != before.visits {
            return Err(CoreError::new(
                "validation",
                "Use explicit session.visit actions to change recorded visits.",
            ));
        }
        session.visits = before.visits.clone();
        if supplied.get("beats").is_none() {
            session.beats = before.beats.clone();
        }
        // A retained thread origin is historical provenance, not a request
        // to bind a newly authored beat to a removed exact composite ID.
        // Archived threads retain this protection; explicit history replay
        // restores the accepted snapshot directly, outside generic editing.
        let previous_beat_ids: HashSet<&str> =
            before.beats.iter().map(|beat| beat.id.as_str()).collect();
        let added_beat_ids: HashSet<&str> = session
            .beats
            .iter()
            .map(|beat| beat.id.as_str())
            .filter(|id| !previous_beat_ids.contains(id))
            .collect();
        if !added_beat_ids.is_empty()
            && current.threads.iter().any(|thread| {
                matches!(
                    &thread.origin_ref,
                    Some(thread_origin::ThreadOriginRef::Beat { session_id, beat_id })
                        if session_id == &session.id && added_beat_ids.contains(beat_id.as_str())
                )
            })
        {
            return Err(CoreError::new(
                "validation",
                "A new beat ID cannot reuse a removed historical thread origin.",
            ));
        }
        for (index, beat) in session.beats.iter_mut().enumerate() {
            let previous = before
                .beats
                .iter()
                .find(|previous| previous.id == beat.id)
                .and_then(|previous| previous.place.clone());
            if supplied["beats"][index].get("place").is_some() && beat.place != previous {
                return Err(CoreError::new(
                    "validation",
                    "Use session.beat.setPlace to change a beat place.",
                ));
            }
            beat.place = previous;
        }
        let label = rename_label("session", "title", &before, &session)?;
        let mut next = current.clone();
        next.sessions[index] = session.clone();
        let Some(change) = update_change(
            RecordTarget::new(RecordKind::Session, session.id.clone()),
            &before,
            &session,
        )?
        else {
            return encode_output(SessionResult {
                revision: self.revision,
                session: &session,
            });
        };
        self.commit(current, next, &label, vec![change])?;
        encode_output(SessionResult {
            revision: self.revision,
            session: &session,
        })
    }

    /// Explicit during-play private note append. Preserve all previously
    /// accepted raw Plate blocks and other session fields byte-for-value.
    fn session_capture(&mut self, input: CaptureSessionNote) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        if input.text.len() > 64 * 1024 {
            return Err(CoreError::new(
                "validation",
                "Quick capture text must be at most 64 KiB of UTF-8.",
            ));
        }
        let text = input.text.trim();
        if text.is_empty() {
            return Err(CoreError::new(
                "validation",
                "Quick capture needs nonempty private text.",
            ));
        }
        let current = self.campaign()?;
        require_active(current, LifecycleKind::Session, &input.session_id)?;
        let index = current
            .sessions
            .iter()
            .position(|session| session.id == input.session_id)
            .ok_or_else(|| CoreError::new("not_found", "Game session not found."))?;
        let current = current.clone();
        let before = &current.sessions[index];
        let mut session = before.clone();
        // This is literal text, never interpreted as user-authored markup,
        // links, image URLs, rich fields, or a player-visible note.
        session
            .happened
            .push(json!({"type":"p","children":[{"text":text}]}));
        let mut next = current.clone();
        next.sessions[index] = session.clone();
        let change = update_change(
            RecordTarget::new(RecordKind::Session, session.id.clone()),
            before,
            &session,
        )?
        .ok_or_else(|| CoreError::new("internal", "Quick capture failed to append its note."))?;
        self.commit(current, next, "Capture private session note", vec![change])?;
        encode_output(SessionResult {
            revision: self.revision,
            session: &session,
        })
    }

    fn session_places(&self, input: GetSession) -> Result<Value, CoreError> {
        let campaign = self.campaign()?;
        let session = campaign
            .sessions
            .iter()
            .find(|session| session.id == input.session_id)
            .ok_or_else(|| CoreError::new("not_found", "Game session not found."))?;
        let planned = session
            .beats
            .iter()
            .filter_map(|beat| {
                beat.place
                    .as_ref()
                    .map(|place| PlannedPlaceRow::new(beat, place, campaign))
            })
            .collect::<Vec<_>>();
        let visits = session
            .visits
            .iter()
            .map(|visit| visit.describe(campaign))
            .collect::<Vec<_>>();
        encode_output(SessionPlacesResult {
            revision: self.revision,
            session_id: &session.id,
            planned,
            visits,
        })
    }

    fn session_place_backlinks(&self, input: GetSessionPlaceBacklinks) -> Result<Value, CoreError> {
        input
            .place
            .validate()
            .map_err(|error| CoreError::new("validation", error))?;
        let campaign = self.campaign()?;
        let sessions = campaign
            .sessions
            .iter()
            .filter_map(|session| {
                let beats = session
                    .beats
                    .iter()
                    .filter_map(|beat| {
                        let place = beat.place.as_ref()?;
                        place
                            .matches_query(campaign, &input.place)
                            .then(|| PlannedPlaceRow::new(beat, place, campaign))
                    })
                    .collect::<Vec<_>>();
                let visits = session
                    .visits
                    .iter()
                    .filter(|visit| visit.matches_query(&input.place))
                    .map(|visit| visit.describe(campaign))
                    .collect::<Vec<_>>();
                (!beats.is_empty() || !visits.is_empty()).then(|| SessionPlaceBacklinkRow {
                    id: &session.id,
                    title: &session.title,
                    number: session.number,
                    date: &session.date,
                    previous: session.previous,
                    planned: beats,
                    visits,
                })
            })
            .collect::<Vec<_>>();
        encode_output(SessionPlaceBacklinksResult {
            revision: self.revision,
            place: input.place,
            sessions,
        })
    }

    fn change_session_places(
        &mut self,
        session_id: &str,
        expected_revision: u64,
        label: &str,
        edit: impl FnOnce(&Campaign, &mut CampaignSession, &mut dyn IdSource) -> Result<(), CoreError>,
    ) -> Result<Value, CoreError> {
        self.check_revision(expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Session, session_id)?;
        let index = current
            .sessions
            .iter()
            .position(|session| session.id == session_id)
            .ok_or_else(|| CoreError::new("not_found", "Game session not found."))?;
        let before = &current.sessions[index];
        let mut session = before.clone();
        edit(&current, &mut session, self.ids.as_mut())?;
        let Some(change) = update_change(
            RecordTarget::new(RecordKind::Session, session.id.clone()),
            before,
            &session,
        )?
        else {
            return encode_output(SessionResult {
                revision: self.revision,
                session: &session,
            });
        };
        let mut next = current.clone();
        next.sessions[index] = session.clone();
        self.commit(current, next, label, vec![change])?;
        encode_output(SessionResult {
            revision: self.revision,
            session: &session,
        })
    }

    fn session_visit_record(&mut self, input: RecordSessionVisit) -> Result<Value, CoreError> {
        self.change_session_places(
            &input.session_id,
            input.expected_revision,
            "Record session visit",
            |campaign, session, ids| {
                if session.visits.len() >= MAX_VISITS {
                    return Err(CoreError::new(
                        "validation",
                        format!("A session may contain at most {MAX_VISITS} recorded visits."),
                    ));
                }
                let visit = SessionVisit::record(campaign, ids.next_id(), &input.place, input.note)
                    .map_err(session_place_error)?;
                session.visits.push(visit);
                Ok(())
            },
        )
    }

    fn session_visit_update(&mut self, input: UpdateSessionVisit) -> Result<Value, CoreError> {
        self.change_session_places(
            &input.session_id,
            input.expected_revision,
            "Edit session visit",
            |campaign, session, _| {
                let visit = session
                    .visits
                    .iter_mut()
                    .find(|visit| visit.id == input.visit_id)
                    .ok_or_else(|| CoreError::new("not_found", "Session visit not found."))?;
                *visit = visit
                    .updated(campaign, input.place.as_ref(), input.note)
                    .map_err(session_place_error)?;
                Ok(())
            },
        )
    }

    fn session_visit_remove(&mut self, input: RemoveSessionVisit) -> Result<Value, CoreError> {
        self.change_session_places(
            &input.session_id,
            input.expected_revision,
            "Remove session visit",
            |_, session, _| {
                let index = session
                    .visits
                    .iter()
                    .position(|visit| visit.id == input.visit_id)
                    .ok_or_else(|| CoreError::new("not_found", "Session visit not found."))?;
                session.visits.remove(index);
                Ok(())
            },
        )
    }

    fn session_visit_reorder(&mut self, input: ReorderSessionVisit) -> Result<Value, CoreError> {
        self.change_session_places(
            &input.session_id,
            input.expected_revision,
            "Reorder session visit",
            |_, session, _| {
                let index = session
                    .visits
                    .iter()
                    .position(|visit| visit.id == input.visit_id)
                    .ok_or_else(|| CoreError::new("not_found", "Session visit not found."))?;
                if input.index >= session.visits.len() {
                    return Err(CoreError::new(
                        "validation",
                        "Visit index is outside the session's visit list.",
                    ));
                }
                if index != input.index {
                    let visit = session.visits.remove(index);
                    session.visits.insert(input.index, visit);
                }
                Ok(())
            },
        )
    }

    fn session_beat_set_place(&mut self, input: SetSessionBeatPlace) -> Result<Value, CoreError> {
        self.change_session_places(
            &input.session_id,
            input.expected_revision,
            "Set session beat place",
            |campaign, session, _| {
                let beat = session
                    .beats
                    .iter_mut()
                    .find(|beat| beat.id == input.beat_id)
                    .ok_or_else(|| CoreError::new("not_found", "Session beat not found."))?;
                let place = input.place.into_option();
                if beat.place != place {
                    if let Some(place) = &place {
                        place
                            .ensure_existing(campaign)
                            .map_err(session_place_error)?;
                    }
                    beat.place = place;
                }
                Ok(())
            },
        )
    }

    fn map_get(&self, input: GetMap) -> Result<Value, CoreError> {
        let map = self
            .campaign()?
            .maps
            .iter()
            .find(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        encode_output(MapResult {
            revision: self.revision,
            map,
        })
    }

    fn map_pin_create_with_location(
        &mut self,
        input: CreateLocationPin,
    ) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let index = current
            .maps
            .iter()
            .position(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        require_active(&current, LifecycleKind::Map, &input.map_id)?;
        let name = input.location.name.trim();
        if name.is_empty() {
            return Err(CoreError::new(
                "validation",
                "Location name must not be empty.",
            ));
        }
        if let Some(parent_id) = &input.location.parent_id {
            if !current
                .locations
                .iter()
                .any(|location| location.id == *parent_id)
            {
                return Err(CoreError::new("not_found", "Parent location not found."));
            }
            require_active(&current, LifecycleKind::Location, parent_id)?;
        }
        if let Some(destination) = &input.pin.destination_map_id {
            if destination == &input.map_id {
                return Err(CoreError::new(
                    "validation",
                    "A pin cannot link to its own map.",
                ));
            }
            if !current.maps.iter().any(|map| map.id == *destination) {
                return Err(CoreError::new("not_found", "Destination map not found."));
            }
            require_active(&current, LifecycleKind::Map, destination)?;
        }
        map_geometry::validate_point(&input.pin.point, "Pin position")
            .map_err(|error| CoreError::new("validation", error))?;

        let location = Location {
            id: self.ids.next_id(),
            name: name.into(),
            parent_id: input.location.parent_id,
            party_knowledge: unknown_party_knowledge(),
            ..Default::default()
        };
        let pin = MapPin {
            id: self.ids.next_id(),
            location_id: location.id.clone(),
            x: input.pin.point.x,
            y: input.pin.point.y,
            label: input.pin.label.trim().into(),
            destination_map_id: input.pin.destination_map_id,
        };
        let before = &current.maps[index];
        let mut map = before.clone();
        map.pins.push(pin.clone());
        let position = current.locations.len();
        let mut next = current.clone();
        next.locations.push(location.clone());
        next.maps[index] = map.clone();
        let location_change = RecordChange::create(
            RecordTarget::new(RecordKind::Location, &location.id),
            serde_json::to_value(&location).map_err(json_error)?,
            Some(position),
        );
        let map_change = update_change(RecordTarget::new(RecordKind::Map, &map.id), before, &map)?
            .ok_or_else(|| CoreError::new("internal", "New pin did not change the map."))?;
        self.commit(
            current,
            next,
            "Create location and place pin",
            vec![location_change, map_change],
        )?;
        encode_output(CreateLocationPinResult {
            revision: self.revision,
            location: &location,
            pin: &pin,
            map: &map,
        })
    }

    fn map_create(&mut self, input: CreateMap) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let mut pins = input.pins;
        for pin in &mut pins {
            if pin.id.trim().is_empty() {
                pin.id = self.ids.next_id();
            }
            pin.label = pin.label.trim().into();
        }
        let map = CampaignMap {
            id: self.ids.next_id(),
            name: input.name.trim().into(),
            kind: input.kind,
            image: input.image,
            width: input.width,
            height: input.height,
            location_ids: input.location_ids,
            pins,
            party: input.party,
            calibration: None,
            grid: MapGrid::default(),
            snap: false,
            tokens: Vec::new(),
            visibility: map_visibility::MapVisibility::default(),
            templates: Vec::new(),
        };
        require_new_map_links(&current, None, &map)?;
        let position = current.maps.len();
        let mut next = current.clone();
        next.maps.push(map.clone());
        let change = RecordChange::create(
            RecordTarget::new(RecordKind::Map, map.id.clone()),
            serde_json::to_value(&map).map_err(json_error)?,
            Some(position),
        );
        self.commit(current, next, "Create map", vec![change])?;
        encode_output(MapResult {
            revision: self.revision,
            map: &map,
        })
    }

    fn map_update(&mut self, input: UpdateMap) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Map, &input.map.id)?;
        let index = current
            .maps
            .iter()
            .position(|map| map.id == input.map.id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let input = input.map;
        let before = current.maps[index].clone();
        if input
            .tokens
            .as_ref()
            .is_some_and(|tokens| tokens != &before.tokens)
        {
            return Err(CoreError::new(
                "validation",
                "Use token.create, token.move, or token.remove to author map tokens.",
            ));
        }
        if input
            .visibility
            .as_ref()
            .is_some_and(|visibility| visibility != &before.visibility)
        {
            return Err(CoreError::new(
                "validation",
                "Use the map fog and visibility actions to change player visibility.",
            ));
        }
        if input
            .templates
            .as_ref()
            .is_some_and(|templates| templates != &before.templates)
        {
            return Err(CoreError::new(
                "validation",
                "Use template.create, template.update, or template.remove to author retained map overlays.",
            ));
        }
        let mut map = CampaignMap {
            id: input.id,
            name: input.name.trim().into(),
            kind: input.kind,
            image: input.image,
            width: input.width,
            height: input.height,
            location_ids: input.location_ids,
            pins: input.pins,
            party: input.party,
            calibration: input
                .calibration
                .map(map_geometry::normalize_calibration)
                .or_else(|| before.calibration.clone()),
            grid: input
                .grid
                .map(|grid| map_geometry::normalize_grid(grid.into_grid()))
                .unwrap_or_else(|| before.grid.clone()),
            snap: input.snap.unwrap_or(before.snap),
            tokens: before.tokens.clone(),
            visibility: before.visibility.clone(),
            templates: before.templates.clone(),
        };
        if !before.visibility.is_default_hidden()
            && !map_visibility::same_artwork(
                &before,
                &map,
                self.storage
                    .as_ref()
                    .map(|storage| storage.folder.as_path()),
            )
            .map_err(|error| CoreError::new("validation", error))?
        {
            return Err(CoreError::new(
                "validation",
                "Reset map visibility before replacing artwork or dimensions.",
            ));
        }
        if !before.templates.is_empty()
            && !map_visibility::same_artwork(
                &before,
                &map,
                self.storage
                    .as_ref()
                    .map(|storage| storage.folder.as_path()),
            )
            .map_err(|error| CoreError::new("validation", error))?
        {
            return Err(CoreError::new(
                "validation",
                "Remove retained map overlays before replacing artwork or dimensions.",
            ));
        }
        for pin in &mut map.pins {
            if pin.id.trim().is_empty() {
                pin.id = self.ids.next_id();
            }
            pin.label = pin.label.trim().into();
        }
        require_new_map_links(&current, Some(&before), &map)?;
        map.visibility.retain_unchanged_placements(
            &before.pins,
            &map.pins,
            &before.tokens,
            &map.tokens,
            before.party.as_ref(),
            map.party.as_ref(),
        );
        let label = rename_label("map", "name", &before, &map)?;
        let mut next = current.clone();
        next.maps[index] = map.clone();
        let Some(change) = update_change(
            RecordTarget::new(RecordKind::Map, map.id.clone()),
            &before,
            &map,
        )?
        else {
            return encode_output(MapResult {
                revision: self.revision,
                map: &map,
            });
        };
        self.commit(current, next, &label, vec![change])?;
        encode_output(MapResult {
            revision: self.revision,
            map: &map,
        })
    }

    fn template_preview(&self, input: PreviewTemplate) -> Result<Value, CoreError> {
        let map = self
            .campaign()?
            .maps
            .iter()
            .find(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let preview =
            map_templates::preview(map, &input.origin, &input.shape).map_err(template_error)?;
        encode_output(TemplatePreviewResult {
            revision: self.revision,
            map_id: &map.id,
            origin: preview.origin,
            geometry: preview.geometry,
        })
    }

    fn template_list(&self, input: GetMap) -> Result<Value, CoreError> {
        let map = self
            .campaign()?
            .maps
            .iter()
            .find(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let templates = map
            .templates
            .iter()
            .map(|template| {
                let geometry = template.geometry(map).map_err(template_error)?;
                Ok(TemplateListRow { template, geometry })
            })
            .collect::<Result<Vec<_>, CoreError>>()?;
        encode_output(TemplateListResult {
            revision: self.revision,
            map_id: &map.id,
            templates,
        })
    }

    fn template_get(&self, input: GetTemplate) -> Result<Value, CoreError> {
        let map = self
            .campaign()?
            .maps
            .iter()
            .find(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let template = map
            .templates
            .iter()
            .find(|template| template.id == input.template_id)
            .ok_or_else(|| CoreError::new("not_found", "Map overlay not found."))?;
        let geometry = template.geometry(map).map_err(template_error)?;
        encode_output(TemplateGetResult {
            revision: self.revision,
            map_id: &map.id,
            template,
            geometry,
        })
    }

    fn template_create(&mut self, input: CreateTemplate) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Map, &input.map_id)?;
        let map_index = current
            .maps
            .iter()
            .position(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let before = &current.maps[map_index];
        if before.templates.len() >= MAX_TEMPLATES_PER_MAP {
            return Err(CoreError::new(
                "validation",
                format!("A map supports at most {MAX_TEMPLATES_PER_MAP} retained overlays."),
            ));
        }
        require_active_origin(&current, before, &input.origin)?;
        let preview =
            map_templates::preview(before, &input.origin, &input.shape).map_err(template_error)?;
        let template = MapTemplate {
            id: self.ids.next_id(),
            origin: preview.origin.effective.clone(),
            shape: input.shape,
        };
        let mut next = current.clone();
        next.maps[map_index].templates.push(template.clone());
        let change = update_change(
            RecordTarget::new(RecordKind::Map, &input.map_id),
            before,
            &next.maps[map_index],
        )?
        .ok_or_else(|| {
            CoreError::new("internal", "Map overlay creation did not change the map.")
        })?;
        self.commit(current, next, "Create map overlay", vec![change])?;
        encode_output(TemplateEditResult {
            revision: self.revision,
            map_id: &input.map_id,
            template,
            origin: preview.origin,
            geometry: preview.geometry,
        })
    }

    fn template_update(&mut self, input: UpdateTemplate) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Map, &input.map_id)?;
        let map_index = current
            .maps
            .iter()
            .position(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let before = &current.maps[map_index];
        let template_index = before
            .templates
            .iter()
            .position(|template| template.id == input.template_id)
            .ok_or_else(|| CoreError::new("not_found", "Map overlay not found."))?;
        let mut template = before.templates[template_index].clone();
        if let Some(origin) = &input.origin {
            require_active_origin(&current, before, origin)?;
        }
        let origin = input
            .origin
            .as_ref()
            .map(|origin| map_templates::resolve_origin(before, origin))
            .transpose()
            .map_err(template_error)?;
        if let Some(origin) = &origin {
            template.origin = origin.effective.clone();
        }
        if let Some(shape) = input.shape {
            template.shape = shape;
        }
        let geometry = template.geometry(before).map_err(template_error)?;
        let mut next = current.clone();
        next.maps[map_index].templates[template_index] = template.clone();
        if let Some(change) = update_change(
            RecordTarget::new(RecordKind::Map, &input.map_id),
            before,
            &next.maps[map_index],
        )? {
            self.commit(current, next, "Edit map overlay", vec![change])?;
        }
        encode_output(TemplateEditResult {
            revision: self.revision,
            map_id: &input.map_id,
            template,
            origin,
            geometry,
        })
    }

    fn template_remove(&mut self, input: RemoveTemplate) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Map, &input.map_id)?;
        let map_index = current
            .maps
            .iter()
            .position(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let before = &current.maps[map_index];
        let template_index = before
            .templates
            .iter()
            .position(|template| template.id == input.template_id)
            .ok_or_else(|| CoreError::new("not_found", "Map overlay not found."))?;
        let mut next = current.clone();
        let removed = next.maps[map_index].templates.remove(template_index);
        let change = update_change(
            RecordTarget::new(RecordKind::Map, &input.map_id),
            before,
            &next.maps[map_index],
        )?
        .ok_or_else(|| CoreError::new("internal", "Map overlay removal did not change the map."))?;
        self.commit(current, next, "Remove map overlay", vec![change])?;
        encode_output(TemplateRemoveResult {
            revision: self.revision,
            map_id: &input.map_id,
            removed: true,
            template: removed,
        })
    }

    /// Fog and public placement edits are ordinary map authoring commands and
    /// never publish or write a checkpoint by themselves.
    fn edit_map_visibility(
        &mut self,
        map_id: &str,
        expected_revision: u64,
        label: &str,
        edit: impl FnOnce(&mut CampaignMap) -> Result<bool, String>,
    ) -> Result<Value, CoreError> {
        self.check_revision(expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Map, map_id)?;
        let index = current
            .maps
            .iter()
            .position(|map| map.id == map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let before = current.maps[index].clone();
        let mut next = current.clone();
        let map = &mut next.maps[index];
        let changed = edit(map).map_err(|error| {
            let code = if error.ends_with("not found.") {
                "not_found"
            } else {
                "validation"
            };
            CoreError::new(code, error)
        })?;
        if !changed {
            return encode_output(MapResult {
                revision: self.revision,
                map: &before,
            });
        }
        let change = update_change(RecordTarget::new(RecordKind::Map, map_id), &before, map)?
            .ok_or_else(|| {
                CoreError::new("internal", "Map visibility edit did not change the map.")
            })?;
        self.commit(current, next, label, vec![change])?;
        encode_output(MapResult {
            revision: self.revision,
            map: &self.campaign()?.maps[index],
        })
    }

    fn map_calibrate(&mut self, input: CalibrateMap) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Map, &input.map_id)?;
        let index = current
            .maps
            .iter()
            .position(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let calibration = map_geometry::calibration_from_points(
            &current.maps[index],
            &input.point_a,
            &input.point_b,
            input.known_distance,
            &input.units,
        )
        .map_err(|error| CoreError::new("validation", error))?;
        let before = current.maps[index].clone();
        let mut next = current.clone();
        next.maps[index].calibration = Some(calibration);
        let Some(change) = update_change(
            RecordTarget::new(RecordKind::Map, before.id.clone()),
            &before,
            &next.maps[index],
        )?
        else {
            return encode_output(MapResult {
                revision: self.revision,
                map: &before,
            });
        };
        self.commit(current, next, "Calibrate map", vec![change])?;
        encode_output(MapResult {
            revision: self.revision,
            map: &self.campaign()?.maps[index],
        })
    }

    fn map_configure(&mut self, input: ConfigureMap) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Map, &input.map_id)?;
        let index = current
            .maps
            .iter()
            .position(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let before = current.maps[index].clone();
        let mut map = before.clone();
        let mut changed_units = false;
        let mut changed_grid = false;
        let mut changed_snap = false;
        if let Some(units) = input.units {
            let units = units.trim();
            if !map_geometry::metres_per_unit(units).is_some() {
                return Err(CoreError::new(
                    "validation",
                    "Map scale units must be feet, metres, or miles.",
                ));
            }
            let calibration = map.calibration.as_ref().ok_or_else(|| {
                CoreError::new(
                    "validation",
                    "Calibrate the map before changing its scale units.",
                )
            })?;
            if calibration.units != units {
                map.calibration = Some(
                    map_geometry::convert_calibration_units(calibration, units)
                        .map_err(|error| CoreError::new("validation", error))?,
                );
                changed_units = true;
            }
        }
        if let Some(grid) = input.grid {
            let grid = map_geometry::normalize_grid(grid.into_grid());
            map_geometry::validate_grid(&grid)
                .map_err(|error| CoreError::new("validation", error))?;
            if grid.mode != map.grid.mode
                || grid.visible != map.grid.visible
                || grid.size != map.grid.size
                || grid.offset_x != map.grid.offset_x
                || grid.offset_y != map.grid.offset_y
                || grid.orientation != map.grid.orientation
            {
                map.grid = grid;
                changed_grid = true;
            }
        }
        if let Some(snap) = input.snap {
            if snap != map.snap {
                map.snap = snap;
                changed_snap = true;
            }
        }
        if !changed_units && !changed_grid && !changed_snap {
            return encode_output(MapResult {
                revision: self.revision,
                map: &before,
            });
        }
        let label = match (changed_units, changed_grid, changed_snap) {
            (true, false, false) => "Change map units",
            (false, true, false) => "Configure map grid",
            (false, false, true) => "Change map snapping",
            _ => "Configure map",
        };
        let mut next = current.clone();
        next.maps[index] = map.clone();
        let Some(change) = update_change(
            RecordTarget::new(RecordKind::Map, map.id.clone()),
            &before,
            &map,
        )?
        else {
            return encode_output(MapResult {
                revision: self.revision,
                map: &before,
            });
        };
        self.commit(current, next, label, vec![change])?;
        encode_output(MapResult {
            revision: self.revision,
            map: &map,
        })
    }

    fn map_snap(&self, input: SnapMap) -> Result<Value, CoreError> {
        let campaign = self.campaign()?;
        let map = campaign
            .maps
            .iter()
            .find(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let outcome = map_geometry::snap_point(
            map,
            &input.point,
            input.snap.unwrap_or(map.snap),
            "Requested point",
        )
        .map_err(|error| CoreError::new("validation", error))?;
        let (requested_x, requested_y) = image_point(map, &outcome.requested);
        let (effective_x, effective_y) = image_point(map, &outcome.effective);
        encode_output(MapSnapResult {
            revision: self.revision,
            map_id: &map.id,
            requested: outcome.requested,
            effective: outcome.effective,
            requested_image: MapPoint {
                x: requested_x,
                y: requested_y,
            },
            effective_image: MapPoint {
                x: effective_x,
                y: effective_y,
            },
            snap_requested: input.snap.unwrap_or(map.snap),
            snapped: outcome.snapped,
            cell: outcome.cell,
            grid: map_geometry::grid_display(&map.grid),
        })
    }

    fn map_measure(&self, input: MeasureMap) -> Result<Value, CoreError> {
        let metric_name = input.metric.as_deref().unwrap_or("straight").trim();
        let metric = MeasurementMetric::parse(metric_name).ok_or_else(|| {
            CoreError::new(
                "validation",
                "Map measurement metric must be straight, square-equal-diagonals, square-alternating-diagonals, or hex-steps.",
            )
        })?;
        let campaign = self.campaign()?;
        let map = campaign
            .maps
            .iter()
            .find(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let measurement =
            map_geometry::measure(map, &input.points, metric, input.snap.unwrap_or(map.snap))
                .map_err(|error| CoreError::new("validation", error))?;
        encode_output(MapMeasureResult {
            revision: self.revision,
            map_id: &map.id,
            metric,
            units: &measurement.units,
            snap_requested: input.snap.unwrap_or(map.snap),
            snapped: measurement.snapped,
            calibration: measurement.calibration.as_ref(),
            grid: map_geometry::grid_display(&map.grid),
            points: &measurement.points,
            segments: measurement_segments(&measurement),
            image_total: measurement.image_total,
            total: measurement.total,
        })
    }

    fn map_delete(&mut self, input: DeleteMap) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        if !input.confirmed {
            return Err(CoreError::new("confirmation_required", "This destructive compatibility action requires confirmed: true. Use record.archive by default or record.deletePreview and record.deletePermanent."));
        }
        let target = RecordIdentity {
            kind: LifecycleKind::Map,
            id: input.map_id,
        };
        require_active(self.campaign()?, target.kind, &target.id)?;
        self.delete_record(target)?;
        encode_output(DeleteAck {
            revision: self.revision,
            deleted: true,
        })
    }

    fn scene_create(&mut self, input: CreateScene) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let scene = scene::SceneCue::prepare(
            self.ids.next_id(),
            input.gm_name,
            input.public_title,
            &input.image_url,
            None,
        )
        .map_err(|error| CoreError::new("validation", error))?;
        let position = current.scenes.len();
        let mut next = current.clone();
        next.scenes.push(scene.clone());
        let change = RecordChange::create(
            RecordTarget::new(RecordKind::Scene, scene.id.clone()),
            serde_json::to_value(&scene).map_err(json_error)?,
            Some(position),
        );
        self.commit(current, next, "Create scene cue", vec![change])?;
        encode_output(SceneResult {
            revision: self.revision,
            scene: &scene,
        })
    }

    fn scene_update(&mut self, input: UpdateScene) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Scene, &input.scene_id)?;
        let index = current
            .scenes
            .iter()
            .position(|scene| scene.id == input.scene_id)
            .ok_or_else(|| CoreError::new("not_found", "Scene not found."))?;
        let folder = if input.image_url == current.scenes[index].image.url {
            self.storage
                .as_ref()
                .map(|storage| storage.folder.as_path())
        } else {
            None
        };
        let scene = scene::SceneCue::prepare(
            input.scene_id,
            input.gm_name,
            input.public_title,
            &input.image_url,
            folder,
        )
        .map_err(|error| CoreError::new("validation", error))?;
        let Some(change) = update_change(
            RecordTarget::new(RecordKind::Scene, scene.id.clone()),
            &current.scenes[index],
            &scene,
        )?
        else {
            return encode_output(SceneResult {
                revision: self.revision,
                scene: &scene,
            });
        };
        let mut next = current.clone();
        next.scenes[index] = scene.clone();
        self.commit(current, next, "Update scene cue", vec![change])?;
        encode_output(SceneResult {
            revision: self.revision,
            scene: &scene,
        })
    }

    fn creature_definition_get(&self, input: GetCreatureDefinition) -> Result<Value, CoreError> {
        let definition = self
            .campaign()?
            .creature_definitions
            .iter()
            .find(|definition| definition.id == input.definition_id)
            .ok_or_else(|| CoreError::new("not_found", "Creature definition not found."))?;
        encode_output(DefinitionResult {
            revision: self.revision,
            definition,
        })
    }

    fn creature_definition_create(
        &mut self,
        input: CreateCreatureDefinition,
    ) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let source_id = input.source_id.trim().to_owned();
        let source_version = input.source_version.trim().to_owned();
        let name = input.name.trim().to_owned();
        if source_id.is_empty() || source_version.is_empty() || name.is_empty() {
            return Err(CoreError::new(
                "validation",
                "Creature definitions need nonempty source ID, source version, and name.",
            ));
        }
        if current.creature_definitions.iter().any(|definition| {
            definition.source_id == source_id && definition.source_version == source_version
        }) {
            return Err(CoreError::new(
                "validation",
                "A creature definition with this source ID and version already exists.",
            ));
        }
        let mut statblock = input.statblock;
        statblock.field_set_id = statblock.field_set_id.trim().into();
        let definition = CreatureDefinition {
            id: self.ids.next_id(),
            source_id,
            source_version,
            name,
            statblock,
        };
        let position = current.creature_definitions.len();
        let mut next = current.clone();
        next.creature_definitions.push(definition.clone());
        let change = RecordChange::create(
            RecordTarget::new(RecordKind::CreatureDefinition, definition.id.clone()),
            serde_json::to_value(&definition).map_err(json_error)?,
            Some(position),
        );
        self.commit(current, next, "Create creature definition", vec![change])?;
        encode_output(DefinitionResult {
            revision: self.revision,
            definition: &definition,
        })
    }

    fn creature_instance_get(&self, input: GetCreatureInstance) -> Result<Value, CoreError> {
        let instance = self
            .campaign()?
            .creature_instances
            .iter()
            .find(|instance| instance.id == input.instance_id)
            .ok_or_else(|| CoreError::new("not_found", "Creature instance not found."))?;
        encode_output(InstanceResult {
            revision: self.revision,
            instance,
        })
    }

    fn creature_instance_create(
        &mut self,
        input: CreateCreatureInstance,
    ) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(
            &current,
            LifecycleKind::CreatureDefinition,
            &input.definition_id,
        )?;
        let definition = current
            .creature_definitions
            .iter()
            .find(|definition| definition.id == input.definition_id)
            .cloned()
            .ok_or_else(|| CoreError::new("not_found", "Creature definition not found."))?;
        let name = input
            .name
            .map(|name| name.trim().to_owned())
            .unwrap_or_else(|| definition.name.clone());
        if name.is_empty() {
            return Err(CoreError::new(
                "validation",
                "Creature instances need a nonempty display name.",
            ));
        }
        let instance = CreatureInstance {
            id: self.ids.next_id(),
            definition_id: definition.id,
            source_id: definition.source_id.clone(),
            source_version: definition.source_version.clone(),
            name,
            notes: input.notes.unwrap_or_default(),
            statblock: definition.statblock.clone(),
        };
        let position = current.creature_instances.len();
        let mut next = current.clone();
        next.creature_instances.push(instance.clone());
        let change = RecordChange::create(
            RecordTarget::new(RecordKind::CreatureInstance, instance.id.clone()),
            serde_json::to_value(&instance).map_err(json_error)?,
            Some(position),
        );
        self.commit(current, next, "Create creature instance", vec![change])?;
        encode_output(InstanceResult {
            revision: self.revision,
            instance: &instance,
        })
    }

    fn creature_instance_update(
        &mut self,
        input: UpdateCreatureInstance,
    ) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(
            &current,
            LifecycleKind::CreatureInstance,
            &input.instance_id,
        )?;
        let index = current
            .creature_instances
            .iter()
            .position(|instance| instance.id == input.instance_id)
            .ok_or_else(|| CoreError::new("not_found", "Creature instance not found."))?;
        let before = current.creature_instances[index].clone();
        let mut updated = before.clone();
        if let Some(name) = input.name {
            updated.name = name.trim().into();
        }
        if updated.name.is_empty() {
            return Err(CoreError::new(
                "validation",
                "Creature instances need a nonempty display name.",
            ));
        }
        if let Some(notes) = input.notes {
            updated.notes = notes;
        }
        let label = if updated.name != before.name {
            "Rename creature instance"
        } else {
            "Update creature instance"
        };
        let mut next = current.clone();
        next.creature_instances[index] = updated.clone();
        let Some(change) = update_change(
            RecordTarget::new(RecordKind::CreatureInstance, updated.id.clone()),
            &before,
            &updated,
        )?
        else {
            return encode_output(InstanceResult {
                revision: self.revision,
                instance: &before,
            });
        };
        self.commit(current, next, label, vec![change])?;
        encode_output(InstanceResult {
            revision: self.revision,
            instance: &updated,
        })
    }

    fn token_create(&mut self, input: CreateToken) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Map, &input.map_id)?;
        let map_index = current
            .maps
            .iter()
            .position(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let source_kind = input.source_kind.trim().to_owned();
        let source_id = input.source_id.trim().to_owned();
        if !TOKEN_SOURCE_KINDS.contains(&source_kind.as_str()) {
            return Err(CoreError::new(
                "validation",
                "Token source kind must be npc or creature.",
            ));
        }
        if source_id.is_empty() {
            return Err(CoreError::new(
                "validation",
                "Token source ID must not be empty.",
            ));
        }
        require_active(
            &current,
            if source_kind == "npc" {
                LifecycleKind::Npc
            } else {
                LifecycleKind::CreatureInstance
            },
            &source_id,
        )?;
        let source_exists = match source_kind.as_str() {
            "npc" => current.npcs.iter().any(|npc| npc.id == source_id),
            "creature" => current
                .creature_instances
                .iter()
                .any(|instance| instance.id == source_id),
            _ => false,
        };
        if !source_exists {
            return Err(CoreError::new("not_found", "Token source not found."));
        }
        let anchor = input.anchor.unwrap_or_else(center_anchor).trim().to_owned();
        let footprint = input.footprint.unwrap_or_else(single_cell_footprint);
        if anchor != "center" || footprint != 1 {
            return Err(CoreError::new(
                "validation",
                "Only center-anchored, single-cell token footprints are supported.",
            ));
        }
        let map = current.maps[map_index].clone();
        let point = MapPoint {
            x: input.x,
            y: input.y,
        };
        let effective = map_geometry::snap_point(
            &map,
            &point,
            input.snap.unwrap_or(map.snap),
            "Token position",
        )
        .map_err(|error| CoreError::new("validation", error))?
        .effective;
        let token = MapToken {
            id: self.ids.next_id(),
            source_kind,
            source_id,
            x: effective.x,
            y: effective.y,
            anchor,
            footprint,
        };
        let before = map.clone();
        let mut next = current.clone();
        next.maps[map_index].tokens.push(token.clone());
        let Some(change) = update_change(
            RecordTarget::new(RecordKind::Map, map.id.clone()),
            &before,
            &next.maps[map_index],
        )?
        else {
            return Err(CoreError::new(
                "internal",
                "Token placement did not change the map.",
            ));
        };
        self.commit(current, next, "Place token", vec![change])?;
        encode_output(TokenResult {
            revision: self.revision,
            token: token_identity(self.campaign()?, &map.id, &token),
        })
    }

    fn token_list(&self, input: ListTokens) -> Result<Value, CoreError> {
        let campaign = self.campaign()?;
        let map = campaign
            .maps
            .iter()
            .find(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let tokens = map
            .tokens
            .iter()
            .map(|token| token_identity(campaign, &map.id, token))
            .collect::<Vec<_>>();
        encode_output(TokenListResult {
            revision: self.revision,
            map_id: &map.id,
            tokens,
        })
    }

    fn token_get(&self, input: GetToken) -> Result<Value, CoreError> {
        let campaign = self.campaign()?;
        let map = campaign
            .maps
            .iter()
            .find(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let token = map
            .tokens
            .iter()
            .find(|token| token.id == input.token_id)
            .ok_or_else(|| CoreError::new("not_found", "Token placement not found."))?;
        encode_output(TokenResult {
            revision: self.revision,
            token: token_identity(campaign, &map.id, token),
        })
    }

    fn token_remove(&mut self, input: RemoveToken) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Map, &input.map_id)?;
        let map_index = current
            .maps
            .iter()
            .position(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let before = current.maps[map_index].clone();
        let token_index = before
            .tokens
            .iter()
            .position(|token| token.id == input.token_id)
            .ok_or_else(|| CoreError::new("not_found", "Token placement not found."))?;
        let token = before.tokens[token_index].clone();
        let removed = token_identity(&current, &before.id, &token);
        let mut next = current.clone();
        next.maps[map_index].tokens.remove(token_index);
        next.maps[map_index]
            .visibility
            .forget_token(&input.token_id);
        let Some(change) = update_change(
            RecordTarget::new(RecordKind::Map, before.id.clone()),
            &before,
            &next.maps[map_index],
        )?
        else {
            return encode_output(TokenRemoveResult {
                revision: self.revision,
                removed: false,
                token: removed,
            });
        };
        self.commit(current, next, "Remove token", vec![change])?;
        encode_output(TokenRemoveResult {
            revision: self.revision,
            removed: true,
            token: removed,
        })
    }

    fn token_preview_move(&self, input: PreviewTokenMove) -> Result<Value, CoreError> {
        let campaign = self.campaign()?;
        let map = campaign
            .maps
            .iter()
            .find(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let token = map
            .tokens
            .iter()
            .find(|token| token.id == input.token_id)
            .ok_or_else(|| CoreError::new("not_found", "Token placement not found."))?;
        require_active(campaign, LifecycleKind::Map, &map.id)?;
        require_active_token(campaign, token)?;
        let (metric, measurement) = compute_token_movement(
            map,
            token,
            &input.points,
            input.metric.as_deref(),
            input.snap,
        )?;
        encode_output(TokenPreviewResult {
            revision: self.revision,
            token: token_identity(campaign, &map.id, token),
            movement: movement_result(
                self.revision,
                map,
                token,
                metric,
                &input.points,
                input.snap.unwrap_or(map.snap),
                &measurement,
            ),
        })
    }

    fn token_move(&mut self, input: MoveToken) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        require_active(&current, LifecycleKind::Map, &input.map_id)?;
        let map_index = current
            .maps
            .iter()
            .position(|map| map.id == input.map_id)
            .ok_or_else(|| CoreError::new("not_found", "Map not found."))?;
        let map = current.maps[map_index].clone();
        let token_index = map
            .tokens
            .iter()
            .position(|token| token.id == input.token_id)
            .ok_or_else(|| CoreError::new("not_found", "Token placement not found."))?;
        let before_token = map.tokens[token_index].clone();
        require_active_token(&current, &before_token)?;
        let (metric, measurement) = compute_token_movement(
            &map,
            &before_token,
            &input.points,
            input.metric.as_deref(),
            input.snap,
        )?;
        let ghost = measurement
            .points
            .last()
            .cloned()
            .ok_or_else(|| CoreError::new("internal", "Movement has no endpoint."))?;
        let mut moved_token = before_token.clone();
        moved_token.x = ghost.x;
        moved_token.y = ghost.y;
        let moved = moved_token != before_token;
        if moved {
            let mut next = current.clone();
            next.maps[map_index].tokens[token_index] = moved_token.clone();
            let Some(change) = update_change(
                RecordTarget::new(RecordKind::Map, map.id.clone()),
                &map,
                &next.maps[map_index],
            )?
            else {
                return Err(CoreError::new(
                    "internal",
                    "Token move did not change the map.",
                ));
            };
            self.commit(current, next, "Move token", vec![change])?;
        }
        encode_output(TokenMoveResult {
            revision: self.revision,
            moved,
            token: token_identity(self.campaign()?, &map.id, &moved_token),
            movement: movement_result(
                self.revision,
                &map,
                &before_token,
                metric,
                &input.points,
                input.snap.unwrap_or(map.snap),
                &measurement,
            ),
        })
    }

    fn history_status(&self) -> Result<Value, CoreError> {
        let status = match &self.campaign {
            Some(campaign) => self.history.status(&campaign.id),
            None => HistoryStatus {
                can_undo: false,
                can_redo: false,
                undo_label: None,
                redo_label: None,
                length: 0,
                cursor: 0,
            },
        };
        encode_output(HistoryStatusResult {
            revision: self.revision,
            history: status,
        })
    }

    fn history_step(&mut self, input: HistoryInput, redo: bool) -> Result<Value, CoreError> {
        self.check_revision(input.expected_revision)?;
        let current = self.campaign()?.clone();
        let outcome = if redo {
            self.history.redo_last(current)?
        } else {
            self.history.undo_last(current)?
        };
        self.campaign = Some(outcome.campaign);
        self.changed();
        encode_output(HistoryActionResult {
            revision: self.revision,
            label: outcome.label,
            history: outcome.status,
        })
    }
}

fn lifecycle_error(error: String) -> CoreError {
    CoreError::new(
        if error == "Record not found." {
            "not_found"
        } else {
            "validation"
        },
        error,
    )
}

fn require_active(campaign: &Campaign, kind: LifecycleKind, id: &str) -> Result<(), CoreError> {
    campaign
        .record_lifecycle
        .require_active(kind, id)
        .map_err(|error| CoreError::new("archived_record", error))
}

fn require_active_faction_target(campaign: &Campaign, id: &str) -> Result<(), CoreError> {
    if !campaign.factions.iter().any(|faction| faction.id == id) {
        return Err(CoreError::new("not_found", "Faction not found."));
    }
    require_active(campaign, LifecycleKind::Faction, id)
}

fn require_active_token(campaign: &Campaign, token: &MapToken) -> Result<(), CoreError> {
    let kind = if token.source_kind == "npc" {
        LifecycleKind::Npc
    } else {
        LifecycleKind::CreatureInstance
    };
    require_active(campaign, kind, &token.source_id)
}

fn require_active_origin(
    campaign: &Campaign,
    map: &CampaignMap,
    origin: &TemplateOrigin,
) -> Result<(), CoreError> {
    if let TemplateOrigin::TokenSnapshot { token_id } = origin {
        if let Some(token) = map.tokens.iter().find(|token| token.id == *token_id) {
            require_active_token(campaign, token)?;
        }
    }
    Ok(())
}

fn require_new_relationships(
    campaign: &Campaign,
    kind: LifecycleKind,
    before: &[NpcRelationship],
    after: &[NpcRelationship],
) -> Result<(), CoreError> {
    let existing: std::collections::HashSet<_> =
        before.iter().map(|link| link.target_id.as_str()).collect();
    // Preserve the existing structural validation category even when an
    // invalid duplicate/blank entry also references an unavailable record.
    let mut seen = std::collections::HashSet::new();
    for link in after {
        if link.target_id.trim().is_empty() || !seen.insert(link.target_id.as_str()) {
            return Err(CoreError::new(
                "validation",
                "Relationships need unique, nonempty exact target IDs.",
            ));
        }
    }
    for link in after {
        if !existing.contains(link.target_id.as_str()) {
            if record_lifecycle::record_name(campaign, kind, &link.target_id).is_none() {
                return Err(CoreError::new(
                    "not_found",
                    "Relationship target not found.",
                ));
            }
            require_active(campaign, kind, &link.target_id)?;
        }
    }
    Ok(())
}

fn require_new_session_links(
    campaign: &Campaign,
    before: &[SessionLink],
    after: &[SessionLink],
) -> Result<(), CoreError> {
    let existing: std::collections::HashSet<_> = before
        .iter()
        .map(|link| (link.kind.as_str(), link.target_id.as_str()))
        .collect();
    let mut seen = std::collections::HashSet::new();
    for link in after {
        let kind = LifecycleKind::from_session_link(&link.kind)
            .ok_or_else(|| CoreError::new("validation", "Unsupported session reference kind."))?;
        let identity = (link.kind.as_str(), link.target_id.as_str());
        if link.target_id.trim().is_empty() || !seen.insert(identity) {
            return Err(CoreError::new(
                "validation",
                "Session links need unique, nonempty exact target IDs within each kind.",
            ));
        }
        if !existing.contains(&identity) {
            if record_lifecycle::record_name(campaign, kind, &link.target_id).is_none() {
                return Err(CoreError::new(
                    "not_found",
                    "Session reference target not found.",
                ));
            }
            require_active(campaign, kind, &link.target_id)?;
        }
    }
    Ok(())
}

fn require_new_map_links(
    campaign: &Campaign,
    before: Option<&CampaignMap>,
    after: &CampaignMap,
) -> Result<(), CoreError> {
    let existing_locations: std::collections::HashSet<_> = before
        .into_iter()
        .flat_map(|map| &map.location_ids)
        .map(String::as_str)
        .collect();
    let existing_pins: std::collections::HashMap<_, _> = before
        .into_iter()
        .flat_map(|map| &map.pins)
        .map(|pin| (pin.id.as_str(), pin))
        .collect();
    for location in &after.location_ids {
        if !existing_locations.contains(location.as_str()) {
            require_active(campaign, LifecycleKind::Location, location)?;
        }
    }
    for pin in &after.pins {
        let previous = existing_pins.get(pin.id.as_str());
        if previous.is_none_or(|prior| prior.location_id != pin.location_id) {
            require_active(campaign, LifecycleKind::Location, &pin.location_id)?;
        }
        if let Some(destination) = &pin.destination_map_id {
            if previous.is_none_or(|prior| prior.destination_map_id.as_ref() != Some(destination)) {
                require_active(campaign, LifecycleKind::Map, destination)?;
            }
        }
    }
    Ok(())
}

const MOVEMENT_START_EPSILON_PIXELS: f64 = 1e-6;

fn workspace_destination_available(
    campaign: &Campaign,
    destination: &native_workspace::Destination,
) -> bool {
    use native_workspace::{Destination, DirectoryKind, RecordKind};
    match destination {
        Destination::Record {
            record_kind,
            record_id,
        } => match record_kind {
            RecordKind::Npc => campaign.npcs.iter().any(|record| &record.id == record_id),
            RecordKind::Creature => campaign
                .creature_instances
                .iter()
                .any(|record| &record.id == record_id),
            RecordKind::Scene => campaign.scenes.iter().any(|record| &record.id == record_id),
            RecordKind::CreatureDefinition => campaign
                .creature_definitions
                .iter()
                .any(|record| &record.id == record_id),
            RecordKind::Location => campaign
                .locations
                .iter()
                .any(|record| &record.id == record_id),
            RecordKind::Faction => campaign
                .factions
                .iter()
                .any(|record| &record.id == record_id),
            RecordKind::Map => campaign.maps.iter().any(|record| &record.id == record_id),
            RecordKind::Item => campaign.items.iter().any(|record| &record.id == record_id),
            RecordKind::Thread => campaign
                .threads
                .iter()
                .any(|record| &record.id == record_id),
            RecordKind::Session => campaign
                .sessions
                .iter()
                .any(|record| &record.id == record_id),
        },
        Destination::Directory {
            directory: DirectoryKind::Puzzles,
        } => false,
        Destination::Directory { .. } | Destination::Inventory {} | Destination::Settings {} => {
            true
        }
    }
}

fn token_identity(campaign: &Campaign, map_id: &str, token: &MapToken) -> TokenIdentity {
    let (
        available,
        name,
        has_artwork,
        definition_id,
        definition_name,
        definition_available,
        source_version,
    ) = match token.source_kind.as_str() {
        "npc" => {
            let npc = campaign.npcs.iter().find(|npc| npc.id == token.source_id);
            (
                npc.is_some(),
                npc.map(|npc| npc.name.clone()),
                npc.and_then(|npc| npc.presentation.statblock.token_image.as_ref())
                    .is_some(),
                None,
                None,
                None,
                None,
            )
        }
        "creature" => {
            let instance = campaign
                .creature_instances
                .iter()
                .find(|instance| instance.id == token.source_id);
            let definition = instance.and_then(|instance| {
                campaign
                    .creature_definitions
                    .iter()
                    .find(|definition| definition.id == instance.definition_id)
            });
            (
                instance.is_some(),
                instance.map(|instance| instance.name.clone()),
                instance
                    .and_then(|instance| instance.statblock.token_image.as_ref())
                    .is_some(),
                instance.map(|instance| instance.definition_id.clone()),
                definition.map(|definition| definition.name.clone()),
                instance.map(|_| definition.is_some()),
                instance.map(|instance| instance.source_version.clone()),
            )
        }
        _ => (false, None, false, None, None, None, None),
    };
    TokenIdentity {
        id: token.id.clone(),
        map_id: map_id.into(),
        source_kind: token.source_kind.clone(),
        source_id: token.source_id.clone(),
        name,
        available,
        has_artwork,
        x: token.x,
        y: token.y,
        anchor: token.anchor.clone(),
        footprint: token.footprint,
        definition_id,
        definition_name,
        definition_available,
        source_version,
    }
}

fn compute_token_movement(
    map: &CampaignMap,
    token: &MapToken,
    points: &[MapPoint],
    metric_name: Option<&str>,
    snap: Option<bool>,
) -> Result<(MeasurementMetric, Measurement), CoreError> {
    if points.len() < 2 {
        return Err(CoreError::new(
            "validation",
            "Movement path must include the accepted starting position and at least one destination point.",
        ));
    }
    map_geometry::validate_point(&points[0], "Movement start")
        .map_err(|error| CoreError::new("validation", error))?;
    let original = MapPoint {
        x: token.x,
        y: token.y,
    };
    if map_geometry::image_distance(map, &points[0], &original) > MOVEMENT_START_EPSILON_PIXELS {
        return Err(CoreError::new(
            "validation",
            "Movement path must begin at the token's accepted position.",
        ));
    }
    let metric_name = metric_name.unwrap_or("straight").trim();
    let metric = MeasurementMetric::parse(metric_name).ok_or_else(|| {
        CoreError::new(
            "validation",
            "Map measurement metric must be straight, square-equal-diagonals, square-alternating-diagonals, or hex-steps.",
        )
    })?;
    let measurement = map_geometry::measure(map, points, metric, snap.unwrap_or(map.snap))
        .map_err(|error| CoreError::new("validation", error))?;
    Ok((metric, measurement))
}

fn movement_result<'a>(
    revision: u64,
    map: &'a CampaignMap,
    token: &'a MapToken,
    metric: MeasurementMetric,
    requested_points: &'a [MapPoint],
    snap_requested: bool,
    measurement: &'a Measurement,
) -> MovementResult<'a> {
    MovementResult {
        revision,
        map_id: &map.id,
        token_id: &token.id,
        original: MapPoint {
            x: token.x,
            y: token.y,
        },
        requested_points,
        points: &measurement.points,
        ghost: measurement.points.last(),
        metric,
        units: &measurement.units,
        snap_requested,
        snapped: measurement.snapped,
        calibration: measurement.calibration.as_ref(),
        grid: map_geometry::grid_display(&map.grid),
        segments: measurement_segments(measurement),
        image_total: measurement.image_total,
        total: measurement.total,
    }
}

fn update_change<T: Serialize>(
    target: RecordTarget,
    before: &T,
    after: &T,
) -> Result<Option<RecordChange>, CoreError> {
    let before = serde_json::to_value(before).map_err(json_error)?;
    let after = serde_json::to_value(after).map_err(json_error)?;
    if before == after {
        return Ok(None);
    }
    Ok(Some(RecordChange::update(target, before, after)))
}

fn rename_label<T: Serialize>(
    kind: &str,
    field: &str,
    before: &T,
    after: &T,
) -> Result<String, CoreError> {
    let before = serde_json::to_value(before).map_err(json_error)?;
    let after = serde_json::to_value(after).map_err(json_error)?;
    if before.get(field) != after.get(field) {
        Ok(format!("Rename {kind}"))
    } else {
        Ok(format!("Edit {kind}"))
    }
}

fn measurement_segments(measurement: &Measurement) -> Vec<MeasurementSegmentResult<'_>> {
    measurement
        .segments
        .iter()
        .map(|segment| MeasurementSegmentResult {
            from: &segment.from,
            to: &segment.to,
            image_distance: segment.image_distance,
            distance: segment.distance,
            units: &measurement.units,
            from_cell: segment.from_cell.as_ref(),
            to_cell: segment.to_cell.as_ref(),
            diagonal_steps: segment.diagonal_steps,
            next_diagonal_cost: segment.next_diagonal_cost,
        })
        .collect()
}

fn blank_notes() -> Vec<Value> {
    vec![json!({"type": "p", "children": [{"text": ""}]})]
}

fn session_link_name(campaign: &Campaign, kind: &str, target_id: &str) -> Option<String> {
    match kind {
        "npc" => campaign
            .npcs
            .iter()
            .find(|record| record.id == target_id)
            .map(|record| record.name.clone()),
        "location" => campaign
            .locations
            .iter()
            .find(|record| record.id == target_id)
            .map(|record| record.name.clone()),
        "faction" => campaign
            .factions
            .iter()
            .find(|record| record.id == target_id)
            .map(|record| record.name.clone()),
        "thread" => campaign
            .threads
            .iter()
            .find(|record| record.id == target_id)
            .map(|record| record.title.clone()),
        "item" => campaign
            .items
            .iter()
            .find(|record| record.id == target_id)
            .map(|record| record.name.clone()),
        _ => None,
    }
}

fn knowledge_error(error: party_knowledge::KnowledgeError) -> CoreError {
    CoreError::new(error.code(), error.to_string())
}

fn template_error(error: String) -> CoreError {
    let code = if error == "Template origin token not found on this map." {
        "not_found"
    } else {
        "validation"
    };
    CoreError::new(code, error)
}

fn session_place_error(error: PlaceError) -> CoreError {
    match error {
        PlaceError::Validation(message) => CoreError::new("validation", message),
        PlaceError::NotFound(message) => CoreError::new("not_found", message),
    }
}

fn normalize_session(session: &mut CampaignSession) {
    session.title = session.title.trim().into();
    session.date = session.date.trim().into();
    for beat in &mut session.beats {
        beat.title = beat.title.trim().into();
    }
}

fn parse<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, CoreError> {
    if !value.is_object() {
        return Err(CoreError::new(
            "invalid_params",
            "Parameters must be a named object.",
        ));
    }
    serde_json::from_value(value)
        .map_err(|error| CoreError::new("invalid_params", error.to_string()))
}

#[cfg(test)]
mod tests {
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
            published.load_checkpoint(&records.id).await.unwrap()
                == presenter::Checkpoint::default()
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
        draft["happened"] =
            json!([{"type":"p","children":[{"text":"The party chose the tunnel."}]}]);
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
        let history_before_instance_noop =
            state.execute("history.status", json!({})).await.unwrap();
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
}

#[cfg(test)]
mod discovery_tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn discovery_lists_every_schema_backed_method_once() {
        let description = Session::discover();
        let methods = description["methods"].as_object().unwrap();
        let mut listed = HashSet::new();
        for group in ["queries", "mutations"] {
            for method in description[group].as_array().unwrap() {
                let method = method.as_str().unwrap();
                assert!(
                    listed.insert(method.to_owned()),
                    "{method} is listed more than once"
                );
            }
        }
        let schema_methods: HashSet<_> = methods.keys().cloned().collect();
        assert_eq!(listed, schema_methods);
        assert!(methods.len() >= 62);
    }

    #[test]
    fn output_discovery_exposes_every_actual_typed_result_with_required_nullable_fields() {
        let description = Session::discover();
        let methods = description["methods"].as_object().unwrap();
        let outputs = description["outputSchemas"].as_object().unwrap();
        let expected = [
            "campaign.close",
            "campaign.saveCopy",
            "recovery.checkpoint",
            "recovery.autoCheckpoint",
            "recovery.autoList",
            "recovery.inspect",
            "recovery.readDraft",
            "asset.import",
            "asset.prepareImage",
            "record.search",
            "record.references",
            "record.backlinks",
            "record.lifecycle.get",
            "record.lifecycle.list",
            "record.archive",
            "record.restore",
            "record.deletePreview",
            "record.deletePermanent",
            "item.delete",
            "map.delete",
            "history.status",
            "presentation.heartbeat",
            "thread.origin.get",
            "presentation.live",
            "presentation.noteImage.preview",
            "presentation.status",
            "presentation.stage",
            "presentation.layers.apply",
            "presentation.tabs.apply",
            "presentation.tabs.navigation",
            "presentation.play",
            "presentation.pause",
            "presentation.resume",
            "presentation.discard",
            "presentation.stop",
            "presentation.new",
            "campaign.inspect",
            "campaign.new",
            "campaign.open",
            "campaign.save",
            "recovery.restore",
            "faction.members",
            "faction.affiliation.set",
            "faction.structure.set",
            "record.publicCard.get",
            "record.publicCard.set",
            "record.publicCard.reveal",
            "workspace.status",
            "workspace.apply",
            "npc.list",
            "npc.get",
            "location.list",
            "location.get",
            "faction.list",
            "faction.get",
            "item.list",
            "item.get",
            "thread.list",
            "thread.get",
            "session.list",
            "session.get",
            "map.list",
            "map.get",
            "scene.list",
            "scene.get",
            "creature.definition.list",
            "creature.definition.get",
            "creature.instance.list",
            "creature.instance.get",
            "inventory.get",
            "knowledge.list",
            "knowledge.get",
            "knowledge.set",
            "playerLink.list",
            "playerLink.set",
            "presentation.npc",
            "presentation.location",
            "presentation.faction",
            "presentation.inventory",
            "history.undo",
            "history.redo",
            "npc.create",
            "npc.update",
            "npc.undo",
            "npc.redo",
            "location.create",
            "location.update",
            "faction.create",
            "faction.update",
            "inventory.update",
            "item.create",
            "item.update",
            "thread.create",
            "thread.update",
            "session.create",
            "session.update",
            "session.capture",
            "session.visit.record",
            "session.visit.update",
            "session.visit.remove",
            "session.visit.reorder",
            "session.beat.setPlace",
            "map.create",
            "map.pin.createWithLocation",
            "map.update",
            "map.calibrate",
            "map.configure",
            "map.fog.paint",
            "map.visibility.set",
            "map.visibility.setTitle",
            "map.visibility.reset",
            "creature.definition.create",
            "creature.instance.create",
            "creature.instance.update",
            "scene.create",
            "scene.update",
            "session.references",
            "session.backlinks",
            "session.places",
            "session.placeBacklinks",
            "template.preview",
            "template.list",
            "template.get",
            "template.create",
            "template.update",
            "template.remove",
            "map.snap",
            "map.measure",
            "token.create",
            "token.get",
            "token.list",
            "token.remove",
            "token.previewMove",
            "token.move",
            "system.describe",
            "state.subscribe",
            "state.events",
            "operation.start",
            "operation.status",
            "operation.cancel",
            "operation.takeResult",
        ];
        assert_eq!(outputs.len(), expected.len());
        for method in expected {
            assert!(methods.contains_key(method));
            assert_eq!(
                outputs[method]["$schema"],
                "https://json-schema.org/draft/2020-12/schema"
            );
            if method != "presentation.live" {
                assert_eq!(outputs[method]["type"], "object");
                assert_eq!(outputs[method]["additionalProperties"], false);
            }
        }
        assert_eq!(outputs.len(), methods.len());
        assert!(methods.keys().all(|name| outputs.contains_key(name)));
        let assert_required = |schema: &Value, field: &str| {
            assert!(
                schema["required"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(field)),
                "{field}: {schema}"
            );
        };
        let discovery = &outputs["system.describe"];
        for field in [
            "protocolVersion",
            "transport",
            "queries",
            "mutations",
            "methods",
            "outputSchemas",
            "limitations",
        ] {
            assert_required(discovery, field);
        }
        for field in ["methods", "outputSchemas"] {
            assert_eq!(discovery["properties"][field]["type"], "object");
            assert_eq!(
                discovery["properties"][field]["additionalProperties"],
                json!({"$ref":"#/$defs/Schema"})
            );
        }
        assert!(discovery["$defs"]["Schema"]["type"]
            .as_array()
            .unwrap()
            .contains(&json!("object")));
        assert!(discovery["$defs"]["Schema"]["type"]
            .as_array()
            .unwrap()
            .contains(&json!("boolean")));
        assert_eq!(outputs["token.get"], outputs["token.create"]);
        let token = &outputs["token.get"]["$defs"]["TokenIdentity"];
        for field in [
            "name",
            "definitionId",
            "definitionName",
            "definitionAvailable",
            "sourceVersion",
        ] {
            assert_required(token, field);
            assert!(token["properties"][field]["type"]
                .as_array()
                .unwrap()
                .contains(&json!("null")));
        }
        let preview = &outputs["template.create"];
        assert_required(preview, "origin");
        assert_eq!(
            preview["properties"]["origin"],
            json!({"$ref":"#/$defs/ResolvedOrigin"})
        );
        let edit = &outputs["template.update"];
        assert_required(edit, "origin");
        assert!(edit["properties"]["origin"]["anyOf"]
            .as_array()
            .unwrap()
            .contains(&json!({"type":"null"})));
        let snap = &outputs["map.snap"];
        assert_required(snap, "cell");
        assert!(snap["properties"]["cell"]["anyOf"]
            .as_array()
            .unwrap()
            .contains(&json!({"type":"null"})));
        let visits = &outputs["session.places"]["$defs"]["VisitResolution"];
        assert_required(visits, "pin");
        assert!(visits["properties"]["pin"]["anyOf"]
            .as_array()
            .unwrap()
            .contains(&json!({"type":"null"})));
        let aggregate = &outputs["campaign.inspect"];
        for method in [
            "campaign.new",
            "campaign.open",
            "campaign.save",
            "recovery.restore",
        ] {
            assert_eq!(&outputs[method], aggregate);
        }
        for field in ["revision", "dirty", "path", "campaign"] {
            assert_required(aggregate, field);
        }
        assert!(aggregate["properties"]["path"]["type"]
            .as_array()
            .unwrap()
            .contains(&json!("null")));
        assert!(aggregate["properties"]["campaign"]["anyOf"]
            .as_array()
            .unwrap()
            .contains(&json!({"type":"null"})));
        let campaign = &aggregate["$defs"]["Campaign"];
        assert_eq!(campaign["additionalProperties"], false);
        for field in [
            "workspace",
            "section",
            "npcs",
            "recordLifecycle",
            "partyKnowledge",
            "sessions",
            "creatureDefinitions",
        ] {
            assert_required(campaign, field);
        }
        assert!(!campaign["required"]
            .as_array()
            .unwrap()
            .contains(&json!("scenes")));
        assert_eq!(campaign["properties"]["scenes"]["minItems"], 1);
        let thread = &aggregate["$defs"]["StoryThread"];
        assert!(!thread["required"]
            .as_array()
            .unwrap()
            .contains(&json!("originRef")));
        assert_eq!(
            thread["properties"]["originRef"],
            json!({"$ref":"#/$defs/ThreadOriginRef"})
        );
        assert!(
            methods["thread.update"]["$defs"]["StoryThread"]["properties"]["originRef"]["anyOf"]
                .as_array()
                .unwrap()
                .contains(&json!({"type":"null"}))
        );
        for (getter, mutations) in [
            ("npc.get", &["npc.create"][..]),
            ("location.get", &["location.create", "location.update"][..]),
            ("faction.get", &["faction.create", "faction.update"][..]),
            ("inventory.get", &["inventory.update"][..]),
            ("item.get", &["item.create"][..]),
            ("thread.get", &["thread.create", "thread.update"][..]),
            (
                "session.get",
                &[
                    "session.create",
                    "session.update",
                    "session.capture",
                    "session.visit.record",
                    "session.visit.update",
                    "session.visit.remove",
                    "session.visit.reorder",
                    "session.beat.setPlace",
                ][..],
            ),
            (
                "map.get",
                &[
                    "map.create",
                    "map.update",
                    "map.calibrate",
                    "map.configure",
                    "map.fog.paint",
                    "map.visibility.set",
                    "map.visibility.setTitle",
                    "map.visibility.reset",
                ][..],
            ),
            ("scene.get", &["scene.create", "scene.update"][..]),
            (
                "creature.definition.get",
                &["creature.definition.create"][..],
            ),
            (
                "creature.instance.get",
                &["creature.instance.create", "creature.instance.update"][..],
            ),
        ] {
            for mutation in mutations {
                assert_eq!(outputs[*mutation], outputs[getter], "{mutation}");
            }
        }
        let item_edit = &outputs["item.update"];
        assert_required(item_edit, "itemFields");
        assert_eq!(item_edit["properties"]["itemFields"]["type"], "array");
        let npc_edit = &outputs["npc.update"];
        assert_eq!(npc_edit["properties"]["npc"], json!({"$ref":"#/$defs/Npc"}));
        let edit_history = &npc_edit["$defs"]["NpcHistorySnapshot"];
        assert_eq!(
            edit_history["properties"]["npc"],
            json!({"$ref":"#/$defs/Npc"})
        );
        let npc_action = &outputs["npc.undo"];
        assert_eq!(&outputs["npc.redo"], npc_action);
        let action_history = &npc_action["$defs"]["NpcHistorySnapshot"];
        for schema in [npc_action, action_history] {
            assert_required(schema, "npc");
            assert!(schema["properties"]["npc"]["anyOf"]
                .as_array()
                .unwrap()
                .contains(&json!({"type":"null"})));
        }
        for schema in [edit_history, action_history] {
            for field in ["undoLabel", "redoLabel"] {
                assert_required(schema, field);
                assert!(schema["properties"][field]["type"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("null")));
            }
        }
        let workspace = &outputs["workspace.status"];
        assert_eq!(&outputs["workspace.apply"], workspace);
        for field in [
            "campaignId",
            "workspaceRevision",
            "persisted",
            "layoutDirty",
            "canGoBack",
            "canGoForward",
            "state",
        ] {
            assert_required(workspace, field);
        }
        let state = &workspace["$defs"]["State"];
        assert_required(state, "historyIndex");
        assert!(state["properties"]["historyIndex"]["type"]
            .as_array()
            .unwrap()
            .contains(&json!("null")));
        let position = &workspace["$defs"]["ViewPosition"];
        for field in [
            "camera",
            "selectedPinId",
            "selectedRecordId",
            "inspector",
            "catalog",
        ] {
            assert_required(position, field);
        }
        let node = &workspace["$defs"]["Node"];
        let variants = node["oneOf"].as_array().unwrap();
        assert_required(&variants[0], "activeTab");
        for field in ["first", "second"] {
            assert_required(&variants[1], field);
            assert_eq!(
                variants[1]["properties"][field],
                json!({"$ref":"#/$defs/Node"})
            );
        }
        assert_eq!(outputs["knowledge.get"], outputs["knowledge.set"]);
        assert_eq!(outputs["history.undo"], outputs["history.redo"]);
        for method in [
            "presentation.npc",
            "presentation.location",
            "presentation.faction",
            "presentation.inventory",
        ] {
            assert_required(&outputs[method], "kind");
        }
        let summary = &outputs["scene.list"]["$defs"]["SceneSummary"];
        assert_required(summary, "publicTitle");
        assert!(summary["properties"].get("image").is_none());
        let status = &outputs["presentation.status"];
        for method in [
            "presentation.stage",
            "presentation.layers.apply",
            "presentation.tabs.apply",
            "presentation.play",
            "presentation.pause",
            "presentation.resume",
            "presentation.discard",
            "presentation.stop",
            "presentation.new",
        ] {
            assert_eq!(&outputs[method], status);
        }
        for field in [
            "campaignId",
            "presentationRevision",
            "status",
            "checkpointPaused",
            "elapsedMs",
            "liveSelection",
            "nextSelection",
            "live",
            "next",
        ] {
            assert_required(status, field);
        }
        for field in [
            "tabs",
            "liveLayers",
            "nextLayers",
            "liveHintRemainingMs",
            "nextHintRemainingMs",
        ] {
            assert!(!status["required"]
                .as_array()
                .unwrap()
                .contains(&json!(field)));
        }
        assert_eq!(status["properties"]["tabs"], json!({"$ref":"#/$defs/Tabs"}));
        for field in ["liveLayers", "nextLayers"] {
            assert_eq!(
                status["properties"][field],
                json!({"$ref":"#/$defs/LayerControls"})
            );
        }
        for field in ["liveHintRemainingMs", "nextHintRemainingMs"] {
            assert!(status["properties"][field]["type"]
                .as_array()
                .unwrap()
                .contains(&json!("null")));
        }
        let tabs = &status["$defs"]["Tabs"];
        assert_required(tabs, "activeTabId");
        assert!(tabs["properties"]["activeTabId"]["type"]
            .as_array()
            .unwrap()
            .contains(&json!("null")));
        let controls = &status["$defs"]["LayerControls"];
        assert_required(controls, "spotlightSelection");
        assert!(controls["properties"]["spotlightSelection"]["anyOf"]
            .as_array()
            .unwrap()
            .contains(&json!({"type":"null"})));
        let tab = &status["$defs"]["Tab"];
        assert!(!tab["required"]
            .as_array()
            .unwrap()
            .contains(&json!("viewport")));
        assert_eq!(
            tab["properties"]["viewport"],
            json!({"$ref":"#/$defs/Viewport"})
        );
        assert_eq!(
            status["properties"]["live"],
            json!({"$ref":"#/$defs/LayerOutput"})
        );
        assert_eq!(
            status["properties"]["next"],
            json!({"$ref":"#/$defs/LayerOutput"})
        );
        let live = &outputs["presentation.live"];
        assert!(live["anyOf"]
            .as_array()
            .unwrap()
            .contains(&json!({"type":"null"})));
        let composition = &live["$defs"]["PublicComposition"];
        assert_eq!(composition["additionalProperties"], false);
        for field in ["kind", "base", "spotlight", "presence", "hint"] {
            assert_required(composition, field);
        }
        for field in ["spotlight", "presence", "hint"] {
            assert!(composition["properties"][field]["anyOf"]
                .as_array()
                .unwrap()
                .contains(&json!({"type":"null"})));
        }
        assert!(!composition["required"]
            .as_array()
            .unwrap()
            .contains(&json!("viewport")));
        assert_eq!(
            composition["properties"]["viewport"],
            json!({"$ref":"#/$defs/Viewport"})
        );
        let spotlight = &live["$defs"]["PublicSpotlight"];
        let kinds = spotlight["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .map(|variant| {
                assert_eq!(variant["additionalProperties"], false);
                variant["properties"]["kind"]["const"].as_str().unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(
            kinds,
            ["image", "npc", "location", "faction", "item", "thread"]
        );
        let image = &spotlight["oneOf"][0]["properties"];
        assert_eq!(image.as_object().unwrap().len(), 4);
        for key in ["kind", "imageUrl", "width", "height"] {
            assert!(image.get(key).is_some());
        }
        let close = &outputs["campaign.close"];
        for field in ["revision", "dirty", "path", "campaign"] {
            assert_required(close, field);
        }
        assert_eq!(close["properties"]["path"]["type"], "null");
        assert_eq!(close["properties"]["campaign"]["type"], "null");
        let search = &outputs["record.search"];
        assert_required(search, "nextOffset");
        assert!(search["properties"]["nextOffset"]["type"]
            .as_array()
            .unwrap()
            .contains(&json!("null")));
        let recovery = &outputs["recovery.inspect"];
        assert_required(recovery, "source");
        assert_eq!(recovery, &outputs["recovery.checkpoint"]);
        assert_eq!(recovery, &outputs["recovery.autoCheckpoint"]);
        assert_required(&outputs["recovery.autoList"], "snapshots");
        assert_required(&outputs["recovery.autoList"], "warnings");
        let summary = &outputs["history.status"]["$defs"]["HistoryStatus"];
        for field in ["undoLabel", "redoLabel"] {
            assert_required(summary, field);
        }
        assert!(summary["properties"]["undoLabel"]["type"]
            .as_array()
            .unwrap()
            .contains(&json!("null")));
        assert_eq!(outputs["record.references"], outputs["record.backlinks"]);
        assert_eq!(outputs["record.lifecycle.get"], outputs["record.archive"]);
        assert_eq!(outputs["record.archive"], outputs["record.restore"]);
    }
}
