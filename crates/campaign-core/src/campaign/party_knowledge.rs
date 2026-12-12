//! Persistent party knowledge, independent of explicit presentation and presence.
//!
//! NPC and faction membership belongs to a separate campaign-owned record, so
//! replacing an older NPC or faction dossier cannot reset it. Locations retain
//! their existing authored unknown/known/visited field as the single source of
//! truth for that kind. This module never changes presenter state or records a
//! session visit; the owning Session commits changes to campaign history.

use super::{Campaign, NpcImage};
use schemars::JsonSchema;
use serde::{de, Deserialize, Deserializer, Serialize};
use std::{collections::BTreeSet, fmt};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum KnowledgeKind {
    Npc,
    Location,
    Faction,
}

impl KnowledgeKind {
    fn label(self) -> &'static str {
        match self {
            Self::Npc => "NPC",
            Self::Location => "Location",
            Self::Faction => "Faction",
        }
    }
}

/// A stable, kind-qualified record identity. Display names are never keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct KnowledgeTarget {
    pub kind: KnowledgeKind,
    pub id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum KnowledgeState {
    #[default]
    Unknown,
    Known,
    /// Existing location classification, not evidence of a session visit.
    Visited,
}

impl KnowledgeState {
    pub(super) fn includes_in_directory(self) -> bool {
        matches!(self, Self::Known | Self::Visited)
    }

    fn from_location(value: &str) -> Result<Self, KnowledgeError> {
        match value {
            "unknown" => Ok(Self::Unknown),
            "known" => Ok(Self::Known),
            "visited" => Ok(Self::Visited),
            _ => Err(KnowledgeError::Validation(
                "Invalid stored location knowledge state.".into(),
            )),
        }
    }

    fn location_value(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Known => "known",
            Self::Visited => "visited",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum KnowledgeError {
    NotFound(KnowledgeKind),
    Validation(String),
}

impl KnowledgeError {
    pub(super) fn code(&self) -> &'static str {
        match self {
            Self::NotFound(_) => "not_found",
            Self::Validation(_) => "validation",
        }
    }
}

impl fmt::Display for KnowledgeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(kind) => write!(formatter, "{} not found.", kind.label()),
            Self::Validation(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for KnowledgeError {}

/// Persistent membership for kinds lacking an existing knowledge field.
/// Empty/missing state in an older package means all NPCs and factions are
/// unknown. Serialization is deterministic, with one unique ID per kind.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PartyKnowledge {
    #[serde(default, deserialize_with = "unique_ids")]
    npc_ids: BTreeSet<String>,
    #[serde(default, deserialize_with = "unique_ids")]
    faction_ids: BTreeSet<String>,
}

fn unique_ids<'de, D>(deserializer: D) -> Result<BTreeSet<String>, D::Error>
where
    D: Deserializer<'de>,
{
    // BTreeSet's standard deserializer silently deduplicates. Reject corrupt
    // duplicate stored membership instead of implicitly repairing a package.
    let mut ids = BTreeSet::new();
    for id in Vec::<String>::deserialize(deserializer)? {
        if id.trim().is_empty() {
            return Err(de::Error::custom("Knowledge record ID cannot be empty."));
        }
        if !ids.insert(id) {
            return Err(de::Error::custom("Duplicate knowledge record ID."));
        }
    }
    Ok(ids)
}

/// GM inspection only. Unknown names/IDs are intentionally included here to
/// support choosing which record to reveal, not for use by player renderers.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct KnowledgeRecord<'campaign> {
    pub target: KnowledgeTarget,
    pub name: &'campaign str,
    pub state: KnowledgeState,
}

/// The only kinds of persistent public directory in this slice. Items, story
/// threads, and arbitrary relationship graphs remain GM-only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum DirectoryKind {
    Characters,
    Locations,
    Factions,
}

