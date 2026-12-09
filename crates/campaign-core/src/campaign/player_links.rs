//! Exact, explicitly authorized player relationship metadata. Permission is
//! independent of visibility/knowledge; removing a semantic edge prunes it.
use super::{
    party_knowledge::{KnowledgeKind, KnowledgeTarget},
    record_connections::RecordKind,
    Campaign,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(super) const MAX_LINKS: usize = 128;
const MAX_ID_BYTES: usize = 1024;
const MAX_NAME_BYTES: usize = 512;
const MAX_SUMMARIES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum Link {
    FactionParent {
        child_id: String,
        parent_id: String,
    },
    FactionAlly {
        source_id: String,
        target_id: String,
    },
    FactionRival {
        source_id: String,
        target_id: String,
    },
    FactionMember {
        npc_id: String,
        faction_id: String,
    },
    MapOf {
        location_id: String,
        map_id: String,
    },
    AppearsOn {
        location_id: String,
        map_id: String,
        pin_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum Relation {
    Parent,
    Child,
    Ally,
    AlliedFrom,
    Rival,
    RivaledFrom,
    Member,
    MapOf,
    AppearsOn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Summary {
    pub(super) kind: Relation,
    pub(super) name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub(super) struct Reveals(Vec<Link>);

fn known(campaign: &Campaign, kind: KnowledgeKind, id: &str) -> bool {
    let record = match kind {
        KnowledgeKind::Npc => RecordKind::Npc,
        KnowledgeKind::Faction => RecordKind::Faction,
        KnowledgeKind::Location => RecordKind::Location,
    };
    !campaign.record_lifecycle.is_archived(record, id)
        && campaign
            .party_knowledge
            .state(
                campaign,
                &KnowledgeTarget {
                    kind,
                    id: id.into(),
                },
            )
            .is_ok_and(|state| state.includes_in_directory())
}

impl Link {
    fn ids(&self) -> Vec<&str> {
        match self {
            Self::FactionParent {
                child_id,
                parent_id,
            } => vec![child_id, parent_id],
            Self::FactionAlly {
                source_id,
                target_id,
            }
            | Self::FactionRival {
                source_id,
                target_id,
            } => vec![source_id, target_id],
            Self::FactionMember { npc_id, faction_id } => vec![npc_id, faction_id],
            Self::MapOf {
                location_id,
                map_id,
            } => vec![location_id, map_id],
            Self::AppearsOn {
                location_id,
                map_id,
                pin_id,
            } => vec![location_id, map_id, pin_id],
        }
    }

    pub(super) fn validate_identity(&self) -> Result<(), String> {
        if self
            .ids()
            .iter()
            .any(|id| id.trim().is_empty() || id.len() > MAX_ID_BYTES)
        {
            return Err("Player link needs exact nonempty IDs of at most 1024 UTF-8 bytes.".into());
        }
        Ok(())
    }

    /// Check edge identity without considering temporary visibility.
    fn exists(&self, campaign: &Campaign) -> bool {
        let structure = |id: &str| {
            campaign
                .factions
                .iter()
                .find(|f| f.id == id)
                .and_then(|f| f.structure.as_ref())
        };
        let faction = |id: &str| campaign.factions.iter().any(|f| f.id == id);
        let location = |id: &str| campaign.locations.iter().any(|l| l.id == id);
        match self {
            Self::FactionParent {
                child_id,
                parent_id,
            } => {
                faction(parent_id)
                    && structure(child_id).is_some_and(|s| s.parent_id.as_ref() == Some(parent_id))
            }
            Self::FactionAlly {
                source_id,
                target_id,
            } => {
                faction(target_id)
                    && structure(source_id)
                        .is_some_and(|s| s.allies.iter().any(|l| l.target_id == *target_id))
            }
            Self::FactionRival {
                source_id,
                target_id,
            } => {
                faction(target_id)
                    && structure(source_id)
                        .is_some_and(|s| s.rivals.iter().any(|l| l.target_id == *target_id))
            }
            Self::FactionMember { npc_id, faction_id } => {
                faction(faction_id)
                    && campaign
                        .npcs
                        .iter()
                        .find(|n| n.id == *npc_id)
                        .is_some_and(|n| {
                            n.presentation
                                .factions
                                .iter()
                                .any(|a| a.target_id == *faction_id && a.is_member())
                        })
            }
            Self::MapOf {
                location_id,
                map_id,
            } => {
                location(location_id)
                    && campaign
                        .maps
                        .iter()
                        .find(|m| m.id == *map_id)
                        .is_some_and(|m| m.location_ids.contains(location_id))
            }
            Self::AppearsOn {
                location_id,
                map_id,
                pin_id,
            } => {
                location(location_id)
                    && campaign
                        .maps
                        .iter()
                        .find(|m| m.id == *map_id)
                        .is_some_and(|m| {
                            m.pins
                                .iter()
                                .any(|p| p.id == *pin_id && p.location_id == *location_id)
                        })
            }
        }
    }

    fn owners(&self) -> Vec<(u8, &str)> {
        match self {
            Self::FactionParent {
                child_id,
                parent_id,
            } => vec![(0, child_id), (0, parent_id)],
            Self::FactionAlly {
                source_id,
                target_id,
            }
            | Self::FactionRival {
                source_id,
                target_id,
            } => vec![(0, source_id), (0, target_id)],
            Self::FactionMember { faction_id, .. } => vec![(0, faction_id)],
            Self::MapOf { location_id, .. } | Self::AppearsOn { location_id, .. } => {
                vec![(1, location_id)]
            }
        }
    }

    pub(super) fn target_for(
        &self,
        kind: KnowledgeKind,
        id: &str,
    ) -> Option<(Relation, RecordKind, &str)> {
        let target = match (kind, self) {
            (
                KnowledgeKind::Faction,
                Link::FactionParent {
                    child_id,
                    parent_id,
                },
            ) if child_id == id => (Relation::Parent, RecordKind::Faction, parent_id),
            (
                KnowledgeKind::Faction,
                Link::FactionParent {
                    child_id,
                    parent_id,
                },
            ) if parent_id == id => (Relation::Child, RecordKind::Faction, child_id),
            (
                KnowledgeKind::Faction,
                Link::FactionAlly {
                    source_id,
                    target_id,
                },
            ) if source_id == id => (Relation::Ally, RecordKind::Faction, target_id),
            (
                KnowledgeKind::Faction,
                Link::FactionAlly {
                    source_id,
                    target_id,
                },
            ) if target_id == id => (Relation::AlliedFrom, RecordKind::Faction, source_id),
            (
                KnowledgeKind::Faction,
                Link::FactionRival {
                    source_id,
                    target_id,
                },
            ) if source_id == id => (Relation::Rival, RecordKind::Faction, target_id),
            (
                KnowledgeKind::Faction,
                Link::FactionRival {
                    source_id,
                    target_id,
                },
            ) if target_id == id => (Relation::RivaledFrom, RecordKind::Faction, source_id),
            (KnowledgeKind::Faction, Link::FactionMember { npc_id, faction_id })
                if faction_id == id =>
            {
                (Relation::Member, RecordKind::Npc, npc_id)
            }
            (
                KnowledgeKind::Location,
                Link::MapOf {
                    location_id,
                    map_id,
                },
            ) if location_id == id => (Relation::MapOf, RecordKind::Map, map_id),
            (
                KnowledgeKind::Location,
                Link::AppearsOn {
                    location_id,
                    map_id,
                    ..
                },
            ) if location_id == id => (Relation::AppearsOn, RecordKind::Map, map_id),
            _ => return None,
        };
        Some((target.0, target.1, target.2.as_str()))
    }

    pub(super) fn eligible(&self, campaign: &Campaign) -> bool {
        if !self.exists(campaign) {
            return false;
        }
        let faction = |id| known(campaign, KnowledgeKind::Faction, id);
        match self {
            Self::FactionParent {
                child_id,
                parent_id,
            } => faction(child_id) && faction(parent_id),
            Self::FactionAlly {
                source_id,
                target_id,
            }
            | Self::FactionRival {
                source_id,
                target_id,
            } => faction(source_id) && faction(target_id),
            Self::FactionMember { npc_id, faction_id } => {
                known(campaign, KnowledgeKind::Npc, npc_id) && faction(faction_id)
            }
            Self::MapOf {
                location_id,
                map_id,
            }
            | Self::AppearsOn {
                location_id,
                map_id,
                ..
            } => {
                if !known(campaign, KnowledgeKind::Location, location_id)
                    || campaign
                        .record_lifecycle
                        .is_archived(RecordKind::Map, map_id)
                {
                    return false;
                }
                let map = campaign
                    .maps
                    .iter()
                    .find(|m| m.id == *map_id)
                    .expect("existing map");
                map.visibility.explicit_title().is_some()
                    && match self {
                        Self::AppearsOn { pin_id, .. } => {
                            map.pins.iter().find(|p| p.id == *pin_id).is_some_and(|p| {
                                map.visibility.pin_is_public(p)
                                    && !p.destination_map_id.as_ref().is_some_and(|id| {
                                        campaign.record_lifecycle.is_archived(RecordKind::Map, id)
                                    })
                            })
                        }
                        _ => true,
                    }
            }
        }
    }
}

impl Reveals {
    pub(super) fn links(&self) -> &[Link] {
        &self.0
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn validate(&self, campaign: &Campaign) -> Result<(), String> {
        if self.0.len() > MAX_LINKS {
            return Err("Player link authorization limit exceeded.".into());
        }
        let mut seen = BTreeSet::new();
        let mut owners = std::collections::BTreeMap::new();
        for link in &self.0 {
            for owner in link.owners() {
                let count = owners.entry(owner).or_insert(0);
                *count += 1;
                if *count > MAX_SUMMARIES {
                    return Err("Player link owner exceeds 64 explicit authorizations.".into());
                }
            }
            link.validate_identity()?;
            if !seen.insert(link) || !link.exists(campaign) {
                return Err(
                    "Player link authorization is duplicate or references a removed edge.".into(),
                );
            }
        }
        if serde_json::to_vec(self)
            .map_err(|error| error.to_string())?
            .len()
            > 1024 * 1024 - 8192
        {
            return Err("Player link authorization metadata exceeds 1 MiB.".into());
        }
        Ok(())
    }

    pub(super) fn prune(&mut self, campaign: &Campaign) {
        self.0.retain(|link| link.exists(campaign));
    }

    pub(super) fn set(
        &mut self,
        campaign: &Campaign,
        link: Link,
        revealed: bool,
    ) -> Result<(), String> {
        link.validate_identity()?;
        if revealed {
            if !link.eligible(campaign) {
                return Err("Player link is not currently eligible.".into());
            }
            if !self.0.contains(&link) {
                if self.0.len() >= MAX_LINKS {
                    return Err("Player link authorization limit exceeded.".into());
                }
                for (kind, id) in link.owners() {
                    if self
                        .0
                        .iter()
                        .filter(|existing| existing.owners().contains(&(kind, id)))
                        .count()
                        >= MAX_SUMMARIES
                    {
                        return Err("Player link owner exceeds 64 explicit authorizations.".into());
                    }
                }
                self.0.push(link);
                self.0.sort();
            }
        } else {
            self.0.retain(|existing| existing != &link);
        }
        Ok(())
    }

    pub(super) fn pairs(
        &self,
        campaign: &Campaign,
        kind: KnowledgeKind,
        id: &str,
    ) -> Result<Vec<(Link, Summary)>, String> {
        let mut result = Vec::new();
        for link in &self.0 {
            let Some((relation, target_kind, target_id)) = link.target_for(kind, id) else {
                continue;
            };
            if !link.eligible(campaign) {
                continue;
            }
            let name = match target_kind {
                RecordKind::Faction => campaign
                    .factions
                    .iter()
                    .find(|v| v.id == *target_id)
                    .map(|v| v.name.as_str()),
                RecordKind::Npc => campaign
                    .npcs
                    .iter()
                    .find(|v| v.id == *target_id)
                    .map(|v| v.name.as_str()),
                RecordKind::Map => campaign
                    .maps
                    .iter()
                    .find(|v| v.id == *target_id)
                    .and_then(|v| v.visibility.explicit_title()),
                _ => None,
            }
            .expect("eligible link endpoint");
            if name.len() > MAX_NAME_BYTES || result.len() >= MAX_SUMMARIES {
                return Err(
                    "Player relationship summary exceeds its bounded text or count limit.".into(),
                );
            }
            result.push((
                link.clone(),
                Summary {
                    kind: relation,
                    name: name.into(),
                },
            ));
        }
        Ok(result)
    }
    pub(super) fn summaries(
        &self,
        campaign: &Campaign,
        kind: KnowledgeKind,
        id: &str,
    ) -> Result<Vec<Summary>, String> {
        Ok(self
            .pairs(campaign, kind, id)?
            .into_iter()
            .map(|(_, summary)| summary)
            .collect())
    }
}

pub(super) fn validate_summaries(summaries: &[Summary], kind: KnowledgeKind) -> Result<(), String> {
    if summaries.len() > MAX_SUMMARIES
        || summaries.iter().any(|s| {
            s.name.len() > MAX_NAME_BYTES
                || match kind {
                    KnowledgeKind::Faction => {
                        matches!(s.kind, Relation::MapOf | Relation::AppearsOn)
                    }
                    KnowledgeKind::Location => {
                        !matches!(s.kind, Relation::MapOf | Relation::AppearsOn)
                    }
                    KnowledgeKind::Npc => true,
                }
        })
    {
        return Err("Invalid player relationship summary.".into());
    }
    Ok(())
}

pub(super) fn prune_campaign(campaign: &mut Campaign) {
    let mut reveals = std::mem::take(&mut campaign.player_link_reveals);
    reveals.prune(campaign);
    campaign.player_link_reveals = reveals;
}

pub(super) fn history_change(
    before: &Campaign,
    after: &Campaign,
) -> Result<Option<super::history::RecordChange>, serde_json::Error> {
    if before.player_link_reveals == after.player_link_reveals {
        return Ok(None);
    }
    let encode = |reveals: &Reveals| {
        if reveals.is_empty() {
            Ok(None)
        } else {
            serde_json::to_value(reveals).map(Some)
        }
    };
    Ok(Some(super::history::RecordChange {
        target: super::history::RecordTarget::new(
            super::history::RecordKind::PlayerLinkReveals,
            &before.id,
        ),
        before: encode(&before.player_link_reveals)?,
        after: encode(&after.player_link_reveals)?,
        position: None,
    }))
}

// Same serialized Summary DTO, additionally narrow context-dependent
// relation variants to the exact allowlist used by projection validation.
fn summary_schema(
    generator: &mut schemars::SchemaGenerator,
    allowed: &[Relation],
) -> schemars::Schema {
    let mut schema = super::omittable_vec_schema::<Summary>(generator);
    schema.insert("maxItems".into(), serde_json::json!(MAX_SUMMARIES));
    schema.insert(
        "allOf".into(),
        serde_json::json!([{
            "items":{"properties":{"kind":{"enum":allowed}}}
        }]),
    );
    schema
}

pub(super) fn faction_summary_schema(
    generator: &mut schemars::SchemaGenerator,
) -> schemars::Schema {
    summary_schema(
        generator,
        &[
            Relation::Parent,
            Relation::Child,
            Relation::Ally,
            Relation::AlliedFrom,
            Relation::Rival,
            Relation::RivaledFrom,
            Relation::Member,
        ],
    )
}

pub(super) fn directory_summary_schema(
    generator: &mut schemars::SchemaGenerator,
) -> schemars::Schema {
    summary_schema(
        generator,
        &[
            Relation::Parent,
            Relation::Child,
            Relation::Ally,
            Relation::AlliedFrom,
            Relation::Rival,
            Relation::RivaledFrom,
            Relation::Member,
            Relation::MapOf,
            Relation::AppearsOn,
        ],
    )
}

pub(super) fn location_summary_schema(
    generator: &mut schemars::SchemaGenerator,
) -> schemars::Schema {
    summary_schema(generator, &[Relation::MapOf, Relation::AppearsOn])
}
