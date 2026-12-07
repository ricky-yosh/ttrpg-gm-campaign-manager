//! Isolated native GM map authoring drafts. All changes are immutable typed
//! proposals to the existing host; no file I/O, image import, RPC, publication,
//! combat rules, or real-world targeting enters this module.

use crate::map_canvas::{AnchorKind, AnchorMove, Camera, Geometry, Point, Viewport};
use base64::{Engine, engine::general_purpose::STANDARD};
use rune::{El, InputBudget, TextEdit, TextStyle, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_NAME: usize = 256;
const MAX_CHOICES: usize = 256;
const MAX_IMAGE_URL: usize = 4 * (10usize * 1024 * 1024).div_ceil(3) + 32;
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

fn epoch() -> u64 {
    NEXT_EPOCH.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapKind {
    World,
    Region,
    City,
    Building,
    Dungeon,
    Battle,
}
impl MapKind {
    pub const ALL: [Self; 6] = [
        Self::World,
        Self::Region,
        Self::City,
        Self::Building,
        Self::Dungeon,
        Self::Battle,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::World => "World",
            Self::Region => "Region",
            Self::City => "City",
            Self::Building => "Building",
            Self::Dungeon => "Dungeon",
            Self::Battle => "Battle",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedChoice {
    pub id: String,
    pub name: String,
}
/// Only active locations/maps may be supplied for new links. Existing
/// unavailable attachments are retained unless explicitly removed.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub locations: Vec<NamedChoice>,
    pub maps: Vec<NamedChoice>,
}
impl Catalog {
    fn contains_location(&self, id: &str) -> bool {
        self.locations.iter().any(|c| c.id == id)
    }
    fn contains_map(&self, id: &str) -> bool {
        self.maps.iter().any(|c| c.id == id)
    }
    fn validate(&self) -> Result<(), String> {
        for entries in [&self.locations, &self.maps] {
            let mut ids = HashSet::new();
            if entries
                .iter()
                .any(|c| c.id.trim().is_empty() || !ids.insert(&c.id))
            {
                return Err("Invalid active map/location catalog identities.".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageNode {
    #[serde(rename = "type")]
    kind: ImageKind,
    pub url: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum ImageKind {
    #[serde(rename = "img")]
    Img,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreparedImage {
    pub data_url: String,
    pub width: u32,
    pub height: u32,
}
impl PreparedImage {
    /// The typed worker result must be the core asset.prepareImage response.
    /// This structural guard deliberately doesn't decode image bytes on the UI.
    fn validate(&self) -> Result<(), String> {
        let prefix = "data:image/webp;base64,";
        if !self.data_url.starts_with(prefix)
            || self.data_url.len() <= prefix.len()
            || self.data_url.len() > MAX_IMAGE_URL
            || self.width == 0
            || self.height == 0
            || self.width > 16_383
            || self.height > 16_383
            || u64::from(self.width) * u64::from(self.height) > 40_000_000
        {
            return Err("Prepared map image has invalid format or dimensions.".into());
        }
        Ok(())
    }
    fn node(&self) -> ImageNode {
        ImageNode {
            kind: ImageKind::Img,
            url: self.data_url.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Pin {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub location_id: String,
    pub label: String,
    pub destination_map_id: Option<String>,
}
impl Pin {
    fn point(&self) -> Point {
        Point::new(self.x, self.y)
    }
}

/// Complete writable portion of map.update. Omitted calibration, grid, snap,
/// token, visibility and retained overlay fields stay authoritative on host.
/// In contrast locationIds/pins/party are always included: omitting erases them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapFields {
    pub id: String,
    pub name: String,
    pub kind: MapKind,
    pub image: ImageNode,
    pub width: u32,
    pub height: u32,
    pub location_ids: Vec<String>,
    pub pins: Vec<Pin>,
    pub party: Option<Point>,
}
impl MapFields {
    fn validate_accepted(&self) -> Result<(), String> {
        if self.id.trim().is_empty()
            || self.name.trim().is_empty()
            || self.width == 0
            || self.height == 0
            || self.image.url.trim().is_empty()
            || self.party.is_some_and(|p| !p.in_map())
        {
            return Err("Invalid accepted map.".into());
        }
        let mut locations = HashSet::new();
        if self
            .location_ids
            .iter()
            .any(|id| id.trim().is_empty() || !locations.insert(id))
        {
            return Err("Invalid accepted map attachments.".into());
        }
        let mut pins = HashSet::new();
        if self.pins.iter().any(|p| {
            p.id.trim().is_empty()
                || !pins.insert(&p.id)
                || p.location_id.trim().is_empty()
                || !p.point().in_map()
                || p.destination_map_id
                    .as_ref()
                    .is_some_and(|id| id == &self.id || id.trim().is_empty())
        }) {
            return Err("Invalid accepted map pins.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrepareGuard {
    pub campaign_id: String,
    pub expected_revision: u64,
    pub draft_epoch: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrepareTicket {
    pub guard: PrepareGuard,
    pub request: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateParams {
    pub name: String,
    pub kind: MapKind,
    pub image: ImageNode,
    pub width: u32,
    pub height: u32,
    pub location_ids: Vec<String>,
    pub pins: Vec<Pin>,
    pub party: Option<Point>,
    pub expected_revision: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct CreateSubmission {
    pub guard: PrepareGuard,
    pub params: CreateParams,
    existing_active_map_ids: HashSet<String>,
}
impl CreateSubmission {
    pub const METHOD: &'static str = "map.create";
    pub fn matches_ack(&self, campaign_id: &str, revision: u64, map: &Value) -> bool {
        let Ok(accepted) = serde_json::from_value::<MapFields>(map.clone()) else {
            return false;
        };
        campaign_id == self.guard.campaign_id
            && self.guard.expected_revision.checked_add(1) == Some(revision)
            && accepted.validate_accepted().is_ok()
            && !self.existing_active_map_ids.contains(&accepted.id)
            && accepted.name == self.params.name
            && accepted.kind == self.params.kind
            && accepted.image == self.params.image
            && accepted.width == self.params.width
            && accepted.height == self.params.height
            && accepted.location_ids == self.params.location_ids
            && accepted.pins.is_empty()
            && accepted.party.is_none()
            && map.get("calibration") == Some(&Value::Null)
            && map.get("grid") == Some(&default_grid())
            && map.get("snap") == Some(&json!(false))
            && map.get("tokens") == Some(&json!([]))
            && map.get("templates") == Some(&json!([]))
            && map.get("visibility") == Some(&default_hidden_visibility())
            && map.as_object().is_some_and(|o| o.len() == 15)
    }
    /// Worker-side adapter supplies all currently accepted map IDs, including
    /// archived records omitted by the active location/map picker catalog.
    pub fn matches_allocated_ack<'a>(
        &self,
        campaign_id: &str,
        revision: u64,
        map: &Value,
        all_existing_ids: impl IntoIterator<Item = &'a str>,
    ) -> bool {
        self.matches_ack(campaign_id, revision, map)
            && map
                .get("id")
                .and_then(Value::as_str)
                .is_some_and(|id| all_existing_ids.into_iter().all(|existing| existing != id))
    }
}

fn default_grid() -> Value {
    json!({"mode":"none","visible":false,"size":64.0,"offsetX":0.0,"offsetY":0.0,"orientation":"pointy"})
}

fn default_hidden_visibility() -> Value {
    json!({"pins":{},"tokens":{},"partyVisible":false,"publicTitle":null,
           "fog":{"revealed":STANDARD.encode([0u8;8192])}})
}

struct Creation {
    guard: PrepareGuard,
    name: TextEdit,
    kind: MapKind,
    location_ids: Vec<String>,
    prepared: Option<PreparedImage>,
    pending: Option<PrepareTicket>,
}
#[derive(Default)]
pub struct MapCreateEditor {
    draft: Option<Creation>,
    stale_input: TextEdit,
}
impl MapCreateEditor {
    pub fn begin(&mut self, campaign_id: &str, revision: u64) -> Result<(), String> {
        if campaign_id.trim().is_empty() {
            return Err("No active campaign.".into());
        }
        if self.draft.is_some() {
            return Err("Finish or discard the existing map creation draft.".into());
        }
        self.draft = Some(Creation {
            guard: PrepareGuard {
                campaign_id: campaign_id.into(),
                expected_revision: revision,
                draft_epoch: epoch(),
            },
            name: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_NAME)),
            kind: MapKind::Region,
            location_ids: vec![],
            prepared: None,
            pending: None,
        });
        Ok(())
    }
    pub fn is_dirty(&self) -> bool {
        self.draft.is_some()
    }
    pub fn guard(&self) -> Option<PrepareGuard> {
        self.draft.as_ref().map(|d| d.guard.clone())
    }
    #[cfg(test)]
    pub fn name_edit(&mut self) -> Option<&mut TextEdit> {
        self.draft.as_mut().map(|d| &mut d.name)
    }
    pub fn set_kind(&mut self, kind: MapKind) {
        if let Some(d) = &mut self.draft {
            d.kind = kind;
        }
    }
    pub fn toggle_location(&mut self, id: &str, catalog: &Catalog) -> Result<(), String> {
        catalog.validate()?;
        let d = self.draft.as_mut().ok_or("No map creation draft.")?;
        toggle_location(&mut d.location_ids, id, catalog)
    }
    pub fn begin_prepare(&mut self) -> Result<PrepareTicket, String> {
        let d = self.draft.as_mut().ok_or("No map creation draft.")?;
        if d.pending.is_some() || d.name.is_composing() {
            return Err("Finish pending image preparation and input composition first.".into());
        }
        let ticket = PrepareTicket {
            guard: d.guard.clone(),
            request: epoch(),
        };
        d.prepared = None;
        d.pending = Some(ticket.clone());
        Ok(ticket)
    }
    pub(crate) fn preparing(&self) -> bool {
        self.draft.as_ref().is_some_and(|d| d.pending.is_some())
    }
    pub(crate) fn prepare_current(&self, ticket: &PrepareTicket) -> bool {
        self.draft.as_ref().is_some_and(|d| {
            d.pending.as_ref() == Some(ticket) && d.guard == ticket.guard && !d.name.is_composing()
        })
    }
    pub fn cancel_prepare(&mut self, ticket: &PrepareTicket) {
        if let Some(d) = &mut self.draft
            && d.pending.as_ref() == Some(ticket)
        {
            d.pending = None;
        }
    }
    pub fn accept_prepared(
        &mut self,
        ticket: &PrepareTicket,
        image: PreparedImage,
    ) -> Result<(), String> {
        let d = self.draft.as_mut().ok_or("Map creation draft closed.")?;
        if d.pending.as_ref() != Some(ticket) || d.guard != ticket.guard {
            return Err("Stale prepared image; draft unchanged.".into());
        }
        d.pending = None;
        image.validate()?;
        d.prepared = Some(image);
        Ok(())
    }
    fn bound_name(&mut self, epoch: u64) -> &mut TextEdit {
        if let Some(d) = &mut self.draft
            && d.guard.draft_epoch == epoch
            && d.pending.is_none()
        {
            return &mut d.name;
        }
        &mut self.stale_input
    }
    pub fn candidate(
        &self,
        campaign_id: &str,
        revision: u64,
        catalog: &Catalog,
    ) -> Result<CreateSubmission, String> {
        catalog.validate()?;
        let d = self.draft.as_ref().ok_or("No map creation draft.")?;
        if d.guard.campaign_id != campaign_id || d.guard.expected_revision != revision {
            return Err("Map creation draft is stale.".into());
        }
        if d.pending.is_some() {
            return Err("Wait for image preparation.".into());
        }
        let name = name(&d.name.text)?;
        if !d
            .location_ids
            .iter()
            .all(|id| catalog.contains_location(id))
        {
            return Err("An attached location is no longer active.".into());
        }
        let image = d
            .prepared
            .as_ref()
            .ok_or("Choose and prepare a map image first.")?;
        image.validate()?;
        Ok(CreateSubmission {
            guard: d.guard.clone(),
            existing_active_map_ids: catalog
                .maps
                .iter()
                .map(|choice| choice.id.clone())
                .collect(),
            params: CreateParams {
                name,
                kind: d.kind,
                image: image.node(),
                width: image.width,
                height: image.height,
                location_ids: d.location_ids.clone(),
                pins: vec![],
                party: None,
                expected_revision: revision,
            },
        })
    }
    /// UI receives this only after authoritative worker acknowledgement.
    pub fn accept(
        &mut self,
        submission: &CreateSubmission,
        campaign_id: &str,
        revision: u64,
        map: &Value,
        catalog: &Catalog,
    ) -> Result<(), String> {
        if !submission.matches_ack(campaign_id, revision, map)
            || self
                .candidate(
                    &submission.guard.campaign_id,
                    submission.guard.expected_revision,
                    catalog,
                )
                .ok()
                .is_none_or(|candidate| {
                    candidate.guard != submission.guard || candidate.params != submission.params
                })
        {
            return Err("Map creation acknowledgement differs from the submitted draft; retain and reconcile.".into());
        }
        self.draft = None;
        Ok(())
    }
    pub fn discard(&mut self) {
        self.draft = None;
    }
}

fn name(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > MAX_NAME {
        return Err("Map name must be nonempty and at most 256 characters.".into());
    }
    Ok(value.into())
}
fn toggle_location(ids: &mut Vec<String>, id: &str, catalog: &Catalog) -> Result<(), String> {
    if let Some(index) = ids.iter().position(|x| x == id) {
        ids.remove(index);
        return Ok(());
    }
    if !catalog.contains_location(id) {
        return Err("Choose an active location.".into());
    }
    ids.push(id.into());
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditIdentity {
    pub campaign_id: String,
    pub map_id: String,
    pub expected_revision: u64,
    pub draft_epoch: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateParams {
    pub map: MapFields,
    pub expected_revision: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct UpdateSubmission {
    pub identity: EditIdentity,
    pub params: UpdateParams,
    before: MapFields,
    before_raw: Value,
}
impl UpdateSubmission {
    pub const METHOD: &'static str = "map.update";
    /// The worker can immediately validate and retain the authoritative
    /// acknowledgement, even when fetching tokens/workspace subsequently fails.
    pub fn matches_ack(&self, campaign_id: &str, revision: u64, map: &Value) -> bool {
        let Ok(mut got) = serde_json::from_value::<MapFields>(map.clone()) else {
            return false;
        };
        if campaign_id != self.identity.campaign_id
            || got.id != self.identity.map_id
            || got.validate_accepted().is_err()
        {
            return false;
        }
        // Core canonicalizes all labels and the name on every update,
        // including whitespace in retained imported/legacy values.
        let mut expected = self.params.map.clone();
        expected.name = expected.name.trim().into();
        for pin in &mut expected.pins {
            pin.label = pin.label.trim().into();
        }
        if got.pins.len() != expected.pins.len() {
            return false;
        }
        // The host owns allocation of an explicitly submitted new pin ID.
        // Substitute the submitted empty ID only after checking uniqueness
        // and absence from the original accepted map.
        let mut actual_raw = map.clone();
        for ((index, pin), want) in got.pins.iter_mut().enumerate().zip(&expected.pins) {
            if want.id.is_empty() {
                if pin.id.trim().is_empty()
                    || self.before.pins.iter().any(|before| before.id == pin.id)
                {
                    return false;
                }
                pin.id.clear();
                actual_raw["pins"][index]["id"] = json!("");
            }
        }
        if got != expected {
            return false;
        }
        // Rebuild only writable fields atop *all* previously accepted raw
        // fields, including unknown fields. Never silently discard a future
        // host-owned value or accept an unrequested mutation.
        let mut expected_raw = self.before_raw.clone();
        let Ok(writable) = serde_json::to_value(&expected) else {
            return false;
        };
        let Some(fields) = writable.as_object() else {
            return false;
        };
        for (key, value) in fields {
            expected_raw[key] = value.clone();
        }
        if let Some(visibility) = expected_raw.get_mut("visibility") {
            if let Some(pins) = visibility.get_mut("pins").and_then(Value::as_object_mut) {
                pins.retain(|id, _| {
                    match (
                        self.before.pins.iter().find(|p| &p.id == id),
                        expected.pins.iter().find(|p| &p.id == id),
                    ) {
                        (Some(a), Some(b)) => {
                            a.location_id == b.location_id
                                && a.destination_map_id == b.destination_map_id
                        }
                        _ => false,
                    }
                });
            }
            if (self.before.party.is_none() || expected.party.is_none())
                && let Some(v) = visibility.get_mut("partyVisible")
            {
                *v = json!(false);
            }
        }
        let rev = if expected_raw == self.before_raw {
            Some(self.identity.expected_revision)
        } else {
            self.identity.expected_revision.checked_add(1)
        };
        rev == Some(revision) && actual_raw == expected_raw
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PlacementMode {
    #[default]
    Select,
    PlacePin,
    PlaceParty,
}
/// Captured at gesture start/render, never manufactured from a stale map ID.
/// The adapter must pass the same scope back when the synthetic map gesture
/// completes. Reopen, relayout, mode change and stale drafts reject.
#[derive(Clone, Debug)]
pub struct CanvasScope {
    identity: EditIdentity,
    mode: PlacementMode,
    geometry: Geometry,
    viewport: Viewport,
    camera: Camera,
}
impl CanvasScope {
    #[cfg(test)]
    pub fn geometry(&self) -> Geometry {
        self.geometry
    }
    /// The adapter compares this against the current rendered viewport and
    /// camera before forwarding a delayed callback.
    pub fn matches_identity(&self, identity: &EditIdentity) -> bool {
        &self.identity == identity
    }
    pub fn matches_view(&self, viewport: Viewport, camera: Camera) -> bool {
        self.viewport == viewport && self.camera == camera
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ghost {
    AddPin(Pin),
    MovePin {
        id: String,
        from: Point,
        to: Point,
    },
    EditPin {
        id: String,
        location_id: String,
        destination_map_id: Option<String>,
        label: String,
    },
    RemovePin {
        id: String,
    },
    SetParty {
        from: Option<Point>,
        to: Option<Point>,
    },
}
impl Ghost {
    pub fn point(&self) -> Option<Point> {
        match self {
            Self::AddPin(p) => Some(p.point()),
            Self::MovePin { to, .. } => Some(*to),
            Self::SetParty { to, .. } => *to,
            _ => None,
        }
    }
    fn label(&self) -> &'static str {
        match self {
            Self::AddPin(_) => "New pin",
            Self::MovePin { .. } => "Move pin",
            Self::EditPin { .. } => "Change pin links",
            Self::RemovePin { .. } => "Remove pin",
            Self::SetParty { to: Some(_), .. } => "Place party",
            Self::SetParty { to: None, .. } => "Remove party",
        }
    }
}
struct EditDraft {
    identity: EditIdentity,
    accepted: MapFields,
    raw: Value,
    name: TextEdit,
    kind: MapKind,
    location_ids: Vec<String>,
    selection: Option<String>,
    pin_location: Option<String>,
    pin_destination: Option<String>,
    pin_label: TextEdit,
    mode: PlacementMode,
    ghost: Option<Ghost>,
}
impl EditDraft {
    fn from_wire(campaign_id: &str, revision: u64, raw: Value) -> Result<Self, String> {
        let accepted: MapFields = serde_json::from_value(raw.clone())
            .map_err(|e| format!("Map authoring data is unsupported: {e}"))?;
        accepted.validate_accepted()?;
        if campaign_id.trim().is_empty() {
            return Err("No active campaign.".into());
        }
        Ok(Self {
            identity: EditIdentity {
                campaign_id: campaign_id.into(),
                map_id: accepted.id.clone(),
                expected_revision: revision,
                draft_epoch: epoch(),
            },
            name: TextEdit::new(&accepted.name).with_input_budget(InputBudget::chars(MAX_NAME)),
            kind: accepted.kind,
            location_ids: accepted.location_ids.clone(),
            accepted,
            raw,
            selection: None,
            pin_location: None,
            pin_destination: None,
            pin_label: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_NAME)),
            mode: PlacementMode::Select,
            ghost: None,
        })
    }
    fn metadata_dirty(&self) -> bool {
        self.name.text != self.accepted.name
            || self.kind != self.accepted.kind
            || self.location_ids != self.accepted.location_ids
    }
    fn pin_form_dirty(&self) -> bool {
        if let Some(pin) = self
            .selection
            .as_ref()
            .and_then(|id| self.accepted.pins.iter().find(|p| &p.id == id))
        {
            self.pin_location.as_ref() != Some(&pin.location_id)
                || self.pin_destination != pin.destination_map_id
                || self.pin_label.text != pin.label
        } else {
            self.pin_location.is_some()
                || self.pin_destination.is_some()
                || !self.pin_label.text.is_empty()
        }
    }
    fn dirty(&self) -> bool {
        self.metadata_dirty() || self.pin_form_dirty() || self.ghost.is_some()
    }
    fn select(&mut self, id: Option<&str>) -> Result<(), String> {
        if self.pin_form_dirty() || self.ghost.is_some() {
            return Err("Confirm or discard current pin/placement draft first.".into());
        }
        if let Some(id) = id {
            let p = self
                .accepted
                .pins
                .iter()
                .find(|p| p.id == id)
                .ok_or("Pin is unavailable.")?;
            self.selection = Some(p.id.clone());
            self.pin_location = Some(p.location_id.clone());
            self.pin_destination = p.destination_map_id.clone();
            self.pin_label =
                TextEdit::new(&p.label).with_input_budget(InputBudget::chars(MAX_NAME));
        } else {
            self.clear_pin();
        }
        self.mode = PlacementMode::Select;
        self.identity.draft_epoch = epoch();
        Ok(())
    }
    fn clear_pin(&mut self) {
        self.selection = None;
        self.pin_location = None;
        self.pin_destination = None;
        self.pin_label = TextEdit::new("").with_input_budget(InputBudget::chars(MAX_NAME));
    }
    fn require_placement(&self) -> Result<(), String> {
        if self.metadata_dirty() {
            return Err("Apply or discard map metadata before placing markers.".into());
        }
        if self.ghost.is_some() {
            return Err("Confirm or cancel current placement first.".into());
        }
        Ok(())
    }
    fn links(
        &self,
        catalog: &Catalog,
        prior: Option<&Pin>,
    ) -> Result<(String, Option<String>, String), String> {
        catalog.validate()?;
        let location = self
            .pin_location
            .as_ref()
            .ok_or("Choose a location for the pin.")?;
        if !catalog.contains_location(location) && prior.is_none_or(|p| p.location_id != *location)
        {
            return Err("Choose an active location.".into());
        }
        if let Some(destination) = &self.pin_destination
            && (destination == &self.accepted.id
                || (!catalog.contains_map(destination)
                    && prior.is_none_or(|p| p.destination_map_id.as_ref() != Some(destination))))
        {
            return Err("Choose a different active map for the shortcut.".into());
        }
        let label = self.pin_label.text.trim();
        if label.chars().count() > MAX_NAME && prior.is_none_or(|p| p.label != label) {
            return Err("Pin label is too long.".into());
        }
        Ok((location.clone(), self.pin_destination.clone(), label.into()))
    }
}

#[derive(Default)]
pub struct MapEditor {
    draft: Option<EditDraft>,
    stale_input: TextEdit,
}
impl MapEditor {
    pub fn open(&mut self, campaign_id: &str, revision: u64, map: Value) -> Result<(), String> {
        if self.is_dirty() {
            return Err("Retain or discard the current map draft before opening another.".into());
        }
        self.draft = Some(EditDraft::from_wire(campaign_id, revision, map)?);
        Ok(())
    }
    pub fn rebase_clean(
        &mut self,
        campaign_id: &str,
        revision: u64,
        map: Value,
    ) -> Result<(), String> {
        if self.is_dirty() {
            return Err("Map draft retained; cannot refresh it silently.".into());
        }
        let old = self.draft.as_ref().ok_or("No map draft.")?;
        let mut next = EditDraft::from_wire(campaign_id, revision, map)?;
        if next.identity.campaign_id != old.identity.campaign_id
            || next.identity.map_id != old.identity.map_id
            || next.identity.expected_revision < old.identity.expected_revision
        {
            return Err("Map refresh identity differs.".into());
        }
        if let Some(id) = old.selection.as_deref()
            && next.accepted.pins.iter().any(|p| p.id == id)
        {
            next.select(Some(id))?;
        }
        self.draft = Some(next);
        Ok(())
    }
    fn bound_name(&mut self, epoch: u64) -> &mut TextEdit {
        if let Some(d) = &mut self.draft
            && d.identity.draft_epoch == epoch
            && d.ghost.is_none()
        {
            return &mut d.name;
        }
        &mut self.stale_input
    }
    fn bound_pin_label(&mut self, epoch: u64) -> &mut TextEdit {
        if let Some(d) = &mut self.draft
            && d.identity.draft_epoch == epoch
            && d.ghost.is_none()
        {
            return &mut d.pin_label;
        }
        &mut self.stale_input
    }
    pub fn clear(&mut self) -> Result<(), String> {
        if self.is_dirty() {
            return Err("Confirm or discard the current map draft first.".into());
        }
        self.draft = None;
        Ok(())
    }
    pub fn identity(&self) -> Option<&EditIdentity> {
        self.draft.as_ref().map(|d| &d.identity)
    }
    #[cfg(test)]
    pub fn accepted(&self) -> Option<&MapFields> {
        self.draft.as_ref().map(|d| &d.accepted)
    }
    pub fn is_dirty(&self) -> bool {
        self.draft.as_ref().is_some_and(EditDraft::dirty)
    }
    pub fn selected_pin(&self) -> Option<&Pin> {
        let d = self.draft.as_ref()?;
        let id = d.selection.as_ref()?;
        d.accepted.pins.iter().find(|p| &p.id == id)
    }
    pub fn ghost(&self) -> Option<&Ghost> {
        self.draft.as_ref()?.ghost.as_ref()
    }
    pub fn mode(&self) -> PlacementMode {
        self.draft
            .as_ref()
            .map_or(PlacementMode::Select, |d| d.mode)
    }
    #[cfg(test)]
    pub fn name_edit(&mut self) -> Option<&mut TextEdit> {
        self.draft.as_mut().map(|d| &mut d.name)
    }
    #[cfg(test)]
    pub fn pin_label_edit(&mut self) -> Option<&mut TextEdit> {
        self.draft.as_mut().map(|d| &mut d.pin_label)
    }
    pub fn set_kind(&mut self, kind: MapKind) {
        if let Some(d) = &mut self.draft {
            d.kind = kind;
        }
    }
    pub fn toggle_location(&mut self, id: &str, catalog: &Catalog) -> Result<(), String> {
        catalog.validate()?;
        toggle_location(
            &mut self.draft.as_mut().ok_or("No map draft.")?.location_ids,
            id,
            catalog,
        )
    }
    pub fn select_pin(&mut self, id: Option<&str>) -> Result<(), String> {
        self.draft.as_mut().ok_or("No map draft.")?.select(id)
    }
    pub fn set_pin_location(&mut self, id: &str, catalog: &Catalog) -> Result<(), String> {
        catalog.validate()?;
        if !catalog.contains_location(id) {
            return Err("Choose an active location.".into());
        }
        let d = self.draft.as_mut().ok_or("No map draft.")?;
        if d.ghost.is_some() {
            return Err("Confirm or cancel current placement first.".into());
        }
        d.pin_location = Some(id.into());
        Ok(())
    }
    pub fn set_pin_destination(
        &mut self,
        id: Option<&str>,
        catalog: &Catalog,
    ) -> Result<(), String> {
        catalog.validate()?;
        let d = self.draft.as_mut().ok_or("No map draft.")?;
        if d.ghost.is_some() {
            return Err("Confirm or cancel current placement first.".into());
        }
        if id.is_some_and(|id| id == d.accepted.id || !catalog.contains_map(id)) {
            return Err("Choose a different active map.".into());
        }
        d.pin_destination = id.map(str::to_owned);
        Ok(())
    }
    pub fn arm(&mut self, mode: PlacementMode) -> Result<(), String> {
        let d = self.draft.as_mut().ok_or("No map draft.")?;
        d.require_placement()?;
        if mode == PlacementMode::PlacePin && d.selection.is_some() {
            return Err("Choose New pin before placing another.".into());
        }
        if mode == PlacementMode::PlaceParty && d.pin_form_dirty() {
            return Err("Stage or discard the pin draft first.".into());
        }
        if d.mode != mode {
            d.mode = mode;
            d.identity.draft_epoch = epoch();
        }
        Ok(())
    }
    /// Capture authoritative dimensions and the current local tool identity
    /// with the exact viewport/camera of the rendered map.
    pub fn canvas_scope(&self, viewport: Viewport, camera: Camera) -> Result<CanvasScope, String> {
        let d = self.draft.as_ref().ok_or("No map draft.")?;
        let geometry = Geometry::new([d.accepted.width, d.accepted.height], viewport, camera)
            .ok_or("Map geometry is unavailable.")?;
        Ok(CanvasScope {
            identity: d.identity.clone(),
            mode: d.mode,
            geometry,
            viewport,
            camera,
        })
    }
    /// A canvas click is only a ghost. Geometry is the same normalized image
    /// transform used by the map renderer. Out-of-map clicks reject, not clamp.
    pub fn stage_click(
        &mut self,
        scope: &CanvasScope,
        screen: Point,
        catalog: &Catalog,
    ) -> Result<(), String> {
        let point = scope.geometry.screen_to_map(screen);
        if !point.in_map()
            || !(0.0..=scope.viewport.width).contains(&screen.x)
            || !(0.0..=scope.viewport.height).contains(&screen.y)
        {
            return Err("Choose a point on the map image.".into());
        }
        let d = self.draft.as_mut().ok_or("No map draft.")?;
        d.require_placement()?;
        if d.identity != scope.identity || d.mode != scope.mode {
            return Err("Stale map placement gesture.".into());
        }
        let ghost = match d.mode {
            PlacementMode::PlacePin => {
                let (location_id, destination_map_id, label) = d.links(catalog, None)?;
                Ghost::AddPin(Pin {
                    id: String::new(),
                    x: point.x,
                    y: point.y,
                    location_id,
                    label,
                    destination_map_id,
                })
            }
            PlacementMode::PlaceParty => Ghost::SetParty {
                from: d.accepted.party,
                to: Some(point),
            },
            PlacementMode::Select => return Err("Arm a placement tool first.".into()),
        };
        d.mode = PlacementMode::Select;
        d.ghost = Some(ghost);
        Ok(())
    }
    pub fn stage_move(&mut self, scope: &CanvasScope, movement: AnchorMove) -> Result<(), String> {
        let d = self.draft.as_mut().ok_or("No map draft.")?;
        d.require_placement()?;
        if d.mode != PlacementMode::Select
            || d.identity != scope.identity
            || scope.mode != PlacementMode::Select
        {
            return Err("Stale or armed placement gesture.".into());
        }
        if d.pin_form_dirty() {
            return Err("Stage or discard pin links before moving.".into());
        }
        if movement.map_id != d.identity.map_id
            || movement.expected_revision != d.identity.expected_revision
            || !movement.destination.in_map()
        {
            return Err("Stale or off-map placement movement.".into());
        }
        let ghost = match movement.anchor.kind {
            AnchorKind::Pin => {
                let pin = d
                    .accepted
                    .pins
                    .iter()
                    .find(|p| p.id == movement.anchor.id)
                    .ok_or("Pin is unavailable.")?;
                if pin.point() != movement.original {
                    return Err("Pin moved since the gesture began.".into());
                }
                Ghost::MovePin {
                    id: pin.id.clone(),
                    from: movement.original,
                    to: movement.destination,
                }
            }
            AnchorKind::Party => {
                if movement.anchor.id != "party" || d.accepted.party != Some(movement.original) {
                    return Err("Party marker changed since gesture began.".into());
                }
                Ghost::SetParty {
                    from: d.accepted.party,
                    to: Some(movement.destination),
                }
            }
            AnchorKind::Token => {
                return Err("Token movement uses its independent verified preview command.".into());
            }
        };
        d.mode = PlacementMode::Select;
        d.ghost = Some(ghost);
        Ok(())
    }
    pub fn stage_pin_links(&mut self, catalog: &Catalog) -> Result<(), String> {
        let d = self.draft.as_mut().ok_or("No map draft.")?;
        d.require_placement()?;
        let id = d.selection.as_ref().ok_or("Select a pin first.")?;
        let prior = d
            .accepted
            .pins
            .iter()
            .find(|p| &p.id == id)
            .ok_or("Pin is unavailable.")?;
        let (location_id, destination_map_id, label) = d.links(catalog, Some(prior))?;
        d.ghost = Some(Ghost::EditPin {
            id: id.clone(),
            location_id,
            destination_map_id,
            label,
        });
        d.mode = PlacementMode::Select;
        Ok(())
    }
    pub fn stage_remove_pin(&mut self) -> Result<(), String> {
        let d = self.draft.as_mut().ok_or("No map draft.")?;
        d.require_placement()?;
        if d.pin_form_dirty() {
            return Err("Discard or apply changed pin links first.".into());
        }
        let id = d.selection.as_ref().ok_or("Select a pin first.")?;
        d.ghost = Some(Ghost::RemovePin { id: id.clone() });
        Ok(())
    }
    pub fn stage_remove_party(&mut self) -> Result<(), String> {
        let d = self.draft.as_mut().ok_or("No map draft.")?;
        d.require_placement()?;
        if d.pin_form_dirty() || d.accepted.party.is_none() {
            return Err("No party marker available, or a pin draft is pending.".into());
        }
        d.ghost = Some(Ghost::SetParty {
            from: d.accepted.party,
            to: None,
        });
        Ok(())
    }
    pub fn cancel_placement(&mut self) {
        if let Some(d) = &mut self.draft {
            d.ghost = None;
            d.mode = PlacementMode::Select;
            d.clear_pin();
            d.identity.draft_epoch = epoch();
        }
    }
    pub fn discard(&mut self) {
        if let Some(d) = self.draft.take() {
            self.draft =
                EditDraft::from_wire(&d.identity.campaign_id, d.identity.expected_revision, d.raw)
                    .ok();
        }
    }
    pub fn candidate(
        &self,
        campaign_id: &str,
        revision: u64,
        catalog: &Catalog,
    ) -> Result<UpdateSubmission, String> {
        catalog.validate()?;
        let d = self.draft.as_ref().ok_or("No map draft.")?;
        if d.identity.campaign_id != campaign_id || d.identity.expected_revision != revision {
            return Err("Map draft is stale.".into());
        }
        let mut map = d.accepted.clone();
        if let Some(ghost) = &d.ghost {
            if d.metadata_dirty() {
                return Err("Apply map metadata separately from a placement.".into());
            }
            if !matches!(ghost, Ghost::AddPin(_) | Ghost::EditPin { .. }) && d.pin_form_dirty() {
                return Err("Pin form changed after staging ghost; cancel and stage again.".into());
            }
            match ghost {
                Ghost::AddPin(pin) => {
                    if d.links(catalog, None)?
                        != (
                            pin.location_id.clone(),
                            pin.destination_map_id.clone(),
                            pin.label.clone(),
                        )
                    {
                        return Err(
                            "Pin form changed after staging ghost; cancel and stage again.".into(),
                        );
                    }
                    if !catalog.contains_location(&pin.location_id)
                        || pin
                            .destination_map_id
                            .as_ref()
                            .is_some_and(|id| id == &map.id || !catalog.contains_map(id))
                    {
                        return Err("A pin link is no longer active.".into());
                    }
                    map.pins.push(pin.clone());
                }
                Ghost::MovePin { id, from, to } => {
                    let pin = map
                        .pins
                        .iter_mut()
                        .find(|p| &p.id == id)
                        .ok_or("Pin is unavailable.")?;
                    if pin.point() != *from || !to.in_map() {
                        return Err("Pin movement is stale or off-map.".into());
                    }
                    pin.x = to.x;
                    pin.y = to.y;
                }
                Ghost::EditPin {
                    id,
                    location_id,
                    destination_map_id,
                    label,
                } => {
                    let prior = d
                        .accepted
                        .pins
                        .iter()
                        .find(|p| &p.id == id)
                        .ok_or("Pin unavailable.")?;
                    if d.links(catalog, Some(prior))?
                        != (
                            location_id.clone(),
                            destination_map_id.clone(),
                            label.clone(),
                        )
                    {
                        return Err(
                            "Pin form changed after staging ghost; cancel and stage again.".into(),
                        );
                    }
                    let pin = map
                        .pins
                        .iter_mut()
                        .find(|p| &p.id == id)
                        .ok_or("Pin unavailable.")?;
                    if pin.location_id != *location_id && !catalog.contains_location(location_id) {
                        return Err("Location link is unavailable.".into());
                    }
                    if destination_map_id.as_ref().is_some_and(|destination| {
                        destination == &map.id
                            || (pin.destination_map_id.as_ref() != Some(destination)
                                && !catalog.contains_map(destination))
                    }) {
                        return Err("Map link unavailable.".into());
                    }
                    pin.location_id = location_id.clone();
                    pin.destination_map_id = destination_map_id.clone();
                    pin.label = label.clone();
                }
                Ghost::RemovePin { id } => map.pins.retain(|p| &p.id != id),
                Ghost::SetParty { from, to } => {
                    if map.party != *from || to.is_some_and(|p| !p.in_map()) {
                        return Err("Party marker is stale or off-map.".into());
                    }
                    map.party = *to;
                }
            }
        } else {
            if d.pin_form_dirty() {
                return Err("Stage a pin change or discard the form first.".into());
            }
            if !d.metadata_dirty() {
                return Err("No map changes to apply.".into());
            }
            map.name = if d.name.text == d.accepted.name {
                d.name.text.clone()
            } else {
                name(&d.name.text)?
            };
            map.kind = d.kind;
            if d.location_ids
                .iter()
                .any(|id| !d.accepted.location_ids.contains(id) && !catalog.contains_location(id))
            {
                return Err("An attachment is no longer active.".into());
            }
            map.location_ids = d.location_ids.clone();
        }
        Ok(UpdateSubmission {
            identity: d.identity.clone(),
            params: UpdateParams {
                map,
                expected_revision: revision,
            },
            before: d.accepted.clone(),
            before_raw: d.raw.clone(),
        })
    }
    pub fn accept(
        &mut self,
        submission: &UpdateSubmission,
        campaign_id: &str,
        revision: u64,
        map: Value,
        catalog: &Catalog,
    ) -> Result<(), String> {
        if !submission.matches_ack(campaign_id, revision, &map)
            || self
                .candidate(
                    &submission.identity.campaign_id,
                    submission.identity.expected_revision,
                    catalog,
                )
                .ok()
                .as_ref()
                != Some(submission)
        {
            return Err(
                "Map acknowledgement differs from submitted draft; retain and reconcile.".into(),
            );
        }
        let old = self.draft.as_ref().ok_or("Map draft unavailable.")?;
        let mut next = EditDraft::from_wire(campaign_id, revision, map)?;
        let select = if matches!(old.ghost, Some(Ghost::AddPin(_))) {
            next.accepted
                .pins
                .iter()
                .find(|p| !old.accepted.pins.iter().any(|before| before.id == p.id))
                .map(|p| p.id.clone())
        } else {
            old.selection.clone()
        };
        if let Some(id) = select
            && next.accepted.pins.iter().any(|p| p.id == id)
        {
            next.select(Some(&id))?;
        }
        self.draft = Some(next);
        Ok(())
    }
}

fn tint(s: &str) -> rune::Color {
    hex(s).expect("static color")
}
fn label(s: impl Into<String>) -> El {
    text(s)
        .font(TextStyle::new(13., 400.))
        .color(tint("#d1dce0"))
        .wrap()
}
fn button<S: 'static>(
    kit: &Kit,
    key: String,
    title: &str,
    active: bool,
    enabled: bool,
    action: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(title)
        .variant(if active {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .disabled(!enabled)
        .on_press(action)
        .build(kit)
        .key(key)
}
fn field<S: 'static>(
    key: String,
    name: &str,
    edit: &TextEdit,
    lens: impl Fn(&mut S) -> &mut TextEdit + 'static,
) -> El {
    text_input(edit, rune::tok::type_::BODY)
        .key(key)
        .label(name)
        .single_line()
        .w_full()
        .min_h(32.)
        .padding(8.)
        .fill(tint("#26343c"))
        .border(1., tint("#677b80"))
        .radius(5.)
        .color(tint("#e8e3d8"))
        .on_edit(lens)
}

/// Explicit create controls. The image button delegates to the host app's
/// picker/prepare flow; the Create callback must obtain guarded candidate().
pub struct CreateActions<S> {
    pub choose_image: fn(&mut S),
    pub cancel_image: fn(&mut S, &crate::image_jobs::Ticket),
    pub image_ticket: Option<crate::image_jobs::Ticket>,
    pub image_available: bool,
    pub image_cancel_available: bool,
    pub confirm: fn(&mut S),
    pub discard: fn(&mut S),
}
pub fn create_view<S: 'static>(
    editor: &MapCreateEditor,
    catalog: &Catalog,
    kit: &Kit,
    prefix: &str,
    lens: fn(&mut S) -> &mut MapCreateEditor,
    actions: CreateActions<S>,
) -> El {
    let CreateActions {
        choose_image,
        cancel_image,
        image_ticket,
        image_available,
        image_cancel_available,
        confirm,
        discard,
    } = actions;
    let Some(d) = &editor.draft else {
        return label("Start a new map draft.");
    };
    let epoch = d.guard.draft_epoch;
    let mut pane = col()
        .gap(7.)
        .padding(8.)
        .w_full()
        .child(label("New map · no record created until confirmed"))
        .child(if d.pending.is_some() {
            label(&d.name.text).key(format!("{prefix}-name"))
        } else {
            field(format!("{prefix}-name"), "Map name", &d.name, move |s| {
                lens(s).bound_name(epoch)
            })
        })
        .child(label("Map kind"));
    let mut kinds = row().gap(4.).scroll_x();
    for kind in MapKind::ALL {
        kinds = kinds.child(button(
            kit,
            format!("{prefix}-kind-{}", kind.label()),
            kind.label(),
            d.kind == kind,
            d.pending.is_none(),
            move |s| {
                if lens(s).guard().is_some_and(|g| g.draft_epoch == epoch) {
                    lens(s).set_kind(kind);
                }
            },
        ));
    }
    pane = pane
        .child(kinds)
        .child(label("Attached locations (optional)"));
    for (index, choice) in catalog.locations.iter().take(MAX_CHOICES).enumerate() {
        let id = choice.id.clone();
        let cat = catalog.clone();
        pane = pane.child(button(
            kit,
            format!("{prefix}-location-{index}"),
            &choice.name,
            d.location_ids.contains(&id),
            d.pending.is_none(),
            move |s| {
                if lens(s).guard().is_some_and(|g| g.draft_epoch == epoch) {
                    let _ = lens(s).toggle_location(&id, &cat);
                }
            },
        ));
    }
    pane.child(label(
        d.prepared.as_ref().map_or("No prepared image".into(), |i| {
            format!("Prepared artwork · {} × {}", i.width, i.height)
        }),
    ))
    .child(
        row()
            .gap(5.)
            .child(button(
                kit,
                format!("{prefix}-image"),
                "Prepare selected image",
                false,
                image_available && d.pending.is_none(),
                move |s| {
                    if lens(s).guard().is_some_and(|g| g.draft_epoch == epoch) {
                        choose_image(s);
                    }
                },
            ))
            .child(button(
                kit,
                format!("{prefix}-cancel-image"),
                "Cancel preparation",
                false,
                image_cancel_available && d.pending.is_some(),
                move |s| {
                    if let Some(ticket) = &image_ticket {
                        cancel_image(s, ticket);
                    }
                },
            ))
            .child(button(
                kit,
                format!("{prefix}-create"),
                "Create map",
                true,
                d.pending.is_none() && d.prepared.is_some() && !d.name.text.trim().is_empty(),
                move |s| {
                    if lens(s).guard().is_some_and(|g| g.draft_epoch == epoch) {
                        confirm(s);
                    }
                },
            ))
            .child(button(
                kit,
                format!("{prefix}-discard"),
                "Discard draft",
                false,
                true,
                move |s| {
                    if lens(s).guard().is_some_and(|g| g.draft_epoch == epoch) {
                        discard(s);
                    }
                },
            )),
    )
}

/// Metadata and pin/party placement controls. Actual canvas clicks or drags
/// call stage_click/stage_move; the ghost remains local until Confirm.
pub struct EditActions<S> {
    pub confirm: fn(&mut S),
    pub discard: fn(&mut S),
    pub cancel_placement: fn(&mut S),
}
pub fn edit_view<S: 'static>(
    editor: &MapEditor,
    catalog: &Catalog,
    kit: &Kit,
    prefix: &str,
    lens: fn(&mut S) -> &mut MapEditor,
    actions: EditActions<S>,
) -> El {
    let EditActions {
        confirm,
        discard,
        cancel_placement,
    } = actions;
    let Some(d) = &editor.draft else {
        return label("Open a map to author its placements.");
    };
    let epoch = d.identity.draft_epoch;
    let bound = move |s: &mut S| lens(s).identity().is_some_and(|i| i.draft_epoch == epoch);
    let mut pane = col()
        .w_full()
        .gap(7.)
        .padding(8.)
        .child(label(if d.dirty() {
            "Unsaved map authoring draft"
        } else {
            "Accepted map authoring"
        }))
        .child(field(
            format!("{prefix}-name"),
            "Map name",
            &d.name,
            move |s| lens(s).bound_name(epoch),
        ))
        .child(label("Map kind / attached locations"));
    let mut kinds = row().gap(4.).scroll_x();
    for kind in MapKind::ALL {
        kinds = kinds.child(button(
            kit,
            format!("{prefix}-kind-{}", kind.label()),
            kind.label(),
            d.kind == kind,
            d.ghost.is_none(),
            move |s| {
                if bound(s) {
                    lens(s).set_kind(kind);
                }
            },
        ));
    }
    pane = pane.child(kinds);
    for (index, c) in catalog.locations.iter().take(MAX_CHOICES).enumerate() {
        let id = c.id.clone();
        let cat = catalog.clone();
        pane = pane.child(button(
            kit,
            format!("{prefix}-attach-{index}"),
            &c.name,
            d.location_ids.contains(&id),
            d.ghost.is_none(),
            move |s| {
                if bound(s) {
                    let _ = lens(s).toggle_location(&id, &cat);
                }
            },
        ));
    }
    for id in d
        .location_ids
        .iter()
        .filter(|id| !catalog.contains_location(id))
    {
        let old = id.clone();
        let cat = catalog.clone();
        pane = pane.child(button(
            kit,
            format!("{prefix}-detach-unavailable-{id}"),
            "Remove unavailable attachment",
            false,
            true,
            move |s| {
                if bound(s) {
                    let _ = lens(s).toggle_location(&old, &cat);
                }
            },
        ));
    }
    pane = pane.child(
        row()
            .gap(4.)
            .child(button(
                kit,
                format!("{prefix}-apply-metadata"),
                "Apply metadata",
                true,
                d.metadata_dirty() && !d.pin_form_dirty() && d.ghost.is_none(),
                move |s| {
                    if bound(s) {
                        confirm(s);
                    }
                },
            ))
            .child(button(
                kit,
                format!("{prefix}-discard"),
                "Discard draft",
                false,
                d.dirty(),
                move |s| {
                    if bound(s) {
                        discard(s);
                    }
                },
            )),
    );
    pane = pane.child(label("Pins and party marker · deliberate placement"));
    let mut pins = row().gap(4.).scroll_x().child(button(
        kit,
        format!("{prefix}-new-pin"),
        "New pin",
        d.selection.is_none(),
        !d.pin_form_dirty() && d.ghost.is_none(),
        move |s| {
            if bound(s) {
                let _ = lens(s).select_pin(None);
            }
        },
    ));
    for (index, p) in d.accepted.pins.iter().take(MAX_CHOICES).enumerate() {
        let id = p.id.clone();
        pins = pins.child(button(
            kit,
            format!("{prefix}-pin-{index}"),
            if p.label.is_empty() { "Pin" } else { &p.label },
            d.selection.as_ref() == Some(&id),
            !d.pin_form_dirty() && d.ghost.is_none(),
            move |s| {
                if bound(s) {
                    let _ = lens(s).select_pin(Some(&id));
                }
            },
        ));
    }
    pane = pane.child(pins).child(field(
        format!("{prefix}-pin-label"),
        "Private pin label",
        &d.pin_label,
        move |s| lens(s).bound_pin_label(epoch),
    ));
    for (index, c) in catalog.locations.iter().take(MAX_CHOICES).enumerate() {
        let id = c.id.clone();
        let cat = catalog.clone();
        pane = pane.child(button(
            kit,
            format!("{prefix}-pin-location-{index}"),
            &c.name,
            d.pin_location.as_ref() == Some(&id),
            d.ghost.is_none(),
            move |s| {
                if bound(s) {
                    let _ = lens(s).set_pin_location(&id, &cat);
                }
            },
        ));
    }
    pane = pane.child(label("Optional linked map shortcut"));
    let cat = catalog.clone();
    pane = pane.child(button(
        kit,
        format!("{prefix}-destination-none"),
        "No shortcut",
        d.pin_destination.is_none(),
        d.ghost.is_none(),
        move |s| {
            if bound(s) {
                let _ = lens(s).set_pin_destination(None, &cat);
            }
        },
    ));
    for (index, c) in catalog
        .maps
        .iter()
        .filter(|c| c.id != d.accepted.id)
        .take(MAX_CHOICES)
        .enumerate()
    {
        let id = c.id.clone();
        let cat = catalog.clone();
        pane = pane.child(button(
            kit,
            format!("{prefix}-destination-{index}"),
            &c.name,
            d.pin_destination.as_ref() == Some(&id),
            d.ghost.is_none(),
            move |s| {
                if bound(s) {
                    let _ = lens(s).set_pin_destination(Some(&id), &cat);
                }
            },
        ));
    }
    let cat = catalog.clone();
    let ready = !d.metadata_dirty() && d.ghost.is_none();
    pane = pane.child(
        row()
            .gap(4.)
            .scroll_x()
            .child(button(
                kit,
                format!("{prefix}-arm-pin"),
                "Place pin",
                d.mode == PlacementMode::PlacePin,
                ready && d.selection.is_none() && d.pin_location.is_some(),
                move |s| {
                    if bound(s) {
                        let _ = lens(s).arm(PlacementMode::PlacePin);
                    }
                },
            ))
            .child(button(
                kit,
                format!("{prefix}-arm-party"),
                "Place party",
                d.mode == PlacementMode::PlaceParty,
                ready && !d.pin_form_dirty(),
                move |s| {
                    if bound(s) {
                        let _ = lens(s).arm(PlacementMode::PlaceParty);
                    }
                },
            ))
            .child(button(
                kit,
                format!("{prefix}-relink"),
                "Stage pin edit",
                false,
                ready && d.selection.is_some() && d.pin_form_dirty(),
                move |s| {
                    if bound(s) {
                        let _ = lens(s).stage_pin_links(&cat);
                    }
                },
            ))
            .child(button(
                kit,
                format!("{prefix}-remove-pin"),
                "Stage remove pin",
                false,
                ready && d.selection.is_some() && !d.pin_form_dirty(),
                move |s| {
                    if bound(s) {
                        let _ = lens(s).stage_remove_pin();
                    }
                },
            ))
            .child(button(
                kit,
                format!("{prefix}-remove-party"),
                "Stage remove party",
                false,
                ready && d.accepted.party.is_some() && !d.pin_form_dirty(),
                move |s| {
                    if bound(s) {
                        let _ = lens(s).stage_remove_party();
                    }
                },
            )),
    );
    if let Some(ghost) = &d.ghost {
        pane = pane.child(
            label(match ghost.point() {
                Some(p) => format!(
                    "{} ghost · {:.3}, {:.3} · not committed",
                    ghost.label(),
                    p.x,
                    p.y
                ),
                None => format!("{} · not committed", ghost.label()),
            })
            .key(format!("{prefix}-ghost")),
        );
    } else if d.mode != PlacementMode::Select {
        pane = pane.child(label("Click on the fictional map to stage a ghost."));
    }
    pane.child(
        row()
            .gap(5.)
            .child(button(
                kit,
                format!("{prefix}-confirm-placement"),
                "Confirm placement",
                true,
                d.ghost.is_some(),
                move |s| {
                    if bound(s) {
                        confirm(s);
                    }
                },
            ))
            .child(button(
                kit,
                format!("{prefix}-cancel-placement"),
                "Cancel placement",
                false,
                d.ghost.is_some() || d.pin_form_dirty() || d.mode != PlacementMode::Select,
                move |s| {
                    if bound(s) {
                        cancel_placement(s);
                    }
                },
            )),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_canvas::{Camera, Viewport};
    fn catalog() -> Catalog {
        Catalog {
            locations: vec![
                NamedChoice {
                    id: "loc-a".into(),
                    name: "Lantern Inn".into(),
                },
                NamedChoice {
                    id: "loc-b".into(),
                    name: "Garden".into(),
                },
            ],
            maps: vec![
                NamedChoice {
                    id: "map-a".into(),
                    name: "Town".into(),
                },
                NamedChoice {
                    id: "map-b".into(),
                    name: "Inn".into(),
                },
            ],
        }
    }
    fn wire() -> Value {
        json!({"id":"map-a","name":"Town","kind":"City","image":{"type":"img","url":"assets/retained.webp"},
      "width":400,"height":300,"locationIds":["loc-a"],"pins":[{"id":"pin-1","x":0.3,"y":0.4,"locationId":"loc-a","label":"Private","destinationMapId":"map-b"}],
      "party":{"x":0.2,"y":0.6},"calibration":{"units":"feet","pixelsPerUnit":10.0},"grid":{"mode":"square"},"snap":true,
      "tokens":[{"id":"preserve-token"}],"templates":[{"id":"preserve-overlay"}],
      "visibility":{"fog":{"revealed":"preserve-mask"},"pins":{"pin-1":{"visible":true,"publicLabel":"Door"}},"tokens":{},"partyVisible":true,"publicTitle":null}})
    }
    fn acknowledge(s: &UpdateSubmission) -> Value {
        let mut result = s.before_raw.clone();
        let map = serde_json::to_value(&s.params.map).unwrap();
        for (k, v) in map.as_object().unwrap() {
            result[k] = v.clone();
        }
        for p in result["pins"].as_array_mut().unwrap() {
            if p["id"] == "" {
                p["id"] = json!("host-generated");
            }
        }
        result
    }
    #[test]
    fn explicit_create_uses_prepared_image_and_active_attachments() {
        let c = catalog();
        let mut e = MapCreateEditor::default();
        e.begin("synthetic", 4).unwrap();
        let guard = e.begin_prepare().unwrap();
        e.name_edit().unwrap().text = "  Lantern Road  ".into();
        e.set_kind(MapKind::City);
        e.toggle_location("loc-a", &c).unwrap();
        assert!(e.toggle_location("archived", &c).is_err());
        assert!(e.candidate("synthetic", 4, &c).is_err());
        let prepared = prepared_fixture();
        let mut stale = guard.clone();
        stale.guard.expected_revision += 1;
        assert!(e.accept_prepared(&stale, prepared.clone()).is_err());
        e.accept_prepared(&guard, prepared).unwrap();
        let s = e.candidate("synthetic", 4, &c).unwrap();
        assert_eq!(s.params.name, "Lantern Road");
        assert_eq!(
            serde_json::to_value(&s.params).unwrap()["locationIds"],
            json!(["loc-a"])
        );
        assert!(e.candidate("different", 4, &c).is_err());
        let mut ack = serde_json::to_value(&s.params).unwrap();
        ack.as_object_mut().unwrap().remove("expectedRevision");
        ack["id"] = json!("generated");
        ack["calibration"] = Value::Null;
        ack["grid"] = default_grid();
        ack["snap"] = json!(false);
        ack["tokens"] = json!([]);
        ack["templates"] = json!([]);
        ack["visibility"] = json!({"pins":{},"tokens":{},"partyVisible":false,"publicTitle":null,"fog":{"revealed":STANDARD.encode([0u8;8192])}});
        assert!(s.matches_ack("synthetic", 5, &ack));
        for (key, value) in [
            ("calibration", json!({"units":"feet","pixelsPerUnit":1.0})),
            ("grid", json!({"mode":"square"})),
            ("snap", json!(true)),
            ("id", json!("map-a")),
            (
                "visibility",
                json!({"pins":{},"tokens":{},"partyVisible":false,"publicTitle":null,"fog":{"revealed":STANDARD.encode([0u8;8192])},"unexpected":true}),
            ),
        ] {
            let mut wrong = ack.clone();
            wrong[key] = value;
            assert!(
                !s.matches_ack("synthetic", 5, &wrong),
                "accepted malformed {key}"
            );
        }
        let mut wrong = ack.clone();
        wrong["futureField"] = json!(true);
        assert!(!s.matches_ack("synthetic", 5, &wrong));
        assert!(s.matches_allocated_ack("synthetic", 5, &ack, ["archived"]));
        assert!(!s.matches_allocated_ack("synthetic", 5, &ack, ["generated"]));
        // UI may consume the ack after the worker has adopted the refreshed
        // map directory, which now contains this newly allocated map.
        let mut refreshed = c.clone();
        refreshed.maps.push(NamedChoice {
            id: "generated".into(),
            name: "Lantern Road".into(),
        });
        e.accept(&s, "synthetic", 5, &ack, &refreshed).unwrap();
        assert!(!e.is_dirty());
    }
    #[test]
    fn whole_map_update_retains_links_and_host_owned_fields() {
        let c = catalog();
        let mut e = MapEditor::default();
        e.open("synthetic", 7, wire()).unwrap();
        e.name_edit().unwrap().text = "Renamed town".into();
        e.toggle_location("loc-b", &c).unwrap();
        let s = e.candidate("synthetic", 7, &c).unwrap();
        let params = serde_json::to_value(&s.params).unwrap();
        assert_eq!(params["map"]["pins"], wire()["pins"]);
        assert_eq!(params["map"]["party"], wire()["party"]);
        assert_eq!(params["map"]["locationIds"], json!(["loc-a", "loc-b"]));
        for f in [
            "calibration",
            "grid",
            "snap",
            "tokens",
            "visibility",
            "templates",
        ] {
            assert!(params["map"].get(f).is_none());
        }
        let mut ack = acknowledge(&s);
        assert!(s.matches_ack("synthetic", 8, &ack));
        ack["tokens"] = json!([]);
        assert!(!s.matches_ack("synthetic", 8, &ack));
        e.accept(&s, "synthetic", 8, acknowledge(&s), &c).unwrap();
        assert!(!e.is_dirty());
    }
    #[test]
    fn ghost_click_confirm_move_and_cancel_are_revision_guarded() {
        let c = catalog();
        let mut e = MapEditor::default();
        e.open("synthetic", 7, wire()).unwrap();
        e.set_pin_location("loc-b", &c).unwrap();
        assert!(e.set_pin_destination(Some("map-a"), &c).is_err());
        e.set_pin_destination(Some("map-b"), &c).unwrap();
        e.pin_label_edit().unwrap().text = "Garden".into();
        e.arm(PlacementMode::PlacePin).unwrap();
        let scope = e
            .canvas_scope(Viewport::new(600., 300.), Camera::default())
            .unwrap();
        let g = scope.geometry();
        assert!(e.stage_click(&scope, Point::new(0., 0.), &c).is_err());
        e.stage_click(&scope, g.map_to_screen(Point::new(0.7, 0.25)), &c)
            .unwrap();
        assert_eq!(e.accepted().unwrap().pins.len(), 1);
        assert!(matches!(e.ghost(), Some(Ghost::AddPin(_))));
        let s = e.candidate("synthetic", 7, &c).unwrap();
        assert_eq!(s.params.map.pins.len(), 2);
        assert_eq!(s.params.map.pins[1].id, "");
        assert!(e.candidate("synthetic", 8, &c).is_err());
        let ack = acknowledge(&s);
        assert!(s.matches_ack("synthetic", 8, &ack));
        e.accept(&s, "synthetic", 8, ack, &c).unwrap();
        e.arm(PlacementMode::PlaceParty).unwrap();
        let scope = e
            .canvas_scope(Viewport::new(600., 300.), Camera::default())
            .unwrap();
        e.stage_click(
            &scope,
            scope.geometry().map_to_screen(Point::new(0.5, 0.8)),
            &c,
        )
        .unwrap();
        e.cancel_placement();
        assert_eq!(e.accepted().unwrap().party, Some(Point::new(0.2, 0.6)));
        assert!(!e.is_dirty());
        let movement = AnchorMove {
            map_id: "map-a".into(),
            expected_revision: 8,
            anchor: crate::map_canvas::AnchorKey {
                kind: AnchorKind::Party,
                id: "party".into(),
            },
            original: Point::new(0.2, 0.6),
            destination: Point::new(0.6, 0.7),
        };
        let scope = e
            .canvas_scope(Viewport::new(600., 300.), Camera::default())
            .unwrap();
        e.stage_move(&scope, movement).unwrap();
        let s = e.candidate("synthetic", 8, &c).unwrap();
        assert_eq!(s.params.map.party, Some(Point::new(0.6, 0.7)));
        assert!(s.matches_ack("synthetic", 9, &acknowledge(&s)));
    }
    #[test]
    fn relink_and_remove_prune_only_affected_visibility() {
        let c = catalog();
        let mut e = MapEditor::default();
        e.open("synthetic", 7, wire()).unwrap();
        e.select_pin(Some("pin-1")).unwrap();
        e.set_pin_location("loc-b", &c).unwrap();
        e.stage_pin_links(&c).unwrap();
        let s = e.candidate("synthetic", 7, &c).unwrap();
        let mut ack = acknowledge(&s);
        assert!(!s.matches_ack("synthetic", 8, &ack));
        ack["visibility"]["pins"] = json!({});
        assert!(s.matches_ack("synthetic", 8, &ack));
        ack["visibility"]["fog"]["revealed"] = json!("unrequested");
        assert!(!s.matches_ack("synthetic", 8, &ack));
    }
    #[test]
    fn update_ack_normalizes_legacy_labels_and_retains_all_unknown_fields() {
        let c = catalog();
        let mut raw = wire();
        raw["name"] = json!("  Town  ");
        raw["pins"][0]["label"] = json!("  Private  ");
        raw["futureHostSetting"] = json!({"opaque":[1,2,3]});
        let mut e = MapEditor::default();
        e.open("synthetic", 7, raw).unwrap();
        e.set_kind(MapKind::Region);
        let s = e.candidate("synthetic", 7, &c).unwrap();
        let mut ack = acknowledge(&s);
        ack["name"] = json!("Town");
        ack["pins"][0]["label"] = json!("Private");
        assert!(s.matches_ack("synthetic", 8, &ack));
        assert!(!s.matches_ack("synthetic", 7, &ack));
        let mut corrupt = ack.clone();
        corrupt.as_object_mut().unwrap().remove("futureHostSetting");
        assert!(!s.matches_ack("synthetic", 8, &corrupt));
        corrupt = ack.clone();
        corrupt["unexpectedFutureField"] = json!(true);
        assert!(!s.matches_ack("synthetic", 8, &corrupt));
        e.accept(&s, "synthetic", 8, ack, &c).unwrap();
        assert!(e.rebase_clean("synthetic", 7, wire()).is_err());
    }

    #[test]
    fn scoped_canvas_and_pin_form_callbacks_reject_stale_or_armed_gestures() {
        let c = catalog();
        let viewport = Viewport::new(600., 300.);
        let camera = Camera::default();
        let mut e = MapEditor::default();
        e.open("synthetic", 7, wire()).unwrap();
        let old_epoch = e.identity().unwrap().draft_epoch;
        e.select_pin(Some("pin-1")).unwrap();
        e.bound_pin_label(old_epoch).text = "late callback".into();
        assert_eq!(e.pin_label_edit().unwrap().text, "Private");
        let selected_epoch = e.identity().unwrap().draft_epoch;
        e.cancel_placement();
        e.bound_pin_label(selected_epoch).text = "late selected pin".into();
        assert_eq!(e.pin_label_edit().unwrap().text, "");
        let scope = e.canvas_scope(viewport, camera).unwrap();
        assert!(scope.matches_view(viewport, camera));
        assert!(!scope.matches_view(Viewport::new(500., 300.), camera));
        let movement = AnchorMove {
            map_id: "map-a".into(),
            expected_revision: 7,
            anchor: crate::map_canvas::AnchorKey {
                kind: AnchorKind::Party,
                id: "party".into(),
            },
            original: Point::new(0.2, 0.6),
            destination: Point::new(0.7, 0.7),
        };
        e.arm(PlacementMode::PlaceParty).unwrap();
        assert!(e.stage_move(&scope, movement.clone()).is_err());
        let armed = e.canvas_scope(viewport, camera).unwrap();
        assert!(e.stage_move(&armed, movement.clone()).is_err());
        e.cancel_placement();
        e.arm(PlacementMode::PlaceParty).unwrap();
        assert!(e.stage_click(&armed, Point::new(300., 150.), &c).is_err());
        // Same IDs/revision in another campaign cannot reuse a scope.
        let latest = e.canvas_scope(viewport, camera).unwrap();
        e.open("another campaign", 7, wire()).unwrap();
        e.arm(PlacementMode::PlaceParty).unwrap();
        assert!(e.stage_click(&latest, Point::new(300., 150.), &c).is_err());
        e.cancel_placement();
        let select_scope = e.canvas_scope(viewport, camera).unwrap();
        e.stage_move(&select_scope, movement).unwrap();
        assert!(e.ghost().is_some());
    }

    struct UiFixture {
        editor: MapEditor,
        create: MapCreateEditor,
        catalog: Catalog,
        creating: bool,
        created: Option<CreateSubmission>,
        updates: Vec<UpdateSubmission>,
    }

    fn prepared_fixture() -> PreparedImage {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(4, 3)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let p = campaign_media::prepare_image_base64(&STANDARD.encode(bytes.into_inner())).unwrap();
        PreparedImage {
            data_url: p.data_url,
            width: p.width,
            height: p.height,
        }
    }

    fn fixture_view(s: &UiFixture, _: &mut rune::Cx<UiFixture>) -> El {
        let kit = Kit::neutral(true);
        if s.creating {
            create_view(
                &s.create,
                &s.catalog,
                &kit,
                "new",
                |s: &mut UiFixture| &mut s.create,
                CreateActions::<UiFixture> {
                    choose_image: |s| {
                        let t = s.create.begin_prepare().unwrap();
                        s.create.accept_prepared(&t, prepared_fixture()).unwrap();
                    },
                    cancel_image: |_, _| {},
                    image_ticket: None,
                    image_available: true,
                    image_cancel_available: false,
                    confirm: |s| {
                        s.created = Some(s.create.candidate("synthetic", 7, &s.catalog).unwrap());
                        s.creating = false;
                    },
                    discard: |s| s.create.discard(),
                },
            )
        } else {
            let scope = s
                .editor
                .canvas_scope(Viewport::new(400., 300.), Camera::default())
                .unwrap();
            col()
                .child(edit_view(
                    &s.editor,
                    &s.catalog,
                    &kit,
                    "edit",
                    |s: &mut UiFixture| &mut s.editor,
                    EditActions::<UiFixture> {
                        confirm: |s| {
                            s.updates
                                .push(s.editor.candidate("synthetic", 7, &s.catalog).unwrap())
                        },
                        discard: |s| s.editor.discard(),
                        cancel_placement: |s| s.editor.cancel_placement(),
                    },
                ))
                .child(
                    rune::el()
                        .key("canvas-fixture")
                        .w(400.)
                        .h(300.)
                        .fill(tint("#426557"))
                        .on_press(move |s: &mut UiFixture| {
                            s.editor
                                .stage_click(&scope, Point::new(200., 150.), &s.catalog)
                                .unwrap();
                        }),
                )
        }
    }

    fn settle(rt: &mut rune::Runtime<UiFixture>) {
        for _ in 0..300 {
            if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                return;
            }
        }
        panic!("Rune map authoring fixture never settled");
    }
    fn tap(rt: &mut rune::Runtime<UiFixture>, key: &str) {
        let (x, y) = rt
            .find(key)
            .unwrap_or_else(|| panic!("Control {key} not mounted"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }

    #[test]
    fn image_prepare_rejects_uncommitted_map_name_composition() {
        let mut editor = MapEditor::default();
        editor.open("synthetic", 7, wire()).unwrap();
        let mut create = MapCreateEditor::default();
        create.begin("synthetic", 7).unwrap();
        let mut rt = rune::Runtime::new(
            UiFixture {
                editor,
                create,
                catalog: catalog(),
                creating: true,
                created: None,
                updates: vec![],
            },
            fixture_view,
            (1100., 1700.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "new-name");
        rt.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
        settle(&mut rt);
        assert!(rt.state.create.begin_prepare().is_err());
        assert!(!rt.state.create.preparing());
    }
    #[test]
    fn actual_rune_input_prepares_create_and_confirms_ghost_once() {
        let mut editor = MapEditor::default();
        editor.open("synthetic", 7, wire()).unwrap();
        let mut create = MapCreateEditor::default();
        create.begin("synthetic", 7).unwrap();
        let mut rt = rune::Runtime::new(
            UiFixture {
                editor,
                create,
                catalog: catalog(),
                creating: true,
                created: None,
                updates: vec![],
            },
            fixture_view,
            (1100., 1700.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "new-name");
        rt.paste("Moon Garden");
        settle(&mut rt);
        tap(&mut rt, "new-location-1");
        tap(&mut rt, "new-kind-City");
        tap(&mut rt, "new-image");
        assert!(rt.state.created.is_none());
        tap(&mut rt, "new-create");
        let created = rt.state.created.as_ref().unwrap();
        assert_eq!(created.params.name, "Moon Garden");
        assert_eq!(created.params.location_ids, ["loc-b"]);
        assert_eq!(created.params.kind, MapKind::City);
        tap(&mut rt, "edit-pin-location-1");
        tap(&mut rt, "edit-pin-label");
        rt.paste("Tea-house");
        settle(&mut rt);
        tap(&mut rt, "edit-arm-pin");
        tap(&mut rt, "canvas-fixture");
        assert!(rt.state.editor.ghost().is_some());
        assert_eq!(rt.state.editor.accepted().unwrap().pins.len(), 1);
        assert!(rt.state.updates.is_empty());
        tap(&mut rt, "edit-cancel-placement");
        assert!(rt.state.editor.ghost().is_none());
        tap(&mut rt, "edit-arm-party");
        tap(&mut rt, "canvas-fixture");
        assert!(rt.state.updates.is_empty());
        tap(&mut rt, "edit-confirm-placement");
        assert_eq!(rt.state.updates.len(), 1);
        assert_eq!(
            rt.state.updates[0].params.map.party,
            Some(Point::new(0.5, 0.5))
        );
    }
}