/// Internal allowlisted input to a player frame projection. This is NOT a
/// renderer payload: record_id is for GM/checkpoint membership validation, and
/// image URLs must be resolved by the presenter's verified raster pipeline
/// before publication. The presenter may add separately authorized safe link
/// summaries; never serialize raw campaign edges, labels, IDs, or private
/// relationship, map, banner, note or statblock fields.
#[derive(Debug, Clone)]
pub(super) struct DirectorySource<'campaign> {
    pub record_id: &'campaign str,
    pub name: &'campaign str,
    pub description: &'campaign str,
    pub image: Option<&'campaign NpcImage>,
}

impl PartyKnowledge {
    /// Validate loaded state against live IDs, without normalizing names or IDs.
    /// Future deletion/archive actions must reconcile membership atomically.
    pub(super) fn validate(&self, campaign: &Campaign) -> Result<(), KnowledgeError> {
        for id in &self.npc_ids {
            if id.trim().is_empty() || !campaign.npcs.iter().any(|npc| &npc.id == id) {
                return Err(KnowledgeError::Validation(
                    "Known NPC ID does not reference an existing NPC.".into(),
                ));
            }
        }
        for id in &self.faction_ids {
            if id.trim().is_empty() || !campaign.factions.iter().any(|faction| &faction.id == id) {
                return Err(KnowledgeError::Validation(
                    "Known faction ID does not reference an existing faction.".into(),
                ));
            }
        }
        Ok(())
    }

    pub(super) fn state(
        &self,
        campaign: &Campaign,
        target: &KnowledgeTarget,
    ) -> Result<KnowledgeState, KnowledgeError> {
        if target.id.trim().is_empty() {
            return Err(KnowledgeError::Validation(
                "Knowledge record ID cannot be empty.".into(),
            ));
        }
        match target.kind {
            KnowledgeKind::Npc => {
                if !campaign.npcs.iter().any(|npc| npc.id == target.id) {
                    return Err(KnowledgeError::NotFound(target.kind));
                }
                Ok(self.npc_state(&target.id))
            }
            KnowledgeKind::Location => {
                let location = campaign
                    .locations
                    .iter()
                    .find(|location| location.id == target.id)
                    .ok_or(KnowledgeError::NotFound(target.kind))?;
                KnowledgeState::from_location(&location.party_knowledge)
            }
            KnowledgeKind::Faction => {
                if !campaign
                    .factions
                    .iter()
                    .any(|faction| faction.id == target.id)
                {
                    return Err(KnowledgeError::NotFound(target.kind));
                }
                Ok(self.faction_state(&target.id))
            }
        }
    }

    /// Fail closed when inspecting optional/dangling references, such as in a
    /// public map projection. GM inspectors should instead call state() so they
    /// retain structured errors for missing records.
    pub(super) fn is_known(&self, campaign: &Campaign, target: &KnowledgeTarget) -> bool {
        self.state(campaign, target)
            .is_ok_and(KnowledgeState::includes_in_directory)
    }

    /// Explicitly set one knowledge classification on a candidate campaign.
    /// The caller should pass a candidate (not the active session), then commit
    /// either the membership record or the changed location through ordinary
    /// campaign history, revision checks and save. No-op requests return false.
    ///
    /// Visited is a legacy location classification only. Explicitly correcting
    /// that field does not add/remove any session-owned visit event. Opening a
    /// card, displaying a map, NPC presence, or player publication never calls
    /// this action implicitly.
    pub(super) fn set(
        &mut self,
        campaign: &mut Campaign,
        target: &KnowledgeTarget,
        state: KnowledgeState,
    ) -> Result<bool, KnowledgeError> {
        if state == KnowledgeState::Visited && target.kind != KnowledgeKind::Location {
            return Err(KnowledgeError::Validation(
                "Only locations support visited knowledge.".into(),
            ));
        }
        let previous = self.state(campaign, target)?;
        if previous == state {
            return Ok(false);
        }

        match target.kind {
            KnowledgeKind::Npc | KnowledgeKind::Faction => {
                let ids = match target.kind {
                    KnowledgeKind::Npc => &mut self.npc_ids,
                    KnowledgeKind::Faction => &mut self.faction_ids,
                    KnowledgeKind::Location => unreachable!(),
                };
                if state == KnowledgeState::Known {
                    ids.insert(target.id.clone());
                } else {
                    ids.remove(&target.id);
                }
            }
            KnowledgeKind::Location => {
                // state() resolved the exact ID before any mutation; still use
                // a checked lookup rather than relying on an unchecked index.
                let location = campaign
                    .locations
                    .iter_mut()
                    .find(|location| location.id == target.id)
                    .ok_or(KnowledgeError::NotFound(target.kind))?;
                location.party_knowledge = state.location_value().into();
            }
        }
        Ok(true)
    }

