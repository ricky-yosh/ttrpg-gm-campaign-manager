//! GM-only item catalog draft. Existing definitions are immutable here; new
//! definitions and edited typed values are one proposed item.update command.
//! No inventory award, archive/delete, image mutation or RPC occurs here.

use rune::{El, InputBudget, TextEdit, TextStyle, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_CHARS: usize = 16_384;
const MAX_FIELDS: usize = 256;
const MAX_OPTIONS: usize = 128;
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum FieldKind {
    Text,
    Number,
    Checkbox,
    Choice,
}
impl FieldKind {
    const ALL: [Self; 4] = [Self::Text, Self::Number, Self::Checkbox, Self::Choice];
    fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Number => "Number",
            Self::Checkbox => "Checkbox",
            Self::Choice => "Choice",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Choice {
    pub(crate) id: String,
    pub(crate) label: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Definition {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) kind: FieldKind,
    pub(crate) options: Vec<Choice>,
}
impl Definition {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty() || self.label.trim().is_empty() {
            return Err("Field ID and label must not be empty.".into());
        }
        if self.kind != FieldKind::Choice {
            if !self.options.is_empty() {
                return Err("Only choice fields can have options.".into());
            }
            return Ok(());
        }
        let mut ids = HashSet::new();
        let mut labels = HashSet::new();
        if self.options.is_empty()
            || self.options.iter().any(|o| {
                o.id.trim().is_empty()
                    || o.label.trim().is_empty()
                    || !ids.insert(&o.id)
                    || !labels.insert(o.label.trim().to_lowercase())
            })
        {
            return Err("Choices require unique IDs and distinct, nonempty labels.".into());
        }
        Ok(())
    }
}
struct FieldText {
    original: String,
    edit: TextEdit,
    editable: bool,
}
impl FieldText {
    fn new(original: String) -> Self {
        let editable = original.chars().count() <= MAX_CHARS;
        let edit = TextEdit::new(if editable { original.as_str() } else { "" })
            .with_input_budget(InputBudget::chars(MAX_CHARS));
        Self {
            original,
            edit,
            editable,
        }
    }
    fn dirty(&self) -> bool {
        self.editable && (self.original != self.edit.text || self.edit.is_composing())
    }
    fn changed(&self) -> Result<Option<&str>, String> {
        if self.edit.is_composing() {
            return Err("Finish item text composition before applying.".into());
        }
        if !self.dirty() {
            return Ok(None);
        }
        if self.edit.text.chars().count() > MAX_CHARS {
            return Err("Item text exceeds the editing limit.".into());
        }
        Ok(Some(&self.edit.text))
    }
}

/// Keep absent and explicit null exactly as accepted unless the user changes
/// the value; false/zero/empty text are set values, never treated as unset.
struct Property {
    slot: usize,
    definition: Definition,
    staged: bool,
    original: Option<Value>,
    set: bool,
    text: FieldText,
    checkbox: bool,
    choice: Option<String>,
}
impl Property {
    fn new(
        slot: usize,
        definition: Definition,
        original: Option<Value>,
        staged: bool,
    ) -> Result<Self, String> {
        let set = original.as_ref().is_some_and(|v| !v.is_null());
        let mut text = String::new();
        let mut checkbox = false;
        let mut choice = None;
        if let Some(value) = original.as_ref().filter(|v| !v.is_null()) {
            match definition.kind {
                FieldKind::Text => {
                    text = value
                        .as_str()
                        .ok_or("Invalid accepted text property.")?
                        .to_owned()
                }
                FieldKind::Number => {
                    if !value.as_f64().is_some_and(f64::is_finite) {
                        return Err("Invalid accepted number property.".into());
                    }
                    text = value.to_string();
                }
                FieldKind::Checkbox => {
                    checkbox = value
                        .as_bool()
                        .ok_or("Invalid accepted checkbox property.")?
                }
                FieldKind::Choice => {
                    let id = value.as_str().ok_or("Invalid accepted choice property.")?;
                    if !definition.options.iter().any(|o| o.id == id) {
                        return Err("Accepted choice is unavailable.".into());
                    }
                    choice = Some(id.into());
                }
            }
        }
        Ok(Self {
            slot,
            definition,
            staged,
            original,
            set,
            text: FieldText::new(text),
            checkbox,
            choice,
        })
    }
    fn dirty(&self) -> bool {
        if self.text.edit.is_composing() {
            return true;
        }
        if self.set != self.original.as_ref().is_some_and(|v| !v.is_null()) {
            return true;
        }
        if !self.set {
            return false;
        }
        match self.definition.kind {
            FieldKind::Text | FieldKind::Number => self.text.dirty(),
            FieldKind::Checkbox => {
                self.original.as_ref().and_then(Value::as_bool) != Some(self.checkbox)
            }
            FieldKind::Choice => {
                self.original.as_ref().and_then(Value::as_str) != self.choice.as_deref()
            }
        }
    }
    // Retain a dormant raw local buffer in private recovery review whenever
    // another semantic edit has made the owner draft dirty. This does not
    // change Property::dirty, candidate values, or the unset semantics.
    fn dormant_dirty(&self) -> bool {
        !self.set
            && (self.text.edit.is_composing()
                || match self.definition.kind {
                    FieldKind::Text | FieldKind::Number => self.text.dirty(),
                    FieldKind::Checkbox => {
                        self.checkbox
                            != self
                                .original
                                .as_ref()
                                .and_then(Value::as_bool)
                                .unwrap_or(false)
                    }
                    FieldKind::Choice => {
                        self.choice.as_deref() != self.original.as_ref().and_then(Value::as_str)
                    }
                })
    }
    fn value(&self) -> Result<Option<Value>, String> {
        if !self.dirty() {
            return Ok(self.original.clone());
        }
        if !self.set {
            return Ok(None);
        }
        let value = match self.definition.kind {
            FieldKind::Text => {
                if self.text.editable {
                    self.text.changed()?;
                    json!(self.text.edit.text)
                } else {
                    return Ok(self.original.clone());
                }
            }
            FieldKind::Number => {
                // JSON parsing rejects non-finite numbers/strings. Preserve
                // integer precision within serde_json's signed/unsigned
                // integer limits; reject an overflowing integer literal
                // rather than silently rounding it to a float.
                let literal = self.text.edit.text.trim();
                let number: Value = serde_json::from_str(literal)
                    .map_err(|_| format!("{} must be a finite number.", self.definition.label))?;
                if !literal.contains(['.', 'e', 'E'])
                    && number.as_i64().is_none()
                    && number.as_u64().is_none()
                {
                    return Err(format!(
                        "{} integer exceeds the supported range.",
                        self.definition.label
                    ));
                }
                if !number.as_f64().is_some_and(f64::is_finite) {
                    return Err(format!(
                        "{} must be a finite number.",
                        self.definition.label
                    ));
                }
                number
            }
            FieldKind::Checkbox => json!(self.checkbox),
            FieldKind::Choice => {
                let id = self
                    .choice
                    .as_ref()
                    .filter(|id| self.definition.options.iter().any(|o| &o.id == *id))
                    .ok_or_else(|| format!("Choose an option for {}.", self.definition.label))?;
                json!(id)
            }
        };
        Ok(Some(value))
    }
    fn set_value(&mut self, enabled: bool) {
        if self.text.edit.is_composing() {
            return;
        }
        if self.definition.kind == FieldKind::Text && !self.text.editable {
            return;
        }
        if enabled && !self.set {
            match self.definition.kind {
                FieldKind::Number if self.text.edit.text.is_empty() => {
                    self.text.edit =
                        TextEdit::new("0").with_input_budget(InputBudget::chars(MAX_CHARS))
                }
                FieldKind::Choice if self.choice.is_none() => {
                    self.choice = self.definition.options.first().map(|o| o.id.clone())
                }
                _ => {}
            }
        }
        self.set = enabled;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Metadata {
    Name,
    Description,
    GmNotes,
}

mod recovery;
pub(crate) use recovery::ItemRecovery;
#[derive(Clone, Copy)]
enum BuilderField {
    Label,
    Options,
}

struct Builder {
    label: TextEdit,
    kind: FieldKind,
    options: TextEdit,
}
impl Default for Builder {
    fn default() -> Self {
        Self {
            label: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_CHARS)),
            kind: FieldKind::Text,
            options: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_CHARS)),
        }
    }
}
impl Builder {
    fn dirty(&self) -> bool {
        self.label.is_composing()
            || self.options.is_composing()
            || !self.label.text.is_empty()
            || !self.options.text.is_empty()
            || self.kind != FieldKind::Text
    }
}

