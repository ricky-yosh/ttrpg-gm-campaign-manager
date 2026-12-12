//! One explicit new child Location draft, scoped to an accepted parent.
//! Creating accepts one private authoring mutation; never saves or stages it.
use super::*;
use rune::{El, InputBudget, TextStyle, col, color::hex, row, text_input};
use rune_kit::Kit;

const MAX_NAME_BYTES: usize = 4096;

fn name_field() -> TextEdit {
    TextEdit::new("").with_input_budget(InputBudget::chars(MAX_NAME_BYTES))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Scope {
    parent: DossierPageScope,
    epoch: u64,
}

pub(super) struct Draft {
    scope: Scope,
    name: TextEdit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Submission {
    scope: Scope,
    raw_name: String,
}

impl Draft {
    fn submission(&self) -> Result<Submission, String> {
        if self.name.is_composing() {
            return Err("Finish composing the child Location name first.".into());
        }
        if !valid_name(&self.name.text) {
            return Err(
                "Enter a nonempty single-line child Location name (at most 4096 UTF-8 bytes)."
                    .into(),
            );
        }
        Ok(Submission {
            scope: self.scope.clone(),
            raw_name: self.name.text.clone(),
        })
    }
}

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= MAX_NAME_BYTES && !name.chars().any(char::is_control)
}

impl Submission {
    fn matches_allocated(
        &self,
        prior: &[crate::location_faction::LocationSummary],
        receipt: &EditorRecord,
    ) -> bool {
        let Some(id) = receipt.record["id"].as_str().filter(|id| {
            !id.trim().is_empty() && id.len() <= 4096 && !id.chars().any(char::is_control)
        }) else {
            return false;
        };
        self.scope.parent.kind == DossierKind::Location
            && valid_name(&self.raw_name)
            && Some(receipt.revision) == self.scope.parent.revision.checked_add(1)
            && !prior.iter().any(|record| record.id == id)
            && receipt.record
                == serde_json::json!({
                    "id": id, "name": self.raw_name.trim(), "parentId": self.scope.parent.id,
                    "associatedNpcs": [], "associatedFactions": [], "locationType": "",
                    "tags": [], "partyKnowledge": "unknown", "banner": null,
                    "gmReference": {"atmosphere": "", "background": "", "currentSituation": "", "secrets": ""},
                    "image": null, "publicDescription": "", "gmNotes": ""
                })
    }

    fn matches_registry(
        &self,
        prior: &[crate::location_faction::LocationSummary],
        current: &[crate::location_faction::LocationSummary],
        id: &str,
    ) -> bool {
        current.len() == prior.len() + 1
            && prior.iter().zip(current).all(|(old, new)| {
                old.id == new.id && old.name == new.name && old.parent_id == new.parent_id
            })
            && current.last().is_some_and(|child| {
                child.id == id
                    && child.name == self.raw_name.trim()
                    && child.parent_id.as_deref() == Some(self.scope.parent.id.as_str())
            })
    }
}

impl Model {
    pub(super) fn create_child_location(&mut self, submission: Submission) -> Result<(), String> {
        let owner = &submission.scope.parent;
        let campaign = self
            .campaign
            .as_ref()
            .filter(|c| {
                c.id == owner.campaign_id
                    && !c.is_archived("location", &owner.id)
                    && c.locations.iter().filter(|r| r.id == owner.id).count() == 1
            })
            .ok_or("Accepted child Location parent unavailable.")?;
        let target = EditorTarget::Dossier {
            kind: DossierKind::Location,
            id: owner.id.clone(),
        };
        let accepted = self
            .editor_record
            .as_ref()
            .filter(|r| {
                r.target == target
                    && r.campaign_id == owner.campaign_id
                    && r.revision == owner.revision
                    && r.record["id"].as_str() == Some(&owner.id)
            })
            .ok_or("Accepted child Location parent record unavailable.")?;
        if owner.kind != DossierKind::Location
            || !valid_name(&submission.raw_name)
            || self.revision != owner.revision
            || self.active_path != owner.path
            || self.focused_editor_target().as_ref() != Some(&target)
            || self.workspace.as_ref().and_then(|w| {
                Some((
                    w.state.active_layout,
                    w.state.working.focused_pane,
                    w.focused_tab()?.id,
                ))
            }) != Some(owner.mount)
            || self.npc_draft_dirty()
            || self.map_label_dirty()
            || self.pending.is_some()
            || self.pending_workspace.is_some()
        {
            return Err("Child Location draft parent or mount changed.".into());
        }
        let prior = campaign.locations.clone();
        let parent_raw = accepted.record.clone();
        // Read the exact current parent independently before allocating an ID.
        let current = self.host()?.dossier(DossierKind::Location, &owner.id)?;
        if current.revision != owner.revision || current.record != parent_raw {
            return Err("Accepted parent changed; no child created.".into());
        }
        let receipt = self.host()?.create_child_location(
            &owner.id,
            submission.raw_name.trim(),
            owner.revision,
        )?;
        if !submission.matches_allocated(&prior, &receipt) {
            self.host()?
                .require_reconcile("location.create child acknowledgement");
            return Err("Child creation acknowledgement differed; reconcile without retry.".into());
        }
        let child_id = receipt.record["id"]
            .as_str()
            .expect("validated identity")
            .to_owned();
        self.revision = receipt.revision;
        self.campaign_dirty = true;
        let refresh = (|| {
            let child = self.host()?.dossier(DossierKind::Location, &child_id)?;
            let parent = self.host()?.dossier(DossierKind::Location, &owner.id)?;
            if child.revision != receipt.revision
                || child.record != receipt.record
                || parent.revision != receipt.revision
                || parent.record != parent_raw
            {
                return Err("Created child or unchanged parent exact readback differed.".to_owned());
            }
            let snapshot = self.host()?.inspect()?;
            if snapshot.revision != receipt.revision
                || snapshot.path != owner.path
                || !snapshot.dirty
                || !snapshot.campaign.as_ref().is_some_and(|c| {
                    c.id == owner.campaign_id
                        && !c.is_archived("location", &child_id)
                        && !c.is_archived("location", &owner.id)
                        && submission.matches_registry(&prior, &c.locations, &child_id)
                })
            {
                return Err("Created child hierarchy refresh differed.".into());
            }
            self.accept_snapshot(snapshot, false);
            self.sync_editor_focus()?;
            self.refresh_record_controls()?;
            if !self.editor_record.as_ref().is_some_and(|r| {
                r.target == target && r.revision == receipt.revision && r.record == parent_raw
            }) {
                return Err("Created child parent mount changed during refresh.".into());
            }
            Ok(())
        })();
        if let Err(error) = refresh {
            self.host()?
                .require_reconcile("location.create child readback");
            return Err(format!(
                "Child created; refresh incomplete: {error}. Reconcile without retry."
            ));
        }
        self.external_draft_dirty = false;
        self.child_location_created = Some(submission);
        self.status = "Child Location created privately in the working campaign. Save separately; no publication.".into();
        Ok(())
    }
}

impl State {
    pub(super) fn child_location_dirty(&self) -> bool {
        self.child_location_draft.is_some() || self.detached_child_name_dirty()
    }

    pub(super) fn detached_child_name_dirty(&self) -> bool {
        !self.stale_child_location_name.text.is_empty()
            || self.stale_child_location_name.is_composing()
    }

    pub(super) fn child_parent_matches(&self, record: Option<&AcceptedEditor>) -> bool {
        self.child_location_draft.as_ref().is_none_or(|draft| {
            record
                .and_then(|r| self.dossier_scope_for_record(r))
                .as_ref()
                == Some(&draft.scope.parent)
        })
    }

    pub(super) fn clear_child_location(&mut self) {
        self.child_location_draft = None;
        self.stale_child_location_name = name_field();
        self.child_location_epoch = self.child_location_epoch.wrapping_add(1);
    }

    pub(super) fn initial_child_location_name() -> TextEdit {
        name_field()
    }

    pub(super) fn adopt_child_location(&mut self, submission: Submission) -> Result<(), String> {
        if self.detached_child_name_dirty()
            || self
                .child_location_draft
                .as_ref()
                .and_then(|draft| draft.submission().ok())
                .as_ref()
                != Some(&submission)
        {
            return Err("Child Location created, but the local draft changed while awaiting acknowledgement. Copy or discard; never create again without reconciliation.".into());
        }
        self.clear_child_location();
        Ok(())
    }

    pub(super) fn child_location_retained_fields(
        &self,
    ) -> impl Iterator<Item = (&str, &str, Option<&str>)> {
        self.child_location_draft
            .iter()
            .flat_map(|draft| {
                [
                    (
                        "New child Location parent ID",
                        draft.scope.parent.id.as_str(),
                        None,
                    ),
                    (
                        "New child Location name",
                        draft.name.text.as_str(),
                        draft.name.preedit().map(|(s, _)| s),
                    ),
                ]
            })
            .chain(
                std::iter::once((
                    "Detached child Location name",
                    self.stale_child_location_name.text.as_str(),
                    self.stale_child_location_name.preedit().map(|(s, _)| s),
                ))
                .filter(|(_, s, p)| !s.is_empty() || p.is_some()),
            )
    }

    fn child_scope_current(&self, scope: &Scope) -> bool {
        self.dossier_page_scope().as_ref() == Some(&scope.parent)
            && self
                .child_location_draft
                .as_ref()
                .is_some_and(|d| &d.scope == scope)
    }

    fn open_child_location(&mut self, owner: &DossierPageScope) {
        if !self.local_edit_entry_allowed()
            || self.dossier_editing()
            || self.dossier_page_scope().as_ref() != Some(owner)
            || owner.kind != DossierKind::Location
            || self.child_location_dirty()
        {
            return;
        }
        self.child_location_epoch = self.child_location_epoch.wrapping_add(1);
        self.child_location_draft = Some(Draft {
            scope: Scope {
                parent: owner.clone(),
                epoch: self.child_location_epoch,
            },
            name: name_field(),
        });
        self.editor_generation = self.editor_generation.wrapping_add(1);
    }

    fn child_location_name_input(&mut self, scope: &Scope) -> &mut TextEdit {
        self.editor_generation = self.editor_generation.wrapping_add(1);
        if !self.workspace_input_blocked() && self.child_scope_current(scope) {
            return &mut self.child_location_draft.as_mut().unwrap().name;
        }
        &mut self.stale_child_location_name
    }

    fn cancel_child_location(&mut self, scope: &Scope) {
        if !self.blocked() && self.child_scope_current(scope) {
            self.clear_child_location();
            self.editor_generation = self.editor_generation.wrapping_add(1);
            self.model.external_draft_dirty = self.external_dirty();
            self.model.status = "New child Location draft discarded; no record created.".into();
        }
    }

    fn other_child_location_draft_dirty(&self) -> bool {
        self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::ChildLocation))
            || self.session_editor.capture_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
    }

    fn confirm_child_location(&mut self, scope: &Scope) {
        if self.blocked()
            || !self.child_scope_current(scope)
            || self.detached_child_name_dirty()
            || self.other_child_location_draft_dirty()
        {
            return;
        }
        match self.child_location_draft.as_ref().unwrap().submission() {
            Ok(submission) => self.report(move |m| m.create_child_location(submission)),
            Err(error) => self.model.status = error,
        }
    }

    pub(crate) fn child_location_view(&self, kit: &Kit, owner: &DossierPageScope) -> El {
        let mut panel = col().key("location-child-create").w_full().gap(4.);
        if let Some(draft) = self
            .child_location_draft
            .as_ref()
            .filter(|d| &d.scope.parent == owner)
        {
            let scope = draft.scope.clone();
            let create = scope.clone();
            let cancel = scope.clone();
            let accepted_name = self
                .loaded_editor
                .as_ref()
                .and_then(|r| r.record["name"].as_str())
                .unwrap_or("");
            let name = text_input(&draft.name, TextStyle::new(14., 400.))
                .key("location-child-name")
                .label("New child Location name")
                .single_line()
                .w_full()
                .min_h(30.)
                .padding(6.)
                .radius(4.)
                .fill(hex("#263239").unwrap())
                .border(1., hex("#52686e").unwrap())
                .color(hex("#eee7da").unwrap())
                .max_len(MAX_NAME_BYTES)
                .on_edit(move |s: &mut State| s.child_location_name_input(&scope));
            return panel
                .child(crate::muted(format!(
                    "New child under {accepted_name} · Parent ID {}",
                    owner.id
                )))
                .child(if self.workspace_input_blocked() {
                    name.inert()
                } else {
                    name
                })
                .child(
                    row()
                        .gap(4.)
                        .child(
                            crate::action_button(
                                kit,
                                "location-child-confirm",
                                "Create child",
                                true,
                                move |s| s.confirm_child_location(&create),
                            )
                            .disabled(
                                self.blocked()
                                    || draft.submission().is_err()
                                    || self.detached_child_name_dirty()
                                    || self.other_child_location_draft_dirty(),
                            ),
                        )
                        .child(
                            crate::action_button(
                                kit,
                                "location-child-cancel",
                                "Cancel",
                                false,
                                move |s| s.cancel_child_location(&cancel),
                            )
                            .disabled(self.blocked()),
                        ),
                );
        }
        let owner = owner.clone();
        panel = panel.child(
            crate::action_button(
                kit,
                "location-child-add",
                "Add location…",
                false,
                move |s| s.open_child_location(&owner),
            )
            .disabled(
                !self.local_edit_entry_allowed()
                    || self.dossier_editing()
                    || self.child_location_dirty(),
            ),
        );
        panel
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owner() -> DossierPageScope {
        DossierPageScope {
            host_generation: 1,
            mode_generation: 1,
            path: None,
            campaign_id: "synthetic".into(),
            revision: 7,
            kind: DossierKind::Location,
            id: "parent-a".into(),
            mount: (1, 2, 3),
            editor_epoch: 1,
        }
    }

    #[test]
    fn child_creation_requires_exact_parent_new_identity_default_private_record() {
        let scope = Scope {
            parent: owner(),
            epoch: 1,
        };
        let mut draft = Draft {
            scope,
            name: name_field(),
        };
        assert!(draft.submission().is_err());
        draft.name.replace_text("  Child  ");
        let submission = draft.submission().unwrap();
        let prior: Vec<crate::location_faction::LocationSummary> =
            serde_json::from_value(serde_json::json!([
                {"id":"parent-a","name":"Duplicate","parentId":null},
                {"id":"parent-b","name":"Duplicate","parentId":null},
            ]))
            .unwrap();
        let raw = serde_json::json!({
            "id":"child","name":"Child","parentId":"parent-a","associatedNpcs":[],
            "associatedFactions":[],"locationType":"","tags":[],"partyKnowledge":"unknown",
            "banner":null,"gmReference":{"atmosphere":"","background":"","currentSituation":"","secrets":""},
            "image":null,"publicDescription":"","gmNotes":""
        });
        let mut receipt = EditorRecord {
            revision: 8,
            record: raw,
            item_fields: None,
        };
        assert!(submission.matches_allocated(&prior, &receipt));
        receipt.record["parentId"] = serde_json::json!("parent-b");
        assert!(!submission.matches_allocated(&prior, &receipt));
        receipt.record["parentId"] = serde_json::json!("parent-a");
        receipt.record["id"] = serde_json::json!("parent-b");
        assert!(!submission.matches_allocated(&prior, &receipt));
        receipt.record["id"] = serde_json::json!("child");
        receipt.record["partyKnowledge"] = serde_json::json!("known");
        assert!(!submission.matches_allocated(&prior, &receipt));
        let current: Vec<crate::location_faction::LocationSummary> =
            serde_json::from_value(serde_json::json!([
                {"id":"parent-a","name":"Duplicate","parentId":null},
                {"id":"parent-b","name":"Duplicate","parentId":null},
                {"id":"child","name":"Child","parentId":"parent-a"},
            ]))
            .unwrap();
        assert!(submission.matches_registry(&prior, &current, "child"));
        let mut wrong = current.clone();
        wrong[2].parent_id = Some("parent-b".into());
        assert!(!submission.matches_registry(&prior, &wrong, "child"));
    }
    #[test]
    fn child_location_form_is_one_guarded_draft_then_one_exact_host_create() {
        let mut model = Model::connect();
        model.campaign_name = TextEdit::new("Synthetic child location");
        model.request_new().unwrap();
        model
            .create_dossier(DossierKind::Location, "Duplicate place".into())
            .unwrap();
        model.refresh_record_controls().unwrap();
        let parent = model.editor_record.as_ref().unwrap().record.clone();
        let parent_id = parent["id"].as_str().unwrap().to_owned();
        let mut ui = State::new();
        ui.starting = false;
        ui.model = model;
        ui.sync_editors(false).unwrap();
        let owner = ui.dossier_page_scope().unwrap();
        ui.open_child_location(&owner);
        let first = ui.child_location_draft.as_ref().unwrap().scope.clone();
        assert!(ui.draft_dirty() && ui.candidate_editor().is_err());
        ui.begin_dossier_edit(&owner);
        assert!(!ui.dossier_editing());
        ui.child_location_name_input(&first)
            .replace_text("Cancel this child");
        let revision = ui.revision;
        ui.cancel_child_location(&first);
        assert!(!ui.draft_dirty() && ui.revision == revision);
        assert_eq!(ui.campaign.as_ref().unwrap().locations.len(), 1);
        // A delayed input from the old form cannot enter another record.
        ui.child_location_name_input(&first)
            .replace_text("Detached old child");
        assert!(ui.detect_late_dossier());
        assert!(
            ui.retained_dossier_fields()
                .any(|(_, value, _)| value == "Detached old child")
        );
        ui.discard_external_draft();
        assert!(!ui.draft_dirty());
        let owner = ui.dossier_page_scope().unwrap();
        ui.open_child_location(&owner);
        let scope = ui.child_location_draft.as_ref().unwrap().scope.clone();
        assert_ne!(scope, first);
        ui.child_location_name_input(&scope)
            .replace_text("  Exact child  ");
        let submission = ui
            .child_location_draft
            .as_ref()
            .unwrap()
            .submission()
            .unwrap();
        let mut stale = submission.clone();
        stale.raw_name = "Wrong local".into();
        assert!(ui.adopt_child_location(stale).is_err());
        assert!(ui.draft_dirty());
        ui.model.create_child_location(submission.clone()).unwrap();
        let receipt = ui.model.child_location_created.take().unwrap();
        assert_eq!(receipt, submission);
        ui.adopt_child_location(receipt).unwrap();
        ui.sync_editors(false).unwrap();
        assert!(!ui.draft_dirty() && ui.campaign_dirty);
        assert_eq!(ui.revision, revision + 1);
        assert_eq!(ui.model.editor_record.as_ref().unwrap().record, parent);
        let campaign = ui.campaign.as_ref().unwrap();
        assert_eq!(campaign.locations.len(), 2);
        let child = &campaign.locations[1];
        assert_eq!(child.name, "Exact child");
        assert_eq!(child.parent_id.as_deref(), Some(parent_id.as_str()));
        assert_eq!(
            ui.model.focused_editor_target().unwrap().id(),
            Some(parent_id.as_str())
        );
    }
}
