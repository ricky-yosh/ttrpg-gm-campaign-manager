//! Canonical GM-only NPC affiliations and independently authored faction links.
//! A faction never stores a second member list. Legacy labels remain verbatim
//! and only the unambiguous old "Member" label supplies a compatibility role.
use super::{record_connections::RecordKind, Campaign, NpcRelationship};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io::{self, Write},
};

const MAX_AUTHORED_LABEL_BYTES: usize = 1024;
const MAX_ROLE_BYTES: usize = 512;
const MAX_RELATIONS: usize = 1024;
const MAX_PAGE_BYTES: usize = 1024 * 1024;
const ENVELOPE_RESERVE: usize = 512;
const MAX_DISPLAY_BYTES: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum Classification {
    Member { role: Option<String> },
    NonMember {},
    Unclassified {},
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Affiliation {
    pub(super) target_id: String,
    pub(super) label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(schema_with = "super::omittable_option_schema::<Classification>")]
    pub(super) classification: Option<Classification>,
}

fn friendly_or_enemy(label: &str) -> bool {
    let label = label.trim();
    label.eq_ignore_ascii_case("friendly") || label.eq_ignore_ascii_case("enemy")
}

impl Affiliation {
    pub(super) fn is_member(&self) -> bool {
        match &self.classification {
            Some(Classification::Member { .. }) => true,
            Some(_) => false,
            None => self.label.trim().eq_ignore_ascii_case("member"),
        }
    }

    fn role(&self) -> Option<&str> {
        match &self.classification {
            Some(Classification::Member { role }) => role.as_deref(),
            _ => None,
        }
    }

    fn validate(&self) -> Result<(), String> {
        if self.target_id.trim().is_empty() {
            return Err("NPC faction affiliation needs a nonempty exact ID.".into());
        }
        if let Some(Classification::Member { role }) = &self.classification {
            if friendly_or_enemy(&self.label) {
                return Err("Friendly/enemy affiliations are not faction membership.".into());
            }
            if role
                .as_ref()
                .is_some_and(|role| role.len() > MAX_ROLE_BYTES)
            {
                return Err("Faction member role exceeds 512 UTF-8 bytes.".into());
            }
        }
        Ok(())
    }