struct Draft {
    epoch: u64,
    campaign_id: String,
    revision: u64,
    id: String,
    original: Value,
    accepted_fields: Value,
    name: FieldText,
    description: FieldText,
    gm_notes: FieldText,
    properties: Vec<Property>,
    builder: Builder,
    next_field_suffix: u64,
    next_slot: usize,
    error: Option<String>,
}
fn string(record: &Value, key: &str) -> Result<String, String> {
    record
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("Invalid accepted item {key}."))
}
impl Draft {
    fn new(
        campaign_id: String,
        revision: u64,
        original: Value,
        accepted_fields: Value,
    ) -> Result<Self, String> {
        let id = string(&original, "id")?;
        if campaign_id.trim().is_empty() || id.trim().is_empty() {
            return Err("Expected accepted campaign and item identity.".into());
        }
        let name = FieldText::new(string(&original, "name")?);
        let description = FieldText::new(string(&original, "description")?);
        let gm_notes = FieldText::new(string(&original, "gmNotes")?);
        if original.get("image").is_none() {
            return Err("Accepted item has no image field.".into());
        }
        let values = original
            .get("values")
            .and_then(Value::as_object)
            .ok_or("Invalid accepted item values.")?;
        let definitions: Vec<Definition> = serde_json::from_value(accepted_fields.clone())
            .map_err(|_| "Unsupported accepted item field definitions.")?;
        let mut ids = HashSet::new();
        let mut properties = Vec::with_capacity(definitions.len());
        for (slot, definition) in definitions.into_iter().enumerate() {
            definition.validate()?;
            if !ids.insert(definition.id.clone()) {
                return Err("Duplicate accepted item field identity.".into());
            }
            let original = values.get(&definition.id).cloned();
            properties.push(Property::new(slot, definition, original, false)?);
        }
        if values.keys().any(|id| !ids.contains(id)) {
            return Err("Accepted item contains an unavailable field definition.".into());
        }
        let next_slot = properties.len();
        Ok(Self {
            epoch: NEXT_EPOCH.fetch_add(1, Ordering::Relaxed),
            campaign_id,
            revision,
            id,
            original,
            accepted_fields,
            name,
            description,
            gm_notes,
            properties,
            builder: Builder::default(),
            next_field_suffix: 1,
            next_slot,
            error: None,
        })
    }
    fn dirty(&self) -> bool {
        self.name.dirty()
            || self.description.dirty()
            || self.gm_notes.dirty()
            || self.builder.dirty()
            || self.properties.iter().any(|p| p.staged || p.dirty())
    }
    fn has_composition(&self) -> bool {
        self.name.edit.is_composing()
            || self.description.edit.is_composing()
            || self.gm_notes.edit.is_composing()
            || self.builder.label.is_composing()
            || self.builder.options.is_composing()
            || self.properties.iter().any(|p| p.text.edit.is_composing())
    }
    fn candidate(&self) -> Result<ItemSubmission, String> {
        if self.has_composition() {
            return Err("Finish item text composition before applying.".into());
        }
        if self.builder.dirty() {
            return Err("Stage or clear the unfinished field definition first.".into());
        }
        let mut item = self.original.clone();
        if let Some(name) = self.name.changed()? {
            if name.trim().is_empty() {
                return Err("Item name must not be empty.".into());
            }
            item["name"] = json!(name.trim());
        }
        if let Some(description) = self.description.changed()? {
            item["description"] = json!(description);
        }
        if let Some(notes) = self.gm_notes.changed()? {
            item["gmNotes"] = json!(notes);
        }
        let values = item["values"].as_object_mut().expect("accepted values");
        let mut new_fields = Vec::new();
        for p in &self.properties {
            if p.dirty() {
                match p.value()? {
                    Some(value) => {
                        values.insert(p.definition.id.clone(), value);
                    }
                    None => {
                        values.remove(&p.definition.id);
                    }
                }
            }
            if p.staged {
                new_fields.push(p.definition.clone());
            }
        }
        let mut normalized = item.clone();
        normalized["name"] = json!(normalized["name"].as_str().expect("accepted name").trim());
        let ack_revision = if normalized != self.original || !new_fields.is_empty() {
            self.revision
                .checked_add(1)
                .ok_or("Item revision exhausted.")?
        } else {
            self.revision
        };
        Ok(ItemSubmission {
            ack_revision,
            epoch: self.epoch,
            campaign_id: self.campaign_id.clone(),
            expected_revision: self.revision,
            item,
            new_fields,
            original: self.original.clone(),
            accepted_fields: self.accepted_fields.clone(),
            scope: None,
        })
    }
    fn stage(&mut self) -> Result<(), String> {
        if self.has_composition() {
            return Err("Finish item text composition before staging a definition.".into());
        }
        if self.properties.len() >= MAX_FIELDS {
            return Err("Field display limit reached; existing definitions are retained.".into());
        }
        let label = self.builder.label.text.trim();
        if label.is_empty() || label.chars().count() > MAX_CHARS {
            return Err("New field label must not be empty or exceed the editing limit.".into());
        }
        let mut options = Vec::new();
        if self.builder.kind == FieldKind::Choice {
            if self.builder.options.text.chars().count() > MAX_CHARS {
                return Err("Choice labels exceed the editing limit.".into());
            }
            for (index, line) in self.builder.options.text.lines().enumerate() {
                let label = line.trim();
                if label.is_empty() || index >= MAX_OPTIONS {
                    return Err("Enter 1–128 nonempty choice labels, one per line.".into());
                }
                options.push(Choice {
                    id: format!("option-{}", index + 1),
                    label: label.into(),
                });
            }
        } else if !self.builder.options.text.is_empty() {
            return Err("Clear choice options before staging another field kind.".into());
        }
        let id = loop {
            let suffix = self.next_field_suffix;
            self.next_field_suffix = suffix
                .checked_add(1)
                .ok_or("No additional field IDs are available.")?;
            let candidate = format!("native-field-{suffix}");
            if !self.properties.iter().any(|p| p.definition.id == candidate) {
                break candidate;
            }
        };
        let definition = Definition {
            id,
            label: label.into(),
            kind: self.builder.kind,
            options,
        };
        definition.validate()?;
        let slot = self.next_slot;
        self.next_slot = slot
            .checked_add(1)
            .ok_or("No additional field slots available.")?;
        self.properties
            .push(Property::new(slot, definition, None, true)?);
        self.builder = Builder::default();
        self.error = None;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PageScope {
    pub host_generation: u64,
    pub mode_generation: u64,
    pub path: Option<PathBuf>,
    pub campaign_id: String,
    pub revision: u64,
    pub id: String,
    pub mount: (u32, u32, u32),
    pub editor_epoch: u64,
}
#[derive(Debug, Clone)]
pub(crate) struct ItemSubmission {
    ack_revision: u64,
    epoch: u64,
    campaign_id: String,
    expected_revision: u64,
    item: Value,
    new_fields: Vec<Definition>,
    pub(crate) original: Value,
    pub(crate) accepted_fields: Value,
    pub(crate) scope: Option<PageScope>,
}
impl ItemSubmission {
    pub(crate) fn campaign_id(&self) -> &str {
        &self.campaign_id
    }
    pub(crate) fn expected_revision(&self) -> u64 {
        self.expected_revision
    }
    pub(crate) fn item(&self) -> &Value {
        &self.item
    }
    pub(crate) fn expected_fields(&self) -> Option<Value> {
        let mut expected = self.accepted_fields.clone();
        expected.as_array_mut()?.extend(
            self.new_fields
                .iter()
                .map(|f| serde_json::to_value(f).expect("typed field")),
        );
        Some(expected)
    }
    pub(crate) fn matches_receipt(
        &self,
        revision: u64,
        item: &Value,
        fields: Option<&Value>,
    ) -> bool {
        let mut expected = self.item.clone();
        expected["name"] = json!(expected["name"].as_str().expect("accepted name").trim());
        expected == *item && self.matches_fields(revision, fields)
    }
    pub(crate) fn matches_fields(&self, revision: u64, fields: Option<&Value>) -> bool {
        if revision != self.ack_revision {
            return false;
        }
        let mut expected = self.accepted_fields.clone();
        let Some(array) = expected.as_array_mut() else {
            return false;
        };
        array.extend(
            self.new_fields
                .iter()
                .map(|f| serde_json::to_value(f).expect("typed field")),
        );
        fields == Some(&expected)
    }
    pub(crate) fn params(&self) -> Value {
        json!({"item":self.item,"newFields":self.new_fields,"expectedRevision":self.expected_revision})
    }
}

pub(crate) struct ItemEditor {
    draft: Option<Draft>,
    stale_input: TextEdit,
}
impl Default for ItemEditor {
    fn default() -> Self {
        Self {
            draft: None,
            stale_input: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_CHARS)),
        }
    }
}
impl ItemEditor {
    pub(crate) fn open(
        &mut self,
        campaign_id: String,
        revision: u64,
        item: Value,
        item_fields: Value,
    ) -> Result<(), String> {
        if self.is_dirty() {
            return Err("Apply or discard the current item draft before navigating.".into());
        }
        self.draft = Some(Draft::new(campaign_id, revision, item, item_fields)?);
        Ok(())
    }
    pub(crate) fn clear(&mut self) -> Result<(), String> {
        if self.is_dirty() {
            return Err("Apply or discard the current item draft before navigating.".into());
        }
        self.draft = None;
        Ok(())
    }
    pub(crate) fn identity(&self) -> Option<(&str, &str)> {
        self.draft
            .as_ref()
            .map(|d| (d.campaign_id.as_str(), d.id.as_str()))
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.draft.as_ref().is_some_and(Draft::dirty) || self.detached_dirty()
    }
    pub(crate) fn epoch(&self) -> Option<u64> {
        self.draft.as_ref().map(|d| d.epoch)
    }
    pub(crate) fn rotate_epoch(&mut self) {
        if let Some(d) = self.draft.as_mut() {
            d.epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
        }
    }
    pub(crate) fn detached_dirty(&self) -> bool {
        !self.stale_input.text.is_empty() || self.stale_input.is_composing()
    }
    pub(crate) fn retained_fields(&self) -> Vec<(String, String, Option<String>)> {
        let mut rows = Vec::new();
        let push = |rows: &mut Vec<_>, label: String, field: &TextEdit| {
            rows.push((
                label,
                field.text.clone(),
                field.preedit().map(|(s, _)| s.to_owned()),
            ))
        };
        if let Some(d) = self.draft.as_ref().filter(|d| d.dirty()) {
            for (label, field) in [
                ("Item name", &d.name),
                ("Description", &d.description),
                ("Private GM notes", &d.gm_notes),
            ] {
                if field.dirty() {
                    push(&mut rows, label.into(), &field.edit)
                }
            }
            if d.builder.dirty() {
                push(&mut rows, "New field label".into(), &d.builder.label);
                push(&mut rows, "New field choices".into(), &d.builder.options);
                rows.push(("New field kind".into(), d.builder.kind.label().into(), None));
            }
            for p in &d.properties {
                if p.dirty() || p.staged || p.dormant_dirty() {
                    let label = format!("{} ({})", p.definition.label, p.definition.id);
                    if p.staged {
                        rows.push((
                            format!("Staged definition · {label}"),
                            serde_json::to_string(&p.definition).unwrap_or_default(),
                            None,
                        ));
                    }
                    if !p.set {
                        rows.push((label.clone(), "Unset".into(), None));
                        let retained = format!("{label} (retained while unset)");
                        match p.definition.kind {
                            FieldKind::Text | FieldKind::Number if p.text.editable => {
                                push(&mut rows, retained, &p.text.edit)
                            }
                            FieldKind::Text | FieldKind::Number => {}
                            FieldKind::Checkbox => {
                                rows.push((retained, p.checkbox.to_string(), None))
                            }
                            FieldKind::Choice => {
                                rows.push((retained, p.choice.clone().unwrap_or_default(), None))
                            }
                        }
                    } else {
                        match p.definition.kind {
                            FieldKind::Text | FieldKind::Number => {
                                push(&mut rows, label, &p.text.edit)
                            }
                            FieldKind::Checkbox => rows.push((label, p.checkbox.to_string(), None)),
                            FieldKind::Choice => {
                                rows.push((label, p.choice.clone().unwrap_or_default(), None))
                            }
                        }
                    }
                }
            }
        }
        if self.detached_dirty() {
            push(&mut rows, "Detached item input".into(), &self.stale_input)
        }
        rows
    }
    pub(crate) fn candidate(
        &self,
        campaign_id: &str,
        revision: u64,
    ) -> Result<ItemSubmission, String> {
        let d = self.draft.as_ref().ok_or("No focused item.")?;
        if self.detached_dirty() {
            return Err("Review detached item input before applying.".into());
        }
        if d.campaign_id != campaign_id || d.revision != revision {
            return Err(
                "Item revision or campaign no longer matches; reconcile before applying.".into(),
            );
        }
        d.candidate()
    }
    /// Host authoritative acknowledgement/revision must be handled even when
    /// a newer local draft makes this response unavailable for adoption.
    pub(crate) fn accept(
        &mut self,
        submission: &ItemSubmission,
        campaign_id: &str,
        revision: u64,
        item: Value,
        item_fields: Value,
    ) -> Result<(), String> {
        let d = self.draft.as_ref().ok_or("No focused item.")?;
        let current = d.candidate()?;
        if self.detached_dirty()
            || d.original != submission.original
            || d.accepted_fields != submission.accepted_fields
            || d.epoch != submission.epoch
            || d.campaign_id != submission.campaign_id
            || d.campaign_id != campaign_id
            || d.revision != submission.expected_revision
            || revision != submission.ack_revision
            || item.get("id").and_then(Value::as_str) != Some(&d.id)
            || current.params() != submission.params()
        {
            return Err("Item response does not match the current draft.".into());
        }
        let mut expected = d.accepted_fields.clone();
        expected
            .as_array_mut()
            .expect("accepted definitions")
            .extend(
                submission
                    .new_fields
                    .iter()
                    .map(|f| serde_json::to_value(f).expect("typed definition")),
            );
        let mut expected_item = submission.item.clone();
        expected_item["name"] = json!(
            expected_item["name"]
                .as_str()
                .expect("accepted name")
                .trim()
        );
        if item != expected_item {
            return Err("Item response does not match the submitted values.".into());
        }
        if item_fields != expected {
            return Err("Item field response does not match submitted compound edit.".into());
        }
        self.draft = Some(Draft::new(
            campaign_id.to_owned(),
            revision,
            item,
            item_fields,
        )?);
        Ok(())
    }
    pub(crate) fn rebase_clean(
        &mut self,
        campaign_id: &str,
        revision: u64,
        item: Value,
        item_fields: Value,
    ) -> Result<(), String> {
        let d = self.draft.as_ref().ok_or("No focused item.")?;
        if self.is_dirty()
            || d.campaign_id != campaign_id
            || revision < d.revision
            || item.get("id").and_then(Value::as_str) != Some(&d.id)
        {
            return Err("Item changed since draft opened; apply or discard it explicitly.".into());
        }
        self.draft = Some(Draft::new(
            campaign_id.to_owned(),
            revision,
            item,
            item_fields,
        )?);
        Ok(())
    }
    pub(crate) fn discard(&mut self) {
        self.stale_input = TextEdit::new("").with_input_budget(InputBudget::chars(MAX_CHARS));
        if let Some(d) = &self.draft {
            self.draft = Some(
                Draft::new(
                    d.campaign_id.clone(),
                    d.revision,
                    d.original.clone(),
                    d.accepted_fields.clone(),
                )
                .expect("accepted item"),
            );
        }
    }
    fn matches(&self, epoch: u64) -> bool {
        self.draft.as_ref().is_some_and(|d| d.epoch == epoch)
    }
    fn metadata(&mut self, epoch: u64, field: Metadata) -> &mut TextEdit {
        if let Some(d) = &mut self.draft
            && d.epoch == epoch
        {
            let field = match field {
                Metadata::Name => &mut d.name,
                Metadata::Description => &mut d.description,
                Metadata::GmNotes => &mut d.gm_notes,
            };
            if field.editable {
                return &mut field.edit;
            }
        }
        &mut self.stale_input
    }
    fn property(&mut self, epoch: u64, id: &str) -> Option<&mut Property> {
        self.draft
            .as_mut()
            .filter(|d| d.epoch == epoch)?
            .properties
            .iter_mut()
            .find(|p| p.definition.id == id)
    }
    fn property_input(&mut self, epoch: u64, id: &str) -> &mut TextEdit {
        if let Some(d) = &mut self.draft
            && d.epoch == epoch
            && let Some(p) = d
                .properties
                .iter_mut()
                .find(|p| p.definition.id == id && p.set && p.text.editable)
        {
            return &mut p.text.edit;
        }
        &mut self.stale_input
    }
    fn builder_input(&mut self, epoch: u64, field: BuilderField) -> &mut TextEdit {
        if let Some(d) = &mut self.draft
            && d.epoch == epoch
        {
            return match field {
                BuilderField::Label => &mut d.builder.label,
                BuilderField::Options => &mut d.builder.options,
            };
        }
        &mut self.stale_input
    }
    fn stage(&mut self, epoch: u64) {
        if let Some(d) = &mut self.draft
            && d.epoch == epoch
            && let Err(error) = d.stage()
        {
            d.error = Some(error);
        }
    }
    fn remove_staged(&mut self, epoch: u64, id: &str) {
        if let Some(d) = &mut self.draft
            && d.epoch == epoch
        {
            d.properties.retain(|p| !p.staged || p.definition.id != id);
        }
    }
}

