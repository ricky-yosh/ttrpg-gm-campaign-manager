//! Exact, local NPC identity input and accepted GM-only linked records.
use crate::{
    client::{CampaignOverview, NpcRecord},
    npc_private_reference::ReferenceScope,
    record_lifecycle_view::{LifecycleKind, RecordTarget},
};
use rune::{InputBudget, TextEdit};
use serde_json::Value;
use std::collections::HashSet;

const MAX_NAME_BYTES: usize = 4096;
pub(crate) const LINK_PAGE_SIZE: usize = 32;
const MAX_ROW_TEXT_BYTES: usize = 512;

pub(crate) struct NameDraft {
    pub scope: ReferenceScope,
    original: String,
    edit: Option<TextEdit>,
}
impl NameDraft {
    pub(crate) fn new(scope: ReferenceScope, original: &str) -> Self {
        // Retain oversized or exotic accepted names unchanged; do not silently
        // truncate them to the native editing budget.
        let edit = (original.len() <= MAX_NAME_BYTES && !original.chars().any(char::is_control))
            .then(|| TextEdit::new(original).with_input_budget(InputBudget::chars(MAX_NAME_BYTES)));
        Self {
            scope,
            original: original.into(),
            edit,
        }
    }
    pub(crate) fn edit(&self) -> Option<&TextEdit> {
        self.edit.as_ref()
    }
    pub(crate) fn input_text(&self) -> &str {
        self.edit
            .as_ref()
            .map_or(self.original.as_str(), |e| e.text.as_str())
    }
    pub(crate) fn edit_mut(&mut self) -> Option<&mut TextEdit> {
        self.edit.as_mut()
    }
    pub(crate) fn dirty(&self) -> bool {
        self.edit
            .as_ref()
            .is_some_and(|e| e.text != self.original || e.is_composing())
    }
    pub(crate) fn candidate(
        &self,
        scope: &ReferenceScope,
        original: &str,
    ) -> Result<String, String> {
        if &self.scope != scope || self.original != original {
            return Err("NPC identity draft belongs to a different accepted owner.".into());
        }
        if !self.dirty() {
            // The existing core NPC mutation already trims the accepted name.
            return Ok(original.trim().into());
        }
        let edit = self
            .edit
            .as_ref()
            .ok_or("Accepted NPC name is read-only.")?;
        if edit.is_composing() {
            return Err("Finish composing the NPC name before Apply.".into());
        }
        let name = edit.text.trim();
        if name.is_empty()
            || edit.text.len() > MAX_NAME_BYTES
            || edit.text.chars().any(char::is_control)
        {
            return Err("Enter a nonempty single-line NPC name (at most 4096 UTF-8 bytes).".into());
        }
        Ok(name.into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LinkField {
    Relationships,
    Locations,
    Factions,
}
impl LinkField {
    pub(crate) const ALL: [Self; 3] = [Self::Relationships, Self::Locations, Self::Factions];
    pub(crate) fn index(self) -> usize {
        match self {
            Self::Relationships => 0,
            Self::Locations => 1,
            Self::Factions => 2,
        }
    }
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Relationships => "relationships",
            Self::Locations => "locations",
            Self::Factions => "factions",
        }
    }
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Relationships => "Relationships",
            Self::Locations => "Locations",
            Self::Factions => "Factions",
        }
    }
    fn kind(self) -> LifecycleKind {
        match self {
            Self::Relationships => LifecycleKind::Npc,
            Self::Locations => LifecycleKind::Location,
            Self::Factions => LifecycleKind::Faction,
        }
    }
    fn rows(self, owner: &NpcRecord) -> Result<&[Value], String> {
        match owner.presentation.get(self.key()) {
            None => Ok(&[]),
            Some(value) => value
                .as_array()
                .map(Vec::as_slice)
                .ok_or_else(|| format!("Accepted {} links unavailable.", self.title())),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LinkRow {
    pub target: RecordTarget,
    pub name: String,
    pub label: String,
    pub status: &'static str,
    pub active: bool,
}
impl LinkRow {
    pub(crate) fn caption(&self) -> String {
        format!("{} · ID {}", self.name, bounded(&self.target.id))
    }
}
pub(crate) struct LinkCard {
    pub rows: Vec<LinkRow>,
    pub total: usize,
}
fn bounded(value: &str) -> String {
    let mut end = value.len().min(MAX_ROW_TEXT_BYTES);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    if end == value.len() {
        value.into()
    } else {
        format!("{}…", &value[..end])
    }
}
fn target(field: LinkField, row: &Value) -> Result<RecordTarget, String> {
    let id = row
        .get("targetId")
        .and_then(Value::as_str)
        .ok_or("Malformed accepted linked identity.")?;
    row.get("label")
        .and_then(Value::as_str)
        .ok_or("Malformed accepted linked label.")?;
    RecordTarget::new(field.kind(), id)
}
fn name_for<'a>(campaign: &'a CampaignOverview, target: &RecordTarget) -> Option<&'a str> {
    fn one<'a>(mut values: impl Iterator<Item = &'a str>) -> Option<&'a str> {
        let name = values.next()?;
        (values.next().is_none() && !name.trim().is_empty()).then_some(name)
    }
    match target.kind {
        LifecycleKind::Npc => one(campaign
            .npcs
            .iter()
            .filter(|r| r.id == target.id)
            .map(|r| r.name.as_str())),
        LifecycleKind::Location => one(campaign
            .locations
            .iter()
            .filter(|r| r.id == target.id)
            .map(|r| r.name.as_str())),
        LifecycleKind::Faction => one(campaign
            .factions
            .iter()
            .filter(|r| r.id == target.id)
            .map(|r| r.name.as_str())),
        _ => None,
    }
}
pub(crate) fn card(
    owner: &NpcRecord,
    campaign: &CampaignOverview,
    field: LinkField,
    offset: usize,
) -> Result<LinkCard, String> {
    let source = field.rows(owner)?;
    if offset != 0 && (offset >= source.len() || !offset.is_multiple_of(LINK_PAGE_SIZE)) {
        return Err("Accepted linked record page is no longer available.".into());
    }
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    // Validate exact identities even outside the displayed bounded first page.
    for (i, raw) in source.iter().enumerate() {
        let target = target(field, raw)?;
        if !seen.insert(target.clone())
            || (target.kind == LifecycleKind::Npc && target.id == owner.id)
        {
            return Err("Accepted linked identities are duplicate or self-referential.".into());
        }
        if i < offset || i >= offset.saturating_add(LINK_PAGE_SIZE) {
            continue;
        }
        let name = name_for(campaign, &target);
        let archived = campaign.is_archived(target.kind.wire(), &target.id);
        let (name, status, active) = match (name, archived) {
            (Some(name), false) => (bounded(name), "Active · open linked record", true),
            (Some(name), true) => (bounded(name), "Archived · historical link retained", false),
            (None, _) => (
                format!("Unavailable {}", target.kind.label()),
                "Unavailable · historical link retained",
                false,
            ),
        };
        rows.push(LinkRow {
            target,
            name,
            label: bounded(raw["label"].as_str().expect("validated label")),
            status,
            active,
        });
    }
    Ok(LinkCard {
        rows,
        total: source.len(),
    })
}
/// An immutable accepted owner edge, never inferred from a display name.
pub(crate) fn may_open(
    owner: &NpcRecord,
    campaign: &CampaignOverview,
    field: LinkField,
    offset: usize,
    expected: &RecordTarget,
) -> bool {
    if expected.kind != field.kind()
        || name_for(campaign, expected).is_none()
        || campaign.is_archived(expected.kind.wire(), &expected.id)
        || (expected.kind == LifecycleKind::Npc && expected.id == owner.id)
    {
        return false;
    }
    // This bounded page UI cannot emit a hidden row action; recheck its exact
    // currently displayed membership and validate every identity.
    card(owner, campaign, field, offset).is_ok_and(|card| {
        card.rows
            .iter()
            .any(|row| row.active && &row.target == expected)
    })
}

