//! Lightweight, GM-only inspection of existing directional record references.
//!
//! This is a projection over authored fields, not a canonical relationship
//! store. No reciprocal links, inferred discoveries, duplicate stored backlinks,
//! workspace history, or deletion/archive rules are created by a query.
//! Clients must compare the revision across pages and restart on a change;
//! pagination is not a snapshot lock. Display names/labels may be truncated
//! at UTF-8 boundaries (flagged), but exact identity strings never are.
use super::{session_places::SessionPlaceRef, Campaign};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const DEFAULT_PAGE_SIZE: usize = 100;
const MAX_PAGE_SIZE: usize = 256;
const MAX_DISPLAY_BYTES: usize = 512;
// Bounded JSON response including the page envelope. Leave room for envelope
// overhead; exact IDs are never truncated to satisfy the budget.
const MAX_PAGE_BYTES: usize = 1024 * 1024;
const ENVELOPE_RESERVE: usize = 512;

fn display_summary(text: &str) -> (String, bool) {
    let mut end = text.len().min(MAX_DISPLAY_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_owned(), end != text.len())
}

fn default_page_size() -> usize {
    DEFAULT_PAGE_SIZE
}

/// Top-level record identity. Nested pin/token/beat/visit IDs are never treated
/// as global record IDs; their owning map/session is included in edge context.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum RecordKind {
    Npc,
    Location,
    Faction,
    Thread,
    Item,
    Session,
    Map,
    CreatureDefinition,
    CreatureInstance,
    Scene,
}

impl RecordKind {
    pub(super) fn from_session_link(kind: &str) -> Option<Self> {
        Some(match kind {
            "npc" => Self::Npc,
            "location" => Self::Location,
            "faction" => Self::Faction,
            "thread" => Self::Thread,
            "item" => Self::Item,
            _ => return None,
        })
    }

