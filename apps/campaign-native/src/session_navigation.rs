//! Bounded accepted Session read-mode navigation. The session owns its links,
//! planned places and fixed visit provenance; none of these reads changes them.
use crate::{
    client::CampaignOverview,
    record_lifecycle_view::{LifecycleKind, RecordScope, RecordTarget},
    session_places_view::{Place, PlaceResolution, PlacesInspection, bounded_label},
    workspace::Id,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::{collections::HashSet, path::PathBuf};

const MAX_ROWS: usize = 2048;
const MAX_ID: usize = 4096;
const MAX_TOTAL_BYTES: usize = 2 * 1024 * 1024;
pub(crate) const PAGE: usize = 12;
fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}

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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Section {
    Related,
    Planned,
    Visits,
}
impl Section {
    pub const ALL: [Self; 3] = [Self::Related, Self::Planned, Self::Visits];
    pub fn index(self) -> usize {
        match self {
            Self::Related => 0,
            Self::Planned => 1,
            Self::Visits => 2,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Related => "related",
            Self::Planned => "planned",
            Self::Visits => "visits",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Related => "Related records",
            Self::Planned => "Planned places by beat",
            Self::Visits => "Recorded visits (fixed location)",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct References {
    pub revision: u64,
    pub session_id: String,
    references: Vec<Reference>,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Reference {
    kind: String,
    target_id: String,
    label: String,
    available: bool,
    #[serde(deserialize_with = "nullable")]
    name: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Active,
    Archived,
    Missing,
}
impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Archived => "Archived · historical reference retained",
            Self::Missing => "Unavailable · historical reference retained",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Action {
    pub target: RecordTarget,
    /// An exact map/pin provenance requires the pin to still exist on this map.
    pub pin_id: Option<String>,
    /// False preserves the map view; true explicitly selects and centers the
    /// current pin in the private GM workspace, not in the historical visit.
    pub locate: bool,
    pub status: Status,
    pub caption: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub caption: String,
    pub provenance: String,
    pub actions: Vec<Action>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cache {
    pub scope: Scope,
    pub rows: [Vec<Row>; 3],
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Open {
    pub scope: Scope,
    pub section: Section,
    pub index: usize,
    pub action_index: usize,
    pub row: Row,
}
fn target(kind: LifecycleKind, id: &str) -> Result<RecordTarget, String> {
    if id.trim().is_empty() || id.len() > MAX_ID {
        return Err("Invalid accepted session navigation identity.".into());
    }
    RecordTarget::new(kind, id)
}
fn link_kind(raw: &str) -> Result<LifecycleKind, String> {
    Ok(match raw {
        "npc" => LifecycleKind::Npc,
        "location" => LifecycleKind::Location,
        "faction" => LifecycleKind::Faction,
        "thread" => LifecycleKind::Thread,
        "item" => LifecycleKind::Item,
        _ => return Err("Unknown accepted Session reference kind.".into()),
    })
}
fn exact_name<'a>(c: &'a CampaignOverview, t: &RecordTarget) -> Result<Option<&'a str>, String> {
    fn unique<'a>(mut it: impl Iterator<Item = &'a str>) -> Result<Option<&'a str>, String> {
        let name = it.next();
        if it.next().is_some() {
            return Err("Duplicate accepted session link target.".into());
        }
        Ok(name)
    }
    match t.kind {
        LifecycleKind::Npc => unique(
            c.npcs
                .iter()
                .filter(|r| r.id == t.id)
                .map(|r| r.name.as_str()),
        ),
        LifecycleKind::Location => unique(
            c.locations
                .iter()
                .filter(|r| r.id == t.id)
                .map(|r| r.name.as_str()),
        ),
        LifecycleKind::Faction => unique(
            c.factions
                .iter()
                .filter(|r| r.id == t.id)
                .map(|r| r.name.as_str()),
        ),
        LifecycleKind::Thread => unique(
            c.threads
                .iter()
                .filter(|r| r.id == t.id)
                .map(|r| r.title.as_str()),
        ),
        LifecycleKind::Item => unique(
            c.items
                .iter()
                .filter(|r| r.id == t.id)
                .map(|r| r.name.as_str()),
        ),
        LifecycleKind::Map => unique(
            c.maps
                .iter()
                .filter(|r| r.id == t.id)
                .map(|r| r.name.as_str()),
        ),
        _ => Err("Unsupported Session navigation destination.".into()),
    }
}
fn status(c: &CampaignOverview, t: &RecordTarget) -> Result<Status, String> {
    Ok(match exact_name(c, t)? {
        None => Status::Missing,
        Some(_) if c.is_archived(t.kind.wire(), &t.id) => Status::Archived,
        Some(_) => Status::Active,
    })
}
fn record_action(c: &CampaignOverview, t: RecordTarget, verb: &str) -> Result<Action, String> {
    let status = status(c, &t)?;
    let name = exact_name(c, &t)?.unwrap_or("Unavailable");
    Ok(Action {
        caption: format!(
            "{verb} {} · {} · ID {}",
            t.kind.label(),
            bounded_label(name),
            bounded_label(&t.id)
        ),
        target: t,
        pin_id: None,
        locate: false,
        status,
    })
}
fn place_action(c: &CampaignOverview, p: &PlaceResolution) -> Result<Action, String> {
    if !crate::connected_sessions::place_matches(p, c) {
        return Err("Accepted place resolution differs from campaign registry.".into());
    }
    match &p.place {
        Place::Location { location_id } => {
            record_action(c, target(LifecycleKind::Location, location_id)?, "Open")
        }
        Place::Pin { map_id, pin_id } => {
            let t = target(LifecycleKind::Map, map_id)?;
            let mut s = status(c, &t)?;
            if s == Status::Active {
                s = if !p.available {
                    Status::Missing
                } else {
                    let loc = target(
                        LifecycleKind::Location,
                        p.location_id
                            .as_deref()
                            .ok_or("Missing current pin location.")?,
                    )?;
                    status(c, &loc)?
                };
            }
            Ok(Action {
                target: t,
                pin_id: Some(pin_id.clone()),
                locate: false,
                status: s,
                caption: format!(
                    "Open containing map {} · Pin {} · Map ID {} · Pin ID {}",
                    bounded_label(p.map_name.as_deref().unwrap_or("Unavailable map")),
                    bounded_label(p.pin_label.as_deref().unwrap_or("Unavailable pin")),
                    bounded_label(map_id),
                    bounded_label(pin_id)
                ),
            })
        }
    }
}
fn place_actions(c: &CampaignOverview, p: &PlaceResolution) -> Result<Vec<Action>, String> {
    let open = place_action(c, p)?;
    let mut actions = vec![open.clone()];
    if open.pin_id.is_some() {
        let mut locate = open;
        locate.locate = true;
        locate.caption =
            locate
                .caption
                .replacen("Open containing map", "Locate current pin on map", 1);
        actions.push(locate);
    }
    Ok(actions)
}
fn describe_place(p: &PlaceResolution) -> String {
    match &p.place {
        Place::Location { location_id } => format!(
            "Direct planned location · {} · ID {}",
            bounded_label(p.location_name.as_deref().unwrap_or("Unavailable")),
            bounded_label(location_id)
        ),
        Place::Pin { map_id, pin_id } => format!(
            "Planned pin · Map ID {} · Pin ID {} · Current linked location {}",
            bounded_label(map_id),
            bounded_label(pin_id),
            p.location_id
                .as_ref()
                .map(|id| format!(
                    "{} · ID {}",
                    bounded_label(p.location_name.as_deref().unwrap_or("Unavailable")),
                    bounded_label(id)
                ))
                .unwrap_or_else(|| "Unavailable".into())
        ),
    }
}
impl Cache {
    pub(crate) fn accept(
        scope: Scope,
        c: &CampaignOverview,
        raw: &Value,
        refs: References,
        places: PlacesInspection,
    ) -> Result<Self, String> {
        if scope.owner.target.kind != LifecycleKind::Session
            || scope.owner.campaign_id != c.id
            || c.is_archived("session", &scope.owner.target.id)
            || refs.revision != scope.owner.revision
            || refs.session_id != scope.owner.target.id
            || raw["id"].as_str() != Some(scope.owner.target.id.as_str())
        {
            return Err("Session navigation load belongs to another accepted owner.".into());
        }
        let raw_links = raw["links"]
            .as_array()
            .ok_or("Missing accepted session references.")?;
        if raw_links.len() != refs.references.len()
            || raw_links
                .len()
                .saturating_add(places.planned.len())
                .saturating_add(places.visits.len())
                > MAX_ROWS
        {
            return Err("Session navigation row budget or exact link count differs.".into());
        }
        // Bounded accepted response before cloning rows; raw whole owner remains
        // in the existing accepted editor, not duplicated by this cache.
        if serde_json::to_vec(&refs)
            .map_err(|e| e.to_string())?
            .len()
            .saturating_add(
                serde_json::to_vec(&places)
                    .map_err(|e| e.to_string())?
                    .len(),
            )
            > MAX_TOTAL_BYTES
        {
            return Err("Session navigation read budget exceeded.".into());
        }
        let accepted = crate::session_places_view::Accepted::new(
            crate::session_places_view::Scope {
                campaign_id: scope.owner.campaign_id.clone(),
                session_id: scope.owner.target.id.clone(),
                revision: scope.owner.revision,
                epoch: scope.browser_epoch,
            },
            raw.clone(),
            places,
        )?;
        let places = accepted.inspection();
        let mut result = Self {
            scope,
            rows: std::array::from_fn(|_| vec![]),
        };
        let mut seen = HashSet::new();
        for (link, r) in raw_links.iter().zip(refs.references) {
            if link["kind"].as_str() != Some(r.kind.as_str())
                || link["targetId"].as_str() != Some(r.target_id.as_str())
                || link["label"].as_str() != Some(r.label.as_str())
            {
                return Err("Session references differ from exact accepted link order.".into());
            }
            let t = target(link_kind(&r.kind)?, &r.target_id)?;
            if !seen.insert((r.kind, r.target_id)) {
                return Err("Duplicate accepted Session link.".into());
            }
            let name = exact_name(c, &t)?;
            if r.name.as_deref() != name || r.available != name.is_some() {
                return Err(
                    "Session reference name or availability differs from accepted registry.".into(),
                );
            }
            result.rows[0].push(Row {
                caption: format!(
                    "{} · {}",
                    t.kind.label(),
                    bounded_label(name.unwrap_or("Unavailable linked record"))
                ),
                provenance: format!(
                    "Exact target ID {} · {}",
                    bounded_label(&t.id),
                    bounded_label(&r.label)
                ),
                actions: vec![record_action(c, t, "Open")?],
            });
        }
        for plan in &places.planned {
            result.rows[1].push(Row {
                caption: format!(
                    "Beat {} · {}",
                    bounded_label(&plan.title),
                    bounded_label(&plan.status)
                ),
                provenance: format!(
                    "Beat ID {} · {}",
                    bounded_label(&plan.beat_id),
                    describe_place(&plan.place)
                ),
                actions: place_actions(c, &plan.place)?,
            });
        }
        for visit in &places.visits {
            let t = target(LifecycleKind::Location, &visit.visit.location_id)?;
            let name = exact_name(c, &t)?;
            if visit.location_name.as_deref() != name || visit.location_available != name.is_some()
            {
                return Err("Recorded visit location differs from accepted registry.".into());
            }
            let mut actions = vec![record_action(c, t, "Open recorded")?];
            let provenance = if let Some(pin) = visit.pin.as_ref() {
                actions.extend(place_actions(c, &pin.place)?);
                format!(
                    "{} · {}",
                    describe_place(&pin.place).replacen(
                        "Planned pin",
                        "Original pin provenance",
                        1
                    ),
                    if pin.matches_recorded_location {
                        "Current pin matches the fixed recorded location"
                    } else {
                        "Pin missing or relinked; fixed recorded location retained"
                    }
                )
            } else {
                "Direct recorded location; no pin provenance".into()
            };
            result.rows[2].push(Row {
                caption: format!(
                    "Recorded visit · {} · Recorded location ID {}",
                    bounded_label(name.unwrap_or("Unavailable recorded location")),
                    bounded_label(&visit.visit.location_id)
                ),
                provenance: format!(
                    "Visit ID {} · {provenance} · {}",
                    bounded_label(&visit.visit.id),
                    bounded_label(&visit.visit.note)
                ),
                actions,
            });
        }
        Ok(result)
    }
    pub(crate) fn active_action(&self, req: &Open) -> Option<&Action> {
        if req.scope != self.scope {
            return None;
        }
        let row = self.rows[req.section.index()].get(req.index)?;
        if row != &req.row {
            return None;
        }
        row.actions
            .get(req.action_index)
            .filter(|a| a.status == Status::Active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn fixture() -> (Scope, CampaignOverview, Value, References, PlacesInspection) {
        let c=serde_json::from_value(json!({"id":"campaign","name":"Synthetic","npcs":[
            {"id":"n1","name":"Twin","notes":[],"presentation":{}},{"id":"n2","name":"Twin","notes":[],"presentation":{}}],
            "locations":[{"id":"old","name":"Old place"},{"id":"new","name":"New place"},{"id":"arch","name":"Archived"}],
            "factions":[{"id":"f","name":"Guild"}],"threads":[{"id":"t","title":"Thread"}],"items":[{"id":"i","name":"Item"}],
            "maps":[{"id":"a","name":"Twin map","pins":[{"id":"same pin","label":"Gate","locationId":"new"}]},
                    {"id":"b","name":"Twin map","pins":[{"id":"same pin","label":"Gate","locationId":"old"}]}],
            "recordLifecycle":{"archived":[{"kind":"npc","id":"n1"},{"kind":"location","id":"arch"}]}})).unwrap();
        let scope = Scope {
            owner: RecordScope::new("campaign", 1, target(LifecycleKind::Session, "s").unwrap())
                .unwrap(),
            generation: 1,
            mode_generation: 1,
            path: None,
            mount: (1, 2, 3),
            pane_epoch: 1,
            draft_generation: 1,
            browser_epoch: 2,
        };
        let raw = json!({"id":"s","links":[{"kind":"npc","targetId":"n2","label":"Exact active"},{"kind":"npc","targetId":"n1","label":"Old"},
            {"kind":"item","targetId":"missing","label":"Retained"},{"kind":"thread","targetId":"t","label":"Reference"},{"kind":"faction","targetId":"f","label":""},{"kind":"item","targetId":"i","label":"Private"}],
            "beats":[{"id":"beat-a","title":"Planned pin","status":"planned","place":{"kind":"pin","mapId":"a","pinId":"same pin"}},
                {"id":"beat-b","title":"Old plan","status":"planned","place":{"kind":"location","locationId":"arch"}}],
            "visits":[{"id":"visit-1","locationId":"old","pin":{"mapId":"a","pinId":"same pin"},"note":"First historical visit"},
                      {"id":"visit-2","locationId":"old","pin":{"mapId":"a","pinId":"same pin"},"note":"Repeated historical visit"}]});
        let refs = serde_json::from_value(json!({"revision":1,"sessionId":"s","references":[
            {"kind":"npc","targetId":"n2","label":"Exact active","available":true,"name":"Twin"},
            {"kind":"npc","targetId":"n1","label":"Old","available":true,"name":"Twin"},
            {"kind":"item","targetId":"missing","label":"Retained","available":false,"name":null},
            {"kind":"thread","targetId":"t","label":"Reference","available":true,"name":"Thread"},
            {"kind":"faction","targetId":"f","label":"","available":true,"name":"Guild"},
            {"kind":"item","targetId":"i","label":"Private","available":true,"name":"Item"}]}))
        .unwrap();
        let pin = json!({"place":{"kind":"pin","mapId":"a","pinId":"same pin"},"available":true,"locationId":"new","locationName":"New place","mapName":"Twin map","pinLabel":"Gate"});
        let places=serde_json::from_value(json!({"revision":1,"sessionId":"s","planned":[
            {"beatId":"beat-a","title":"Planned pin","status":"planned","place":pin},
            {"beatId":"beat-b","title":"Old plan","status":"planned","place":{"place":{"kind":"location","locationId":"arch"},"available":true,"locationId":"arch","locationName":"Archived","mapName":null,"pinLabel":null}}],
            "visits":[{"visit":raw["visits"][0],"locationAvailable":true,"locationName":"Old place","pin":{"matchesRecordedLocation":false,"place":pin}},
                {"visit":raw["visits"][1],"locationAvailable":true,"locationName":"Old place","pin":{"matchesRecordedLocation":false,"place":pin}}]})).unwrap();
        (scope, c, raw, refs, places)
    }
    #[test]
    fn exact_related_lifecycle_and_relinked_pin_keeps_fixed_visit_target() {
        let (scope, c, raw, refs, places) = fixture();
        let cache = Cache::accept(scope.clone(), &c, &raw, refs, places).unwrap();
        assert_eq!(cache.rows[0].len(), 6);
        assert_eq!(cache.rows[0][0].actions[0].target.id, "n2");
        assert_eq!(cache.rows[0][1].actions[0].status, Status::Archived);
        assert_eq!(cache.rows[0][2].actions[0].status, Status::Missing);
        assert_eq!(cache.rows[1][0].actions[0].target.id, "a");
        assert_eq!(
            cache.rows[1][0].actions[0].pin_id.as_deref(),
            Some("same pin")
        );
        assert!(!cache.rows[1][0].actions[0].locate);
        let locate = &cache.rows[1][0].actions[1];
        assert_eq!(locate.target.id, "a");
        assert_eq!(locate.pin_id.as_deref(), Some("same pin"));
        assert!(locate.locate);
        assert_eq!(locate.status, Status::Active);
        assert!(locate.caption.starts_with("Locate current pin on map"));
        assert_eq!(cache.rows[1][1].actions.len(), 1);
        assert_eq!(cache.rows[1][1].actions[0].status, Status::Archived);
        assert_eq!(cache.rows[2][0].actions[0].target.id, "old");
        assert_eq!(cache.rows[2][0].actions[1].target.id, "a");
        assert!(!cache.rows[2][0].actions[1].locate);
        assert_eq!(cache.rows[2][0].actions[2], *locate);
        assert!(
            cache.rows[2][0]
                .provenance
                .contains("fixed recorded location retained")
        );
        assert_ne!(cache.rows[2][0], cache.rows[2][1]);
        let mut req = Open {
            scope,
            section: Section::Visits,
            index: 0,
            action_index: 0,
            row: cache.rows[2][0].clone(),
        };
        assert_eq!(cache.active_action(&req).unwrap().target.id, "old");
        req.action_index = 1;
        assert_eq!(cache.active_action(&req).unwrap().target.id, "a");
        assert!(!cache.active_action(&req).unwrap().locate);
        req.action_index = 2;
        assert!(cache.active_action(&req).unwrap().locate);
        let mut forged = req.clone();
        forged.row.actions[2].target.id = "b".into();
        assert!(cache.active_action(&forged).is_none());
        let mut stale = req.clone();
        stale.scope.browser_epoch += 1;
        assert!(cache.active_action(&stale).is_none());
        req.index = 1;
        assert!(cache.active_action(&req).is_none());
    }
    #[test]
    fn unavailable_pin_locate_preserves_disabled_status_without_direct_place_button() {
        let (scope, mut c, raw, refs, places) = fixture();
        c.maps[0].pins.clear();
        let mut places = places;
        let resolve = |place: &mut PlaceResolution| {
            place.available = false;
            place.location_id = None;
            place.location_name = None;
            place.pin_label = None;
        };
        resolve(&mut places.planned[0].place);
        for visit in &mut places.visits {
            resolve(&mut visit.pin.as_mut().unwrap().place);
        }
        let cache = Cache::accept(scope.clone(), &c, &raw, refs, places).unwrap();
        let row = &cache.rows[1][0];
        assert_eq!(row.actions.len(), 2);
        assert_eq!(row.actions[0].status, Status::Missing);
        assert_eq!(row.actions[1].status, Status::Missing);
        assert!(row.actions[1].locate);
        assert!(
            cache
                .active_action(&Open {
                    scope,
                    section: Section::Planned,
                    index: 0,
                    action_index: 1,
                    row: row.clone(),
                })
                .is_none()
        );
    }
    #[test]
    fn malformed_order_names_or_composite_pin_are_rejected() {
        let (scope, c, raw, refs, places) = fixture();
        let mut wrong = refs.clone();
        wrong.references.swap(0, 1);
        assert!(Cache::accept(scope.clone(), &c, &raw, wrong, places.clone()).is_err());
        let mut wrong = refs.clone();
        wrong.references[0].name = Some("Wrong".into());
        assert!(Cache::accept(scope.clone(), &c, &raw, wrong, places.clone()).is_err());
        let mut wrong = places;
        wrong.planned[0].place.place = Place::Pin {
            map_id: "b".into(),
            pin_id: "same pin".into(),
        };
        assert!(Cache::accept(scope, &c, &raw, refs, wrong).is_err());
    }
}