#[derive(Clone, Debug)]
pub(crate) struct OpenLink {
    pub owner: ReferenceScope,
    pub mode_generation: u64,
    pub mount_epoch: u64,
    pub field: LinkField,
    pub offset: usize,
    pub target: RecordTarget,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn scope() -> ReferenceScope {
        ReferenceScope::new(
            1,
            Some("/synthetic.campaign".into()),
            3,
            (1, 2, 4),
            "campaign",
            5,
            "owner",
        )
        .unwrap()
    }
    fn owner() -> NpcRecord {
        serde_json::from_value(json!({"id":"owner","name":"Owner","notes":[{"type":"p","children":[{"text":"private"}]}],
            "presentation":{"relationships":[{"targetId":"other","label":"Private label"},{"targetId":"old","label":"Historical"}],
              "locations":[{"targetId":"other","label":"same cross-kind id"},{"targetId":"missing","label":"Keep missing"}],
              "factions":[{"targetId":"other","label":"Member","classification":{"kind":"member","role":"Guide"}}]}})).unwrap()
    }
    fn campaign() -> CampaignOverview {
        serde_json::from_value(json!({"id":"campaign","name":"Synthetic","npcs":[owner(),
            {"id":"other","name":"Duplicate","notes":[],"presentation":{}},
            {"id":"old","name":"Archived exact","notes":[],"presentation":{}},
            {"id":"other-duplicate","name":"Duplicate","notes":[],"presentation":{}}],
            "locations":[{"id":"other","name":"Duplicate"},{"id":"different","name":"Duplicate"}],
            "factions":[{"id":"other","name":"Duplicate"}],
            "recordLifecycle":{"archived":[{"kind":"npc","id":"old"}]}}))
        .unwrap()
    }
    #[test]
    fn name_exact_scope_utf8_trim_blank_and_over_budget_without_truncating_accepted() {
        let scope = scope();
        let mut draft = NameDraft::new(scope.clone(), "Original");
        assert!(!draft.dirty());
        draft.edit_mut().unwrap().replace_text("  新 name  ");
        assert_eq!(draft.candidate(&scope, "Original").unwrap(), "新 name");
        assert_eq!(draft.input_text(), "  新 name  ");
        assert!(draft.candidate(&scope, "Other").is_err());
        let mut stale = scope.clone();
        stale.revision += 1;
        assert!(draft.candidate(&stale, "Original").is_err());
        for invalid in [
            " ".to_owned(),
            "name\nline".into(),
            "λ".repeat(MAX_NAME_BYTES),
        ] {
            draft.edit_mut().unwrap().text = invalid;
            assert!(draft.candidate(&scope, "Original").is_err());
        }
        let oversized = "λ".repeat(MAX_NAME_BYTES);
        let preserved = NameDraft::new(scope.clone(), &oversized);
        assert!(preserved.edit().is_none());
        assert_eq!(preserved.candidate(&scope, &oversized).unwrap(), oversized);
    }
    #[test]
    fn exact_kind_duplicate_names_archived_and_missing_rows_resolve_without_mutation() {
        let owner = owner();
        let mut c = campaign();
        let links = card(&owner, &c, LinkField::Relationships, 0).unwrap();
        assert_eq!(links.rows[0].target.id, "other");
        assert!(links.rows[0].active);
        assert_eq!(links.rows[1].name, "Archived exact");
        assert!(!links.rows[1].active);
        let loc = card(&owner, &c, LinkField::Locations, 0).unwrap();
        assert_eq!(loc.rows[0].target.kind, LifecycleKind::Location);
        assert_eq!(loc.rows[1].label, "Keep missing");
        assert!(!loc.rows[1].active);
        let faction = card(&owner, &c, LinkField::Factions, 0).unwrap();
        assert_eq!(faction.rows[0].target.kind, LifecycleKind::Faction);
        assert!(may_open(
            &owner,
            &c,
            LinkField::Relationships,
            0,
            &links.rows[0].target
        ));
        assert!(!may_open(
            &owner,
            &c,
            LinkField::Relationships,
            0,
            &loc.rows[0].target
        ));
        assert!(!may_open(
            &owner,
            &c,
            LinkField::Relationships,
            0,
            &links.rows[1].target
        ));
        assert!(!may_open(
            &owner,
            &c,
            LinkField::Locations,
            0,
            &loc.rows[1].target
        ));
        c.npcs.iter_mut().find(|n| n.id == "other").unwrap().name = "Renamed".into();
        assert_eq!(
            card(&owner, &c, LinkField::Relationships, 0).unwrap().rows[0].name,
            "Renamed"
        );
        assert_eq!(
            card(&owner, &c, LinkField::Locations, 0).unwrap().rows[0].name,
            "Duplicate"
        );
    }
    #[test]
    fn bounded_pages_and_malformed_duplicate_identity_fail_closed() {
        let mut owner = owner();
        let mut c = campaign();
        owner.presentation["relationships"] = json!(
            (0..33)
                .map(|i| json!({"targetId":format!("npc-{i}"),"label":""}))
                .collect::<Vec<_>>()
        );
        for i in 0..33 {
            let n: NpcRecord = serde_json::from_value(
                json!({"id":format!("npc-{i}"),"name":"Duplicate","notes":[],"presentation":{}}),
            )
            .unwrap();
            c.npcs.push(n);
        }
        let more = card(&owner, &c, LinkField::Relationships, 32).unwrap();
        assert_eq!(more.total, 33);
        assert_eq!(more.rows.len(), 1);
        assert!(!may_open(
            &owner,
            &c,
            LinkField::Relationships,
            0,
            &more.rows[0].target
        ));
        assert!(may_open(
            &owner,
            &c,
            LinkField::Relationships,
            32,
            &more.rows[0].target
        ));
        owner.presentation["relationships"][32] = owner.presentation["relationships"][0].clone();
        assert!(card(&owner, &c, LinkField::Relationships, 0).is_err());
    }
}
