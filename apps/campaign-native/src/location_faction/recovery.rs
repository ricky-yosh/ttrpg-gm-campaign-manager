//! Closed local-only dossier recovery. Never replay candidate authoring JSON
//! or import artwork paths from a recovery file.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TextChange {
    field: Field,
    baseline: String,
    input: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ParentChange {
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    baseline: Option<String>,
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    input: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DossierRecovery {
    version: u8,
    kind: DossierKind,
    id: String,
    fields: Vec<TextChange>,
    #[serde(deserialize_with = "Option::<ParentChange>::deserialize")]
    parent: Option<ParentChange>,
}

fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= 128 && !id.chars().any(char::is_control)
}

fn rank(kind: DossierKind, field: Field) -> Option<usize> {
    match field {
        Field::Name => Some(0),
        Field::PublicDescription => Some(3),
        Field::GmNotes => Some(4),
        _ if kind != DossierKind::Location => None,
        Field::LocationType => Some(1),
        Field::Tags => Some(2),
        Field::Atmosphere => Some(5),
        Field::Background => Some(6),
        Field::CurrentSituation => Some(7),
        Field::Secrets => Some(8),
    }
}

impl DossierRecovery {
    pub(crate) fn kind(&self) -> DossierKind {
        self.kind
    }
    pub(crate) fn id(&self) -> &str {
        &self.id
    }
    pub(crate) fn has_parent_change(&self) -> bool {
        self.parent.is_some()
    }
    fn valid(&self) -> bool {
        if self.version != 1
            || !valid_id(&self.id)
            || self.fields.len() > 9
            || (self.fields.is_empty() && self.parent.is_none())
            || self.parent.as_ref().is_some_and(|parent| {
                self.kind != DossierKind::Location
                    || parent.baseline == parent.input
                    || parent.baseline.as_deref().is_some_and(|id| !valid_id(id))
                    || parent.input.as_deref().is_some_and(|id| !valid_id(id))
            })
        {
            return false;
        }
        let mut previous = None;
        for change in &self.fields {
            let Some(order) = rank(self.kind, change.field) else {
                return false;
            };
            if previous.is_some_and(|prior| prior >= order)
                || change.baseline == change.input
                || change.baseline.chars().count() > MAX_FIELD_CHARS
                || change.input.chars().count() > MAX_FIELD_CHARS
            {
                return false;
            }
            previous = Some(order);
        }
        true
    }

    /// Same literal labels as the ordinary GM text-review path; the parent
    /// choice uses a distinct label and the exact ID, or explicit top-level.
    pub(crate) fn review_fields(&self) -> Option<Vec<(String, String)>> {
        if !self.valid() {
            return None;
        }
        let owner = format!("Dossier {{ kind: {:?}, id: {:?} }}", self.kind, self.id);
        let mut fields: Vec<_> = self
            .fields
            .iter()
            .map(|change| {
                (
                    format!("{owner}: {}", change.field.label()),
                    change.input.clone(),
                )
            })
            .collect();
        if let Some(parent) = &self.parent {
            fields.push((
                format!("{owner}: Dossier parent choice"),
                parent.input.clone().unwrap_or_else(|| "Top level".into()),
            ));
        }
        Some(fields)
    }

    pub(crate) fn parent_allowed(&self, index: Option<&DossierIndex>) -> bool {
        let Some(parent) = &self.parent else {
            return true;
        };
        let Some(index) = index else {
            return false;
        };
        // Reject ambiguous registries and any missing, archived or cyclic
        // old/new parent. A repair of a malformed legacy ancestry remains
        // available for explicit copy/review, not typed rehydration.
        let mut seen = HashSet::new();
        if !index
            .locations
            .iter()
            .all(|record| seen.insert(record.id.as_str()))
            || !index
                .locations
                .iter()
                .any(|record| record.id == self.id && record.parent_id == parent.baseline)
            || index.archived_locations.contains(&self.id)
        {
            return false;
        }
        [&parent.baseline, &parent.input].into_iter().all(|value| {
            value
                .as_deref()
                .is_none_or(|id| index.can_parent(&self.id, id))
        })
    }
}

impl DossierEditor {
    pub(crate) fn capture_recovery(&self, accepted: &Value) -> Option<DossierRecovery> {
        let draft = self.draft.as_ref()?;
        if self.detached_dirty()
            || self.has_composition()
            || !draft.artwork.is_empty()
            || &draft.original != accepted
            || !draft.dirty()
        {
            return None;
        }
        let recovery = DossierRecovery {
            version: 1,
            kind: draft.kind,
            id: draft.id.clone(),
            fields: draft
                .fields
                .iter()
                .filter(|field| field.dirty())
                .map(|field| TextChange {
                    field: field.field,
                    baseline: field.original.clone(),
                    input: field.edit.text.clone(),
                })
                .collect(),
            parent: (draft.parent != draft.original_parent).then(|| ParentChange {
                baseline: draft.original_parent.clone(),
                input: draft.parent.clone(),
            }),
        };
        recovery.valid().then_some(recovery)
    }