fn tint(code: &str) -> rune::Color {
    hex(code).expect("static item tint")
}
fn heading(message: impl Into<String>) -> El {
    text(message)
        .font(TextStyle::new(18., 600.))
        .color(tint("#eee7da"))
        .wrap()
}
fn muted(message: impl Into<String>) -> El {
    text(message)
        .font(TextStyle::new(12., 400.))
        .color(tint("#a3b2b9"))
        .wrap()
}
fn button<S: 'static>(
    kit: &Kit,
    key: String,
    label: &str,
    active: bool,
    enabled: bool,
    action: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(label)
        .variant(if active {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .disabled(!enabled)
        .on_press(action)
        .build(kit)
        .key(key)
}
fn input<S: 'static>(
    key: String,
    label: &str,
    edit: &TextEdit,
    single: bool,
    access: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    let field = text_input(edit, TextStyle::new(14., 400.))
        .key(key)
        .label(label)
        .w_full()
        .min_w(0.)
        .min_h(30.)
        .padding(6.)
        .radius(4.)
        .fill(tint("#263239"))
        .border(1., tint("#52686e"))
        .color(tint("#eee7da"))
        .max_len(MAX_CHARS);
    if single {
        field.single_line().on_edit(access)
    } else {
        field.return_inserts_newline(true).on_edit(access)
    }
}
fn text_field<S: 'static>(
    key: String,
    label: &str,
    field: &FieldText,
    single: bool,
    access: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    col()
        .w_full()
        .min_w(0.)
        .gap(3.)
        .child(muted(label))
        .child(if field.editable {
            input(key, label, &field.edit, single, access)
        } else {
            muted("Existing text retained unchanged (editing limit).")
        })
}
fn read_text(s: &str) -> String {
    let mut end = s.len().min(MAX_CHARS * 4);
    while !s.is_char_boundary(end) {
        end -= 1
    }
    if end < s.len() {
        format!("{}… (accepted text retained)", &s[..end])
    } else {
        s.to_owned()
    }
}
/// Accepted read mode deliberately uses only the original fields, never the
/// candidate or staged field definitions. Explicitly set zero, false and
/// empty text survive; absent/null are separately labeled as unset.
pub(crate) struct ReadAdmission {
    pub edit_entry: bool,
    pub history: bool,
}

