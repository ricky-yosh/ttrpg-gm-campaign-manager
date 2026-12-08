//! Explicit, bounded GM read-only projections over existing session-owned
//! facts. No reciprocal links, title-based identity, publication or mutation.
use crate::{
    client::CampaignOverview,
    record_lifecycle_view::{LifecycleKind, RecordScope},
    session_places_view::{Place, PlaceResolution, Planned, VisitResolution, bounded_label},
    thread_origin_view::OriginRef,
    workspace::Id,
};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashSet, path::PathBuf};

const MAX_SESSIONS: usize = 512;
const MAX_ROWS: usize = 1024;
const MAX_ID_BYTES: usize = 1024;
const MAX_TEXT_BYTES: usize = 16 * 1024;
const MAX_TOTAL_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub owner: RecordScope,
    pub generation: u64,
    pub mode_generation: u64,
    pub path: Option<PathBuf>,
    pub mount: (Id, Id, Id),
    pub pane_epoch: u64,
    pub draft_generation: u64,
    pub browser_epoch: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PinScope {
    pub connected: Scope,
    pub camera: crate::camera_checkpoint::Scope,
    pub editor: crate::map_authoring::EditIdentity,
    pub pin_id: String,
    pub raw_pin: Value,
}
pub(crate) fn raw_pin<'a>(raw: &'a Value, id: &str) -> Option<&'a Value> {
    let mut pins = raw["pins"]
        .as_array()?
        .iter()
        .filter(|p| p["id"].as_str() == Some(id));
    let pin = pins.next()?;
    (pins.next().is_none() && pin["locationId"].as_str().is_some_and(valid_id)).then_some(pin)
}