    pub(crate) fn can_restore_recovery(
        &self,
        recovery: &DossierRecovery,
        accepted: &Value,
        index: Option<&DossierIndex>,
    ) -> bool {
        self.draft.as_ref().is_some_and(|draft| {
            recovery.valid()
                && !self.is_dirty()
                && draft.kind == recovery.kind
                && draft.id == recovery.id
                && &draft.original == accepted
                && recovery.parent_allowed(index)
                && recovery
                    .parent
                    .as_ref()
                    .is_none_or(|parent| draft.original_parent == parent.baseline)
                && recovery.fields.iter().all(|change| {
                    draft.fields.iter().any(|field| {
                        field.field == change.field
                            && field.editable
                            && field.original == change.baseline
                            && field.edit.text == field.original
                    })
                })
        })
    }

    pub(crate) fn restore_local_recovery(
        &mut self,
        recovery: &DossierRecovery,
        accepted: &Value,
        index: Option<&DossierIndex>,
    ) -> bool {
        // Validate every field and parent before touching the first buffer.
        if !self.can_restore_recovery(recovery, accepted, index) {
            return false;
        }
        let Some(draft) = self.draft.as_mut() else {
            return false;
        };
        for field in &mut draft.fields {
            if let Some(change) = recovery.fields.iter().find(|c| c.field == field.field) {
                field.edit.replace_text(change.input.clone());
            }
        }
        if let Some(parent) = &recovery.parent {
            draft.parent = parent.input.clone();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location() -> Value {
        json!({
            "id":"harbor","name":"Harbor","parentId":"city","locationType":"Port",
            "tags":["old","multi\nline","old"],"publicDescription":"Public place",
            "gmNotes":"Private clue","gmReference":{"secrets":"Old secret","opaque":[0,false]},
            "image":{"type":"img","url":"assets/private.webp"},"banner":null,
            "associatedNpcs":[],"associatedFactions":[],"future":{"retain":true}
        })
    }

    fn parents() -> DossierIndex {
        serde_json::from_value(json!({"locations":[
            {"id":"world","name":"World","parentId":null},
            {"id":"city","name":"City","parentId":"world"},
            {"id":"harbor","name":"Harbor","parentId":"city"},
            {"id":"descendant","name":"Descendant","parentId":"harbor"}
        ]}))
        .unwrap()
    }

    fn opened(kind: DossierKind, accepted: &Value) -> DossierEditor {
        let mut editor = DossierEditor::default();
        editor
            .open("campaign".into(), 7, kind, accepted.clone())
            .unwrap();
        editor
    }

    fn edit(editor: &mut DossierEditor, field: Field, text: &str) {
        let epoch = editor.epoch().unwrap();
        editor.input_for(epoch, field).replace_text(text);
    }

    #[test]
    fn dossier_recovery_restores_exact_raw_location_fields_and_parent_locally() {
        let accepted = location();
        let index = parents();
        let mut source = opened(DossierKind::Location, &accepted);
        edit(&mut source, Field::Name, "  New Harbor  ");
        edit(&mut source, Field::Tags, "  alpha  \n\nbeta");
        edit(&mut source, Field::GmNotes, "PRIVATE local clue");
        edit(&mut source, Field::Secrets, "PRIVATE local secret");
        let epoch = source.epoch().unwrap();
        source.choose_parent(epoch, Some("world".into()));
        let recovery = source.capture_recovery(&accepted).unwrap();
        assert!(recovery.parent_allowed(Some(&index)));
        let labels = recovery.review_fields().unwrap();
        assert_eq!(labels.len(), 5);
        assert_eq!(labels[0].1, "  New Harbor  ");
        assert_eq!(labels[1].1, "  alpha  \n\nbeta");
        assert_eq!(labels[2].1, "PRIVATE local clue");
        assert_eq!(labels[3].1, "PRIVATE local secret");
        assert_eq!(labels[4].1, "world");
        assert!(
            !serde_json::to_string(&recovery)
                .unwrap()
                .contains("assets/private.webp")
        );
        let mut restored = opened(DossierKind::Location, &accepted);
        assert!(restored.restore_local_recovery(&recovery, &accepted, Some(&index)));
        assert_eq!(restored.capture_recovery(&accepted), Some(recovery));
        let proposal = restored.candidate("campaign", 7).unwrap();
        assert_eq!(proposal.original, accepted);
        assert_eq!(
            proposal.record,
            source.candidate("campaign", 7).unwrap().record
        );
        assert_eq!(proposal.record["tags"], json!(["alpha", "beta"]));
        assert_eq!(proposal.record["parentId"], "world");
        assert_eq!(
            proposal.record["gmReference"]["opaque"],
            accepted["gmReference"]["opaque"]
        );
        assert_eq!(proposal.record["image"], accepted["image"]);
        assert_eq!(proposal.record["future"], accepted["future"]);
        restored.discard();
        assert!(!restored.is_dirty());
        assert_eq!(restored.candidate("campaign", 7).unwrap().record, accepted);
    }

    #[test]
    fn dossier_recovery_rejects_invalid_owner_parent_mixed_and_dirty_contexts() {
        let accepted = location();
        let index = parents();
        let mut source = opened(DossierKind::Location, &accepted);
        edit(&mut source, Field::Name, "Changed");
        let epoch = source.epoch().unwrap();
        source.choose_parent(epoch, Some("world".into()));
        let recovery = source.capture_recovery(&accepted).unwrap();
        let mut target = opened(DossierKind::Location, &accepted);
        let mut malformed = recovery.clone();
        malformed.fields.push(malformed.fields[0].clone());
        assert!(!target.restore_local_recovery(&malformed, &accepted, Some(&index)));
        let mut wrong_baseline = recovery.clone();
        wrong_baseline.fields[0].baseline = "not accepted".into();
        assert!(!target.restore_local_recovery(&wrong_baseline, &accepted, Some(&index)));
        let mut wrong_owner = recovery.clone();
        wrong_owner.id = "other".into();
        assert!(!target.restore_local_recovery(&wrong_owner, &accepted, Some(&index)));
        for invalid in ["descendant", "harbor", "missing"] {
            let mut wrong = recovery.clone();
            wrong.parent.as_mut().unwrap().input = Some(invalid.into());
            assert!(!target.restore_local_recovery(&wrong, &accepted, Some(&index)));
        }
        let mut changed_registry = index.clone();
        changed_registry.locations[2].parent_id = None;
        assert!(!target.restore_local_recovery(&recovery, &accepted, Some(&changed_registry)));
        let mut archived = index.clone();
        archived.archived_locations.insert("world".into());
        assert!(!target.restore_local_recovery(&recovery, &accepted, Some(&archived)));
        let mut duplicate = index.clone();
        duplicate.locations.push(index.locations[0].clone());
        assert!(!target.restore_local_recovery(&recovery, &accepted, Some(&duplicate)));
        assert!(!target.is_dirty(), "rejections leave all fields unchanged");
        edit(&mut target, Field::GmNotes, "Other pending text");
        assert!(!target.restore_local_recovery(&recovery, &accepted, Some(&index)));
        source.stale_input.replace_text("Detached previous text");
        assert!(source.capture_recovery(&accepted).is_none());
        source.stale_input.replace_text("");
        source.draft.as_mut().unwrap().artwork.push((
            crate::artwork_editor::Slot::LocationBanner,
            Value::Null,
            None,
        ));
        assert!(source.capture_recovery(&accepted).is_none());
    }

    #[test]
    fn dossier_recovery_preserves_faction_text_but_not_other_kind_fields() {
        let faction = json!({"id":"f","name":"Faction","description":"Public",
            "gmNotes":"Private","structure":[{"id":"opaque node"}],"future":{"retain":false}});
        let mut source = opened(DossierKind::Faction, &faction);
        edit(&mut source, Field::Name, "");
        edit(&mut source, Field::PublicDescription, "New public");
        edit(&mut source, Field::GmNotes, "PRIVATE retained");
        let recovery = source.capture_recovery(&faction).unwrap();
        let mut target = opened(DossierKind::Faction, &faction);
        assert!(target.restore_local_recovery(&recovery, &faction, None));
        assert!(
            target.candidate("campaign", 7).is_err(),
            "empty raw name remains invalid for Apply"
        );
        assert_eq!(target.capture_recovery(&faction), Some(recovery.clone()));
        target.discard();
        let mut wrong = recovery.clone();
        wrong.fields.push(TextChange {
            field: Field::Secrets,
            baseline: "".into(),
            input: "forged".into(),
        });
        assert!(!target.restore_local_recovery(&wrong, &faction, None));
        wrong = recovery;
        wrong.parent = Some(ParentChange {
            baseline: None,
            input: Some("world".into()),
        });
        assert!(!target.restore_local_recovery(&wrong, &faction, Some(&parents())));
    }
}
