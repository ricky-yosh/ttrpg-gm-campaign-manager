//! GM-only, record-owned relationship authoring draft. This module neither
//! calls the host nor mirrors links onto other records. Integrate the candidate
//! into the owning record's existing compound update and expected-revision
//! guard. Existing missing/archived targets are never discarded on load or Apply.

use crate::record_lifecycle_view::{LifecycleKind, RecordStatus, RecordTarget};
use rune::{El, InputBudget, TextEdit, TextStyle, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_LABEL_BYTES: usize = 4096;
const MAX_QUERY_BYTES: usize = 512;
const PAGE_SIZE: usize = 20;
const DISPLAY_BYTES: usize = 192;
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);
fn epoch() -> u64 {
    NEXT_EPOCH.fetch_add(1, Ordering::Relaxed)
}

/// Each enum variant identifies an already-owned, persisted array; an
/// association is never automatically added to, or removed from, its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RelationshipField {
    NpcRelationships,
    NpcLocations,
    LocationNpcs,
    LocationFactions,
    ThreadPeople,
    ThreadLocations,
    ThreadFactions,
    SessionLinks,
}

impl RelationshipField {
    pub(crate) fn for_owner(kind: LifecycleKind) -> &'static [Self] {
        use RelationshipField::*;
        match kind {
            LifecycleKind::Npc => &[NpcRelationships, NpcLocations],
            LifecycleKind::Location => &[LocationNpcs, LocationFactions],
            LifecycleKind::Thread => &[ThreadPeople, ThreadLocations, ThreadFactions],
            LifecycleKind::Session => &[SessionLinks],
            _ => &[],
        }
    }
    fn targets(self) -> &'static [LifecycleKind] {
        use LifecycleKind::*;
        match self {
            Self::NpcRelationships | Self::LocationNpcs | Self::ThreadPeople => &[Npc],
            Self::NpcLocations | Self::ThreadLocations => &[Location],
            Self::LocationFactions | Self::ThreadFactions => &[Faction],
            Self::SessionLinks => &[Npc, Location, Faction, Thread, Item],
        }
    }
    fn target_kind(self, row: &Value) -> Result<LifecycleKind, String> {
        if self == Self::SessionLinks {
            let kind = row
                .get("kind")
                .and_then(Value::as_str)
                .ok_or("Session link requires an exact record kind.")?;
            self.targets()
                .iter()
                .copied()
                .find(|k| k.wire() == kind)
                .ok_or("Unsupported session link kind.".into())
        } else {
            Ok(self.targets()[0])
        }
    }
    fn path(self) -> &'static [&'static str] {
        match self {
            Self::NpcRelationships => &["presentation", "relationships"],
            Self::NpcLocations => &["presentation", "locations"],
            Self::LocationNpcs => &["associatedNpcs"],
            Self::LocationFactions => &["associatedFactions"],
            Self::ThreadPeople => &["people"],
            Self::ThreadLocations => &["locations"],
            Self::ThreadFactions => &["factions"],
            Self::SessionLinks => &["links"],
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::NpcRelationships => "NPC relationships",
            Self::NpcLocations | Self::ThreadLocations => "Locations",
            Self::ThreadFactions => "Factions",
            Self::SessionLinks => "Session record links",
            Self::LocationNpcs => "Associated NPCs",
            Self::LocationFactions => "Associated factions",
            Self::ThreadPeople => "People",
        }
    }
    fn array(self, record: &Value) -> Result<Option<&Value>, String> {
        let mut parent = record;
        let (key, ancestors) = self.path().split_last().expect("fixed relationship path");
        for ancestor in ancestors {
            parent = parent
                .get(ancestor)
                .filter(|v| v.is_object())
                .ok_or("Owning record has no valid relationship parent.")?;
        }
        match parent.get(key) {
            None => Ok(None),
            Some(value) if value.is_array() => Ok(Some(value)),
            _ => Err("Relationship field must be an array.".into()),
        }
    }
    fn put(self, record: &mut Value, value: Value) -> Result<(), String> {
        let (key, ancestors) = self.path().split_last().expect("fixed relationship path");
        let mut parent = record;
        for ancestor in ancestors {
            parent = parent
                .get_mut(ancestor)
                .filter(|v| v.is_object())
                .ok_or("Owning record candidate has no valid relationship parent.")?;
        }
        parent
            .as_object_mut()
            .ok_or("Owning record candidate is not an object.")?
            .insert((*key).to_owned(), value);
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RelationshipScope {
    pub host_generation: u64,
    pub package_path: Option<std::path::PathBuf>,
    pub campaign_id: String,
    pub revision: u64,
    pub owner: RecordTarget,
}
impl RelationshipScope {
    #[cfg(test)]
    pub(crate) fn new(
        campaign_id: impl Into<String>,
        revision: u64,
        owner: RecordTarget,
    ) -> Result<Self, String> {
        Self::scoped(0, None, campaign_id, revision, owner)
    }
    pub(crate) fn scoped(
        host_generation: u64,
        package_path: Option<std::path::PathBuf>,
        campaign_id: impl Into<String>,
        revision: u64,
        owner: RecordTarget,
    ) -> Result<Self, String> {
        let scope = Self {
            host_generation,
            package_path,
            campaign_id: campaign_id.into(),
            revision,
            owner,
        };
        RecordTarget::new(scope.owner.kind, &scope.owner.id)?;
        if scope.campaign_id.is_empty() || RelationshipField::for_owner(scope.owner.kind).is_empty()
        {
            return Err("No supported active relationship owner.".into());
        }
        Ok(scope)
    }
}

/// Include archived records so existing links can display their historical
/// target's current name/status. Missing is absence of the exact typed ID.
#[derive(Clone, Debug)]
pub(crate) struct RelationshipChoice {
    pub target: RecordTarget,
    pub name: String,
    pub status: RecordStatus,
}
#[derive(Clone)]
pub(crate) struct RelationshipIndex {
    host_generation: u64,
    package_path: Option<std::path::PathBuf>,
    campaign_id: String,
    revision: u64,
    records: Vec<RelationshipChoice>,
}
impl RelationshipIndex {
    #[cfg(test)]
    pub(crate) fn new(
        campaign_id: impl Into<String>,
        revision: u64,
        records: Vec<RelationshipChoice>,
    ) -> Result<Self, String> {
        Self::scoped(0, None, campaign_id, revision, records)
    }
    pub(crate) fn scoped(
        host_generation: u64,
        package_path: Option<std::path::PathBuf>,
        campaign_id: impl Into<String>,
        revision: u64,
        records: Vec<RelationshipChoice>,
    ) -> Result<Self, String> {
        let mut seen = HashSet::new();
        for choice in &records {
            RecordTarget::new(choice.target.kind, &choice.target.id)?;
            if choice.name.trim().is_empty() || !seen.insert(&choice.target) {
                return Err("Malformed or duplicate exact relationship identity.".into());
            }
        }
        let campaign_id = campaign_id.into();
        if campaign_id.is_empty() {
            return Err("Relationship index has no campaign identity.".into());
        }
        Ok(Self {
            host_generation,
            package_path,
            campaign_id,
            revision,
            records,
        })
    }
    fn matches(&self, scope: &RelationshipScope) -> bool {
        self.host_generation == scope.host_generation
            && self.package_path == scope.package_path
            && self.campaign_id == scope.campaign_id
            && self.revision == scope.revision
    }
    fn find(&self, target: &RecordTarget) -> Option<&RelationshipChoice> {
        self.records.iter().find(|choice| &choice.target == target)
    }
    fn active(&self, target: &RecordTarget) -> bool {
        self.find(target)
            .is_some_and(|choice| choice.status == RecordStatus::Active)
    }
}

struct LinkRow {
    target: RecordTarget,
    raw: Value,
    original_label: String,
    label: TextEdit,
}
impl LinkRow {
    fn new(field: RelationshipField, raw: Value) -> Result<Self, String> {
        let kind = field.target_kind(&raw)?;
        let target_id = raw
            .get("targetId")
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
            .ok_or("Relationship has no valid exact target ID.")?;
        let target = RecordTarget::new(kind, target_id)?;
        let label = raw
            .get("label")
            .and_then(Value::as_str)
            .ok_or("Relationship label is not text.")?
            .to_owned();
        Ok(Self {
            target,
            raw,
            original_label: label.clone(),
            label: TextEdit::new(label).with_input_budget(InputBudget::chars(MAX_LABEL_BYTES)),
        })
    }
    fn value(&self) -> Result<Value, String> {
        if self.label.is_composing() {
            return Err("Finish or cancel relationship label composition before applying.".into());
        }
        if self.label.text == self.original_label {
            return Ok(self.raw.clone());
        }
        if self.label.text.len() > MAX_LABEL_BYTES {
            return Err("Changed relationship label exceeds 4096 UTF-8 bytes.".into());
        }
        let mut raw = self.raw.clone();
        raw["label"] = json!(self.label.text);
        Ok(raw)
    }
}

struct FieldDraft {
    field: RelationshipField,
    original: Option<Value>,
    rows: Vec<LinkRow>,
}
impl FieldDraft {
    fn new(
        scope: &RelationshipScope,
        field: RelationshipField,
        record: &Value,
    ) -> Result<Self, String> {
        let original = field.array(record)?.cloned();
        let mut rows = Vec::new();
        let mut seen = HashSet::new();
        for row in original
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let row = LinkRow::new(field, row.clone())?;
            if row.target == scope.owner || !seen.insert(row.target.clone()) {
                return Err(
                    "Relationship field contains a self-link or duplicate identity.".into(),
                );
            }
            rows.push(row);
        }
        Ok(Self {
            field,
            original,
            rows,
        })
    }
    fn changed(&self) -> bool {
        let original = self
            .original
            .as_ref()
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        original.len() != self.rows.len()
            || self.rows.iter().zip(original).any(|(row, original)| {
                row.raw != *original
                    || row.label.text != row.original_label
                    || row.label.is_composing()
            })
    }
    fn value(&self) -> Result<Value, String> {
        Ok(Value::Array(
            self.rows
                .iter()
                .map(LinkRow::value)
                .collect::<Result<Vec<_>, _>>()?,
        ))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Gesture {
    Field(RelationshipField),
    ChooseKind(LifecycleKind),
    Add { target: RecordTarget, query: String },
    Remove { target: RecordTarget },
    ReplaceLongLabel { target: RecordTarget },
    LinkedPage(usize),
    ChoicePage { offset: usize, query: String },
}
#[derive(Clone, Debug)]
pub(crate) struct RelationshipEvent {
    scope: RelationshipScope,
    epoch: u64,
    field: RelationshipField,
    gesture: Gesture,
}

/// A UI-owned draft: construct from accepted owner record, apply only changed
/// arrays to the parent editor's candidate. Discard/reload reconstructs the
/// draft from the accepted record and invalidates all retained handlers.
pub(crate) struct RelationshipDraft {
    scope: RelationshipScope,
    fields: Vec<FieldDraft>,
    active: RelationshipField,
    choice_kind: LifecycleKind,
    generation: u64,
    query: TextEdit,
    linked_offset: usize,
    choice_offset: usize,
    choice_query: String,
    stale_input: TextEdit,
}
impl RelationshipDraft {
    /// A detached text sink for callbacks whose original panel has unmounted.
    /// Never used to build a submission; retains late text/composition for
    /// explicit private recovery/discard.
    pub(crate) fn scratch() -> Self {
        Self::new(
            RelationshipScope::scoped(
                0,
                None,
                "detached",
                0,
                RecordTarget::new(LifecycleKind::Session, "detached").expect("static scratch ID"),
            )
            .expect("static scratch scope"),
            &json!({"id":"detached"}),
        )
        .expect("static scratch record")
    }
    pub(crate) fn new(scope: RelationshipScope, record: &Value) -> Result<Self, String> {
        if record.get("id").and_then(Value::as_str) != Some(&scope.owner.id) {
            return Err("Relationship draft does not match the exact owner ID.".into());
        }
        let fields = RelationshipField::for_owner(scope.owner.kind)
            .iter()
            .map(|&field| FieldDraft::new(&scope, field, record))
            .collect::<Result<Vec<_>, _>>()?;
        let active = fields
            .first()
            .ok_or("Owner has no editable relationship fields.")?
            .field;
        Ok(Self {
            scope,
            fields,
            active,
            choice_kind: active.targets()[0],
            generation: epoch(),
            query: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_QUERY_BYTES)),
            linked_offset: 0,
            choice_offset: 0,
            choice_query: String::new(),
            stale_input: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_LABEL_BYTES)),
        })
    }
    #[cfg(test)]
    pub(crate) fn test_kind_event(&self, kind: LifecycleKind) -> RelationshipEvent {
        self.event(Gesture::ChooseKind(kind))
    }
    #[cfg(test)]
    pub(crate) fn test_add_event(&self, target: RecordTarget) -> RelationshipEvent {
        self.event(Gesture::Add {
            target,
            query: self.query.text.clone(),
        })
    }
    #[cfg(test)]
    pub(crate) fn test_label_input(
        &mut self,
        target: &RecordTarget,
        admitted: bool,
    ) -> &mut TextEdit {
        self.input(self.generation, self.active, Some(target), admitted)
    }
    pub(crate) fn scope(&self) -> &RelationshipScope {
        &self.scope
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.fields.iter().any(FieldDraft::changed)
            || self.query.is_composing()
            || self.has_detached_input()
    }
    pub(crate) fn has_detached_input(&self) -> bool {
        !self.stale_input.text.is_empty() || self.stale_input.is_composing()
    }
    pub(crate) fn retained_labels(&self) -> Vec<(String, &str, Option<&str>)> {
        let mut result = self
            .fields
            .iter()
            .flat_map(|f| {
                f.rows.iter().map(move |r| {
                    (
                        format!(
                            "{} · {} · {:?}",
                            f.field.label(),
                            r.target.kind.label(),
                            r.target.id
                        ),
                        r.label.text.as_str(),
                        r.label.preedit().map(|(s, _)| s),
                    )
                })
            })
            .collect::<Vec<_>>();
        if self.query.is_composing() {
            result.push((
                "Uncommitted relationship search input".into(),
                self.query.text.as_str(),
                self.query.preedit().map(|(s, _)| s),
            ));
        }
        if !self.stale_input.text.is_empty() || self.stale_input.is_composing() {
            result.push((
                "Detached late relationship input".into(),
                self.stale_input.text.as_str(),
                self.stale_input.preedit().map(|(s, _)| s),
            ));
        }
        result
    }
    fn field(&self) -> &FieldDraft {
        self.fields
            .iter()
            .find(|field| field.field == self.active)
            .expect("active owned field")
    }
    fn field_mut(&mut self) -> &mut FieldDraft {
        self.fields
            .iter_mut()
            .find(|field| field.field == self.active)
            .expect("active owned field")
    }
    fn permits(&self, current: &RelationshipScope, index: &RelationshipIndex, busy: bool) -> bool {
        !busy && current == &self.scope && index.matches(current) && index.active(&current.owner)
    }
    fn eligible(&self, index: &RelationshipIndex, target: &RecordTarget) -> bool {
        target.kind == self.choice_kind
            && target != &self.scope.owner
            && !target.id.trim().is_empty()
            && index.active(target)
            && !self.field().rows.iter().any(|row| row.target == *target)
    }
    fn choices<'a>(
        &self,
        index: &'a RelationshipIndex,
        query: &str,
    ) -> Vec<&'a RelationshipChoice> {
        if query.len() > MAX_QUERY_BYTES {
            return Vec::new();
        }
        let query = query.trim().to_lowercase();
        let linked: HashSet<_> = self.field().rows.iter().map(|r| &r.target).collect();
        let mut choices: Vec<_> = index
            .records
            .iter()
            .filter(|record| {
                record.target.kind == self.choice_kind
                    && record.status == RecordStatus::Active
                    && record.target != self.scope.owner
                    && !record.target.id.trim().is_empty()
                    && !linked.contains(&record.target)
                    && (query.is_empty()
                        || record.name.to_lowercase().contains(&query)
                        || record.target.id.to_lowercase().contains(&query))
            })
            .collect();
        choices.sort_by(|a, b| {
            a.name
                .cmp(&b.name)
                .then_with(|| a.target.id.cmp(&b.target.id))
        });
        choices
    }
    fn effective_choice_offset(&self) -> usize {
        if self.choice_query == self.query.text {
            self.choice_offset
        } else {
            0
        }
    }
    fn event(&self, gesture: Gesture) -> RelationshipEvent {
        RelationshipEvent {
            scope: self.scope.clone(),
            epoch: self.generation,
            field: self.active,
            gesture,
        }
    }
    /// Even delayed button events cannot mutate another kind/owner/revision
    /// or reuse a target that is no longer active or already linked.
    pub(crate) fn handle(
        &mut self,
        event: RelationshipEvent,
        current: &RelationshipScope,
        index: &RelationshipIndex,
        busy: bool,
    ) -> Result<(), String> {
        if event.scope != self.scope
            || event.epoch != self.generation
            || event.field != self.active
            || !self.permits(current, index, busy)
        {
            return Err("Relationship editor is stale, archived, or busy.".into());
        }
        if self.query.is_composing()
            || self
                .fields
                .iter()
                .flat_map(|f| &f.rows)
                .any(|r| r.label.is_composing())
        {
            return Err(
                "Finish or cancel label composition before changing relationship controls.".into(),
            );
        }
        match event.gesture {
            Gesture::Field(field)
                if RelationshipField::for_owner(self.scope.owner.kind).contains(&field) =>
            {
                self.active = field;
                self.choice_kind = field.targets()[0];
                self.linked_offset = 0;
                self.choice_offset = 0;
                self.choice_query = String::new();
                self.query.text.clear();
            }
            Gesture::ChooseKind(kind) if self.active.targets().contains(&kind) => {
                self.choice_kind = kind;
                self.choice_offset = 0;
                self.choice_query = self.query.text.clone();
            }
            Gesture::Add { target, query }
                if query == self.query.text
                    && query.len() <= MAX_QUERY_BYTES
                    && self.eligible(index, &target) =>
            {
                // Confirm this exact target was visible under the current choice page.
                let offset = self.effective_choice_offset();
                if !self
                    .choices(index, &query)
                    .iter()
                    .skip(offset)
                    .take(PAGE_SIZE)
                    .any(|c| c.target == target)
                {
                    return Err("Relationship choice is outside the current page.".into());
                }
                let raw = if self.active == RelationshipField::SessionLinks {
                    json!({"kind":target.kind.wire(),"targetId":target.id,"label":""})
                } else {
                    json!({"targetId":target.id,"label":""})
                };
                let row = LinkRow::new(self.active, raw)?;
                self.field_mut().rows.push(row);
                self.choice_offset = 0;
                self.choice_query = self.query.text.clone();
                self.linked_offset = (self.field().rows.len() - 1) / PAGE_SIZE * PAGE_SIZE;
            }
            Gesture::ReplaceLongLabel { target } => {
                let at = self
                    .field()
                    .rows
                    .iter()
                    .position(|row| row.target == target)
                    .ok_or("Relationship no longer exists.")?;
                if at < self.linked_offset
                    || at >= self.linked_offset + PAGE_SIZE
                    || self.field().rows[at].label.text.len() <= MAX_LABEL_BYTES
                {
                    return Err("Long label replacement is no longer available.".into());
                }
                self.field_mut().rows[at].label =
                    TextEdit::new("").with_input_budget(InputBudget::chars(MAX_LABEL_BYTES));
            }
            Gesture::Remove { target } => {
                let index = self
                    .field()
                    .rows
                    .iter()
                    .position(|row| row.target == target)
                    .ok_or("Relationship no longer exists.")?;
                if index < self.linked_offset || index >= self.linked_offset + PAGE_SIZE {
                    return Err("Relationship row is no longer visible.".into());
                }
                self.field_mut().rows.remove(index);
                let len = self.field().rows.len();
                self.linked_offset = self
                    .linked_offset
                    .min(len.saturating_sub(1) / PAGE_SIZE * PAGE_SIZE);
                self.choice_offset = 0;
                self.choice_query = self.query.text.clone();
            }
            Gesture::LinkedPage(offset)
                if offset.is_multiple_of(PAGE_SIZE) && offset < self.field().rows.len() =>
            {
                self.linked_offset = offset
            }
            Gesture::ChoicePage { offset, query }
                if query == self.query.text
                    && offset.is_multiple_of(PAGE_SIZE)
                    && offset < self.choices(index, &query).len() =>
            {
                self.choice_offset = offset;
                self.choice_query = query;
            }
            _ => {
                return Err(
                    "Relationship action is not valid for the current field or page.".into(),
                );
            }
        }
        self.generation = epoch();
        Ok(())
    }
    fn input(
        &mut self,
        generation: u64,
        field: RelationshipField,
        target: Option<&RecordTarget>,
        admitted: bool,
    ) -> &mut TextEdit {
        if !admitted || generation != self.generation || field != self.active {
            return &mut self.stale_input;
        }
        if let Some(target) = target {
            // Resolve again by exact identity, not the rendered row index.
            let Some((field_index, row_index)) =
                self.fields.iter().enumerate().find_map(|(fi, f)| {
                    (f.field == field)
                        .then(|| {
                            f.rows
                                .iter()
                                .position(|r| &r.target == target)
                                .map(|ri| (fi, ri))
                        })
                        .flatten()
                })
            else {
                return &mut self.stale_input;
            };
            &mut self.fields[field_index].rows[row_index].label
        } else {
            &mut self.query
        }
    }
    /// Patch only this owner's changed relationship arrays, atomically, into
    /// the parent editor candidate. The parent may already contain authored
    /// note/metadata edits but cannot have independently replaced these arrays.
    /// Revalidate active choices at submission; historical links already in
    /// the accepted arrays may remain unchanged or be deliberately removed/
    /// relabeled, never silently normalized or dropped.
    pub(crate) fn apply_to(
        &self,
        current: &RelationshipScope,
        index: &RelationshipIndex,
        record: &mut Value,
    ) -> Result<(), String> {
        if !self.permits(current, index, false)
            || record.get("id").and_then(Value::as_str) != Some(&self.scope.owner.id)
        {
            return Err(
                "Relationship draft no longer belongs to the active owner/revision.".into(),
            );
        }
        if self.query.is_composing() {
            return Err("Finish or cancel relationship search composition before applying.".into());
        }
        if !self.stale_input.text.is_empty() || self.stale_input.is_composing() {
            return Err("Detached relationship input retained; reconcile before applying.".into());
        }
        let mut patches = Vec::new();
        for field in &self.fields {
            if field.field.array(record)? != field.original.as_ref() {
                return Err(
                    "Owning record's accepted relationship data changed; reconcile draft.".into(),
                );
            }
            if !field.changed() {
                continue;
            }
            let original_targets: HashSet<RecordTarget> = field
                .original
                .as_ref()
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|r| LinkRow::new(field.field, r.clone()).map(|row| row.target))
                .collect::<Result<_, _>>()?;
            let mut targets = HashSet::new();
            for row in &field.rows {
                if !field.field.targets().contains(&row.target.kind)
                    || row.target == self.scope.owner
                    || !targets.insert(&row.target)
                    || (!original_targets.contains(&row.target) && !index.active(&row.target))
                {
                    return Err("New relationships require unique active exact targets.".into());
                }
            }
            patches.push((field.field, field.value()?));
        }
        // Paths were checked above, so no partial mutation on validation error.
        for (field, value) in patches {
            field.put(record, value)?;
        }
        Ok(())
    }
    /// Dedicated-mode adapter: one guarded whole-owner update; never save,
    /// stage, infer reciprocal links, or mutate another record. The older
    /// parent-compound API remains available through apply_to.
    pub(crate) fn submission(
        &self,
        current: &RelationshipScope,
        index: &RelationshipIndex,
        accepted: &Value,
    ) -> Result<Option<RelationshipSubmission>, String> {
        let mut candidate = accepted.clone();
        self.apply_to(current, index, &mut candidate)?;
        if candidate == *accepted {
            return Ok(None);
        }
        let mut expected = candidate.clone();
        // Existing core metadata normalization is deterministic; relationship
        // identities/labels are exact, including mixed session links.
        let trim = |record: &mut Value, key: &str| {
            if let Some(s) = record.get(key).and_then(Value::as_str) {
                record[key] = json!(s.trim());
            }
        };
        let (method, key, params) = match current.owner.kind {
            LifecycleKind::Npc => {
                trim(&mut expected, "name");
                (
                    "npc.update",
                    "npc",
                    json!({"npcId":current.owner.id,"expectedRevision":current.revision,"presentation":candidate["presentation"]}),
                )
            }
            LifecycleKind::Location => {
                trim(&mut expected, "name");
                (
                    "location.update",
                    "location",
                    json!({"location":candidate,"expectedRevision":current.revision}),
                )
            }
            LifecycleKind::Thread => {
                trim(&mut expected, "title");
                (
                    "thread.update",
                    "thread",
                    json!({"thread":candidate,"expectedRevision":current.revision}),
                )
            }
            LifecycleKind::Session => {
                trim(&mut expected, "title");
                trim(&mut expected, "date");
                if let Some(beats) = expected.get_mut("beats").and_then(Value::as_array_mut) {
                    for b in beats {
                        trim(b, "title");
                    }
                }
                (
                    "session.update",
                    "session",
                    json!({"session":candidate,"expectedRevision":current.revision}),
                )
            }
            _ => return Err("Unsupported relationship owner.".into()),
        };
        let revision = current
            .revision
            .checked_add(u64::from(expected != *accepted))
            .ok_or("Campaign revision exhausted.")?;
        Ok(Some(RelationshipSubmission {
            scope: current.clone(),
            generation: self.generation,
            method,
            key,
            params,
            before: accepted.clone(),
            expected,
            revision,
        }))
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RelationshipSubmission {
    pub scope: RelationshipScope,
    generation: u64,
    method: &'static str,
    key: &'static str,
    params: Value,
    before: Value,
    expected: Value,
    revision: u64,
}
impl RelationshipSubmission {
    pub(crate) fn method(&self) -> &'static str {
        self.method
    }
    pub(crate) fn params(&self) -> &Value {
        &self.params
    }
    pub(crate) fn before(&self) -> &Value {
        &self.before
    }
    pub(crate) fn expected_record(&self) -> &Value {
        &self.expected
    }
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
    pub(crate) fn validate_ack(&self, raw: &Value) -> Result<(), String> {
        let envelope = raw
            .as_object()
            .ok_or("Invalid relationship acknowledgement.")?;
        if raw.get("revision").and_then(Value::as_u64) != Some(self.revision)
            || raw.get(self.key) != Some(&self.expected)
        {
            return Err(
                "Unexpected exact relationship acknowledgement; reconcile without retry.".into(),
            );
        }
        if self.key == "npc" {
            let history = raw
                .get("history")
                .and_then(Value::as_object)
                .ok_or("Missing NPC history acknowledgement.")?;
            if envelope.len() != 3
                || history.len() != 5
                || history.get("npc") != Some(&self.expected)
                || history.get("canUndo").and_then(Value::as_bool).is_none()
                || history.get("canRedo").and_then(Value::as_bool).is_none()
                || ["undoLabel", "redoLabel"].iter().any(|k| {
                    history
                        .get(*k)
                        .is_none_or(|v| !v.is_null() && !v.is_string())
                })
            {
                return Err("Malformed NPC history acknowledgement.".into());
            }
        } else if envelope.len() != 2 {
            return Err("Unexpected relationship result fields.".into());
        }
        Ok(())
    }
    pub(crate) fn still_matches(
        &self,
        draft: &RelationshipDraft,
        index: &RelationshipIndex,
    ) -> bool {
        draft
            .submission(&self.scope, index, &self.before)
            .is_ok_and(|s| s.as_ref() == Some(self))
    }
    pub(crate) fn matches_readback(&self, revision: u64, record: &Value) -> bool {
        revision == self.revision && record == &self.expected
    }
}