pub(crate) fn item_read_view<S: 'static>(
    editor: &ItemEditor,
    kit: &Kit,
    prefix: &str,
    admission: ReadAdmission,
    edit: impl Fn(&mut S) + 'static,
    undo: impl Fn(&mut S) + 'static,
    redo: impl Fn(&mut S) + 'static,
) -> El {
    let Some(d) = &editor.draft else {
        return muted("Open a catalog item.");
    };
    let mut pane = col()
        .key(format!("{prefix}-read"))
        .w_full()
        .min_w(0.)
        .padding(10.)
        .gap(9.)
        .child(heading(read_text(&d.name.original)))
        .child(muted(
            "Read-only GM catalog item. Catalog records never award inventory items.",
        ))
        .child(
            row()
                .gap(6.)
                .flex_wrap()
                .child(button(
                    kit,
                    format!("{prefix}-edit"),
                    "Edit item",
                    true,
                    admission.edit_entry,
                    edit,
                ))
                .child(button(
                    kit,
                    format!("{prefix}-undo"),
                    "Undo campaign edit",
                    false,
                    admission.history,
                    undo,
                ))
                .child(button(
                    kit,
                    format!("{prefix}-redo"),
                    "Redo campaign edit",
                    false,
                    admission.history,
                    redo,
                )),
        );
    for (key, label, field) in [
        ("description", "Description", &d.description),
        ("gm-notes", "Private GM notes", &d.gm_notes),
    ] {
        if !field.original.is_empty() {
            pane = pane.child(heading(label)).child(
                text(read_text(&field.original))
                    .key(format!("{prefix}-read-{key}"))
                    .wrap()
                    .selectable(true),
            );
        }
    }
    let mut fields = col().w_full().min_w(0.).gap(5.);
    let mut count = 0;
    for p in d.properties.iter().filter(|p| !p.staged).take(MAX_FIELDS) {
        let value = match &p.original {
            None | Some(Value::Null) => "Unset".into(),
            Some(v) => match p.definition.kind {
                FieldKind::Checkbox => {
                    if v.as_bool() == Some(true) {
                        "Yes".into()
                    } else {
                        "No".into()
                    }
                }
                FieldKind::Choice => p
                    .definition
                    .options
                    .iter()
                    .find(|o| v.as_str() == Some(&o.id))
                    .map_or_else(|| "Unavailable choice".into(), |o| read_text(&o.label)),
                FieldKind::Text => v
                    .as_str()
                    .map(|s| {
                        if s.is_empty() {
                            "Set (empty text)".into()
                        } else {
                            read_text(s)
                        }
                    })
                    .unwrap_or_default(),
                FieldKind::Number => v.to_string(),
            },
        };
        fields = fields.child(
            col()
                .key(format!("{prefix}-read-field-{}", p.slot))
                .w_full()
                .min_w(0.)
                .gap(2.)
                .child(muted(format!(
                    "{} · {}",
                    read_text(&p.definition.label),
                    p.definition.kind.label()
                )))
                .child(
                    text(value)
                        .key(format!("{prefix}-read-field-{}-value", p.slot))
                        .selectable(true)
                        .wrap(),
                ),
        );
        count += 1;
    }
    if count > 0 {
        pane = pane.child(heading("Custom fields")).child(fields);
    }
    if d.properties.iter().filter(|p| !p.staged).count() > MAX_FIELDS {
        pane = pane.child(muted(
            "Additional accepted fields retained unchanged (display limit).",
        ));
    }
    pane
}

