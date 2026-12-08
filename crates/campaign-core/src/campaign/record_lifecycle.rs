//! GM-owned record lifecycle. Archiving preserves the record and all authored
//! historical references; permanent deletion removes operational placements,
//! not related entities or historical records. No asset files are deleted here.
use super::{
    history::{RecordChange, RecordKind as HistoryKind, RecordTarget},
    party_knowledge::{KnowledgeKind, KnowledgeState, KnowledgeTarget},
    record_connections::RecordKind,
    Campaign,
};
use schemars::JsonSchema;
use serde::{de, Deserialize, Deserializer, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RecordIdentity {
    pub kind: RecordKind,
    pub id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum RecordStatus {
    Active,
    Archived,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RecordLifecycle {
    #[serde(default, deserialize_with = "unique_archived")]
    archived: Vec<RecordIdentity>,
}

fn rank(kind: RecordKind) -> u8 {
    match kind {
        RecordKind::Npc => 0,
        RecordKind::Location => 1,
        RecordKind::Faction => 2,
        RecordKind::Thread => 3,
        RecordKind::Item => 4,
        RecordKind::Session => 5,
        RecordKind::Map => 6,
        RecordKind::CreatureDefinition => 7,
        RecordKind::CreatureInstance => 8,
        RecordKind::Scene => 9,
    }
}

fn canonicalize(records: &mut [RecordIdentity]) {
    records.sort_unstable_by(|a, b| rank(a.kind).cmp(&rank(b.kind)).then(a.id.cmp(&b.id)));
}

fn unique_archived<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<RecordIdentity>, D::Error> {
    let mut records = Vec::<RecordIdentity>::deserialize(d)?;
    let mut seen = HashSet::with_capacity(records.len());
    for record in &records {
        if record.id.is_empty() || !seen.insert((record.kind, record.id.as_str())) {
            return Err(de::Error::custom(
                "Archived record IDs must be nonempty and unique per kind.",
            ));
        }
    }
    canonicalize(&mut records);
    Ok(records)
}

pub(super) fn record_name<'a>(
    campaign: &'a Campaign,
    kind: RecordKind,
    id: &str,
) -> Option<&'a str> {
    macro_rules! name {
        ($list:ident, $field:ident) => {
            campaign
                .$list
                .iter()
                .find(|record| record.id == id)
                .map(|record| record.$field.as_str())
        };
    }
    match kind {
        RecordKind::Npc => name!(npcs, name),
        RecordKind::Location => name!(locations, name),
        RecordKind::Faction => name!(factions, name),
        RecordKind::Thread => name!(threads, title),
        RecordKind::Item => name!(items, name),
        RecordKind::Session => name!(sessions, title),
        RecordKind::Map => name!(maps, name),
        RecordKind::CreatureDefinition => name!(creature_definitions, name),
        RecordKind::CreatureInstance => name!(creature_instances, name),
        RecordKind::Scene => name!(scenes, name),
    }
}

impl RecordLifecycle {
    pub(super) fn is_archived(&self, kind: RecordKind, id: &str) -> bool {
        self.archived
            .binary_search_by(|entry| {
                rank(entry.kind)
                    .cmp(&rank(kind))
                    .then(entry.id.as_str().cmp(id))
            })
            .is_ok()
    }

    #[cfg(any(test, feature = "legacy-sqlite"))]
    pub(super) fn is_empty(&self) -> bool {
        self.archived.is_empty()
    }

    pub(super) fn validate(&self, campaign: &Campaign) -> Result<(), String> {
        for record in self.archived() {
            if record_name(campaign, record.kind, &record.id).is_none() {
                return Err("Archived identity does not reference an existing record.".into());
            }
        }
        Ok(())
    }

    pub(super) fn status(
        &self,
        campaign: &Campaign,
        target: &RecordIdentity,
    ) -> Result<RecordStatus, String> {
        record_name(campaign, target.kind, &target.id).ok_or("Record not found.")?;
        Ok(if self.is_archived(target.kind, &target.id) {
            RecordStatus::Archived
        } else {
            RecordStatus::Active
        })
    }

    /// No-op safe and kind-qualified. Archive and restore never mutate
    /// campaign data, knowledge, map placements or relationships.
    pub(super) fn set(
        &mut self,
        campaign: &Campaign,
        target: &RecordIdentity,
        status: RecordStatus,
    ) -> Result<bool, String> {
        if self.status(campaign, target)? == status {
            return Ok(false);
        }
        match status {
            RecordStatus::Archived => {
                self.archived.push(target.clone());
                canonicalize(&mut self.archived);
            }
            RecordStatus::Active => self.forget(target),
        }
        Ok(true)
    }

    /// Call only after an authoritative permanent deletion is accepted.
    /// The owning Session includes this sidecar change in compound history.
    pub(super) fn forget(&mut self, target: &RecordIdentity) {
        self.archived.retain(|entry| entry != target);
    }

    pub(super) fn require_active(&self, kind: RecordKind, id: &str) -> Result<(), String> {
        if self.is_archived(kind, id) {
            return Err("Record is archived. Restore it before editing or using it in a new active selection.".into());
        }
        Ok(())
    }

    pub(super) fn archived(&self) -> &[RecordIdentity] {
        &self.archived
    }
}

const MAX_PAGE_SIZE: usize = 256;
const MAX_PAGE_BYTES: usize = 1024 * 1024;
const MAX_DISPLAY_BYTES: usize = 512;

fn default_page_size() -> usize {
    100
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct LifecycleList {
    pub kind: Option<RecordKind>,
    pub status: Option<RecordStatus>,
    #[serde(default)]
    pub offset: usize,
    #[serde(default = "default_page_size")]
    pub limit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct LifecycleSummary {
    pub target: RecordIdentity,
    pub name: String,
    pub name_truncated: bool,
    pub status: RecordStatus,
}

fn summary(
    lifecycle: &RecordLifecycle,
    kind: RecordKind,
    id: &str,
    name: &str,
) -> LifecycleSummary {
    let mut end = name.len().min(MAX_DISPLAY_BYTES);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    LifecycleSummary {
        target: RecordIdentity {
            kind,
            id: id.into(),
        },
        name: name[..end].into(),
        name_truncated: end != name.len(),
        status: if lifecycle.is_archived(kind, id) {
            RecordStatus::Archived
        } else {
            RecordStatus::Active
        },
    }
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct LifecyclePage {
    pub revision: u64,
    pub offset: usize,
    pub limit: usize,
    pub total: usize,
    pub next_offset: Option<usize>,
    pub records: Vec<LifecycleSummary>,
}

impl RecordLifecycle {
    pub(super) fn describe(
        &self,
        campaign: &Campaign,
        target: &RecordIdentity,
    ) -> Result<LifecycleSummary, String> {
        let name = record_name(campaign, target.kind, &target.id).ok_or("Record not found.")?;
        let record = summary(self, target.kind, &target.id, name);
        if serde_json::to_vec(&record)
            .map_err(|error| error.to_string())?
            .len()
            > MAX_PAGE_BYTES - 512
        {
            return Err("Exact record identity exceeds response byte budget.".into());
        }
        Ok(record)
    }

    /// Stable kind + collection order, independent of mutable names. Clients
    /// must restart pagination if the returned revision changes between pages.
    pub(super) fn list(
        &self,
        campaign: &Campaign,
        revision: u64,
        query: LifecycleList,
    ) -> Result<LifecyclePage, String> {
        if !(1..=MAX_PAGE_SIZE).contains(&query.limit) {
            return Err(format!("Lifecycle page limit must be 1–{MAX_PAGE_SIZE}."));
        }
        let mut records = Vec::with_capacity(query.limit);
        let mut total = 0usize;
        let mut remaining = MAX_PAGE_BYTES - 512;
        let mut stopped = false;
        let mut add = |kind: RecordKind, id: &str, name: &str| -> Result<(), String> {
            if query.kind.is_some_and(|expected| kind != expected) {
                return Ok(());
            }
            let status = if self.is_archived(kind, id) {
                RecordStatus::Archived
            } else {
                RecordStatus::Active
            };
            if query.status.is_some_and(|expected| status != expected) {
                return Ok(());
            }
            let index = total;
            total += 1;
            if stopped || index < query.offset || records.len() == query.limit {
                return Ok(());
            }
            let record = summary(self, kind, id, name);
            let bytes = serde_json::to_vec(&record)
                .map_err(|error| error.to_string())?
                .len()
                .saturating_add(1);
            if bytes > remaining {
                if records.is_empty() {
                    return Err("Exact record identity exceeds response byte budget.".into());
                }
                stopped = true;
                return Ok(());
            }
            remaining -= bytes;
            records.push(record);
            Ok(())
        };
        macro_rules! visit {
            ($list:ident, $kind:ident, $name:ident) => {
                for record in &campaign.$list {
                    add(RecordKind::$kind, &record.id, &record.$name)?;
                }
            };
        }
        visit!(npcs, Npc, name);
        visit!(locations, Location, name);
        visit!(factions, Faction, name);
        visit!(threads, Thread, title);
        visit!(items, Item, name);
        visit!(sessions, Session, title);
        visit!(maps, Map, name);
        visit!(creature_definitions, CreatureDefinition, name);
        visit!(creature_instances, CreatureInstance, name);
        visit!(scenes, Scene, name);
        let next = query.offset.saturating_add(records.len());
        Ok(LifecyclePage {
            revision,
            offset: query.offset,
            limit: query.limit,
            total,
            next_offset: (next < total).then_some(next),
            records,
        })
    }
}

/// A saved archive or permanent removal narrows what may be newly exposed.
/// Record identities, not counts or names, detect delete+create in one save.
pub(super) fn destructive_change(before: &Campaign, after: &Campaign) -> bool {
    if after
        .record_lifecycle
        .archived()
        .iter()
        .any(|target| !before.record_lifecycle.is_archived(target.kind, &target.id))
    {
        return true;
    }
    macro_rules! removed {
        ($list:ident) => {{
            let previous = &before.$list;
            let current = &after.$list;
            if previous.len() > current.len() {
                true
            } else if previous.iter().zip(current).all(|(a, b)| a.id == b.id) {
                false
            } else {
                let ids: HashSet<_> = current.iter().map(|record| record.id.as_str()).collect();
                previous
                    .iter()
                    .any(|record| !ids.contains(record.id.as_str()))
            }
        }};
    }
    removed!(npcs)
        || removed!(locations)
        || removed!(factions)
        || removed!(threads)
        || removed!(items)
        || removed!(sessions)
        || removed!(maps)
        || removed!(creature_definitions)
        || removed!(creature_instances)
        || removed!(scenes)
}

/// Exact identity and explicit confirmation. Expected campaign revision is
/// checked by the owning Session; names are display-only, never identity.
/// This is an undoable destructive edit, not a privacy purge: history and
/// existing backups may contain the removed record.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct DeleteConfirmation {
    pub target: RecordIdentity,
    pub confirmed: bool,
}

pub(super) fn validate_confirmation(
    campaign: &Campaign,
    target: &RecordIdentity,
    confirmation: &DeleteConfirmation,
) -> Result<(), String> {
    record_name(campaign, target.kind, &target.id).ok_or("Record not found.")?;
    if &confirmation.target != target || !confirmation.confirmed {
        return Err(
            "Confirmation does not identify the current record. Review the deletion preview again."
                .into(),
        );
    }
    Ok(())
}

/// Only operational references are removed. Historical links and notes remain
/// unchanged; counts describe precisely the cleanup that is planned.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct DeleteImpact {
    pub detached_children: usize,
    pub map_attachments_removed: usize,
    pub map_pins_removed: usize,
    pub map_tokens_removed: usize,
    pub incoming_map_shortcuts_cleared: usize,
    /// Pin identities whose public overrides are reset (whether or not an
    /// override was present): removed pins or changed destination shortcuts.
    pub pin_visibility_targets_reset: usize,
    /// Token identities removed with their visibility overrides.
    pub token_visibility_targets_reset: usize,
    pub knowledge_membership_removed: bool,
}

pub(super) fn delete_impact(
    campaign: &Campaign,
    target: &RecordIdentity,
) -> Result<DeleteImpact, String> {
    record_name(campaign, target.kind, &target.id).ok_or("Record not found.")?;
    let mut impact = DeleteImpact::default();
    match target.kind {
        RecordKind::Location => {
            impact.detached_children = campaign
                .locations
                .iter()
                .filter(|record| record.parent_id.as_deref() == Some(target.id.as_str()))
                .count();
            for map in &campaign.maps {
                impact.map_attachments_removed += map
                    .location_ids
                    .iter()
                    .filter(|id| *id == &target.id)
                    .count();
                impact.map_pins_removed += map
                    .pins
                    .iter()
                    .filter(|pin| pin.location_id == target.id)
                    .count();
            }
        }
        RecordKind::Map => {
            for map in &campaign.maps {
                if map.id == target.id {
                    impact.map_attachments_removed += map.location_ids.len();
                    impact.map_pins_removed += map.pins.len();
                    impact.map_tokens_removed += map.tokens.len();
                } else {
                    impact.incoming_map_shortcuts_cleared += map
                        .pins
                        .iter()
                        .filter(|pin| pin.destination_map_id.as_deref() == Some(target.id.as_str()))
                        .count();
                }
            }
        }
        RecordKind::Npc | RecordKind::CreatureInstance => {
            let kind = if target.kind == RecordKind::Npc {
                "npc"
            } else {
                "creature"
            };
            impact.map_tokens_removed = campaign
                .maps
                .iter()
                .flat_map(|map| &map.tokens)
                .filter(|token| token.source_kind == kind && token.source_id == target.id)
                .count();
        }
        _ => {}
    }
    impact.pin_visibility_targets_reset =
        impact.map_pins_removed + impact.incoming_map_shortcuts_cleared;
    impact.token_visibility_targets_reset = impact.map_tokens_removed;
    if let Some(kind) = knowledge_kind(target.kind) {
        impact.knowledge_membership_removed = campaign.party_knowledge.is_known(
            campaign,
            &KnowledgeTarget {
                kind,
                id: target.id.clone(),
            },
        );
    }
    Ok(impact)
}

fn knowledge_kind(kind: RecordKind) -> Option<KnowledgeKind> {
    match kind {
        RecordKind::Npc => Some(KnowledgeKind::Npc),
        RecordKind::Faction => Some(KnowledgeKind::Faction),
        _ => None,
    }
}

/// Side-effect-free deletion plan. Lifecycle removal itself is performed by
/// the caller after planning (needed for validation of the candidate), and is
/// included with these record changes in a single history entry.
pub(super) struct DeletePlan {
    pub campaign: Campaign,
    pub changes: Vec<RecordChange>,
    pub impact: DeleteImpact,
}

fn value<T: Serialize>(value: &T) -> Result<serde_json::Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}

pub(super) fn plan_delete(
    campaign: &Campaign,
    target: &RecordIdentity,
) -> Result<DeletePlan, String> {
    let impact = delete_impact(campaign, target)?;
    let mut next = campaign.clone();
    let mut changes = Vec::new();
    if let Some(kind) = knowledge_kind(target.kind).filter(|_| impact.knowledge_membership_removed)
    {
        let mut knowledge = next.party_knowledge.clone();
        if knowledge
            .set(
                &mut next,
                &KnowledgeTarget {
                    kind,
                    id: target.id.clone(),
                },
                KnowledgeState::Unknown,
            )
            .map_err(|error| error.to_string())?
        {
            changes.push(RecordChange::update(
                RecordTarget::new(HistoryKind::PartyKnowledge, &campaign.id),
                value(&campaign.party_knowledge)?,
                value(&knowledge)?,
            ));
            next.party_knowledge = knowledge;
        }
    }
    macro_rules! remove {
        ($list:ident, $kind:ident) => {{
            let index = next
                .$list
                .iter()
                .position(|record| record.id == target.id)
                .ok_or("Record not found.")?;
            let removed = next.$list.remove(index);
            changes.push(RecordChange::delete(
                RecordTarget::new(HistoryKind::$kind, &target.id),
                value(&removed)?,
                Some(index),
            ));
        }};
    }
    match target.kind {
        RecordKind::Npc => remove!(npcs, Npc),
        RecordKind::Location => {
            remove!(locations, Location);
            for child in &mut next.locations {
                if child.parent_id.as_deref() == Some(target.id.as_str()) {
                    let before = value(child)?;
                    child.parent_id = None;
                    changes.push(RecordChange::update(
                        RecordTarget::new(HistoryKind::Location, &child.id),
                        before,
                        value(child)?,
                    ));
                }
            }
        }
        RecordKind::Faction => remove!(factions, Faction),
        RecordKind::Thread => remove!(threads, Thread),
        RecordKind::Item => remove!(items, Item),
        RecordKind::Session => remove!(sessions, Session),
        RecordKind::Map => remove!(maps, Map),
        RecordKind::CreatureDefinition => remove!(creature_definitions, CreatureDefinition),
        RecordKind::CreatureInstance => remove!(creature_instances, CreatureInstance),
        RecordKind::Scene => remove!(scenes, Scene),
    }
    for map in &mut next.maps {
        let changed = match target.kind {
            RecordKind::Location => {
                map.location_ids.contains(&target.id)
                    || map.pins.iter().any(|pin| pin.location_id == target.id)
            }
            RecordKind::Map => map
                .pins
                .iter()
                .any(|pin| pin.destination_map_id.as_deref() == Some(target.id.as_str())),
            RecordKind::Npc | RecordKind::CreatureInstance => {
                let kind = if target.kind == RecordKind::Npc {
                    "npc"
                } else {
                    "creature"
                };
                map.tokens
                    .iter()
                    .any(|token| token.source_kind == kind && token.source_id == target.id)
            }
            _ => false,
        };
        if !changed {
            continue;
        }
        let before = map.clone();
        match target.kind {
            RecordKind::Location => {
                map.location_ids.retain(|id| id != &target.id);
                map.pins.retain(|pin| pin.location_id != target.id);
            }
            RecordKind::Map => {
                for pin in &mut map.pins {
                    if pin.destination_map_id.as_deref() == Some(target.id.as_str()) {
                        pin.destination_map_id = None;
                    }
                }
            }
            RecordKind::Npc | RecordKind::CreatureInstance => {
                let kind = if target.kind == RecordKind::Npc {
                    "npc"
                } else {
                    "creature"
                };
                map.tokens
                    .retain(|token| token.source_kind != kind || token.source_id != target.id);
            }
            _ => continue,
        }
        let before_value = value(&before)?;
        map.visibility.retain_unchanged_placements(
            &before.pins,
            &map.pins,
            &before.tokens,
            &map.tokens,
            before.party.as_ref(),
            map.party.as_ref(),
        );
        changes.push(RecordChange::update(
            RecordTarget::new(HistoryKind::Map, &map.id),
            before_value,
            value(map)?,
        ));
    }
    Ok(DeletePlan {
        campaign: next,
        changes,
        impact,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn target(kind: RecordKind, id: &str) -> RecordIdentity {
        RecordIdentity {
            kind,
            id: id.into(),
        }
    }

    fn fixture() -> Campaign {
        serde_json::from_value(json!({
            "format":"ttrpg-campaign","schemaVersion":1,"id":"fixture","name":"Fixture",
            "createdAt":"2026-12-05","updatedAt":"2026-12-05","workspace":null,"section":null,
            "sidebar":{"width":256,"open":true},
            "partyKnowledge":{"npcIds":["shared"],"factionIds":["shared"]},
            "npcs":[{"id":"shared","name":"NPC","notes":[{"type":"p","children":[{"text":"Retain"}]}]}],
            "locations":[
                {"id":"shared","name":"Location","image":null,"publicDescription":"","gmNotes":""},
                {"id":"child","name":"Child","parentId":"shared","image":null,"publicDescription":"","gmNotes":""}
            ],
            "factions":[{"id":"shared","name":"Faction","image":null,"description":"","gmNotes":""}],
            "items":[{"id":"item","name":"Item","image":null,"description":"","gmNotes":"","values":{}}],
            "threads":[{"id":"thread","title":"Thread","status":"idea","playerReminder":"","origin":"","sourceLabel":"",
                "currentSituation":[{"type":"p","children":[{"text":""}]}],
                "gmPossibilities":[{"type":"p","children":[{"text":""}]}],
                "people":[{"targetId":"shared","label":"NPC witness"}],
                "locations":[{"targetId":"shared","label":"Location clue"}],"factions":[{"targetId":"shared","label":"Faction"}]}],
            "sessions":[{"id":"session","title":"Session","number":1,
                "whereLeftOff":[{"type":"p","children":[{"text":""}]}],
                "prep":[{"type":"p","children":[{"text":""}]}],
                "happened":[{"type":"p","children":[{"text":""}]}],
                "summary":[{"type":"p","children":[{"text":""}]}],
                "links":[{"kind":"npc","targetId":"shared","label":"NPC reference"},{"kind":"item","targetId":"item","label":"Borrowed"}],
                "beats":[{"id":"direct","status":"planned","notes":[{"type":"p","children":[{"text":""}]}],"place":{"kind":"location","locationId":"shared"}}],
                "visits":[{"id":"visit","locationId":"shared","pin":{"mapId":"map-a","pinId":"pin"},"note":"Historical"}]}],
            "maps":[
                {"id":"map-a","name":"Map A","kind":"City","image":{"type":"img","url":"data:image/png;base64,AAAA"},"width":1,"height":1,
                 "locationIds":["shared"],"party":null,
                 "pins":[{"id":"pin","x":0.2,"y":0.3,"locationId":"shared","label":"Pin","destinationMapId":"map-b"}],
                 "tokens":[{"id":"npc-token","sourceKind":"npc","sourceId":"shared","x":0.2,"y":0.2},
                           {"id":"creature-token","sourceKind":"creature","sourceId":"shared","x":0.3,"y":0.3}]},
                {"id":"map-b","name":"Map B","kind":"City","image":{"type":"img","url":"data:image/png;base64,AAAA"},"width":1,"height":1,"locationIds":[],"party":null,"pins":[]}
            ],
            "creatureDefinitions":[{"id":"definition","sourceId":"source","sourceVersion":"v1","name":"Definition","statblock":{"fieldSetId":"dnd-5.5e","fieldSetVersion":1,"data":{}}}],
            "creatureInstances":[{"id":"shared","definitionId":"definition","sourceId":"source","sourceVersion":"v1","name":"Creature","statblock":{"fieldSetId":"dnd-5.5e","fieldSetVersion":1,"data":{}}}]
        })).unwrap()
    }

    #[test]
    fn archive_is_kind_qualified_noop_safe_and_roundtrips() {
        let campaign = fixture();
        let original = value(&campaign).unwrap();
        let npc = target(RecordKind::Npc, "shared");
        let location = target(RecordKind::Location, "shared");
        let mut lifecycle = RecordLifecycle::default();
        assert!(lifecycle
            .set(&campaign, &npc, RecordStatus::Archived)
            .unwrap());
        assert!(!lifecycle
            .set(&campaign, &npc, RecordStatus::Archived)
            .unwrap());
        assert_eq!(
            lifecycle.status(&campaign, &location).unwrap(),
            RecordStatus::Active
        );
        assert!(lifecycle.require_active(npc.kind, &npc.id).is_err());
        assert!(lifecycle
            .require_active(location.kind, &location.id)
            .is_ok());
        assert!(lifecycle
            .set(
                &campaign,
                &target(RecordKind::Npc, "missing"),
                RecordStatus::Archived
            )
            .is_err());
        lifecycle.validate(&campaign).unwrap();
        let reloaded: RecordLifecycle = serde_json::from_value(value(&lifecycle).unwrap()).unwrap();
        assert_eq!(reloaded, lifecycle);
        assert!(lifecycle
            .set(&campaign, &npc, RecordStatus::Active)
            .unwrap());
        assert!(lifecycle.is_empty());
        assert_eq!(value(&campaign).unwrap(), original);
    }

    #[test]
    fn legacy_nonempty_whitespace_npc_id_is_exact_and_roundtrips() {
        let mut campaign = fixture();
        let mut knowledge = campaign.party_knowledge.clone();
        knowledge
            .set(
                &mut campaign,
                &KnowledgeTarget {
                    kind: KnowledgeKind::Npc,
                    id: "shared".into(),
                },
                KnowledgeState::Unknown,
            )
            .unwrap();
        campaign.party_knowledge = knowledge;
        campaign.npcs[0].id = " ".into();
        let whitespace = target(RecordKind::Npc, " ");
        let mut lifecycle = RecordLifecycle::default();
        assert!(lifecycle
            .set(&campaign, &whitespace, RecordStatus::Archived)
            .unwrap());
        let reloaded: RecordLifecycle = serde_json::from_value(value(&lifecycle).unwrap()).unwrap();
        reloaded.validate(&campaign).unwrap();
        assert!(reloaded.is_archived(RecordKind::Npc, " "));
        assert!(!reloaded.is_archived(RecordKind::Npc, ""));
        let deletion = plan_delete(&campaign, &whitespace).unwrap();
        assert!(deletion.campaign.npcs.is_empty());
    }

    #[test]
    fn lifecycle_list_filters_status_and_kind_with_stable_pagination() {
        let campaign = fixture();
        let mut lifecycle = RecordLifecycle::default();
        let npc = target(RecordKind::Npc, "shared");
        let location = target(RecordKind::Location, "shared");
        lifecycle
            .set(&campaign, &location, RecordStatus::Archived)
            .unwrap();
        lifecycle
            .set(&campaign, &npc, RecordStatus::Archived)
            .unwrap();
        assert_eq!(lifecycle.archived(), &[npc.clone(), location.clone()]);
        let first = lifecycle
            .list(
                &campaign,
                7,
                LifecycleList {
                    kind: None,
                    status: Some(RecordStatus::Archived),
                    offset: 0,
                    limit: 1,
                },
            )
            .unwrap();
        assert_eq!(first.records[0].target, npc);
        assert_eq!(first.total, 2);
        assert_eq!(first.next_offset, Some(1));
        let second = lifecycle
            .list(
                &campaign,
                7,
                LifecycleList {
                    kind: None,
                    status: Some(RecordStatus::Archived),
                    offset: 1,
                    limit: 1,
                },
            )
            .unwrap();
        assert_eq!(second.records[0].target, location);
        assert_eq!(second.next_offset, None);
        assert_eq!(second.revision, first.revision);
        let active = lifecycle
            .list(
                &campaign,
                7,
                LifecycleList {
                    kind: Some(RecordKind::Location),
                    status: Some(RecordStatus::Active),
                    offset: 0,
                    limit: 100,
                },
            )
            .unwrap();
        assert_eq!(active.records.len(), 1);
        assert_eq!(active.records[0].target.id, "child");
        assert_eq!(
            lifecycle.describe(&campaign, &npc).unwrap().status,
            RecordStatus::Archived
        );
    }

    #[test]
    fn stored_archive_rejects_duplicate_and_dangling_ids() {
        assert!(serde_json::from_value::<RecordLifecycle>(
            json!({"archived":[{"kind":"npc","id":"same"},{"kind":"npc","id":"same"}]})
        )
        .is_err());
        assert!(serde_json::from_value::<RecordLifecycle>(
            json!({"archived":[{"kind":"npc","id":""}]})
        )
        .is_err());
        let loaded: RecordLifecycle =
            serde_json::from_value(json!({"archived":[{"kind":"npc","id":"missing"}]})).unwrap();
        assert!(loaded.validate(&fixture()).is_err());
    }

    #[test]
    fn delete_location_detaches_children_and_operational_map_data_but_preserves_history() {
        let campaign = fixture();
        let target = target(RecordKind::Location, "shared");
        let impact = delete_impact(&campaign, &target).unwrap();
        assert_eq!(impact.detached_children, 1);
        assert_eq!(impact.map_pins_removed, 1);
        assert_eq!(impact.pin_visibility_targets_reset, 1);
        assert_eq!(impact.map_attachments_removed, 1);
        let result = plan_delete(&campaign, &target).unwrap();
        assert_eq!(result.impact, impact);
        assert_eq!(result.changes.len(), 3);
        assert_eq!(result.campaign.locations.len(), 1);
        assert!(result.campaign.locations[0].parent_id.is_none());
        assert!(result.campaign.maps[0].pins.is_empty());
        assert!(result.campaign.maps[0].location_ids.is_empty());
        assert_eq!(result.campaign.maps[0].tokens.len(), 2);
        assert_eq!(
            value(&result.campaign.sessions).unwrap(),
            value(&campaign.sessions).unwrap()
        );
        assert_eq!(
            value(&result.campaign.threads).unwrap(),
            value(&campaign.threads).unwrap()
        );
        assert_eq!(campaign.locations.len(), 2);
    }

    #[test]
    fn deletion_is_kind_qualified_and_prunes_knowledge_only_for_that_kind() {
        let campaign = fixture();
        let npc = target(RecordKind::Npc, "shared");
        let result = plan_delete(&campaign, &npc).unwrap();
        assert!(result.impact.knowledge_membership_removed);
        assert_eq!(result.impact.map_tokens_removed, 1);
        assert_eq!(result.impact.token_visibility_targets_reset, 1);
        assert_eq!(result.campaign.maps[0].tokens[0].id, "creature-token");
        assert!(result.campaign.npcs.is_empty());
        assert_eq!(result.campaign.factions.len(), 1);
        result
            .campaign
            .party_knowledge
            .validate(&result.campaign)
            .unwrap();
        assert_eq!(
            value(&result.campaign.party_knowledge).unwrap(),
            json!({"npcIds":[],"factionIds":["shared"]})
        );
        assert_eq!(
            value(&result.campaign.sessions).unwrap(),
            value(&campaign.sessions).unwrap()
        );
        let definition = plan_delete(
            &campaign,
            &target(RecordKind::CreatureDefinition, "definition"),
        )
        .unwrap();
        assert_eq!(
            definition.campaign.creature_instances[0].definition_id,
            "definition"
        );
        let creature =
            plan_delete(&campaign, &target(RecordKind::CreatureInstance, "shared")).unwrap();
        assert_eq!(creature.campaign.maps[0].tokens[0].id, "npc-token");
    }

    #[test]
    fn map_deletion_clears_incoming_shortcut_and_confirmation_matches_identity() {
        let campaign = fixture();
        let map = target(RecordKind::Map, "map-b");
        let confirmation = DeleteConfirmation {
            target: map.clone(),
            confirmed: true,
        };
        validate_confirmation(&campaign, &map, &confirmation).unwrap();
        assert!(
            validate_confirmation(&campaign, &target(RecordKind::Map, "map-a"), &confirmation)
                .is_err()
        );
        assert!(validate_confirmation(
            &campaign,
            &map,
            &DeleteConfirmation {
                target: map.clone(),
                confirmed: false
            }
        )
        .is_err());
        let result = plan_delete(&campaign, &map).unwrap();
        assert_eq!(result.impact.incoming_map_shortcuts_cleared, 1);
        assert_eq!(result.impact.pin_visibility_targets_reset, 1);
        assert_eq!(result.campaign.maps.len(), 1);
        assert!(result.campaign.maps[0].pins[0].destination_map_id.is_none());
        assert_eq!(
            value(&result.campaign.sessions).unwrap(),
            value(&campaign.sessions).unwrap()
        );
    }
}
