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
    collections::{HashMap, HashSet},
    hash::{Hash, Hasher},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

const MAX_NAME: usize = 256;
const CHOICE_PAGE_SIZE: usize = 32;
const MAX_IMAGE_URL: usize = 4 * (10usize * 1024 * 1024).div_ceil(3) + 32;
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

fn epoch() -> u64 {
    NEXT_EPOCH.fetch_add(1, Ordering::Relaxed)
}

/// Pure presentation state; never part of a candidate, editor dirty flag,
/// recovery fields, workspace checkpoint or accepted map identity. Returning
/// to a previous page gives it a new generation, retiring earlier callbacks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ChoiceCursor {
    page: usize,
    generation: u64,
}
#[derive(Clone, Copy)]
struct ChoiceWindow {
    page: usize,
    pages: usize,
    start: usize,
    end: usize,
    total: usize,
}
impl ChoiceCursor {
    fn window(self, total: usize) -> ChoiceWindow {
        let pages = total.div_ceil(CHOICE_PAGE_SIZE).max(1);
        let page = self.page.min(pages - 1);
        let start = page * CHOICE_PAGE_SIZE;
        ChoiceWindow {
            page,
            pages,
            start,
            end: start.saturating_add(CHOICE_PAGE_SIZE).min(total),
            total,
        }
    }
    fn retire(&mut self, total: usize) {
        self.page = self.window(total).page;
        self.generation = epoch();
    }
    fn change(&mut self, prior: Self, next: usize, total: usize) -> bool {
        let window = self.window(total);
        if *self != prior || next >= window.pages || next.abs_diff(window.page) != 1 {
            return false;
        }
        *self = Self {
            page: next,
            generation: epoch(),
        };
        true
    }
}
impl ChoiceWindow {
    fn contains(self, index: usize) -> bool {
        (self.start..self.end).contains(&index)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ChoiceSection {
    Attachment,
    SelectedAttachment,
    Pin,
    Location,
    Destination,
}
impl ChoiceSection {
    const fn index(self) -> usize {
        match self {
            Self::Attachment => 0,
            Self::SelectedAttachment => 4,
            Self::Pin => 1,
            Self::Location => 2,
            Self::Destination => 3,
        }
    }
}
fn duplicate_names<'a>(names: impl Iterator<Item = &'a str>) -> HashSet<&'a str> {
    let mut seen = HashSet::new();
    let mut duplicates = HashSet::new();
    for name in names {
        if !seen.insert(name) {
            duplicates.insert(name);
        }
    }
    duplicates
}
fn choice_title(name: &str, id: &str, duplicates: &HashSet<&str>) -> String {
    if duplicates.contains(name) || name.is_empty() {
        format!("{} · {id}", if name.is_empty() { "Unnamed" } else { name })
    } else {
        name.into()
    }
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
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NamedChoice {
    pub id: String,
    pub name: String,
}
/// Only active locations/maps may be supplied for new links. Existing
/// unavailable attachments are retained unless explicitly removed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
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
    attachment_cursor: ChoiceCursor,
    selected_cursor: ChoiceCursor,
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
            attachment_cursor: ChoiceCursor::default(),
            selected_cursor: ChoiceCursor::default(),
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
        toggle_location(&mut d.location_ids, id, catalog)?;
        d.attachment_cursor.retire(catalog.locations.len());
        d.selected_cursor.retire(d.location_ids.len());
        Ok(())
    }
    fn attachment_current(&self, expected: &PrepareGuard, prior: ChoiceCursor) -> bool {
        self.draft.as_ref().is_some_and(|d| {
            &d.guard == expected && d.pending.is_none() && d.attachment_cursor == prior
        })
    }
    #[allow(clippy::too_many_arguments)] // exact callback admission fields
    fn attachment_row_current(
        &self,
        expected: &PrepareGuard,
        cursor: ChoiceCursor,
        review: bool,
        index: usize,
        id: &str,
        selected: bool,
        catalog: &Catalog,
    ) -> bool {
        self.draft.as_ref().is_some_and(|d| {
            &d.guard == expected
                && d.pending.is_none()
                && (if review {
                    d.selected_cursor
                } else {
                    d.attachment_cursor
                }) == cursor
                && (if review {
                    selected
                        && cursor.window(d.location_ids.len()).contains(index)
                        && d.location_ids.get(index).is_some_and(|v| v == id)
                } else {
                    cursor.window(catalog.locations.len()).contains(index)
                        && catalog.locations.get(index).is_some_and(|v| v.id == id)
                        && d.location_ids.iter().any(|v| v == id) == selected
                })
                && catalog.validate().is_ok()
        })
    }
    fn review_page(&mut self, expected: &PrepareGuard, prior: ChoiceCursor, next: usize) {
        if let Some(d) = self.draft.as_mut()
            && &d.guard == expected
            && d.pending.is_none()
        {
            d.selected_cursor.change(prior, next, d.location_ids.len());
        }
    }
    fn attachment_page(
        &mut self,
        expected: &PrepareGuard,
        prior: ChoiceCursor,
        next: usize,
        total: usize,
    ) {
        if self.attachment_current(expected, prior) {
            let _ = self
                .draft
                .as_mut()
                .unwrap()
                .attachment_cursor
                .change(prior, next, total);
        }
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
    choice_cursors: [ChoiceCursor; 5],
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
            choice_cursors: [ChoiceCursor::default(); 5],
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
        let d = self.draft.as_mut().ok_or("No map draft.")?;
        toggle_location(&mut d.location_ids, id, catalog)?;
        d.choice_cursors[ChoiceSection::Attachment.index()].retire(catalog.locations.len());
        d.choice_cursors[ChoiceSection::SelectedAttachment.index()].retire(d.location_ids.len());
        Ok(())
    }
    pub fn select_pin(&mut self, id: Option<&str>) -> Result<(), String> {
        let d = self.draft.as_mut().ok_or("No map draft.")?;
        d.select(id)?;
        for section in [
            ChoiceSection::Pin,
            ChoiceSection::Location,
            ChoiceSection::Destination,
        ] {
            d.choice_cursors[section.index()].generation = epoch();
        }
        Ok(())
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
        d.choice_cursors[ChoiceSection::Location.index()].generation = epoch();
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
        d.choice_cursors[ChoiceSection::Destination.index()].generation = epoch();
        Ok(())
    }
    fn chooser_current(
        &self,
        expected: &EditIdentity,
        section: ChoiceSection,
        prior: ChoiceCursor,
    ) -> bool {
        self.draft.as_ref().is_some_and(|d| {
            &d.identity == expected
                && d.ghost.is_none()
                && d.choice_cursors[section.index()] == prior
                && (section != ChoiceSection::Pin || !d.pin_form_dirty())
        })
    }
    fn chooser_page(
        &mut self,
        expected: &EditIdentity,
        section: ChoiceSection,
        prior: ChoiceCursor,
        next: usize,
        total: usize,
    ) {
        if self.chooser_current(expected, section, prior) {
            let _ = self.draft.as_mut().unwrap().choice_cursors[section.index()]
                .change(prior, next, total);
        }
    }
    #[allow(clippy::too_many_arguments)] // exact callback admission fields
    fn attachment_row_current(
        &self,
        expected: &EditIdentity,
        cursor: ChoiceCursor,
        review: bool,
        index: usize,
        id: &str,
        selected: bool,
        catalog: &Catalog,
    ) -> bool {
        let section = if review {
            ChoiceSection::SelectedAttachment
        } else {
            ChoiceSection::Attachment
        };
        self.chooser_current(expected, section, cursor)
            && self.draft.as_ref().is_some_and(|d| {
                (if review {
                    selected
                        && cursor.window(d.location_ids.len()).contains(index)
                        && d.location_ids.get(index).is_some_and(|v| v == id)
                } else {
                    cursor.window(catalog.locations.len()).contains(index)
                        && catalog.locations.get(index).is_some_and(|v| v.id == id)
                        && d.location_ids.iter().any(|v| v == id) == selected
                }) && catalog.validate().is_ok()
            })
    }
    #[allow(clippy::too_many_arguments)] // exact callback admission fields
    fn link_row_current(
        &self,
        expected: &EditIdentity,
        section: ChoiceSection,
        cursor: ChoiceCursor,
        index: Option<usize>,
        id: Option<&str>,
        previous: Option<&str>,
        catalog: &Catalog,
    ) -> bool {
        self.chooser_current(expected, section, cursor)
            && self.draft.as_ref().is_some_and(|d| {
                (match section {
                    ChoiceSection::Pin => {
                        d.selection.as_deref() == previous
                            && if let Some(i) = index {
                                cursor.window(d.accepted.pins.len()).contains(i)
                                    && d.accepted
                                        .pins
                                        .get(i)
                                        .is_some_and(|p| Some(p.id.as_str()) == id)
                            } else {
                                id.is_none()
                            }
                    }
                    ChoiceSection::Location => {
                        d.pin_location.as_deref() == previous
                            && index.is_some_and(|i| {
                                cursor.window(catalog.locations.len()).contains(i)
                                    && catalog
                                        .locations
                                        .get(i)
                                        .is_some_and(|c| Some(c.id.as_str()) == id)
                            })
                    }
                    ChoiceSection::Destination => {
                        d.pin_destination.as_deref() == previous
                            && if let Some(i) = index {
                                let eligible =
                                    || catalog.maps.iter().filter(|c| c.id != d.accepted.id);
                                cursor.window(eligible().count()).contains(i)
                                    && eligible().nth(i).is_some_and(|c| Some(c.id.as_str()) == id)
                            } else {
                                id.is_none()
                            }
                    }
                    _ => false,
                }) && previous != id
                    && catalog.validate().is_ok()
            })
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
/// Owner token supplied by the shell for the exact visible mount. Catalog and
/// owner comparisons are exact at admission; the digest only keys UI nodes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ChoiceOwner {
    pub host_generation: u64,
    pub mode_generation: u64,
    pub path: Option<PathBuf>,
    pub campaign_id: String,
    pub revision: u64,
    pub workspace_revision: u64,
    pub layout_id: crate::workspace::Id,
    pub pane_id: crate::workspace::Id,
    pub tab_id: crate::workspace::Id,
    pub map_mount_epoch: Option<u64>,
    pub directory_pane_epoch: Option<u64>,
}
struct ChoiceAdmission<S> {
    owner: Option<ChoiceOwner>,
    catalog: Arc<Catalog>,
    current: fn(&S) -> Option<ChoiceOwner>,
    catalog_current: fn(&S, &Catalog) -> bool,
}
impl<S> Clone for ChoiceAdmission<S> {
    fn clone(&self) -> Self {
        Self {
            owner: self.owner.clone(),
            catalog: self.catalog.clone(),
            current: self.current,
            catalog_current: self.catalog_current,
        }
    }
}
impl<S> ChoiceAdmission<S> {
    fn admits(&self, s: &S) -> bool {
        self.owner.is_some()
            && (self.current)(s) == self.owner
            && (self.catalog_current)(s, &self.catalog)
    }
    fn key(&self, prefix: &str, draft: u64, cursor: ChoiceCursor) -> String {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.owner.hash(&mut hasher);
        self.catalog.hash(&mut hasher);
        format!(
            "{prefix}-scope-{draft}-{}-{}-{:016x}",
            cursor.page,
            cursor.generation,
            hasher.finish()
        )
    }
}
fn choice_row(scope: &str, id: &str, content: El) -> El {
    col().key(format!("{scope}-row-{id}")).child(content)
}
fn page_controls<S: 'static>(
    kit: &Kit,
    prefix: &str,
    scope: &str,
    window: ChoiceWindow,
    enabled: bool,
    action: impl Fn(&mut S, usize) + Clone + 'static,
) -> Option<El> {
    if window.pages <= 1 {
        return None;
    }
    let previous = action.clone();
    Some(
        row()
            .gap(4.)
            .scroll_x()
            .key(format!("{scope}-pager"))
            .child(button(
                kit,
                format!("{prefix}-page-prev"),
                "Previous",
                false,
                enabled && window.page > 0,
                move |s| previous(s, window.page.saturating_sub(1)),
            ))
            .child(
                label(format!(
                    "Page {} of {} · {} choices",
                    window.page + 1,
                    window.pages,
                    window.total
                ))
                .key(format!("{prefix}-page-status")),
            )
            .child(button(
                kit,
                format!("{prefix}-page-next"),
                "Next",
                false,
                enabled && window.page + 1 < window.pages,
                move |s| action(s, window.page + 1),
            )),
    )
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
pub(crate) struct CreateActions<S> {
    /// UI-only browsing lens; no authoring generation or canvas mutation.
    pub browse: fn(&mut S) -> &mut MapCreateEditor,
    pub choice_owner: fn(&S) -> Option<ChoiceOwner>,
    pub choice_catalog_current: fn(&S, &Catalog) -> bool,
    pub rendered_owner: Option<ChoiceOwner>,
    pub choose_image: fn(&mut S),
    pub cancel_image: fn(&mut S, &crate::image_jobs::Ticket),
    pub image_ticket: Option<crate::image_jobs::Ticket>,
    pub image_available: bool,
    pub image_cancel_available: bool,
    pub confirm: fn(&mut S),
    pub discard: fn(&mut S),
}
pub(crate) fn create_view<S: 'static>(
    editor: &MapCreateEditor,
    catalog: &Catalog,
    kit: &Kit,
    prefix: &str,
    lens: fn(&mut S) -> &mut MapCreateEditor,
    actions: CreateActions<S>,
) -> El {
    let CreateActions {
        browse,
        choice_owner,
        choice_catalog_current,
        rendered_owner,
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
    let catalog = Arc::new(Catalog::clone(catalog));
    let admission = ChoiceAdmission {
        owner: rendered_owner,
        catalog: Arc::clone(&catalog),
        current: choice_owner,
        catalog_current: choice_catalog_current,
    };
    let chooser_enabled = admission.owner.is_some();
    let selected: HashSet<&str> = d.location_ids.iter().map(String::as_str).collect();
    let location_index: HashMap<&str, &NamedChoice> = catalog
        .locations
        .iter()
        .map(|c| (c.id.as_str(), c))
        .collect();
    let duplicates = duplicate_names(catalog.locations.iter().map(|c| c.name.as_str()));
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
    let cursor = d.attachment_cursor;
    let window = cursor.window(catalog.locations.len());
    let scope = admission.key(&format!("{prefix}-location"), epoch, cursor);
    let expected = d.guard.clone();
    let admit = admission.clone();
    if let Some(controls) = page_controls(
        kit,
        &format!("{prefix}-location"),
        &scope,
        window,
        chooser_enabled && d.pending.is_none(),
        move |s, page| {
            if admit.admits(s) {
                browse(s).attachment_page(&expected, cursor, page, window.total);
            }
        },
    ) {
        pane = pane.child(controls);
    }
    for (index, choice) in catalog
        .locations
        .iter()
        .enumerate()
        .skip(window.start)
        .take(window.end - window.start)
    {
        let id = choice.id.clone();
        let was_selected = selected.contains(id.as_str());
        let cat = Arc::clone(&catalog);
        let expected = d.guard.clone();
        let admit = admission.clone();
        pane = pane.child(choice_row(
            &scope,
            &choice.id,
            button(
                kit,
                format!("{prefix}-location-{index}"),
                &choice_title(&choice.name, &id, &duplicates),
                was_selected,
                chooser_enabled && d.pending.is_none(),
                move |s| {
                    if admit.admits(s)
                        && browse(s).attachment_row_current(
                            &expected,
                            cursor,
                            false,
                            index,
                            &id,
                            was_selected,
                            &cat,
                        )
                    {
                        let _ = lens(s).toggle_location(&id, &cat);
                    }
                },
            ),
        ));
    }
    let review_cursor = d.selected_cursor;
    let review = review_cursor.window(d.location_ids.len());
    let scope = admission.key(&format!("{prefix}-location-selected"), epoch, review_cursor);
    if review.total > 0 {
        pane = pane.child(label(format!("Attached locations · {}", review.total)));
    }
    let expected = d.guard.clone();
    let admit = admission.clone();
    if let Some(controls) = page_controls(
        kit,
        &format!("{prefix}-location-selected"),
        &scope,
        review,
        chooser_enabled && d.pending.is_none(),
        move |s, page| {
            if admit.admits(s) {
                browse(s).review_page(&expected, review_cursor, page);
            }
        },
    ) {
        pane = pane.child(controls);
    }
    for (index, id) in d
        .location_ids
        .iter()
        .enumerate()
        .skip(review.start)
        .take(review.end - review.start)
    {
        let caption = location_index.get(id.as_str()).map_or_else(
            || format!("Unavailable location · {id}"),
            |c| choice_title(&c.name, id, &duplicates),
        );
        let old = id.clone();
        let cat = Arc::clone(&catalog);
        let expected = d.guard.clone();
        let admit = admission.clone();
        pane = pane.child(choice_row(
            &scope,
            id,
            button(
                kit,
                format!("{prefix}-location-selected-{id}"),
                &format!("Remove attached · {caption}"),
                true,
                chooser_enabled && d.pending.is_none(),
                move |s| {
                    if admit.admits(s)
                        && browse(s).attachment_row_current(
                            &expected,
                            review_cursor,
                            true,
                            index,
                            &old,
                            true,
                            &cat,
                        )
                    {
                        let _ = lens(s).toggle_location(&old, &cat);
                    }
                },
            ),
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
pub(crate) struct EditActions<S> {
    /// UI-only browsing lens; no authoring generation or canvas mutation.
    pub browse: fn(&mut S) -> &mut MapEditor,
    pub choice_owner: fn(&S) -> Option<ChoiceOwner>,
    pub choice_catalog_current: fn(&S, &Catalog) -> bool,
    pub rendered_owner: Option<ChoiceOwner>,
    pub confirm: fn(&mut S),
    pub discard: fn(&mut S),
    pub cancel_placement: fn(&mut S),
}
pub(crate) fn edit_view<S: 'static>(
    editor: &MapEditor,
    catalog: &Catalog,
    kit: &Kit,
    prefix: &str,
    lens: fn(&mut S) -> &mut MapEditor,
    actions: EditActions<S>,
) -> El {
    let EditActions {
        browse,
        choice_owner,
        choice_catalog_current,
        rendered_owner,
        confirm,
        discard,
        cancel_placement,
    } = actions;
    let Some(d) = &editor.draft else {
        return label("Open a map to author its placements.");
    };
    let epoch = d.identity.draft_epoch;
    let catalog = Arc::new(Catalog::clone(catalog));
    let admission = ChoiceAdmission {
        owner: rendered_owner,
        catalog: Arc::clone(&catalog),
        current: choice_owner,
        catalog_current: choice_catalog_current,
    };
    let chooser_enabled = admission.owner.is_some();
    let selected: HashSet<&str> = d.location_ids.iter().map(String::as_str).collect();
    let location_index: HashMap<&str, &NamedChoice> = catalog
        .locations
        .iter()
        .map(|c| (c.id.as_str(), c))
        .collect();
    let location_duplicates = duplicate_names(catalog.locations.iter().map(|c| c.name.as_str()));
    let map_duplicates = duplicate_names(catalog.maps.iter().map(|c| c.name.as_str()));
    let pin_duplicates = duplicate_names(d.accepted.pins.iter().map(|p| p.label.as_str()));
    let bound = move |s: &mut S| lens(s).identity().is_some_and(|i| i.draft_epoch == epoch);
    let mut pane = col()
        .w_full()
        .gap(7.)
        .padding(8.)
        .child(
            label(if d.dirty() {
                "Unsaved map authoring draft"
            } else {
                "Accepted map authoring"
            })
            .key(format!("{prefix}-draft-status")),
        )
        .child(field(
            format!("{prefix}-name"),
            "Map name",
            &d.name,
            move |s| lens(s).bound_name(epoch),
        ))
        .child(label("Map kind / attached locations").key(format!("{prefix}-metadata-heading")));
    let mut kinds = row()
        .key(format!("{prefix}-kind-actions"))
        .gap(4.)
        .scroll_x();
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
    let attachment_cursor = d.choice_cursors[ChoiceSection::Attachment.index()];
    let attachment_window = attachment_cursor.window(catalog.locations.len());
    let scope = admission.key(&format!("{prefix}-attach"), epoch, attachment_cursor);
    let expected = d.identity.clone();
    let admit = admission.clone();
    if let Some(controls) = page_controls(
        kit,
        &format!("{prefix}-attach"),
        &scope,
        attachment_window,
        chooser_enabled && d.ghost.is_none(),
        move |s, page| {
            if admit.admits(s) {
                browse(s).chooser_page(
                    &expected,
                    ChoiceSection::Attachment,
                    attachment_cursor,
                    page,
                    attachment_window.total,
                );
            }
        },
    ) {
        pane = pane.child(controls);
    }
    for (index, c) in catalog
        .locations
        .iter()
        .enumerate()
        .skip(attachment_window.start)
        .take(attachment_window.end - attachment_window.start)
    {
        let id = c.id.clone();
        let was_selected = selected.contains(id.as_str());
        let cat = Arc::clone(&catalog);
        let expected = d.identity.clone();
        let admit = admission.clone();
        pane = pane.child(choice_row(
            &scope,
            &c.id,
            button(
                kit,
                format!("{prefix}-attach-{index}"),
                &choice_title(&c.name, &id, &location_duplicates),
                was_selected,
                chooser_enabled && d.ghost.is_none(),
                move |s| {
                    if admit.admits(s)
                        && browse(s).attachment_row_current(
                            &expected,
                            attachment_cursor,
                            false,
                            index,
                            &id,
                            was_selected,
                            &cat,
                        )
                    {
                        let _ = lens(s).toggle_location(&id, &cat);
                    }
                },
            ),
        ));
    }
    let review_cursor = d.choice_cursors[ChoiceSection::SelectedAttachment.index()];
    let review = review_cursor.window(d.location_ids.len());
    let scope = admission.key(&format!("{prefix}-attach-selected"), epoch, review_cursor);
    if review.total > 0 {
        pane = pane.child(
            label(format!("Attached locations · {}", review.total))
                .key(format!("{prefix}-attached-summary")),
        );
    }
    let expected = d.identity.clone();
    let admit = admission.clone();
    if let Some(controls) = page_controls(
        kit,
        &format!("{prefix}-attach-selected"),
        &scope,
        review,
        chooser_enabled && d.ghost.is_none(),
        move |s, page| {
            if admit.admits(s) {
                browse(s).chooser_page(
                    &expected,
                    ChoiceSection::SelectedAttachment,
                    review_cursor,
                    page,
                    review.total,
                );
            }
        },
    ) {
        pane = pane.child(controls);
    }
    for (index, id) in d
        .location_ids
        .iter()
        .enumerate()
        .skip(review.start)
        .take(review.end - review.start)
    {
        let choice = location_index.get(id.as_str());
        let (key, caption) = match choice {
            Some(c) => (
                format!("{prefix}-attach-selected-{id}"),
                format!(
                    "Remove attached · {}",
                    choice_title(&c.name, id, &location_duplicates)
                ),
            ),
            None => (
                format!("{prefix}-detach-unavailable-{id}"),
                format!("Remove unavailable attachment · {id}"),
            ),
        };
        let old = id.clone();
        let cat = Arc::clone(&catalog);
        let expected = d.identity.clone();
        let admit = admission.clone();
        pane = pane.child(choice_row(
            &scope,
            id,
            button(
                kit,
                key,
                &caption,
                choice.is_some(),
                chooser_enabled && d.ghost.is_none(),
                move |s| {
                    if admit.admits(s)
                        && browse(s).attachment_row_current(
                            &expected,
                            review_cursor,
                            true,
                            index,
                            &old,
                            true,
                            &cat,
                        )
                    {
                        let _ = lens(s).toggle_location(&old, &cat);
                    }
                },
            ),
        ));
    }
    pane = pane.child(
        row()
            .key(format!("{prefix}-metadata-actions"))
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
    pane = pane.child(
        label("Pins and party marker · deliberate placement")
            .key(format!("{prefix}-placement-heading")),
    );
    let pin_cursor = d.choice_cursors[ChoiceSection::Pin.index()];
    let pin_window = pin_cursor.window(d.accepted.pins.len());
    let expected = d.identity.clone();
    let scope = admission.key(&format!("{prefix}-pin"), epoch, pin_cursor);
    let admit = admission.clone();
    let previous = d.selection.clone();
    let new_expected = d.identity.clone();
    let cat = Arc::clone(&catalog);
    let mut pins = row()
        .key(format!("{prefix}-pin-selection-actions"))
        .gap(4.)
        .scroll_x()
        .child(choice_row(
            &format!("{scope}-special"),
            "new-pin",
            button(
                kit,
                format!("{prefix}-new-pin"),
                "New pin",
                d.selection.is_none(),
                chooser_enabled && !d.pin_form_dirty() && d.ghost.is_none(),
                move |s| {
                    if admit.admits(s)
                        && browse(s).link_row_current(
                            &new_expected,
                            ChoiceSection::Pin,
                            pin_cursor,
                            None,
                            None,
                            previous.as_deref(),
                            &cat,
                        )
                    {
                        let _ = lens(s).select_pin(None);
                    }
                },
            ),
        ));
    let admit = admission.clone();
    if let Some(controls) = page_controls(
        kit,
        &format!("{prefix}-pin"),
        &scope,
        pin_window,
        chooser_enabled && !d.pin_form_dirty() && d.ghost.is_none(),
        move |s, page| {
            if admit.admits(s) {
                browse(s).chooser_page(
                    &expected,
                    ChoiceSection::Pin,
                    pin_cursor,
                    page,
                    pin_window.total,
                );
            }
        },
    ) {
        pane = pane.child(controls);
    }
    for (index, p) in d
        .accepted
        .pins
        .iter()
        .enumerate()
        .skip(pin_window.start)
        .take(pin_window.end - pin_window.start)
    {
        let id = p.id.clone();
        let cat = Arc::clone(&catalog);
        let expected = d.identity.clone();
        let admit = admission.clone();
        let previous = d.selection.clone();
        pins = pins.child(choice_row(
            &scope,
            &p.id,
            button(
                kit,
                format!("{prefix}-pin-{index}"),
                &(if p.label.is_empty() {
                    format!("Pin · {id}")
                } else {
                    choice_title(&p.label, &id, &pin_duplicates)
                }),
                d.selection.as_ref() == Some(&id),
                chooser_enabled && !d.pin_form_dirty() && d.ghost.is_none(),
                move |s| {
                    if admit.admits(s)
                        && browse(s).link_row_current(
                            &expected,
                            ChoiceSection::Pin,
                            pin_cursor,
                            Some(index),
                            Some(&id),
                            previous.as_deref(),
                            &cat,
                        )
                    {
                        let _ = lens(s).select_pin(Some(&id));
                    }
                },
            ),
        ));
    }
    if let Some(id) = &d.selection
        && let Some((index, p)) = d
            .accepted
            .pins
            .iter()
            .enumerate()
            .find(|(_, p)| &p.id == id)
        && !pin_window.contains(index)
    {
        pane = pane.child(
            label(format!(
                "Selected pin · {}",
                choice_title(&p.label, id, &pin_duplicates)
            ))
            .key(format!("{prefix}-pin-off-page")),
        );
    }
    pane = pane.child(pins).child(field(
        format!("{prefix}-pin-label"),
        "Private pin label",
        &d.pin_label,
        move |s| lens(s).bound_pin_label(epoch),
    ));
    let location_cursor = d.choice_cursors[ChoiceSection::Location.index()];
    let location_window = location_cursor.window(catalog.locations.len());
    let expected = d.identity.clone();
    let scope = admission.key(&format!("{prefix}-pin-location"), epoch, location_cursor);
    let admit = admission.clone();
    if let Some(controls) = page_controls(
        kit,
        &format!("{prefix}-pin-location"),
        &scope,
        location_window,
        chooser_enabled && d.ghost.is_none(),
        move |s, page| {
            if admit.admits(s) {
                browse(s).chooser_page(
                    &expected,
                    ChoiceSection::Location,
                    location_cursor,
                    page,
                    location_window.total,
                );
            }
        },
    ) {
        pane = pane.child(controls);
    }
    for (index, c) in catalog
        .locations
        .iter()
        .enumerate()
        .skip(location_window.start)
        .take(location_window.end - location_window.start)
    {
        let id = c.id.clone();
        let cat = Arc::clone(&catalog);
        let expected = d.identity.clone();
        let admit = admission.clone();
        let previous = d.pin_location.clone();
        pane = pane.child(choice_row(
            &scope,
            &c.id,
            button(
                kit,
                format!("{prefix}-pin-location-{index}"),
                &choice_title(&c.name, &id, &location_duplicates),
                d.pin_location.as_ref() == Some(&id),
                chooser_enabled && d.ghost.is_none(),
                move |s| {
                    if admit.admits(s)
                        && browse(s).link_row_current(
                            &expected,
                            ChoiceSection::Location,
                            location_cursor,
                            Some(index),
                            Some(&id),
                            previous.as_deref(),
                            &cat,
                        )
                    {
                        let _ = lens(s).set_pin_location(&id, &cat);
                    }
                },
            ),
        ));
    }
    if let Some(id) = &d.pin_location {
        let match_ = catalog
            .locations
            .iter()
            .enumerate()
            .find(|(_, c)| &c.id == id);
        if !match_.is_some_and(|(index, _)| location_window.contains(index)) {
            let caption = match_.map_or_else(
                || format!("Unavailable location · {id}"),
                |(_, c)| choice_title(&c.name, id, &location_duplicates),
            );
            pane = pane.child(
                label(format!("Selected location · {caption}"))
                    .key(format!("{prefix}-pin-location-off-page")),
            );
        }
    }
    pane =
        pane.child(label("Optional linked map shortcut").key(format!("{prefix}-shortcut-heading")));
    let destination_cursor = d.choice_cursors[ChoiceSection::Destination.index()];
    let destination_window = destination_cursor.window(
        catalog
            .maps
            .iter()
            .filter(|c| c.id != d.accepted.id)
            .count(),
    );
    let expected = d.identity.clone();
    let scope = admission.key(&format!("{prefix}-destination"), epoch, destination_cursor);
    let admit = admission.clone();
    if let Some(controls) = page_controls(
        kit,
        &format!("{prefix}-destination"),
        &scope,
        destination_window,
        chooser_enabled && d.ghost.is_none(),
        move |s, page| {
            if admit.admits(s) {
                browse(s).chooser_page(
                    &expected,
                    ChoiceSection::Destination,
                    destination_cursor,
                    page,
                    destination_window.total,
                );
            }
        },
    ) {
        pane = pane.child(controls);
    }
    let cat = Arc::clone(&catalog);
    let expected = d.identity.clone();
    let admit = admission.clone();
    let previous = d.pin_destination.clone();
    pane = pane.child(choice_row(
        &format!("{scope}-special"),
        "no-shortcut",
        button(
            kit,
            format!("{prefix}-destination-none"),
            "No shortcut",
            d.pin_destination.is_none(),
            chooser_enabled && d.ghost.is_none(),
            move |s| {
                if admit.admits(s)
                    && browse(s).link_row_current(
                        &expected,
                        ChoiceSection::Destination,
                        destination_cursor,
                        None,
                        None,
                        previous.as_deref(),
                        &cat,
                    )
                {
                    let _ = lens(s).set_pin_destination(None, &cat);
                }
            },
        ),
    ));
    for (index, c) in catalog
        .maps
        .iter()
        .filter(|c| c.id != d.accepted.id)
        .enumerate()
        .skip(destination_window.start)
        .take(destination_window.end - destination_window.start)
    {
        let id = c.id.clone();
        let cat = Arc::clone(&catalog);
        let expected = d.identity.clone();
        let admit = admission.clone();
        let previous = d.pin_destination.clone();
        pane = pane.child(choice_row(
            &scope,
            &c.id,
            button(
                kit,
                format!("{prefix}-destination-{index}"),
                &choice_title(&c.name, &id, &map_duplicates),
                d.pin_destination.as_ref() == Some(&id),
                chooser_enabled && d.ghost.is_none(),
                move |s| {
                    if admit.admits(s)
                        && browse(s).link_row_current(
                            &expected,
                            ChoiceSection::Destination,
                            destination_cursor,
                            Some(index),
                            Some(&id),
                            previous.as_deref(),
                            &cat,
                        )
                    {
                        let _ = lens(s).set_pin_destination(Some(&id), &cat);
                    }
                },
            ),
        ));
    }
    if let Some(id) = &d.pin_destination {
        let match_ = catalog
            .maps
            .iter()
            .filter(|c| c.id != d.accepted.id)
            .enumerate()
            .find(|(_, c)| &c.id == id);
        if !match_.is_some_and(|(index, _)| destination_window.contains(index)) {
            let caption = match_.map_or_else(
                || format!("Unavailable map · {id}"),
                |(_, c)| choice_title(&c.name, id, &map_duplicates),
            );
            pane = pane.child(
                label(format!("Selected shortcut · {caption}"))
                    .key(format!("{prefix}-destination-off-page")),
            );
        }
    }
    let cat = Arc::clone(&catalog);
    let ready = !d.metadata_dirty() && d.ghost.is_none();
    pane = pane.child(
        row()
            .key(format!("{prefix}-placement-actions"))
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
        pane = pane.child(
            label("Click on the fictional map to stage a ghost.")
                .key(format!("{prefix}-armed-hint")),
        );
    }
    pane.child(
        row()
            .key(format!("{prefix}-placement-confirmation"))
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

    fn fixture_owner() -> ChoiceOwner {
        ChoiceOwner {
            host_generation: 1,
            mode_generation: 1,
            path: None,
            campaign_id: "synthetic".into(),
            revision: 7,
            workspace_revision: 1,
            layout_id: 1,
            pane_id: 2,
            tab_id: 3,
            map_mount_epoch: None,
            directory_pane_epoch: None,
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
                    browse: |s| &mut s.create,
                    choice_owner: |s| s.creating.then(fixture_owner),
                    choice_catalog_current: |s, c| &s.catalog == c,
                    rendered_owner: Some(fixture_owner()),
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
                        browse: |s| &mut s.editor,
                        choice_owner: |s| (!s.creating).then(fixture_owner),
                        choice_catalog_current: |s, c| &s.catalog == c,
                        rendered_owner: Some(fixture_owner()),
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
    fn map_authoring_inner_root_keys_retain_groups_across_armed_ghost_and_attachment_changes() {
        fn path(rt: &rune::Runtime<UiFixture>, key: &str) -> String {
            let elements = rt.elements();
            let found = elements
                .iter()
                .filter(|element| !element.exiting && element.key.as_deref() == Some(key))
                .collect::<Vec<_>>();
            assert_eq!(found.len(), 1, "exact live map authoring control {key}");
            found[0].path.clone()
        }
        fn stable_paths(rt: &rune::Runtime<UiFixture>) -> Vec<String> {
            [
                "edit-draft-status",
                "edit-metadata-heading",
                "edit-kind-actions",
                "edit-metadata-actions",
                "edit-placement-heading",
                "edit-pin-selection-actions",
                "edit-pin-label",
                "edit-shortcut-heading",
                "edit-placement-actions",
                "edit-placement-confirmation",
                "edit-confirm-placement",
                "edit-cancel-placement",
            ]
            .iter()
            .map(|key| path(rt, key))
            .collect()
        }
        let original = wire();
        let mut editor = MapEditor::default();
        editor.open("synthetic", 7, original.clone()).unwrap();
        let mut rt = rune::Runtime::new(
            UiFixture {
                editor,
                create: MapCreateEditor::default(),
                catalog: catalog(),
                creating: false,
                created: None,
                updates: vec![],
            },
            fixture_view,
            (1100., 1700.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        let stable = stable_paths(&rt);
        let summary = path(&rt, "edit-attached-summary");
        assert!(rt.find("edit-armed-hint").is_none());
        assert!(rt.find("edit-ghost").is_none());
        assert!(rt.state.updates.is_empty());

        // A conditional attachment caption may disappear without shifting
        // any of the unrelated metadata or placement action identities.
        tap(&mut rt, "edit-attach-0");
        assert_eq!(stable_paths(&rt), stable);
        assert!(rt.find("edit-attached-summary").is_none());
        assert!(rt.state.editor.is_dirty() && rt.state.updates.is_empty());
        assert!(
            rt.state
                .editor
                .draft
                .as_ref()
                .unwrap()
                .location_ids
                .is_empty()
        );
        tap(&mut rt, "edit-discard");
        assert_eq!(path(&rt, "edit-attached-summary"), summary);
        assert_eq!(stable_paths(&rt), stable);
        assert!(!rt.state.editor.is_dirty() && rt.state.updates.is_empty());

        tap(&mut rt, "edit-arm-party");
        let hint = path(&rt, "edit-armed-hint");
        assert_eq!(stable_paths(&rt), stable);
        assert!(rt.find("edit-ghost").is_none());
        assert!(rt.state.updates.is_empty());
        tap(&mut rt, "edit-cancel-placement");
        assert!(rt.find("edit-armed-hint").is_none());
        assert_eq!(stable_paths(&rt), stable);
        assert!(rt.state.updates.is_empty());

        tap(&mut rt, "edit-arm-party");
        assert_eq!(path(&rt, "edit-armed-hint"), hint);
        tap(&mut rt, "canvas-fixture");
        let ghost = path(&rt, "edit-ghost");
        assert_ne!(ghost, hint);
        assert!(rt.find("edit-armed-hint").is_none());
        assert_eq!(stable_paths(&rt), stable);
        assert!(rt.state.editor.ghost().is_some());
        assert_eq!(rt.state.editor.draft.as_ref().unwrap().raw, original);
        assert!(rt.state.updates.is_empty());
        tap(&mut rt, "edit-cancel-placement");
        assert!(rt.find("edit-ghost").is_none());
        assert_eq!(stable_paths(&rt), stable);
        assert!(rt.state.editor.ghost().is_none() && rt.state.updates.is_empty());

        // A second deliberate placement confirms exactly once under the
        // original accepted map identity; no preceding transition submits.
        tap(&mut rt, "edit-arm-party");
        tap(&mut rt, "canvas-fixture");
        assert_eq!(path(&rt, "edit-ghost"), ghost);
        assert_eq!(stable_paths(&rt), stable);
        tap(&mut rt, "edit-confirm-placement");
        assert_eq!(rt.state.updates.len(), 1);
        let update = &rt.state.updates[0];
        assert_eq!(update.identity.campaign_id, "synthetic");
        assert_eq!(update.identity.map_id, "map-a");
        assert_eq!(update.identity.expected_revision, 7);
        assert_eq!(update.before_raw, original);
        assert_eq!(update.params.map.party, Some(Point::new(0.5, 0.5)));
        assert_eq!(rt.state.editor.draft.as_ref().unwrap().raw, original);
        assert_eq!(stable_paths(&rt), stable);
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

    fn many_choices() -> Catalog {
        let mut c = catalog();
        for i in 0..260 {
            c.locations.push(NamedChoice {
                id: format!("loc-extra-{i}"),
                name: format!("Synthetic place {i}"),
            });
            c.maps.push(NamedChoice {
                id: format!("map-extra-{i}"),
                name: format!("Synthetic map {i}"),
            });
        }
        // Equal names deliberately occur on distant pages; controls still
        // carry independent exact IDs and display an identity suffix.
        c.locations[1].name = "Same place".into();
        c.locations[256].name = "Same place".into();
        c.maps[1].name = "Same map".into();
        c.maps[257].name = "Same map".into();
        c
    }

    #[test]
    fn map_chooser_cursor_is_private_local_and_retires_old_pages_and_owners() {
        let c = many_choices();
        let mut e = MapEditor::default();
        e.open("synthetic", 7, wire()).unwrap();
        let owner = e.identity().unwrap().clone();
        let prior = e.draft.as_ref().unwrap().choice_cursors[ChoiceSection::Attachment.index()];
        e.chooser_page(
            &owner,
            ChoiceSection::Attachment,
            prior,
            1,
            c.locations.len(),
        );
        assert!(!e.is_dirty());
        assert_eq!(e.identity(), Some(&owner));
        assert!(!e.chooser_current(&owner, ChoiceSection::Attachment, prior));
        assert!(!e.attachment_row_current(&owner, prior, false, 1, &c.locations[1].id, false, &c));
        assert!(
            !e.is_dirty(),
            "old row callback must not change map metadata"
        );
        let second = e.draft.as_ref().unwrap().choice_cursors[ChoiceSection::Attachment.index()];
        e.chooser_page(
            &owner,
            ChoiceSection::Attachment,
            second,
            0,
            c.locations.len(),
        );
        let returned = e.draft.as_ref().unwrap().choice_cursors[ChoiceSection::Attachment.index()];
        assert_eq!(returned.page, 0);
        assert_ne!(
            returned, prior,
            "return to a page retires its original callbacks"
        );
        e.rebase_clean("synthetic", 8, wire()).unwrap();
        e.chooser_page(
            &owner,
            ChoiceSection::Attachment,
            returned,
            1,
            c.locations.len(),
        );
        assert_eq!(
            e.draft.as_ref().unwrap().choice_cursors[ChoiceSection::Attachment.index()],
            ChoiceCursor::default()
        );
        assert!(!e.is_dirty());
    }

    fn a11y_tap(rt: &mut rune::Runtime<UiFixture>, key: &str) {
        assert!(
            rt.accessibility_action(key, rune::accesskit::Action::Click, None),
            "Control {key} inaccessible"
        );
        settle(rt);
    }

    #[test]
    fn choice_admission_rejects_stale_mount_catalog_and_duplicate_row_before_authoring() {
        let mut create = MapCreateEditor::default();
        create.begin("synthetic", 7).unwrap();
        let mut fixture = UiFixture {
            editor: MapEditor::default(),
            create,
            catalog: many_choices(),
            creating: true,
            created: None,
            updates: vec![],
        };
        let captured = Arc::new(fixture.catalog.clone());
        let admission = ChoiceAdmission {
            owner: Some(fixture_owner()),
            catalog: captured.clone(),
            current: |s: &UiFixture| s.creating.then(fixture_owner),
            catalog_current: |s: &UiFixture, c| &s.catalog == c,
        };
        let guard = fixture.create.guard().unwrap();
        let prior = fixture.create.draft.as_ref().unwrap().attachment_cursor;
        let id = &captured.locations[1].id;
        assert!(admission.admits(&fixture));
        assert!(
            fixture
                .create
                .attachment_row_current(&guard, prior, false, 1, id, false, &captured)
        );
        assert!(
            !fixture
                .create
                .attachment_row_current(&guard, prior, false, 0, id, false, &captured)
        );
        assert!(
            !fixture
                .create
                .attachment_row_current(&guard, prior, false, 1, id, true, &captured)
        );
        fixture.create.toggle_location(id, &captured).unwrap();
        assert!(
            !fixture
                .create
                .attachment_row_current(&guard, prior, false, 1, id, false, &captured)
        );
        let scope = admission.key("location", guard.draft_epoch, prior);
        let mut new = admission.clone();
        new.owner.as_mut().unwrap().mode_generation += 1;
        assert!(!new.admits(&fixture));
        assert_ne!(scope, new.key("location", guard.draft_epoch, prior));
        fixture.creating = false;
        assert!(!admission.admits(&fixture));
        fixture.creating = true;
        fixture.catalog.locations.swap(0, 1);
        assert!(!admission.admits(&fixture));
        new = admission.clone();
        new.catalog = Arc::new(fixture.catalog.clone());
        assert_ne!(scope, new.key("location", guard.draft_epoch, prior));
        let cursor = fixture.create.draft.as_ref().unwrap().attachment_cursor;
        assert_ne!(scope, admission.key("location", guard.draft_epoch, cursor));
    }

    #[test]
    fn actual_rune_selected_review_is_bounded_and_reordered_records_retire_node_ids() {
        let mut create = MapCreateEditor::default();
        create.begin("synthetic", 7).unwrap();
        let c = many_choices();
        let mut editor = MapEditor::default();
        editor.open("synthetic", 7, wire()).unwrap();
        for c1 in c.locations.iter().take(70) {
            create.toggle_location(&c1.id, &c).unwrap();
        }
        // Simulate a retained attachment which has disappeared from the
        // active catalog, but is still identified exactly in the draft.
        let unavailable = c.locations[69].id.clone();
        let mut c = c;
        c.locations.remove(69);
        let mut rt = rune::Runtime::new(
            UiFixture {
                editor,
                create,
                catalog: c,
                creating: true,
                created: None,
                updates: vec![],
            },
            fixture_view,
            (1200., 5600.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        let node_id = |rt: &rune::Runtime<UiFixture>, key: &str| {
            rt.accessibility_tree()
                .nodes
                .into_iter()
                .find(|(_, n)| n.author_id() == Some(key))
                .unwrap()
                .0
        };
        let old = node_id(&rt, "new-location-0");
        let old_next = node_id(&rt, "new-location-page-next");
        let old_id = rt.state.catalog.locations[0].id.clone();
        rt.update(|s, tx| {
            s.catalog.locations.swap(0, 1);
            tx.instant();
        });
        settle(&mut rt);
        assert_ne!(old, node_id(&rt, "new-location-0"));
        assert_ne!(old_next, node_id(&rt, "new-location-page-next"));
        assert!(
            !rt.accessibility_tree()
                .nodes
                .iter()
                .any(|(id, _)| *id == old)
        );
        assert_ne!(old_id, rt.state.catalog.locations[0].id);
        let review = |rt: &rune::Runtime<UiFixture>| {
            rt.accessibility_tree()
                .nodes
                .into_iter()
                .filter(|(_, n)| {
                    n.author_id()
                        .is_some_and(|key| key.starts_with("new-location-selected-loc-"))
                })
                .count()
        };
        assert_eq!(review(&rt), 32);
        let first_next = node_id(&rt, "new-location-selected-page-next");
        a11y_tap(&mut rt, "new-location-selected-page-next");
        assert_eq!(review(&rt), 32);
        assert_ne!(first_next, node_id(&rt, "new-location-selected-page-next"));
        a11y_tap(&mut rt, "new-location-selected-page-next");
        assert_eq!(review(&rt), 6);
        let unavailable_key = format!("new-location-selected-{unavailable}");
        assert!(rt.find(&unavailable_key).is_some());
        a11y_tap(&mut rt, &unavailable_key);
        assert_eq!(review(&rt), 5);
        assert_eq!(
            rt.state.create.draft.as_ref().unwrap().location_ids.len(),
            69
        );
        assert!(
            !rt.state
                .create
                .draft
                .as_ref()
                .unwrap()
                .location_ids
                .contains(&unavailable)
        );
        a11y_tap(&mut rt, "new-location-selected-page-prev");
        a11y_tap(&mut rt, "new-location-selected-page-prev");
        assert_eq!(review(&rt), 32);
        assert_ne!(first_next, node_id(&rt, "new-location-selected-page-next"));
        assert!(rt.state.created.is_none());
    }

    #[test]
    fn actual_rune_paged_map_attachment_and_pin_link_choosers_use_exact_late_ids() {
        let c = many_choices();
        let late_location = c.locations[256].id.clone();
        let late_map = c.maps[257].id.clone();
        let mut raw = wire();
        let pins = raw["pins"].as_array_mut().unwrap();
        for i in 0..260 {
            pins.push(json!({"id":format!("pin-extra-{i}"),"x":0.3,"y":0.4,"locationId":"loc-a","label":format!("Synthetic pin {i}"),"destinationMapId":"map-b"}));
        }
        let late_pin = pins[256]["id"].as_str().unwrap().to_string();
        let mut editor = MapEditor::default();
        editor.open("synthetic", 7, raw).unwrap();
        let mut create = MapCreateEditor::default();
        create.begin("synthetic", 7).unwrap();
        let mut rt = rune::Runtime::new(
            UiFixture {
                editor,
                create,
                catalog: c,
                creating: true,
                created: None,
                updates: vec![],
            },
            fixture_view,
            (1200., 5600.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        let creation_owner = rt.state.create.guard().unwrap();
        assert!(rt.find("new-location-256").is_none());
        for _ in 0..8 {
            a11y_tap(&mut rt, "new-location-page-next");
        }
        assert!(rt.find("new-location-1").is_none());
        assert_eq!(rt.state.create.guard().unwrap(), creation_owner);
        assert!(
            rt.state
                .create
                .draft
                .as_ref()
                .unwrap()
                .location_ids
                .is_empty()
        );
        assert_eq!(
            choice_title(
                "Same place",
                &late_location,
                &duplicate_names(rt.state.catalog.locations.iter().map(|c| c.name.as_str()))
            ),
            format!("Same place · {late_location}")
        );
        a11y_tap(&mut rt, "new-location-256");
        a11y_tap(&mut rt, "new-location-page-prev");
        assert_eq!(
            rt.state
                .create
                .draft
                .as_ref()
                .unwrap()
                .location_ids
                .as_slice(),
            std::slice::from_ref(&late_location)
        );
        assert!(
            rt.find(&format!("new-location-selected-{late_location}"))
                .is_some()
        );
        assert!(rt.state.created.is_none());
        a11y_tap(&mut rt, &format!("new-location-selected-{late_location}"));
        assert!(
            rt.state
                .create
                .draft
                .as_ref()
                .unwrap()
                .location_ids
                .is_empty()
        );
        a11y_tap(&mut rt, "new-location-page-next");
        a11y_tap(&mut rt, "new-location-256");
        tap(&mut rt, "new-name");
        rt.paste("Synthetic map");
        settle(&mut rt);
        a11y_tap(&mut rt, "new-image");
        assert!(rt.state.created.is_none());
        a11y_tap(&mut rt, "new-create");
        assert_eq!(
            rt.state
                .created
                .as_ref()
                .unwrap()
                .params
                .location_ids
                .as_slice(),
            std::slice::from_ref(&late_location)
        );
        // Explicit create confirms the fixture and enters the independently
        // scoped edit screen; ordinary paging/selecting invokes no Confirm.
        let edit_owner = rt.state.editor.identity().unwrap().clone();
        for _ in 0..8 {
            a11y_tap(&mut rt, "edit-attach-page-next");
        }
        assert_eq!(rt.state.editor.identity(), Some(&edit_owner));
        assert!(!rt.state.editor.is_dirty());
        assert!(rt.find("edit-attach-1").is_none());
        a11y_tap(&mut rt, "edit-attach-256");
        a11y_tap(&mut rt, "edit-attach-page-prev");
        assert!(
            rt.find(&format!("edit-attach-selected-{late_location}"))
                .is_some()
        );
        assert!(rt.state.updates.is_empty());
        a11y_tap(&mut rt, &format!("edit-attach-selected-{late_location}"));
        assert!(!rt.state.editor.is_dirty());
        for _ in 0..8 {
            a11y_tap(&mut rt, "edit-pin-page-next");
        }
        assert!(rt.find("edit-pin-0").is_none());
        a11y_tap(&mut rt, "edit-pin-256");
        a11y_tap(&mut rt, "edit-pin-page-prev");
        assert!(rt.find("edit-pin-off-page").is_some());
        assert_eq!(rt.state.editor.selected_pin().unwrap().id, late_pin);
        for _ in 0..8 {
            a11y_tap(&mut rt, "edit-pin-location-page-next");
        }
        assert!(!rt.state.editor.is_dirty());
        a11y_tap(&mut rt, "edit-pin-location-256");
        a11y_tap(&mut rt, "edit-pin-location-page-prev");
        assert!(rt.find("edit-pin-location-off-page").is_some());
        for _ in 0..8 {
            a11y_tap(&mut rt, "edit-destination-page-next");
        }
        a11y_tap(&mut rt, "edit-destination-256");
        a11y_tap(&mut rt, "edit-destination-page-prev");
        assert!(rt.find("edit-destination-off-page").is_some());
        assert_eq!(
            rt.state
                .editor
                .draft
                .as_ref()
                .unwrap()
                .pin_location
                .as_deref(),
            Some(late_location.as_str())
        );
        assert_eq!(
            rt.state
                .editor
                .draft
                .as_ref()
                .unwrap()
                .pin_destination
                .as_deref(),
            Some(late_map.as_str())
        );
        assert!(rt.state.updates.is_empty());
        a11y_tap(&mut rt, "edit-relink");
        assert!(rt.state.editor.ghost().is_some());
        assert!(rt.state.updates.is_empty());
        a11y_tap(&mut rt, "edit-confirm-placement");
        assert_eq!(rt.state.updates.len(), 1);
        let submitted = &rt.state.updates[0];
        let changed = submitted
            .params
            .map
            .pins
            .iter()
            .find(|p| p.id == late_pin)
            .unwrap();
        assert_eq!(changed.location_id, late_location);
        assert_eq!(
            changed.destination_map_id.as_deref(),
            Some(late_map.as_str())
        );
        assert!(
            submitted
                .params
                .map
                .pins
                .iter()
                .zip(&submitted.before.pins)
                .all(|(after, before)| after.id == late_pin || after == before)
        );
        assert_eq!(submitted.params.map.location_ids, ["loc-a"]);
        assert_eq!(submitted.params.map.party, submitted.before.party);
    }
}
