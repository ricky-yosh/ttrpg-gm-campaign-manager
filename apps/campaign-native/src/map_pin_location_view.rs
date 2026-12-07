//! Isolated GM-only compound new location and atlas pin draft. A confirmed
//! normalized artwork point submits exactly one host operation, never a
//! separate location.create/map.update pair. No snap, movement, publication,
//! gameplay adjudication or implicit save is performed here.

use crate::map_canvas::{Camera, Geometry, Point, Viewport};
use rune::{El, InputBudget, TextEdit, TextStyle, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashSet, path::PathBuf, sync::Arc};

const MAX_TEXT: usize = 1024;
const MAX_ID: usize = 1024;
const MAX_CHOICES: usize = 16_384;
const MAX_KNOWN_IDS: usize = 128 * 1024;
const PAGE_SIZE: usize = 12;
fn id_valid(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= MAX_ID
}
fn label(s: &str) -> String {
    let mut shown: String = s.chars().take(140).collect();
    if shown.len() < s.len() {
        shown.push('…');
    }
    shown
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub package_path: Option<PathBuf>,
    pub campaign_id: String,
    pub revision: u64,
    pub layout_id: u32,
    pub tab_id: u32,
    pub map_id: String,
    pub mount_epoch: u64,
}
impl Scope {
    fn valid(&self) -> bool {
        id_valid(&self.campaign_id)
            && id_valid(&self.map_id)
            && self.layout_id > 0
            && self.tab_id > 0
            && self.mount_epoch > 0
    }
    fn successor(&self, next: &Self) -> bool {
        self.host_generation == next.host_generation
            && self.package_path == next.package_path
            && self.campaign_id == next.campaign_id
            && self.revision.checked_add(1) == Some(next.revision)
            && self.layout_id == next.layout_id
            && self.tab_id == next.tab_id
            && self.map_id == next.map_id
            && next.mount_epoch > self.mount_epoch
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub id: String,
    pub name: String,
    pub archived: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Catalog {
    scope: Scope,
    locations: Vec<Choice>,
    maps: Vec<Choice>,
    /// Exact retained identities across the accepted campaign (including
    /// archived records and map-local placements). Existing cross-kind ID
    /// reuse is legal; allocated IDs must not collide with any known identity.
    known_ids: HashSet<String>,
}
impl Catalog {
    pub(crate) fn new(
        scope: Scope,
        locations: Vec<Choice>,
        maps: Vec<Choice>,
        known_ids: HashSet<String>,
    ) -> Result<Self, String> {
        if !scope.valid()
            || locations.len() > MAX_CHOICES
            || maps.len() > MAX_CHOICES
            || known_ids.len() > MAX_KNOWN_IDS
            || known_ids
                .iter()
                .any(|id| id.is_empty() || id.len() > MAX_ID)
        {
            return Err("Invalid or oversized accepted map/location catalog.".into());
        }
        for choices in [&locations, &maps] {
            let mut ids = HashSet::new();
            if choices.iter().any(|c| {
                !id_valid(&c.id)
                    || c.name.trim().is_empty()
                    || !ids.insert(&c.id)
                    || !known_ids.contains(&c.id)
            }) {
                return Err("Missing or ambiguous retained catalog identities.".into());
            }
        }
        if !maps.iter().any(|m| m.id == scope.map_id && !m.archived) {
            return Err("Selected map is not active.".into());
        }
        Ok(Self {
            scope,
            locations,
            maps,
            known_ids,
        })
    }
    pub(crate) fn scope(&self) -> &Scope {
        &self.scope
    }
    pub(crate) fn active_parents(&self) -> impl Iterator<Item = &Choice> {
        self.locations.iter().filter(|c| !c.archived)
    }
    pub(crate) fn active_destinations(&self) -> impl Iterator<Item = &Choice> {
        self.maps
            .iter()
            .filter(|c| !c.archived && c.id != self.scope.map_id)
    }
    fn parent_valid(&self, id: &Option<String>) -> bool {
        id.as_ref()
            .is_none_or(|id| self.active_parents().any(|c| &c.id == id))
    }
    fn destination_valid(&self, id: &Option<String>) -> bool {
        id.as_ref()
            .is_none_or(|id| self.active_destinations().any(|c| &c.id == id))
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Pin {
    id: String,
    x: f64,
    y: f64,
    location_id: String,
    label: String,
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    destination_map_id: Option<String>,
}
impl Pin {
    fn valid(&self) -> bool {
        id_valid(&self.id) && id_valid(&self.location_id) && Point::new(self.x, self.y).in_map()
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AcceptedMap {
    scope: Scope,
    raw: Arc<Value>,
    dimensions: [u32; 2],
    catalog: Arc<Catalog>,
}
impl AcceptedMap {
    pub(crate) fn new(scope: Scope, raw: Value, catalog: Catalog) -> Result<Self, String> {
        if catalog.scope() != &scope || raw["id"].as_str() != Some(scope.map_id.as_str()) {
            return Err("Accepted map scope differs from catalog.".into());
        }
        let map_name = catalog
            .maps
            .iter()
            .find(|c| c.id == scope.map_id)
            .map(|c| c.name.as_str());
        if raw["name"].as_str() != map_name {
            return Err("Accepted map name differs from registry.".into());
        }
        let dimension = |key: &str| {
            raw[key]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .filter(|n| *n > 0)
                .ok_or("Missing accepted map artwork dimensions.")
        };
        let dimensions = [dimension("width")?, dimension("height")?];
        let pins = raw["pins"].as_array().ok_or("Missing accepted pins.")?;
        let visibility = raw["visibility"]["pins"]
            .as_object()
            .ok_or("Missing accepted pin visibility.")?;
        if pins.len() > MAX_CHOICES {
            return Err("Accepted map exceeds native placement budget.".into());
        }
        let mut ids = HashSet::new();
        for v in pins {
            let p: Pin =
                serde_json::from_value(v.clone()).map_err(|_| "Unsupported accepted pin shape.")?;
            if !p.valid()
                || json!(p) != *v
                || !catalog.known_ids.contains(&p.id)
                || !ids.insert(p.id)
            {
                return Err("Invalid or ambiguous accepted pin identity.".into());
            }
        }
        if visibility.keys().any(|id| !ids.contains(id)) {
            return Err("Accepted map contains a dangling pin visibility override.".into());
        }
        Ok(Self {
            scope,
            raw: Arc::new(raw),
            dimensions,
            catalog: Arc::new(catalog),
        })
    }
    pub(crate) fn scope(&self) -> &Scope {
        &self.scope
    }
    pub(crate) fn raw(&self) -> &Value {
        &self.raw
    }
    pub(crate) fn catalog(&self) -> &Catalog {
        &self.catalog
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Guard {
    pub scope: Scope,
    nonce: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CanvasGuard {
    guard: Guard,
    viewport: Viewport,
    camera: Camera,
}
impl CanvasGuard {
    pub(crate) fn guard(&self) -> &Guard {
        &self.guard
    }
    pub(crate) fn matches_view(&self, viewport: Viewport, camera: Camera) -> bool {
        self.viewport == viewport && self.camera == camera
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct NewLocation {
    name: String,
    parent_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Placement {
    point: Point,
    label: String,
    destination_map_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Params {
    map_id: String,
    location: NewLocation,
    pin: Placement,
    expected_revision: u64,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Ack {
    pub revision: u64,
    pub location: Value,
    pub pin: Value,
    pub map: Value,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MapReply {
    pub revision: u64,
    pub map: Value,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct LocationReply {
    pub revision: u64,
    pub location: Value,
}

/// Immutable exact invocation, originating only in Review->Confirm.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Submission {
    guard: Guard,
    accepted: AcceptedMap,
    params: Params,
}
impl Submission {
    pub(crate) fn guard(&self) -> &Guard {
        &self.guard
    }
    pub(crate) fn method(&self) -> &'static str {
        "map.pin.createWithLocation"
    }
    pub(crate) fn params(&self) -> Value {
        json!(self.params)
    }
    pub(crate) fn expected_revision(&self) -> u64 {
        self.params
            .expected_revision
            .checked_add(1)
            .expect("validated revision")
    }
    /// Worker must recheck same current raw map and complete scope,
    /// including host generation/package/mount, before submitting once.
    pub(crate) fn validate_source(&self, current: &AcceptedMap) -> Result<(), String> {
        if current != &self.accepted
            || self.guard.scope != current.scope
            || self.params.expected_revision != current.scope.revision
            || !current
                .catalog
                .parent_valid(&self.params.location.parent_id)
            || !current
                .catalog
                .destination_valid(&self.params.pin.destination_map_id)
            || !self.params.pin.point.in_map()
        {
            return Err("Compound location/pin source changed.".into());
        }
        Ok(())
    }
    fn predict(&self, ack: &Ack) -> Result<(Value, Value), String> {
        if ack.revision != self.expected_revision() {
            return Err("Compound acknowledgement revision differs.".into());
        }
        let lid = ack.location["id"]
            .as_str()
            .filter(|s| id_valid(s))
            .ok_or("New location identity missing.")?;
        let pid = ack.pin["id"]
            .as_str()
            .filter(|s| id_valid(s))
            .ok_or("New pin identity missing.")?;
        if lid.trim() != lid
            || pid.trim() != pid
            || lid == pid
            || self.accepted.catalog.known_ids.contains(lid)
            || self.accepted.catalog.known_ids.contains(pid)
        {
            return Err("Allocated location/pin identity collides.".into());
        }
        let location = json!({
            "id":lid,"name":self.params.location.name.trim(),"parentId":self.params.location.parent_id,
            "associatedNpcs":[],"associatedFactions":[],"locationType":"","tags":[],
            "partyKnowledge":"unknown","banner":null,"image":null,"publicDescription":"","gmNotes":"",
            "gmReference":{"atmosphere":"","background":"","currentSituation":"","secrets":""}
        });
        let pin = json!(Pin {
            id: pid.into(),
            x: self.params.pin.point.x,
            y: self.params.pin.point.y,
            location_id: lid.into(),
            label: self.params.pin.label.trim().into(),
            destination_map_id: self.params.pin.destination_map_id.clone()
        });
        let mut map = self.accepted.raw.as_ref().clone();
        map["pins"]
            .as_array_mut()
            .ok_or("Accepted pins missing.")?
            .push(pin.clone());
        if ack.location != location
            || ack.pin != pin
            || ack.map != map
            || map["visibility"]["pins"].get(pid).is_some()
        {
            return Err("Acknowledgement differs from the exact new private location and hidden pin/map append.".into());
        }
        Ok((location, map))
    }
    pub(crate) fn matches_ack(&self, ack: &Ack) -> bool {
        self.predict(ack).is_ok()
    }
    /// Independent same-revision map.get/location.get and campaign.inspect
    /// must agree before clearing the UI draft. Catalog must retain all known
    /// identities plus the two allocated IDs and exactly append the location.
    pub(crate) fn matches_readback(
        &self,
        ack: &Ack,
        next: &AcceptedMap,
        map: &MapReply,
        location: &LocationReply,
    ) -> bool {
        let Ok((expected_location, expected_map)) = self.predict(ack) else {
            return false;
        };
        if !self.guard.scope.successor(next.scope())
            || map.revision != ack.revision
            || location.revision != ack.revision
            || map.map != expected_map
            || location.location != expected_location
            || next.raw() != &expected_map
        {
            return false;
        }
        let mut expected_catalog = self.accepted.catalog.as_ref().clone();
        expected_catalog.scope = next.scope.clone();
        let lid = ack.location["id"].as_str().expect("verified ID");
        let pid = ack.pin["id"].as_str().expect("verified ID");
        expected_catalog.known_ids.insert(lid.into());
        expected_catalog.known_ids.insert(pid.into());
        expected_catalog.locations.push(Choice {
            id: lid.into(),
            name: self.params.location.name.trim().into(),
            archived: false,
        });
        next.catalog.as_ref() == &expected_catalog
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Name,
    Label,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    Parent(Option<String>),
    Destination(Option<String>),
    ParentPage(usize),
    DestinationPage(usize),
    Arm,
    Back,
    Confirm,
    Cancel,
    DiscardDetached,
}
#[derive(Clone, Debug, PartialEq)]
enum Phase {
    Form,
    Armed(CanvasGuard),
    Review(Point),
    Submitted(Box<Submission>),
    Closed,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Effect {
    None,
    Armed(CanvasGuard),
    Submit(Box<Submission>),
    Cancelled,
}
pub(crate) struct Draft {
    accepted: AcceptedMap,
    generation: u64,
    phase: Phase,
    name: TextEdit,
    label: TextEdit,
    parent: Option<String>,
    destination: Option<String>,
    parent_page: usize,
    destination_page: usize,
    stale_name: TextEdit,
    stale_label: TextEdit,
}
fn edit() -> TextEdit {
    TextEdit::new("").with_input_budget(InputBudget::chars(MAX_TEXT))
}
impl Draft {
    pub(crate) fn new(accepted: AcceptedMap) -> Self {
        Self {
            accepted,
            generation: 0,
            phase: Phase::Form,
            name: edit(),
            label: edit(),
            parent: None,
            destination: None,
            parent_page: 0,
            destination_page: 0,
            stale_name: edit(),
            stale_label: edit(),
        }
    }
    pub(crate) fn guard(&self) -> Guard {
        Guard {
            scope: self.accepted.scope.clone(),
            nonce: self.generation,
        }
    }
    pub(crate) fn accepted(&self) -> &AcceptedMap {
        &self.accepted
    }
    pub(crate) fn is_dirty(&self) -> bool {
        !matches!(self.phase, Phase::Closed) || self.detached_dirty()
    }
    pub(crate) fn in_flight(&self) -> bool {
        matches!(self.phase, Phase::Submitted(_))
    }
    pub(crate) fn detached_dirty(&self) -> bool {
        [&self.stale_name, &self.stale_label]
            .iter()
            .any(|e| !e.text.is_empty() || e.is_composing())
    }
    pub(crate) fn retained(&self) -> [(&str, &str, Option<&str>); 4] {
        [
            ("Name", &self.name),
            ("Label", &self.label),
            ("Detached name", &self.stale_name),
            ("Detached label", &self.stale_label),
        ]
        .map(|(label, e)| (label, e.text.as_str(), e.preedit().map(|(s, _)| s)))
    }
    pub(crate) fn retained_choices(&self) -> (&Option<String>, &Option<String>) {
        (&self.parent, &self.destination)
    }
    pub(crate) fn ghost_point(&self) -> Option<Point> {
        match &self.phase {
            Phase::Review(p) => Some(*p),
            Phase::Submitted(s) => Some(s.params.pin.point),
            _ => None,
        }
    }
    pub(crate) fn canvas_guard(&self) -> Option<&CanvasGuard> {
        if let Phase::Armed(g) = &self.phase {
            Some(g)
        } else {
            None
        }
    }
    fn validate(&self, current: &AcceptedMap, g: &Guard) -> Result<(), String> {
        if &self.accepted != current || &self.guard() != g {
            return Err("Compound location/pin draft or mount changed.".into());
        }
        Ok(())
    }
    fn rotate(&mut self) -> Result<(), String> {
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or("Draft generation exhausted.")?;
        Ok(())
    }
    /// Adapter checks fresh current host/path/revision/mount and input
    /// admission before invoking this lens. A late callback never retargets
    /// another owner or an immutable reviewed/submitted draft.
    pub(crate) fn input(
        &mut self,
        current: &AcceptedMap,
        g: &Guard,
        which: Field,
        allowed: bool,
    ) -> &mut TextEdit {
        let valid =
            allowed && self.validate(current, g).is_ok() && matches!(self.phase, Phase::Form);
        match (valid, which) {
            (true, Field::Name) => &mut self.name,
            (true, Field::Label) => &mut self.label,
            (false, Field::Name) => &mut self.stale_name,
            (false, Field::Label) => &mut self.stale_label,
        }
    }
    fn form_valid(&self) -> Result<(), String> {
        if self.detached_dirty() {
            return Err("Copy or discard detached input explicitly first.".into());
        }
        if self.name.is_composing() || self.label.is_composing() {
            return Err("Finish text composition before placing.".into());
        }
        if self.name.text.trim().is_empty()
            || self.name.text.chars().count() > MAX_TEXT
            || self.label.text.chars().count() > MAX_TEXT
            || !self.accepted.catalog.parent_valid(&self.parent)
            || !self.accepted.catalog.destination_valid(&self.destination)
        {
            return Err(
                "Choose a nonempty bounded name, optional active parent and destination.".into(),
            );
        }
        if self.accepted.raw["pins"]
            .as_array()
            .is_none_or(|p| p.len() >= MAX_CHOICES)
        {
            return Err("Map placement budget reached.".into());
        }
        self.accepted
            .scope
            .revision
            .checked_add(1)
            .ok_or("Revision exhausted.")?;
        Ok(())
    }
    fn build(&self, point: Point) -> Result<Submission, String> {
        self.form_valid()?;
        if !point.in_map() {
            return Err("Choose a bounded normalized point on this artwork.".into());
        }
        Ok(Submission {
            guard: self.guard(),
            accepted: self.accepted.clone(),
            params: Params {
                map_id: self.accepted.scope.map_id.clone(),
                expected_revision: self.accepted.scope.revision,
                location: NewLocation {
                    name: self.name.text.clone(),
                    parent_id: self.parent.clone(),
                },
                pin: Placement {
                    point,
                    label: self.label.text.clone(),
                    destination_map_id: self.destination.clone(),
                },
            },
        })
    }
    /// Local-only events. Dynamic adapter admission is mandatory on every
    /// event (including stale callback/mode/campaign/worker/dirty checks).
    /// Only Confirm yields a host submission.
    pub(crate) fn event(
        &mut self,
        current: &AcceptedMap,
        g: &Guard,
        event: Event,
        viewport: Viewport,
        camera: Camera,
        allowed: bool,
    ) -> Result<Effect, String> {
        self.validate(current, g)?;
        if !allowed || self.in_flight() {
            return Err("Compound draft is blocked.".into());
        }
        if event == Event::DiscardDetached {
            self.rotate()?;
            self.stale_name = edit();
            self.stale_label = edit();
            return Ok(Effect::None);
        }
        if matches!(self.phase, Phase::Closed) {
            return Err("Compound draft is closed.".into());
        }
        if event == Event::Cancel {
            self.rotate()?;
            self.phase = Phase::Closed;
            self.name = edit();
            self.label = edit();
            self.stale_name = edit();
            self.stale_label = edit();
            return Ok(Effect::Cancelled);
        }
        if event == Event::Back && matches!(self.phase, Phase::Armed(_) | Phase::Review(_)) {
            self.rotate()?;
            self.phase = Phase::Form;
            return Ok(Effect::None);
        }
        if event == Event::Confirm {
            let Phase::Review(point) = self.phase else {
                return Err("Review an explicit chosen point first.".into());
            };
            let mut sub = self.build(point)?;
            self.rotate()?;
            sub.guard = self.guard();
            self.phase = Phase::Submitted(Box::new(sub.clone()));
            return Ok(Effect::Submit(Box::new(sub)));
        }
        if !matches!(self.phase, Phase::Form) {
            return Err("Return to the form before changing fields.".into());
        }
        if self.name.is_composing() || self.label.is_composing() || self.detached_dirty() {
            return Err(
                "Finish composition or resolve detached input before changing the form.".into(),
            );
        }
        match event {
            Event::Arm => {
                self.form_valid()?;
                if camera.normalized() != Some(camera)
                    || Geometry::new(self.accepted.dimensions, viewport, camera).is_none()
                {
                    return Err("Live artwork viewport unavailable.".into());
                }
                self.rotate()?;
                let canvas = CanvasGuard {
                    guard: self.guard(),
                    viewport,
                    camera,
                };
                self.phase = Phase::Armed(canvas.clone());
                Ok(Effect::Armed(canvas))
            }
            Event::Parent(parent) if self.accepted.catalog.parent_valid(&parent) => {
                self.rotate()?;
                self.parent = parent;
                Ok(Effect::None)
            }
            Event::Destination(destination)
                if self.accepted.catalog.destination_valid(&destination) =>
            {
                self.rotate()?;
                self.destination = destination;
                Ok(Effect::None)
            }
            Event::ParentPage(page)
                if page
                    <= self
                        .accepted
                        .catalog
                        .active_parents()
                        .count()
                        .saturating_sub(1)
                        / PAGE_SIZE =>
            {
                self.rotate()?;
                self.parent_page = page;
                Ok(Effect::None)
            }
            Event::DestinationPage(page)
                if page
                    <= self
                        .accepted
                        .catalog
                        .active_destinations()
                        .count()
                        .saturating_sub(1)
                        / PAGE_SIZE =>
            {
                self.rotate()?;
                self.destination_page = page;
                Ok(Effect::None)
            }
            _ => Err("Unavailable or stale compound form choice.".into()),
        }
    }
    /// Exact callback from the armed canvas gesture. A rendered point is a
    /// local preview only. Reject stale view, off-artwork/nonfinite endpoint,
    /// blocked action and a second completion; never clamp or snap.
    pub(crate) fn stage_point(
        &mut self,
        current: &AcceptedMap,
        captured: &CanvasGuard,
        viewport: Viewport,
        camera: Camera,
        point: Point,
        allowed: bool,
    ) -> Result<(), String> {
        self.validate(current, captured.guard())?;
        if !allowed
            || self.canvas_guard() != Some(captured)
            || !captured.matches_view(viewport, camera)
            || !point.in_map()
        {
            return Err("Stale or invalid artwork placement; nothing created.".into());
        }
        self.form_valid()?;
        self.rotate()?;
        self.phase = Phase::Review(point);
        Ok(())
    }
    /// Only a verified known-not-dispatched or rejected unchanged response
    /// can unlock. Uncertain result must reconcile; never retry automatically.
    pub(crate) fn rejected(&mut self, sub: &Submission) -> Result<(), String> {
        if !matches!(&self.phase,Phase::Submitted(pending) if pending.as_ref()==sub) {
            return Err("Stale compound rejection.".into());
        }
        self.rotate()?;
        self.phase = Phase::Review(sub.params.pin.point);
        Ok(())
    }
    pub(crate) fn accept(
        &mut self,
        sub: &Submission,
        ack: &Ack,
        next: AcceptedMap,
        map: &MapReply,
        location: &LocationReply,
    ) -> Result<(), String> {
        if !matches!(&self.phase,Phase::Submitted(pending) if pending.as_ref()==sub)
            || self.detached_dirty()
            || self.name.is_composing()
            || self.label.is_composing()
            || self.name.text != sub.params.location.name
            || self.label.text != sub.params.pin.label
            || self.parent != sub.params.location.parent_id
            || self.destination != sub.params.pin.destination_map_id
            || !sub.matches_readback(ack, &next, map, location)
        {
            return Err(
                "Compound result or local input changed; retain draft and reconcile without retry."
                    .into(),
            );
        }
        self.rotate()?;
        self.phase = Phase::Closed;
        self.accepted = next;
        self.name = edit();
        self.label = edit();
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Admission {
    pub actions_blocked: bool,
    pub input_blocked: bool,
}
pub(crate) struct ViewActions<S> {
    pub event: fn(&mut S, Guard, Event),
    /// Adapter derives current scope/admission at invocation, returning a
    /// detached recovery input on stale/hidden callbacks.
    pub input: for<'a> fn(&'a mut S, &Guard, Field) -> &'a mut TextEdit,
}
fn tint(s: &str) -> rune::Color {
    hex(s).expect("static color")
}
fn muted(s: impl Into<String>) -> El {
    text(s)
        .font(TextStyle::new(13., 400.))
        .color(tint("#a9bbc0"))
        .wrap()
}
fn choice_label(c: &Choice) -> String {
    format!("{} · {}", label(&c.name), label(&c.id))
}
/// GM-only form/review. The surrounding current active map view owns the
/// exact real pointer gesture and ghost rendering; this helper never
/// manufactures a point, RPC or a second location creation.
pub(crate) fn composer_view<S: 'static>(
    draft: &Draft,
    kit: &Kit,
    prefix: &str,
    admission: Admission,
    actions: ViewActions<S>,
) -> El {
    let guard = draft.guard();
    let catalog = draft.accepted.catalog();
    let composing = draft.name.is_composing() || draft.label.is_composing();
    let blocked = admission.actions_blocked || draft.in_flight();
    let button = |key: &str, title: &str, event: Event, enabled: bool, primary: bool| {
        let g = guard.clone();
        let emit = actions.event;
        Button::new(title)
            .variant(if primary {
                ButtonVariant::Contrast
            } else {
                ButtonVariant::Ghost
            })
            .disabled(blocked || !enabled)
            .on_press(move |s: &mut S| emit(s, g.clone(), event.clone()))
            .build(kit)
            .key(format!("{prefix}-{key}"))
    };
    let input = |key: &str, title: &str, field: Field, edit: &TextEdit| {
        let g = guard.clone();
        let lens = actions.input;
        let value = text_input(edit, rune::tok::type_::BODY)
            .key(format!("{prefix}-{key}"))
            .label(title)
            .w_full()
            .min_w(0.)
            .min_h(34.)
            .padding(8.)
            .fill(tint("#26343c"))
            .color(tint("#e8e3d8"))
            .max_len(MAX_TEXT)
            .single_line()
            .on_edit(move |s: &mut S| lens(s, &g, field));
        if admission.input_blocked || draft.in_flight() {
            value.inert()
        } else {
            value
        }
    };
    let mut panel=col().w_full().min_w(0.).gap(6.).padding(8.)
        .border(1.,tint("#52686e")).radius(5.)
        .child(text("Add new location + pin · GM only").font(TextStyle::new(16.,600.)))
        .child(muted("Nothing is created until one explicit confirmed placement. The new location is unknown, its pin hidden, and the point is not automatically snapped."));
    if draft.detached_dirty() {
        panel = panel.child(muted(
            "Detached late input (never merged automatically). Copy or discard it explicitly.",
        ));
        for (caption, value, preedit) in draft.retained().into_iter().skip(2) {
            if !value.is_empty() {
                panel = panel
                    .child(muted(caption))
                    .child(text(value).selectable(true).wrap());
            }
            if let Some(composition) = preedit {
                panel = panel
                    .child(muted(format!("{caption} · Uncommitted composition")))
                    .child(text(composition).selectable(true).wrap());
            }
        }
        panel = panel.child(button(
            "discard-detached",
            "Discard detached input",
            Event::DiscardDetached,
            true,
            false,
        ));
    }
    match &draft.phase {
        Phase::Closed => panel.child(muted("Draft closed. No local placement remains.")),
        Phase::Form => {
            panel = panel
                .child(input("name", "New location name", Field::Name, &draft.name))
                .child(input(
                    "label",
                    "Optional private pin label",
                    Field::Label,
                    &draft.label,
                ))
                .child(muted(format!(
                    "Parent: {}",
                    draft
                        .parent
                        .as_ref()
                        .and_then(|id| catalog.locations.iter().find(|c| &c.id == id))
                        .map(choice_label)
                        .unwrap_or_else(|| "Root location".into())
                )))
                .child(button(
                    "parent-root",
                    "Root (no parent)",
                    Event::Parent(None),
                    !composing && !draft.detached_dirty(),
                    draft.parent.is_none(),
                ));
            let allow_choices = !composing && !draft.detached_dirty();
            let parent_last = catalog.active_parents().count().saturating_sub(1) / PAGE_SIZE;
            panel = panel.child(muted(format!(
                "Active parent choices · page {} of {}",
                draft.parent_page + 1,
                parent_last + 1
            )));
            if draft.parent_page > 0 {
                panel = panel.child(button(
                    "parent-prev",
                    "Previous parents",
                    Event::ParentPage(draft.parent_page - 1),
                    allow_choices,
                    false,
                ));
            }
            if draft.parent_page < parent_last {
                panel = panel.child(button(
                    "parent-next",
                    "More parents",
                    Event::ParentPage(draft.parent_page + 1),
                    allow_choices,
                    false,
                ));
            }
            for (i, c) in catalog
                .active_parents()
                .enumerate()
                .skip(draft.parent_page * PAGE_SIZE)
                .take(PAGE_SIZE)
            {
                panel = panel.child(button(
                    &format!("parent-{i}"),
                    &choice_label(c),
                    Event::Parent(Some(c.id.clone())),
                    allow_choices,
                    draft.parent.as_ref() == Some(&c.id),
                ));
            }
            panel = panel
                .child(muted(format!(
                    "Destination: {}",
                    draft
                        .destination
                        .as_ref()
                        .and_then(|id| catalog.maps.iter().find(|c| &c.id == id))
                        .map(choice_label)
                        .unwrap_or_else(|| "No destination".into())
                )))
                .child(button(
                    "destination-none",
                    "No destination map",
                    Event::Destination(None),
                    allow_choices,
                    draft.destination.is_none(),
                ));
            let destination_last =
                catalog.active_destinations().count().saturating_sub(1) / PAGE_SIZE;
            panel = panel.child(muted(format!(
                "Active destination choices · page {} of {}",
                draft.destination_page + 1,
                destination_last + 1
            )));
            if draft.destination_page > 0 {
                panel = panel.child(button(
                    "destination-prev",
                    "Previous destinations",
                    Event::DestinationPage(draft.destination_page - 1),
                    allow_choices,
                    false,
                ));
            }
            if draft.destination_page < destination_last {
                panel = panel.child(button(
                    "destination-next",
                    "More destinations",
                    Event::DestinationPage(draft.destination_page + 1),
                    allow_choices,
                    false,
                ));
            }
            for (i, c) in catalog
                .active_destinations()
                .enumerate()
                .skip(draft.destination_page * PAGE_SIZE)
                .take(PAGE_SIZE)
            {
                panel = panel.child(button(
                    &format!("destination-{i}"),
                    &choice_label(c),
                    Event::Destination(Some(c.id.clone())),
                    allow_choices,
                    draft.destination.as_ref() == Some(&c.id),
                ));
            }
            panel.child(
                row()
                    .gap(5.)
                    .child(button(
                        "arm",
                        "Choose point on artwork",
                        Event::Arm,
                        draft.form_valid().is_ok(),
                        true,
                    ))
                    .child(button("cancel", "Cancel draft", Event::Cancel, true, false)),
            )
        }
        Phase::Armed(_) | Phase::Review(_) | Phase::Submitted(_) => {
            panel = panel
                .child(muted("New location name"))
                .child(text(&draft.name.text).selectable(true).wrap())
                .child(muted("Private pin label"))
                .child(text(&draft.label.text).selectable(true).wrap())
                .child(muted(format!(
                    "Parent: {}",
                    draft
                        .parent
                        .as_ref()
                        .and_then(|id| catalog.locations.iter().find(|c| &c.id == id))
                        .map(choice_label)
                        .unwrap_or_else(|| "Root location".into())
                )))
                .child(muted(format!(
                    "Destination: {}",
                    draft
                        .destination
                        .as_ref()
                        .and_then(|id| catalog.maps.iter().find(|c| &c.id == id))
                        .map(choice_label)
                        .unwrap_or_else(|| "None".into())
                )));
            if let Some(p) = draft.ghost_point() {
                panel = panel.child(
                    muted(format!("Selected artwork point: {:.6}, {:.6}", p.x, p.y))
                        .key(format!("{prefix}-point")),
                );
            } else {
                panel = panel.child(muted("Choose a point inside the current map artwork."));
            }
            if draft.in_flight() {
                return panel.child(muted(
                    "Submitted one compound edit. Await authoritative acknowledgement.",
                ));
            }
            panel.child(
                row()
                    .gap(5.)
                    .child(button(
                        "confirm",
                        "Confirm location + pin",
                        Event::Confirm,
                        matches!(draft.phase, Phase::Review(_)) && draft.form_valid().is_ok(),
                        true,
                    ))
                    .child(button(
                        "back",
                        "Edit form / choose another point",
                        Event::Back,
                        true,
                        false,
                    ))
                    .child(button("cancel", "Cancel draft", Event::Cancel, true, false)),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};
    fn scope() -> Scope {
        Scope {
            host_generation: 4,
            package_path: Some("/tmp/synthetic.campaign".into()),
            campaign_id: "campaign".into(),
            revision: 9,
            layout_id: 1,
            tab_id: 3,
            map_id: "atlas".into(),
            mount_epoch: 1,
        }
    }
    fn choice(id: &str, name: &str, archived: bool) -> Choice {
        Choice {
            id: id.into(),
            name: name.into(),
            archived,
        }
    }
    fn accepted() -> AcceptedMap {
        let scope = scope();
        let locs = vec![
            choice(" parent ", "Quay", false),
            choice("archived-parent", "Old quay", true),
        ];
        let maps = vec![
            choice("atlas", "Atlas", false),
            choice("detail", "Detail", false),
            choice("archive", "Old", true),
        ];
        let ids = locs
            .iter()
            .chain(&maps)
            .map(|c| c.id.clone())
            .chain(["old-pin".into(), "other-kind-id".into()])
            .collect();
        let catalog = Catalog::new(scope.clone(), locs, maps, ids).unwrap();
        AcceptedMap::new(scope,json!({"id":"atlas","name":"Atlas","width":200,"height":100,
          "locationIds":[" parent "],"pins":[{"id":"old-pin","locationId":" parent ","x":0.3,"y":0.4,"label":"Old private","destinationMapId":null}],
          "party":{"x":0.8,"y":0.9},"snap":true,"grid":{"mode":"square"},"image":{"type":"img","url":"synthetic"},
          "visibility":{"pins":{"old-pin":{"visible":true,"publicLabel":"Old approved"}},"tokens":{},"partyVisible":true},
          "tokens":[],"templates":[],"future":{"opaque":[1,null]}}),catalog).unwrap()
    }
    fn viewport() -> Viewport {
        Viewport::new(800., 600.)
    }
    fn camera() -> Camera {
        Camera::default()
    }
    fn event(d: &mut Draft, a: &AcceptedMap, e: Event) -> Result<Effect, String> {
        let g = d.guard();
        d.event(a, &g, e, viewport(), camera(), true)
    }
    fn input(d: &mut Draft, a: &AcceptedMap, field: Field, value: &str) {
        let g = d.guard();
        d.input(a, &g, field, true).replace_text(value);
    }
    fn arm(d: &mut Draft, a: &AcceptedMap) -> CanvasGuard {
        let Effect::Armed(g) = event(d, a, Event::Arm).unwrap() else {
            panic!("armed")
        };
        g
    }
    fn confirm(d: &mut Draft, a: &AcceptedMap) -> Submission {
        let Effect::Submit(s) = event(d, a, Event::Confirm).unwrap() else {
            panic!("submission")
        };
        *s
    }
    fn ack(sub: &Submission) -> Ack {
        let location = json!({"id":"new-loc","name":"New quay","parentId":" parent ","associatedNpcs":[],"associatedFactions":[],"locationType":"","tags":[],"partyKnowledge":"unknown","banner":null,"image":null,"publicDescription":"","gmNotes":"","gmReference":{"atmosphere":"","background":"","currentSituation":"","secrets":""}});
        let pin = json!({"id":"new-pin","locationId":"new-loc","x":0.12345678901234567,"y":0.7654321098765432,"label":"Private label","destinationMapId":"detail"});
        let mut map = sub.accepted.raw().clone();
        map["pins"].as_array_mut().unwrap().push(pin.clone());
        Ack {
            revision: 10,
            location,
            pin,
            map,
        }
    }
    fn next(sub: &Submission, ack: &Ack) -> AcceptedMap {
        let mut s = sub.guard.scope.clone();
        s.mount_epoch += 1;
        s.revision += 1;
        let mut c = sub.accepted.catalog().clone();
        c.scope = s.clone();
        c.locations.push(choice("new-loc", "New quay", false));
        c.known_ids.extend(["new-loc".into(), "new-pin".into()]);
        AcceptedMap::new(s, ack.map.clone(), c).unwrap()
    }
    fn reviewed(a: &AcceptedMap) -> Draft {
        let mut d = Draft::new(a.clone());
        input(&mut d, a, Field::Name, "  New quay  ");
        input(&mut d, a, Field::Label, "  Private label  ");
        event(&mut d, a, Event::Parent(Some(" parent ".into()))).unwrap();
        event(&mut d, a, Event::Destination(Some("detail".into()))).unwrap();
        let g = arm(&mut d, a);
        d.stage_point(
            a,
            &g,
            viewport(),
            camera(),
            Point::new(0.12345678901234567, 0.7654321098765432),
            true,
        )
        .unwrap();
        d
    }
    #[test]
    fn exact_new_location_hidden_pin_and_full_map_ack_readback() {
        let a = accepted();
        let mut d = reviewed(&a);
        let sub = confirm(&mut d, &a);
        sub.validate_source(&a).unwrap();
        assert_eq!(sub.method(), "map.pin.createWithLocation");
        assert_eq!(
            sub.params(),
            json!({"mapId":"atlas","expectedRevision":9,
          "location":{"name":"  New quay  ","parentId":" parent "},
          "pin":{"point":{"x":0.12345678901234567,"y":0.7654321098765432},"label":"  Private label  ","destinationMapId":"detail"}})
        );
        let expected = ack(&sub);
        assert!(sub.matches_ack(&expected));
        for bad in [
            {
                let mut x = expected.clone();
                x.revision += 1;
                x
            },
            {
                let mut x = expected.clone();
                x.location["partyKnowledge"] = json!("known");
                x
            },
            {
                let mut x = expected.clone();
                x.location["gmReference"]["secrets"] = json!("changed");
                x
            },
            {
                let mut x = expected.clone();
                x.pin["x"] = json!(0.25);
                x
            },
            {
                let mut x = expected.clone();
                x.map["party"] = Value::Null;
                x
            },
            {
                let mut x = expected.clone();
                x.map["grid"]["mode"] = json!("none");
                x
            },
            {
                let mut x = expected.clone();
                x.map["visibility"]["pins"]["new-pin"] = json!({"visible":true});
                x
            },
            {
                let mut x = expected.clone();
                x.location["id"] = json!("other-kind-id");
                x.pin["locationId"] = json!("other-kind-id");
                x
            },
        ] {
            assert!(!sub.matches_ack(&bad));
        }
        let next = next(&sub, &expected);
        let map = MapReply {
            revision: 10,
            map: expected.map.clone(),
        };
        let location = LocationReply {
            revision: 10,
            location: expected.location.clone(),
        };
        assert!(sub.matches_readback(&expected, &next, &map, &location));
        let mut stale = next.clone();
        stale.scope.package_path = Some("/tmp/copy.campaign".into());
        assert!(!sub.matches_readback(&expected, &stale, &map, &location));
        let mut wrong = location.clone();
        wrong.location["gmNotes"] = json!("changed");
        assert!(
            d.accept(&sub, &expected, next.clone(), &map, &wrong)
                .is_err()
        );
        assert!(d.in_flight());
        d.accept(&sub, &expected, next, &map, &location).unwrap();
        assert!(!d.is_dirty());
    }
    #[test]
    fn cancel_stale_view_off_map_archive_and_detached_input_are_nonmutating() {
        let a = accepted();
        let mut d = Draft::new(a.clone());
        assert!(event(&mut d, &a, Event::Parent(Some("archived-parent".into()))).is_err());
        assert!(event(&mut d, &a, Event::Destination(Some("archive".into()))).is_err());
        assert!(event(&mut d, &a, Event::Destination(Some("atlas".into()))).is_err());
        assert!(event(&mut d, &a, Event::Arm).is_err());
        input(&mut d, &a, Field::Name, "Name");
        let old = d.guard();
        let g = arm(&mut d, &a);
        let mut stale = a.clone();
        stale.scope.host_generation += 1;
        assert!(
            d.stage_point(&stale, &g, viewport(), camera(), Point::new(0.4, 0.3), true)
                .is_err()
        );
        assert!(
            d.stage_point(
                &a,
                &g,
                Viewport::new(801., 600.),
                camera(),
                Point::new(0.4, 0.3),
                true
            )
            .is_err()
        );
        assert!(
            d.stage_point(&a, &g, viewport(), camera(), Point::new(-0.1, 0.4), true)
                .is_err()
        );
        assert!(
            d.stage_point(
                &a,
                &g,
                viewport(),
                camera(),
                Point::new(f64::NAN, 0.4),
                true
            )
            .is_err()
        );
        assert!(
            d.stage_point(&a, &g, viewport(), camera(), Point::new(0.4, 0.3), false)
                .is_err()
        );
        d.stage_point(&a, &g, viewport(), camera(), Point::new(0.4, 0.3), true)
            .unwrap();
        assert!(
            d.stage_point(&a, &g, viewport(), camera(), Point::new(0.4, 0.3), true)
                .is_err()
        );
        assert_eq!(d.ghost_point(), Some(Point::new(0.4, 0.3)));
        d.input(&a, &old, Field::Label, true)
            .replace_text("late detached");
        assert!(d.detached_dirty());
        assert!(event(&mut d, &a, Event::Confirm).is_err());
        event(&mut d, &a, Event::DiscardDetached).unwrap();
        assert_eq!(event(&mut d, &a, Event::Cancel).unwrap(), Effect::Cancelled);
        assert!(!d.is_dirty());
        assert!(d.ghost_point().is_none());
        assert_eq!(d.accepted.raw(), a.raw());
        d.input(&a, &old, Field::Name, true)
            .replace_text("late after cancel");
        assert!(d.is_dirty());
        event(&mut d, &a, Event::DiscardDetached).unwrap();
        assert!(!d.is_dirty());
    }
    #[test]
    fn known_rejection_rotates_and_late_ack_requires_recovery() {
        let a = accepted();
        let mut d = reviewed(&a);
        let old = confirm(&mut d, &a);
        assert!(event(&mut d, &a, Event::Cancel).is_err());
        d.rejected(&old).unwrap();
        let retry = confirm(&mut d, &a);
        assert_ne!(old.guard(), retry.guard());
        assert!(d.rejected(&old).is_err());
        let expected = ack(&retry);
        let next = next(&retry, &expected);
        let map = MapReply {
            revision: 10,
            map: expected.map.clone(),
        };
        let loc = LocationReply {
            revision: 10,
            location: expected.location.clone(),
        };
        d.input(&a, old.guard(), Field::Name, true)
            .replace_text("late after submit");
        assert!(d.accept(&retry, &expected, next, &map, &loc).is_err());
        assert!(d.in_flight());
        assert!(d.detached_dirty());
    }

    struct Fixture {
        draft: Draft,
        accepted: AcceptedMap,
        blocked: bool,
        submission: Option<Submission>,
        error: Option<String>,
    }
    fn view(s: &Fixture, _: &mut Cx<Fixture>) -> El {
        composer_view(
            &s.draft,
            &Kit::neutral(true),
            "compound",
            Admission {
                actions_blocked: s.blocked,
                input_blocked: false,
            },
            ViewActions {
                input: |s: &mut Fixture, g, f| s.draft.input(&s.accepted, g, f, true),
                event: |s, g, e| match s.draft.event(
                    &s.accepted,
                    &g,
                    e,
                    viewport(),
                    camera(),
                    !s.blocked,
                ) {
                    Ok(Effect::Submit(sub)) => s.submission = Some(*sub),
                    Ok(_) => {}
                    Err(error) => s.error = Some(error),
                },
            },
        )
    }
    fn settle(rt: &mut Runtime<Fixture>) {
        for _ in 0..60 {
            if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                break;
            }
        }
    }
    fn tap(rt: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }
    #[test]
    fn actual_rune_input_and_explicit_two_stage_confirmation() {
        let accepted = accepted();
        let mut rt = Runtime::new(
            Fixture {
                draft: Draft::new(accepted.clone()),
                accepted,
                blocked: false,
                submission: None,
                error: None,
            },
            view,
            (950., 1100.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "compound-name");
        rt.paste("New");
        settle(&mut rt);
        rt.state.blocked = true;
        rt.invalidate();
        settle(&mut rt);
        rt.paste(" quay");
        settle(&mut rt);
        rt.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt);
        assert_eq!(rt.state.draft.retained()[0].2, Some("追加"));
        assert!(rt.state.draft.form_valid().is_err());
        assert!(rt.state.submission.is_none());
        rt.ime(rune::Ime::Commit("追加".into()));
        settle(&mut rt);
        rt.state.blocked = false;
        rt.invalidate();
        settle(&mut rt);
        tap(&mut rt, "compound-label");
        rt.paste("Private 📝");
        settle(&mut rt);
        tap(&mut rt, "compound-parent-0");
        tap(&mut rt, "compound-destination-0");
        tap(&mut rt, "compound-arm");
        assert!(rt.state.submission.is_none());
        let g = rt.state.draft.canvas_guard().unwrap().clone();
        rt.state
            .draft
            .stage_point(
                &rt.state.accepted,
                &g,
                viewport(),
                camera(),
                Point::new(0.4, 0.6),
                true,
            )
            .unwrap();
        rt.invalidate();
        settle(&mut rt);
        assert!(rt.state.submission.is_none());
        tap(&mut rt, "compound-confirm");
        let sub = rt.state.submission.as_ref().unwrap();
        assert_eq!(sub.params()["location"]["name"], "New quay追加");
        assert_eq!(sub.params()["pin"]["label"], "Private 📝");
        assert_eq!(sub.params()["location"]["parentId"], " parent ");
        assert_eq!(sub.params()["pin"]["destinationMapId"], "detail");
        assert!(rt.state.error.is_none());
    }
}

#[cfg(test)]
mod host_tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    };
    struct Host {
        child: Child,
        input: ChildStdin,
        output: BufReader<ChildStdout>,
        serial: u64,
    }
    impl Host {
        fn spawn(path: &str) -> Self {
            let mut child = Command::new(path)
                .arg("serve")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let input = child.stdin.take().unwrap();
            let output = BufReader::new(child.stdout.take().unwrap());
            Self {
                child,
                input,
                output,
                serial: 0,
            }
        }
        fn request(&mut self, method: &str, params: Value) -> Value {
            self.serial += 1;
            writeln!(
                self.input,
                "{}",
                json!({"jsonrpc":"2.0","id":self.serial,"method":method,"params":params})
            )
            .unwrap();
            self.input.flush().unwrap();
            let mut line = String::new();
            assert!(self.output.read_line(&mut line).unwrap() > 0);
            let reply: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(reply["id"], self.serial);
            reply
        }
        fn call(&mut self, method: &str, params: Value) -> Value {
            let reply = self.request(method, params);
            reply
                .get("result")
                .unwrap_or_else(|| panic!("{method}: {reply}"))
                .clone()
        }
        fn accepted(&mut self, map_id: &str, epoch: u64) -> AcceptedMap {
            let snapshot = self.call("campaign.inspect", json!({}));
            let c = &snapshot["campaign"];
            let revision = snapshot["revision"].as_u64().unwrap();
            let scope = Scope {
                host_generation: 1,
                package_path: snapshot["path"].as_str().map(PathBuf::from),
                campaign_id: c["id"].as_str().unwrap().into(),
                revision,
                layout_id: 1,
                tab_id: 3,
                map_id: map_id.into(),
                mount_epoch: epoch,
            };
            let archived = c["recordLifecycle"]["archived"].as_array().unwrap();
            let choices = |key: &str, kind: &str| -> Vec<Choice> {
                c[key]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|record| {
                        let id = record["id"].as_str().unwrap().to_owned();
                        Choice {
                            id: id.clone(),
                            name: record["name"].as_str().unwrap().into(),
                            archived: archived.iter().any(|a| a["kind"] == kind && a["id"] == id),
                        }
                    })
                    .collect()
            };
            let mut known_ids = HashSet::new();
            for key in [
                "locations",
                "maps",
                "npcs",
                "factions",
                "items",
                "sessions",
                "threads",
                "creatureDefinitions",
                "creatureInstances",
            ] {
                for record in c[key].as_array().unwrap() {
                    known_ids.insert(record["id"].as_str().unwrap().to_owned());
                }
            }
            if let Some(scenes) = c.get("scenes") {
                for record in scenes.as_array().expect("present scene array") {
                    known_ids.insert(record["id"].as_str().unwrap().to_owned());
                }
            }
            for map in c["maps"].as_array().unwrap() {
                for key in ["pins", "tokens", "templates"] {
                    for record in map[key].as_array().unwrap() {
                        known_ids.insert(record["id"].as_str().unwrap().to_owned());
                    }
                }
            }
            let catalog = Catalog::new(
                scope.clone(),
                choices("locations", "location"),
                choices("maps", "map"),
                known_ids,
            )
            .unwrap();
            let raw = self.call("map.get", json!({"mapId":map_id}));
            assert_eq!(raw["revision"], revision);
            AcceptedMap::new(scope, raw["map"].clone(), catalog).unwrap()
        }
    }
    impl Drop for Host {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
    #[test]
    fn actual_compound_host_cancel_exact_readback_history_and_saved_reopen() {
        let Ok(host) = std::env::var("CAMPAIGN_COMPOUND_PIN_TEST_HOST") else {
            return;
        };
        let mut h = Host::spawn(&host);
        const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==";
        let made = h.call(
            "campaign.new",
            json!({"name":"Synthetic compound pin","expectedRevision":0}),
        );
        let made = h.call(
            "location.create",
            json!({"name":"Harbor","expectedRevision":made["revision"]}),
        );
        let parent = made["location"]["id"].as_str().unwrap().to_owned();
        let made=h.call("map.create",json!({"name":"Detail","kind":"City","image":{"type":"img","url":PNG},"width":4,"height":4,"expectedRevision":made["revision"]}));
        let dest = made["map"]["id"].as_str().unwrap().to_owned();
        let made=h.call("map.create",json!({"name":"Atlas","kind":"City","image":{"type":"img","url":PNG},"width":4,"height":4,"locationIds":[parent],"pins":[{"id":"old-pin","locationId":parent,"x":0.4,"y":0.5,"label":"Private old","destinationMapId":null}],"party":{"x":0.25,"y":0.75},"expectedRevision":made["revision"]}));
        let map_id = made["map"]["id"].as_str().unwrap().to_owned();
        let configured=h.call("map.configure",json!({"mapId":map_id,"expectedRevision":made["revision"],"grid":{"mode":"square","visible":true,"size":1.0,"offsetX":0.0,"offsetY":0.0,"orientation":"pointy"},"snap":true}));
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("synthetic.campaign");
        h.call(
            "campaign.save",
            json!({"path":path,"expectedRevision":configured["revision"]}),
        );
        let a = h.accepted(&map_id, 1);
        let before = h.call("campaign.inspect", json!({}));
        let workspace = h.call("workspace.status", json!({}));
        let presenter = h.call("presentation.status", json!({}));
        let history = h.call("history.status", json!({}));
        let viewport = Viewport::new(800., 600.);
        let camera = Camera::default();
        let mut d = Draft::new(a.clone());
        let g = d.guard();
        d.input(&a, &g, Field::Name, true)
            .replace_text("Canceled location");
        let g = d.guard();
        let Effect::Armed(canvas) = d.event(&a, &g, Event::Arm, viewport, camera, true).unwrap()
        else {
            panic!("armed")
        };
        d.stage_point(&a, &canvas, viewport, camera, Point::new(0.1, 0.2), true)
            .unwrap();
        let g = d.guard();
        assert_eq!(
            d.event(&a, &g, Event::Cancel, viewport, camera, true)
                .unwrap(),
            Effect::Cancelled
        );
        assert_eq!(h.call("campaign.inspect", json!({})), before);
        assert_eq!(h.call("history.status", json!({})), history);
        let mut d = Draft::new(a.clone());
        let g = d.guard();
        d.input(&a, &g, Field::Name, true)
            .replace_text("  Private market  ");
        d.input(&a, &g, Field::Label, true)
            .replace_text("  Private pin  ");
        let g = d.guard();
        d.event(
            &a,
            &g,
            Event::Parent(Some(parent.clone())),
            viewport,
            camera,
            true,
        )
        .unwrap();
        let g = d.guard();
        d.event(
            &a,
            &g,
            Event::Destination(Some(dest.clone())),
            viewport,
            camera,
            true,
        )
        .unwrap();
        let g = d.guard();
        let Effect::Armed(canvas) = d.event(&a, &g, Event::Arm, viewport, camera, true).unwrap()
        else {
            panic!("armed")
        };
        let point = Point::new(0.12345678901234567, 0.7654321098765432);
        d.stage_point(&a, &canvas, viewport, camera, point, true)
            .unwrap();
        let g = d.guard();
        let Effect::Submit(sub) = d
            .event(&a, &g, Event::Confirm, viewport, camera, true)
            .unwrap()
        else {
            panic!("submit")
        };
        sub.validate_source(&a).unwrap();
        let ack: Ack = serde_json::from_value(h.call(sub.method(), sub.params())).unwrap();
        assert!(sub.matches_ack(&ack));
        let lid = ack.location["id"].as_str().unwrap().to_owned();
        let pid = ack.pin["id"].as_str().unwrap().to_owned();
        let map: MapReply =
            serde_json::from_value(h.call("map.get", json!({"mapId":map_id}))).unwrap();
        let loc: LocationReply =
            serde_json::from_value(h.call("location.get", json!({"locationId":lid}))).unwrap();
        let next = h.accepted(&map_id, 2);
        d.accept(&sub, &ack, next, &map, &loc).unwrap();
        assert!(!d.is_dirty());
        assert_eq!(ack.location["partyKnowledge"], "unknown");
        assert_eq!(ack.pin["x"], json!(point.x));
        assert_eq!(ack.pin["y"], json!(point.y));
        assert!(ack.map["visibility"]["pins"].get(&pid).is_none());
        assert_eq!(ack.map["party"], a.raw()["party"]);
        assert_eq!(h.call("workspace.status", json!({})), workspace);
        assert_eq!(h.call("presentation.status", json!({})), presenter);
        let hist = h.call("history.status", json!({}));
        assert_eq!(
            hist["history"]["length"].as_u64().unwrap(),
            history["history"]["length"].as_u64().unwrap() + 1
        );
        assert_eq!(
            hist["history"]["undoLabel"],
            "Create location and place pin"
        );
        let undo = h.call("history.undo", json!({"expectedRevision":ack.revision}));
        assert_eq!(h.call("map.get", json!({"mapId":map_id}))["map"], *a.raw());
        assert!(h.request("location.get", json!({"locationId":lid}))["error"].is_object());
        let redo = h.call("history.redo", json!({"expectedRevision":undo["revision"]}));
        assert_eq!(
            h.call("location.get", json!({"locationId":lid}))["location"],
            ack.location
        );
        assert_eq!(h.call("map.get", json!({"mapId":map_id}))["map"], ack.map);
        h.call(
            "campaign.save",
            json!({"expectedRevision":redo["revision"]}),
        );
        drop(h);
        let mut fresh = Host::spawn(&host);
        fresh.call("campaign.open", json!({"path":path,"expectedRevision":0}));
        assert_eq!(
            fresh.call("location.get", json!({"locationId":lid}))["location"],
            ack.location
        );
        assert_eq!(
            fresh.call("map.get", json!({"mapId":map_id}))["map"],
            ack.map
        );
        assert_eq!(fresh.call("presentation.live", json!({})), Value::Null);
    }
}
