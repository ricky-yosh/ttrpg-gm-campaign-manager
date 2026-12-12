//! Isolated GM-only session place/visit editor contract. A plan follows an
//! exact map/pin reference; a visit records its resolved historical location.
//! This module never invokes host methods or changes map/knowledge/Presenter
//! state. The adapter must supply revision-bound active choices and reconcile
//! uncertain or mismatched acknowledgements without retrying.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

const MAX_ID_BYTES: usize = 1024;
const MAX_NOTE_BYTES: usize = 4096;
const MAX_VISITS: usize = 2048;
const MAX_CHOICES: usize = 16_384;
const MAX_LABEL_BYTES: usize = 512;

/// Display budget only: identities and accepted raw history are never trimmed.
pub(crate) fn bounded_label(value: &str) -> String {
    if value.len() <= MAX_LABEL_BYTES {
        return value.into();
    }
    let mut end = MAX_LABEL_BYTES - 3;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &value[..end])
}

fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= MAX_ID_BYTES
}

fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum Place {
    Location { location_id: String },
    Pin { map_id: String, pin_id: String },
}
impl Place {
    fn validate(&self) -> bool {
        match self {
            Self::Location { location_id } => valid_id(location_id),
            Self::Pin { map_id, pin_id } => valid_id(map_id) && valid_id(pin_id),
        }
    }
    fn provenance(&self) -> Option<PinRef> {
        match self {
            Self::Location { .. } => None,
            Self::Pin { map_id, pin_id } => Some(PinRef {
                map_id: map_id.clone(),
                pin_id: pin_id.clone(),
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PinRef {
    pub map_id: String,
    pub pin_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Visit {
    pub id: String,
    pub location_id: String,
    #[serde(deserialize_with = "nullable")]
    pub pin: Option<PinRef>,
    pub note: String,
}
impl Visit {
    fn validate(&self) -> bool {
        valid_id(&self.id)
            && valid_id(&self.location_id)
            && self.note.len() <= MAX_NOTE_BYTES
            && self
                .pin
                .as_ref()
                .is_none_or(|p| valid_id(&p.map_id) && valid_id(&p.pin_id))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PlaceResolution {
    pub place: Place,
    pub available: bool,
    #[serde(deserialize_with = "nullable")]
    pub location_id: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub location_name: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub map_name: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub pin_label: Option<String>,
}
impl PlaceResolution {
    pub(crate) fn valid(&self) -> bool {
        if !self.place.validate()
            || self.location_id.as_deref().is_some_and(|id| !valid_id(id))
            || (self.location_name.is_some() && self.location_id.is_none())
        {
            return false;
        }
        match &self.place {
            Place::Location { location_id } => {
                self.location_id.as_ref() == Some(location_id)
                    && self.available == self.location_name.is_some()
                    && self.map_name.is_none()
                    && self.pin_label.is_none()
            }
            Place::Pin { .. } => {
                self.available == (self.pin_label.is_some() && self.location_name.is_some())
                    && self.pin_label.is_some() == self.location_id.is_some()
                    && (self.map_name.is_some() || self.pin_label.is_none())
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Planned {
    pub beat_id: String,
    pub title: String,
    pub status: String,
    pub place: PlaceResolution,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct VisitPinResolution {
    pub matches_recorded_location: bool,
    pub place: PlaceResolution,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct VisitResolution {
    pub visit: Visit,
    pub location_available: bool,
    #[serde(deserialize_with = "nullable")]
    pub location_name: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub pin: Option<VisitPinResolution>,
}
impl VisitResolution {
    pub(crate) fn valid(&self) -> bool {
        if !self.visit.validate() || self.location_available != self.location_name.is_some() {
            return false;
        }
        match (&self.visit.pin, &self.pin) {
            (None, None) => true,
            (Some(pin), Some(r)) => {
                r.place.valid()
                    && r.place.place
                        == (Place::Pin {
                            map_id: pin.map_id.clone(),
                            pin_id: pin.pin_id.clone(),
                        })
                    && r.matches_recorded_location
                        == (r.place.location_id.as_ref() == Some(&self.visit.location_id))
            }
            _ => false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PlacesInspection {
    pub revision: u64,
    pub session_id: String,
    pub planned: Vec<Planned>,
    pub visits: Vec<VisitResolution>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub campaign_id: String,
    pub session_id: String,
    pub revision: u64,
    pub epoch: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LocationChoice {
    pub id: String,
    pub name: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PinChoice {
    pub id: String,
    pub label: String,
    pub location_id: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MapChoice {
    pub id: String,
    pub name: String,
    pub pins: Vec<PinChoice>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub place: Place,
    pub location_id: String,
    pub location_name: String,
    pub map_name: Option<String>,
    pub pin_label: Option<String>,
}
#[derive(Clone, Debug)]
pub(crate) struct Catalog {
    campaign_id: String,
    revision: u64,
    choices: Vec<Choice>,
    lookup: HashMap<Place, usize>,
}
impl Catalog {
    /// Inputs must be accepted active location/map records from precisely this
    /// campaign/revision, NOT player frames or historical inspection labels.
    /// Inactive/missing linked locations make a pin ineligible, not rewritten.
    pub(crate) fn new(
        campaign_id: String,
        revision: u64,
        locations: Vec<LocationChoice>,
        maps: Vec<MapChoice>,
    ) -> Result<Self, String> {
        if !valid_id(&campaign_id) || locations.len() > MAX_CHOICES || maps.len() > MAX_CHOICES {
            return Err("Invalid active place catalog scope or size.".into());
        }
        let mut result = Self {
            campaign_id,
            revision,
            choices: vec![],
            lookup: HashMap::new(),
        };
        let mut location_names = HashMap::new();
        for loc in locations {
            let name = bounded_label(&loc.name);
            if !valid_id(&loc.id)
                || location_names
                    .insert(loc.id.clone(), name.clone())
                    .is_some()
            {
                return Err("Invalid or duplicate active location.".into());
            }
            result.push(Choice {
                place: Place::Location {
                    location_id: loc.id.clone(),
                },
                location_id: loc.id,
                location_name: name,
                map_name: None,
                pin_label: None,
            })?;
        }
        let mut map_ids = HashSet::new();
        let mut count = 0usize;
        for map in maps {
            if !valid_id(&map.id) || !map_ids.insert(map.id.clone()) {
                return Err("Invalid or duplicate active map.".into());
            }
            let map_name = bounded_label(&map.name);
            let mut pin_ids = HashSet::new();
            for pin in map.pins {
                count += 1;
                if count > MAX_CHOICES
                    || !valid_id(&pin.id)
                    || !valid_id(&pin.location_id)
                    || !pin_ids.insert(pin.id.clone())
                {
                    return Err("Invalid, duplicate or excessive active map pins.".into());
                }
                if let Some(location_name) = location_names.get(&pin.location_id) {
                    result.push(Choice {
                        place: Place::Pin {
                            map_id: map.id.clone(),
                            pin_id: pin.id,
                        },
                        location_id: pin.location_id,
                        location_name: location_name.clone(),
                        map_name: Some(map_name.clone()),
                        pin_label: Some(bounded_label(&pin.label)),
                    })?;
                }
            }
        }
        Ok(result)
    }
    fn push(&mut self, c: Choice) -> Result<(), String> {
        if self.choices.len() >= MAX_CHOICES
            || self
                .lookup
                .insert(c.place.clone(), self.choices.len())
                .is_some()
        {
            return Err("Excessive or duplicate place choices.".into());
        }
        self.choices.push(c);
        Ok(())
    }
    pub(crate) fn matches(&self, scope: &Scope) -> bool {
        self.campaign_id == scope.campaign_id && self.revision == scope.revision
    }
    pub(crate) fn choices(&self) -> &[Choice] {
        &self.choices
    }
    pub(crate) fn choice(&self, scope: &Scope, place: &Place) -> Option<&Choice> {
        self.matches(scope)
            .then(|| self.lookup.get(place))
            .flatten()
            .and_then(|&i| self.choices.get(i))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Beat {
    pub id: String,
    pub title: String,
    pub status: String,
    pub place: Option<Place>,
}
#[derive(Clone, Debug)]
pub(crate) struct Accepted {
    scope: Scope,
    raw: Value,
    beats: Vec<Beat>,
    visits: Vec<Visit>,
    inspection: PlacesInspection,
}
impl Accepted {
    pub(crate) fn new(
        scope: Scope,
        raw: Value,
        inspection: PlacesInspection,
    ) -> Result<Self, String> {
        if !valid_id(&scope.campaign_id)
            || !valid_id(&scope.session_id)
            || raw.get("id").and_then(Value::as_str) != Some(scope.session_id.as_str())
            || inspection.session_id != scope.session_id
            || inspection.revision != scope.revision
        {
            return Err("Session places inspection is not for the accepted scope.".into());
        }
        let raw_beats = raw
            .get("beats")
            .and_then(Value::as_array)
            .ok_or("Missing accepted session beats.")?;
        if raw_beats.len() > MAX_CHOICES {
            return Err("Too many accepted session beats.".into());
        }
        let mut ids = HashSet::new();
        let mut beats = vec![];
        for b in raw_beats {
            let id = b
                .get("id")
                .and_then(Value::as_str)
                .ok_or("Missing beat ID.")?;
            let title = b
                .get("title")
                .and_then(Value::as_str)
                .ok_or("Missing beat title.")?;
            let status = b
                .get("status")
                .and_then(Value::as_str)
                .ok_or("Missing beat status.")?;
            let place: Option<Place> =
                serde_json::from_value(b.get("place").ok_or("Missing beat place.")?.clone())
                    .map_err(|_| "Unsupported beat place.")?;
            if !valid_id(id)
                || !ids.insert(id)
                || !matches!(status, "planned" | "happened" | "skipped")
                || place.as_ref().is_some_and(|p| !p.validate())
            {
                return Err("Invalid or duplicate accepted beat.".into());
            }
            beats.push(Beat {
                id: id.into(),
                title: title.into(),
                status: status.into(),
                place,
            });
        }
        let visits: Vec<Visit> =
            serde_json::from_value(raw.get("visits").ok_or("Missing accepted visits.")?.clone())
                .map_err(|_| "Unsupported visit records.")?;
        let mut ids = HashSet::new();
        if visits.len() > MAX_VISITS
            || visits
                .iter()
                .any(|v| !v.validate() || !ids.insert(v.id.as_str()))
        {
            return Err("Invalid, duplicate or excessive accepted visits.".into());
        }
        let planned: Vec<_> = beats.iter().filter(|b| b.place.is_some()).collect();
        if planned.len() != inspection.planned.len()
            || planned.iter().zip(&inspection.planned).any(|(b, r)| {
                b.id != r.beat_id
                    || b.title != r.title
                    || b.status != r.status
                    || b.place.as_ref() != Some(&r.place.place)
                    || !r.place.valid()
            })
            || visits.len() != inspection.visits.len()
            || visits
                .iter()
                .zip(&inspection.visits)
                .any(|(v, r)| v != &r.visit || !r.valid())
        {
            return Err("Session place inspection differs from accepted ordered records.".into());
        }
        Ok(Self {
            scope,
            raw,
            beats,
            visits,
            inspection,
        })
    }
    pub(crate) fn scope(&self) -> &Scope {
        &self.scope
    }
    pub(crate) fn raw(&self) -> &Value {
        &self.raw
    }
    pub(crate) fn beats(&self) -> &[Beat] {
        &self.beats
    }
    pub(crate) fn visits(&self) -> &[Visit] {
        &self.visits
    }
    pub(crate) fn inspection(&self) -> &PlacesInspection {
        &self.inspection
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Record {
        place: Place,
        note: String,
    },
    Update {
        visit_id: String,
        place: Option<Place>,
        note: Option<String>,
    },
    Remove {
        visit_id: String,
    },
    Reorder {
        visit_id: String,
        index: usize,
    },
    BeatPlace {
        beat_id: String,
        place: Option<Place>,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Expected {
    Exact(Value),
    NewVisit {
        expected: Value,
        location_id: String,
        pin: Option<PinRef>,
        note: String,
        old_ids: HashSet<String>,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Submission {
    guard: DraftGuard,
    action: Action,
    original: Value,
    expected_revision: u64,
    expected: Expected,
}
impl Submission {
    pub(crate) fn scope(&self) -> &Scope {
        &self.guard.scope
    }
    pub(crate) fn guard(&self) -> &DraftGuard {
        &self.guard
    }
    pub(crate) fn original(&self) -> &Value {
        &self.original
    }
    pub(crate) fn method(&self) -> &'static str {
        match self.action {
            Action::Record { .. } => "session.visit.record",
            Action::Update { .. } => "session.visit.update",
            Action::Remove { .. } => "session.visit.remove",
            Action::Reorder { .. } => "session.visit.reorder",
            Action::BeatPlace { .. } => "session.beat.setPlace",
        }
    }
    pub(crate) fn params(&self) -> Value {
        let mut p = json!({"sessionId":self.guard.scope.session_id,"expectedRevision":self.guard.scope.revision});
        match &self.action {
            Action::Record { place, note } => {
                p["place"] = json!(place);
                p["note"] = json!(note);
            }
            Action::Update {
                visit_id,
                place,
                note,
            } => {
                p["visitId"] = json!(visit_id);
                if let Some(place) = place {
                    p["place"] = json!(place);
                }
                if let Some(note) = note {
                    p["note"] = json!(note);
                }
            }
            Action::Remove { visit_id } => {
                p["visitId"] = json!(visit_id);
            }
            Action::Reorder { visit_id, index } => {
                p["visitId"] = json!(visit_id);
                p["index"] = json!(index);
            }
            Action::BeatPlace { beat_id, place } => {
                p["beatId"] = json!(beat_id);
                p["place"] = json!(place);
            }
        }
        p
    }
    /// Worker verifies exact accepted source and revision-bound active choices
    /// again before sending the immutable explicit mutation.
    pub(crate) fn validate_source(
        &self,
        accepted: &Accepted,
        catalog: &Catalog,
    ) -> Result<(), String> {
        if accepted.scope() != self.scope() || accepted.raw() != self.original() {
            return Err("Session place source changed.".into());
        }
        let d = Draft {
            accepted: accepted.clone(),
            action: Some(self.action.clone()),
            generation: self.guard.generation,
        };
        if d.candidate(self.guard(), catalog)? != *self {
            return Err("Session place action differs from accepted active registry.".into());
        }
        Ok(())
    }
    pub(crate) fn expected_revision(&self) -> u64 {
        self.expected_revision
    }
    pub(crate) fn matches_ack(&self, campaign_id: &str, revision: u64, record: &Value) -> bool {
        if campaign_id != self.guard.scope.campaign_id || revision != self.expected_revision() {
            return false;
        }
        match &self.expected {
            Expected::Exact(expected) => record == expected,
            Expected::NewVisit {
                expected,
                location_id,
                pin,
                note,
                old_ids,
            } => {
                let mut actual = record.clone();
                let Some(visits) = actual.get_mut("visits").and_then(Value::as_array_mut) else {
                    return false;
                };
                let Some(last) = visits.pop() else {
                    return false;
                };
                let Ok(visit) = serde_json::from_value::<Visit>(last.clone()) else {
                    return false;
                };
                visit.validate()
                    && !old_ids.contains(&visit.id)
                    && visit.location_id == *location_id
                    && visit.pin == *pin
                    && visit.note == *note
                    && actual == *expected
                    && json!(visit) == last
            }
        }
    }
}

/// Guarded local action draft; no implicit correction of historical target.
/// Every action is separately confirmed and produces exactly one RPC.
/// The adapter must disable it while another record draft is dirty/busy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DraftGuard {
    pub scope: Scope,
    pub generation: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct Draft {
    accepted: Accepted,
    action: Option<Action>,
    generation: u64,
}
impl Draft {
    pub(crate) fn new(accepted: Accepted) -> Self {
        Self {
            accepted,
            action: None,
            generation: 0,
        }
    }
    pub(crate) fn guard(&self) -> DraftGuard {
        DraftGuard {
            scope: self.accepted.scope.clone(),
            generation: self.generation,
        }
    }
    pub(crate) fn accepted(&self) -> &Accepted {
        &self.accepted
    }
    pub(crate) fn action(&self) -> Option<&Action> {
        self.action.as_ref()
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.action.is_some()
    }
    fn ensure(&self, guard: &DraftGuard) -> Result<(), String> {
        if self.guard() == *guard {
            Ok(())
        } else {
            Err("Session place draft scope changed.".into())
        }
    }
    pub(crate) fn stage(
        &mut self,
        guard: &DraftGuard,
        catalog: &Catalog,
        action: Action,
    ) -> Result<(), String> {
        self.ensure(guard)?;
        self.build(catalog, &action)?;
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or("Session place draft generation exhausted.")?;
        self.action = Some(action);
        Ok(())
    }
    fn rotate_submission(&mut self, mut submission: Submission) -> Result<Submission, String> {
        self.ensure(submission.guard())?;
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or("Session place draft generation exhausted.")?;
        submission.guard = self.guard();
        Ok(submission)
    }
    pub(crate) fn discard(&mut self, guard: &DraftGuard) -> Result<(), String> {
        self.ensure(guard)?;
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or("Session place draft generation exhausted.")?;
        self.action = None;
        Ok(())
    }
    pub(crate) fn candidate(
        &self,
        guard: &DraftGuard,
        catalog: &Catalog,
    ) -> Result<Submission, String> {
        self.ensure(guard)?;
        self.build(
            catalog,
            self.action
                .as_ref()
                .ok_or("Choose a place or visit action first.")?,
        )
    }
    pub(crate) fn accept(
        &mut self,
        guard: &DraftGuard,
        catalog: &Catalog,
        submission: &Submission,
        accepted: Accepted,
    ) -> Result<(), String> {
        // Verify immutable submitted action AND current draft, accepted query
        // and next epoch before replacing. Late local changes stay recoverable.
        self.ensure(guard)?;
        let scope = &guard.scope;
        if &self.candidate(guard, catalog)? != submission
            || accepted.scope.campaign_id != scope.campaign_id
            || accepted.scope.session_id != scope.session_id
            || accepted.scope.epoch <= scope.epoch
            || !submission.matches_ack(
                &accepted.scope.campaign_id,
                accepted.scope.revision,
                &accepted.raw,
            )
        {
            return Err(
                "Session place acknowledgement is stale or inconsistent; retain draft.".into(),
            );
        }
        self.accepted = accepted;
        self.action = None;
        self.generation = 0;
        Ok(())
    }
    fn build(&self, catalog: &Catalog, action: &Action) -> Result<Submission, String> {
        let scope = &self.accepted.scope;
        if !catalog.matches(scope) {
            return Err("Active place catalog revision changed.".into());
        }
        let choice = |place: &Place| {
            catalog
                .choice(scope, place)
                .ok_or("Choose an active location or an exact pin on an active map.")
        };
        let note_ok = |note: &str| {
            if note.len() <= MAX_NOTE_BYTES {
                Ok(())
            } else {
                Err("Visit note must be at most 4096 UTF-8 bytes.")
            }
        };
        let old = &self.accepted.raw;
        let mut expected = old.clone();
        let locate = |id: &str| {
            self.accepted
                .visits
                .iter()
                .position(|v| v.id == id)
                .ok_or("Visit not found in accepted session.")
        };
        let mut allocated = None;
        match action {
            Action::Record { place, note } => {
                if self.accepted.visits.len() >= MAX_VISITS {
                    return Err("Session visit limit reached.".into());
                }
                let c = choice(place)?;
                note_ok(note)?;
                allocated = Some((c.location_id.clone(), place.provenance(), note.clone()));
            }
            Action::Update {
                visit_id,
                place,
                note,
            } => {
                let i = locate(visit_id)?;
                if place.is_none() && note.is_none() {
                    return Err("Choose an explicit visit correction.".into());
                }
                let mut v = self.accepted.visits[i].clone();
                if let Some(place) = place {
                    // Explicit correction can intentionally re-resolve the
                    // same historical pin after relinking. Note-only never does.
                    v.location_id = choice(place)?.location_id.clone();
                    v.pin = place.provenance();
                }
                if let Some(note) = note {
                    note_ok(note)?;
                    v.note = note.clone();
                }
                expected["visits"][i] = json!(v);
            }
            Action::Remove { visit_id } => {
                let i = locate(visit_id)?;
                expected["visits"].as_array_mut().unwrap().remove(i);
            }
            Action::Reorder { visit_id, index } => {
                let i = locate(visit_id)?;
                if *index >= self.accepted.visits.len() {
                    return Err("Visit position is outside accepted list.".into());
                }
                let visits = expected["visits"].as_array_mut().unwrap();
                let v = visits.remove(i);
                visits.insert(*index, v);
            }
            Action::BeatPlace { beat_id, place } => {
                let i = self
                    .accepted
                    .beats
                    .iter()
                    .position(|b| b.id == *beat_id)
                    .ok_or("Beat not found in accepted session.")?;
                // Existing unavailable plans are preserved until deliberate
                // Clear/Set. Do not author even same inactive new choice.
                if let Some(place) = place {
                    choice(place)?;
                }
                expected["beats"][i]["place"] = json!(place);
            }
        }
        let changed = allocated.is_some() || expected != *old;
        let expected_revision = if changed {
            scope
                .revision
                .checked_add(1)
                .ok_or("Campaign revision exhausted.")?
        } else {
            scope.revision
        };
        let expected = if let Some((location_id, pin, note)) = allocated {
            Expected::NewVisit {
                expected,
                location_id,
                pin,
                note,
                old_ids: self.accepted.visits.iter().map(|v| v.id.clone()).collect(),
            }
        } else {
            Expected::Exact(expected)
        };
        Ok(Submission {
            guard: self.guard(),
            action: action.clone(),
            original: old.clone(),
            expected_revision,
            expected,
        })
    }
}

// UI-local composer. The adapter owns host work; only explicit Confirm emits
// a typed immutable command. All other events are local.
use rune::{El, InputBudget, TextEdit, col, color::hex, row, text, text_input, tok::type_};
use rune_kit::{Button, ButtonVariant, Kit};
use std::sync::Arc;
const PAGE: usize = 20;
const MAX_VISIBLE_PLACES: usize = 60;
const MAX_SEARCH_CHARS: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ComposerGuard {
    draft: DraftGuard,
    generation: u64,
}
impl ComposerGuard {
    pub(crate) fn scope(&self) -> &Scope {
        &self.draft.scope
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FormKind {
    NewVisit,
    EditVisit { visit_id: String },
    Beat { beat_id: String },
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Selection {
    Unchanged,
    Set(Place),
    Clear,
}
struct Form {
    kind: FormKind,
    selection: Selection,
    original_note: String,
    note: TextEdit,
    search: TextEdit,
}
impl Form {
    fn new(kind: FormKind, note: String) -> Self {
        Self {
            kind,
            selection: Selection::Unchanged,
            original_note: note.clone(),
            note: TextEdit::new(note).with_input_budget(InputBudget::chars(MAX_NOTE_BYTES)),
            search: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_SEARCH_CHARS)),
        }
    }
    fn note_editable(&self) -> bool {
        !matches!(self.kind, FormKind::Beat { .. })
    }
    fn action(&self) -> Result<Action, String> {
        if self.note.preedit().is_some() {
            return Err("Finish text composition before review.".into());
        }
        if self.note.text.len() > MAX_NOTE_BYTES {
            return Err("Visit note must be at most 4096 UTF-8 bytes.".into());
        }
        let selected = match &self.selection {
            Selection::Set(p) => Some(p.clone()),
            _ => None,
        };
        match &self.kind {
            FormKind::NewVisit => Ok(Action::Record {
                place: selected.ok_or("Select an active place.")?,
                note: self.note.text.clone(),
            }),
            FormKind::EditVisit { visit_id } => {
                let note = (self.original_note != self.note.text).then(|| self.note.text.clone());
                if selected.is_none() && note.is_none() {
                    return Err("Change the note or explicitly correct its place.".into());
                }
                Ok(Action::Update {
                    visit_id: visit_id.clone(),
                    place: selected,
                    note,
                })
            }
            FormKind::Beat { beat_id } => {
                if self.selection == Selection::Unchanged {
                    return Err("Select a place or explicitly clear the plan.".into());
                }
                Ok(Action::BeatPlace {
                    beat_id: beat_id.clone(),
                    place: selected,
                })
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ComposerEvent {
    Begin(FormKind),
    Choose(Place),
    KeepHistoricalPlace,
    ClearBeat,
    Review,
    ReviewRemove { visit_id: String },
    ReviewReorder { visit_id: String, index: usize },
    Cancel,
    Confirm,
    VisitPage(usize),
    BeatPage(usize),
}
#[derive(Clone, Copy)]
pub(crate) enum FormInput {
    Note,
    Search,
}

/// Opening a form starts a separate dirty draft; generic Save/Apply/mode or
/// focus changes must not submit it implicitly. Explicit Cancel is reversible.
pub(crate) struct Composer {
    draft: Draft,
    generation: u64,
    form: Option<Form>,
    in_flight: Option<DraftGuard>,
    stale_input: TextEdit,
    visit_page: usize,
    beat_page: usize,
    error: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DirtyExistingVisitNote {
    pub(crate) visit_id: String,
    pub(crate) baseline: String,
    pub(crate) text: String,
}
impl Composer {
    pub(crate) fn new(accepted: Accepted) -> Self {
        Self {
            draft: Draft::new(accepted),
            generation: 0,
            form: None,
            in_flight: None,
            stale_input: TextEdit::new(""),
            visit_page: 0,
            beat_page: 0,
            error: None,
        }
    }
    pub(crate) fn guard(&self) -> ComposerGuard {
        ComposerGuard {
            draft: self.draft.guard(),
            generation: self.generation,
        }
    }
    pub(crate) fn accepted(&self) -> &Accepted {
        self.draft.accepted()
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.form.is_some() || self.draft.is_dirty()
    }
    pub(crate) fn in_flight(&self) -> bool {
        self.in_flight.is_some()
    }
    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
    pub(crate) fn pending(&self) -> Option<&Action> {
        self.draft.action()
    }
    pub(crate) fn retained_note(&self) -> Option<&str> {
        self.form
            .as_ref()
            .filter(|f| f.note_editable())
            .map(|f| f.note.text.as_str())
    }
    pub(crate) fn retained_composition(&self) -> Option<&str> {
        self.form
            .as_ref()
            .filter(|f| f.note_editable())
            .and_then(|f| f.note.preedit().map(|(s, _)| s))
    }
    /// Return the one supported plain-text local draft. Recovery never
    /// captures a new visit, a changed place, a pending action, or preedit.
    pub(crate) fn single_dirty_existing_visit_note(&self) -> Option<DirtyExistingVisitNote> {
        if self.in_flight.is_some() || self.draft.action().is_some() {
            return None;
        }
        let form = self.form.as_ref()?;
        let FormKind::EditVisit { visit_id } = &form.kind else {
            return None;
        };
        if form.selection != Selection::Unchanged
            || form.note.preedit().is_some()
            || form.note.text.len() > MAX_NOTE_BYTES
            || form.note.text == form.original_note
            || !form.search.text.is_empty()
            || form.search.preedit().is_some()
        {
            return None;
        }
        let mut visits = self
            .accepted()
            .visits()
            .iter()
            .filter(|visit| visit.id == *visit_id);
        let visit = visits.next()?;
        if visits.next().is_some() || visit.note != form.original_note {
            return None;
        }
        Some(DirtyExistingVisitNote {
            visit_id: visit_id.clone(),
            baseline: form.original_note.clone(),
            text: form.note.text.clone(),
        })
    }
    /// Explicitly install a previously reviewed local note on its exact clean
    /// existing visit. This only creates an edit form; it cannot submit.
    pub(crate) fn restore_existing_visit_note(
        &mut self,
        guard: &ComposerGuard,
        visit_id: &str,
        baseline: &str,
        text: &str,
    ) -> bool {
        if self.ensure(guard).is_err()
            || self.form.is_some()
            || self.in_flight.is_some()
            || self.draft.is_dirty()
            || text.len() > MAX_NOTE_BYTES
            || text == baseline
        {
            return false;
        }
        let mut visits = self
            .accepted()
            .visits()
            .iter()
            .filter(|visit| visit.id == visit_id);
        let Some(visit) = visits.next() else {
            return false;
        };
        if visits.next().is_some() || visit.note != baseline {
            return false;
        }
        let mut form = Form::new(
            FormKind::EditVisit {
                visit_id: visit_id.to_owned(),
            },
            baseline.to_owned(),
        );
        form.note.text = text.to_owned();
        self.form = Some(form);
        self.bump().is_ok()
    }
    fn ensure(&self, g: &ComposerGuard) -> Result<(), String> {
        if self.guard() == *g {
            Ok(())
        } else {
            Err("Stale session place control.".into())
        }
    }
    fn bump(&mut self) -> Result<(), String> {
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or("Session places generation exhausted.")?;
        Ok(())
    }
    pub(crate) fn input(&mut self, g: &ComposerGuard, which: FormInput) -> &mut TextEdit {
        if self.ensure(g).is_ok()
            && let Some(f) = &mut self.form
        {
            return match which {
                FormInput::Note if f.note_editable() => &mut f.note,
                FormInput::Search => &mut f.search,
                _ => &mut self.stale_input,
            };
        }
        &mut self.stale_input
    }
    pub(crate) fn event(
        &mut self,
        g: &ComposerGuard,
        catalog: &Catalog,
        event: ComposerEvent,
    ) -> Result<Option<Submission>, String> {
        self.ensure(g)?;
        if event == ComposerEvent::Cancel {
            self.discard_local(g)?;
            return Ok(None);
        }
        if !catalog.matches(g.scope()) {
            return Err("Session place catalog scope changed.".into());
        }
        let result = self.handle(catalog, event);
        self.error = result.as_ref().err().cloned();
        result
    }
    pub(crate) fn discard_local(&mut self, g: &ComposerGuard) -> Result<(), String> {
        self.ensure(g)?;
        if self.in_flight.is_some() {
            return Err("Wait for the submitted session place edit outcome.".into());
        }
        self.generation
            .checked_add(1)
            .ok_or("Session places generation exhausted.")?;
        if self.draft.is_dirty() {
            self.draft.discard(&self.draft.guard())?;
        }
        self.form = None;
        self.error = None;
        self.bump()
    }
    fn handle(
        &mut self,
        catalog: &Catalog,
        event: ComposerEvent,
    ) -> Result<Option<Submission>, String> {
        self.generation
            .checked_add(1)
            .ok_or("Session places generation exhausted.")?;
        if self.in_flight.is_some() {
            return Err("Wait for the submitted session place edit outcome.".into());
        }
        match event {
            ComposerEvent::Begin(kind) => {
                if self.is_dirty() {
                    return Err("Confirm or cancel the current place draft first.".into());
                }
                let note = match &kind {
                    FormKind::NewVisit => String::new(),
                    FormKind::EditVisit { visit_id } => self
                        .draft
                        .accepted
                        .visits
                        .iter()
                        .find(|v| v.id == *visit_id)
                        .ok_or("Visit unavailable.")?
                        .note
                        .clone(),
                    FormKind::Beat { beat_id } => {
                        if !self.draft.accepted.beats.iter().any(|b| b.id == *beat_id) {
                            return Err("Beat unavailable.".into());
                        }
                        String::new()
                    }
                };
                self.form = Some(Form::new(kind, note));
            }
            ComposerEvent::Choose(place) => {
                if catalog.choice(self.accepted().scope(), &place).is_none() {
                    return Err("Place is not an active choice.".into());
                }
                self.form.as_mut().ok_or("No place form open.")?.selection = Selection::Set(place);
            }
            ComposerEvent::KeepHistoricalPlace => {
                let f = self.form.as_mut().ok_or("No visit form open.")?;
                if !matches!(f.kind, FormKind::EditVisit { .. }) {
                    return Err("Only an existing visit has recorded provenance.".into());
                }
                f.selection = Selection::Unchanged;
            }
            ComposerEvent::ClearBeat => {
                let f = self.form.as_mut().ok_or("No beat form open.")?;
                if !matches!(f.kind, FormKind::Beat { .. }) {
                    return Err("Only a beat can clear its plan.".into());
                }
                f.selection = Selection::Clear;
            }
            ComposerEvent::Review => {
                let action = self.form.as_ref().ok_or("No place form open.")?.action()?;
                self.draft.stage(&self.draft.guard(), catalog, action)?;
                self.form = None;
            }
            ComposerEvent::ReviewRemove { visit_id } => {
                if self.is_dirty() {
                    return Err("Confirm or cancel the current place draft first.".into());
                }
                self.draft
                    .stage(&self.draft.guard(), catalog, Action::Remove { visit_id })?;
            }
            ComposerEvent::ReviewReorder { visit_id, index } => {
                if self.is_dirty() {
                    return Err("Confirm or cancel the current place draft first.".into());
                }
                self.draft.stage(
                    &self.draft.guard(),
                    catalog,
                    Action::Reorder { visit_id, index },
                )?;
            }
            ComposerEvent::Cancel => return Err("Use guarded local cancellation.".into()),
            ComposerEvent::Confirm => {
                if self.form.is_some() {
                    return Err("Review the form before confirming.".into());
                }
                // A proven rejection permits an explicit retry with a new
                // attempt guard, even when immutable wire params match.
                let candidate = self.draft.candidate(&self.draft.guard(), catalog)?;
                let submitted = self.draft.rotate_submission(candidate)?;
                self.in_flight = Some(submitted.guard().clone());
                self.bump()?;
                return Ok(Some(submitted));
            }
            ComposerEvent::VisitPage(page) => {
                if self.is_dirty() || page >= page_count(self.accepted().visits.len()) {
                    return Err("Visit page unavailable.".into());
                }
                self.visit_page = page;
            }
            ComposerEvent::BeatPage(page) => {
                if self.is_dirty() || page >= page_count(self.accepted().beats.len()) {
                    return Err("Beat page unavailable.".into());
                }
                self.beat_page = page;
            }
        }
        self.bump()?;
        Ok(None)
    }
    pub(crate) fn accept(
        &mut self,
        catalog: &Catalog,
        submission: &Submission,
        accepted: Accepted,
    ) -> Result<(), String> {
        if self.form.is_some() || self.in_flight.as_ref() != Some(submission.guard()) {
            return Err("Session place acknowledgement does not match outstanding draft.".into());
        }
        self.generation
            .checked_add(1)
            .ok_or("Session places generation exhausted.")?;
        self.draft
            .accept(submission.guard(), catalog, submission, accepted)?;
        self.in_flight = None;
        self.visit_page = self
            .visit_page
            .min(page_count(self.accepted().visits.len()) - 1);
        self.beat_page = self
            .beat_page
            .min(page_count(self.accepted().beats.len()) - 1);
        self.error = None;
        self.bump()
    }
    /// Only for an operation known not to have been admitted or a structured
    /// host rejection. Uncertain acknowledgements must keep this draft locked
    /// until explicit authoritative reconciliation, never automatic retry.
    pub(crate) fn rejected(
        &mut self,
        submission: &Submission,
        error: String,
    ) -> Result<(), String> {
        if self.in_flight.as_ref() != Some(submission.guard()) {
            return Err("Stale rejected session place edit.".into());
        }
        self.generation
            .checked_add(1)
            .ok_or("Session places generation exhausted.")?;
        self.in_flight = None;
        self.error = Some(error);
        self.bump()
    }
    pub(crate) fn rebase_clean(&mut self, accepted: Accepted) -> Result<(), String> {
        let old = self.accepted().scope();
        let new = accepted.scope();
        if self.is_dirty()
            || new.campaign_id != old.campaign_id
            || new.session_id != old.session_id
            || new.revision < old.revision
            || new.epoch <= old.epoch
        {
            return Err("Cannot replace a dirty or stale session places editor.".into());
        }
        self.generation
            .checked_add(1)
            .ok_or("Session places generation exhausted.")?;
        self.draft = Draft::new(accepted);
        self.visit_page = self
            .visit_page
            .min(page_count(self.accepted().visits.len()) - 1);
        self.beat_page = self
            .beat_page
            .min(page_count(self.accepted().beats.len()) - 1);
        self.error = None;
        self.bump()
    }
}
fn page_count(size: usize) -> usize {
    size.div_ceil(PAGE).max(1)
}
fn tinted(s: &str) -> rune::Color {
    hex(s).expect("static color")
}
fn muted(label: impl Into<String>) -> El {
    text(label.into())
        .font(type_::BODY)
        .color(tinted("#a7b6be"))
        .wrap()
}
fn title(label: impl Into<String>) -> El {
    text(label.into())
        .font(type_::LABEL)
        .color(tinted("#eee7da"))
        .wrap()
}
fn place_identity(place: &Place) -> String {
    match place {
        Place::Location { location_id } => format!("Location [{}]", bounded_label(location_id)),
        Place::Pin { map_id, pin_id } => format!(
            "Map [{}] / Pin [{}]",
            bounded_label(map_id),
            bounded_label(pin_id)
        ),
    }
}
fn choice_label(c: &Choice) -> String {
    let id = place_identity(&c.place);
    match (&c.map_name, &c.pin_label) {
        (Some(map), Some(pin)) => format!("{map} / {pin} → {} · {id}", c.location_name),
        _ => format!("{} · {id}", c.location_name),
    }
}
fn resolution_label(p: &PlaceResolution) -> String {
    let id = place_identity(&p.place);
    let location = p
        .location_name
        .as_deref()
        .map(bounded_label)
        .unwrap_or_else(|| "missing location".into());
    match &p.place {
        Place::Location { .. } => format!(
            "{location} · {id} · {}",
            if p.available { "exists" } else { "unavailable" }
        ),
        Place::Pin { .. } => format!(
            "{} / {} → {location} · {id} · {}",
            p.map_name
                .as_deref()
                .map(bounded_label)
                .unwrap_or_else(|| "missing map".into()),
            p.pin_label
                .as_deref()
                .map(bounded_label)
                .unwrap_or_else(|| "missing pin".into()),
            if p.available { "exists" } else { "unavailable" }
        ),
    }
}
pub(crate) fn action_label(a: &Action) -> String {
    match a {
        Action::Record { place, .. } => {
            format!("Record one historical visit at {}", place_identity(place))
        }
        Action::Update {
            visit_id,
            place,
            note,
        } => format!(
            "Edit visit [{}]: {}{}",
            bounded_label(visit_id),
            place
                .as_ref()
                .map(place_identity)
                .unwrap_or_else(|| "retain recorded place/provenance".into()),
            if note.is_some() {
                "; update literal note"
            } else {
                "; retain note"
            }
        ),
        Action::Remove { visit_id } => format!(
            "Remove historical visit [{}] (not a location, map or pin)",
            bounded_label(visit_id)
        ),
        Action::Reorder { visit_id, index } => format!(
            "Move historical visit [{}] to position {}",
            bounded_label(visit_id),
            index + 1
        ),
        Action::BeatPlace { beat_id, place } => format!(
            "{} for beat [{}]",
            place
                .as_ref()
                .map(place_identity)
                .unwrap_or_else(|| "Clear planned place".into()),
            bounded_label(beat_id)
        ),
    }
}
#[derive(Clone, Copy)]
pub(crate) struct ViewAdmission {
    pub actions_blocked: bool,
    pub input_blocked: bool,
}

/// Accepted historical records and explicit review/confirm form. The adapter
/// supplies a guarded GM-only callback; no automatic RPC, save, or movement.
pub(crate) struct ViewActions<S> {
    pub event: fn(&mut S, &ComposerGuard, &Arc<Catalog>, ComposerEvent),
    pub input: for<'a> fn(&'a mut S, &ComposerGuard, FormInput) -> &'a mut TextEdit,
}
pub(crate) fn composer_view<S: 'static>(
    composer: &Composer,
    catalog: &Arc<Catalog>,
    kit: &Kit,
    prefix: &str,
    admission: ViewAdmission,
    actions: ViewActions<S>,
) -> El {
    let guard = composer.guard();
    let current = catalog.matches(guard.scope());
    let allowed = current && !admission.actions_blocked && !composer.in_flight();
    let button = |suffix: &str, label: &str, primary: bool, enabled: bool, event: ComposerEvent| {
        let g = guard.clone();
        let c = Arc::clone(catalog);
        Button::new(label)
            .variant(if primary {
                ButtonVariant::Contrast
            } else {
                ButtonVariant::Ghost
            })
            .disabled(
                !enabled
                    || if event == ComposerEvent::Cancel {
                        admission.actions_blocked || composer.in_flight()
                    } else {
                        !allowed
                    },
            )
            .on_press(move |s: &mut S| {
                (actions.event)(s, &g, &c, event.clone());
            })
            .build(kit)
            .key(format!("{prefix}-{suffix}"))
    };
    let mut panel=col().key(format!("{prefix}-panel")).w_full().min_w(0.).gap(8.).padding(8.)
        .border(1.,tinted("#52686e")).radius(5.)
        .child(title("Session places · GM only"))
        .child(muted("Plans refer to current exact placements. Recorded visits retain historical location and provenance. These controls never move the party, reveal knowledge, or publish."));
    if !current {
        panel=panel.child(muted("Active place choices unavailable at this revision; historical records remain read-only."));
    }
    if let Some(error) = composer.error() {
        panel = panel.child(muted(error).key(format!("{prefix}-error")));
    }
    if let Some(action) = composer.pending() {
        let mut review = col()
            .key(format!("{prefix}-review-panel"))
            .w_full()
            .gap(6.)
            .child(title("Review explicit edit"))
            .child(muted(action_label(action)));
        if composer.in_flight() {
            review = review.child(muted(
                "Submitted; waiting for authoritative acknowledgement.",
            ));
        }
        if let Action::Record { note, .. }
        | Action::Update {
            note: Some(note), ..
        } = action
        {
            review = review.child(
                text(note)
                    .selectable(true)
                    .wrap()
                    .key(format!("{prefix}-review-note")),
            );
        }
        panel = panel.child(
            review.child(
                row()
                    .gap(6.)
                    .child(button(
                        "confirm",
                        "Confirm one edit",
                        true,
                        true,
                        ComposerEvent::Confirm,
                    ))
                    .child(button(
                        "cancel",
                        "Cancel draft",
                        false,
                        true,
                        ComposerEvent::Cancel,
                    )),
            ),
        );
    } else if let Some(form) = &composer.form {
        let label = match form.kind {
            FormKind::NewVisit => "Record a visit",
            FormKind::EditVisit { .. } => "Edit historical visit",
            FormKind::Beat { .. } => "Plan beat place",
        };
        let mut view = col()
            .key(format!("{prefix}-form"))
            .w_full()
            .min_w(0.)
            .gap(6.)
            .child(title(label))
            .child(muted(match &form.selection {
                Selection::Unchanged if matches!(form.kind, FormKind::EditVisit { .. }) => {
                    "Recorded place and exact source preserved (default).".into()
                }
                Selection::Unchanged => "No explicit place chosen.".into(),
                Selection::Set(place) => format!("Draft: {}", place_identity(place)),
                Selection::Clear => "Draft: clear planned place.".into(),
            }));
        if matches!(form.kind, FormKind::EditVisit { .. }) {
            view = view.child(button(
                "keep-historical",
                "Keep recorded location and source",
                false,
                true,
                ComposerEvent::KeepHistoricalPlace,
            ));
        }
        if matches!(form.kind, FormKind::Beat { .. }) {
            view = view.child(button(
                "clear-beat",
                "Clear planned place",
                false,
                true,
                ComposerEvent::ClearBeat,
            ));
        }
        if form.note_editable() && current {
            let g = guard.clone();
            view = view
                .child(title("Literal private note"))
                .child(
                    text_input(&form.note, type_::BODY)
                        .key(format!("{prefix}-note"))
                        .label("Private visit note")
                        .w_full()
                        .min_h(64.)
                        .padding(7.)
                        .radius(4.)
                        .fill(tinted("#263239"))
                        .border(1., tinted("#52686e"))
                        .color(tinted("#eee7da"))
                        .max_len(MAX_NOTE_BYTES)
                        .return_inserts_newline(true)
                        .disabled(admission.input_blocked)
                        .on_edit(move |s: &mut S| (actions.input)(s, &g, FormInput::Note)),
                )
                .child(muted(format!(
                    "{} / {} UTF-8 bytes",
                    form.note.text.len(),
                    MAX_NOTE_BYTES
                )));
        }

        if form.note_editable() && !current {
            view = view
                .child(title("Retained private visit note (copy or discard)"))
                .child(
                    text(&form.note.text)
                        .selectable(true)
                        .wrap()
                        .key(format!("{prefix}-retained-note")),
                );
            if let Some((composition, _)) = form.note.preedit() {
                view = view.child(muted("Uncommitted composition")).child(
                    text(composition)
                        .selectable(true)
                        .wrap()
                        .key(format!("{prefix}-retained-composition")),
                );
            }
        }
        if current {
            let g = guard.clone();
            view = view.child(
                text_input(&form.search, type_::BODY)
                    .key(format!("{prefix}-search"))
                    .label("Find active place")
                    .single_line()
                    .w_full()
                    .padding(7.)
                    .radius(4.)
                    .fill(tinted("#263239"))
                    .border(1., tinted("#52686e"))
                    .color(tinted("#eee7da"))
                    .max_len(MAX_SEARCH_CHARS)
                    .disabled(admission.input_blocked)
                    .on_edit(move |s: &mut S| (actions.input)(s, &g, FormInput::Search)),
            );
            let query = form.search.text.to_lowercase();
            let mut choices = catalog.choices().iter().enumerate().filter(|(_, c)| {
                let id_match = match &c.place {
                    Place::Location { location_id } => location_id.to_lowercase().contains(&query),
                    Place::Pin { map_id, pin_id } => {
                        map_id.to_lowercase().contains(&query)
                            || pin_id.to_lowercase().contains(&query)
                    }
                };
                id_match || choice_label(c).to_lowercase().contains(&query)
            });
            for (index, choice) in choices.by_ref().take(MAX_VISIBLE_PLACES) {
                view = view.child(button(
                    &format!("choice-{index}"),
                    &choice_label(choice),
                    form.selection == Selection::Set(choice.place.clone()),
                    true,
                    ComposerEvent::Choose(choice.place.clone()),
                ));
            }
            if choices.next().is_some() {
                view = view.child(muted(
                    "More active places match; narrow search by map, pin or location.",
                ));
            }
        }
        let enabled = form.action().is_ok();
        if !enabled && form.note.text.len() > MAX_NOTE_BYTES {
            view = view.child(muted("The note exceeds the UTF-8 byte limit."));
        }
        panel = panel.child(
            view.child(
                row()
                    .gap(6.)
                    .child(button(
                        "review",
                        "Review one edit",
                        true,
                        enabled,
                        ComposerEvent::Review,
                    ))
                    .child(button(
                        "cancel",
                        "Cancel draft",
                        false,
                        true,
                        ComposerEvent::Cancel,
                    )),
            ),
        );
    } else {
        panel = panel.child(button(
            "new-visit",
            "Record visit…",
            true,
            true,
            ComposerEvent::Begin(FormKind::NewVisit),
        ));
    }
    let clean = !composer.is_dirty();
    let accepted = composer.accepted();
    panel = panel.child(title(format!(
        "Planned beat places ({})",
        accepted.beats().len()
    )));
    for (i, b) in accepted
        .beats()
        .iter()
        .enumerate()
        .skip(composer.beat_page * PAGE)
        .take(PAGE)
    {
        let resolution = accepted
            .inspection()
            .planned
            .iter()
            .find(|p| p.beat_id == b.id);
        let label = resolution
            .map(|r| resolution_label(&r.place))
            .unwrap_or_else(|| "No planned place".into());
        panel = panel.child(
            col()
                .key(format!("{prefix}-beat-row-{i}"))
                .gap(4.)
                .child(title(format!(
                    "{} · [{}] · {}",
                    bounded_label(&b.title),
                    bounded_label(&b.id),
                    b.status
                )))
                .child(muted(label))
                .child(button(
                    &format!("beat-{i}"),
                    "Set / clear planned place…",
                    false,
                    clean,
                    ComposerEvent::Begin(FormKind::Beat {
                        beat_id: b.id.clone(),
                    }),
                )),
        );
    }
    let beat_pages = page_count(accepted.beats().len());
    if beat_pages > 1 {
        panel = panel.child(
            row()
                .gap(6.)
                .child(button(
                    "beat-prev",
                    "Previous",
                    false,
                    clean && composer.beat_page > 0,
                    ComposerEvent::BeatPage(composer.beat_page.saturating_sub(1)),
                ))
                .child(muted(format!(
                    "Page {} of {beat_pages}",
                    composer.beat_page + 1
                )))
                .child(button(
                    "beat-next",
                    "Next",
                    false,
                    clean && composer.beat_page + 1 < beat_pages,
                    ComposerEvent::BeatPage(composer.beat_page + 1),
                )),
        );
    }
    panel = panel.child(title(format!(
        "Recorded historical visits ({})",
        accepted.visits().len()
    )));
    for (i, r) in accepted
        .inspection()
        .visits
        .iter()
        .enumerate()
        .skip(composer.visit_page * PAGE)
        .take(PAGE)
    {
        let v = &r.visit;
        let loc = r
            .location_name
            .as_deref()
            .map(bounded_label)
            .unwrap_or_else(|| "Unavailable recorded location".into());
        let mut card = col()
            .key(format!("{prefix}-visit-row-{i}"))
            .w_full()
            .gap(4.)
            .padding(6.)
            .border(1., tinted("#455960"))
            .radius(4.)
            .child(title(format!(
                "{}. {loc} · location [{}] · {}",
                i + 1,
                bounded_label(&v.location_id),
                if r.location_available {
                    "exists"
                } else {
                    "unavailable"
                }
            )))
            .child(muted(format!(
                "Historical visit ID [{}]",
                bounded_label(&v.id)
            )))
            .child(
                text(&v.note)
                    .selectable(true)
                    .wrap()
                    .key(format!("{prefix}-visit-note-{i}")),
            );
        if let Some(pin) = &r.pin {
            card = card
                .child(muted(format!(
                    "Current source: {}",
                    resolution_label(&pin.place)
                )))
                .child(muted(if pin.matches_recorded_location {
                    "Source still resolves to recorded location."
                } else {
                    "Source unavailable or relinked; historical location retained."
                }));
        } else {
            card = card.child(muted("Direct location visit (no pin provenance)."));
        }
        panel = panel.child(
            card.child(
                row()
                    .gap(5.)
                    .flex_wrap()
                    .child(button(
                        &format!("visit-{i}-edit"),
                        "Edit note / correct place…",
                        false,
                        clean,
                        ComposerEvent::Begin(FormKind::EditVisit {
                            visit_id: v.id.clone(),
                        }),
                    ))
                    .child(button(
                        &format!("visit-{i}-up"),
                        "Up",
                        false,
                        clean && i > 0,
                        ComposerEvent::ReviewReorder {
                            visit_id: v.id.clone(),
                            index: i.saturating_sub(1),
                        },
                    ))
                    .child(button(
                        &format!("visit-{i}-down"),
                        "Down",
                        false,
                        clean && i + 1 < accepted.visits().len(),
                        ComposerEvent::ReviewReorder {
                            visit_id: v.id.clone(),
                            index: i + 1,
                        },
                    ))
                    .child(button(
                        &format!("visit-{i}-remove"),
                        "Review removal…",
                        false,
                        clean,
                        ComposerEvent::ReviewRemove {
                            visit_id: v.id.clone(),
                        },
                    )),
            ),
        );
    }
    let visit_pages = page_count(accepted.visits().len());
    if visit_pages > 1 {
        panel = panel.child(
            row()
                .gap(6.)
                .child(button(
                    "visit-prev",
                    "Previous",
                    false,
                    clean && composer.visit_page > 0,
                    ComposerEvent::VisitPage(composer.visit_page.saturating_sub(1)),
                ))
                .child(muted(format!(
                    "Page {} of {visit_pages}",
                    composer.visit_page + 1
                )))
                .child(button(
                    "visit-next",
                    "Next",
                    false,
                    clean && composer.visit_page + 1 < visit_pages,
                    ComposerEvent::VisitPage(composer.visit_page + 1),
                )),
        );
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope() -> Scope {
        Scope {
            campaign_id: "campaign".into(),
            session_id: "session".into(),
            revision: 7,
            epoch: 1,
        }
    }
    fn location(id: &str) -> Place {
        Place::Location {
            location_id: id.into(),
        }
    }
    fn pin(map: &str, id: &str) -> Place {
        Place::Pin {
            map_id: map.into(),
            pin_id: id.into(),
        }
    }
    fn catalog() -> Catalog {
        Catalog::new(
            "campaign".into(),
            7,
            vec![
                LocationChoice {
                    id: "old".into(),
                    name: "Old quay".into(),
                },
                LocationChoice {
                    id: "current".into(),
                    name: "Current quay".into(),
                },
            ],
            vec![
                MapChoice {
                    id: "map-a".into(),
                    name: "Map A".into(),
                    pins: vec![
                        PinChoice {
                            id: " exact ".into(),
                            label: "Relinked pin".into(),
                            location_id: "current".into(),
                        },
                        PinChoice {
                            id: "inactive-location".into(),
                            label: "Cannot select".into(),
                            location_id: "archived".into(),
                        },
                    ],
                },
                MapChoice {
                    id: "map-b".into(),
                    name: "Map B".into(),
                    pins: vec![PinChoice {
                        id: " exact ".into(),
                        label: "Other pin".into(),
                        location_id: "old".into(),
                    }],
                },
            ],
        )
        .unwrap()
    }
    fn record() -> Value {
        json!({"id":"session","title":"Synthetic","number":1,"date":"","previous":false,
            "whereLeftOff":[],"prep":[{"type":"customWidget","children":[{"text":"PRIVATE_PREP"}]}],
            "happened":[{"type":"p","children":[{"text":"Private history","bold":true}]}],
            "summary":[],"links":[{"kind":"npc","targetId":"npc","label":"Private link"}],
            "beats":[
                {"id":"same","title":"Planned","status":"planned","notes":[{"type":"future","keep":true}],"place":{"kind":"pin","mapId":"missing","pinId":"missing"}},
                {"id":"other","title":"Second","status":"happened","notes":[],"place":null}],
            "visits":[
                {"id":"visit-one","locationId":"old","pin":{"mapId":"map-a","pinId":" exact "},"note":"Private historical source"},
                {"id":"visit-two","locationId":"missing","pin":null,"note":"Unavailable historical place"}],
            "opaque":{"preserve":[null,true,42]}})
    }
    fn inspection(raw: &Value, rev: u64) -> PlacesInspection {
        let mut planned = vec![];
        for b in raw["beats"].as_array().unwrap() {
            if b["place"].is_null() {
                continue;
            }
            let place: Place = serde_json::from_value(b["place"].clone()).unwrap();
            let c = catalog();
            let row = c.choice(&scope(), &place);
            let location_id = row.map(|r| r.location_id.clone()).or_else(|| match &place {
                Place::Location { location_id } => Some(location_id.clone()),
                _ => None,
            });
            planned.push(json!({"beatId":b["id"],"title":b["title"],"status":b["status"],"place":{
                "place":place,"available":row.is_some(),"locationId":location_id,"locationName":row.map(|r|&r.location_name),
                "mapName":row.and_then(|r|r.map_name.as_ref()),"pinLabel":row.and_then(|r|r.pin_label.as_ref())
            }}));
        }
        let mut visits = vec![];
        for v in raw["visits"].as_array().unwrap() {
            let pin_row = if v["pin"].is_null() {
                Value::Null
            } else {
                let place = pin(
                    v["pin"]["mapId"].as_str().unwrap(),
                    v["pin"]["pinId"].as_str().unwrap(),
                );
                let c = catalog();
                let row = c.choice(&scope(), &place);
                json!({"matchesRecordedLocation":row.is_some_and(|r|v["locationId"]==r.location_id),
                    "place":{"place":place,"available":row.is_some(),"locationId":row.map(|r|&r.location_id),
                    "locationName":row.map(|r|&r.location_name),"mapName":row.and_then(|r|r.map_name.as_ref()),
                    "pinLabel":row.and_then(|r|r.pin_label.as_ref())}})
            };
            let c = catalog();
            let loc = location(v["locationId"].as_str().unwrap());
            let row = c.choice(&scope(), &loc);
            visits.push(json!({"visit":v,"locationAvailable":row.is_some(),"locationName":row.map(|r|&r.location_name),"pin":pin_row}));
        }
        serde_json::from_value(
            json!({"revision":rev,"sessionId":"session","planned":planned,"visits":visits}),
        )
        .unwrap()
    }
    fn draft() -> Draft {
        let raw = record();
        Draft::new(Accepted::new(scope(), raw.clone(), inspection(&raw, 7)).unwrap())
    }
    fn submit(d: &mut Draft, a: Action) -> Submission {
        d.stage(&d.guard(), &catalog(), a).unwrap();
        d.candidate(&d.guard(), &catalog()).unwrap()
    }
    fn exact(s: &Submission) -> Value {
        match &s.expected {
            Expected::Exact(v) => v.clone(),
            _ => panic!("expected exact"),
        }
    }
    #[test]
    fn strict_inspection_exact_order_and_missing_historical_source() {
        let d = draft();
        assert_eq!(d.accepted().scope(), &scope());
        assert_eq!(d.accepted().raw(), &record());
        assert_eq!(
            d.accepted().beats()[0].place,
            Some(pin("missing", "missing"))
        );
        assert_eq!(d.accepted().visits()[0].location_id, "old");
        let r = &d.accepted().inspection().visits[0];
        assert!(!r.pin.as_ref().unwrap().matches_recorded_location);
        assert_eq!(
            r.pin.as_ref().unwrap().place.location_id.as_deref(),
            Some("current")
        );
        let mut bad = inspection(&record(), 7);
        bad.visits.swap(0, 1);
        assert!(Accepted::new(scope(), record(), bad).is_err());
        let mut bad = inspection(&record(), 7);
        bad.visits[0]
            .pin
            .as_mut()
            .unwrap()
            .matches_recorded_location = true;
        assert!(Accepted::new(scope(), record(), bad).is_err());
        let mut bad = inspection(&record(), 7);
        bad.planned[0].place.place = pin("map-a", " exact ");
        assert!(Accepted::new(scope(), record(), bad).is_err());
        let mut bad = inspection(&record(), 7);
        bad.revision -= 1;
        assert!(Accepted::new(scope(), record(), bad).is_err());
        assert!(
            serde_json::from_value::<Place>(
                json!({"kind":"location","locationId":"old","extra":1})
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<Visit>(json!({"id":"a","locationId":"b","note":""})).is_err()
        );
    }
    #[test]
    fn catalog_exact_composite_active_location_and_whitespace() {
        let c = catalog();
        assert_eq!(c.choices().len(), 4);
        let bounded = bounded_label(&"é".repeat(300));
        assert!(bounded.len() <= 512 && bounded.ends_with('…'));
        assert_eq!(
            c.choice(&scope(), &pin("map-a", " exact "))
                .unwrap()
                .location_id,
            "current"
        );
        assert_eq!(
            c.choice(&scope(), &pin("map-b", " exact "))
                .unwrap()
                .location_id,
            "old"
        );
        assert!(c.choice(&scope(), &pin("map-a", "exact")).is_none());
        assert!(
            c.choice(&scope(), &pin("map-a", "inactive-location"))
                .is_none()
        );
        assert!(c.choice(&scope(), &location("archived")).is_none());
        let mut stale = scope();
        stale.revision += 1;
        assert!(!c.matches(&stale));
        stale = scope();
        stale.campaign_id = "another".into();
        assert!(!c.matches(&stale));
        let duplicated = MapChoice {
            id: "m".into(),
            name: "map".into(),
            pins: vec![],
        };
        assert!(Catalog::new("c".into(), 7, vec![], vec![duplicated.clone(), duplicated]).is_err());
    }
    #[test]
    fn note_only_historical_visit_preserves_recorded_location_and_pin() {
        let mut d = draft();
        let s = submit(
            &mut d,
            Action::Update {
                visit_id: "visit-one".into(),
                place: None,
                note: Some("  unchanged spaces \n literal ".into()),
            },
        );
        assert_eq!(s.method(), "session.visit.update");
        assert_eq!(s.scope(), &scope());
        assert_eq!(s.original(), &record());
        assert_eq!(
            s.params(),
            json!({"sessionId":"session","expectedRevision":7,"visitId":"visit-one","note":"  unchanged spaces \n literal "})
        );
        let mut expected = record();
        expected["visits"][0]["note"] = json!("  unchanged spaces \n literal ");
        assert_eq!(exact(&s), expected);
        assert_eq!(s.expected_revision(), 8);
        assert!(s.matches_ack("campaign", 8, &expected));
        expected["visits"][0]["locationId"] = json!("current");
        assert!(!s.matches_ack("campaign", 8, &expected));
        assert!(d.is_dirty());
        assert_eq!(d.action(), Some(&s.action));
        d.discard(&d.guard()).unwrap();
        assert!(!d.is_dirty());
        let same = submit(
            &mut d,
            Action::Update {
                visit_id: "visit-one".into(),
                place: None,
                note: Some("Private historical source".into()),
            },
        );
        assert_eq!(same.expected_revision(), 7);
        assert!(same.matches_ack("campaign", 7, &record()));
    }
    #[test]
    fn explicit_historical_correction_and_beat_change_are_independent() {
        let mut d = draft();
        let correction = submit(
            &mut d,
            Action::Update {
                visit_id: "visit-one".into(),
                place: Some(pin("map-a", " exact ")),
                note: None,
            },
        );
        let mut expected = record();
        expected["visits"][0]["locationId"] = json!("current");
        assert_eq!(exact(&correction), expected);
        assert!(correction.matches_ack("campaign", 8, &expected));
        let direct = submit(
            &mut d,
            Action::Update {
                visit_id: "visit-two".into(),
                place: Some(location("old")),
                note: None,
            },
        );
        assert_eq!(
            exact(&direct)["visits"][1],
            json!({"id":"visit-two","locationId":"old","pin":null,"note":"Unavailable historical place"})
        );
        let plan = submit(
            &mut d,
            Action::BeatPlace {
                beat_id: "same".into(),
                place: Some(pin("map-b", " exact ")),
            },
        );
        assert_eq!(plan.method(), "session.beat.setPlace");
        assert_eq!(
            plan.params()["place"],
            json!({"kind":"pin","mapId":"map-b","pinId":" exact "})
        );
        expected = record();
        expected["beats"][0]["place"] = plan.params()["place"].clone();
        assert_eq!(exact(&plan), expected);
        let clear = submit(
            &mut d,
            Action::BeatPlace {
                beat_id: "same".into(),
                place: None,
            },
        );
        assert_eq!(clear.params()["place"], Value::Null);
        assert!(clear.params().get("place").is_some());
        expected = record();
        expected["beats"][0]["place"] = Value::Null;
        assert_eq!(exact(&clear), expected);
        assert!(
            d.stage(
                &d.guard(),
                &catalog(),
                Action::BeatPlace {
                    beat_id: "same".into(),
                    place: Some(pin("missing", "missing"))
                }
            )
            .is_err()
        );
        assert_eq!(d.candidate(&d.guard(), &catalog()).unwrap(), clear);
    }
    #[test]
    fn allocated_visit_ack_requires_exact_append_unique_id_and_full_record() {
        let mut d = draft();
        let s = submit(
            &mut d,
            Action::Record {
                place: pin("map-b", " exact "),
                note: "new visit".into(),
            },
        );
        assert_eq!(s.method(), "session.visit.record");
        let mut expected = record();
        expected["visits"].as_array_mut().unwrap().push(json!({"id":"new-visit","locationId":"old","pin":{"mapId":"map-b","pinId":" exact "},"note":"new visit"}));
        assert!(s.matches_ack("campaign", 8, &expected));
        assert!(!s.matches_ack("other", 8, &expected));
        assert!(!s.matches_ack("campaign", 7, &expected));
        let mut duplicate = expected.clone();
        duplicate["visits"][2]["id"] = json!("visit-one");
        assert!(!s.matches_ack("campaign", 8, &duplicate));
        let mut wrong = expected.clone();
        wrong["visits"][2]["pin"]["mapId"] = json!("map-a");
        assert!(!s.matches_ack("campaign", 8, &wrong));
        let mut wrong = expected.clone();
        wrong["prep"] = json!([]);
        assert!(!s.matches_ack("campaign", 8, &wrong));
        let mut wrong = expected.clone();
        wrong["visits"].as_array_mut().unwrap().swap(0, 2);
        assert!(!s.matches_ack("campaign", 8, &wrong));
        let mut next = scope();
        next.revision = 8;
        next.epoch += 1;
        let accepted =
            Accepted::new(next.clone(), expected.clone(), inspection(&expected, 8)).unwrap();
        let mut stale_next = next.clone();
        stale_next.epoch = 0;
        let stale = Accepted::new(stale_next, expected.clone(), inspection(&expected, 8)).unwrap();
        assert!(d.accept(s.guard(), &catalog(), &s, stale).is_err());
        d.accept(s.guard(), &catalog(), &s, accepted).unwrap();
        assert_eq!(d.accepted().scope(), &next);
        assert_eq!(d.accepted().raw(), &expected);
        assert!(!d.is_dirty());
        assert!(d.discard(s.guard()).is_err());
    }
    #[test]
    fn ordering_removal_bounds_and_late_actions_fail_closed() {
        let mut d = draft();
        let s = submit(
            &mut d,
            Action::Reorder {
                visit_id: "visit-two".into(),
                index: 0,
            },
        );
        assert_eq!(s.method(), "session.visit.reorder");
        let mut expected = record();
        expected["visits"].as_array_mut().unwrap().swap(0, 1);
        assert_eq!(exact(&s), expected);
        let mut next = scope();
        next.revision = 8;
        next.epoch += 1;
        let accepted = Accepted::new(next, expected.clone(), inspection(&expected, 8)).unwrap();
        let remove = submit(
            &mut d,
            Action::Remove {
                visit_id: "visit-one".into(),
            },
        );
        assert_eq!(remove.method(), "session.visit.remove");
        expected = record();
        expected["visits"].as_array_mut().unwrap().remove(0);
        assert_eq!(exact(&remove), expected);
        assert!(
            d.stage(
                s.guard(),
                &catalog(),
                Action::Remove {
                    visit_id: "visit-two".into()
                }
            )
            .is_err()
        );
        assert!(d.accept(s.guard(), &catalog(), &s, accepted).is_err());
        assert_eq!(d.candidate(&d.guard(), &catalog()).unwrap(), remove);
        let mut stale = scope();
        stale.epoch += 1;
        assert!(
            d.stage(
                &DraftGuard {
                    scope: stale,
                    generation: d.guard().generation
                },
                &catalog(),
                Action::Remove {
                    visit_id: "visit-two".into()
                }
            )
            .is_err()
        );
        assert!(
            d.stage(
                &d.guard(),
                &catalog(),
                Action::Reorder {
                    visit_id: "visit-one".into(),
                    index: 2
                }
            )
            .is_err()
        );
        assert!(
            d.stage(
                &d.guard(),
                &catalog(),
                Action::Record {
                    place: location("old"),
                    note: "é".repeat(2049)
                }
            )
            .is_err()
        );
        assert!(
            d.stage(
                &d.guard(),
                &catalog(),
                Action::Record {
                    place: location("old"),
                    note: "é".repeat(2048)
                }
            )
            .is_ok()
        );
    }
    #[test]
    fn real_host_exact_mutations_and_historical_relink() {
        use std::{
            io::{BufRead, BufReader, Write},
            process::{Child, ChildStdin, ChildStdout, Command, Stdio},
        };
        let Ok(host) = std::env::var("CAMPAIGN_HOST") else {
            return;
        };
        struct Host {
            child: Child,
            input: ChildStdin,
            output: BufReader<ChildStdout>,
            id: u64,
        }
        impl Drop for Host {
            fn drop(&mut self) {
                let _ = self.child.kill();
                let _ = self.child.wait();
            }
        }
        impl Host {
            fn call(&mut self, method: &str, params: Value) -> Value {
                self.id += 1;
                writeln!(
                    self.input,
                    "{}",
                    json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params})
                )
                .unwrap();
                self.input.flush().unwrap();
                let mut line = String::new();
                assert!(self.output.read_line(&mut line).unwrap() > 0);
                let row: Value = serde_json::from_str(&line).unwrap();
                assert_eq!(row["id"], self.id);
                row.get("result")
                    .unwrap_or_else(|| panic!("Host rejection for {method}: {row}"))
                    .clone()
            }
        }
        let mut child = Command::new(host)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut h = Host {
            child,
            input,
            output,
            id: 0,
        };
        let made = h.call(
            "campaign.new",
            json!({"name":"Synthetic session places","expectedRevision":0}),
        );
        let cid = made["campaign"]["id"].as_str().unwrap().to_owned();
        let mut rev = made["revision"].as_u64().unwrap();
        let mut locations = vec![];
        for name in ["Old quay", "Current quay"] {
            let r = h.call(
                "location.create",
                json!({"name":name,"expectedRevision":rev}),
            );
            rev = r["revision"].as_u64().unwrap();
            locations.push(LocationChoice {
                id: r["location"]["id"].as_str().unwrap().into(),
                name: name.into(),
            });
        }
        let mut maps = vec![];
        let mut raw_maps = vec![];
        for name in ["Map A", "Map B"] {
            let r=h.call("map.create",json!({"name":name,"kind":"Dungeon","image":{"type":"img","url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="},"width":4,"height":4,
                "pins":[{"id":"same pin","x":0.5,"y":0.5,"label":"Private pin","locationId":locations[0].id,"destinationMapId":null}],"party":{"x":0.25,"y":0.75},"expectedRevision":rev}));
            rev = r["revision"].as_u64().unwrap();
            let raw = r["map"].clone();
            maps.push(MapChoice {
                id: raw["id"].as_str().unwrap().into(),
                name: name.into(),
                pins: vec![PinChoice {
                    id: "same pin".into(),
                    label: "Private pin".into(),
                    location_id: locations[0].id.clone(),
                }],
            });
            raw_maps.push(raw);
        }
        let made=h.call("session.create",json!({"title":"Synthetic private session","happened":[{"type":"customWidget","children":[{"text":"PRIVATE_HISTORY"}]}],"beats":[{"id":"beat","title":"Planned route","status":"planned","notes":[{"type":"p","children":[{"text":"Private beat"}]}]}],"expectedRevision":rev}));
        rev = made["revision"].as_u64().unwrap();
        let mut raw = made["session"].clone();
        let sid = raw["id"].as_str().unwrap().to_owned();
        let mut epoch = 0;
        fn apply(
            h: &mut Host,
            ids: (&str, &str),
            rev: &mut u64,
            epoch: &mut u64,
            raw: &mut Value,
            choices: (&[LocationChoice], &[MapChoice]),
            action: Action,
        ) {
            let (cid, sid) = ids;
            let scope = Scope {
                campaign_id: cid.into(),
                session_id: sid.into(),
                revision: *rev,
                epoch: *epoch,
            };
            let catalog =
                Catalog::new(cid.into(), *rev, choices.0.to_vec(), choices.1.to_vec()).unwrap();
            let before = h.call("campaign.inspect", json!({}));
            let inspection =
                serde_json::from_value(h.call("session.places", json!({"sessionId":sid}))).unwrap();
            let accepted = Accepted::new(scope.clone(), raw.clone(), inspection).unwrap();
            let mut d = Draft::new(accepted);
            d.stage(&d.guard(), &catalog, action).unwrap();
            let sub = d.candidate(&d.guard(), &catalog).unwrap();
            let ack = h.call(sub.method(), sub.params());
            let seen = ack["revision"].as_u64().unwrap();
            assert!(
                sub.matches_ack(cid, seen, &ack["session"]),
                "Unexpected actual ack {ack}"
            );
            *rev = seen;
            *epoch += 1;
            *raw = ack["session"].clone();
            let next = Scope {
                campaign_id: cid.into(),
                session_id: sid.into(),
                revision: *rev,
                epoch: *epoch,
            };
            let inspection =
                serde_json::from_value(h.call("session.places", json!({"sessionId":sid}))).unwrap();
            d.accept(
                sub.guard(),
                &catalog,
                &sub,
                Accepted::new(next, raw.clone(), inspection).unwrap(),
            )
            .unwrap();
            let after = h.call("campaign.inspect", json!({}));
            let mut actual = after["campaign"].clone();
            actual["sessions"] = before["campaign"]["sessions"].clone();
            actual["updatedAt"] = before["campaign"]["updatedAt"].clone();
            assert_eq!(
                actual, before["campaign"],
                "Session place action must not move party, reveal knowledge or edit other records"
            );
            assert_eq!(h.call("presentation.live", json!({})), Value::Null);
        }
        let a = pin(&maps[0].id, "same pin");
        let b = pin(&maps[1].id, "same pin");
        apply(
            &mut h,
            (&cid, &sid),
            &mut rev,
            &mut epoch,
            &mut raw,
            (&locations, &maps),
            Action::BeatPlace {
                beat_id: "beat".into(),
                place: Some(a.clone()),
            },
        );
        apply(
            &mut h,
            (&cid, &sid),
            &mut rev,
            &mut epoch,
            &mut raw,
            (&locations, &maps),
            Action::Record {
                place: a.clone(),
                note: "Historical record".into(),
            },
        );
        let first = raw["visits"][0]["id"].as_str().unwrap().to_owned();
        apply(
            &mut h,
            (&cid, &sid),
            &mut rev,
            &mut epoch,
            &mut raw,
            (&locations, &maps),
            Action::Record {
                place: b.clone(),
                note: "Other exact map".into(),
            },
        );
        let second = raw["visits"][1]["id"].as_str().unwrap().to_owned();
        // Host-side explicit map relink creates meaningful historical drift.
        raw_maps[0]["pins"][0]["locationId"] = json!(locations[1].id);
        let changed = h.call(
            "map.update",
            json!({"map":raw_maps[0],"expectedRevision":rev}),
        );
        rev = changed["revision"].as_u64().unwrap();
        maps[0].pins[0].location_id = locations[1].id.clone();
        apply(
            &mut h,
            (&cid, &sid),
            &mut rev,
            &mut epoch,
            &mut raw,
            (&locations, &maps),
            Action::Update {
                visit_id: first.clone(),
                place: None,
                note: Some("Literal note correction ".into()),
            },
        );
        assert_eq!(raw["visits"][0]["locationId"], locations[0].id);
        apply(
            &mut h,
            (&cid, &sid),
            &mut rev,
            &mut epoch,
            &mut raw,
            (&locations, &maps),
            Action::Update {
                visit_id: first.clone(),
                place: Some(a),
                note: None,
            },
        );
        assert_eq!(raw["visits"][0]["locationId"], locations[1].id);
        apply(
            &mut h,
            (&cid, &sid),
            &mut rev,
            &mut epoch,
            &mut raw,
            (&locations, &maps),
            Action::Reorder {
                visit_id: second.clone(),
                index: 0,
            },
        );
        assert_eq!(raw["visits"][0]["id"], second);
        apply(
            &mut h,
            (&cid, &sid),
            &mut rev,
            &mut epoch,
            &mut raw,
            (&locations, &maps),
            Action::Remove { visit_id: first },
        );
        apply(
            &mut h,
            (&cid, &sid),
            &mut rev,
            &mut epoch,
            &mut raw,
            (&locations, &maps),
            Action::BeatPlace {
                beat_id: "beat".into(),
                place: None,
            },
        );
        assert_eq!(raw["beats"][0]["place"], Value::Null);
        assert_eq!(raw["visits"].as_array().unwrap().len(), 1);
        assert_eq!(raw["happened"][0]["children"][0]["text"], "PRIVATE_HISTORY");
        assert_eq!(
            h.call("session.get", json!({"sessionId":sid}))["session"],
            raw
        );
    }
    fn composer() -> Composer {
        let raw = record();
        Composer::new(Accepted::new(scope(), raw.clone(), inspection(&raw, 7)).unwrap())
    }
    fn event(c: &mut Composer, e: ComposerEvent) -> Option<Submission> {
        c.event(&c.guard(), &catalog(), e).unwrap()
    }
    #[test]
    fn composer_guards_local_forms_review_and_single_confirm() {
        let mut c = composer();
        let stale = c.guard();
        assert!(
            event(
                &mut c,
                ComposerEvent::Begin(FormKind::EditVisit {
                    visit_id: "visit-one".into()
                })
            )
            .is_none()
        );
        assert!(c.is_dirty());
        assert_eq!(c.retained_note(), Some("Private historical source"));
        assert!(
            c.event(&stale, &catalog(), ComposerEvent::ClearBeat)
                .is_err()
        );
        c.input(&stale, FormInput::Note).text = "stale".into();
        assert_eq!(c.retained_note(), Some("Private historical source"));
        let g = c.guard();
        c.input(&g, FormInput::Note).text = "é".repeat(2049);
        assert!(c.event(&g, &catalog(), ComposerEvent::Review).is_err());
        assert_eq!(c.retained_note().unwrap().len(), 4098);
        c.input(&g, FormInput::Note).text = "  private corrected note ".into();
        assert!(event(&mut c, ComposerEvent::Review).is_none());
        assert!(matches!(
            c.pending(),
            Some(Action::Update { place: None, .. })
        ));
        let reviewed = c.guard();
        let submission = event(&mut c, ComposerEvent::Confirm).unwrap();
        assert!(c.in_flight());
        assert!(c.is_dirty());
        assert!(
            c.event(&reviewed, &catalog(), ComposerEvent::Confirm)
                .is_err()
        );
        assert!(
            c.event(&c.guard(), &catalog(), ComposerEvent::Confirm)
                .is_err()
        );
        assert!(
            c.event(&c.guard(), &catalog(), ComposerEvent::Cancel)
                .is_err()
        );
        assert_eq!(submission.params()["note"], "  private corrected note ");
        assert!(submission.params().get("place").is_none());
        c.rejected(&submission, "Synthetic unchanged rejection".into())
            .unwrap();
        assert!(!c.in_flight() && c.is_dirty());
        assert_eq!(c.error(), Some("Synthetic unchanged rejection"));
        let retried = event(&mut c, ComposerEvent::Confirm).unwrap();
        assert_ne!(retried.guard(), submission.guard());
        assert_eq!(retried.params(), submission.params());
        assert!(c.rejected(&submission, "Old completion".into()).is_err());
        let expected = exact(&retried);
        let mut next = scope();
        next.revision = 8;
        next.epoch = 2;
        let accepted =
            Accepted::new(next.clone(), expected.clone(), inspection(&expected, 8)).unwrap();
        c.accept(&catalog(), &retried, accepted).unwrap();
        assert!(!c.in_flight() && !c.is_dirty());
        assert_eq!(c.accepted().raw(), &expected);
        let stale = Accepted::new(scope(), record(), inspection(&record(), 7)).unwrap();
        assert!(c.rebase_clean(stale).is_err());
        let mut c = composer();
        event(&mut c, ComposerEvent::Begin(FormKind::NewVisit));
        let stale_catalog = Catalog::new("other".into(), 7, vec![], vec![]).unwrap();
        c.event(&c.guard(), &stale_catalog, ComposerEvent::Cancel)
            .unwrap();
        assert!(!c.is_dirty());
    }

    #[test]
    fn existing_visit_note_recovery_is_one_local_literal_and_never_submits() {
        let mut c = composer();
        let raw = c.accepted().raw().clone();
        assert!(c.restore_existing_visit_note(
            &c.guard(),
            "visit-one",
            "Private historical source",
            "Recovered private note",
        ));
        assert_eq!(c.accepted().raw(), &raw);
        assert!(c.pending().is_none() && !c.in_flight());
        assert_eq!(
            c.single_dirty_existing_visit_note(),
            Some(DirtyExistingVisitNote {
                visit_id: "visit-one".into(),
                baseline: "Private historical source".into(),
                text: "Recovered private note".into(),
            })
        );
        assert!(!c.restore_existing_visit_note(
            &c.guard(),
            "visit-one",
            "stale baseline",
            "Other text",
        ));
    }

    #[test]
    fn existing_visit_note_recovery_rejects_new_mixed_and_composing_forms() {
        let mut c = composer();
        event(&mut c, ComposerEvent::Begin(FormKind::NewVisit));
        c.input(&c.guard(), FormInput::Note).text = "new visit".into();
        assert!(c.single_dirty_existing_visit_note().is_none());

        let mut c = composer();
        event(
            &mut c,
            ComposerEvent::Begin(FormKind::EditVisit {
                visit_id: "visit-one".into(),
            }),
        );
        c.input(&c.guard(), FormInput::Note).text = "changed".into();
        c.input(&c.guard(), FormInput::Search).text = "quay".into();
        assert!(c.single_dirty_existing_visit_note().is_none());

        let mut c = composer();
        event(
            &mut c,
            ComposerEvent::Begin(FormKind::EditVisit {
                visit_id: "visit-one".into(),
            }),
        );
        c.input(&c.guard(), FormInput::Note).text = "changed".into();
        c.form.as_mut().unwrap().selection = Selection::Set(Place::Location {
            location_id: "another-place".into(),
        });
        assert!(c.single_dirty_existing_visit_note().is_none());

        let mut rt = rune::Runtime::new(
            RuneFixture {
                composer: composer(),
                catalog: Arc::new(catalog()),
                submitted: vec![],
                blocked: false,
            },
            rune_view,
            (1100., 1500.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "places-visit-0-edit");
        tap(&mut rt, "places-note");
        rt.paste(" changed ");
        settle(&mut rt);
        tap(&mut rt, "places-search");
        rt.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt);
        assert!(
            rt.state
                .composer
                .single_dirty_existing_visit_note()
                .is_none()
        );
        assert!(rt.state.submitted.is_empty());

        let mut rt_note = rune::Runtime::new(
            RuneFixture {
                composer: composer(),
                catalog: Arc::new(catalog()),
                submitted: vec![],
                blocked: false,
            },
            rune_view,
            (1100., 1500.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt_note);
        tap(&mut rt_note, "places-visit-0-edit");
        tap(&mut rt_note, "places-note");
        rt_note.paste(" changed ");
        settle(&mut rt_note);
        rt_note.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt_note);
        assert!(
            rt_note
                .state
                .composer
                .single_dirty_existing_visit_note()
                .is_none()
        );
    }

    struct RuneFixture {
        composer: Composer,
        catalog: Arc<Catalog>,
        submitted: Vec<Submission>,
        blocked: bool,
    }
    fn rune_view(s: &RuneFixture, _: &mut rune::Cx<RuneFixture>) -> El {
        composer_view(
            &s.composer,
            &s.catalog,
            &Kit::neutral(true),
            "places",
            ViewAdmission {
                actions_blocked: s.blocked,
                input_blocked: false,
            },
            ViewActions {
                event: |s: &mut RuneFixture, g, c, e| {
                    if !s.blocked
                        && let Ok(Some(sub)) = s.composer.event(g, c, e)
                    {
                        s.submitted.push(sub);
                    }
                },
                input: |s: &mut RuneFixture, g, f| s.composer.input(g, f),
            },
        )
    }
    fn settle(rt: &mut rune::Runtime<RuneFixture>) {
        for _ in 0..300 {
            if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                return;
            }
        }
        panic!("Session place composer did not settle");
    }
    fn tap(rt: &mut rune::Runtime<RuneFixture>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("Missing {key}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }
    #[test]
    fn actual_rune_visit_and_plan_selection_require_explicit_review_confirm() {
        let mut rt = rune::Runtime::new(
            RuneFixture {
                composer: composer(),
                catalog: Arc::new(catalog()),
                submitted: vec![],
                blocked: false,
            },
            rune_view,
            (1100., 1500.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "places-new-visit");
        assert!(rt.state.composer.is_dirty());
        tap(&mut rt, "places-note");
        rt.paste("  PRIVATE_NEW_VISIT <img> literal  ");
        settle(&mut rt);
        assert_eq!(
            rt.state.composer.retained_note(),
            Some("  PRIVATE_NEW_VISIT <img> literal  ")
        );
        tap(&mut rt, "places-choice-3");
        assert!(rt.state.submitted.is_empty());
        tap(&mut rt, "places-review");
        assert!(rt.state.submitted.is_empty());
        assert!(rt.state.composer.pending().is_some());
        tap(&mut rt, "places-confirm");
        assert_eq!(rt.state.submitted.len(), 1);
        let sub = rt.state.submitted[0].clone();
        assert_eq!(sub.method(), "session.visit.record");
        assert_eq!(
            sub.params()["place"],
            json!({"kind":"pin","mapId":"map-b","pinId":" exact "})
        );
        assert_eq!(sub.params()["note"], "  PRIVATE_NEW_VISIT <img> literal  ");
        tap(&mut rt, "places-confirm");
        assert_eq!(rt.state.submitted.len(), 1);
        rt.state
            .composer
            .rejected(&sub, "Synthetic rejection".into())
            .unwrap();
        rt.invalidate();
        settle(&mut rt);
        tap(&mut rt, "places-cancel");
        assert!(!rt.state.composer.is_dirty());
        tap(&mut rt, "places-beat-0");
        tap(&mut rt, "places-clear-beat");
        tap(&mut rt, "places-review");
        assert_eq!(rt.state.submitted.len(), 1);
        tap(&mut rt, "places-confirm");
        assert_eq!(rt.state.submitted.len(), 2);
        assert_eq!(rt.state.submitted[1].method(), "session.beat.setPlace");
        assert_eq!(rt.state.submitted[1].params()["place"], Value::Null);
    }
    #[test]
    fn actual_rune_note_only_ime_and_heartbeat_input_guard() {
        let mut rt = rune::Runtime::new(
            RuneFixture {
                composer: composer(),
                catalog: Arc::new(catalog()),
                submitted: vec![],
                blocked: false,
            },
            rune_view,
            (1100., 1500.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "places-visit-0-edit");
        tap(&mut rt, "places-note");
        rt.paste(" updated ");
        settle(&mut rt);
        let prior = rt.state.composer.retained_note().unwrap().to_owned();
        rt.state.blocked = true;
        rt.invalidate();
        settle(&mut rt);
        rt.paste("held heartbeat");
        settle(&mut rt);
        assert_ne!(rt.state.composer.retained_note(), Some(prior.as_str()));
        rt.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt);
        assert_eq!(rt.state.composer.retained_composition(), Some("追加"));
        let guard = rt.state.composer.guard();
        assert!(
            rt.state
                .composer
                .event(&guard, &catalog(), ComposerEvent::Review)
                .is_err()
        );
        assert!(rt.state.submitted.is_empty());
        rt.ime(rune::Ime::Commit("追加".into()));
        settle(&mut rt);
        let text = rt.state.composer.retained_note().unwrap().to_owned();
        rt.state.blocked = false;
        rt.invalidate();
        settle(&mut rt);
        tap(&mut rt, "places-review");
        tap(&mut rt, "places-confirm");
        assert_eq!(rt.state.submitted.len(), 1);
        let s = &rt.state.submitted[0];
        assert_eq!(s.method(), "session.visit.update");
        assert!(s.params().get("place").is_none());
        assert_eq!(s.params()["note"], text);
    }
    #[test]
    fn stale_catalog_view_shows_retained_form_not_other_campaign_choices() {
        let mut rt = rune::Runtime::new(
            RuneFixture {
                composer: composer(),
                catalog: Arc::new(catalog()),
                submitted: vec![],
                blocked: false,
            },
            rune_view,
            (1100., 1500.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "places-new-visit");
        tap(&mut rt, "places-note");
        rt.paste("Retained private note");
        settle(&mut rt);
        rt.state.catalog = Arc::new(
            Catalog::new(
                "other".into(),
                7,
                vec![LocationChoice {
                    id: "other-loc".into(),
                    name: "Other campaign secret".into(),
                }],
                vec![],
            )
            .unwrap(),
        );
        rt.invalidate();
        settle(&mut rt);
        assert!(rt.find("places-choice-0").is_none());
        assert!(rt.find("places-note").is_none());
        assert!(rt.find("places-retained-note").is_some());
        assert_eq!(
            rt.state.composer.retained_note(),
            Some("Retained private note")
        );
        tap(&mut rt, "places-cancel");
        assert!(!rt.state.composer.is_dirty());
        assert!(rt.state.submitted.is_empty());
    }
}
