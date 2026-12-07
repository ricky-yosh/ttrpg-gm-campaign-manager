//! UI-local authoring drafts and window wiring. Campaign data, revisions,
//! validation, persistence and Presenter semantics remain in the CLI host.

use crate::command_palette as palette;
use crate::creature_catalog_view as creatures;
use crate::hint_animation::{Target as HintTarget, Visual as HintVisual};
use crate::host_reconciliation as reconciliation;
use crate::map_annotation_view as decorations;
use crate::map_pin_location_view as compound;
use crate::npc_identity_links::{self as identity, LinkField, NameDraft, OpenLink};
use crate::npc_private_reference::{
    PrivateReferenceDraft, ReferenceEvent, ReferenceInput, ReferenceScope,
};
use crate::rich_notes_view::ImageRequest;
use crate::{
    camera_checkpoint::{
        self, Accepted as CameraAccepted, Attempt as CameraAttempt, Queue as CameraQueue,
        Scope as CameraScope,
    },
    client::{
        CampaignOverview, CampaignState, Client, EditorRecord, NpcRecord, Playback,
        PresenterAction, PresenterStatus, PublicFrame, StageSelection,
    },
    faction_members_view as affiliations,
    file_picker::{self, FilePicker, Purpose},
    host_worker::{Event, Guard, SubmitError, Worker},
    inventory_editor::{InventoryEditor, InventorySubmission, PageScope as InventoryPageScope},
    item_editor::{ItemEditor, ItemSubmission},
    location_faction::{
        DossierEditor, DossierIndex, DossierKind, DossierSubmission, NpcSummary,
        PageScope as DossierPageScope,
    },
    map_authoring::{
        self, CanvasScope, CreateSubmission as MapCreateSubmission, MapCreateEditor, MapEditor,
        PlacementMode, PrepareTicket, PreparedImage, UpdateSubmission as MapUpdateSubmission,
    },
    map_canvas::{Camera, CanvasEvent, DisplayPhase, MapCanvas, Point, Scene},
    map_display_tools::{
        GestureScope as DisplayScope, MapDisplayTools, MeasureRequest as RulerRequest,
        MeasureResult as RulerResult, StrokeTicket, Submission as DisplaySubmission,
        Tool as DisplayTool,
    },
    maps::{
        self, ActiveMap, FogMode, FogRect, MapResponse, MapSummary, PublicMapRaster,
        VisibilityTarget,
    },
    player_view,
    presenter_controls::{
        LayerAction, LayerGuard, LayerRequest, SavedSource, SavedSourceCatalog, SpotlightSelection,
    },
    projector_policy::{
        Decision as OutputDecision, Monitor, MonitorId, Observation, Output, Placement, Policy,
        Startup, StartupAction, Ticket as OutputTicket,
    },
    public_card_editor::{
        self as cards, Action as CardAction, Editor as PublicCardEditor, Field as CardField,
        Guard as CardGuard, Inspection as CardInspection, Scope as CardScope,
        Submission as CardSubmission,
    },
    public_card_images::PublicCardImages,
    record_lifecycle_view::{
        ConnectionPage, DirectoryEvent, DirectoryIntent, LifecycleCommand, LifecycleDirectory,
        LifecycleEvent, LifecycleKind, LifecycleListQuery, LifecycleOperation,
        LifecyclePageResponse, LifecyclePanel, LifecycleRecordResponse, ReadOnlyRecord,
        RecordScope, RecordStatus, RecordTarget,
    },
    record_search_view::{
        SearchCommand, SearchContext, SearchEvent, SearchIntent, SearchPage, SearchPanel,
    },
    recovery_view::{
        self, RecoveryGuard, RecoverySummary, RecoveryView, Request as RecoveryRequest,
    },
    relationship_editor::{
        RelationshipChoice, RelationshipDraft, RelationshipEvent, RelationshipIndex,
        RelationshipScope, RelationshipSubmission,
    },
    rich_notes::RichNoteDocument,
    rich_notes_view::RichNotesEditor,
    scene_editor::{self, Editor as SceneEditor},
    session_editor::{CaptureSubmission, SessionEditor, SessionSubmission},
    session_places_view::{
        self as places, Accepted as AcceptedPlaces, Catalog as PlaceCatalog,
        Composer as PlaceComposer, ComposerEvent as PlaceEvent, ComposerGuard as PlaceGuard,
        FormInput as PlaceInput, PlacesInspection, Scope as PlaceScope,
        Submission as PlaceSubmission,
    },
    thread_editor::{ThreadEditor, ThreadLinkIndex, ThreadLinkTarget, ThreadSubmission},
    thread_origin_view::{OriginCatalog, OriginInspection, SessionChoice},
    workspace::{
        Action as WorkspaceAction, Destination, Disposition, Id, RecordKind, Sidebar, Tab,
        WorkspaceStatus,
    },
    workspace_sidebar as sidebar,
};
use crate::{note_image_authoring as note_media, note_image_rendering as note_raster};
use rune::{App, AppHandle, AppSpec, Pixels, TextEdit, Tx, Waker, WindowHandle, WindowSpec};
use rune_kit::shell::TabDragState;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap, HashSet},
    hash::{Hash, Hasher},
    ops::{Deref, DerefMut},
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Debug)]
pub enum PendingAction {
    New(String),
    Open(PathBuf),
    Close,
    Exit { quit: bool },
}

#[derive(Clone, Copy)]
pub enum Decision {
    Save,
    Discard,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewMode {
    Live,
    Next,
}

struct PlayerConnection {
    // The typed handle accepts only public-frame updates, never GM records.
    app: AppHandle<PlayerWindow>,
    window: WindowHandle,
    closed: Arc<AtomicBool>,
    ticket: OutputTicket,
    // Revoked immediately; queued UI updates must check this before filling pixels.
    valid: Arc<AtomicBool>,
    authorized: Arc<AtomicBool>,
    published: Arc<AtomicBool>,
    placement_lost: Arc<AtomicBool>,
    full_size_blank_drawn: Arc<AtomicBool>,
    drawn_hint_alpha: Arc<AtomicU32>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DisplayChoice {
    pub monitor: Monitor,
    name: String,
    primary: bool,
}
impl DisplayChoice {
    pub(crate) fn label(&self) -> String {
        format!(
            "{}{} · {}×{} · ({},{}) · {:.2}×",
            self.name,
            if self.primary { " (primary)" } else { "" },
            self.monitor.size.0,
            self.monitor.size.1,
            self.monitor.origin.0,
            self.monitor.origin.1,
            self.monitor.scale
        )
    }
}
struct ProjectorStart {
    ticket: OutputTicket,
    guard: Guard,
    startup: Startup,
}

#[derive(Clone)]
struct PendingResize {
    split_id: Id,
    ratio: f32,
    due: f64,
}

#[derive(Clone)]
struct PendingCamera {
    scope: CameraScope,
    camera: Camera,
}

#[derive(Default)]
pub struct PlayerWindow {
    pub frame: Option<PublicFrame>,
    pub map_image: Option<Pixels>,
    pub card_images: PublicCardImages,
    hint_visual: HintVisual,
    drawn_hint_alpha: Option<Arc<AtomicU32>>,
    closed: Option<Arc<AtomicBool>>,
    wake_gm: Option<Waker>,
    projector_target: Option<Monitor>,
    output_valid: Option<Arc<AtomicBool>>,
    output_authorized: Option<Arc<AtomicBool>>,
    output_published: Option<Arc<AtomicBool>>,
    placement_lost: Option<Arc<AtomicBool>>,
    full_size_blank_drawn: Option<Arc<AtomicBool>>,
}

impl PlayerWindow {
    pub(crate) fn hint_opacity(&self) -> f32 {
        self.hint_visual.opacity()
    }

    fn drawn_hint(&self) -> Option<f32> {
        self.drawn_hint_alpha.as_ref().and_then(|alpha| {
            let value = f32::from_bits(alpha.load(Ordering::Acquire));
            value.is_finite().then_some(value)
        })
    }

    fn adopt_projection(
        &mut self,
        frame: Option<PublicFrame>,
        raster: Option<Pixels>,
        images: PublicCardImages,
        hint: HintTarget,
    ) {
        let same_hint = match (&self.frame, &frame) {
            (Some(PublicFrame::Composition(old)), Some(PublicFrame::Composition(next))) => {
                old.hint.is_some() && old.hint == next.hint
            }
            _ => false,
        };
        let hint = if frame.as_ref().is_some_and(PublicFrame::has_hint) {
            hint
        } else {
            HintTarget::Absent
        };
        self.hint_visual
            .adopt(hint, same_hint, self.drawn_hint(), Instant::now());
        self.frame = frame;
        self.map_image = raster;
        self.card_images = images;
    }

    fn poll_hint(&mut self, _: f64, tx: &mut Tx) -> bool {
        // Both ordinary windowed and projector output are revoked before a
        // queued presentation callback can publish. Do not keep a stale
        // animation alive after revocation (even if its wake was queued).
        if self
            .output_valid
            .as_ref()
            .is_some_and(|v| !v.load(Ordering::Acquire))
            || self.projector_blank()
        {
            return false;
        }
        let (changed, wake) = self.hint_visual.poll(Instant::now());
        if let Some(delay) = wake {
            tx.wake_after(delay);
        }
        changed
    }

    fn record_drawn(rt: &rune::Runtime<Self>) {
        let state = &rt.state;
        if state
            .output_valid
            .as_ref()
            .is_some_and(|v| !v.load(Ordering::Acquire))
            || state.projector_blank()
        {
            return;
        }
        let Some(shared) = &state.drawn_hint_alpha else {
            return;
        };
        let alpha = rt
            .elements()
            .iter()
            .find(|el| !el.exiting && el.key.as_deref() == Some("public-hint"))
            .map_or(0., |el| el.opacity)
            .clamp(0., 1.);
        if shared.swap(alpha.to_bits(), Ordering::AcqRel) != alpha.to_bits()
            && let Some(wake) = &state.wake_gm
        {
            wake();
        }
    }

    pub(crate) fn projector_blank(&self) -> bool {
        self.projector_target.is_some()
            && (!self
                .output_valid
                .as_ref()
                .is_some_and(|v| v.load(Ordering::Acquire))
                || !self
                    .output_authorized
                    .as_ref()
                    .is_some_and(|v| v.load(Ordering::Acquire))
                || !self
                    .output_published
                    .as_ref()
                    .is_some_and(|v| v.load(Ordering::Acquire)))
    }
    fn clear(&mut self) {
        if let Some(valid) = &self.output_valid {
            valid.store(false, Ordering::Release);
        }
        if let Some(authorized) = &self.output_authorized {
            authorized.store(false, Ordering::Release);
        }
        if let Some(published) = &self.output_published {
            published.store(false, Ordering::Release);
        }
        self.frame = None;
        self.map_image = None;
        self.card_images = PublicCardImages::default();
        self.hint_visual = HintVisual::default();
        if let Some(alpha) = &self.drawn_hint_alpha {
            alpha.store(0f32.to_bits(), Ordering::Release);
        }
    }
    fn projector_placement(&mut self, placement: rune::WindowPlacement, tx: &mut Tx) -> bool {
        let Some(target) = &self.projector_target else {
            return false;
        };
        // Before authorization this is only an observation for the GM's
        // bounded startup handshake. Once visible, any settled mismatch
        // revokes queued updates locally before waking the GM.
        let authorized = self
            .output_authorized
            .as_ref()
            .is_some_and(|v| v.load(Ordering::Acquire));
        let matches = target.matches_placement(Placement {
            monitor: target.id,
            content_origin: placement.content_position,
            content_size: placement.content_size,
            full_screen: placement.full_screen,
            minimized: placement.minimized,
        }) && placement.display == Some((target.origin, target.size))
            && placement.scale == target.scale;
        if !matches && let Some(drawn) = &self.full_size_blank_drawn {
            drawn.store(false, Ordering::Release);
        }
        if authorized && !matches {
            if let Some(lost) = &self.placement_lost {
                lost.store(true, Ordering::Release);
            }
            self.clear();
            self.signal_close();
            tx.close_window();
            return true;
        }
        if let Some(wake) = &self.wake_gm {
            wake();
        }
        false
    }
    fn escape(&mut self, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
        if self.projector_target.is_some() && event.key == rune::Key::Escape {
            self.clear();
            self.signal_close();
            tx.close_window();
            return true;
        }
        false
    }
    fn signal_close(&self) {
        if let Some(closed) = &self.closed {
            closed.store(true, Ordering::Release);
        }
        if let Some(wake) = &self.wake_gm {
            wake();
        }
    }
}

#[derive(Clone, Default)]
struct PlayerProjection {
    frame: Option<PublicFrame>,
    raster: Option<PublicMapRaster>,
    images: PublicCardImages,
    hint: HintTarget,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum EditorTarget {
    Scene { id: String },
    Map { id: String },
    Npc { id: String },
    Session { id: String },
    Thread { id: String },
    Item { id: String },
    Dossier { kind: DossierKind, id: String },
    Inventory,
}
impl EditorTarget {
    fn is_archived(&self, campaign: &CampaignOverview) -> bool {
        match self {
            Self::Scene { id } => campaign.is_archived("scene", id),
            Self::Map { id } => campaign.is_archived("map", id),
            Self::Npc { id } => campaign.is_archived("npc", id),
            Self::Session { id } => campaign.is_archived("session", id),
            Self::Thread { id } => campaign.is_archived("thread", id),
            Self::Item { id } => campaign.is_archived("item", id),
            Self::Dossier { kind, id } => campaign.is_archived(
                match kind {
                    DossierKind::Location => "location",
                    DossierKind::Faction => "faction",
                },
                id,
            ),
            Self::Inventory => false,
        }
    }
    fn id(&self) -> Option<&str> {
        match self {
            Self::Scene { id }
            | Self::Map { id }
            | Self::Npc { id }
            | Self::Session { id }
            | Self::Thread { id }
            | Self::Item { id }
            | Self::Dossier { id, .. } => Some(id),
            Self::Inventory => None,
        }
    }
    fn from_destination(destination: &Destination) -> Option<Self> {
        match destination {
            Destination::Record {
                record_kind: RecordKind::Scene,
                record_id,
            } => Some(Self::Scene {
                id: record_id.clone(),
            }),
            Destination::Record {
                record_kind: RecordKind::Map,
                record_id,
            } => Some(Self::Map {
                id: record_id.clone(),
            }),
            Destination::Record {
                record_kind: RecordKind::Npc,
                record_id,
            } => Some(Self::Npc {
                id: record_id.clone(),
            }),
            Destination::Record {
                record_kind: RecordKind::Session,
                record_id,
            } => Some(Self::Session {
                id: record_id.clone(),
            }),
            Destination::Record {
                record_kind: RecordKind::Thread,
                record_id,
            } => Some(Self::Thread {
                id: record_id.clone(),
            }),

            Destination::Record {
                record_kind: RecordKind::Location,
                record_id,
            } => Some(Self::Dossier {
                kind: DossierKind::Location,
                id: record_id.clone(),
            }),
            Destination::Record {
                record_kind: RecordKind::Faction,
                record_id,
            } => Some(Self::Dossier {
                kind: DossierKind::Faction,
                id: record_id.clone(),
            }),
            Destination::Record {
                record_kind: RecordKind::Item,
                record_id,
            } => Some(Self::Item {
                id: record_id.clone(),
            }),
            Destination::Inventory {} => Some(Self::Inventory),
            _ => None,
        }
    }
}

fn relationship_target(target: &EditorTarget) -> Option<RecordTarget> {
    let kind = match target {
        EditorTarget::Npc { .. } => LifecycleKind::Npc,
        EditorTarget::Dossier {
            kind: DossierKind::Location,
            ..
        } => LifecycleKind::Location,
        EditorTarget::Session { .. } => LifecycleKind::Session,
        EditorTarget::Thread { .. } => LifecycleKind::Thread,
        _ => return None,
    };
    RecordTarget::new(kind, target.id()?).ok()
}

fn card_target(target: &EditorTarget) -> Option<cards::Target> {
    match target {
        EditorTarget::Item { id } => Some(cards::Target {
            kind: cards::Kind::Item,
            id: id.clone(),
        }),
        EditorTarget::Thread { id } => Some(cards::Target {
            kind: cards::Kind::Thread,
            id: id.clone(),
        }),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
struct AcceptedEditor {
    campaign_id: String,
    target: EditorTarget,
    revision: u64,
    record: serde_json::Value,
    item_fields: Option<serde_json::Value>,
    origin_inspection: Option<OriginInspection>,
    places_inspection: Option<PlacesInspection>,
    public_card_inspection: Option<CardInspection>,
}
#[derive(Clone, Debug)]
struct NpcSubmission {
    campaign_id: String,
    expected_revision: u64,
    original: NpcRecord,
    name: String,
    name_input: String,
    description: String,
    notes: serde_json::Value,
    presentation: serde_json::Value,
    owner_scope: ReferenceScope,
    reference_scope: Option<ReferenceScope>,
    epoch: u64,
}
impl NpcSubmission {
    fn original_record(&self) -> Result<serde_json::Value, String> {
        serde_json::to_value(&self.original).map_err(|e| e.to_string())
    }
    fn expected_record(&self) -> Result<serde_json::Value, String> {
        let mut record = self.original_record()?;
        record["name"] = serde_json::Value::String(self.name.clone());
        record["notes"] = self.notes.clone();
        record["presentation"] = self.presentation.clone();
        Ok(record)
    }
    fn matches_receipt(&self, revision: u64, record: &serde_json::Value) -> bool {
        let (Ok(original), Ok(expected)) = (self.original_record(), self.expected_record()) else {
            return false;
        };
        let expected_revision = if expected == original {
            Some(self.expected_revision)
        } else {
            self.expected_revision.checked_add(1)
        };
        expected_revision == Some(revision) && &expected == record
    }
    fn model_scope_matches(&self, model: &Model) -> bool {
        self.owner_scope.campaign_id == self.campaign_id
            && self.owner_scope.npc_id == self.original.id
            && self.owner_scope.revision == self.expected_revision
            && self.owner_scope.npc_epoch == self.epoch
            && self.owner_scope.package_path == model.active_path
            && model.workspace.as_ref().and_then(|w| {
                Some((
                    w.state.active_layout,
                    w.state.working.focused_pane,
                    w.focused_tab()?.id,
                ))
            }) == Some(self.owner_scope.mount)
            && self
                .reference_scope
                .as_ref()
                .is_none_or(|scope| scope == &self.owner_scope)
    }
}
fn blank_note_document() -> RichNoteDocument {
    RichNoteDocument::from_value(serde_json::json!([{"type":"p","children":[{"text":""}]}]))
        .expect("static blank notes")
}
#[derive(Clone, Debug)]
enum EditorSubmission {
    MapDisplay(Box<DisplaySubmission>),
    Map(Box<MapUpdateSubmission>),
    Npc(NpcSubmission),
    Session(SessionSubmission),
    Capture(CaptureSubmission),
    Places(Box<PlaceSubmission>),
    Thread(ThreadSubmission),
    Item(ItemSubmission),
    Dossier(DossierSubmission),
    Inventory(InventorySubmission),
}
impl EditorSubmission {
    fn campaign_id(&self) -> &str {
        match self {
            Self::MapDisplay(s) => &s.identity.campaign_id,
            Self::Map(s) => &s.identity.campaign_id,
            Self::Npc(s) => &s.campaign_id,
            Self::Session(s) => s.campaign_id(),
            Self::Capture(s) => s.campaign_id(),
            Self::Places(s) => &s.scope().campaign_id,
            Self::Thread(s) => &s.campaign_id,
            Self::Item(s) => s.campaign_id(),
            Self::Dossier(s) => &s.campaign_id,
            Self::Inventory(s) => &s.campaign_id,
        }
    }
    fn revision(&self) -> u64 {
        match self {
            Self::MapDisplay(s) => s.identity.revision,
            Self::Map(s) => s.identity.expected_revision,
            Self::Npc(s) => s.expected_revision,
            Self::Session(s) => s.expected_revision(),
            Self::Capture(s) => s.expected_revision(),
            Self::Places(s) => s.scope().revision,
            Self::Thread(s) => s.expected_revision,
            Self::Item(s) => s.expected_revision(),
            Self::Dossier(s) => s.expected_revision,
            Self::Inventory(s) => s.expected_revision,
        }
    }
    fn target(&self) -> Result<EditorTarget, String> {
        Ok(match self {
            Self::MapDisplay(s) => EditorTarget::Map {
                id: s.identity.map_id.clone(),
            },
            Self::Map(s) => EditorTarget::Map {
                id: s.identity.map_id.clone(),
            },
            Self::Npc(s) => EditorTarget::Npc {
                id: s.original.id.clone(),
            },
            Self::Session(s) => EditorTarget::Session {
                id: s
                    .session()
                    .get("id")
                    .and_then(serde_json::Value::as_str)
                    .ok_or("Missing session identity.")?
                    .to_owned(),
            },
            Self::Capture(s) => EditorTarget::Session {
                id: s.session_id().into(),
            },
            Self::Places(s) => EditorTarget::Session {
                id: s.scope().session_id.clone(),
            },
            Self::Thread(s) => EditorTarget::Thread {
                id: s
                    .thread
                    .get("id")
                    .and_then(serde_json::Value::as_str)
                    .ok_or("Missing thread identity.")?
                    .to_owned(),
            },
            Self::Item(s) => EditorTarget::Item {
                id: s.item()["id"]
                    .as_str()
                    .ok_or("Missing item identity.")?
                    .into(),
            },
            Self::Dossier(s) => EditorTarget::Dossier {
                kind: s.kind,
                id: s
                    .record
                    .get("id")
                    .and_then(serde_json::Value::as_str)
                    .ok_or("Missing dossier identity.")?
                    .to_owned(),
            },
            Self::Inventory(_) => EditorTarget::Inventory,
        })
    }
    fn matches_ack(&self, response: &AcceptedEditor) -> bool {
        if let Self::Npc(s) = self {
            return self.campaign_id() == response.campaign_id
                && self.target().is_ok_and(|t| t == response.target)
                && response.item_fields.is_none()
                && response.origin_inspection.is_none()
                && response.places_inspection.is_none()
                && response.public_card_inspection.is_none()
                && s.matches_receipt(response.revision, &response.record);
        }
        if let Self::MapDisplay(s) = self {
            return self.target().is_ok_and(|t| t == response.target)
                && response.item_fields.is_none()
                && s.matches_ack(&response.campaign_id, response.revision, &response.record);
        }
        if let Self::Map(s) = self {
            return self.target().is_ok_and(|t| t == response.target)
                && response.item_fields.is_none()
                && s.matches_ack(&response.campaign_id, response.revision, &response.record);
        }
        if let Self::Places(s) = self {
            return self.target().is_ok_and(|t| t == response.target)
                && response.item_fields.is_none()
                && response.origin_inspection.is_none()
                && s.matches_ack(&response.campaign_id, response.revision, &response.record);
        }
        if let Self::Session(s) = self {
            return self.target().is_ok_and(|t| t == response.target)
                && response.item_fields.is_none()
                && response.origin_inspection.is_none()
                && s.matches_ack(&response.campaign_id, response.revision, &response.record);
        }
        if let Self::Capture(s) = self {
            return self.target().is_ok_and(|t| t == response.target)
                && response.item_fields.is_none()
                && response.origin_inspection.is_none()
                && s.matches_ack(&response.campaign_id, response.revision, &response.record);
        }
        if let Self::Thread(s) = self {
            return self.target().is_ok_and(|t| t == response.target)
                && response.item_fields.is_none()
                && response.origin_inspection.is_none()
                && s.matches_ack(&response.campaign_id, response.revision, &response.record);
        }
        if let Self::Dossier(s) = self {
            return self.campaign_id() == response.campaign_id
                && self.target().is_ok_and(|t| t == response.target)
                && response.item_fields.is_none()
                && s.matches_receipt(response.revision, &response.record);
        }
        if let Self::Inventory(s) = self {
            return self.campaign_id() == response.campaign_id
                && response.target == EditorTarget::Inventory
                && response.item_fields.is_none()
                && response.origin_inspection.is_none()
                && response.places_inspection.is_none()
                && response.public_card_inspection.is_none()
                && s.matches_receipt(response.revision, &response.record);
        }
        let mut expected = match self {
            Self::Map(_) | Self::MapDisplay(_) => unreachable!(),
            Self::Npc(_) => unreachable!(),
            Self::Session(s) => s.session().clone(),
            Self::Thread(_) | Self::Capture(_) | Self::Places(_) => unreachable!(),
            Self::Item(s) => s.item().clone(),
            Self::Dossier(s) => s.record.clone(),
            Self::Inventory(s) => s.inventory.clone(),
        };
        let trim = |value: &mut serde_json::Value, key: &str| {
            if let Some(text) = value.get(key).and_then(serde_json::Value::as_str) {
                value[key] = serde_json::Value::String(text.trim().into());
            }
        };
        match self {
            Self::Map(_) | Self::MapDisplay(_) => unreachable!(),
            Self::Npc(_) => unreachable!(),
            Self::Dossier(_) | Self::Item(_) => trim(&mut expected, "name"),
            Self::Thread(_) | Self::Capture(_) | Self::Places(_) => unreachable!(),
            Self::Session(_) => {
                trim(&mut expected, "title");
                trim(&mut expected, "date");
                if let Some(beats) = expected["beats"].as_array_mut() {
                    for beat in beats {
                        trim(beat, "title");
                    }
                }
            }

            Self::Inventory(_) => {
                if let Some(entries) = expected["entries"].as_array_mut() {
                    for entry in entries {
                        trim(entry, "name");
                        trim(entry, "note");
                    }
                }
            }
        }
        self.campaign_id() == response.campaign_id
            && self.target().is_ok_and(|target| target == response.target)
            && (self.revision()..=self.revision().saturating_add(1)).contains(&response.revision)
            && expected == response.record
            && match self {
                Self::Item(s) => s.matches_fields(response.revision, response.item_fields.as_ref()),
                _ => response.item_fields.is_none(),
            }
    }
}
struct EditorAck {
    submission: EditorSubmission,
    accepted: AcceptedEditor,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct CatalogScope {
    pub campaign_id: String,
    pub layout_id: Id,
    pub pane_id: Id,
    pub tab_id: Id,
}
impl CatalogScope {
    fn tab<'a>(&self, model: &'a Model) -> Option<&'a Tab> {
        let w = model.workspace.as_ref()?;
        if w.campaign_id != self.campaign_id || w.state.active_layout != self.layout_id {
            return None;
        }
        w.state.working.tree.active_tab(self.pane_id).filter(|t| {
            t.id == self.tab_id
                && matches!(
                    t.destination,
                    Destination::Directory {
                        directory: crate::workspace::DirectoryKind::Items
                    }
                )
        })
    }
}
#[derive(Clone, Debug)]
struct CatalogScroll {
    scope: CatalogScope,
    x: f64,
    y: f64,
    due: Instant,
}

/// Exact identity of a mounted, ordinary GM directory or record editor.
/// Separate from specialized sub-editors, the catalog and map camera gestures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DirectoryScrollScope {
    host_generation: u64,
    mode_generation: u64,
    mount_epoch: u64,
    pane_epoch: u64,
    focused: bool,
    campaign_id: String,
    path: Option<PathBuf>,
    campaign_revision: u64,
    workspace_revision: u64,
    layout_id: Id,
    pane_id: Id,
    tab_id: Id,
    destination: Destination,
}
impl DirectoryScrollScope {
    fn status_tab<'a>(&self, w: &'a WorkspaceStatus) -> Option<&'a Tab> {
        if w.campaign_id != self.campaign_id
            || w.workspace_revision != self.workspace_revision
            || w.state.active_layout != self.layout_id
            || (w.state.working.focused_pane == self.pane_id) != self.focused
        {
            return None;
        }
        w.state
            .working
            .tree
            .active_tab(self.pane_id)
            .filter(|t| t.id == self.tab_id && t.destination == self.destination)
    }
    fn tab<'a>(&self, model: &'a Model) -> Option<&'a Tab> {
        if model.active_path != self.path || model.revision != self.campaign_revision {
            return None;
        }
        self.status_tab(model.workspace.as_ref()?)
    }
}
#[derive(Clone, Debug)]
struct DirectoryScroll {
    scope: DirectoryScrollScope,
    x: f64,
    y: f64,
    due: Instant,
}

impl DirectoryScroll {
    fn apply(&self, prior: &WorkspaceStatus, host: &mut Client) -> Result<WorkspaceStatus, String> {
        let tab = self
            .scope
            .status_tab(prior)
            .ok_or("Directory scroll tab changed.")?;
        let mut position = tab.position.clone();
        if (position.scroll_x - self.x).abs() < 0.5 && (position.scroll_y - self.y).abs() < 0.5 {
            return Ok(prior.clone());
        }
        position.scroll_x = self.x;
        position.scroll_y = self.y;
        // Verify the complete raw authoritative transition, including
        // private history and closed visits, and the saved named arrangement.
        // The core refreshes all visits for this semantic destination but must
        // not create a visit, alter historyIndex, or modify saved layouts.
        let before: serde_json::Value = host.call("workspace.status", serde_json::json!({}))?;
        let current: WorkspaceStatus = serde_json::from_value(before.clone())
            .map_err(|_| "Unsupported directory scroll baseline.")?;
        if current.campaign_id != prior.campaign_id
            || current.workspace_revision != prior.workspace_revision
            || current.state.active_layout != prior.state.active_layout
            || current.state.working.focused_pane != prior.state.working.focused_pane
            || !crate::camera_checkpoint::same_tree(
                &prior.state.working.tree,
                &current.state.working.tree,
                tab.id,
                &tab.position,
            )
        {
            return Err("Directory scroll baseline changed; no mutation sent.".into());
        }
        let mut expected = before;
        expected["workspaceRevision"] = serde_json::json!(
            prior
                .workspace_revision
                .checked_add(1)
                .ok_or("Workspace revision overflow.")?
        );
        expected["persisted"] = serde_json::json!(self.scope.path.is_some());
        let encoded = serde_json::to_value(&position).map_err(|_| "Invalid directory position.")?;
        let state = expected["state"]
            .as_object_mut()
            .ok_or("Missing workspace state.")?;
        let working = state
            .get_mut("working")
            .ok_or("Missing working arrangement.")?;
        fn tab_in_tree(
            tree: &mut serde_json::Value,
            pane: Id,
            tab: Id,
        ) -> Option<&mut serde_json::Value> {
            if tree["kind"] == "pane" {
                if tree["id"].as_u64() != Some(u64::from(pane)) {
                    return None;
                }
                return tree["tabs"]
                    .as_array_mut()?
                    .iter_mut()
                    .find(|t| t["id"].as_u64() == Some(u64::from(tab)));
            }
            let side = if tree["first"].is_object() && contains_pane(&tree["first"], pane) {
                "first"
            } else {
                "second"
            };
            tab_in_tree(tree.get_mut(side)?, pane, tab)
        }
        fn contains_pane(tree: &serde_json::Value, pane: Id) -> bool {
            if tree["kind"] == "pane" {
                return tree["id"].as_u64() == Some(u64::from(pane));
            }
            tree["first"].is_object() && contains_pane(&tree["first"], pane)
                || tree["second"].is_object() && contains_pane(&tree["second"], pane)
        }
        let raw_tab = tab_in_tree(&mut working["tree"], self.scope.pane_id, tab.id)
            .ok_or("Directory tab absent from authoritative status.")?;
        raw_tab["position"] = encoded;
        let raw_tab = raw_tab.clone();
        let destination = raw_tab["destination"].clone();
        for key in ["history", "recentlyClosed"] {
            for visit in state
                .get_mut(key)
                .and_then(serde_json::Value::as_array_mut)
                .ok_or("Missing workspace visit history.")?
            {
                if visit["layoutId"].as_u64() == Some(u64::from(self.scope.layout_id))
                    && visit["tab"]["destination"] == destination
                {
                    visit["paneId"] = serde_json::json!(self.scope.pane_id);
                    visit["tab"] = raw_tab.clone();
                }
            }
        }
        let saved = state
            .get("layouts")
            .and_then(serde_json::Value::as_array)
            .and_then(|ls| {
                ls.iter()
                    .find(|l| l["id"].as_u64() == Some(u64::from(self.scope.layout_id)))
            })
            .and_then(|l| l.get("saved"))
            .ok_or("Missing saved arrangement.")?;
        expected["layoutDirty"] = serde_json::json!(state.get("working") != Some(saved));
        let ack = host.workspace_apply_raw(
            prior,
            WorkspaceAction::SetPosition {
                tab_id: tab.id,
                position,
            },
        )?;
        if ack != expected {
            host.require_reconcile("workspace.apply directory scroll checkpoint");
            return Err("Unexpected directory scroll acknowledgement; refresh explicitly.".into());
        }
        let result = (|| {
            let fresh: serde_json::Value = host.call("workspace.status", serde_json::json!({}))?;
            if fresh != ack {
                return Err("Directory scroll readback mismatch; refresh explicitly.".into());
            }
            serde_json::from_value(fresh).map_err(|_| "Unsupported directory scroll result.".into())
        })();
        if result.is_err() {
            host.require_reconcile("workspace.apply directory scroll readback");
        }
        result
    }
}

#[derive(Clone, Debug)]
enum FactionAck {
    Members(affiliations::MemberRequest, affiliations::MemberPage),
    Npc(affiliations::LoadNpc, serde_json::Value),
    Mutation(Box<affiliations::Mutation>, serde_json::Value, bool),
}
fn faction_target(target: &EditorTarget) -> Option<(affiliations::Kind, &str)> {
    match target {
        EditorTarget::Npc { id } => Some((affiliations::Kind::Npc, id)),
        EditorTarget::Dossier {
            kind: DossierKind::Faction,
            id,
        } => Some((affiliations::Kind::Faction, id)),
        _ => None,
    }
}
use crate::{
    artwork_editor as artwork, party_knowledge_view as knowledge,
    player_link_editor as player_links,
};

fn artwork_kind(target: &EditorTarget) -> Option<artwork::Kind> {
    Some(match target {
        EditorTarget::Npc { .. } => artwork::Kind::Npc,
        EditorTarget::Dossier {
            kind: DossierKind::Location,
            ..
        } => artwork::Kind::Location,
        EditorTarget::Dossier {
            kind: DossierKind::Faction,
            ..
        } => artwork::Kind::Faction,
        EditorTarget::Item { .. } => artwork::Kind::Item,
        _ => return None,
    })
}
fn player_link_owner(target: &EditorTarget) -> Option<player_links::Owner> {
    match target {
        EditorTarget::Dossier {
            kind: DossierKind::Faction,
            id,
        } => Some(player_links::Owner {
            kind: player_links::OwnerKind::Faction,
            id: id.clone(),
        }),
        EditorTarget::Dossier {
            kind: DossierKind::Location,
            id,
        } => Some(player_links::Owner {
            kind: player_links::OwnerKind::Location,
            id: id.clone(),
        }),
        _ => None,
    }
}
fn knowledge_target(target: &EditorTarget) -> Option<knowledge::Target> {
    Some(knowledge::Target {
        id: target.id()?.into(),
        kind: match artwork_kind(target)? {
            artwork::Kind::Npc => knowledge::Kind::Npc,
            artwork::Kind::Location => knowledge::Kind::Location,
            artwork::Kind::Faction => knowledge::Kind::Faction,
            _ => return None,
        },
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct CreatureMount {
    path: Option<PathBuf>,
    campaign_id: String,
    layout: Id,
    tab: Id,
    map_id: Option<String>,
    map_mount_epoch: Option<u64>,
}
struct DecorationAck {
    submission: decorations::Submission,
    ack: decorations::Ack,
    map: decorations::MapReply,
    get: Option<decorations::GetReply>,
}
struct CompoundAck {
    submission: compound::Submission,
    ack: compound::Ack,
    map: compound::MapReply,
    location: compound::LocationReply,
}
use crate::{presenter_navigation as nav, shell_shortcuts as shell, workspace_docking as docking};

pub struct Model {
    host: Option<Client>,
    host_baseline_ack: Option<reconciliation::Baseline>,
    pub campaign: Option<CampaignOverview>,
    pub revision: u64,
    pub campaign_dirty: bool,
    // Worker model carries accepted record DTOs and a dirty flag only; the
    // Rune editors and TextEdit controls remain on State.
    external_draft_dirty: bool,
    editor_record: Option<AcceptedEditor>,
    pub item_catalog: Option<crate::client::ItemCatalog>,
    creature_loaded: Option<(CreatureMount, creatures::Registry)>,
    creature_ack: Option<(creatures::CreatureSubmission, creatures::CreatureAck)>,
    marker_loaded: Option<(CreatureMount, creatures::Registry, creatures::AcceptedMap)>,
    marker_ack: Option<(creatures::MarkerSubmission, creatures::MarkerAck)>,
    decorations_loaded: Option<(CreatureMount, decorations::AcceptedMap)>,
    decorations_preview: Option<(decorations::PreviewTicket, decorations::PreviewReply)>,
    decorations_ack: Option<Box<DecorationAck>>,
    compound_loaded: Option<(CreatureMount, compound::AcceptedMap)>,
    compound_ack: Option<Box<CompoundAck>>,
    pub(crate) lifecycle_panel: Option<LifecyclePanel>,
    pub(crate) archive_directory: Option<LifecycleDirectory>,
    pub(crate) read_only_record: Option<ReadOnlyRecord>,
    comparison_result: Option<crate::visible_records::Cache>,
    pub(crate) scene_directory: Option<scene_editor::Directory>,
    scene_verified: Option<scene_editor::Accepted>,
    scene_ack: Option<scene_editor::VerifiedAck>,
    saved_scene_sources: Option<(String, Vec<crate::client::SceneRegistryEntry>)>,
    saved_map_sources: Option<(String, Vec<(String, String)>)>,
    search_ack: Option<(SearchCommand, SearchPage)>,
    palette_ack: Option<(palette::Query, SearchPage)>,
    recovery_ack: Option<(RecoveryRequest, PathBuf, RecoverySummary)>,
    artwork_ack: Option<artwork::Ack>,
    artwork_prepared: Option<(artwork::PrepareTicket, Result<artwork::Prepared, String>)>,
    note_media_result: Option<NoteMediaResult>,
    image_job_reply: Option<Result<crate::image_jobs::Reply, crate::image_jobs::Failure>>,
    knowledge_snapshot: Option<knowledge::Snapshot>,
    player_link_snapshot: Option<player_links::Snapshot>,
    card_ack: Option<(CardSubmission, CardInspection, bool)>,
    faction_ack: Option<FactionAck>,
    relationship_ack: Option<(RelationshipSubmission, bool)>,
    editor_ack: Option<EditorAck>,
    map_measure_ack: Option<(RulerRequest, RulerResult)>,
    map_created: Option<(MapCreateSubmission, u64, serde_json::Value)>,
    editor_discarded: bool,
    pub active_path: Option<PathBuf>,
    pub selected: Option<NpcRecord>,
    pub description: TextEdit,
    pub campaign_name: TextEdit,
    pub open_path: TextEdit,
    pub save_path: TextEdit,
    pub npc_name: TextEdit,
    pub presenter: Option<PresenterStatus>,
    presenter_navigation: Option<nav::Snapshot>,
    pub preview_mode: PreviewMode,
    pub presenter_live_map: Option<PublicMapRaster>,
    pub presenter_next_map: Option<PublicMapRaster>,
    pub presenter_live_images: PublicCardImages,
    pub presenter_next_images: PublicCardImages,
    saved_sources: Option<SavedSourceCatalog>,
    hint_deadline: Option<Instant>,
    heartbeat_ack: Option<crate::presenter_heartbeat::Ack>,
    camera_ack: Option<WorkspaceStatus>,
    pub workspace: Option<WorkspaceStatus>,
    presenter_sidebar_support: Option<bool>,
    pub layout_name: TextEdit,
    pub pending_workspace: Option<WorkspaceAction>,
    pending_resize: Option<PendingResize>,
    pending_camera: Option<PendingCamera>,
    pub map_directory: Vec<MapSummary>,
    pub active_map: Option<ActiveMap>,
    workspace_clock: f64,
    pub status: String,
    pub pending: Option<PendingAction>,
    player: Option<PlayerProjection>,
    raise_player: bool,
    exit_ready: Option<bool>,
}

impl Model {
    fn empty() -> Self {
        Self {
            host: None,
            host_baseline_ack: None,
            campaign: None,
            revision: 0,
            campaign_dirty: false,
            external_draft_dirty: false,
            editor_record: None,
            item_catalog: None,
            creature_loaded: None,
            creature_ack: None,
            marker_loaded: None,
            marker_ack: None,
            decorations_loaded: None,
            decorations_preview: None,
            decorations_ack: None,
            compound_loaded: None,
            compound_ack: None,
            lifecycle_panel: None,
            archive_directory: None,
            read_only_record: None,
            comparison_result: None,
            scene_directory: None,
            scene_verified: None,
            scene_ack: None,
            saved_scene_sources: None,
            saved_map_sources: None,
            search_ack: None,
            palette_ack: None,
            recovery_ack: None,
            artwork_ack: None,
            artwork_prepared: None,
            note_media_result: None,
            image_job_reply: None,
            knowledge_snapshot: None,
            player_link_snapshot: None,
            card_ack: None,
            faction_ack: None,
            relationship_ack: None,
            editor_ack: None,
            map_measure_ack: None,
            map_created: None,
            editor_discarded: false,
            active_path: None,
            selected: None,
            description: TextEdit::new(""),
            campaign_name: TextEdit::new("Untitled campaign"),
            open_path: TextEdit::new(""),
            save_path: TextEdit::new(""),
            npc_name: TextEdit::new(""),
            presenter: None,
            presenter_navigation: None,
            preview_mode: PreviewMode::Live,
            presenter_live_map: None,
            presenter_next_map: None,
            presenter_live_images: PublicCardImages::default(),
            presenter_next_images: PublicCardImages::default(),
            saved_sources: None,
            hint_deadline: None,
            heartbeat_ack: None,
            camera_ack: None,
            workspace: None,
            presenter_sidebar_support: None,
            layout_name: TextEdit::new(""),
            pending_workspace: None,
            pending_resize: None,
            pending_camera: None,
            map_directory: Vec::new(),
            active_map: None,
            workspace_clock: 0.0,
            status: "Connecting to campaign host…".into(),
            pending: None,
            player: None,
            raise_player: false,
            exit_ready: None,
        }
    }

    fn snapshot(&self) -> Self {
        Self {
            host: None,
            host_baseline_ack: None,
            campaign: self.campaign.clone(),
            revision: self.revision,
            campaign_dirty: self.campaign_dirty,
            external_draft_dirty: self.external_draft_dirty,
            editor_record: self.editor_record.clone(),
            item_catalog: self.item_catalog.clone(),
            creature_loaded: self.creature_loaded.clone(),
            creature_ack: None,
            marker_loaded: self.marker_loaded.clone(),
            marker_ack: None,
            decorations_loaded: self.decorations_loaded.clone(),
            decorations_preview: None,
            decorations_ack: None,
            compound_loaded: self.compound_loaded.clone(),
            compound_ack: None,
            lifecycle_panel: self.lifecycle_panel.clone(),
            archive_directory: self.archive_directory.clone(),
            read_only_record: self.read_only_record.clone(),
            comparison_result: None,
            scene_directory: self.scene_directory.clone(),
            scene_verified: self.scene_verified.clone(),
            scene_ack: None,
            saved_scene_sources: self.saved_scene_sources.clone(),
            saved_map_sources: self.saved_map_sources.clone(),
            search_ack: None,
            palette_ack: None,
            recovery_ack: None,
            artwork_ack: None,
            artwork_prepared: None,
            note_media_result: None,
            image_job_reply: None,
            knowledge_snapshot: self.knowledge_snapshot.clone(),
            player_link_snapshot: self.player_link_snapshot.clone(),
            card_ack: None,
            faction_ack: None,
            relationship_ack: None,
            editor_ack: None,
            map_measure_ack: None,
            map_created: None,
            editor_discarded: false,
            active_path: self.active_path.clone(),
            selected: self.selected.clone(),
            description: self.description.clone(),
            campaign_name: self.campaign_name.clone(),
            open_path: self.open_path.clone(),
            save_path: self.save_path.clone(),
            npc_name: self.npc_name.clone(),
            presenter: self.presenter.clone(),
            presenter_navigation: self.presenter_navigation.clone(),
            preview_mode: self.preview_mode,
            presenter_live_map: self.presenter_live_map.clone(),
            presenter_next_map: self.presenter_next_map.clone(),
            presenter_live_images: self.presenter_live_images.clone(),
            presenter_next_images: self.presenter_next_images.clone(),
            saved_sources: self.saved_sources.clone(),
            hint_deadline: self.hint_deadline,
            heartbeat_ack: None,
            camera_ack: None,
            workspace: self.workspace.clone(),
            presenter_sidebar_support: self.presenter_sidebar_support,
            layout_name: self.layout_name.clone(),
            pending_workspace: self.pending_workspace.clone(),
            pending_resize: self.pending_resize.clone(),
            pending_camera: self.pending_camera.clone(),
            map_directory: self.map_directory.clone(),
            active_map: self.active_map.clone(),
            workspace_clock: self.workspace_clock,
            status: self.status.clone(),
            pending: self.pending.clone(),
            player: self.player.clone(),
            raise_player: false,
            exit_ready: None,
        }
    }

    #[cfg(test)]
    fn connect() -> Self {
        let mut state = Self::empty();
        state.report(|state| {
            let mut host = Client::start()?;
            let snapshot = host.inspect()?;
            state.host = Some(host);
            state.accept_snapshot(snapshot, true);
            state.status = "Ready. Create or open a campaign.".into();
            Ok(())
        });
        state
    }

    fn host(&mut self) -> Result<&mut Client, String> {
        self.host.as_mut().ok_or("Host unavailable.".into())
    }

    fn npc_draft_dirty(&self) -> bool {
        self.selected.as_ref().is_some_and(|record| {
            record.public_description() != self.description.text.as_str()
                || self.description.is_composing()
        })
    }

    pub(crate) fn map_label_dirty(&self) -> bool {
        self.active_map.as_ref().is_some_and(ActiveMap::label_dirty)
    }

    pub fn draft_dirty(&self) -> bool {
        self.external_draft_dirty || self.npc_draft_dirty()
    }

    pub fn dirty(&self) -> bool {
        self.campaign_dirty || self.draft_dirty()
    }

    pub fn active(&self) -> bool {
        self.presenter
            .as_ref()
            .is_some_and(|status| status.status != Playback::Stopped)
    }

    pub fn report(&mut self, action: impl FnOnce(&mut Self) -> Result<(), String>) {
        if let Err(error) = action(self) {
            self.status = error;
        }
    }

    fn accept_snapshot(&mut self, snapshot: CampaignState, reset_selection: bool) {
        let same_campaign =
            self.campaign.as_ref().map(|c| &c.id) == snapshot.campaign.as_ref().map(|c| &c.id);
        if !same_campaign || reset_selection || self.revision != snapshot.revision {
            self.item_catalog = None;
            self.creature_loaded = None;
            self.marker_loaded = None;
            self.compound_loaded = None;
            self.decorations_loaded = None;
            self.scene_directory = None;
        }
        if !same_campaign || reset_selection {
            self.saved_sources = None;
            self.saved_scene_sources = None;
            self.saved_map_sources = None;
            self.scene_verified = None;
        }
        if !snapshot.dirty
            && snapshot.path.is_some()
            && let Some(campaign) = snapshot.campaign.as_ref()
        {
            let mut entries = Vec::new();
            for npc in &campaign.npcs {
                if !campaign.is_archived("npc", &npc.id)
                    && let Ok(source) = SavedSource::new(
                        SpotlightSelection::Npc {
                            npc_id: npc.id.clone(),
                        },
                        &npc.name,
                    )
                {
                    entries.push(source);
                }
            }
            for location in &campaign.locations {
                if !campaign.is_archived("location", &location.id)
                    && let Ok(source) = SavedSource::new(
                        SpotlightSelection::Location {
                            location_id: location.id.clone(),
                        },
                        &location.name,
                    )
                {
                    entries.push(source);
                }
            }
            for faction in &campaign.factions {
                if !campaign.is_archived("faction", &faction.id)
                    && let Ok(source) = SavedSource::new(
                        SpotlightSelection::Faction {
                            faction_id: faction.id.clone(),
                        },
                        &faction.name,
                    )
                {
                    entries.push(source);
                }
            }
            for item in &campaign.items {
                if let Some(title) = cards::saved_title(
                    item.public_card.as_ref(),
                    campaign.is_archived("item", &item.id),
                ) && let Ok(source) = SavedSource::new(
                    SpotlightSelection::Item {
                        item_id: item.id.clone(),
                    },
                    title,
                ) {
                    entries.push(source);
                }
            }
            for thread in &campaign.threads {
                if let Some(title) = cards::saved_title(
                    thread.public_card.as_ref(),
                    campaign.is_archived("thread", &thread.id),
                ) && let Ok(source) = SavedSource::new(
                    SpotlightSelection::Thread {
                        thread_id: thread.id.clone(),
                    },
                    title,
                ) {
                    entries.push(source);
                }
            }
            self.saved_sources =
                SavedSourceCatalog::from_acknowledged_snapshot(&campaign.id, true, false, entries);
            self.saved_map_sources = Some((
                campaign.id.clone(),
                campaign
                    .maps
                    .iter()
                    .filter(|m| !campaign.is_archived("map", &m.id))
                    .map(|m| (m.id.clone(), m.name.clone()))
                    .collect(),
            ));
            self.saved_scene_sources = Some((
                campaign.id.clone(),
                campaign
                    .scenes
                    .iter()
                    .filter(|s| !campaign.is_archived("scene", &s.id))
                    .cloned()
                    .collect(),
            ));
        }
        self.revision = snapshot.revision;
        self.campaign_dirty = snapshot.dirty;
        self.active_path = snapshot.path;
        self.campaign = snapshot.campaign;
        if let Some(path) = &self.active_path {
            self.save_path = TextEdit::new(path.to_string_lossy().into_owned());
        } else if reset_selection {
            self.save_path = TextEdit::new("");
        }
        if reset_selection {
            self.player_link_snapshot = None;
            self.external_draft_dirty = false;
            self.editor_record = None;
            self.lifecycle_panel = None;
            self.archive_directory = None;
            self.read_only_record = None;
            self.selected = None;
            self.description = TextEdit::new("");
            self.npc_name = TextEdit::new("");
            self.presenter = None;
            self.preview_mode = PreviewMode::Live;
            self.presenter_live_map = None;
            self.presenter_next_map = None;
            self.presenter_live_images = PublicCardImages::default();
            self.presenter_next_images = PublicCardImages::default();
            self.hint_deadline = None;
            self.workspace = None;
            self.pending_workspace = None;
            self.pending_resize = None;
            self.pending_camera = None;
            self.map_directory.clear();
            self.active_map = None;
            self.layout_name = TextEdit::new("");
        }
    }

    pub fn request_close_campaign(&mut self) -> Result<(), String> {
        if self.campaign.is_none() {
            return Err("No campaign is active.".into());
        }
        if self.active() {
            return Err("Stop the presentation before closing the campaign.".into());
        }
        self.request_switch(PendingAction::Close)
    }
    pub fn request_new(&mut self) -> Result<(), String> {
        self.request_switch(PendingAction::New(self.campaign_name.text.clone()))
    }

    pub fn request_open(&mut self) -> Result<(), String> {
        let path = self.open_path.text.as_str();
        if path.trim().is_empty() {
            return Err("Enter the campaign package folder to open.".into());
        }
        self.request_switch(PendingAction::Open(PathBuf::from(path)))
    }

    fn request_switch(&mut self, action: PendingAction) -> Result<(), String> {
        self.flush_workspace_resize()?;
        self.flush_map_camera()?;
        if self.active() {
            return Err("Stop the presentation before switching campaigns.".into());
        }
        if self.dirty() {
            self.pending = Some(action);
            self.status = "Unsaved changes: save, discard explicitly, or cancel.".into();
            return Ok(());
        }
        self.perform_switch(&action, false)
    }

    fn perform_switch(&mut self, action: &PendingAction, discard: bool) -> Result<(), String> {
        self.flush_workspace_resize()?;
        self.flush_map_camera()?;
        let revision = self.revision;
        // Do not clear local drafts or replace the UI on a rejected switch.
        let snapshot = match action {
            PendingAction::New(name) => self.host()?.new_campaign(name, revision, discard)?,
            PendingAction::Open(path) => {
                file_picker::validate_literal(Purpose::OpenCampaign, path, None)?;
                self.host()?.open_campaign(path, revision, discard)?
            }
            PendingAction::Close => self.host()?.close_campaign(revision, discard)?,
            PendingAction::Exit { .. } => return Err("Invalid campaign switch.".into()),
        };
        self.close_player();
        self.accept_snapshot(snapshot, true);
        self.editor_discarded = discard;
        self.pending = None;
        self.status = match action {
            PendingAction::New(_) => "New campaign created. Save it to a new package folder.",
            PendingAction::Open(_) => "Campaign opened. The Presenter checkpoint is stopped.",
            PendingAction::Close => {
                "Campaign closed. Package lock released; create or open another campaign."
            }
            PendingAction::Exit { .. } => unreachable!(),
        }
        .into();
        let presenter = self.refresh_presenter();
        let maps = self.refresh_maps();
        let workspace = self.refresh_workspace();
        presenter.and(maps).and(workspace).map_err(|error| {
            format!("Campaign switch accepted; follow-up refresh incomplete: {error}")
        })
    }

    fn execute_recovery(&mut self, request: RecoveryRequest) -> Result<(), String> {
        let g = request.guard();
        if self.campaign.as_ref().map(|c| &c.id) != g.campaign_id.as_ref()
            || self.revision != g.campaign_revision
            || self.active_path != g.active_path
            || self.campaign_dirty != g.accepted_dirty
            || self.draft_dirty() != g.local_draft_dirty
            || self.workspace.as_ref().map_or(0, |w| w.workspace_revision) != g.workspace_revision
            || self
                .presenter
                .as_ref()
                .map_or(0, |p| p.presentation_revision)
                != g.presentation_revision
            || self.active() != g.presentation_active
            || self.pending.is_some()
        {
            return Err("Recovery request no longer matches accepted host state.".into());
        }
        let method = request.method();
        match &request {
            RecoveryRequest::Checkpoint { .. } | RecoveryRequest::Inspect { .. } => {
                let checkpoint = method == "recovery.checkpoint";
                if checkpoint
                    && (!self.campaign_dirty || self.draft_dirty() || self.campaign.is_none())
                {
                    return Err(
                        "Checkpoint requires accepted dirty authoring without local drafts.".into(),
                    );
                }
                let expected = request.expected_path()?;
                let summary:RecoverySummary=self.host()?.call(method,request.params()).map_err(|e|{
                    if checkpoint{format!("{e} Exact requested recovery path: {}. Inspect any file created; no automatic retry.",request.path().display())}else{e}
                })?;
                let check=request.validate_summary(&expected,&summary).and_then(|()|{
                    if checkpoint{
                        let name=&self.campaign.as_ref().ok_or("Campaign closed.")?.name;
                        if !(if summary.campaign_name_truncated{name.starts_with(&summary.campaign_name)&&name.len()>summary.campaign_name.len()}else{name==&summary.campaign_name}){
                            return Err("Checkpoint summary title does not match the accepted campaign.".into());
                        }
                    }Ok(())
                });
                if let Err(error) = check {
                    if checkpoint {
                        self.host()?.require_reconcile(method);
                    }
                    return Err(format!(
                        "{error} Exact requested recovery path: {}. No automatic retry.",
                        request.path().display()
                    ));
                }
                self.status = if checkpoint {
                    format!(
                        "Immutable recovery checkpoint written: {}. Campaign remains dirty; no Save or cleanup performed.",
                        summary.path.display()
                    )
                } else {
                    format!(
                        "Verified recovery inspected: {}. No changes made.",
                        summary.path.display()
                    )
                };
                self.recovery_ack = Some((request, expected, summary));
                Ok(())
            }
            RecoveryRequest::Restore { .. } => {
                if self.dirty() || self.active() {
                    return Err(
                        "Stop presentation and resolve dirty drafts before restoring.".into(),
                    );
                }
                let raw: serde_json::Value = self.host()?.call(method, request.params())?;
                let result = request.validate_restore_ack(&raw).and_then(|()| {
                    serde::Deserialize::deserialize(&raw).map_err(|e| e.to_string())
                });
                let snapshot = result.inspect_err(|_| {
                    if let Ok(host) = self.host() {
                        host.require_reconcile(method);
                    }
                })?;
                // Adopt the validated mutation before independent queries.
                self.close_player();
                self.accept_snapshot(snapshot, true);
                self.pending = None;
                self.status="Recovery restored as a fresh unsaved detached draft. Source and snapshot untouched.".into();
                let check: Result<(), String> = (|| {
                    // A restored acknowledgement has a fresh identity and
                    // bounded summary, but the summary does not contain its
                    // whole body. Independently compare same-revision raw
                    // campaign.inspect, preserving the adopted result if a
                    // later query disagrees.
                    let inspected: serde_json::Value = self
                        .host()?
                        .call("campaign.inspect", serde_json::json!({}))?;
                    if inspected != raw {
                        return Err(
                            "Restored campaign readback differs from acknowledged detached draft."
                                .into(),
                        );
                    }
                    let history = self.host()?.history_status()?;
                    if history.revision != self.revision
                        || history.history.length != 0
                        || history.history.cursor != 0
                        || history.history.can_undo
                        || history.history.can_redo
                        || history.history.undo_label.is_some()
                        || history.history.redo_label.is_some()
                    {
                        return Err("Restored draft has unexpected history.".into());
                    }
                    self.refresh_presenter()?;
                    let p = self
                        .presenter
                        .as_ref()
                        .ok_or("Missing restored Presenter state.")?;
                    use crate::client::PublicBaseFrame;
                    if p.status != Playback::Stopped
                        || p.checkpoint_paused
                        || p.elapsed_ms != 0
                        || p.live_selection != (StageSelection::Blank {})
                        || p.next_selection != (StageSelection::Blank {})
                        || p.live != PublicFrame::Base(PublicBaseFrame::Blank {})
                        || p.next != PublicFrame::Base(PublicBaseFrame::Blank {})
                        || p.tabs != crate::presenter_tabs::Tabs::default()
                        || p.live_layers != Default::default()
                        || p.next_layers != Default::default()
                    {
                        return Err("Restored draft has unexpected Presenter checkpoint.".into());
                    }
                    self.refresh_maps()?;
                    self.refresh_workspace()?;
                    if self.workspace.as_ref().is_none_or(|w| w.persisted) {
                        return Err("Restored workspace must be detached and unsaved.".into());
                    }
                    Ok(())
                })();
                if let Err(error) = check {
                    self.host()?.require_reconcile(method);
                    self.close_player();
                    return Err(format!(
                        "Recovery restore accepted as detached draft; follow-up verification incomplete: {error}"
                    ));
                }
                Ok(())
            }
        }
    }
    fn validate_save_target(&self) -> Result<(), String> {
        if self.campaign.is_none() {
            return Err("Create or open a campaign first.".into());
        }
        if self.active_path.is_none() && self.save_path.text.trim().is_empty() {
            return Err("Enter a new package folder for the first save.".into());
        }
        Ok(())
    }

    fn check_save_destination(&self) -> Result<(), String> {
        self.validate_save_target()?;
        if self.active_path.is_none() {
            file_picker::validate_literal(
                Purpose::FirstSave,
                std::path::Path::new(&self.save_path.text),
                None,
            )?;
        }
        Ok(())
    }

    pub fn save(&mut self) -> Result<(), String> {
        self.check_save_destination()?;
        self.flush_workspace_resize()?;
        self.flush_map_camera()?;
        self.validate_save_target()?;
        // Saving an existing campaign always uses its currently open package,
        // never the unrelated Open path or a newly typed destination.
        let path = self
            .active_path
            .is_none()
            .then(|| PathBuf::from(&self.save_path.text));
        if self.external_draft_dirty {
            return Err("Apply the current record draft before saving.".into());
        }
        if self.npc_draft_dirty() {
            self.apply()?;
        }
        let revision = self.revision;
        let snapshot = self.host()?.save_campaign(path.as_deref(), revision)?;
        self.accept_snapshot(snapshot, false);
        self.status = "Campaign saved. Presenter Live/Next refreshed from saved records.".into();
        let presenter = self.refresh_presenter();
        let maps = self.refresh_maps();
        let active_map = if self.active_map.is_some() {
            self.refresh_active_map()
        } else {
            Ok(())
        };
        let workspace = self.refresh_workspace();
        presenter
            .and(maps)
            .and(active_map)
            .and(workspace)
            .map_err(|error| format!("Campaign saved; follow-up refresh incomplete: {error}"))
    }

    fn save_copy(&mut self, destination: PathBuf) -> Result<(), String> {
        if self.campaign.is_none() {
            return Err("Open a saved campaign first.".into());
        }
        file_picker::validate_literal(
            Purpose::SaveCopy,
            &destination,
            self.active_path.as_deref(),
        )?;
        let expected = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| std::path::Path::new("."))
            .canonicalize()
            .map_err(|e| e.to_string())?
            .join(
                destination
                    .file_name()
                    .ok_or("Choose a destination filename.")?,
            );
        let revision = self.revision;
        let copy = self.host()?.save_copy(&destination, revision).map_err(|e| format!(
            "{e} Check whether {} was created before attempting another copy; never retry an uncertain copy.", destination.display()
        ))?;
        if copy.revision != revision || copy.copy_path != expected || copy.database_version <= 0 {
            self.host()?.require_reconcile("campaign.saveCopy");
            return Err(format!(
                "Unexpected copy acknowledgement. Inspect {} before another copy; no retry.",
                destination.display()
            ));
        }
        self.status = format!(
            "Saved copy created: {} · {} assets · database v{}. Source campaign and unsaved work unchanged.",
            copy.copy_path.display(),
            copy.asset_count,
            copy.database_version
        );
        Ok(())
    }

    pub fn confirm_pending(&mut self, decision: Decision) -> Result<(), String> {
        let Some(action) = self.pending.clone() else {
            return Ok(());
        };
        if matches!(decision, Decision::Cancel) {
            self.pending = None;
            self.status = "Canceled. Working changes retained.".into();
            return Ok(());
        }
        if matches!(decision, Decision::Save) {
            self.save()?;
        }
        match action {
            PendingAction::Exit { quit } => {
                self.flush_workspace_resize()?;
                self.flush_map_camera()?;
                self.stop_if_active()?;
                self.pending = None;
                self.exit_ready = Some(quit);
                self.editor_discarded = matches!(decision, Decision::Discard);
                Ok(())
            }
            _ => self.perform_switch(&action, matches!(decision, Decision::Discard)),
        }
    }

    /// A native OS close/quit request must not silently discard working data.
    pub fn request_exit(&mut self, quit: bool) -> bool {
        if let Err(error) = self
            .flush_workspace_resize()
            .and_then(|()| self.flush_map_camera())
        {
            self.status = error;
            return false;
        }
        if self.dirty() {
            self.pending = Some(PendingAction::Exit { quit });
            self.status = "Unsaved changes: save, discard explicitly, or cancel closing.".into();
            return false;
        }
        match self.stop_if_active() {
            Ok(()) => {
                self.exit_ready = Some(quit);
                true
            }
            Err(error) => {
                self.status = error;
                false
            }
        }
    }

    pub fn select(&mut self, index: usize) -> Result<(), String> {
        if self.draft_dirty() {
            return Err("Apply or discard the current record draft first.".into());
        }
        let id = self
            .campaign
            .as_ref()
            .and_then(|campaign| campaign.npcs.get(index))
            .ok_or("NPC not found.")?
            .id
            .clone();
        self.workspace_action(WorkspaceAction::Open {
            destination: Destination::npc(id),
            pane_id: None,
        })
    }

    fn open_npc_link(&mut self, request: OpenLink) -> Result<(), String> {
        let scope = &request.owner;
        let campaign = self
            .campaign
            .as_ref()
            .filter(|c| c.id == scope.campaign_id)
            .ok_or("Linked record campaign changed.")?;
        let owner = self
            .editor_record
            .as_ref()
            .filter(|r| {
                r.campaign_id == scope.campaign_id
                    && r.revision == scope.revision
                    && matches!(&r.target, EditorTarget::Npc { id } if id == &scope.npc_id)
                    && !r.target.is_archived(campaign)
                    && self.focused_editor_target().as_ref() == Some(&r.target)
            })
            .ok_or("Accepted linked record owner changed.")?;
        if self.revision != scope.revision
            || self.active_path != scope.package_path
            || self.workspace.as_ref().and_then(|w| {
                Some((
                    w.state.active_layout,
                    w.state.working.focused_pane,
                    w.focused_tab()?.id,
                ))
            }) != Some(scope.mount)
            || self.draft_dirty()
        {
            return Err("Linked record scope or draft changed; open the current row again.".into());
        }
        let npc: NpcRecord =
            serde_json::from_value(owner.record.clone()).map_err(|e| e.to_string())?;
        if !identity::may_open(
            &npc,
            campaign,
            request.field,
            request.offset,
            &request.target,
        ) {
            return Err("Linked record is no longer an accepted active target.".into());
        }
        self.workspace_action(WorkspaceAction::Open {
            destination: Destination::from_target(request.target),
            pane_id: Some(scope.mount.1),
        })
    }

    pub fn create_npc(&mut self) -> Result<(), String> {
        if self.draft_dirty() {
            return Err("Apply or discard the current record draft first.".into());
        }
        let name = self.npc_name.text.clone();
        let revision = self.revision;
        let created = self.host()?.create_npc(&name, revision)?;
        self.revision = created.revision;
        self.campaign_dirty = true;
        let id = created.npc.id.clone();
        if let Some(campaign) = self.campaign.as_mut() {
            campaign.npcs.push(created.npc);
        }
        let snapshot = self
            .host()?
            .inspect()
            .map_err(|error| format!("NPC created; follow-up refresh incomplete: {error}"))?;
        self.accept_snapshot(snapshot, false);
        self.npc_name = TextEdit::new("");
        self.workspace_action(WorkspaceAction::Open {
            destination: Destination::npc(id),
            pane_id: None,
        })?;
        self.status = "NPC created. Save before staging it in Presenter.".into();
        Ok(())
    }

    pub fn apply(&mut self) -> Result<(), String> {
        let record = self.selected.clone().ok_or("Select an NPC first.")?;
        let revision = self.revision;
        let description = self.description.text.clone();
        let updated = self
            .host()?
            .update_description(&record, revision, &description, None)?;
        self.revision = updated.revision;
        // If the following inspect fails, remain conservatively dirty.
        self.campaign_dirty |= updated.npc.public_description() != record.public_description();
        self.description = TextEdit::new(updated.npc.public_description().to_owned());
        self.selected = Some(updated.npc);
        let snapshot = self.host()?.inspect().map_err(|error| {
            format!("Description applied to working campaign; refresh incomplete: {error}")
        })?;
        self.accept_snapshot(snapshot, false);
        self.status = "Description applied to working campaign; save to publish changes.".into();
        Ok(())
    }

    #[cfg(test)]
    pub fn discard_draft(&mut self) {
        if let Some(selected) = &self.selected {
            self.description = TextEdit::new(selected.public_description().to_owned());
            self.status = "Uncommitted description discarded.".into();
        }
    }

    fn refresh_workspace(&mut self) -> Result<(), String> {
        if self.campaign.is_none() {
            self.workspace = None;
            self.editor_record = None;
            self.scene_verified = None;
            self.scene_directory = None;
            return Ok(());
        }
        let status = self.host()?.workspace_status()?;
        self.adopt_workspace(status)
    }

    fn adopt_workspace(&mut self, status: WorkspaceStatus) -> Result<(), String> {
        if self.campaign.as_ref().map(|campaign| &campaign.id) != Some(&status.campaign_id) {
            return Err("Workspace belongs to a different campaign.".into());
        }
        let focused_tab = status.focused_tab().cloned();
        let layout_id = status.state.active_layout;
        let focused = focused_tab
            .as_ref()
            .and_then(|tab| tab.destination.npc_id())
            .filter(|id| {
                self.campaign.as_ref().is_some_and(|c| {
                    c.npcs.iter().any(|n| n.id == *id) && !c.is_archived("npc", id)
                })
            })
            .map(str::to_owned);
        let focus_changed = self.selected.as_ref().map(|record| &record.id) != focused.as_ref();
        if focus_changed && self.npc_draft_dirty() {
            // Retain the rendered editor as well as its text if a future
            // host changes focus during refresh. Ordinary focus-changing
            // actions are already guarded before submission.
            return Err(
                "Workspace focus changed with a local draft; apply or discard it first.".into(),
            );
        }
        self.workspace = Some(status);
        if focus_changed {
            self.selected = None;
            self.description = TextEdit::new("");
            if let Some(id) = focused {
                let result = self.host()?.npc(&id)?;
                if result.npc.id != id || result.revision != self.revision {
                    return Err("Focused NPC identity/revision mismatch.".into());
                }
                self.revision = result.revision;
                self.description = TextEdit::new(result.npc.public_description().to_owned());
                self.selected = Some(result.npc);
            }
        }
        let catalog = self.refresh_item_catalog();
        let map = self.sync_map_focus(focused_tab.as_ref(), layout_id);
        let editor = self.sync_editor_focus();
        let scenes = self.refresh_scene_directory();
        catalog.and(map).and(editor).and(scenes)
    }

    pub(crate) fn focused_record_scope(&self) -> Option<RecordScope> {
        let campaign = self.campaign.as_ref()?;
        let target = self
            .workspace
            .as_ref()?
            .focused_tab()?
            .destination
            .record_target()?;
        if !campaign.contains_record(&target) {
            return None;
        }
        RecordScope::new(&campaign.id, self.revision, target).ok()
    }

    fn archive_focused(&self) -> bool {
        self.workspace
            .as_ref()
            .and_then(|w| w.focused_tab())
            .is_some_and(|t| {
                matches!(
                    t.destination,
                    Destination::Directory {
                        directory: crate::workspace::DirectoryKind::Archive
                    }
                )
            })
    }

    fn search_focused(&self) -> bool {
        self.workspace
            .as_ref()
            .and_then(|w| w.focused_tab())
            .is_some_and(|t| {
                matches!(
                    t.destination,
                    Destination::Directory {
                        directory: crate::workspace::DirectoryKind::Search
                    }
                )
            })
    }

    fn refresh_record_controls(&mut self) -> Result<(), String> {
        if let Some(scope) = self.focused_record_scope() {
            if self
                .lifecycle_panel
                .as_ref()
                .is_none_or(|p| p.scope() != &scope)
            {
                self.lifecycle_panel = None;
                let response: LifecycleRecordResponse = self
                    .host()?
                    .call("record.lifecycle.get", scope.status_params())?;
                let archived = self
                    .campaign
                    .as_ref()
                    .ok_or("No campaign.")?
                    .is_archived(scope.target.kind.wire(), &scope.target.id);
                if (response.record.status == RecordStatus::Archived) != archived {
                    return Err(
                        "Lifecycle status does not match accepted campaign registry.".into(),
                    );
                }
                self.lifecycle_panel = Some(LifecyclePanel::new(scope, response)?);
            }
        } else {
            self.lifecycle_panel = None;
        }
        let readonly = self.lifecycle_panel.as_ref().and_then(|panel| {
            panel
                .record()
                .filter(|r| {
                    r.status == RecordStatus::Archived
                        || matches!(
                            r.target.kind,
                            crate::record_lifecycle_view::LifecycleKind::CreatureDefinition
                                | crate::record_lifecycle_view::LifecycleKind::CreatureInstance
                        )
                })
                .map(|_| panel.scope().clone())
        });
        if let Some(scope) = readonly {
            if self
                .read_only_record
                .as_ref()
                .is_none_or(|r| r.scope != scope)
            {
                self.read_only_record = None;
                self.read_only_record = Some(self.load_read_only_record(scope)?);
            }
        } else {
            self.read_only_record = None;
        }
        if self.archive_focused() {
            if self
                .archive_directory
                .as_ref()
                .is_none_or(|d| d.revision() != self.revision)
            {
                self.archive_directory = None;
                self.query_archive(LifecycleListQuery::default())?;
            }
        } else {
            self.archive_directory = None;
        }
        Ok(())
    }

    fn comparison_scopes(&self, generation: u64) -> Vec<crate::visible_records::Scope> {
        crate::visible_records::scopes(
            generation,
            &self.active_path,
            self.campaign.as_ref(),
            self.revision,
            self.workspace.as_ref(),
        )
    }

    fn load_read_only_record(&mut self, scope: RecordScope) -> Result<ReadOnlyRecord, String> {
        use crate::record_lifecycle_view::LifecycleKind as K;
        use serde_json::{Value, json};
        let (method, param, key) = match scope.target.kind {
            K::Npc => ("npc.get", "npcId", "npc"),
            K::Location => ("location.get", "locationId", "location"),
            K::Faction => ("faction.get", "factionId", "faction"),
            K::Thread => ("thread.get", "threadId", "thread"),
            K::Item => ("item.get", "itemId", "item"),
            K::Session => ("session.get", "sessionId", "session"),
            K::Map => ("map.get", "mapId", "map"),
            K::CreatureDefinition => ("creature.definition.get", "definitionId", "definition"),
            K::Scene => ("scene.get", "sceneId", "scene"),
            K::CreatureInstance => ("creature.instance.get", "instanceId", "instance"),
        };
        let value: Value = self
            .host()?
            .call(method, json!({(param):scope.target.id}))?;
        if value["revision"].as_u64() != Some(scope.revision)
            || value[key]["id"].as_str() != Some(&scope.target.id)
        {
            return Err("Read-only record identity/revision mismatch.".into());
        }
        let detail = ReadOnlyRecord::summarize(&value[key]);
        drop(value);
        let references: ConnectionPage = self.host()?.call(
            "record.references",
            json!({"kind":scope.target.kind,"sourceId":scope.target.id,"limit":20}),
        )?;
        let backlinks: ConnectionPage = self.host()?.call(
            "record.backlinks",
            json!({"kind":scope.target.kind,"targetId":scope.target.id,"limit":20}),
        )?;
        references.validate(&scope, false)?;
        backlinks.validate(&scope, true)?;
        Ok(ReadOnlyRecord {
            scope,
            detail,
            references,
            backlinks,
        })
    }

    fn query_archive(&mut self, query: LifecycleListQuery) -> Result<(), String> {
        if !self.archive_focused() {
            return Err("Archive directory not focused.".into());
        }
        let campaign = self.campaign.as_ref().ok_or("No campaign.")?.id.clone();
        let page: LifecyclePageResponse =
            self.host()?.call("record.lifecycle.list", query.params())?;
        self.archive_directory = Some(LifecycleDirectory::new(
            campaign,
            self.revision,
            query,
            page,
        )?);
        Ok(())
    }

    fn query_records(&mut self, command: SearchCommand) -> Result<(), String> {
        if !self.search_focused()
            || self.campaign.as_ref().map(|c| &c.id) != Some(&command.context.campaign_id)
            || self.revision != command.context.revision
        {
            return Err("Search context no longer current.".into());
        }
        let page: SearchPage = self.host()?.call(command.method(), command.params())?;
        self.search_ack = Some((command, page));
        self.status = "GM search completed. Presenter unchanged.".into();
        Ok(())
    }

    fn palette_scope_matches(&self, scope: &palette::Scope) -> bool {
        self.campaign
            .as_ref()
            .is_some_and(|c| c.id == scope.campaign_id)
            && self.revision == scope.revision
            && self.active_path == scope.path
            && self.workspace.as_ref().is_some_and(|w| {
                w.campaign_id == scope.campaign_id
                    && w.workspace_revision == scope.workspace_revision
            })
    }
    fn query_palette(&mut self, query: palette::Query) -> Result<(), String> {
        if !self.palette_scope_matches(&query.scope) {
            return Err("Palette search scope changed.".into());
        }
        query.query.validate()?;
        let page: SearchPage = self.host()?.call(
            "record.search",
            serde_json::to_value(&query.query).map_err(|e| e.to_string())?,
        )?;
        page.validate(&query.query, query.scope.revision)?;
        self.palette_ack = Some((query, page));
        Ok(())
    }
    fn open_record_target(
        &mut self,
        context: SearchContext,
        target: RecordTarget,
        status: RecordStatus,
    ) -> Result<(), String> {
        let campaign = self.campaign.as_ref().ok_or("No campaign.")?;
        if campaign.id != context.campaign_id
            || self.revision != context.revision
            || !campaign.contains_record(&target)
            || campaign.is_archived(target.kind.wire(), &target.id)
                != (status == RecordStatus::Archived)
        {
            return Err("Record changed; refresh search or archive.".into());
        }
        self.workspace_action(WorkspaceAction::Open {
            destination: Destination::from_target(target),
            pane_id: None,
        })
    }

    fn validate_lifecycle_refresh(
        snapshot: &CampaignState,
        scope: &RecordScope,
        new_revision: u64,
        path: Option<&std::path::Path>,
        operation: LifecycleOperation,
    ) -> Result<(), String> {
        let campaign = snapshot
            .campaign
            .as_ref()
            .ok_or("Lifecycle acknowledgement has no campaign.")?;
        let expected_status = match operation {
            LifecycleOperation::Archive => Some(RecordStatus::Archived),
            LifecycleOperation::Restore => Some(RecordStatus::Active),
            LifecycleOperation::DeletePermanent => None,
            LifecycleOperation::PreviewDelete => {
                return Err("Preview is not a mutation acknowledgement.".into());
            }
        };
        let actual_status = campaign.contains_record(&scope.target).then(|| {
            if campaign.is_archived(scope.target.kind.wire(), &scope.target.id) {
                RecordStatus::Archived
            } else {
                RecordStatus::Active
            }
        });
        if campaign.id != scope.campaign_id
            || snapshot.revision != new_revision
            || !snapshot.dirty
            || snapshot.path.as_deref() != path
            || actual_status != expected_status
        {
            return Err(
                "Lifecycle acknowledgement and authoritative campaign refresh disagree.".into(),
            );
        }
        Ok(())
    }

    fn lifecycle_command(&mut self, command: LifecycleCommand) -> Result<(), String> {
        let scope = self.focused_record_scope().ok_or("No current record.")?;
        if scope != command.scope || self.draft_dirty() || self.map_label_dirty() {
            return Err("Record or local draft changed.".into());
        }
        let mut panel = self
            .lifecycle_panel
            .take()
            .ok_or("Lifecycle unavailable.")?;
        let method = command.method();
        let result = match command.operation {
            LifecycleOperation::PreviewDelete => self
                .host()?
                .call(method, command.params())
                .and_then(|response| panel.accept_preview(&command, &scope, response)),
            LifecycleOperation::Archive | LifecycleOperation::Restore => {
                let response = self.host()?.call(method, command.params());
                match response {
                    Ok(response) => panel
                        .accept_status(&command, &scope, response)
                        .inspect_err(|_| self.host.as_mut().unwrap().require_reconcile(method)),
                    Err(error) => Err(error),
                }
            }
            LifecycleOperation::DeletePermanent => {
                let response = self.host()?.call(method, command.params());
                match response {
                    Ok(response) => panel
                        .accept_deleted(&command, &scope, response)
                        .inspect_err(|_| self.host.as_mut().unwrap().require_reconcile(method)),
                    Err(error) => Err(error),
                }
            }
        };
        if let Err(error) = result {
            let _ = panel.rejected(&command);
            self.lifecycle_panel = Some(panel);
            return Err(error);
        }
        if command.operation == LifecycleOperation::PreviewDelete {
            self.lifecycle_panel = Some(panel);
            return Ok(());
        }
        self.revision = panel.scope().revision;
        self.campaign_dirty = true;
        self.saved_sources = None;
        self.saved_scene_sources = None;
        self.saved_map_sources = None;
        self.lifecycle_panel = Some(panel);
        // The mutation was accepted even if follow-up queries fail. Block stale
        // editor/staging until the authoritative campaign has been reconciled.
        let refreshed = (|| {
            let snapshot = self.host()?.inspect()?;
            Self::validate_lifecycle_refresh(
                &snapshot,
                &scope,
                self.revision,
                self.active_path.as_deref(),
                command.operation,
            )?;
            self.accept_snapshot(snapshot, false);
            self.refresh_maps()?;
            self.refresh_workspace()?;
            self.refresh_record_controls()?;
            Ok::<_, String>(())
        })();
        if refreshed.is_err() {
            self.host()?.require_reconcile(method);
        }
        refreshed?;
        self.status="Record lifecycle changed in working campaign. Save to commit; Presenter remains saved-only.".into();
        Ok(())
    }

    fn refresh_item_catalog(&mut self) -> Result<(), String> {
        if !self
            .workspace
            .as_ref()
            .is_some_and(|w| w.state.working.tree.has_catalog())
        {
            self.item_catalog = None;
            return Ok(());
        }
        if self
            .item_catalog
            .as_ref()
            .is_some_and(|c| c.revision == self.revision)
        {
            return Ok(());
        }
        self.item_catalog = None;
        let listing = self.host()?.item_catalog()?;
        if listing.revision != self.revision {
            return Err("Item catalog revision mismatch.".into());
        }
        let mut ids = std::collections::HashSet::new();
        for def in &listing.item_fields {
            def.validate()?;
            if !ids.insert(&def.id) {
                return Err("Duplicate item field.".into());
            }
        }
        let mut ids = std::collections::HashSet::new();
        let campaign = self.campaign.as_ref().ok_or("No campaign.")?;
        if listing.items.iter().any(|item| {
            item.id.is_empty() || !ids.insert(&item.id) || campaign.is_archived("item", &item.id)
        }) {
            return Err("Invalid active item catalog.".into());
        }
        self.item_catalog = Some(listing);
        Ok(())
    }

    fn session_place_catalog(&self) -> Result<PlaceCatalog, String> {
        let campaign = self.campaign.as_ref().ok_or("No campaign open.")?;
        PlaceCatalog::new(
            campaign.id.clone(),
            self.revision,
            campaign
                .locations
                .iter()
                .filter(|l| !campaign.is_archived("location", &l.id))
                .map(|l| places::LocationChoice {
                    id: l.id.clone(),
                    name: l.name.clone(),
                })
                .collect(),
            campaign
                .maps
                .iter()
                .filter(|m| !campaign.is_archived("map", &m.id))
                .map(|m| places::MapChoice {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    pins: m
                        .pins
                        .iter()
                        .map(|p| places::PinChoice {
                            id: p.id.clone(),
                            label: p.label.clone(),
                            location_id: p.location_id.clone(),
                        })
                        .collect(),
                })
                .collect(),
        )
    }
    fn refresh_session_places(&mut self) -> Result<(), String> {
        let Some(record) = self.editor_record.as_ref() else {
            return Ok(());
        };
        let EditorTarget::Session { id } = &record.target else {
            return Ok(());
        };
        let scope = PlaceScope {
            campaign_id: record.campaign_id.clone(),
            session_id: id.clone(),
            revision: record.revision,
            epoch: 0,
        };
        let raw = record.record.clone();
        let inspection = self.host()?.session_places(&scope.session_id)?;
        if let Some(ins) = &inspection {
            AcceptedPlaces::new(scope.clone(), raw.clone(), ins.clone())?;
        }
        let record = self
            .editor_record
            .as_mut()
            .ok_or("Accepted session disappeared.")?;
        if record.campaign_id != scope.campaign_id
            || record.revision != scope.revision
            || record.record != raw
        {
            return Err("Session places scope changed.".into());
        }
        record.places_inspection = inspection;
        Ok(())
    }
    fn focused_editor_target(&self) -> Option<EditorTarget> {
        self.workspace
            .as_ref()?
            .focused_tab()
            .and_then(|tab| EditorTarget::from_destination(&tab.destination))
    }
    fn refresh_thread_origin(&mut self) -> Result<(), String> {
        let Some(record) = self.editor_record.as_ref() else {
            return Ok(());
        };
        let EditorTarget::Thread { id } = &record.target else {
            return Ok(());
        };
        let (id, campaign_id, revision, raw) = (
            id.clone(),
            record.campaign_id.clone(),
            record.revision,
            record.record.clone(),
        );
        let inspection = self.host()?.thread_origin(&id)?;
        if let Some(inspection) = &inspection {
            inspection.validate_record(&campaign_id, revision, &raw)?;
        }
        let accepted = self
            .editor_record
            .as_mut()
            .ok_or("Accepted thread disappeared.")?;
        if accepted.campaign_id != campaign_id
            || accepted.revision != revision
            || accepted.record != raw
        {
            return Err("Thread origin scope changed.".into());
        }
        accepted.origin_inspection = inspection;
        Ok(())
    }
    fn refresh_public_card(&mut self) -> Result<(), String> {
        let Some(record) = self.editor_record.as_ref() else {
            return Ok(());
        };
        let Some(target) = card_target(&record.target) else {
            return Ok(());
        };
        let scope = CardScope {
            host_generation: 0,
            package_path: self.active_path.clone(),
            campaign_id: record.campaign_id.clone(),
            revision: record.revision,
            target: target.clone(),
            epoch: 0,
        };
        let raw = record.record.clone();
        let inspection = self.host()?.public_card(&target)?;
        if let Some(value) = &inspection {
            value.validate(&scope, &raw)?;
        }
        let record = self
            .editor_record
            .as_mut()
            .ok_or("Accepted public card owner disappeared.")?;
        if record.campaign_id != scope.campaign_id
            || record.revision != scope.revision
            || card_target(&record.target).as_ref() != Some(&target)
            || record.record != raw
        {
            return Err("Accepted public card owner changed.".into());
        }
        record.public_card_inspection = inspection;
        Ok(())
    }
    fn apply_artwork(&mut self, submission: artwork::Submission) -> Result<(), String> {
        if submission.guard.slot.kind() != artwork::Kind::Item {
            return Err("Record artwork must be applied with the whole dossier page.".into());
        }
        let scope = &submission.guard.scope;
        let target = self
            .focused_editor_target()
            .ok_or("No focused artwork record.")?;
        if artwork_kind(&target) != Some(submission.guard.slot.kind())
            || target.id() != Some(submission.guard.record_id.as_str())
            || self.revision != scope.revision
            || self.active_path != scope.path
            || self
                .campaign
                .as_ref()
                .is_none_or(|c| c.id != scope.campaign_id || target.is_archived(c))
            || self.editor_record.as_ref().is_none_or(|r| {
                r.target != target
                    || r.revision != scope.revision
                    || r.campaign_id != scope.campaign_id
                    || &r.record != submission.original_record()
                    || r.item_fields.as_ref() != submission.item_fields()
            })
        {
            return Err("Artwork requires the exact accepted active record.".into());
        }
        let raw: serde_json::Value = self
            .host()?
            .call(submission.method(), submission.params())?;
        let mut after = scope.clone();
        after.revision = scope.revision.checked_add(1).ok_or("Revision exhausted.")?;
        let ack = match submission.verify_ack(&after, raw) {
            Ok(ack) => ack,
            Err(e) => {
                self.host()?.require_reconcile(submission.method());
                return Err(e);
            }
        };
        self.revision = ack.revision;
        self.campaign_dirty = true;
        let check = (|| {
            let snapshot = self.host()?.inspect()?;
            if snapshot.revision != ack.revision
                || !snapshot.dirty
                || snapshot.path != scope.path
                || snapshot
                    .campaign
                    .as_ref()
                    .is_none_or(|c| c.id != scope.campaign_id || target.is_archived(c))
            {
                return Err("Artwork campaign readback differs.".to_owned());
            }
            self.accept_snapshot(snapshot, false);
            self.editor_record = None;
            self.item_catalog = None;
            self.sync_editor_focus()?;
            if self.editor_record.as_ref().is_none_or(|r| {
                r.target != target
                    || r.revision != ack.revision
                    || &r.record != submission.expected_record()
                    || r.item_fields.as_ref() != submission.item_fields()
            }) {
                return Err("Artwork whole record readback differs.".into());
            }
            Ok(())
        })();
        if let Err(e) = check {
            self.host()?.require_reconcile(submission.method());
            return Err(e);
        }
        self.artwork_ack = Some(ack);
        self.status = "Artwork applied to working record. Save separately; no publication.".into();
        Ok(())
    }
    fn creature_mount(&self) -> Option<CreatureMount> {
        let w = self.workspace.as_ref()?;
        let tab = w.focused_tab()?;
        let map_id = tab.destination.map_id().map(ToOwned::to_owned);
        if map_id.is_none()
            && !matches!(
                tab.destination,
                Destination::Directory {
                    directory: crate::workspace::DirectoryKind::Characters
                }
            )
        {
            return None;
        }
        let map_mount_epoch = match map_id.as_deref() {
            Some(id) => Some(
                self.active_map
                    .as_ref()
                    .filter(|m| {
                        m.record.id == id
                            && m.tab_id == tab.id
                            && m.layout_id == w.state.active_layout
                    })?
                    .mount_epoch,
            ),
            None => None,
        };
        Some(CreatureMount {
            path: self.active_path.clone(),
            campaign_id: self.campaign.as_ref()?.id.clone(),
            layout: w.state.active_layout,
            tab: tab.id,
            map_id,
            map_mount_epoch,
        })
    }
    fn read_creature_registry(
        &mut self,
        mount: &CreatureMount,
        revision: u64,
        dirty: bool,
    ) -> Result<(CampaignState, serde_json::Value, creatures::Registry), String> {
        if self.creature_mount().as_ref() != Some(mount) {
            return Err("Creature directory scope changed.".into());
        }
        let mut raw: serde_json::Value = self
            .host()?
            .call("campaign.inspect", serde_json::json!({}))?;
        let snapshot: CampaignState =
            serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
        let campaign = snapshot.campaign.as_ref().ok_or("No accepted campaign.")?;
        if snapshot.path != mount.path
            || snapshot.dirty != dirty
            || snapshot.revision != revision
            || campaign.id != mount.campaign_id
        {
            return Err("Creature registry inspection scope changed.".into());
        }
        let record = raw["campaign"].take();
        let definitions: Vec<creatures::Definition> =
            serde_json::from_value(record["creatureDefinitions"].clone())
                .map_err(|e| e.to_string())?;
        let instances: Vec<creatures::Instance> =
            serde_json::from_value(record["creatureInstances"].clone())
                .map_err(|e| e.to_string())?;
        let archive = record["recordLifecycle"]["archived"]
            .as_array()
            .ok_or("Missing archive registry.")?;
        let archived_ids = |kind: &str| -> Result<HashSet<String>, String> {
            archive
                .iter()
                .filter(|a| a["kind"].as_str() == Some(kind))
                .map(|a| {
                    a["id"]
                        .as_str()
                        .map(ToOwned::to_owned)
                        .ok_or("Missing archive identity.".into())
                })
                .collect()
        };
        let archived_definitions = archived_ids("creatureDefinition")?;
        let archived_instances = archived_ids("creatureInstance")?;
        let npcs = campaign
            .npcs
            .iter()
            .map(|n| creatures::NpcChoice {
                id: n.id.clone(),
                name: n.name.clone(),
                archived: campaign.is_archived("npc", &n.id),
                has_artwork: n.presentation["statblock"]["tokenImage"].is_object(),
            })
            .collect();
        let registry = creatures::Registry::new(
            mount.campaign_id.clone(),
            revision,
            definitions,
            instances,
            npcs,
            (archived_definitions, archived_instances),
        )?;
        let definitions = self
            .host()?
            .call("creature.definition.list", serde_json::json!({}))?;
        let instances = self
            .host()?
            .call("creature.instance.list", serde_json::json!({}))?;
        registry.verify_lists(&definitions, &instances)?;
        Ok((snapshot, record, registry))
    }
    fn load_creatures(&mut self, mount: CreatureMount, revision: u64) -> Result<(), String> {
        if self.revision != revision {
            return Err("Creature catalog revision changed.".into());
        }
        let (_, _, registry) =
            self.read_creature_registry(&mount, revision, self.campaign_dirty)?;
        self.creature_loaded = Some((mount, registry));
        self.status = "Accepted GM fictional creature catalog loaded.".into();
        Ok(())
    }
    fn apply_creature(
        &mut self,
        mount: CreatureMount,
        sub: creatures::CreatureSubmission,
    ) -> Result<(), String> {
        if self.revision != sub.guard().scope.revision {
            return Err("Creature draft revision changed.".into());
        }
        let (_, mut before_raw, before) =
            self.read_creature_registry(&mount, sub.guard().scope.revision, self.campaign_dirty)?;
        if self
            .creature_loaded
            .as_ref()
            .is_none_or(|(m, r)| m != &mount || r != &before)
        {
            return Err("Creature source registry changed.".into());
        }
        sub.validate_source(&before)?;
        let method = sub.method();
        let was_dirty = self.campaign_dirty;
        let ack = if method == "creature.definition.create" {
            creatures::CreatureAck::Definition(self.host()?.call(method, sub.params())?)
        } else {
            creatures::CreatureAck::Instance(self.host()?.call(method, sub.params())?)
        };
        let result = (|| {
            let (snapshot, after_raw, registry) = self.read_creature_registry(
                &mount,
                sub.expected_revision(),
                was_dirty || sub.expected_revision() != sub.guard().scope.revision,
            )?;
            let exact = match &ack {
                creatures::CreatureAck::Definition(reply) => {
                    if !sub.matches_definition(&mount.campaign_id, reply) {
                        return Err("Creature definition acknowledgement differs.".into());
                    }
                    let get: creatures::DefinitionReply = self.host()?.call(
                        "creature.definition.get",
                        serde_json::json!({"definitionId":reply.definition.id}),
                    )?;
                    before_raw["creatureDefinitions"]
                        .as_array_mut()
                        .ok_or("Missing definition registry.")?
                        .push(serde_json::json!(reply.definition));
                    &get == reply
                        && registry.definition_active(&reply.definition.id)
                        && registry.definition(&reply.definition.id) == Some(&reply.definition)
                }
                creatures::CreatureAck::Instance(reply) => {
                    if !sub.matches_instance(&mount.campaign_id, reply) {
                        return Err("Creature instance acknowledgement differs.".into());
                    }
                    let get: creatures::InstanceReply = self.host()?.call(
                        "creature.instance.get",
                        serde_json::json!({"instanceId":reply.instance.id}),
                    )?;
                    let instances = before_raw["creatureInstances"]
                        .as_array_mut()
                        .ok_or("Missing instance registry.")?;
                    if method == "creature.instance.create" {
                        instances.push(serde_json::json!(reply.instance));
                    } else {
                        let item = instances
                            .iter_mut()
                            .find(|r| r["id"].as_str() == Some(reply.instance.id.as_str()))
                            .ok_or("Instance identity lost.")?;
                        *item = serde_json::json!(reply.instance);
                    }
                    &get == reply
                        && registry.instance_active(&reply.instance.id)
                        && registry.instance(&reply.instance.id) == Some(&reply.instance)
                }
            };
            if sub.expected_revision() != sub.guard().scope.revision {
                before_raw["updatedAt"] = after_raw["updatedAt"].clone();
            }
            if !exact || before_raw != after_raw {
                return Err("Creature readback differs from exact accepted edit.".into());
            }
            self.accept_snapshot(snapshot, false);
            self.creature_loaded = Some((mount, registry));
            self.creature_ack = Some((sub, ack));
            self.external_draft_dirty = false;
            self.status = "Fictional creature edit accepted. Save explicitly to persist.".into();
            Ok(())
        })();
        if result.is_err() {
            self.host()?.require_reconcile(method);
        }
        result
    }
    fn read_marker_map(
        &mut self,
        mount: &CreatureMount,
        scope: creatures::MapScope,
        registry: &creatures::Registry,
        campaign_raw: &serde_json::Value,
        active: bool,
    ) -> Result<creatures::AcceptedMap, String> {
        if self.creature_mount().as_ref() != Some(mount)
            || mount.map_id.as_deref() != Some(scope.map_id.as_str())
        {
            return Err("Marker map scope changed.".into());
        }
        let response = self.host()?.map(&scope.map_id)?;
        let list = self
            .host()?
            .call("token.list", serde_json::json!({"mapId":scope.map_id}))?;
        let accepted = campaign_raw["maps"]
            .as_array()
            .and_then(|maps| {
                maps.iter()
                    .find(|m| m["id"].as_str() == Some(scope.map_id.as_str()))
            })
            .ok_or("Map absent from exact campaign inspection.")?;
        if response.revision != scope.revision || accepted != &response.raw_map {
            return Err("Accepted map differs from exact marker inspection.".into());
        }
        creatures::AcceptedMap::new(scope, response.raw_map, list, registry, active)
    }
    fn load_markers(
        &mut self,
        mount: CreatureMount,
        scope: creatures::MapScope,
    ) -> Result<(), String> {
        if self.revision != scope.revision {
            return Err("Marker map revision changed.".into());
        }
        let (snapshot, raw, registry) =
            self.read_creature_registry(&mount, scope.revision, self.campaign_dirty)?;
        let active = snapshot
            .campaign
            .as_ref()
            .is_some_and(|c| !c.is_archived("map", &scope.map_id));
        let map = self.read_marker_map(&mount, scope, &registry, &raw, active)?;
        if !map.active()
            || self
                .active_map
                .as_ref()
                .is_none_or(|m| &m.raw_record != map.raw())
        {
            return Err("Map is not active and exact.".into());
        }
        self.marker_loaded = Some((mount, registry, map));
        self.status = "Private decorative marker catalog loaded.".into();
        Ok(())
    }
    fn apply_marker(
        &mut self,
        mount: CreatureMount,
        sub: creatures::MarkerSubmission,
    ) -> Result<(), String> {
        if self.revision != sub.guard().scope.revision {
            return Err("Marker map revision changed.".into());
        }
        let (snapshot, mut before_raw, before) =
            self.read_creature_registry(&mount, sub.guard().scope.revision, self.campaign_dirty)?;
        let active = snapshot
            .campaign
            .as_ref()
            .is_some_and(|c| !c.is_archived("map", &sub.guard().scope.map_id));
        let map = self.read_marker_map(
            &mount,
            sub.guard().scope.clone(),
            &before,
            &before_raw,
            active,
        )?;
        if self
            .marker_loaded
            .as_ref()
            .is_none_or(|(m, r, a)| m != &mount || r != &before || a.raw() != map.raw())
            || map.raw() != sub.original()
            || self
                .active_map
                .as_ref()
                .is_none_or(|m| &m.raw_record != map.raw())
        {
            return Err("Marker source changed.".into());
        }
        sub.validate_source(&map, &before)?;
        let method = sub.method();
        let ack = if method == "token.create" {
            creatures::MarkerAck::Placed(self.host()?.call(method, sub.params())?)
        } else {
            creatures::MarkerAck::Removed(self.host()?.call(method, sub.params())?)
        };
        let result = (|| {
            let expected = sub.expected_map(&mount.campaign_id, &ack)?;
            let (snapshot, after_raw, registry) =
                self.read_creature_registry(&mount, sub.expected_revision(), true)?;
            let mut next = sub.guard().scope.clone();
            next.revision = sub.expected_revision();
            next.epoch = next.epoch.checked_add(1).ok_or("Marker scope exhausted.")?;
            let active = snapshot
                .campaign
                .as_ref()
                .is_some_and(|c| !c.is_archived("map", &next.map_id));
            let actual = self.read_marker_map(&mount, next, &registry, &after_raw, active)?;
            let item = before_raw["maps"]
                .as_array_mut()
                .and_then(|maps| {
                    maps.iter_mut()
                        .find(|m| m["id"].as_str() == Some(sub.guard().scope.map_id.as_str()))
                })
                .ok_or("Map identity lost.")?;
            *item = expected.clone();
            before_raw["updatedAt"] = after_raw["updatedAt"].clone();
            if before_raw != after_raw
                || !sub.matches_readback(
                    &mount.campaign_id,
                    sub.expected_revision(),
                    &ack,
                    actual.raw(),
                )
            {
                return Err("Marker readback differs.".into());
            }
            self.accept_snapshot(snapshot, false);
            self.refresh_active_map_exact(Some(&expected))?;
            self.marker_loaded = Some((mount, registry, actual));
            self.marker_ack = Some((sub, ack));
            self.external_draft_dirty = false;
            self.status = "Private marker edit accepted. Save explicitly; no reveal.".into();
            Ok(())
        })();
        if result.is_err() {
            self.host()?.require_reconcile(method);
        }
        result
    }
    fn read_decorations(
        &mut self,
        mount: &CreatureMount,
        scope: &decorations::Scope,
        dirty: bool,
    ) -> Result<
        (
            CampaignState,
            serde_json::Value,
            decorations::AcceptedMap,
            decorations::MapReply,
        ),
        String,
    > {
        if self.creature_mount().as_ref() != Some(mount)
            || mount.map_id.as_deref() != Some(scope.map_id.as_str())
            || mount.path != scope.package_path
            || mount.campaign_id != scope.campaign_id
            || mount.layout != scope.layout_id
            || mount.tab != scope.tab_id
            || mount.map_mount_epoch != Some(scope.map_mount_epoch)
            || self
                .workspace
                .as_ref()
                .is_none_or(|w| w.state.working.focused_pane != scope.pane_id)
        {
            return Err("Decoration atlas scope changed.".into());
        }
        let mut raw: serde_json::Value = self
            .host()?
            .call("campaign.inspect", serde_json::json!({}))?;
        let snapshot: CampaignState =
            serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
        if snapshot.revision != scope.revision
            || snapshot.path != scope.package_path
            || snapshot.dirty != dirty
            || snapshot
                .campaign
                .as_ref()
                .is_none_or(|c| c.id != scope.campaign_id)
        {
            return Err("Decoration campaign inspection scope differs.".into());
        }
        let campaign = raw["campaign"].take();
        let archives = campaign["recordLifecycle"]["archived"]
            .as_array()
            .ok_or("Missing retained archives.")?;
        let mut known = HashSet::from([scope.campaign_id.clone()]);
        let mut identities = |rows: &serde_json::Value| -> Result<(), String> {
            for r in rows.as_array().ok_or("Missing identity list.")? {
                known.insert(
                    r["id"]
                        .as_str()
                        .ok_or("Missing exact retained identity.")?
                        .to_owned(),
                );
            }
            Ok(())
        };
        for key in [
            "locations",
            "maps",
            "npcs",
            "factions",
            "items",
            "itemFields",
            "sessions",
            "threads",
            "creatureDefinitions",
            "creatureInstances",
        ] {
            identities(&campaign[key])?;
        }
        identities(&campaign["inventory"]["entries"])?;
        if let Some(scenes) = campaign.get("scenes") {
            identities(scenes)?;
        }
        for map in campaign["maps"].as_array().ok_or("Missing atlas.")? {
            for key in ["pins", "tokens", "templates"] {
                identities(&map[key])?;
            }
        }
        for session in campaign["sessions"].as_array().ok_or("Missing sessions.")? {
            for key in ["beats", "visits"] {
                if let Some(rows) = session.get(key) {
                    identities(rows)?;
                }
            }
        }
        let map: decorations::MapReply = self
            .host()?
            .call("map.get", serde_json::json!({"mapId":scope.map_id}))?;
        let inspected = campaign["maps"]
            .as_array()
            .and_then(|maps| {
                maps.iter()
                    .find(|m| m["id"].as_str() == Some(scope.map_id.as_str()))
            })
            .ok_or("Decoration map missing.")?;
        if map.revision != scope.revision || &map.map != inspected {
            return Err("Independent decorative artwork map readback differs.".into());
        }
        let list: decorations::ListReply = self
            .host()?
            .call("template.list", serde_json::json!({"mapId":scope.map_id}))?;
        let active = !archives
            .iter()
            .any(|r| r["kind"] == "map" && r["id"] == scope.map_id);
        let accepted =
            decorations::AcceptedMap::new(scope.clone(), map.map.clone(), list, known, active)?;
        Ok((snapshot, campaign, accepted, map))
    }
    fn load_decorations(
        &mut self,
        mount: CreatureMount,
        scope: decorations::Scope,
    ) -> Result<(), String> {
        if self.revision != scope.revision {
            return Err("Decorative artwork scope changed.".into());
        }
        let (_, _, accepted, _) = self.read_decorations(&mount, &scope, self.campaign_dirty)?;
        if self
            .active_map
            .as_ref()
            .is_none_or(|m| &m.raw_record != accepted.raw())
        {
            return Err("Decorative artwork source differs.".into());
        }
        self.decorations_loaded = Some((mount, accepted));
        self.status = "Private decorative artwork outlines; no changes.".into();
        Ok(())
    }
    fn preview_decoration(
        &mut self,
        mount: CreatureMount,
        ticket: decorations::PreviewTicket,
    ) -> Result<(), String> {
        let (_, _, accepted, _) =
            self.read_decorations(&mount, &ticket.guard().scope, self.campaign_dirty)?;
        if self.revision != ticket.guard().scope.revision
            || self
                .decorations_loaded
                .as_ref()
                .is_none_or(|(m, a)| m != &mount || a != &accepted)
            || self
                .active_map
                .as_ref()
                .is_none_or(|m| &m.raw_record != accepted.raw())
            || !ticket.validate_source(&accepted)
        {
            return Err("Decorative artwork preview source changed.".into());
        }
        let reply: decorations::PreviewReply =
            self.host()?.call(ticket.method(), ticket.params())?;
        self.decorations_preview = Some((ticket, reply));
        self.status = "Review private decorative outline; nothing saved.".into();
        Ok(())
    }
    fn apply_decoration(
        &mut self,
        mount: CreatureMount,
        sub: decorations::Submission,
    ) -> Result<(), String> {
        let scope = &sub.guard().scope;
        if self.revision != scope.revision {
            return Err("Decoration map revision changed.".into());
        }
        let (_, mut before, accepted, _) =
            self.read_decorations(&mount, scope, self.campaign_dirty)?;
        if self
            .decorations_loaded
            .as_ref()
            .is_none_or(|(m, a)| m != &mount || a != &accepted)
            || self
                .active_map
                .as_ref()
                .is_none_or(|m| &m.raw_record != accepted.raw())
            || !sub.validate_source(&accepted)
        {
            return Err("Decorative artwork draft source changed.".into());
        }
        let ack = if sub.method() == "template.remove" {
            decorations::Ack::Removed(self.host()?.call(sub.method(), sub.params())?)
        } else {
            decorations::Ack::Edited(self.host()?.call(sub.method(), sub.params())?)
        };
        let result = (|| {
            if !sub.matches_ack(&ack) {
                return Err("Decoration exact acknowledgement differs.".into());
            }
            let (raw_map, id) = sub.predicted_map(&ack)?;
            let mut next_scope = scope.clone();
            next_scope.revision = sub.expected_revision();
            next_scope.mount_epoch = next_scope
                .mount_epoch
                .checked_add(1)
                .ok_or("Decoration epoch exhausted.")?;
            let dirty = self.campaign_dirty || next_scope.revision != scope.revision;
            let (snapshot, after, next, map) = self.read_decorations(&mount, &next_scope, dirty)?;
            let get = if matches!(ack, decorations::Ack::Edited(_)) {
                Some(self.host()?.call(
                    "template.get",
                    serde_json::json!({"mapId":scope.map_id,"templateId":id}),
                )?)
            } else {
                None
            };
            if !sub.matches_readback(&ack, &next, &map, get.as_ref()) {
                return Err("Decoration independent readback differs.".into());
            }
            *before["maps"]
                .as_array_mut()
                .and_then(|ms| ms.iter_mut().find(|m| m["id"] == scope.map_id))
                .ok_or("Missing accepted decoration owner.")? = raw_map.clone();
            if next_scope.revision != scope.revision {
                before["updatedAt"] = after["updatedAt"].clone();
            }
            if before != after {
                return Err("Decoration whole-campaign transition differs.".into());
            }
            self.accept_snapshot(snapshot, false);
            self.refresh_active_map_exact(Some(&raw_map))?;
            self.refresh_maps()?;
            self.decorations_loaded = Some((mount, next));
            self.decorations_ack = Some(Box::new(DecorationAck {
                submission: sub.clone(),
                ack,
                map,
                get,
            }));
            self.external_draft_dirty = false;
            self.status = "Private decorative outline change accepted. Save explicitly.".into();
            Ok(())
        })();
        if result.is_err() {
            self.host()?.require_reconcile(sub.method());
        }
        result
    }
    fn read_compound(
        &mut self,
        mount: &CreatureMount,
        scope: &compound::Scope,
        dirty: bool,
    ) -> Result<
        (
            CampaignState,
            serde_json::Value,
            compound::AcceptedMap,
            compound::MapReply,
        ),
        String,
    > {
        if self.creature_mount().as_ref() != Some(mount)
            || mount.map_id.as_deref() != Some(scope.map_id.as_str())
            || mount.path != scope.package_path
            || mount.campaign_id != scope.campaign_id
            || mount.layout != scope.layout_id
            || mount.tab != scope.tab_id
        {
            return Err("Compound atlas scope changed.".into());
        }
        let mut raw: serde_json::Value = self
            .host()?
            .call("campaign.inspect", serde_json::json!({}))?;
        let snapshot: CampaignState =
            serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
        if snapshot.revision != scope.revision
            || snapshot.path != scope.package_path
            || snapshot.dirty != dirty
            || snapshot
                .campaign
                .as_ref()
                .is_none_or(|c| c.id != scope.campaign_id)
        {
            return Err("Compound campaign inspection scope differs.".into());
        }
        let campaign = raw["campaign"].take();
        let archives = campaign["recordLifecycle"]["archived"]
            .as_array()
            .ok_or("Missing retained archives.")?;
        let choices = |key: &str, kind: &str| -> Result<Vec<compound::Choice>, String> {
            campaign[key]
                .as_array()
                .ok_or("Missing catalog records.")?
                .iter()
                .map(|r| {
                    let id = r["id"].as_str().ok_or("Missing catalog ID.")?.to_owned();
                    let name = r["name"]
                        .as_str()
                        .ok_or("Missing catalog name.")?
                        .to_owned();
                    let archived = archives
                        .iter()
                        .any(|a| a["kind"].as_str() == Some(kind) && a["id"].as_str() == Some(&id));
                    Ok(compound::Choice { id, name, archived })
                })
                .collect()
        };
        let mut known = HashSet::from([scope.campaign_id.clone()]);
        let mut identities = |rows: &serde_json::Value| -> Result<(), String> {
            for r in rows.as_array().ok_or("Missing identity list.")? {
                known.insert(
                    r["id"]
                        .as_str()
                        .ok_or("Missing exact retained identity.")?
                        .to_owned(),
                );
            }
            Ok(())
        };
        for key in [
            "locations",
            "maps",
            "npcs",
            "factions",
            "items",
            "itemFields",
            "sessions",
            "threads",
            "creatureDefinitions",
            "creatureInstances",
        ] {
            identities(&campaign[key])?;
        }
        identities(&campaign["inventory"]["entries"])?;
        if let Some(scenes) = campaign.get("scenes") {
            identities(scenes)?;
        }
        for map in campaign["maps"].as_array().ok_or("Missing atlas.")? {
            for key in ["pins", "tokens", "templates"] {
                identities(&map[key])?;
            }
        }
        for session in campaign["sessions"].as_array().ok_or("Missing sessions.")? {
            for key in ["beats", "visits"] {
                if let Some(rows) = session.get(key) {
                    identities(rows)?;
                }
            }
        }
        let catalog = compound::Catalog::new(
            scope.clone(),
            choices("locations", "location")?,
            choices("maps", "map")?,
            known,
        )?;
        let map: compound::MapReply = self
            .host()?
            .call("map.get", serde_json::json!({"mapId":scope.map_id}))?;
        let inspected = campaign["maps"]
            .as_array()
            .and_then(|maps| {
                maps.iter()
                    .find(|m| m["id"].as_str() == Some(scope.map_id.as_str()))
            })
            .ok_or("Compound map missing.")?;
        if map.revision != scope.revision || &map.map != inspected {
            return Err("Independent compound map readback differs.".into());
        }
        let accepted = compound::AcceptedMap::new(scope.clone(), map.map.clone(), catalog)?;
        Ok((snapshot, campaign, accepted, map))
    }
    fn load_compound(
        &mut self,
        mount: CreatureMount,
        scope: compound::Scope,
    ) -> Result<(), String> {
        if self.revision != scope.revision {
            return Err("Compound map revision changed.".into());
        }
        let (_, _, accepted, _) = self.read_compound(&mount, &scope, self.campaign_dirty)?;
        if self
            .active_map
            .as_ref()
            .is_none_or(|m| &m.raw_record != accepted.raw())
        {
            return Err("Compound atlas source differs.".into());
        }
        self.compound_loaded = Some((mount, accepted));
        self.status = "Draft new private location and pin; no records created.".into();
        Ok(())
    }
    fn apply_compound(
        &mut self,
        mount: CreatureMount,
        sub: compound::Submission,
    ) -> Result<(), String> {
        let scope = &sub.guard().scope;
        if self.revision != scope.revision {
            return Err("Compound map revision changed.".into());
        }
        let (_, mut before, accepted, _) =
            self.read_compound(&mount, scope, self.campaign_dirty)?;
        if self
            .compound_loaded
            .as_ref()
            .is_none_or(|(m, a)| m != &mount || a != &accepted)
            || self
                .active_map
                .as_ref()
                .is_none_or(|m| &m.raw_record != accepted.raw())
        {
            return Err("Compound draft source changed.".into());
        }
        sub.validate_source(&accepted)?;
        let ack: compound::Ack = self.host()?.call(sub.method(), sub.params())?;
        let result = (|| {
            if !sub.matches_ack(&ack) {
                return Err("Compound exact acknowledgement differs.".into());
            }
            let mut next_scope = scope.clone();
            next_scope.revision = sub.expected_revision();
            next_scope.mount_epoch = next_scope
                .mount_epoch
                .checked_add(1)
                .ok_or("Compound epoch exhausted.")?;
            let (snapshot, after, next, map) = self.read_compound(&mount, &next_scope, true)?;
            let lid = ack.location["id"]
                .as_str()
                .ok_or("Missing acknowledged location.")?;
            let location: compound::LocationReply = self
                .host()?
                .call("location.get", serde_json::json!({"locationId":lid}))?;
            if !sub.matches_readback(&ack, &next, &map, &location) {
                return Err("Compound independent readback differs.".into());
            }
            before["locations"]
                .as_array_mut()
                .ok_or("Missing accepted locations.")?
                .push(ack.location.clone());
            let owner = before["maps"]
                .as_array_mut()
                .and_then(|ms| {
                    ms.iter_mut()
                        .find(|m| m["id"].as_str() == Some(scope.map_id.as_str()))
                })
                .ok_or("Missing accepted atlas owner.")?;
            *owner = ack.map.clone();
            before["updatedAt"] = after["updatedAt"].clone();
            if before != after {
                return Err("Compound whole-campaign transition differs.".into());
            }
            self.accept_snapshot(snapshot, false);
            self.refresh_active_map_exact(Some(&ack.map))?;
            self.refresh_maps()?;
            self.compound_loaded = Some((mount, next));
            self.compound_ack = Some(Box::new(CompoundAck {
                submission: sub.clone(),
                ack,
                map,
                location,
            }));
            self.external_draft_dirty = false;
            self.status =
                "One private location and hidden pin edit accepted. Save explicitly.".into();
            Ok(())
        })();
        if result.is_err() {
            self.host()?.require_reconcile(sub.method());
        }
        result
    }
    fn inspect_player_links(&mut self, scope: player_links::Scope) -> Result<(), String> {
        self.player_link_snapshot = None;
        if self.revision != scope.revision
            || self.active_path != scope.path
            || self.campaign_dirty != scope.dirty
            || self
                .campaign
                .as_ref()
                .is_none_or(|c| c.id != scope.campaign_id)
            || self
                .focused_editor_target()
                .as_ref()
                .and_then(player_link_owner)
                != Some(scope.owner.clone())
        {
            return Err("Player-link permission scope changed.".into());
        }
        let raw: player_links::RawInspection = self
            .host()?
            .call("campaign.inspect", serde_json::json!({}))?;
        let owner = self
            .editor_record
            .as_ref()
            .ok_or("No accepted player-link owner.")?;
        if owner.revision != scope.revision
            || player_link_owner(&owner.target) != Some(scope.owner.clone())
        {
            return Err("Accepted player-link owner scope differs.".into());
        }
        raw.verify_owner(&scope.owner, &owner.record)?;
        let list = self
            .host()?
            .call(player_links::Snapshot::GET, serde_json::json!({}))?;
        self.player_link_snapshot = Some(player_links::Snapshot::inspect(scope, raw, list)?);
        self.status = "Read exact accepted player link permissions; no changes.".into();
        Ok(())
    }
    fn apply_player_link(&mut self, submission: player_links::Submission) -> Result<(), String> {
        let scope = &submission.scope;
        self.inspect_player_links(scope.clone())?;
        if self
            .player_link_snapshot
            .as_ref()
            .is_none_or(|s| !submission.matches_before(s))
        {
            return Err("Player-link permissions changed since explicit selection.".into());
        }
        let before = self
            .editor_record
            .as_ref()
            .ok_or("Missing accepted player-link owner.")?
            .record
            .clone();
        let reply: player_links::Listing = self
            .host()?
            .call(player_links::Submission::METHOD, submission.params())?;
        let mut next = scope.clone();
        next.revision = scope.revision.checked_add(1).ok_or("Revision exhausted.")?;
        next.dirty = true;
        if reply.revision != next.revision {
            self.host()?
                .require_reconcile(player_links::Submission::METHOD);
            return Err("Player-link acknowledgement revision differs.".into());
        }
        self.revision = next.revision;
        self.campaign_dirty = true;
        let check = (|| {
            let raw: player_links::RawInspection = self
                .host()?
                .call("campaign.inspect", serde_json::json!({}))?;
            raw.verify_owner(&scope.owner, &before)?;
            let snapshot = raw.overview()?;
            let list = self
                .host()?
                .call(player_links::Snapshot::GET, serde_json::json!({}))?;
            let after = submission.verify_ack(next.clone(), reply, raw, list)?;
            if snapshot.path != next.path
                || snapshot.revision != next.revision
                || !snapshot.dirty
                || snapshot
                    .campaign
                    .as_ref()
                    .is_none_or(|c| c.id != next.campaign_id)
            {
                return Err("Player-link campaign readback differs.".into());
            }
            self.accept_snapshot(snapshot, false);
            self.editor_record = None;
            self.sync_editor_focus()?;
            if self.editor_record.as_ref().is_none_or(|r| {
                r.record != before
                    || r.revision != next.revision
                    || player_link_owner(&r.target) != Some(next.owner.clone())
            }) {
                return Err("Independent player-link owner record differs.".into());
            }
            self.player_link_snapshot = Some(after);
            Ok(())
        })();
        if let Err(error) = check {
            self.host()?
                .require_reconcile(player_links::Submission::METHOD);
            return Err(error);
        }
        self.status="Exact player-link permission changed in working copy. Save separately; no publication.".into();
        Ok(())
    }
    fn inspect_knowledge(&mut self, scope: knowledge::Scope) -> Result<(), String> {
        if self.revision != scope.revision
            || self.active_path != scope.path
            || self.campaign_dirty != scope.dirty
            || self
                .campaign
                .as_ref()
                .is_none_or(|c| c.id != scope.campaign_id)
            || self
                .focused_editor_target()
                .as_ref()
                .and_then(knowledge_target)
                != Some(scope.target.clone())
        {
            return Err("Party knowledge scope changed.".into());
        }
        let raw = self
            .host()?
            .call("campaign.inspect", serde_json::json!({}))?;
        let get = self.host()?.call(
            knowledge::Snapshot::GET,
            knowledge::Snapshot::get_params(&scope.target),
        )?;
        self.knowledge_snapshot = Some(knowledge::Snapshot::inspect(scope, raw, get)?);
        Ok(())
    }
    fn apply_knowledge(&mut self, submission: knowledge::Submission) -> Result<(), String> {
        let scope = &submission.scope;
        self.inspect_knowledge(scope.clone())?;
        if self
            .knowledge_snapshot
            .as_ref()
            .is_none_or(|s| !submission.matches_before(s))
        {
            return Err("Party knowledge changed since explicit selection.".into());
        }
        let reply: knowledge::Inspection = self
            .host()?
            .call(knowledge::Submission::METHOD, submission.params())?;
        let mut next = scope.clone();
        next.revision = scope.revision.checked_add(1).ok_or("Revision exhausted.")?;
        next.dirty = true;
        if reply.revision != next.revision {
            self.host()?
                .require_reconcile(knowledge::Submission::METHOD);
            return Err("Party knowledge acknowledgement revision differs.".into());
        }
        self.revision = next.revision;
        self.campaign_dirty = true;
        let check = (|| {
            let raw = self
                .host()?
                .call("campaign.inspect", serde_json::json!({}))?;
            let get = self.host()?.call(
                knowledge::Snapshot::GET,
                knowledge::Snapshot::get_params(&scope.target),
            )?;
            let ack = submission.verify_ack(next.clone(), reply, raw, get)?;
            let snapshot = self.host()?.inspect()?;
            if snapshot.path != next.path
                || snapshot.revision != next.revision
                || !snapshot.dirty
                || snapshot
                    .campaign
                    .as_ref()
                    .is_none_or(|c| c.id != next.campaign_id)
            {
                return Err("Party knowledge campaign readback differs.".into());
            }
            self.accept_snapshot(snapshot, false);
            self.editor_record = None;
            self.sync_editor_focus()?;
            self.knowledge_snapshot
                .as_mut()
                .ok_or("Missing knowledge snapshot.")?
                .adopt(&next, ack)?;
            Ok(())
        })();
        if let Err(e) = check {
            self.host()?
                .require_reconcile(knowledge::Submission::METHOD);
            return Err(e);
        }
        self.status = "Party knowledge updated in working record. Save separately.".into();
        Ok(())
    }
    fn apply_public_card(&mut self, submission: CardSubmission) -> Result<(), String> {
        let scope = &submission.guard.scope;
        let target = match scope.target.kind {
            cards::Kind::Item => EditorTarget::Item {
                id: scope.target.id.clone(),
            },
            cards::Kind::Thread => EditorTarget::Thread {
                id: scope.target.id.clone(),
            },
        };
        if self
            .campaign
            .as_ref()
            .is_none_or(|c| c.id != scope.campaign_id || target.is_archived(c))
            || self.active_path != scope.package_path
            || self.revision != scope.revision
            || self.focused_editor_target().as_ref() != Some(&target)
            || self.editor_record.as_ref().is_none_or(|record| {
                record.target != target
                    || record.revision != scope.revision
                    || record.campaign_id != scope.campaign_id
                    || &record.record != submission.before()
                    || record
                        .public_card_inspection
                        .as_ref()
                        .is_none_or(|i| i.validate(scope, &record.record).is_err())
            })
        {
            return Err(
                "Public card requires the exact accepted active record and revision.".into(),
            );
        }
        let previous_fields = self
            .editor_record
            .as_ref()
            .and_then(|r| r.item_fields.clone());
        let ack = self.host()?.edit_public_card(&submission)?;
        if ack.revision != submission.expected_revision()
            || !submission.matches_ack(&scope.campaign_id, &ack)
        {
            self.host()?.require_reconcile(submission.method());
            return Err("Unexpected public card acknowledgement; reconcile without retry.".into());
        }
        // Accept the exact mutation result before any later query. The card
        // ack contains only its changed field; verify the predicted whole
        // accepted record with an independent readback before clearing draft.
        self.campaign_dirty |= self.revision != ack.revision;
        self.revision = ack.revision;
        self.external_draft_dirty = false;
        self.editor_record = Some(AcceptedEditor {
            campaign_id: scope.campaign_id.clone(),
            target: target.clone(),
            revision: ack.revision,
            record: submission.expected_raw().clone(),
            item_fields: previous_fields.clone(),
            origin_inspection: None,
            places_inspection: None,
            public_card_inspection: Some(ack.clone()),
        });
        self.card_ack = Some((submission.clone(), ack.clone(), false));
        let check: Result<(), String> = (|| {
            let snapshot = self.host()?.inspect()?;
            if snapshot.revision != ack.revision
                || snapshot.path != scope.package_path
                || snapshot.dirty != self.campaign_dirty
                || snapshot
                    .campaign
                    .as_ref()
                    .is_none_or(|c| c.id != scope.campaign_id || target.is_archived(c))
            {
                return Err(
                    "Public card campaign identity, dirty status or revision differs.".into(),
                );
            }
            // Independent whole owner record readback, not just public text.
            let reread = match scope.target.kind {
                cards::Kind::Item => self.host()?.item(&scope.target.id)?,
                cards::Kind::Thread => self.host()?.thread(&scope.target.id)?,
            };
            if !submission.matches_readback(&scope.campaign_id, reread.revision, &reread.record) {
                return Err("Public card whole-record readback differs.".into());
            }
            let inspected = self
                .host()?
                .public_card(&scope.target)?
                .ok_or("Public card inspection unavailable.")?;
            if inspected != ack {
                return Err("Public card inspection differs from ack.".into());
            }
            // Verify the registry card field is consistent with the get
            // result; saved eligibility is built only after explicit Save.
            let campaign = snapshot.campaign.as_ref().ok_or("Campaign disappeared.")?;
            let registry_card = match scope.target.kind {
                cards::Kind::Item => campaign
                    .items
                    .iter()
                    .find(|r| {
                        r.id == scope.target.id
                            && reread.record["name"].as_str() == Some(r.name.as_str())
                    })
                    .map(|r| &r.public_card),
                cards::Kind::Thread => campaign
                    .threads
                    .iter()
                    .find(|r| {
                        r.id == scope.target.id
                            && reread.record["title"].as_str() == Some(r.title.as_str())
                    })
                    .map(|r| &r.public_card),
            };
            if registry_card != Some(&ack.public_card) {
                return Err("Public card registry differs from acknowledgement.".into());
            }
            self.accept_snapshot(snapshot, false);
            self.refresh_item_catalog()?;
            if scope.target.kind == cards::Kind::Item {
                let fields = serde_json::to_value(
                    &self
                        .item_catalog
                        .as_ref()
                        .ok_or("Missing item catalog.")?
                        .item_fields,
                )
                .map_err(|e| e.to_string())?;
                if previous_fields.as_ref() != Some(&fields) {
                    return Err("Public card mutation changed item field definitions.".into());
                }
            } else {
                self.refresh_thread_origin()?;
            }
            Ok(())
        })();
        if let Err(error) = check {
            self.host()?.require_reconcile(submission.method());
            return Err(format!(
                "Public card acknowledged; readback incomplete: {error}. Reconcile without retry."
            ));
        }
        self.card_ack = Some((submission, ack, true));
        self.status =
            "Public card working record updated. Save separately; no stage or publication.".into();
        Ok(())
    }
    fn relationship_index(&self, scope: &RelationshipScope) -> Result<RelationshipIndex, String> {
        let c = self
            .campaign
            .as_ref()
            .filter(|c| c.id == scope.campaign_id)
            .ok_or("Relationship campaign differs.")?;
        if self.revision != scope.revision || self.active_path != scope.package_path {
            return Err("Relationship index revision or package differs.".into());
        }
        let mut records = Vec::new();
        let mut append = |kind: LifecycleKind, id: &str, name: &str| -> Result<(), String> {
            records.push(RelationshipChoice {
                target: RecordTarget::new(kind, id)?,
                name: name.into(),
                status: if c.is_archived(kind.wire(), id) {
                    RecordStatus::Archived
                } else {
                    RecordStatus::Active
                },
            });
            Ok(())
        };
        for r in &c.npcs {
            append(LifecycleKind::Npc, &r.id, &r.name)?;
        }
        for r in &c.locations {
            append(LifecycleKind::Location, &r.id, &r.name)?;
        }
        for r in &c.factions {
            append(LifecycleKind::Faction, &r.id, &r.name)?;
        }
        for r in &c.items {
            append(LifecycleKind::Item, &r.id, &r.name)?;
        }
        for r in &c.threads {
            append(LifecycleKind::Thread, &r.id, &r.title)?;
        }
        for r in &c.sessions {
            append(LifecycleKind::Session, &r.id, &r.title)?;
        }
        RelationshipIndex::scoped(
            scope.host_generation,
            scope.package_path.clone(),
            &scope.campaign_id,
            scope.revision,
            records,
        )
    }
    fn apply_relationship(&mut self, submission: RelationshipSubmission) -> Result<(), String> {
        let scope = &submission.scope;
        let owner = self
            .editor_record
            .as_ref()
            .filter(|r| {
                relationship_target(&r.target).as_ref() == Some(&scope.owner)
                    && self.focused_editor_target().as_ref() == Some(&r.target)
                    && r.campaign_id == scope.campaign_id
                    && r.revision == scope.revision
                    && &r.record == submission.before()
                    && self
                        .campaign
                        .as_ref()
                        .is_some_and(|c| c.id == scope.campaign_id && !r.target.is_archived(c))
            })
            .ok_or("Relationship requires the exact accepted active owning record.")?
            .clone();
        if self.active_path != scope.package_path || self.revision != scope.revision {
            return Err("Relationship package or revision changed.".into());
        }
        let method = submission.method();
        let ack: serde_json::Value = self.host()?.call(method, submission.params())?;
        if let Err(e) = submission.validate_ack(&ack) {
            self.host()?.require_reconcile(method);
            return Err(e);
        }
        let rev = submission.revision();
        // Preserve authoritative acknowledged state even if a following
        // independent inspection fails. No automatic retry or publication.
        self.campaign_dirty |= self.revision != rev;
        self.revision = rev;
        self.external_draft_dirty = false;
        let expected = submission.expected_record().clone();
        self.editor_record = Some(AcceptedEditor {
            campaign_id: scope.campaign_id.clone(),
            target: owner.target.clone(),
            revision: rev,
            record: expected.clone(),
            item_fields: None,
            origin_inspection: None,
            places_inspection: None,
            public_card_inspection: None,
        });
        self.relationship_ack = Some((submission.clone(), false));
        let check: Result<(), String> = (|| {
            let (get, key, list, param) = match scope.owner.kind {
                LifecycleKind::Npc => ("npc.get", "npc", "npcs", "npcId"),
                LifecycleKind::Location => ("location.get", "location", "locations", "locationId"),
                LifecycleKind::Thread => ("thread.get", "thread", "threads", "threadId"),
                LifecycleKind::Session => ("session.get", "session", "sessions", "sessionId"),
                _ => return Err("Relationship owner not supported.".into()),
            };
            // Check the exact raw owner in both independent replies, not a
            // reduced summary that could silently lose private fields/links.
            let raw: serde_json::Value = self
                .host()?
                .call("campaign.inspect", serde_json::json!({}))?;
            let raw_records = raw["campaign"][list]
                .as_array()
                .ok_or("Missing relationship owner registry.")?;
            let mut matching = raw_records
                .iter()
                .filter(|r| r["id"].as_str() == Some(scope.owner.id.as_str()));
            if matching.next() != Some(&expected) || matching.next().is_some() {
                return Err("Relationship campaign raw owner differs.".into());
            }
            let snapshot: CampaignState = serde_json::from_value(raw).map_err(|e| e.to_string())?;
            if snapshot.revision != rev
                || snapshot.path != scope.package_path
                || snapshot.dirty != self.campaign_dirty
                || snapshot
                    .campaign
                    .as_ref()
                    .is_none_or(|c| c.id != scope.campaign_id || owner.target.is_archived(c))
            {
                return Err("Relationship campaign readback differs.".into());
            }
            let reread: serde_json::Value = self
                .host()?
                .call(get, serde_json::json!({(param):scope.owner.id}))?;
            if reread.as_object().is_none_or(|o| o.len() != 2)
                || !reread["revision"]
                    .as_u64()
                    .is_some_and(|r| submission.matches_readback(r, &reread[key]))
            {
                return Err("Relationship whole owner readback differs.".into());
            }
            self.accept_snapshot(snapshot, false);
            if scope.owner.kind == LifecycleKind::Npc {
                let npc = serde_json::from_value::<NpcRecord>(expected.clone())
                    .map_err(|e| e.to_string())?;
                self.selected = Some(npc);
            }
            self.sync_editor_focus()?;
            self.refresh_record_controls()?;
            Ok(())
        })();
        if let Err(e) = check {
            self.host()?.require_reconcile(method);
            return Err(format!(
                "Relationship acknowledged; readback incomplete: {e}. Reconcile without retry."
            ));
        }
        self.relationship_ack = Some((submission, true));
        self.status = "Private relationship links applied. Save separately; no reciprocal link or player publication.".into();
        Ok(())
    }
    fn faction_catalog(&self, g: &affiliations::Guard) -> Result<affiliations::Catalog, String> {
        let c = self
            .campaign
            .as_ref()
            .filter(|c| c.id == g.campaign_id)
            .ok_or("Faction catalog campaign changed.")?;
        if self.revision != g.revision || self.active_path != g.package_path {
            return Err("Faction catalog revision/package changed.".into());
        }
        affiliations::Catalog::new(
            affiliations::CatalogOrigin::from_guard(g),
            c.npcs
                .iter()
                .map(|n| affiliations::Choice {
                    id: n.id.clone(),
                    name: n.name.clone(),
                    archived: c.is_archived("npc", &n.id),
                })
                .collect(),
            c.factions
                .iter()
                .map(|f| affiliations::Choice {
                    id: f.id.clone(),
                    name: f.name.clone(),
                    archived: c.is_archived("faction", &f.id),
                })
                .collect(),
            c.factions
                .iter()
                .map(|f| {
                    // Keep the ordinary campaign registry readable even if a
                    // newer host's private canonical structure isn't supported.
                    let structure: Option<affiliations::Structure> = f
                        .structure
                        .as_ref()
                        .map(|raw| serde_json::from_value(raw.clone()))
                        .transpose()
                        .map_err(|e| e.to_string())?;
                    Ok((f.id.clone(), structure.and_then(|s| s.parent_id)))
                })
                .collect::<Result<HashMap<_, _>, String>>()?,
        )
    }
    fn faction_owner(&self, g: &affiliations::Guard) -> Result<AcceptedEditor, String> {
        let r = self
            .editor_record
            .as_ref()
            .filter(|r| {
                r.campaign_id == g.campaign_id
                    && r.revision == g.revision
                    && faction_target(&r.target) == Some((g.owner_kind, g.owner_id.as_str()))
                    && self.focused_editor_target().as_ref() == Some(&r.target)
                    && self
                        .campaign
                        .as_ref()
                        .is_some_and(|c| c.id == g.campaign_id && !r.target.is_archived(c))
            })
            .ok_or("Faction panel requires the exact focused active accepted dossier.")?;
        if self.active_path != g.package_path || self.revision != g.revision {
            return Err("Faction panel package/revision changed.".into());
        }
        Ok(r.clone())
    }
    fn faction_raw_get(
        &mut self,
        kind: affiliations::Kind,
        id: &str,
        revision: u64,
    ) -> Result<serde_json::Value, String> {
        let (method, key, params) = match kind {
            affiliations::Kind::Npc => ("npc.get", "npc", serde_json::json!({"npcId":id})),
            affiliations::Kind::Faction => (
                "faction.get",
                "faction",
                serde_json::json!({"factionId":id}),
            ),
        };
        let raw: serde_json::Value = self.host()?.call(method, params)?;
        if raw.as_object().is_none_or(|o| o.len() != 2)
            || raw.get("revision").and_then(serde_json::Value::as_u64) != Some(revision)
            || raw
                .get(key)
                .and_then(|r| r.get("id"))
                .and_then(serde_json::Value::as_str)
                != Some(id)
        {
            return Err("Faction record readback identity/revision differs.".into());
        }
        Ok(raw)
    }
    fn faction_intent(&mut self, intent: affiliations::Intent) -> Result<(), String> {
        match intent {
            affiliations::Intent::Query(request) => {
                self.faction_owner(&request.guard)?;
                let c = self.faction_catalog(&request.guard)?;
                let page: affiliations::MemberPage = self
                    .host()?
                    .call(affiliations::MemberRequest::METHOD, &request.query)?;
                request.validate(&page, &c)?;
                self.faction_ack = Some(FactionAck::Members(request, page));
                self.status = "Computed faction member page refreshed (GM only).".into();
                Ok(())
            }
            affiliations::Intent::LoadNpc(request) => {
                self.faction_owner(&request.guard)?;
                let c = self.campaign.as_ref().ok_or("Campaign closed.")?;
                let n = c
                    .npcs
                    .iter()
                    .find(|n| n.id == request.npc_id && !c.is_archived("npc", &n.id))
                    .ok_or("Selected NPC is unavailable or archived.")?;
                let expected = serde_json::to_value(n).map_err(|e| e.to_string())?;
                let raw: serde_json::Value = self.host()?.call("npc.get", request.params())?;
                if raw.as_object().is_none_or(|o| o.len() != 2)
                    || raw.get("revision").and_then(serde_json::Value::as_u64)
                        != Some(request.guard.revision)
                    || raw["npc"] != expected
                {
                    return Err("NPC affiliation readback differs from accepted registry.".into());
                }
                self.faction_ack = Some(FactionAck::Npc(request, raw));
                self.status = "Exact NPC affiliation loaded (GM only).".into();
                Ok(())
            }
            affiliations::Intent::Mutation(m) => self.apply_faction(m),
        }
    }
    fn apply_faction(&mut self, mutation: Box<affiliations::Mutation>) -> Result<(), String> {
        let g = &mutation.guard;
        let original_owner = self.faction_owner(g)?;
        if g.dirty || g.blocked {
            return Err("Faction edit requires clean other drafts.".into());
        }
        let changed_kind = mutation.changed_kind();
        let changed_id = mutation.changed_id().to_owned();
        let expected_before = if changed_kind == g.owner_kind && changed_id == g.owner_id {
            original_owner.record.clone()
        } else {
            let c = self.campaign.as_ref().ok_or("Campaign closed.")?;
            let n = c
                .npcs
                .iter()
                .find(|n| n.id == changed_id && !c.is_archived("npc", &n.id))
                .ok_or("Selected NPC unavailable.")?;
            serde_json::to_value(n).map_err(|e| e.to_string())?
        };
        if &expected_before != mutation.before_record() {
            return Err("Canonical faction source differs from accepted raw record.".into());
        }
        let method = mutation.method();
        let raw: serde_json::Value = self.host()?.call(method, mutation.params())?;
        if let Err(e) = mutation.validate_ack(&raw) {
            self.host()?.require_reconcile(method);
            return Err(e);
        }
        let rev = mutation.revision();
        let expected = mutation.expected_record().clone();
        // Mutation accepted: retain exact revision/dirty and changed owner
        // even if independent follow-up readback fails.
        self.campaign_dirty |= self.revision != rev;
        self.revision = rev;
        self.external_draft_dirty = false;
        self.faction_ack = Some(FactionAck::Mutation(mutation.clone(), raw.clone(), false));
        let mut owner = original_owner.clone();
        owner.revision = rev;
        if changed_kind == g.owner_kind && changed_id == g.owner_id {
            owner.record = expected.clone();
        }
        self.editor_record = Some(owner.clone());
        let check: Result<(), String> = (|| {
            // Accept changed registry record from the strict exact ack first.
            let c = self.campaign.as_mut().ok_or("Campaign closed.")?;
            match changed_kind {
                affiliations::Kind::Npc => {
                    let n: NpcRecord =
                        serde_json::from_value(expected.clone()).map_err(|e| e.to_string())?;
                    let slot = c
                        .npcs
                        .iter_mut()
                        .find(|r| r.id == changed_id)
                        .ok_or("Acknowledged NPC disappeared.")?;
                    *slot = n.clone();
                    if self.selected.as_ref().is_some_and(|r| r.id == n.id) {
                        self.selected = Some(n);
                    }
                }
                affiliations::Kind::Faction => {
                    let f: crate::client::FactionRegistryEntry =
                        serde_json::from_value(expected.clone()).map_err(|e| e.to_string())?;
                    let slot = c
                        .factions
                        .iter_mut()
                        .find(|r| r.id == changed_id)
                        .ok_or("Acknowledged faction disappeared.")?;
                    *slot = f;
                }
            }
            let snapshot = self.host()?.inspect()?;
            if snapshot.revision != rev
                || snapshot.path != g.package_path
                || snapshot.dirty != self.campaign_dirty
                || snapshot
                    .campaign
                    .as_ref()
                    .is_none_or(|c| c.id != g.campaign_id || owner.target.is_archived(c))
            {
                return Err("Canonical faction campaign readback differs.".into());
            }
            let changed = self.faction_raw_get(changed_kind, &changed_id, rev)?;
            let key = if changed_kind == affiliations::Kind::Npc {
                "npc"
            } else {
                "faction"
            };
            if changed[key] != expected {
                return Err("Changed record raw readback differs.".into());
            }
            if changed_kind != g.owner_kind || changed_id != g.owner_id {
                let raw_owner = self.faction_raw_get(g.owner_kind, &g.owner_id, rev)?;
                if raw_owner["faction"] != owner.record {
                    return Err("Unchanged faction owner readback differs.".into());
                }
            }
            let registry = snapshot.campaign.as_ref().ok_or("Campaign closed.")?;
            match changed_kind {
                affiliations::Kind::Npc => {
                    let n = registry
                        .npcs
                        .iter()
                        .find(|n| n.id == changed_id && !registry.is_archived("npc", &n.id))
                        .ok_or("Acknowledged NPC registry missing.")?;
                    if serde_json::to_value(n).map_err(|e| e.to_string())? != expected {
                        return Err("Acknowledged NPC registry differs.".into());
                    }
                }
                affiliations::Kind::Faction => {
                    let f = registry
                        .factions
                        .iter()
                        .find(|f| f.id == changed_id && !registry.is_archived("faction", &f.id))
                        .ok_or("Acknowledged faction registry missing.")?;
                    let expected_structure =
                        expected.get("structure").filter(|v| !v.is_null()).cloned();
                    if f.name.as_str() != expected["name"].as_str().unwrap_or("")
                        || f.structure != expected_structure
                    {
                        return Err("Acknowledged faction registry differs.".into());
                    }
                }
            }
            self.accept_snapshot(snapshot, false);
            self.refresh_record_controls()?;
            Ok(())
        })();
        if let Err(e) = check {
            self.host()?.require_reconcile(method);
            return Err(format!(
                "Canonical faction mutation acknowledged; readback incomplete: {e}. Reconcile without retry."
            ));
        }
        self.faction_ack = Some(FactionAck::Mutation(mutation, raw, true));
        self.status="Private canonical faction relationship updated. Save separately; no stage or publication.".into();
        Ok(())
    }
    fn sync_editor_focus(&mut self) -> Result<(), String> {
        let Some(target) = self.focused_editor_target() else {
            self.editor_record = None;
            self.scene_verified = None;
            return Ok(());
        };
        let campaign = self.campaign.as_ref().ok_or("No campaign open.")?;
        if target.is_archived(campaign)
            || self
                .workspace
                .as_ref()
                .and_then(|w| w.focused_tab())
                .and_then(|t| t.destination.record_target())
                .is_some_and(|t| !campaign.contains_record(&t))
        {
            self.editor_record = None;
            self.scene_verified = None;
            return Ok(());
        }
        let campaign_id = campaign.id.clone();
        if self.editor_record.as_ref().is_some_and(|r| {
            r.campaign_id == campaign_id && r.target == target && r.revision == self.revision
        }) {
            if matches!(target, EditorTarget::Thread { .. })
                && self
                    .editor_record
                    .as_ref()
                    .is_some_and(|r| r.origin_inspection.is_none())
            {
                self.refresh_thread_origin()?;
            }
            if card_target(&target).is_some()
                && self
                    .editor_record
                    .as_ref()
                    .is_some_and(|r| r.public_card_inspection.is_none())
            {
                self.refresh_public_card()?;
            }
            if matches!(target, EditorTarget::Session { .. })
                && self
                    .editor_record
                    .as_ref()
                    .is_some_and(|r| r.places_inspection.is_none())
            {
                return self.refresh_session_places();
            }
            return Ok(());
        }
        self.editor_record = None;
        self.scene_verified = None;
        let result = match &target {
            EditorTarget::Scene { id } => {
                let result = self.host()?.scene(id)?;
                if result.revision != self.revision
                    || result.scene.id != *id
                    || !self.campaign.as_ref().is_some_and(|c| {
                        c.scenes.iter().any(|s| {
                            s.id == *id
                                && s.gm_name == result.scene.gm_name
                                && s.public_title == result.scene.public_title
                                && s.width == result.scene.width
                                && s.height == result.scene.height
                        })
                    })
                {
                    return Err("Scene identity/revision/registry metadata mismatch.".into());
                }
                let verified = scene_editor::Accepted::verify(result.scene)?;
                let record = serde_json::to_value(verified.record()).map_err(|e| e.to_string())?;
                self.scene_verified = Some(verified);
                EditorRecord {
                    revision: result.revision,
                    record,
                    item_fields: None,
                }
            }
            EditorTarget::Map { id } => {
                let map = self
                    .active_map
                    .as_ref()
                    .filter(|a| a.record.id == *id && a.canvas.scene().revision() == self.revision)
                    .ok_or("Focused map not accepted at current revision.")?;
                EditorRecord {
                    revision: self.revision,
                    record: map.raw_record.clone(),
                    item_fields: None,
                }
            }
            EditorTarget::Npc { id } => {
                let result = self.host()?.npc(id)?;
                if result.npc.id != *id || result.revision != self.revision {
                    return Err("Focused NPC identity/revision mismatch.".into());
                }
                let record = serde_json::to_value(&result.npc).map_err(|e| e.to_string())?;
                if !self.npc_draft_dirty() {
                    self.description = TextEdit::new(result.npc.public_description());
                }
                self.selected = Some(result.npc);
                EditorRecord {
                    revision: result.revision,
                    record,
                    item_fields: None,
                }
            }
            EditorTarget::Session { id } => self.host()?.session(id)?,
            EditorTarget::Thread { id } => self.host()?.thread(id)?,
            EditorTarget::Item { id } => {
                self.refresh_item_catalog()?;
                let mut response = self.host()?.item(id)?;
                response.item_fields = Some(
                    serde_json::to_value(
                        &self
                            .item_catalog
                            .as_ref()
                            .ok_or("No accepted catalog")?
                            .item_fields,
                    )
                    .map_err(|e| e.to_string())?,
                );
                response
            }
            EditorTarget::Dossier { kind, id } => self.host()?.dossier(*kind, id)?,
            EditorTarget::Inventory => self.host()?.inventory()?,
        };
        if result.revision != self.revision {
            return Err("Focused record revision differs from the accepted campaign.".into());
        }
        if let Some(id) = target.id()
            && result.record.get("id").and_then(serde_json::Value::as_str) != Some(id)
        {
            return Err("Focused record identity mismatch.".into());
        }
        self.editor_record = Some(AcceptedEditor {
            campaign_id,
            target,
            revision: result.revision,
            record: result.record,
            item_fields: result.item_fields,
            origin_inspection: None,
            places_inspection: None,
            public_card_inspection: None,
        });
        self.refresh_thread_origin()?;
        self.refresh_public_card()?;
        self.refresh_session_places()
    }

    fn apply_editor(&mut self, submission: EditorSubmission) -> Result<(), String> {
        let campaign_id = self
            .campaign
            .as_ref()
            .ok_or("No campaign open.")?
            .id
            .clone();
        let target = submission.target()?;
        if submission.campaign_id() != campaign_id
            || submission.revision() != self.revision
            || self.focused_editor_target().as_ref() != Some(&target)
        {
            return Err(
                "Record draft campaign, identity, or revision changed; reconcile before applying."
                    .into(),
            );
        }
        let mut verified_owner_snapshot = None;
        let response = match &submission {
            EditorSubmission::MapDisplay(s) => {
                if self.map_label_dirty() {
                    return Err("Apply or discard public marker label before map editing.".into());
                }
                let result = self.host()?.map_display_edit(s)?;
                EditorRecord {
                    revision: result.revision,
                    record: result.raw_map,
                    item_fields: None,
                }
            }
            EditorSubmission::Map(s) => {
                if self.map_label_dirty() {
                    return Err("Apply or discard public marker label before map editing.".into());
                }
                let result = self.host()?.update_map(s)?;
                EditorRecord {
                    revision: result.revision,
                    record: result.raw_map,
                    item_fields: None,
                }
            }
            EditorSubmission::Npc(s) => {
                let original = s.original_record()?;
                if !s.model_scope_matches(self)
                    || self
                        .campaign
                        .as_ref()
                        .is_none_or(|c| c.is_archived("npc", &s.original.id))
                    || self.editor_record.as_ref().is_none_or(|r| {
                        r.campaign_id != campaign_id
                            || r.revision != self.revision
                            || r.target != target
                            || r.record != original
                    })
                {
                    return Err("NPC edit requires the exact active accepted owner and original record mount.".into());
                }
                let before: serde_json::Value = self
                    .host()?
                    .call("campaign.inspect", serde_json::json!({}))?;
                let snap: CampaignState =
                    serde_json::from_value(before.clone()).map_err(|e| e.to_string())?;
                let npc_matches = before["campaign"]["npcs"].as_array().is_some_and(|v| {
                    v.iter()
                        .filter(|r| r["id"].as_str() == Some(s.original.id.as_str()))
                        .eq(std::iter::once(&original))
                });
                if snap.revision != self.revision
                    || snap.path != self.active_path
                    || snap.dirty != self.campaign_dirty
                    || !npc_matches
                    || snap
                        .campaign
                        .as_ref()
                        .is_none_or(|c| c.id != campaign_id || c.is_archived("npc", &s.original.id))
                {
                    return Err("NPC source readback differs.".into());
                }
                let result = self.host()?.update_npc_presentation(
                    &s.original.id,
                    s.expected_revision,
                    (s.name != s.original.name.trim()).then_some(s.name.as_str()),
                    s.presentation.clone(),
                    Some(s.notes.clone()),
                )?;
                let proof = (|| -> Result<(EditorRecord, CampaignState), String> {
                    let record = serde_json::to_value(result.npc).map_err(|e| e.to_string())?;
                    if !s.matches_receipt(result.revision, &record) {
                        return Err("Unexpected whole NPC acknowledgement.".into());
                    }
                    let check = self.host()?.npc(&s.original.id)?;
                    if check.revision != result.revision
                        || serde_json::to_value(check.npc).map_err(|e| e.to_string())? != record
                    {
                        return Err("Independent full NPC readback differs.".into());
                    }
                    let after: serde_json::Value = self
                        .host()?
                        .call("campaign.inspect", serde_json::json!({}))?;
                    let post: CampaignState =
                        serde_json::from_value(after.clone()).map_err(|e| e.to_string())?;
                    let mut expected = before["campaign"].clone();
                    let changed = expected["npcs"]
                        .as_array_mut()
                        .ok_or("Missing NPCs.")?
                        .iter_mut()
                        .find(|r| r["id"].as_str() == Some(s.original.id.as_str()))
                        .ok_or("Missing NPC owner.")?;
                    *changed = record.clone();
                    if result.revision != self.revision && expected.get("updatedAt").is_some() {
                        expected["updatedAt"] = after["campaign"]["updatedAt"].clone();
                    }
                    if post.revision != result.revision
                        || post.path != self.active_path
                        || post.dirty != (self.campaign_dirty || result.revision != self.revision)
                        || expected != after["campaign"]
                    {
                        return Err("Whole campaign readback differs after NPC update.".into());
                    }
                    Ok((
                        EditorRecord {
                            revision: result.revision,
                            record,
                            item_fields: None,
                        },
                        post,
                    ))
                })();
                match proof {
                    Ok((record, post)) => {
                        verified_owner_snapshot = Some(post);
                        record
                    }
                    Err(error) => {
                        self.host()?.require_reconcile("npc.update");
                        return Err(format!(
                            "NPC update acknowledged; {error} Reconcile without retry."
                        ));
                    }
                }
            }
            EditorSubmission::Session(s) => {
                let Some(id) = s.session()["id"].as_str() else {
                    return Err("Missing session ID.".into());
                };
                if self
                    .campaign
                    .as_ref()
                    .is_none_or(|c| c.is_archived("session", id))
                    || self.editor_record.as_ref().is_none_or(|r| {
                        r.record != *s.original()
                            || r.revision != self.revision
                            || r.target != target
                    })
                {
                    return Err("Session update requires exact active accepted owner.".into());
                }
                let before: serde_json::Value = self
                    .host()?
                    .call("campaign.inspect", serde_json::json!({}))?;
                let snap: CampaignState =
                    serde_json::from_value(before.clone()).map_err(|e| e.to_string())?;
                let session_matches = before["campaign"]["sessions"].as_array().is_some_and(|v| {
                    v.iter()
                        .filter(|r| r["id"].as_str() == Some(id))
                        .eq(std::iter::once(s.original()))
                });
                if snap.revision != self.revision
                    || snap.path != self.active_path
                    || snap.dirty != self.campaign_dirty
                    || !session_matches
                    || snap
                        .campaign
                        .as_ref()
                        .is_none_or(|c| c.id != campaign_id || c.is_archived("session", id))
                {
                    return Err("Session source readback differs.".into());
                }
                if let Some(scope) = s.beat_scope() {
                    let workspace = self.workspace.as_ref().ok_or("No active workspace.")?;
                    let tab = workspace.focused_tab().ok_or("No focused tab.")?;
                    if scope.package_path != self.active_path
                        || scope.mount
                            != (
                                workspace.state.active_layout,
                                workspace.state.working.focused_pane,
                                tab.id,
                            )
                        || scope.revision != self.revision
                        || scope.campaign_id != campaign_id
                        || scope.session_id != id
                    {
                        return Err("Beat owner mount changed.".into());
                    }
                    let origins = snap
                        .campaign
                        .as_ref()
                        .unwrap()
                        .threads
                        .iter()
                        .map(|t| crate::session_beats_view::ThreadOriginEntry {
                            thread_id: t.id.clone(),
                            origin_ref: t.origin_ref.clone(),
                        })
                        .collect::<Vec<_>>();
                    if s.origins() != Some(origins.as_slice()) {
                        return Err("Historical thread origins changed.".into());
                    }
                    s.validate_beat_source(scope, s.original())?;
                }
                let result = self.host()?.update_session(s)?;
                let proof = (|| -> Result<CampaignState, String> {
                    if !s.matches_ack(&campaign_id, result.revision, &result.record) {
                        return Err("Unexpected whole session acknowledgement.".into());
                    }
                    let check = self.host()?.session(id)?;
                    if check.revision != result.revision || check.record != result.record {
                        return Err("Independent full session readback differs.".into());
                    }
                    let after: serde_json::Value = self
                        .host()?
                        .call("campaign.inspect", serde_json::json!({}))?;
                    let post: CampaignState =
                        serde_json::from_value(after.clone()).map_err(|e| e.to_string())?;
                    let mut expected = before["campaign"].clone();
                    let changed = expected["sessions"]
                        .as_array_mut()
                        .ok_or("Missing sessions.")?
                        .iter_mut()
                        .find(|r| r["id"].as_str() == Some(id))
                        .ok_or("Missing owner.")?;
                    *changed = result.record.clone();
                    if result.revision != self.revision && expected.get("updatedAt").is_some() {
                        expected["updatedAt"] = after["campaign"]["updatedAt"].clone();
                    }
                    if post.revision != result.revision
                        || post.path != self.active_path
                        || post.dirty != (self.campaign_dirty || result.revision != self.revision)
                        || expected != after["campaign"]
                    {
                        return Err("Whole campaign readback differs after session update.".into());
                    }
                    Ok(post)
                })();
                match proof {
                    Ok(post) => verified_owner_snapshot = Some(post),
                    Err(error) => {
                        self.host()?.require_reconcile("session.update");
                        return Err(format!(
                            "Session update acknowledged; {error} Reconcile without retry."
                        ));
                    }
                }
                result
            }
            EditorSubmission::Capture(s) => {
                if self
                    .campaign
                    .as_ref()
                    .is_none_or(|c| c.is_archived("session", s.session_id()))
                    || self.editor_record.as_ref().is_none_or(|r| {
                        r.campaign_id != campaign_id
                            || r.revision != self.revision
                            || r.target != target
                            || &r.record != s.original()
                    })
                {
                    return Err("Quick Capture requires the exact active accepted session.".into());
                }
                self.host()?.capture_session(s)?
            }
            EditorSubmission::Places(s) => {
                if self
                    .campaign
                    .as_ref()
                    .is_none_or(|c| c.is_archived("session", &s.scope().session_id))
                    || self.editor_record.as_ref().is_none_or(|r| {
                        r.campaign_id != campaign_id
                            || r.revision != self.revision
                            || r.target != target
                            || &r.record != s.original()
                            || r.places_inspection.is_none()
                    })
                {
                    return Err("Session place edit requires exact active accepted session.".into());
                }
                let record = self.editor_record.as_ref().unwrap();
                let accepted = AcceptedPlaces::new(
                    s.scope().clone(),
                    record.record.clone(),
                    record.places_inspection.clone().unwrap(),
                )?;
                s.validate_source(&accepted, &self.session_place_catalog()?)?;
                self.host()?.edit_session_place(s)?
            }
            EditorSubmission::Thread(s) => self.host()?.update_thread(s)?,
            EditorSubmission::Item(s) => self.host()?.update_item(s)?,
            EditorSubmission::Dossier(s) => {
                let scope = s.scope.as_ref().ok_or("Dossier owner scope missing.")?;
                let id = scope.id.as_str();
                let collection = match s.kind {
                    DossierKind::Location => "locations",
                    DossierKind::Faction => "factions",
                };
                let mount = self.workspace.as_ref().and_then(|w| {
                    Some((
                        w.state.active_layout,
                        w.state.working.focused_pane,
                        w.focused_tab()?.id,
                    ))
                });
                if scope.path != self.active_path
                    || mount != Some(scope.mount)
                    || scope.campaign_id != campaign_id
                    || scope.revision != self.revision
                    || scope.kind != s.kind
                    || s.record["id"].as_str() != Some(id)
                    || self.campaign.as_ref().is_none_or(|c| target.is_archived(c))
                    || self.editor_record.as_ref().is_none_or(|r| {
                        r.target != target
                            || r.record != s.original
                            || r.revision != self.revision
                            || r.campaign_id != campaign_id
                    })
                {
                    return Err(
                        "Dossier requires the exact accepted active owner and mount.".into(),
                    );
                }
                let before: serde_json::Value = self
                    .host()?
                    .call("campaign.inspect", serde_json::json!({}))?;
                let snap: CampaignState =
                    serde_json::from_value(before.clone()).map_err(|e| e.to_string())?;
                if snap.revision != self.revision
                    || snap.path != self.active_path
                    || snap.dirty != self.campaign_dirty
                    || snap
                        .campaign
                        .as_ref()
                        .is_none_or(|c| c.id != campaign_id || target.is_archived(c))
                    || !before["campaign"][collection]
                        .as_array()
                        .is_some_and(|rows| {
                            rows.iter()
                                .filter(|r| r["id"].as_str() == Some(id))
                                .eq(std::iter::once(&s.original))
                        })
                {
                    return Err("Dossier source readback differs.".into());
                }
                let result = self.host()?.update_dossier(s)?;
                let proof = (|| -> Result<CampaignState, String> {
                    if !s.matches_receipt(result.revision, &result.record) {
                        return Err("Unexpected whole dossier acknowledgement.".into());
                    }
                    let check = self.host()?.dossier(s.kind, id)?;
                    if check.revision != result.revision || check.record != result.record {
                        return Err("Independent dossier readback differs.".into());
                    }
                    let after: serde_json::Value = self
                        .host()?
                        .call("campaign.inspect", serde_json::json!({}))?;
                    let post: CampaignState =
                        serde_json::from_value(after.clone()).map_err(|e| e.to_string())?;
                    let mut expected = before["campaign"].clone();
                    *expected[collection]
                        .as_array_mut()
                        .and_then(|rows| rows.iter_mut().find(|r| r["id"].as_str() == Some(id)))
                        .ok_or("Missing dossier owner.")? = result.record.clone();
                    if result.revision != self.revision && expected.get("updatedAt").is_some() {
                        expected["updatedAt"] = after["campaign"]["updatedAt"].clone();
                    }
                    if post.revision != result.revision
                        || post.path != self.active_path
                        || post.dirty != (self.campaign_dirty || result.revision != self.revision)
                        || expected != after["campaign"]
                    {
                        return Err("Whole campaign readback differs after dossier update.".into());
                    }
                    Ok(post)
                })();
                match proof {
                    Ok(post) => verified_owner_snapshot = Some(post),
                    Err(error) => {
                        self.host()?.require_reconcile("dossier.update");
                        return Err(format!(
                            "Dossier update acknowledged; {error} Reconcile without retry."
                        ));
                    }
                }
                result
            }
            EditorSubmission::Inventory(s) => {
                let scope = s.scope.as_ref().ok_or("Inventory owner scope missing.")?;
                let mount = self.workspace.as_ref().and_then(|w| {
                    Some((
                        w.state.active_layout,
                        w.state.working.focused_pane,
                        w.focused_tab()?.id,
                    ))
                });
                if scope.path != self.active_path
                    || mount != Some(scope.mount)
                    || scope.campaign_id != campaign_id
                    || scope.revision != self.revision
                    || self.editor_record.as_ref().is_none_or(|r| {
                        r.target != target
                            || r.record != s.original
                            || r.revision != self.revision
                            || r.campaign_id != campaign_id
                    })
                    || self.focused_editor_target().as_ref() != Some(&EditorTarget::Inventory)
                {
                    return Err(
                        "Inventory requires exact accepted owner and workspace mount.".into(),
                    );
                }
                let before: serde_json::Value = self
                    .host()?
                    .call("campaign.inspect", serde_json::json!({}))?;
                let snap: CampaignState =
                    serde_json::from_value(before.clone()).map_err(|e| e.to_string())?;
                if snap.revision != self.revision
                    || snap.path != self.active_path
                    || snap.dirty != self.campaign_dirty
                    || snap.campaign.as_ref().is_none_or(|c| c.id != campaign_id)
                    || before["campaign"]["inventory"] != s.original
                {
                    return Err("Inventory source readback differs.".into());
                }
                let result = self.host()?.update_inventory(s)?;
                let proof = (|| -> Result<CampaignState, String> {
                    if !s.matches_receipt(result.revision, &result.record) {
                        return Err("Unexpected whole inventory acknowledgement.".into());
                    }
                    let check = self.host()?.inventory()?;
                    if check.revision != result.revision || check.record != result.record {
                        return Err("Independent inventory readback differs.".into());
                    }
                    let after: serde_json::Value = self
                        .host()?
                        .call("campaign.inspect", serde_json::json!({}))?;
                    let post: CampaignState =
                        serde_json::from_value(after.clone()).map_err(|e| e.to_string())?;
                    let mut expected = before["campaign"].clone();
                    expected["inventory"] = result.record.clone();
                    if result.revision != self.revision && expected.get("updatedAt").is_some() {
                        expected["updatedAt"] = after["campaign"]["updatedAt"].clone();
                    }
                    if post.revision != result.revision
                        || post.path != self.active_path
                        || post.dirty != (self.campaign_dirty || result.revision != self.revision)
                        || expected != after["campaign"]
                    {
                        return Err(
                            "Whole campaign readback differs after inventory update.".into()
                        );
                    }
                    Ok(post)
                })();
                match proof {
                    Ok(post) => verified_owner_snapshot = Some(post),
                    Err(error) => {
                        self.host()?.require_reconcile("inventory.update");
                        return Err(format!(
                            "Inventory update acknowledged; {error} Reconcile without retry."
                        ));
                    }
                }
                result
            }
        };
        let accepted = AcceptedEditor {
            campaign_id,
            target,
            revision: response.revision,
            record: response.record,
            item_fields: response.item_fields,
            origin_inspection: None,
            places_inspection: None,
            public_card_inspection: None,
        };
        let capture = matches!(submission, EditorSubmission::Capture(_));
        let capture_id = match &submission {
            EditorSubmission::Capture(s) => Some(s.session_id().to_owned()),
            EditorSubmission::Places(s) => Some(s.scope().session_id.clone()),
            _ => None,
        };
        let thread_update = matches!(submission, EditorSubmission::Thread(_));
        let card_owner_update = card_target(&accepted.target).is_some();
        let place_edit = matches!(submission, EditorSubmission::Places(_));
        let session_edit = matches!(accepted.target, EditorTarget::Session { .. });
        let valid = submission.matches_ack(&accepted);
        // Preserve the exact acknowledgement before any later host call,
        // even if that refresh or Save fails.
        self.editor_ack = Some(EditorAck {
            submission,
            accepted: accepted.clone(),
        });
        if !valid {
            return Err(
                "Host acknowledged an unexpected editor result; reconcile explicitly.".into(),
            );
        }
        self.campaign_dirty |= self.revision != accepted.revision;
        self.revision = accepted.revision;
        self.external_draft_dirty = false;
        if matches!(accepted.target, EditorTarget::Npc { .. }) {
            let npc: NpcRecord =
                serde_json::from_value(accepted.record.clone()).map_err(|e| e.to_string())?;
            self.description = TextEdit::new(npc.public_description());
            self.selected = Some(npc);
        }
        let map_edit = matches!(accepted.target, EditorTarget::Map { .. });
        let expected_map = map_edit.then(|| accepted.record.clone());
        self.editor_record = Some(accepted);
        let snapshot = match verified_owner_snapshot.map_or_else(|| self.host()?.inspect(), Ok) {
            Ok(s) => s,
            Err(error) => {
                if map_edit || place_edit {
                    self.host()?.require_reconcile("record mutation refresh");
                }
                return Err(format!(
                    "Record applied to working campaign; refresh incomplete: {error}"
                ));
            }
        };
        if snapshot.revision != self.revision
            || ((map_edit || capture || thread_update || place_edit)
                && (snapshot.path != self.active_path || snapshot.dirty != self.campaign_dirty))
            || capture_id.as_ref().is_some_and(|id| {
                snapshot.campaign.as_ref().is_none_or(|c| {
                    !c.sessions.iter().any(|s| s.id == *id) || c.is_archived("session", id)
                })
            })
            || snapshot.campaign.as_ref().map(|c| c.id.as_str())
                != self.campaign.as_ref().map(|c| c.id.as_str())
        {
            self.host()?.require_reconcile("record editor refresh");
            return Err("Record applied but follow-up campaign identity/revision differs; reconcile explicitly.".into());
        }
        self.accept_snapshot(snapshot, false);
        if map_edit
            && let Err(error) = self
                .refresh_maps()
                .and_then(|_| self.refresh_active_map_exact(expected_map.as_ref()))
        {
            self.host()?.require_reconcile("map.update refresh");
            return Err(format!(
                "Map applied; directory/canvas refresh incomplete: {error}"
            ));
        }
        self.refresh_item_catalog()?;
        if session_edit {
            if place_edit {
                // Verify entire record independently at the acknowledged
                // revision, not just the historical-place inspection summary.
                let expected = self
                    .editor_record
                    .as_ref()
                    .ok_or("Missing accepted session place result.")?;
                let EditorTarget::Session { id } = &expected.target else {
                    return Err("Missing accepted session identity.".into());
                };
                let id = id.clone();
                let expected_raw = expected.record.clone();
                let expected_rev = expected.revision;
                let checked = self.host()?.session(&id);
                match checked {
                    Ok(record)
                        if record.revision == expected_rev && record.record == expected_raw => {}
                    _ => {
                        self.host()?
                            .require_reconcile("session place full record refresh");
                        return Err("Session place applied; full session readback differs or is unavailable. Reconcile without retry.".into());
                    }
                }
            }
            if let Err(e) = self.refresh_session_places() {
                if place_edit {
                    self.host()?
                        .require_reconcile("session place inspection refresh");
                }
                return Err(format!(
                    "Session applied; place inspection unavailable: {e}"
                ));
            }
            if place_edit
                && self
                    .editor_record
                    .as_ref()
                    .is_none_or(|r| r.places_inspection.is_none())
            {
                self.host()?
                    .require_reconcile("session place inspection refresh");
                return Err(
                    "Session place applied; exact follow-up inspection unavailable.".into(),
                );
            }
        }
        if thread_update {
            self.refresh_thread_origin()
                .map_err(|e| format!("Thread applied; origin inspection unavailable: {e}"))?;
        }
        if card_owner_update {
            self.refresh_public_card()?;
        }
        self.status = if place_edit {
            "Session place edit applied privately; Save separately. Party and Presenter unchanged."
        } else if capture {
            "Private note captured in the working session. Save separately; nothing published."
        } else {
            "Record applied to working campaign; save before publishing changes."
        }
        .into();
        Ok(())
    }

    pub fn catalog_scope(&self, pane_id: Id, tab_id: Id) -> Option<CatalogScope> {
        let w = self.workspace.as_ref()?;
        let scope = CatalogScope {
            campaign_id: w.campaign_id.clone(),
            layout_id: w.state.active_layout,
            pane_id,
            tab_id,
        };
        scope.tab(self)?;
        Some(scope)
    }
    fn checkpoint_catalog_scroll(&mut self, scroll: CatalogScroll) -> Result<(), String> {
        let Some(tab) = scroll.scope.tab(self) else {
            return Ok(());
        };
        let mut position = tab.position.clone();
        if (position.scroll_x - scroll.x).abs() < 0.5 && (position.scroll_y - scroll.y).abs() < 0.5
        {
            return Ok(());
        }
        position.scroll_x = scroll.x;
        position.scroll_y = scroll.y;
        self.apply_workspace(WorkspaceAction::SetPosition {
            tab_id: scroll.scope.tab_id,
            position,
        })
    }
    fn checkpoint_directory_scroll(&mut self, scroll: DirectoryScroll) -> Result<(), String> {
        scroll
            .scope
            .tab(self)
            .ok_or("Directory scroll scope changed; no stale checkpoint applied.")?;
        let prior = self.workspace.clone().ok_or("Workspace unavailable.")?;
        self.workspace = Some(scroll.apply(&prior, self.host()?)?);
        Ok(())
    }
    pub fn catalog_preferences(
        &mut self,
        scope: CatalogScope,
        filter: Option<String>,
        prefs: Option<crate::workspace::CatalogPosition>,
    ) -> Result<(), String> {
        let mut position = scope
            .tab(self)
            .ok_or("Catalog tab changed.")?
            .position
            .clone();
        if let Some(filter) = filter {
            if filter.len() > 1024 {
                return Err("Catalog search exceeds 1024 bytes.".into());
            }
            position.filter = filter;
        }
        if let Some(prefs) = prefs {
            position.catalog = Some(prefs);
        }
        self.workspace_action(WorkspaceAction::SetPosition {
            tab_id: scope.tab_id,
            position,
        })
    }
    pub fn open_catalog_item(
        &mut self,
        scope: CatalogScope,
        item_id: String,
    ) -> Result<(), String> {
        if self.draft_dirty() {
            return Err("Apply or discard the current record draft first.".into());
        }
        scope.tab(self).ok_or("Catalog tab changed.")?;
        let pane_id = scope.pane_id;
        let tab_id = scope.tab_id;
        self.refresh_item_catalog()?;
        let tab = scope.tab(self).ok_or("Catalog tab changed.")?;
        let status = self.workspace.as_ref().ok_or("No workspace.")?;
        if !self
            .item_catalog
            .as_ref()
            .is_some_and(|c| c.items.iter().any(|i| i.id == item_id))
        {
            return Err("Item is no longer active.".into());
        }
        let mut position = tab.position.clone();
        if item_id.len() <= 256 {
            position.selected_record_id = Some(item_id.clone());
        }
        let detail = status.state.working.tree.item_detail_pane(pane_id);
        self.workspace_action(WorkspaceAction::SetPosition { tab_id, position })?;
        let destination = Destination::Record {
            record_kind: RecordKind::Item,
            record_id: item_id,
        };
        self.workspace_action(WorkspaceAction::Open {
            destination: destination.clone(),
            pane_id: Some(detail.unwrap_or(pane_id)),
        })?;
        if detail.is_none() {
            let Some(status) = self.workspace.as_ref() else {
                return Ok(());
            };
            if status.state.working.focused_pane == pane_id
                && let Some(focused) = status.focused_tab()
                && focused.destination == destination
            {
                self.workspace_action(WorkspaceAction::Split {
                    tab_id: focused.id,
                    target_pane_id: pane_id,
                    axis: crate::workspace::Axis::Horizontal,
                    side: crate::workspace::Side::After,
                })?;
            }
        }
        Ok(())
    }
    pub fn create_story(&mut self, kind: RecordKind, title: String) -> Result<(), String> {
        if self.draft_dirty() {
            return Err("Apply or discard the current record draft first.".into());
        }
        let revision = self.revision;
        let campaign_id = self
            .campaign
            .as_ref()
            .ok_or("No campaign open.")?
            .id
            .clone();
        let response = match kind {
            RecordKind::Session => self.host()?.create_session(&title, revision)?,
            RecordKind::Thread => self.host()?.create_thread(&title, revision)?,
            RecordKind::Item => self.host()?.create_item(&title, revision)?,
            _ => return Err("Unsupported story record kind.".into()),
        };
        let Some(id) = response
            .record
            .get("id")
            .and_then(serde_json::Value::as_str)
            .filter(|id| !id.trim().is_empty())
            .map(str::to_owned)
        else {
            self.host()?.require_reconcile("story record creation");
            return Err("Created record acknowledgement lacks identity.".into());
        };
        if response.revision != revision.saturating_add(1)
            || response
                .record
                .get(if kind == RecordKind::Item {
                    "name"
                } else {
                    "title"
                })
                .and_then(serde_json::Value::as_str)
                != Some(title.trim())
        {
            self.host()?.require_reconcile("story record creation");
            return Err("Unexpected record creation acknowledgement; reconcile explicitly.".into());
        }
        self.revision = response.revision;
        self.campaign_dirty = true;
        let snapshot = self
            .host()?
            .inspect()
            .map_err(|error| format!("Record created; refresh incomplete: {error}"))?;
        if snapshot.revision != self.revision
            || snapshot.campaign.as_ref().map(|c| c.id.as_str()) != Some(campaign_id.as_str())
        {
            self.host()?
                .require_reconcile("story record creation refresh");
            return Err("Record created; campaign refresh identity mismatch.".into());
        }
        self.accept_snapshot(snapshot, false);
        if kind == RecordKind::Item
            && let Some(workspace) = &self.workspace
            && let Some(tab) = workspace.focused_tab()
            && matches!(
                tab.destination,
                Destination::Directory {
                    directory: crate::workspace::DirectoryKind::Items
                }
            )
        {
            let scope = self
                .catalog_scope(workspace.state.working.focused_pane, tab.id)
                .ok_or("Catalog tab changed")?;
            self.open_catalog_item(scope, id)?;
            self.status = "Item created in the working campaign. Save to persist.".into();
            return Ok(());
        }
        self.workspace_action(WorkspaceAction::Open {
            destination: Destination::Record {
                record_kind: kind,
                record_id: id,
            },
            pane_id: None,
        })?;
        self.status = "Story record created in the working campaign. Save to persist.".into();
        Ok(())
    }

    pub fn create_dossier(&mut self, kind: DossierKind, name: String) -> Result<(), String> {
        if self.draft_dirty() {
            return Err("Apply or discard the current record draft first.".into());
        }
        let revision = self.revision;
        let result = self.host()?.create_dossier(kind, &name, revision)?;
        self.revision = result.revision;
        self.campaign_dirty = true;
        let id = result
            .record
            .get("id")
            .and_then(serde_json::Value::as_str)
            .ok_or("Created record lacks identity.")?
            .to_owned();
        let snapshot = self
            .host()?
            .inspect()
            .map_err(|error| format!("Record created; refresh incomplete: {error}"))?;
        self.accept_snapshot(snapshot, false);
        self.workspace_action(WorkspaceAction::Open {
            destination: Destination::Record {
                record_kind: match kind {
                    DossierKind::Location => RecordKind::Location,
                    DossierKind::Faction => RecordKind::Faction,
                },
                record_id: id,
            },
            pane_id: None,
        })?;
        self.status = "Record created. Save before staging it in Presenter.".into();
        Ok(())
    }

    fn query_map_ruler(&mut self, request: RulerRequest) -> Result<(), String> {
        let id = &request.identity;
        if self
            .campaign
            .as_ref()
            .is_none_or(|c| c.id != id.campaign_id || c.is_archived("map", &id.map_id))
            || self.revision != id.revision
            || self.focused_editor_target()
                != Some(EditorTarget::Map {
                    id: id.map_id.clone(),
                })
            || self.active_map.as_ref().is_none_or(|m| {
                m.record.id != id.map_id || m.canvas.scene().revision() != id.revision
            })
        {
            return Err("Ruler map identity or revision changed.".into());
        }
        let result = self.host()?.map_measure_display(&request)?;
        if !request.matches(&id.campaign_id, &result) {
            return Err("Unexpected ruler response; no authoring change.".into());
        }
        self.map_measure_ack = Some((request, result));
        self.status =
            "Read-only artwork ruler measured by the host; no campaign or Presenter change.".into();
        Ok(())
    }

    fn map_authoring_history(&mut self, redo: bool) -> Result<(), String> {
        if self.draft_dirty() || self.map_label_dirty() {
            return Err("Confirm or discard local drafts before campaign Undo/Redo.".into());
        }
        let cid = self.campaign.as_ref().ok_or("No campaign.")?.id.clone();
        let prior = self.revision;
        let before = self.host()?.history_status()?;
        if before.revision != prior || before.history.cursor > before.history.length {
            return Err("History identity or revision changed.".into());
        }
        let (allowed, label, new_cursor) = if redo {
            (
                before.history.can_redo,
                before.history.redo_label.as_deref(),
                before.history.cursor.checked_add(1),
            )
        } else {
            (
                before.history.can_undo,
                before.history.undo_label.as_deref(),
                before.history.cursor.checked_sub(1),
            )
        };
        if !allowed || label.is_none() || new_cursor.is_none_or(|n| n > before.history.length) {
            return Err("No available campaign history step.".into());
        }
        // This is explicitly the campaign's last authoring command, not an
        // optimistic local map operation or a targeted history rewrite.
        let step = self.host()?.history_step(redo, prior)?;
        if step.revision != prior.checked_add(1).ok_or("Revision exhausted.")?
            || Some(step.label.as_str()) != label
            || Some(step.history.cursor) != new_cursor
            || step.history.length != before.history.length
        {
            self.host()?
                .require_reconcile(if redo { "history.redo" } else { "history.undo" });
            return Err("Unexpected history acknowledgement; reconcile explicitly.".into());
        }
        self.revision = step.revision;
        self.campaign_dirty = true;
        let snapshot = match self.host()?.inspect() {
            Ok(s) => s,
            Err(e) => {
                self.host()?.require_reconcile("history refresh");
                return Err(format!(
                    "History step acknowledged; refresh incomplete: {e}"
                ));
            }
        };
        if snapshot.revision != self.revision
            || snapshot.path != self.active_path
            || snapshot.campaign.as_ref().map(|c| c.id.as_str()) != Some(cid.as_str())
        {
            self.host()?.require_reconcile("history refresh");
            return Err("History acknowledged; campaign refresh differed.".into());
        }
        self.accept_snapshot(snapshot, false);
        if let Err(e) = self.refresh_maps().and_then(|_| self.refresh_workspace()) {
            self.host()?.require_reconcile("history refresh");
            return Err(format!(
                "History step acknowledged; directory/workspace refresh incomplete: {e}"
            ));
        }
        self.status = format!(
            "{}: {}. Save to persist; Presenter unchanged.",
            if redo { "Redid" } else { "Undid" },
            step.label
        );
        Ok(())
    }

    fn maps_focused(&self) -> bool {
        self.workspace
            .as_ref()
            .and_then(|w| w.focused_tab())
            .is_some_and(|tab| {
                matches!(
                    tab.destination,
                    Destination::Directory {
                        directory: crate::workspace::DirectoryKind::Maps
                    }
                )
            })
    }

    fn scenes_focused(&self) -> bool {
        self.workspace
            .as_ref()
            .and_then(|w| w.focused_tab())
            .is_some_and(|t| {
                matches!(
                    t.destination,
                    Destination::Directory {
                        directory: crate::workspace::DirectoryKind::Scenes
                    }
                )
            })
    }
    pub(crate) fn saved_map_sources(&self) -> Option<&[(String, String)]> {
        let (campaign_id, entries) = self.saved_map_sources.as_ref()?;
        (self.campaign.as_ref()?.id == *campaign_id).then_some(entries.as_slice())
    }
    pub(crate) fn saved_scene_sources(&self) -> Option<&[crate::client::SceneRegistryEntry]> {
        let (campaign_id, entries) = self.saved_scene_sources.as_ref()?;
        (self.campaign.as_ref()?.id == *campaign_id).then_some(entries.as_slice())
    }
    fn refresh_scene_directory(&mut self) -> Result<(), String> {
        if !self.scenes_focused() {
            self.scene_directory = None;
            return Ok(());
        }
        if self
            .scene_directory
            .as_ref()
            .is_some_and(|d| d.revision == self.revision)
        {
            return Ok(());
        }
        self.scene_directory = None;
        let result = self.host()?.scenes()?;
        result.validate(self.revision)?;
        let campaign = self.campaign.as_ref().ok_or("No campaign.")?;
        let active = campaign
            .scenes
            .iter()
            .filter(|s| !campaign.is_archived("scene", &s.id))
            .collect::<Vec<_>>();
        if active.len() != result.scenes.len()
            || !result.scenes.iter().all(|s| {
                active.iter().any(|a| {
                    a.id == s.id
                        && a.gm_name == s.gm_name
                        && a.public_title == s.public_title
                        && a.width == s.width
                        && a.height == s.height
                })
            })
        {
            return Err("Scene library differs from accepted campaign registry.".into());
        }
        self.scene_directory = Some(result);
        Ok(())
    }
    fn apply_scene_draft(&mut self, submission: scene_editor::Submission) -> Result<(), String> {
        let campaign = self.campaign.as_ref().ok_or("No campaign.")?;
        let cid = campaign.id.clone();
        let existing = campaign
            .scenes
            .iter()
            .map(|s| s.id.clone())
            .collect::<Vec<_>>();
        let target = submission
            .guard
            .scene_id
            .as_ref()
            .map(|id| EditorTarget::Scene { id: id.clone() });
        if submission.guard.campaign_id != cid
            || submission.guard.expected_revision != self.revision
            || match &target {
                Some(t) => {
                    t.is_archived(campaign) || self.focused_editor_target().as_ref() != Some(t)
                }
                None => !self.scenes_focused(),
            }
        {
            return Err("Scene draft identity or focus changed.".into());
        }
        let response = self.host()?.apply_scene(&submission)?;
        let ack = match submission.verify_ack(&cid, response, &existing) {
            Ok(ack) => ack,
            Err(error) => {
                self.host()?.require_reconcile(submission.method());
                return Err(error);
            }
        };
        let accepted = ack.accepted.clone();
        let id = accepted.record().id.clone();
        let revision = ack.revision;
        self.campaign_dirty |= self.revision != revision;
        self.revision = revision;
        self.external_draft_dirty = false;
        // Retain immutable ack before any independent inspect/focus refresh.
        self.scene_ack = Some(ack);
        if let Some(target) = target {
            self.editor_record = Some(AcceptedEditor {
                campaign_id: cid.clone(),
                target,
                revision,
                record: serde_json::to_value(accepted.record()).map_err(|e| e.to_string())?,
                item_fields: None,
                origin_inspection: None,
                places_inspection: None,
                public_card_inspection: None,
            });
            self.scene_verified = Some(accepted.clone());
        }
        self.scene_directory = None;
        let snapshot = match self.host()?.inspect() {
            Ok(s) => s,
            Err(e) => {
                self.host()?.require_reconcile("scene refresh");
                return Err(format!("Scene applied; refresh incomplete: {e}"));
            }
        };
        if snapshot.revision != revision
            || snapshot.path != self.active_path
            || snapshot.dirty != self.campaign_dirty
            || !snapshot.campaign.as_ref().is_some_and(|c| {
                c.id == cid
                    && !c.is_archived("scene", &id)
                    && c.scenes.iter().any(|s| {
                        s.id == id
                            && s.gm_name == accepted.record().gm_name
                            && s.public_title == accepted.record().public_title
                            && s.width == accepted.record().width
                            && s.height == accepted.record().height
                    })
            })
        {
            self.host()?.require_reconcile("scene refresh");
            return Err("Scene applied; registry refresh inconsistent.".into());
        }
        self.accept_snapshot(snapshot, false);
        if submission.guard.scene_id.is_none() {
            if let Err(e) = self.workspace_action(WorkspaceAction::Open {
                destination: Destination::Record {
                    record_kind: RecordKind::Scene,
                    record_id: id.clone(),
                },
                pane_id: None,
            }) {
                self.host()?.require_reconcile("scene workspace refresh");
                return Err(format!("Scene created; opening tab incomplete: {e}"));
            }
            if self.focused_editor_target() != Some(EditorTarget::Scene { id: id.clone() })
                || self
                    .scene_verified
                    .as_ref()
                    .is_none_or(|actual| actual.record() != accepted.record())
            {
                self.host()?.require_reconcile("scene workspace refresh");
                return Err(
                    "Scene created; focused Scene readback differed from acknowledgement.".into(),
                );
            }
        } else {
            let exact = match self.host()?.scene(&id) {
                Ok(result) => result.revision == revision && result.scene == *accepted.record(),
                Err(e) => {
                    self.host()?.require_reconcile("scene readback");
                    return Err(format!("Scene applied; readback incomplete: {e}"));
                }
            };
            if !exact {
                self.host()?.require_reconcile("scene readback");
                return Err("Scene applied; exact readback mismatch.".into());
            }
            if let Err(e) = self.refresh_scene_directory() {
                self.host()?.require_reconcile("scene directory refresh");
                return Err(e);
            }
        }
        self.status =
            "Scene cue applied to working campaign. Save, then deliberately stage to present."
                .into();
        Ok(())
    }

    fn create_map_from_draft(&mut self, submission: MapCreateSubmission) -> Result<(), String> {
        let campaign = self.campaign.as_ref().ok_or("No campaign.")?;
        let cid = campaign.id.clone();
        let existing: Vec<String> = campaign.maps.iter().map(|map| map.id.clone()).collect();
        if !self.maps_focused()
            || submission.guard.campaign_id != cid
            || submission.guard.expected_revision != self.revision
        {
            return Err("Map create draft campaign or focus changed.".into());
        }
        let response = self.host()?.create_map(&submission)?;
        if !submission.matches_allocated_ack(
            &cid,
            response.revision,
            &response.raw_map,
            existing.iter().map(String::as_str),
        ) {
            self.host()?.require_reconcile("map.create");
            return Err("Map create acknowledgement differed from the submitted draft; reconcile explicitly.".into());
        }
        let id = response.map.id.clone();
        self.revision = response.revision;
        self.campaign_dirty = true;
        self.external_draft_dirty = false;
        let expected_raw = response.raw_map.clone();
        self.map_created = Some((submission, response.revision, response.raw_map));
        let snapshot = match self.host()?.inspect() {
            Ok(s) => s,
            Err(error) => {
                self.host()?.require_reconcile("map.create refresh");
                return Err(format!("Map created; campaign refresh incomplete: {error}"));
            }
        };
        if snapshot.revision != self.revision
            || snapshot.path != self.active_path
            || !snapshot.dirty
            || !snapshot.campaign.as_ref().is_some_and(|c| {
                c.id == cid && c.maps.iter().any(|m| m.id == id) && !c.is_archived("map", &id)
            })
        {
            self.host()?.require_reconcile("map.create refresh");
            return Err("Map created but campaign refresh differed; reconcile.".into());
        }
        self.accept_snapshot(snapshot, false);
        if let Err(error) = self.refresh_maps() {
            self.host()?.require_reconcile("map.create refresh");
            return Err(format!(
                "Map created; map directory refresh incomplete: {error}"
            ));
        }
        if !self.map_directory.iter().any(|m| {
            m.id == id
                && m.name == response.map.name
                && m.width == response.map.width
                && m.height == response.map.height
        }) {
            self.host()?.require_reconcile("map.create directory");
            return Err("Created map missing or inconsistent in refreshed directory.".into());
        }
        if let Err(error) = self.workspace_action(WorkspaceAction::Open {
            destination: Destination::map(id.clone()),
            pane_id: None,
        }) {
            self.host()?
                .require_reconcile("map.create workspace refresh");
            return Err(format!("Map created; opening tab incomplete: {error}"));
        }
        if self
            .workspace
            .as_ref()
            .and_then(|w| w.focused_tab())
            .and_then(|t| t.destination.map_id())
            == Some(id.as_str())
            && self.active_map.as_ref().is_none_or(|map| {
                map.raw_record != expected_raw || map.canvas.scene().revision() != self.revision
            })
        {
            self.active_map = None;
            self.editor_record = None;
            self.host()?.require_reconcile("map.create raw refresh");
            return Err(
                "Created map acknowledged, but same-revision map readback differs; reconcile."
                    .into(),
            );
        }
        self.status =
            "Map created in working campaign. Save to persist; no player visibility changed."
                .into();
        Ok(())
    }

    pub fn refresh_maps(&mut self) -> Result<(), String> {
        if self.campaign.is_none() {
            self.map_directory.clear();
            return Ok(());
        }
        let result = self.host()?.map_list()?;
        if result.revision != self.revision {
            return Err("Map list revision does not match accepted campaign.".into());
        }
        self.map_directory = result.maps;
        Ok(())
    }

    fn sync_map_focus(&mut self, tab: Option<&Tab>, layout_id: Id) -> Result<(), String> {
        let Some((tab, id)) = tab.and_then(|tab| tab.destination.map_id().map(|id| (tab, id)))
        else {
            self.active_map = None;
            return Ok(());
        };
        if !self
            .campaign
            .as_ref()
            .is_some_and(|c| c.maps.iter().any(|m| m.id == id) && !c.is_archived("map", id))
        {
            self.active_map = None;
            return Ok(());
        }
        let same = self.active_map.as_ref().is_some_and(|map| {
            map.tab_id == tab.id && map.layout_id == layout_id && map.canvas.scene().map_id() == id
        });
        if same {
            if self
                .active_map
                .as_ref()
                .is_some_and(|map| map.canvas.scene().revision() != self.revision)
            {
                self.refresh_active_map()?;
            }
            if self
                .pending_camera
                .as_ref()
                .is_none_or(|pending| pending.scope.tab_id != tab.id)
                && let Some(map) = self.active_map.as_mut()
            {
                // Null is a meaningful reset to fit, not an instruction to keep stale zoom.
                map.canvas
                    .set_camera(tab.position.camera.unwrap_or_default());
            }
            return Ok(());
        }
        self.active_map = None;
        let response = self.host()?.map(id)?;
        let tokens = self.host()?.tokens(id)?;
        if response.revision != self.revision || response.map.id != id {
            return Err("Focused map identity/revision mismatch.".into());
        }
        self.active_map = Some(ActiveMap::new(
            tab.id,
            layout_id,
            response,
            tokens,
            self.active_path.as_deref(),
            tab.position.camera,
        )?);
        Ok(())
    }

    fn refresh_active_map(&mut self) -> Result<(), String> {
        self.refresh_active_map_exact(None)
    }
    fn refresh_active_map_exact(
        &mut self,
        expected: Option<&serde_json::Value>,
    ) -> Result<(), String> {
        let id = self
            .active_map
            .as_ref()
            .ok_or("No active map.")?
            .record
            .id
            .clone();
        let response = self.host()?.map(&id)?;
        let tokens = self.host()?.tokens(&id)?;
        if response.revision != self.revision
            || response.map.id != id
            || expected.is_some_and(|raw| raw != &response.raw_map)
        {
            return Err("Focused map identity/revision mismatch.".into());
        }
        self.active_map.as_mut().ok_or("No active map.")?.replace(
            response,
            tokens,
            self.active_path.as_deref(),
        )?;
        self.accept_active_map_editor();
        Ok(())
    }

    fn accept_active_map_editor(&mut self) {
        if let (Some(c), Some(map)) = (&self.campaign, &self.active_map)
            && map.canvas.scene().revision() == self.revision
        {
            self.editor_record = Some(AcceptedEditor {
                campaign_id: c.id.clone(),
                target: EditorTarget::Map {
                    id: map.record.id.clone(),
                },
                revision: self.revision,
                record: map.raw_record.clone(),
                item_fields: None,
                origin_inspection: None,
                places_inspection: None,
                public_card_inspection: None,
            });
        }
    }

    fn map_camera_scope(&self, host_generation: u64) -> Option<CameraScope> {
        let map = self.active_map.as_ref()?;
        let campaign = self.campaign.as_ref()?;
        let workspace = self.workspace.as_ref()?;
        if map.canvas.scene().revision() != self.revision
            || campaign.is_archived("map", &map.record.id)
            || workspace.campaign_id != campaign.id
            || workspace.state.active_layout != map.layout_id
            || !workspace.focused_tab().is_some_and(|tab| {
                tab.id == map.tab_id && tab.destination.map_id() == Some(map.record.id.as_str())
            })
        {
            return None;
        }
        Some(CameraScope {
            host_generation,
            package_path: self.active_path.clone(),
            campaign_id: campaign.id.clone(),
            campaign_revision: self.revision,
            layout_id: map.layout_id,
            tab_id: map.tab_id,
            map_id: map.record.id.clone(),
            mount_epoch: map.mount_epoch,
        })
    }
    pub fn map_event(&mut self, event: CanvasEvent) -> Result<(), String> {
        match event {
            CanvasEvent::CameraChanged(camera) => {
                // Only Model-level tests/helpers use this path. State owns
                // the live latest-only queue and exact host generation.
                let scope = self.map_camera_scope(0).ok_or("No accepted focused map.")?;
                self.pending_camera = Some(PendingCamera { scope, camera });
                Ok(())
            }
            CanvasEvent::SelectionChanged(_) => {
                self.active_map
                    .as_mut()
                    .ok_or("No active map.")?
                    .refresh_label();
                Ok(())
            }
            CanvasEvent::TokenPreviewRequested(proposal) => {
                self.active_map
                    .as_mut()
                    .ok_or("No active map.")?
                    .refresh_label();
                let result = match self
                    .host()
                    .and_then(|host| host.token_preview(&proposal))
                    .and_then(|result| result.into_preview())
                {
                    Ok(result) => result,
                    Err(error) => {
                        self.active_map.as_mut().unwrap().canvas.cancel();
                        return Err(error);
                    }
                };
                if !self
                    .active_map
                    .as_mut()
                    .ok_or("No active map.")?
                    .canvas
                    .install_preview(result)
                {
                    self.active_map.as_mut().unwrap().canvas.cancel();
                    return Err(
                        "Movement preview no longer matches the accepted map; retry the drag."
                            .into(),
                    );
                }
                self.status = "Movement preview verified by host; no token moved yet.".into();
                Ok(())
            }
            CanvasEvent::AnchorMoveRequested(_)
            | CanvasEvent::PlacementClicked(_)
            | CanvasEvent::DisplayGesture { .. } => {
                Err("Use explicit map authoring placement tools.".into())
            }
        }
    }

    #[cfg(test)]
    pub fn zoom_map(&mut self, factor: f64) -> Result<(), String> {
        let map = self.active_map.as_mut().ok_or("No active map.")?;
        let mut camera = map.canvas.camera();
        camera.zoom *= factor;
        if let Some(event) = map.canvas.set_camera(camera) {
            self.map_event(event)?;
        }
        Ok(())
    }

    fn flush_map_camera(&mut self) -> Result<(), String> {
        let Some(pending) = self.pending_camera.take() else {
            return Ok(());
        };
        let result = (|| {
            if self
                .map_camera_scope(pending.scope.host_generation)
                .as_ref()
                != Some(&pending.scope)
            {
                return Err("Map camera mount changed before checkpoint.".into());
            }
            let prior = self.workspace.clone().ok_or("No accepted workspace.")?;
            let accepted = CameraAccepted::from_status(pending.scope.clone(), &prior)?;
            let mut queue = CameraQueue::new(accepted.clone());
            let now = Instant::now();
            queue.record(&pending.scope, pending.camera, now)?;
            let Some(attempt) = queue.begin(&accepted, now, true)? else {
                return Ok(());
            };
            let ack = match self.host()?.workspace_apply(&prior, attempt.action()) {
                Ok(ack) => ack,
                Err(error) => {
                    let host = self.host()?;
                    if host.last_rejection().is_some_and(|e| {
                        !matches!(
                            e.data
                                .as_ref()
                                .and_then(|d| d.get("code"))
                                .and_then(serde_json::Value::as_str),
                            Some("validation" | "storage")
                        )
                    }) {
                        host.require_reconcile("workspace.apply camera checkpoint conflict");
                    }
                    return Err(error);
                }
            };
            if let Err(error) = attempt.validate_ack(&prior, &ack) {
                self.host()?
                    .require_reconcile("workspace.apply camera checkpoint");
                return Err(error);
            }
            self.camera_ack = Some(ack.clone());
            self.workspace = Some(ack);
            Ok(())
        })();
        if result.is_err() {
            // Roll back to the accepted exact tab camera, not a speculative
            // worker result. Invalid success requires explicit reconciliation.
            if let Some(tab) = self
                .workspace
                .as_ref()
                .and_then(WorkspaceStatus::focused_tab)
                && let Some(map) = self.active_map.as_mut()
                && tab.id == map.tab_id
                && map.mount_epoch == pending.scope.mount_epoch
            {
                map.canvas.cancel();
                map.canvas
                    .set_camera(tab.position.camera.unwrap_or_default());
            }
        }
        result
    }

    pub fn commit_map_move(&mut self) -> Result<(), String> {
        if self.draft_dirty() {
            return Err("Apply or discard the map authoring draft first.".into());
        }
        let proposal = self
            .active_map
            .as_mut()
            .ok_or("No active map.")?
            .canvas
            .take_commit()
            .ok_or("No verified token movement to confirm.")?;
        let prior = self.revision;
        let result = self.host()?.move_token(proposal)?;
        self.revision = result.revision;
        self.campaign_dirty |= result.revision != prior;
        self.refresh_active_map()
            .map_err(|error| format!("Token move acknowledged; map refresh incomplete: {error}"))?;
        self.status = if result.moved {
            "Token move committed; save to refresh player output."
        } else {
            "Token stayed at its accepted position."
        }
        .into();
        Ok(())
    }

    pub fn cancel_map_move(&mut self) {
        if let Some(map) = self.active_map.as_mut() {
            map.canvas.cancel();
        }
        self.status = "Movement preview canceled; token unchanged.".into();
    }

    fn accept_map_change(&mut self, response: MapResponse, prior: u64) -> Result<(), String> {
        let id = response.map.id.clone();
        self.revision = response.revision;
        self.campaign_dirty |= response.revision != prior;
        let tokens = self.host()?.tokens(&id)?;
        self.active_map.as_mut().ok_or("No active map.")?.replace(
            response,
            tokens,
            self.active_path.as_deref(),
        )?;
        self.accept_active_map_editor();
        Ok(())
    }

    pub fn paint_map_half(&mut self, right: bool, mode: FogMode) -> Result<(), String> {
        if self.draft_dirty() {
            return Err("Apply or discard the map authoring draft first.".into());
        }
        let id = self
            .active_map
            .as_ref()
            .ok_or("No active map.")?
            .record
            .id
            .clone();
        let prior = self.revision;
        let rect = if right {
            FogRect {
                min: Point::new(0.5, 0.0),
                max: Point::new(1.0, 1.0),
            }
        } else {
            FogRect {
                min: Point::new(0.0, 0.0),
                max: Point::new(0.5, 1.0),
            }
        };
        let response = self.host()?.paint_fog(&id, prior, mode, vec![rect])?;
        self.accept_map_change(response, prior)
            .map_err(|error| format!("Fog edit acknowledged; map refresh incomplete: {error}"))?;
        self.status = "Fog changed in working map; save before publishing.".into();
        Ok(())
    }

    pub fn set_selected_map_visibility(&mut self, visible: bool) -> Result<(), String> {
        if self.draft_dirty() {
            return Err("Apply or discard the map authoring draft first.".into());
        }
        let map = self.active_map.as_ref().ok_or("No active map.")?;
        let key = map.selected_key().ok_or("Select a map marker first.")?;
        let target = VisibilityTarget::from(key);
        let label = if visible
            && !matches!(target, VisibilityTarget::Party {})
            && !map.public_label.text.trim().is_empty()
        {
            Some(map.public_label.text.clone())
        } else {
            None
        };
        let id = map.record.id.clone();
        let prior = self.revision;
        let response = self
            .host()?
            .set_visibility(&id, prior, target, visible, label)?;
        self.accept_map_change(response, prior).map_err(|error| {
            format!("Visibility edit acknowledged; map refresh incomplete: {error}")
        })?;
        self.active_map.as_mut().unwrap().refresh_label();
        self.status = "Marker visibility changed; save before publishing.".into();
        Ok(())
    }

    fn apply_sidebar(&mut self, scope: sidebar::Scope, preference: Sidebar) -> Result<(), String> {
        let prior = self
            .workspace
            .clone()
            .ok_or("Workspace snapshot unavailable.")?;
        if !scope.matches(&prior)
            || self.campaign.as_ref().map(|c| c.id.as_str()) != Some(scope.campaign_id.as_str())
            || self.revision != scope.campaign_revision
            || self.active_path != scope.path
        {
            return Err("Sidebar campaign scope changed.".into());
        }
        if scope.mode == shell::Mode::Presenter {
            let supported = self.host()?.supports_presenter_sidebar()?;
            self.presenter_sidebar_support = Some(supported);
            if !supported {
                return Err("This host does not support independent Presenter sidebar preferences; default retained.".into());
            }
        }
        let before: serde_json::Value = self
            .host()?
            .call("workspace.status", serde_json::json!({}))?;
        let expected = scope.expected(&before, preference)?;
        let ack = self
            .host()?
            .workspace_apply_raw(&prior, scope.action(preference))?;
        let result = (|| {
            if ack != expected {
                return Err("Unexpected sidebar checkpoint acknowledgement.".to_owned());
            }
            let fresh: serde_json::Value = self
                .host()?
                .call("workspace.status", serde_json::json!({}))?;
            if fresh != ack {
                return Err("Sidebar checkpoint readback mismatch.".into());
            }
            serde_json::from_value::<WorkspaceStatus>(fresh)
                .map_err(|_| "Unsupported sidebar checkpoint result.".into())
        })();
        match result {
            Ok(updated) => {
                self.workspace = Some(updated);
                self.status = "Sidebar preference checkpointed; player output unchanged.".into();
                Ok(())
            }
            Err(error) => {
                self.host()?
                    .require_reconcile("workspace.apply sidebar checkpoint");
                Err(error)
            }
        }
    }
    fn apply_workspace(&mut self, action: WorkspaceAction) -> Result<(), String> {
        let id = self
            .campaign
            .as_ref()
            .ok_or("No campaign open.")?
            .id
            .clone();
        let status = self
            .workspace
            .clone()
            .ok_or("Workspace state unavailable.")?;
        if status.campaign_id != id {
            return Err("Workspace belongs to a different campaign.".into());
        }
        match self.host()?.workspace_apply(&status, action) {
            Ok(updated) => self.adopt_workspace(updated),
            Err(error) => {
                if error.contains("Workspace revision does not match") {
                    // Refresh but never silently retry a rejected mutation.
                    let _ = self.refresh_workspace();
                }
                Err(error)
            }
        }
    }

    pub fn workspace_action(&mut self, action: WorkspaceAction) -> Result<(), String> {
        self.check_workspace_draft(&action)?;
        if let Some(label) = action.confirmation_label() {
            self.pending_workspace = Some(action);
            self.status = label.into();
            return Ok(());
        }
        self.execute_workspace_action(action)
    }

    fn check_workspace_draft(&mut self, action: &WorkspaceAction) -> Result<(), String> {
        if action.may_change_focus() && self.map_label_dirty() {
            return Err("Apply or discard the proposed map marker label before navigating.".into());
        }
        self.flush_workspace_resize()?;
        self.flush_map_camera()?;
        if action.may_change_focus() && self.draft_dirty() {
            return Err(
                "Apply or discard the current record draft before changing tabs or layouts.".into(),
            );
        }
        Ok(())
    }

    fn execute_workspace_action(&mut self, action: WorkspaceAction) -> Result<(), String> {
        self.check_workspace_draft(&action)?;
        // The core decides whether a navigation/reopen crosses a dirty named
        // layout, including skipping unavailable destinations. Ask for an
        // explicit disposition only if the authoritative action requires it.
        match self.apply_workspace(action.clone()) {
            Ok(()) => {
                self.pending_workspace = None;
                self.status = "GM workspace updated; Presenter output unchanged.".into();
                Ok(())
            }
            Err(error)
                if error.contains("Current workspace layout has unsaved changes")
                    && action
                        .clone()
                        .with_disposition(Disposition::KeepEditing)
                        .is_some() =>
            {
                self.pending_workspace = Some(action);
                self.status = "Choose Save layout, Discard layout changes, or Keep editing.".into();
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    pub fn confirm_workspace(&mut self, disposition: Disposition) -> Result<(), String> {
        let action = self
            .pending_workspace
            .clone()
            .ok_or("No pending workspace switch.")?;
        if let Some(transition) = action.clone().with_disposition(disposition) {
            return self.execute_workspace_action(transition);
        }
        if action.confirmation_label().is_some() {
            if disposition == Disposition::KeepEditing {
                self.pending_workspace = None;
                self.status = "Layout operation canceled; working arrangement retained.".into();
                return Ok(());
            }
            if disposition == Disposition::Save {
                return self.execute_workspace_action(action);
            }
        }
        Err("Invalid workspace decision.".into())
    }

    pub fn split_ratio(&self, split_id: Id, accepted: f64) -> f32 {
        self.pending_resize
            .as_ref()
            .filter(|pending| pending.split_id == split_id)
            .map_or(accepted as f32, |pending| pending.ratio)
    }

    fn preview_split_resize(&mut self, split_id: Id, ratio: f32) {
        if self
            .pending_resize
            .as_ref()
            .is_some_and(|pending| pending.split_id != split_id)
        {
            self.report(Self::flush_workspace_resize);
        }
        self.pending_resize = Some(PendingResize {
            split_id,
            ratio: ratio.clamp(0.05, 0.95),
            due: self.workspace_clock + 0.15,
        });
        // Local visual feedback during drag. Coalesce a burst of divider
        // movement into the final semantic resize instead of writing on every
        // pointer event. The pending ratio is flushed before another action.
    }

    fn flush_workspace_resize(&mut self) -> Result<(), String> {
        let Some(pending) = self.pending_resize.take() else {
            return Ok(());
        };
        let accepted = self
            .workspace
            .as_ref()
            .and_then(|status| status.state.working.tree.split_ratio(pending.split_id));
        if accepted.is_some_and(|ratio| (ratio - f64::from(pending.ratio)).abs() < 1e-6) {
            return Ok(());
        }
        self.apply_workspace(WorkspaceAction::Resize {
            split_id: pending.split_id,
            ratio: f64::from(pending.ratio),
        })
    }

    pub fn layer_guard(&self) -> Option<LayerGuard> {
        let status = self.presenter.as_ref()?;
        (self.campaign.as_ref()?.id == status.campaign_id).then(|| LayerGuard {
            campaign_id: status.campaign_id.clone(),
            presentation_revision: status.presentation_revision,
        })
    }

    pub(crate) fn saved_card_title(&self, target: &cards::Target) -> Option<&str> {
        let kind = match target.kind {
            cards::Kind::Item => "item",
            cards::Kind::Thread => "thread",
        };
        if self.campaign.as_ref().is_none_or(|c| {
            c.is_archived(kind, &target.id)
                || match target.kind {
                    cards::Kind::Item => !c.items.iter().any(|record| record.id == target.id),
                    cards::Kind::Thread => !c.threads.iter().any(|record| record.id == target.id),
                }
        }) {
            return None;
        }
        let selection = match target.kind {
            cards::Kind::Item => SpotlightSelection::Item {
                item_id: target.id.clone(),
            },
            cards::Kind::Thread => SpotlightSelection::Thread {
                thread_id: target.id.clone(),
            },
        };
        self.saved_presenter_sources()?
            .iter()
            .find(|s| s.selection == selection)
            .map(|s| s.name.as_str())
    }
    pub fn saved_presenter_sources(&self) -> Option<&[SavedSource]> {
        self.saved_sources
            .as_ref()?
            .for_campaign(&self.campaign.as_ref()?.id)
    }

    fn validate_layer_sources(&self, action: &LayerAction) -> Result<(), String> {
        let contains = |source: &SpotlightSelection| {
            self.saved_presenter_sources()
                .is_some_and(|sources| sources.iter().any(|entry| &entry.selection == source))
        };
        let valid = match action {
            LayerAction::SetSpotlight { selection } => match selection {
                SpotlightSelection::Item { item_id } => self
                    .saved_card_title(&cards::Target {
                        kind: cards::Kind::Item,
                        id: item_id.clone(),
                    })
                    .is_some(),
                SpotlightSelection::Thread { thread_id } => self
                    .saved_card_title(&cards::Target {
                        kind: cards::Kind::Thread,
                        id: thread_id.clone(),
                    })
                    .is_some(),
                _ => contains(selection),
            },
            LayerAction::SetPresence { settings } => settings.entries.iter().all(|entry| {
                contains(&SpotlightSelection::Npc {
                    npc_id: entry.npc_id.clone(),
                })
            }),
            _ => true,
        };
        if valid {
            Ok(())
        } else {
            Err("Composition source is not in the accepted saved active catalog; refresh or save first.".into())
        }
    }

    fn apply_layers(&mut self, request: LayerRequest) -> Result<(), String> {
        let guard = self.layer_guard().ok_or("Presenter state unavailable.")?;
        if !request.matches(&guard) {
            return Err("Presenter selection changed; retry from the accepted controls.".into());
        }
        self.validate_layer_sources(&request.action)?;
        let status = match self.host()?.apply_layers(&request) {
            Ok(status) => status,
            Err(error) => {
                let _ = self.refresh_presenter();
                return Err(error);
            }
        };
        if status.campaign_id != request.campaign_id
            || !(request.expected_presentation_revision
                ..=request.expected_presentation_revision.saturating_add(1))
                .contains(&status.presentation_revision)
        {
            self.host()?.require_reconcile(LayerRequest::METHOD);
            self.blank_player();
            return Err("Unexpected Presenter layer acknowledgement; refresh explicitly.".into());
        }
        self.adopt_presenter_with_hint(
            status,
            false,
            matches!(request.action, LayerAction::ShowHint {}),
        )
        .map_err(|error| format!("Presenter layer accepted; output refresh incomplete: {error}"))?;
        self.status = if matches!(request.action, LayerAction::TickHint {}) {
            "Available views cue updated.".into()
        } else {
            "Presenter composition updated from saved records.".into()
        };
        Ok(())
    }

    fn bracketed_refresh(
        &mut self,
        generation: u64,
        prior: Option<reconciliation::Baseline>,
    ) -> Result<(), String> {
        let mut observed = prior;
        for _ in 0..3 {
            let before = self.host()?.state_subscribe()?;
            if let Some(accepted) = &observed {
                accepted.validate_successor(&before)?;
            }
            let mut candidate = self.snapshot();
            std::mem::swap(&mut candidate.host, &mut self.host);
            let result = (|| {
                let snapshot = candidate.host()?.inspect()?;
                let switched = candidate.campaign.as_ref().map(|c| &c.id)
                    != snapshot.campaign.as_ref().map(|c| &c.id)
                    || candidate.active_path != snapshot.path;
                candidate.saved_sources = None;
                candidate.saved_map_sources = None;
                candidate.saved_scene_sources = None;
                candidate.accept_snapshot(snapshot, switched);
                candidate.editor_record = None;
                candidate.scene_verified = None;
                candidate.lifecycle_panel = None;
                candidate.read_only_record = None;
                candidate.archive_directory = None;
                candidate.item_catalog = None;
                candidate.scene_directory = None;
                candidate.creature_loaded = None;
                candidate.marker_loaded = None;
                candidate.compound_loaded = None;
                candidate.decorations_loaded = None;
                candidate.knowledge_snapshot = None;
                candidate.player_link_snapshot = None;
                candidate.active_map = None;
                candidate.selected = None;
                candidate.presenter = None;
                candidate.blank_player();
                candidate.refresh_workspace()?;
                candidate.refresh_maps()?;
                candidate.refresh_presenter()?;
                candidate.refresh_record_controls()?;
                let history = if candidate.campaign.is_some() {
                    Some(candidate.host()?.history_status()?.revision)
                } else {
                    None
                };
                let endpoint = match candidate.presenter.as_ref().map(|p| p.status) {
                    Some(Playback::Stopped) => reconciliation::PublicEndpoint::Null,
                    Some(_) => reconciliation::PublicEndpoint::ExactLive,
                    None => {
                        if candidate.host()?.presenter_live()?.is_none() {
                            reconciliation::PublicEndpoint::Null
                        } else {
                            reconciliation::PublicEndpoint::Invalid
                        }
                    }
                };
                let meta = reconciliation::SnapshotMeta {
                    campaign: candidate
                        .campaign
                        .as_ref()
                        .map(|c| reconciliation::ScopedRevision {
                            campaign_id: c.id.clone(),
                            revision: candidate.revision,
                        }),
                    campaign_revision: candidate.revision,
                    dirty: candidate.campaign_dirty,
                    saved: candidate.active_path.is_some(),
                    workspace: candidate.workspace.as_ref().map(|w| {
                        reconciliation::ScopedRevision {
                            campaign_id: w.campaign_id.clone(),
                            revision: w.workspace_revision,
                        }
                    }),
                    history_revision: history,
                    presenter: candidate.presenter.as_ref().map(|p| {
                        (
                            reconciliation::ScopedRevision {
                                campaign_id: p.campaign_id.clone(),
                                revision: p.presentation_revision,
                            },
                            if p.status == Playback::Stopped {
                                reconciliation::Playback::Stopped
                            } else {
                                reconciliation::Playback::LiveOrPaused
                            },
                        )
                    }),
                    public_endpoint: endpoint,
                };
                let after = candidate.host()?.state_subscribe()?;
                let result = reconciliation::validate_bracket(
                    generation, generation, &before, &meta, &after,
                )?;
                Ok::<_, String>((result, after))
            })();
            std::mem::swap(&mut candidate.host, &mut self.host);
            let (result, after) = result?;
            if result == reconciliation::BracketResult::Exact {
                candidate.host_baseline_ack = Some(after);
                candidate.blank_player();
                candidate.status="Host state refreshed from exact authoritative query bracket. No mutation retried.".into();
                std::mem::swap(&mut candidate.host, &mut self.host);
                *self = candidate;
                return Ok(());
            }
            observed = Some(after);
        }
        Err(
            "Host changed during three read-only reconciliation brackets; no snapshot adopted."
                .into(),
        )
    }
    fn refresh_presenter(&mut self) -> Result<(), String> {
        if self.campaign.is_none() {
            self.presenter = None;
            self.presenter_live_map = None;
            self.presenter_next_map = None;
            self.presenter_live_images = PublicCardImages::default();
            self.presenter_next_images = PublicCardImages::default();
            self.hint_deadline = None;
            self.close_player();
            return Ok(());
        }
        let status = match self.host()?.presenter_status() {
            Ok(status) => status,
            Err(error) => {
                self.presenter = None;
                self.presenter_live_map = None;
                self.presenter_next_map = None;
                self.presenter_live_images = PublicCardImages::default();
                self.presenter_next_images = PublicCardImages::default();
                self.hint_deadline = None;
                self.blank_player();
                return Err(error);
            }
        };
        self.adopt_presenter(status, false)
    }

    fn adopt_presenter(
        &mut self,
        status: PresenterStatus,
        open_window: bool,
    ) -> Result<(), String> {
        self.adopt_presenter_with_hint(status, open_window, false)
    }

    fn adopt_presenter_with_hint(
        &mut self,
        status: PresenterStatus,
        open_window: bool,
        explicit_show: bool,
    ) -> Result<(), String> {
        if self.campaign.as_ref().map(|campaign| &campaign.id) != Some(&status.campaign_id) {
            self.presenter = None;
            self.presenter_live_map = None;
            self.presenter_next_map = None;
            self.presenter_live_images = PublicCardImages::default();
            self.presenter_next_images = PublicCardImages::default();
            self.hint_deadline = None;
            self.blank_player();
            return Err("Presenter status belongs to a different campaign.".into());
        }
        if self.presenter.as_ref().is_some_and(|prior| {
            prior.status == Playback::Paused
                && status.status == Playback::Paused
                && (prior.live != status.live
                    || prior.live_selection != status.live_selection
                    || prior.live_layers != status.live_layers
                    || prior.checkpoint_paused != status.checkpoint_paused)
        }) {
            self.host()?
                .require_reconcile("Paused Presenter Live changed");
            self.blank_player();
            return Err(
                "Paused Presenter Live changed unexpectedly; output cleared, reconcile explicitly."
                    .into(),
            );
        }
        if !status
            .tabs
            .valid(&status.next_selection, status.next.viewport())
            || status.live.has_hint() != status.live_hint_remaining_ms.is_some()
            || status.next.has_hint() != status.next_hint_remaining_ms.is_some()
            || status.live_hint_remaining_ms.is_some_and(|ms| ms > 4_000)
            || status.next_hint_remaining_ms.is_some_and(|ms| ms > 4_000)
        {
            self.presenter = Some(status);
            self.presenter_live_map = None;
            self.presenter_next_map = None;
            self.presenter_live_images = PublicCardImages::default();
            self.presenter_next_images = PublicCardImages::default();
            self.hint_deadline = None;
            self.blank_player();
            return Err("Inconsistent Presenter tab/hint metadata; output cleared.".into());
        }
        let fresh_visual_hint = status.status == Playback::Live
            && (explicit_show
                || self.presenter.as_ref().is_none_or(|prior| {
                    prior.status != Playback::Live
                        || prior.live_selection != status.live_selection
                        || !prior.live.has_hint()
                }));
        self.hint_deadline = if status.status == Playback::Live {
            status
                .live_hint_remaining_ms
                .and_then(|ms| Instant::now().checked_add(Duration::from_millis(ms)))
        } else {
            None
        };
        // Always fetch the independent player-safe endpoint. GM status frames
        // are used only for GM previews; never send that status to the player.
        let frame = match self.host()?.presenter_live() {
            Ok(frame) => frame,
            Err(error) => {
                self.presenter = Some(status);
                self.presenter_live_map = None;
                self.presenter_next_map = None;
                self.presenter_live_images = PublicCardImages::default();
                self.presenter_next_images = PublicCardImages::default();
                self.hint_deadline = None;
                self.blank_player();
                return Err(error);
            }
        };
        let consistent = match status.status {
            Playback::Stopped => frame.is_none(),
            _ => frame.as_ref() == Some(&status.live),
        };
        if self.presenter.as_ref().map(|current| current.status) != Some(status.status) {
            // Enter Pause inspecting Next; enter Live/Stopped inspecting Live.
            // A save or stage within the same state preserves an explicit GM
            // preview choice and never changes player output itself.
            self.preview_mode = if status.status == Playback::Paused {
                PreviewMode::Next
            } else {
                PreviewMode::Live
            };
        }
        let raster_result = maps::update_public_raster_pair(
            &mut self.presenter_live_map,
            &mut self.presenter_next_map,
            &status.live,
            &status.next,
        );
        self.presenter_live_images.update(&status.live);
        self.presenter_next_images.update(&status.next);
        self.presenter = Some(status);
        if let Err(error) = raster_result {
            self.presenter_live_map = None;
            self.presenter_next_map = None;
            self.presenter_live_images = PublicCardImages::default();
            self.presenter_next_images = PublicCardImages::default();
            self.hint_deadline = None;
            self.blank_player();
            return Err(error);
        }
        if !consistent {
            self.hint_deadline = None;
            self.blank_player();
            return Err("Inconsistent live frame; player output cleared.".into());
        }
        if let Some(frame) = frame {
            self.publish_player(frame, open_window, fresh_visual_hint)?;
        } else {
            self.close_player();
        }
        Ok(())
    }

    fn selected_stage_selection(&self) -> Result<StageSelection, String> {
        if let Some(tab) = self.workspace.as_ref().and_then(|w| w.focused_tab()) {
            match &tab.destination {
                Destination::Record { .. }
                    if !self.focused_record_scope().is_some_and(|scope| {
                        self.campaign.as_ref().is_some_and(|c| {
                            !c.is_archived(scope.target.kind.wire(), &scope.target.id)
                        })
                    }) =>
                {
                    return Err("Archived or unavailable record cannot be staged.".into());
                }
                Destination::Record {
                    record_kind: RecordKind::Creature | RecordKind::CreatureDefinition,
                    ..
                } => return Err("Creature catalog records are GM only.".into()),
                Destination::Directory { .. } | Destination::Settings {} => {
                    return Err("GM directory cannot be staged as a record.".into());
                }
                _ => {}
            }
        }
        if self
            .workspace
            .as_ref()
            .and_then(|w| w.focused_tab())
            .is_some_and(|t| {
                matches!(
                    t.destination,
                    Destination::Directory {
                        directory: crate::workspace::DirectoryKind::Items
                    }
                )
            })
        {
            return Err("The item catalog is GM-only; use inventory explicitly.".into());
        }

        if let Some(target) = self.focused_editor_target() {
            return Ok(match target {
                EditorTarget::Map { id } => StageSelection::Map { map_id: id },
                EditorTarget::Scene { id } => StageSelection::Scene { scene_id: id },
                EditorTarget::Npc { id } => StageSelection::Npc { npc_id: id },
                EditorTarget::Session { .. } => {
                    return Err(
                        "Session records are GM-only; they are not player selections.".into(),
                    );
                }
                EditorTarget::Thread { id } => StageSelection::Thread { thread_id: id },
                EditorTarget::Item { id } => StageSelection::Item { item_id: id },
                EditorTarget::Dossier {
                    kind: DossierKind::Location,
                    id,
                } => StageSelection::Location { location_id: id },
                EditorTarget::Dossier {
                    kind: DossierKind::Faction,
                    id,
                } => StageSelection::Faction { faction_id: id },
                EditorTarget::Inventory => StageSelection::Inventory {},
            });
        }
        if let Some(map) = &self.active_map {
            return Ok(StageSelection::Map {
                map_id: map.record.id.clone(),
            });
        }
        let id = self
            .selected
            .as_ref()
            .ok_or("Select an NPC first.")?
            .id
            .clone();
        Ok(StageSelection::Npc { npc_id: id })
    }

    fn validate_stage_selection(&self, selection: &StageSelection) -> Result<(), String> {
        if let StageSelection::Map { map_id } = selection
            && !self
                .saved_map_sources()
                .is_some_and(|maps| maps.iter().any(|(id, _)| id == map_id))
        {
            return Err("Select an active saved map; Save or refresh first.".into());
        }
        let identity = match &selection {
            StageSelection::Npc { npc_id } => Some(("npc", npc_id)),
            StageSelection::Location { location_id } => Some(("location", location_id)),
            StageSelection::Faction { faction_id } => Some(("faction", faction_id)),
            StageSelection::Item { item_id } => Some(("item", item_id)),
            StageSelection::Thread { thread_id } => Some(("thread", thread_id)),
            StageSelection::Map { map_id } => Some(("map", map_id)),
            StageSelection::Scene { scene_id } => Some(("scene", scene_id)),
            _ => None,
        };
        if identity.is_some_and(|(kind, id)| {
            self.campaign
                .as_ref()
                .is_some_and(|c| c.is_archived(kind, id))
        }) {
            return Err("Restore archived record before staging.".into());
        }

        if let StageSelection::Scene { scene_id } = &selection
            && !self
                .saved_scene_sources()
                .is_some_and(|sources| sources.iter().any(|s| s.id == *scene_id))
        {
            return Err("Select an active saved Scene; save changes or refresh first.".into());
        }
        let explicit_card = match &selection {
            StageSelection::Item { item_id } => Some(cards::Target {
                kind: cards::Kind::Item,
                id: item_id.clone(),
            }),
            StageSelection::Thread { thread_id } => Some(cards::Target {
                kind: cards::Kind::Thread,
                id: thread_id.clone(),
            }),
            _ => None,
        };
        if explicit_card
            .as_ref()
            .is_some_and(|target| self.saved_card_title(target).is_none())
        {
            return Err("Select an active saved record with an explicitly revealed public card; configure, reveal and Save first.".into());
        }
        let saved_card = match &selection {
            StageSelection::Npc { npc_id } => Some(SpotlightSelection::Npc {
                npc_id: npc_id.clone(),
            }),
            StageSelection::Location { location_id } => Some(SpotlightSelection::Location {
                location_id: location_id.clone(),
            }),
            StageSelection::Faction { faction_id } => Some(SpotlightSelection::Faction {
                faction_id: faction_id.clone(),
            }),
            StageSelection::Item { item_id } => Some(SpotlightSelection::Item {
                item_id: item_id.clone(),
            }),
            StageSelection::Thread { thread_id } => Some(SpotlightSelection::Thread {
                thread_id: thread_id.clone(),
            }),
            _ => None,
        };
        if let Some(card) = saved_card
            && !self
                .saved_presenter_sources()
                .is_some_and(|sources| sources.iter().any(|s| s.selection == card))
        {
            return Err("Select an active saved record; save changes or refresh the saved source catalog first.".into());
        }
        Ok(())
    }
    pub fn stage_selected(&mut self) -> Result<(), String> {
        let selection = self.selected_stage_selection()?;
        self.stage(selection)
    }
    pub fn stage(&mut self, selection: StageSelection) -> Result<(), String> {
        self.validate_stage_selection(&selection)?;
        let status = self.presenter_operation(|host, status| host.stage(status, selection))?;
        self.adopt_presenter(status, false)
            .map_err(|error| format!("Stage accepted; output refresh incomplete: {error}"))?;
        self.status = "Staged saved content. Paused presentations only update Next.".into();
        Ok(())
    }

    fn apply_tabs(&mut self, request: crate::presenter_tabs::Request) -> Result<(), String> {
        let guard = self.layer_guard().ok_or("Presenter unavailable.")?;
        if guard.campaign_id != request.campaign_id
            || guard.presentation_revision != request.expected_presentation_revision
        {
            return Err("Presenter tab action is stale.".into());
        }
        match &request.action {
            crate::presenter_tabs::Action::Open { selection } => {
                self.validate_stage_selection(selection)?
            }
            crate::presenter_tabs::Action::Activate { tab_id } => {
                let selection = &self
                    .presenter
                    .as_ref()
                    .and_then(|p| p.tabs.tabs.iter().find(|tab| tab.id == *tab_id))
                    .ok_or("Presenter tab unavailable.")?
                    .selection;
                self.validate_stage_selection(selection)?;
            }
            _ => {}
        }
        let status = self.host()?.apply_tabs(&request)?;
        let prior = self.presenter.as_ref().ok_or("Presenter unavailable.")?;
        if !request.accepts(prior, &status) {
            self.host()?
                .require_reconcile(crate::presenter_tabs::Request::METHOD);
            self.blank_player();
            return Err("Unexpected Presenter tab acknowledgement; refresh explicitly.".into());
        }
        self.adopt_presenter(status, false).map_err(|error| {
            format!("Presenter tab action accepted; output refresh incomplete: {error}")
        })?;
        self.status = "Presenter tab/framing updated.".into();
        Ok(())
    }

    fn nav_scope_matches(&self, scope: &nav::Scope) -> bool {
        self.active_path.as_ref() == Some(&scope.package_path)
            && self.revision == scope.campaign_revision
            && self
                .campaign
                .as_ref()
                .is_some_and(|c| c.id == scope.campaign_id)
            && self.presenter.as_ref().is_some_and(|p| {
                p.campaign_id == scope.campaign_id
                    && p.presentation_revision == scope.presentation_revision
            })
    }
    fn read_navigation(&mut self) -> Result<nav::Navigation, String> {
        let raw = self
            .host()?
            .call::<_, serde_json::Value>(nav::Navigation::METHOD, serde_json::json!({}))?;
        nav::Navigation::decode(raw)
    }
    fn refresh_navigation(&mut self, scope: nav::Scope) -> Result<(), String> {
        self.presenter_navigation = None;
        if !self.nav_scope_matches(&scope) {
            return Err("Presenter navigation scope changed.".into());
        }
        let navigation = self.read_navigation()?;
        let status = self.presenter.as_ref().ok_or("Presenter unavailable.")?;
        self.presenter_navigation = Some(nav::Snapshot::accept(scope, status, navigation)?);
        Ok(())
    }
    fn navigate_presenter(&mut self, submission: nav::Submission) -> Result<(), String> {
        let scope = submission.scope().clone();
        if !self.nav_scope_matches(&scope) {
            return Err("Presenter navigation scope changed.".into());
        }
        let prior = self.host()?.presenter_status()?;
        let before = self.read_navigation()?;
        if !submission.matches_before(&scope, &prior, &before) {
            return Err("Presenter navigation changed; refresh explicitly.".into());
        }
        let status = self
            .host()?
            .call::<_, PresenterStatus>(nav::Submission::METHOD, submission.params())?;
        let mut next = scope.clone();
        next.presentation_revision = status.presentation_revision;
        let verified = (|| {
            let after = self.read_navigation()?;
            submission.verify(&prior, next, &status, after, |selection| {
                Some(self.validate_stage_selection(selection).is_ok())
            })
        })();
        let snapshot = match verified {
            Ok(snapshot) => snapshot,
            Err(e) => {
                // Keep accepted control metadata for Stop; never publish a
                // status whose semantic acknowledgement/readback failed.
                self.presenter = Some(status);
                self.presenter_navigation = None;
                self.presenter_live_map = None;
                self.presenter_next_map = None;
                self.presenter_live_images = PublicCardImages::default();
                self.presenter_next_images = PublicCardImages::default();
                self.host()?.require_reconcile(nav::Submission::METHOD);
                self.hint_deadline = None;
                self.blank_player();
                return Err(e);
            }
        };
        if let Err(e) = self.adopt_presenter(status, false) {
            self.host()?.require_reconcile(nav::Submission::METHOD);
            self.blank_player();
            return Err(e);
        }
        self.presenter_navigation = Some(snapshot);
        self.status = "Presenter history changed; held Live remains independent.".into();
        Ok(())
    }
    pub fn present(&mut self, action: PresenterAction) -> Result<(), String> {
        if matches!(action, PresenterAction::Stop) {
            return self.stop_presenter();
        }
        if matches!(action, PresenterAction::New) {
            return self.new_presenter();
        }
        let status =
            self.presenter_operation(|host, status| host.presenter_action(status, action))?;
        self.adopt_presenter(status, matches!(action, PresenterAction::Play))
            .map_err(|error| {
                format!("Presenter action accepted; output refresh incomplete: {error}")
            })?;
        self.status = match action {
            PresenterAction::Play => "Player window showing the restored Live frame.",
            PresenterAction::Pause => "Paused. Live stays frozen; saved edits update Next.",
            PresenterAction::Resume => "Resumed. Next published as Live.",
            PresenterAction::Discard => "Discarded Next. The held Live frame is unchanged.",
            PresenterAction::Stop => "Presentation stopped. Checkpoint retained.",
            PresenterAction::New => "Presenter reset to a blank checkpoint.",
        }
        .into();
        Ok(())
    }

    fn presenter_operation(
        &mut self,
        operation: impl FnOnce(&mut Client, &PresenterStatus) -> Result<PresenterStatus, String>,
    ) -> Result<PresenterStatus, String> {
        let id = self
            .campaign
            .as_ref()
            .ok_or("No campaign open.")?
            .id
            .clone();
        let result = (|| {
            let host = self.host()?;
            let status = host.presenter_status()?;
            if status.campaign_id != id {
                return Err("Presenter status belongs to a different campaign.".into());
            }
            operation(host, &status)
        })();
        if result.is_err() {
            // A rejected mutation retains the healthy frame. A decoding or
            // transport failure must instead clear potentially stale output.
            let _ = self.refresh_presenter();
        }
        result
    }

    fn stop_presenter(&mut self) -> Result<(), String> {
        let id = self
            .campaign
            .as_ref()
            .ok_or("No campaign open.")?
            .id
            .clone();
        let stopped = (|| {
            let host = self.host()?;
            let control = host.presenter_control()?;
            if control.campaign_id != id {
                return Err("Presenter status belongs to a different campaign.".into());
            }
            let stopped = host.stop_presenter(&control)?;
            if stopped.campaign_id != id || stopped.status != Playback::Stopped {
                return Err("Presenter Stop acknowledgement inconsistent.".into());
            }
            Ok(stopped)
        })();
        let stopped = match stopped {
            Ok(stopped) => stopped,
            Err(error) => {
                let _ = self.refresh_presenter();
                return Err(error);
            }
        };
        // The mutation is already acknowledged. Clear and record the
        // stopped status before any independent live/checkpoint refresh.
        self.close_player();
        if let Some(status) = self.presenter.as_mut() {
            status.status = Playback::Stopped;
            status.presentation_revision = stopped.presentation_revision;
        }
        match self.host()?.presenter_live() {
            Ok(None) => {}
            Ok(Some(_)) => return Err(
                "Stop acknowledged, but live endpoint was inconsistent; output remains cleared."
                    .into(),
            ),
            Err(error) => {
                return Err(format!(
                    "Stop acknowledged; live verification unavailable: {error}"
                ));
            }
        }
        self.preview_mode = PreviewMode::Live;
        self.presenter_live_map = None;
        self.presenter_next_map = None;
        self.presenter_live_images = PublicCardImages::default();
        self.presenter_next_images = PublicCardImages::default();
        self.hint_deadline = None;
        // Unknown future checkpoint shapes must not prevent a safe Stop or
        // ordinary campaign close. Never deserialize them into PlayerWindow.
        match self.host()?.presenter_status() {
            Ok(status) if status.campaign_id == id => {
                let _ = maps::update_public_raster_pair(
                    &mut self.presenter_live_map,
                    &mut self.presenter_next_map,
                    &status.live,
                    &status.next,
                );
                self.presenter_live_images.update(&status.live);
                self.presenter_next_images.update(&status.next);
                self.presenter = Some(status);
                self.status = "Presentation stopped. Checkpoint retained.".into();
            }
            Ok(_) => {
                self.presenter = None;
                self.status = "Presentation stopped; status identifies another campaign.".into();
            }
            Err(error) => {
                self.presenter = None;
                self.status = format!("Presentation stopped; unsupported checkpoint: {error}");
            }
        }
        Ok(())
    }

    fn new_presenter(&mut self) -> Result<(), String> {
        let id = self
            .campaign
            .as_ref()
            .ok_or("No campaign open.")?
            .id
            .clone();
        let result = (|| {
            let host = self.host()?;
            let control = host.presenter_control()?;
            if control.campaign_id != id {
                return Err("Presenter status belongs to a different campaign.".into());
            }
            let reset = host.new_presenter(&control)?;
            if reset.campaign_id != id {
                return Err("Presenter reset belongs to a different campaign.".into());
            }
            Ok(())
        })();
        if let Err(error) = result {
            let _ = self.refresh_presenter();
            return Err(error);
        }
        // New presentation explicitly resets the checkpoint. A previously
        // unsupported frame now becomes a known blank frame, or fails closed.
        self.refresh_presenter()?;
        self.status = "Presenter reset to a blank checkpoint.".into();
        Ok(())
    }

    fn stop_if_active(&mut self) -> Result<(), String> {
        if let Some(id) = self.campaign.as_ref().map(|campaign| campaign.id.clone()) {
            let control = self.host()?.presenter_control()?;
            if control.campaign_id != id {
                return Err("Presenter status belongs to a different campaign.".into());
            }
            if control.status != Playback::Stopped {
                return self.present(PresenterAction::Stop);
            }
        }
        self.close_player();
        Ok(())
    }

    fn publish_player(
        &mut self,
        frame: PublicFrame,
        open_window: bool,
        fresh_hint: bool,
    ) -> Result<(), String> {
        if self.player.is_none() && !open_window {
            return Ok(());
        }
        // This frame came from an independent presentation.live query. The
        // accepted GM status is used only to authorize exact reusable public
        // pixels, never substituted for the endpoint DTO or its metadata.
        if self
            .presenter
            .as_ref()
            .is_none_or(|status| status.status == Playback::Stopped || status.live != frame)
        {
            self.blank_player();
            return Err(
                "Player endpoint differs from accepted public Live; output cleared.".into(),
            );
        }
        // Only the independently verified public frame and its bounded
        // visual clock cross to PlayerWindow. Never send PresenterStatus.
        let incoming_hint = if frame.has_hint() {
            let status = self.presenter.as_ref().expect("checked exact status");
            match status.status {
                Playback::Live => self
                    .hint_deadline
                    .map_or(HintTarget::Absent, HintTarget::Live),
                Playback::Paused => status
                    .live_hint_remaining_ms
                    .map_or(HintTarget::Absent, HintTarget::Held),
                Playback::Stopped => HintTarget::Absent,
            }
        } else {
            HintTarget::Absent
        };
        let reuse: Vec<_> = self.presenter_live_map.as_ref().into_iter().collect();
        let projection = self.player.get_or_insert_with(PlayerProjection::default);
        if let Err(error) =
            maps::update_public_raster_with_reuse(&mut projection.raster, &frame, &reuse)
        {
            projection.frame = None;
            projection.images = PublicCardImages::default();
            projection.hint = HintTarget::Absent;
            return Err(error);
        }
        projection.images.update(&frame);
        projection.hint = projection.hint.accept(incoming_hint, fresh_hint);
        projection.frame = Some(frame);
        self.raise_player |= open_window;
        Ok(())
    }
    fn has_accepted_player_frame(&self) -> bool {
        self.player.as_ref().is_some_and(|p| p.frame.is_some())
    }

    fn blank_player(&mut self) {
        if let Some(projection) = &mut self.player {
            projection.frame = None;
            projection.raster = None;
            projection.images = PublicCardImages::default();
            projection.hint = HintTarget::Absent;
        }
    }
    fn close_player(&mut self) {
        self.player = None;
        self.raise_player = false;
    }

    #[cfg(any(test, feature = "development-fixture"))]
    fn seed_fixture(&mut self, path: &std::path::Path) -> Result<(), String> {
        use serde_json::json;
        if std::fs::symlink_metadata(path).is_ok() {
            return Err("Development fixture path already exists; choose a new folder.".into());
        }
        let result = self
            .host()?
            .new_campaign("Lantern Crossing (synthetic)", 0, false)?;
        self.accept_snapshot(result, true);
        for (name, description, private_note) in [
            (
                "Mira of the Lantern",
                "A patient cartographer with ink-stained hands and a brass compass.",
                "PRIVATE_FIXTURE_MIRA: The map contains a counterfeit route.",
            ),
            (
                "Ivo Reed",
                "A cheerful ferryman who knows every bend of the river.",
                "PRIVATE_FIXTURE_IVO: The ferryman has a hidden passenger.",
            ),
        ] {
            let revision = self.revision;
            let created = self.host()?.create_npc(name, revision)?;
            self.revision = created.revision;
            let updated = self.host()?.update_description(
                &created.npc,
                created.revision,
                description,
                Some(json!([{"type":"p","children":[{"text":private_note}]}])),
            )?;
            self.revision = updated.revision;
        }
        let revision = self.revision;
        let saved = self.host()?.save_campaign(Some(path), revision)?;
        self.accept_snapshot(saved, true);
        self.refresh_maps()?;
        self.refresh_workspace()?;
        self.select(0)?;
        self.refresh_presenter()?;
        self.status = "Development fixture saved in a new synthetic package.".into();
        Ok(())
    }
}

type Operation = Box<dyn FnOnce(&mut Model) -> Result<(), String> + Send>;
enum NoteMediaPending {
    Artwork(crate::artwork_rendering::Scope),
    Render(Vec<note_media::Scope>),
    Prepare(Box<note_media::PrepareTicket>),
}
enum NoteMediaResult {
    Artwork(crate::artwork_rendering::Cache),
    Render(Result<note_raster::PrivateNoteImages, String>),
    Prepare(Result<note_media::PreparedImage, String>),
}
struct HeartbeatPending {
    ticket: crate::host_worker::Ticket,
    attempt: crate::presenter_heartbeat::Attempt,
    path: Option<PathBuf>,
    mode_generation: u64,
}
struct ComparisonAttempt {
    ticket: crate::host_worker::Ticket,
    mode_generation: u64,
    scopes: Vec<crate::visible_records::Scope>,
    workspace_revision: u64,
}
struct NoteImagePicker {
    outer: file_picker::Ticket,
    selection: note_media::Selection,
    previous: String,
}
struct Task {
    model: Model,
    operation: Operation,
    stopping: bool,
    submitted_preview: PreviewMode,
}
struct Outcome {
    model: Model,
    error: Option<String>,
    uncertain: Option<String>,
    unavailable: Option<String>,
    unrecognized_ack: Option<String>,
    rejection: Option<crate::host_transport::RpcError>,
    stopping: bool,
    submitted_preview: PreviewMode,
}

/// Rune owns only UI handles and the last acknowledged model. No host or
/// decoder is called from this state on the UI thread.
enum DisplayPointerKind {
    Click { start: Point, moved: bool },
    Fog(StrokeTicket),
}
struct DisplayPointer {
    gesture_id: u64,
    scope: DisplayScope,
    kind: DisplayPointerKind,
}

/// Local GM preview selection only. Bind rendered callbacks to the exact
/// accepted public cue scope rather than to the serial mutation admission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreviewScope {
    host_generation: u64,
    mode_generation: u64,
    package_path: PathBuf,
    campaign_revision: u64,
    presenter: LayerGuard,
}
#[derive(Clone)]
pub(crate) struct StageIntent {
    scope: nav::Scope,
    selection: StageSelection,
    focused_only: bool,
}
#[derive(Clone, Copy)]
enum DockEvent {
    Hover,
    Release,
}
struct DockRead {
    scope: docking::Scope,
    sequence: u64,
    source: Id,
    index: usize,
    tab: Id,
    point: Option<[f32; 2]>,
    event: DockEvent,
    remaining: usize,
    panes: Vec<docking::Pane>,
    missing: bool,
}
pub struct State {
    model: Model,
    dock_gesture: Option<docking::Gesture>,
    dock_event_sequence: u64,
    dock_geometry_generation: u64,
    dock_measurements: HashMap<Id, ([f32; 4], f32)>,
    pub(crate) shell_mode: shell::Mode,
    preview_hint_bits: u32,
    mode_generation: u64,
    sidebar_drag: Option<sidebar::DragState>,
    pub(crate) show_keyboard_help: bool,
    settings: Option<(u64, palette::Scope, Option<crate::client::CampaignFieldSet>)>,
    settings_epoch: u64,
    pub(crate) palette: Option<palette::Palette>,
    palette_epoch: u64,
    stale_palette_text: TextEdit,
    navigation_attempt: Option<nav::Scope>,
    file_picker: FilePicker,
    pub(crate) recovery_view: RecoveryView,
    pub(crate) show_recovery: bool,
    picker_epoch: u64,
    pub copy_path: TextEdit,
    pub(crate) record_search: SearchPanel,
    creature_composer: Option<creatures::Composer>,
    creature_epoch: u64,
    creature_host_generation: u64,
    creature_mount: Option<CreatureMount>,
    creature_pending: Option<creatures::CreatureSubmission>,
    marker_draft: Option<creatures::MarkerDraft>,
    marker_mount: Option<CreatureMount>,
    marker_host_generation: u64,
    marker_source: Option<creatures::Source>,
    marker_pending: Option<creatures::MarkerSubmission>,
    decoration_draft: Option<decorations::Draft>,
    decoration_pending: Option<decorations::Submission>,
    decoration_preview_pending: Option<decorations::PreviewTicket>,
    decoration_epoch: u64,
    stale_decoration: [TextEdit; 3],
    compound_draft: Option<compound::Draft>,
    compound_pending: Option<compound::Submission>,
    compound_epoch: u64,
    compound_mount: Option<CreatureMount>,
    stale_compound_name: TextEdit,
    stale_compound_label: TextEdit,
    marker_page: usize,
    marker_source_page: usize,
    stale_creature_input: TextEdit,
    pub show_copy_controls: bool,
    pub map_editor: MapEditor,
    pub map_tools: MapDisplayTools,
    pub show_map_tools: bool,
    pub show_gm_fog: bool,
    display_pointer: Option<DisplayPointer>,
    last_display_gesture_id: u64,
    pub map_create: MapCreateEditor,
    pub map_image_path: TextEdit,
    stale_image_path: TextEdit,
    pending_map_prepare: Option<(PrepareTicket, String)>,
    image_jobs: Option<crate::image_jobs::Controller>,
    image_job_ticket: Option<crate::image_jobs::Ticket>,
    image_job_request: Option<(crate::host_worker::Ticket, crate::image_jobs::Request)>,
    prepared_map_path: Option<String>,
    pub show_map_authoring: bool,
    stale_canvas: MapCanvas,
    pub dossier: DossierEditor,
    stale_dossier: DossierEditor,
    dossier_edit_scope: Option<DossierPageScope>,
    dossier_artwork_subeditor: Option<DossierPageScope>,
    pub npc_notes: RichNotesEditor,
    stale_npc_notes: RichNotesEditor,
    pub(crate) npc_reference: Option<PrivateReferenceDraft>,
    pub(crate) npc_reference_error: Option<String>,
    npc_edit_scope: Option<ReferenceScope>,
    npc_name_draft: Option<NameDraft>,
    stale_npc_name: TextEdit,
    npc_link_pages: [usize; 3],
    npc_artwork_slots: Vec<(artwork::Slot, serde_json::Value, Option<String>)>,
    npc_artwork_subeditor: Option<ReferenceScope>,
    stale_npc_reference_input: TextEdit,
    note_media_pending: Option<NoteMediaPending>,
    note_clipboard_pending: Option<Box<note_media::PrepareTicket>>,
    visible_records: crate::visible_records::Cache,
    comparison_pending: Option<ComparisonAttempt>,
    note_render_attempt: Vec<note_media::Scope>,
    artwork_render_attempt: Option<crate::artwork_rendering::Scope>,
    artwork_render_cache: Option<crate::artwork_rendering::Cache>,
    note_image_picker: Option<NoteImagePicker>,
    npc_epoch: u64,
    stale_description: TextEdit,
    pub session_editor: SessionEditor,
    stale_session_editor: SessionEditor,
    pub(crate) session_places: Option<PlaceComposer>,
    pub(crate) session_places_catalog: Option<Arc<PlaceCatalog>>,
    pub(crate) show_session_places: bool,
    pub(crate) relationship_draft: Option<RelationshipDraft>,
    pub(crate) relationship_index: Option<RelationshipIndex>,
    pub(crate) show_relationships: bool,
    relationship_pending: Option<RelationshipSubmission>,
    stale_relationship: RelationshipDraft,
    pub(crate) faction_panel: Option<affiliations::Panel>,
    pub(crate) faction_panel_catalog: Option<affiliations::Catalog>,
    pub(crate) show_faction_panel: bool,
    faction_pending: Option<Box<affiliations::Mutation>>,
    stale_faction_input: TextEdit,
    pub(crate) artwork_editor: artwork::Editor,
    stale_artwork_editor: artwork::Editor,
    artwork_picker: Option<(file_picker::Ticket, artwork::PickerTicket)>,
    pending_artwork_prepare: Option<artwork::PrepareTicket>,
    pub(crate) public_card_editor: Option<PublicCardEditor>,
    pub(crate) show_public_card: bool,
    card_epoch: u64,
    card_pending: Option<CardSubmission>,
    stale_card_input: TextEdit,
    stale_item_editor: ItemEditor,
    stale_thread_editor: ThreadEditor,
    places_epoch: u64,
    places_pending: Option<PlaceSubmission>,
    stale_place_input: TextEdit,
    pub(crate) scene_editor: SceneEditor,
    pending_scene_prepare: Option<scene_editor::PrepareTicket>,
    pub thread_editor: ThreadEditor,
    pub item_editor: ItemEditor,
    pub new_item_name: TextEdit,
    pub catalog_filter: TextEdit,
    filter_scope: Option<CatalogScope>,
    catalog_scrolls: Rc<RefCell<HashMap<CatalogScope, CatalogScroll>>>,
    pub catalog_mount_epoch: u64,
    directory_scroll: Rc<RefCell<BTreeMap<Id, DirectoryScroll>>>,
    directory_mount_epoch: Cell<u64>,
    directory_pane_epochs: RefCell<BTreeMap<Id, u64>>,
    directory_next_pane_epoch: Cell<u64>,
    directory_focused_mounted: Cell<bool>,
    directory_checkpoint_pending: Option<DirectoryScroll>,
    directory_observer_scope: Rc<RefCell<BTreeMap<Id, DirectoryScrollScope>>>,
    pub new_story_title: TextEdit,
    pub(crate) player_link_page: usize,
    pub presenter_source_filter: TextEdit,
    pub show_layer_controls: bool,
    hint_tick_pending: Option<LayerGuard>,
    hint_tick_failed: Option<LayerGuard>,
    heartbeat: crate::presenter_heartbeat::Scheduler,
    heartbeat_pending: Option<HeartbeatPending>,
    camera_queue: Option<CameraQueue>,
    camera_pending: Option<CameraAttempt>,
    pub inventory_editor: InventoryEditor,
    stale_inventory: InventoryEditor,
    inventory_edit_scope: Option<InventoryPageScope>,
    pub new_dossier_name: TextEdit,
    loaded_editor: Option<AcceptedEditor>,
    editor_generation: u64,
    submitted_editor_generation: u64,
    pub editor_conflict: Option<String>,
    worker: Option<Worker<Task, Outcome, String>>,
    starting: bool,
    termination_monitor: Option<crate::host_transport::TerminationMonitor>,
    failed_host: Option<reconciliation::FailedHost>,
    startup_intent: Option<reconciliation::FreshHost>,
    startup_pending: bool,
    launch_candidate: Option<crate::launch_candidate::Candidate>,
    cursor_check_pending: bool,
    host_baseline: Option<reconciliation::Baseline>,
    restart_armed: bool,
    pub retired_host_notice: Option<String>,
    pub retired_host_texts: Vec<(String, String)>,
    failed: bool,
    reconcile_required: Option<String>,
    reconciling: bool,
    generation: u64,
    stop_requested: bool,
    stop_from_player_close: bool,
    deferred_exit: Option<bool>,
    deferred_confirm: Option<Decision>,
    confirmed_exit_after_stop: Option<bool>,
    pub recovery_draft: Option<String>,
    host_rejection: Option<crate::host_transport::RpcError>,
    pub tab_drag: HashMap<Id, TabDragState>,
    player_window: Option<PlayerConnection>,
    output_policy: Policy,
    output_ticket: Option<OutputTicket>,
    projector_start: Option<ProjectorStart>,
    output_displays: Vec<DisplayChoice>,
    pub(crate) show_output_controls: bool,
    output_notice: Option<String>,
    waker: Option<Waker>,
}
impl Deref for State {
    type Target = Model;
    fn deref(&self) -> &Model {
        &self.model
    }
}
impl DerefMut for State {
    fn deref_mut(&mut self) -> &mut Model {
        &mut self.model
    }
}
impl State {
    pub(crate) fn visible_record_view(&self, pane: Id, tab: &Tab) -> Option<rune::El> {
        if self.shell_mode != shell::Mode::Gm || self.failed || self.reconcile_required.is_some() {
            return None;
        }
        let scope = self
            .model
            .comparison_scopes(self.generation)
            .into_iter()
            .find(|s| s.pane == pane && s.tab == tab.id && s.destination == tab.destination)?;
        self.visible_records.view(&scope)
    }

    fn comparison_read_only(&self) -> bool {
        self.comparison_pending
            .as_ref()
            .is_some_and(|a| self.worker.as_ref().and_then(|w| w.outstanding()) == Some(&a.ticket))
            && !self.starting
            && self.projector_start.is_none()
    }
    fn poll_comparison(&mut self) -> bool {
        if self.shell_mode != shell::Mode::Gm {
            self.visible_records.clear();
            return false;
        }
        let wanted = self.model.comparison_scopes(self.generation);
        if !self.visible_records.needs_refresh(&wanted) {
            return false;
        }
        if wanted.is_empty() {
            self.visible_records.clear();
            return true;
        }
        if self.blocked()
            || self.palette.is_some()
            || self.show_recovery
            || self.show_keyboard_help
            || self.settings.is_some()
            || self.pending.is_some()
            || self.pending_workspace.is_some()
            || self.model.pending_resize.is_some()
            || self.model.pending_camera.is_some()
            || self
                .camera_queue
                .as_ref()
                .is_some_and(|q| q.remaining(Instant::now()).is_some())
            || self.scroll_pending()
            || self.tab_drag_active()
            || self.dock_gesture.is_some()
            || self.sidebar_drag.is_some()
            || self.display_pointer.is_some()
            || self
                .active_map
                .as_ref()
                .is_some_and(|map| map.canvas.gesture_active())
        {
            return false;
        }
        let Some(workspace_revision) = self.workspace.as_ref().map(|w| w.workspace_revision) else {
            return false;
        };
        let sent = wanted.clone();
        let task = Task {
            model: Model::empty(),
            operation: Box::new(move |m| {
                let mut cache = crate::visible_records::Cache::default();
                let read = cache.refresh(m.host()?, sent, workspace_revision);
                m.comparison_result = Some(cache);
                read
            }),
            stopping: false,
            submitted_preview: self.model.preview_mode,
        };
        let guard = self.guard();
        let Some(worker) = &mut self.worker else {
            return false;
        };
        match worker.submit(guard, task) {
            Ok(ticket) => {
                self.comparison_pending = Some(ComparisonAttempt {
                    ticket,
                    mode_generation: self.mode_generation,
                    scopes: wanted,
                    workspace_revision,
                });
                true
            }
            Err(_) => false,
        }
    }

    fn adopt_comparison(
        &mut self,
        attempt: ComparisonAttempt,
        ticket: crate::host_worker::Ticket,
        mut outcome: Outcome,
    ) {
        if attempt.ticket != ticket {
            self.fail_closed("Unmatched GM comparison receipt.".into());
            return;
        }
        if let Some(error) = outcome
            .uncertain
            .or(outcome.unavailable)
            .or(outcome.unrecognized_ack)
        {
            self.fail_closed(error);
            return;
        }
        let current = self.guard();
        let mut submitted = ticket.guard;
        // Local text/IME can legitimately change during this read; it is
        // neither accepted nor replaced by a comparison result.
        submitted.draft_generation = current.draft_generation;
        if submitted == current
            && self.shell_mode == shell::Mode::Gm
            && attempt.mode_generation == self.mode_generation
            && !self.stop_requested
            && !self.failed
            && self.reconcile_required.is_none()
            && self
                .workspace
                .as_ref()
                .is_some_and(|w| w.workspace_revision == attempt.workspace_revision)
            && attempt.scopes == self.model.comparison_scopes(self.generation)
            && let Some(cache) = outcome.model.comparison_result.take()
        {
            // Query errors retain only attempted scopes (no partial records).
            // A changed scope or authoritative reconciliation can then try again.
            self.visible_records = cache;
        }
        if self.stop_requested {
            self.submit_stop();
        }
    }
    pub(crate) fn with_launch_candidate(
        candidate: Option<crate::launch_candidate::Candidate>,
    ) -> Self {
        let mut state = Self::new();
        state.launch_candidate = candidate;
        state
    }
    pub fn new() -> Self {
        Self {
            model: Model::empty(),
            dock_gesture: None,
            dock_event_sequence: 0,
            dock_geometry_generation: 1,
            dock_measurements: HashMap::new(),
            shell_mode: shell::Mode::Gm,
            preview_hint_bits: 1f32.to_bits(),
            mode_generation: 1,
            sidebar_drag: None,
            show_keyboard_help: false,
            settings: None,
            settings_epoch: 0,
            palette: None,
            palette_epoch: 0,
            stale_palette_text: TextEdit::new("").with_input_budget(rune::InputBudget::chars(512)),
            navigation_attempt: None,
            file_picker: FilePicker::default(),
            recovery_view: RecoveryView::default(),
            show_recovery: false,
            picker_epoch: 0,
            copy_path: TextEdit::new(""),
            record_search: SearchPanel::new(SearchContext::new("no-campaign", 0).unwrap()),
            creature_composer: None,
            creature_epoch: 0,
            creature_host_generation: 0,
            creature_mount: None,
            creature_pending: None,
            marker_draft: None,
            marker_mount: None,
            marker_host_generation: 0,
            marker_source: None,
            marker_pending: None,
            decoration_draft: None,
            decoration_pending: None,
            decoration_preview_pending: None,
            decoration_epoch: 0,
            stale_decoration: std::array::from_fn(|_| TextEdit::new("")),
            compound_draft: None,
            compound_pending: None,
            compound_epoch: 0,
            compound_mount: None,
            stale_compound_name: TextEdit::new(""),
            stale_compound_label: TextEdit::new(""),
            marker_page: 0,
            marker_source_page: 0,
            stale_creature_input: TextEdit::new(""),
            show_copy_controls: false,
            map_editor: MapEditor::default(),
            map_tools: MapDisplayTools::default(),
            show_map_tools: false,
            show_gm_fog: false,
            display_pointer: None,
            last_display_gesture_id: 0,
            map_create: MapCreateEditor::default(),
            map_image_path: TextEdit::new(""),
            stale_image_path: TextEdit::new(""),
            pending_map_prepare: None,
            image_jobs: None,
            image_job_ticket: None,
            image_job_request: None,
            prepared_map_path: None,
            show_map_authoring: false,
            stale_canvas: MapCanvas::new(
                Scene::new("stale".into(), 0, [1, 1], vec![]).expect("empty scratch canvas"),
                None,
            ),
            dossier: DossierEditor::default(),
            stale_dossier: DossierEditor::default(),
            dossier_edit_scope: None,
            dossier_artwork_subeditor: None,
            npc_notes: RichNotesEditor::new(blank_note_document()),
            stale_npc_notes: RichNotesEditor::new(blank_note_document()),
            npc_reference: None,
            npc_reference_error: None,
            npc_edit_scope: None,
            npc_name_draft: None,
            stale_npc_name: TextEdit::new("").with_input_budget(rune::InputBudget::chars(4096)),
            npc_link_pages: [0; 3],
            npc_artwork_slots: Vec::new(),
            npc_artwork_subeditor: None,
            stale_npc_reference_input: TextEdit::new("")
                .with_input_budget(rune::InputBudget::chars(16 * 1024)),
            note_media_pending: None,
            note_clipboard_pending: None,
            visible_records: Default::default(),
            comparison_pending: None,
            note_render_attempt: vec![],
            artwork_render_attempt: None,
            artwork_render_cache: None,
            note_image_picker: None,
            npc_epoch: 0,
            stale_description: TextEdit::new(""),
            session_editor: SessionEditor::default(),
            stale_session_editor: SessionEditor::default(),
            session_places: None,
            session_places_catalog: None,
            show_session_places: false,
            relationship_draft: None,
            relationship_index: None,
            show_relationships: false,
            relationship_pending: None,
            stale_relationship: RelationshipDraft::scratch(),
            faction_panel: None,
            faction_panel_catalog: None,
            show_faction_panel: false,
            faction_pending: None,
            stale_faction_input: TextEdit::new(""),
            artwork_editor: artwork::Editor::default(),
            stale_artwork_editor: artwork::Editor::default(),
            artwork_picker: None,
            pending_artwork_prepare: None,
            public_card_editor: None,
            show_public_card: false,
            card_epoch: 0,
            card_pending: None,
            stale_card_input: TextEdit::new(""),
            stale_item_editor: ItemEditor::default(),
            stale_thread_editor: ThreadEditor::default(),
            places_epoch: 0,
            places_pending: None,
            stale_place_input: TextEdit::new(""),
            scene_editor: SceneEditor::default(),
            pending_scene_prepare: None,
            thread_editor: ThreadEditor::default(),
            item_editor: ItemEditor::default(),
            new_item_name: TextEdit::new(""),
            catalog_filter: TextEdit::new(""),
            filter_scope: None,
            catalog_scrolls: Rc::new(RefCell::new(HashMap::new())),
            catalog_mount_epoch: 0,
            directory_scroll: Rc::new(RefCell::new(BTreeMap::new())),
            directory_mount_epoch: Cell::new(0),
            directory_pane_epochs: RefCell::new(BTreeMap::new()),
            directory_next_pane_epoch: Cell::new(0),
            directory_focused_mounted: Cell::new(false),
            directory_checkpoint_pending: None,
            directory_observer_scope: Rc::new(RefCell::new(BTreeMap::new())),
            new_story_title: TextEdit::new(""),
            player_link_page: 0,
            presenter_source_filter: TextEdit::new(""),
            show_layer_controls: false,
            hint_tick_pending: None,
            hint_tick_failed: None,
            heartbeat: crate::presenter_heartbeat::Scheduler::default(),
            heartbeat_pending: None,
            camera_queue: None,
            camera_pending: None,
            inventory_editor: InventoryEditor::default(),
            stale_inventory: InventoryEditor::default(),
            inventory_edit_scope: None,
            new_dossier_name: TextEdit::new(""),
            loaded_editor: None,
            editor_generation: 0,
            submitted_editor_generation: 0,
            editor_conflict: None,
            worker: None,
            starting: true,
            termination_monitor: None,
            failed_host: None,
            startup_intent: None,
            startup_pending: false,
            launch_candidate: None,
            cursor_check_pending: false,
            host_baseline: None,
            restart_armed: false,
            retired_host_notice: None,
            retired_host_texts: Vec::new(),
            failed: false,
            reconcile_required: None,
            reconciling: false,
            generation: 1,
            stop_requested: false,
            stop_from_player_close: false,
            deferred_exit: None,
            deferred_confirm: None,
            confirmed_exit_after_stop: None,
            recovery_draft: None,
            host_rejection: None,
            tab_drag: HashMap::new(),
            player_window: None,
            output_policy: Policy::default(),
            output_ticket: None,
            projector_start: None,
            output_displays: vec![],
            show_output_controls: false,
            output_notice: None,
            waker: None,
        }
    }
    pub(crate) fn search_context(&self) -> Option<SearchContext> {
        SearchContext::new(&self.campaign.as_ref()?.id, self.revision).ok()
    }
    fn creature_dirty(&self) -> bool {
        self.creature_composer
            .as_ref()
            .is_some_and(creatures::Composer::dirty)
            || !self.stale_creature_input.text.is_empty()
            || self.stale_creature_input.is_composing()
    }
    fn other_creature_dirty(&self) -> bool {
        self.decoration_dirty()
            || self.compound_dirty()
            || !self.stale_creature_input.text.is_empty()
            || self.stale_creature_input.is_composing()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.session_editor.capture_dirty()
            || self.artwork_dirty()
            || self.relationship_dirty()
            || self.faction_dirty()
            || self.public_card_dirty()
            || self.session_places_dirty()
            || self.other_record_editor_dirty()
    }
    fn sync_creature_composer(&mut self) {
        if self.creature_dirty() {
            return;
        }
        let current = self.model.creature_mount();
        let Some((mount, registry)) = self.model.creature_loaded.as_ref() else {
            self.creature_composer = None;
            self.creature_mount = None;
            return;
        };
        if current.as_ref() != Some(mount)
            || !registry.matches(&mount.campaign_id, self.model.revision)
        {
            self.creature_composer = None;
            self.creature_mount = None;
            self.model.creature_loaded = None;
            return;
        }
        if self.creature_host_generation == self.generation
            && self.creature_mount.as_ref() == Some(mount)
            && self
                .creature_composer
                .as_ref()
                .is_some_and(|c| c.guard().scope.revision == self.model.revision)
        {
            return;
        }
        let Some(epoch) = self.creature_epoch.checked_add(1) else {
            return;
        };
        self.creature_epoch = epoch;
        self.creature_mount = Some(mount.clone());
        self.creature_host_generation = self.generation;
        self.creature_composer = Some(creatures::Composer::new(creatures::Scope {
            campaign_id: mount.campaign_id.clone(),
            revision: self.model.revision,
            epoch,
        }));
    }
    pub(crate) fn load_creatures(&mut self) {
        if self.blocked() || self.draft_dirty() {
            return;
        }
        let Some(mount) = self.model.creature_mount().filter(|m| m.map_id.is_none()) else {
            return;
        };
        let revision = self.model.revision;
        self.report(move |m| m.load_creatures(mount, revision));
    }
    pub(crate) fn close_creatures(&mut self) {
        self.directory_mount_epoch
            .set(self.directory_mount_epoch.get().wrapping_add(1));
        self.directory_observer_scope.borrow_mut().clear();
        if self.blocked() || self.creature_dirty() {
            return;
        }
        self.creature_composer = None;
        self.creature_mount = None;
        self.model.creature_loaded = None;
    }
    pub(crate) fn creature_view_data(
        &self,
    ) -> Option<(&creatures::Composer, &creatures::Registry)> {
        let c = self.creature_composer.as_ref()?;
        let (mount, registry) = self.model.creature_loaded.as_ref()?;
        (self.creature_host_generation == self.generation
            && self.model.creature_mount().as_ref() == Some(mount)
            && self.creature_mount.as_ref() == Some(mount))
        .then_some((c, registry))
    }
    fn creature_guard_current(&self, g: &creatures::Guard) -> bool {
        self.creature_view_data().is_some_and(|(c, r)| {
            c.guard() == *g && r.matches(&g.scope.campaign_id, self.model.revision)
        })
    }
    pub(crate) fn creature_input(
        &mut self,
        g: &creatures::Guard,
        field: creatures::FormField,
    ) -> &mut TextEdit {
        if self.workspace_input_blocked()
            || self.other_creature_dirty()
            || !self.creature_guard_current(g)
        {
            return &mut self.stale_creature_input;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.creature_composer
            .as_mut()
            .and_then(|c| c.input(g, field))
            .unwrap_or(&mut self.stale_creature_input)
    }
    pub(crate) fn creature_event(&mut self, g: creatures::Guard, event: creatures::FormEvent) {
        if self.blocked() || self.other_creature_dirty() || !self.creature_guard_current(&g) {
            return;
        }
        let Some((mount, registry)) = self.model.creature_loaded.as_ref() else {
            return;
        };
        let mount = mount.clone();
        let result = self
            .creature_composer
            .as_mut()
            .unwrap()
            .event(&g, registry, event);
        self.editor_generation = self.editor_generation.wrapping_add(1);
        match result {
            Ok(Some(sub)) => {
                let sent = sub.clone();
                match self.submit_inner(
                    Box::new(move |m| m.apply_creature(mount, sent)),
                    false,
                    false,
                ) {
                    Ok(()) => self.creature_pending = Some(sub),
                    Err(e) => {
                        let _ = self.creature_composer.as_mut().unwrap().rejected(&sub);
                        self.model.status = e;
                    }
                }
            }
            Ok(None) => {}
            Err(e) => self.model.status = e,
        }
    }
    fn decoration_detached_dirty(&self) -> bool {
        self.stale_decoration
            .iter()
            .any(|e| !e.text.is_empty() || e.is_composing())
    }
    fn decoration_dirty(&self) -> bool {
        self.decoration_detached_dirty()
            || self
                .decoration_draft
                .as_ref()
                .is_some_and(decorations::Draft::is_dirty)
    }
    fn other_decoration_dirty(&self) -> bool {
        self.compound_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.creature_dirty()
            || self.marker_dirty()
            || self.session_editor.capture_dirty()
            || self.artwork_dirty()
            || self.relationship_dirty()
            || self.faction_dirty()
            || self.public_card_dirty()
            || self.session_places_dirty()
            || self.other_record_editor_dirty()
    }
    pub(crate) fn decoration_directory(&self) -> Option<&decorations::AcceptedMap> {
        let (mount, accepted) = self.model.decorations_loaded.as_ref()?;
        let scope = accepted.scope();
        (self.shell_mode == shell::Mode::Gm
            && self.mode_generation == scope.mode_generation
            && mount.map_mount_epoch == Some(scope.map_mount_epoch)
            && self.model.creature_mount().as_ref() == Some(mount)
            && scope.host_generation == self.generation
            && scope.revision == self.model.revision
            && self
                .workspace
                .as_ref()
                .is_some_and(|w| w.state.working.focused_pane == scope.pane_id)
            && self
                .active_map
                .as_ref()
                .is_some_and(|m| &m.raw_record == accepted.raw()))
        .then_some(accepted)
    }
    pub(crate) fn decoration_view_data(&self) -> Option<&decorations::Draft> {
        let a = self.decoration_directory()?;
        self.decoration_draft
            .as_ref()
            .filter(|d| d.accepted() == a && d.is_dirty())
    }
    /// Exact captured prospective header request, including actual map mount
    /// and current GM shell generation. A stale header cannot open another map.
    pub(crate) fn decoration_load_scope(&self) -> Option<decorations::Scope> {
        if self.shell_mode != shell::Mode::Gm || self.decoration_directory().is_some() {
            return None;
        }
        let mount = self.model.creature_mount().filter(|m| m.map_id.is_some())?;
        let pane_id = self.workspace.as_ref()?.state.working.focused_pane;
        Some(decorations::Scope {
            host_generation: self.generation,
            mode_generation: self.mode_generation,
            package_path: mount.path.clone(),
            campaign_id: mount.campaign_id.clone(),
            revision: self.model.revision,
            layout_id: mount.layout,
            pane_id,
            tab_id: mount.tab,
            map_id: mount.map_id.clone()?,
            map_mount_epoch: mount.map_mount_epoch?,
            mount_epoch: self.decoration_epoch.checked_add(1)?,
        })
    }
    pub(crate) fn load_decorations(&mut self, scope: decorations::Scope) {
        if self.blocked()
            || self.draft_dirty()
            || self.map_label_dirty()
            || self.marker_view_data().is_some()
            || self.compound_view_data().is_some()
            || self.decoration_load_scope().as_ref() != Some(&scope)
        {
            return;
        }
        let Some(mount) = self.model.creature_mount().filter(|m| m.map_id.is_some()) else {
            return;
        };
        self.decoration_epoch = scope.mount_epoch;
        self.show_map_tools = false;
        self.show_map_authoring = false;
        self.map_editor.cancel_placement();
        self.cancel_display_pointer();
        if let Some(map) = self.model.active_map.as_mut() {
            map.canvas.cancel();
        }
        self.report(move |m| m.load_decorations(mount, scope));
    }
    pub(crate) fn close_decorations(&mut self, scope: decorations::Scope) {
        if self.blocked()
            || self.decoration_dirty()
            || self
                .decoration_directory()
                .is_none_or(|a| a.scope() != &scope)
        {
            return;
        }
        self.decoration_draft = None;
        self.model.decorations_loaded = None;
    }
    pub(crate) fn start_decoration(&mut self, scope: decorations::Scope, mode: decorations::Mode) {
        if self.blocked() || self.draft_dirty() || self.map_label_dirty() {
            return;
        }
        let Some(a) = self
            .decoration_directory()
            .filter(|a| a.scope() == &scope)
            .cloned()
        else {
            return;
        };
        let Some(instance) = self.decoration_epoch.checked_add(1) else {
            return;
        };
        self.decoration_epoch = instance;
        match decorations::Draft::new(a, mode, instance) {
            Ok(d) => self.decoration_draft = Some(d),
            Err(e) => self.model.status = e,
        }
    }
    pub(crate) fn decoration_input(
        &mut self,
        guard: &decorations::Guard,
        field: decorations::Field,
    ) -> &mut TextEdit {
        if !self.workspace_input_blocked()
            && !self.other_decoration_dirty()
            && !self.decoration_detached_dirty()
            && self
                .decoration_view_data()
                .is_some_and(|d| d.guard() == *guard)
        {
            self.editor_generation = self.editor_generation.wrapping_add(1);
            let (_, accepted) = self.model.decorations_loaded.as_ref().unwrap();
            return self
                .decoration_draft
                .as_mut()
                .unwrap()
                .input(accepted, guard, field, true);
        }
        &mut self.stale_decoration[match field {
            decorations::Field::Size => 0,
            decorations::Field::Rotation => 1,
            decorations::Field::Opening => 2,
        }]
    }
    pub(crate) fn decoration_event(
        &mut self,
        guard: decorations::Guard,
        event: decorations::Event,
    ) {
        if self.blocked()
            || self.other_decoration_dirty()
            || self.decoration_detached_dirty()
            || !self
                .decoration_view_data()
                .is_some_and(|d| d.guard() == guard)
        {
            return;
        }
        let Some(map) = self.active_map.as_ref() else {
            return;
        };
        let (mount, accepted) = self.model.decorations_loaded.as_ref().unwrap();
        let mount = mount.clone();
        let viewport = map.canvas.viewport();
        let camera = map.canvas.camera();
        self.editor_generation = self.editor_generation.wrapping_add(1);
        match self
            .decoration_draft
            .as_mut()
            .unwrap()
            .event(accepted, &guard, event, viewport, camera, true)
        {
            Ok(decorations::Effect::None) => {}
            Ok(decorations::Effect::Armed(_)) => {
                self.model.status = "Choose a point on the fictional artwork.".into();
            }
            Ok(decorations::Effect::Cancelled) => {
                self.decoration_draft = None;
                self.model.status = "Private outline canceled; artwork unchanged.".into();
            }
            Ok(decorations::Effect::Preview(ticket)) => {
                let sent = ticket.as_ref().clone();
                match self.submit_inner(
                    Box::new(move |m| m.preview_decoration(mount, sent)),
                    false,
                    false,
                ) {
                    Ok(()) => self.decoration_preview_pending = Some(*ticket),
                    Err(e) => {
                        let _ = self
                            .decoration_draft
                            .as_mut()
                            .unwrap()
                            .preview_rejected(&ticket);
                        self.model.status = e;
                    }
                }
            }
            Ok(decorations::Effect::Submit(sub)) => {
                let sent = sub.as_ref().clone();
                match self.submit_inner(
                    Box::new(move |m| m.apply_decoration(mount, sent)),
                    false,
                    false,
                ) {
                    Ok(()) => self.decoration_pending = Some(*sub),
                    Err(e) => {
                        let _ = self.decoration_draft.as_mut().unwrap().rejected(&sub);
                        self.model.status = e;
                    }
                }
            }
            Err(e) => self.model.status = e,
        }
    }
    pub(crate) fn decoration_canvas_event(
        &mut self,
        captured_open: bool,
        captured: Option<&decorations::CanvasGuard>,
        event: &CanvasEvent,
    ) -> bool {
        if matches!(event, CanvasEvent::CameraChanged(_)) {
            return false;
        }
        if !captured_open {
            return self.decoration_directory().is_some();
        }
        let Some(g) = captured else {
            return true;
        };
        if self.blocked()
            || self.other_decoration_dirty()
            || self.decoration_detached_dirty()
            || !self
                .decoration_view_data()
                .is_some_and(|d| d.guard() == *g.guard())
        {
            return true;
        }
        if let CanvasEvent::PlacementClicked(screen) = event {
            let Some(map) = self.active_map.as_ref() else {
                return true;
            };
            let viewport = map.canvas.viewport();
            let camera = map.canvas.camera();
            let Some(geometry) = map.canvas.geometry() else {
                return true;
            };
            if !(0.0..=viewport.width).contains(&screen.x)
                || !(0.0..=viewport.height).contains(&screen.y)
            {
                return true;
            }
            let point = geometry.screen_to_map(*screen);
            let (_, accepted) = self.model.decorations_loaded.as_ref().unwrap();
            match self
                .decoration_draft
                .as_mut()
                .unwrap()
                .stage_point(accepted, g, viewport, camera, point, true)
            {
                Ok(()) => {
                    self.editor_generation = self.editor_generation.wrapping_add(1);
                    self.model.status = "Artwork point selected; preview is read-only.".into();
                }
                Err(e) => self.model.status = e,
            }
        }
        true
    }
    fn compound_detached_dirty(&self) -> bool {
        !self.stale_compound_name.text.is_empty()
            || self.stale_compound_name.is_composing()
            || !self.stale_compound_label.text.is_empty()
            || self.stale_compound_label.is_composing()
    }
    fn compound_dirty(&self) -> bool {
        self.compound_detached_dirty()
            || self
                .compound_draft
                .as_ref()
                .is_some_and(compound::Draft::is_dirty)
    }
    fn other_compound_dirty(&self) -> bool {
        self.decoration_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.creature_dirty()
            || self.marker_dirty()
            || self.session_editor.capture_dirty()
            || self.artwork_dirty()
            || self.relationship_dirty()
            || self.faction_dirty()
            || self.public_card_dirty()
            || self.session_places_dirty()
            || self.other_record_editor_dirty()
    }
    fn sync_compound_draft(&mut self) {
        if self.compound_dirty() {
            return;
        }
        let Some((mount, accepted)) = self.model.compound_loaded.as_ref() else {
            self.compound_draft = None;
            self.compound_mount = None;
            return;
        };
        if self.model.creature_mount().as_ref() != Some(mount)
            || accepted.scope().revision != self.model.revision
            || accepted.scope().host_generation != self.generation
        {
            self.compound_draft = None;
            self.compound_mount = None;
            self.model.compound_loaded = None;
            return;
        }
        if self.compound_draft.is_none() {
            self.compound_mount = Some(mount.clone());
            self.compound_draft = Some(compound::Draft::new(accepted.clone()));
        }
    }
    pub(crate) fn compound_view_data(&self) -> Option<&compound::Draft> {
        let (mount, accepted) = self.model.compound_loaded.as_ref()?;
        let draft = self.compound_draft.as_ref()?;
        (self.compound_mount.as_ref() == Some(mount)
            && self.model.creature_mount().as_ref() == Some(mount)
            && accepted.scope().revision == self.model.revision
            && accepted.scope().host_generation == self.generation
            && draft.accepted() == accepted)
            .then_some(draft)
    }
    pub(crate) fn load_compound(&mut self) {
        if self.decoration_directory().is_some()
            || self.blocked()
            || self.draft_dirty()
            || self.map_label_dirty()
            || self.marker_view_data().is_some()
        {
            return;
        }
        let Some(mount) = self.model.creature_mount().filter(|m| m.map_id.is_some()) else {
            return;
        };
        let Some(epoch) = self.compound_epoch.checked_add(1) else {
            return;
        };
        self.compound_epoch = epoch;
        let scope = compound::Scope {
            host_generation: self.generation,
            package_path: mount.path.clone(),
            campaign_id: mount.campaign_id.clone(),
            revision: self.model.revision,
            layout_id: mount.layout,
            tab_id: mount.tab,
            map_id: mount.map_id.clone().unwrap(),
            mount_epoch: epoch,
        };
        self.show_map_authoring = false;
        self.show_map_tools = false;
        self.cancel_display_pointer();
        if let Some(map) = self.model.active_map.as_mut() {
            map.canvas.cancel();
        }
        self.report(move |m| m.load_compound(mount, scope));
    }
    fn compound_guard_current(&self, g: &compound::Guard) -> bool {
        self.compound_view_data().is_some_and(|d| d.guard() == *g)
    }
    pub(crate) fn compound_input(
        &mut self,
        g: &compound::Guard,
        field: compound::Field,
    ) -> &mut TextEdit {
        if !self.workspace_input_blocked()
            && !self.other_compound_dirty()
            && !self.compound_detached_dirty()
            && self.compound_guard_current(g)
        {
            self.editor_generation = self.editor_generation.wrapping_add(1);
            let (_, accepted) = self.model.compound_loaded.as_ref().unwrap();
            return self
                .compound_draft
                .as_mut()
                .unwrap()
                .input(accepted, g, field, true);
        }
        match field {
            compound::Field::Name => &mut self.stale_compound_name,
            compound::Field::Label => &mut self.stale_compound_label,
        }
    }
    pub(crate) fn compound_event(&mut self, g: compound::Guard, event: compound::Event) {
        if self.blocked()
            || self.other_compound_dirty()
            || self.compound_detached_dirty()
            || !self.compound_guard_current(&g)
        {
            return;
        }
        let Some(map) = self.active_map.as_ref() else {
            return;
        };
        let (mount, accepted) = self.model.compound_loaded.as_ref().unwrap();
        let mount = mount.clone();
        let viewport = map.canvas.viewport();
        let camera = map.canvas.camera();
        self.editor_generation = self.editor_generation.wrapping_add(1);
        match self
            .compound_draft
            .as_mut()
            .unwrap()
            .event(accepted, &g, event, viewport, camera, true)
        {
            Ok(compound::Effect::None) => {}
            Ok(compound::Effect::Armed(_)) => {
                self.model.status = "Click the artwork to choose a provisional point.".into()
            }
            Ok(compound::Effect::Cancelled) => {
                self.compound_draft = None;
                self.compound_mount = None;
                self.model.compound_loaded = None;
                self.model.status =
                    "Provisional location and pin canceled; no records created.".into();
            }
            Ok(compound::Effect::Submit(sub)) => {
                let sent = sub.as_ref().clone();
                match self.submit_inner(
                    Box::new(move |m| m.apply_compound(mount, sent)),
                    false,
                    false,
                ) {
                    Ok(()) => self.compound_pending = Some(*sub),
                    Err(e) => {
                        let _ = self.compound_draft.as_mut().unwrap().rejected(&sub);
                        self.model.status = e;
                    }
                }
            }
            Err(e) => self.model.status = e,
        }
    }
    pub(crate) fn compound_canvas_event(
        &mut self,
        captured_open: bool,
        captured: Option<&compound::CanvasGuard>,
        event: &CanvasEvent,
    ) -> bool {
        if matches!(event, CanvasEvent::CameraChanged(_)) {
            return false;
        }
        if !captured_open {
            return self.compound_view_data().is_some();
        }
        let Some(g) = captured else {
            return true;
        };
        if self.blocked()
            || self.other_compound_dirty()
            || self.compound_detached_dirty()
            || !self.compound_guard_current(g.guard())
        {
            return true;
        }
        if let CanvasEvent::PlacementClicked(screen) = event {
            let Some(map) = self.active_map.as_ref() else {
                return true;
            };
            let viewport = map.canvas.viewport();
            let camera = map.canvas.camera();
            let Some(geometry) = crate::map_canvas::Geometry::new(
                [map.record.width, map.record.height],
                viewport,
                camera,
            ) else {
                return true;
            };
            let point = geometry.screen_to_map(*screen);
            if !(0.0..=viewport.width).contains(&screen.x)
                || !(0.0..=viewport.height).contains(&screen.y)
            {
                return true;
            }
            let (_, accepted) = self.model.compound_loaded.as_ref().unwrap();
            match self
                .compound_draft
                .as_mut()
                .unwrap()
                .stage_point(accepted, g, viewport, camera, point, true)
            {
                Ok(()) => {
                    self.editor_generation = self.editor_generation.wrapping_add(1);
                    self.model.status =
                        "Review explicit artwork point; nothing created until Confirm.".into();
                }
                Err(e) => self.model.status = e,
            }
        }
        true
    }
    fn marker_dirty(&self) -> bool {
        self.marker_source.is_some()
            || self
                .marker_draft
                .as_ref()
                .is_some_and(creatures::MarkerDraft::is_dirty)
    }
    fn sync_marker_draft(&mut self) {
        if self.marker_dirty() {
            return;
        }
        let current = self.model.creature_mount();
        let Some((mount, registry, map)) = self.model.marker_loaded.as_ref() else {
            self.marker_draft = None;
            self.marker_mount = None;
            return;
        };
        if current.as_ref() != Some(mount)
            || !registry.matches(&mount.campaign_id, self.model.revision)
            || map.scope().revision != self.model.revision
        {
            self.model.marker_loaded = None;
            self.marker_draft = None;
            self.marker_mount = None;
            return;
        }
        if self.marker_host_generation != self.generation
            || self.marker_mount.as_ref() != Some(mount)
            || self
                .marker_draft
                .as_ref()
                .is_none_or(|d| d.guard().scope != *map.scope())
        {
            self.marker_draft = Some(creatures::MarkerDraft::new(map.scope().clone()));
            self.marker_mount = Some(mount.clone());
            self.marker_host_generation = self.generation;
            self.marker_page = 0;
            self.marker_source_page = 0;
        }
    }
    pub(crate) fn marker_view_data(
        &self,
    ) -> Option<(
        &creatures::MarkerDraft,
        &creatures::Registry,
        &creatures::AcceptedMap,
    )> {
        let (mount, r, map) = self.model.marker_loaded.as_ref()?;
        let draft = self.marker_draft.as_ref()?;
        (self.marker_host_generation == self.generation
            && self.marker_mount.as_ref() == Some(mount)
            && self.model.creature_mount().as_ref() == Some(mount)
            && map.scope().revision == self.model.revision)
            .then_some((draft, r, map))
    }
    pub(crate) fn retained_atlas_draft(&self) -> Vec<String> {
        let mut values = vec![];
        if let Some(d) = self.decoration_draft.as_ref().filter(|d| {
            d.is_dirty()
                && (d.in_flight() || self.decoration_view_data().is_none() || d.detached_dirty())
        }) {
            let g = d.guard();
            let (mode, kind, point) = d.retained_mode_point();
            values.push(format!(
                "Private decorative outline · map {} · revision {} · {mode:?} · {kind:?} · point {point:?}",
                g.scope.map_id, g.scope.revision
            ));
            for (caption, value, composition) in d.retained() {
                if !value.is_empty() {
                    values.push(format!("{caption}: {value}"));
                }
                if let Some(c) = composition {
                    values.push(format!("Uncommitted composition: {c}"));
                }
            }
        }
        for (name, input) in [
            "Detached artwork size",
            "Detached rotation",
            "Detached opening",
        ]
        .into_iter()
        .zip(&self.stale_decoration)
        {
            if !input.text.is_empty() {
                values.push(format!("{name}: {}", input.text));
            }
            if let Some((c, _)) = input.preedit() {
                values.push(format!("{name} composition: {c}"));
            }
        }
        if let Some(d) = self.compound_draft.as_ref().filter(|d| {
            d.is_dirty()
                && (d.in_flight()
                    || self.compound_view_data().is_none()
                    || self.compound_detached_dirty())
        }) {
            let g = d.guard();
            let (parent, destination) = d.retained_choices();
            values.push(format!("Compound new location+pin draft · map {} · revision {} · parent {parent:?} · destination {destination:?}",g.scope.map_id,g.scope.revision));
            if let Some(p) = d.ghost_point() {
                values.push(format!("Artwork point: {}, {}", p.x, p.y));
            }
            for (caption, text, composition) in d.retained() {
                if !text.is_empty() {
                    values.push(format!("{caption}: {text}"));
                }
                if let Some(p) = composition {
                    values.push(format!("Uncommitted composition: {p}"));
                }
            }
        }
        for (caption, e) in [
            ("Detached location name", &self.stale_compound_name),
            ("Detached pin label", &self.stale_compound_label),
        ] {
            if !e.text.is_empty() {
                values.push(format!("{caption}: {}", e.text));
            }
            if let Some((p, _)) = e.preedit() {
                values.push(format!("Uncommitted {caption}: {p}"));
            }
        }

        if let Some(c) = self
            .creature_composer
            .as_ref()
            .filter(|c| c.dirty() && (c.in_flight() || self.creature_view_data().is_none()))
        {
            values.push(format!(
                "Fictional creature draft · campaign {} · revision {}",
                c.guard().scope.campaign_id,
                c.guard().scope.revision
            ));
            if let Some(kind) = c.retained_kind() {
                values.push(format!("Exact form: {kind:?}"));
            }
            for (i, (text, preedit)) in c.retained().into_iter().enumerate() {
                if !text.is_empty() {
                    values.push(format!(
                        "{}: {}",
                        ["Source ID", "Version", "Name", "Private notes"][i],
                        text
                    ));
                }
                if let Some(p) = preedit {
                    values.push(format!("Uncommitted composition: {p}"));
                }
            }
        }
        if let Some(d) = self.marker_draft.as_ref().filter(|d| {
            (d.is_dirty() || self.marker_source.is_some())
                && (self.marker_view_data().is_none()
                    || self.reconcile_required.is_some()
                    || self.failed
                    || self.editor_conflict.is_some())
        }) {
            values.push(format!(
                "Private marker draft · map {} · revision {}",
                d.guard().scope.map_id,
                d.guard().scope.revision
            ));
            if let Some(action) = d.pending() {
                values.push(format!("{action:?}"));
            } else if let Some(source) = &self.marker_source {
                values.push(format!("Armed exact fictional source: {source:?}"));
            }
        }
        values
    }
    pub(crate) fn atlas_recovery_discard_allowed(&self) -> bool {
        !self.busy() && !self.dialog_pending() && self.reconcile_required.is_none()
    }
    pub(crate) fn detached_creature_input(&self) -> (&str, Option<&str>) {
        (
            &self.stale_creature_input.text,
            self.stale_creature_input.preedit().map(|(s, _)| s),
        )
    }
    pub(crate) fn discard_detached_creature_input(&mut self) {
        if self.busy() || self.dialog_pending() {
            return;
        }
        self.stale_creature_input = TextEdit::new("");
        self.editor_generation = self.editor_generation.wrapping_add(1);
    }
    pub(crate) fn marker_armed(&self) -> bool {
        self.marker_source.is_some()
    }
    pub(crate) fn marker_ghost(&self) -> Option<Point> {
        match self.marker_draft.as_ref()?.pending()? {
            creatures::MarkerAction::Place { point, .. } => Some(Point::new(point.x, point.y)),
            _ => None,
        }
    }
    pub(crate) fn marker_pages(&self) -> (usize, usize) {
        (self.marker_source_page, self.marker_page)
    }
    pub(crate) fn load_markers(&mut self) {
        if self.decoration_directory().is_some()
            || self.blocked()
            || self.draft_dirty()
            || self.map_label_dirty()
        {
            return;
        }
        let Some(mount) = self.model.creature_mount().filter(|m| m.map_id.is_some()) else {
            return;
        };
        let Some(epoch) = self.creature_epoch.checked_add(1) else {
            return;
        };
        self.creature_epoch = epoch;
        let scope = creatures::MapScope {
            campaign_id: mount.campaign_id.clone(),
            revision: self.model.revision,
            map_id: mount.map_id.clone().unwrap(),
            epoch,
        };
        self.show_map_authoring = false;
        self.show_map_tools = false;
        self.cancel_display_pointer();
        if let Some(map) = self.model.active_map.as_mut() {
            map.canvas.cancel();
        }
        self.report(move |m| m.load_markers(mount, scope));
    }
    pub(crate) fn close_markers(&mut self) {
        if self.blocked() || self.marker_dirty() {
            return;
        }
        self.marker_draft = None;
        self.marker_mount = None;
        self.model.marker_loaded = None;
    }
    fn marker_guard_current(&self, g: &creatures::MapGuard) -> bool {
        self.marker_view_data()
            .is_some_and(|(d, _, _)| d.guard() == *g)
    }
    pub(crate) fn marker_arm(&mut self, g: &creatures::MapGuard, source: creatures::Source) {
        if self.blocked() || self.draft_dirty() || !self.marker_guard_current(g) {
            return;
        }
        if self
            .marker_view_data()
            .is_some_and(|(_, r, _)| r.active_sources().iter().any(|(s, _)| s == &source))
        {
            if self.marker_draft.as_mut().unwrap().arm(g).is_err() {
                return;
            }
            self.marker_source = Some(source);
            self.editor_generation = self.editor_generation.wrapping_add(1);
            self.model.status = "Click the artwork to review a private marker.".into();
        }
    }
    pub(crate) fn marker_page(&mut self, g: &creatures::MapGuard, sources: bool, page: usize) {
        if self.blocked() || self.draft_dirty() || !self.marker_guard_current(g) {
            return;
        }
        let (_, r, map) = self.marker_view_data().unwrap();
        let len = if sources {
            r.active_sources().len()
        } else {
            map.markers().len()
        };
        if page <= len.saturating_sub(1) / 12 {
            if sources {
                self.marker_source_page = page;
            } else {
                self.marker_page = page;
            }
        }
    }
    fn marker_review(&mut self, g: &creatures::MapGuard, action: creatures::MarkerAction) {
        if self.blocked() || self.other_creature_dirty() || !self.marker_guard_current(g) {
            return;
        }
        let (_, r, map) = self.model.marker_loaded.as_ref().unwrap();
        match self
            .marker_draft
            .as_mut()
            .unwrap()
            .review(g, map, r, action)
        {
            Ok(()) => {
                self.marker_source = None;
                self.editor_generation = self.editor_generation.wrapping_add(1);
                self.model.status = "Review private marker edit; confirm explicitly.".into();
            }
            Err(e) => self.model.status = e,
        }
    }
    pub(crate) fn marker_remove_review(&mut self, g: &creatures::MapGuard, id: String) {
        if self.draft_dirty() {
            return;
        }
        self.marker_review(
            g,
            creatures::MarkerAction::Remove {
                key: creatures::MarkerKey {
                    map_id: g.scope.map_id.clone(),
                    token_id: id,
                },
            },
        );
    }
    pub(crate) fn marker_cancel(&mut self, g: &creatures::MapGuard) {
        if self.blocked() || !self.marker_guard_current(g) {
            return;
        }
        match self.marker_draft.as_mut().unwrap().cancel(g) {
            Ok(()) => {
                self.marker_source = None;
                self.editor_generation = self.editor_generation.wrapping_add(1);
                self.model.status = "Private marker draft canceled.".into();
            }
            Err(e) => self.model.status = e,
        }
    }
    pub(crate) fn marker_confirm(&mut self, g: &creatures::MapGuard) {
        if self.blocked() || self.other_creature_dirty() || !self.marker_guard_current(g) {
            return;
        }
        let (mount, r, map) = self.model.marker_loaded.as_ref().unwrap();
        let mount = mount.clone();
        match self.marker_draft.as_mut().unwrap().confirm(g, map, r) {
            Ok(sub) => {
                let sent = sub.clone();
                match self.submit_inner(
                    Box::new(move |m| m.apply_marker(mount, sent)),
                    false,
                    false,
                ) {
                    Ok(()) => self.marker_pending = Some(sub),
                    Err(e) => {
                        let _ = self.marker_draft.as_mut().unwrap().rejected(&sub);
                        self.model.status = e;
                    }
                }
            }
            Err(e) => self.model.status = e,
        }
    }
    pub(crate) fn marker_canvas_event(
        &mut self,
        g: Option<&creatures::MapGuard>,
        scope: Option<&CanvasScope>,
        event: &CanvasEvent,
    ) -> bool {
        if matches!(event, CanvasEvent::CameraChanged(_)) {
            return false;
        }
        if g.is_none() {
            return self.marker_view_data().is_some();
        }
        let g = g.unwrap();
        if !self.marker_guard_current(g) || self.blocked() {
            return true;
        }
        if let CanvasEvent::PlacementClicked(screen) = event
            && let Some(source) = self.marker_source.clone()
        {
            let Some(map) = self.active_map.as_ref() else {
                return true;
            };
            let Some(identity) = self.map_editor.identity() else {
                return true;
            };
            let Some(scope) = scope.filter(|s| {
                s.matches_view(map.canvas.viewport(), map.canvas.camera())
                    && s.matches_identity(identity)
            }) else {
                return true;
            };
            let _ = scope;
            let viewport = map.canvas.viewport();
            let Some(geometry) = crate::map_canvas::Geometry::new(
                [map.record.width, map.record.height],
                viewport,
                map.canvas.camera(),
            ) else {
                return true;
            };
            let point = geometry.screen_to_map(*screen);
            if point.in_map()
                && (0.0..=viewport.width).contains(&screen.x)
                && (0.0..=viewport.height).contains(&screen.y)
            {
                self.marker_review(
                    g,
                    creatures::MarkerAction::Place {
                        source,
                        point: creatures::Point {
                            x: point.x,
                            y: point.y,
                        },
                    },
                );
            } else {
                self.model.status = "Click on the artwork.".into();
            }
        }
        true
    }
    pub(crate) fn search_lens(&mut self) -> &mut SearchPanel {
        &mut self.record_search
    }
    pub(crate) fn search_event(&mut self, event: SearchEvent) {
        if !self.model.search_focused() {
            return;
        }
        let Some(context) = self.search_context() else {
            return;
        };
        let dirty = self.blocked() || self.draft_dirty() || self.model.map_label_dirty();
        match self.record_search.begin(event, &context, dirty) {
            Ok(Some(SearchIntent::Query(command))) => {
                let submitted = command.clone();
                if let Err(error) =
                    self.submit_inner(Box::new(move |m| m.query_records(submitted)), false, false)
                {
                    let _ = self.record_search.rejected(&command, &error);
                    self.model.status = error;
                }
            }
            Ok(Some(SearchIntent::Open {
                context,
                target,
                status,
            })) => self.report(move |m| m.open_record_target(context, target, status)),
            Ok(None) => {}
            Err(error) => self.model.status = error,
        }
    }
    pub(crate) fn lifecycle_event(&mut self, event: LifecycleEvent) {
        if !self.scroll_mode_change_ready() {
            return;
        }
        let Some(scope) = self.focused_record_scope() else {
            return;
        };
        let dirty = self.blocked()
            || self.draft_dirty()
            || self.model.map_label_dirty()
            || self.npc_editing()
            || self.dossier_editing();
        let Some(panel) = self.model.lifecycle_panel.as_mut() else {
            return;
        };
        match panel.begin(event, &scope, dirty) {
            Ok(Some(command)) => {
                let submitted = command.clone();
                if let Err(error) = self.submit_inner(
                    Box::new(move |m| m.lifecycle_command(submitted)),
                    false,
                    false,
                ) {
                    if let Some(panel) = self.model.lifecycle_panel.as_mut() {
                        let _ = panel.rejected(&command);
                    }
                    self.model.status = error;
                }
            }
            Ok(None) => {}
            Err(error) => self.model.status = error,
        }
    }
    pub(crate) fn archive_event(&mut self, event: DirectoryEvent) {
        if !self.model.archive_focused() {
            return;
        }
        let Some(campaign) = self.campaign.as_ref() else {
            return;
        };
        let Some(directory) = self.archive_directory.as_ref() else {
            return;
        };
        match directory.handle(
            event,
            &campaign.id,
            self.revision,
            self.blocked() || self.draft_dirty() || self.model.map_label_dirty(),
        ) {
            Ok(DirectoryIntent::Query(query)) => {
                if let Err(error) =
                    self.submit_inner(Box::new(move |m| m.query_archive(query)), false, false)
                {
                    self.model.status = error;
                }
            }
            Ok(DirectoryIntent::Open { target, status }) => {
                if let Some(context) = self.search_context() {
                    self.report(move |m| m.open_record_target(context, target, status));
                }
            }
            Err(error) => self.model.status = error,
        }
    }
    fn ordinary_scroll_eligible(&self, destination: &Destination, focused: bool) -> bool {
        use crate::workspace::DirectoryKind::*;
        if self.shell_mode != shell::Mode::Gm
            || self.settings.is_some()
            || self.palette.is_some()
            || self.editor_conflict.is_some()
        {
            return false;
        }
        match destination {
            Destination::Directory { directory } => {
                matches!(
                    directory,
                    Characters | Sessions | Threads | Locations | Factions | Maps
                ) && (!focused || *directory != Characters || self.creature_view_data().is_none())
            }
            Destination::Record {
                record_kind:
                    RecordKind::Npc
                    | RecordKind::Session
                    | RecordKind::Thread
                    | RecordKind::Location
                    | RecordKind::Faction
                    | RecordKind::Scene,
                ..
            } => {
                // Only the ordinary focused owner editor participates, not
                // its dedicated authoring or lifecycle modes. Session Read /
                // Quick Capture and Edit share this outer record viewport.
                focused
                    && !self.show_relationships
                    && !self.show_faction_panel
                    && !self.show_public_card
                    && !self.show_session_places
                    && self.artwork_editor.guard().is_none()
                    && self.editor_ready(destination)
                    && self.focused_record_scope().is_some_and(|scope| {
                        self.lifecycle_panel
                            .as_ref()
                            .is_some_and(|panel| panel.may_edit(&scope))
                    })
            }
            _ => false,
        }
    }
    // Each visible pane has its own incarnation and latest direct intent.
    // Cap retained mounts/queued intents to the same bounded visible-pane policy
    // as private comparisons; older callbacks are never admitted by key alone.
    const MAX_DIRECTORY_MOUNTS: usize = 8;
    fn directory_epoch_for(&self, pane: Id) -> u64 {
        let mut epochs = self.directory_pane_epochs.borrow_mut();
        *epochs.entry(pane).or_insert_with(|| {
            let next = self.directory_next_pane_epoch.get().wrapping_add(1);
            self.directory_next_pane_epoch.set(next);
            next
        })
    }
    fn directory_mounts(&self) -> Vec<(Id, Id, Destination, bool)> {
        let Some(w) = self.workspace.as_ref() else {
            return vec![];
        };
        let focus = w.state.working.focused_pane;
        // The focused camera and specialized catalog have separate serial
        // revision queues. This increment deliberately admits only layouts
        // with an ordinary focused editor/directory, avoiding competing
        // unacknowledged preference revisions without changing either queue.
        if !w
            .focused_tab()
            .is_some_and(|tab| self.ordinary_scroll_eligible(&tab.destination, true))
        {
            return vec![];
        }
        let mut panes = Vec::new();
        w.state.working.tree.collect_panes(&mut panes);
        // Keep the existing focused editor eligible even in a large layout.
        panes.sort_by_key(|p| (*p != focus, *p));
        panes
            .into_iter()
            .filter_map(|pane| {
                let tab = w.state.working.tree.active_tab(pane)?;
                let focused = pane == focus;
                self.ordinary_scroll_eligible(&tab.destination, focused)
                    .then(|| (pane, tab.id, tab.destination.clone(), focused))
            })
            .take(Self::MAX_DIRECTORY_MOUNTS)
            .collect()
    }
    pub(crate) fn directory_scroll_view(
        &self,
        pane_id: Id,
        tab: &Tab,
    ) -> Option<(DirectoryScrollScope, String, f32, f32)> {
        let w = self.workspace.as_ref()?;
        let focused = pane_id == w.state.working.focused_pane;
        if !self.directory_mounts().iter().any(|(p, t, d, f)| {
            *p == pane_id && *t == tab.id && d == &tab.destination && *f == focused
        }) {
            return None;
        }
        let scope = DirectoryScrollScope {
            host_generation: self.generation,
            mode_generation: self.mode_generation,
            mount_epoch: self.directory_mount_epoch.get(),
            pane_epoch: self.directory_epoch_for(pane_id),
            focused,
            campaign_id: w.campaign_id.clone(),
            path: self.active_path.clone(),
            campaign_revision: self.revision,
            workspace_revision: w.workspace_revision,
            layout_id: w.state.active_layout,
            pane_id,
            tab_id: tab.id,
            destination: tab.destination.clone(),
        };
        scope.tab(&self.model)?;
        let mut path_hash = std::collections::hash_map::DefaultHasher::new();
        scope.path.hash(&mut path_hash);
        let key = format!(
            "directory-scroll-{}-{}-{}-{}-{}-{}-{}-{}-{}-{}-{:?}-{}",
            self.generation,
            self.mode_generation,
            self.directory_mount_epoch.get(),
            scope.pane_epoch,
            scope.campaign_id,
            path_hash.finish(),
            scope.campaign_revision,
            scope.layout_id,
            pane_id,
            tab.id,
            scope.destination,
            focused
        );
        let (x, y) = self
            .directory_scroll
            .borrow()
            .get(&pane_id)
            .filter(|s| s.scope == scope)
            .map_or((tab.position.scroll_x, tab.position.scroll_y), |s| {
                (s.x, s.y)
            });
        Some((scope, key, x as f32, y as f32))
    }
    pub(crate) fn directory_scroll_observer(
        &self,
        scope: DirectoryScrollScope,
    ) -> impl Fn(rune::ScrollPos) + 'static {
        self.directory_observer_scope
            .borrow_mut()
            .insert(scope.pane_id, scope.clone());
        let active = self.directory_observer_scope.clone();
        let events = self.directory_scroll.clone();
        let wake = self.waker.clone();
        let blocked = self.workspace_input_blocked();
        // A record editor wraps to the pane, so it has a vertical-only
        // viewport. Preserve any accepted horizontal position untouched.
        let record_x = matches!(&scope.destination, Destination::Record { .. })
            .then(|| scope.tab(&self.model).map(|tab| tab.position.scroll_x))
            .flatten();
        move |pos| {
            if blocked
                || active.borrow().get(&scope.pane_id) != Some(&scope)
                || !matches!(
                    pos.source,
                    rune::ScrollSource::Direct | rune::ScrollSource::Momentum
                )
            {
                return;
            }
            let x =
                record_x.unwrap_or_else(|| f64::from(pos.offset[0].clamp(0., pos.max[0].max(0.))));
            let y = f64::from(pos.offset[1].clamp(0., pos.max[1].max(0.)));
            if !x.is_finite() || !y.is_finite() || x > 1e9 || y > 1e9 {
                return;
            }
            let mut events = events.borrow_mut();
            if !events.contains_key(&scope.pane_id) && events.len() >= Self::MAX_DIRECTORY_MOUNTS {
                return;
            }
            events.insert(
                scope.pane_id,
                DirectoryScroll {
                    scope: scope.clone(),
                    x,
                    y,
                    due: Instant::now() + Duration::from_millis(220),
                },
            );
            drop(events);
            if let Some(wake) = &wake {
                wake();
            }
        }
    }
    pub(crate) fn invalidate_directory_scroll_mount(&self) {
        if !self.directory_observer_scope.borrow().is_empty() {
            self.directory_observer_scope.borrow_mut().clear();
            self.directory_pane_epochs.borrow_mut().clear();
            self.directory_focused_mounted.set(false);
            self.directory_mount_epoch
                .set(self.directory_mount_epoch.get().wrapping_add(1));
        }
    }
    fn scroll_mode_change_ready(&mut self) -> bool {
        if !self.directory_scroll.borrow().is_empty() {
            self.model.status =
                "Wait for the view position checkpoint before changing editor mode.".into();
            return false;
        }
        true
    }
    pub(crate) fn begin_directory_scroll_render(&self) {
        let old = std::mem::take(&mut *self.directory_observer_scope.borrow_mut());
        let mounts = self.directory_mounts();
        let new_focused = mounts.iter().any(|(_, _, _, f)| *f);
        let old_focused = self.directory_focused_mounted.replace(new_focused);
        if old_focused != new_focused {
            // Keep existing focused artwork/editor incarnation semantics.
            self.directory_mount_epoch
                .set(self.directory_mount_epoch.get().wrapping_add(1));
        }
        self.directory_pane_epochs.borrow_mut().retain(|p, _| {
            mounts.iter().any(|(pane, tab, dest, focused)| {
                pane == p
                    && old.get(p).is_some_and(|s| {
                        s.tab_id == *tab && s.destination == *dest && s.focused == *focused
                    })
            })
        });
    }
    fn directory_scope_current(&self, scope: &DirectoryScrollScope) -> bool {
        self.shell_mode == shell::Mode::Gm
            && scope.host_generation == self.generation
            && scope.mode_generation == self.mode_generation
            && scope.mount_epoch == self.directory_mount_epoch.get()
            && self.directory_pane_epochs.borrow().get(&scope.pane_id) == Some(&scope.pane_epoch)
            && scope.tab(&self.model).is_some()
            && self.directory_mounts().iter().any(|(p, t, d, f)| {
                *p == scope.pane_id
                    && *t == scope.tab_id
                    && d == &scope.destination
                    && *f == scope.focused
            })
    }
    fn scroll_pending(&self) -> bool {
        !self.directory_scroll.borrow().is_empty() || !self.catalog_scrolls.borrow().is_empty()
    }
    pub fn catalog_scroll_observer(
        &self,
        scope: CatalogScope,
    ) -> impl Fn(rune::ScrollPos) + 'static {
        let events = self.catalog_scrolls.clone();
        let wake = self.waker.clone();
        let blocked = self.blocked();
        move |pos| {
            if blocked
                || !matches!(
                    pos.source,
                    rune::ScrollSource::Direct | rune::ScrollSource::Momentum
                )
            {
                return;
            }
            let x = f64::from(pos.offset[0].clamp(0., pos.max[0].max(0.)));
            let y = f64::from(pos.offset[1].clamp(0., pos.max[1].max(0.)));
            if !x.is_finite() || !y.is_finite() || x > 1e9 || y > 1e9 {
                return;
            }
            let mut events = events.borrow_mut();
            if events.len() >= 64 && !events.contains_key(&scope) {
                return;
            }
            events.insert(
                scope.clone(),
                CatalogScroll {
                    scope: scope.clone(),
                    x,
                    y,
                    due: Instant::now() + Duration::from_millis(220),
                },
            );
            if let Some(wake) = &wake {
                wake();
            }
        }
    }
    pub fn setup(&mut self, waker: Waker) {
        self.waker = Some(waker.clone());
        self.output_displays = Self::display_choices(&rune::displays());
        self.start_owned_worker(reconciliation::FreshHost::initial(self.generation));
    }
    fn start_owned_worker(&mut self, intent: reconciliation::FreshHost) {
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let (monitor, permit) =
            match crate::host_transport::TerminationMonitor::new(intent.generation) {
                Ok(pair) => pair,
                Err(e) => {
                    self.fail_closed(e);
                    return;
                }
            };
        self.termination_monitor = Some(monitor);
        self.startup_intent = Some(intent);
        self.starting = true;
        let worker = Worker::start(
            move || Client::start_monitored(permit).map(Some),
            |host, task: Task| {
                let Task {
                    mut model,
                    operation,
                    stopping,
                    submitted_preview,
                } = task;
                // Host ownership never crosses to the UI, even on completion.
                // Temporarily move it into the worker-local state-machine.
                std::mem::swap(host, &mut model.host);
                let result = operation(&mut model);
                let result = if result.is_ok()
                    && !stopping
                    && model.host_baseline_ack.is_none()
                    && model.note_media_result.is_none()
                    && model.image_job_reply.is_none()
                    && model.comparison_result.is_none()
                {
                    model.refresh_record_controls()
                } else {
                    result
                };
                let uncertain = model.host.as_mut().and_then(Client::take_uncertain);
                let unavailable = model.host.as_mut().and_then(Client::take_unavailable);
                let unrecognized_ack = model.host.as_mut().and_then(Client::take_unrecognized_ack);
                let rejection = model.host.as_mut().and_then(Client::take_rejection);
                std::mem::swap(host, &mut model.host);
                Ok(Outcome {
                    model,
                    error: result.err(),
                    uncertain,
                    unavailable,
                    unrecognized_ack,
                    rejection,
                    stopping,
                    submitted_preview,
                })
            },
            move || waker(),
        );
        match worker {
            Ok(worker) => self.worker = Some(worker),
            Err(error) => {
                self.fail_closed(format!("Host worker failed to start: {error}"));
                if let Some(failed) = &mut self.failed_host {
                    let _ = failed.worker_joined(self.generation);
                }
            }
        }
    }
    fn start_fresh_snapshot(&mut self) {
        let Some(intent) = self.startup_intent.take() else {
            self.fail_closed("Unexpected host startup.".into());
            return;
        };
        let generation = self.generation;
        let guard = self.guard();
        #[cfg(feature = "development-fixture")]
        let allow_fixture = self.launch_candidate.is_none();
        let task = Task {
            model: Model::empty(),
            operation: Box::new(move |m| {
                let before = m.host()?.state_subscribe()?;
                let snapshot = m.host()?.inspect()?;
                let endpoint = if m.host()?.presenter_live()?.is_none() {
                    reconciliation::PublicEndpoint::Null
                } else {
                    reconciliation::PublicEndpoint::Invalid
                };
                let after = m.host()?.state_subscribe()?;
                let meta = reconciliation::SnapshotMeta {
                    campaign: snapshot
                        .campaign
                        .as_ref()
                        .map(|c| reconciliation::ScopedRevision {
                            campaign_id: c.id.clone(),
                            revision: snapshot.revision,
                        }),
                    campaign_revision: snapshot.revision,
                    dirty: snapshot.dirty,
                    saved: snapshot.path.is_some(),
                    workspace: None,
                    history_revision: None,
                    presenter: None,
                    public_endpoint: endpoint,
                };
                intent.validate_startup(generation, &before, &meta, &after)?;
                m.accept_snapshot(snapshot, true);
                m.host_baseline_ack = Some(after);
                m.status = "Ready. Create or open a campaign.".into();
                #[cfg(feature = "development-fixture")]
                if generation == 1
                    && allow_fixture
                    && let Some(path) = std::env::var_os("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH")
                {
                    m.seed_fixture(std::path::Path::new(&path))?;
                    let baseline = m.host()?.state_subscribe()?;
                    baseline.validate()?;
                    m.host_baseline_ack = Some(baseline);
                }
                Ok(())
            }),
            stopping: false,
            submitted_preview: self.model.preview_mode,
        };
        match self.worker.as_mut().unwrap().submit(guard, task) {
            Ok(_) => self.startup_pending = true,
            Err(e) => self.fail_closed(format!("Could not validate fresh host: {e:?}")),
        }
    }
    pub fn can_check_host(&self) -> bool {
        !self.blocked() && self.host_baseline.is_some()
    }
    pub fn check_host_state(&mut self) {
        if !self.can_check_host() {
            return;
        }
        let mut prior = self.host_baseline.clone().unwrap();
        let expected = reconciliation::Vector {
            campaign_revision: self.model.revision,
            workspace_revision: self
                .model
                .workspace
                .as_ref()
                .map(|s| s.workspace_revision)
                .unwrap_or(0),
            presentation_revision: self
                .model
                .presenter
                .as_ref()
                .map(|s| s.presentation_revision)
                .unwrap_or(0),
            active: self.model.campaign.is_some(),
            dirty: self.model.campaign_dirty,
            saved: self.model.active_path.is_some(),
        };
        let guard = self.guard();
        let task = Task {
            model: Model::empty(),
            stopping: false,
            submitted_preview: self.model.preview_mode,
            operation: Box::new(move |m| {
                for _ in 0..3 {
                    let page = m
                        .host()?
                        .state_events(&reconciliation::Pull::new(&prior, 128)?)?;
                    prior.validate_successor(page.baseline())?;
                    match page.validate(&prior, 128)? {
                        reconciliation::PageResult::Continue(next) => prior = next,
                        reconciliation::PageResult::CaughtUp(next) => {
                            let mut comparison = next.state;
                            if !expected.active {
                                comparison.workspace_revision = 0;
                                comparison.presentation_revision = 0;
                            }
                            if comparison != expected {
                                return Err(
                                    "Host state differs from last accepted revisions.".into()
                                );
                            }
                            m.host_baseline_ack = Some(next);
                            return Ok(());
                        }
                        reconciliation::PageResult::ResnapshotRequired => {
                            return Err(
                                "State cursor gap; explicit authoritative Refresh required.".into(),
                            );
                        }
                    }
                }
                Err("State cursor did not catch up within the bounded read-only check.".into())
            }),
        };
        if self
            .worker
            .as_mut()
            .is_some_and(|w| w.submit(guard, task).is_ok())
        {
            self.cursor_check_pending = true;
            self.model.status = "Checking host state (read only)…".into();
        }
    }
    pub fn restart_waiting_message(&self) -> Option<&'static str> {
        use crate::host_transport::TerminationStatus;
        if !self.failed || self.can_restart() {
            return None;
        }
        Some(
            match self.termination_monitor.as_ref().map(|m| m.status()) {
                Some(TerminationStatus::ReaperFailed { .. } | TerminationStatus::Unconfirmed)
                | None => {
                    "Old host termination unconfirmed; restart unavailable. No attach or replay."
                }
                _ => {
                    "Waiting for the old worker to join and its owned child to be confirmed exited."
                }
            },
        )
    }
    pub fn can_restart(&self) -> bool {
        self.failed
            && !self.busy()
            && !self.dialog_pending()
            && self.worker.is_none()
            && self
                .failed_host
                .as_ref()
                .is_some_and(reconciliation::FailedHost::ready)
    }
    pub fn restart_armed(&self) -> bool {
        self.restart_armed
    }
    pub fn review_restart(&mut self) {
        if self.can_restart() {
            self.restart_armed = true;
        }
    }
    pub fn cancel_restart(&mut self) {
        self.restart_armed = false;
    }
    pub fn confirm_restart(&mut self) {
        if !self.can_restart() || !self.restart_armed {
            return;
        }
        self.restart_armed = false;
        let Some(gate) = self.failed_host.take() else {
            return;
        };
        let intent = match gate.explicit_restart() {
            Ok(intent) => intent,
            Err(gate) => {
                self.failed_host = Some(gate);
                return;
            }
        };
        self.generation = intent.generation;
        self.failed = false;
        self.model.status =
            "Starting a fresh empty host; no operation will be retried or package opened.".into();
        self.start_owned_worker(intent);
    }
    fn retire_submission_tickets(&mut self) {
        self.decoration_pending = None;
        self.decoration_preview_pending = None;
        self.compound_pending = None;
        self.marker_pending = None;
        self.creature_pending = None;
        self.relationship_pending = None;
        self.faction_pending = None;
        self.card_pending = None;
        self.places_pending = None;
        self.artwork_picker = None;
        self.note_image_picker = None;
        self.cancel_note_media();
        if let Some((ticket, _)) = self.pending_map_prepare.take() {
            self.map_create.cancel_prepare(&ticket);
        }
        if let Some(ticket) = self.pending_artwork_prepare.take() {
            self.artwork_editor.cancel_prepare(&ticket);
        }
        if let Some(ticket) = self.pending_scene_prepare.take() {
            self.scene_editor.cancel_prepare(&ticket);
        }
        self.camera_pending = None;
        self.heartbeat_pending = None;
        self.hint_tick_pending = None;
        self.hint_tick_failed = None;
        self.host_rejection = None;
        self.cancel_docking();
        self.cancel_display_pointer();
        self.recovery_view.invalidate();
    }
    fn adopt_fresh_snapshot(&mut self, mut outcome: Outcome) {
        self.startup_pending = false;
        if let Some(error) = outcome
            .uncertain
            .or(outcome.error)
            .or(outcome.unrecognized_ack)
            .or(outcome.unavailable)
        {
            self.fail_closed(format!("Fresh host validation failed: {error}"));
            return;
        }
        let Some(baseline) = outcome.model.host_baseline_ack.take() else {
            self.fail_closed("Fresh host missing verified baseline.".into());
            return;
        };
        if (self.generation > 1 || self.launch_candidate.is_some())
            && (baseline.validate().is_err()
                || baseline.cursor.sequence != 0
                || baseline.state != reconciliation::Vector::default()
                || self
                    .host_baseline
                    .as_ref()
                    .is_some_and(|old| old.cursor.host_epoch == baseline.cursor.host_epoch)
                || outcome.model.campaign.is_some()
                || outcome.model.active_path.is_some()
                || outcome.model.revision != 0
                || outcome.model.campaign_dirty
                || outcome.model.workspace.is_some()
                || outcome.model.presenter.is_some()
                || outcome.model.player.is_some())
        {
            self.fail_closed("Fresh host acknowledgement was not empty and stopped.".into());
            return;
        }
        if self.generation > 1 {
            if self.model.campaign.is_some()
                || self.model.active_path.is_some()
                || self.retired_host_notice.is_none()
            {
                self.retired_host_notice = Some(format!(
                    "Previous host: {} • revision {} • {}. Reopen a saved package explicitly; uncertain unsaved host changes were not replayed.",
                    self.model
                        .active_path
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "unsaved/inactive".into()),
                    self.model.revision,
                    if self.model.campaign_dirty {
                        "dirty"
                    } else {
                        "not dirty at last acknowledgement"
                    }
                ));
            }
            let mut retain = |label: &str, field: &TextEdit| {
                self.retired_host_texts
                    .push((label.into(), field.text.clone()));
                if let Some((preedit, _)) = field.preedit() {
                    self.retired_host_texts
                        .push((format!("{label} (uncommitted composition)"), preedit.into()));
                }
            };
            if self.model.npc_draft_dirty() || self.model.description.is_composing() {
                retain("NPC description", &self.model.description);
            }
            if !self.stale_description.text.is_empty() || self.stale_description.is_composing() {
                retain("Detached NPC description", &self.stale_description);
            }
            if let Some(map) = self.model.active_map.as_ref()
                && (map.label_dirty() || map.public_label.is_composing())
            {
                retain("Map public label", &map.public_label);
            }
            for (label, field) in [
                ("Campaign name", &self.model.campaign_name),
                ("Open path", &self.model.open_path),
                ("Save path", &self.model.save_path),
                ("NPC creation name", &self.model.npc_name),
                ("Layout name", &self.model.layout_name),
            ] {
                if (!field.is_pristine() && !field.text.is_empty()) || field.is_composing() {
                    retain(label, field);
                }
            }
            for (label, value, preedit) in self.retained_inventory_fields() {
                self.retired_host_texts.push((label.clone(), value));
                if let Some(preedit) = preedit {
                    self.retired_host_texts
                        .push((format!("{label} (uncommitted composition)"), preedit));
                }
            }
            self.inventory_editor.discard();
            self.stale_inventory.discard();
            self.inventory_edit_scope = None;
            self.stale_description = TextEdit::new("");
            self.npc_epoch = self.npc_epoch.wrapping_add(1);
            self.reconcile_required = None;
            self.reconciling = false;
            self.stop_requested = false;
            self.stop_from_player_close = false;
            self.deferred_exit = None;
            self.deferred_confirm = None;
            self.confirmed_exit_after_stop = None;
            self.retire_submission_tickets();
            self.catalog_scrolls.borrow_mut().clear();
            self.directory_scroll.borrow_mut().clear();
            self.close_player_ui();
            self.shell_mode = shell::Mode::Gm;
            self.mode_generation = self.mode_generation.wrapping_add(1);
            self.directory_observer_scope.borrow_mut().clear();
            self.navigation_attempt = None;
            outcome.model.close_player();
        }
        // Consume once after the initial strict empty host bracket. A
        // launch path is UI-local text, not a host request or a retry.
        let candidate = self.launch_candidate.take();
        if self.generation == 1
            && let Some(candidate) = candidate
        {
            outcome.model.open_path = TextEdit::new(candidate.text());
            outcome.model.status =
                "Launch folder selected. Choose Open to confirm; no campaign opened.".into();
        }
        self.image_jobs =
            crate::image_jobs::Controller::new(self.generation, baseline.cursor.host_epoch.clone())
                .ok();
        self.image_job_ticket = None;
        self.image_job_request = None;
        self.model = outcome.model;
        self.host_baseline = Some(baseline);
        self.starting = false;
        if self.external_dirty() || !self.retired_host_texts.is_empty() {
            self.editor_conflict = Some(
                "Previous host drafts retained for copy or explicit discard; no automatic write."
                    .into(),
            );
        } else if self.editor_conflict.is_none() {
            let _ = self.sync_editors(false);
        }
    }
    pub fn discard_retired_host_texts(&mut self) {
        if !self.busy() && !self.dialog_pending() {
            self.retired_host_texts.clear();
            if !self.external_dirty() && self.recovery_draft.is_none() {
                self.editor_conflict = None;
                self.editor_generation = self.editor_generation.wrapping_add(1);
                self.discard_all_editors();
                if let Err(error) = self.sync_editors(false) {
                    self.editor_conflict = Some(error);
                }
            }
        }
    }
    pub fn busy(&self) -> bool {
        self.projector_start.is_some()
            || self.starting
            || self
                .worker
                .as_ref()
                .is_some_and(|w| w.outstanding().is_some())
    }
    pub fn output_cleared_pending_stop(&self) -> bool {
        self.stop_requested
    }
    fn external_dirty(&self) -> bool {
        self.session_editor.capture_dirty() || self.record_editor_dirty()
    }
    pub(crate) fn session_places_dirty(&self) -> bool {
        self.session_places
            .as_ref()
            .is_some_and(PlaceComposer::is_dirty)
    }
    pub(crate) fn artwork_dirty(&self) -> bool {
        self.artwork_editor.is_dirty()
            || self.npc_artwork_subeditor.is_some()
            || self.dossier_artwork_subeditor.is_some()
            || self.artwork_editor.has_late_path()
            || self.stale_artwork_editor.has_late_path()
    }
    pub(crate) fn artwork_late_paths(&self) -> [(&str, Option<&str>); 2] {
        [
            self.artwork_editor.late_path(),
            self.stale_artwork_editor.late_path(),
        ]
    }
    fn record_editor_dirty(&self) -> bool {
        self.decoration_dirty()
            || self.compound_dirty()
            || self.marker_dirty()
            || self.creature_dirty()
            || self.artwork_dirty()
            || self.relationship_dirty()
            || self.faction_dirty()
            || self.public_card_dirty()
            || self.session_places_dirty()
            || self.other_record_editor_dirty()
    }
    pub(crate) fn relationship_dirty(&self) -> bool {
        self.relationship_draft
            .as_ref()
            .is_some_and(RelationshipDraft::is_dirty)
            || self.stale_relationship.is_dirty()
    }
    pub(crate) fn retained_relationship_labels(&self) -> Vec<(String, &str, Option<&str>)> {
        self.relationship_draft
            .as_ref()
            .into_iter()
            .flat_map(RelationshipDraft::retained_labels)
            .chain(self.stale_relationship.retained_labels())
            .collect()
    }
    fn relationship_scope_for(&self, r: &AcceptedEditor) -> Option<RelationshipScope> {
        if self
            .model
            .campaign
            .as_ref()
            .is_none_or(|c| c.id != r.campaign_id || r.target.is_archived(c))
            || self.model.revision != r.revision
            || self.model.focused_editor_target().as_ref() != Some(&r.target)
        {
            return None;
        }
        RelationshipScope::scoped(
            self.generation,
            self.active_path.clone(),
            &r.campaign_id,
            r.revision,
            relationship_target(&r.target)?,
        )
        .ok()
    }
    pub(crate) fn relationship_scope(&self) -> Option<RelationshipScope> {
        let r = self.loaded_editor.as_ref()?;
        if self.model.editor_record.as_ref() != Some(r) {
            return None;
        }
        let scope = self.relationship_scope_for(r)?;
        self.relationship_draft
            .as_ref()
            .filter(|d| d.scope() == &scope)?;
        Some(scope)
    }
    fn mount_relationship(&mut self, r: &AcceptedEditor) -> Result<(), String> {
        let scope = self
            .relationship_scope_for(r)
            .ok_or("Relationship scope unavailable.")?;
        let index = self.model.relationship_index(&scope)?;
        let draft = RelationshipDraft::new(scope, &r.record)?;
        self.relationship_draft = Some(draft);
        self.relationship_index = Some(index);
        Ok(())
    }
    pub(crate) fn relationship_open_allowed(&self) -> bool {
        !self.blocked()
            && !self.draft_dirty()
            && !self.npc_editing()
            && !self.dossier_editing()
            && self.relationship_scope().is_some()
            && !self.show_faction_panel
            && !self.show_public_card
            && !self.show_session_places
            && self.artwork_editor.guard().is_none()
    }
    fn rebase_relationship_owner_editor(&mut self, r: &AcceptedEditor) -> Result<(), String> {
        match r.target {
            EditorTarget::Npc { .. } => {
                self.npc_epoch = self.npc_epoch.wrapping_add(1);
                self.npc_notes.replace_document(
                    RichNoteDocument::from_value(r.record["notes"].clone())
                        .map_err(|e| e.to_string())?,
                );
                self.mount_npc_reference(r, true);
            }
            EditorTarget::Dossier {
                kind: DossierKind::Location,
                ..
            } => self
                .dossier
                .rebase_clean(&r.campaign_id, r.revision, r.record.clone())?,
            EditorTarget::Session { .. } => {
                self.session_editor
                    .rebase_clean(&r.campaign_id, r.revision, r.record.clone())?
            }
            EditorTarget::Thread { .. } => {
                self.thread_editor
                    .rebase_clean(&r.campaign_id, r.revision, r.record.clone())?;
                if let Some(i) = r.origin_inspection.clone() {
                    self.thread_editor.install_origin_inspection(i)?;
                }
            }
            _ => return Err("Relationship owner unavailable.".into()),
        }
        Ok(())
    }
    pub(crate) fn toggle_relationship(&mut self) {
        if !self.relationship_open_allowed() || !self.scroll_mode_change_ready() {
            return;
        }
        let Some(r) = self.loaded_editor.clone() else {
            return;
        };
        let entering = !self.show_relationships;
        if let Err(e) = self
            .rebase_relationship_owner_editor(&r)
            .and_then(|()| self.mount_relationship(&r))
        {
            self.status = e;
            return;
        }
        self.show_relationships = entering;
        if !entering {
            self.mount_session_beats();
        }
        self.model.player_link_snapshot = None;
        self.editor_generation = self.editor_generation.wrapping_add(1);
    }
    fn other_relationship_dirty(&self) -> bool {
        self.decoration_dirty()
            || self.compound_dirty()
            || self.creature_dirty()
            || self.marker_dirty()
            || self.other_record_editor_dirty()
            || self.artwork_dirty()
            || self.faction_dirty()
            || self.public_card_dirty()
            || self.session_places_dirty()
            || self.session_editor.capture_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.recovery_draft.is_some()
            || self.stale_relationship.is_dirty()
    }
    pub(crate) fn relationship_lens(&mut self) -> (&mut RelationshipDraft, bool) {
        self.editor_generation = self.editor_generation.wrapping_add(1);
        let admitted = self.show_relationships
            && !self.workspace_input_blocked()
            && !self.other_relationship_dirty()
            && self.relationship_scope().is_some();
        if let Some(draft) = self.relationship_draft.as_mut() {
            (draft, admitted)
        } else {
            (&mut self.stale_relationship, false)
        }
    }
    pub(crate) fn relationship_event(&mut self, event: RelationshipEvent) {
        if self.workspace_input_blocked()
            || !self.show_relationships
            || self.other_relationship_dirty()
        {
            return;
        }
        let Some(scope) = self.relationship_scope() else {
            return;
        };
        let (Some(draft), Some(index)) = (&mut self.relationship_draft, &self.relationship_index)
        else {
            return;
        };
        if let Err(e) = draft.handle(event, &scope, index, false) {
            self.status = e;
        } else {
            self.editor_generation = self.editor_generation.wrapping_add(1);
        }
    }
    pub(crate) fn apply_relationship(&mut self) {
        if self.blocked() || !self.show_relationships || self.other_relationship_dirty() {
            return;
        }
        let Some(scope) = self.relationship_scope() else {
            return;
        };
        let (Some(draft), Some(index), Some(owner)) = (
            &self.relationship_draft,
            &self.relationship_index,
            &self.loaded_editor,
        ) else {
            return;
        };
        match draft.submission(&scope, index, &owner.record) {
            Ok(Some(submission)) => {
                let sent = submission.clone();
                match self.submit_inner(Box::new(move |m| m.apply_relationship(sent)), false, false)
                {
                    Ok(()) => self.relationship_pending = Some(submission),
                    Err(e) => self.status = e,
                }
            }
            Ok(None) => self.status = "No relationship changes to apply.".into(),
            Err(e) => self.status = e,
        }
    }
    pub(crate) fn discard_relationship(&mut self) {
        if self.busy() || self.dialog_pending() {
            return;
        }
        // The explicit discard is local only. Reconcile still gates any
        // uncertain acknowledged mutation; never treat discard as retry.
        self.relationship_draft = None;
        self.relationship_index = None;
        self.relationship_pending = None;
        self.stale_relationship = RelationshipDraft::scratch();
        self.show_relationships = false;
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.loaded_editor = None;
        self.model.external_draft_dirty = self.external_dirty();
        if !self.draft_dirty() {
            self.editor_conflict = None;
            if let Err(e) = self.sync_editors(false) {
                self.status = e;
                return;
            }
        }
        self.status = "Private relationship draft discarded locally.".into();
    }
    pub(crate) fn faction_dirty(&self) -> bool {
        self.faction_panel
            .as_ref()
            .is_some_and(affiliations::Panel::is_dirty)
            || !self.stale_faction_input.text.is_empty()
            || self.stale_faction_input.is_composing()
    }
    pub(crate) fn retained_faction_input(&self) -> (&str, Option<&str>) {
        (
            &self.stale_faction_input.text,
            self.stale_faction_input.preedit().map(|(s, _)| s),
        )
    }
    pub(crate) fn public_card_dirty(&self) -> bool {
        self.public_card_editor
            .as_ref()
            .is_some_and(PublicCardEditor::is_dirty)
            || !self.stale_card_input.text.is_empty()
            || self.stale_card_input.is_composing()
    }
    pub(crate) fn detached_notes(&self) -> impl Iterator<Item = &RichNotesEditor> {
        [&self.npc_notes, &self.stale_npc_notes]
            .into_iter()
            .filter(|n| n.detached_dirty())
            .chain(self.session_editor.detached_notes())
            .chain(self.thread_editor.detached_notes())
            .chain(self.stale_session_editor.detached_notes())
            .chain(self.stale_thread_editor.detached_notes())
    }
    pub(crate) fn detached_beat_titles(&self) -> impl Iterator<Item = (&str, Option<&str>)> {
        self.session_editor
            .detached_beat_titles()
            .chain(self.stale_session_editor.detached_beat_titles())
    }
    pub(crate) fn retained_stale_beat_title(&self) -> Option<rune::El> {
        self.stale_session_editor.stale_beat_title_dirty().then(|| {
            self.stale_session_editor
                .retained_beats_view("stale-session")
        })
    }
    pub(crate) fn discard_detached_notes(&mut self) {
        if self.busy() || self.dialog_pending() {
            return;
        }
        self.npc_notes.discard_detached();
        self.stale_npc_notes.discard_detached();
        self.session_editor.discard_detached_notes();
        self.thread_editor.discard_detached_notes();
        self.stale_session_editor.discard_detached_notes();
        self.stale_thread_editor.discard_detached_notes();
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status = "Detached private note input discarded explicitly.".into();
    }
    fn other_record_editor_dirty(&self) -> bool {
        self.detached_notes().next().is_some()
            || self.stale_session_editor.stale_beat_title_dirty()
            || self.dossier.is_dirty()
            || self.stale_dossier.is_dirty()
            || self.inventory_editor.is_dirty()
            || self.stale_inventory.is_dirty()
            || self.npc_notes.is_dirty()
            || !self.npc_artwork_slots.is_empty()
            || self.npc_reference_dirty()
            || self.session_editor.is_dirty()
            || self.scene_editor.is_dirty()
            || self.thread_editor.is_dirty()
            || self.item_editor.is_dirty()
            || self.map_editor.is_dirty()
            || self.map_tools.is_dirty()
            || self.map_create.is_dirty()
    }
    pub fn draft_dirty(&self) -> bool {
        self.model.npc_draft_dirty() || self.external_dirty() || !self.retired_host_texts.is_empty()
    }
    pub fn dirty(&self) -> bool {
        self.model.campaign_dirty || self.draft_dirty() || self.recovery_draft.is_some()
    }
    pub(crate) fn npc_reference_dirty(&self) -> bool {
        self.npc_reference
            .as_ref()
            .is_some_and(PrivateReferenceDraft::is_dirty)
            || self.npc_name_draft.as_ref().is_some_and(NameDraft::dirty)
            || self.npc_reference_detached_dirty()
    }
    fn npc_reference_detached_dirty(&self) -> bool {
        self.npc_reference
            .as_ref()
            .is_some_and(PrivateReferenceDraft::detached_dirty)
            || !self.stale_npc_reference_input.text.is_empty()
            || self.stale_npc_reference_input.is_composing()
            || !self.stale_npc_name.text.is_empty()
            || self.stale_npc_name.is_composing()
    }
    pub(crate) fn retained_reference_input(&self) -> [(&str, Option<&str>); 2] {
        [
            self.npc_reference
                .as_ref()
                .map(PrivateReferenceDraft::retained_detached)
                .unwrap_or(("", None)),
            (
                &self.stale_npc_reference_input.text,
                self.stale_npc_reference_input.preedit().map(|(s, _)| s),
            ),
        ]
    }
    pub(crate) fn retained_npc_name(&self) -> [(&str, Option<&str>); 2] {
        let draft = self
            .npc_name_draft
            .as_ref()
            .filter(|d| d.dirty())
            .and_then(NameDraft::edit);
        [
            draft
                .map(|e| (e.text.as_str(), e.preedit().map(|(s, _)| s)))
                .unwrap_or(("", None)),
            (
                &self.stale_npc_name.text,
                self.stale_npc_name.preedit().map(|(s, _)| s),
            ),
        ]
    }
    fn reference_scope_for_record(&self, r: &AcceptedEditor) -> Option<ReferenceScope> {
        let EditorTarget::Npc { id } = &r.target else {
            return None;
        };
        let workspace = self.model.workspace.as_ref()?;
        let tab = workspace.focused_tab()?;
        ReferenceScope::new(
            self.generation,
            self.model.active_path.clone(),
            self.npc_epoch,
            (
                workspace.state.active_layout,
                workspace.state.working.focused_pane,
                tab.id,
            ),
            r.campaign_id.clone(),
            r.revision,
            id.clone(),
        )
        .ok()
    }
    pub(crate) fn npc_reference_scope(&self) -> Option<ReferenceScope> {
        if self.shell_mode != shell::Mode::Gm || !self.private_note_mount_allowed() {
            return None;
        }
        let record = self.loaded_editor.as_ref()?;
        if self.model.editor_record.as_ref() != Some(record)
            || self.model.focused_editor_target().as_ref() != Some(&record.target)
            || self.model.revision != record.revision
            || self
                .model
                .campaign
                .as_ref()
                .is_none_or(|c| c.id != record.campaign_id || record.target.is_archived(c))
            || !matches!(&record.target, EditorTarget::Npc { id } if self.selected.as_ref().is_some_and(|npc|npc.id == *id))
        {
            return None;
        }
        self.reference_scope_for_record(record)
    }
    fn clear_npc_reference(&mut self) {
        self.npc_reference = None;
        self.npc_reference_error = None;
        self.npc_edit_scope = None;
        self.npc_name_draft = None;
        self.npc_link_pages = [0; 3];
        self.npc_artwork_slots.clear();
        self.npc_artwork_subeditor = None;
    }
    fn mount_npc_reference(&mut self, record: &AcceptedEditor, _preserve_open: bool) {
        self.clear_npc_reference();
        if let Some(scope) = self.reference_scope_for_record(record) {
            if let Some(name) = record.record["name"].as_str() {
                self.npc_name_draft = Some(NameDraft::new(scope.clone(), name));
            }
            match PrivateReferenceDraft::new(scope, &record.record) {
                Ok(mut draft) => {
                    draft.use_inline_sections();
                    self.npc_reference = Some(draft);
                }
                Err(error) => self.npc_reference_error = Some(error),
            }
        }
    }
    pub(crate) fn npc_reference_panel_allowed(&self) -> bool {
        !self.workspace_input_blocked()
            && !self.show_recovery
            && !self.show_keyboard_help
            && self.palette.is_none()
            && self.settings.is_none()
            && !self.reconciling
            && self.model.pending.is_none()
            && self.model.pending_workspace.is_none()
            && self.npc_reference_scope().is_some()
    }
    pub(crate) fn npc_editing(&self) -> bool {
        self.npc_edit_scope
            .as_ref()
            .is_some_and(|scope| self.npc_reference_scope().as_ref() == Some(scope))
    }
    pub(crate) fn begin_npc_edit(&mut self, expected: &ReferenceScope) {
        if self.npc_editing()
            || self.draft_dirty()
            || !self.npc_reference_panel_allowed()
            || self.npc_reference_scope().as_ref() != Some(expected)
        {
            return;
        }
        self.npc_edit_scope = Some(expected.clone());
        if let Some(draft) = self.npc_reference.as_mut() {
            draft.invalidate_controls();
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
    }
    pub(crate) fn apply_npc_edit(&mut self, expected: &ReferenceScope) {
        if !self.npc_editing()
            || self.npc_edit_scope.as_ref() != Some(expected)
            || self.blocked()
            || !self.npc_reference_panel_allowed()
        {
            return;
        }
        if self.draft_dirty() {
            self.apply_external_draft();
        } else {
            self.discard_draft();
        }
    }
    pub(crate) fn cancel_npc_edit(&mut self, expected: &ReferenceScope) {
        if self.npc_editing()
            && self.npc_edit_scope.as_ref() == Some(expected)
            && !self.blocked()
            && self.npc_reference_panel_allowed()
        {
            self.discard_draft();
        }
    }
    pub(crate) fn npc_name_input(&self) -> Option<&TextEdit> {
        self.npc_name_draft.as_ref().and_then(NameDraft::edit)
    }
    pub(crate) fn npc_name_lens(
        &mut self,
        scope: &ReferenceScope,
        mode_generation: u64,
        mount_epoch: u64,
    ) -> &mut TextEdit {
        self.editor_generation = self.editor_generation.wrapping_add(1);
        if self.mode_generation == mode_generation
            && self.directory_pane_epochs.borrow().get(&scope.mount.1) == Some(&mount_epoch)
            && self.npc_reference_panel_allowed()
            && self.npc_edit_scope.as_ref() == Some(scope)
            && self.npc_reference_scope().as_ref() == Some(scope)
            && let Some(draft) = self.npc_name_draft.as_mut().filter(|d| &d.scope == scope)
            && let Some(edit) = draft.edit_mut()
        {
            return edit;
        }
        &mut self.stale_npc_name
    }
    pub(crate) fn npc_link_page(&self, field: LinkField) -> usize {
        self.npc_link_pages[field.index()]
    }
    pub(crate) fn npc_page_epochs(&self, scope: &ReferenceScope) -> (u64, u64) {
        (
            self.mode_generation,
            self.directory_epoch_for(scope.mount.1),
        )
    }
    pub(crate) fn npc_link_card(&self, field: LinkField) -> Result<identity::LinkCard, String> {
        let record = self
            .loaded_editor
            .as_ref()
            .ok_or("Accepted NPC unavailable.")?;
        let campaign = self
            .model
            .campaign
            .as_ref()
            .ok_or("Campaign unavailable.")?;
        let npc = self
            .model
            .selected
            .as_ref()
            .filter(|npc| {
                record.record["id"].as_str() == Some(npc.id.as_str())
                    && record.record["name"].as_str() == Some(npc.name.as_str())
                    && record.record["presentation"] == npc.presentation
            })
            .ok_or("Accepted NPC linked record snapshot changed.")?;
        identity::card(npc, campaign, field, self.npc_link_page(field))
    }
    pub(crate) fn npc_link_page_change(
        &mut self,
        scope: &ReferenceScope,
        mode_generation: u64,
        mount_epoch: u64,
        field: LinkField,
        previous: usize,
        next: usize,
    ) {
        if self.mode_generation != mode_generation
            || self.directory_pane_epochs.borrow().get(&scope.mount.1) != Some(&mount_epoch)
            || !self.npc_reference_panel_allowed()
            || self.npc_reference_scope().as_ref() != Some(scope)
            || self.npc_link_page(field) != previous
        {
            return;
        }
        if self
            .npc_link_card(field)
            .is_ok_and(|card| next < card.total && next.is_multiple_of(identity::LINK_PAGE_SIZE))
        {
            self.npc_link_pages[field.index()] = next;
        }
    }
    pub(crate) fn open_npc_link(&mut self, request: OpenLink) {
        if self.mode_generation != request.mode_generation
            || self
                .directory_pane_epochs
                .borrow()
                .get(&request.owner.mount.1)
                != Some(&request.mount_epoch)
            || self.blocked()
            || !self.npc_reference_panel_allowed()
            || self.npc_reference_scope().as_ref() != Some(&request.owner)
            || self.npc_link_page(request.field) != request.offset
            || self.draft_dirty()
            || !self.npc_link_card(request.field).is_ok_and(|c| {
                c.rows
                    .iter()
                    .any(|r| r.active && r.target == request.target)
            })
        {
            return;
        }
        self.report(move |model| model.open_npc_link(request));
    }
    pub(crate) fn npc_reference_input(&mut self, request: &ReferenceInput) -> &mut TextEdit {
        self.editor_generation = self.editor_generation.wrapping_add(1);
        let scope = self.npc_reference_scope();
        let admitted = self.npc_editing()
            && self.npc_reference_panel_allowed()
            && scope.as_ref() == Some(request.scope());
        if admitted
            && let Some(draft) = self
                .npc_reference
                .as_mut()
                .filter(|draft| Some(draft.scope()) == scope.as_ref())
        {
            return draft.input_for(request, scope.as_ref().expect("exact scope"), true);
        }
        &mut self.stale_npc_reference_input
    }
    pub(crate) fn npc_reference_event(&mut self, event: ReferenceEvent) {
        if !self.npc_reference_panel_allowed() {
            return;
        }
        let Some(scope) = self.npc_reference_scope() else {
            return;
        };
        let editing = self.npc_editing();
        if let Some(draft) = self.npc_reference.as_mut() {
            if let Err(error) = draft.handle(event, &scope, false, editing) {
                self.model.status = error;
            } else {
                self.editor_generation = self.editor_generation.wrapping_add(1);
            }
        }
    }
    fn combined_npc_presentation(
        &self,
        original: &NpcRecord,
        description: &str,
        reference_scope: Option<&ReferenceScope>,
    ) -> Result<serde_json::Value, String> {
        if self.npc_reference_detached_dirty() {
            return Err("Copy or discard detached private reference input before applying.".into());
        }
        let mut record = serde_json::to_value(original).map_err(|e| e.to_string())?;
        record["presentation"]["playerDescription"] =
            serde_json::Value::String(description.to_owned());
        match (&self.npc_reference, reference_scope) {
            (Some(draft), Some(scope)) => draft.apply_to(scope, &mut record)?,
            (None, None) => {}
            _ => {
                return Err(
                    "NPC private reference draft mounting changed; reconcile explicitly.".into(),
                );
            }
        }
        for (slot, value, _) in &self.npc_artwork_slots {
            *record
                .pointer_mut(slot.pointer())
                .ok_or("NPC artwork slot no longer exists.")? = value.clone();
        }
        Ok(record["presentation"].clone())
    }
    #[cfg(test)]
    pub fn npc_epoch(&self) -> u64 {
        self.npc_epoch
    }
    pub fn npc_description_lens(&mut self, epoch: u64) -> &mut TextEdit {
        if self.npc_editing() && self.npc_epoch==epoch && self.loaded_editor.as_ref().is_some_and(|r|{
            self.model.campaign.as_ref().is_some_and(|c|c.id==r.campaign_id) &&
            self.model.revision==r.revision &&
            matches!(&r.target,EditorTarget::Npc{id} if self.model.selected.as_ref().is_some_and(|npc|npc.id==*id))
        }) {

            self.editor_generation = self.editor_generation.wrapping_add(1);
            &mut self.model.description
        } else {
            &mut self.stale_description
        }
    }
    pub(crate) fn npc_description_scoped_lens(
        &mut self,
        expected: &ReferenceScope,
    ) -> &mut TextEdit {
        if self.npc_edit_scope.as_ref() == Some(expected) && self.npc_reference_panel_allowed() {
            self.npc_description_lens(expected.npc_epoch)
        } else {
            self.editor_generation = self.editor_generation.wrapping_add(1);
            &mut self.stale_description
        }
    }
    pub fn retained_npc_description(&self) -> Option<&str> {
        if let Some(text) = self.recovery_draft.as_deref() {
            return Some(text);
        }
        self.loaded_editor.as_ref().filter(|r|{
            self.model.campaign.as_ref().is_some_and(|c|c.id==r.campaign_id)
                && matches!(&r.target,EditorTarget::Npc{id} if self.model.selected.as_ref().is_some_and(|npc|npc.id==*id))
        }).map(|_|self.model.description.text.as_str())
    }
    pub fn discard_recovered_description(&mut self) {
        if self.busy() {
            return;
        }
        self.recovery_draft = None;
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status = "Recovered description dismissed explicitly.".into();
    }
    fn note_owner_matches(&self, owner: &note_media::Owner) -> bool {
        use note_media::Owner;
        self.loaded_editor
            .as_ref()
            .is_some_and(|r| match (owner, &r.target) {
                (Owner::Npc { record_id }, EditorTarget::Npc { id }) => record_id == id,
                (Owner::Session { record_id, .. }, EditorTarget::Session { id }) => {
                    record_id == id
                        && self.session_editor.identity()
                            == Some((r.campaign_id.as_str(), id.as_str()))
                }
                (
                    Owner::SessionBeat {
                        record_id,
                        beat_id,
                        selection_epoch,
                    },
                    EditorTarget::Session { id },
                ) => {
                    record_id == id
                        && self.session_editor.identity()
                            == Some((r.campaign_id.as_str(), id.as_str()))
                        && self.session_editor.beat_image_selection()
                            == Some((beat_id.as_str(), *selection_epoch))
                        && self.session_editor.beat_scope().is_some_and(|scope| {
                            scope.host_generation == self.generation
                                && scope.package_path == self.model.active_path
                                && scope.revision == self.model.revision
                                && scope.campaign_id == r.campaign_id
                                && scope.session_id == *id
                                && self.model.workspace.as_ref().and_then(|w| {
                                    w.focused_tab().map(|t| {
                                        (w.state.active_layout, w.state.working.focused_pane, t.id)
                                    })
                                }) == Some(scope.mount)
                        })
                }
                (Owner::Thread { record_id, .. }, EditorTarget::Thread { id }) => {
                    record_id == id
                        && self.thread_editor.identity()
                            == Some((r.campaign_id.as_str(), id.as_str()))
                }
                _ => false,
            })
    }
    fn note_editors(&self, owner: &note_media::Owner) -> Option<&RichNotesEditor> {
        if !self.note_owner_matches(owner) {
            return None;
        }
        use note_media::{Owner, SessionField, ThreadField};
        match owner {
            Owner::Npc { .. } => Some(&self.npc_notes),
            Owner::Session { field, .. } => self.session_editor.image_notes(match field {
                SessionField::WhereLeftOff => 0,
                SessionField::Prep => 1,
                SessionField::Happened => 2,
                SessionField::Summary => 3,
            }),
            Owner::SessionBeat {
                beat_id,
                selection_epoch,
                ..
            } => self
                .session_editor
                .beat_image_notes(beat_id, *selection_epoch),
            Owner::Thread { field, .. } => self.thread_editor.image_notes(match field {
                ThreadField::CurrentSituation => 0,
                ThreadField::GmPossibilities => 1,
            }),
        }
    }
    fn note_editors_mut(&mut self, owner: &note_media::Owner) -> Option<&mut RichNotesEditor> {
        if !self.note_owner_matches(owner) {
            return None;
        }
        use note_media::{Owner, SessionField, ThreadField};
        match owner {
            Owner::Npc { .. } => Some(&mut self.npc_notes),
            Owner::Session { field, .. } => self.session_editor.image_notes_mut(match field {
                SessionField::WhereLeftOff => 0,
                SessionField::Prep => 1,
                SessionField::Happened => 2,
                SessionField::Summary => 3,
            }),
            Owner::SessionBeat {
                beat_id,
                selection_epoch,
                ..
            } => self
                .session_editor
                .beat_image_notes_mut(beat_id, *selection_epoch),
            Owner::Thread { field, .. } => self.thread_editor.image_notes_mut(match field {
                ThreadField::CurrentSituation => 0,
                ThreadField::GmPossibilities => 1,
            }),
        }
    }
    fn private_note_mount_allowed(&self) -> bool {
        !self.show_public_card
            && !self.show_session_places
            && !self.show_faction_panel
            && !self.show_relationships
            && self.artwork_editor.guard().is_none()
            && self.focused_record_scope().is_some_and(|scope| {
                self.lifecycle_panel
                    .as_ref()
                    .is_some_and(|panel| panel.may_edit(&scope))
            })
    }
    fn current_note_scopes(&self) -> Vec<note_media::Scope> {
        use note_media::{Owner, SessionField, ThreadField};
        if self.shell_mode != shell::Mode::Gm
            || self.failed
            || self.reconcile_required.is_some()
            || self.editor_conflict.is_some()
            || self.recovery_draft.is_some()
            || self.stop_requested
            || self.palette.is_some()
            || self.show_keyboard_help
            || self.settings.is_some()
            || self.show_recovery
            || self.pending.is_some()
            || self.pending_workspace.is_some()
            || !self.private_note_mount_allowed()
        {
            return vec![];
        }
        let Some(record) =
            self.loaded_editor.as_ref().filter(|record| {
                self.model.editor_record.as_ref() == Some(record)
                    && self.model.focused_editor_target().as_ref() == Some(&record.target)
                    && self.model.revision == record.revision
                    && self.model.campaign.as_ref().is_some_and(|c| {
                        c.id == record.campaign_id && !record.target.is_archived(c)
                    })
            })
        else {
            return vec![];
        };
        let owners =
            match &record.target {
                EditorTarget::Npc { id } => vec![Owner::Npc {
                    record_id: id.clone(),
                }],
                EditorTarget::Session { id } => [
                    SessionField::WhereLeftOff,
                    SessionField::Prep,
                    SessionField::Happened,
                    SessionField::Summary,
                ]
                .into_iter()
                .map(|field| Owner::Session {
                    record_id: id.clone(),
                    field,
                })
                .chain(self.session_editor.beat_image_selection().map(
                    |(beat_id, selection_epoch)| Owner::SessionBeat {
                        record_id: id.clone(),
                        beat_id: beat_id.to_owned(),
                        selection_epoch,
                    },
                ))
                .collect(),
                EditorTarget::Thread { id } => {
                    [ThreadField::CurrentSituation, ThreadField::GmPossibilities]
                        .into_iter()
                        .map(|field| Owner::Thread {
                            record_id: id.clone(),
                            field,
                        })
                        .collect()
                }
                _ => vec![],
            };
        owners
            .into_iter()
            .filter_map(|owner| {
                let editor = self.note_editors(&owner)?;
                let scope = note_media::Scope {
                    host_generation: self.generation,
                    campaign_id: record.campaign_id.clone(),
                    path: self.model.active_path.clone(),
                    revision: record.revision,
                    owner: owner.clone(),
                    editor_epoch: 0,
                    structure_epoch: 0,
                };
                Some(editor.image_scope(scope))
            })
            .collect()
    }
    fn refresh_note_bindings(&mut self, scopes: &[note_media::Scope]) -> bool {
        use note_media::Owner;
        let mut changed = false;
        let npc = scopes
            .iter()
            .find(|s| matches!(s.owner, Owner::Npc { .. }))
            .cloned();
        changed |= self.npc_notes.bind_images(npc);
        for (i, field) in [
            note_media::SessionField::WhereLeftOff,
            note_media::SessionField::Prep,
            note_media::SessionField::Happened,
            note_media::SessionField::Summary,
        ]
        .into_iter()
        .enumerate()
        {
            let scope = scopes
                .iter()
                .find(|s| matches!(s.owner, Owner::Session { field: f, .. } if f == field))
                .cloned();
            if let Some(editor) = self.session_editor.image_notes_mut(i) {
                changed |= editor.bind_images(scope);
            }
        }
        let beat_scope = scopes
            .iter()
            .find(|s| matches!(s.owner, Owner::SessionBeat { .. }))
            .cloned();
        changed |= self.session_editor.bind_beat_images(beat_scope);
        for (i, field) in [
            note_media::ThreadField::CurrentSituation,
            note_media::ThreadField::GmPossibilities,
        ]
        .into_iter()
        .enumerate()
        {
            let scope = scopes
                .iter()
                .find(|s| matches!(s.owner, Owner::Thread { field: f, .. } if f == field))
                .cloned();
            if let Some(editor) = self.thread_editor.image_notes_mut(i) {
                changed |= editor.bind_images(scope);
            }
        }
        changed
    }
    fn note_media_task(
        &mut self,
        pending: NoteMediaPending,
        operation: Operation,
    ) -> Result<(), String> {
        if self.blocked() || self.note_media_pending.is_some() {
            return Err("Private note image worker is busy.".into());
        }
        let guard = self.guard();
        let task = Task {
            model: Model::empty(),
            operation,
            stopping: false,
            submitted_preview: self.model.preview_mode,
        };
        self.worker
            .as_mut()
            .ok_or("Host worker unavailable.")?
            .submit(guard, task)
            .map_err(|e| format!("Private note image work not admitted: {e:?}"))?;
        self.note_media_pending = Some(pending);
        Ok(())
    }
    fn note_picker_guard(&self, selection: &note_media::Selection) -> file_picker::Guard {
        let mut guard = self.picker_guard();
        guard.editor_target = Some(format!(
            "private-note:{:?}:{:?}",
            selection.scope(),
            selection.anchor()
        ));
        guard
    }
    fn finish_note_clipboard(&mut self, sent: note_media::PrepareTicket, bytes: Option<Vec<u8>>) {
        // A delayed OS callback must not affect a discarded/reopened draft,
        // another field, beat, owner, package, host, or structure epoch.
        if self.note_clipboard_pending.as_deref() != Some(&sent) {
            return;
        }
        self.note_clipboard_pending = None;
        let scope = sent.selection().scope();
        let scopes = self.current_note_scopes();
        self.refresh_note_bindings(&scopes);
        let current = !self.stop_requested
            && self.note_structure_allowed()
            && scopes.contains(scope)
            && self
                .note_editors(&scope.owner)
                .is_some_and(|editor| editor.image_prepare_current(&sent));
        if !current {
            if let Some(editor) = self.note_editors_mut(&scope.owner) {
                editor.cancel_image_prepare(&sent);
            }
            return;
        }
        let result = if self.blocked() {
            Err("Another operation is busy. Click Paste image again when it finishes.".into())
        } else {
            match bytes {
            Some(bytes) if !bytes.is_empty() && bytes.len() <= 10 * 1024 * 1024 => {
                self.note_media_task(
                    NoteMediaPending::Prepare(Box::new(sent.clone())),
                    Box::new(move |m| {
                        let prepared = note_media::PreparedImage::prepare_clipboard_png(&bytes);
                        m.note_media_result = Some(NoteMediaResult::Prepare(prepared));
                        Ok(())
                    }),
                )
            }
            Some(_) => Err("Clipboard image must contain at most 10 MiB of PNG bytes.".into()),
            None => Err("Clipboard does not offer a PNG image. Choose a file or explicitly copy an image first.".into()),
        }
        };
        if let Err(error) = result
            && let Some(editor) = self.note_editors_mut(&scope.owner)
            && editor.cancel_image_prepare(&sent)
        {
            editor.set_image_error(Some(error));
        }
    }
    fn process_note_media(&mut self, tx: &mut Tx) -> bool {
        let scopes = self.current_note_scopes();
        let mut changed = self.refresh_note_bindings(&scopes);
        if let Some(sent) = self.note_clipboard_pending.as_deref() {
            let scope = sent.selection().scope();
            if self.note_structure_allowed()
                && scopes.contains(scope)
                && self
                    .note_editors(&scope.owner)
                    .is_some_and(|editor| editor.image_prepare_pending(sent))
            {
                return changed;
            }
            let sent = self
                .note_clipboard_pending
                .take()
                .expect("pending clipboard");
            if let Some(editor) = self.note_editors_mut(&sent.selection().scope().owner) {
                editor.cancel_image_prepare(&sent);
            }
            changed = true;
        }
        if self.blocked() || self.note_media_pending.is_some() {
            return changed;
        }
        if self.note_structure_allowed()
            && let Some((scope, request)) = scopes.iter().find_map(|scope| {
                Some((
                    scope.clone(),
                    self.note_editors(&scope.owner)?.image_request()?,
                ))
            })
        {
            let res = (|| {
                let editor = self
                    .note_editors_mut(&scope.owner)
                    .ok_or("Note owner unavailable.")?;
                editor.image_request_take();
                match request {
                    ImageRequest::Browse => {
                        let (selection, previous) = editor.image_pick_snapshot()?;
                        let guard = self.note_picker_guard(&selection);
                        let ticket = self.file_picker.begin(Purpose::NoteImage, guard)?;
                        self.note_image_picker = Some(NoteImagePicker {
                            outer: ticket.clone(),
                            selection,
                            previous,
                        });
                        let options = file_picker::options(
                            Purpose::NoteImage,
                            file_picker::Hints {
                                directory: self
                                    .model
                                    .active_path
                                    .as_deref()
                                    .and_then(|p| p.parent())
                                    .map(PathBuf::from),
                                campaign_name: None,
                            },
                        );
                        file_picker::show(
                            tx,
                            ticket,
                            options,
                            |s: &mut State, ticket, result, _tx| s.complete_picker(ticket, result),
                        );
                    }
                    ImageRequest::Paste => {
                        let ticket = editor.start_clipboard_prepare()?;
                        self.note_clipboard_pending = Some(Box::new(ticket.clone()));
                        // MIME-specific asynchronous Rune OS clipboard request.
                        // No reads of text, URI lists, HTML, or file fallbacks.
                        tx.read_clipboard_format::<State>("image/png", move |s, bytes, _tx| {
                            s.finish_note_clipboard(ticket, bytes);
                        });
                    }
                    ImageRequest::Prepare => {
                        let ticket = editor.start_image_prepare()?;
                        let note_media::PrepareSource::File(path) = ticket.source() else {
                            return Err("Expected a selected literal filename.".into());
                        };
                        let path = PathBuf::from(path);
                        let result = self.note_media_task(
                            NoteMediaPending::Prepare(Box::new(ticket.clone())),
                            Box::new(move |m| {
                                let prepared = file_picker::read_image_for_prepare_literal(&path)
                                    .and_then(|bytes| {
                                        note_media::PreparedImage::prepare_bytes(&bytes)
                                    });
                                m.note_media_result = Some(NoteMediaResult::Prepare(prepared));
                                Ok(())
                            }),
                        );
                        if result.is_err()
                            && let Some(editor) = self.note_editors_mut(&scope.owner)
                        {
                            editor.cancel_image_prepare(&ticket);
                        }
                        result?;
                    }
                }
                Ok::<(), String>(())
            })();
            if let Some(editor) = self.note_editors_mut(&scope.owner) {
                editor.set_image_error(res.err());
            }
            return true;
        }
        if scopes != self.note_render_attempt {
            let requests = scopes
                .iter()
                .filter_map(|scope| self.note_editors(&scope.owner)?.image_render_request())
                .collect::<Vec<_>>();
            self.note_render_attempt = scopes.clone();
            if !requests.is_empty() {
                if let Err(error) = self.note_media_task(
                    NoteMediaPending::Render(scopes),
                    Box::new(move |m| {
                        m.note_media_result = Some(NoteMediaResult::Render(
                            note_raster::PrivateNoteImages::prepare(requests),
                        ));
                        Ok(())
                    }),
                ) {
                    self.model.status = error;
                }
                changed = true;
            }
        }
        changed
    }
    fn cancel_note_media(&mut self) {
        if let Some(ticket) = self.note_clipboard_pending.take()
            && let Some(editor) = self.note_editors_mut(&ticket.selection().scope().owner)
        {
            editor.cancel_image_prepare(&ticket);
        }
        if let Some(NoteMediaPending::Prepare(ticket)) = self.note_media_pending.take()
            && let Some(editor) = self.note_editors_mut(&ticket.selection().scope().owner)
        {
            editor.cancel_image_prepare(&ticket);
        }
        self.note_render_attempt.clear();
        self.artwork_render_attempt = None;
        self.artwork_render_cache = None;
        self.refresh_note_bindings(&[]);
    }
    fn adopt_note_media(
        &mut self,
        pending: NoteMediaPending,
        ticket: crate::host_worker::Ticket,
        mut outcome: Outcome,
    ) {
        // Local-only worker action, never a host mutation, refresh, or player operation.
        if let Some(error) = outcome
            .uncertain
            .or(outcome.unavailable)
            .or(outcome.unrecognized_ack)
        {
            self.fail_closed(error);
            return;
        }
        let scopes = self.current_note_scopes();
        self.refresh_note_bindings(&scopes);
        let current = ticket.guard.host_generation == self.generation && !self.stop_requested;
        match pending {
            NoteMediaPending::Artwork(sent) => {
                if current
                    && self.private_artwork_scope().as_ref() == Some(&sent)
                    && let Some(NoteMediaResult::Artwork(cache)) =
                        outcome.model.note_media_result.take()
                    && cache.scope == sent
                {
                    self.artwork_render_cache = Some(cache);
                }
            }
            NoteMediaPending::Render(sent) => {
                if current
                    && sent == scopes
                    && let Some(NoteMediaResult::Render(Ok(images))) =
                        outcome.model.note_media_result.take()
                {
                    let cache = Arc::new(images);
                    for scope in scopes {
                        if let Some(editor) = self.note_editors_mut(&scope.owner) {
                            editor.install_image_cache(&scope, Arc::clone(&cache));
                        }
                    }
                }
            }
            NoteMediaPending::Prepare(sent) => {
                let scope = sent.selection().scope();
                if let Some(editor) = self.note_editors_mut(&scope.owner)
                    && editor.image_prepare_pending(&sent)
                {
                    let error = if current && scopes.contains(scope) {
                        match outcome.model.note_media_result.take() {
                            Some(NoteMediaResult::Prepare(result)) => {
                                editor.complete_image_prepare(&sent, result).err()
                            }
                            _ => {
                                editor.cancel_image_prepare(&sent);
                                Some("Image preparation did not return a result.".into())
                            }
                        }
                    } else if editor.cancel_image_prepare(&sent) {
                        Some("Stale image preparation ignored.".into())
                    } else {
                        // Never alter a newly mounted same-ID owner.
                        if self.stop_requested {
                            self.submit_stop();
                        }
                        return;
                    };
                    editor.set_image_error(error);
                }
            }
        }
        if self.stop_requested {
            self.submit_stop();
        }
    }
    pub(crate) fn note_structure_allowed(&self) -> bool {
        self.shell_mode == shell::Mode::Gm
            && self.palette.is_none()
            && !self.show_keyboard_help
            && self.settings.is_none()
            && !self.show_recovery
            && self.pending.is_none()
            && self.pending_workspace.is_none()
            && !self.workspace_input_blocked()
            && self.private_note_mount_allowed()
            && self.loaded_editor.as_ref().is_some_and(|record| {
                self.model.editor_record.as_ref() == Some(record)
                    && self.model.focused_editor_target().as_ref() == Some(&record.target)
                    && self.model.revision == record.revision
                    && self.model.campaign.as_ref().is_some_and(|c| {
                        c.id == record.campaign_id && !record.target.is_archived(c)
                    })
                    && (matches!(record.target, EditorTarget::Thread { .. })
                        || matches!(record.target, EditorTarget::Npc { .. }) && self.npc_editing()
                        || matches!(record.target, EditorTarget::Session { .. })
                            && self.session_editor.editing())
            })
            && self.session_editor.beat_scope().is_none_or(|scope| {
                self.model
                    .workspace
                    .as_ref()
                    .and_then(|w| {
                        w.focused_tab()
                            .map(|t| (w.state.active_layout, w.state.working.focused_pane, t.id))
                    })
                    .is_some_and(|mount| {
                        scope.mount == mount
                            && scope.host_generation == self.generation
                            && scope.package_path == self.model.active_path
                            && scope.revision == self.model.revision
                    })
            })
            && !self.show_public_card
            && !self.show_session_places
            && !self.show_faction_panel
            && !self.show_relationships
    }
    pub fn npc_notes_lens(&mut self) -> &mut RichNotesEditor {
        self.editor_generation = self.editor_generation.wrapping_add(1);
        if self.npc_editing()
            && !self.show_faction_panel
            && !self.show_relationships
            && self.loaded_editor.as_ref().is_some_and(|record| {
                matches!(record.target, EditorTarget::Npc { .. })
                    && self.model.editor_record.as_ref() == Some(record)
                    && self.model.focused_editor_target().as_ref() == Some(&record.target)
                    && self
                        .model
                        .campaign
                        .as_ref()
                        .is_some_and(|c| c.id == record.campaign_id)
                    && self.model.revision == record.revision
            })
        {
            &mut self.npc_notes
        } else {
            &mut self.stale_npc_notes
        }
    }
    pub(crate) fn npc_notes_scoped_lens(
        &mut self,
        expected: &ReferenceScope,
    ) -> &mut RichNotesEditor {
        if self.npc_edit_scope.as_ref() == Some(expected) && self.npc_reference_panel_allowed() {
            self.npc_notes_lens()
        } else {
            self.editor_generation = self.editor_generation.wrapping_add(1);
            &mut self.stale_npc_notes
        }
    }
    pub(crate) fn scene_lens(&mut self) -> &mut SceneEditor {
        self.editor_generation = self.editor_generation.wrapping_add(1);
        &mut self.scene_editor
    }
    fn private_artwork_scope(&self) -> Option<crate::artwork_rendering::Scope> {
        if self.shell_mode != shell::Mode::Gm
            || self.failed
            || self.stop_requested
            || self.reconcile_required.is_some()
            || self.editor_conflict.is_some()
            || self.recovery_draft.is_some()
            || self.palette.is_some()
            || self.show_keyboard_help
            || self.settings.is_some()
            || self.show_recovery
            || !self.private_note_mount_allowed()
        {
            return None;
        }
        let record = self.loaded_editor.as_ref()?;
        if self.model.editor_record.as_ref() != Some(record) {
            return None;
        }
        let package = self.artwork_scope()?;
        let workspace = self.model.workspace.as_ref()?;
        Some(crate::artwork_rendering::Scope {
            package,
            kind: artwork_kind(&record.target)?,
            record_id: record.target.id()?.to_owned(),
            mode_epoch: self.mode_generation,
            mount_epoch: self.directory_mount_epoch.get(),
            mount: (
                workspace.state.active_layout,
                workspace.state.working.focused_pane,
                workspace.focused_tab()?.id,
            ),
        })
    }

    pub(crate) fn private_artwork_view(&self) -> Option<rune::El> {
        let scope = self.private_artwork_scope()?;
        crate::artwork_rendering::view(
            self.artwork_render_cache.as_ref(),
            &scope,
            &self.loaded_editor.as_ref()?.record,
        )
    }

    pub(crate) fn private_artwork_slot_view(&self, slot: artwork::Slot) -> Option<rune::El> {
        if self.npc_editing()
            && let Some((_, value, _)) = self.npc_artwork_slots.iter().find(|(s, _, _)| *s == slot)
        {
            return Some(
                rune::col()
                    .key(format!("private-art-{slot:?}"))
                    .w_full()
                    .gap(3.)
                    .child(rune::text(slot.label()))
                    .child(crate::muted(if value.is_null() {
                        "Removal staged locally — Apply to campaign to remove."
                    } else {
                        "Replacement staged locally — Apply to campaign to view."
                    })),
            );
        }
        if self.dossier_editing()
            && let Some(value) = self.dossier.artwork_value(slot)
        {
            return Some(
                rune::col()
                    .key(format!("private-art-{slot:?}"))
                    .w_full()
                    .gap(3.)
                    .child(rune::text(slot.label()))
                    .child(crate::muted(if value.is_null() {
                        "Removal staged locally — Apply to campaign to remove."
                    } else {
                        "Replacement staged locally — Apply to campaign to view."
                    })),
            );
        }
        let scope = self.private_artwork_scope()?;
        crate::artwork_rendering::view_slot(
            self.artwork_render_cache.as_ref(),
            &scope,
            &self.loaded_editor.as_ref()?.record,
            slot,
        )
    }
    fn process_artwork_render(&mut self) -> bool {
        let scope = self.private_artwork_scope();
        let changed = if self.artwork_render_attempt != scope {
            self.artwork_render_cache.take().is_some()
        } else {
            false
        };
        let Some(scope) = scope else {
            self.artwork_render_attempt = None;
            return changed;
        };
        if self.artwork_render_attempt.as_ref() == Some(&scope)
            || self.blocked()
            || self.note_media_pending.is_some()
            // The explicit asynchronous clipboard selection has priority.
            // Do not take its serial worker before its PNG callback arrives.
            || self.note_clipboard_pending.is_some()
        {
            return changed;
        }
        let Some(record) = self.loaded_editor.as_ref() else {
            return changed;
        };
        let request = crate::artwork_rendering::Request::capture(scope.clone(), &record.record);
        if !request.has_inputs() {
            self.artwork_render_attempt = Some(scope);
            return changed;
        }
        if self
            .note_media_task(
                NoteMediaPending::Artwork(scope.clone()),
                Box::new(move |m| {
                    m.note_media_result = Some(NoteMediaResult::Artwork(request.render()));
                    Ok(())
                }),
            )
            .is_ok()
        {
            self.artwork_render_attempt = Some(scope);
            true
        } else {
            changed
        }
    }

    fn artwork_scope(&self) -> Option<artwork::Scope> {
        let r = self.model.editor_record.as_ref()?;
        let c = self.model.campaign.as_ref()?;
        if c.id != r.campaign_id
            || r.revision != self.model.revision
            || r.target.is_archived(c)
            || self.model.focused_editor_target().as_ref() != Some(&r.target)
        {
            return None;
        }
        Some(artwork::Scope {
            host_generation: self.generation,
            campaign_id: c.id.clone(),
            path: self.model.active_path.clone(),
            revision: self.model.revision,
        })
    }
    pub(crate) fn retained_npc_artwork(
        &self,
    ) -> impl Iterator<Item = (&'static str, Option<&str>)> {
        self.npc_artwork_slots
            .iter()
            .map(|(slot, _, path)| (slot.label(), path.as_deref()))
    }
    pub(crate) fn open_npc_artwork(&mut self, expected: &ReferenceScope, slot: artwork::Slot) {
        if self.npc_edit_scope.as_ref() == Some(expected)
            && self.npc_reference_scope().as_ref() == Some(expected)
        {
            self.open_artwork(slot);
        }
    }
    pub(crate) fn open_dossier_artwork(
        &mut self,
        expected: &DossierPageScope,
        slot: artwork::Slot,
    ) {
        if self.dossier_edit_scope.as_ref() == Some(expected)
            && self.dossier_page_scope().as_ref() == Some(expected)
        {
            self.open_artwork(slot);
        }
    }
    pub(crate) fn artwork_slots(&self) -> &'static [artwork::Slot] {
        self.loaded_editor
            .as_ref()
            .and_then(|r| artwork_kind(&r.target))
            .map_or(&[], artwork::Kind::slots)
    }
    pub(crate) fn open_artwork(&mut self, slot: artwork::Slot) {
        if !self.scroll_mode_change_ready() {
            return;
        }
        if self.blocked()
            || self.show_relationships
            || self.artwork_editor.guard().is_some()
            || !self.artwork_slots().contains(&slot)
        {
            return;
        }
        let npc_owner = if slot.kind() == artwork::Kind::Npc {
            if !self.npc_editing() || !self.npc_reference_panel_allowed() {
                return;
            }
            if self.model.description.is_composing()
                || self
                    .npc_name_draft
                    .as_ref()
                    .and_then(NameDraft::edit)
                    .is_some_and(TextEdit::is_composing)
                || self.npc_notes.has_composition()
                || self.npc_notes.image_edit_pending()
                || self.npc_notes.image_removal_armed()
                || self.note_clipboard_pending.is_some()
                || self.note_image_picker.is_some()
                || self
                    .npc_reference
                    .as_ref()
                    .is_some_and(PrivateReferenceDraft::has_composition)
                || self.npc_reference_detached_dirty()
                || self.npc_notes.detached_dirty()
            {
                self.model.status = "Complete composition and apply or discard private note image input before opening NPC artwork.".into();
                return;
            }
            self.npc_edit_scope.clone()
        } else if slot.kind() != artwork::Kind::Item {
            if !self.dossier_editing()
                || self.dossier.has_composition()
                || self.dossier.detached_dirty()
                || self.stale_dossier.detached_dirty()
            {
                return;
            }
            None
        } else {
            if self.draft_dirty() || self.npc_editing() || self.dossier_editing() {
                return;
            }
            None
        };
        let dossier_owner = if matches!(
            slot.kind(),
            artwork::Kind::Location | artwork::Kind::Faction
        ) {
            self.dossier_edit_scope.clone()
        } else {
            None
        };
        let Some(scope) = self.artwork_scope() else {
            return;
        };
        let Some(r) = self.model.editor_record.as_ref() else {
            return;
        };
        let mut candidate = if dossier_owner.is_some() {
            match self.dossier.artwork_record() {
                Ok(value) => value,
                Err(e) => {
                    self.model.status = e;
                    return;
                }
            }
        } else {
            r.record.clone()
        };
        for (slot, value, _) in &self.npc_artwork_slots {
            let Some(node) = candidate.pointer_mut(slot.pointer()) else {
                return;
            };
            *node = value.clone();
        }
        if let Err(e) = self
            .artwork_editor
            .begin(scope, slot, candidate, r.item_fields.clone())
        {
            self.model.status = e;
        } else {
            self.npc_artwork_subeditor = npc_owner;
            self.dossier_artwork_subeditor = dossier_owner;
            self.model.player_link_snapshot = None;
        }
    }
    fn artwork_guard_current(&self, g: &artwork::Guard) -> bool {
        self.artwork_scope().as_ref() == Some(&g.scope)
            && self.model.editor_record.as_ref().is_some_and(|r| {
                r.target.id() == Some(g.record_id.as_str())
                    && artwork_kind(&r.target) == Some(g.slot.kind())
                    && (!matches!(
                        g.slot.kind(),
                        artwork::Kind::Location | artwork::Kind::Faction
                    ) || self
                        .dossier_artwork_subeditor
                        .as_ref()
                        .is_some_and(|scope| {
                            self.dossier_edit_scope.as_ref() == Some(scope)
                                && self.dossier_page_scope().as_ref() == Some(scope)
                        }))
                    && (g.slot.kind() != artwork::Kind::Npc
                        || (self.shell_mode == shell::Mode::Gm
                            && self.model.pending.is_none()
                            && self.model.pending_workspace.is_none()
                            && !self.stop_requested
                            && !self.failed
                            && !self.reconciling
                            && self.reconcile_required.is_none()
                            && self.editor_conflict.is_none()
                            && self.recovery_draft.is_none()
                            && !self.show_public_card
                            && !self.show_session_places
                            && !self.show_faction_panel
                            && !self.show_relationships
                            && !self.show_recovery
                            && !self.show_keyboard_help
                            && self.palette.is_none()
                            && self.settings.is_none()
                            && self.focused_record_scope().is_some_and(|scope| {
                                self.lifecycle_panel
                                    .as_ref()
                                    .is_some_and(|panel| panel.may_edit(&scope))
                            })
                            && self.npc_artwork_subeditor.as_ref().is_some_and(|scope| {
                                self.npc_edit_scope.as_ref() == Some(scope)
                                    && self.loaded_editor.as_ref() == Some(r)
                                    && self.reference_scope_for_record(r).as_ref() == Some(scope)
                            })))
            })
    }
    pub(crate) fn artwork_lens(&mut self) -> &mut artwork::Editor {
        if !self.blocked()
            && self
                .artwork_editor
                .guard()
                .is_some_and(|g| self.artwork_guard_current(g))
        {
            &mut self.artwork_editor
        } else {
            &mut self.stale_artwork_editor
        }
    }
    pub(crate) fn artwork_input_lens(&mut self) -> &mut artwork::Editor {
        if !self.workspace_input_blocked()
            && self
                .artwork_editor
                .guard()
                .is_some_and(|g| self.artwork_guard_current(g))
        {
            &mut self.artwork_editor
        } else {
            &mut self.stale_artwork_editor
        }
    }
    pub(crate) fn discard_artwork(&mut self) {
        if self.busy() || self.dialog_pending() {
            return;
        }
        if let Some(g) = self.artwork_editor.guard().cloned() {
            self.artwork_editor.discard(&g);
            self.artwork_editor = artwork::Editor::default();
            self.npc_artwork_subeditor = None;
            self.dossier_artwork_subeditor = None;
            self.stale_artwork_editor = artwork::Editor::default();
            self.editor_generation = self.editor_generation.wrapping_add(1);
            self.model.external_draft_dirty = self.external_dirty();
            if self.editor_conflict.is_some() && !self.draft_dirty() {
                self.editor_conflict = None;
                let _ = self.sync_editors(false);
            }
        }
    }
    pub(crate) fn browse_artwork(&mut self, tx: &mut Tx) {
        if self.blocked() {
            return;
        }
        let Some(g) = self.artwork_editor.guard().cloned() else {
            return;
        };
        if !self.artwork_guard_current(&g) {
            return;
        }
        let inner = match self.artwork_editor.begin_picker(&g) {
            Ok(t) => t,
            Err(e) => {
                self.model.status = e;
                return;
            }
        };
        let ticket = match self
            .file_picker
            .begin(Purpose::ArtworkImage, self.picker_guard())
        {
            Ok(t) => t,
            Err(e) => {
                self.artwork_editor.complete_picker(&inner, &g.scope, None);
                self.model.status = e;
                return;
            }
        };
        self.artwork_picker = Some((ticket.clone(), inner));
        let options = file_picker::options(
            Purpose::ArtworkImage,
            file_picker::Hints {
                directory: self
                    .model
                    .active_path
                    .as_deref()
                    .and_then(|p| p.parent())
                    .map(std::path::Path::to_path_buf),
                campaign_name: None,
            },
        );
        file_picker::show(tx, ticket, options, |s: &mut State, ticket, result, _tx| {
            s.complete_picker(ticket, result)
        });
    }
    pub(crate) fn prepare_artwork(&mut self) {
        if self.blocked() {
            return;
        }
        let Some(g) = self.artwork_editor.guard().cloned() else {
            return;
        };
        if !self.artwork_guard_current(&g) {
            return;
        }
        let ticket = match self.artwork_editor.start_prepare(&g) {
            Ok(t) => t,
            Err(e) => {
                self.model.status = e;
                return;
            }
        };
        let sent = ticket.clone();
        self.pending_artwork_prepare = Some(ticket.clone());
        if let Err(e) = self.submit_inner(
            Box::new(move |m| {
                let result = artwork::Prepared::read_and_prepare(&sent);
                m.artwork_prepared = Some((sent, result));
                Ok(())
            }),
            false,
            false,
        ) {
            self.pending_artwork_prepare = None;
            self.artwork_editor.cancel_prepare(&ticket);
            self.model.status = e;
        }
    }
    pub(crate) fn artwork_prepare_pending(&self) -> bool {
        self.pending_artwork_prepare.is_some()
    }
    pub(crate) fn cancel_pending_artwork(&mut self) {
        if let Some(t) = self.pending_artwork_prepare.clone() {
            self.cancel_artwork_prepare(&t);
        }
    }
    pub(crate) fn cancel_artwork_prepare(&mut self, ticket: &artwork::PrepareTicket) {
        if self.pending_artwork_prepare.as_ref() == Some(ticket)
            && self.artwork_editor.cancel_prepare(ticket)
        {
            self.model.status =
                "Artwork preparation canceled locally; worker result will be ignored.".into();
        }
    }
    pub(crate) fn apply_artwork(&mut self) {
        if self.blocked()
            || self.artwork_editor.has_late_path()
            || self.stale_artwork_editor.has_late_path()
        {
            return;
        }
        let Some(scope) = self.artwork_scope() else {
            return;
        };
        let Some(guard) = self.artwork_editor.guard().cloned() else {
            return;
        };
        if !self.artwork_guard_current(&guard) {
            return;
        }
        if guard.slot.kind() == artwork::Kind::Npc {
            match self.artwork_editor.submission(&scope) {
                Ok(submission) => {
                    let Some(original) = self
                        .loaded_editor
                        .as_ref()
                        .and_then(|r| r.record.pointer(guard.slot.pointer()))
                    else {
                        return;
                    };
                    let value = submission.slot_value().clone();
                    self.npc_artwork_slots
                        .retain(|(slot, _, _)| *slot != guard.slot);
                    if &value != original {
                        self.npc_artwork_slots.push((
                            guard.slot,
                            value,
                            submission.prepared_path().map(str::to_owned),
                        ));
                    }
                    self.discard_artwork();
                    self.model.status = "NPC artwork staged locally. Apply the whole NPC page to change the campaign; Save separately.".into();
                }
                Err(e) => self.model.status = e,
            }
            return;
        }
        if matches!(
            guard.slot.kind(),
            artwork::Kind::Location | artwork::Kind::Faction
        ) {
            match self
                .artwork_editor
                .submission(&scope)
                .and_then(|s| self.dossier.stage_artwork(&s))
            {
                Ok(()) => {
                    self.discard_artwork();
                    self.model.status =
                        "Artwork staged in dossier locally. Apply the whole page; Save separately."
                            .into();
                }
                Err(e) => self.model.status = e,
            }
            return;
        }
        if self.other_record_editor_dirty()
            || self.model.npc_draft_dirty()
            || self.faction_dirty()
            || self.public_card_dirty()
            || self.session_places_dirty()
        {
            return;
        }
        match self.artwork_editor.submission(&scope) {
            Ok(submission) => self.report(move |m| m.apply_artwork(submission)),
            Err(e) => self.model.status = e,
        }
    }
    fn player_link_scope(&self) -> Option<player_links::Scope> {
        let s = self.artwork_scope()?;
        if self.loaded_editor.as_ref() != self.model.editor_record.as_ref() {
            return None;
        }
        let owner = player_link_owner(&self.model.editor_record.as_ref()?.target)?;
        Some(player_links::Scope {
            host_generation: s.host_generation,
            campaign_id: s.campaign_id,
            path: s.path,
            revision: s.revision,
            dirty: self.model.campaign_dirty,
            owner,
        })
    }
    pub(crate) fn player_links_available(&self) -> bool {
        self.player_link_scope().is_some()
    }
    fn player_link_blocked(&self) -> bool {
        self.blocked()
            || self.draft_dirty()
            || self.dossier_editing()
            || self.show_relationships
            || self.show_faction_panel
            || self.artwork_editor.guard().is_some()
    }
    pub(crate) fn current_player_links(&self) -> Option<&player_links::Snapshot> {
        let scope = self.player_link_scope()?;
        self.model
            .player_link_snapshot
            .as_ref()
            .filter(|s| s.scope == scope)
    }
    pub(crate) fn refresh_player_links(&mut self) {
        if self.player_link_blocked() {
            return;
        }
        if let Some(scope) = self.player_link_scope() {
            self.player_link_page = 0;
            self.report(move |m| m.inspect_player_links(scope));
        }
    }
    pub(crate) fn apply_player_link(&mut self, action: player_links::Action) {
        if self.player_link_blocked() || self.npc_editing() || self.dossier_editing() {
            return;
        }
        let Some(scope) = self.player_link_scope() else {
            return;
        };
        let Some(snapshot) = self.current_player_links() else {
            return;
        };
        match snapshot.candidate(&scope, &action, false) {
            Ok(submission) => self.report(move |m| m.apply_player_link(submission)),
            Err(error) => self.model.status = error,
        }
    }
    pub(crate) fn set_player_link_page(&mut self, page: usize) {
        if !self.player_link_blocked()
            && self
                .current_player_links()
                .is_some_and(|s| page < s.page_count())
        {
            self.player_link_page = page;
        }
    }
    fn knowledge_scope(&self) -> Option<knowledge::Scope> {
        let s = self.artwork_scope()?;
        let target = knowledge_target(&self.model.editor_record.as_ref()?.target)?;
        Some(knowledge::Scope {
            host_generation: s.host_generation,
            campaign_id: s.campaign_id,
            path: s.path,
            revision: s.revision,
            dirty: self.model.campaign_dirty,
            target,
        })
    }
    pub(crate) fn knowledge_available(&self) -> bool {
        self.knowledge_scope().is_some()
    }
    pub(crate) fn current_knowledge(&self) -> Option<&knowledge::Snapshot> {
        let s = self.knowledge_scope()?;
        self.model
            .knowledge_snapshot
            .as_ref()
            .filter(|k| k.scope == s)
    }
    pub(crate) fn refresh_knowledge(&mut self) {
        if self.blocked() || self.show_relationships || self.draft_dirty() || self.dossier_editing()
        {
            return;
        }
        if let Some(s) = self.knowledge_scope() {
            self.report(move |m| m.inspect_knowledge(s));
        }
    }
    pub(crate) fn apply_knowledge(&mut self, a: knowledge::Action) {
        if self.blocked()
            || self.show_relationships
            || self.draft_dirty()
            || self.npc_editing()
            || self.dossier_editing()
        {
            return;
        }
        let Some(scope) = self.knowledge_scope() else {
            return;
        };
        let Some(k) = self.current_knowledge() else {
            return;
        };
        match k.candidate(&scope, &a, false) {
            Ok(s) => self.report(move |m| m.apply_knowledge(s)),
            Err(e) => self.model.status = e,
        }
    }
    pub(crate) fn scene_directory_event(&mut self, event: scene_editor::DirectoryAction) {
        if self.blocked() || self.draft_dirty() || !self.model.scenes_focused() {
            return;
        }
        let scope = match &event {
            scene_editor::DirectoryAction::Create(scope)
            | scene_editor::DirectoryAction::Open { scope, .. } => scope,
        };
        if self.campaign.as_ref().map(|c| c.id.as_str()) != Some(scope.campaign_id.as_str())
            || self.revision != scope.revision
        {
            return;
        }
        match event {
            scene_editor::DirectoryAction::Create(scope) => {
                if let Err(e) = self
                    .scene_editor
                    .begin(&scope.campaign_id, scope.revision, None)
                {
                    self.model.status = e;
                } else {
                    self.editor_generation = self.editor_generation.wrapping_add(1);
                    self.model.status =
                        "New Scene cue draft; choose an explicit public image.".into();
                }
            }
            scene_editor::DirectoryAction::Open { scene_id, .. } => {
                if self
                    .model
                    .scene_directory
                    .as_ref()
                    .is_some_and(|d| d.scenes.iter().any(|s| s.id == scene_id))
                {
                    self.report(move |m| {
                        m.workspace_action(WorkspaceAction::Open {
                            destination: Destination::Record {
                                record_kind: RecordKind::Scene,
                                record_id: scene_id,
                            },
                            pane_id: None,
                        })
                    });
                }
            }
        }
    }
    pub(crate) fn browse_scene_image(&mut self, tx: &mut Tx) {
        self.browse(Purpose::SceneImage, tx);
    }
    pub(crate) fn image_job_available(&self) -> bool {
        !self.failed
            && self
                .image_jobs
                .as_ref()
                .is_some_and(|jobs| !jobs.occupied() && jobs.blocked().is_none())
    }
    pub(crate) fn image_job_ticket(&self) -> Option<crate::image_jobs::Ticket> {
        self.image_job_ticket.clone()
    }
    pub(crate) fn image_job_cancel_available(&self) -> bool {
        self.image_job_ticket.is_some()
            && self
                .image_jobs
                .as_ref()
                .is_some_and(|jobs| !jobs.cancellation_pending() && jobs.blocked().is_none())
    }
    pub(crate) fn image_job_status(&self) -> &'static str {
        if self.failed {
            return "Image preparation unavailable; host outcome not confirmed.";
        }
        match &self.image_jobs {
            Some(j) if j.blocked().is_some() => {
                "Image preparation unavailable for this host. Restart the application explicitly for a new owned host; no retry."
            }
            Some(j) if j.cancellation_pending() => {
                "Discard requested; waiting for codec/slot to finish."
            }
            Some(j) if j.occupied() => "Preparing image… no record or asset has changed.",
            _ => "",
        }
    }
    fn current_image_scope(&self) -> Option<crate::image_jobs::Scope> {
        use crate::image_jobs::Target;
        if self.shell_mode != shell::Mode::Gm {
            return None;
        }
        let (target, draft_generation, source_path, campaign, revision) =
            if let Some((ticket, path)) = &self.pending_map_prepare {
                if !self.model.maps_focused()
                    || !self.map_create.prepare_current(ticket)
                    || self.map_image_path.text != *path
                    || self.map_image_path.is_composing()
                {
                    return None;
                }
                (
                    Target::MapDraft,
                    ticket.guard.draft_epoch,
                    path.clone(),
                    ticket.guard.campaign_id.clone(),
                    ticket.guard.expected_revision,
                )
            } else if let Some(ticket) = &self.pending_scene_prepare {
                if !self.scene_editor.prepare_current(ticket)
                    || match &ticket.guard.scene_id {
                        Some(id) => {
                            self.model.focused_editor_target()
                                != Some(EditorTarget::Scene { id: id.clone() })
                        }
                        None => !self.model.scenes_focused(),
                    }
                {
                    return None;
                }
                (
                    Target::SceneDraft {
                        scene_id: ticket.guard.scene_id.clone(),
                    },
                    ticket.guard.draft_epoch,
                    ticket.path.clone(),
                    ticket.guard.campaign_id.clone(),
                    ticket.guard.expected_revision,
                )
            } else {
                return None;
            };
        if self.failed
            || self.model.campaign.as_ref().map(|c| c.id.as_str()) != Some(campaign.as_str())
            || self.model.revision != revision
        {
            return None;
        }
        Some(crate::image_jobs::Scope {
            host_generation: self.generation,
            host_epoch: self.host_baseline.as_ref()?.cursor.host_epoch.clone(),
            campaign_id: campaign,
            campaign_revision: revision,
            package_path: self
                .model
                .active_path
                .as_ref()
                .map(|p| p.as_os_str().to_os_string()),
            target,
            editor_generation: self.editor_generation,
            draft_generation,
            source_path: source_path.into(),
        })
    }
    fn clear_image_local(&mut self) {
        if let Some((ticket, _)) = self.pending_map_prepare.take() {
            self.map_create.cancel_prepare(&ticket)
        }
        if let Some(ticket) = self.pending_scene_prepare.take() {
            self.scene_editor.cancel_prepare(&ticket)
        }
    }
    pub(crate) fn cancel_image_job(&mut self, rendered: &crate::image_jobs::Ticket) {
        if let Some(ticket) = &self.image_job_ticket
            && ticket == rendered
            && let Some(jobs) = &mut self.image_jobs
            && jobs.cancel(ticket)
        {
            self.clear_image_local();
            self.model.status="Image preparation discarded locally; waiting for the host slot to finish. No codec interruption promised.".into();
        }
    }
    fn begin_image_job(&mut self) {
        let result = (|| {
            let scope = self
                .current_image_scope()
                .ok_or("Image draft no longer current.")?;
            let request = self
                .image_jobs
                .as_mut()
                .ok_or("Image job host unavailable.")?
                .begin(scope, Instant::now())?;
            self.image_job_ticket = Some(request.ticket().clone());
            self.submit_image_job(request);
            Ok::<(), String>(())
        })();
        if let Err(e) = result {
            self.clear_image_local();
            self.model.status = e;
        }
    }
    fn submit_image_job(&mut self, request: crate::image_jobs::Request) {
        let sent = request.clone();
        let task = Task {
            model: Model::empty(),
            operation: Box::new(move |m| {
                m.image_job_reply = Some(match m.host() {
                    Ok(host) => host.image_job(&sent),
                    Err(e) => Err(crate::image_jobs::Failure::BeforeSend(e)),
                });
                Ok(())
            }),
            stopping: false,
            submitted_preview: self.model.preview_mode,
        };
        let guard = self.guard();
        let admitted = self
            .worker
            .as_mut()
            .and_then(|w| w.submit(guard, task).ok());
        if let Some(worker_ticket) = admitted {
            self.image_job_request = Some((worker_ticket, request));
        } else {
            let current = self.current_image_scope();
            if let Some(j) = &mut self.image_jobs {
                let outcome = j.fail(
                    &request,
                    crate::image_jobs::Failure::BeforeSend("Image request not admitted.".into()),
                    current.as_ref(),
                );
                self.finish_image_job(outcome);
            }
        }
    }
    fn finish_image_job(&mut self, outcome: crate::image_jobs::Outcome) {
        use crate::image_jobs::Outcome;
        match outcome {
            Outcome::Pending | Outcome::Ignored => return,
            Outcome::Prepared { ticket, image } => {
                let current = self.current_image_scope();
                if current.as_ref().is_some_and(|scope| ticket.matches(scope)) {
                    if let Some((local, path)) = self.pending_map_prepare.take() {
                        let (data_url, width, height) = image.into_parts();
                        match self.map_create.accept_prepared(
                            &local,
                            PreparedImage {
                                data_url,
                                width,
                                height,
                            },
                        ) {
                            Ok(()) => {
                                self.prepared_map_path = Some(path);
                                self.model.status="Prepared artwork for this local draft. No asset or map created; Confirm Create explicitly.".into();
                            }
                            Err(e) => self.model.status = e,
                        }
                    } else if let Some(local) = self.pending_scene_prepare.take() {
                        match scene_editor::PreparedImage::from_job(image).and_then(|i|self.scene_editor.accept_prepared(&local,i)){
                            Ok(())=>self.model.status="Prepared explicit clean public Scene artwork. Apply separately; no asset, record, or output has changed.".into(),
                            Err(e)=>{self.scene_editor.cancel_prepare(&local);self.model.status=e;}
                        }
                    }
                } else {
                    self.clear_image_local();
                }
            }
            Outcome::Discarded => {
                self.clear_image_local();
                self.model.status =
                    "Image preparation discarded; no asset or record changed.".into();
            }
            Outcome::Failed(e) | Outcome::Blocked(e) => {
                self.clear_image_local();
                self.model.status = e;
            }
        }
        self.image_job_ticket = None;
    }
    fn process_image_jobs(&mut self, tx: &mut Tx) -> bool {
        let current = self.current_image_scope();
        if self
            .image_job_ticket
            .as_ref()
            .is_some_and(|t| current.as_ref().is_none_or(|s| !t.matches(s)))
        {
            self.clear_image_local();
        }
        let idle = !self.busy()
            && !self.failed
            && self.reconcile_required.is_none()
            && !self.stop_requested
            && !self.dialog_pending();
        let Some(j) = &mut self.image_jobs else {
            return false;
        };
        if j.blocked().is_some() || !j.occupied() {
            return false;
        }
        match j.next(Instant::now(), idle, current.as_ref()) {
            Ok(Some(request)) => {
                self.submit_image_job(request);
                true
            }
            Ok(None) => {
                if idle {
                    tx.wake_after(crate::image_jobs::POLL_INTERVAL);
                }
                false
            }
            Err(e) => {
                self.clear_image_local();
                self.image_job_ticket = None;
                self.model.status = e;
                true
            }
        }
    }
    fn adopt_image_job(
        &mut self,
        request: crate::image_jobs::Request,
        ticket: crate::host_worker::Ticket,
        mut outcome: Outcome,
    ) {
        if let Some(e) = outcome.uncertain.or(outcome.unavailable) {
            self.clear_image_local();
            self.fail_closed(e);
            return;
        }
        if ticket.guard.host_generation != self.generation {
            self.clear_image_local();
            self.fail_closed("Stale image job host receipt.".into());
            return;
        }
        let current = self.current_image_scope();
        let Some(j) = &mut self.image_jobs else {
            return;
        };
        let result = match outcome.model.image_job_reply.take() {
            Some(Ok(reply)) => j.complete(&request, reply, current.as_ref(), Instant::now()),
            Some(Err(e)) => j.fail(&request, e, current.as_ref()),
            None => j.fail(
                &request,
                crate::image_jobs::Failure::Unsupported("Missing image job receipt.".into()),
                current.as_ref(),
            ),
        };
        self.finish_image_job(result);
        if self.stop_requested {
            self.submit_stop();
        }
    }
    pub(crate) fn prepare_scene_image(&mut self) {
        if self.blocked() || !self.image_job_available() {
            return;
        }
        let ticket = match self.scene_editor.begin_prepare() {
            Ok(t) => t,
            Err(e) => {
                self.model.status = e;
                return;
            }
        };
        self.pending_scene_prepare = Some(ticket);
        self.begin_image_job();
    }
    pub(crate) fn apply_scene(&mut self) {
        if self.blocked() || !self.scene_editor.is_dirty() {
            return;
        }
        let Some(cid) = self.campaign.as_ref().map(|c| c.id.as_str()) else {
            return;
        };
        match self.scene_editor.candidate(cid, self.revision) {
            Ok(submission) => {
                if let Err(e) = self.submit_inner(
                    Box::new(move |m| m.apply_scene_draft(submission)),
                    false,
                    false,
                ) {
                    self.model.status = e;
                }
            }
            Err(e) => self.model.status = e,
        }
    }
    pub(crate) fn discard_scene(&mut self) {
        if self.busy() {
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.scene_editor.discard();
        self.pending_scene_prepare = None;
        self.loaded_editor = None;
        self.model.external_draft_dirty = false;
        if let Err(e) = self.sync_editors(false) {
            self.model.status = e;
        } else {
            self.model.status = "Scene draft discarded.".into();
        }
    }

    fn other_faction_dirty(&self) -> bool {
        self.decoration_dirty()
            || self.compound_dirty()
            || self.creature_dirty()
            || self.marker_dirty()
            || self.relationship_dirty()
            || self.other_record_editor_dirty()
            || self.session_places_dirty()
            || self.public_card_dirty()
            || self.session_editor.capture_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.recovery_draft.is_some()
            || !self.stale_faction_input.text.is_empty()
            || self.stale_faction_input.is_composing()
    }
    fn faction_guard_for(&self, r: &AcceptedEditor) -> Option<affiliations::Guard> {
        let (kind, id) = faction_target(&r.target)?;
        if self
            .model
            .campaign
            .as_ref()
            .is_none_or(|c| c.id != r.campaign_id || r.target.is_archived(c))
            || self.model.revision != r.revision
            || self.model.focused_editor_target().as_ref() != Some(&r.target)
        {
            return None;
        }
        Some(affiliations::Guard {
            host_generation: self.generation,
            package_path: self.active_path.clone(),
            campaign_id: r.campaign_id.clone(),
            revision: r.revision,
            owner_kind: kind,
            owner_id: id.to_owned(),
            draft_generation: self.guard().draft_generation,
            blocked: self.blocked(),
            input_blocked: self.workspace_input_blocked(),
            dirty: self.other_faction_dirty(),
        })
    }
    pub(crate) fn faction_guard(&self) -> Option<affiliations::Guard> {
        let r = self.loaded_editor.as_ref()?;
        let mut g = self.faction_guard_for(r)?;
        let p = self.faction_panel.as_ref()?;
        // Stable panel generation: the exact form epoch/fingerprint guards
        // local edits, while overall State generation still detects late
        // edits for ordinary Close/Discard. Focus/blur must not stale a
        // button from the same panel render.
        g.draft_generation = p.guard().draft_generation;
        if p.same_context(&g) && p.raw_owner() == &r.record {
            Some(g)
        } else {
            None
        }
    }
    fn mount_faction_panel(&mut self, r: &AcceptedEditor) -> Result<(), String> {
        let Some(g) = self.faction_guard_for(r) else {
            self.faction_panel = None;
            self.faction_panel_catalog = None;
            self.show_faction_panel = false;
            return Ok(());
        };
        let catalog = self.model.faction_catalog(&g)?;
        self.faction_panel = Some(affiliations::Panel::open(g, r.record.clone())?);
        self.faction_panel_catalog = Some(catalog);
        Ok(())
    }
    pub(crate) fn toggle_faction_panel(&mut self) {
        if !self.scroll_mode_change_ready() {
            return;
        }
        if self.blocked()
            || self.show_relationships
            || self.draft_dirty()
            || self.npc_editing()
            || self.dossier_editing()
        {
            return;
        }
        let Some(r) = self.loaded_editor.clone() else {
            return;
        };
        if self.faction_guard_for(&r).is_none() || self.model.editor_record.as_ref() != Some(&r) {
            return;
        }
        let entering = !self.show_faction_panel;
        // Rotate ordinary scoped lenses as the dedicated mode takes over.
        if matches!(r.target, EditorTarget::Npc { .. }) {
            self.npc_epoch = self.npc_epoch.wrapping_add(1);
        } else if let Err(e) =
            self.dossier
                .rebase_clean(&r.campaign_id, r.revision, r.record.clone())
        {
            self.status = e;
            return;
        }
        if let Err(e) = self.mount_faction_panel(&r) {
            self.status = e;
            return;
        }
        self.show_faction_panel = entering && self.faction_panel.is_some();
        self.model.player_link_snapshot = None;
        self.editor_generation = self.editor_generation.wrapping_add(1);
    }
    pub(crate) fn faction_input(
        &mut self,
        e: &affiliations::Event,
        input: affiliations::Input,
    ) -> &mut TextEdit {
        let g = self.faction_guard();
        self.editor_generation = self.editor_generation.wrapping_add(1);
        if self.show_faction_panel
            && let Some(g) = g
            && self
                .faction_panel
                .as_ref()
                .is_some_and(|p| p.input_matches(e, &g, input))
        {
            return self.faction_panel.as_mut().unwrap().input(e, &g, input);
        }
        &mut self.stale_faction_input
    }
    pub(crate) fn faction_event(&mut self, event: affiliations::Event) {
        if self.blocked() || !self.show_faction_panel {
            return;
        }
        let Some(g) = self.faction_guard() else {
            return;
        };
        let Some(c) = self.faction_panel_catalog.as_ref() else {
            return;
        };
        let result = self.faction_panel.as_mut().unwrap().activate(&event, &g, c);
        match result {
            Ok(Some(intent)) => {
                let pending = match &intent {
                    affiliations::Intent::Mutation(m) => Some(m.clone()),
                    _ => None,
                };
                match self.submit_inner(Box::new(move |m| m.faction_intent(intent)), false, false) {
                    Ok(()) => self.faction_pending = pending,
                    Err(e) => {
                        self.faction_panel.as_mut().unwrap().rejected();
                        self.status = e;
                    }
                }
            }
            Ok(None) => {
                self.editor_generation = self.editor_generation.wrapping_add(1);
            }
            Err(e) => self.status = e,
        }
    }
    fn next_card_epoch(&mut self) -> Result<u64, String> {
        self.card_epoch = self
            .card_epoch
            .checked_add(1)
            .ok_or("Public card editor epoch exhausted.")?;
        Ok(self.card_epoch)
    }
    fn mount_public_card(&mut self, record: &AcceptedEditor) -> Result<(), String> {
        let Some(target) = card_target(&record.target) else {
            self.public_card_editor = None;
            self.show_public_card = false;
            return Ok(());
        };
        let Some(inspection) = record.public_card_inspection.clone() else {
            self.public_card_editor = None;
            self.show_public_card = false;
            return Ok(());
        };
        let scope = CardScope {
            host_generation: self.generation,
            package_path: self.model.active_path.clone(),
            campaign_id: record.campaign_id.clone(),
            revision: record.revision,
            target,
            epoch: self.next_card_epoch()?,
        };
        self.public_card_editor = Some(PublicCardEditor::open(
            scope,
            record.record.clone(),
            inspection,
        )?);
        Ok(())
    }
    pub(crate) fn toggle_public_card(&mut self) {
        if !self.scroll_mode_change_ready() {
            return;
        }
        if self.blocked() || self.show_relationships || self.draft_dirty() {
            return;
        }
        let Some(record) = self.loaded_editor.clone() else {
            return;
        };
        if card_target(&record.target).is_none()
            || record.public_card_inspection.is_none()
            || self.model.focused_editor_target().as_ref() != Some(&record.target)
            || record.revision != self.model.revision
            || self
                .model
                .campaign
                .as_ref()
                .is_none_or(|c| c.id != record.campaign_id || record.target.is_archived(c))
        {
            return;
        }
        let entering = !self.show_public_card;
        let rebased = match &record.target {
            EditorTarget::Item { .. } => record
                .item_fields
                .clone()
                .ok_or("Missing accepted item field catalog.".into())
                .and_then(|fields| {
                    self.item_editor.rebase_clean(
                        &record.campaign_id,
                        record.revision,
                        record.record.clone(),
                        fields,
                    )
                }),
            EditorTarget::Thread { .. } => self
                .thread_editor
                .rebase_clean(&record.campaign_id, record.revision, record.record.clone())
                .and_then(|()| {
                    if let Some(i) = record.origin_inspection.clone() {
                        self.thread_editor.install_origin_inspection(i)?;
                    }
                    Ok(())
                }),
            _ => return,
        };
        if let Err(error) = rebased.and_then(|()| self.mount_public_card(&record)) {
            self.model.status = error;
            return;
        }
        self.show_public_card = entering && self.public_card_editor.is_some();
        self.editor_generation = self.editor_generation.wrapping_add(1);
    }
    fn card_context_current(&self, g: &CardGuard) -> bool {
        let s = &g.scope;
        self.show_public_card
            && self
                .public_card_editor
                .as_ref()
                .is_some_and(|e| e.guard() == *g)
            && self.generation == s.host_generation
            && self.model.active_path == s.package_path
            && self.model.revision == s.revision
            && self
                .model
                .campaign
                .as_ref()
                .is_some_and(|c| c.id == s.campaign_id)
            && self.loaded_editor.as_ref().is_some_and(|r| {
                r.revision == s.revision
                    && r.campaign_id == s.campaign_id
                    && card_target(&r.target).as_ref() == Some(&s.target)
                    && self.model.focused_editor_target().as_ref() == Some(&r.target)
                    && self
                        .model
                        .campaign
                        .as_ref()
                        .is_some_and(|c| !r.target.is_archived(c))
                    && self
                        .public_card_editor
                        .as_ref()
                        .is_some_and(|e| e.raw() == &r.record)
            })
    }
    fn other_card_draft_dirty(&self) -> bool {
        self.decoration_dirty()
            || self.compound_dirty()
            || self.creature_dirty()
            || self.marker_dirty()
            || self.relationship_dirty()
            || self.other_record_editor_dirty()
            || self.faction_dirty()
            || self.session_places_dirty()
            || self.session_editor.capture_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
    }
    pub(crate) fn public_card_input(&mut self, g: &CardGuard, field: CardField) -> &mut TextEdit {
        // Keep an exact same-scope late IME event in its own still-mounted
        // draft, even if the serial worker has made controls inert. Never
        // bind an old record or stale epoch to a new draft.
        if self.card_context_current(g) && !self.other_card_draft_dirty() {
            self.editor_generation = self.editor_generation.wrapping_add(1);
            if let Some(edit) = self
                .public_card_editor
                .as_mut()
                .unwrap()
                .input(g, &g.scope, false, field)
            {
                return edit;
            }
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        &mut self.stale_card_input
    }
    pub(crate) fn public_card_event(&mut self, g: CardGuard, action: CardAction) {
        if self.blocked()
            || self.other_card_draft_dirty()
            || !self.card_context_current(&g)
            || !self.stale_card_input.text.is_empty()
            || self.stale_card_input.is_composing()
        {
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        let editor = self.public_card_editor.as_mut().unwrap();
        match action {
            CardAction::Cancel | CardAction::ArmRemove => {
                if let Err(error) = editor.local_action(&g, &g.scope, action) {
                    self.model.status = error;
                }
            }
            _ => match editor.candidate(&g, &g.scope, action, true) {
                Ok(submission) => {
                    let pending = submission.clone();
                    match self.submit_inner(
                        Box::new(move |m| m.apply_public_card(submission)),
                        false,
                        false,
                    ) {
                        Ok(()) => self.card_pending = Some(pending),
                        Err(e) => self.model.status = e,
                    }
                }
                Err(e) => self.model.status = e,
            },
        }
    }
    pub(crate) fn retained_card_input(&self) -> (&str, Option<&str>) {
        (
            &self.stale_card_input.text,
            self.stale_card_input.preedit().map(|(s, _)| s),
        )
    }
    fn next_places_epoch(&mut self) -> Result<u64, String> {
        self.places_epoch = self
            .places_epoch
            .checked_add(1)
            .ok_or("Session place editor epoch exhausted.")?;
        Ok(self.places_epoch)
    }
    fn mount_session_places(
        &mut self,
        record: &AcceptedEditor,
        session_id: &str,
        raw: serde_json::Value,
    ) -> Result<(), String> {
        let Some(inspection) = record.places_inspection.clone() else {
            self.session_places = None;
            self.session_places_catalog = None;
            self.show_session_places = false;
            return Ok(());
        };
        let epoch = self.next_places_epoch()?;
        let accepted = AcceptedPlaces::new(
            PlaceScope {
                campaign_id: record.campaign_id.clone(),
                session_id: session_id.into(),
                revision: record.revision,
                epoch,
            },
            raw,
            inspection,
        )?;
        // Catalog failure never blocks ordinary session note editing.
        self.session_places_catalog = self.model.session_place_catalog().ok().map(Arc::new);
        if self.session_places_catalog.is_none() {
            self.show_session_places = false;
        }
        if let Some(composer) = self.session_places.as_mut() {
            composer.rebase_clean(accepted)?;
        } else {
            self.session_places = Some(PlaceComposer::new(accepted));
        }
        Ok(())
    }
    pub(crate) fn toggle_session_places(&mut self) {
        if !self.scroll_mode_change_ready() {
            return;
        }
        if self.blocked()
            || self.show_relationships
            || self.draft_dirty()
            || self.session_editor.editing()
        {
            return;
        }
        let Some(record) = self.loaded_editor.clone() else {
            return;
        };
        let EditorTarget::Session { id } = &record.target else {
            return;
        };
        if self.model.focused_editor_target().as_ref() != Some(&record.target)
            || self.revision != record.revision
            || self
                .campaign
                .as_ref()
                .is_none_or(|c| c.id != record.campaign_id || c.is_archived("session", id))
            || record.places_inspection.is_none()
        {
            return;
        }
        let entering = !self.show_session_places;
        // Remount both clean editor epochs so retained callbacks cannot
        // address the previous mode, even if its revision and ID are equal.
        if let Err(error) = self
            .session_editor
            .rebase_clean(&record.campaign_id, record.revision, record.record.clone())
            .and_then(|_| self.mount_session_places(&record, id, record.record.clone()))
        {
            self.model.status = error;
            return;
        }
        self.show_session_places = entering && self.session_places_catalog.is_some();
        self.editor_generation = self.editor_generation.wrapping_add(1);
    }
    fn session_places_context_current(&self, g: &PlaceGuard) -> bool {
        let scope = g.scope();
        self.show_session_places
            && !self.session_editor.editing()
            && self
                .session_places
                .as_ref()
                .is_some_and(|c| c.guard() == *g)
            && self.campaign.as_ref().is_some_and(|c| {
                c.id == scope.campaign_id && !c.is_archived("session", &scope.session_id)
            })
            && self.revision == scope.revision
            && self.model.focused_editor_target()
                == Some(EditorTarget::Session {
                    id: scope.session_id.clone(),
                })
            && self.loaded_editor.as_ref().is_some_and(|r| {
                r.campaign_id == scope.campaign_id
                    && r.revision == scope.revision
                    && r.target
                        == EditorTarget::Session {
                            id: scope.session_id.clone(),
                        }
                    && self
                        .session_places
                        .as_ref()
                        .is_some_and(|c| c.accepted().raw() == &r.record)
            })
    }
    fn other_session_place_draft_dirty(&self) -> bool {
        self.decoration_dirty()
            || self.compound_dirty()
            || self.creature_dirty()
            || self.marker_dirty()
            || self.relationship_dirty()
            || self.other_record_editor_dirty()
            || self.faction_dirty()
            || self.public_card_dirty()
            || self.session_editor.capture_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
    }
    pub(crate) fn session_places_input(
        &mut self,
        g: &PlaceGuard,
        field: PlaceInput,
    ) -> &mut TextEdit {
        if self.workspace_input_blocked()
            || self.other_session_place_draft_dirty()
            || !self.session_places_context_current(g)
        {
            return &mut self.stale_place_input;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.session_places.as_mut().unwrap().input(g, field)
    }
    pub(crate) fn session_places_event(
        &mut self,
        g: &PlaceGuard,
        catalog: &Arc<PlaceCatalog>,
        event: PlaceEvent,
    ) {
        if self.blocked()
            || self.other_session_place_draft_dirty()
            || !self.session_places_context_current(g)
            || self
                .session_places_catalog
                .as_ref()
                .is_none_or(|current| !Arc::ptr_eq(current, catalog))
        {
            return;
        }
        let result = self
            .session_places
            .as_mut()
            .unwrap()
            .event(g, catalog, event);
        self.editor_generation = self.editor_generation.wrapping_add(1);
        match result {
            Ok(Some(submission)) => {
                let worker_submission = submission.clone();
                match self.submit_inner(
                    Box::new(move |m| {
                        m.apply_editor(EditorSubmission::Places(Box::new(worker_submission)))
                    }),
                    false,
                    false,
                ) {
                    Ok(()) => self.places_pending = Some(submission),
                    Err(error) => {
                        let _ = self
                            .session_places
                            .as_mut()
                            .unwrap()
                            .rejected(&submission, error.clone());
                        self.model.status = error;
                    }
                }
            }
            Ok(None) => {}
            Err(error) => self.model.status = error,
        }
    }
    pub fn session_lens(&mut self) -> &mut SessionEditor {
        self.editor_generation = self.editor_generation.wrapping_add(1);
        if self.show_session_places || self.show_relationships {
            return &mut self.stale_session_editor;
        }
        &mut self.session_editor
    }
    pub fn edit_session_mode(&mut self) {
        self.set_session_mode(true);
    }
    pub fn read_session_mode(&mut self) {
        self.set_session_mode(false);
    }
    fn set_session_mode(&mut self, editing: bool) {
        if !self.scroll_mode_change_ready() {
            return;
        }
        if self.blocked()
            || self.show_relationships
            || self.show_session_places
            || self.session_places_dirty()
        {
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.mount_session_beats();
        if let Err(e) = self.session_editor.set_editing(editing) {
            self.model.status = e;
        }
    }
    pub fn discard_capture(&mut self) {
        if self.blocked() {
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.session_editor.discard_capture();
        self.model.status = "Unsubmitted private capture discarded.".into();
    }
    pub fn capture_session_note(&mut self) {
        if self.blocked() || self.show_session_places {
            return;
        }
        if self.record_editor_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
        {
            self.model.status =
                "Apply or discard the other record draft explicitly before Quick Capture.".into();
            return;
        }
        let Some(campaign) = self.campaign.as_ref() else {
            return;
        };
        let submission = match self
            .session_editor
            .capture_candidate(&campaign.id, self.revision)
        {
            Ok(s) => s,
            Err(e) => {
                self.model.status = e;
                return;
            }
        };
        if campaign.is_archived("session", submission.session_id())
            || self.loaded_editor.as_ref().is_none_or(|r| {
                r.campaign_id != campaign.id
                    || r.revision != self.revision
                    || r.target
                        != EditorTarget::Session {
                            id: submission.session_id().into(),
                        }
                    || &r.record != submission.original()
            })
            || self.model.focused_editor_target()
                != Some(EditorTarget::Session {
                    id: submission.session_id().into(),
                })
        {
            self.model.status = "Quick Capture requires the current active focused session.".into();
            return;
        }
        if let Err(e) = self.submit_inner(
            Box::new(move |m| m.apply_editor(EditorSubmission::Capture(submission))),
            false,
            false,
        ) {
            self.model.status = e;
        }
    }
    pub fn item_lens(&mut self) -> &mut ItemEditor {
        if self.show_public_card {
            return &mut self.stale_item_editor;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        &mut self.item_editor
    }
    pub fn thread_lens(&mut self) -> &mut ThreadEditor {
        self.editor_generation = self.editor_generation.wrapping_add(1);
        if self.show_public_card || self.show_relationships {
            return &mut self.stale_thread_editor;
        }
        &mut self.thread_editor
    }
    pub fn thread_index(&self) -> ThreadLinkIndex {
        let Some(c) = &self.campaign else {
            return ThreadLinkIndex::default();
        };
        let sessions = c
            .sessions
            .iter()
            .filter(|r| !c.is_archived("session", &r.id))
            .map(|r| SessionChoice {
                id: r.id.clone(),
                title: r.title.clone(),
                beats: r.beats.clone(),
            })
            .collect();
        ThreadLinkIndex {
            origin_catalog: OriginCatalog::new(c.id.clone(), self.revision, sessions)
                .ok()
                .map(Arc::new),
            npcs: c
                .npcs
                .iter()
                .map(|r| ThreadLinkTarget {
                    id: r.id.clone(),
                    name: r.name.clone(),
                })
                .collect(),
            locations: c
                .locations
                .iter()
                .map(|r| ThreadLinkTarget {
                    id: r.id.clone(),
                    name: r.name.clone(),
                })
                .collect(),
            factions: c
                .factions
                .iter()
                .map(|r| ThreadLinkTarget {
                    id: r.id.clone(),
                    name: r.name.clone(),
                })
                .collect(),
        }
    }
    fn dossier_scope_for_record(&self, r: &AcceptedEditor) -> Option<DossierPageScope> {
        let EditorTarget::Dossier { kind, id } = &r.target else {
            return None;
        };
        if self.dossier.identity() != Some((r.campaign_id.as_str(), *kind, id.as_str())) {
            return None;
        }
        let w = self.model.workspace.as_ref()?;
        Some(DossierPageScope {
            host_generation: self.generation,
            mode_generation: self.mode_generation,
            path: self.model.active_path.clone(),
            campaign_id: r.campaign_id.clone(),
            revision: r.revision,
            kind: *kind,
            id: id.clone(),
            mount: (
                w.state.active_layout,
                w.state.working.focused_pane,
                w.focused_tab()?.id,
            ),
            editor_epoch: self.dossier.epoch()?,
        })
    }
    pub(crate) fn dossier_page_scope(&self) -> Option<DossierPageScope> {
        if self.shell_mode != shell::Mode::Gm
            || self.failed
            || self.stop_requested
            || self.reconciling
            || self.reconcile_required.is_some()
            || self.editor_conflict.is_some()
            || self.recovery_draft.is_some()
            || self.show_relationships
            || self.show_faction_panel
            || self.show_public_card
            || self.show_session_places
            || self.show_recovery
            || self.show_keyboard_help
            || self.palette.is_some()
            || self.settings.is_some()
            || self.model.pending.is_some()
            || self.model.pending_workspace.is_some()
            || !self.focused_record_scope().is_some_and(|scope| {
                self.lifecycle_panel
                    .as_ref()
                    .is_some_and(|p| p.may_edit(&scope))
            })
        {
            return None;
        }
        let r = self.loaded_editor.as_ref()?;
        if self.model.editor_record.as_ref() != Some(r)
            || self.model.focused_editor_target().as_ref() != Some(&r.target)
            || r.revision != self.revision
            || self
                .campaign
                .as_ref()
                .is_none_or(|c| c.id != r.campaign_id || r.target.is_archived(c))
        {
            return None;
        }
        self.dossier_scope_for_record(r)
    }
    pub(crate) fn dossier_editing(&self) -> bool {
        self.dossier_edit_scope
            .as_ref()
            .is_some_and(|scope| self.dossier_page_scope().as_ref() == Some(scope))
    }
    pub(crate) fn begin_dossier_edit(&mut self, expected: &DossierPageScope) {
        if !self.blocked()
            && !self.draft_dirty()
            && self.artwork_editor.guard().is_none()
            && self.dossier_page_scope().as_ref() == Some(expected)
        {
            // Each explicit Edit is a new draft incarnation, even if the prior page was clean.
            self.dossier.discard();
            self.dossier_edit_scope = self.dossier_page_scope();
            self.editor_generation = self.editor_generation.wrapping_add(1);
        }
    }
    pub(crate) fn apply_dossier_edit(&mut self, expected: &DossierPageScope) {
        if !self.blocked()
            && self.dossier_editing()
            && self.dossier_edit_scope.as_ref() == Some(expected)
            && self.artwork_editor.guard().is_none()
        {
            if self.draft_dirty() {
                self.apply_external_draft();
            } else {
                self.discard_external_draft();
            }
        }
    }
    pub(crate) fn cancel_dossier_edit(&mut self, expected: &DossierPageScope) {
        if !self.blocked()
            && self.dossier_editing()
            && self.dossier_edit_scope.as_ref() == Some(expected)
            && self.artwork_editor.guard().is_none()
        {
            self.discard_external_draft();
        }
    }
    pub(crate) fn dossier_history(&mut self, expected: &DossierPageScope, redo: bool) {
        if !self.blocked()
            && !self.draft_dirty()
            && !self.dossier_editing()
            && self.artwork_editor.guard().is_none()
            && self.dossier_page_scope().as_ref() == Some(expected)
        {
            self.step_map_history(redo);
        }
    }
    pub fn dossier_lens(&mut self) -> &mut DossierEditor {
        self.editor_generation = self.editor_generation.wrapping_add(1);
        if self.dossier_editing()
            && !self.workspace_input_blocked()
            && self.artwork_editor.guard().is_none()
        {
            &mut self.dossier
        } else {
            &mut self.stale_dossier
        }
    }
    fn inventory_scope_for_record(&self, r: &AcceptedEditor) -> Option<InventoryPageScope> {
        if r.target != EditorTarget::Inventory
            || self.inventory_editor.campaign_id() != Some(r.campaign_id.as_str())
        {
            return None;
        }
        let w = self.model.workspace.as_ref()?;
        Some(InventoryPageScope {
            host_generation: self.generation,
            mode_generation: self.mode_generation,
            path: self.model.active_path.clone(),
            campaign_id: r.campaign_id.clone(),
            revision: r.revision,
            mount: (
                w.state.active_layout,
                w.state.working.focused_pane,
                w.focused_tab()?.id,
            ),
            editor_epoch: self.inventory_editor.epoch()?,
        })
    }
    pub(crate) fn inventory_page_scope(&self) -> Option<InventoryPageScope> {
        self.inventory_owner_scope(false)
    }
    /// Only an explicit Save choice on an existing campaign confirmation can
    /// admit the same exact owner beneath that local prompt. No UI lens or
    /// ordinary Apply is enabled while the prompt is shown.
    fn inventory_owner_scope(&self, confirm_save: bool) -> Option<InventoryPageScope> {
        if self.shell_mode != shell::Mode::Gm
            || self.failed
            || self.stop_requested
            || self.reconciling
            || self.reconcile_required.is_some()
            || self.editor_conflict.is_some()
            || self.recovery_draft.is_some()
            || self.show_recovery
            || self.show_keyboard_help
            || self.palette.is_some()
            || self.settings.is_some()
            || (self.model.pending.is_some() && !confirm_save)
            || (confirm_save && self.model.pending.is_none())
            || self.model.pending_workspace.is_some()
        {
            return None;
        }
        let r = self.loaded_editor.as_ref()?;
        if self.model.editor_record.as_ref() != Some(r)
            || self.model.focused_editor_target().as_ref() != Some(&r.target)
            || r.revision != self.revision
            || self.campaign.as_ref().is_none_or(|c| c.id != r.campaign_id)
        {
            return None;
        }
        self.inventory_scope_for_record(r)
    }
    pub(crate) fn inventory_editing(&self) -> bool {
        self.inventory_edit_scope
            .as_ref()
            .is_some_and(|scope| self.inventory_page_scope().as_ref() == Some(scope))
    }
    pub(crate) fn begin_inventory_edit(&mut self, expected: &InventoryPageScope) {
        if !self.blocked()
            && !self.draft_dirty()
            && !self.inventory_editing()
            && self.inventory_page_scope().as_ref() == Some(expected)
        {
            self.inventory_editor.discard();
            self.inventory_edit_scope = self.inventory_page_scope();
            self.editor_generation = self.editor_generation.wrapping_add(1);
        }
    }
    pub(crate) fn apply_inventory_edit(&mut self, expected: &InventoryPageScope) {
        if !self.blocked()
            && self.inventory_editing()
            && self.inventory_edit_scope.as_ref() == Some(expected)
        {
            if self.draft_dirty() {
                self.apply_external_draft();
            } else {
                self.discard_external_draft();
            }
        }
    }
    pub(crate) fn cancel_inventory_edit(&mut self, expected: &InventoryPageScope) {
        if !self.blocked()
            && self.inventory_editing()
            && self.inventory_edit_scope.as_ref() == Some(expected)
        {
            self.discard_external_draft();
        }
    }
    pub(crate) fn inventory_history(&mut self, expected: &InventoryPageScope, redo: bool) {
        if !self.blocked()
            && !self.draft_dirty()
            && !self.inventory_editing()
            && self.inventory_page_scope().as_ref() == Some(expected)
        {
            self.step_map_history(redo);
        }
    }
    pub fn inventory_lens(&mut self) -> &mut InventoryEditor {
        self.editor_generation = self.editor_generation.wrapping_add(1);
        if self.inventory_editing() && !self.workspace_input_blocked() {
            &mut self.inventory_editor
        } else {
            &mut self.stale_inventory
        }
    }
    pub fn dossier_index(&self) -> DossierIndex {
        let Some(campaign) = &self.campaign else {
            return DossierIndex::default();
        };
        DossierIndex {
            locations: campaign.locations.clone(),
            archived_locations: campaign
                .locations
                .iter()
                .filter(|record| campaign.is_archived("location", &record.id))
                .map(|record| record.id.clone())
                .collect(),
            factions: campaign
                .factions
                .iter()
                .map(|f| crate::location_faction::NamedSummary {
                    id: f.id.clone(),
                    name: f.name.clone(),
                })
                .collect(),
            npcs: campaign
                .npcs
                .iter()
                .map(|npc| NpcSummary {
                    id: npc.id.clone(),
                    name: npc.name.clone(),
                    presentation: serde_json::from_value(npc.presentation.clone())
                        .unwrap_or_default(),
                })
                .collect(),
        }
    }
    pub fn map_catalog(&self) -> map_authoring::Catalog {
        let Some(c) = self.campaign.as_ref() else {
            return map_authoring::Catalog::default();
        };
        map_authoring::Catalog {
            locations: c
                .locations
                .iter()
                .filter(|l| !c.is_archived("location", &l.id))
                .map(|l| map_authoring::NamedChoice {
                    id: l.id.clone(),
                    name: l.name.clone(),
                })
                .collect(),
            maps: c
                .maps
                .iter()
                .filter(|m| !c.is_archived("map", &m.id))
                .map(|m| map_authoring::NamedChoice {
                    id: m.id.clone(),
                    name: m.name.clone(),
                })
                .collect(),
        }
    }
    pub fn map_tools_lens(&mut self) -> &mut MapDisplayTools {
        self.cancel_display_pointer();
        self.editor_generation = self.editor_generation.wrapping_add(1);
        if let Some(map) = self.model.active_map.as_mut() {
            map.canvas.cancel();
        }
        &mut self.map_tools
    }
    pub fn toggle_map_tools(&mut self) {
        if self.marker_view_data().is_some()
            || self.compound_view_data().is_some()
            || self.decoration_directory().is_some()
        {
            return;
        }
        if self.blocked() {
            return;
        }
        if self.map_label_dirty() || self.map_editor.is_dirty() || self.map_tools.is_dirty() {
            self.model.status =
                "Confirm or discard the current map draft before changing tools.".into();
            return;
        }
        self.cancel_display_pointer();
        self.map_tools.discard();
        self.show_map_tools = !self.show_map_tools;
        if self.show_map_tools {
            self.show_map_authoring = false;
            self.map_editor.cancel_placement();
        }
        if let Some(map) = self.active_map.as_mut() {
            map.canvas.cancel();
        }
    }
    pub fn toggle_gm_fog_overlay(&mut self) {
        if !self.blocked() {
            self.show_gm_fog = !self.show_gm_fog;
        }
    }
    pub fn discard_map_tools(&mut self) {
        if self.blocked() {
            return;
        }
        self.cancel_display_pointer();
        self.map_tools.discard();
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "Display-tool draft discarded; accepted map and player visibility unchanged.".into();
    }
    pub fn confirm_map_tools(&mut self) {
        if self.blocked() || !self.map_tools.is_dirty() {
            return;
        }
        self.cancel_display_pointer();
        self.apply_external_draft();
    }
    pub fn read_map_ruler(&mut self) {
        if self.blocked() || self.map_tools.tool() != DisplayTool::Ruler {
            return;
        }
        match self.map_tools.measure_request() {
            Ok(request) => {
                if let Err(error) =
                    self.submit_inner(Box::new(move |m| m.query_map_ruler(request)), false, false)
                {
                    self.model.status = error;
                }
            }
            Err(error) => self.model.status = error,
        }
    }
    fn cancel_display_pointer(&mut self) {
        if let Some(pointer) = self.display_pointer.take()
            && let DisplayPointerKind::Fog(ticket) = pointer.kind
        {
            let _ = self.map_tools.finish_stroke(&ticket, &pointer.scope, true);
        }
    }
    fn display_scope_is_current(&self, scope: &DisplayScope) -> bool {
        self.map_tools.identity().is_some_and(|id| {
            self.model
                .campaign
                .as_ref()
                .is_some_and(|c| c.id == id.campaign_id && !c.is_archived("map", &id.map_id))
                && self.revision == id.revision
                && self.active_map.as_ref().is_some_and(|map| {
                    map.record.id == id.map_id
                        && map.canvas.scene().revision() == id.revision
                        && scope.matches(id, map.canvas.viewport(), map.canvas.camera())
                })
        })
    }
    fn display_gesture(
        &mut self,
        scope: Option<&DisplayScope>,
        gesture_id: u64,
        phase: DisplayPhase,
        point: Point,
        cancelled: bool,
    ) {
        if phase != DisplayPhase::Down
            && self
                .display_pointer
                .as_ref()
                .is_none_or(|p| p.gesture_id != gesture_id)
        {
            return;
        }
        if self.blocked() || !self.show_map_tools || self.map_editor.is_dirty() {
            if self
                .display_pointer
                .as_ref()
                .is_some_and(|p| p.gesture_id == gesture_id)
            {
                self.cancel_display_pointer();
            }
            return;
        }
        let Some(scope) = scope.filter(|s| self.display_scope_is_current(s)) else {
            if self.display_pointer.as_ref().is_some_and(|p| {
                p.gesture_id == gesture_id || !self.display_scope_is_current(&p.scope)
            }) {
                self.cancel_display_pointer();
                self.model.status = "Map view changed; local display gesture canceled.".into();
            }
            return;
        };
        if cancelled {
            self.cancel_display_pointer();
            self.model.status = "Display gesture canceled; no map change.".into();
            return;
        }
        if phase == DisplayPhase::Down {
            if gesture_id <= self.last_display_gesture_id {
                return;
            }
            self.last_display_gesture_id = gesture_id;
            self.cancel_display_pointer();
            let kind = match self.map_tools.tool() {
                DisplayTool::Calibrate | DisplayTool::Ruler => DisplayPointerKind::Click {
                    start: point,
                    moved: false,
                },
                DisplayTool::FogReveal | DisplayTool::FogConceal => {
                    match self.map_tools.begin_stroke(scope, point, 0.035) {
                        Ok(ticket) => DisplayPointerKind::Fog(ticket),
                        Err(error) => {
                            self.model.status = error;
                            return;
                        }
                    }
                }
                _ => return,
            };
            self.display_pointer = Some(DisplayPointer {
                gesture_id,
                scope: scope.clone(),
                kind,
            });
            self.editor_generation = self.editor_generation.wrapping_add(1);
            return;
        }
        let Some(mut pointer) = self.display_pointer.take() else {
            return;
        };
        if !self.display_scope_is_current(&pointer.scope) {
            if let DisplayPointerKind::Fog(ticket) = pointer.kind {
                let _ = self.map_tools.finish_stroke(&ticket, scope, true);
            }
            self.model.status = "Map view changed; local display gesture canceled.".into();
            return;
        }
        match &mut pointer.kind {
            DisplayPointerKind::Click { start, moved } => {
                *moved |= (point.x - start.x).hypot(point.y - start.y) >= 4.;
                if phase == DisplayPhase::Up && !*moved {
                    match self.map_tools.click(&pointer.scope, point) {
                        Ok(()) => {
                            self.model.status = "Artwork reference point selected locally.".into()
                        }
                        Err(error) => self.model.status = error,
                    }
                }
            }
            DisplayPointerKind::Fog(ticket) => {
                if let Err(error) = self.map_tools.sample_stroke(ticket, scope, point) {
                    let _ = self.map_tools.finish_stroke(ticket, scope, true);
                    self.model.status = error;
                    return;
                }
                if phase == DisplayPhase::Up {
                    match self.map_tools.finish_stroke(ticket, scope, false) {
                        Ok(()) => {
                            self.model.status = format!(
                                "{} fog rectangles staged locally; Confirm or Cancel explicitly.",
                                self.map_tools.stroke_preview().len()
                            )
                        }
                        Err(error) => self.model.status = error,
                    }
                }
            }
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        if phase != DisplayPhase::Up {
            self.display_pointer = Some(pointer);
        }
    }

    pub fn map_editor_lens(&mut self) -> &mut MapEditor {
        if let Some(map) = self.model.active_map.as_mut() {
            map.canvas.cancel();
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        &mut self.map_editor
    }
    pub fn map_image_path_lens(&mut self, epoch: u64) -> &mut TextEdit {
        if self
            .map_create
            .guard()
            .is_some_and(|g| g.draft_epoch == epoch)
        {
            self.editor_generation = self.editor_generation.wrapping_add(1);
            &mut self.map_image_path
        } else {
            &mut self.stale_image_path
        }
    }
    pub fn map_create_lens(&mut self) -> &mut MapCreateEditor {
        self.editor_generation = self.editor_generation.wrapping_add(1);
        &mut self.map_create
    }
    pub fn begin_map_creation(&mut self) {
        if self.blocked() || self.draft_dirty() || !self.model.maps_focused() {
            return;
        }
        let Some(cid) = self.campaign.as_ref().map(|c| c.id.clone()) else {
            return;
        };
        match self.map_create.begin(&cid, self.revision) {
            Ok(()) => {
                self.editor_generation = self.editor_generation.wrapping_add(1);
                self.map_image_path = TextEdit::new("");
                self.prepared_map_path = None;
                self.model.status =
                    "New map draft; Browse and Prepare artwork, then Create explicitly.".into();
            }
            Err(e) => self.model.status = e,
        }
    }
    pub fn discard_map_creation(&mut self) {
        if self.blocked() {
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.map_create.discard();
        self.map_image_path = TextEdit::new("");
        self.pending_map_prepare = None;
        self.prepared_map_path = None;
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status = "Map creation draft discarded; no record or asset was created.".into();
    }
    pub fn prepare_map_image(&mut self) {
        if self.blocked() || !self.image_job_available() || !self.model.maps_focused() {
            return;
        }
        let raw = self.map_image_path.text.clone();
        if self.map_image_path.is_composing() {
            self.model.status = "Finish image path input composition before Prepare.".into();
            return;
        }
        if raw.trim().is_empty() {
            self.model.status = "Choose an image file path first.".into();
            return;
        }
        let ticket = match self.map_create.begin_prepare() {
            Ok(t) => t,
            Err(e) => {
                self.model.status = e;
                return;
            }
        };
        self.pending_map_prepare = Some((ticket, raw));
        self.prepared_map_path = None;
        self.begin_image_job();
    }
    pub fn confirm_map_creation(&mut self) {
        if self.blocked() || !self.model.maps_focused() {
            return;
        }
        if self.prepared_map_path.as_deref() != Some(self.map_image_path.text.as_str()) {
            self.model.status = "Prepare the currently selected image before Create.".into();
            return;
        }
        let Some(c) = self.campaign.as_ref() else {
            return;
        };
        match self
            .map_create
            .candidate(&c.id, self.revision, &self.map_catalog())
        {
            Ok(s) => self.report(move |m| m.create_map_from_draft(s)),
            Err(e) => self.model.status = e,
        }
    }
    pub fn cancel_map_placement(&mut self) {
        if self.blocked() {
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.map_editor.cancel_placement();
        if let Some(map) = self.active_map.as_mut() {
            map.canvas.cancel();
        }
        self.model.status = "Placement canceled; accepted map unchanged.".into();
    }
    pub fn toggle_map_authoring(&mut self) {
        if self.marker_view_data().is_some()
            || self.compound_view_data().is_some()
            || self.decoration_directory().is_some()
        {
            return;
        }
        if self.map_tools.is_dirty() {
            self.model.status = "Confirm or discard display tools first.".into();
            return;
        }
        if self.blocked() {
            return;
        }
        if self.map_label_dirty() {
            self.model.status = "Apply or discard the public marker label first.".into();
            return;
        }
        if self.show_map_authoring && self.map_editor.is_dirty() {
            self.model.status =
                "Confirm or discard map authoring before leaving the editor.".into();
            return;
        }
        self.cancel_display_pointer();
        self.map_tools.discard();
        self.show_map_tools = false;
        self.show_map_authoring = !self.show_map_authoring;
        if !self.show_map_authoring {
            self.map_editor.cancel_placement();
        }
        if let Some(map) = self.active_map.as_mut() {
            map.canvas.cancel();
        }
    }
    pub(crate) fn camera_scope(&self) -> Option<CameraScope> {
        self.model.map_camera_scope(self.generation)
    }
    /// Only this focused canvas remains interactive during its own compact
    /// checkpoint; every authoring/host/other pane control is still blocked.
    pub(crate) fn camera_only_input(&self) -> bool {
        self.camera_pending
            .as_ref()
            .is_some_and(|a| self.camera_scope().as_ref() == Some(&a.accepted.scope))
            && !self.starting
            && !self.failed
            && !self.stop_requested
            && !self.dialog_pending()
            && self.reconcile_required.is_none()
            && self.editor_conflict.is_none()
            && self.recovery_draft.is_none()
    }
    fn camera_input_allowed(&self) -> bool {
        !self.model.map_label_dirty()
            && (!self.blocked()
                || self.camera_only_input()
                || (self.heartbeat_pending.is_some() && !self.workspace_input_blocked()))
    }
    pub(crate) fn camera_canvas_lens(&mut self, scope: &CameraScope) -> &mut MapCanvas {
        if self.camera_input_allowed() && self.camera_scope().as_ref() == Some(scope) {
            return &mut self
                .model
                .active_map
                .as_mut()
                .expect("accepted map scope")
                .canvas;
        }
        &mut self.stale_canvas
    }
    pub(crate) fn camera_canvas_event(&mut self, scope: &CameraScope, event: CanvasEvent) {
        if let CanvasEvent::CameraChanged(camera) = event
            && self.camera_input_allowed()
            && self.camera_scope().as_ref() == Some(scope)
        {
            self.cancel_display_pointer();
            if let Err(error) = self.record_camera(scope, camera, Instant::now()) {
                self.model.status = error;
            }
        }
    }
    fn record_camera(
        &mut self,
        scope: &CameraScope,
        camera: Camera,
        now: Instant,
    ) -> Result<(), String> {
        if self.camera_scope().as_ref() != Some(scope) {
            return Err("Stale camera mount.".into());
        }
        self.sync_camera_queue()?;
        let queue = self
            .camera_queue
            .as_mut()
            .ok_or("No accepted camera queue.")?;
        queue.record(scope, camera, now)?;
        if let Some(map) = self.model.active_map.as_mut() {
            map.canvas.set_camera(camera);
        }
        self.model.pending_camera = queue.pending_camera().map(|camera| PendingCamera {
            scope: scope.clone(),
            camera,
        });
        if let Some(wake) = &self.waker {
            wake();
        }
        Ok(())
    }
    /// Ordinary worker adoption may have preflushed the mirrored latest
    /// camera or changed scope. Never carry intent across a mount/revision.
    fn sync_camera_queue(&mut self) -> Result<(), String> {
        let Some(scope) = self.camera_scope() else {
            self.camera_queue = None;
            self.model.pending_camera = None;
            return Ok(());
        };
        let status = self
            .model
            .workspace
            .as_ref()
            .ok_or("No accepted camera workspace.")?;
        let accepted = CameraAccepted::from_status(scope.clone(), status)?;
        if let Some(queue) = self
            .camera_queue
            .as_mut()
            .filter(|q| q.accepted().scope == scope)
        {
            if queue.in_flight() {
                return Ok(());
            }
            if queue.needs_reconcile() && !self.reconciling {
                return Err("Camera checkpoint needs explicit reconciliation.".into());
            }
            if queue.pending_camera().is_some() && self.model.pending_camera.is_none() {
                // Ordinary exact preflush succeeded, or known rejection
                // rolled the worker canvas back. Validate changed position
                // before permitting a fresh checkpoint.
                if accepted != *queue.accepted() {
                    return Err("Ordinary result lacks the exact camera preflush receipt.".into());
                }
                *queue = CameraQueue::new(accepted.clone());
            } else if accepted != *queue.accepted() || queue.needs_reconcile() {
                if queue.pending_camera().is_some() {
                    return Err("Workspace changed with an unacknowledged camera desire.".into());
                }
                queue.rebase_clean(accepted.clone())?;
            }
        } else {
            // An independent copy may retain same IDs: mount includes path,
            // host generation and unique renderer epoch, not only map ID.
            self.camera_queue = Some(CameraQueue::new(accepted.clone()));
            self.model.pending_camera = None;
            if let Some(map) = self.model.active_map.as_mut() {
                map.canvas.cancel_pan();
                map.canvas.set_camera(accepted.camera());
            }
        }
        Ok(())
    }
    pub fn map_canvas_lens(
        &mut self,
        identity: &map_authoring::EditIdentity,
        tab: Id,
        layout: Id,
        decoration_scope: Option<&decorations::Scope>,
        decoration_guard: Option<&decorations::CanvasGuard>,
    ) -> &mut MapCanvas {
        if !self.blocked()
            && self.shell_mode == shell::Mode::Gm
            && self
                .decoration_directory()
                .map(decorations::AcceptedMap::scope)
                == decoration_scope
            && self
                .decoration_view_data()
                .and_then(decorations::Draft::canvas_guard)
                == decoration_guard
            && !self.model.map_label_dirty()
            && self.map_editor.identity() == Some(identity)
            && self.model.revision == identity.expected_revision
            && self.model.campaign.as_ref().is_some_and(|c| {
                c.id == identity.campaign_id && !c.is_archived("map", &identity.map_id)
            })
            && let Some(map) = self.model.active_map.as_mut()
            && map.tab_id == tab
            && map.layout_id == layout
            && map.record.id == identity.map_id
        {
            return &mut map.canvas;
        }
        &mut self.stale_canvas
    }
    pub fn map_canvas_event(
        &mut self,
        identity: &map_authoring::EditIdentity,
        tab: Id,
        layout: Id,
        scope: Option<&CanvasScope>,
        display_scope: Option<&DisplayScope>,
        event: CanvasEvent,
    ) {
        if self.blocked()
            || self.map_editor.identity() != Some(identity)
            || self.campaign.as_ref().map(|c| c.id.as_str()) != Some(identity.campaign_id.as_str())
            || self.revision != identity.expected_revision
        {
            return;
        }
        let Some(map) = self
            .active_map
            .as_ref()
            .filter(|m| m.tab_id == tab && m.layout_id == layout && m.record.id == identity.map_id)
        else {
            return;
        };
        match event {
            CanvasEvent::DisplayGesture {
                gesture_id,
                phase,
                point,
                cancelled,
            } => {
                self.display_gesture(display_scope, gesture_id, phase, point, cancelled);
            }
            CanvasEvent::CameraChanged(camera) => {
                self.cancel_display_pointer();
                if let Some(scope) = self.camera_scope()
                    && let Err(error) = self.record_camera(&scope, camera, Instant::now())
                {
                    self.model.status = error;
                }
            }
            CanvasEvent::PlacementClicked(point) => {
                if self.map_label_dirty() {
                    self.model.status = "Apply or discard the public marker label first.".into();
                    return;
                }
                let Some(scope) = scope.filter(|s| {
                    s.matches_identity(identity)
                        && s.matches_view(map.canvas.viewport(), map.canvas.camera())
                }) else {
                    self.model.status = "Map view changed; retry placement.".into();
                    return;
                };
                let catalog = self.map_catalog();
                match self.map_editor.stage_click(scope, point, &catalog) {
                    Ok(()) => {
                        self.editor_generation = self.editor_generation.wrapping_add(1);
                        self.show_map_authoring = true;
                        self.model.status =
                            "Placement ghost only. Confirm or Cancel explicitly.".into();
                    }
                    Err(e) => self.model.status = e,
                }
            }
            CanvasEvent::AnchorMoveRequested(movement) => {
                if self.show_map_tools || self.map_tools.is_dirty() {
                    self.model.status = "Close display tools before moving map markers.".into();
                    return;
                }
                if self.map_label_dirty() {
                    self.model.status = "Apply or discard public marker label first.".into();
                    return;
                }
                let Some(scope) = scope.filter(|s| {
                    s.matches_identity(identity)
                        && s.matches_view(map.canvas.viewport(), map.canvas.camera())
                }) else {
                    self.model.status = "Map view changed; retry movement.".into();
                    return;
                };
                match self.map_editor.stage_move(scope, movement) {
                    Ok(()) => {
                        if let Some(map) = self.model.active_map.as_mut() {
                            map.refresh_label();
                        }
                        self.editor_generation = self.editor_generation.wrapping_add(1);
                        self.show_map_authoring = true;
                        self.model.status =
                            "Placement ghost only. Confirm or Cancel explicitly.".into();
                    }
                    Err(e) => self.model.status = e,
                }
            }
            CanvasEvent::SelectionChanged(ref key) => {
                if !self.map_editor.is_dirty() {
                    let id = key
                        .as_ref()
                        .filter(|key| key.kind == crate::map_canvas::AnchorKind::Pin)
                        .map(|key| key.id.as_str());
                    let _ = self.map_editor.select_pin(id);
                }
                self.map_event(event);
            }
            CanvasEvent::TokenPreviewRequested(_)
                if self.map_editor.is_dirty()
                    || self.show_map_tools
                    || self.map_tools.is_dirty()
                    || self.map_editor.mode() != PlacementMode::Select =>
            {
                if let Some(map) = self.active_map.as_mut() {
                    map.canvas.cancel();
                }
                self.model.status = "Confirm or discard map authoring before moving tokens.".into();
            }
            _ => self.map_event(event),
        }
    }
    pub fn step_map_history(&mut self, redo: bool) {
        if self.blocked() || self.draft_dirty() || self.map_label_dirty() {
            return;
        }
        self.report(move |m| m.map_authoring_history(redo));
    }
    pub fn open_map_link(
        &mut self,
        identity: map_authoring::EditIdentity,
        pin_id: String,
        kind: RecordKind,
        id: String,
    ) {
        if self.blocked() || self.draft_dirty() || self.map_label_dirty() {
            self.model.status = "Apply or discard local draft before following a map link.".into();
            return;
        }
        if self.map_editor.identity() != Some(&identity)
            || self.model.revision != identity.expected_revision
            || !self.map_editor.selected_pin().is_some_and(|pin| {
                pin.id == pin_id
                    && match kind {
                        RecordKind::Location => pin.location_id == id,
                        RecordKind::Map => pin.destination_map_id.as_deref() == Some(id.as_str()),
                        _ => false,
                    }
            })
        {
            self.model.status =
                "The accepted map link changed; select the current pin again.".into();
            return;
        }
        let Some(c) = self.campaign.as_ref() else {
            return;
        };
        if c.id != identity.campaign_id || c.is_archived("map", &identity.map_id) {
            self.model.status = "The map link belongs to a different or archived source.".into();
            return;
        }
        let available = match kind {
            RecordKind::Map => c.maps.iter().any(|m| m.id == id) && !c.is_archived("map", &id),
            RecordKind::Location => {
                c.locations.iter().any(|l| l.id == id) && !c.is_archived("location", &id)
            }
            _ => false,
        };
        if !available {
            self.model.status = "Linked record is unavailable or archived.".into();
            return;
        }
        self.report(move |m| {
            m.workspace_action(WorkspaceAction::Open {
                destination: Destination::Record {
                    record_kind: kind,
                    record_id: id,
                },
                pane_id: None,
            })
        });
    }

    fn candidate_editor(&self) -> Result<Option<EditorSubmission>, String> {
        self.candidate_editor_for_confirmation(false)
    }
    fn candidate_editor_for_confirmation(
        &self,
        confirm_inventory_save: bool,
    ) -> Result<Option<EditorSubmission>, String> {
        if self.inventory_editor.detached_dirty() || self.stale_inventory.detached_dirty() {
            return Err("Review or discard detached inventory input before applying.".into());
        }
        if self.dossier.detached_dirty() || self.stale_dossier.detached_dirty() {
            return Err("Review or discard detached dossier input before applying.".into());
        }
        if self.model.description.is_composing() {
            return Err("Finish NPC player-description composition before applying.".into());
        }
        if self.decoration_dirty() {
            return Err(
                "Confirm or cancel the private decorative outline before Save or switching.".into(),
            );
        }
        if self.compound_dirty() {
            return Err("Confirm or discard the compound new location and pin draft explicitly before Save or switching.".into());
        }
        if self.creature_dirty() || self.marker_dirty() {
            return Err("Confirm or discard the fictional creature/marker draft explicitly before Save or switching.".into());
        }
        if self.detached_notes().next().is_some() {
            return Err(
                "Copy or discard detached private note input before Apply, Save, or navigation."
                    .into(),
            );
        }
        if self.detached_beat_titles().next().is_some() {
            return Err(
                "Copy or discard detached private beat title before Apply, Save or switching."
                    .into(),
            );
        }
        if self.artwork_dirty() {
            return Err(
                "Apply or discard artwork explicitly before Save, Apply or switching.".into(),
            );
        }
        if self.relationship_dirty() {
            return Err("Apply or discard private relationship links explicitly before Save, Apply or switching.".into());
        }
        if self.faction_dirty() {
            return Err("Apply or cancel canonical faction draft explicitly before Save, Apply or switching.".into());
        }
        if self.public_card_dirty() {
            return Err("Apply or discard the separate public card draft explicitly before Save, Apply or switching.".into());
        }
        if self.session_places_dirty() {
            return Err("Confirm or cancel the session place draft explicitly before Save, Apply or switching.".into());
        }
        if self.session_editor.capture_dirty() {
            return Err(
                "Capture or discard the private note explicitly before Save, Apply, or switching."
                    .into(),
            );
        }
        if self.scene_editor.is_dirty() {
            return Err("Apply or discard the Scene cue draft explicitly.".into());
        }
        if self.map_create.is_dirty() {
            return Err(
                "Create or discard the new map draft explicitly before saving/switching.".into(),
            );
        }
        if self.npc_reference_detached_dirty() {
            return Err("Copy or discard detached private reference input before Apply, Save, or navigation.".into());
        }
        let npc_dirty = self.model.npc_draft_dirty()
            || self.npc_notes.is_dirty()
            || self.npc_reference_dirty()
            || !self.npc_artwork_slots.is_empty();
        let kinds = [
            npc_dirty,
            self.dossier.is_dirty(),
            self.inventory_editor.is_dirty(),
            self.session_editor.is_dirty(),
            self.thread_editor.is_dirty(),
            self.item_editor.is_dirty(),
            self.map_editor.is_dirty(),
            self.map_tools.is_dirty(),
        ];
        let count = kinds.into_iter().filter(|dirty| *dirty).count();
        if count == 0 {
            return Ok(None);
        }
        if count != 1 {
            return Err("Multiple record drafts unexpectedly active.".into());
        }
        let campaign_id = &self.campaign.as_ref().ok_or("No campaign open.")?.id;
        if npc_dirty {
            let accepted = self
                .loaded_editor
                .as_ref()
                .filter(|r| {
                    r.campaign_id == *campaign_id
                        && r.revision == self.revision
                        && matches!(r.target, EditorTarget::Npc { .. })
                })
                .ok_or("NPC draft no longer matches the accepted record/revision.")?;
            let original: NpcRecord =
                serde_json::from_value(accepted.record.clone()).map_err(|e| e.to_string())?;
            if self.selected.as_ref().map(|r| r.id.as_str()) != Some(original.id.as_str())
                || self.npc_notes.document().as_value() != &original.notes
            {
                return Err("NPC draft identity changed; reconcile before applying.".into());
            }
            let notes = self
                .npc_notes
                .candidate()
                .map_err(|e| e.to_string())?
                .into_value();
            // Optional private reference can be unavailable on over-budget
            // accepted values; ordinary notes/description preserve it exactly.
            let owner_scope = self
                .npc_reference_scope()
                .ok_or("NPC owner mount changed; reconcile before applying.")?;
            if self.npc_edit_scope.as_ref() != Some(&owner_scope) {
                return Err("NPC edit scope is stale; review or discard retained input.".into());
            }
            let reference_scope = self.npc_reference.as_ref().map(|_| owner_scope.clone());
            let presentation = self.combined_npc_presentation(
                &original,
                &self.description.text,
                reference_scope.as_ref(),
            )?;
            return Ok(Some(EditorSubmission::Npc(NpcSubmission {
                campaign_id: campaign_id.clone(),
                expected_revision: self.revision,
                name: self
                    .npc_name_draft
                    .as_ref()
                    .ok_or("NPC identity draft unavailable.")?
                    .candidate(&owner_scope, &original.name)?,
                name_input: self
                    .npc_name_draft
                    .as_ref()
                    .ok_or("NPC identity draft unavailable.")?
                    .input_text()
                    .to_owned(),
                original,
                description: self.description.text.clone(),
                notes,
                presentation,
                owner_scope,
                reference_scope,
                epoch: self.npc_epoch,
            })));
        }
        if self.map_tools.is_dirty() {
            Ok(Some(EditorSubmission::MapDisplay(Box::new(
                self.map_tools.candidate(campaign_id, self.revision)?,
            ))))
        } else if self.map_editor.is_dirty() {
            Ok(Some(EditorSubmission::Map(Box::new(
                self.map_editor
                    .candidate(campaign_id, self.revision, &self.map_catalog())?,
            ))))
        } else if self.dossier.is_dirty() {
            let scope = self
                .dossier_page_scope()
                .filter(|scope| self.dossier_edit_scope.as_ref() == Some(scope))
                .ok_or("Dossier edit owner changed; reconcile or discard.")?;
            let mut candidate = self.dossier.candidate(campaign_id, self.revision)?;
            candidate.scope = Some(scope);
            Ok(Some(EditorSubmission::Dossier(candidate)))
        } else if self.inventory_editor.is_dirty() {
            let scope = self
                .inventory_owner_scope(confirm_inventory_save)
                .filter(|scope| self.inventory_edit_scope.as_ref() == Some(scope))
                .ok_or("Inventory edit owner changed; reconcile or discard.")?;
            let mut candidate = self
                .inventory_editor
                .candidate(campaign_id, self.revision)?;
            candidate.scope = Some(scope);
            Ok(Some(EditorSubmission::Inventory(candidate)))
        } else if self.session_editor.is_dirty() {
            if self.session_editor.beat_scope().is_some_and(|scope| {
                scope.host_generation != self.generation
                    || scope.package_path != self.model.active_path
                    || scope.revision != self.model.revision
                    || self.model.workspace.as_ref().and_then(|w| {
                        w.focused_tab()
                            .map(|t| (w.state.active_layout, w.state.working.focused_pane, t.id))
                    }) != Some(scope.mount)
            }) {
                return Err("The exact beat owner changed; copy or discard the retained draft before applying.".into());
            }
            Ok(Some(EditorSubmission::Session(
                self.session_editor.candidate(campaign_id, self.revision)?,
            )))
        } else if self.item_editor.is_dirty() {
            Ok(Some(EditorSubmission::Item(
                self.item_editor.candidate(campaign_id, self.revision)?,
            )))
        } else {
            Ok(Some(EditorSubmission::Thread(
                self.thread_editor.candidate(campaign_id, self.revision)?,
            )))
        }
    }
    pub fn apply_external_draft(&mut self) {
        if self.editor_conflict.is_some() {
            self.model.status = "Retained draft cannot be applied without reconciliation.".into();
            return;
        }
        if self.blocked() {
            return;
        }
        match self.candidate_editor() {
            Ok(Some(submission)) => self.report(move |model| model.apply_editor(submission)),
            Ok(None) => {}
            Err(error) => self.model.status = error,
        }
    }
    pub fn save_with_draft(&mut self) {
        if self.dossier.is_dirty() || !self.npc_artwork_slots.is_empty() {
            self.model.status = "Apply or cancel the whole dossier draft before Save.".into();
            return;
        }
        if self.scene_editor.is_dirty() {
            self.model.status = "Apply or discard the Scene cue draft before Save.".into();
            return;
        }
        if self.map_tools.is_dirty() {
            self.model.status =
                "Confirm or cancel the display-tool draft explicitly before Save.".into();
            return;
        }
        if self.map_editor.ghost().is_some() {
            self.model.status =
                "Confirm or cancel the map placement ghost explicitly before Save.".into();
            return;
        }
        if self.blocked() {
            return;
        }
        if let Err(error) = self.model.validate_save_target() {
            self.model.status = error;
            return;
        }
        match self.candidate_editor() {
            Ok(submission) => self.report(move |model| {
                model.check_save_destination()?;
                if let Some(submission) = submission {
                    model.apply_editor(submission)?;
                }
                model.save()
            }),
            Err(error) => self.model.status = error,
        }
    }
    fn discard_all_editors(&mut self) {
        self.decoration_draft = None;
        self.decoration_pending = None;
        self.decoration_preview_pending = None;
        self.model.decorations_loaded = None;
        self.stale_decoration = std::array::from_fn(|_| TextEdit::new(""));
        self.compound_draft = None;
        self.compound_pending = None;
        self.compound_mount = None;
        self.model.compound_loaded = None;
        self.stale_compound_name = TextEdit::new("");
        self.stale_compound_label = TextEdit::new("");
        self.marker_draft = None;
        self.marker_source = None;
        self.marker_mount = None;
        self.marker_pending = None;
        self.model.marker_loaded = None;
        self.creature_composer = None;
        self.creature_mount = None;
        self.creature_pending = None;
        self.model.creature_loaded = None;
        self.stale_creature_input = TextEdit::new("");
        self.artwork_editor = artwork::Editor::default();
        self.artwork_picker = None;
        self.pending_artwork_prepare = None;
        self.stale_artwork_editor = artwork::Editor::default();
        if let Some(record) = &self.model.selected {
            self.model.description = TextEdit::new(record.public_description());
        }
        self.npc_notes.discard();
        self.clear_npc_reference();
        self.stale_npc_reference_input =
            TextEdit::new("").with_input_budget(rune::InputBudget::chars(16 * 1024));
        self.stale_npc_name = TextEdit::new("").with_input_budget(rune::InputBudget::chars(4096));
        self.stale_npc_notes.discard_detached();
        self.npc_notes.replace_document(blank_note_document());
        self.npc_epoch = self.npc_epoch.wrapping_add(1);
        self.dossier.discard();
        self.stale_dossier.discard();
        self.dossier_edit_scope = None;
        self.dossier_artwork_subeditor = None;
        self.inventory_editor.discard();
        self.stale_inventory.discard();
        self.inventory_edit_scope = None;
        self.session_editor.discard();
        self.stale_session_editor.discard_detached_notes();
        self.stale_thread_editor.discard_detached_notes();
        self.session_places = None;
        self.session_places_catalog = None;
        self.places_pending = None;
        self.show_session_places = false;
        self.relationship_draft = None;
        self.relationship_index = None;
        self.show_relationships = false;
        self.relationship_pending = None;
        self.stale_relationship = RelationshipDraft::scratch();
        self.faction_panel = None;
        self.faction_panel_catalog = None;
        self.show_faction_panel = false;
        self.faction_pending = None;
        self.stale_faction_input = TextEdit::new("");
        self.public_card_editor = None;
        self.show_public_card = false;
        self.card_pending = None;
        self.stale_card_input = TextEdit::new("");
        self.scene_editor.discard();
        self.pending_scene_prepare = None;
        self.thread_editor.discard();
        self.item_editor.discard();
        self.cancel_display_pointer();
        self.map_tools.discard();
        let _ = self.map_tools.clear();
        self.show_map_tools = false;
        self.show_gm_fog = false;
        self.map_editor.discard();
        let _ = self.map_editor.clear();
        self.map_create.discard();
        self.map_image_path = TextEdit::new("");
        self.pending_map_prepare = None;
        self.prepared_map_path = None;
        self.show_map_authoring = false;
        let _ = self.dossier.clear();
        let _ = self.inventory_editor.clear();
        let _ = self.session_editor.clear();
        let _ = self.thread_editor.clear();
        let _ = self.item_editor.clear();
        self.loaded_editor = None;
        self.recovery_draft = None;
    }
    pub fn discard_external_draft(&mut self) {
        if self.busy() {
            return;
        }
        self.editor_generation = self.editor_generation.wrapping_add(1);
        self.discard_all_editors();
        self.editor_conflict = if self.retired_host_texts.is_empty() {
            None
        } else {
            Some("Retained previous host text requires explicit discard.".into())
        };
        self.model.external_draft_dirty = false;
        if let Err(error) = self.sync_editors(false) {
            self.model.status = error;
        } else {
            self.model.status = "Uncommitted record draft discarded.".into();
        }
    }
    fn accept_editor_ack(
        &mut self,
        ack: EditorAck,
        prior_description: &str,
        prior_path: Option<&PathBuf>,
        prior_inventory_mount: Option<(u32, u32, u32)>,
    ) -> Result<(), String> {
        if matches!(ack.submission, EditorSubmission::Session(_))
            && self.detached_beat_titles().next().is_some()
        {
            return Err("Session accepted but detached late private beat input requires explicit review, no retry.".into());
        }
        if !ack.submission.matches_ack(&ack.accepted) {
            return Err("Host acknowledged an unexpected record result. Retained draft needs reconciliation.".into());
        }
        let AcceptedEditor {
            campaign_id,
            revision,
            record,
            item_fields,
            ..
        } = ack.accepted.clone();
        match &ack.submission {
            EditorSubmission::MapDisplay(s) => {
                self.map_tools
                    .accept(s, &campaign_id, revision, record.clone())?;
                self.map_editor
                    .rebase_clean(&campaign_id, revision, record)?;
            }
            EditorSubmission::Map(s) => {
                self.map_editor.accept(
                    s,
                    &campaign_id,
                    revision,
                    record.clone(),
                    &self.map_catalog(),
                )?;
                self.map_tools
                    .rebase_clean(&campaign_id, revision, record)?;
            }
            EditorSubmission::Npc(s) => {
                let same = self.loaded_editor.as_ref().is_some_and(|old| {
                    old.campaign_id == s.campaign_id
                        && old.revision == s.expected_revision
                        && old.target
                            == EditorTarget::Npc {
                                id: s.original.id.clone(),
                            }
                });
                if !same
                    || self.npc_epoch != s.epoch
                    || s.owner_scope.host_generation != self.generation
                    || s.owner_scope.package_path.as_ref() != prior_path
                    || self.model.workspace.as_ref().and_then(|w| {
                        Some((
                            w.state.active_layout,
                            w.state.working.focused_pane,
                            w.focused_tab()?.id,
                        ))
                    }) != Some(s.owner_scope.mount)
                    || prior_description != s.description
                    || self
                        .npc_name_draft
                        .as_ref()
                        .ok_or("NPC identity draft unavailable.")?
                        .candidate(&s.owner_scope, &s.original.name)?
                        != s.name
                    || self
                        .npc_name_draft
                        .as_ref()
                        .ok_or("NPC identity draft unavailable.")?
                        .input_text()
                        != s.name_input
                    || self.artwork_dirty()
                    || self.combined_npc_presentation(
                        &s.original,
                        prior_description,
                        s.reference_scope.as_ref(),
                    )? != s.presentation
                    || self
                        .npc_notes
                        .candidate()
                        .map_err(|e| e.to_string())?
                        .as_value()
                        != &s.notes
                {
                    return Err("NPC response no longer matches the local combined draft.".into());
                }
                self.npc_notes.replace_document(
                    RichNoteDocument::from_value(record["notes"].clone())
                        .map_err(|e| e.to_string())?,
                );
                self.npc_epoch = self.npc_epoch.wrapping_add(1);
                self.mount_npc_reference(&ack.accepted, true);
            }
            EditorSubmission::Session(s) => {
                self.session_editor
                    .accept(s, &campaign_id, revision, record)?
            }
            EditorSubmission::Capture(s) => {
                self.session_editor
                    .accept_capture(s, &campaign_id, revision, record)?
            }
            EditorSubmission::Places(s) => {
                if self.places_pending.as_ref() != Some(s.as_ref())
                    || self.other_session_place_draft_dirty()
                {
                    return Err("Session place acknowledgement arrived after local draft changed; reconcile without retry.".into());
                }
                let latest = self
                    .model
                    .editor_record
                    .clone()
                    .filter(|r| {
                        r.campaign_id == campaign_id
                            && r.revision == revision
                            && r.target == ack.accepted.target
                            && r.record == record
                    })
                    .ok_or("Session place applied but accepted inspection is unavailable.")?;
                let inspection = latest
                    .places_inspection
                    .clone()
                    .ok_or("Session place applied but exact inspection is unavailable.")?;
                let epoch = self.next_places_epoch()?;
                let accepted = AcceptedPlaces::new(
                    PlaceScope {
                        campaign_id: campaign_id.clone(),
                        session_id: s.scope().session_id.clone(),
                        revision,
                        epoch,
                    },
                    record.clone(),
                    inspection,
                )?;
                let next_catalog = Arc::new(self.model.session_place_catalog()?);
                let old_catalog = self
                    .session_places_catalog
                    .as_ref()
                    .ok_or("Missing submitted session place catalog.")?;
                self.session_places
                    .as_mut()
                    .ok_or("Missing submitted place draft.")?
                    .accept(old_catalog, s, accepted)?;
                self.session_editor
                    .rebase_clean(&campaign_id, revision, record)?;
                self.session_places_catalog = Some(next_catalog);
                self.loaded_editor = Some(latest);
                return Ok(());
            }
            EditorSubmission::Thread(s) => {
                self.thread_editor
                    .accept(s, &campaign_id, revision, record)?
            }
            EditorSubmission::Item(s) => self.item_editor.accept(
                s,
                &campaign_id,
                revision,
                record,
                item_fields.ok_or("Missing field definition acknowledgement")?,
            )?,
            EditorSubmission::Dossier(s) => {
                let scope = s
                    .scope
                    .as_ref()
                    .ok_or("Dossier acknowledgement lost page scope.")?;
                if self.artwork_dirty()
                    || self.stale_dossier.detached_dirty()
                    || self.dossier_edit_scope.as_ref() != Some(scope)
                    || scope.host_generation != self.generation
                    || scope.mode_generation != self.mode_generation
                    || scope.path.as_ref() != prior_path
                    || scope.editor_epoch != self.dossier.epoch().ok_or("No dossier epoch.")?
                    || self.model.workspace.as_ref().and_then(|w| {
                        Some((
                            w.state.active_layout,
                            w.state.working.focused_pane,
                            w.focused_tab()?.id,
                        ))
                    }) != Some(scope.mount)
                {
                    return Err("Dossier acknowledgement no longer matches local owner; reconcile retained inputs.".into());
                }
                self.dossier.accept(s, &campaign_id, revision, record)?;
                self.dossier_edit_scope = None;
            }
            EditorSubmission::Inventory(s) => {
                let scope = s
                    .scope
                    .as_ref()
                    .ok_or("Inventory acknowledgement lost page scope.")?;
                if self.stale_inventory.detached_dirty()
                    || self.loaded_editor.as_ref().is_none_or(|r| {
                        r.target != EditorTarget::Inventory
                            || r.campaign_id != s.campaign_id
                            || r.revision != s.expected_revision
                            || r.record != s.original
                    })
                    || self.inventory_edit_scope.as_ref() != Some(scope)
                    || scope.host_generation != self.generation
                    || scope.mode_generation != self.mode_generation
                    || scope.path.as_ref() != prior_path
                    || self.inventory_editor.epoch() != Some(scope.editor_epoch)
                    || prior_inventory_mount != Some(scope.mount)
                {
                    return Err("Inventory acknowledgement no longer matches the local owner; reconcile retained input.".into());
                }
                self.inventory_editor
                    .accept(s, &campaign_id, revision, record)?;
                self.inventory_edit_scope = None;
            }
        }
        self.loaded_editor = Some(ack.accepted);
        Ok(())
    }
    fn mount_session_beats(&mut self) {
        let Some(workspace) = self.model.workspace.as_ref() else {
            return;
        };
        let Some(tab) = workspace.focused_tab() else {
            return;
        };
        let Some(campaign) = self.model.campaign.as_ref() else {
            return;
        };
        let mount = (
            workspace.state.active_layout,
            workspace.state.working.focused_pane,
            tab.id,
        );
        let entries = campaign
            .threads
            .iter()
            .map(|t| crate::session_beats_view::ThreadOriginEntry {
                thread_id: t.id.clone(),
                origin_ref: t.origin_ref.clone(),
            })
            .collect();
        self.session_editor.mount_beats(
            self.generation,
            self.model.active_path.clone(),
            mount,
            entries,
        );
    }
    fn sync_editors(&mut self, discard_authorized: bool) -> Result<(), String> {
        let target = self.model.focused_editor_target();
        let accepted = self.model.editor_record.clone().filter(|record| {
            self.model
                .campaign
                .as_ref()
                .is_some_and(|c| c.id == record.campaign_id && !record.target.is_archived(c))
                && target.as_ref() == Some(&record.target)
                && record.revision == self.model.revision
        });
        if discard_authorized {
            self.discard_all_editors();
        }
        if self.draft_dirty() {
            if self.npc_name_draft.as_ref().is_some_and(|draft| {
                draft.dirty()
                    && accepted
                        .as_ref()
                        .and_then(|record| self.reference_scope_for_record(record))
                        .as_ref()
                        != Some(&draft.scope)
            }) {
                return Err("NPC identity owner changed while a draft was retained; copy or discard explicitly.".into());
            }
            if self.npc_reference_dirty()
                && let Some(draft) = self.npc_reference.as_ref()
                && accepted
                    .as_ref()
                    .and_then(|record| self.reference_scope_for_record(record))
                    .as_ref()
                    != Some(draft.scope())
            {
                return Err("Private reference host/package/owner changed while a draft was retained; copy or discard explicitly.".into());
            }
            if self.loaded_editor.as_ref() != accepted.as_ref() {
                return Err("Accepted record changed while a local draft was retained. Review or discard the draft before continuing.".into());
            }
            return Ok(());
        }
        if self.loaded_editor.as_ref() == accepted.as_ref() {
            if let Some(record) = accepted
                .as_ref()
                .filter(|r| matches!(r.target, EditorTarget::Npc { .. }))
                && (self.npc_reference.as_ref().is_some_and(|draft| {
                    self.reference_scope_for_record(record).as_ref() != Some(draft.scope())
                }) || self.npc_name_draft.as_ref().is_none_or(|draft| {
                    self.reference_scope_for_record(record).as_ref() != Some(&draft.scope)
                }))
            {
                self.mount_npc_reference(record, true);
            }
            if let Some(scope) = self.dossier_edit_scope.as_ref()
                && self
                    .loaded_editor
                    .as_ref()
                    .and_then(|r| self.dossier_scope_for_record(r))
                    .as_ref()
                    != Some(scope)
            {
                self.dossier_edit_scope = None;
                self.dossier.discard();
            }
            if let Some(scope) = self.inventory_edit_scope.as_ref()
                && self
                    .loaded_editor
                    .as_ref()
                    .and_then(|r| self.inventory_scope_for_record(r))
                    .as_ref()
                    != Some(scope)
            {
                self.inventory_edit_scope = None;
                self.inventory_editor.discard();
            }
            self.mount_session_beats();
            return Ok(());
        }
        self.inventory_edit_scope = None;
        self.dossier_edit_scope = None;
        self.dossier_artwork_subeditor = None;
        self.artwork_editor = artwork::Editor::default();
        let same = accepted.as_ref().is_some_and(|record| {
            self.loaded_editor.as_ref().is_some_and(|old| {
                old.campaign_id == record.campaign_id && old.target == record.target
            })
        });
        if !same {
            self.model.player_link_snapshot = None;
            self.player_link_page = 0;
        }
        if !matches!(
            accepted.as_ref().map(|r| &r.target),
            Some(EditorTarget::Scene { .. })
        ) {
            self.scene_editor.close_clean()?;
        }
        if !matches!(
            accepted.as_ref().map(|r| &r.target),
            Some(EditorTarget::Map { .. })
        ) {
            self.cancel_display_pointer();
            self.map_tools.clear()?;
            self.show_map_tools = false;
            self.show_gm_fog = false;
            self.map_editor.clear()?;
            self.show_map_authoring = false;
        }
        if !matches!(
            accepted.as_ref().map(|r| &r.target),
            Some(EditorTarget::Npc { .. })
        ) {
            self.npc_notes.replace_document(blank_note_document());
            self.clear_npc_reference();
            self.npc_epoch = self.npc_epoch.wrapping_add(1);
        }
        if !matches!(
            accepted.as_ref().map(|r| &r.target),
            Some(EditorTarget::Dossier { .. })
        ) {
            self.dossier.clear()?;
        }
        if !matches!(
            accepted.as_ref().map(|r| &r.target),
            Some(EditorTarget::Inventory)
        ) {
            self.inventory_editor.clear()?;
        }
        if !matches!(
            accepted.as_ref().map(|r| &r.target),
            Some(EditorTarget::Session { .. })
        ) {
            self.session_editor.clear()?;
            self.session_places = None;
            self.session_places_catalog = None;
            self.show_session_places = false;
        }
        if accepted
            .as_ref()
            .and_then(|r| card_target(&r.target))
            .is_none()
        {
            self.public_card_editor = None;
            self.show_public_card = false;
        }
        if !matches!(
            accepted.as_ref().map(|r| &r.target),
            Some(EditorTarget::Thread { .. })
        ) {
            self.thread_editor.clear()?;
        }
        if !matches!(
            accepted.as_ref().map(|r| &r.target),
            Some(EditorTarget::Item { .. })
        ) {
            self.item_editor.clear()?;
        }
        if let Some(record) = &accepted {
            let id = &record.campaign_id;
            let rev = record.revision;
            let raw = record.record.clone();
            match &record.target {
                EditorTarget::Scene { id: scene_id } => {
                    let verified = self
                        .model
                        .scene_verified
                        .clone()
                        .filter(|a| a.record().id == *scene_id)
                        .ok_or("Missing verified Scene record.")?;
                    self.scene_editor.close_clean()?;
                    self.scene_editor.begin(id, rev, Some(verified))?;
                }
                EditorTarget::Map { .. } => {
                    if same {
                        self.map_editor.rebase_clean(id, rev, raw.clone())?;
                        self.map_tools.rebase_clean(id, rev, raw)?;
                    } else {
                        self.map_editor.open(id, rev, raw.clone())?;
                        self.map_tools.open(id, rev, raw)?;
                        self.show_map_tools = false;
                        self.show_gm_fog = false;
                        self.show_map_authoring = false;
                    }
                }
                EditorTarget::Npc { .. } => {
                    self.npc_notes.replace_document(
                        RichNoteDocument::from_value(raw["notes"].clone())
                            .map_err(|e| e.to_string())?,
                    );
                    self.npc_epoch = self.npc_epoch.wrapping_add(1);
                    self.mount_npc_reference(record, same);
                }
                EditorTarget::Dossier { kind, .. } => {
                    if same {
                        self.dossier.rebase_clean(id, rev, raw)?;
                    } else {
                        self.dossier.open(id.clone(), rev, *kind, raw)?;
                    }
                }
                EditorTarget::Inventory => {
                    if same {
                        self.inventory_editor.rebase_clean(id, rev, raw)?;
                    } else {
                        self.inventory_editor.open(id.clone(), rev, raw)?;
                    }
                }
                EditorTarget::Session { id: session_id } => {
                    if same {
                        self.session_editor.rebase_clean(id, rev, raw.clone())?;
                    } else {
                        self.session_editor.open(id.clone(), rev, raw.clone())?;
                        self.show_session_places = false;
                        self.session_places = None;
                    }
                    self.mount_session_places(record, session_id, raw)?;
                }
                EditorTarget::Item { .. } => {
                    let fields = record
                        .item_fields
                        .clone()
                        .ok_or("Missing accepted item fields")?;
                    if same {
                        self.item_editor.rebase_clean(id, rev, raw, fields)?;
                    } else {
                        self.item_editor.open(id.clone(), rev, raw, fields)?;
                    }
                }
                EditorTarget::Thread { .. } => {
                    if same {
                        self.thread_editor.rebase_clean(id, rev, raw)?;
                    } else {
                        self.thread_editor.open(id.clone(), rev, raw)?;
                    }
                    if let Some(inspection) = record.origin_inspection.clone() {
                        self.thread_editor.install_origin_inspection(inspection)?;
                    }
                }
            }
        }
        if let Some(record) = &accepted
            && card_target(&record.target).is_some()
        {
            if !same {
                self.show_public_card = false;
            }
            self.mount_public_card(record)?;
        }
        if let Some(record) = &accepted
            && faction_target(&record.target).is_some()
        {
            if !same {
                self.show_faction_panel = false;
            }
            if let Err(error) = self.mount_faction_panel(record) {
                // A legacy/unsupported canonical relationship shape must
                // disable this optional editor, not make the unchanged
                // private dossier or ordinary notes unavailable.
                self.faction_panel = None;
                self.faction_panel_catalog = None;
                if self.show_faction_panel {
                    self.model.status = format!("Canonical faction editor unavailable: {error}");
                }
                self.show_faction_panel = false;
            }
        } else {
            self.faction_panel = None;
            self.faction_panel_catalog = None;
            self.show_faction_panel = false;
        }
        if let Some(record) = &accepted
            && relationship_target(&record.target).is_some()
        {
            if !same {
                self.show_relationships = false;
            }
            if let Err(e) = self.mount_relationship(record) {
                self.relationship_draft = None;
                self.relationship_index = None;
                if self.show_relationships {
                    self.status = format!("Relationship editor unavailable: {e}");
                }
                self.show_relationships = false;
            }
        } else {
            self.relationship_draft = None;
            self.relationship_index = None;
            self.show_relationships = false;
        }
        self.loaded_editor = accepted;
        self.mount_session_beats();
        Ok(())
    }
    pub fn editor_archived(&self, destination: &Destination) -> bool {
        self.campaign
            .as_ref()
            .zip(destination.record_target())
            .is_some_and(|(campaign, target)| campaign.is_archived(target.kind.wire(), &target.id))
    }
    pub fn editor_ready(&self, destination: &Destination) -> bool {
        self.loaded_editor.as_ref().is_some_and(|r| {
            self.campaign
                .as_ref()
                .is_some_and(|c| c.id == r.campaign_id && !r.target.is_archived(c))
                && EditorTarget::from_destination(destination).as_ref() == Some(&r.target)
                && match &r.target {
                    EditorTarget::Scene { id } => self.scene_editor.guard().is_some_and(|g| {
                        g.campaign_id == r.campaign_id
                            && g.expected_revision == self.revision
                            && g.scene_id.as_ref() == Some(id)
                    }),
                    EditorTarget::Map { id } => self.map_editor.identity().is_some_and(|i| {
                        i.campaign_id == r.campaign_id
                            && i.map_id == *id
                            && i.expected_revision == self.revision
                            && self.map_tools.identity().is_some_and(|d| {
                                d.campaign_id == r.campaign_id
                                    && d.map_id == *id
                                    && d.revision == self.revision
                            })
                            && self.active_map.as_ref().is_some_and(|map| {
                                map.record.id == *id
                                    && map.canvas.scene().revision() == self.revision
                                    && map.raw_record == r.record
                            })
                    }),
                    EditorTarget::Npc { id } => {
                        self.selected.as_ref().is_some_and(|npc| npc.id == *id)
                            && self.npc_notes.document().as_value() == &r.record["notes"]
                    }
                    EditorTarget::Session { id } => {
                        self.session_editor.identity()
                            == Some((r.campaign_id.as_str(), id.as_str()))
                    }
                    EditorTarget::Item { id } => {
                        self.item_editor.identity() == Some((r.campaign_id.as_str(), id.as_str()))
                    }
                    EditorTarget::Thread { id } => {
                        self.thread_editor.identity() == Some((r.campaign_id.as_str(), id.as_str()))
                    }
                    EditorTarget::Dossier { kind, id } => {
                        self.dossier.identity()
                            == Some((r.campaign_id.as_str(), *kind, id.as_str()))
                    }
                    EditorTarget::Inventory => {
                        self.inventory_editor.campaign_id() == Some(r.campaign_id.as_str())
                    }
                }
        })
    }
    pub fn blocked(&self) -> bool {
        self.busy()
            || self.dialog_pending()
            || self.failed
            || self.stop_requested
            || self.reconcile_required.is_some()
            || self.editor_conflict.is_some()
            || self.recovery_draft.is_some()
            || !self.retired_host_texts.is_empty()
    }
    /// Heartbeat is an elapsed-time-only checkpoint on the serial host worker.
    /// Keep local editors mounted and focused during this narrow operation;
    /// blocked() still gates every authoritative operation and sticky Stop.
    pub(crate) fn workspace_input_blocked(&self) -> bool {
        self.blocked()
            && (self.heartbeat_pending.is_none()
                && self.directory_checkpoint_pending.is_none()
                && !matches!(
                    self.note_media_pending,
                    Some(NoteMediaPending::Render(_) | NoteMediaPending::Artwork(_))
                )
                && self.image_job_request.is_none()
                && !self.comparison_read_only()
                || self.starting
                || self.dialog_pending()
                || self.failed
                || self.stop_requested
                || self.reconcile_required.is_some()
                || self.editor_conflict.is_some()
                || self.recovery_draft.is_some()
                || !self.retired_host_texts.is_empty())
    }
    pub fn dialog_pending(&self) -> bool {
        self.file_picker.busy() || self.recovery_view.picker_busy()
    }

    pub fn request_close_campaign(&mut self) {
        if self.blocked() {
            return;
        }
        if self.model.active() || self.player_window.is_some() {
            self.model.status = "Stop the presentation before closing the campaign.".into();
            return;
        }
        if self.model.pending.is_some() {
            self.model.status = "Resolve the pending campaign switch first.".into();
            return;
        }
        self.report(Model::request_close_campaign);
    }
    pub(crate) fn recovery_guard(&self, ignore_own_dialog: bool) -> RecoveryGuard {
        let g = self.guard();
        RecoveryGuard {
            host_generation: g.host_generation,
            campaign_id: g.campaign_id,
            campaign_revision: g.campaign_revision,
            workspace_revision: g.workspace_revision.unwrap_or(0),
            active_path: self.model.active_path.clone(),
            accepted_dirty: self.model.campaign_dirty,
            local_draft_dirty: self.draft_dirty() || self.recovery_draft.is_some(),
            draft_generation: g.draft_generation,
            presentation_revision: g.presentation_revision.unwrap_or(0),
            presentation_active: self.active() || self.player_window.is_some(),
            blocked: (self.busy() && !(ignore_own_dialog && self.heartbeat_pending.is_some()))
                || self.file_picker.busy()
                || (!ignore_own_dialog && self.recovery_view.picker_busy())
                || self.failed
                || self.stop_requested
                || self.reconcile_required.is_some()
                || self.editor_conflict.is_some()
                || self.recovery_draft.is_some()
                || self.model.pending.is_some()
                || (self.campaign.is_some()
                    && (self.presenter.is_none() || self.workspace.is_none())),
        }
    }
    pub(crate) fn recovery_input(
        &mut self,
        purpose: recovery_view::Purpose,
        epoch: u64,
        captured: &RecoveryGuard,
    ) -> &mut TextEdit {
        let current = self.recovery_guard(false);
        self.recovery_view.input(purpose, epoch, captured, &current)
    }
    pub(crate) fn recovery_action(&mut self, scope: recovery_view::ScopedAction, tx: &mut Tx) {
        let guard = self.recovery_guard(false);
        if guard.blocked {
            return;
        }
        if matches!(
            scope.action,
            recovery_view::Action::ChooseCheckpoint | recovery_view::Action::ChooseInspect
        ) {
            match self.recovery_view.begin_picker(&scope, &guard) {
                Ok(ticket) => {
                    let purpose = ticket.purpose();
                    let options = recovery_view::dialog_options(
                        purpose,
                        self.model
                            .active_path
                            .as_ref()
                            .and_then(|p| p.parent())
                            .map(std::path::Path::to_path_buf),
                    );
                    let callback = move |s: &mut State, result, _tx: &mut Tx| {
                        s.complete_recovery_picker(ticket, result);
                    };
                    match purpose {
                        recovery_view::Purpose::Checkpoint => tx.save_file(options, callback),
                        recovery_view::Purpose::Inspect => tx.open_file(options, callback),
                    }
                    self.model.status="Choose a recovery filename or cancel. No file operation until explicit confirmation.".into();
                }
                Err(error) => self.model.status = error,
            }
            return;
        }
        // Recovery captures accepted state only. Never implicitly checkpoint a
        // pending workspace preference or apply a record draft as preflush.
        if matches!(scope.action, recovery_view::Action::ConfirmRestore)
            && (self.model.pending_camera.is_some()
                || self.model.pending_resize.is_some()
                || self.scroll_pending())
        {
            self.model.status =
                "Wait for pending workspace preferences to settle, then inspect/confirm again."
                    .into();
            self.recovery_view.invalidate();
            return;
        }
        match self.recovery_view.activate(&scope, &guard) {
            Ok(Some(request)) => {
                if let Err(error) =
                    self.submit_inner(Box::new(move |m| m.execute_recovery(request)), false, false)
                {
                    self.model.status = error;
                }
            }
            Ok(None) => {}
            Err(error) => self.model.status = error,
        }
    }
    fn complete_recovery_picker(
        &mut self,
        ticket: recovery_view::PickerTicket,
        result: rune::FileDialogResult,
    ) {
        let guard = self.recovery_guard(true);
        let (path, error) = match result {
            Ok(path) => (path, None),
            Err(e) => (None, Some(e)),
        };
        let selected = self.recovery_view.complete_picker(ticket, &guard, path);
        if guard.blocked {
            return;
        }
        self.model.status = match (selected, error) {
            (Err(error), _) => error,
            (_, Some(error)) => {
                format!("File dialog unavailable: {error}. Enter the recovery filename manually.")
            }
            (Ok(true), _) => {
                "Recovery filename selected; explicitly create or inspect to proceed.".into()
            }
            _ => "Recovery selection canceled or stale. No file changed.".into(),
        };
    }
    fn picker_guard(&self) -> file_picker::Guard {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let host_guard = self.guard();
        host_guard.draft_generation.hash(&mut hasher);
        host_guard.presentation_revision.hash(&mut hasher);
        self.picker_epoch.hash(&mut hasher);
        self.model.open_path.text.hash(&mut hasher);
        self.model.save_path.text.hash(&mut hasher);
        self.copy_path.text.hash(&mut hasher);
        self.map_image_path.text.hash(&mut hasher);
        if let Some((g, name, title, path)) = self.scene_editor.draft_fingerprint() {
            g.draft_epoch.hash(&mut hasher);
            name.hash(&mut hasher);
            title.hash(&mut hasher);
            path.hash(&mut hasher);
        }
        format!("{:?}", self.model.pending).hash(&mut hasher);
        file_picker::Guard {
            host_generation: self.generation,
            campaign_id: self.model.campaign.as_ref().map(|c| c.id.clone()),
            campaign_revision: self.model.revision,
            active_path: self.model.active_path.clone(),
            editor_target: self
                .map_create
                .guard()
                .map(|g| format!("map-create:{}", g.draft_epoch))
                .or_else(|| {
                    self.scene_editor
                        .guard()
                        .map(|g| format!("scene:{}", g.draft_epoch))
                })
                .or_else(|| {
                    self.artwork_editor
                        .guard()
                        .map(|g| format!("artwork:{}:{:?}:{}", g.record_id, g.slot, g.draft_epoch))
                }),
            draft_generation: hasher.finish(),
        }
    }

    pub fn browse(&mut self, purpose: Purpose, tx: &mut Tx) {
        if purpose == Purpose::NoteImage {
            return;
        }
        if purpose == Purpose::ArtworkImage {
            self.browse_artwork(tx);
            return;
        }
        if self.blocked()
            || (purpose == Purpose::SceneImage
                && (self.scene_editor.guard().is_none() || self.pending_scene_prepare.is_some()))
            || (purpose == Purpose::Image
                && (self.map_create.guard().is_none() || self.map_create.preparing()))
        {
            return;
        }
        let guard = self.picker_guard();
        let ticket = match self.file_picker.begin(purpose, guard) {
            Ok(ticket) => ticket,
            Err(error) => {
                self.model.status = error;
                return;
            }
        };
        let options = file_picker::options(
            purpose,
            file_picker::Hints {
                directory: self
                    .model
                    .active_path
                    .as_deref()
                    .and_then(|p| p.parent())
                    .map(std::path::Path::to_path_buf),
                campaign_name: self.model.campaign.as_ref().map(|c| c.name.as_str()),
            },
        );
        self.model.status =
            "Choose a path or cancel. Nothing is opened or saved until you explicitly confirm."
                .into();
        file_picker::show(tx, ticket, options, |s: &mut State, ticket, result, _tx| {
            s.complete_picker(ticket, result);
        });
    }

    fn complete_picker(&mut self, ticket: file_picker::Ticket, result: rune::FileDialogResult) {
        if self
            .note_image_picker
            .as_ref()
            .is_some_and(|p| p.outer == ticket)
        {
            let pending = self.note_image_picker.take().expect("matched note picker");
            let guard = self.note_picker_guard(&pending.selection);
            let outcome = self.file_picker.complete(ticket, &guard, result);
            let scope = pending.selection.scope();
            if self.current_note_scopes().contains(scope)
                && self.note_structure_allowed()
                && let Some(editor) = self.note_editors_mut(&scope.owner)
            {
                let error = match outcome {
                    file_picker::Outcome::Selected(selection) => editor
                        .accept_image_path(
                            &pending.selection,
                            &pending.previous,
                            selection.text().to_owned(),
                        )
                        .err(),
                    file_picker::Outcome::Failed(error) => Some(error),
                    file_picker::Outcome::Stale => {
                        Some("Stale private image picker answer ignored.".into())
                    }
                    file_picker::Outcome::Canceled => None,
                };
                editor.set_image_error(error);
            }
            return;
        }
        let current = self.picker_guard();
        let art_match = self
            .artwork_picker
            .as_ref()
            .is_some_and(|(outer, _)| outer == &ticket);
        let outcome = self.file_picker.complete(ticket, &current, result);
        if art_match && let Some((_, inner)) = self.artwork_picker.take() {
            let path = match outcome {
                file_picker::Outcome::Selected(s) => Some(s.text().to_owned()),
                _ => None,
            };
            if let Some(scope) = self.artwork_scope() {
                if !self.failed
                    && self.reconcile_required.is_none()
                    && !self.stop_requested
                    && self.artwork_guard_current(&inner.guard)
                    && self.artwork_editor.complete_picker(&inner, &scope, path)
                {
                    self.model.status =
                        "Artwork path selected or canceled. Explicitly Prepare before Apply."
                            .into();
                } else {
                    self.artwork_editor.complete_picker(&inner, &scope, None);
                }
            }
            return;
        }
        if self.failed || self.reconcile_required.is_some() || self.stop_requested {
            return;
        }
        match outcome {
            file_picker::Outcome::Selected(selection) => {
                if selection.purpose == Purpose::SceneImage {
                    let result = self
                        .scene_editor
                        .guard()
                        .cloned()
                        .ok_or("Scene draft closed.".to_owned())
                        .and_then(|guard| {
                            self.scene_editor.picked(&guard, selection.text().into())
                        });
                    self.model.status = result.err().unwrap_or_else(|| {
                        "Scene path selected. Explicitly Prepare before Apply.".into()
                    });
                    return;
                }
                let field = match selection.purpose {
                    Purpose::OpenCampaign => &mut self.model.open_path,
                    Purpose::FirstSave => &mut self.model.save_path,
                    Purpose::SaveCopy => &mut self.copy_path,
                    Purpose::Image => &mut self.map_image_path,
                    Purpose::SceneImage | Purpose::ArtworkImage | Purpose::NoteImage => {
                        unreachable!()
                    }
                };
                *field = TextEdit::new(selection.text());
                self.model.status = if selection.purpose==Purpose::Image {"Image path selected. Explicitly Prepare before Create."}else{"Path selected. Confirm the separate Open, Save or Create saved copy button to proceed."}.into();
            }
            file_picker::Outcome::Canceled => {
                self.model.status =
                    "File dialog canceled; path and working changes retained.".into()
            }
            file_picker::Outcome::Stale => {
                self.model.status =
                    "File dialog answer is stale; path and working changes retained.".into()
            }
            file_picker::Outcome::Failed(error) => self.model.status = error,
        }
    }

    pub fn create_saved_copy(&mut self) {
        if self.blocked() {
            return;
        }
        if self.copy_path.text.trim().is_empty() {
            self.model.status = "Choose an unused package path for Save Copy.".into();
            return;
        }
        let path = PathBuf::from(&self.copy_path.text);
        if let Err(error) = self.submit_inner(Box::new(move |m| m.save_copy(path)), false, false) {
            self.model.status = error;
        }
    }

    fn guard(&self) -> Guard {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.model.description.text.hash(&mut hasher);
        self.editor_generation.hash(&mut hasher);
        if let Some(d) = &self.compound_draft {
            d.retained().hash(&mut hasher);
        }
        self.stale_compound_name.text.hash(&mut hasher);
        self.stale_compound_label.text.hash(&mut hasher);
        self.stale_compound_name.preedit().hash(&mut hasher);
        self.stale_compound_label.preedit().hash(&mut hasher);
        if let Some(composer) = &self.creature_composer {
            composer.retained().hash(&mut hasher);
        }
        self.stale_creature_input.text.hash(&mut hasher);
        self.stale_creature_input.preedit().hash(&mut hasher);
        self.artwork_editor.retained_path().hash(&mut hasher);
        self.artwork_late_paths().hash(&mut hasher);
        self.artwork_editor
            .guard()
            .map(|g| g.draft_epoch)
            .hash(&mut hasher);
        if let Some((g, name, title, path)) = self.scene_editor.draft_fingerprint() {
            g.draft_epoch.hash(&mut hasher);
            name.hash(&mut hasher);
            title.hash(&mut hasher);
            path.hash(&mut hasher);
        }
        self.model
            .selected
            .as_ref()
            .map(|r| &r.id)
            .hash(&mut hasher);
        self.model
            .active_map
            .as_ref()
            .map(|m| &m.public_label.text)
            .hash(&mut hasher);
        Guard {
            host_generation: self.generation,
            campaign_id: self.model.campaign.as_ref().map(|c| c.id.clone()),
            campaign_revision: self.model.revision,
            workspace_revision: self.model.workspace.as_ref().map(|w| w.workspace_revision),
            presentation_revision: self
                .model
                .presenter
                .as_ref()
                .map(|p| p.presentation_revision),
            draft_generation: hasher.finish(),
        }
    }
    fn submit(&mut self, operation: Operation, stopping: bool) -> Result<(), String> {
        self.submit_inner(operation, stopping, true)
    }
    fn submit_inner(
        &mut self,
        operation: Operation,
        stopping: bool,
        checkpoint_scroll: bool,
    ) -> Result<(), String> {
        self.submit_inner_mode(operation, stopping, checkpoint_scroll, false)
    }
    fn submit_inner_mode(
        &mut self,
        operation: Operation,
        stopping: bool,
        checkpoint_scroll: bool,
        allow_palette: bool,
    ) -> Result<(), String> {
        if self.settings.is_some() && !stopping && !allow_palette {
            return Err(
                "Close campaign settings before changing the workspace or campaign.".into(),
            );
        }
        if self.palette.is_some() && !stopping && !allow_palette {
            return Err(
                "Close the command palette before changing the workspace or campaign.".into(),
            );
        }
        if self.dialog_pending() && !stopping {
            return Err("Dismiss the file dialog before another host operation.".into());
        }
        if self.failed {
            return Err("Host unavailable; working state retained. No automatic retry.".into());
        }
        if self.reconcile_required.is_some() && !stopping {
            return Err("Host acknowledged an unsupported mutation result. Refresh explicitly or close/reopen; no automatic retry.".into());
        }
        if self.stop_requested && !stopping {
            return Err("Stop must be acknowledged before another operation.".into());
        }
        if (self.editor_conflict.is_some()
            || self.recovery_draft.is_some()
            || !self.retired_host_texts.is_empty())
            && !stopping
            && !self.reconciling
        {
            return Err("Resolve the retained record draft before further host changes.".into());
        }
        self.model.external_draft_dirty = self.external_dirty() || self.recovery_draft.is_some();
        let guard = self.guard();
        // Preferences are independent of campaign authoring. Checkpoint actual
        // user scroll before any ordinary focus/save/switch/close command.
        // Never delay explicit Stop/reconcile with a workspace write.
        let pending = if checkpoint_scroll && !stopping && !self.reconciling {
            self.catalog_scrolls
                .borrow()
                .values()
                .cloned()
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        let pending_directory = if checkpoint_scroll && !stopping && !self.reconciling {
            self.directory_scroll
                .borrow()
                .values()
                .cloned()
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        let stale = pending_directory
            .iter()
            .filter(|s| !self.directory_scope_current(&s.scope))
            .map(|s| s.scope.pane_id)
            .collect::<Vec<_>>();
        if !stale.is_empty() {
            for pane in stale {
                self.directory_scroll.borrow_mut().remove(&pane);
                self.directory_pane_epochs.borrow_mut().remove(&pane);
                self.directory_observer_scope.borrow_mut().remove(&pane);
            }
            return Err(
                "Directory scroll scope changed; stale checkpoint discarded. Retry explicitly."
                    .into(),
            );
        }
        let flush_camera = checkpoint_scroll
            && !stopping
            && !self.reconciling
            && self.model.pending_camera.is_some();
        if !checkpoint_scroll
            && !stopping
            && !self.reconciling
            && (self.model.pending_camera.is_some() || !self.directory_scroll.borrow().is_empty())
        {
            return Err(
                "Wait for the local camera or directory checkpoint to settle before this separate operation."
                    .into(),
            );
        }
        let operation: Operation =
            if pending.is_empty() && !flush_camera && pending_directory.is_empty() {
                operation
            } else {
                Box::new(move |m| {
                    for mut scroll in pending_directory {
                        // Every scope was validated at dispatch; only preceding verified
                        // position-only checkpoints can advance this worker revision.
                        scroll.scope.workspace_revision = m
                            .workspace
                            .as_ref()
                            .ok_or("Workspace unavailable.")?
                            .workspace_revision;
                        m.checkpoint_directory_scroll(scroll)?;
                    }
                    if flush_camera {
                        m.flush_map_camera()?;
                    }
                    for scroll in pending {
                        m.checkpoint_catalog_scroll(scroll)?;
                    }
                    operation(m)
                })
            };
        let task = Task {
            model: self.model.snapshot(),
            operation,
            stopping,
            submitted_preview: self.model.preview_mode,
        };
        match self
            .worker
            .as_mut()
            .ok_or("Host worker unavailable.")?
            .submit(guard, task)
        {
            Ok(_) => {
                self.sidebar_drag = None;
                if checkpoint_scroll && !stopping && !self.reconciling {
                    self.catalog_scrolls.borrow_mut().clear();
                    self.directory_scroll.borrow_mut().clear();
                }
                self.submitted_editor_generation = self.editor_generation;
                self.model.status = if stopping {
                    "Stopping presentation…"
                } else {
                    "Working… (host request in progress)"
                }
                .into();
                Ok(())
            }
            Err(SubmitError::Starting | SubmitError::Busy) => {
                Err("Host request in progress; wait for its outcome.".into())
            }
            Err(_) => Err("Host worker unavailable.".into()),
        }
    }
    pub fn report(
        &mut self,
        action: impl FnOnce(&mut Model) -> Result<(), String> + Send + 'static,
    ) {
        if self.busy() || self.palette.is_some() || self.settings.is_some() {
            return;
        }
        if let Err(error) = self.submit(Box::new(action), false) {
            self.model.status = error;
        }
    }
    pub fn published_path(&self) -> Option<&str> {
        self.host_rejection
            .as_ref()?
            .data
            .as_ref()?
            .get("publishedPath")?
            .as_str()
    }
    pub fn use_published_path(&mut self) {
        if self.busy() || self.dialog_pending() {
            return;
        }
        if let Some(path) = self.published_path().map(str::to_owned) {
            self.model.open_path = TextEdit::new(path);
            self.host_rejection = None;
            self.model.status="Published folder copied into Open path. Opening still requires the draft switch guard.".into();
        }
    }
    pub fn can_reconcile(&self) -> bool {
        self.reconcile_required.is_some() && !self.busy() && !self.dialog_pending() && !self.failed
    }
    pub fn reconcile(&mut self) {
        if !self.can_reconcile() {
            return;
        }
        let previous = self.reconcile_required.take();
        self.reconciling = true;
        self.visible_records.clear();
        self.camera_queue = None;
        self.model.pending_camera = None;
        if let Some(map) = self.model.active_map.as_mut() {
            map.canvas.cancel_pan();
        }
        // Preserve text even if the acknowledged mutation switched campaigns.
        if self.model.npc_draft_dirty() {
            self.recovery_draft = Some(self.model.description.text.clone());
        }
        if let Some((preedit, _)) = self.model.description.preedit() {
            let text = (
                "NPC description uncommitted composition".into(),
                preedit.to_owned(),
            );
            if !self.retired_host_texts.contains(&text) {
                self.retired_host_texts.push(text);
            }
        }
        if let Some(map) = self.model.active_map.as_ref()
            && (map.label_dirty() || map.public_label.is_composing())
        {
            let text = (
                "Map public label retained during Refresh".into(),
                map.public_label.text.clone(),
            );
            if !self.retired_host_texts.contains(&text) {
                self.retired_host_texts.push(text);
            }
            if let Some((preedit, _)) = map.public_label.preedit() {
                let text = (
                    "Map label uncommitted composition".into(),
                    preedit.to_owned(),
                );
                if !self.retired_host_texts.contains(&text) {
                    self.retired_host_texts.push(text);
                }
            }
        }
        let sticky = self.stop_requested;
        self.stop_requested = false; // admission only; publication remains suppressed below
        self.close_player_ui();
        self.model.blank_player();
        let generation = self.generation;
        let prior = self.host_baseline.clone();
        let result = self.submit(
            Box::new(move |m| m.bracketed_refresh(generation, prior)),
            false,
        );
        self.stop_requested = sticky;
        if let Err(error) = result {
            self.reconcile_required = previous;
            self.reconciling = false;
            self.model.status = error;
        }
    }
    fn tab_drag_active(&self) -> bool {
        self.tab_drag.values().any(|d| {
            matches!(
                d.phase(),
                rune_kit::shell::TabDragPhase::Pressed { .. }
                    | rune_kit::shell::TabDragPhase::Dragging(_)
            )
        })
    }
    pub(crate) fn dock_allowed(&self) -> bool {
        self.shell_mode == shell::Mode::Gm
            && !self.blocked()
            && !self.draft_dirty()
            && !self.map_label_dirty()
            && self.pending.is_none()
            && self.pending_workspace.is_none()
            && !self.show_recovery
            && !self.show_keyboard_help
            && self.settings.is_none()
            && self.palette.is_none()
            && self.display_pointer.is_none()
            && self
                .active_map
                .as_ref()
                .is_none_or(|m| !m.canvas.gesture_active())
            && self.model.pending_resize.is_none()
            && self
                .camera_queue
                .as_ref()
                .is_none_or(|q| q.remaining(Instant::now()).is_none())
            && !self.scroll_pending()
    }
    pub(crate) fn dock_scope(&self) -> Option<docking::Scope> {
        let workspace = self.workspace.as_ref()?;
        let campaign = self.campaign.as_ref()?;
        if workspace.campaign_id != campaign.id {
            return None;
        }
        Some(docking::Scope {
            host_generation: self.generation,
            campaign_id: campaign.id.clone(),
            path: self.active_path.clone(),
            campaign_revision: self.revision,
            workspace_revision: workspace.workspace_revision,
            layout_id: workspace.state.active_layout,
            geometry_generation: self.dock_geometry_generation,
        })
    }
    fn dock_panes(&self) -> Vec<(Id, Vec<Id>)> {
        fn collect(node: &crate::workspace::Node, out: &mut Vec<(Id, Vec<Id>)>) {
            match node {
                crate::workspace::Node::Pane { id, tabs, .. } => {
                    out.push((*id, tabs.iter().map(|t| t.id).collect()))
                }
                crate::workspace::Node::Split { first, second, .. } => {
                    collect(first, out);
                    collect(second, out);
                }
            }
        }
        let mut panes = vec![];
        if let Some(w) = self.workspace.as_ref() {
            collect(&w.state.working.tree, &mut panes);
        }
        panes
    }
    pub(crate) fn dock_measurement(&mut self, pane: Id, rect: [f32; 4], scale: f32) {
        if self.shell_mode != shell::Mode::Gm
            || !self.dock_panes().iter().any(|(id, _)| *id == pane)
        {
            return;
        }
        let changed = self
            .dock_measurements
            .insert(pane, (rect, scale))
            .is_none_or(|previous| previous != (rect, scale));
        if changed {
            self.dock_geometry_generation = self.dock_geometry_generation.wrapping_add(1);
            if self.dock_gesture.is_some() || self.tab_drag_active() {
                self.cancel_docking();
            }
        }
    }
    pub(crate) fn npc_wide_dossier(&self, pane: Id) -> bool {
        self.dock_measurements
            .get(&pane)
            .is_some_and(|(rect, _)| rect[2] >= 900.)
    }
    fn clear_dock_preview(&mut self) {
        self.dock_event_sequence = self.dock_event_sequence.wrapping_add(1);
        self.dock_gesture = None;
    }
    pub(crate) fn cancel_docking(&mut self) {
        self.clear_dock_preview();
        for drag in self.tab_drag.values_mut() {
            drag.cancel();
        }
    }
    pub(crate) fn docking_preview(&self, pane: Id) -> Option<&docking::Intent> {
        self.dock_gesture
            .as_ref()
            .and_then(|d| d.preview())
            .filter(|i| i.pane() == pane)
    }
    pub(crate) fn dock_reorder(
        &mut self,
        scope: Option<&docking::Scope>,
        pane: Id,
        event: rune_kit::shell::TabReorder,
    ) {
        let Some(tab) = event.id.strip_prefix("tab-").and_then(|id| id.parse().ok()) else {
            return;
        };
        if !self.dock_allowed()
            || scope != self.dock_scope().as_ref()
            || self.dock_gesture.is_some()
            || !self
                .dock_panes()
                .iter()
                .find(|(id, _)| *id == pane)
                .is_some_and(|(_, tabs)| {
                    tabs.get(event.from) == Some(&tab)
                        && event.to < tabs.len()
                        && event.from != event.to
                })
        {
            self.cancel_docking();
            return;
        }
        self.clear_dock_preview();
        if let Err(e) = self.submit_inner(
            Box::new(move |m| {
                m.workspace_action(WorkspaceAction::Move {
                    tab_id: tab,
                    pane_id: pane,
                    index: event.to,
                })
            }),
            false,
            false,
        ) {
            self.model.status = e;
        }
    }
    pub(crate) fn dock_hover(
        &mut self,
        source: Id,
        event: rune_kit::shell::TabTearMove,
        tx: &mut Tx,
    ) {
        if !event.torn {
            self.clear_dock_preview();
            return;
        }
        let Some(tab) = event.id.strip_prefix("tab-").and_then(|id| id.parse().ok()) else {
            return;
        };
        self.read_dock_layout(
            source,
            event.index,
            tab,
            Some(event.window_point),
            DockEvent::Hover,
            tx,
        );
    }
    pub(crate) fn dock_release(
        &mut self,
        source: Id,
        event: rune_kit::shell::TabTearOut,
        tx: &mut Tx,
    ) {
        let Some(tab) = event.id.strip_prefix("tab-").and_then(|id| id.parse().ok()) else {
            self.cancel_docking();
            return;
        };
        self.read_dock_layout(
            source,
            event.index,
            tab,
            event.window_point,
            DockEvent::Release,
            tx,
        );
    }
    fn read_dock_layout(
        &mut self,
        source: Id,
        index: usize,
        tab: Id,
        point: Option<[f32; 2]>,
        event: DockEvent,
        tx: &mut Tx,
    ) {
        if !self.dock_allowed() {
            self.cancel_docking();
            return;
        }
        let Some(scope) = self.dock_scope() else {
            return;
        };
        let panes = self.dock_panes();
        if panes.is_empty()
            || panes
                .iter()
                .find(|(id, _)| *id == source)
                .and_then(|(_, tabs)| tabs.get(index))
                != Some(&tab)
        {
            self.cancel_docking();
            return;
        }
        self.dock_event_sequence = self.dock_event_sequence.wrapping_add(1);
        let batch = Rc::new(RefCell::new(Some(DockRead {
            scope,
            sequence: self.dock_event_sequence,
            source,
            index,
            tab,
            point,
            event,
            remaining: panes.len(),
            panes: vec![],
            missing: false,
        })));
        // Every pointer event reads the complete actually presented body
        // rects. Missing, faded or moving geometry cannot route a drop.
        for (id, tabs) in panes {
            let b = Rc::clone(&batch);
            tx.read_presented(
                format!("pane-{id}-viewport"),
                move |state: &mut State, drawn, _| {
                    let done = {
                        let mut slot = b.borrow_mut();
                        let Some(read) = slot.as_mut() else {
                            return;
                        };
                        if let Some(([x, y, width, height], opacity)) =
                            drawn.filter(|(_, opacity)| *opacity >= 0.99)
                        {
                            let _ = opacity;
                            read.panes.push(docking::Pane {
                                id,
                                body: docking::Rect {
                                    x,
                                    y,
                                    width,
                                    height,
                                },
                                tabs,
                            });
                        } else {
                            read.missing = true;
                        }
                        read.remaining -= 1;
                        if read.remaining == 0 {
                            slot.take()
                        } else {
                            None
                        }
                    };
                    if let Some(read) = done {
                        state.finish_dock_read(read);
                    }
                },
            );
        }
    }
    fn finish_dock_read(&mut self, read: DockRead) {
        if read.sequence != self.dock_event_sequence {
            return;
        }
        if read.missing || !self.dock_allowed() || self.dock_scope().as_ref() != Some(&read.scope) {
            self.cancel_docking();
            return;
        }
        // Canonical pane order from the accepted tree, regardless of callback order.
        let mut panes = read.panes;
        let order = self.dock_panes();
        panes.sort_by_key(|p| {
            order
                .iter()
                .position(|(id, _)| *id == p.id)
                .unwrap_or(usize::MAX)
        });
        let Ok(layout) = docking::Layout::new(read.scope, panes) else {
            self.cancel_docking();
            return;
        };
        match read.event {
            DockEvent::Hover => {
                let Some(point) = read.point else {
                    self.cancel_docking();
                    return;
                };
                if self.dock_gesture.is_none() {
                    self.dock_gesture =
                        docking::Gesture::begin(&layout, read.source, read.index, read.tab, false)
                            .ok();
                }
                if self
                    .dock_gesture
                    .as_ref()
                    .is_some_and(|g| !g.source_matches(read.source, read.index, read.tab))
                {
                    self.cancel_docking();
                    return;
                }
                if let Some(gesture) = self.dock_gesture.as_mut() {
                    gesture.hover(&layout, point, false);
                }
            }
            DockEvent::Release => {
                let intent = self.dock_gesture.take().and_then(|gesture| {
                    gesture.release(
                        &layout,
                        read.source,
                        read.index,
                        read.tab,
                        read.point,
                        false,
                    )
                });
                self.clear_dock_preview();
                if let Some(intent) = intent {
                    use crate::workspace::{Axis, Side};
                    let action = match intent {
                        docking::Intent::Move {
                            tab_id,
                            pane_id,
                            index,
                        } => WorkspaceAction::Move {
                            tab_id,
                            pane_id,
                            index,
                        },
                        docking::Intent::Split {
                            tab_id,
                            target_pane_id,
                            edge,
                        } => {
                            let (axis, side) = match edge {
                                docking::Edge::Left => (Axis::Horizontal, Side::Before),
                                docking::Edge::Right => (Axis::Horizontal, Side::After),
                                docking::Edge::Top => (Axis::Vertical, Side::Before),
                                docking::Edge::Bottom => (Axis::Vertical, Side::After),
                            };
                            WorkspaceAction::Split {
                                tab_id,
                                target_pane_id,
                                axis,
                                side,
                            }
                        }
                    };
                    if let Err(e) = self.submit_inner(
                        Box::new(move |m| m.workspace_action(action)),
                        false,
                        false,
                    ) {
                        self.model.status = e;
                    }
                }
            }
        }
    }
    pub(crate) fn presenter_ready(&self) -> bool {
        self.active_path.is_some()
            && self.campaign.is_some()
            && self.model.layer_guard().is_some()
            && !self.blocked()
    }
    pub(crate) fn presenter_local_preview_scope(&self) -> Option<PreviewScope> {
        // Only the ordinary serial worker's outstanding ticket is exempt.
        // No source/stage/layer/transport command consumes this scope.
        if self.shell_mode != shell::Mode::Presenter
            || self.show_layer_controls
            || self.starting
            || self.projector_start.is_some()
            || self.dialog_pending()
            || self.failed
            || self.stop_requested
            || self.reconcile_required.is_some()
            || self.reconciling
            || self.editor_conflict.is_some()
            || self.recovery_draft.is_some()
            || !self.retired_host_texts.is_empty()
            || self.draft_dirty()
            || self.model.pending.is_some()
            || self.model.pending_workspace.is_some()
            || self.show_recovery
            || self.show_keyboard_help
            || self.settings.is_some()
        {
            return None;
        }
        Some(PreviewScope {
            host_generation: self.generation,
            mode_generation: self.mode_generation,
            package_path: self.active_path.clone()?,
            campaign_revision: self.revision,
            presenter: self.model.layer_guard()?,
        })
    }
    pub(crate) fn presenter_action_enabled(&self, action: PresenterAction) -> bool {
        match action {
            PresenterAction::Stop => {
                self.active_path.is_some()
                    || self.output_ticket.is_some()
                    || self.projector_start.is_some()
                    || self.player_window.is_some()
                    || self.stop_requested
                    || self.reconcile_required.is_some()
                    // An accepted Open (including an initial Open) can be
                    // awaiting an ambiguous result. Preserve explicit Stop
                    // intent through the existing serial guarded queue.
                    || (!self.starting && !self.failed
                        && self.worker.as_ref().is_some_and(|w| w.outstanding().is_some()))
            }
            PresenterAction::New => {
                self.active_path.is_some() && self.campaign.is_some() && !self.blocked()
            }
            PresenterAction::Play => self.presenter_ready(),
            PresenterAction::Pause => {
                self.presenter_ready()
                    && self
                        .presenter
                        .as_ref()
                        .is_some_and(|s| s.status == Playback::Live)
            }
            PresenterAction::Resume => {
                self.presenter_ready()
                    && self
                        .presenter
                        .as_ref()
                        .is_some_and(|s| s.status == Playback::Paused)
            }
            PresenterAction::Discard => {
                self.presenter_ready()
                    && self.presenter.as_ref().is_some_and(|s| s.checkpoint_paused)
            }
        }
    }
    pub(crate) fn source_enabled(&self, selection: &StageSelection) -> bool {
        self.presenter_ready()
            && !(self.shell_mode == shell::Mode::Presenter && self.draft_dirty())
            && self.model.validate_stage_selection(selection).is_ok()
    }
    pub(crate) fn stage_enabled(&self) -> bool {
        !self.public_card_dirty()
            && self.presenter_ready()
            && self
                .model
                .selected_stage_selection()
                .is_ok_and(|s| self.model.validate_stage_selection(&s).is_ok())
    }
    pub(crate) fn stage_current_intent(&self) -> Option<StageIntent> {
        if !self.stage_enabled() || self.shell_mode != shell::Mode::Gm {
            return None;
        }
        Some(StageIntent {
            scope: self.nav_scope()?,
            selection: self.model.selected_stage_selection().ok()?,
            focused_only: true,
        })
    }
    pub(crate) fn stage_intent(&self, selection: StageSelection) -> Option<StageIntent> {
        if !self.source_enabled(&selection) {
            return None;
        }
        Some(StageIntent {
            scope: self.nav_scope()?,
            selection,
            focused_only: false,
        })
    }
    pub(crate) fn apply_stage_intent(&mut self, intent: StageIntent) {
        if self.nav_scope().as_ref() != Some(&intent.scope)
            || !self.source_enabled(&intent.selection)
            || (intent.focused_only
                && (!self.stage_enabled()
                    || self.shell_mode != shell::Mode::Gm
                    || self.model.selected_stage_selection().ok().as_ref()
                        != Some(&intent.selection)))
        {
            return;
        }
        if intent.focused_only {
            self.report(Model::stage_selected)
        } else {
            self.report(move |m| m.stage(intent.selection));
        }
    }
    pub(crate) fn shell_epoch(&self) -> u64 {
        self.mode_generation
    }
    pub(crate) fn submit_tabs_guarded(
        &mut self,
        epoch: u64,
        request: crate::presenter_tabs::Request,
    ) {
        if epoch == self.mode_generation {
            self.submit_tabs(request);
        }
    }
    pub(crate) fn gm_shell_nav_scope(&self) -> Option<palette::Scope> {
        if !self.shell_mode_allowed() || self.show_keyboard_help {
            return None;
        }
        self.palette_scope()
    }
    pub(crate) fn gm_shell_nav(
        &mut self,
        scope: Option<&palette::Scope>,
        direction: crate::workspace::Direction,
    ) {
        if scope.is_none() || self.gm_shell_nav_scope().as_ref() != scope {
            return;
        }
        let available = self.workspace.as_ref().is_some_and(|w| match direction {
            crate::workspace::Direction::Back => w.can_go_back,
            crate::workspace::Direction::Forward => w.can_go_forward,
        });
        if !available {
            return;
        }
        self.report(move |m| {
            m.workspace_action(WorkspaceAction::Navigate {
                direction,
                disposition: None,
            })
        });
    }
    pub(crate) fn sidebar_preference(&self) -> Sidebar {
        self.workspace
            .as_ref()
            .map_or_else(Sidebar::default, |w| w.state.sidebar(self.shell_mode))
    }
    pub(crate) fn sidebar_width(&self) -> f32 {
        self.sidebar_drag
            .as_ref()
            .filter(|d| self.sidebar_scope().as_ref() == Some(&d.scope))
            .map_or(self.sidebar_preference().width as f32, |d| d.width as f32)
    }
    fn sidebar_environment_allowed(&self) -> bool {
        self.shell_interaction_allowed()
            && self.palette.is_none()
            && !self.show_keyboard_help
            && self.settings.is_none()
            && self.model.pending_resize.is_none()
            && self.model.pending_camera.is_none()
            && !self.scroll_pending()
            && self
                .camera_queue
                .as_ref()
                .is_none_or(|q| q.remaining(Instant::now()).is_none())
            && (self.shell_mode != shell::Mode::Presenter
                || self.presenter_sidebar_support != Some(false))
    }
    pub(crate) fn sidebar_scope(&self) -> Option<sidebar::Scope> {
        if !self.sidebar_environment_allowed() {
            return None;
        }
        let c = self.campaign.as_ref()?;
        let w = self.workspace.as_ref()?;
        (c.id == w.campaign_id).then(|| sidebar::Scope {
            host_generation: self.generation,
            mode_generation: self.mode_generation,
            mode: self.shell_mode,
            campaign_id: c.id.clone(),
            campaign_revision: self.revision,
            path: self.active_path.clone(),
            workspace_revision: w.workspace_revision,
            active_layout: w.state.active_layout,
            preference: w.state.sidebar(self.shell_mode),
        })
    }
    pub(crate) fn change_sidebar(&mut self, scope: Option<&sidebar::Scope>, preference: Sidebar) {
        if self.sidebar_drag.is_some()
            || !preference.valid()
            || scope.is_none()
            || self.sidebar_scope().as_ref() != scope
        {
            return;
        }
        let scope = scope.expect("current").clone();
        if scope.preference == preference {
            return;
        }
        if let Err(error) = self.submit_inner(
            Box::new(move |m| m.apply_sidebar(scope, preference)),
            false,
            false,
        ) {
            self.model.status = error;
        }
    }
    pub(crate) fn sidebar_drag(&mut self, scope: Option<&sidebar::Scope>, drag: &mut rune::Drag) {
        let Some(id) = sidebar::gesture_id(drag) else {
            return;
        };
        let current = self.sidebar_scope();
        if scope.is_none() || current.as_ref() != scope || drag.cancelled() {
            if self.sidebar_drag.as_ref().is_some_and(|d| d.id == id) {
                self.sidebar_drag = None;
            }
            return;
        }
        let scope = scope.expect("current");
        match drag.phase {
            rune::Phase::Down if scope.preference.open => {
                self.sidebar_drag = Some(sidebar::DragState::new(scope.clone(), id))
            }
            rune::Phase::Move | rune::Phase::Up => {
                if !self
                    .sidebar_drag
                    .as_ref()
                    .is_some_and(|d| d.id == id && &d.scope == scope)
                {
                    return;
                }
                let Some(mut gesture) = self.sidebar_drag.take() else {
                    return;
                };
                let Some(proposal) = gesture.proposal(drag.dx) else {
                    return;
                };
                if drag.phase == rune::Phase::Up {
                    self.change_sidebar(Some(scope), proposal);
                } else {
                    self.sidebar_drag = Some(gesture);
                }
            }
            _ => {}
        }
    }
    pub(crate) fn shell_mode_allowed(&self) -> bool {
        self.settings.is_none()
            && self.palette.is_none()
            && self.sidebar_drag.is_none()
            && self.directory_scroll.borrow().is_empty()
            && self.shell_interaction_gate(
                !self.blocked() || self.comparison_read_only() && !self.workspace_input_blocked(),
            )
    }
    fn shell_interaction_allowed(&self) -> bool {
        self.shell_interaction_gate(!self.blocked())
    }
    fn shell_interaction_gate(&self, admitted: bool) -> bool {
        admitted
            && !self.draft_dirty()
            && !self.tab_drag_active()
            && self.dock_gesture.is_none()
            && !self.show_recovery
            && self.pending.is_none()
            && self.pending_workspace.is_none()
            && self.display_pointer.is_none()
            && self
                .active_map
                .as_ref()
                .is_none_or(|map| !map.canvas.gesture_active())
    }
    pub(crate) fn toggle_shell_mode(&mut self) {
        if !self.shell_mode_allowed() {
            return;
        }
        self.shell_mode = match self.shell_mode {
            shell::Mode::Gm => shell::Mode::Presenter,
            shell::Mode::Presenter => shell::Mode::Gm,
        };
        self.cancel_docking();
        self.dock_measurements.clear();
        self.npc_edit_scope = None;
        self.dossier_edit_scope = None;
        self.inventory_edit_scope = None;
        self.inventory_editor.discard();
        self.dossier.discard();
        self.npc_epoch = self.npc_epoch.wrapping_add(1);
        if let Some(record) = self
            .loaded_editor
            .clone()
            .filter(|r| matches!(r.target, EditorTarget::Npc { .. }))
        {
            self.mount_npc_reference(&record, false);
        }
        self.mode_generation = self.mode_generation.wrapping_add(1);
        self.directory_observer_scope.borrow_mut().clear();
        self.model.decorations_loaded = None;
        self.navigation_attempt = None;
        self.show_keyboard_help = false;
        self.model.status = "GM workspace mode changed locally; Presenter output unchanged.".into();
        if self.shell_mode == shell::Mode::Presenter {
            self.visible_records.clear();
        }
    }
    pub(crate) fn set_shell_mode(&mut self, mode: shell::Mode, tx: &mut Tx) {
        if self.shell_mode != mode && self.shell_mode_allowed() {
            self.toggle_shell_mode();
            tx.focus_when_shown(
                match mode {
                    shell::Mode::Gm => "shell-mode-gm",
                    shell::Mode::Presenter => "shell-mode-presenter",
                },
                tx.by_keys(),
            );
        }
    }
    fn nav_scope(&self) -> Option<nav::Scope> {
        let p = self.presenter.as_ref()?;
        let c = self.campaign.as_ref()?;
        if p.campaign_id != c.id {
            return None;
        }
        Some(nav::Scope {
            host_generation: self.generation,
            mode_generation: self.mode_generation,
            package_path: self.active_path.clone()?,
            campaign_id: c.id.clone(),
            campaign_revision: self.revision,
            presentation_revision: p.presentation_revision,
        })
    }
    pub(crate) fn current_navigation(&self) -> Option<&nav::Snapshot> {
        let scope = self.nav_scope()?;
        self.model
            .presenter_navigation
            .as_ref()
            .filter(|s| s.matches(&scope, self.presenter.as_ref().expect("current status")))
    }
    pub(crate) fn nav_admission(&self) -> nav::Admission {
        nav::Admission {
            presenter_mode: self.shell_mode == shell::Mode::Presenter,
            blocked: !self.presenter_ready() || self.sidebar_drag.is_some(),
            dirty: self.draft_dirty()
                || self.pending.is_some()
                || self.pending_workspace.is_some()
                || self.show_recovery,
        }
    }
    pub(crate) fn refresh_nav(&mut self) {
        if !self.nav_admission().allowed() {
            return;
        }
        let Some(scope) = self.nav_scope() else {
            return;
        };
        self.navigation_attempt = Some(scope.clone());
        if let Err(e) =
            self.submit_inner(Box::new(move |m| m.refresh_navigation(scope)), false, false)
        {
            self.model.status = e;
        }
    }
    pub(crate) fn nav_event(&mut self, event: nav::Event) {
        let Some(scope) = self.nav_scope() else {
            return;
        };
        let Some(snapshot) = self.current_navigation() else {
            return;
        };
        match snapshot.candidate(
            &scope,
            self.presenter.as_ref().expect("current status"),
            &event,
            self.nav_admission(),
        ) {
            Ok(submission) => {
                if let Err(e) = self.submit_inner(
                    Box::new(move |m| m.navigate_presenter(submission)),
                    false,
                    false,
                ) {
                    self.model.status = e;
                }
            }
            Err(e) => self.model.status = e,
        }
    }
    fn nav_action(&mut self, action: nav::Action) {
        if let Some(snapshot) = self.current_navigation() {
            let event = snapshot.event(action);
            self.nav_event(event);
        }
    }
    pub(crate) fn set_preview_composition(&mut self, composition: bool, epoch: u64, tx: &mut Tx) {
        if epoch != self.mode_generation
            || self.shell_mode != shell::Mode::Presenter
            || !self.presenter_ready()
        {
            return;
        }
        if self.show_layer_controls != composition {
            self.show_layer_controls = composition;
            tx.focus_when_shown(
                if composition {
                    "presenter-compose-mode"
                } else {
                    "presenter-preview-mode"
                },
                tx.by_keys(),
            );
        }
    }
    pub(crate) fn set_preview_selection(
        &mut self,
        preview: PreviewMode,
        scope: Option<&PreviewScope>,
        tx: &mut Tx,
    ) {
        if scope.is_none() || self.presenter_local_preview_scope().as_ref() != scope {
            return;
        }
        if self.preview_mode != preview {
            self.preview_mode = preview;
            tx.focus_when_shown(
                if preview == PreviewMode::Live {
                    "preview-live"
                } else {
                    "preview-next"
                },
                tx.by_keys(),
            );
        }
    }
    fn palette_scope(&self) -> Option<palette::Scope> {
        let c = self.campaign.as_ref()?;
        let w = self.workspace.as_ref()?;
        if self.shell_mode != shell::Mode::Gm || w.campaign_id != c.id {
            return None;
        }
        Some(palette::Scope {
            generation: self.generation,
            mode_generation: self.mode_generation,
            campaign_id: c.id.clone(),
            revision: self.revision,
            path: self.active_path.clone(),
            workspace_revision: w.workspace_revision,
        })
    }
    fn elapsed_heartbeat_only(&self) -> bool {
        let Some(pending) = &self.heartbeat_pending else {
            return false;
        };
        if self.starting
            || self.projector_start.is_some()
            || pending.path != self.active_path
            || pending.mode_generation != self.mode_generation
            || self.worker.as_ref().and_then(|w| w.outstanding()) != Some(&pending.ticket)
            || !self.heartbeat.is_pending(&pending.attempt)
        {
            return false;
        }
        let current = self.guard();
        let mut submitted = pending.ticket.guard.clone();
        submitted.draft_generation = current.draft_generation;
        let request = pending.attempt.request();
        submitted == current
            && self.model.presenter.as_ref().is_some_and(|status| {
                status.status != Playback::Stopped
                    && status.campaign_id == request.campaign_id
                    && status.presentation_revision == request.expected_presentation_revision
            })
    }

    pub(crate) fn palette_allowed(&self) -> bool {
        self.palette.is_none()
            && !self.show_keyboard_help
            && self.settings.is_none()
            && self.palette_environment(self.shell_interaction_gate(
                !self.blocked()
                    || (self.comparison_read_only() || self.elapsed_heartbeat_only())
                        && !self.workspace_input_blocked(),
            ))
            && self.palette_scope().is_some()
    }
    fn palette_environment_allowed(&self) -> bool {
        self.palette_environment(self.shell_interaction_allowed())
    }
    fn palette_environment(&self, admitted: bool) -> bool {
        admitted
            && self.sidebar_drag.is_none()
            && !self.show_keyboard_help
            && self.settings.is_none()
            && self.model.pending_resize.is_none()
            && self.model.pending_camera.is_none()
            && !self.scroll_pending()
            && self
                .camera_queue
                .as_ref()
                .is_none_or(|q| q.remaining(Instant::now()).is_none())
    }
    fn palette_current(&self, epoch: u64) -> bool {
        self.palette
            .as_ref()
            .is_some_and(|p| p.epoch == epoch && self.palette_scope().as_ref() == Some(&p.scope))
    }
    fn palette_admitted(&self, epoch: u64) -> bool {
        self.palette_current(epoch) && self.palette_environment_allowed()
    }
    pub(crate) fn open_palette(&mut self, kind: palette::Kind, tx: &mut Tx) {
        if !self.palette_allowed() {
            return;
        }
        let Some(scope) = self.palette_scope() else {
            return;
        };
        self.invalidate_directory_scroll_mount();
        self.palette_epoch = self.palette_epoch.wrapping_add(1);
        self.palette = Some(palette::Palette::new(scope, self.palette_epoch, kind));
        tx.focus_when_shown("palette-input", true);
    }
    pub(crate) fn close_palette(&mut self, epoch: u64, tx: &mut Tx) {
        if !self.palette_current(epoch)
            || self
                .palette
                .as_ref()
                .is_some_and(|p| p.field.is_composing())
        {
            return;
        }
        if let Some(p) = self.palette.take() {
            self.palette_epoch = self.palette_epoch.wrapping_add(1);
            tx.focus_when_shown(p.origin.trigger(), true);
        }
    }
    pub(crate) fn palette_input(&mut self, epoch: u64) -> &mut TextEdit {
        let admitted = self.palette_current(epoch)
            && !self.failed
            && self.reconcile_required.is_none()
            && !self.draft_dirty()
            && !self.stop_requested
            && !self.dialog_pending()
            && !self.show_recovery
            && self.pending.is_none()
            && self.pending_workspace.is_none()
            && self.dock_gesture.is_none()
            && !self.tab_drag_active()
            && self.display_pointer.is_none();
        if admitted
            && let Some(p) = self.palette.as_mut()
            && p.confirm.is_none()
        {
            return &mut p.field;
        }
        &mut self.stale_palette_text
    }
    fn palette_manager(&mut self, epoch: u64, tx: &mut Tx) {
        if !self.palette_admitted(epoch) {
            return;
        }
        self.palette_epoch = self.palette_epoch.wrapping_add(1);
        if let Some(p) = self.palette.as_mut() {
            p.manager(self.palette_epoch);
            tx.focus_when_shown("palette-input", tx.by_keys());
        }
    }
    pub(crate) fn palette_choose(
        &mut self,
        epoch: u64,
        expected_filter: &str,
        choice: palette::Choice,
        tx: &mut Tx,
    ) {
        if !self.palette_admitted(epoch) {
            return;
        }
        let p = self.palette.as_ref().unwrap();
        let w = self.workspace.as_ref().unwrap();
        if p.field.text != expected_filter
            || p.field.is_composing()
            || p.confirm.is_some()
            || !p.choices(w).contains(&choice)
        {
            return;
        }
        match choice {
            palette::Choice::New | palette::Choice::Manage => self.palette_manager(epoch, tx),
            palette::Choice::Layout(id) => {
                if id == w.state.active_layout {
                    self.close_palette(epoch, tx);
                    return;
                }
                let name = w
                    .state
                    .layouts
                    .iter()
                    .find(|l| l.id == id)
                    .unwrap()
                    .name
                    .clone();
                self.prepare_palette_action(
                    epoch,
                    WorkspaceAction::SwitchLayout {
                        layout_id: id,
                        disposition: None,
                    },
                    format!("Switch to layout ‘{name}’?"),
                    w.layout_dirty,
                    tx,
                );
            }
            palette::Choice::Record(hit) => {
                let scope = p.scope.clone();
                let context = SearchContext::new(&scope.campaign_id, scope.revision)
                    .expect("validated campaign");
                self.close_palette(epoch, tx);
                if let Err(e) = self.submit_inner(
                    Box::new(move |m| {
                        if !m.palette_scope_matches(&scope) {
                            return Err("Palette owner changed.".into());
                        }
                        m.open_record_target(context, hit.target, hit.status)
                    }),
                    false,
                    false,
                ) {
                    self.model.status = e;
                }
            }
        }
    }
    pub(crate) fn palette_manage(
        &mut self,
        epoch: u64,
        expected_name: &str,
        action: palette::Manage,
        tx: &mut Tx,
    ) {
        if !self.palette_admitted(epoch) {
            return;
        }
        let p = self.palette.as_ref().unwrap();
        let w = self.workspace.as_ref().unwrap();
        if p.kind != palette::Kind::Manager
            || p.field.text != expected_name
            || p.field.is_composing()
            || p.confirm.is_some()
        {
            return;
        }
        let active = w.state.active_layout;
        let active_name = w
            .state
            .layouts
            .iter()
            .find(|l| l.id == active)
            .map(|l| l.name.clone())
            .unwrap_or_default();
        let build = (|| -> Result<(WorkspaceAction, String, bool), String> {
            Ok(match action {
                palette::Manage::Create => {
                    let name = p.name(w, None)?;
                    (
                        WorkspaceAction::CreateLayout {
                            name: name.clone(),
                            disposition: None,
                        },
                        format!("Create layout ‘{name}’ and switch?"),
                        w.layout_dirty,
                    )
                }
                palette::Manage::Save if w.layout_dirty => (
                    WorkspaceAction::SaveLayout {},
                    format!("Replace saved arrangement ‘{active_name}’ with current changes?"),
                    true,
                ),
                palette::Manage::SaveAs => {
                    let name = p.name(w, None)?;
                    (
                        WorkspaceAction::SaveLayoutAs { name: name.clone() },
                        format!("Save as ‘{name}’?"),
                        false,
                    )
                }
                palette::Manage::Rename => {
                    let name = p.name(w, Some(active))?;
                    (
                        WorkspaceAction::RenameLayout {
                            layout_id: active,
                            name: name.clone(),
                        },
                        format!("Rename layout to ‘{name}’?"),
                        false,
                    )
                }
                palette::Manage::Revert if w.layout_dirty => (
                    WorkspaceAction::RevertLayout {},
                    format!("Discard changes to ‘{active_name}’ and restore saved arrangement?"),
                    true,
                ),
                palette::Manage::Delete(id) if id != active => {
                    let name = &w
                        .state
                        .layouts
                        .iter()
                        .find(|l| l.id == id)
                        .ok_or("Layout unavailable.")?
                        .name;
                    (
                        WorkspaceAction::DeleteLayout { layout_id: id },
                        format!(
                            "Delete saved layout ‘{name}’? This removes the arrangement, not campaign records."
                        ),
                        true,
                    )
                }
                _ => return Err("Layout operation unavailable.".into()),
            })
        })();
        match build {
            Ok((a, label, confirm)) => self.prepare_palette_action(epoch, a, label, confirm, tx),
            Err(e) => self.palette.as_mut().unwrap().error = Some(e),
        }
    }
    fn prepare_palette_action(
        &mut self,
        epoch: u64,
        action: WorkspaceAction,
        label: String,
        confirm: bool,
        tx: &mut Tx,
    ) {
        if confirm {
            let switch = matches!(
                action,
                WorkspaceAction::SwitchLayout { .. } | WorkspaceAction::CreateLayout { .. }
            );
            let p = self.palette.as_mut().unwrap();
            p.confirm = Some(palette::Confirm {
                action,
                label,
                switch,
            });
            // Distinct epoch ensures late controls from the prior page are inert.
            self.palette_epoch = self.palette_epoch.wrapping_add(1);
            p.epoch = self.palette_epoch;
            tx.focus_when_shown("palette-confirm-cancel", tx.by_keys());
        } else {
            self.submit_palette_action(epoch, action, tx);
        }
    }
    pub(crate) fn palette_confirm(&mut self, epoch: u64, disposition: Disposition, tx: &mut Tx) {
        if !self.palette_current(epoch) {
            return;
        }
        let Some(c) = self.palette.as_ref().and_then(|p| p.confirm.clone()) else {
            return;
        };
        if disposition == Disposition::KeepEditing {
            let p = self.palette.as_mut().unwrap();
            p.confirm = None;
            self.palette_epoch = self.palette_epoch.wrapping_add(1);
            p.epoch = self.palette_epoch;
            tx.focus_when_shown("palette-input", tx.by_keys());
            return;
        }
        if !self.palette_admitted(epoch) {
            return;
        }
        let action = if c.switch {
            c.action
                .with_disposition(disposition)
                .expect("switch disposition")
        } else if disposition == Disposition::Save {
            c.action
        } else {
            return;
        };
        self.submit_palette_action(epoch, action, tx);
    }
    fn submit_palette_action(&mut self, epoch: u64, action: WorkspaceAction, tx: &mut Tx) {
        if !self.palette_admitted(epoch) {
            return;
        }
        let scope = self.palette.as_ref().unwrap().scope.clone();
        self.close_palette(epoch, tx);
        // Scope is exact before sending. Local confirmation is the sole
        // authority for destructive layout operations and disposition.
        if let Err(e) = self.submit_inner(
            Box::new(move |m| {
                if !m.palette_scope_matches(&scope) {
                    return Err("Layout owner changed; reopen switcher.".into());
                }
                m.execute_workspace_action(action)
            }),
            false,
            false,
        ) {
            self.model.status = e;
        }
    }
    pub(crate) fn palette_key(&mut self, epoch: u64, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
        if !self.palette_current(epoch) {
            return false;
        }
        let p = self.palette.as_ref().unwrap();
        if p.field.is_composing() || tx.key_modifier_state().alt_graph() {
            return false;
        }
        let context = shell::Context {
            mode: shell::Mode::Gm,
            surface: if p.kind == palette::Kind::Search {
                shell::Surface::SearchPalette
            } else {
                shell::Surface::LayoutSwitcher
            },
            features: Self::shell_features(),
            available: Default::default(),
            campaign_ready: true,
            dirty: self.draft_dirty(),
            blocked: self.blocked(),
            dragging: false,
            text_focused: tx.text_focused(),
            composing: false,
            repeat: tx.key_repeat(),
            alt_graph: false,
        };
        let route = shell::route_surface(event, context);
        let shell::Route::Dispatch(action) = route else {
            return route == shell::Route::Suppressed;
        };
        use shell::Action as A;
        if action == A::CloseSurface {
            if p.confirm.is_some() {
                self.palette_confirm(epoch, Disposition::KeepEditing, tx);
            } else {
                self.close_palette(epoch, tx);
            }
            return true;
        }
        if p.confirm.is_some() || p.kind == palette::Kind::Manager {
            return false;
        }
        let rows = p.choices(self.workspace.as_ref().unwrap());
        if rows.is_empty() {
            return true;
        }
        match action {
            A::PalettePrevious | A::PaletteNext => {
                let p = self.palette.as_mut().unwrap();
                let i = p.selected.min(rows.len() - 1);
                p.selected = if action == A::PalettePrevious {
                    (i + rows.len() - 1) % rows.len()
                } else {
                    (i + 1) % rows.len()
                };
                tx.scroll_into_view_in("palette-results", format!("palette-result-{}", p.selected));
            }
            A::PaletteChoose => self.palette_choose(
                epoch,
                &p.field.text.clone(),
                rows[p.selected.min(rows.len() - 1)].clone(),
                tx,
            ),
            _ => return false,
        }
        true
    }
    fn poll_palette(&mut self, now: f64, tx: &mut Tx) -> bool {
        let Some(p) = self.palette.as_ref() else {
            return false;
        };
        let epoch = p.epoch;
        if !self.palette_current(epoch)
            || self.failed
            || self.reconcile_required.is_some()
            || self.draft_dirty()
            || self.stop_requested
            || self.dialog_pending()
            || self.show_recovery
            || self.pending.is_some()
            || self.pending_workspace.is_some()
            || self.dock_gesture.is_some()
            || self.tab_drag_active()
            || self.display_pointer.is_some()
            || self.model.pending_resize.is_some()
            || self.model.pending_camera.is_some()
            || self.scroll_pending()
        {
            // An externally invalidated old scope must not move focus in
            // the replacement view. Only explicit close hands it back.
            self.palette = None;
            return true;
        }
        let mut changed = self.palette.as_mut().unwrap().observe(now);
        if let Some(delay) = self.palette.as_ref().unwrap().delay(now)
            && delay > 0.
        {
            tx.wake_after(Duration::from_secs_f64(delay));
        }
        if self.palette_admitted(epoch)
            && let Some(q) = self.palette.as_ref().unwrap().candidate_query(now)
        {
            let submit = q.clone();
            if let Err(e) = self.submit_inner_mode(
                Box::new(move |m| m.query_palette(submit)),
                false,
                false,
                true,
            ) {
                self.palette.as_mut().unwrap().error = Some(e);
            } else {
                self.palette.as_mut().unwrap().pending = Some(q);
            }
            changed = true;
        }
        changed
    }
    pub(crate) fn shell_features() -> shell::Capabilities {
        shell::Capabilities {
            gm_tabs: true,
            gm_navigation: true,
            search_palette: true,
            layout_switcher: true,
            presenter_tabs: true,
            presenter_reopen: true,
            presenter_navigation: true,
            mode_toggle: true,
            help: true,
            ..Default::default()
        }
    }
    fn settings_draft_blocked(&self) -> bool {
        self.draft_dirty()
            || self.model.description.is_composing()
            || self
                .model
                .active_map
                .as_ref()
                .is_some_and(|map| map.label_dirty() || map.public_label.is_composing())
    }
    pub(crate) fn settings_scope(&self) -> Option<palette::Scope> {
        // Only the accepted campaign default is shown; the same scope token
        // used for local GM search rejects replacement hosts/workspaces.
        if self.settings.is_some()
            || self.settings_draft_blocked()
            || self.show_keyboard_help
            || self.palette.is_some()
            || !self.directory_scroll.borrow().is_empty()
            || !self.palette_environment(self.shell_interaction_gate(
                !self.blocked()
                    || (self.comparison_read_only() || self.elapsed_heartbeat_only())
                        && !self.workspace_input_blocked(),
            ))
        {
            return None;
        }
        self.palette_scope()
    }
    pub(crate) fn open_settings(&mut self, expected: Option<&palette::Scope>, tx: &mut Tx) {
        let Some(scope) = expected.filter(|scope| self.settings_scope().as_ref() == Some(scope))
        else {
            return;
        };
        self.invalidate_directory_scroll_mount();
        self.settings_epoch = self.settings_epoch.wrapping_add(1);
        self.settings = Some((
            self.settings_epoch,
            scope.clone(),
            self.campaign
                .as_ref()
                .and_then(|c| c.statblock_field_set.clone()),
        ));
        tx.focus_when_shown("settings-close", true);
    }
    fn settings_valid(&self) -> bool {
        self.settings.as_ref().is_some_and(|(_, scope, field)| {
            self.palette_scope().as_ref() == Some(scope)
                && self
                    .campaign
                    .as_ref()
                    .is_some_and(|c| &c.statblock_field_set == field)
                && (!self.blocked()
                    || (self.comparison_read_only() || self.elapsed_heartbeat_only())
                        && !self.workspace_input_blocked())
                && !self.settings_draft_blocked()
                && !self.stop_requested
                && !self.show_recovery
                && self.pending.is_none()
                && self.pending_workspace.is_none()
        })
    }
    pub(crate) fn settings_view(&self) -> Option<(u64, Option<&crate::client::CampaignFieldSet>)> {
        if !self.settings_valid() {
            return None;
        }
        self.settings
            .as_ref()
            .map(|(epoch, _, field)| (*epoch, field.as_ref()))
    }
    pub(crate) fn close_settings(&mut self, epoch: u64, tx: &mut Tx) {
        if self.settings_valid() && self.settings.as_ref().is_some_and(|s| s.0 == epoch) {
            self.settings = None;
            tx.focus_when_shown("settings-open", true);
        }
    }
    pub(crate) fn toggle_keyboard_help(&mut self) {
        if self.show_keyboard_help || self.shell_mode_allowed() {
            self.show_keyboard_help = !self.show_keyboard_help;
        }
    }
    pub(crate) fn settings_key(&mut self, epoch: u64, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
        if self
            .settings_view()
            .is_some_and(|(current, _)| current == epoch)
            && rune::Chord::new(rune::ChordKey::Escape).matches_tx(event, tx)
            && !tx.key_repeat()
            && !tx.key_modifier_state().alt_graph()
        {
            self.close_settings(epoch, tx);
            return true;
        }
        false
    }
    pub(crate) fn shell_key(&mut self, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
        if let Some((epoch, _)) = self.settings_view() {
            // Modal has no underlying workspace shortcuts.
            return self.settings_key(epoch, event, tx);
        }
        if self.palette.is_some() {
            // Scoped element preview owns palette arrows/Enter/Escape. Never
            // re-route a declined edit or a key focused on Stop globally.
            return false;
        }
        let gm = self.shell_mode == shell::Mode::Gm;
        let passive = self.comparison_read_only() && !self.workspace_input_blocked();
        let elapsed = self.elapsed_heartbeat_only() && !self.workspace_input_blocked();
        let context = shell::Context {
            mode: self.shell_mode,
            surface: if self.show_keyboard_help {
                shell::Surface::Help
            } else if self.pending.is_some()
                || self.pending_workspace.is_some()
                || self.show_recovery
                || self.dialog_pending()
            {
                shell::Surface::OtherModal
            } else {
                shell::Surface::None
            },
            features: Self::shell_features(),
            available: shell::Available {
                focused_tab: if gm {
                    self.workspace
                        .as_ref()
                        .and_then(|w| w.focused_tab())
                        .is_some()
                } else {
                    self.presenter
                        .as_ref()
                        .is_some_and(|p| p.tabs.active_tab_id.is_some())
                },
                reopen: if gm {
                    self.workspace.is_some()
                } else {
                    self.current_navigation()
                        .is_some_and(|n| n.navigation.can_reopen)
                },
                back: if gm {
                    self.workspace.as_ref().is_some_and(|w| w.can_go_back)
                } else {
                    self.current_navigation()
                        .is_some_and(|n| n.navigation.can_go_back)
                },
                forward: if gm {
                    self.workspace.as_ref().is_some_and(|w| w.can_go_forward)
                } else {
                    self.current_navigation()
                        .is_some_and(|n| n.navigation.can_go_forward)
                },
                ..Default::default()
            },
            campaign_ready: self.campaign.is_some(),
            dirty: self.draft_dirty(),
            blocked: self.blocked() && !passive && !elapsed,
            dragging: self.display_pointer.is_some()
                || self.sidebar_drag.is_some()
                || self.tab_drag_active()
                || self.dock_gesture.is_some(),
            text_focused: false,
            composing: false,
            repeat: tx.key_repeat(),
            alt_graph: tx.key_modifier_state().alt_graph(),
        };
        let route = if self.show_keyboard_help {
            shell::route_surface(event, context)
        } else {
            shell::route_tx(event, tx, context)
        };
        let shell::Route::Dispatch(action) = route else {
            return route == shell::Route::Suppressed;
        };
        use shell::Action as A;
        if elapsed && !matches!(action, A::Search | A::LayoutSwitcher | A::CloseSurface) {
            // Elapsed-only checkpoint does not admit any other shell command.
            return true;
        }
        if passive
            && !matches!(
                action,
                A::Search | A::LayoutSwitcher | A::ToggleMode | A::Help | A::CloseSurface
            )
        {
            // Local shell controls can retain focus and open; never queue
            // an authoritative command behind the read.
            return true;
        }
        match action {
            A::ToggleMode => {
                let mode = if gm {
                    shell::Mode::Presenter
                } else {
                    shell::Mode::Gm
                };
                self.set_shell_mode(mode, tx);
            }
            A::Search => self.open_palette(palette::Kind::Search, tx),
            A::LayoutSwitcher => self.open_palette(palette::Kind::Layout, tx),
            A::Help => {
                self.toggle_keyboard_help();
                tx.focus_when_shown("keyboard-help-close", true);
            }
            A::CancelDock => self.cancel_docking(),
            A::CloseSurface => {
                self.show_keyboard_help = false;
                tx.focus_when_shown("keyboard-help-open", true);
            }
            A::CloseGmTab => {
                if let Some(id) = self
                    .workspace
                    .as_ref()
                    .and_then(|w| w.focused_tab())
                    .map(|t| t.id)
                {
                    self.report(move |m| m.workspace_action(WorkspaceAction::Close { tab_id: id }));
                }
            }
            A::ReopenGmTab => {
                self.report(|m| m.workspace_action(WorkspaceAction::Reopen { disposition: None }))
            }
            A::GmBack | A::GmForward => {
                let direction = if action == A::GmBack {
                    crate::workspace::Direction::Back
                } else {
                    crate::workspace::Direction::Forward
                };
                self.report(move |m| {
                    m.workspace_action(WorkspaceAction::Navigate {
                        direction,
                        disposition: None,
                    })
                });
            }
            A::ClosePresenterTab => {
                if let Some(p) = self.presenter.as_ref()
                    && let Some(id) = p.tabs.active_tab_id
                {
                    self.submit_tabs(crate::presenter_tabs::Request {
                        campaign_id: p.campaign_id.clone(),
                        expected_presentation_revision: p.presentation_revision,
                        action: crate::presenter_tabs::Action::Close { tab_id: id },
                    });
                }
            }
            A::ReopenPresenterTab => self.nav_action(nav::Action::Reopen { tab_id: None }),
            A::PresenterBack => self.nav_action(nav::Action::Navigate {
                direction: nav::Direction::Back,
            }),
            A::PresenterForward => self.nav_action(nav::Action::Navigate {
                direction: nav::Direction::Forward,
            }),
            _ => {}
        }
        true
    }
    pub(crate) fn submit_tabs(&mut self, request: crate::presenter_tabs::Request) {
        if !self.presenter_ready()
            || self.shell_mode != shell::Mode::Presenter
            || self.draft_dirty()
        {
            return;
        }
        self.report(move |model| model.apply_tabs(request));
    }

    pub(crate) fn heartbeat_suppressed(&self) -> bool {
        self.heartbeat.suppressed()
    }
    pub(crate) fn rearm_heartbeat(&mut self) {
        if !self.blocked() {
            self.heartbeat.rearm(Instant::now());
        }
    }

    fn sync_heartbeat(&mut self, now: Instant) {
        let active = (!self.stop_requested
            && !self.failed
            && self.reconcile_required.is_none()
            && self.player_window.as_ref().is_some_and(|p| {
                p.valid.load(Ordering::Acquire)
                    && p.authorized.load(Ordering::Acquire)
                    && p.published.load(Ordering::Acquire)
            })
            && self
                .output_ticket
                .is_some_and(|t| self.output_policy.publication(t) == OutputDecision::Show)
            && self.model.has_accepted_player_frame())
        .then(|| {
            let status = self.model.presenter.as_ref()?;
            if status.status == Playback::Stopped {
                return None;
            }
            Some((
                crate::presenter_heartbeat::Guard {
                    host_generation: self.generation,
                    campaign_id: status.campaign_id.clone(),
                    presentation_revision: status.presentation_revision,
                },
                status.elapsed_ms,
            ))
        })
        .flatten();
        self.heartbeat.sync(active, now);
    }

    fn submit_camera(&mut self, now: Instant) -> bool {
        if self.blocked()
            || self
                .model
                .active_map
                .as_ref()
                .is_some_and(|map| map.canvas.gesture_active())
        {
            return false;
        }
        if let Err(error) = self.sync_camera_queue() {
            self.reconcile_required = Some(error.clone());
            self.model.status = error;
            self.model.blank_player();
            self.close_player_ui();
            return false;
        }
        let Some(prior) = self.model.workspace.clone() else {
            return false;
        };
        let Some(scope) = self.camera_scope() else {
            return false;
        };
        let Ok(accepted) = CameraAccepted::from_status(scope.clone(), &prior) else {
            return false;
        };
        let Some(queue) = self.camera_queue.as_mut() else {
            return false;
        };
        let attempt = match queue.begin(&accepted, now, false) {
            Ok(Some(attempt)) => attempt,
            Ok(None) => {
                self.model.pending_camera = None;
                return false;
            }
            Err(error) => {
                self.reconcile_required = Some(error.clone());
                self.model.status = error;
                self.model.blank_player();
                self.close_player_ui();
                return false;
            }
        };
        let sent = attempt.clone();
        let guard = self.guard();
        // Workspace-only serial write: no clone of campaign, map, canvas,
        // GM/player raster or draft. Return only exact WorkspaceStatus.
        let task = Task {
            model: Model::empty(),
            operation: Box::new(move |m| {
                let ack = m.host()?.workspace_apply(&prior, sent.action())?;
                if let Err(error) = sent.validate_ack(&prior, &ack) {
                    m.host()?
                        .require_reconcile("workspace.apply camera checkpoint");
                    return Err(error);
                }
                m.camera_ack = Some(ack);
                Ok(())
            }),
            stopping: false,
            submitted_preview: self.model.preview_mode,
        };
        let result = self.worker.as_mut().map(|w| w.submit(guard, task));
        if matches!(result, Some(Ok(_))) {
            if let Some(map) = self.model.active_map.as_mut() {
                map.canvas.cancel_non_camera_gesture();
            }
            self.camera_pending = Some(attempt);
            self.model.status =
                "Checkpointing GM map camera… continue zooming or middle-dragging.".into();
            true
        } else {
            if let Some(queue) = self.camera_queue.as_mut() {
                let _ = queue.not_admitted(&scope, &attempt);
            }
            if !matches!(result, Some(Err(SubmitError::Busy | SubmitError::Starting))) {
                self.fail_closed("Camera host worker unavailable; no request retried.".into());
            }
            false
        }
    }
    fn rollback_camera(&mut self, scope: &CameraScope, camera: Camera) {
        self.model.pending_camera = None;
        if self.camera_scope().as_ref() == Some(scope)
            && let Some(map) = self.model.active_map.as_mut()
        {
            map.canvas.cancel();
            map.canvas.set_camera(camera);
        }
    }
    fn camera_fault(&mut self, attempt: &CameraAttempt, error: String, dead: bool) {
        let scope = &attempt.accepted.scope;
        let camera = self
            .camera_queue
            .as_mut()
            .and_then(|q| q.fault(scope, attempt).ok())
            .map_or(attempt.accepted.camera(), |r| r.camera);
        self.rollback_camera(scope, camera);
        if dead {
            self.fail_closed(error);
        } else {
            self.reconcile_required = Some(error.clone());
            self.model.status = error;
            self.model.blank_player();
            self.close_player_ui();
        }
    }
    fn adopt_camera(
        &mut self,
        attempt: CameraAttempt,
        ticket: crate::host_worker::Ticket,
        mut outcome: Outcome,
    ) {
        let mut submitted = ticket.guard;
        let current = self.guard();
        submitted.draft_generation = current.draft_generation;
        let scope = attempt.accepted.scope.clone();
        if submitted != current || self.camera_scope().as_ref() != Some(&scope) {
            self.camera_fault(
                &attempt,
                "Stale camera host/mount guard; no automatic retry.".into(),
                true,
            );
            return;
        }
        if outcome.uncertain.is_some() || outcome.unavailable.is_some() {
            self.camera_fault(
                &attempt,
                "Camera checkpoint outcome uncertain; no automatic retry.".into(),
                true,
            );
            return;
        }
        let unknown_rejection = outcome.rejection.as_ref().is_some_and(|e| {
            !matches!(
                e.data
                    .as_ref()
                    .and_then(|d| d.get("code"))
                    .and_then(serde_json::Value::as_str),
                Some("validation" | "storage")
            )
        });
        if outcome.unrecognized_ack.is_some() || unknown_rejection {
            self.camera_fault(&attempt,"Camera checkpoint acknowledgement or revision differs; refresh explicitly, no retry.".into(),false);
        } else if let Some(error) = outcome.error {
            // Known unchanged rejection/before-send error. Roll back even
            // newer queued desire, never automatically replay it.
            let rolled = self
                .camera_queue
                .as_mut()
                .and_then(|q| q.rejected(&scope, &attempt).ok());
            if let Some(rolled) = rolled {
                self.rollback_camera(&scope, rolled.camera);
                self.model.status =
                    format!("Camera checkpoint rejected; restored accepted view. {error}");
            } else {
                self.camera_fault(
                    &attempt,
                    "Camera rejection no longer matches the exact attempt.".into(),
                    false,
                );
            }
        } else if let (Some(prior), Some(ack)) = (
            self.model.workspace.as_ref(),
            outcome.model.camera_ack.take(),
        ) {
            match self
                .camera_queue
                .as_mut()
                .ok_or("Missing camera queue.".to_owned())
                .and_then(|q| q.accept(&scope, &attempt, prior, &ack))
            {
                Ok(adoption) => {
                    let queue = self.camera_queue.as_ref().expect("accepted camera queue");
                    self.model.workspace = Some(ack);
                    self.model.pending_camera =
                        queue.pending_camera().map(|camera| PendingCamera {
                            scope: scope.clone(),
                            camera,
                        });
                    // Never replace/reset the local canvas, even a pan whose
                    // release hasn't emitted another desired generation yet.
                    self.model.status = match adoption {
                        camera_checkpoint::Adoption::KeepLiveCanvas => {
                            "GM camera checkpoint accepted."
                        }
                        camera_checkpoint::Adoption::KeepLiveCanvasAndPending => {
                            "GM camera accepted; latest local view queued."
                        }
                    }
                    .into();
                }
                Err(error) => self.camera_fault(&attempt, error, false),
            }
        } else {
            self.camera_fault(
                &attempt,
                "Missing exact camera acknowledgement; refresh explicitly.".into(),
                false,
            );
        }
        if self.stop_requested {
            self.submit_stop();
            return;
        }
        if !self.busy() {
            if let Some(decision) = self.deferred_confirm.take() {
                self.confirm_pending(decision);
            } else if let Some(quit) = self.deferred_exit.take() {
                self.request_exit(quit);
            }
        }
    }

    fn submit_directory_checkpoint(&mut self) -> bool {
        let Some(scroll) = self
            .directory_scroll
            .borrow()
            .values()
            .min_by_key(|s| s.due)
            .cloned()
        else {
            return false;
        };
        if !self.directory_scope_current(&scroll.scope) {
            self.directory_scroll
                .borrow_mut()
                .remove(&scroll.scope.pane_id);
            self.directory_pane_epochs
                .borrow_mut()
                .remove(&scroll.scope.pane_id);
            self.directory_observer_scope
                .borrow_mut()
                .remove(&scroll.scope.pane_id);
            self.model.status =
                "Stale directory scroll discarded; navigate again explicitly.".into();
            return true;
        }
        let Some(prior) = self.workspace.clone() else {
            return false;
        };
        let sent = scroll.clone();
        let guard = self.guard();
        let task = Task {
            model: Model::empty(),
            operation: Box::new(move |m| {
                m.workspace = Some(sent.apply(&prior, m.host()?)?);
                Ok(())
            }),
            stopping: false,
            submitted_preview: self.model.preview_mode,
        };
        let result = self.worker.as_mut().map(|w| w.submit(guard, task));
        if matches!(result, Some(Ok(_))) {
            self.directory_scroll
                .borrow_mut()
                .remove(&scroll.scope.pane_id);
            self.directory_checkpoint_pending = Some(scroll);
            true
        } else {
            false
        }
    }
    fn adopt_directory_checkpoint(
        &mut self,
        sent: DirectoryScroll,
        ticket: crate::host_worker::Ticket,
        mut outcome: Outcome,
    ) {
        let mut submitted = ticket.guard;
        let current = self.guard();
        submitted.draft_generation = current.draft_generation;
        if submitted != current
            || !self.directory_scope_current(&sent.scope)
            || outcome.uncertain.is_some()
            || outcome.unavailable.is_some()
            || outcome.unrecognized_ack.is_some()
        {
            self.directory_scroll.borrow_mut().clear();
            self.fail_closed(
                "Directory scroll outcome uncertain or stale; no automatic retry.".into(),
            );
            return;
        }
        if let Some(error) = outcome.error {
            self.directory_scroll
                .borrow_mut()
                .remove(&sent.scope.pane_id);
            self.directory_pane_epochs
                .borrow_mut()
                .remove(&sent.scope.pane_id);
            self.directory_observer_scope
                .borrow_mut()
                .remove(&sent.scope.pane_id);
            self.model.status =
                format!("Directory scroll rejected; restored accepted position. {error}");
        } else if let Some(ack) = outcome.model.workspace.take() {
            // A direct wheel event during the serial local checkpoint still
            // belongs to this exact mount; rebase only after verified ack.
            for next in self.directory_scroll.borrow_mut().values_mut() {
                if next.scope.workspace_revision == sent.scope.workspace_revision
                    && self.directory_scope_current(&next.scope)
                {
                    next.scope.workspace_revision = ack.workspace_revision;
                }
            }
            // Retire callbacks capturing the old revision immediately, before
            // the next render. Keep their mount identity so other panes do not
            // remount and a current queued offset survives this accepted write.
            for scope in self.directory_observer_scope.borrow_mut().values_mut() {
                if scope.workspace_revision == sent.scope.workspace_revision
                    && self.directory_scope_current(scope)
                {
                    scope.workspace_revision = ack.workspace_revision;
                }
            }
            self.model.workspace = Some(ack);
        } else {
            self.fail_closed("Missing directory scroll acknowledgement.".into());
            return;
        }
        if self.stop_requested {
            self.submit_stop();
            return;
        }
        if let Some(decision) = self.deferred_confirm.take() {
            self.confirm_pending(decision);
        } else if let Some(quit) = self.deferred_exit.take() {
            self.request_exit(quit);
        }
    }

    fn submit_heartbeat(&mut self, now: Instant) -> bool {
        let Some(attempt) = self.heartbeat.take_due(now) else {
            return false;
        };
        let request = attempt.request();
        let guard = self.guard();
        // Unlike compound authoring operations, heartbeat carries only
        // compact metadata. Never clone public rasters or accepted drafts.
        let task = Task {
            model: Model::empty(),
            operation: Box::new(move |m| {
                m.heartbeat_ack = Some(m.host()?.heartbeat(&request)?);
                Ok(())
            }),
            stopping: false,
            submitted_preview: self.model.preview_mode,
        };
        let result = self
            .worker
            .as_mut()
            .map(|worker| worker.submit(guard, task));
        if let Some(Ok(ticket)) = result {
            self.heartbeat_pending = Some(HeartbeatPending {
                ticket,
                attempt,
                path: self.active_path.clone(),
                mode_generation: self.mode_generation,
            });
            true
        } else {
            self.heartbeat.rejected(&attempt);
            self.model.status =
                "Presentation time checkpoint not submitted; automatic heartbeat suspended.".into();
            false
        }
    }

    fn adopt_heartbeat(
        &mut self,
        attempt: crate::presenter_heartbeat::Attempt,
        ticket: crate::host_worker::Ticket,
        mut outcome: Outcome,
    ) {
        use crate::presenter_heartbeat::Accepted;
        let mut submitted = ticket.guard;
        let current = self.guard();
        submitted.draft_generation = current.draft_generation;
        if submitted != current {
            self.fail_closed("Stale heartbeat host/campaign guard; output cleared.".into());
            return;
        }
        if outcome.uncertain.is_some()
            || outcome.unavailable.is_some()
            || outcome.unrecognized_ack.is_some()
        {
            self.heartbeat.rejected(&attempt);
            self.fail_closed(
                "Presentation heartbeat outcome uncertain; output cleared. No automatic retry."
                    .into(),
            );
            return;
        }
        if let Some(error) = outcome.error {
            self.heartbeat.rejected(&attempt);
            self.model.status = format!(
                "Presentation time checkpoint failed: {error}. Automatic heartbeat suspended until Presenter changes."
            );
        } else if let Some(ack) = outcome.model.heartbeat_ack.take() {
            match self.heartbeat.accept(&attempt, ack, Instant::now()) {
                Accepted::Elapsed { elapsed_ms, .. } => {
                    if let Some(status) = self.model.presenter.as_mut() {
                        status.elapsed_ms = elapsed_ms;
                    }
                }
                Accepted::Stale => {}
                Accepted::InvalidAck => {
                    self.fail_closed("Invalid heartbeat acknowledgement; output cleared.".into());
                    return;
                }
            }
        } else {
            self.fail_closed("Missing heartbeat acknowledgement; output cleared.".into());
            return;
        }
        if self.stop_requested {
            self.submit_stop();
            return;
        }
        if let Some(decision) = self.deferred_confirm.take() {
            self.confirm_pending(decision);
        } else if let Some(quit) = self.deferred_exit.take() {
            self.request_exit(quit);
        }
    }

    pub fn submit_layer_request(&mut self, request: LayerRequest) {
        if self.blocked() {
            return;
        }
        let Some(guard) = self.model.layer_guard() else {
            self.model.status = "Presenter state unavailable.".into();
            return;
        };
        if !request.matches(&guard) {
            self.model.status = "Presenter control is stale; use the current accepted view.".into();
            return;
        }
        if let Err(error) = self.model.validate_layer_sources(&request.action) {
            self.model.status = error;
            return;
        }
        let tick = matches!(request.action, LayerAction::TickHint {});
        let operation = Box::new(move |m: &mut Model| m.apply_layers(request));
        let result = if tick {
            self.submit_inner_mode(operation, false, true, true)
        } else {
            self.submit(operation, false)
        };
        match result {
            Ok(()) => {
                if tick {
                    self.hint_tick_pending = Some(guard);
                } else {
                    self.hint_tick_failed = None;
                }
            }
            Err(error) => {
                if tick {
                    self.hint_tick_failed = Some(guard);
                }
                self.model.status = error;
            }
        }
    }

    pub(crate) fn monitor_identity(display: &rune::Display) -> MonitorId {
        match display.native_id() {
            Some(rune::NativeDisplayId::X11Crtc(id)) => MonitorId::X11Crtc(id),
            Some(rune::NativeDisplayId::X11Output(id)) => MonitorId::X11Output(id),
            Some(rune::NativeDisplayId::Windows(id)) => MonitorId::Windows(id),
            Some(rune::NativeDisplayId::MacOS(id)) => MonitorId::MacOs(id),
            Some(rune::NativeDisplayId::Wayland(id)) => MonitorId::Wayland(id),
            None => MonitorId::Unknown,
        }
    }
    pub(crate) fn display_choices(displays: &[rune::Display]) -> Vec<DisplayChoice> {
        displays
            .iter()
            .map(|d| DisplayChoice {
                monitor: Monitor {
                    id: Self::monitor_identity(d),
                    origin: d.position,
                    size: d.size,
                    scale: d.scale,
                },
                name: d.name.clone().unwrap_or_else(|| "Unnamed display".into()),
                primary: d.primary,
            })
            .collect()
    }
    fn monitor_inventory(&self) -> Vec<Monitor> {
        self.output_displays
            .iter()
            .map(|d| d.monitor.clone())
            .collect()
    }
    pub(crate) fn output_displays(&self) -> &[DisplayChoice] {
        &self.output_displays
    }
    pub(crate) fn output_policy(&self) -> &Output {
        self.output_policy.output()
    }
    pub(crate) fn output_label(&self) -> &'static str {
        match self.output_policy.output() {
            Output::Windowed => "Output: Windowed",
            Output::Projector(_) => "Output: Projector",
            Output::Unavailable => "Output: Unavailable",
        }
    }
    pub(crate) fn output_notice(&self) -> Option<&str> {
        self.output_notice.as_deref()
    }
    pub(crate) fn output_selectable(&self) -> bool {
        !self.blocked() && !self.model.active() && self.output_ticket.is_none()
    }
    pub(crate) fn can_choose_monitor(&self, target: &Monitor) -> bool {
        self.output_selectable() && Policy::matches_unique(target, &self.monitor_inventory())
    }
    pub(crate) fn toggle_output_controls(&mut self) {
        self.refresh_displays();
        self.show_output_controls = !self.show_output_controls;
    }
    pub(crate) fn choose_windowed_output(&mut self) {
        if !self.output_selectable() {
            return;
        }
        if let Err(e) = self.output_policy.choose_windowed() {
            self.model.status = e.into();
            return;
        }
        self.show_output_controls = false;
        self.output_notice = None;
        self.model.status = "Windowed preview selected explicitly.".into();
    }
    pub(crate) fn choose_projector_output(&mut self, target: Monitor) {
        if !self.output_selectable() {
            return;
        }
        self.refresh_displays();
        let monitors = self.monitor_inventory();
        if let Err(e) = self.output_policy.choose_projector(target, &monitors) {
            self.model.status = e.into();
            return;
        }
        self.show_output_controls = false;
        self.output_notice = None;
        self.model.status="Projector selected. Actual placement must verify before Play. Press Escape on projector to Stop.".into();
    }
    pub(crate) fn display_event(
        &mut self,
        choices: Vec<DisplayChoice>,
        removed: Option<MonitorId>,
    ) {
        let before = self.output_policy.output().clone();
        self.output_displays = choices;
        let removal = removed.map(|id| self.output_policy.removed(id));
        let decision = self.output_policy.topology(&self.monitor_inventory());
        if removal == Some(OutputDecision::Stop) || decision == OutputDecision::Stop {
            self.projector_failure(
                "Selected projector disconnected or changed. Choose output again.",
            );
        } else if before != *self.output_policy.output()
            && matches!(self.output_policy.output(), Output::Unavailable)
        {
            self.output_notice =
                Some("Selected projector is unavailable; choose output again.".into());
        }
    }
    fn refresh_displays(&mut self) {
        self.display_event(Self::display_choices(&rune::displays()), None);
    }
    fn projector_failure(&mut self, message: &str) {
        let _ = self.output_policy.fail_target();
        self.output_notice = Some(message.into());
        self.request_stop();
    }

    pub fn present(&mut self, action: PresenterAction) {
        if matches!(action, PresenterAction::Stop) {
            if self.presenter_action_enabled(action) {
                self.request_stop();
            }
            return;
        }
        if self.palette.is_some()
            || self.settings.is_some()
            || !self.presenter_action_enabled(action)
        {
            return;
        }
        if !matches!(action, PresenterAction::Play) || self.output_ticket.is_some() {
            self.report(move |m| m.present(action));
            return;
        }
        self.refresh_displays();
        if matches!(self.output_policy.output(), Output::Projector(_))
            && (self.active_path.is_none() || self.model.presenter.is_none())
        {
            self.model.status="Save/open a campaign with an accepted Presenter checkpoint before starting projector output.".into();
            return;
        }
        let monitors = self.monitor_inventory();
        let ticket = match self.output_policy.start(&monitors) {
            Ok(t) => t,
            Err(e) => {
                self.model.status = e.into();
                return;
            }
        };
        self.output_ticket = Some(ticket);
        let target = match self.output_policy.output() {
            Output::Projector(target) => Some(target.clone()),
            _ => None,
        };
        if let Some(target) = target {
            // No public frame or cache is supplied until actual placement
            // verifies and the subsequent guarded Play is acknowledged.
            let startup = match Startup::new(target.clone(), Instant::now()) {
                Ok(s) => s,
                Err(e) => {
                    self.projector_failure(e);
                    return;
                }
            };
            self.create_projector_window(ticket, target);
            self.projector_start = Some(ProjectorStart {
                ticket,
                guard: self.guard(),
                startup,
            });
            self.model.status = "Verifying selected projector (blank output)…".into();
            if let Some(wake) = &self.waker {
                wake();
            }
        } else if let Err(error) = self.submit(Box::new(move |m| m.present(action)), false) {
            self.close_player_ui();
            self.model.status = error;
        }
    }
    fn request_stop(&mut self) {
        self.settings = None;
        self.sidebar_drag = None;
        self.cancel_docking();
        if let Some(map) = self.model.active_map.as_mut() {
            map.canvas.cancel_pan();
        }
        self.recovery_view.invalidate();
        self.cancel_display_pointer();
        self.heartbeat.sync(None, Instant::now());
        self.picker_epoch = self.picker_epoch.wrapping_add(1);
        self.close_player_ui();
        if self.starting {
            return;
        }
        self.stop_requested = true;
        self.model.status = "Player cleared immediately. Waiting for authoritative Stop…".into();
        if !self.busy() {
            self.submit_stop();
        }
    }
    fn submit_stop(&mut self) {
        if self.failed {
            self.model.status =
                "Player cleared; host unavailable, Stop outcome not confirmed.".into();
            return;
        }
        let reconcile = self.reconcile_required.is_some();
        if reconcile && self.model.npc_draft_dirty() {
            self.recovery_draft = Some(self.model.description.text.clone());
        }
        if let Err(error) = self.submit(
            Box::new(move |m| {
                if reconcile {
                    // Valid but unsupported mutation acknowledgement may have
                    // changed campaign identity. Query the owned host first,
                    // preserve the local draft, then guard Stop by accepted ID.
                    let snapshot = m.host()?.inspect()?;
                    let switched = m.campaign.as_ref().map(|c| &c.id)
                        != snapshot.campaign.as_ref().map(|c| &c.id);
                    m.accept_snapshot(snapshot, switched);
                }
                m.stop_if_active()
            }),
            true,
        ) {
            self.model.status = format!("Player cleared; Stop not confirmed: {error}");
        }
    }
    pub fn confirm_pending(&mut self, decision: Decision) {
        if matches!(self.model.pending, Some(PendingAction::Close))
            && !matches!(decision, Decision::Cancel)
            && (self.model.active() || self.player_window.is_some())
        {
            self.model.status = "Stop the presentation before closing the campaign.".into();
            return;
        }
        if matches!(decision, Decision::Save)
            && (self.dossier.is_dirty() || !self.npc_artwork_slots.is_empty())
        {
            self.model.status =
                "Cancel this prompt and apply or cancel the whole dossier draft before Save."
                    .into();
            return;
        }
        if matches!(decision, Decision::Save) && self.map_tools.is_dirty() {
            self.model.status = "Confirm or cancel the display-tool draft before saving.".into();
            return;
        }
        if matches!(decision, Decision::Save) && self.map_editor.ghost().is_some() {
            self.model.status =
                "Confirm or cancel the map placement explicitly before saving.".into();
            return;
        }
        if self.busy() || self.dialog_pending() {
            return;
        }
        if matches!(decision, Decision::Cancel) {
            self.model.pending = None;
            self.deferred_exit = None;
            self.deferred_confirm = None;
            self.confirmed_exit_after_stop = None;
            self.model.status = "Canceled. Working changes retained.".into();
            return;
        }
        if self.failed
            || self.reconcile_required.is_some()
            || self.editor_conflict.is_some()
            || self.recovery_draft.is_some()
        {
            if matches!(decision, Decision::Discard)
                && let Some(PendingAction::Exit { quit }) = self.model.pending
            {
                if self.failed {
                    self.model.exit_ready = Some(quit);
                } else {
                    self.confirmed_exit_after_stop = Some(quit);
                    self.request_stop();
                }
            } else {
                self.model.status="Host unavailable or needs reconciliation; cannot save. Preserve working changes or explicitly discard and close.".into();
            }
            return;
        }
        if matches!(self.model.pending, Some(PendingAction::Exit { .. }))
            && (self.model.active() || self.player_window.is_some())
        {
            // Confirmed close clears output first; after authoritative Stop
            // the original save/discard choice continues without prompting again.
            self.deferred_confirm = Some(decision);
            self.request_stop();
            return;
        }
        let submission = if matches!(decision, Decision::Save) {
            if let Err(error) = self.model.validate_save_target() {
                self.model.status = error;
                return;
            }
            match self.candidate_editor_for_confirmation(true) {
                Ok(s) => s,
                Err(error) => {
                    self.model.status = error;
                    return;
                }
            }
        } else {
            None
        };
        self.report(move |m| {
            if matches!(decision, Decision::Save) {
                m.check_save_destination()?;
            }
            if let Some(submission) = submission {
                m.apply_editor(submission)?;
            }
            m.confirm_pending(decision)
        });
    }
    pub fn request_exit(&mut self, quit: bool) -> bool {
        // Settings is local display only, not an exit confirmation. Native
        // window close must retain ordinary dirty/Stop/deferred exit policy.
        self.settings = None;
        if self.dialog_pending() {
            self.model.status =
                "Dismiss the file dialog, then close again; working changes retained.".into();
            return false;
        }
        if self.failed
            || self.reconcile_required.is_some()
            || self.editor_conflict.is_some()
            || self.recovery_draft.is_some()
            || !self.retired_host_texts.is_empty()
        {
            // Retained text or an uncertain mutation must not be silently
            // discarded even if the last accepted snapshot was clean.
            self.model.pending = Some(PendingAction::Exit { quit });
            self.model.status = "Review retained changes or uncertain host outcome before closing. Discard explicitly or cancel.".into();
            return false;
        }
        if self.busy() || self.stop_requested {
            self.deferred_exit = Some(quit);
            if !self.starting {
                self.request_stop();
            }
            return false;
        }
        if !self.dirty() && (self.model.active() || self.player_window.is_some()) {
            self.deferred_exit = Some(quit);
            self.request_stop();
            return false;
        }
        self.report(move |m| {
            let _ = m.request_exit(quit);
            Ok(())
        });
        false
    }
    pub fn on_close(&mut self) {
        self.close_player_ui();
        if let Some(worker) = &mut self.worker {
            worker.shutdown();
        }
    }
    pub fn discard_draft(&mut self) {
        if !self.blocked() {
            self.discard_external_draft();
        }
    }
    pub fn cancel_map_move(&mut self) {
        if !self.blocked() {
            self.model.cancel_map_move();
        }
    }
    pub fn map_event(&mut self, event: CanvasEvent) {
        if self.blocked() {
            return;
        }
        match event {
            CanvasEvent::CameraChanged(camera) => {
                if let Some(scope) = self.camera_scope()
                    && let Err(error) = self.record_camera(&scope, camera, Instant::now())
                {
                    self.model.status = error;
                }
            }
            CanvasEvent::TokenPreviewRequested(_) => self.report(move |m| m.map_event(event)),
            _ => self.model.report(|m| m.map_event(event)),
        }
    }
    pub fn fit_map(&mut self) {
        if self.camera_input_allowed()
            && let Some(scope) = self.camera_scope()
            && let Some(event) = self.model.active_map.as_mut().and_then(|m| m.canvas.fit())
        {
            self.camera_canvas_event(&scope, event);
        }
    }
    pub fn zoom_map(&mut self, factor: f64) {
        if self.camera_input_allowed()
            && let Some(scope) = self.camera_scope()
            && let Some(map) = self.model.active_map.as_mut()
        {
            let mut camera = map.canvas.camera();
            camera.zoom *= factor;
            if let Some(event) = map.canvas.set_camera(camera) {
                self.camera_canvas_event(&scope, event);
            }
        }
    }
    pub fn preview_split_resize(&mut self, split_id: Id, ratio: f32, tx: &mut Tx) {
        if self.blocked() {
            return;
        }
        if self
            .model
            .pending_resize
            .as_ref()
            .is_some_and(|p| p.split_id != split_id)
        {
            self.report(Model::flush_workspace_resize);
            return;
        }
        self.model.preview_split_resize(split_id, ratio);
        tx.wake_after(Duration::from_millis(150));
    }
    fn close_player_ui(&mut self) {
        self.output_policy.stop();
        self.output_ticket = None;
        self.projector_start = None;
        if let Some(connection) = self.player_window.take() {
            connection.valid.store(false, Ordering::Release);
            connection.authorized.store(false, Ordering::Release);
            connection.published.store(false, Ordering::Release);
            connection.app.update(|p, _| p.clear());
            connection.window.hide_now();
            connection.window.close();
        }
    }

    fn create_projector_window(&mut self, ticket: OutputTicket, target: Monitor) {
        let closed = Arc::new(AtomicBool::new(false));
        let valid = Arc::new(AtomicBool::new(true));
        let authorized = Arc::new(AtomicBool::new(false));
        let published = Arc::new(AtomicBool::new(false));
        let placement_lost = Arc::new(AtomicBool::new(false));
        let player_closed = closed.clone();
        let player_valid = valid.clone();
        let player_authorized = authorized.clone();
        let player_published = published.clone();
        let player_lost = placement_lost.clone();
        let wake_gm = self.waker.clone();
        let player_target = target.clone();
        let full_size_blank_drawn = Arc::new(AtomicBool::new(false));
        let drawn = full_size_blank_drawn.clone();
        let player_drawn = full_size_blank_drawn.clone();
        let drawn_target = target.clone();
        let drawn_wake = self.waker.clone();
        let drawn_hint_alpha = Arc::new(AtomicU32::new(f32::NAN.to_bits()));
        let player_hint_alpha = drawn_hint_alpha.clone();
        let size = (target.size.0.min(720), target.size.1.min(520));
        let spec = AppSpec {
            on_key: Some(PlayerWindow::escape),
            poll: Some(PlayerWindow::poll_hint),
            ..AppSpec::new(
                "Player projector",
                (720., 520.),
                PlayerWindow::default,
                player_view,
            )
        };
        let app = App::new(spec)
            .window_options(rune::WindowOptions {
                borderless: true,
                position: Some(target.origin),
                physical_size: Some(size),
                min_size: Some((0., 0.)),
                resizable: false,
                ..Default::default()
            })
            .init(move || PlayerWindow {
                drawn_hint_alpha: Some(player_hint_alpha),
                projector_target: Some(player_target),
                output_valid: Some(player_valid),
                output_authorized: Some(player_authorized),
                output_published: Some(player_published),
                placement_lost: Some(player_lost),
                full_size_blank_drawn: Some(player_drawn),
                closed: Some(player_closed),
                wake_gm,
                ..Default::default()
            })
            .on_frame_drawn(move |rt| {
                PlayerWindow::record_drawn(rt);
                // Rune has submitted a real opaque blank frame covering the
                // complete target at its actual scale. A resize observation
                // alone may precede swapchain repaint on X11.
                let full = rt.elements().iter().any(|el| {
                    el.key.as_deref() == Some("projector-black")
                        && el.rect[0].abs() < 0.5
                        && el.rect[1].abs() < 0.5
                        && (f64::from(el.rect[2]) * drawn_target.scale
                            - f64::from(drawn_target.size.0))
                        .abs()
                            <= 1.0
                        && (f64::from(el.rect[3]) * drawn_target.scale
                            - f64::from(drawn_target.size.1))
                        .abs()
                            <= 1.0
                });
                if full
                    && !drawn.swap(true, Ordering::AcqRel)
                    && let Some(wake) = &drawn_wake
                {
                    wake();
                }
            })
            .on_placement(PlayerWindow::projector_placement)
            .on_close(|p, _| p.signal_close());
        let handle = app.handle();
        let window = rune::open_window(WindowSpec::from_app("player", app));
        self.player_window = Some(PlayerConnection {
            app: handle,
            window,
            closed,
            ticket,
            valid,
            authorized,
            published,
            placement_lost,
            full_size_blank_drawn,
            drawn_hint_alpha,
        });
    }

    fn actual_placement(&self) -> Observation {
        let Some(connection) = &self.player_window else {
            return Observation::Unavailable;
        };
        if connection.closed.load(Ordering::Acquire) {
            return Observation::Unavailable;
        }
        let (Some(display), Some(placement)) =
            (connection.window.display(), connection.window.placement())
        else {
            return Observation::Pending;
        };
        if display.scale != placement.scale
            || placement.display != Some((display.position, display.size))
        {
            return Observation::Unavailable;
        }
        Observation::Placed(Placement {
            monitor: Self::monitor_identity(&display),
            content_origin: placement.content_position,
            content_size: placement.content_size,
            full_screen: placement.full_screen,
            minimized: placement.minimized,
        })
    }

    /// Called before worker adoption and on bounded native wake-ups, including
    /// while the serial worker is busy. No requested position is trusted.
    fn check_projector(&mut self, tx: &mut Tx) -> bool {
        if !matches!(self.output_policy.output(), Output::Projector(_)) {
            return false;
        }
        self.refresh_displays();
        if !matches!(self.output_policy.output(), Output::Projector(_)) {
            return true;
        }
        let Some(ticket) = self.output_ticket else {
            return false;
        };
        tx.wake_after(Duration::from_millis(150));
        if self
            .player_window
            .as_ref()
            .is_some_and(|p| p.placement_lost.load(Ordering::Acquire))
        {
            self.projector_failure(
                "Projector fullscreen or placement was lost. Choose output again.",
            );
            return true;
        }
        if self
            .player_window
            .as_ref()
            .is_some_and(|p| p.closed.load(Ordering::Acquire))
        {
            // Escape/system close is an intentional Stop, not monitor invalidation.
            self.stop_from_player_close = true;
            self.request_stop();
            return true;
        }
        let actual = self.actual_placement();
        if let Some(mut pending) = self.projector_start.take() {
            if pending.ticket != ticket || pending.guard != self.guard() {
                self.projector_failure("Projector start guard changed; output cleared.");
                return true;
            }
            let drawn = self
                .player_window
                .as_ref()
                .is_some_and(|p| p.full_size_blank_drawn.load(Ordering::Acquire));
            match pending.startup.observe(actual, Instant::now(), drawn) {
                StartupAction::Wait => {
                    self.projector_start = Some(pending);
                    false
                }
                StartupAction::EnterFullscreen => {
                    if let Some(connection) = &self.player_window {
                        connection.app.update(|_, tx| tx.set_full_screen(true));
                    }
                    self.projector_start = Some(pending);
                    true
                }
                StartupAction::Confirmed => {
                    if self
                        .output_policy
                        .observe(ticket, actual, &self.monitor_inventory())
                        != OutputDecision::Show
                    {
                        self.projector_failure("Projector placement could not be verified.");
                        return true;
                    }
                    // Monitor authorization precedes the first public pixels.
                    // A placement callback during the Play acknowledgement
                    // interval must revoke the gate even while still blank.
                    let Some(connection) = &self.player_window else {
                        self.projector_failure("Projector window closed during startup.");
                        return true;
                    };
                    if !connection.valid.load(Ordering::Acquire) {
                        self.projector_failure("Projector authorization expired during startup.");
                        return true;
                    }
                    connection.authorized.store(true, Ordering::Release);
                    // No handshake remains to mark the UI busy. Submit the
                    // original explicit Play with the still-current guard.
                    if let Err(error) =
                        self.submit(Box::new(|m| m.present(PresenterAction::Play)), false)
                    {
                        self.projector_failure(&format!(
                            "Projector Play could not be submitted: {error}"
                        ));
                    }
                    true
                }
                StartupAction::Failed => {
                    self.projector_failure(
                        "Projector placement timed out. No content published; choose output again.",
                    );
                    true
                }
            }
        } else if self
            .output_policy
            .observe(ticket, actual, &self.monitor_inventory())
            != OutputDecision::Show
        {
            self.projector_failure(
                "Projector fullscreen or placement was lost. Choose output again.",
            );
            true
        } else {
            false
        }
    }

    fn adopt_player_ui(&mut self) {
        if self.stop_requested || self.failed || self.reconcile_required.is_some() {
            self.close_player_ui();
            return;
        }
        if self.projector_start.is_some() {
            return;
        }
        let Some(ticket) = self.output_ticket else {
            // Only a deliberate Play can authorize an independent window.
            self.close_player_ui();
            return;
        };
        if matches!(self.output_policy.output(), Output::Projector(_)) {
            self.refresh_displays();
            if self.stop_requested || self.output_ticket != Some(ticket) {
                return;
            }
            let actual = self.actual_placement();
            if self
                .output_policy
                .observe(ticket, actual, &self.monitor_inventory())
                != OutputDecision::Show
            {
                self.projector_failure(
                    "Projector placement changed before publication. Choose output again.",
                );
                return;
            }
        }
        let Some(projection) = self.model.player.as_ref() else {
            let active = self.model.active();
            self.close_player_ui();
            if active {
                self.request_stop();
            }
            return;
        };
        if self.output_policy.publication(ticket) != OutputDecision::Show {
            return;
        }
        if matches!(self.output_policy.output(), Output::Projector(_)) && projection.frame.is_none()
        {
            self.projector_failure(
                "Player projection unavailable; projector cleared. Choose output again.",
            );
            return;
        }
        let frame = projection.frame.clone();
        let raster = projection.raster.as_ref().map(|r| r.pixels().clone());
        let images = projection.images.clone();
        let hint = projection.hint;
        if let Some(connection) = &self.player_window {
            if connection.ticket != ticket
                || connection.closed.load(Ordering::Acquire)
                || !connection.valid.load(Ordering::Acquire)
            {
                return;
            }
            let valid = connection.valid.clone();
            let authorized = connection.authorized.clone();
            let published = connection.published.clone();
            connection.app.update(move |p, _| {
                if valid.load(Ordering::Acquire) && authorized.load(Ordering::Acquire) {
                    p.adopt_projection(frame, raster, images, hint);
                    published.store(true, Ordering::Release);
                }
            });
            if self.model.raise_player {
                connection.window.focus();
            }
            return;
        }
        if !self.model.raise_player || !matches!(self.output_policy.output(), Output::Windowed) {
            return;
        }
        let closed = Arc::new(AtomicBool::new(false));
        let valid = Arc::new(AtomicBool::new(true));
        let authorized = Arc::new(AtomicBool::new(true));
        let published = Arc::new(AtomicBool::new(true));
        let placement_lost = Arc::new(AtomicBool::new(false));
        let player_closed = closed.clone();
        let player_valid = valid.clone();
        let player_authorized = authorized.clone();
        let player_published = published.clone();
        let wake_gm = self.waker.clone();
        let drawn_hint_alpha = Arc::new(AtomicU32::new(f32::NAN.to_bits()));
        let player_hint_alpha = drawn_hint_alpha.clone();
        let app = App::new(AppSpec {
            poll: Some(PlayerWindow::poll_hint),
            ..AppSpec::new(
                "Player preview",
                (720., 520.),
                PlayerWindow::default,
                player_view,
            )
        })
        .init(move || {
            let mut player = PlayerWindow {
                drawn_hint_alpha: Some(player_hint_alpha),
                closed: Some(player_closed),
                wake_gm,
                output_valid: Some(player_valid),
                output_authorized: Some(player_authorized),
                output_published: Some(player_published),
                ..Default::default()
            };
            player.adopt_projection(frame, raster, images, hint);
            player
        })
        .on_frame_drawn(PlayerWindow::record_drawn)
        .on_close(|p, _| p.signal_close());
        let handle = app.handle();
        let window = rune::open_window(WindowSpec::from_app("player", app));
        self.player_window = Some(PlayerConnection {
            app: handle,
            window,
            closed,
            ticket,
            valid,
            authorized,
            published,
            placement_lost,
            full_size_blank_drawn: Arc::new(AtomicBool::new(false)),
            drawn_hint_alpha,
        });
    }

    pub(crate) fn preview_hint_opacity(&self) -> f32 {
        if self.preview_mode != PreviewMode::Live || !self.model.active() {
            return 1.;
        }
        self.player_window
            .as_ref()
            .filter(|p| p.valid.load(Ordering::Acquire) && p.published.load(Ordering::Acquire))
            .map(|p| f32::from_bits(p.drawn_hint_alpha.load(Ordering::Acquire)))
            .filter(|v| v.is_finite())
            .unwrap_or(1.)
    }

    fn fail_closed(&mut self, error: String) {
        self.visible_records.clear();
        self.comparison_pending = None;
        self.clear_image_local();
        self.image_job_request = None;
        self.image_job_ticket = None;
        self.cancel_note_media();
        if let Some(q) = self.camera_queue.take() {
            self.rollback_camera(&q.accepted().scope, q.accepted().camera());
        }
        self.camera_pending = None;
        self.directory_scroll.borrow_mut().clear();
        self.directory_checkpoint_pending = None;
        self.directory_mount_epoch
            .set(self.directory_mount_epoch.get().wrapping_add(1));
        self.model.pending_camera = None;
        if let Some(ticket) = self.pending_artwork_prepare.take() {
            self.artwork_editor.cancel_prepare(&ticket);
        }
        self.recovery_view.invalidate();
        if let Some(ticket) = self.pending_scene_prepare.take() {
            self.scene_editor.cancel_prepare(&ticket);
        }
        self.heartbeat.sync(None, Instant::now());
        self.picker_epoch = self.picker_epoch.wrapping_add(1);
        self.failed = true;
        self.starting = false;
        self.startup_pending = false;
        self.cursor_check_pending = false;
        self.restart_armed = false;
        if self.failed_host.is_none() && self.termination_monitor.is_some() {
            self.failed_host = reconciliation::FailedHost::new(
                self.generation,
                self.host_baseline
                    .as_ref()
                    .map(|b| b.cursor.host_epoch.clone()),
            )
            .ok();
        }
        self.close_player_ui();
        self.model.blank_player();
        self.model.saved_sources = None;
        self.model.saved_scene_sources = None;
        self.model.saved_map_sources = None;
        self.model.hint_deadline = None;
        if self.model.npc_draft_dirty() {
            self.recovery_draft = Some(self.model.description.text.clone());
        }
        if self.external_dirty() {
            self.editor_conflict =
                Some("Host unavailable; retained draft cannot be retried automatically.".into());
        }
        self.model.status = error;
        if let Some(worker) = &mut self.worker {
            worker.shutdown();
        }
    }
    fn adopt(&mut self, ticket: crate::host_worker::Ticket, mut outcome: Outcome) {
        if let Some(attempt) = self.comparison_pending.take() {
            self.adopt_comparison(attempt, ticket, outcome);
            return;
        }
        if let Some((worker_ticket, request)) = self.image_job_request.take() {
            if worker_ticket != ticket {
                self.fail_closed("Unmatched image worker receipt.".into());
                return;
            }
            self.adopt_image_job(request, ticket, outcome);
            return;
        }
        if let Some(pending) = self.note_media_pending.take() {
            self.adopt_note_media(pending, ticket, outcome);
            return;
        }
        if self.startup_pending {
            if ticket.guard.host_generation != self.generation {
                self.fail_closed("Stale startup acknowledgement.".into());
            } else {
                self.adopt_fresh_snapshot(outcome);
            }
            return;
        }
        if self.cursor_check_pending {
            self.cursor_check_pending = false;
            if let Some(error) = outcome.uncertain.or(outcome.unavailable.clone()) {
                self.fail_closed(error);
                return;
            }
            if ticket.guard.host_generation == self.generation
                && outcome.error.is_none()
                && outcome.unavailable.is_none()
                && outcome.unrecognized_ack.is_none()
                && let Some(baseline) = outcome.model.host_baseline_ack.take()
            {
                self.host_baseline = Some(baseline);
                self.model.status = "Host cursor caught up; no mutation or publication.".into();
            } else {
                self.close_player_ui();
                self.model.blank_player();
                self.reconcile_required =
                    Some("Host cursor cannot be reconciled with accepted state.".into());
                self.model.status = outcome
                    .error
                    .unwrap_or_else(|| "Invalid state cursor acknowledgement.".into());
            }
            if self.stop_requested {
                self.submit_stop();
            }
            return;
        }
        if let Some(sent) = self.directory_checkpoint_pending.take() {
            self.adopt_directory_checkpoint(sent, ticket, outcome);
            return;
        }
        if let Some(attempt) = self.camera_pending.take() {
            self.adopt_camera(attempt, ticket, outcome);
            return;
        }
        if let Some(pending) = self.heartbeat_pending.take() {
            if pending.ticket != ticket {
                self.fail_closed("Unmatched elapsed heartbeat worker receipt.".into());
            } else {
                self.adopt_heartbeat(pending.attempt, ticket, outcome);
            }
            return;
        }
        if let Some(guard) = self.hint_tick_pending.take() {
            // An early successful tick may report a positive remaining
            // duration and schedule a fresh guarded attempt. A due no-op
            // with the same revision is inconsistent; don't loop requests.
            let due_noop = outcome.model.presenter.as_ref().is_some_and(|status| {
                status.campaign_id == guard.campaign_id
                    && status.presentation_revision == guard.presentation_revision
                    && status.live_hint_remaining_ms == Some(0)
            });
            self.hint_tick_failed = if outcome.error.is_some()
                || outcome.uncertain.is_some()
                || outcome.unavailable.is_some()
                || outcome.unrecognized_ack.is_some()
                || due_noop
            {
                Some(guard)
            } else {
                None
            };
        }
        let current = self.guard();
        let mut submitted = ticket.guard.clone();
        submitted.draft_generation = current.draft_generation;
        if submitted != current {
            if let Some((ticket, _)) = self.pending_map_prepare.take() {
                self.map_create.cancel_prepare(&ticket);
            }
            self.fail_closed("Stale host/campaign/revision result guard. Mutation may have been acknowledged; no automatic retry or stale publication.".into());
            return;
        }
        let matches = ticket.matches(&current);
        let prior_campaign = self.model.campaign.as_ref().map(|c| c.id.clone());
        let prior_path = self.model.active_path.clone();
        let prior_inventory_mount = self.model.workspace.as_ref().and_then(|w| {
            Some((
                w.state.active_layout,
                w.state.working.focused_pane,
                w.focused_tab()?.id,
            ))
        });
        let prior_description = self.model.description.clone();
        let prior_selected = self.model.selected.as_ref().map(|r| r.id.clone());
        let prior_dirty = self.model.npc_draft_dirty();
        let prior_map = self.model.active_map.as_ref().map(|m| {
            (
                m.record.id.clone(),
                m.tab_id,
                m.layout_id,
                m.public_label.clone(),
                m.canvas.viewport(),
                m.selected_key().cloned(),
            )
        });
        let prior_preview = self.model.preview_mode;
        let prior_playback = self.model.presenter.as_ref().map(|p| p.status);
        // Even a failed follow-up refresh must retain an authoritative
        // mutation acknowledgement already reflected in the worker model.
        if self.model.workspace.as_ref().map(|w| w.workspace_revision)
            != outcome
                .model
                .workspace
                .as_ref()
                .map(|w| w.workspace_revision)
            || self.model.creature_loaded.is_some() != outcome.model.creature_loaded.is_some()
        {
            self.directory_mount_epoch
                .set(self.directory_mount_epoch.get().wrapping_add(1));
        }
        let clock = self.model.workspace_clock;
        outcome.model.workspace_clock = clock;
        let same_campaign =
            prior_campaign.as_ref() == outcome.model.campaign.as_ref().map(|c| &c.id);
        if same_campaign
            && let Some((id, tab, layout, _, viewport, _)) = &prior_map
            && let Some(map) = outcome.model.active_map.as_mut()
            && map.record.id == *id
            && map.tab_id == *tab
            && map.layout_id == *layout
        {
            map.canvas.set_viewport(*viewport);
        }
        if !matches {
            // Inert controls prevent normal edits while pending. Preserve
            // text in the unlikely event an IME commit raced the inert frame.
            let description_was_acknowledged=outcome.model.editor_ack.as_ref().is_some_and(|ack|{
                ack.submission.matches_ack(&ack.accepted) && matches!(&ack.submission,EditorSubmission::Npc(submission) if submission.description==prior_description.text)
            });
            if !description_was_acknowledged
                && prior_description.text != outcome.model.description.text
                && prior_dirty
            {
                if same_campaign
                    && prior_selected.as_ref() == outcome.model.selected.as_ref().map(|r| &r.id)
                {
                    outcome.model.description = prior_description.clone();
                } else {
                    self.recovery_draft = Some(prior_description.text.clone());
                }
            }
            if same_campaign
                && let Some((id, tab, layout, label, _, marker)) = prior_map
                && let Some(map) = outcome.model.active_map.as_mut()
                && map.record.id == id
                && map.tab_id == tab
                && map.layout_id == layout
                && map.selected_key() == marker.as_ref()
            {
                map.public_label = label;
            }
            outcome.model.status =
                "Host result adopted with a local edit; review before continuing.".into();
        }
        if prior_preview != outcome.submitted_preview
            && same_campaign
            && prior_path == outcome.model.active_path
            && prior_playback == outcome.model.presenter.as_ref().map(|p| p.status)
        {
            outcome.model.preview_mode = prior_preview;
        }
        let prior_faction_guard = self.faction_guard();
        let prior_faction_catalog = self.faction_panel_catalog.clone();
        let decoration_ack = outcome.model.decorations_ack.take();
        let decoration_preview = outcome.model.decorations_preview.take();
        let compound_ack = outcome.model.compound_ack.take();
        let marker_ack = outcome.model.marker_ack.take();
        let creature_ack = outcome.model.creature_ack.take();
        let relationship_ack = outcome.model.relationship_ack.take();
        let relationship_pending = self.relationship_pending.take();
        let relationship_matches = relationship_pending.as_ref().is_some_and(|sent| {
            self.show_relationships
                && !self.other_relationship_dirty()
                && self.relationship_scope().as_ref() == Some(&sent.scope)
                && self
                    .relationship_draft
                    .as_ref()
                    .zip(self.relationship_index.as_ref())
                    .is_some_and(|(draft, index)| sent.still_matches(draft, index))
        });
        let faction_ack = outcome.model.faction_ack.take();
        let had_faction_mutation_ack = matches!(&faction_ack, Some(FactionAck::Mutation(..)));
        let recovery_ack = outcome.model.recovery_ack.take();
        let artwork_ack = outcome.model.artwork_ack.take();
        let artwork_prepared = outcome.model.artwork_prepared.take();
        let card_ack = outcome.model.card_ack.take();
        let ack = outcome.model.editor_ack.take();
        let measure_ack = outcome.model.map_measure_ack.take();
        let map_created = outcome.model.map_created.take();
        let scene_ack = outcome.model.scene_ack.take();
        let discarded = outcome.model.editor_discarded
            && self.editor_generation == self.submitted_editor_generation;
        outcome.model.editor_discarded = false;
        let prior_filter = self
            .filter_scope
            .as_ref()
            .and_then(|scope| scope.tab(&self.model))
            .map(|t| t.position.filter.clone());
        let preflushed = outcome.model.camera_ack.take();
        let camera_result = if let Some(ack) = preflushed {
            (|| {
                let queue = self
                    .camera_queue
                    .as_mut()
                    .ok_or("Missing ordinary camera preflush queue.")?;
                let accepted = CameraAccepted::from_status(queue.accepted().scope.clone(), &ack)?;
                queue.rebase_preflushed(accepted)
            })()
        } else {
            Ok(())
        };
        self.model = outcome.model;
        if let Some(pending) = self.creature_pending.take() {
            let result = if let Some((sent, ack)) = creature_ack {
                (|| {
                    if sent != pending
                        || !self.stale_creature_input.text.is_empty()
                        || self.stale_creature_input.is_composing()
                    {
                        return Err("Creature acknowledgement raced detached input.".into());
                    }
                    let (mount, registry) = self
                        .model
                        .creature_loaded
                        .as_ref()
                        .ok_or("Creature readback missing.")?;
                    if self.creature_mount.as_ref() != Some(mount)
                        || self.model.creature_mount().as_ref() != Some(mount)
                    {
                        return Err("Creature mount changed.".into());
                    }
                    self.creature_epoch = self
                        .creature_epoch
                        .checked_add(1)
                        .ok_or("Creature mount exhausted.")?;
                    let next = creatures::Scope {
                        campaign_id: mount.campaign_id.clone(),
                        revision: self.model.revision,
                        epoch: self.creature_epoch,
                    };
                    self.creature_composer
                        .as_mut()
                        .ok_or("Creature draft missing.")?
                        .accept(&pending, &ack, next, registry)
                })()
            } else if outcome.error.is_some()
                && outcome.uncertain.is_none()
                && outcome.unavailable.is_none()
                && outcome.unrecognized_ack.is_none()
            {
                self.creature_composer
                    .as_mut()
                    .ok_or("Creature draft missing.".to_owned())
                    .and_then(|c| c.rejected(&pending))
            } else {
                Err("Creature mutation acknowledgement unavailable; do not retry.".into())
            };
            if let Err(error) = result {
                self.reconcile_required = Some(error.clone());
                self.model.status = error;
                self.model.blank_player();
                self.close_player_ui();
            }
        }
        if let Some(pending) = self.marker_pending.take() {
            let result = if let Some((sent, ack)) = marker_ack {
                (|| {
                    let (mount, _, map) = self
                        .model
                        .marker_loaded
                        .as_ref()
                        .ok_or("Marker readback missing.")?;
                    if sent != pending
                        || self.marker_mount.as_ref() != Some(mount)
                        || self.model.creature_mount().as_ref() != Some(mount)
                    {
                        return Err("Marker draft mount changed.".into());
                    }
                    self.marker_draft
                        .as_mut()
                        .ok_or("Marker draft missing.")?
                        .accept(&pending, &ack, map)?;
                    self.creature_epoch = self.creature_epoch.max(map.scope().epoch);
                    self.marker_source = None;
                    Ok(())
                })()
            } else if outcome.error.is_some()
                && outcome.uncertain.is_none()
                && outcome.unavailable.is_none()
                && outcome.unrecognized_ack.is_none()
            {
                self.marker_draft
                    .as_mut()
                    .ok_or("Marker draft missing.".to_owned())
                    .and_then(|d| d.rejected(&pending))
            } else {
                Err("Marker acknowledgement unavailable; do not retry.".into())
            };
            if let Err(error) = result {
                self.reconcile_required = Some(error.clone());
                self.model.status = error;
                self.model.blank_player();
                self.close_player_ui();
            }
        }
        if let Some(ticket) = self.decoration_preview_pending.take() {
            let result = (|| {
                let accepted = self
                    .decoration_directory()
                    .cloned()
                    .ok_or("Decoration preview mount unavailable.")?;
                let d = self
                    .decoration_draft
                    .as_mut()
                    .ok_or("Retained preview unavailable.")?;
                if let Some((sent, reply)) = decoration_preview {
                    if sent != ticket
                        || self
                            .stale_decoration
                            .iter()
                            .any(|e| !e.text.is_empty() || e.is_composing())
                    {
                        return Err("Decoration preview ticket changed.".into());
                    }
                    d.accept_preview(&accepted, &ticket, reply)
                } else {
                    d.preview_rejected(&ticket)
                }
            })();
            if let Err(e) = result {
                if let Some(d) = self.decoration_draft.as_mut() {
                    let _ = d.preview_rejected(&ticket);
                }
                self.model.status = e;
            }
        }
        if let Some(pending) = self.decoration_pending.take() {
            let result = if let Some(result) = decoration_ack {
                (|| {
                    let (mount, next) = self
                        .model
                        .decorations_loaded
                        .as_ref()
                        .ok_or("Decoration readback missing.")?;
                    if result.submission != pending
                        || self.model.creature_mount().as_ref() != Some(mount)
                        || next.scope().host_generation != self.generation
                        || next.scope().mode_generation != self.mode_generation
                        || self.shell_mode != shell::Mode::Gm
                        || self.decoration_detached_dirty()
                    {
                        return Err("Decoration acknowledgement scope changed.".into());
                    }
                    self.decoration_draft
                        .as_mut()
                        .ok_or("Retained decoration draft missing.")?
                        .accept(
                            &pending,
                            &result.ack,
                            next.clone(),
                            &result.map,
                            result.get.as_ref(),
                        )?;
                    self.decoration_epoch = self.decoration_epoch.max(next.scope().mount_epoch);
                    self.decoration_draft = None;
                    Ok(())
                })()
            } else if outcome.error.is_some()
                && outcome.uncertain.is_none()
                && outcome.unavailable.is_none()
                && outcome.unrecognized_ack.is_none()
            {
                self.decoration_draft
                    .as_mut()
                    .ok_or("Retained decoration draft missing.".into())
                    .and_then(|d| d.rejected(&pending))
            } else {
                Err("Decoration acknowledgement unavailable; do not retry.".into())
            };
            if let Err(error) = result {
                self.reconcile_required = Some(error.clone());
                self.model.status = error;
                self.model.blank_player();
                self.close_player_ui();
            }
        }
        if let Some(pending) = self.compound_pending.take() {
            let result = if let Some(result) = compound_ack {
                (|| {
                    let (mount, next) = self
                        .model
                        .compound_loaded
                        .as_ref()
                        .ok_or("Compound independent readback missing.")?;
                    if result.submission != pending
                        || self.compound_mount.as_ref() != Some(mount)
                        || self.model.creature_mount().as_ref() != Some(mount)
                        || next.scope().host_generation != self.generation
                        || self.compound_detached_dirty()
                    {
                        return Err("Compound draft mount or detached input changed.".into());
                    }
                    self.compound_draft
                        .as_mut()
                        .ok_or("Retained compound draft missing.")?
                        .accept(
                            &pending,
                            &result.ack,
                            next.clone(),
                            &result.map,
                            &result.location,
                        )?;
                    self.compound_epoch = self.compound_epoch.max(next.scope().mount_epoch);
                    self.compound_draft = None;
                    self.compound_mount = None;
                    self.model.compound_loaded = None;
                    Ok(())
                })()
            } else if outcome.error.is_some()
                && outcome.uncertain.is_none()
                && outcome.unavailable.is_none()
                && outcome.unrecognized_ack.is_none()
            {
                self.compound_draft
                    .as_mut()
                    .ok_or("Retained compound draft missing.".into())
                    .and_then(|d| d.rejected(&pending))
            } else {
                Err("Compound acknowledgement unavailable; do not retry.".into())
            };
            if let Err(error) = result {
                self.reconcile_required = Some(error.clone());
                self.model.status = error;
                self.model.blank_player();
                self.close_player_ui();
            }
        }
        self.sync_compound_draft();
        self.sync_creature_composer();
        self.sync_marker_draft();
        if let Err(error) = camera_result.and_then(|()| self.sync_camera_queue()) {
            self.reconcile_required = Some(error.clone());
            self.model.status = error;
            self.model.blank_player();
            self.close_player_ui();
        }
        // An independent saved copy can retain the same campaign/map IDs.
        // Remount a clean map editor on package identity changes even if a
        // future host returns equal revisions/raw records; old canvas events
        // must not bind to the reopened package.
        if prior_path.is_some()
            && prior_path != self.model.active_path
            && !self.map_editor.is_dirty()
            && !self.map_tools.is_dirty()
            && !self.map_create.is_dirty()
            && self
                .loaded_editor
                .as_ref()
                .is_some_and(|r| matches!(r.target, EditorTarget::Map { .. }))
        {
            let _ = self.map_tools.clear();
            self.show_map_tools = false;
            self.show_gm_fog = false;
            let _ = self.map_editor.clear();
            self.loaded_editor = None;
        }
        if prior_path != self.model.active_path
            && !self.scene_editor.is_dirty()
            && self
                .loaded_editor
                .as_ref()
                .is_some_and(|r| matches!(r.target, EditorTarget::Scene { .. }))
        {
            let _ = self.scene_editor.close_clean();
            self.loaded_editor = None;
        }
        if prior_path != self.model.active_path
            && self
                .loaded_editor
                .as_ref()
                .is_some_and(|r| card_target(&r.target).is_some())
        {
            if self.public_card_dirty() && !discarded {
                self.editor_conflict=Some("Public card draft belongs to earlier package. Copy or explicitly discard before continuing.".into());
            } else if !self.public_card_dirty() {
                self.public_card_editor = None;
                self.show_public_card = false;
                self.loaded_editor = None;
            }
        }
        if prior_path != self.model.active_path
            && self
                .loaded_editor
                .as_ref()
                .is_some_and(|r| matches!(r.target, EditorTarget::Session { .. }))
        {
            if self.session_places_dirty() && !discarded {
                self.editor_conflict=Some("Session place draft belongs to earlier package; copy or discard before continuing.".into());
            } else if !self.session_places_dirty() {
                self.session_places = None;
                self.session_places_catalog = None;
                self.show_session_places = false;
                self.loaded_editor = None;
            }
        }
        if prior_path != self.model.active_path
            && self
                .loaded_editor
                .as_ref()
                .is_some_and(|r| relationship_target(&r.target).is_some())
        {
            if self.relationship_dirty() && !discarded {
                self.editor_conflict = Some(
                    "Relationship draft belongs to earlier package; copy or discard explicitly."
                        .into(),
                );
            } else if !self.relationship_dirty() {
                self.relationship_draft = None;
                self.relationship_index = None;
                self.show_relationships = false;
                self.loaded_editor = None;
            }
        }
        if prior_path != self.model.active_path
            && self
                .loaded_editor
                .as_ref()
                .is_some_and(|r| faction_target(&r.target).is_some())
        {
            if self.faction_dirty() && !discarded {
                self.editor_conflict = Some(
                    "Faction draft belongs to earlier package; copy or discard explicitly.".into(),
                );
            } else if !self.faction_dirty() {
                self.faction_panel = None;
                self.faction_panel_catalog = None;
                self.show_faction_panel = false;
                self.loaded_editor = None;
            }
        }
        if let Some(panel) = self.model.lifecycle_panel.as_mut()
            && let Some(command) = panel.pending().cloned()
        {
            let _ = panel.rejected(&command);
        }
        if let Some(context) = self.search_context() {
            if !same_campaign || prior_path != self.model.active_path {
                self.record_search = SearchPanel::new(context.clone());
            }
            self.record_search.sync_context(context.clone());
            if let Some((command, page)) = self.model.search_ack.take() {
                if let Err(error) = self.record_search.accept(&command, &context, page) {
                    let _ = self.record_search.rejected(&command, &error);
                    self.model.status = error;
                }
            } else if let Some(command) = self.record_search.pending().cloned() {
                let error = outcome
                    .error
                    .as_deref()
                    .unwrap_or("Search response unavailable.");
                let _ = self.record_search.rejected(&command, error);
            }
        }

        let palette_ack = self.model.palette_ack.take();
        let palette_scope = self.palette_scope();
        if let Some(p) = self.palette.as_mut()
            && palette_scope.as_ref() == Some(&p.scope)
        {
            if let Some((query, page)) = palette_ack {
                if let Err(e) = p.accept(&query, page) {
                    p.error = Some(e);
                }
            } else if let Some(query) = p.pending.take()
                && query.query.query == p.field.text
            {
                p.error = Some(
                    outcome
                        .error
                        .as_deref()
                        .unwrap_or("Palette search unavailable; change search text to retry.")
                        .into(),
                );
            }
        }
        if outcome.error.is_some() {
            self.directory_mount_epoch
                .set(self.directory_mount_epoch.get().wrapping_add(1));
            self.catalog_mount_epoch = self.catalog_mount_epoch.wrapping_add(1);
        }
        self.catalog_scrolls
            .borrow_mut()
            .retain(|scope, _| scope.tab(&self.model).is_some());
        let current_filter = self
            .workspace
            .as_ref()
            .and_then(|w| self.catalog_scope(w.state.working.focused_pane, w.focused_tab()?.id));
        let accepted_filter = current_filter
            .as_ref()
            .and_then(|scope| scope.tab(&self.model))
            .map(|t| t.position.filter.clone());
        if self.filter_scope != current_filter
            || (prior_filter
                .as_ref()
                .is_some_and(|f| self.catalog_filter.text == *f)
                && accepted_filter != prior_filter)
        {
            self.catalog_filter = TextEdit::new(accepted_filter.unwrap_or_default());
        }
        self.filter_scope = current_filter;

        let invalid_ack = ack
            .as_ref()
            .is_some_and(|ack| !ack.submission.matches_ack(&ack.accepted));
        let scene_result = if let Some(ack) = scene_ack {
            // Adoption never reruns validation or decodes a raster on the UI.
            self.scene_editor.accept(ack).map(|()| {
                self.loaded_editor = None;
            })
        } else {
            Ok(())
        };
        let relationship_result: Result<(), String> = if let Some((sent, verified)) =
            relationship_ack
        {
            if relationship_pending.as_ref() != Some(&sent)
                || !verified
                || !relationship_matches
                || self.model.editor_record.as_ref().is_none_or(|r| {
                    r.campaign_id != sent.scope.campaign_id
                        || relationship_target(&r.target).as_ref() != Some(&sent.scope.owner)
                        || !sent.matches_readback(r.revision, &r.record)
                })
            {
                Err("Relationship acknowledged but draft or readback differs; retain and reconcile without retry.".into())
            } else {
                // Only clear the exact submitted local draft, then rebase the
                // whole ordinary dossier and relationship mode from host.
                self.relationship_draft = None;
                self.relationship_index = None;
                Ok(())
            }
        } else if relationship_pending.is_some()
            && outcome.error.is_none()
            && outcome.uncertain.is_none()
            && outcome.unavailable.is_none()
            && outcome.unrecognized_ack.is_none()
        {
            Err("Missing relationship acknowledgement; retain and reconcile without retry.".into())
        } else {
            Ok(())
        };
        if relationship_result.is_err() {
            self.reconcile_required =
                Some("Relationship acknowledgement or readback inconsistent".into());
            self.model.blank_player();
            self.close_player_ui();
        }
        let mut faction_result: Result<(), String> = Ok(());
        let pending_faction = self.faction_pending.take();
        if let Some(result) = faction_ack {
            faction_result = (|| {
                let mut prior = prior_faction_guard
                    .clone()
                    .ok_or("Faction panel context no longer available.")?;
                let catalog = prior_faction_catalog
                    .as_ref()
                    .ok_or("Faction panel catalog no longer available.")?;
                let panel = self
                    .faction_panel
                    .as_mut()
                    .ok_or("Faction panel no longer available.")?;
                match result {
                    FactionAck::Members(request, page) => {
                        prior.blocked = request.guard.blocked;
                        prior.input_blocked = request.guard.input_blocked;
                        panel.adopt_page(&request, &prior, catalog, page)
                    }
                    FactionAck::Npc(request, raw) => {
                        prior.blocked = request.guard.blocked;
                        prior.input_blocked = request.guard.input_blocked;
                        panel.adopt_npc(&request, &prior, catalog, raw)
                    }
                    FactionAck::Mutation(sent, raw, verified) => {
                        if pending_faction.as_ref() != Some(&sent) || !verified || prior.dirty {
                            return Err("Canonical faction mutation acknowledged but draft or readback differs; reconcile without retry.".into());
                        }
                        // Ignore transient busy and generation changes only
                        // when the exact local form fingerprint still matches.
                        prior.blocked = sent.guard.blocked;
                        prior.input_blocked = sent.guard.input_blocked;
                        prior.draft_generation = sent.guard.draft_generation;
                        if !panel.still_matches(&sent, &prior, catalog) {
                            return Err("Accepted canonical faction edit but local text changed; retain and reconcile.".into());
                        }
                        let owner = self
                            .model
                            .editor_record
                            .as_ref()
                            .ok_or("Acknowledged faction owner missing.")?
                            .clone();
                        let next = self
                            .faction_guard_for(&owner)
                            .ok_or("Accepted faction context changed.")?;
                        let next_catalog = self.model.faction_catalog(&next)?;
                        self.faction_panel.as_mut().unwrap().remount_after_ack(
                            &sent,
                            &prior,
                            catalog,
                            next,
                            owner.record,
                            &raw,
                        )?;
                        self.faction_panel_catalog = Some(next_catalog);
                        Ok(())
                    }
                }
            })();
        } else if let Some(panel) = self.faction_panel.as_mut() {
            panel.rejected();
        }
        if pending_faction.is_some()
            && faction_result.is_ok()
            && outcome.error.is_none()
            && outcome.uncertain.is_none()
            && outcome.unavailable.is_none()
            && outcome.unrecognized_ack.is_none()
            && !had_faction_mutation_ack
        {
            faction_result =
                Err("Missing canonical faction acknowledgement; retain and reconcile.".into());
        }
        if let Err(error) = &faction_result {
            if pending_faction.is_some() {
                self.reconcile_required =
                    Some("Canonical faction acknowledgement or readback inconsistent".into());
                self.model.blank_player();
                self.close_player_ui();
            } else {
                if let Some(p) = self.faction_panel.as_mut() {
                    p.rejected();
                }
                self.model.status = error.clone();
                faction_result = Ok(());
            }
        }
        let mut card_result: Result<(), String> = Ok(());
        if let Some(pending) = self.card_pending.take() {
            if let Some((sent, card, verified)) = card_ack {
                card_result = (|| {
                    if sent != pending
                        || !verified
                        || self.other_card_draft_dirty()
                        || !self.stale_card_input.text.is_empty()
                        || self.stale_card_input.is_composing()
                    {
                        return Err("Public card acknowledged but current draft or readback differs. Retain text and reconcile without retry.".into());
                    }
                    let record = self
                        .model
                        .editor_record
                        .as_ref()
                        .ok_or("Public card acknowledged owner missing.")?;
                    let raw = record.record.clone();
                    let target = card_target(&record.target).ok_or("Public card owner changed.")?;
                    let next = CardScope {
                        host_generation: self.generation,
                        package_path: self.model.active_path.clone(),
                        campaign_id: record.campaign_id.clone(),
                        revision: record.revision,
                        target,
                        epoch: self.next_card_epoch()?,
                    };
                    self.public_card_editor
                        .as_mut()
                        .ok_or("Retained public card draft missing.")?
                        .accept(&pending.guard.scope, &pending, next, card, raw)?;
                    Ok(())
                })();
                if card_result.is_err() {
                    self.reconcile_required =
                        Some("Public card acknowledgement or readback inconsistent".into());
                }
            } else if outcome.error.is_none()
                && outcome.uncertain.is_none()
                && outcome.unavailable.is_none()
                && outcome.unrecognized_ack.is_none()
            {
                card_result = Err(
                    "Missing public card mutation acknowledgement. Reconcile without retry.".into(),
                );
                self.reconcile_required = Some("Public card acknowledgement missing".into());
            }
            if card_result.is_err() {
                self.model.blank_player();
                self.close_player_ui();
            }
        }
        let place_ack = ack
            .as_ref()
            .is_some_and(|a| matches!(a.submission, EditorSubmission::Places(_)));
        let editor_result = if let Some(ack) = ack {
            self.accept_editor_ack(
                ack,
                &prior_description.text,
                prior_path.as_ref(),
                prior_inventory_mount,
            )
        } else {
            Ok(())
        };
        if let Some(submission) = self.places_pending.take() {
            if !place_ack
                && outcome.uncertain.is_none()
                && outcome.unavailable.is_none()
                && outcome.unrecognized_ack.is_none()
            {
                if let Some(error) = outcome.error.clone() {
                    if let Some(c) = self.session_places.as_mut() {
                        let _ = c.rejected(&submission, error);
                    }
                } else {
                    self.editor_conflict = Some(
                        "Missing session place mutation acknowledgement; reconcile without retry."
                            .into(),
                    );
                    self.reconcile_required =
                        Some("Session place acknowledgement unavailable".into());
                }
            }
            if place_ack && editor_result.is_err() {
                self.reconcile_required =
                    Some("Session place acknowledgement or inspection inconsistent".into());
                self.model.blank_player();
                self.close_player_ui();
            }
        }
        let create_result = if let Some((submission, revision, record)) = map_created {
            let campaign_id = self
                .campaign
                .as_ref()
                .map(|c| c.id.clone())
                .unwrap_or_default();
            let result = if self.prepared_map_path.as_deref()
                != Some(self.map_image_path.text.as_str())
            {
                Err("Map created by host, but the local image path changed while awaiting acknowledgement. Retain and reconcile; do not create again.".into())
            } else {
                self.map_create.accept(
                    &submission,
                    &campaign_id,
                    revision,
                    &record,
                    &self.map_catalog(),
                )
            };
            if result.is_ok() {
                self.map_image_path = TextEdit::new("");
                self.prepared_map_path = None;
            }
            result
        } else {
            Ok(())
        };
        let artwork_result = (|| {
            if let Some((ticket, result)) = artwork_prepared {
                self.pending_artwork_prepare = None;
                if let Some(scope) = self
                    .artwork_scope()
                    .filter(|_| self.artwork_guard_current(&ticket.guard))
                {
                    if let Err(e) = self
                        .artwork_editor
                        .complete_prepare(&ticket, &scope, result)
                    {
                        self.model.status = e;
                    } else {
                        self.model.status="Artwork prepared locally. Explicitly Apply or Discard; nothing persisted.".into();
                    }
                } else {
                    self.artwork_editor.cancel_prepare(&ticket);
                }
            }
            if let Some(ticket) = self.pending_artwork_prepare.take() {
                self.artwork_editor.cancel_prepare(&ticket);
            }
            if let Some(ack) = artwork_ack {
                let scope = self
                    .artwork_scope()
                    .ok_or("Artwork acknowledged without current record.")?;
                if self.artwork_editor.has_late_path() || self.stale_artwork_editor.has_late_path()
                {
                    return Err(
                        "Artwork acknowledgement raced detached path input; retain and reconcile."
                            .into(),
                    );
                }
                self.artwork_editor.accept(&scope, ack)?;
                self.loaded_editor = None;
            }
            Ok::<(), String>(())
        })();
        if artwork_result.is_err() {
            self.reconcile_required =
                Some("Artwork acknowledgement differs from retained draft.".into());
            self.model.blank_player();
            self.close_player_ui();
        }
        if let Err(error) = artwork_result
            .and(relationship_result)
            .and(faction_result)
            .and(card_result)
            .and(editor_result)
            .and(create_result)
            .and(scene_result)
            .and_then(|()| self.sync_editors(discarded))
        {
            self.editor_conflict = Some(error.clone());
            self.model.status = error;
        }
        if let Some((request, result)) = measure_ack
            && (!same_campaign
                || !self.show_map_tools
                || self
                    .map_tools
                    .accept_measure(&request, &request.identity.campaign_id, result)
                    .is_err())
            && self.editor_conflict.is_none()
        {
            self.model.status = "Stale ruler result ignored; no campaign change.".into();
        }
        self.model.external_draft_dirty = self.external_dirty() || self.recovery_draft.is_some();
        if (self.draft_dirty() || self.recovery_draft.is_some())
            && let Some(quit) = self.model.exit_ready.take()
        {
            self.model.pending = Some(PendingAction::Exit { quit });
            self.model.status =
                "Local record draft changed while closing; review and confirm again.".into();
        }
        if invalid_ack {
            self.reconcile_required = Some("Unexpected record mutation acknowledgement".into());
            self.model.saved_sources = None;
            self.model.saved_scene_sources = None;
            self.model.saved_map_sources = None;
            self.model.hint_deadline = None;
            self.model.blank_player();
            self.close_player_ui();
        }
        if !same_campaign || prior_path != self.model.active_path {
            self.recovery_view.clear();
            self.show_recovery = false;
        }
        if let Some((request, path, summary)) = recovery_ack {
            let checkpoint = request.method() == "recovery.checkpoint";
            let exact_path = summary.path.clone();
            let guard = self.recovery_guard(false);
            if !self
                .recovery_view
                .adopt_summary(&request, &guard, &path, summary)
                && self.editor_conflict.is_none()
                && !self.stop_requested
            {
                self.model.status = if checkpoint {
                    format!(
                        "Checkpoint written at {}, but the local request is stale. Inspect explicitly; no retry.",
                        exact_path.display()
                    )
                } else {
                    "Stale recovery inspection ignored; inspect again.".into()
                };
            }
        }
        if !same_campaign || prior_path != self.model.active_path {
            self.copy_path = TextEdit::new("");
            self.show_copy_controls = false;
            // Even same-ID package copies are independent package identity.
            // Keep the pending modal occupied until its answer, but invalidate its guard.
            self.picker_epoch = self.picker_epoch.wrapping_add(1);
        }
        if !same_campaign {
            self.new_dossier_name = TextEdit::new("");
            self.new_story_title = TextEdit::new("");
            self.new_item_name = TextEdit::new("");
            self.presenter_source_filter = TextEdit::new("");
            self.show_layer_controls = false;
            self.hint_tick_failed = None;
            self.tab_drag.clear();
            self.host_rejection = None;
        }
        if outcome.rejection.is_some() {
            self.host_rejection = outcome.rejection;
        }
        let mut panes = Vec::new();
        if let Some(workspace) = &self.model.workspace {
            workspace.state.working.tree.collect_panes(&mut panes);
        }
        self.tab_drag.retain(|pane, _| panes.contains(pane));
        self.dock_measurements
            .retain(|pane, _| panes.contains(pane));
        for pane in panes {
            self.tab_drag.entry(pane).or_default();
        }
        if let Some(error) = outcome.uncertain {
            let detail = outcome
                .error
                .as_deref()
                .unwrap_or("Host session interrupted.");
            self.fail_closed(format!(
                "Host outcome uncertain: {error}. {detail} Working state retained; no automatic retry."
            ));
            return;
        }
        if let Some(error) = outcome.unavailable {
            self.fail_closed(format!("Host unavailable before request dispatch: {error}. Working state retained; reopen explicitly."));
            return;
        }
        if let Some(method) = outcome.unrecognized_ack {
            self.picker_epoch = self.picker_epoch.wrapping_add(1);
            self.reconcile_required = Some(method.clone());
            self.model.saved_sources = None;
            self.model.saved_scene_sources = None;
            self.model.saved_map_sources = None;
            self.model.hint_deadline = None;
            self.model.close_player();
            self.close_player_ui();
            self.model.status = format!(
                "Host acknowledged {method}, but its result is unsupported. Refresh explicitly; no automatic retry. Player cleared."
            );
            self.recovery_view.invalidate();
            if matches!(
                method.as_str(),
                "campaign.saveCopy" | "recovery.checkpoint" | "recovery.restore" | "campaign.close"
            ) && let Some(detail) = &outcome.error
            {
                self.model.status.push_str(&format!(" {detail}"));
            }
            if self.stop_requested && !outcome.stopping {
                self.submit_stop();
            }
            return;
        }
        if self.reconciling
            && outcome.error.is_none()
            && let Some(baseline) = self.model.host_baseline_ack.take()
        {
            self.host_baseline = Some(baseline);
        }
        if self.reconciling {
            self.reconciling = false;
            if outcome.error.is_some() {
                self.reconcile_required = Some("Refresh incomplete".into());
            }
        }
        if let Some(error) = outcome.error {
            self.model.status = error;
            if outcome.stopping {
                self.stop_requested = true;
                self.close_player_ui();
                return;
            }
        } else if outcome.stopping {
            self.stop_requested = false;
            self.model.close_player();
            if std::mem::take(&mut self.stop_from_player_close) {
                self.model.status =
                    "Player window closed. Presentation stopped; checkpoint retained.".into();
            }
            if let Some(quit) = self.confirmed_exit_after_stop.take() {
                if (self.draft_dirty() || self.recovery_draft.is_some())
                    && self.editor_generation != self.submitted_editor_generation
                {
                    self.model.pending = Some(PendingAction::Exit { quit });
                    self.model.status =
                        "Retained record draft changed while stopping; confirm close again.".into();
                } else {
                    self.model.exit_ready = Some(quit);
                }
                return;
            }
        }
        if self.stop_requested {
            self.close_player_ui();
            self.model.close_player();
            if !outcome.stopping {
                self.submit_stop();
            }
            return;
        }
        self.adopt_player_ui();
        if !self.busy() {
            if let Some(decision) = self.deferred_confirm.take() {
                self.confirm_pending(decision);
            } else if let Some(quit) = self.deferred_exit.take() {
                self.request_exit(quit);
            }
        }
    }
    fn detect_late_reference(&mut self) -> bool {
        if !self.npc_reference_detached_dirty() || self.editor_conflict.is_some() {
            return false;
        }
        self.editor_conflict = Some(
            "Late NPC identity/reference input belongs to an older editor. Copy or discard explicitly."
                .into(),
        );
        if !self.failed && !self.stop_requested && self.reconcile_required.is_none() {
            self.model.status =
                "Retained detached NPC identity/reference input; no automatic write.".into();
        }
        true
    }
    fn detect_late_inventory(&mut self) -> bool {
        if !(self.inventory_editor.detached_dirty() || self.stale_inventory.detached_dirty())
            || self.editor_conflict.is_some()
        {
            return false;
        }
        self.editor_conflict = Some(
            "Late inventory input belongs to an older page. Copy or discard explicitly.".into(),
        );
        if !self.failed && !self.stop_requested && self.reconcile_required.is_none() {
            self.model.status = "Retained detached inventory input; no automatic write.".into();
        }
        true
    }
    pub(crate) fn retained_inventory_fields(&self) -> Vec<(String, String, Option<String>)> {
        self.inventory_editor
            .retained_fields()
            .into_iter()
            .chain(self.stale_inventory.retained_fields())
            .collect()
    }
    fn detect_late_dossier(&mut self) -> bool {
        if !(self.dossier.detached_dirty() || self.stale_dossier.detached_dirty())
            || self.editor_conflict.is_some()
        {
            return false;
        }
        self.editor_conflict =
            Some("Late dossier input belongs to an older page. Copy or discard explicitly.".into());
        if !self.failed && !self.stop_requested && self.reconcile_required.is_none() {
            self.model.status = "Retained detached dossier input; no automatic write.".into();
        }
        true
    }
    pub(crate) fn retained_dossier_fields(
        &self,
    ) -> impl Iterator<Item = (&str, &str, Option<&str>)> {
        self.dossier
            .retained_fields()
            .chain(self.stale_dossier.retained_fields())
    }
    fn detect_late_artwork(&mut self) -> bool {
        if !(self.artwork_editor.has_late_path() || self.stale_artwork_editor.has_late_path())
            || self.editor_conflict.is_some()
        {
            return false;
        }
        self.editor_conflict = Some(
            "Late artwork path belongs to an older editor. Copy or discard explicitly.".into(),
        );
        if !self.failed && !self.stop_requested && self.reconcile_required.is_none() {
            self.model.status = "Retained detached artwork input; no automatic write.".into();
        }
        true
    }
    fn detect_late_relationship(&mut self) -> bool {
        if !(self
            .relationship_draft
            .as_ref()
            .is_some_and(RelationshipDraft::has_detached_input)
            || self.stale_relationship.has_detached_input())
            || self.editor_conflict.is_some()
        {
            return false;
        }
        self.editor_conflict = Some(
            "Late relationship input belongs to an older editor. Copy or discard explicitly."
                .into(),
        );
        if !self.failed && !self.stop_requested && self.reconcile_required.is_none() {
            self.model.status = "Retained detached relationship input; no automatic write.".into();
        }
        true
    }
    fn reveal_late_gm_draft(&mut self) -> bool {
        if self.shell_mode != shell::Mode::Presenter
            || (!self.draft_dirty() && self.editor_conflict.is_none())
        {
            return false;
        }
        self.shell_mode = shell::Mode::Gm;
        self.mode_generation = self.mode_generation.wrapping_add(1);
        self.directory_observer_scope.borrow_mut().clear();
        self.navigation_attempt = None;
        self.model.status = "Returned to GM to retain late private editor input.".into();
        true
    }
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        self.model.workspace_clock = now;
        let mut changed = self.check_projector(tx);
        let preview_bits = self.preview_hint_opacity().to_bits();
        if self.preview_hint_bits != preview_bits {
            self.preview_hint_bits = preview_bits;
            changed |=
                self.shell_mode == shell::Mode::Presenter && self.preview_mode == PreviewMode::Live;
        }
        if self
            .sidebar_drag
            .as_ref()
            .is_some_and(|d| self.sidebar_scope().as_ref() != Some(&d.scope))
        {
            self.sidebar_drag = None;
            changed = true;
        }
        if self.settings.is_some() && !self.settings_valid() {
            // External invalidation must not move focus into replacement state.
            self.settings = None;
            changed = true;
        }
        if self.poll_palette(now, tx) {
            changed = true;
        }
        if (self.dock_gesture.is_some() || self.tab_drag_active()) && !self.dock_allowed() {
            self.cancel_docking();
            changed = true;
        }
        if self.reveal_late_gm_draft() {
            changed = true;
        }
        if self.detect_late_inventory() {
            changed = true;
        }
        if self.detect_late_dossier() {
            changed = true;
        }
        if self.detect_late_artwork() {
            changed = true;
        }
        if self.detect_late_reference() {
            changed = true;
        }
        if self.detect_late_relationship() {
            changed = true;
        }
        if self.generation > 1
            && (!self.stale_description.text.is_empty() || self.stale_description.is_composing())
        {
            self.retired_host_texts.push((
                "Detached NPC description".into(),
                self.stale_description.text.clone(),
            ));
            if let Some((preedit, _)) = self.stale_description.preedit() {
                self.retired_host_texts.push((
                    "Detached NPC description (uncommitted composition)".into(),
                    preedit.into(),
                ));
            }
            self.stale_description = TextEdit::new("");
            self.editor_conflict = Some("Late detached text retained; no automatic write.".into());
            changed = true;
        }
        if (!self.stale_faction_input.text.is_empty() || self.stale_faction_input.is_composing())
            && self.editor_conflict.is_none()
        {
            self.editor_conflict = Some(
                "Late faction input belongs to an older editor. Copy or discard explicitly.".into(),
            );
            if !self.failed && !self.stop_requested && self.reconcile_required.is_none() {
                self.model.status = "Retained detached faction input; no automatic write.".into();
            }
            changed = true;
        }
        if (!self.stale_card_input.text.is_empty() || self.stale_card_input.is_composing())
            && self.editor_conflict.is_none()
        {
            self.editor_conflict = Some(
                "Late public-card input belongs to an older editor. Copy or discard explicitly."
                    .into(),
            );
            self.model.status = "Retained detached public-card input; no automatic write.".into();
            changed = true;
        }

        if self
            .display_pointer
            .as_ref()
            .is_some_and(|p| self.blocked() || !self.display_scope_is_current(&p.scope))
        {
            let preserve_status = self.blocked();
            self.cancel_display_pointer();
            if !preserve_status {
                self.model.status =
                    "Local display gesture canceled because the map view changed.".into();
            }
            changed = true;
        }
        if self
            .player_window
            .as_ref()
            .is_some_and(|p| p.closed.load(Ordering::Acquire))
        {
            self.stop_from_player_close = true;
            self.request_stop();
            changed = true;
        }
        if let Some(worker) = &mut self.worker {
            match worker.poll() {
                Ok(Some(Event::Ready)) => {
                    self.start_fresh_snapshot();
                    changed = true;
                }
                Ok(Some(Event::StartupFailed(error))) => {
                    self.fail_closed(error);
                    changed = true;
                }
                Ok(Some(Event::Completed(completion))) => {
                    match completion.result {
                        Ok(outcome) => self.adopt(completion.ticket, outcome),
                        Err(error) => self.fail_closed(format!(
                            "Host work failed: {error:?}; no automatic retry."
                        )),
                    }
                    changed = true;
                }
                Ok(None) => {}
                Err(_) => {
                    if !self.failed {
                        self.fail_closed("Host disconnected; working state retained.".into());
                        changed = true;
                    }
                }
            }
            if let Some(worker) = &mut self.worker
                && worker.try_join().is_some()
            {
                self.worker = None;
                if !self.failed {
                    self.fail_closed("Host worker exited; no automatic retry.".into());
                }
                if let Some(failed) = &mut self.failed_host {
                    let _ = failed.worker_joined(self.generation);
                }
                changed = true;
            }
        }
        if self.failed {
            use crate::host_transport::{ExitEvidence, TerminationStatus};
            if let (Some(failed), Some(monitor)) =
                (&mut self.failed_host, &self.termination_monitor)
            {
                let was = failed.ready();
                if let Some(receipt) = monitor.receipt() {
                    let exit = match receipt.exit {
                        ExitEvidence::NeverSpawned => reconciliation::ChildExit::NeverSpawned,
                        ExitEvidence::Waited { pid, .. } => {
                            reconciliation::ChildExit::Reaped { pid }
                        }
                    };
                    let _ = failed.child_exited(reconciliation::ChildReceipt {
                        generation: receipt.generation,
                        exit,
                    });
                }
                changed |= was != failed.ready();
                if !failed.ready()
                    && !matches!(
                        monitor.status(),
                        TerminationStatus::ReaperFailed { .. } | TerminationStatus::Unconfirmed
                    )
                {
                    tx.wake_after(Duration::from_millis(50));
                }
            }
        }
        if let Some(quit) = self.model.exit_ready.take() {
            if self.busy() || self.stop_requested {
                // A duplicate native close request may have queued Stop
                // while the first close acknowledgement was in flight.
                // Keep the close intent until that Stop is acknowledged.
                self.deferred_exit = Some(quit);
            } else {
                if quit {
                    tx.quit();
                } else {
                    tx.close_window();
                }
                return true;
            }
        }
        self.sync_heartbeat(Instant::now());
        changed |= self.process_note_media(tx);
        changed |= self.process_artwork_render();
        // The worker wake callback schedules adoption when ready; do not
        // poll continuously or keep idle native windows drawing.
        // Like docking and display pointer claims, a sidebar resize is
        // local until release. Defer background serial checkpoints during
        // that claim; the release wakes this loop and timers remain due.
        if self.busy()
            || self.sidebar_drag.is_some()
            || self.display_pointer.is_some()
            || self.dock_gesture.is_some()
            || self.tab_drag_active()
        {
            return changed;
        }
        if !self.blocked() {
            if let (Some(deadline), Some(guard)) =
                (self.model.hint_deadline, self.model.layer_guard())
                && self.hint_tick_failed.as_ref() != Some(&guard)
            {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    self.submit_layer_request(LayerRequest::tick(&guard));
                    return true;
                }
                tx.wake_after(remaining);
            }
            let directory_due = self.directory_scroll.borrow().values().map(|s| s.due).min();
            if let Some(due) = directory_due {
                let remaining = due.saturating_duration_since(Instant::now());
                if remaining.is_zero() && self.submit_directory_checkpoint() {
                    return true;
                }
                tx.wake_after(remaining.max(Duration::from_millis(1)));
            }
            let catalog_due = self.catalog_scrolls.borrow().values().map(|s| s.due).min();
            if let Some(due) = catalog_due {
                let remaining = due.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    self.report(|_| Ok(()));
                    return true;
                }
                tx.wake_after(remaining);
            }
            if let Some(p) = &self.model.pending_resize {
                if now >= p.due {
                    self.report(Model::flush_workspace_resize);
                    return true;
                }
                tx.wake_after(Duration::from_secs_f64((p.due - now).max(0.001)));
            }
            if let Some(remaining) = self
                .camera_queue
                .as_ref()
                .and_then(|q| q.remaining(Instant::now()))
            {
                // While a local pointer gesture is in progress, its release
                // will wake the UI and may supersede the prior desire. Do
                // not dispatch an intermediate checkpoint or spin a timer.
                if self
                    .model
                    .active_map
                    .as_ref()
                    .is_none_or(|map| !map.canvas.gesture_active())
                {
                    if remaining.is_zero() && self.submit_camera(Instant::now()) {
                        return true;
                    }
                    tx.wake_after(remaining.max(Duration::from_millis(1)));
                }
            }
        }
        if self.nav_admission().allowed()
            && self.current_navigation().is_none()
            && self
                .nav_scope()
                .is_some_and(|scope| self.navigation_attempt.as_ref() != Some(&scope))
        {
            self.refresh_nav();
            return true;
        }
        // Active, independently validated output may checkpoint time even
        // during a local draft conflict or native file picker. This compact
        // operation doesn't touch their state or consume their guards.
        let now = Instant::now();
        if let Some(remaining) = self.heartbeat.remaining(now) {
            if remaining.is_zero() {
                if self.submit_heartbeat(now) {
                    return true;
                }
            } else {
                tx.wake_after(remaining);
            }
        }
        changed |= self.process_image_jobs(tx);
        changed |= self.poll_comparison();
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        outcome.model.heartbeat_ack=Some(serde_json::from_value(json!({"campaignId":"c","presentationRevision":4,"checkpointed":true,"elapsedMs":5100})).unwrap());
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
    fn saved_presenter_catalog_retains_saved_identity_until_acknowledged_save_and_revokes_archive()
    {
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
                draft.test_label_input(&target, admitted).text =
                    "Late retained private value".into();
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
                    ui.editor_conflict.is_none()
                        && !ui.relationship_dirty()
                        && ui.show_relationships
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
            ui.editor_conflict.is_some()
                && ui.reconcile_required.is_some()
                && ui.relationship_dirty()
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
                ui.session_places_input(&current, PlaceInput::Note).text =
                    "Late private draft".into();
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
        let original = model.editor_record.clone().unwrap();
        let mut ui = State::new();
        ui.starting = false;
        ui.model = model;
        ui.sync_editors(false).unwrap();
        fn view(s: &State, _: &mut rune::Cx<State>) -> rune::El {
            crate::item_editor::item_view(
                &s.item_editor,
                &rune_kit::Kit::neutral(true),
                "item",
                State::item_lens,
                State::apply_external_draft,
                State::discard_external_draft,
            )
        }
        let mut rt = rune::Runtime::new(ui, view, (850., 1050.), rune::Env::new(true, 1.));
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
        ui.accept_editor_ack(ack, "", None, None).unwrap();
        assert!(!ui.item_editor.is_dirty());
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
            serde_json::to_value(ui.model.host().unwrap().item_catalog().unwrap().item_fields)
                .unwrap(),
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
        assert_eq!(ui.directory_scroll.borrow().get(&pane).unwrap().y, 20.);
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
                enabled: true,
                wide: true,
                banner: None,
                image: None,
                controls: rune::col(),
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
        assert_eq!((rebased.x, rebased.y), (360., 480.));
        pos.offset = [999., 999.];
        cobs(pos);
        assert_eq!(
            ui.directory_scroll.borrow().get(&character_pane).unwrap().x,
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
        assert_eq!(ui.directory_scroll.borrow().get(&pane_id).unwrap().y, 50.);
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
            x: 24.,
            y: 360.,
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
                Some("workspace.apply directory scroll readback")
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
        ui.faction_input(&e, affiliations::Input::MemberRole)
            .text
            .push_str(" late");
        ui.adopt(
            crate::host_worker::Ticket {
                id: 1,
                guard: worker_guard,
            },
            success_outcome(model),
        );
        assert_eq!(ui.revision, m.revision());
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
        let mut rt =
            rune::Runtime::new(ui, npc_test_view, (1500., 2000.), rune::Env::new(true, 1.));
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
        let mut rt =
            rune::Runtime::new(ui, npc_test_view, (1400., 2400.), rune::Env::new(true, 1.));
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
    fn npc_page_read_default_explicit_edit_cancel_and_pane_measurement() {
        let mut ui = npc_reference_fixture();
        assert!(!ui.npc_editing());
        // Actual pane geometry, not global runtime dimensions.
        ui.dock_measurement(2, [0., 0., 899., 2000.], 1.);
        let mut rt =
            rune::Runtime::new(ui, npc_test_view, (1500., 2000.), rune::Env::new(true, 1.));
        settle_inventory(&mut rt);
        assert!(rt.find("npc-stacked-dossier").is_some());
        assert!(rt.find("description-read").is_some());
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
        rt.state.begin_npc_edit(&scope);
        rt.invalidate();
        settle_inventory(&mut rt);
        assert!(rt.state.npc_editing());
        assert!(rt.find("description-field").is_some());
        assert!(rt.find("npc-reference-gm-background").is_some());
        assert!(rt.find("npc-reference-stat-languages").is_some());
        rt.state
            .npc_description_scoped_lens(&scope)
            .replace_text("Local edit");
        assert!(rt.state.draft_dirty());
        rt.state.cancel_npc_edit(&scope);
        rt.invalidate();
        settle_inventory(&mut rt);
        assert!(!rt.state.npc_editing());
        assert!(!rt.state.draft_dirty());
        assert_eq!(rt.state.description.text, "Public");
        // Old callback cannot target the newly opened exact owner either.
        let next = rt.state.npc_reference_scope().unwrap();
        assert_ne!(scope, next);
        rt.state.begin_npc_edit(&next);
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
            .presenter_operation(|host, status| {
                host.presenter_action(status, PresenterAction::Play)
            })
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
            .presenter_operation(|host, status| {
                host.presenter_action(status, PresenterAction::Play)
            })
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
}