    fn from_token_source(kind: &str) -> Option<Self> {
        Some(match kind {
            "npc" => Self::Npc,
            "creature" => Self::CreatureInstance,
            _ => return None,
        })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct BacklinkQuery {
    kind: RecordKind,
    target_id: String,
    #[serde(default)]
    offset: usize,
    #[serde(default = "default_page_size")]
    limit: usize,
    #[serde(default)]
    note_mentions_only: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ReferenceQuery {
    kind: RecordKind,
    source_id: String,
    #[serde(default)]
    offset: usize,
    #[serde(default = "default_page_size")]
    limit: usize,
    #[serde(default)]
    note_mentions_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecordSummary {
    kind: RecordKind,
    id: String,
    name: Option<String>,
    name_truncated: bool,
    available: bool,
    archived: bool,
}

/// Keep authored field ownership explicit. Two opposing associations can be
/// distinct facts even if they link the same pair of records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
enum Relation {
    NpcRelationship,
    NpcLocation,
    NpcFaction,
    FactionParent,
    FactionAlly,
    FactionRival,
    LocationParent,
    LocationNpcAssociation,
    LocationFactionAssociation,
    ThreadPerson,
    ThreadLocation,
    ThreadFaction,
    ThreadOriginSession,
    ThreadOriginBeat,
    SessionLink,
    SessionBeatLocation,
    SessionBeatPin,
    SessionVisitLocation,
    SessionVisitPin,
    MapAttachment,
    MapPinLocation,
    MapPinDestination,
    MapToken,
    CreatureInstanceDefinition,
    NoteMention,
}

/// Stable nested context. A pin reference targets the owning map; pinAvailable
/// reports whether that exact composite pin still exists, separately from the
/// availability of the top-level map. No private pin labels or notes are read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Context {
    NoteMention {
        field: String,
        beat_id: Option<String>,
    },
    MapPin {
        map_id: String,
        pin_id: String,
    },
    MapToken {
        map_id: String,
        token_id: String,
    },
    ThreadOriginBeat {
        session_id: String,
        beat_id: String,
        beat_available: bool,
    },
    SessionBeat {
        session_id: String,
        beat_id: String,
    },
    SessionBeatPin {
        session_id: String,
        beat_id: String,
        map_id: String,
        pin_id: String,
        pin_available: bool,
    },
    SessionVisit {
        session_id: String,
        visit_id: String,
    },
    SessionVisitPin {
        session_id: String,
        visit_id: String,
        map_id: String,
        pin_id: String,
        pin_available: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Edge {
    source: RecordSummary,
    target: RecordSummary,
    relation: Relation,
    /// Only an explicitly authored relationship/link label; never a dossier
    /// field, beat title, visit note, map pin label or inferred display name.
    label: Option<String>,
    label_truncated: bool,
    context: Option<Context>,
}

#[derive(Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ConnectionPage {
    revision: u64,
    record: RecordSummary,
    offset: usize,
    limit: usize,
    total: usize,
    next_offset: Option<usize>,
    edges: Vec<Edge>,
}

#[derive(Clone, Copy)]
struct Endpoint<'a> {
    kind: RecordKind,
    id: &'a str,
}

impl<'a> Endpoint<'a> {
    fn new(kind: RecordKind, id: &'a str) -> Self {
        Self { kind, id }
    }
}

/// Temporary lookup maps borrow existing names and IDs: no cloning of campaign
/// records or image/notes payloads, and no persistent index to reconcile.
#[derive(Default)]
struct Catalog<'a> {
    lifecycle: Option<&'a super::record_lifecycle::RecordLifecycle>,
    names: HashMap<RecordKind, HashMap<&'a str, &'a str>>,
    pins: HashMap<&'a str, HashSet<&'a str>>,
    beats: HashMap<&'a str, HashSet<&'a str>>,
}

impl<'a> Catalog<'a> {
    fn new(campaign: &'a Campaign) -> Self {
        let mut catalog = Self {
            lifecycle: Some(&campaign.record_lifecycle),
            ..Self::default()
        };
        macro_rules! names {
            ($collection:ident, $kind:ident, $name:ident) => {
                catalog.names.insert(
                    RecordKind::$kind,
                    campaign
                        .$collection
                        .iter()
                        .map(|record| (record.id.as_str(), record.$name.as_str()))
                        .collect(),
                );
            };
        }
        names!(npcs, Npc, name);
        names!(locations, Location, name);
        names!(factions, Faction, name);
        names!(threads, Thread, title);
        names!(items, Item, name);
        names!(sessions, Session, title);
        names!(maps, Map, name);
        names!(creature_definitions, CreatureDefinition, name);
        names!(creature_instances, CreatureInstance, name);
        names!(scenes, Scene, name);
        catalog.pins = campaign
            .maps
            .iter()
            .map(|map| {
                (
                    map.id.as_str(),
                    map.pins.iter().map(|pin| pin.id.as_str()).collect(),
                )
            })
            .collect();
        catalog.beats = campaign
            .sessions
            .iter()
            .map(|session| {
                (
                    session.id.as_str(),
                    session.beats.iter().map(|beat| beat.id.as_str()).collect(),
                )
            })
            .collect();
        catalog
    }

    fn describe(&self, endpoint: Endpoint<'_>) -> RecordSummary {
        let name = self
            .names
            .get(&endpoint.kind)
            .and_then(|names| names.get(endpoint.id))
            .copied();
        let (name, name_truncated) = match name {
            Some(name) => {
                let (summary, truncated) = display_summary(name);
                (Some(summary), truncated)
            }
            None => (None, false),
        };
        RecordSummary {
            kind: endpoint.kind,
            id: endpoint.id.to_owned(),
            available: name.is_some(),
            name,
            name_truncated,
            archived: self
                .lifecycle
                .is_some_and(|lifecycle| lifecycle.is_archived(endpoint.kind, endpoint.id)),
        }
    }

    fn beat_available(&self, session_id: &str, beat_id: &str) -> bool {
        self.beats
            .get(session_id)
            .is_some_and(|beats| beats.contains(beat_id))
    }

    fn pin_available(&self, map_id: &str, pin_id: &str) -> bool {
        self.pins
            .get(map_id)
            .is_some_and(|pins| pins.contains(pin_id))
    }
}

#[derive(Clone, Copy)]
enum Direction {
    Incoming,
    Outgoing,
}

/// Scan only one focus's requested page, counting matching edges in stable
/// order without allocating all graph edges or sorting by mutable names.
struct Collector<'a, 'c> {
    catalog: &'c Catalog<'c>,
    focus: Endpoint<'a>,
    direction: Direction,
    offset: usize,
    limit: usize,
    total: usize,
    edges: Vec<Edge>,
    remaining_bytes: usize,
    page_full: bool,
    oversized_edge: bool,
    note_mentions_only: bool,
}

impl Collector<'_, '_> {
    fn add(
        &mut self,
        source: Endpoint<'_>,
        target: Endpoint<'_>,
        relation: Relation,
        label: Option<&str>,
        context: impl FnOnce() -> Option<Context>,
    ) {
        if self.note_mentions_only && relation != Relation::NoteMention {
            return;
        }
        let compared = match self.direction {
            Direction::Incoming => target,
            Direction::Outgoing => source,
        };
        if compared.kind != self.focus.kind || compared.id != self.focus.id {
            return;
        }
        let index = self.total;
        self.total += 1;
        if index < self.offset || self.edges.len() == self.limit || self.page_full {
            return;
        }
        let (label, label_truncated) = match label {
            Some(label) => {
                let (summary, truncated) = display_summary(label);
                (Some(summary), truncated)
            }
            None => (None, false),
        };
        let edge = Edge {
            source: self.catalog.describe(source),
            target: self.catalog.describe(target),
            relation,
            label,
            label_truncated,
            context: context(),
        };
        // A serialized edge includes escaped strings and exact nested context
        // IDs. Stop at the first edge that cannot fit, never skip it.
        let size =
            serde_json::to_vec(&edge).map_or(usize::MAX, |encoded| encoded.len().saturating_add(1));
        if size > self.remaining_bytes {
            self.page_full = true;
            self.oversized_edge = self.edges.is_empty();
            return;
        }
        self.remaining_bytes -= size;
        self.edges.push(edge);
    }
}

/// Traverse the authored fields in fixed source-kind, saved collection,
/// field, and vector order. No HashMap iteration contributes to output order.
fn collect(campaign: &Campaign, out: &mut Collector<'_, '_>) {
    use RecordKind as Kind;
    use Relation::*;
    for npc in &campaign.npcs {
        let source = Endpoint::new(Kind::Npc, &npc.id);
        for (links, kind, relation) in [
            (&npc.presentation.relationships, Kind::Npc, NpcRelationship),
            (&npc.presentation.locations, Kind::Location, NpcLocation),
        ] {
            for link in links {
                out.add(
                    source,
                    Endpoint::new(kind, &link.target_id),
                    relation,
                    Some(&link.label),
                    || None,
                );
            }
        }
        for link in &npc.presentation.factions {
            out.add(
                source,
                Endpoint::new(Kind::Faction, &link.target_id),
                NpcFaction,
                Some(&link.label),
                || None,
            );
        }
    }
    for faction in &campaign.factions {
        let source = Endpoint::new(Kind::Faction, &faction.id);
        if let Some(structure) = &faction.structure {
            if let Some(parent) = &structure.parent_id {
                out.add(
                    source,
                    Endpoint::new(Kind::Faction, parent),
                    FactionParent,
                    None,
                    || None,
                );
            }
            for (links, relation) in [
                (&structure.allies, FactionAlly),
                (&structure.rivals, FactionRival),
            ] {
                for link in links {
                    out.add(
                        source,
                        Endpoint::new(Kind::Faction, &link.target_id),
                        relation,
                        Some(&link.label),
                        || None,
                    );
                }
            }
        }
    }
    for location in &campaign.locations {
        let source = Endpoint::new(Kind::Location, &location.id);
        if let Some(parent) = &location.parent_id {
            out.add(
                source,
                Endpoint::new(Kind::Location, parent),
                LocationParent,
                None,
                || None,
            );
        }
        for (links, kind, relation) in [
            (&location.associated_npcs, Kind::Npc, LocationNpcAssociation),
            (
                &location.associated_factions,
                Kind::Faction,
                LocationFactionAssociation,
            ),
        ] {
            for link in links {
                out.add(
                    source,
                    Endpoint::new(kind, &link.target_id),
                    relation,
                    Some(&link.label),
                    || None,
                );
            }
        }
    }
    for thread in &campaign.threads {
        let source = Endpoint::new(Kind::Thread, &thread.id);
        for (links, kind, relation) in [
            (&thread.people, Kind::Npc, ThreadPerson),
            (&thread.locations, Kind::Location, ThreadLocation),
            (&thread.factions, Kind::Faction, ThreadFaction),
        ] {
            for link in links {
                out.add(
                    source,
                    Endpoint::new(kind, &link.target_id),
                    relation,
                    Some(&link.label),
                    || None,
                );
            }
        }
        if let Some(origin) = &thread.origin_ref {
            let target = Endpoint::new(Kind::Session, origin.session_id());
            if let Some(beat_id) = origin.beat_id() {
                let catalog = out.catalog;
                out.add(source, target, ThreadOriginBeat, None, || {
                    Some(Context::ThreadOriginBeat {
                        session_id: origin.session_id().into(),
                        beat_id: beat_id.into(),
                        beat_available: catalog.beat_available(origin.session_id(), beat_id),
                    })
                });
            } else {
                out.add(source, target, ThreadOriginSession, None, || None);
            }
        }
    }
    for session in &campaign.sessions {
        let source = Endpoint::new(Kind::Session, &session.id);
        for link in &session.links {
            if let Some(kind) = Kind::from_session_link(&link.kind) {
                out.add(
                    source,
                    Endpoint::new(kind, &link.target_id),
                    SessionLink,
                    Some(&link.label),
                    || None,
                );
            }
        }
        for beat in &session.beats {
            match &beat.place {
                Some(SessionPlaceRef::Location { location_id }) => {
                    out.add(
                        source,
                        Endpoint::new(Kind::Location, location_id),
                        SessionBeatLocation,
                        None,
                        || {
                            Some(Context::SessionBeat {
                                session_id: session.id.clone(),
                                beat_id: beat.id.clone(),
                            })
                        },
                    );
                }
                Some(SessionPlaceRef::Pin { map_id, pin_id }) => {
                    // The authored target is a pin on an exact map, not a
                    // transitive backlink to the pin's current location.
                    let catalog = out.catalog;
                    out.add(
                        source,
                        Endpoint::new(Kind::Map, map_id),
                        SessionBeatPin,
                        None,
                        || {
                            Some(Context::SessionBeatPin {
                                session_id: session.id.clone(),
                                beat_id: beat.id.clone(),
                                map_id: map_id.clone(),
                                pin_id: pin_id.clone(),
                                pin_available: catalog.pin_available(map_id, pin_id),
                            })
                        },
                    );
                }
                None => {}
            }
        }
        for visit in &session.visits {
            // Recorded location remains historical even if the optional pin
            // is removed/relinked; its provenance edge is a separate fact.
            out.add(
                source,
                Endpoint::new(Kind::Location, &visit.location_id),
                SessionVisitLocation,
                None,
                || {
                    Some(Context::SessionVisit {
                        session_id: session.id.clone(),
                        visit_id: visit.id.clone(),
                    })
                },
            );
            if let Some(pin) = &visit.pin {
                let catalog = out.catalog;
                out.add(
                    source,
                    Endpoint::new(Kind::Map, &pin.map_id),
                    SessionVisitPin,
                    None,
                    || {
                        Some(Context::SessionVisitPin {
                            session_id: session.id.clone(),
                            visit_id: visit.id.clone(),
                            map_id: pin.map_id.clone(),
                            pin_id: pin.pin_id.clone(),
                            pin_available: catalog.pin_available(&pin.map_id, &pin.pin_id),
                        })
                    },
                );
            }
        }
    }
    for map in &campaign.maps {
        let source = Endpoint::new(Kind::Map, &map.id);
        for location_id in &map.location_ids {
            out.add(
                source,
                Endpoint::new(Kind::Location, location_id),
                MapAttachment,
                None,
                || None,
            );
        }
        for pin in &map.pins {
            let context = || {
                Some(Context::MapPin {
                    map_id: map.id.clone(),
                    pin_id: pin.id.clone(),
                })
            };
            out.add(
                source,
                Endpoint::new(Kind::Location, &pin.location_id),
                MapPinLocation,
                None,
                context,
            );
            if let Some(destination_map_id) = &pin.destination_map_id {
                out.add(
                    source,
                    Endpoint::new(Kind::Map, destination_map_id),
                    MapPinDestination,
                    None,
                    context,
                );
            }
        }
        for token in &map.tokens {
            if let Some(kind) = Kind::from_token_source(&token.source_kind) {
                out.add(
                    source,
                    Endpoint::new(kind, &token.source_id),
                    MapToken,
                    None,
                    || {
                        Some(Context::MapToken {
                            map_id: map.id.clone(),
                            token_id: token.id.clone(),
                        })
                    },
                );
            }
        }
    }
    for instance in &campaign.creature_instances {
        out.add(
            Endpoint::new(Kind::CreatureInstance, &instance.id),
            Endpoint::new(Kind::CreatureDefinition, &instance.definition_id),
            CreatureInstanceDefinition,
            None,
            || None,
        );
    }
    // A backlink is computed once per exact note document and target, not
    // persisted independently or duplicated for repeated mentions.
    let _ = super::note_mentions::documents(campaign, |owner, nodes| {
        let mut seen = HashSet::new();
        super::note_mentions::walk(nodes, |mention| {
            if seen.insert((mention.kind, mention.id)) {
                out.add(
                    Endpoint::new(owner.kind, owner.id),
                    Endpoint::new(mention.kind, mention.id),
                    NoteMention,
                    Some(mention.label),
                    || {
                        Some(Context::NoteMention {
                            field: owner.field.into(),
                            beat_id: owner.beat.map(str::to_owned),
                        })
                    },
                );
            }
        })
    });
}

fn page(
    campaign: &Campaign,
    revision: u64,
    focus: Endpoint<'_>,
    direction: Direction,
    offset: usize,
    limit: usize,
    note_mentions_only: bool,
) -> Result<ConnectionPage, String> {
    // Stable IDs are exact. Existing legacy IDs (including surrounding
    // whitespace) must never be normalized into a different record identity.
    if focus.id.is_empty() {
        return Err("Record identity must not be empty.".into());
    }
    if !(1..=MAX_PAGE_SIZE).contains(&limit) {
        return Err(format!("Connection page limit must be 1–{MAX_PAGE_SIZE}."));
    }
    let catalog = Catalog::new(campaign);
    let record = catalog.describe(focus);
    let record_bytes = serde_json::to_vec(&record)
        .map_err(|error| error.to_string())?
        .len();
    let remaining_bytes = MAX_PAGE_BYTES
        .checked_sub(ENVELOPE_RESERVE)
        .and_then(|budget| budget.checked_sub(record_bytes))
        .ok_or("Exact record identity exceeds the connection response byte budget.")?;
    let mut collector = Collector {
        catalog: &catalog,
        focus,
        direction,
        offset,
        limit,
        total: 0,
        edges: Vec::with_capacity(limit),
        remaining_bytes,
        page_full: false,
        oversized_edge: false,
        note_mentions_only,
    };
    collect(campaign, &mut collector);
    if collector.oversized_edge {
        return Err(
            "Exact relationship identities exceed the connection response byte budget.".into(),
        );
    }
    let next = offset.saturating_add(collector.edges.len());
    Ok(ConnectionPage {
        revision,
        record,
        offset,
        limit,
        total: collector.total,
        next_offset: (next < collector.total).then_some(next),
        edges: collector.edges,
    })
}

pub(super) fn backlinks(
    campaign: &Campaign,
    revision: u64,
    query: BacklinkQuery,
) -> Result<ConnectionPage, String> {
    page(
        campaign,
        revision,
        Endpoint::new(query.kind, &query.target_id),
        Direction::Incoming,
        query.offset,
        query.limit,
        query.note_mentions_only,
    )
}

pub(super) fn references(
    campaign: &Campaign,
    revision: u64,
    query: ReferenceQuery,
) -> Result<ConnectionPage, String> {
    page(
        campaign,
        revision,
        Endpoint::new(query.kind, &query.source_id),
        Direction::Outgoing,
        query.offset,
        query.limit,
        query.note_mentions_only,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::NpcRelationship;
    use serde_json::{json, Value};

    fn link(target: &str, label: &str) -> NpcRelationship {
        NpcRelationship {
            target_id: target.into(),
            label: label.into(),
        }
    }

    fn fixture() -> Campaign {
        let mut campaign: Campaign = serde_json::from_value(json!({
            "format":"ttrpg-campaign","schemaVersion":1,"id":"fixture","name":"Fixture",
            "createdAt":"2026-12-05","updatedAt":"2026-12-05","workspace":null,"section":null,
            "sidebar":{"width":256,"open":true},
            "npcs":[
                {"id":"shared","name":"Same","notes":[{"type":"p","children":[{"text":"PRIVATE_NOTE"}]}]},
                {"id":"npc-b","name":"Same","notes":[{"type":"p","children":[{"text":""}]}]},
                {"id":" spaced ","name":"Whitespace ID","notes":[{"type":"p","children":[{"text":""}]}]}
            ],
            "locations":[
                {"id":"shared","name":"Same","image":null,"publicDescription":"","gmNotes":"PRIVATE_LOCATION_NOTE"},
                {"id":"child","name":"Child","parentId":"shared","image":null,"publicDescription":"","gmNotes":""}
            ],
            "factions":[{"id":"shared","name":"Same","image":null,"description":"","gmNotes":"PRIVATE_FACTION_NOTE"}],
            "items":[{"id":"item","name":"Rope","image":null,"description":"","gmNotes":"PRIVATE_ITEM_NOTE","values":{}}],
            "threads":[{"id":"thread","title":"Thread","status":"idea","playerReminder":"","origin":"","sourceLabel":"",
                "currentSituation":[{"type":"p","children":[{"text":"PRIVATE_THREAD_NOTE"}]}],
                "gmPossibilities":[{"type":"p","children":[{"text":""}]}],
                "people":[{"targetId":"shared","label":"Witness"},{"targetId":"missing-npc","label":"Unavailable"}],
                "locations":[{"targetId":"shared","label":"Clue"}],"factions":[{"targetId":"shared","label":"Rivals"}]}],
            "sessions":[{"id":"session","title":"Session","number":1,
                "links":[{"kind":"npc","targetId":"shared","label":"NPC reference"},{"kind":"item","targetId":"item","label":"Borrowed"}],
                "beats":[
                    {"id":"direct-beat","status":"planned","place":{"kind":"location","locationId":"shared"}},
                    {"id":"pin-beat","status":"planned","place":{"kind":"pin","mapId":"map-a","pinId":"pin"}},
                    {"id":"missing-beat","status":"planned","place":{"kind":"pin","mapId":"map-b","pinId":"pin"}}
                ],
                "visits":[
                    {"id":"visit-a","locationId":"shared","pin":{"mapId":"map-a","pinId":"pin"},"note":"PRIVATE_VISIT_NOTE"},
                    {"id":"visit-b","locationId":"shared","pin":{"mapId":"missing-map","pinId":"pin"},"note":""}
                ]}],
            "maps":[
                {"id":"map-a","name":"Map A","kind":"City","image":{"type":"img","url":"data:image/png;base64,PRIVATE_ART"},"width":1,"height":1,
                 "locationIds":["shared"],"party":null,
                 "pins":[
                    {"id":"pin","x":0.2,"y":0.3,"locationId":"shared","label":"PRIVATE_PIN_LABEL","destinationMapId":"map-b"},
                    {"id":"pin-2","x":0.3,"y":0.5,"locationId":"shared","label":"","destinationMapId":null}
                 ],"tokens":[
                    {"id":"npc-token","sourceKind":"npc","sourceId":"shared","x":0.2,"y":0.2},
                    {"id":"creature-token","sourceKind":"creature","sourceId":"shared","x":0.3,"y":0.3}
                 ]},
                {"id":"map-b","name":"Map B","kind":"City","image":{"type":"img","url":"data:image/png;base64,PRIVATE_ART"},"width":1,"height":1,"locationIds":[],"party":null,"pins":[]}
            ],
            "creatureDefinitions":[{"id":"definition","sourceId":"source","sourceVersion":"v1","name":"Definition","statblock":{"fieldSetId":"dnd-5.5e","fieldSetVersion":1,"data":{"secret":"PRIVATE_STATBLOCK"}}}],
            "creatureInstances":[{"id":"shared","definitionId":"definition","sourceId":"source","sourceVersion":"v1","name":"Same","notes":"PRIVATE_CREATURE_NOTE","statblock":{"fieldSetId":"dnd-5.5e","fieldSetVersion":1,"data":{}}}]
        })).unwrap();
        campaign.npcs[0].presentation.relationships = vec![link("npc-b", "Forward")];
        campaign.npcs[0].presentation.locations = vec![link("shared", "NPC location ownership")];
        campaign.npcs[0].presentation.factions =
            vec![super::super::faction_relationships::Affiliation {
                target_id: "shared".into(),
                label: "Member".into(),
                classification: None,
            }];
        campaign.npcs[1].presentation.relationships = vec![
            link("shared", "Reverse independent"),
            link(" spaced ", "Exact ID"),
        ];
        campaign.locations[0].associated_npcs = vec![link("shared", "Location association")];
        campaign.locations[0].associated_factions = vec![link("shared", "Associated faction")];
        campaign
    }

    fn incoming(campaign: &Campaign, kind: &str, id: &str) -> ConnectionPage {
        backlinks(
            campaign,
            42,
            serde_json::from_value(json!({"kind":kind,"targetId":id})).unwrap(),
        )
        .unwrap()
    }

    fn outgoing(campaign: &Campaign, kind: &str, id: &str) -> ConnectionPage {
        references(
            campaign,
            42,
            serde_json::from_value(json!({"kind":kind,"sourceId":id})).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn repeated_long_names_labels_and_exact_ids_are_bounded() {
        let mut campaign = fixture();
        assert_eq!(
            display_summary(&("😀".repeat(128) + "x")),
            ("😀".repeat(128), true)
        );
        campaign.npcs[0].name = "\u{0000}".repeat(10_000);
        campaign.npcs[0].presentation.relationships = (0..MAX_PAGE_SIZE)
            .map(|index| link(&format!("target-{index}"), &"\u{0000}".repeat(2048)))
            .collect();
        let query = || {
            serde_json::from_value(json!({
                "kind":"npc","sourceId":"shared","limit":MAX_PAGE_SIZE
            }))
            .unwrap()
        };
        let page = references(&campaign, 42, query()).unwrap();
        assert!(page.record.name_truncated);
        assert_eq!(page.record.name.as_ref().unwrap().len(), MAX_DISPLAY_BYTES);
        assert!(page
            .edges
            .iter()
            .all(|edge| edge.source.name_truncated && edge.label_truncated));
        assert!(serde_json::to_vec(&page).unwrap().len() <= MAX_PAGE_BYTES);
        assert!(page.next_offset.is_some());
        let next = references(&campaign, 42, serde_json::from_value(json!({
            "kind":"npc","sourceId":"shared","offset":page.next_offset.unwrap(),"limit":MAX_PAGE_SIZE
        })).unwrap()).unwrap();
        assert_eq!(page.revision, next.revision);
        assert_eq!(
            next.edges[0].target.id,
            format!("target-{}", page.edges.len())
        );
        // An exact ID that cannot fit must cause an explicit error, never
        // truncation or a nonadvancing continuation page.
        campaign.npcs[0].presentation.relationships = vec![link(&"x".repeat(MAX_PAGE_BYTES), "")];
        assert!(references(&campaign, 42, query()).is_err());
    }

    #[test]
    fn directional_edges_distinguish_kind_identity_and_owned_labels() {
        let campaign = fixture();
        let npc = incoming(&campaign, "npc", "shared");
        assert_eq!(npc.record.name.as_deref(), Some("Same"));
        assert!(npc.record.available);
        assert_eq!(npc.total, 5);
        assert_eq!(
            npc.edges
                .iter()
                .map(|edge| edge.relation)
                .collect::<Vec<_>>(),
            vec![
                Relation::NpcRelationship,
                Relation::LocationNpcAssociation,
                Relation::ThreadPerson,
                Relation::SessionLink,
                Relation::MapToken,
            ]
        );
        assert_eq!(npc.edges[0].source.id, "npc-b");
        assert_eq!(npc.edges[0].label.as_deref(), Some("Reverse independent"));
        assert_eq!(npc.edges[1].source.kind, RecordKind::Location);
        assert_eq!(npc.edges[1].label.as_deref(), Some("Location association"));
        let outgoing = outgoing(&campaign, "npc", "shared");
        assert_eq!(outgoing.total, 3);
        assert_eq!(outgoing.edges[0].target.id, "npc-b");
        assert_eq!(outgoing.edges[0].label.as_deref(), Some("Forward"));
        assert_eq!(outgoing.edges[1].target.kind, RecordKind::Location);
        assert_eq!(
            outgoing.edges[1].label.as_deref(),
            Some("NPC location ownership")
        );
        assert_eq!(outgoing.edges[2].target.kind, RecordKind::Faction);
        let creature = incoming(&campaign, "creatureInstance", "shared");
        assert_eq!(creature.total, 1);
        assert_eq!(
            creature.edges[0].context,
            Some(Context::MapToken {
                map_id: "map-a".into(),
                token_id: "creature-token".into()
            })
        );
        assert_eq!(
            incoming(&campaign, "creatureDefinition", "definition").edges[0].relation,
            Relation::CreatureInstanceDefinition
        );
        assert_eq!(incoming(&campaign, "npc", " spaced ").total, 1);
        let wrong = incoming(&campaign, "npc", "spaced");
        assert!(!wrong.record.available);
        assert_eq!(wrong.total, 0);
    }

    #[test]
    fn map_and_session_context_keeps_repeated_placements_and_exact_pin_provenance() {
        let campaign = fixture();
        let location = incoming(&campaign, "location", "shared");
        assert_eq!(
            location
                .edges
                .iter()
                .map(|edge| edge.relation)
                .collect::<Vec<_>>(),
            vec![
                Relation::NpcLocation,
                Relation::LocationParent,
                Relation::ThreadLocation,
                Relation::SessionBeatLocation,
                Relation::SessionVisitLocation,
                Relation::SessionVisitLocation,
                Relation::MapAttachment,
                Relation::MapPinLocation,
                Relation::MapPinLocation
            ]
        );
        let map_a = incoming(&campaign, "map", "map-a");
        assert_eq!(map_a.total, 2);
        assert_eq!(
            map_a.edges[0].context,
            Some(Context::SessionBeatPin {
                session_id: "session".into(),
                beat_id: "pin-beat".into(),
                map_id: "map-a".into(),
                pin_id: "pin".into(),
                pin_available: true
            })
        );
        assert_eq!(
            map_a.edges[1].context,
            Some(Context::SessionVisitPin {
                session_id: "session".into(),
                visit_id: "visit-a".into(),
                map_id: "map-a".into(),
                pin_id: "pin".into(),
                pin_available: true
            })
        );
        let map_b = incoming(&campaign, "map", "map-b");
        assert!(map_b.record.available);
        assert_eq!(map_b.total, 2);
        assert_eq!(
            map_b.edges[0].context,
            Some(Context::SessionBeatPin {
                session_id: "session".into(),
                beat_id: "missing-beat".into(),
                map_id: "map-b".into(),
                pin_id: "pin".into(),
                pin_available: false
            })
        );
        assert_eq!(map_b.edges[1].relation, Relation::MapPinDestination);
        let missing = incoming(&campaign, "map", "missing-map");
        assert!(!missing.record.available);
        assert_eq!(missing.total, 1);
        assert_eq!(
            missing.edges[0].context,
            Some(Context::SessionVisitPin {
                session_id: "session".into(),
                visit_id: "visit-b".into(),
                map_id: "missing-map".into(),
                pin_id: "pin".into(),
                pin_available: false
            })
        );
        // Moving/relinking the current pin must not reassign the recorded visit.
        let mut edited = campaign.clone();
        edited.maps[0].pins[0].location_id = "child".into();
        assert_eq!(incoming(&edited, "map", "map-a"), map_a);
        let after = incoming(&edited, "location", "shared");
        assert_eq!(
            after
                .edges
                .iter()
                .filter(|edge| edge.relation == Relation::SessionVisitLocation)
                .count(),
            2
        );
        assert_eq!(after.total, location.total - 1);
    }

    #[test]
    fn missing_records_and_renames_resolve_without_rewriting_authored_links() {
        let mut campaign = fixture();
        let before = serde_json::to_value(&campaign).unwrap();
        let missing = incoming(&campaign, "npc", "missing-npc");
        assert_eq!(missing.record.name, None);
        assert!(!missing.record.available);
        assert_eq!(missing.total, 1);
        assert_eq!(missing.edges[0].label.as_deref(), Some("Unavailable"));
        assert_eq!(serde_json::to_value(&campaign).unwrap(), before);
        campaign.npcs[0].name = "Renamed".into();
        let npc = incoming(&campaign, "npc", "shared");
        assert_eq!(npc.record.name.as_deref(), Some("Renamed"));
        assert!(npc
            .edges
            .iter()
            .all(|edge| edge.target.name.as_deref() == Some("Renamed")));
        assert_eq!(npc.edges[0].label.as_deref(), Some("Reverse independent"));
        campaign.items.clear();
        let item = incoming(&campaign, "item", "item");
        assert!(!item.record.available);
        assert_eq!(item.total, 1);
        assert_eq!(item.edges[0].label.as_deref(), Some("Borrowed"));
        assert_eq!(outgoing(&campaign, "item", "item").total, 0);
    }

    #[test]
    fn pagination_is_bounded_deterministic_and_contains_no_dossiers() {
        let campaign = fixture();
        let before = serde_json::to_value(&campaign).unwrap();
        let all = incoming(&campaign, "location", "shared");
        let mut seen = Vec::new();
        let mut offset = 0;
        loop {
            let page = backlinks(
                &campaign,
                42,
                serde_json::from_value(
                    json!({"kind":"location","targetId":"shared","offset":offset,"limit":2}),
                )
                .unwrap(),
            )
            .unwrap();
            assert_eq!(page.total, all.total);
            assert_eq!(page.revision, 42);
            assert!(page.edges.len() <= 2);
            seen.extend(page.edges);
            let Some(next) = page.next_offset else {
                break;
            };
            assert!(next > offset);
            offset = next;
        }
        assert_eq!(seen, all.edges);
        let beyond = backlinks(
            &campaign,
            42,
            BacklinkQuery {
                note_mentions_only: false,
                kind: RecordKind::Location,
                target_id: "shared".into(),
                offset: usize::MAX,
                limit: MAX_PAGE_SIZE,
            },
        )
        .unwrap();
        assert!(beyond.edges.is_empty());
        assert_eq!(beyond.next_offset, None);
        for kind in [
            "npc",
            "location",
            "faction",
            "thread",
            "item",
            "session",
            "map",
            "creatureDefinition",
            "creatureInstance",
        ] {
            for id in [
                "shared",
                "thread",
                "item",
                "session",
                "map-a",
                "map-b",
                "definition",
            ] {
                let result = serde_json::to_string(&outgoing(&campaign, kind, id)).unwrap();
                assert!(
                    !result.contains("PRIVATE_"),
                    "private dossier content in {kind}/{id}: {result}"
                );
            }
        }
        assert_eq!(serde_json::to_value(&campaign).unwrap(), before);
    }

    #[test]
    fn exact_nonempty_legacy_whitespace_id_is_resolvable() {
        let mut campaign = fixture();
        campaign.npcs[0].id = " ".into();
        let page = outgoing(&campaign, "npc", " ");
        assert_eq!(page.record.id, " ");
        assert!(page.record.available);
        assert_eq!(page.record.name.as_deref(), Some("Same"));
    }

    #[test]
    fn malformed_queries_are_rejected_before_projection() {
        let campaign = fixture();
        for limit in [0, MAX_PAGE_SIZE + 1] {
            assert!(backlinks(
                &campaign,
                42,
                BacklinkQuery {
                    note_mentions_only: false,
                    kind: RecordKind::Npc,
                    target_id: "shared".into(),
                    offset: 0,
                    limit
                }
            )
            .is_err());
        }
        assert!(references(
            &campaign,
            42,
            ReferenceQuery {
                note_mentions_only: false,
                kind: RecordKind::Npc,
                source_id: "".into(),
                offset: 0,
                limit: 1
            }
        )
        .is_err());
        for invalid in [
            json!({"kind":"pin","targetId":"pin"}),
            json!({"kind":"npc","targetId":"shared","includeNotes":true}),
        ] {
            assert!(serde_json::from_value::<BacklinkQuery>(invalid).is_err());
        }
        let wire: Value = serde_json::to_value(incoming(&campaign, "npc", "missing-npc")).unwrap();
        assert_eq!(
            wire["record"],
            json!({"kind":"npc","id":"missing-npc","available":false,"name":null,"nameTruncated":false,"archived":false})
        );
    }
}
