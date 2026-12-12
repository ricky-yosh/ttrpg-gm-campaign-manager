//! Closed local-only Item recovery. Existing custom field definitions are
//! matched exactly; unfinished/staged definitions and artwork stay review-only.
use super::*;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MetadataChange {
    field: Metadata,
    baseline: String,
    input: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "presence", rename_all = "camelCase", deny_unknown_fields)]
enum AcceptedValue {
    Missing {},
    Present { value: Value },
}
impl AcceptedValue {
    fn from_original(original: &Option<Value>) -> Self {
        original
            .as_ref()
            .map_or(Self::Missing {}, |value| Self::Present {
                value: value.clone(),
            })
    }
    fn value(&self) -> Option<&Value> {
        match self {
            Self::Missing {} => None,
            Self::Present { value } => Some(value),
        }
    }
    fn matches(&self, original: &Option<Value>) -> bool {
        self.value() == original.as_ref()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum PropertyBuffer {
    Text {
        set: bool,
        input: String,
    },
    Number {
        set: bool,
        input: String,
    },
    Checkbox {
        set: bool,
        value: bool,
    },
    Choice {
        set: bool,
        #[serde(
            rename = "optionId",
            deserialize_with = "Option::<String>::deserialize"
        )]
        option_id: Option<String>,
    },
}
impl PropertyBuffer {
    fn kind(&self) -> FieldKind {
        match self {
            Self::Text { .. } => FieldKind::Text,
            Self::Number { .. } => FieldKind::Number,
            Self::Checkbox { .. } => FieldKind::Checkbox,
            Self::Choice { .. } => FieldKind::Choice,
        }
    }
    fn is_set(&self) -> bool {
        match self {
            Self::Text { set, .. }
            | Self::Number { set, .. }
            | Self::Checkbox { set, .. }
            | Self::Choice { set, .. } => *set,
        }
    }
    fn baseline(kind: FieldKind, original: Option<&Value>) -> Option<Self> {
        let original = original.filter(|value| !value.is_null());
        let set = original.is_some();
        Some(match kind {
            FieldKind::Text => Self::Text {
                set,
                input: match original {
                    Some(v) => v.as_str()?.into(),
                    None => String::new(),
                },
            },
            FieldKind::Number => Self::Number {
                set,
                input: match original {
                    Some(v) if v.is_number() && v.as_f64().is_some_and(f64::is_finite) => {
                        v.to_string()
                    }
                    Some(_) => return None,
                    None => String::new(),
                },
            },
            FieldKind::Checkbox => Self::Checkbox {
                set,
                value: match original {
                    Some(v) => v.as_bool()?,
                    None => false,
                },
            },
            FieldKind::Choice => Self::Choice {
                set,
                option_id: match original {
                    Some(v) => Some(v.as_str()?.into()),
                    None => None,
                },
            },
        })
    }
    fn current(property: &Property) -> Self {
        match property.definition.kind {
            FieldKind::Text => Self::Text {
                set: property.set,
                input: property.text.edit.text.clone(),
            },
            FieldKind::Number => Self::Number {
                set: property.set,
                input: property.text.edit.text.clone(),
            },
            FieldKind::Checkbox => Self::Checkbox {
                set: property.set,
                value: property.checkbox,
            },
            FieldKind::Choice => Self::Choice {
                set: property.set,
                option_id: property.choice.clone(),
            },
        }
    }
    fn valid(&self) -> bool {
        match self {
            Self::Text { input, .. } | Self::Number { input, .. } => {
                input.chars().count() <= MAX_CHARS
            }
            Self::Checkbox { .. } => true,
            Self::Choice { option_id, .. } => option_id.as_deref().is_none_or(valid_id),
        }
    }
    fn raw_review(&self) -> String {
        match self {
            Self::Text { input, .. } | Self::Number { input, .. } => input.clone(),
            Self::Checkbox { value, .. } => value.to_string(),
            Self::Choice { option_id, .. } => option_id.clone().unwrap_or_default(),
        }
    }
    // Identical to Property::dirty for committed non-composing local buffers.
    // A dormant unset buffer may differ and is still retained if another
    // semantic edit made this one owner draft dirty.
    fn semantic_dirty(&self, baseline: &Self) -> bool {
        self.is_set() != baseline.is_set() || (self.is_set() && self != baseline)
    }
    fn restore(&self, property: &mut Property) {
        property.set = self.is_set();
        match self {
            Self::Text { input, .. } | Self::Number { input, .. } => {
                property.text.edit.replace_text(input.clone());
            }
            Self::Checkbox { value, .. } => property.checkbox = *value,
            Self::Choice { option_id, .. } => property.choice = option_id.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PropertyChange {
    id: String,
    label: String,
    definition_sha256: String,
    accepted: AcceptedValue,
    buffer: PropertyBuffer,
}
impl PropertyChange {
    fn baseline(&self) -> Option<PropertyBuffer> {
        PropertyBuffer::baseline(self.buffer.kind(), self.accepted.value())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ItemRecovery {
    version: u8,
    id: String,
    metadata: Vec<MetadataChange>,
    properties: Vec<PropertyChange>,
}

fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= 128 && !id.chars().any(char::is_control)
}
fn digest(definition: &Definition) -> Option<String> {
    Some(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(definition).ok()?)
    ))
}
fn digest_valid(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn metadata_rank(field: Metadata) -> usize {
    match field {
        Metadata::Name => 0,
        Metadata::Description => 1,
        Metadata::GmNotes => 2,
    }
}
fn metadata_label(field: Metadata) -> &'static str {
    match field {
        Metadata::Name => "Item name",
        Metadata::Description => "Description",
        Metadata::GmNotes => "Private GM notes",
    }
}
fn metadata_fields(draft: &Draft) -> [(Metadata, &FieldText); 3] {
    [
        (Metadata::Name, &draft.name),
        (Metadata::Description, &draft.description),
        (Metadata::GmNotes, &draft.gm_notes),
    ]
}
impl ItemRecovery {
    pub(crate) fn id(&self) -> &str {
        &self.id
    }
    fn valid(&self) -> bool {
        if self.version != 1
            || !valid_id(&self.id)
            || self.metadata.len() > 3
            || self.properties.len() > MAX_FIELDS
        {
            return false;
        }
        let mut previous = None;
        for m in &self.metadata {
            let rank = metadata_rank(m.field);
            if previous.is_some_and(|p| p >= rank)
                || m.baseline == m.input
                || m.baseline.chars().count() > MAX_CHARS
                || m.input.chars().count() > MAX_CHARS
            {
                return false;
            }
            previous = Some(rank);
        }
        let mut dirty = !self.metadata.is_empty();
        let mut ids = HashSet::new();
        for p in &self.properties {
            let Some(baseline) = p.baseline() else {
                return false;
            };
            if !valid_id(&p.id)
                || p.label.trim().is_empty()
                || p.label.len() > 512
                || !ids.insert(&p.id)
                || !digest_valid(&p.definition_sha256)
                || !p.buffer.valid()
                || !baseline.valid()
                || baseline == p.buffer
            {
                return false;
            }
            dirty |= p.buffer.semantic_dirty(&baseline);
        }
        dirty
    }
    pub(crate) fn review_fields(&self) -> Option<Vec<(String, String)>> {
        if !self.valid() {
            return None;
        }
        let owner = format!("Item {{ id: {:?} }}", self.id);
        let mut fields: Vec<_> = self
            .metadata
            .iter()
            .map(|change| {
                (
                    format!("{owner}: {}", metadata_label(change.field)),
                    change.input.clone(),
                )
            })
            .collect();
        for p in &self.properties {
            let label = format!("{owner}: {} ({})", p.label, p.id);
            let raw = p.buffer.raw_review();
            let set = p.buffer.is_set();
            fields.push((
                label.clone(),
                if set { raw.clone() } else { "Unset".into() },
            ));
            if !set {
                // The dormant input is meaningful if the user enables the
                // value again after restoring, even when the accepted value is unset.
                fields.push((format!("{label} (retained while unset)"), raw));
            }
        }
        Some(fields)
    }
}

impl ItemEditor {
    #[cfg(test)]
    pub(crate) fn test_recovery_name_input(&mut self, epoch: u64) -> &mut TextEdit {
        self.metadata(epoch, Metadata::Name)
    }

    pub(crate) fn capture_recovery(
        &self,
        accepted: &Value,
        definitions: &Value,
    ) -> Option<ItemRecovery> {
        let draft = self.draft.as_ref()?;
        if self.detached_dirty()
            || draft.has_composition()
            || draft.builder.dirty()
            || draft.properties.iter().any(|p| p.staged)
            || &draft.original != accepted
            || &draft.accepted_fields != definitions
            || !draft.dirty()
        {
            return None;
        }
        let metadata = metadata_fields(draft)
            .into_iter()
            .filter(|(_, f)| f.dirty())
            .map(|(field, f)| MetadataChange {
                field,
                baseline: f.original.clone(),
                input: f.edit.text.clone(),
            })
            .collect();
        let mut properties = Vec::new();
        for p in &draft.properties {
            // Oversized accepted literal text is read-only and its mounted
            // empty buffer is not an edit. A changed noneditable state cannot
            // qualify for this complete local envelope.
            if matches!(p.definition.kind, FieldKind::Text | FieldKind::Number) && !p.text.editable
            {
                if p.dirty() {
                    return None;
                }
                continue;
            }
            let buffer = PropertyBuffer::current(p);
            let baseline = PropertyBuffer::baseline(p.definition.kind, p.original.as_ref())?;
            if buffer == baseline {
                continue;
            }
            properties.push(PropertyChange {
                id: p.definition.id.clone(),
                label: p.definition.label.clone(),
                definition_sha256: digest(&p.definition)?,
                accepted: AcceptedValue::from_original(&p.original),
                buffer,
            });
        }
        let recovery = ItemRecovery {
            version: 1,
            id: draft.id.clone(),
            metadata,
            properties,
        };
        recovery.valid().then_some(recovery)
    }

    pub(crate) fn can_restore_recovery(
        &self,
        recovery: &ItemRecovery,
        accepted: &Value,
        definitions: &Value,
    ) -> bool {
        let Some(draft) = self.draft.as_ref() else {
            return false;
        };
        if !recovery.valid()
            || self.is_dirty()
            || draft.id != recovery.id
            || &draft.original != accepted
            || &draft.accepted_fields != definitions
        {
            return false;
        }
        if !recovery.metadata.iter().all(|change| {
            metadata_fields(draft).into_iter().any(|(field, current)| {
                field == change.field
                    && current.editable
                    && current.original == change.baseline
                    && current.edit.text == current.original
            })
        }) {
            return false;
        }
        // Require the exact accepted definition ordering and identity; never
        // match by a duplicate display label or silently infer a typed value.
        let mut previous = None;
        for change in &recovery.properties {
            let Some((index, property)) = draft
                .properties
                .iter()
                .enumerate()
                .find(|(_, p)| p.definition.id == change.id)
            else {
                return false;
            };
            let Some(baseline) = change.baseline() else {
                return false;
            };
            if previous.is_some_and(|p| p >= index)
                || property.staged
                || property.definition.kind != change.buffer.kind()
                || property.definition.label != change.label
                || digest(&property.definition).as_deref()
                    != Some(change.definition_sha256.as_str())
                || !change.accepted.matches(&property.original)
                || PropertyBuffer::current(property) != baseline
                || (matches!(change.buffer.kind(), FieldKind::Text | FieldKind::Number)
                    && !property.text.editable)
                || matches!(&change.buffer,PropertyBuffer::Choice{option_id:Some(id),..}
                    if !property.definition.options.iter().any(|option| &option.id == id))
            {
                return false;
            }
            previous = Some(index);
        }
        true
    }

    pub(crate) fn restore_local_recovery(
        &mut self,
        recovery: &ItemRecovery,
        accepted: &Value,
        definitions: &Value,
    ) -> bool {
        if !self.can_restore_recovery(recovery, accepted, definitions) {
            return false;
        }
        let Some(draft) = self.draft.as_mut() else {
            return false;
        };
        for change in &recovery.metadata {
            let field = match change.field {
                Metadata::Name => &mut draft.name,
                Metadata::Description => &mut draft.description,
                Metadata::GmNotes => &mut draft.gm_notes,
            };
            field.edit.replace_text(change.input.clone());
        }
        for property in &mut draft.properties {
            if let Some(change) = recovery
                .properties
                .iter()
                .find(|c| c.id == property.definition.id)
            {
                change.buffer.restore(property);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn definitions() -> Value {
        json!([
            {"id":"cost","label":"Cost","kind":"number","options":[]},
            {"id":"charged","label":"Charged","kind":"checkbox","options":[]},
            {"id":"quality","label":"Quality","kind":"choice","options":[{"id":"plain","label":"Plain"},{"id":"fine","label":"Fine"}]},
            {"id":"inscription","label":"Inscription","kind":"text","options":[]},
            {"id":"optional","label":"Optional","kind":"text","options":[]},
            {"id":"null-value","label":"Null value","kind":"text","options":[]},
            {"id":"dormant","label":"Dormant","kind":"text","options":[]}
        ])
    }
    fn accepted() -> Value {
        json!({"id":"item","name":"Item","description":"Original","gmNotes":"PRIVATE saved",
            "image":{"type":"img","url":"assets/private.webp"},
            "values":{"cost":5,"charged":true,"quality":"plain","inscription":"Old inscription","null-value":null},
            "future":{"opaque":[0,false,null]}})
    }
    fn opened() -> ItemEditor {
        let mut editor = ItemEditor::default();
        editor
            .open("campaign".into(), 7, accepted(), definitions())
            .unwrap();
        editor
    }
    fn property<'a>(editor: &'a mut ItemEditor, id: &str) -> &'a mut Property {
        let epoch = editor.epoch().unwrap();
        editor.property(epoch, id).unwrap()
    }

    #[test]
    fn item_recovery_preserves_typed_set_unset_dormant_and_invalid_intermediate_inputs() {
        let mut source = opened();
        let epoch = source.epoch().unwrap();
        source
            .metadata(epoch, Metadata::Name)
            .replace_text("  Recovered item  ");
        source
            .metadata(epoch, Metadata::GmNotes)
            .replace_text("PRIVATE unsaved");
        property(&mut source, "cost").text.edit.replace_text("1e");
        property(&mut source, "charged").checkbox = false;
        property(&mut source, "quality").choice = Some("fine".into());
        property(&mut source, "inscription")
            .text
            .edit
            .replace_text("Retain hidden inscription");
        property(&mut source, "inscription").set_value(false);
        property(&mut source, "optional").set_value(true);
        property(&mut source, "null-value").set_value(true);
        property(&mut source, "dormant").set_value(true);
        property(&mut source, "dormant")
            .text
            .edit
            .replace_text("Retain latent input");
        property(&mut source, "dormant").set_value(false);
        assert!(!property(&mut source, "dormant").dirty());
        let recovery = source
            .capture_recovery(&accepted(), &definitions())
            .unwrap();
        assert_eq!(recovery.properties.len(), 7);
        let optional = recovery
            .properties
            .iter()
            .find(|p| p.id == "optional")
            .unwrap();
        let null = recovery
            .properties
            .iter()
            .find(|p| p.id == "null-value")
            .unwrap();
        assert_eq!(optional.accepted, AcceptedValue::Missing {});
        assert_eq!(null.accepted, AcceptedValue::Present { value: Value::Null });
        assert!(
            !serde_json::to_string(&recovery)
                .unwrap()
                .contains("assets/private.webp")
        );
        let mut restored = opened();
        assert!(restored.restore_local_recovery(&recovery, &accepted(), &definitions()));
        assert_eq!(
            restored.capture_recovery(&accepted(), &definitions()),
            Some(recovery)
        );
        assert!(
            restored.candidate("campaign", 7).is_err(),
            "invalid raw number remains invalid until ordinary Apply"
        );
        assert!(
            !property(&mut restored, "inscription").set && !property(&mut restored, "dormant").set
        );
        property(&mut restored, "dormant").set_value(true);
        assert_eq!(
            property(&mut restored, "dormant").text.edit.text,
            "Retain latent input"
        );
        property(&mut restored, "dormant").set_value(false);
        property(&mut restored, "cost").text.edit.replace_text("0");
        property(&mut source, "cost").text.edit.replace_text("0");
        let proposal = restored.candidate("campaign", 7).unwrap();
        assert_eq!(proposal.item, source.candidate("campaign", 7).unwrap().item);
        assert_eq!(
            proposal.item["values"],
            json!({"cost":0,"charged":false,"quality":"fine","optional":"","null-value":""})
        );
        assert_eq!(proposal.item["name"], "Recovered item");
        assert_eq!(proposal.item["gmNotes"], "PRIVATE unsaved");
        assert_eq!(proposal.item["image"], accepted()["image"]);
        assert_eq!(proposal.item["future"], accepted()["future"]);
        assert!(proposal.new_fields.is_empty());
        restored.discard();
        assert!(!restored.is_dirty());
        assert_eq!(restored.candidate("campaign", 7).unwrap().item, accepted());
    }

    #[test]
    fn item_recovery_rejects_definition_baseline_kind_order_and_mixed_builder() {
        let mut source = opened();
        property(&mut source, "charged").checkbox = false;
        property(&mut source, "quality").choice = Some("fine".into());
        property(&mut source, "optional").set_value(true);
        let recovery = source
            .capture_recovery(&accepted(), &definitions())
            .unwrap();
        let mut target = opened();
        let mut bad = recovery.clone();
        bad.properties[0].definition_sha256 = "0".repeat(64);
        assert!(!target.restore_local_recovery(&bad, &accepted(), &definitions()));
        bad = recovery.clone();
        bad.properties.swap(0, 1);
        assert!(!target.restore_local_recovery(&bad, &accepted(), &definitions()));
        bad = recovery.clone();
        bad.properties.push(bad.properties[0].clone());
        assert!(!target.restore_local_recovery(&bad, &accepted(), &definitions()));
        bad = recovery.clone();
        bad.properties
            .iter_mut()
            .find(|p| p.id == "optional")
            .unwrap()
            .accepted = AcceptedValue::Present { value: Value::Null };
        assert!(!target.restore_local_recovery(&bad, &accepted(), &definitions()));
        bad = recovery.clone();
        bad.properties
            .iter_mut()
            .find(|p| p.id == "quality")
            .unwrap()
            .buffer = PropertyBuffer::Choice {
            set: true,
            option_id: Some("unknown".into()),
        };
        assert!(!target.restore_local_recovery(&bad, &accepted(), &definitions()));
        bad = recovery.clone();
        bad.properties[0].buffer = PropertyBuffer::Number {
            set: true,
            input: "0".into(),
        };
        assert!(!target.restore_local_recovery(&bad, &accepted(), &definitions()));
        assert!(!target.is_dirty());
        source
            .draft
            .as_mut()
            .unwrap()
            .builder
            .label
            .replace_text("Unfinished field");
        assert!(
            source
                .capture_recovery(&accepted(), &definitions())
                .is_none()
        );
        source
            .draft
            .as_mut()
            .unwrap()
            .builder
            .label
            .replace_text("");
        source.draft.as_mut().unwrap().properties[0].staged = true;
        assert!(
            source
                .capture_recovery(&accepted(), &definitions())
                .is_none()
        );
    }

    #[test]
    fn item_recovery_manual_fallback_retains_dormant_raw_buffers_and_unset_state() {
        let mut editor = opened();
        property(&mut editor, "dormant").set_value(true);
        property(&mut editor, "dormant")
            .text
            .edit
            .replace_text("PRIVATE dormant text");
        property(&mut editor, "dormant").set_value(false);
        assert!(
            !editor.is_dirty(),
            "dormant-only state remains semantically clean"
        );
        // An unfinished builder disqualifies typed restore, but must not
        // silently omit hidden local buffers from manual recovery review.
        editor
            .draft
            .as_mut()
            .unwrap()
            .builder
            .label
            .replace_text("Unfinished field");
        property(&mut editor, "inscription")
            .text
            .edit
            .replace_text("PRIVATE hidden inscription");
        property(&mut editor, "inscription").set_value(false);
        property(&mut editor, "charged").checkbox = false;
        property(&mut editor, "charged").set_value(false);
        property(&mut editor, "quality").choice = Some("fine".into());
        property(&mut editor, "quality").set_value(false);
        assert!(
            editor
                .capture_recovery(&accepted(), &definitions())
                .is_none()
        );
        let rows = editor.retained_fields();
        for (label, raw) in [
            ("Dormant (dormant)", "PRIVATE dormant text"),
            ("Inscription (inscription)", "PRIVATE hidden inscription"),
            ("Charged (charged)", "false"),
            ("Quality (quality)", "fine"),
        ] {
            assert!(
                rows.iter()
                    .any(|(l, v, p)| l == label && v == "Unset" && p.is_none())
            );
            let retained = format!("{label} (retained while unset)");
            assert!(
                rows.iter()
                    .any(|(l, v, p)| l == &retained && v == raw && p.is_none())
            );
        }
        assert!(
            rows.iter()
                .any(|(l, v, _)| l == "New field label" && v == "Unfinished field")
        );
        assert!(editor.candidate("campaign", 7).is_err());
    }
}