pub(crate) fn item_view<S: 'static>(
    editor: &ItemEditor,
    kit: &Kit,
    prefix: &str,
    lens: fn(&mut S) -> &mut ItemEditor,
    apply: impl Fn(&mut S) + 'static,
    discard: impl Fn(&mut S) + 'static,
    commit_allowed: bool,
) -> El {
    let Some(d) = &editor.draft else {
        return muted("Select a catalog item.");
    };
    let epoch = d.epoch;
    let mut pane = col()
        .w_full()
        .min_w(0.)
        .gap(9.)
        .padding(10.)
        .child(heading("GM item catalog"))
        .child(muted(if d.dirty() {
            "Unsaved item draft"
        } else {
            "Accepted working item"
        }))
        .child(
            row()
                .gap(6.)
                .child(button(
                    kit,
                    format!("{prefix}-apply"),
                    "Apply changes",
                    true,
                    commit_allowed && !d.builder.dirty() && !d.has_composition(),
                    move |s: &mut S| {
                        if lens(s).matches(epoch) {
                            apply(s);
                        }
                    },
                ))
                .child(button(
                    kit,
                    format!("{prefix}-discard"),
                    "Cancel",
                    false,
                    commit_allowed,
                    move |s: &mut S| {
                        if lens(s).matches(epoch) {
                            discard(s);
                        }
                    },
                )),
        )
        .child(text_field(
            format!("{prefix}-name"),
            "Item name",
            &d.name,
            true,
            move |s: &mut S| lens(s).metadata(epoch, Metadata::Name),
        ))
        .child(text_field(
            format!("{prefix}-description"),
            "Description",
            &d.description,
            false,
            move |s: &mut S| lens(s).metadata(epoch, Metadata::Description),
        ))
        .child(text_field(
            format!("{prefix}-gm-notes"),
            "Private GM notes",
            &d.gm_notes,
            false,
            move |s: &mut S| lens(s).metadata(epoch, Metadata::GmNotes),
        ))
        .child(muted(
            "Image retained unchanged. This catalog never awards inventory items.",
        ))
        .child(heading("Custom fields"));
    for p in d.properties.iter().take(MAX_FIELDS) {
        let key = format!("{prefix}-field-{}", p.slot);
        let id = p.definition.id.clone();
        let unset = id.clone();
        let set = id.clone();
        let mut card = col()
            .key(format!("{key}-card"))
            .w_full()
            .min_w(0.)
            .gap(4.)
            .padding(7.)
            .radius(4.)
            .border(1., tint("#52686e"))
            .child(muted(format!(
                "{} · {}{}",
                p.definition.label,
                p.definition.kind.label(),
                if p.staged { " · new definition" } else { "" }
            )))
            .child(
                row()
                    .gap(4.)
                    .child(button(
                        kit,
                        format!("{key}-unset"),
                        "Unset",
                        !p.set,
                        p.text.editable,
                        move |s: &mut S| {
                            if let Some(p) = lens(s).property(epoch, &unset) {
                                p.set_value(false);
                            }
                        },
                    ))
                    .child(button(
                        kit,
                        format!("{key}-set"),
                        "Set",
                        p.set,
                        p.text.editable,
                        move |s: &mut S| {
                            if let Some(p) = lens(s).property(epoch, &set) {
                                p.set_value(true);
                            }
                        },
                    )),
            );
        if p.set {
            match p.definition.kind {
                FieldKind::Text | FieldKind::Number => {
                    let id = id.clone();
                    card = card.child(text_field(
                        format!("{key}-value"),
                        "Value",
                        &p.text,
                        p.definition.kind == FieldKind::Number,
                        move |s: &mut S| lens(s).property_input(epoch, &id),
                    ));
                }
                FieldKind::Checkbox => {
                    let mut controls = row().gap(4.);
                    for value in [false, true] {
                        let id = id.clone();
                        controls = controls.child(button(
                            kit,
                            format!("{key}-{value}"),
                            if value { "True" } else { "False" },
                            p.checkbox == value,
                            true,
                            move |s: &mut S| {
                                if let Some(p) = lens(s).property(epoch, &id) {
                                    p.checkbox = value;
                                }
                            },
                        ));
                    }
                    card = card.child(controls);
                }
                FieldKind::Choice => {
                    let mut choices = col().gap(3.);
                    for (i, option) in p.definition.options.iter().enumerate().take(MAX_OPTIONS) {
                        let id = id.clone();
                        let choice = option.id.clone();
                        choices = choices.child(button(
                            kit,
                            format!("{key}-choice-{i}"),
                            &option.label,
                            p.choice.as_ref() == Some(&option.id),
                            true,
                            move |s: &mut S| {
                                if let Some(p) = lens(s).property(epoch, &id) {
                                    p.choice = Some(choice.clone());
                                }
                            },
                        ));
                    }
                    if p.definition.options.len() > MAX_OPTIONS {
                        choices = choices.child(muted(
                            "Additional accepted options retained (display limit).",
                        ));
                    }
                    card = card.child(choices);
                }
            }
        }
        if p.staged {
            let id = id.clone();
            card = card.child(button(
                kit,
                format!("{key}-remove"),
                "Remove staged definition",
                false,
                true,
                move |s: &mut S| lens(s).remove_staged(epoch, &id),
            ));
        }
        pane = pane.child(card);
    }
    if d.properties.len() > MAX_FIELDS {
        pane = pane.child(muted(
            "Additional accepted fields retained unchanged (display limit).",
        ));
    }
    let mut builder = col()
        .key(format!("{prefix}-builder"))
        .w_full()
        .min_w(0.)
        .gap(4.)
        .padding(7.)
        .radius(4.)
        .border(1., tint("#52686e"))
        .child(heading("Stage new field"))
        .child(muted("Label"))
        .child(input(
            format!("{prefix}-new-label"),
            "New field label",
            &d.builder.label,
            true,
            move |s: &mut S| lens(s).builder_input(epoch, BuilderField::Label),
        ));
    let mut kinds = row().gap(3.);
    for kind in FieldKind::ALL {
        kinds = kinds.child(button(
            kit,
            format!("{prefix}-new-kind-{}", kind.label().to_lowercase()),
            kind.label(),
            d.builder.kind == kind,
            true,
            move |s: &mut S| {
                if let Some(d) = &mut lens(s).draft
                    && d.epoch == epoch
                    && !d.has_composition()
                {
                    d.builder.kind = kind;
                }
            },
        ));
    }
    builder = builder.child(kinds);
    if d.builder.kind == FieldKind::Choice || !d.builder.options.text.is_empty() {
        builder = builder
            .child(
                muted("Choice options (ordered, one label per line)")
                    .key(format!("{prefix}-options-label")),
            )
            .child(input(
                format!("{prefix}-new-options"),
                "Choice labels",
                &d.builder.options,
                false,
                move |s: &mut S| lens(s).builder_input(epoch, BuilderField::Options),
            ));
    }
    builder = builder.child(
        row()
            .key(format!("{prefix}-builder-actions"))
            .gap(4.)
            .child(button(
                kit,
                format!("{prefix}-stage"),
                "Stage definition",
                true,
                d.properties.len() < MAX_FIELDS,
                move |s: &mut S| lens(s).stage(epoch),
            ))
            .child(button(
                kit,
                format!("{prefix}-clear-builder"),
                "Clear builder",
                false,
                d.builder.dirty(),
                move |s: &mut S| {
                    if let Some(d) = &mut lens(s).draft
                        && d.epoch == epoch
                    {
                        d.builder = Builder::default();
                        d.error = None;
                    }
                },
            )),
    );
    if let Some(error) = &d.error {
        builder = builder.child(muted(error));
    }
    pane.child(builder).child(muted("New definitions and values remain local until Apply; no existing field definitions are changed."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    fn item() -> Value {
        json!({"id":"item-1","name":"Lantern","description":"Useful","gmNotes":"Private note",
            "image":{"type":"img","url":"assets/kept.webp"},"values":{"native-field-1":"", "cost":0,"charged":false,"rarity":"rare","nullable":null},
            "future":{"opaque":[true,8,null]}})
    }
    fn fields() -> Value {
        json!([
            {"id":"native-field-1","label":"Inscription","kind":"text","options":[]},
            {"id":"cost","label":"Cost","kind":"number","options":[]},
            {"id":"charged","label":"Charged","kind":"checkbox","options":[]},
            {"id":"rarity","label":"Rarity","kind":"choice","options":[{"id":"common","label":"Common"},{"id":"rare","label":"Rare"}]},
            {"id":"nullable","label":"Optional note","kind":"text","options":[]},
            {"id":"missing","label":"Optional number","kind":"number","options":[]}
        ])
    }
    fn editor() -> ItemEditor {
        let mut e = ItemEditor::default();
        e.open("campaign".into(), 7, item(), fields()).unwrap();
        e
    }
    #[test]
    fn exact_ack_revision_distinguishes_normalized_noop_and_changed_candidate() {
        let mut e = editor();
        let epoch = e.draft.as_ref().unwrap().epoch;
        e.metadata(epoch, Metadata::Name).text = "  Lantern  ".into();
        let noop = e.candidate("campaign", 7).unwrap();
        assert!(noop.matches_fields(7, Some(&fields())));
        assert!(!noop.matches_fields(8, Some(&fields())));
        e.accept(&noop, "campaign", 7, item(), fields()).unwrap();
        let epoch = e.draft.as_ref().unwrap().epoch;
        e.metadata(epoch, Metadata::Name).text = "New lantern".into();
        let changed = e.candidate("campaign", 7).unwrap();
        assert!(!changed.matches_fields(7, Some(&fields())));
        assert!(changed.matches_fields(8, Some(&fields())));
    }
    #[test]
    fn untouched_missing_null_zero_false_and_empty_text_remain_distinct() {
        let mut e = editor();
        assert_eq!(e.candidate("campaign", 7).unwrap().item(), &item());
        let epoch = e.draft.as_ref().unwrap().epoch;
        e.property(epoch, "cost").unwrap().set_value(false);
        e.property(epoch, "charged").unwrap().checkbox = true;
        e.property(epoch, "missing").unwrap().set_value(true);
        let mut expected = item();
        expected["values"].as_object_mut().unwrap().remove("cost");
        expected["values"]["charged"] = json!(true);
        expected["values"]["missing"] = json!(0);
        let submitted = e.candidate("campaign", 7).unwrap();
        assert_eq!(submitted.item(), &expected);
        assert_eq!(submitted.params()["newFields"], json!([]));
        assert_eq!(submitted.campaign_id(), "campaign");
        assert_eq!(submitted.expected_revision(), 7);
        e.accept(&submitted, "campaign", 8, expected.clone(), fields())
            .unwrap();
        assert!(!e.is_dirty());
        e.property_input(epoch, "missing").text = "999".into();
        assert!(e.detached_dirty());
        assert!(e.candidate("campaign", 8).is_err());
        assert_eq!(e.retained_fields().last().unwrap().1, "999");
        e.discard();
        assert_eq!(e.candidate("campaign", 8).unwrap().item(), &expected);
    }

    #[test]
    fn stage_every_kind_and_use_stable_ordered_collision_checked_ids() {
        let mut e = editor();
        let epoch = e.draft.as_ref().unwrap().epoch;
        for kind in FieldKind::ALL {
            let d = e.draft.as_mut().unwrap();
            d.builder.kind = kind;
            d.builder.label.text = format!("New {}", kind.label());
            if kind == FieldKind::Choice {
                d.builder.options.text = "Second\nFirst".into();
            }
            d.stage().unwrap();
        }
        let d = e.draft.as_mut().unwrap();
        assert_eq!(
            d.properties
                .iter()
                .filter(|p| p.staged)
                .map(|p| p.definition.id.as_str())
                .collect::<Vec<_>>(),
            [
                "native-field-2",
                "native-field-3",
                "native-field-4",
                "native-field-5"
            ]
        );
        e.property(epoch, "native-field-2").unwrap().set_value(true);
        e.property_input(epoch, "native-field-2").text = "New text".into();
        e.property(epoch, "native-field-3").unwrap().set_value(true);
        e.property(epoch, "native-field-4").unwrap().set_value(true);
        let p = e.property(epoch, "native-field-5").unwrap();
        p.set_value(true);
        p.choice = Some("option-2".into());
        let candidate = e.candidate("campaign", 7).unwrap();
        let params = candidate.params();
        assert_eq!(
            params["newFields"][3]["options"],
            json!([{"id":"option-1","label":"Second"},{"id":"option-2","label":"First"}])
        );
        assert_eq!(params["item"]["values"]["native-field-2"], "New text");
        assert_eq!(params["item"]["values"]["native-field-3"], 0);
        assert_eq!(params["item"]["values"]["native-field-4"], false);
        assert_eq!(params["item"]["values"]["native-field-5"], "option-2");
        assert_eq!(params["item"]["image"], item()["image"]);
        assert_eq!(params["item"]["future"], item()["future"]);
        let mut accepted_fields = fields();
        accepted_fields
            .as_array_mut()
            .unwrap()
            .extend(params["newFields"].as_array().unwrap().clone());
        assert!(
            e.accept(
                &candidate,
                "campaign",
                8,
                candidate.item().clone(),
                fields()
            )
            .is_err()
        );
        assert!(
            e.accept(
                &candidate,
                "wrong",
                8,
                candidate.item().clone(),
                accepted_fields.clone()
            )
            .is_err()
        );
        assert!(e.is_dirty());
        e.accept(
            &candidate,
            "campaign",
            8,
            candidate.item().clone(),
            accepted_fields,
        )
        .unwrap();
        assert!(!e.is_dirty());
    }

    #[test]
    fn invalid_builder_number_and_stale_completion_preserve_draft() {
        let mut e = editor();
        let epoch = e.draft.as_ref().unwrap().epoch;
        let d = e.draft.as_mut().unwrap();
        d.builder.kind = FieldKind::Choice;
        d.builder.label.text = "Bad".into();
        d.builder.options.text = "Rare\nrare".into();
        assert!(d.stage().is_err());
        assert!(e.candidate("campaign", 7).is_err());
        e.draft.as_mut().unwrap().builder = Builder::default();
        e.property_input(epoch, "cost").text = "18446744073709551616".into();
        assert!(e.candidate("campaign", 7).is_err());
        e.property_input(epoch, "cost").text = "NaN".into();
        assert!(e.candidate("campaign", 7).is_err());
        e.property_input(epoch, "cost").text = "-2.5".into();
        let candidate = e.candidate("campaign", 7).unwrap();
        e.metadata(epoch, Metadata::Name).text = "Later local edit".into();
        assert!(
            e.accept(
                &candidate,
                "campaign",
                8,
                candidate.item().clone(),
                fields()
            )
            .is_err()
        );
        assert!(e.candidate("campaign", 8).is_err());
        assert!(e.clear().is_err());
        e.discard();
        assert_eq!(e.candidate("campaign", 7).unwrap().item(), &item());
    }

    struct Fixture {
        editor: ItemEditor,
    }
    fn view(s: &Fixture, _: &mut Cx<Fixture>) -> El {
        item_view(
            &s.editor,
            &Kit::neutral(true),
            "item",
            |s: &mut Fixture| &mut s.editor,
            |_| {},
            |s| s.editor.discard(),
            true,
        )
    }
    fn settle(rt: &mut Runtime<Fixture>) {
        for _ in 0..300 {
            if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                return;
            }
        }
        panic!("Rune item fixture never settled");
    }
    fn tap(rt: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = rt.find(key).expect("mounted item control");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }
    #[test]
    fn actual_rune_controls_edit_typed_values_and_stage_definition() {
        let mut rt = Runtime::new(
            Fixture { editor: editor() },
            view,
            (1100., 1600.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "item-field-2-true");
        tap(&mut rt, "item-field-3-choice-0");
        tap(&mut rt, "item-field-5-set");
        tap(&mut rt, "item-new-label");
        rt.paste("Quality");
        settle(&mut rt);
        tap(&mut rt, "item-new-kind-checkbox");
        tap(&mut rt, "item-stage");
        let candidate = rt.state.editor.candidate("campaign", 7).unwrap().params();
        assert_eq!(candidate["item"]["values"]["charged"], true);
        assert_eq!(candidate["item"]["values"]["rarity"], "common");
        assert_eq!(candidate["item"]["values"]["missing"], 0);
        assert_eq!(
            candidate["newFields"],
            json!([{"id":"native-field-2","kind":"checkbox","label":"Quality","options":[]}])
        );
        assert!(candidate["item"]["values"].get("native-field-2").is_none());
    }
}