    fn npc_state(&self, id: &str) -> KnowledgeState {
        if self.npc_ids.contains(id) {
            KnowledgeState::Known
        } else {
            KnowledgeState::Unknown
        }
    }

    fn faction_state(&self, id: &str) -> KnowledgeState {
        if self.faction_ids.contains(id) {
            KnowledgeState::Known
        } else {
            KnowledgeState::Unknown
        }
    }

    /// GM list of knowledge classifications, in stable campaign record order
    /// within each kind. An optional kind filter is not a public directory.
    pub(super) fn records<'campaign>(
        &self,
        campaign: &'campaign Campaign,
        filter: Option<KnowledgeKind>,
    ) -> Result<Vec<KnowledgeRecord<'campaign>>, KnowledgeError> {
        let mut records = Vec::new();
        let includes = |kind| filter.is_none_or(|selected| selected == kind);
        if includes(KnowledgeKind::Npc) {
            records.extend(campaign.npcs.iter().map(|npc| KnowledgeRecord {
                target: KnowledgeTarget {
                    kind: KnowledgeKind::Npc,
                    id: npc.id.clone(),
                },
                name: &npc.name,
                state: self.npc_state(&npc.id),
            }));
        }
        if includes(KnowledgeKind::Location) {
            for location in &campaign.locations {
                records.push(KnowledgeRecord {
                    target: KnowledgeTarget {
                        kind: KnowledgeKind::Location,
                        id: location.id.clone(),
                    },
                    name: &location.name,
                    state: KnowledgeState::from_location(&location.party_knowledge)?,
                });
            }
        }
        if includes(KnowledgeKind::Faction) {
            records.extend(campaign.factions.iter().map(|faction| KnowledgeRecord {
                target: KnowledgeTarget {
                    kind: KnowledgeKind::Faction,
                    id: faction.id.clone(),
                },
                name: &faction.name,
                state: self.faction_state(&faction.id),
            }));
        }
        Ok(records)
    }

    /// Builds the public field allowlist for one directory from the supplied
    /// campaign snapshot. The presenter must supply its SAVED snapshot and own
    /// the resulting verified frame; this method does not choose the snapshot
    /// or publish. Known IDs in the result remain internal to the checkpoint.
    ///
    /// Returns only public card metadata for known records. This membership
    /// helper never supplies relationships; the presenter may separately add
    /// summaries backed by exact saved per-edge authorization. Knowing both
    /// endpoints alone never reveals their relationship.
    pub(super) fn known_entries<'campaign>(
        &self,
        campaign: &'campaign Campaign,
        kind: DirectoryKind,
    ) -> Result<Vec<DirectorySource<'campaign>>, KnowledgeError> {
        let mut entries = Vec::new();
        match kind {
            DirectoryKind::Characters => {
                entries.extend(
                    campaign
                        .npcs
                        .iter()
                        .filter(|npc| {
                            self.npc_ids.contains(&npc.id)
                                && !campaign.record_lifecycle.is_archived(
                                    super::record_connections::RecordKind::Npc,
                                    &npc.id,
                                )
                        })
                        .map(|npc| DirectorySource {
                            record_id: &npc.id,
                            name: &npc.name,
                            description: &npc.presentation.player_description,
                            image: npc.presentation.portrait.as_ref(),
                        }),
                );
            }
            DirectoryKind::Locations => {
                for location in &campaign.locations {
                    if !campaign.record_lifecycle.is_archived(
                        super::record_connections::RecordKind::Location,
                        &location.id,
                    ) && KnowledgeState::from_location(&location.party_knowledge)?
                        .includes_in_directory()
                    {
                        entries.push(DirectorySource {
                            record_id: &location.id,
                            name: &location.name,
                            description: &location.public_description,
                            image: location.image.as_ref(),
                        });
                    }
                }
            }
            DirectoryKind::Factions => {
                entries.extend(
                    campaign
                        .factions
                        .iter()
                        .filter(|faction| {
                            self.faction_ids.contains(&faction.id)
                                && !campaign.record_lifecycle.is_archived(
                                    super::record_connections::RecordKind::Faction,
                                    &faction.id,
                                )
                        })
                        .map(|faction| DirectorySource {
                            record_id: &faction.id,
                            name: &faction.name,
                            description: &faction.description,
                            image: faction.image.as_ref(),
                        }),
                );
            }
        }
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn target(kind: KnowledgeKind, id: &str) -> KnowledgeTarget {
        KnowledgeTarget {
            kind,
            id: id.to_owned(),
        }
    }

    fn fixture() -> Campaign {
        let mut campaign: Campaign = serde_json::from_value(json!({
            "format":"ttrpg-campaign","schemaVersion":1,"id":"knowledge-fixture",
            "name":"Fixture","createdAt":"2026-01-01","updatedAt":"2026-01-01",
            "npcs":[
                {"id":"same","name":"Namesake","notes":[{"type":"p","children":[{"text":"Private note"}]}]},
                {"id":"second","name":"Namesake","notes":[]},
                {"id":"unknown-npc","name":"Private NPC","notes":[]}
            ],
            "locations":[
                {"id":"same","name":"Hidden location","image":null,"publicDescription":"Private until revealed","gmNotes":"GM-only note"},
                {"id":"visited","name":"Visited","image":null,"partyKnowledge":"visited","publicDescription":"Visited description","gmNotes":"GM-only"},
                {"id":"known","name":"Known","image":null,"partyKnowledge":"known","publicDescription":"Known description","gmNotes":"GM-only"}
            ],
            "factions":[
                {"id":"same","name":"Secret faction","image":null,"description":"Faction public description","gmNotes":"Private faction note"},
                {"id":"unknown-faction","name":"Unknown faction","image":null,"description":"Not yet public","gmNotes":"Private"}
            ],
            "workspace":null,"section":null,
            "sidebar":{"width":256,"open":true}
        }))
        .unwrap();
        campaign.npcs[0].presentation.player_description = "First public description".into();
        campaign.npcs[0].presentation.gm_reference.secrets = "Private NPC secrets".into();
        campaign.npcs[0].presentation.banner = Some(NpcImage {
            kind: "img".into(),
            url: "GM-only banner".into(),
        });
        campaign.npcs[0].presentation.portrait = Some(NpcImage {
            kind: "img".into(),
            url: "Public portrait candidate".into(),
        });
        campaign.npcs[0].presentation.factions.push(
            super::super::faction_relationships::Affiliation {
                target_id: "same".into(),
                label: "Private affiliation".into(),
                classification: None,
            },
        );
        campaign.npcs[1].presentation.player_description = "Second public description".into();
        campaign
    }

    #[test]
    fn default_and_existing_location_states_are_kind_isolated() {
        let campaign = fixture();
        let knowledge: PartyKnowledge = serde_json::from_value(json!({})).unwrap();
        for kind in [
            KnowledgeKind::Npc,
            KnowledgeKind::Location,
            KnowledgeKind::Faction,
        ] {
            assert_eq!(
                knowledge.state(&campaign, &target(kind, "same")).unwrap(),
                KnowledgeState::Unknown
            );
        }
        assert_eq!(
            knowledge
                .state(&campaign, &target(KnowledgeKind::Location, "visited"))
                .unwrap(),
            KnowledgeState::Visited
        );
        assert_eq!(
            knowledge
                .state(&campaign, &target(KnowledgeKind::Location, "known"))
                .unwrap(),
            KnowledgeState::Known
        );
        assert!(knowledge.is_known(&campaign, &target(KnowledgeKind::Location, "visited")));
        assert!(!knowledge.is_known(&campaign, &target(KnowledgeKind::Npc, "missing")));
        assert!(knowledge
            .known_entries(&campaign, DirectoryKind::Characters)
            .unwrap()
            .is_empty());
        assert!(knowledge
            .known_entries(&campaign, DirectoryKind::Factions)
            .unwrap()
            .is_empty());
        assert_eq!(
            knowledge
                .known_entries(&campaign, DirectoryKind::Locations)
                .unwrap()
                .iter()
                .map(|entry| entry.record_id)
                .collect::<Vec<_>>(),
            ["visited", "known"]
        );
    }

    #[test]
    fn explicit_updates_are_noop_safe_and_reject_invalid_targets_atomically() {
        let mut campaign = fixture();
        let mut knowledge = PartyKnowledge::default();
        let npc = target(KnowledgeKind::Npc, "same");
        assert!(knowledge
            .set(&mut campaign, &npc, KnowledgeState::Known)
            .unwrap());
        assert!(!knowledge
            .set(&mut campaign, &npc, KnowledgeState::Known)
            .unwrap());
        assert_eq!(
            knowledge.state(&campaign, &npc).unwrap(),
            KnowledgeState::Known
        );
        assert_eq!(
            knowledge
                .state(&campaign, &target(KnowledgeKind::Faction, "same"))
                .unwrap(),
            KnowledgeState::Unknown
        );
        let before = knowledge.clone();
        let before_campaign = serde_json::to_value(&campaign).unwrap();
        let rejected = knowledge
            .set(&mut campaign, &npc, KnowledgeState::Visited)
            .unwrap_err();
        assert_eq!(rejected.code(), "validation");
        let missing = target(KnowledgeKind::Faction, "missing");
        assert_eq!(
            knowledge
                .set(&mut campaign, &missing, KnowledgeState::Known)
                .unwrap_err()
                .code(),
            "not_found"
        );
        let empty = target(KnowledgeKind::Npc, " ");
        assert_eq!(
            knowledge
                .set(&mut campaign, &empty, KnowledgeState::Known)
                .unwrap_err()
                .code(),
            "validation"
        );
        assert_eq!(knowledge, before);
        assert_eq!(serde_json::to_value(&campaign).unwrap(), before_campaign);

        assert!(knowledge
            .set(&mut campaign, &npc, KnowledgeState::Unknown)
            .unwrap());
        assert!(!knowledge.is_known(&campaign, &npc));
        let location = target(KnowledgeKind::Location, "same");
        assert!(knowledge
            .set(&mut campaign, &location, KnowledgeState::Known)
            .unwrap());
        assert!(knowledge
            .set(&mut campaign, &location, KnowledgeState::Visited)
            .unwrap());
        assert!(!knowledge
            .set(&mut campaign, &location, KnowledgeState::Visited)
            .unwrap());
        assert_eq!(campaign.locations[0].party_knowledge, "visited");
        assert!(knowledge
            .set(&mut campaign, &location, KnowledgeState::Unknown)
            .unwrap());
        assert_eq!(campaign.locations[0].party_knowledge, "unknown");
        // The separate NPC/faction membership remains empty; a location
        // correction is represented only by Location.partyKnowledge.
        assert_eq!(knowledge, PartyKnowledge::default());
    }

    #[test]
    fn strict_membership_round_trip_and_dangling_validation() {
        let mut campaign = fixture();
        let mut knowledge = PartyKnowledge::default();
        knowledge
            .set(
                &mut campaign,
                &target(KnowledgeKind::Npc, "second"),
                KnowledgeState::Known,
            )
            .unwrap();
        knowledge
            .set(
                &mut campaign,
                &target(KnowledgeKind::Npc, "same"),
                KnowledgeState::Known,
            )
            .unwrap();
        knowledge
            .set(
                &mut campaign,
                &target(KnowledgeKind::Faction, "same"),
                KnowledgeState::Known,
            )
            .unwrap();
        let stored = serde_json::to_value(&knowledge).unwrap();
        assert_eq!(
            stored,
            json!({"npcIds":["same","second"],"factionIds":["same"]})
        );
        assert_eq!(
            serde_json::from_value::<PartyKnowledge>(stored.clone()).unwrap(),
            knowledge
        );
        assert!(knowledge.validate(&campaign).is_ok());
        for invalid in [
            json!({"npcIds":["same","same"]}),
            json!({"factionIds":[""]}),
            json!({"locationIds":["same"]}),
        ] {
            assert!(serde_json::from_value::<PartyKnowledge>(invalid).is_err());
        }
        for invalid in [
            json!({"kind":"item","id":"same"}),
            json!({"kind":"npc","id":"same","includePrivate":true}),
        ] {
            assert!(serde_json::from_value::<KnowledgeTarget>(invalid).is_err());
        }
        campaign.npcs.retain(|npc| npc.id != "same");
        assert!(knowledge.validate(&campaign).is_err());
        assert!(!knowledge.is_known(&campaign, &target(KnowledgeKind::Npc, "same")));
        assert!(knowledge.is_known(&campaign, &target(KnowledgeKind::Faction, "same")));
    }

    #[test]
    fn directory_sources_only_select_known_public_fields_and_preserve_namesakes() {
        let mut campaign = fixture();
        let mut knowledge = PartyKnowledge::default();
        // Reveal in reverse order; output follows campaign order, not reveal
        // order, sorted names, or a deduplicated name key.
        for id in ["second", "same"] {
            knowledge
                .set(
                    &mut campaign,
                    &target(KnowledgeKind::Npc, id),
                    KnowledgeState::Known,
                )
                .unwrap();
        }
        knowledge
            .set(
                &mut campaign,
                &target(KnowledgeKind::Faction, "same"),
                KnowledgeState::Known,
            )
            .unwrap();
        let entries = knowledge
            .known_entries(&campaign, DirectoryKind::Characters)
            .unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries
                .iter()
                .map(|entry| (entry.record_id, entry.name, entry.description))
                .collect::<Vec<_>>(),
            [
                ("same", "Namesake", "First public description"),
                ("second", "Namesake", "Second public description"),
            ]
        );
        assert_eq!(
            entries[0].image.unwrap().url.as_str(),
            "Public portrait candidate"
        );
        assert!(entries[1].image.is_none());
        let factions = knowledge
            .known_entries(&campaign, DirectoryKind::Factions)
            .unwrap();
        assert_eq!(factions.len(), 1);
        assert_eq!(factions[0].description, "Faction public description");
        let locations = knowledge
            .known_entries(&campaign, DirectoryKind::Locations)
            .unwrap();
        assert_eq!(locations.len(), 2);
        assert_eq!(locations[0].description, "Visited description");
        // GM inspection intentionally still includes unknown names and states.
        let gm = knowledge
            .records(&campaign, Some(KnowledgeKind::Npc))
            .unwrap();
        assert_eq!(gm.len(), 3);
        assert_eq!(gm[2].name, "Private NPC");
        assert_eq!(gm[2].state, KnowledgeState::Unknown);
        assert_eq!(
            serde_json::to_value(&gm[2]).unwrap(),
            json!({"target":{"kind":"npc","id":"unknown-npc"},"name":"Private NPC","state":"unknown"})
        );
        assert_eq!(knowledge.records(&campaign, None).unwrap().len(), 8);
    }

    #[test]
    fn invalid_stored_location_classification_never_grants_knowledge() {
        let mut campaign = fixture();
        campaign.locations[0].party_knowledge = "unsupported".into();
        let knowledge = PartyKnowledge::default();
        assert!(!knowledge.is_known(&campaign, &target(KnowledgeKind::Location, "same")));
        assert!(knowledge
            .known_entries(&campaign, DirectoryKind::Locations)
            .is_err());
    }
}
