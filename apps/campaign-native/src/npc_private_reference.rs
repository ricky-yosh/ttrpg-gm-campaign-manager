//! Local, GM-only NPC narrative and manually entered fictional reference
//! values. This helper neither calls the host nor projects private content.
//! The owning NPC editor must combine these guarded patches with its existing
//! description/notes/art/link candidate and submit one revision-checked update.
//! No gameplay calculations, conversions, combat automation, or rules advice.

use rune::{El, InputBudget, TextEdit, TextStyle, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde_json::Value;
use std::{
    io::{self, Write},
    path::PathBuf,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_REFERENCE_BYTES: usize = 16 * 1024;
const MAX_STAT_BYTES: usize = 4096;
const MAX_CHANGED_BYTES: usize = 256 * 1024;
const MAX_DISPLAY_BYTES: usize = 256;
const MAX_TRAIT_ROWS: usize = 32;
const MAX_TRAIT_NAME_BYTES: usize = 1024;
const MAX_TRAIT_DESCRIPTION_BYTES: usize = 16 * 1024;
const MAX_OPAQUE_FIELDS: usize = 40;
const MAX_ACCEPTED_SECTION_BYTES: usize = 16 * 1024 * 1024;
const MAX_ACCEPTED_VALUES: usize = 128 * 1024;
const MAX_ACCEPTED_DEPTH: usize = 64;
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);
fn epoch() -> u64 {
    NEXT_EPOCH.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReferenceScope {
    pub host_generation: u64,
    pub package_path: Option<PathBuf>,
    pub npc_epoch: u64,
    pub mount: (
        crate::workspace::Id,
        crate::workspace::Id,
        crate::workspace::Id,
    ),
    pub campaign_id: String,
    pub revision: u64,
    pub npc_id: String,
}
impl ReferenceScope {
    pub(crate) fn new(
        host_generation: u64,
        package_path: Option<PathBuf>,
        npc_epoch: u64,
        mount: (
            crate::workspace::Id,
            crate::workspace::Id,
            crate::workspace::Id,
        ),
        campaign_id: impl Into<String>,
        revision: u64,
        npc_id: impl Into<String>,
    ) -> Result<Self, String> {
        let scope = Self {
            host_generation,
            package_path,
            npc_epoch,
            mount,
            campaign_id: campaign_id.into(),
            revision,
            npc_id: npc_id.into(),
        };
        if scope.campaign_id.is_empty() || scope.npc_id.is_empty() {
            return Err("Private reference requires an exact accepted NPC identity.".into());
        }
        Ok(scope)
    }
}

/// The tag on the NPC's own statblock selects the available editor. The
/// campaign default must not retag or reinterpret an existing statblock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FieldSetIdentity {
    pub id: String,
    pub version: u32,
}
impl FieldSetIdentity {
    fn from_statblock(statblock: &Value) -> Result<Self, String> {
        let id = statblock
            .get("fieldSetId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .ok_or("Statblock has no exact field-set ID.")?;
        if id.len() > MAX_STAT_BYTES {
            return Err(
                "Field-set ID exceeds local editor display budget; accepted tag is retained."
                    .into(),
            );
        }
        let id = id.to_owned();
        let version = statblock
            .get("fieldSetVersion")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or("Statblock has no valid field-set version.")?;
        Ok(Self { id, version })
    }
    pub(crate) fn supports_literal_editor(&self) -> bool {
        self.id == "dnd-5.5e" && self.version == 1
    }
    pub(crate) fn display_name(&self) -> String {
        if self.supports_literal_editor() {
            "D&D 5.5e · field set v1".into()
        } else {
            format!("{} · field set v{}", bounded(&self.id), self.version)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReferenceField {
    Background,
    Wants,
    Ideals,
    Bond,
    Flaw,
    Secrets,
    Reaction,
    Personality,
    Mannerisms,
    NotableActions,
    Voice,
    Allies,
    Enemies,
    Other,
}
impl ReferenceField {
    const ALL: [Self; 14] = [
        Self::Background,
        Self::Wants,
        Self::Ideals,
        Self::Bond,
        Self::Flaw,
        Self::Secrets,
        Self::Reaction,
        Self::Personality,
        Self::Mannerisms,
        Self::NotableActions,
        Self::Voice,
        Self::Allies,
        Self::Enemies,
        Self::Other,
    ];
    fn key(self) -> &'static str {
        match self {
            Self::Background => "background",
            Self::Wants => "wants",
            Self::Ideals => "ideals",
            Self::Bond => "bond",
            Self::Flaw => "flaw",
            Self::Secrets => "secrets",
            Self::Reaction => "reaction",
            Self::Personality => "personality",
            Self::Mannerisms => "mannerisms",
            Self::NotableActions => "notableActions",
            Self::Voice => "voice",
            Self::Allies => "allies",
            Self::Enemies => "enemies",
            Self::Other => "other",
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Background => "Background",
            Self::Wants => "Wants",
            Self::Ideals => "Ideals",
            Self::Bond => "Bond",
            Self::Flaw => "Flaw",
            Self::Secrets => "Secrets",
            Self::Reaction => "Reaction",
            Self::Personality => "Personality",
            Self::Mannerisms => "Mannerisms",
            Self::NotableActions => "Notable actions / story beats",
            Self::Voice => "Voice",
            Self::Allies => "Allies (free text)",
            Self::Enemies => "Enemies (free text)",
            Self::Other => "Other GM reference",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StatField {
    Name,
    SizeAndType,
    Alignment,
    ArmorClass,
    HitPoints,
    Speed,
    Strength,
    Dexterity,
    Constitution,
    Intelligence,
    Wisdom,
    Charisma,
    SavingThrows,
    Skills,
    DamageResistances,
    DamageImmunities,
    ConditionImmunities,
    Senses,
    Languages,
    Challenge,
}
impl StatField {
    // Fixed legacy paths only, with no interpretation or derived values.
    // Every other stored tagged value remains read-only and is preserved.
    const ALL: [Self; 20] = [
        Self::Name,
        Self::SizeAndType,
        Self::Alignment,
        Self::ArmorClass,
        Self::HitPoints,
        Self::Speed,
        Self::Strength,
        Self::Dexterity,
        Self::Constitution,
        Self::Intelligence,
        Self::Wisdom,
        Self::Charisma,
        Self::SavingThrows,
        Self::Skills,
        Self::DamageResistances,
        Self::DamageImmunities,
        Self::ConditionImmunities,
        Self::Senses,
        Self::Languages,
        Self::Challenge,
    ];
    fn path(self) -> &'static [&'static str] {
        match self {
            Self::Name => &["name"],
            Self::SizeAndType => &["sizeAndType"],
            Self::Alignment => &["alignment"],
            Self::ArmorClass => &["armorClass"],
            Self::HitPoints => &["hitPoints"],
            Self::Speed => &["speed"],
            Self::Strength => &["abilityScores", "strength"],
            Self::Dexterity => &["abilityScores", "dexterity"],
            Self::Constitution => &["abilityScores", "constitution"],
            Self::Intelligence => &["abilityScores", "intelligence"],
            Self::Wisdom => &["abilityScores", "wisdom"],
            Self::Charisma => &["abilityScores", "charisma"],
            Self::SavingThrows => &["savingThrows"],
            Self::DamageResistances => &["damageResistances"],
            Self::DamageImmunities => &["damageImmunities"],
            Self::ConditionImmunities => &["conditionImmunities"],
            Self::Challenge => &["challenge"],
            Self::Skills => &["skills"],
            Self::Senses => &["senses"],
            Self::Languages => &["languages"],
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Name => "Reference name",
            Self::SizeAndType => "Size and type",
            Self::Alignment => "Alignment",
            Self::ArmorClass => "Armor class",
            Self::HitPoints => "Hit points",
            Self::Speed => "Speed",
            Self::Strength => "Strength",
            Self::Dexterity => "Dexterity",
            Self::Constitution => "Constitution",
            Self::Intelligence => "Intelligence",
            Self::Wisdom => "Wisdom",
            Self::Charisma => "Charisma",
            Self::SavingThrows => "Saving throws",
            Self::DamageResistances => "Damage resistances",
            Self::DamageImmunities => "Damage immunities",
            Self::ConditionImmunities => "Condition immunities",
            Self::Challenge => "Challenge description",
            Self::Skills => "Skills (literal description)",
            Self::Senses => "Senses",
            Self::Languages => "Languages",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Narrative(ReferenceField),
    Stat(StatField),
}
impl Field {
    fn title(self) -> &'static str {
        match self {
            Self::Narrative(key) => key.title(),
            Self::Stat(key) => key.title(),
        }
    }
    fn limit(self) -> usize {
        match self {
            Self::Narrative(_) => MAX_REFERENCE_BYTES,
            Self::Stat(_) => MAX_STAT_BYTES,
        }
    }
    fn key(self) -> String {
        match self {
            Self::Narrative(key) => format!("gm-{}", key.key()),
            Self::Stat(key) => format!("stat-{}", key.path().join("-")),
        }
    }
    fn original<'a>(self, reference: &'a Value, data: &'a Value) -> Lookup<'a> {
        match self {
            Self::Narrative(key) => lookup(reference, &[key.key()]),
            Self::Stat(key) => lookup(data, key.path()),
        }
    }
}

enum Lookup<'a> {
    Absent,
    Present(&'a Value),
    UnsupportedParent,
}
/// Only fixed object paths. An absent object ancestor may be initialized if
/// the user explicitly edits a leaf; an opaque/null/array ancestor cannot be
/// overwritten or converted into an object.
fn lookup<'a>(mut root: &'a Value, path: &[&str]) -> Lookup<'a> {
    for key in path {
        let Some(map) = root.as_object() else {
            return Lookup::UnsupportedParent;
        };
        let Some(next) = map.get(*key) else {
            return Lookup::Absent;
        };
        root = next;
    }
    Lookup::Present(root)
}
fn patch_path(root: &mut Value, path: &[&str], value: Value) -> Result<(), String> {
    let (key, ancestors) = path.split_last().ok_or("Missing fixed field path.")?;
    let mut parent = root;
    for ancestor in ancestors {
        let object = parent
            .as_object_mut()
            .ok_or("Opaque field parent cannot be edited.")?;
        parent = object
            .entry((*ancestor).to_owned())
            .or_insert_with(|| Value::Object(Default::default()));
        if !parent.is_object() {
            return Err("Opaque field parent cannot be replaced.".into());
        }
    }
    parent
        .as_object_mut()
        .ok_or("Opaque field parent cannot be edited.")?
        .insert((*key).to_owned(), value);
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LiteralKind {
    Text,
    Number,
    Opaque,
}

struct LiteralDraft {
    field: Field,
    kind: LiteralKind,
    original_text: Option<String>,
    edit: Option<TextEdit>,
    replacement_started: bool,
    display: String,
}
impl LiteralDraft {
    fn new(field: Field, original: Lookup<'_>) -> Self {
        let (kind, text, display) = match original {
            Lookup::Absent => (LiteralKind::Text, Some(String::new()), "Not entered".into()),
            Lookup::Present(Value::String(value)) => {
                let text = (value.len() <= field.limit()).then(|| value.clone());
                (LiteralKind::Text, text, bounded(value))
            }
            Lookup::Present(Value::Number(value)) if matches!(field, Field::Stat(_)) => {
                let text = value.to_string();
                (LiteralKind::Number, Some(text.clone()), text)
            }
            Lookup::Present(value) => (LiteralKind::Opaque, None, opaque_summary(value)),
            Lookup::UnsupportedParent => (
                LiteralKind::Opaque,
                None,
                "Unsupported stored parent; retained unchanged.".into(),
            ),
        };
        let edit = text
            .as_ref()
            .map(|text| TextEdit::new(text).with_input_budget(InputBudget::chars(field.limit())));
        Self {
            field,
            kind,
            original_text: text,
            edit,
            replacement_started: false,
            display,
        }
    }
    fn long_original(&self) -> bool {
        self.kind == LiteralKind::Text && self.original_text.is_none() && !self.replacement_started
    }
    fn dirty(&self) -> bool {
        self.replacement_started
            || self
                .edit
                .as_ref()
                .zip(self.original_text.as_ref())
                .is_some_and(|(edit, original)| edit.text != *original || edit.is_composing())
    }
    fn candidate(&self) -> Result<Option<Value>, String> {
        if self.edit.as_ref().is_some_and(TextEdit::is_composing) {
            return Err("Finish private reference input composition before applying.".into());
        }
        if !self.dirty() {
            return Ok(None);
        }
        let edit = self
            .edit
            .as_ref()
            .ok_or("Cannot replace an unsupported private value.")?;
        if edit.text.len() > self.field.limit() {
            return Err(format!(
                "{} exceeds {} UTF-8 bytes.",
                self.field.title(),
                self.field.limit()
            ));
        }
        match self.kind {
            LiteralKind::Text => Ok(Some(Value::String(edit.text.clone()))),
            LiteralKind::Number => match serde_json::from_str::<Value>(&edit.text) {
                Ok(Value::Number(number)) => Ok(Some(Value::Number(number))),
                _ => Err(format!(
                    "{} was stored as a number; enter a JSON number to retain its type.",
                    self.field.title()
                )),
            },
            LiteralKind::Opaque => Err("Unsupported value is read only.".into()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Section {
    Narrative,
    Statistics,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gesture {
    Section(Section),
    ToggleEmpty(Section),
    ReplaceLong(Field),
    TraitAdd,
    TraitRemove(u64),
}
#[derive(Clone, Debug)]
pub(crate) struct ReferenceEvent {
    scope: ReferenceScope,
    generation: u64,
    gesture: Gesture,
}
#[derive(Clone, Debug)]
pub(crate) struct ReferenceInput {
    scope: ReferenceScope,
    generation: u64,
    target: InputTarget,
}
#[derive(Clone, Copy, Debug)]
enum InputTarget {
    Literal(Field),
    Trait(u64, TraitField),
}
#[derive(Clone, Copy, Debug)]
enum TraitField {
    Name,
    Description,
}
impl TraitField {
    fn key(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Description => "description",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Name => "Trait name",
            Self::Description => "Trait description",
        }
    }
    fn limit(self) -> usize {
        match self {
            Self::Name => MAX_TRAIT_NAME_BYTES,
            Self::Description => MAX_TRAIT_DESCRIPTION_BYTES,
        }
    }
}

// A local monotonic row identity deliberately is not a persisted field or
// index. A stale callback cannot edit a different row after remove/add.
struct TraitRow {
    id: u64,
    original: Option<Value>,
    name: Option<TextEdit>,
    description: Option<TextEdit>,
}
impl TraitRow {
    fn from_raw(raw: Option<&Value>) -> Self {
        let field = |key: TraitField| -> Option<TextEdit> {
            let value = match raw {
                None => "",
                Some(raw) => raw.get(key.key())?.as_str()?,
            };
            if value.len() > key.limit()
                || (matches!(key, TraitField::Name)
                    && value.contains(['\r', '\n', '\u{2028}', '\u{2029}']))
            {
                return None;
            }
            Some(TextEdit::new(value).with_input_budget(InputBudget::chars(key.limit())))
        };
        let mut row = Self {
            id: epoch(),
            original: raw.cloned(),
            name: field(TraitField::Name),
            description: field(TraitField::Description),
        };
        if row.name.is_none() || row.description.is_none() {
            // No partial editing of malformed or oversized historical row.
            row.name = None;
            row.description = None;
        }
        row
    }
    fn supported(&self) -> bool {
        self.name.is_some() && self.description.is_some()
    }
    fn removable(&self) -> bool {
        self.supported()
            && self
                .original
                .as_ref()
                .is_none_or(|v| v.as_object().is_some_and(|o| o.len() == 2))
    }
    fn edit(&self, field: TraitField) -> Option<&TextEdit> {
        match field {
            TraitField::Name => self.name.as_ref(),
            TraitField::Description => self.description.as_ref(),
        }
    }
    fn edit_mut(&mut self, field: TraitField) -> Option<&mut TextEdit> {
        match field {
            TraitField::Name => self.name.as_mut(),
            TraitField::Description => self.description.as_mut(),
        }
    }
    fn changed(&self, field: TraitField) -> bool {
        self.edit(field).is_some_and(|edit| {
            edit.is_composing()
                || self
                    .original
                    .as_ref()
                    .and_then(|v| v.get(field.key()))
                    .and_then(Value::as_str)
                    != Some(edit.text.as_str())
        })
    }
    fn composing(&self) -> bool {
        [TraitField::Name, TraitField::Description]
            .iter()
            .any(|f| self.edit(*f).is_some_and(TextEdit::is_composing))
    }
    fn candidate(&self, changed_bytes: &mut usize) -> Result<Value, String> {
        let mut value = self
            .original
            .clone()
            .unwrap_or_else(|| serde_json::json!({}));
        for field in [TraitField::Name, TraitField::Description] {
            if !self.changed(field) {
                continue;
            }
            let edit = self.edit(field).ok_or("Unsupported trait field.")?;
            if edit.is_composing()
                || edit.text.len() > field.limit()
                || (matches!(field, TraitField::Name)
                    && edit.text.contains(['\r', '\n', '\u{2028}', '\u{2029}']))
            {
                return Err(format!(
                    "{} exceeds the UTF-8 byte limit, is composing, or is not a single-line name.",
                    field.label()
                ));
            }
            *changed_bytes = changed_bytes
                .checked_add(edit.text.len())
                .filter(|n| *n <= MAX_CHANGED_BYTES)
                .ok_or("Combined private reference edits exceed 256 KiB.")?;
            value[field.key()] = Value::String(edit.text.clone());
        }
        Ok(value)
    }
}

struct TraitRows {
    rows: Vec<TraitRow>,
    original_ids: Vec<u64>,
    editable: bool,
}
impl TraitRows {
    fn new(data: &Value, supported_tag: bool) -> Self {
        let container = if data.is_object() && supported_tag {
            match data.get("features") {
                None => Some(None),
                Some(Value::Object(object)) => match object.get("traits") {
                    None => Some(None),
                    Some(Value::Array(rows)) if rows.len() <= MAX_TRAIT_ROWS => Some(Some(rows)),
                    _ => None,
                },
                _ => None,
            }
        } else {
            None
        };
        let editable = container.is_some();
        let rows: Vec<_> = container
            .flatten()
            .into_iter()
            .flatten()
            .map(|v| TraitRow::from_raw(Some(v)))
            .collect();
        let original_ids = rows.iter().map(|row| row.id).collect();
        Self {
            rows,
            original_ids,
            editable,
        }
    }
    fn dirty(&self) -> bool {
        self.rows
            .iter()
            .map(|row| row.id)
            .ne(self.original_ids.iter().copied())
            || self
                .rows
                .iter()
                .any(|row| row.changed(TraitField::Name) || row.changed(TraitField::Description))
    }
    fn composing(&self) -> bool {
        self.rows.iter().any(TraitRow::composing)
    }
    fn candidate(&self, changed_bytes: &mut usize) -> Result<Option<Value>, String> {
        if !self.dirty() {
            return Ok(None);
        }
        if !self.editable || self.rows.len() > MAX_TRAIT_ROWS {
            return Err("Trait rows unavailable.".into());
        }
        self.rows
            .iter()
            .map(|r| r.candidate(changed_bytes))
            .collect::<Result<Vec<_>, _>>()
            .map(|rows| Some(Value::Array(rows)))
    }
}
impl ReferenceInput {
    pub(crate) fn scope(&self) -> &ReferenceScope {
        &self.scope
    }
}

/// Bound the raw private sections before cloning them. Unsupported values
/// remain lossless in the accepted owner; an over-budget section is not
/// normalized or partially imported into this optional editing surface.
fn check_section_budget(reference: &Value, data: &Value) -> Result<(), String> {
    let mut stack = vec![(reference, 0usize), (data, 0usize)];
    let mut count = 0usize;
    while let Some((node, depth)) = stack.pop() {
        count += 1;
        if count > MAX_ACCEPTED_VALUES || depth > MAX_ACCEPTED_DEPTH {
            return Err("Private reference sections exceed local editor depth/value limits; accepted data is retained.".into());
        }
        let len = match node {
            Value::Object(values) => values.len(),
            Value::Array(values) => values.len(),
            _ => 0,
        };
        if count
            .checked_add(stack.len())
            .and_then(|n| n.checked_add(len))
            .is_none_or(|n| n > MAX_ACCEPTED_VALUES)
        {
            return Err("Private reference sections exceed local editor value limits; accepted data is retained.".into());
        }
        match node {
            Value::Object(values) => stack.extend(values.values().map(|value| (value, depth + 1))),
            Value::Array(values) => stack.extend(values.iter().map(|value| (value, depth + 1))),
            _ => {}
        }
    }
    struct Budget(usize);
    impl Write for Budget {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0=self.0.checked_sub(bytes.len()).ok_or_else(||io::Error::other("Private reference sections exceed 16 MiB local editor limit; accepted data is retained."))?;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut budget = Budget(MAX_ACCEPTED_SECTION_BYTES);
    serde_json::to_writer(&mut budget, reference).map_err(|error| error.to_string())?;
    serde_json::to_writer(&mut budget, data).map_err(|error| error.to_string())
}

/// Accepted source sections remain the original data. Only supported changed
/// leaf values are patched into the caller's complete presentation candidate.
pub(crate) struct PrivateReferenceDraft {
    scope: ReferenceScope,
    field_set: FieldSetIdentity,
    original_reference: Value,
    original_data: Value,
    fields: Vec<LiteralDraft>,
    traits: TraitRows,
    section: Section,
    inline: bool,
    show_empty_narrative: bool,
    show_empty_statistics: bool,
    generation: u64,
    stale_input: TextEdit,
}
impl PrivateReferenceDraft {
    pub(crate) fn new(scope: ReferenceScope, record: &Value) -> Result<Self, String> {
        if record.get("id").and_then(Value::as_str) != Some(&scope.npc_id) {
            return Err("NPC reference draft does not match the exact owner.".into());
        }
        let presentation = record
            .get("presentation")
            .filter(|value| value.is_object())
            .ok_or("No accepted NPC presentation.")?;
        let reference = presentation
            .get("gmReference")
            .filter(|value| value.is_object())
            .ok_or("No valid accepted GM reference object.")?;
        let statblock = presentation
            .get("statblock")
            .filter(|value| value.is_object())
            .ok_or("No accepted tagged statblock.")?;
        let field_set = FieldSetIdentity::from_statblock(statblock)?;
        let data = statblock
            .get("data")
            .ok_or("Statblock data field is unavailable.")?;
        check_section_budget(reference, data)?;
        let fields = ReferenceField::ALL
            .into_iter()
            .map(Field::Narrative)
            .chain(
                StatField::ALL
                    .into_iter()
                    .map(Field::Stat)
                    .filter(|_| field_set.supports_literal_editor() && data.is_object()),
            )
            .map(|field| LiteralDraft::new(field, field.original(reference, data)))
            .collect();
        let traits = TraitRows::new(data, field_set.supports_literal_editor());
        Ok(Self {
            scope,
            field_set,
            original_reference: reference.clone(),
            original_data: data.clone(),
            fields,
            traits,
            section: Section::Narrative,
            inline: false,
            show_empty_narrative: false,
            show_empty_statistics: false,
            generation: epoch(),
            stale_input: TextEdit::new("")
                .with_input_budget(InputBudget::chars(MAX_REFERENCE_BYTES)),
        })
    }
    pub(crate) fn use_inline_sections(&mut self) {
        self.inline = true;
        self.invalidate_controls();
    }
    pub(crate) fn scope(&self) -> &ReferenceScope {
        &self.scope
    }
    pub(crate) fn field_set(&self) -> &FieldSetIdentity {
        &self.field_set
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.fields.iter().any(LiteralDraft::dirty)
            || self.traits.dirty()
            || self.detached_dirty()
            || self.has_composition()
    }
    pub(crate) fn has_composition(&self) -> bool {
        self.stale_input.is_composing()
            || self.traits.composing()
            || self
                .fields
                .iter()
                .any(|f| f.edit.as_ref().is_some_and(TextEdit::is_composing))
    }
    pub(crate) fn detached_dirty(&self) -> bool {
        !self.stale_input.text.is_empty() || self.stale_input.is_composing()
    }
    #[cfg(test)]
    fn discard_detached(&mut self) {
        self.stale_input =
            TextEdit::new("").with_input_budget(InputBudget::chars(MAX_REFERENCE_BYTES));
    }
    pub(crate) fn invalidate_controls(&mut self) {
        self.generation = epoch();
    }
    pub(crate) fn retained_fields(
        &self,
    ) -> impl Iterator<Item = (&'static str, &str, Option<&str>)> {
        self.fields.iter().filter(|f| f.dirty()).filter_map(|f| {
            let edit = f.edit.as_ref()?;
            Some((
                f.field.title(),
                edit.text.as_str(),
                edit.preedit().map(|(s, _)| s),
            ))
        })
    }
    pub(crate) fn retained_trait_fields(
        &self,
    ) -> impl Iterator<Item = (String, &str, Option<&str>)> {
        let edited = self.traits.rows.iter().flat_map(move |row| {
            let position = self
                .traits
                .original_ids
                .iter()
                .position(|id| *id == row.id)
                .map_or_else(|| "new".to_owned(), |i| format!("accepted row {}", i + 1));
            [TraitField::Name, TraitField::Description]
                .into_iter()
                .filter_map(move |field| {
                    let edit = row.edit(field)?;
                    row.changed(field).then(|| {
                        (
                            format!(
                                "Private trait {position} (local {}): {}",
                                row.id,
                                field.label()
                            ),
                            edit.text.as_str(),
                            edit.preedit().map(|(s, _)| s),
                        )
                    })
                })
        });
        let removed = self
            .traits
            .original_ids
            .iter()
            .enumerate()
            .filter(move |(_, id)| !self.traits.rows.iter().any(|r| r.id == **id))
            .map(|(i, id)| {
                (
                    format!("Private trait accepted row {} (local {id}): removal", i + 1),
                    "Removed from draft",
                    None,
                )
            });
        edited.chain(removed)
    }
    pub(crate) fn retained_detached(&self) -> (&str, Option<&str>) {
        (
            &self.stale_input.text,
            self.stale_input.preedit().map(|(s, _)| s),
        )
    }
    /// The integrating UI additionally checks focused NPC, archive status,
    /// host generation and busy/uncertain state when invoking this helper.
    fn permits(&self, current: &ReferenceScope, blocked: bool) -> bool {
        !blocked && current == &self.scope
    }
    fn event(&self, gesture: Gesture) -> ReferenceEvent {
        ReferenceEvent {
            scope: self.scope.clone(),
            generation: self.generation,
            gesture,
        }
    }
    fn visible(&self, field: Field) -> bool {
        if !self.inline {
            return Self::in_section(self.section, field);
        }
        let section = match field {
            Field::Narrative(_) => Section::Narrative,
            Field::Stat(_) => Section::Statistics,
        };
        self.fields
            .iter()
            .find(|item| item.field == field)
            .is_some_and(|item| self.show_empty(section) || Self::populated(item))
    }
    fn show_empty(&self, section: Section) -> bool {
        match section {
            Section::Narrative => self.show_empty_narrative,
            Section::Statistics => self.show_empty_statistics,
        }
    }
    fn populated(item: &LiteralDraft) -> bool {
        item.kind == LiteralKind::Opaque
            || item
                .original_text
                .as_ref()
                .is_none_or(|value| !value.is_empty())
            || item.dirty()
    }
    #[cfg(test)]
    pub(crate) fn test_show_optional(&mut self, section: Section) {
        match section {
            Section::Narrative => self.show_empty_narrative = true,
            Section::Statistics => self.show_empty_statistics = true,
        }
        self.invalidate_controls();
    }
    fn in_section(section: Section, field: Field) -> bool {
        matches!(
            (section, field),
            (Section::Narrative, Field::Narrative(_)) | (Section::Statistics, Field::Stat(_))
        )
    }
    pub(crate) fn handle(
        &mut self,
        event: ReferenceEvent,
        current: &ReferenceScope,
        blocked: bool,
        editing: bool,
    ) -> Result<(), String> {
        if event.scope != self.scope
            || event.generation != self.generation
            || !self.permits(current, blocked)
        {
            return Err("Private reference selection is stale or blocked.".into());
        }
        if self.has_composition() {
            return Err(
                "Finish private reference input composition before switching sections.".into(),
            );
        }
        match event.gesture {
            Gesture::Section(section) if !self.inline => self.section = section,
            Gesture::Section(_) => return Err("Inline reference has no section switch.".into()),
            Gesture::ToggleEmpty(section) => {
                if !self.inline || !editing {
                    return Err("Optional field controls are unavailable.".into());
                }
                match section {
                    Section::Narrative => self.show_empty_narrative = !self.show_empty_narrative,
                    Section::Statistics => self.show_empty_statistics = !self.show_empty_statistics,
                }
            }
            Gesture::TraitAdd => {
                if !editing
                    || !self.traits_visible()
                    || !self.traits.editable
                    || self.traits.rows.len() >= MAX_TRAIT_ROWS
                {
                    return Err("Trait addition unavailable.".into());
                }
                self.traits.rows.push(TraitRow::from_raw(None));
            }
            Gesture::TraitRemove(id) => {
                if !editing || !self.traits_visible() || !self.traits.editable {
                    return Err("Trait removal unavailable.".into());
                }
                let index = self
                    .traits
                    .rows
                    .iter()
                    .position(|r| r.id == id && r.removable())
                    .ok_or("Unsupported or stale trait row, retained unchanged.")?;
                self.traits.rows.remove(index);
            }
            Gesture::ReplaceLong(field) => {
                if !editing || !self.visible(field) {
                    return Err("Private field is no longer visible.".into());
                }
                let field = self
                    .fields
                    .iter_mut()
                    .find(|item| item.field == field)
                    .ok_or("Unknown private field.")?;
                if !field.long_original() {
                    return Err("Long-text replacement is unavailable.".into());
                }
                field.edit = Some(
                    TextEdit::new("").with_input_budget(InputBudget::chars(field.field.limit())),
                );
                field.replacement_started = true;
            }
        }
        self.generation = epoch();
        Ok(())
    }
    #[cfg(test)]
    pub(crate) fn test_add_trait(&mut self) -> u64 {
        let scope = self.scope.clone();
        self.handle(self.event(Gesture::TraitAdd), &scope, false, true)
            .unwrap();
        self.traits.rows.last().unwrap().id
    }
    #[cfg(test)]
    pub(crate) fn test_trait_name_input(&self, id: u64) -> ReferenceInput {
        ReferenceInput {
            scope: self.scope.clone(),
            generation: self.generation,
            target: InputTarget::Trait(id, TraitField::Name),
        }
    }
    #[cfg(test)]
    pub(crate) fn test_narrative_input(&self, field: ReferenceField) -> ReferenceInput {
        ReferenceInput {
            scope: self.scope.clone(),
            generation: self.generation,
            target: InputTarget::Literal(Field::Narrative(field)),
        }
    }
    pub(crate) fn input_for(
        &mut self,
        request: &ReferenceInput,
        current: &ReferenceScope,
        admitted: bool,
    ) -> &mut TextEdit {
        let admitted = admitted && &request.scope == current && current == &self.scope;
        match request.target {
            InputTarget::Literal(field) => self.input(request.generation, field, admitted),
            InputTarget::Trait(id, field) => {
                self.trait_input(request.generation, id, field, admitted)
            }
        }
    }
    fn input(&mut self, generation: u64, field: Field, admitted: bool) -> &mut TextEdit {
        if !admitted || generation != self.generation || !self.visible(field) {
            return &mut self.stale_input;
        }
        if let Some(edit) = self
            .fields
            .iter_mut()
            .find(|item| item.field == field)
            .and_then(|item| item.edit.as_mut())
        {
            return edit;
        }
        &mut self.stale_input
    }

    fn traits_visible(&self) -> bool {
        self.inline || self.section == Section::Statistics
    }
    fn trait_input(
        &mut self,
        generation: u64,
        id: u64,
        field: TraitField,
        admitted: bool,
    ) -> &mut TextEdit {
        if !admitted
            || generation != self.generation
            || !self.traits_visible()
            || !self.traits.editable
        {
            return &mut self.stale_input;
        }
        if let Some(edit) = self
            .traits
            .rows
            .iter_mut()
            .find(|r| r.id == id)
            .and_then(|r| r.edit_mut(field))
        {
            return edit;
        }
        &mut self.stale_input
    }

    /// Parent supplies the complete candidate record, including its own other
    /// legitimate draft edits. Compare the accepted section identities/values,
    /// prepare all changes privately, then replace just these two sections.
    /// Never rewrite ruleset tags, token art, public description or other fields.
    pub(crate) fn apply_to(
        &self,
        current: &ReferenceScope,
        record: &mut Value,
    ) -> Result<(), String> {
        if current != &self.scope
            || record.get("id").and_then(Value::as_str) != Some(&self.scope.npc_id)
        {
            return Err(
                "Private reference draft no longer matches the accepted NPC/revision.".into(),
            );
        }
        if self.detached_dirty() || self.has_composition() {
            return Err("Copy or discard detached private reference input and finish composition before applying.".into());
        }
        let presentation = record
            .get("presentation")
            .and_then(Value::as_object)
            .ok_or("No accepted candidate presentation.")?;
        let statblock = presentation
            .get("statblock")
            .filter(|value| value.is_object())
            .ok_or("No accepted candidate statblock.")?;
        if presentation.get("gmReference") != Some(&self.original_reference)
            || statblock.get("data") != Some(&self.original_data)
            || FieldSetIdentity::from_statblock(statblock)? != self.field_set
        {
            return Err(
                "Private reference/statblock changed independently; reconcile the draft.".into(),
            );
        }
        let mut next_reference = None;
        let mut next_data = None;
        let mut bytes = 0usize;
        for field in &self.fields {
            let Some(value) = field.candidate()? else {
                continue;
            };
            bytes = bytes
                .checked_add(match &value {
                    Value::String(text) => text.len(),
                    Value::Number(number) => number.to_string().len(),
                    _ => 0,
                })
                .filter(|n| *n <= MAX_CHANGED_BYTES)
                .ok_or("Combined private reference edits exceed 256 KiB.")?;
            match field.field {
                Field::Narrative(key) => {
                    let reference =
                        next_reference.get_or_insert_with(|| self.original_reference.clone());
                    patch_path(reference, &[key.key()], value)?;
                }
                Field::Stat(key) => {
                    let data = next_data.get_or_insert_with(|| self.original_data.clone());
                    patch_path(data, key.path(), value)?;
                }
            }
        }
        if let Some(rows) = self.traits.candidate(&mut bytes)? {
            let data = next_data.get_or_insert_with(|| self.original_data.clone());
            patch_path(data, &["features", "traits"], rows)?;
        }
        if next_reference.is_some() || next_data.is_some() {
            check_section_budget(
                next_reference.as_ref().unwrap_or(&self.original_reference),
                next_data.as_ref().unwrap_or(&self.original_data),
            )?;
        }
        // All validation and path patching completed before touching caller.
        if let Some(reference) = next_reference {
            record["presentation"]["gmReference"] = reference;
        }
        if let Some(data) = next_data {
            record["presentation"]["statblock"]["data"] = data;
        }
        Ok(())
    }
}

fn bounded(value: &str) -> String {
    let mut end = value.len().min(MAX_DISPLAY_BYTES);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    let mut result = value[..end].to_owned();
    if end != value.len() {
        result.push('…');
    }
    result
}
fn opaque_summary(value: &Value) -> String {
    match value {
        Value::String(text) if text.starts_with("data:") || text.starts_with("assets/") => {
            "Opaque asset-like string (retained; not rendered)".into()
        }
        Value::String(text) => format!("Text: {}", bounded(text)),
        Value::Number(value) => format!("Number: {value}"),
        Value::Bool(value) => format!("Boolean: {value}"),
        Value::Null => "Null (retained)".into(),
        Value::Array(values) => format!("Array · {} entries (retained unchanged)", values.len()),
        Value::Object(values) => {
            format!("Object · {} properties (retained unchanged)", values.len())
        }
    }
}
fn tint(value: &str) -> rune::Color {
    hex(value).expect("static private reference tint")
}
fn muted(value: impl Into<String>) -> El {
    text(value)
        .font(TextStyle::new(13., 400.))
        .color(tint("#a6b3b9"))
        .wrap()
}
fn button<S: 'static>(
    kit: &Kit,
    key: String,
    label: &str,
    primary: bool,
    enabled: bool,
    action: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(label)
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

pub(crate) struct ReferenceViewContext<'a> {
    pub current: &'a ReferenceScope,
    pub blocked: bool,
    pub editing: bool,
}
/// Embed in the existing GM NPC page; the parent owns Apply/Discard. The lens
/// must re-evaluate identity/epoch/focus/archive/worker admission when an
/// actual text event arrives. Blocked or stale controls never edit live data.
#[cfg(test)]
pub(crate) fn private_reference_view<S: 'static>(
    draft: &PrivateReferenceDraft,
    kit: &Kit,
    prefix: &str,
    context: ReferenceViewContext<'_>,
    lens: impl for<'a> Fn(&'a mut S, &ReferenceInput) -> &'a mut TextEdit + 'static,
    dispatch: impl Fn(&mut S, ReferenceEvent) + 'static,
) -> El {
    private_reference_section_view(draft, kit, prefix, context, draft.section, lens, dispatch)
}

/// The NPC dossier places the two sections into independent column stacks.
pub(crate) fn private_reference_section_view<S: 'static>(
    draft: &PrivateReferenceDraft,
    kit: &Kit,
    prefix: &str,
    context: ReferenceViewContext<'_>,
    section: Section,
    lens: impl for<'a> Fn(&'a mut S, &ReferenceInput) -> &'a mut TextEdit + 'static,
    dispatch: impl Fn(&mut S, ReferenceEvent) + 'static,
) -> El {
    let enabled = draft.permits(context.current, context.blocked);
    let editing = enabled && context.editing;
    let lens = Rc::new(lens);
    let dispatch = Rc::new(dispatch);
    let control = |suffix: &str, label: &str, primary: bool, available: bool, gesture: Gesture| {
        let dispatch = dispatch.clone();
        let event = draft.event(gesture);
        button(
            kit,
            format!("{prefix}-{suffix}"),
            label,
            primary,
            enabled && available,
            move |state| dispatch(state, event.clone()),
        )
    };
    let mut view=col().w_full().min_w(0.).gap(8.).padding(10.).key(if section == Section::Narrative {format!("{prefix}-private-reference")} else {format!("{prefix}-tagged-reference")})
        .child(text(if section == Section::Narrative {"PRIVATE GM REFERENCE"} else {"PRIVATE TAGGED REFERENCE VALUES"}).font(TextStyle::new(17.,600.)).color(tint("#f0b59f")))
        .child(muted("Never sent to the player display. Apply or discard through the NPC draft. Literal reference values only; no gameplay calculations."));
    if context.current != draft.scope() {
        return view.child(muted(
            "NPC context changed; reconcile the retained private draft before editing.",
        ));
    }
    if !draft.inline {
        view = view.child(
            row()
                .gap(6.)
                .child(control(
                    "section-reference",
                    "Narrative",
                    draft.section == Section::Narrative,
                    draft.section != Section::Narrative,
                    Gesture::Section(Section::Narrative),
                ))
                .child(control(
                    "section-statblock",
                    "Tagged reference values",
                    draft.section == Section::Statistics,
                    draft.section != Section::Statistics,
                    Gesture::Section(Section::Statistics),
                )),
        );
    }
    if !enabled {
        view = view.child(muted(
            "Private reference is read-only while archived, stale or busy.",
        ));
    }
    if section == Section::Statistics {
        view = view.child(
            text(draft.field_set().display_name())
                .font(TextStyle::new(15., 600.))
                .wrap(),
        );
        if !draft.field_set().supports_literal_editor() {
            view = view.child(muted(
                "Unknown field-set version; exact stored data is retained read-only.",
            ));
        } else if !draft.original_data.is_object() {
            view = view.child(muted(
                "Non-object statblock data is retained read-only; it is never converted.",
            ));
        } else {
            view=view.child(muted("Manually entered fictional reference values only. Other stored data is retained read only; no gameplay calculations."));
        }
    }
    if draft.inline
        && editing
        && draft.fields.iter().any(|item| {
            PrivateReferenceDraft::in_section(section, item.field)
                && !PrivateReferenceDraft::populated(item)
        })
    {
        let key = match section {
            Section::Narrative => "narrative-optional",
            Section::Statistics => "statistics-optional",
        };
        view = view.child(control(
            key,
            if draft.show_empty(section) {
                "Hide empty fields"
            } else {
                "Show optional empty fields"
            },
            false,
            true,
            Gesture::ToggleEmpty(section),
        ));
    }
    for item in draft
        .fields
        .iter()
        .filter(|item| PrivateReferenceDraft::in_section(section, item.field))
    {
        if draft.inline
            && !PrivateReferenceDraft::populated(item)
            && !(editing && draft.show_empty(section))
        {
            continue;
        }
        let field = item.field;
        let key = field.key();
        let mut block = col()
            .w_full()
            .min_w(0.)
            .gap(4.)
            .key(format!("{prefix}-{key}-row"))
            .child(muted(field.title()));
        if item.long_original() {
            block = block
                .child(muted(format!(
                    "{} · long text retained verbatim",
                    item.display
                )))
                .child(control(
                    &format!("{key}-replace-long"),
                    "Replace long text",
                    false,
                    editing,
                    Gesture::ReplaceLong(field),
                ));
        } else if editing {
            if let Some(edit) = &item.edit {
                let lens = lens.clone();
                let request = ReferenceInput {
                    scope: draft.scope.clone(),
                    generation: draft.generation,
                    target: InputTarget::Literal(field),
                };
                block = block.child(
                    text_input(edit, TextStyle::new(14., 400.))
                        .key(format!("{prefix}-{key}"))
                        .label(field.title())
                        .w_full()
                        .min_w(0.)
                        .min_h(38.)
                        .padding(6.)
                        .radius(5.)
                        .fill(tint("#263239"))
                        .color(tint("#eee7da"))
                        .max_len(field.limit())
                        .return_inserts_newline(true)
                        .on_edit(move |state: &mut S| lens(state, &request)),
                );
                if item.kind == LiteralKind::Number {
                    block = block.child(muted(
                        "Stored as a number; enter a number to retain its type.",
                    ));
                }
                if edit.text.len() > field.limit() {
                    block = block.child(muted(
                        "Field exceeds the UTF-8 byte limit; shorten it before applying.",
                    ));
                }
            } else {
                block = block.child(muted(format!("{} · read only", item.display)));
            }
        } else {
            block = block.child(
                text(
                    item.edit
                        .as_ref()
                        .map(|edit| edit.text.as_str())
                        .unwrap_or(&item.display),
                )
                .selectable(true)
                .wrap(),
            );
        }
        view = view.child(block);
    }
    if section == Section::Statistics {
        if draft.traits.editable && (editing || !draft.traits.rows.is_empty()) {
            view = view.child(
                text("Traits · private descriptive reference")
                    .font(TextStyle::new(15., 600.))
                    .wrap(),
            );
            for (index, trait_row) in draft.traits.rows.iter().enumerate() {
                let id = trait_row.id;
                let mut block = col()
                    .w_full()
                    .min_w(0.)
                    .gap(4.)
                    .key(format!("{prefix}-trait-{id}-row"));
                if trait_row.supported() {
                    for field in [TraitField::Name, TraitField::Description] {
                        let edit = trait_row.edit(field).expect("supported trait field");
                        let label = format!("Trait {} {}", index + 1, field.key());
                        block = block.child(muted(&label));
                        if editing {
                            let lens = lens.clone();
                            let request = ReferenceInput {
                                scope: draft.scope.clone(),
                                generation: draft.generation,
                                target: InputTarget::Trait(id, field),
                            };
                            let input = text_input(edit, TextStyle::new(14., 400.))
                                .key(format!("{prefix}-trait-{id}-{}", field.key()))
                                .label(label)
                                .w_full()
                                .min_w(0.)
                                .min_h(38.)
                                .padding(6.)
                                .radius(5.)
                                .fill(tint("#263239"))
                                .color(tint("#eee7da"))
                                .max_len(field.limit());
                            let input = if matches!(field, TraitField::Name) {
                                input.single_line()
                            } else {
                                input.return_inserts_newline(true)
                            };
                            block = block
                                .child(input.on_edit(move |state: &mut S| lens(state, &request)));
                        } else {
                            block = block.child(text(edit.text.as_str()).selectable(true).wrap());
                        }
                    }
                    if editing {
                        block = block.child(control(
                            &format!("trait-{id}-remove"),
                            &format!("Remove trait {}", index + 1),
                            false,
                            trait_row.removable() && !draft.has_composition(),
                            Gesture::TraitRemove(id),
                        ));
                        if !trait_row.removable() {
                            block=block.child(muted("Additional stored properties retained; this row cannot be removed here."));
                        }
                    }
                } else {
                    block = block.child(muted(
                        format!("Trait {} · unsupported, multiline-name or oversized stored entry; retained unchanged.",index+1),
                    ));
                }
                view = view.child(block);
            }
            if editing {
                view = view.child(control(
                    "trait-add",
                    "Add descriptive trait",
                    true,
                    draft.traits.rows.len() < MAX_TRAIT_ROWS && !draft.has_composition(),
                    Gesture::TraitAdd,
                ));
            }
        }
        let data = &draft.original_data;
        if let Some(object) = data.as_object() {
            // Unknown/out-of-scope fields stay visible as bounded summaries,
            // never fallback editable raw JSON or mechanics-specific controls.
            if draft.traits.editable
                && let Some(groups) = data.get("features").and_then(Value::as_object)
            {
                let other = groups.iter().filter(|(key, _)| key.as_str() != "traits");
                let count = other.clone().count();
                for (key, value) in other.take(MAX_OPAQUE_FIELDS) {
                    view = view.child(muted(format!(
                        "Other feature group {} · {}",
                        bounded(key),
                        opaque_summary(value)
                    )));
                }
                if count > MAX_OPAQUE_FIELDS {
                    view = view.child(muted("Further feature groups retained unchanged."));
                }
            }
            let known = |key: &str| {
                draft.field_set().supports_literal_editor()
                    && (StatField::ALL.iter().any(|field| field.path() == [key])
                        || (key == "features" && draft.traits.editable))
            };
            let unknown = object.iter().filter(|(key, _)| !known(key));
            let count = unknown.clone().count();
            if count > 0 {
                view = view.child(muted(format!("{count} other stored field(s), read only")));
            }
            for (key, value) in unknown.take(MAX_OPAQUE_FIELDS) {
                view = view.child(muted(format!(
                    "{} · {}",
                    bounded(key),
                    opaque_summary(value)
                )));
            }
            if count > MAX_OPAQUE_FIELDS {
                view = view.child(muted("Further fields retained unchanged."));
            }
        } else {
            view = view.child(muted(opaque_summary(data)));
        }
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};
    use serde_json::json;

    fn scope() -> ReferenceScope {
        ReferenceScope::new(
            3,
            Some("/synthetic/notes.campaign".into()),
            5,
            (1, 2, 3),
            "synthetic-campaign",
            7,
            " exact npc ",
        )
        .unwrap()
    }
    fn fixture() -> Value {
        let reference = ReferenceField::ALL
            .into_iter()
            .map(|field| (field.key().to_owned(), Value::String(String::new())))
            .collect::<serde_json::Map<_, _>>();
        let mut reference = Value::Object(reference);
        reference["background"] = json!("Original story");
        reference["secrets"] = json!("PRIVATE_CANARY");
        json!({"id":" exact npc ","name":"Synthetic NPC","notes":[{"type":"p","children":[{"text":"Keep exact notes"}]}],
        "presentation":{
            "playerDescription":"Public text unchanged","banner":{"type":"img","url":"assets/banner"},"portrait":null,
            "gmReference":reference,
            "statblock":{"fieldSetId":"dnd-5.5e","fieldSetVersion":1,"tokenImage":{"type":"img","url":"assets/token"},
                "data":{"name":"Reference name","alignment":"Neutral","hitPoints":"Entered fictional value","armorClass":10,
                    "abilityScores":{"strength":"Entered score","intelligence":12,"opaqueAbility":{"retain":[false,0,null]}},
                    "languages":["Synthetic language"],"features":{"opaque":[{"name":"Retained entry","description":"Private free text"}]},
                    "custom":{"nested":[0,false,null,""]}}},
            "relationships":[{"targetId":"npc-2","label":"Historical"}],
            "factions":[{"targetId":"faction","label":"Member","classification":{"kind":"member","role":"Archivist"}}],
            "nativeFactionAffiliations":true
        }})
    }
    fn edit(draft: &mut PrivateReferenceDraft, field: Field, value: &str) {
        let generation = draft.generation;
        draft.input(generation, field, true).text = value.into();
    }
    fn section(draft: &mut PrivateReferenceDraft, section: Section) {
        let event = draft.event(Gesture::Section(section));
        draft.handle(event, &scope(), false, true).unwrap();
    }

    #[test]
    fn private_narrative_patches_only_changed_literal_leaves() {
        let original = fixture();
        let mut draft = PrivateReferenceDraft::new(scope(), &original).unwrap();
        assert!(!draft.is_dirty());
        assert_eq!(draft.scope(), &scope());
        edit(
            &mut draft,
            Field::Narrative(ReferenceField::Background),
            "A new private story\n<literal text>",
        );
        edit(
            &mut draft,
            Field::Narrative(ReferenceField::Secrets),
            "NEW_PRIVATE_CANARY",
        );
        let mut candidate = original.clone();
        candidate["presentation"]["playerDescription"] =
            json!("Independent public-description draft");
        candidate["notes"] = json!([{"type":"opaque","children":[{"text":"Independent notes"}]}]);
        let mut expected = candidate.clone();
        expected["presentation"]["gmReference"]["background"] =
            json!("A new private story\n<literal text>");
        expected["presentation"]["gmReference"]["secrets"] = json!("NEW_PRIVATE_CANARY");
        draft.apply_to(&scope(), &mut candidate).unwrap();
        assert_eq!(candidate, expected);
        assert!(draft.is_dirty());
    }

    #[test]
    fn matching_field_set_uses_descriptive_literals_and_preserves_opaque_values() {
        let original = fixture();
        let mut draft = PrivateReferenceDraft::new(scope(), &original).unwrap();
        assert!(draft.field_set().supports_literal_editor());
        section(&mut draft, Section::Statistics);
        edit(
            &mut draft,
            Field::Stat(StatField::Name),
            "Private reference",
        );
        edit(&mut draft, Field::Stat(StatField::Alignment), "Curious");
        edit(
            &mut draft,
            Field::Stat(StatField::Senses),
            "Detailed observation",
        );
        assert!(
            draft
                .fields
                .iter()
                .find(|f| f.field == Field::Stat(StatField::Languages))
                .unwrap()
                .edit
                .is_none()
        );
        let mut candidate = original.clone();
        candidate["presentation"]["statblock"]["tokenImage"] = Value::Null;
        let mut expected = candidate.clone();
        expected["presentation"]["statblock"]["data"]["name"] = json!("Private reference");
        expected["presentation"]["statblock"]["data"]["alignment"] = json!("Curious");
        expected["presentation"]["statblock"]["data"]["senses"] = json!("Detailed observation");
        draft.apply_to(&scope(), &mut candidate).unwrap();
        assert_eq!(candidate, expected);
        // Every unedited historical value, including existing JSON numbers,
        // remains exact rather than being retyped or independently interpreted.
        assert_eq!(
            candidate["presentation"]["statblock"]["data"]["abilityScores"],
            original["presentation"]["statblock"]["data"]["abilityScores"]
        );
        assert_eq!(
            candidate["presentation"]["statblock"]["data"]["armorClass"],
            original["presentation"]["statblock"]["data"]["armorClass"]
        );
    }
    #[test]
    fn private_metadata_patches_exact_string_and_numeric_leaves_only() {
        let original = fixture();
        let mut draft = PrivateReferenceDraft::new(scope(), &original).unwrap();
        section(&mut draft, Section::Statistics);
        edit(&mut draft, Field::Stat(StatField::ArmorClass), "11");
        edit(
            &mut draft,
            Field::Stat(StatField::HitPoints),
            "Manually entered value",
        );
        edit(&mut draft, Field::Stat(StatField::Strength), "12");
        edit(&mut draft, Field::Stat(StatField::Intelligence), "13.5");
        edit(
            &mut draft,
            Field::Stat(StatField::Charisma),
            "Descriptive entry",
        );
        let mut candidate = original.clone();
        let mut expected = original.clone();
        let data = &mut expected["presentation"]["statblock"]["data"];
        data["armorClass"] = json!(11);
        data["hitPoints"] = json!("Manually entered value");
        data["abilityScores"]["strength"] = json!("12");
        data["abilityScores"]["intelligence"] = json!(13.5);
        data["abilityScores"]["charisma"] = json!("Descriptive entry");
        draft.apply_to(&scope(), &mut candidate).unwrap();
        assert_eq!(candidate, expected);
    }
    #[test]
    fn invalid_numeric_input_rejects_entire_candidate() {
        let original = fixture();
        for value in [
            "",
            "not a number",
            "true",
            "null",
            "\"12\"",
            "[12]",
            "1e9999",
        ] {
            let mut draft = PrivateReferenceDraft::new(scope(), &original).unwrap();
            edit(
                &mut draft,
                Field::Narrative(ReferenceField::Wants),
                "Private story",
            );
            section(&mut draft, Section::Statistics);
            edit(&mut draft, Field::Stat(StatField::ArmorClass), value);
            let mut candidate = original.clone();
            assert!(draft.apply_to(&scope(), &mut candidate).is_err());
            assert_eq!(candidate, original);
        }
    }
    #[test]
    fn nested_optional_values_only_initialize_on_edit_and_opaque_parents_are_retained() {
        let mut original = fixture();
        original["presentation"]["statblock"]["data"] = json!({"other": [0, null]});
        let mut draft = PrivateReferenceDraft::new(scope(), &original).unwrap();
        draft.use_inline_sections();
        let field = Field::Stat(StatField::Wisdom);
        assert!(!draft.visible(field));
        let mut candidate = original.clone();
        draft.apply_to(&scope(), &mut candidate).unwrap();
        assert_eq!(candidate, original);
        let event = draft.event(Gesture::ToggleEmpty(Section::Statistics));
        draft.handle(event, &scope(), false, true).unwrap();
        assert!(draft.visible(field));
        edit(&mut draft, field, "Invented reference");
        draft.apply_to(&scope(), &mut candidate).unwrap();
        assert_eq!(
            candidate["presentation"]["statblock"]["data"],
            json!({"other":[0,null],"abilityScores":{"wisdom":"Invented reference"}})
        );
        for opaque in [
            json!(null),
            json!([]),
            json!(false),
            json!({"wisdom": [1,2]}),
        ] {
            original["presentation"]["statblock"]["data"]["abilityScores"] = opaque;
            let mut draft = PrivateReferenceDraft::new(scope(), &original).unwrap();
            section(&mut draft, Section::Statistics);
            assert!(
                draft
                    .fields
                    .iter()
                    .find(|f| f.field == field)
                    .unwrap()
                    .edit
                    .is_none()
            );
            edit(
                &mut draft,
                Field::Stat(StatField::Challenge),
                "Private description",
            );
            let mut candidate = original.clone();
            draft.apply_to(&scope(), &mut candidate).unwrap();
            assert_eq!(
                candidate["presentation"]["statblock"]["data"]["abilityScores"],
                original["presentation"]["statblock"]["data"]["abilityScores"]
            );
        }
    }

    #[test]
    fn absent_descriptive_field_initialized_only_on_explicit_edit() {
        let mut original = fixture();
        original["presentation"]["statblock"]["data"] =
            json!({"custom":[1,2,3],"abilityScores":[{"opaque":true}]});
        let mut draft = PrivateReferenceDraft::new(scope(), &original).unwrap();
        let mut untouched = original.clone();
        draft.apply_to(&scope(), &mut untouched).unwrap();
        assert_eq!(untouched, original);
        section(&mut draft, Section::Statistics);
        edit(
            &mut draft,
            Field::Stat(StatField::Languages),
            "Invented language",
        );
        draft.apply_to(&scope(), &mut untouched).unwrap();
        assert_eq!(
            untouched["presentation"]["statblock"]["data"],
            json!({"custom":[1,2,3],"abilityScores":[{"opaque":true}],"languages":"Invented language"})
        );
    }

    #[test]
    fn unknown_tags_and_nonobject_data_remain_read_only_without_retagging() {
        for (id, version, data) in [
            ("dnd-5.5e", 2, json!({"name":"Future","custom":true})),
            ("other-system", 1, json!({"unknown":[null,false]})),
            ("dnd-5.5e", 1, json!([1, 0, false])),
        ] {
            let mut original = fixture();
            original["presentation"]["statblock"]["fieldSetId"] = json!(id);
            original["presentation"]["statblock"]["fieldSetVersion"] = json!(version);
            original["presentation"]["statblock"]["data"] = data;
            let mut draft = PrivateReferenceDraft::new(scope(), &original).unwrap();
            assert!(
                draft
                    .fields
                    .iter()
                    .all(|f| matches!(f.field, Field::Narrative(_)))
            );
            edit(
                &mut draft,
                Field::Narrative(ReferenceField::Voice),
                "Soft spoken",
            );
            let mut candidate = original.clone();
            draft.apply_to(&scope(), &mut candidate).unwrap();
            assert_eq!(
                candidate["presentation"]["statblock"],
                original["presentation"]["statblock"]
            );
            assert_eq!(
                candidate["presentation"]["gmReference"]["voice"],
                "Soft spoken"
            );
        }
    }

    #[test]
    fn stale_scope_event_and_concurrent_sections_reject_without_loss() {
        let original = fixture();
        let mut draft = PrivateReferenceDraft::new(scope(), &original).unwrap();
        let stale_generation = draft.generation;
        let event = draft.event(Gesture::Section(Section::Statistics));
        assert!(draft.handle(event.clone(), &scope(), true, true).is_err());
        let stale = ReferenceScope {
            revision: 8,
            ..scope()
        };
        assert!(draft.handle(event.clone(), &stale, false, true).is_err());
        draft.handle(event.clone(), &scope(), false, true).unwrap();
        assert!(draft.handle(event, &scope(), false, true).is_err());
        draft
            .input(
                stale_generation,
                Field::Narrative(ReferenceField::Secrets),
                true,
            )
            .text = "Stale ignored".into();
        edit(
            &mut draft,
            Field::Stat(StatField::Name),
            "Private reference changed",
        );
        let mut stale_candidate = original.clone();
        assert!(draft.apply_to(&stale, &mut stale_candidate).is_err());
        assert_eq!(stale_candidate, original);
        let mut concurrent = original.clone();
        concurrent["presentation"]["gmReference"]["background"] =
            json!("Independent accepted replacement");
        let before = concurrent.clone();
        assert!(draft.apply_to(&scope(), &mut concurrent).is_err());
        assert_eq!(concurrent, before);
        let mut candidate = original.clone();
        assert!(draft.apply_to(&scope(), &mut candidate).is_err());
        assert_eq!(draft.retained_detached().0, "Stale ignored");
        draft.discard_detached();
        draft.apply_to(&scope(), &mut candidate).unwrap();
        assert_eq!(
            candidate["presentation"]["gmReference"]["secrets"],
            "PRIVATE_CANARY"
        );
        assert_eq!(
            candidate["presentation"]["statblock"]["data"]["name"],
            "Private reference changed"
        );
    }

    #[test]
    fn oversized_legacy_text_is_exact_until_explicit_replacement() {
        let mut original = fixture();
        original["presentation"]["gmReference"]["other"] = json!("λ".repeat(MAX_REFERENCE_BYTES));
        let mut draft = PrivateReferenceDraft::new(scope(), &original).unwrap();
        assert!(!draft.is_dirty());
        let field = Field::Narrative(ReferenceField::Other);
        assert!(
            draft
                .fields
                .iter()
                .find(|f| f.field == field)
                .unwrap()
                .long_original()
        );
        let mut candidate = original.clone();
        draft.apply_to(&scope(), &mut candidate).unwrap();
        assert_eq!(candidate, original);
        let event = draft.event(Gesture::ReplaceLong(field));
        let stale_generation = draft.generation;
        draft.handle(event, &scope(), false, true).unwrap();
        draft.input(stale_generation, field, true).text = "Stale replacement".into();
        edit(&mut draft, field, "New GM note");
        assert!(draft.apply_to(&scope(), &mut candidate).is_err());
        draft.discard_detached();
        draft.apply_to(&scope(), &mut candidate).unwrap();
        assert_eq!(
            candidate["presentation"]["gmReference"]["other"],
            "New GM note"
        );
        edit(
            &mut draft,
            Field::Narrative(ReferenceField::Secrets),
            &"λ".repeat(MAX_REFERENCE_BYTES),
        );
        let mut untouched = original.clone();
        assert!(draft.apply_to(&scope(), &mut untouched).is_err());
        assert_eq!(untouched, original);
    }

    #[test]
    fn oversized_or_deep_sections_fail_before_clone() {
        let mut original = fixture();
        original["presentation"]["statblock"]["data"]["huge"] =
            json!("x".repeat(MAX_ACCEPTED_SECTION_BYTES));
        assert!(PrivateReferenceDraft::new(scope(), &original).is_err());
        let mut deep = Value::Null;
        for _ in 0..MAX_ACCEPTED_DEPTH + 1 {
            deep = json!([deep]);
        }
        original["presentation"]["statblock"]["data"] = deep;
        assert!(PrivateReferenceDraft::new(scope(), &original).is_err());
    }

    #[test]
    fn edited_sections_cannot_exceed_accepted_budget() {
        let mut original = fixture();
        original["presentation"]["statblock"]["data"]["huge"] =
            json!("x".repeat(MAX_ACCEPTED_SECTION_BYTES - 4096));
        let mut draft = PrivateReferenceDraft::new(scope(), &original).unwrap();
        edit(
            &mut draft,
            Field::Narrative(ReferenceField::Secrets),
            &"x".repeat(8192),
        );
        let mut untouched = original.clone();
        assert!(draft.apply_to(&scope(), &mut untouched).is_err());
        assert_eq!(untouched, original);
    }

    struct Fixture {
        draft: PrivateReferenceDraft,
        scope: ReferenceScope,
        errors: Vec<String>,
        blocked: bool,
    }
    fn ui_fixture() -> Fixture {
        Fixture {
            draft: PrivateReferenceDraft::new(scope(), &fixture()).unwrap(),
            scope: scope(),
            errors: vec![],
            blocked: false,
        }
    }
    fn view(state: &Fixture, _: &mut Cx<Fixture>) -> El {
        col()
            .w_full()
            .h_full()
            .padding(10.)
            .child(private_reference_view(
                &state.draft,
                &Kit::neutral(true),
                "ref",
                ReferenceViewContext {
                    current: &state.scope,
                    blocked: state.blocked,
                    editing: true,
                },
                |state: &mut Fixture, request| {
                    let admitted = state.draft.permits(&state.scope, state.blocked);
                    state.draft.input_for(request, &state.scope, admitted)
                },
                |state, event| {
                    if let Err(error) = state.draft.handle(event, &state.scope, state.blocked, true)
                    {
                        state.errors.push(error);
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
        panic!("Fixture did not settle");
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
    fn trait_fixture() -> Value {
        let mut v = fixture();
        v["presentation"]["statblock"]["data"]["features"] = json!({
            "traits":[
                {"name":"Quiet observer","description":"Keeps a diary","future":{"exact":[0,false,null]}},
                {"name":"Quiet observer","description":"Saves pressed flowers"},
                {"name":"Opaque entry","description":{"unsupported":[1,2,3]}},
                null
            ],
            "futureGroup":{"untouched":["PRIVATE retained",false,0]}
        });
        v
    }

    fn trait_request(draft: &PrivateReferenceDraft, id: u64, field: TraitField) -> ReferenceInput {
        ReferenceInput {
            scope: draft.scope.clone(),
            generation: draft.generation,
            target: InputTarget::Trait(id, field),
        }
    }
    #[test]
    fn traits_patch_only_exact_supported_fields_and_rows() {
        let original = trait_fixture();
        let mut d = PrivateReferenceDraft::new(scope(), &original).unwrap();
        section(&mut d, Section::Statistics);
        let ids: Vec<_> = d.traits.rows.iter().map(|r| r.id).collect();
        assert!(!d.traits.rows[0].removable()); // unknown field survives
        assert!(d.traits.rows[1].removable());
        assert!(!d.traits.rows[2].supported());
        assert!(!d.traits.rows[3].supported());
        let req = trait_request(&d, ids[0], TraitField::Description);
        d.input_for(&req, &scope(), true).text = "Keeps a journal\nLiteral detail".into();
        for id in [ids[0], ids[2], ids[3]] {
            assert!(
                d.handle(d.event(Gesture::TraitRemove(id)), &scope(), false, true)
                    .is_err()
            );
        }
        d.handle(d.event(Gesture::TraitRemove(ids[1])), &scope(), false, true)
            .unwrap();
        d.handle(d.event(Gesture::TraitAdd), &scope(), false, true)
            .unwrap();
        let new_id = d.traits.rows.last().unwrap().id;
        assert!(!ids.contains(&new_id));
        for (field, value) in [
            (TraitField::Name, "Friendly listener"),
            (TraitField::Description, "Collects stories"),
        ] {
            let req = trait_request(&d, new_id, field);
            d.input_for(&req, &scope(), true).text = value.into();
        }
        let mut candidate = original.clone();
        d.apply_to(&scope(), &mut candidate).unwrap();
        let mut expected = original.clone();
        let rows = expected["presentation"]["statblock"]["data"]["features"]["traits"]
            .as_array_mut()
            .unwrap();
        rows[0]["description"] = json!("Keeps a journal\nLiteral detail");
        rows.remove(1);
        rows.push(json!({"name":"Friendly listener","description":"Collects stories"}));
        assert_eq!(candidate, expected);
        assert!(
            d.retained_trait_fields()
                .any(|(name, value, _)| name.contains("removal") && value == "Removed from draft")
        );
        // Delayed edit from old generation cannot change current row.
        d.input_for(&req, &scope(), true).text = "stale text".into();
        assert!(d.detached_dirty());
        let mut untouched = original.clone();
        assert!(d.apply_to(&scope(), &mut untouched).is_err());
        assert_eq!(untouched, original);
    }

    #[test]
    fn traits_absent_empty_and_unsupported_containers_stay_lossless() {
        for features in [
            json!(null),
            json!({"traits":false}),
            json!({"traits":[]}),
            json!({"traits":vec![json!(null);MAX_TRAIT_ROWS+1]}),
        ] {
            let mut original = fixture();
            original["presentation"]["statblock"]["data"]["features"] = features;
            let mut d = PrivateReferenceDraft::new(scope(), &original).unwrap();
            section(&mut d, Section::Statistics);
            let editable = d.traits.editable;
            let ev = d.event(Gesture::TraitAdd);
            if editable {
                d.handle(ev, &scope(), false, true).unwrap();
                let id = d.traits.rows.last().unwrap().id;
                d.handle(d.event(Gesture::TraitRemove(id)), &scope(), false, true)
                    .unwrap();
            } else {
                assert!(d.handle(ev, &scope(), false, true).is_err());
            }
            let mut candidate = original.clone();
            d.apply_to(&scope(), &mut candidate).unwrap();
            assert_eq!(candidate, original);
        }
        let mut original = fixture();
        original["presentation"]["statblock"]["data"]
            .as_object_mut()
            .unwrap()
            .remove("features");
        let mut d = PrivateReferenceDraft::new(scope(), &original).unwrap();
        section(&mut d, Section::Statistics);
        d.handle(d.event(Gesture::TraitAdd), &scope(), false, true)
            .unwrap();
        let id = d.traits.rows[0].id;
        d.handle(d.event(Gesture::TraitRemove(id)), &scope(), false, true)
            .unwrap();
        assert!(!d.is_dirty());
        let mut candidate = original.clone();
        d.apply_to(&scope(), &mut candidate).unwrap();
        assert_eq!(candidate, original);
        original["presentation"]["statblock"]["fieldSetVersion"] = json!(2);
        let mut unknown = PrivateReferenceDraft::new(scope(), &original).unwrap();
        section(&mut unknown, Section::Statistics);
        assert!(
            unknown
                .handle(unknown.event(Gesture::TraitAdd), &scope(), false, true)
                .is_err()
        );
    }

    #[test]
    fn traits_byte_budget_stale_blocked_reject_without_record_change() {
        let original = trait_fixture();
        let mut d = PrivateReferenceDraft::new(scope(), &original).unwrap();
        section(&mut d, Section::Statistics);
        let add = d.event(Gesture::TraitAdd);
        assert!(d.handle(add.clone(), &scope(), true, true).is_err());
        let mut other = scope();
        other.revision += 1;
        assert!(d.handle(add.clone(), &other, false, true).is_err());
        d.handle(add, &scope(), false, true).unwrap();
        let id = d.traits.rows.last().unwrap().id;
        let req = trait_request(&d, id, TraitField::Name);
        d.input_for(&req, &scope(), true).text = "é".repeat(MAX_TRAIT_NAME_BYTES);
        let mut candidate = original.clone();
        assert!(d.apply_to(&scope(), &mut candidate).is_err());
        assert_eq!(candidate, original);
    }

    #[test]
    fn trait_names_remain_single_line_and_existing_multiline_is_retained() {
        for separator in ['\r', '\n', '\u{2028}', '\u{2029}'] {
            let mut original = trait_fixture();
            original["presentation"]["statblock"]["data"]["features"]["traits"][1]["name"] =
                json!(format!("Historical{separator}multiline"));
            let mut d = PrivateReferenceDraft::new(scope(), &original).unwrap();
            section(&mut d, Section::Statistics);
            assert!(!d.traits.rows[1].supported());
            assert!(!d.traits.rows[1].removable());
            let id = d.test_add_trait();
            let name = d.test_trait_name_input(id);
            d.input_for(&name, &scope(), true).text = format!("new{separator}invalid");
            let mut candidate = original.clone();
            assert!(d.apply_to(&scope(), &mut candidate).is_err());
            assert_eq!(candidate, original);
            d.input_for(&name, &scope(), true).text = "single line".into();
            d.apply_to(&scope(), &mut candidate).unwrap();
            assert_eq!(
                candidate["presentation"]["statblock"]["data"]["features"]["traits"][1],
                original["presentation"]["statblock"]["data"]["features"]["traits"][1]
            );
        }
    }

    #[test]
    fn traits_shared_aggregate_change_limit_is_atomic() {
        let original = trait_fixture();
        let mut d = PrivateReferenceDraft::new(scope(), &original).unwrap();
        section(&mut d, Section::Statistics);
        for _ in 0..17 {
            d.handle(d.event(Gesture::TraitAdd), &scope(), false, true)
                .unwrap();
            let id = d.traits.rows.last().unwrap().id;
            let req = trait_request(&d, id, TraitField::Description);
            d.input_for(&req, &scope(), true).text = "a".repeat(MAX_TRAIT_DESCRIPTION_BYTES);
        }
        let mut candidate = original.clone();
        assert!(d.apply_to(&scope(), &mut candidate).is_err());
        assert_eq!(candidate, original);
    }

    #[test]
    fn actual_rune_trait_composition_rejects_structural_action_and_apply() {
        let mut f = ui_fixture();
        let original = trait_fixture();
        f.draft = PrivateReferenceDraft::new(scope(), &original).unwrap();
        f.draft.section = Section::Statistics;
        f.draft.use_inline_sections();
        let id = f.draft.traits.rows[0].id;
        let mut runtime = Runtime::new(f, view, (1450., 2400.), Env::new(true, 1.));
        settle(&mut runtime);
        tap(&mut runtime, &format!("ref-trait-{id}-description"));
        runtime.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
        settle(&mut runtime);
        assert!(runtime.state.draft.has_composition());
        let ev = runtime.state.draft.event(Gesture::TraitAdd);
        let current = runtime.state.scope.clone();
        assert!(
            runtime
                .state
                .draft
                .handle(ev, &current, false, true)
                .is_err()
        );
        let mut candidate = original.clone();
        assert!(
            runtime
                .state
                .draft
                .apply_to(&current, &mut candidate)
                .is_err()
        );
        assert_eq!(candidate, original);
        assert!(
            runtime
                .state
                .draft
                .retained_trait_fields()
                .any(|(_, _, preedit)| preedit == Some("未確定"))
        );
        runtime.ime(rune::Ime::Commit("確定".into()));
        settle(&mut runtime);
        assert!(!runtime.state.draft.has_composition());
        runtime
            .state
            .draft
            .apply_to(&current, &mut candidate)
            .unwrap();
    }

    #[test]
    fn actual_rune_trait_controls_edit_exact_private_candidate() {
        let mut f = ui_fixture();
        let original = trait_fixture();
        // Use the inline statistics layout so the known rows are visible
        // without unrelated optional scalar fields making the test very tall.
        f.draft = PrivateReferenceDraft::new(scope(), &original).unwrap();
        f.draft.section = Section::Statistics;
        f.draft.use_inline_sections();
        let id = f.draft.traits.rows[0].id;
        let mut runtime = Runtime::new(f, view, (1450., 2400.), Env::new(true, 1.));
        settle(&mut runtime);
        tap(&mut runtime, &format!("ref-trait-{id}-description"));
        runtime.paste(" additional private detail");
        settle(&mut runtime);
        tap(&mut runtime, "ref-trait-add");
        let new_id = runtime.state.draft.traits.rows.last().unwrap().id;
        tap(&mut runtime, &format!("ref-trait-{new_id}-name"));
        runtime.paste("Friendly guide");
        settle(&mut runtime);
        tap(&mut runtime, &format!("ref-trait-{new_id}-remove"));
        let mut candidate = original.clone();
        runtime
            .state
            .draft
            .apply_to(&runtime.state.scope, &mut candidate)
            .unwrap();
        let mut expected = original.clone();
        let actual =
            &candidate["presentation"]["statblock"]["data"]["features"]["traits"][0]["description"];
        let text = actual.as_str().unwrap();
        assert!(text.contains(" additional private detail") && text.contains("Keeps a diary"));
        expected["presentation"]["statblock"]["data"]["features"]["traits"][0]["description"] =
            actual.clone();
        assert_eq!(candidate, expected);
        assert!(runtime.state.errors.is_empty());
    }
    #[test]
    fn actual_rune_narrative_and_tagged_values_edit_only_local_draft() {
        let mut runtime = Runtime::new(ui_fixture(), view, (1450., 1500.), Env::new(true, 1.));
        settle(&mut runtime);
        tap(&mut runtime, "ref-gm-wants");
        runtime.paste("A safe place for the community");
        settle(&mut runtime);
        tap(&mut runtime, "ref-section-statblock");
        tap(&mut runtime, "ref-stat-senses");
        runtime.paste("Keen observation");
        settle(&mut runtime);
        let original = fixture();
        let mut record = original.clone();
        runtime
            .state
            .draft
            .apply_to(&runtime.state.scope, &mut record)
            .unwrap();
        assert_eq!(
            record["presentation"]["gmReference"]["wants"],
            "A safe place for the community"
        );
        assert_eq!(
            record["presentation"]["statblock"]["data"]["senses"],
            "Keen observation"
        );
        assert_eq!(
            record["presentation"]["playerDescription"],
            original["presentation"]["playerDescription"]
        );
        assert_eq!(
            record["presentation"]["statblock"]["data"]["custom"],
            original["presentation"]["statblock"]["data"]["custom"]
        );
        assert!(
            runtime.state.errors.is_empty(),
            "{:?}",
            runtime.state.errors
        );
    }
    #[test]
    fn actual_ime_composition_retains_private_reference_and_rejects_apply() {
        let mut runtime = Runtime::new(ui_fixture(), view, (1450., 1500.), Env::new(true, 1.));
        settle(&mut runtime);
        tap(&mut runtime, "ref-gm-wants");
        runtime.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
        settle(&mut runtime);
        assert!(runtime.state.draft.is_dirty() && runtime.state.draft.has_composition());
        let mut candidate = fixture();
        assert!(
            runtime
                .state
                .draft
                .apply_to(&runtime.state.scope, &mut candidate)
                .is_err()
        );
        assert_eq!(candidate, fixture());
        assert!(
            runtime
                .state
                .draft
                .retained_fields()
                .any(|(label, _, preedit)| label == "Wants" && preedit == Some("未確定"))
        );
        let scope = runtime.state.scope.clone();
        let switch = runtime
            .state
            .draft
            .event(Gesture::Section(Section::Statistics));
        assert!(
            runtime
                .state
                .draft
                .handle(switch, &scope, false, true)
                .is_err()
        );
        runtime.ime(rune::Ime::Commit("確定".into()));
        settle(&mut runtime);
        runtime
            .state
            .draft
            .apply_to(&scope, &mut candidate)
            .unwrap();
        assert_eq!(candidate["presentation"]["gmReference"]["wants"], "確定");
    }
}