    pub(super) fn validate_authored(&self, previous: Option<&Self>) -> Result<(), String> {
        if self.label.len() > MAX_AUTHORED_LABEL_BYTES
            && !previous.is_some_and(|old| old.label == self.label)
        {
            return Err("Faction affiliation label exceeds 1024 UTF-8 bytes.".into());
        }
        self.validate()
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct AffiliationEdit {
    label: String,
    classification: Classification,
}

impl AffiliationEdit {
    pub(super) fn into_link(self, target_id: String) -> Affiliation {
        Affiliation {
            target_id,
            label: self.label,
            classification: Some(self.classification),
        }
    }
}

/// Explicit structure fields belong to the source faction. Reciprocal links,
/// membership, and player knowledge are never inferred by editing them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Structure {
    pub(super) parent_id: Option<String>,
    pub(super) allies: Vec<NpcRelationship>,
    pub(super) rivals: Vec<NpcRelationship>,
}

impl Structure {
    pub(super) fn validate(&self, source: &str) -> Result<(), String> {
        if self
            .parent_id
            .as_ref()
            .is_some_and(|id| id.trim().is_empty() || id == source)
        {
            return Err("Faction parent must be a nonempty different faction ID.".into());
        }
        for links in [&self.allies, &self.rivals] {
            if links.len() > MAX_RELATIONS {
                return Err("Faction relation group exceeds 1024 links.".into());
            }
            let mut unique = HashSet::new();
            for link in links {
                if link.target_id.trim().is_empty()
                    || link.target_id == source
                    || !unique.insert(link.target_id.as_str())
                    || link.label.len() > MAX_AUTHORED_LABEL_BYTES
                {
                    return Err("Faction links need unique nonself IDs and bounded labels.".into());
                }
            }
        }
        Ok(())
    }
}

/// Validate the complete retained graph, including archived source records.
/// Missing targets are historical facts and end a hierarchy chain. Iterative
/// traversal caches completed ancestors; no recursion through long trees.
pub(super) fn validate_campaign(campaign: &Campaign) -> Result<(), String> {
    for npc in &campaign.npcs {
        let mut unique = HashSet::new();
        for link in &npc.presentation.factions {
            link.validate()?;
            if !unique.insert(link.target_id.as_str()) {
                return Err("NPC faction links must have unique, nonempty target IDs.".into());
            }
            if link.classification.is_some() && !npc.presentation.native_faction_affiliations {
                return Err(
                    "Native faction classification requires authoritative affiliation ownership."
                        .into(),
                );
            }
        }
    }
    let mut parents = HashMap::new();
    for faction in &campaign.factions {
        if let Some(structure) = &faction.structure {
            structure.validate(&faction.id)?;
        }
        parents.insert(
            faction.id.as_str(),
            faction
                .structure
                .as_ref()
                .and_then(|s| s.parent_id.as_deref()),
        );
    }
    let mut complete = HashSet::new();
    for &start in parents.keys() {
        let mut chain = HashSet::new();
        let mut cursor = Some(start);
        while let Some(id) = cursor {
            if complete.contains(id) || !parents.contains_key(id) {
                break;
            }
            if !chain.insert(id) {
                return Err("Faction hierarchy contains a cycle.".into());
            }
            cursor = parents[id];
        }
        complete.extend(chain);
    }
    Ok(())
}

/// A generic dossier update can still edit old links before native ownership.
/// Once explicitly authored, only the dedicated shared action changes that
/// vector (including an intentionally emptied list). Older clients may omit
/// the new metadata; an exact ordinary link echo is accepted, changed data
/// rejects rather than losing the native source of truth.
pub(super) fn preserve_rpc_affiliations(
    before: &super::NpcPresentation,
    after: &mut super::NpcPresentation,
) -> Result<(), String> {
    if before.native_faction_affiliations {
        let same = before.factions.len() == after.factions.len()
            && before
                .factions
                .iter()
                .zip(&after.factions)
                .all(|(old, new)| {
                    old.target_id == new.target_id
                        && old.label == new.label
                        && (new.classification.is_none()
                            || new.classification == old.classification)
                });
        if !same {
            return Err("Use faction.affiliation.set to edit native faction affiliations.".into());
        }
        after.factions.clone_from(&before.factions);
        after.native_faction_affiliations = true;
    } else if after.native_faction_affiliations
        || after
            .factions
            .iter()
            .any(|link| link.classification.is_some())
    {
        return Err("Use faction.affiliation.set to author faction membership.".into());
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum MemberScope {
    #[default]
    Active,
    Archived,
    All,
}
fn default_limit() -> usize {
    100
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct MemberQuery {
    pub(super) faction_id: String,
    #[serde(default)]
    scope: MemberScope,
    #[serde(default)]
    offset: usize,
    #[serde(default = "default_limit")]
    limit: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MemberRow<'a> {
    npc_id: &'a str,
    name: String,
    name_truncated: bool,
    label: String,
    label_truncated: bool,
    role: Option<&'a str>,
    archived: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct MemberPage<'a> {
    revision: u64,
    faction_id: &'a str,
    offset: usize,
    limit: usize,
    total: usize,
    next_offset: Option<usize>,
    members: Vec<MemberRow<'a>>,
}

struct Budget(usize);
impl Write for Budget {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self
            .0
            .checked_sub(bytes.len())
            .ok_or_else(|| io::Error::other("Faction member response exceeds byte budget."))?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn charge<T: Serialize>(remaining: usize, value: &T) -> Result<usize, String> {
    let mut budget = Budget(remaining);
    serde_json::to_writer(&mut budget, value).map_err(|e| e.to_string())?;
    Ok(budget.0)
}

fn display(text: &str) -> (String, bool) {
    let mut end = text.len().min(MAX_DISPLAY_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_owned(), end != text.len())
}

impl MemberQuery {
    pub(super) fn execute<'a>(
        &self,
        campaign: &'a Campaign,
        revision: u64,
    ) -> Result<MemberPage<'a>, String> {
        if !(1..=256).contains(&self.limit) {
            return Err("Faction member page limit must be 1–256.".into());
        }
        let faction = campaign
            .factions
            .iter()
            .find(|f| f.id == self.faction_id)
            .ok_or("Faction not found.")?;
        let mut remaining = charge(MAX_PAGE_BYTES - ENVELOPE_RESERVE, &faction.id)
            .map_err(|_| "Exact faction identity exceeds response byte budget.")?;
        let mut total = 0;
        let mut members = Vec::new();
        let mut stopped = false;
        for npc in &campaign.npcs {
            let Some(link) = npc
                .presentation
                .factions
                .iter()
                .find(|link| link.target_id == faction.id && link.is_member())
            else {
                continue;
            };
            let archived = campaign
                .record_lifecycle
                .is_archived(RecordKind::Npc, &npc.id);
            if matches!(self.scope, MemberScope::Active) && archived
                || matches!(self.scope, MemberScope::Archived) && !archived
            {
                continue;
            }
            let index = total;
            total += 1;
            if stopped || index < self.offset || members.len() == self.limit {
                continue;
            }
            let (name, name_truncated) = display(&npc.name);
            let (label, label_truncated) = display(&link.label);
            let row = MemberRow {
                npc_id: &npc.id,
                name,
                name_truncated,
                label,
                label_truncated,
                role: link.role(),
                archived,
            };
            let row_budget = remaining
                .checked_sub(1)
                .and_then(|budget| charge(budget, &row).ok());
            if let Some(left) = row_budget {
                remaining = left;
            } else {
                if members.is_empty() {
                    return Err("Exact NPC identity exceeds response byte budget.".into());
                }
                stopped = true;
                continue;
            }
            members.push(row);
        }
        let next = self.offset.saturating_add(members.len());
        Ok(MemberPage {
            revision,
            faction_id: &faction.id,
            offset: self.offset,
            limit: self.limit,
            total,
            next_offset: (next < total).then_some(next),
            members,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> Campaign {
        serde_json::from_value(json!({
            "format":"ttrpg-campaign","schemaVersion":1,"id":"fixture","name":"Fixture",
            "createdAt":"","updatedAt":"","workspace":null,"section":null,
            "sidebar":{"width":256,"open":true},
            "npcs":[{"id":"npc","name":"Guide","notes":[{"type":"p","children":[{"text":""}]}]}],
            "factions":[{"id":" faction ","name":"Guild","image":null,"description":"","gmNotes":""}]
        })).unwrap()
    }

    fn affiliation(label: &str, classification: Option<Classification>) -> Affiliation {
        Affiliation {
            target_id: " faction ".into(),
            label: label.into(),
            classification,
        }
    }

    #[test]
    fn classification_is_conservative_and_retains_exact_old_label() {
        for label in ["Member", " mEmBeR "] {
            assert!(affiliation(label, None).is_member());
        }
        for label in ["Friendly", "Enemy", "Captain", "Member of Parliament", ""] {
            assert!(!affiliation(label, None).is_member());
        }
        let member = Classification::Member { role: None };
        assert!(affiliation("Captain", Some(member.clone())).is_member());
        assert!(affiliation(" Friendly ", Some(member.clone()))
            .validate()
            .is_err());
        assert!(!affiliation("Member", Some(Classification::NonMember {})).is_member());
        let original = affiliation(&"é".repeat(1024), None);
        let classified = affiliation(&original.label, Some(member));
        assert!(classified.validate_authored(None).is_err());
        classified.validate_authored(Some(&original)).unwrap();
        let encoded = serde_json::to_value(original).unwrap();
        assert!(encoded.get("classification").is_none());
        assert!(encoded["label"].as_str().unwrap().len() > MAX_AUTHORED_LABEL_BYTES);
    }

    #[test]
    fn member_page_budget_is_contiguous_and_preserves_exact_id() {
        let mut campaign = fixture();
        let mut first = campaign.npcs[0].clone();
        first.id = "a".repeat(650_000);
        first.name = "界".repeat(300);
        first
            .presentation
            .factions
            .push(affiliation("Member", None));
        let mut second = first.clone();
        second.id = "b".repeat(650_000);
        campaign.npcs = vec![first, second];
        let query = MemberQuery {
            faction_id: " faction ".into(),
            scope: MemberScope::All,
            offset: 0,
            limit: 2,
        };
        let page = query.execute(&campaign, 42).unwrap();
        assert_eq!(page.total, 2);
        assert_eq!(page.next_offset, Some(1));
        assert_eq!(page.members[0].npc_id, campaign.npcs[0].id);
        assert!(page.members[0].name_truncated);
        assert!(serde_json::to_vec(&page).unwrap().len() < MAX_PAGE_BYTES);
        let query = MemberQuery { offset: 1, ..query };
        assert_eq!(
            query.execute(&campaign, 42).unwrap().members[0].npc_id,
            campaign.npcs[1].id
        );
        campaign.npcs[1].id = "a".repeat(MAX_PAGE_BYTES);
        assert!(query
            .execute(&campaign, 42)
            .unwrap_err()
            .contains("Exact NPC identity"));
        campaign.factions[0].id = "a".repeat(MAX_PAGE_BYTES);
        let query = MemberQuery {
            faction_id: campaign.factions[0].id.clone(),
            ..query
        };
        assert!(query
            .execute(&campaign, 42)
            .unwrap_err()
            .contains("Exact faction identity"));
    }

    #[test]
    fn hierarchy_rejects_cycles_but_retains_missing_exact_targets() {
        let mut campaign = fixture();
        let mut previous = " faction ".to_owned();
        for i in 0..256 {
            let mut faction = campaign.factions[0].clone();
            faction.id = format!("parent-{i}");
            faction.structure = Some(Structure {
                parent_id: Some(previous),
                allies: vec![],
                rivals: vec![],
            });
            previous = faction.id.clone();
            campaign.factions.push(faction);
        }
        validate_campaign(&campaign).unwrap();
        campaign.factions[0].structure = Some(Structure {
            parent_id: Some(previous),
            allies: vec![],
            rivals: vec![],
        });
        assert!(validate_campaign(&campaign).unwrap_err().contains("cycle"));
        campaign.factions[0].structure.as_mut().unwrap().parent_id = Some(" unavailable ".into());
        validate_campaign(&campaign).unwrap();
    }
}