pub(crate) fn supported(kind: LifecycleKind) -> bool {
    matches!(
        kind,
        LifecycleKind::Npc
            | LifecycleKind::Location
            | LifecycleKind::Faction
            | LifecycleKind::Thread
            | LifecycleKind::Item
    )
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Backlinks {
    revision: u64,
    kind: String,
    target_id: String,
    sessions: Vec<GenericSession>,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GenericSession {
    id: String,
    title: String,
    number: u32,
    date: String,
    previous: bool,
    label: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PlaceBacklinks {
    revision: u64,
    place: Place,
    sessions: Vec<PlaceSession>,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlaceSession {
    id: String,
    title: String,
    number: u32,
    date: String,
    previous: bool,
    planned: Vec<Planned>,
    visits: Vec<VisitResolution>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Header {
    pub id: String,
    pub title: String,
    number: u32,
    date: String,
    previous: bool,
}
impl Header {
    fn accepted(&self, campaign: &CampaignOverview) -> bool {
        valid_id(&self.id)
            && self.number > 0
            && self.title.len() <= MAX_TEXT_BYTES
            && self.date.len() <= MAX_TEXT_BYTES
            && campaign.sessions.iter().filter(|s| s.id == self.id).count() == 1
            && campaign.sessions.iter().any(|s| {
                s.id == self.id
                    && s.title == self.title
                    && s.number == Some(self.number)
                    && s.date.as_ref() == Some(&self.date)
                    && s.previous == Some(self.previous)
            })
    }
    fn from_campaign(campaign: &CampaignOverview, id: &str) -> Option<Self> {
        let s = campaign.sessions.iter().find(|s| s.id == id)?;
        Some(Self {
            id: s.id.clone(),
            title: s.title.clone(),
            number: s.number?,
            date: s.date.clone()?,
            previous: s.previous?,
        })
    }
    pub(crate) fn display(&self) -> String {
        format!(
            "Session {} · {} · {} · {}",
            self.number,
            bounded_label(&self.title),
            if self.date.is_empty() {
                "No date".into()
            } else {
                bounded_label(&self.date)
            },
            if self.previous {
                "Previous"
            } else {
                "Upcoming/current"
            }
        )
    }
}
impl From<&GenericSession> for Header {
    fn from(s: &GenericSession) -> Self {
        Self {
            id: s.id.clone(),
            title: s.title.clone(),
            number: s.number,
            date: s.date.clone(),
            previous: s.previous,
        }
    }
}
impl From<&PlaceSession> for Header {
    fn from(s: &PlaceSession) -> Self {
        Self {
            id: s.id.clone(),
            title: s.title.clone(),
            number: s.number,
            date: s.date.clone(),
            previous: s.previous,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Fact {
    Generic(String),
    Planned(Planned),
    Visit(VisitResolution),
    Origin(Option<String>, Option<String>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Active,
    Archived,
    Missing,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub header: Header,
    pub fact: Fact,
    pub status: Status,
}
impl Row {
    pub(crate) fn detail(&self) -> String {
        match &self.fact {
            Fact::Generic(label) => format!("Explicit session link · {}", bounded_label(label)),
            Fact::Planned(plan) => format!(
                "Planned beat · {} · {} · {}",
                bounded_label(&plan.title),
                plan.status,
                place_display(&plan.place)
            ),
            Fact::Visit(visit) => {
                let provenance = match &visit.pin {
                    None => "Direct recorded location".into(),
                    Some(pin) => format!(
                        "{} · {}",
                        place_display(&pin.place),
                        if pin.matches_recorded_location {
                            "still at recorded location"
                        } else {
                            "pin missing or now linked elsewhere; recorded location retained"
                        }
                    ),
                };
                format!(
                    "Recorded visit · Fixed location: {} · {provenance} · {}",
                    visit
                        .location_name
                        .as_deref()
                        .map(bounded_label)
                        .unwrap_or_else(|| "Unavailable".into()),
                    bounded_label(&visit.visit.note)
                )
            }
            Fact::Origin(beat, title) => match beat {
                None => "Thread origin · session".into(),
                Some(id) => format!(
                    "Thread origin · exact beat · {}",
                    title
                        .as_deref()
                        .map(bounded_label)
                        .unwrap_or_else(|| format!("Unavailable ({})", bounded_label(id)))
                ),
            },
        }
    }
    pub(crate) fn provenance(&self) -> String {
        match &self.fact {
            Fact::Generic(_) => format!("Session ID: {}", self.header.id),
            Fact::Planned(plan) => format!(
                "Session ID: {} · Beat ID: {}{}",
                self.header.id,
                plan.beat_id,
                place_ids(&plan.place.place)
            ),
            Fact::Visit(visit) => format!(
                "Session ID: {} · Visit ID: {} · Recorded location ID: {}{}",
                self.header.id,
                visit.visit.id,
                visit.visit.location_id,
                visit
                    .pin
                    .as_ref()
                    .map_or(String::new(), |p| place_ids(&p.place.place))
            ),
            Fact::Origin(beat, _) => format!(
                "Session ID: {}{}",
                self.header.id,
                beat.as_ref()
                    .map_or(String::new(), |id| format!(" · Beat ID: {id}"))
            ),
        }
    }
    pub(crate) fn verify_session(&self, value: &Value, owner: &RecordScope) -> bool {
        if self.status != Status::Active
            || value["id"].as_str() != Some(&self.header.id)
            || value["title"].as_str() != Some(&self.header.title)
            || value["number"].as_u64() != Some(u64::from(self.header.number))
            || value["date"].as_str() != Some(&self.header.date)
            || value["previous"].as_bool() != Some(self.header.previous)
        {
            return false;
        }
        let exact =
            |field: &str, identity: &dyn Fn(&Value) -> bool, matches: &dyn Fn(&Value) -> bool| {
                value[field].as_array().is_some_and(|rows| {
                    let mut found = rows.iter().filter(|v| identity(v));
                    found.next().is_some_and(matches) && found.next().is_none()
                })
            };
        match &self.fact {
            Fact::Generic(label) => exact(
                "links",
                &|v| {
                    v["kind"].as_str() == Some(owner.target.kind.wire())
                        && v["targetId"].as_str() == Some(&owner.target.id)
                },
                &|v| v["label"].as_str() == Some(label),
            ),
            Fact::Planned(p) => exact("beats", &|v| v["id"].as_str() == Some(&p.beat_id), &|v| {
                v["title"].as_str() == Some(&p.title)
                    && v["status"].as_str() == Some(&p.status)
                    && serde_json::from_value::<Place>(v["place"].clone())
                        .ok()
                        .as_ref()
                        == Some(&p.place.place)
            }),
            Fact::Visit(v) => exact(
                "visits",
                &|raw| raw["id"].as_str() == Some(&v.visit.id),
                &|raw| {
                    serde_json::from_value::<crate::session_places_view::Visit>(raw.clone())
                        .ok()
                        .as_ref()
                        == Some(&v.visit)
                },
            ),
            Fact::Origin(beat, title) => beat.as_ref().is_none_or(|id| {
                exact("beats", &|v| v["id"].as_str() == Some(id), &|v| {
                    v["title"].as_str() == title.as_deref()
                })
            }),
        }
    }
}
fn place_ids(place: &Place) -> String {
    match place {
        Place::Location { location_id } => format!(" · Location ID: {location_id}"),
        Place::Pin { map_id, pin_id } => format!(" · Map ID: {map_id} · Pin ID: {pin_id}"),
    }
}
fn place_display(p: &PlaceResolution) -> String {
    match &p.place {
        Place::Location { .. } => p
            .location_name
            .as_deref()
            .map(bounded_label)
            .unwrap_or_else(|| "Unavailable location".into()),
        Place::Pin { .. } => format!(
            "{} / {}",
            p.map_name
                .as_deref()
                .map(bounded_label)
                .unwrap_or_else(|| "Unavailable map".into()),
            p.pin_label
                .as_deref()
                .map(bounded_label)
                .unwrap_or_else(|| "Unavailable pin".into())
        ),
    }
}
fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= MAX_ID_BYTES
}
pub(crate) fn place_matches(p: &PlaceResolution, c: &CampaignOverview) -> bool {
    if !p.valid() {
        return false;
    }
    let location_name = |id: &str| {
        c.locations
            .iter()
            .find(|l| l.id == id)
            .map(|l| l.name.as_str())
    };
    if p.location_id
        .as_ref()
        .is_some_and(|id| c.locations.iter().filter(|l| l.id == *id).count() > 1)
    {
        return false;
    }
    match &p.place {
        Place::Location { location_id } => p.location_name.as_deref() == location_name(location_id),
        Place::Pin { map_id, pin_id } => {
            if c.maps.iter().filter(|m| m.id == *map_id).count() > 1 {
                return false;
            }
            let map = c.maps.iter().find(|m| m.id == *map_id);
            if map.is_some_and(|m| m.pins.iter().filter(|p| p.id == *pin_id).count() > 1) {
                return false;
            }
            let pin = map.and_then(|m| m.pins.iter().find(|pin| pin.id == *pin_id));
            p.map_name.as_deref() == map.map(|m| m.name.as_str())
                && p.pin_label.as_deref() == pin.map(|p| p.label.as_str())
                && p.location_id.as_deref() == pin.map(|p| p.location_id.as_str())
                && p.location_name.as_deref() == pin.and_then(|p| location_name(&p.location_id))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cache {
    pub scope: Scope,
    pub rows: Vec<Row>,
}
impl Cache {
    pub(crate) fn accept(
        scope: Scope,
        generic: Backlinks,
        places: Option<PlaceBacklinks>,
        origin: Option<&OriginRef>,
        campaign: &CampaignOverview,
    ) -> Result<Self, String> {
        Self::accept_inner(scope, generic, places, origin, campaign, None)
    }
    pub(crate) fn accept_pin(
        scope: Scope,
        pin_id: &str,
        places: PlaceBacklinks,
        campaign: &CampaignOverview,
    ) -> Result<Self, String> {
        let generic = Backlinks {
            revision: scope.owner.revision,
            kind: "map".into(),
            target_id: scope.owner.target.id.clone(),
            sessions: vec![],
        };
        Self::accept_inner(scope, generic, Some(places), None, campaign, Some(pin_id))
    }
    fn accept_inner(
        scope: Scope,
        generic: Backlinks,
        places: Option<PlaceBacklinks>,
        origin: Option<&OriginRef>,
        campaign: &CampaignOverview,
        pin_id: Option<&str>,
    ) -> Result<Self, String> {
        let invalid = || {
            "Connected sessions response is stale, malformed or exceeds the bounded private browser.".to_owned()
        };
        if !(supported(scope.owner.target.kind)
            || (scope.owner.target.kind == LifecycleKind::Map && pin_id.is_some_and(valid_id)))
            || generic.revision != scope.owner.revision
            || generic.kind != scope.owner.target.kind.wire()
            || generic.target_id != scope.owner.target.id
            || generic.sessions.len() > MAX_SESSIONS
            || campaign.id != scope.owner.campaign_id
            || (places.is_some()
                != (scope.owner.target.kind == LifecycleKind::Location || pin_id.is_some()))
            || (origin.is_some() && scope.owner.target.kind != LifecycleKind::Thread)
        {
            return Err(invalid());
        }
        let mut rows = Vec::new();
        let mut budget = 0usize;
        let mut insert = |row: Row| -> Result<(), String> {
            // Bound the exact retained display and provenance strings; do not
            // truncate IDs or silently omit any row from an accepted response.
            let bytes = row.header.id.len()
                + row.header.title.len()
                + row.header.date.len()
                + row.provenance().len()
                + match &row.fact {
                    Fact::Generic(label) => label.len(),
                    Fact::Planned(p) => {
                        p.title.len()
                            + p.status.len()
                            + p.place.map_name.as_ref().map_or(0, String::len)
                            + p.place.pin_label.as_ref().map_or(0, String::len)
                            + p.place.location_name.as_ref().map_or(0, String::len)
                    }
                    Fact::Visit(v) => {
                        v.visit.note.len()
                            + v.location_name.as_ref().map_or(0, String::len)
                            + v.pin.as_ref().map_or(0, |p| {
                                p.place.map_name.as_ref().map_or(0, String::len)
                                    + p.place.pin_label.as_ref().map_or(0, String::len)
                                    + p.place.location_name.as_ref().map_or(0, String::len)
                            })
                    }
                    Fact::Origin(_, title) => title.as_ref().map_or(0, String::len),
                };
            budget = budget.checked_add(bytes).ok_or_else(invalid)?;
            if rows.len() >= MAX_ROWS || budget > MAX_TOTAL_BYTES || bytes > MAX_TEXT_BYTES * 4 {
                return Err(invalid());
            }
            rows.push(row);
            Ok(())
        };
        let status = |id: &str| {
            if campaign.is_archived("session", id) {
                Status::Archived
            } else {
                Status::Active
            }
        };
        let mut seen = HashSet::new();
        for s in generic.sessions {
            let header = Header::from(&s);
            if !header.accepted(campaign)
                || !seen.insert(s.id.clone())
                || s.label.len() > MAX_TEXT_BYTES
            {
                return Err(invalid());
            }
            insert(Row {
                status: status(&s.id),
                header,
                fact: Fact::Generic(s.label),
            })?;
        }
        if let Some(p) = places {
            if p.revision != scope.owner.revision
                || p.place
                    != pin_id.map_or_else(
                        || Place::Location {
                            location_id: scope.owner.target.id.clone(),
                        },
                        |id| Place::Pin {
                            map_id: scope.owner.target.id.clone(),
                            pin_id: id.to_owned(),
                        },
                    )
                || p.sessions.len() > MAX_SESSIONS
            {
                return Err(invalid());
            }
            seen.clear();
            for s in p.sessions {
                let header = Header::from(&s);
                if !header.accepted(campaign)
                    || !seen.insert(s.id.clone())
                    || (s.planned.is_empty() && s.visits.is_empty())
                    || s.planned.len() + s.visits.len() > MAX_ROWS
                {
                    return Err(invalid());
                }
                let session = campaign.sessions.iter().find(|r| r.id == s.id).unwrap();
                let mut nested = HashSet::new();
                for plan in s.planned {
                    if !valid_id(&plan.beat_id)
                        || !nested.insert(plan.beat_id.clone())
                        || !matches!(plan.status.as_str(), "planned" | "happened" | "skipped")
                        || session
                            .beats
                            .iter()
                            .filter(|b| b.id == plan.beat_id)
                            .count()
                            != 1
                        || !session
                            .beats
                            .iter()
                            .any(|b| b.id == plan.beat_id && b.title == plan.title)
                        || if pin_id.is_some() {
                            plan.place.place != p.place
                        } else {
                            plan.place.location_id.as_ref() != Some(&scope.owner.target.id)
                        }
                        || !place_matches(&plan.place, campaign)
                    {
                        return Err(invalid());
                    }
                    insert(Row {
                        status: status(&s.id),
                        header: header.clone(),
                        fact: Fact::Planned(plan),
                    })?;
                }
                nested.clear();
                for visit in s.visits {
                    if !visit.valid()
                        || !nested.insert(visit.visit.id.clone())
                        || if let Some(id) = pin_id {
                            !visit.visit.pin.as_ref().is_some_and(|r| {
                                r.map_id == scope.owner.target.id && r.pin_id == id
                            })
                        } else {
                            visit.visit.location_id != scope.owner.target.id
                        }
                        || visit.location_name.as_deref()
                            != campaign
                                .locations
                                .iter()
                                .find(|l| l.id == visit.visit.location_id)
                                .map(|l| l.name.as_str())
                        || visit
                            .pin
                            .as_ref()
                            .is_some_and(|p| !place_matches(&p.place, campaign))
                    {
                        return Err(invalid());
                    }
                    insert(Row {
                        status: status(&s.id),
                        header: header.clone(),
                        fact: Fact::Visit(visit),
                    })?;
                }
            }
        }
        if let Some(origin) = origin {
            let (session_id, beat_id) = match origin {
                OriginRef::Session { session_id } => (session_id, None),
                OriginRef::Beat {
                    session_id,
                    beat_id,
                } => (session_id, Some(beat_id)),
            };
            if !valid_id(session_id) || beat_id.is_some_and(|id| !valid_id(id)) {
                return Err(invalid());
            }
            if campaign
                .sessions
                .iter()
                .filter(|s| s.id == *session_id)
                .count()
                > 1
                || beat_id.is_some_and(|id| {
                    campaign
                        .sessions
                        .iter()
                        .find(|s| s.id == *session_id)
                        .is_some_and(|s| s.beats.iter().filter(|b| b.id == *id).count() > 1)
                })
            {
                return Err(invalid());
            }
            let known = Header::from_campaign(campaign, session_id);
            let beat_title = beat_id.and_then(|id| {
                campaign
                    .sessions
                    .iter()
                    .find(|s| s.id == *session_id)
                    .and_then(|s| s.beats.iter().find(|b| b.id == *id))
                    .map(|b| b.title.clone())
            });
            let mut st = status(session_id);
            if known.is_none() || beat_id.is_some() && beat_title.is_none() {
                st = Status::Missing
            }
            if let Some(h) = &known
                && !h.accepted(campaign)
            {
                return Err(invalid());
            }
            insert(Row {
                header: known.unwrap_or(Header {
                    id: session_id.clone(),
                    title: "Unavailable historical session".into(),
                    number: 0,
                    date: String::new(),
                    previous: false,
                }),
                fact: Fact::Origin(beat_id.cloned(), beat_title),
                status: st,
            })?;
        }
        Ok(Self { scope, rows })
    }
    pub(crate) fn active_row(&self, index: usize, expected: &Row) -> bool {
        self.rows.get(index) == Some(expected) && expected.status == Status::Active
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn campaign() -> CampaignOverview {
        serde_json::from_value(json!({"id":"c","name":"Private test","npcs":[],"locations":[{"id":"place","name":"Place"},{"id":"other","name":"Other"}],
            "maps":[{"id":"map","name":"Chart","pins":[{"id":"pin","label":"Same","locationId":"other"}]}],
            "sessions":[{"id":" one ","title":"Twin","number":1,"date":"","previous":true,"beats":[{"id":"beat","title":"Direct"}]},
            {"id":"one","title":"Twin","number":2,"date":"2026-12-07","previous":false,"beats":[{"id":"beat","title":"Other exact beat"}]}],
            "recordLifecycle":{"archived":[{"kind":"session","id":"one"}]}})).unwrap()
    }
    fn scope(kind: LifecycleKind, id: &str) -> Scope {
        Scope {
            owner: RecordScope::new(
                "c",
                8,
                crate::record_lifecycle_view::RecordTarget::new(kind, id).unwrap(),
            )
            .unwrap(),
            generation: 1,
            mode_generation: 2,
            path: None,
            mount: (1, 2, 3),
            pane_epoch: 4,
            draft_generation: 5,
            browser_epoch: 6,
        }
    }
    fn generic(kind: &str, id: &str) -> Backlinks {
        serde_json::from_value(json!({"revision":8,"kind":kind,"targetId":id,"sessions":[
            {"id":" one ","title":"Twin","number":1,"date":"","previous":true,"label":" exact label "},
            {"id":"one","title":"Twin","number":2,"date":"2026-12-07","previous":false,"label":"Archived link"}]})).unwrap()
    }
    fn places() -> PlaceBacklinks {
        serde_json::from_value(json!({"revision":8,"place":{"kind":"location","locationId":"place"},"sessions":[{"id":" one ","title":"Twin","number":1,"date":"","previous":true,
            "planned":[{"beatId":"beat","title":"Direct","status":"planned","place":{"place":{"kind":"location","locationId":"place"},"available":true,"locationId":"place","locationName":"Place","mapName":null,"pinLabel":null}}],
            "visits":[{"visit":{"id":"visit","locationId":"place","pin":{"mapId":"map","pinId":"pin"},"note":"Private history"},"locationAvailable":true,"locationName":"Place","pin":{"matchesRecordedLocation":false,"place":{"place":{"kind":"pin","mapId":"map","pinId":"pin"},"available":true,"locationId":"other","locationName":"Other","mapName":"Chart","pinLabel":"Same"}}}]}]})).unwrap()
    }
    #[test]
    fn pin_history_exact_composite_keeps_fixed_visit_and_rejects_other_places() {
        let c = campaign();
        let scope = scope(LifecycleKind::Map, "map");
        let mut p = places();
        p.place = Place::Pin {
            map_id: "map".into(),
            pin_id: "pin".into(),
        };
        p.sessions[0].planned[0].place =
            p.sessions[0].visits[0].pin.as_ref().unwrap().place.clone();
        let accepted = Cache::accept_pin(scope.clone(), "pin", p.clone(), &c).unwrap();
        assert_eq!(accepted.rows.len(), 2);
        assert!(
            accepted.rows[1]
                .provenance()
                .contains("Recorded location ID: place")
        );
        assert!(accepted.rows[1].detail().contains("Fixed location: Place"));
        assert!(Cache::accept_pin(scope.clone(), "pin", places(), &c).is_err());
        let mut unrelated = p.clone();
        unrelated.sessions[0].visits[0].visit.pin = None;
        unrelated.sessions[0].visits[0].pin = None;
        assert!(Cache::accept_pin(scope.clone(), "pin", unrelated, &c).is_err());
        let mut changed = p;
        changed.sessions[0].planned[0].place.place = Place::Pin {
            map_id: "different".into(),
            pin_id: "pin".into(),
        };
        assert!(Cache::accept_pin(scope, "pin", changed, &c).is_err());
    }

    #[test]
    fn distinct_exact_generic_plan_and_recorded_history_survive_pin_relink() {
        let c = campaign();
        let scope = scope(LifecycleKind::Location, "place");
        let cache = Cache::accept(
            scope.clone(),
            generic("location", "place"),
            Some(places()),
            None,
            &c,
        )
        .unwrap();
        assert_eq!(cache.rows.len(), 4);
        assert_eq!(cache.rows[0].header.id, " one ");
        assert_eq!(cache.rows[1].status, Status::Archived);
        assert!(
            cache.rows[3]
                .detail()
                .contains("recorded location retained")
        );
        assert!(
            cache.rows[3]
                .provenance()
                .contains("Map ID: map · Pin ID: pin")
        );
        let raw = json!({"id":" one ","title":"Twin","number":1,"date":"","previous":true,
            "links":[{"kind":"location","targetId":"place","label":" exact label "}],
            "beats":[{"id":"beat","title":"Direct","status":"planned","place":{"kind":"location","locationId":"place"}}],
            "visits":[{"id":"visit","locationId":"place","pin":{"mapId":"map","pinId":"pin"},"note":"Private history"}]});
        for i in [0, 2, 3] {
            assert!(cache.rows[i].verify_session(&raw, &scope.owner));
            assert!(cache.active_row(i, &cache.rows[i]));
        }
        assert!(!cache.active_row(1, &cache.rows[1]));
        let mut duplicate = raw.clone();
        duplicate["beats"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"beat","title":"Different"}));
        assert!(!cache.rows[2].verify_session(&duplicate, &scope.owner));
        let mut changed = raw;
        changed["visits"][0]["locationId"] = json!("other");
        assert!(!cache.rows[3].verify_session(&changed, &scope.owner));
        let mut invalid = places();
        invalid.sessions[0].visits[0]
            .pin
            .as_mut()
            .unwrap()
            .matches_recorded_location = true;
        assert!(
            Cache::accept(
                scope.clone(),
                generic("location", "place"),
                Some(invalid),
                None,
                &c
            )
            .is_err()
        );
        let mut wrong = generic("location", "place");
        wrong.target_id = " place ".into();
        assert!(Cache::accept(scope, wrong, Some(places()), None, &c).is_err());
    }
    #[test]
    fn item_exact_kind_and_session_identity_remain_private_and_historical() {
        let c = campaign();
        let scope = scope(LifecycleKind::Item, "item-1");
        let exact = generic("item", "item-1");
        let cache = Cache::accept(scope.clone(), exact.clone(), None, None, &c).unwrap();
        assert_eq!(cache.rows.len(), 2);
        assert_eq!(cache.rows[0].header.id, " one ");
        assert_eq!(cache.rows[0].fact, Fact::Generic(" exact label ".into()));
        assert_eq!(cache.rows[1].header.id, "one");
        assert_eq!(cache.rows[1].status, Status::Archived);
        assert!(!cache.active_row(1, &cache.rows[1]));

        let raw = json!({
            "id":" one ","title":"Twin","number":1,"date":"","previous":true,
            "links":[
                {"kind":"npc","targetId":"item-1","label":" exact label "},
                {"kind":"item","targetId":"item-2","label":" exact label "},
                {"kind":"item","targetId":"item-1","label":" exact label "}
            ]
        });
        assert!(cache.rows[0].verify_session(&raw, &scope.owner));
        for (key, changed) in [
            ("kind", json!("thread")),
            ("targetId", json!("item-2")),
            ("label", json!("exact label")),
        ] {
            let mut wrong = raw.clone();
            wrong["links"][2][key] = changed;
            assert!(!cache.rows[0].verify_session(&wrong, &scope.owner));
        }
        let mut wrong = raw.clone();
        wrong["id"] = json!("one");
        assert!(!cache.rows[0].verify_session(&wrong, &scope.owner));
        let mut wrong = raw;
        wrong["links"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"item","targetId":"item-1","label":" exact label "}));
        assert!(!cache.rows[0].verify_session(&wrong, &scope.owner));

        for wrong in [
            generic("npc", "item-1"),
            generic("item", "item-2"),
            generic("item", " item-1 "),
        ] {
            assert!(Cache::accept(scope.clone(), wrong, None, None, &c).is_err());
        }
        let mut stale = exact.clone();
        stale.revision -= 1;
        assert!(Cache::accept(scope.clone(), stale, None, None, &c).is_err());
        assert!(Cache::accept(scope.clone(), exact.clone(), Some(places()), None, &c).is_err());
        assert!(
            Cache::accept(
                scope,
                exact,
                None,
                Some(&OriginRef::Session {
                    session_id: " one ".into(),
                }),
                &c
            )
            .is_err()
        );
    }

    #[test]
    fn origin_exact_session_beat_and_bounds() {
        let c = campaign();
        let scope = scope(LifecycleKind::Thread, "thread");
        let cache = Cache::accept(
            scope.clone(),
            generic("thread", "thread"),
            None,
            Some(&OriginRef::Beat {
                session_id: " one ".into(),
                beat_id: "beat".into(),
            }),
            &c,
        )
        .unwrap();
        assert_eq!(
            cache.rows[2].fact,
            Fact::Origin(Some("beat".into()), Some("Direct".into()))
        );
        let missing = Cache::accept(
            scope.clone(),
            generic("thread", "thread"),
            None,
            Some(&OriginRef::Beat {
                session_id: " one ".into(),
                beat_id: "missing".into(),
            }),
            &c,
        )
        .unwrap();
        assert_eq!(missing.rows[2].status, Status::Missing);
        let mut too_large = generic("thread", "thread");
        too_large.sessions[0].label = "x".repeat(MAX_TEXT_BYTES + 1);
        assert!(Cache::accept(scope, too_large, None, None, &c).is_err());
    }
}