fn tint(value: &str) -> rune::Color {
    hex(value).expect("static relationship color")
}
fn label(value: impl Into<String>) -> El {
    text(value)
        .font(TextStyle::new(13., 400.))
        .color(tint("#a3b2b9"))
        .wrap()
}
fn bounded(value: &str) -> String {
    let mut end = value.len().min(DISPLAY_BYTES);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    let mut summary = value[..end].to_owned();
    if end != value.len() {
        summary.push('…');
    }
    summary
}
fn choice_text(choice: &RelationshipChoice) -> String {
    format!(
        "{} · {} · ID {}",
        bounded(&choice.name),
        choice.target.kind.label(),
        format_args!("{:?}", bounded(&choice.target.id))
    )
}
fn button<S: 'static>(
    kit: &Kit,
    key: String,
    title: &str,
    primary: bool,
    enabled: bool,
    action: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(title)
        .variant(if primary {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .disabled(!enabled)
        .on_press(action)
        .build(kit)
        .key(key)
}

pub(crate) struct RelationshipViewContext<'a> {
    pub current: &'a RelationshipScope,
    pub index: &'a RelationshipIndex,
    pub busy: bool,
    pub input_blocked: bool,
}

/// The lens's admission predicate is evaluated again on actual input,
/// not just when mounting controls. The integrating State must check current
/// campaign/revision/focus/worker status and ensure these fields participate
/// in the parent editor's dirty/ack/discard lifecycle.
pub(crate) fn relationship_view<S: 'static>(
    draft: &RelationshipDraft,
    kit: &Kit,
    prefix: &str,
    context: RelationshipViewContext<'_>,
    lens: impl for<'a> Fn(&'a mut S) -> (&'a mut RelationshipDraft, bool) + 'static,
    dispatch: impl Fn(&mut S, RelationshipEvent) + 'static,
) -> El {
    let RelationshipViewContext {
        current,
        index,
        busy,
        input_blocked,
    } = context;
    let enabled = draft.permits(current, index, busy);
    let input_context = draft.permits(current, index, false);
    let dispatch = Rc::new(dispatch);
    let lens = Rc::new(lens);
    let control = |key: &str, title: &str, primary: bool, available: bool, gesture: Gesture| {
        let dispatch = dispatch.clone();
        let event = draft.event(gesture);
        button(
            kit,
            format!("{prefix}-{key}"),
            title,
            primary,
            enabled && available,
            move |state| dispatch(state, event.clone()),
        )
    };
    let mut fields = row()
        .key(format!("{prefix}-field-picker"))
        .gap(6.)
        .scroll_x();
    for (i, field) in RelationshipField::for_owner(draft.scope.owner.kind)
        .iter()
        .copied()
        .enumerate()
    {
        fields = fields.child(control(
            &format!("field-{i}"),
            field.label(),
            draft.active == field,
            draft.active != field,
            Gesture::Field(field),
        ));
    }
    let mut view=col().key(format!("{prefix}-relationship-editor")).w_full().min_w(0.).gap(8.).padding(10.)
        .child(text("GM relationship links").key(format!("{prefix}-title")).font(TextStyle::new(16.,600.)).wrap())
        .child(label("Edit only this record's owned links. No reciprocal or public links are created. Apply explicitly to accept changes.").key(format!("{prefix}-guidance")))
        .child(fields);
    if current != &draft.scope || !index.matches(current) {
        return view.child(
            label(
                "Relationship context changed. Reconcile the owning record draft before editing.",
            )
            .key(format!("{prefix}-stale-context")),
        );
    }
    if !enabled {
        view = view.child(
            label("Relationship editor is read-only while stale, archived, or busy.")
                .key(format!("{prefix}-read-only-reason")),
        );
    }
    let field = draft.field();
    view = view.child(
        label(format!(
            "{} · {} linked records",
            field.field.label(),
            field.rows.len()
        ))
        .key(format!("{prefix}-linked-count")),
    );
    let generation = draft.generation;
    let active = draft.active;
    for (i, linked) in field
        .rows
        .iter()
        .enumerate()
        .skip(draft.linked_offset)
        .take(PAGE_SIZE)
    {
        let target = linked.target.clone();
        let endpoint = index.find(&target);
        let description = endpoint.map(choice_text).unwrap_or_else(|| {
            format!(
                "Unavailable {} · ID {}",
                target.kind.label(),
                bounded(&target.id)
            )
        });
        let status = endpoint
            .map(|c| {
                if c.status == RecordStatus::Archived {
                    "Archived · historical link"
                } else {
                    "Active"
                }
            })
            .unwrap_or("Unavailable · historical link retained");
        let mut item = col()
            .key(format!("{prefix}-row-{generation}-{i}"))
            .w_full()
            .min_w(0.)
            .gap(4.)
            .padding(6.)
            .fill(tint("#202c33"))
            .child(label(description))
            .child(label(status));
        if linked.label.text.len() > MAX_LABEL_BYTES {
            item = item
                .child(label(bounded(&linked.label.text)))
                .child(label(
                    "Oversized label retained. Replace explicitly to edit it.",
                ))
                .child(control(
                    &format!("replace-label-{i}"),
                    "Replace long label",
                    false,
                    true,
                    Gesture::ReplaceLongLabel {
                        target: target.clone(),
                    },
                ));
        } else if input_context {
            let lens = lens.clone();
            let target = target.clone();
            let local = text_input(&linked.label, TextStyle::new(14., 400.))
                .key(format!("{prefix}-label-{i}"))
                .label("Relationship label")
                .w_full()
                .min_w(0.)
                .min_h(34.)
                .padding(6.)
                .fill(tint("#263239"))
                .color(tint("#eee7da"))
                .max_len(MAX_LABEL_BYTES)
                .on_edit(move |state: &mut S| {
                    let (draft, admitted) = lens(state);
                    draft.input(generation, active, Some(&target), admitted)
                });
            item = item.child(if input_blocked { local.inert() } else { local });
        } else {
            item = item.child(label(bounded(&linked.label.text)));
        }
        item = item.child(control(
            &format!("remove-{i}"),
            "Remove link",
            false,
            true,
            Gesture::Remove {
                target: target.clone(),
            },
        ));
        view = view.child(item);
    }
    if field.rows.is_empty() {
        view = view.child(label("No links in this field.").key(format!("{prefix}-empty-links")));
    }
    let mut pages = row().key(format!("{prefix}-linked-pages")).gap(5.);
    if draft.linked_offset > 0 {
        pages = pages.child(control(
            "linked-prev",
            "Previous links",
            false,
            true,
            Gesture::LinkedPage(draft.linked_offset.saturating_sub(PAGE_SIZE)),
        ));
    }
    if draft.linked_offset + PAGE_SIZE < field.rows.len() {
        pages = pages.child(control(
            "linked-next",
            "More links",
            false,
            true,
            Gesture::LinkedPage(draft.linked_offset + PAGE_SIZE),
        ));
    }
    view = view.child(pages).child(
        text("Add an active target")
            .key(format!("{prefix}-choice-title"))
            .font(TextStyle::new(14., 600.)),
    );
    if draft.active == RelationshipField::SessionLinks {
        let mut kinds = row()
            .key(format!("{prefix}-target-kinds"))
            .gap(5.)
            .scroll_x();
        for kind in draft.active.targets() {
            kinds = kinds.child(control(
                &format!("kind-{}", kind.wire()),
                kind.label(),
                draft.choice_kind == *kind,
                draft.choice_kind != *kind,
                Gesture::ChooseKind(*kind),
            ));
        }
        view = view.child(kinds);
    }
    if input_context {
        let lens = lens.clone();
        let local = text_input(&draft.query, TextStyle::new(14., 400.))
            .key(format!("{prefix}-query"))
            .label("Find active target")
            .single_line()
            .w_full()
            .min_h(34.)
            .padding(6.)
            .fill(tint("#263239"))
            .color(tint("#eee7da"))
            .max_len(MAX_QUERY_BYTES)
            .on_edit(move |state: &mut S| {
                let (draft, admitted) = lens(state);
                draft.input(generation, active, None, admitted)
            });
        view = view.child(if input_blocked { local.inert() } else { local });
    } else {
        view =
            view.child(label(bounded(&draft.query.text)).key(format!("{prefix}-query-read-only")));
    }
    if draft.query.text.len() > MAX_QUERY_BYTES {
        return view.child(
            label("Search exceeds the UTF-8 byte limit.").key(format!("{prefix}-query-too-long")),
        );
    }
    let choices = draft.choices(index, &draft.query.text);
    let offset = draft.effective_choice_offset();
    view = view.child(
        label(format!("{} eligible active targets", choices.len()))
            .key(format!("{prefix}-choice-count")),
    );
    for (i, choice) in choices.iter().enumerate().skip(offset).take(PAGE_SIZE) {
        view = view.child(
            row()
                .key(format!("{prefix}-choice-{generation}-{i}"))
                .w_full()
                .min_w(0.)
                .gap(6.)
                .center_y()
                .child(label(choice_text(choice)).grow(1.).min_w(0.))
                .child(control(
                    &format!("add-{i}"),
                    "Add link",
                    true,
                    true,
                    Gesture::Add {
                        target: choice.target.clone(),
                        query: draft.query.text.clone(),
                    },
                )),
        );
    }
    let mut pages = row().key(format!("{prefix}-choice-pages")).gap(5.);
    if offset > 0 {
        pages = pages.child(control(
            "choices-prev",
            "Previous choices",
            false,
            true,
            Gesture::ChoicePage {
                offset: offset.saturating_sub(PAGE_SIZE),
                query: draft.query.text.clone(),
            },
        ));
    }
    if offset + PAGE_SIZE < choices.len() {
        pages = pages.child(control(
            "choices-next",
            "More choices",
            false,
            true,
            Gesture::ChoicePage {
                offset: offset + PAGE_SIZE,
                query: draft.query.text.clone(),
            },
        ));
    }
    view.child(pages)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    fn target(kind: LifecycleKind, id: &str) -> RecordTarget {
        RecordTarget::new(kind, id).unwrap()
    }
    fn scope(kind: LifecycleKind, id: &str) -> RelationshipScope {
        RelationshipScope::new("synthetic-campaign", 7, target(kind, id)).unwrap()
    }
    fn choice(
        kind: LifecycleKind,
        id: &str,
        name: &str,
        status: RecordStatus,
    ) -> RelationshipChoice {
        RelationshipChoice {
            target: target(kind, id),
            name: name.into(),
            status,
        }
    }
    fn index() -> RelationshipIndex {
        use LifecycleKind::*;
        use RecordStatus::*;
        RelationshipIndex::new(
            "synthetic-campaign",
            7,
            vec![
                choice(Npc, "owner", "Owner", Active),
                choice(Npc, " exact id ", "Lantern twin", Active),
                choice(Npc, "other", "Lantern twin", Active),
                choice(Npc, "archived", "Old NPC", Archived),
                choice(Location, "owner", "Location sharing NPC ID", Active),
                choice(Location, " exact id ", "Lantern town", Active),
                choice(Location, "old-loc", "Old place", Archived),
                choice(Faction, "faction", "Faction", Active),
                choice(Thread, "thread", "Thread", Active),
                choice(Session, "session", "Session", Active),
                choice(Item, " exact id ", "Item sharing exact id", Active),
            ],
        )
        .unwrap()
    }
    fn npc() -> Value {
        json!({"id":"owner","name":"Owner","notes":[{"type":"unknown","children":[{"text":"PRIVATE_NOTES"}]}],
            "presentation":{"playerDescription":"Public text unchanged","portrait":{"type":"img","url":"assets/private"},
                "relationships":[{"targetId":"missing","label":"Historical dangling","future":{"retain":[0,false,""]}},{"targetId":"archived","label":"Old ally"}],
                "locations":[{"targetId":"old-loc","label":"Old town"}],"factions":[],"opaque":{"retain":true}}})
    }
    #[test]
    fn exact_kind_owned_patch_preserves_every_unedited_field_and_historical_row() {
        use LifecycleKind::*;
        let current = scope(Npc, "owner");
        let index = index();
        let original = npc();
        let mut draft = RelationshipDraft::new(current.clone(), &original).unwrap();
        assert_eq!(draft.scope(), &current);
        assert!(!draft.is_dirty());
        let before = draft.event(Gesture::Add {
            target: target(Npc, " exact id "),
            query: String::new(),
        });
        draft
            .handle(before.clone(), &current, &index, false)
            .unwrap();
        assert!(draft.is_dirty());
        assert!(draft.handle(before, &current, &index, false).is_err());
        // Same ID in another kind is distinct, not a self-link or duplicate.
        let wrong = draft.event(Gesture::Add {
            target: target(Location, "owner"),
            query: String::new(),
        });
        assert!(draft.handle(wrong, &current, &index, false).is_err());
        let switch = draft.event(Gesture::Field(RelationshipField::NpcLocations));
        draft.handle(switch, &current, &index, false).unwrap();
        let add = draft.event(Gesture::Add {
            target: target(Location, "owner"),
            query: String::new(),
        });
        draft.handle(add, &current, &index, false).unwrap();
        let mut candidate = original.clone();
        candidate["presentation"]["playerDescription"] = json!("Other parent editor edit");
        draft.apply_to(&current, &index, &mut candidate).unwrap();
        let mut expected = original;
        expected["presentation"]["playerDescription"] = json!("Other parent editor edit");
        expected["presentation"]["relationships"]
            .as_array_mut()
            .unwrap()
            .push(json!({"targetId":" exact id ","label":""}));
        expected["presentation"]["locations"]
            .as_array_mut()
            .unwrap()
            .push(json!({"targetId":"owner","label":""}));
        assert_eq!(candidate, expected);
    }

    #[test]
    fn invalid_stale_archived_and_duplicate_gestures_never_patch_candidate() {
        use LifecycleKind::*;
        let current = scope(Npc, "owner");
        let index = index();
        let original = npc();
        let mut draft = RelationshipDraft::new(current.clone(), &original).unwrap();
        for id in ["owner", "missing", "archived", "not-found"] {
            let event = draft.event(Gesture::Add {
                target: target(Npc, id),
                query: String::new(),
            });
            assert!(draft.handle(event, &current, &index, false).is_err());
        }
        let add = draft.event(Gesture::Add {
            target: target(Npc, "other"),
            query: String::new(),
        });
        let stale = RelationshipScope {
            revision: 8,
            ..current.clone()
        };
        assert!(draft.handle(add.clone(), &stale, &index, false).is_err());
        assert!(draft.handle(add.clone(), &current, &index, true).is_err());
        draft.handle(add, &current, &index, false).unwrap();
        let mut new_index = index.clone();
        new_index
            .records
            .iter_mut()
            .find(|c| c.target == target(Npc, "other"))
            .unwrap()
            .status = RecordStatus::Archived;
        let mut record = original.clone();
        assert!(draft.apply_to(&current, &new_index, &mut record).is_err());
        assert_eq!(record, original);
        let generation = draft.generation;
        draft
            .input(generation, draft.active, Some(&target(Npc, "other")), true)
            .text = "λ".repeat(MAX_LABEL_BYTES);
        assert!(draft.apply_to(&current, &index, &mut record).is_err());
        assert_eq!(record, original);
        let mut changed = original.clone();
        changed["presentation"]["relationships"][0]["label"] = json!("Concurrent change");
        let before = changed.clone();
        assert!(draft.apply_to(&current, &index, &mut changed).is_err());
        assert_eq!(changed, before);
    }

    #[test]
    fn location_thread_fields_map_exact_paths_without_parent_or_origin_changes() {
        use LifecycleKind::*;
        for (kind, id, original, field, path) in [
            (
                Location,
                " exact id ",
                json!({"id":" exact id ","parentId":"historical","associatedNpcs":[],"associatedFactions":[{"targetId":"missing","label":"old"}],"gmNotes":"private"}),
                RelationshipField::LocationNpcs,
                "associatedNpcs",
            ),
            (
                Thread,
                "thread",
                json!({"id":"thread","title":"Thread","originRef":{"sessionId":"past","beatId":"beat"},"people":[],"locations":[{"targetId":"missing","label":"old"}],"factions":[],"gmPossibilities":[{"type":"opaque"}]}),
                RelationshipField::ThreadPeople,
                "people",
            ),
        ] {
            let current = scope(kind, id);
            let index = index();
            let mut draft = RelationshipDraft::new(current.clone(), &original).unwrap();
            assert_eq!(draft.active, field);
            let event = draft.event(Gesture::Add {
                target: target(Npc, " exact id "),
                query: String::new(),
            });
            draft.handle(event, &current, &index, false).unwrap();
            let mut candidate = original.clone();
            draft.apply_to(&current, &index, &mut candidate).unwrap();
            let mut expected = original;
            expected[path] = json!([{"targetId":" exact id ","label":""}]);
            assert_eq!(candidate, expected);
        }
        assert!(RelationshipScope::new("synthetic", 7, target(Faction, "faction")).is_err());
    }

    #[test]
    fn omitted_legacy_array_and_oversize_unchanged_label_are_not_normalized() {
        let current = scope(LifecycleKind::Npc, "owner");
        let original = json!({"id":"owner","presentation":{"relationships":[{"targetId":"missing","label":"λ".repeat(MAX_LABEL_BYTES)}],"playerDescription":"Keep"}});
        let index = index();
        let mut draft = RelationshipDraft::new(current.clone(), &original).unwrap();
        let mut candidate = original.clone();
        draft.apply_to(&current, &index, &mut candidate).unwrap();
        assert_eq!(candidate, original);
        let stale_generation = draft.generation;
        let replace = draft.event(Gesture::ReplaceLongLabel {
            target: target(LifecycleKind::Npc, "missing"),
        });
        draft.handle(replace, &current, &index, false).unwrap();
        draft
            .input(
                stale_generation,
                draft.active,
                Some(&target(LifecycleKind::Npc, "missing")),
                true,
            )
            .text = "Stale ignored".into();
        let generation = draft.generation;
        draft
            .input(
                generation,
                draft.active,
                Some(&target(LifecycleKind::Npc, "missing")),
                true,
            )
            .text = "Short replacement".into();
        assert!(
            draft.apply_to(&current, &index, &mut candidate).is_err(),
            "late stale input retained"
        );
        draft.stale_input = TextEdit::new(""); // explicit stale input discard in this fixture
        let event = draft.event(Gesture::Field(RelationshipField::NpcLocations));
        draft.handle(event, &current, &index, false).unwrap();
        let add = draft.event(Gesture::Add {
            target: target(LifecycleKind::Location, "owner"),
            query: String::new(),
        });
        draft.handle(add, &current, &index, false).unwrap();
        draft.apply_to(&current, &index, &mut candidate).unwrap();
        let mut expected = original;
        expected["presentation"]["relationships"][0]["label"] = json!("Short replacement");
        expected["presentation"]["locations"] = json!([{"targetId":"owner","label":""}]);
        assert_eq!(candidate, expected);
    }

    struct Fixture {
        draft: RelationshipDraft,
        current: RelationshipScope,
        index: RelationshipIndex,
        busy: bool,
        errors: Vec<String>,
    }
    fn fixture() -> Fixture {
        let current = scope(LifecycleKind::Npc, "owner");
        Fixture {
            draft: RelationshipDraft::new(current.clone(), &npc()).unwrap(),
            current,
            index: index(),
            busy: false,
            errors: vec![],
        }
    }
    fn view(s: &Fixture, _: &mut Cx<Fixture>) -> El {
        col()
            .w_full()
            .h_full()
            .padding(10.)
            .child(relationship_view(
                &s.draft,
                &Kit::neutral(true),
                "rel",
                RelationshipViewContext {
                    current: &s.current,
                    index: &s.index,
                    busy: s.busy,
                    input_blocked: false,
                },
                |s: &mut Fixture| {
                    let admitted = s.draft.permits(&s.current, &s.index, false);
                    (&mut s.draft, admitted)
                },
                |s, event| {
                    if let Err(error) = s.draft.handle(event, &s.current, &s.index, s.busy) {
                        s.errors.push(error);
                    }
                },
            ))
    }
    fn settle(runtime: &mut Runtime<Fixture>) {
        for _ in 0..300 {
            if !runtime.frame(1. / 60.) && !runtime.has_pending_input() {
                return;
            }
        }
        panic!("Relationship fixture did not settle");
    }
    fn tap(runtime: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = runtime
            .find(key)
            .unwrap_or_else(|| panic!("Missing control {key}"));
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        settle(runtime);
    }
    #[test]
    fn relationship_root_keys_preserve_identity_when_busy_or_links_empty() {
        // A passive worker inserts a read-only reason and removing the last
        // link inserts the empty-field hint before the existing pagers. The
        // accepted query, focus and all persistent root children must retain
        // their own semantic identities; generation-keyed rows may remount.
        fn stable_paths(runtime: &Runtime<Fixture>) -> Vec<String> {
            let elements = runtime.elements();
            let root = elements
                .iter()
                .find(|element| {
                    !element.exiting && element.key.as_deref() == Some("rel-relationship-editor")
                })
                .unwrap();
            let children = elements
                .iter()
                .filter(|element| {
                    !element.exiting
                        && element
                            .path
                            .rsplit_once('/')
                            .is_some_and(|(parent, _)| parent == root.path.as_str())
                })
                .collect::<Vec<_>>();
            assert!(!children.is_empty());
            assert!(
                children.iter().all(|child| child.key.is_some()),
                "relationship root has unkeyed direct children"
            );
            [
                "rel-title",
                "rel-guidance",
                "rel-field-picker",
                "rel-linked-count",
                "rel-linked-pages",
                "rel-choice-title",
                "rel-query",
                "rel-choice-count",
                "rel-choice-pages",
            ]
            .iter()
            .map(|key| {
                let matching = children
                    .iter()
                    .filter(|child| child.key.as_deref() == Some(*key))
                    .collect::<Vec<_>>();
                assert_eq!(matching.len(), 1, "one persistent root child: {key}");
                matching[0].path.clone()
            })
            .collect()
        }

        let mut runtime = Runtime::new(fixture(), view, (1500., 1200.), Env::new(true, 1.));
        settle(&mut runtime);
        let initial = stable_paths(&runtime);
        assert!(runtime.find("rel-read-only-reason").is_none());
        assert!(runtime.find("rel-empty-links").is_none());
        tap(&mut runtime, "rel-query");
        runtime.paste("Lantern");
        settle(&mut runtime);
        runtime.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
        settle(&mut runtime);
        runtime.update(|state, _| state.busy = true);
        settle(&mut runtime);
        assert!(runtime.find("rel-read-only-reason").is_some());
        assert_eq!(stable_paths(&runtime), initial);
        assert!(
            runtime
                .elements()
                .iter()
                .any(|element| element.key.as_deref() == Some("rel-query")
                    && element.focused
                    && !element.exiting)
        );
        assert_eq!(runtime.state.draft.query.text, "Lantern");
        assert_eq!(
            runtime.state.draft.query.preedit().map(|(text, _)| text),
            Some("未確定")
        );
        runtime.update(|state, _| {
            state.busy = false;
            state.draft.query.cancel_composition();
        });
        settle(&mut runtime);
        assert!(runtime.find("rel-read-only-reason").is_none());
        assert_eq!(stable_paths(&runtime), initial);
        tap(&mut runtime, "rel-remove-1");
        tap(&mut runtime, "rel-remove-0");
        assert!(runtime.find("rel-empty-links").is_some());
        assert_eq!(stable_paths(&runtime), initial);
        assert_eq!(runtime.state.draft.query.text, "Lantern");
        assert!(runtime.state.draft.field().rows.is_empty());
        let mut actual = npc();
        runtime
            .state
            .draft
            .apply_to(&runtime.state.current, &runtime.state.index, &mut actual)
            .unwrap();
        let mut expected = npc();
        expected["presentation"]["relationships"] = json!([]);
        assert_eq!(actual, expected);
        assert!(runtime.state.errors.is_empty());
    }

    #[test]
    fn actual_rune_add_label_remove_and_kind_switch_are_local_exact_drafts() {
        let mut runtime = Runtime::new(fixture(), view, (1500., 1200.), Env::new(true, 1.));
        settle(&mut runtime);
        tap(&mut runtime, "rel-query");
        runtime.paste(" exact id ");
        settle(&mut runtime);
        assert!(runtime.find("rel-add-0").is_some());
        assert!(runtime.find("rel-add-1").is_none());
        tap(&mut runtime, "rel-add-0");
        tap(&mut runtime, "rel-label-2");
        runtime.paste("Private ally");
        settle(&mut runtime);
        tap(&mut runtime, "rel-remove-1"); // explicit remove of archived link; dangling retained
        tap(&mut runtime, "rel-field-1");
        tap(&mut runtime, "rel-query");
        runtime.paste("sharing NPC ID");
        settle(&mut runtime);
        tap(&mut runtime, "rel-add-0");
        let mut record = npc();
        runtime
            .state
            .draft
            .apply_to(&runtime.state.current, &runtime.state.index, &mut record)
            .unwrap();
        assert_eq!(
            record["presentation"]["relationships"],
            json!([
                {"targetId":"missing","label":"Historical dangling","future":{"retain":[0,false,""]}},
                {"targetId":" exact id ","label":"Private ally"}
            ])
        );
        assert_eq!(
            record["presentation"]["locations"],
            json!([{"targetId":"old-loc","label":"Old town"},{"targetId":"owner","label":""}])
        );
        assert_eq!(
            record["presentation"]["playerDescription"],
            "Public text unchanged"
        );
        assert!(
            runtime.state.errors.is_empty(),
            "{:?}",
            runtime.state.errors
        );
    }
    fn session_record() -> Value {
        json!({"id":"session","title":"Session","number":1,"date":"","whereLeftOff":[],"prep":[],"happened":[],"summary":[],
            "beats":[{"id":"beat","title":"Beat","status":"planned","notes":[{"type":"opaque","children":[{"text":"private"}]}],"place":{"kind":"location","locationId":"old-loc"}}],
            "links":[{"kind":"npc","targetId":" exact id ","label":" legacy NPC "},{"kind":"location","targetId":" exact id ","label":" exact place "},{"kind":"item","targetId":"missing","label":" private missing "}],"visits":[{"opaque":true}]})
    }
    #[test]
    fn mixed_session_links_preserve_order_exact_composite_ids_and_beats() {
        use LifecycleKind::*;
        let current = scope(Session, "session");
        let index = index();
        let original = session_record();
        let mut draft = RelationshipDraft::new(current.clone(), &original).unwrap();
        assert_eq!(draft.active, RelationshipField::SessionLinks);
        // Same exact ID in another kind is legal; current NPC/location
        // entries are distinct from the active item sharing that ID.
        let e = draft.event(Gesture::ChooseKind(Item));
        draft.handle(e, &current, &index, false).unwrap();
        let e = draft.event(Gesture::Add {
            target: target(Item, " exact id "),
            query: String::new(),
        });
        draft.handle(e, &current, &index, false).unwrap();
        let epoch = draft.generation;
        draft
            .input(epoch, draft.active, Some(&target(Item, " exact id ")), true)
            .text = " private item é ".into();
        let m = draft
            .submission(&current, &index, &original)
            .unwrap()
            .unwrap();
        assert_eq!(m.method(), "session.update");
        assert_eq!(m.revision(), 8);
        assert_eq!(m.before(), &original);
        let mut expected = original.clone();
        expected["links"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"item","targetId":" exact id ","label":" private item é "}));
        assert_eq!(m.expected_record(), &expected);
        assert_eq!(m.params()["session"], expected);
        m.validate_ack(&json!({"revision":8,"session":expected}))
            .unwrap();
        let mut wrong = expected.clone();
        wrong["links"][0]["targetId"] = json!("exact id");
        assert!(
            m.validate_ack(&json!({"revision":8,"session":wrong}))
                .is_err()
        );
        assert!(m.still_matches(&draft, &index));
        assert!(m.matches_readback(8, &expected));
        let e = draft.event(Gesture::Remove {
            target: target(Npc, " exact id "),
        });
        draft.handle(e, &current, &index, false).unwrap();
        assert!(!m.still_matches(&draft, &index));
        assert!(
            !RelationshipField::for_owner(Npc)
                .iter()
                .any(|f| f.path() == ["presentation", "factions"])
        );
    }
    #[test]
    fn exact_host_mount_catalog_scope_and_heartbeat_ime() {
        let g = scope(LifecycleKind::Npc, "owner");
        let mut other = g.clone();
        other.host_generation = 10;
        let d = RelationshipDraft::new(g.clone(), &npc()).unwrap();
        assert!(d.submission(&other, &index(), &npc()).is_err());
        let mut runtime = Runtime::new(fixture(), view, (1500., 1200.), Env::new(true, 1.));
        settle(&mut runtime);
        tap(&mut runtime, "rel-label-0");
        runtime.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut runtime);
        runtime.state.busy = true;
        runtime.invalidate();
        settle(&mut runtime);
        runtime.ime(rune::Ime::Preedit("追加文字".into(), None, Vec::new()));
        settle(&mut runtime);
        assert_eq!(
            runtime.state.draft.field().rows[0]
                .label
                .preedit()
                .map(|(s, _)| s),
            Some("追加文字")
        );
        assert!(runtime.state.draft.is_dirty());
        assert!(
            runtime
                .state
                .draft
                .submission(&g, &runtime.state.index, &npc())
                .is_err()
        );
        assert!(
            runtime
                .state
                .draft
                .retained_labels()
                .iter()
                .any(|(_, _, preedit)| *preedit == Some("追加文字"))
        );
        runtime.state.busy = false;
        runtime.state.draft.field_mut().rows[0]
            .label
            .cancel_composition();
        runtime.invalidate();
        settle(&mut runtime);
        assert!(!runtime.state.draft.is_dirty());
    }
    #[test]
    fn actual_rune_mixed_session_kind_choice_and_explicit_local_draft() {
        let current = scope(LifecycleKind::Session, "session");
        let index = index();
        let mut runtime = Runtime::new(
            Fixture {
                draft: RelationshipDraft::new(current.clone(), &session_record()).unwrap(),
                current,
                index,
                busy: false,
                errors: vec![],
            },
            view,
            (1500., 1300.),
            Env::new(true, 1.),
        );
        settle(&mut runtime);
        tap(&mut runtime, "rel-kind-item");
        tap(&mut runtime, "rel-add-0");
        tap(&mut runtime, "rel-label-3");
        runtime.paste(" Item é ");
        settle(&mut runtime);
        let m = runtime
            .state
            .draft
            .submission(
                &runtime.state.current,
                &runtime.state.index,
                &session_record(),
            )
            .unwrap()
            .unwrap();
        assert_eq!(
            m.expected_record()["links"][3],
            json!({"kind":"item","targetId":" exact id ","label":" Item é "})
        );
        assert!(runtime.state.errors.is_empty());
    }
    #[test]
    fn actual_host_relationship_updates_exactly_match_four_owner_acknowledgements() {
        use LifecycleKind::*;
        use std::{
            io::{BufRead, BufReader, Write},
            process::{Command, Stdio},
        };
        let host = std::env::var_os("CAMPAIGN_HOST")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/campaign")
            });
        let mut p = Command::new(host)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("compatible campaign CLI");
        let mut input = p.stdin.take().unwrap();
        let mut output = BufReader::new(p.stdout.take().unwrap());
        let mut serial = 0;
        let mut call = |method: &str, params: Value| {
            serial += 1;
            writeln!(
                input,
                "{}",
                json!({"jsonrpc":"2.0","id":serial,"method":method,"params":params})
            )
            .unwrap();
            input.flush().unwrap();
            let mut line = String::new();
            output.read_line(&mut line).unwrap();
            let row: Value = serde_json::from_str(&line).unwrap();
            row.get("result")
                .unwrap_or_else(|| panic!("{method}: {row}"))
                .clone()
        };
        let created = call(
            "campaign.new",
            json!({"name":"Synthetic private links","expectedRevision":0}),
        );
        let campaign = created["campaign"]["id"].as_str().unwrap().to_owned();
        let owner = call("npc.create", json!({"name":"Owner","expectedRevision":1}))["npc"].clone();
        let guide = call("npc.create", json!({"name":"Guide","expectedRevision":2}))["npc"].clone();
        let loc = call(
            "location.create",
            json!({"name":"Place","expectedRevision":3}),
        )["location"]
            .clone();
        let fac = call(
            "faction.create",
            json!({"name":"Guild","expectedRevision":4}),
        )["faction"]
            .clone();
        let thread = call(
            "thread.create",
            json!({"title":"Private thread","expectedRevision":5}),
        )["thread"]
            .clone();
        let session = call(
            "session.create",
            json!({"title":"Private session","expectedRevision":6}),
        )["session"]
            .clone();
        let session_id = session["id"].as_str().unwrap().to_owned();
        let id = |value: &Value| value["id"].as_str().unwrap().to_owned();
        let owner_id = id(&owner);
        let guide_id = id(&guide);
        let loc_id = id(&loc);
        let fac_id = id(&fac);
        // Explicit canonical faction metadata is independently owned and
        // must be retained byte-for-byte by ordinary relationship updates.
        let owner=call("faction.affiliation.set",json!({"npcId":owner_id,"factionId":fac_id,"expectedRevision":7,
          "affiliation":{"label":"Member","classification":{"kind":"member","role":"Private role"}}}))["npc"].clone();
        let choices = vec![
            choice(Npc, &owner_id, "Owner", RecordStatus::Active),
            choice(Npc, &guide_id, "Guide", RecordStatus::Active),
            choice(Location, &loc_id, "Place", RecordStatus::Active),
            choice(Faction, &fac_id, "Guild", RecordStatus::Active),
            choice(Thread, &id(&thread), "Private thread", RecordStatus::Active),
            choice(
                Session,
                &id(&session),
                "Private session",
                RecordStatus::Active,
            ),
        ];
        for (i, (kind, raw)) in [
            (Npc, owner),
            (Location, loc),
            (Thread, thread),
            (Session, session),
        ]
        .into_iter()
        .enumerate()
        {
            let rev = 8 + i as u64;
            let current =
                RelationshipScope::scoped(1, None, &campaign, rev, target(kind, &id(&raw)))
                    .unwrap();
            let index =
                RelationshipIndex::scoped(1, None, &campaign, rev, choices.clone()).unwrap();
            let mut draft = RelationshipDraft::new(current.clone(), &raw).unwrap();
            let e = draft.event(Gesture::Add {
                target: target(Npc, &guide_id),
                query: String::new(),
            });
            draft.handle(e, &current, &index, false).unwrap();
            let generation = draft.generation;
            draft
                .input(
                    generation,
                    draft.active,
                    Some(&target(Npc, &guide_id)),
                    true,
                )
                .text = if kind == Session {
                "  Private link é  ".into()
            } else {
                "Private link".into()
            };
            if kind == Session {
                let e = draft.event(Gesture::ChooseKind(Location));
                draft.handle(e, &current, &index, false).unwrap();
                let e = draft.event(Gesture::Add {
                    target: target(Location, &loc_id),
                    query: String::new(),
                });
                draft.handle(e, &current, &index, false).unwrap();
                let generation = draft.generation;
                draft
                    .input(
                        generation,
                        draft.active,
                        Some(&target(Location, &loc_id)),
                        true,
                    )
                    .text = "  Historical private place  ".into();
            }
            let m = draft.submission(&current, &index, &raw).unwrap().unwrap();
            assert!(m.still_matches(&draft, &index));
            let ack = call(m.method(), m.params().clone());
            m.validate_ack(&ack).unwrap();
            let method = match kind {
                Npc => "npc.get",
                Location => "location.get",
                Thread => "thread.get",
                Session => "session.get",
                _ => unreachable!(),
            };
            let params = match kind {
                Npc => json!({"npcId":id(&raw)}),
                Location => json!({"locationId":id(&raw)}),
                Thread => json!({"threadId":id(&raw)}),
                Session => json!({"sessionId":id(&raw)}),
                _ => unreachable!(),
            };
            let readback = call(method, params);
            let key = kind.wire();
            assert!(m.matches_readback(readback["revision"].as_u64().unwrap(), &readback[key]));
        }
        let unchanged = call("npc.get", json!({"npcId":guide_id}));
        assert_eq!(unchanged["npc"], guide, "no reciprocal NPC link inferred");
        // Archiving and confirmed deletion leave authored historical links in
        // the session. The corrected host accepts exact padded labels on
        // both initial authoring and explicit relabel of an unavailable row.
        let archived = call(
            "record.archive",
            json!({"target":{"kind":"npc","id":guide_id},"expectedRevision":12}),
        );
        let rev = archived["revision"].as_u64().unwrap();
        let deleted = call(
            "record.deletePermanent",
            json!({"target":{"kind":"location","id":loc_id},"expectedRevision":rev,
            "confirmation":{"target":{"kind":"location","id":loc_id},"confirmed":true}}),
        );
        let rev = deleted["revision"].as_u64().unwrap();
        let raw = call("session.get", json!({"sessionId":session_id}))["session"].clone();
        assert_eq!(
            raw["links"],
            json!([
                {"kind":"npc","targetId":guide_id,"label":"  Private link é  "},
                {"kind":"location","targetId":loc_id,"label":"  Historical private place  "}
            ])
        );
        let scope =
            RelationshipScope::scoped(1, None, &campaign, rev, target(Session, &session_id))
                .unwrap();
        let historical = choices
            .into_iter()
            .filter_map(|mut c| {
                if c.target == target(Location, &loc_id) {
                    return None;
                }
                if c.target == target(Npc, &guide_id) {
                    c.status = RecordStatus::Archived;
                }
                Some(c)
            })
            .collect();
        let index = RelationshipIndex::scoped(1, None, &campaign, rev, historical).unwrap();
        let mut draft = RelationshipDraft::new(scope.clone(), &raw).unwrap();
        let generation = draft.generation;
        draft
            .input(
                generation,
                draft.active,
                Some(&target(Location, &loc_id)),
                true,
            )
            .text = "  Retained missing é  ".into();
        let m = draft.submission(&scope, &index, &raw).unwrap().unwrap();
        let ack = call(m.method(), m.params().clone());
        m.validate_ack(&ack).unwrap();
        let current = call("session.get", json!({"sessionId":session_id}));
        assert!(m.matches_readback(current["revision"].as_u64().unwrap(), &current["session"]));
        assert_eq!(current["session"]["links"][0], raw["links"][0]);
        assert_eq!(
            current["session"]["links"][1]["label"],
            "  Retained missing é  "
        );
        assert!(call("presentation.live", json!({})).is_null());
        drop(input);
        assert!(p.wait().unwrap().success());
    }
}
