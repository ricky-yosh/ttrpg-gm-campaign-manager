//! Explicit local rehydration for exact, complete supported editor drafts.
//! This is an extension of the existing private recovery-field array, not a
//! campaign record, host command, or automatic merge/apply.
use super::*;
use crate::{item_editor::ItemRecovery, location_faction::DossierRecovery};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const LABEL: &str = "Native NPC text draft recovery v1";
const DOSSIER_LABEL: &str = "Native dossier text draft recovery v1";
const ITEM_LABEL: &str = "Native item typed draft recovery v1";
// Existing NameDraft admits a 4096-byte accepted name, then limits raw
// user input to 4096 Unicode scalar values. Intermediate values can still
// fail the ordinary Apply validation (e.g. empty or >4096 UTF-8 bytes).
const MAX_BASELINE_NAME_BYTES: usize = 4096;
const MAX_NAME_CHARS: usize = 4096;
const MAX_DESCRIPTION_BYTES: usize = 256 * 1024;
const MAX_PRIVATE_BYTES: usize = 4 * 1024 * 1024;

fn bounded_private_fields(fields: Vec<(String, String)>) -> Option<Vec<(String, String)>> {
    let encoded = serde_json::to_vec(&fields).ok()?;
    (fields.len() <= 512
        && fields.iter().all(|(label, _)| label.len() <= 512)
        && encoded.len() <= MAX_PRIVATE_BYTES)
        .then_some(fields)
}

fn complete_dossier_fields(recovery: &DossierRecovery) -> Option<Vec<(String, String)>> {
    let mut fields = recovery.review_fields()?;
    fields.push((DOSSIER_LABEL.into(), serde_json::to_string(recovery).ok()?));
    bounded_private_fields(fields)
}

fn parse_complete_dossier(fields: &[(String, String)]) -> Option<DossierRecovery> {
    if !(2..=11).contains(&fields.len()) {
        return None;
    }
    let (label, envelope) = fields.last()?;
    if label != DOSSIER_LABEL || envelope.len() > MAX_PRIVATE_BYTES {
        return None;
    }
    let parsed = serde_json::from_str(envelope).ok()?;
    (complete_dossier_fields(&parsed)?.as_slice() == fields).then_some(parsed)
}

fn complete_item_fields(recovery: &ItemRecovery) -> Option<Vec<(String, String)>> {
    let mut fields = recovery.review_fields()?;
    fields.push((ITEM_LABEL.into(), serde_json::to_string(recovery).ok()?));
    bounded_private_fields(fields)
}

fn parse_complete_item(fields: &[(String, String)]) -> Option<ItemRecovery> {
    if !(2..=512).contains(&fields.len()) {
        return None;
    }
    let (label, envelope) = fields.last()?;
    if label != ITEM_LABEL || envelope.len() > MAX_PRIVATE_BYTES {
        return None;
    }
    let parsed = serde_json::from_str(envelope).ok()?;
    (complete_item_fields(&parsed)?.as_slice() == fields).then_some(parsed)
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NpcTextDraft {
    version: u8,
    npc_id: String,
    baseline_name: String,
    baseline_description: String,
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    name_input: Option<String>,
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    description_input: Option<String>,
}

impl NpcTextDraft {
    fn valid(&self) -> bool {
        self.version == 1
            && !self.npc_id.is_empty()
            && self.npc_id.len() <= 128
            && !self.npc_id.chars().any(char::is_control)
            && self.baseline_name.len() <= MAX_BASELINE_NAME_BYTES
            && !self.baseline_name.chars().any(char::is_control)
            && self.baseline_description.len() <= MAX_DESCRIPTION_BYTES
            && (self.name_input.is_some() || self.description_input.is_some())
            && self.name_input.as_ref().is_none_or(|s| {
                s != &self.baseline_name
                    && s.chars().count() <= MAX_NAME_CHARS
                    && !s.chars().any(char::is_control)
            })
            && self
                .description_input
                .as_ref()
                .is_none_or(|s| s != &self.baseline_description && s.len() <= MAX_DESCRIPTION_BYTES)
    }

    fn complete_fields(&self) -> Option<Vec<(String, String)>> {
        if !self.valid() {
            return None;
        }
        let owner = format!("Npc {{ id: {:?} }}", self.npc_id);
        let mut fields = Vec::new();
        if let Some(value) = &self.description_input {
            fields.push((format!("{owner}: NPC player description"), value.clone()));
        }
        // Preserve a deliberately empty intermediate name as well. It is
        // still subject to ordinary field validation on a later Apply.
        if let Some(value) = &self.name_input {
            fields.push((format!("{owner}: NPC name"), value.clone()));
        }
        fields.push((LABEL.into(), serde_json::to_string(self).ok()?));
        bounded_private_fields(fields)
    }

    fn parse_complete(fields: &[(String, String)]) -> Option<Self> {
        // Unknown/mixed/partial fields stay in the existing manual-review
        // workflow. Never silently consume extra data on rehydration.
        if !(2..=3).contains(&fields.len()) {
            return None;
        }
        let (label, envelope) = fields.last()?;
        if label != LABEL || envelope.len() > MAX_PRIVATE_BYTES {
            return None;
        }
        let parsed: Self = serde_json::from_str(envelope).ok()?;
        (parsed.complete_fields()?.as_slice() == fields).then_some(parsed)
    }
}

/// Scoped to the exact recovered fork, record, workspace mount and retained
/// bytes. A stale callback cannot consume replacement review data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NpcTextRecoveryOffer {
    scope: ReferenceScope,
    generation: u64,
    fields_digest: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DossierRecoveryOffer {
    scope: DossierPageScope,
    generation: u64,
    fields_digest: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ItemRecoveryOffer {
    scope: ItemPageScope,
    generation: u64,
    fields_digest: [u8; 32],
}

impl State {
    fn selected_npc_matches_accepted(&self, npc: &NpcRecord) -> bool {
        self.loaded_editor.as_ref().is_some_and(|accepted| {
            accepted.record["id"].as_str() == Some(npc.id.as_str())
                && accepted.record["name"].as_str() == Some(npc.name.as_str())
                && accepted.record["notes"] == npc.notes
                && accepted.record["presentation"] == npc.presentation
        })
    }
    // The name and public description are ordinary app-owned text fields.
    // All other editor state, composing text, previous-host text and late
    // callbacks are excluded, falling back to the generic review collector.
    pub(super) fn capture_npc_text_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.npc_editing()
            || self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::NpcName))
            || self.session_editor.capture_dirty()
            || self.model.map_label_dirty()
            || self.model.description.is_composing()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
        {
            return None;
        }
        let scope = self.npc_reference_scope()?;
        let npc = self.selected.as_ref()?;
        let name = self.npc_name_draft.as_ref()?;
        let edit = name.edit()?;
        if name.scope != scope
            || edit.is_composing()
            || npc.id != scope.npc_id
            || !self.selected_npc_matches_accepted(npc)
        {
            return None;
        }
        let envelope = NpcTextDraft {
            version: 1,
            npc_id: npc.id.clone(),
            baseline_name: npc.name.clone(),
            baseline_description: npc.public_description().to_owned(),
            name_input: name.dirty().then(|| edit.text.clone()),
            description_input: self
                .model
                .npc_draft_dirty()
                .then(|| self.model.description.text.clone()),
        };
        envelope.complete_fields()
    }

    // Build only the hierarchy portion of the index; do not clone unrelated
    // NPC media or other owner-private records during a recovery poll.
    fn dossier_recovery_index(&self, recovery: &DossierRecovery) -> Option<DossierIndex> {
        if !recovery.has_parent_change() {
            return None;
        }
        let campaign = self.campaign.as_ref()?;
        Some(DossierIndex {
            locations: campaign.locations.clone(),
            archived_locations: campaign
                .locations
                .iter()
                .filter(|record| campaign.is_archived("location", &record.id))
                .map(|record| record.id.clone())
                .collect(),
            ..Default::default()
        })
    }

    pub(super) fn capture_dossier_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.dossier_editing()
            || self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::Dossier))
            || self.session_editor.capture_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
            || self.artwork_editor.guard().is_some()
        {
            return None;
        }
        let scope = self.dossier_page_scope()?;
        let accepted = self.loaded_editor.as_ref()?;
        let recovery = self.dossier.capture_recovery(&accepted.record)?;
        if recovery.kind() != scope.kind
            || recovery.id() != scope.id
            || !recovery.parent_allowed(self.dossier_recovery_index(&recovery).as_ref())
        {
            return None;
        }
        complete_dossier_fields(&recovery)
    }

    pub(super) fn capture_item_recovery(&self) -> Option<Vec<(String, String)>> {
        if !self.item_editing()
            || self.record_editor_dirty_excluding(Some(RecoveryEditorExclusion::Item))
            || self.stale_item_editor.is_dirty()
            || self.session_editor.capture_dirty()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || !self.retired_host_texts.is_empty()
            || self.recovery_draft.is_some()
            || self.editor_conflict.is_some()
            || self.artwork_editor.guard().is_some()
        {
            return None;
        }
        let scope = self.item_page_scope()?;
        let accepted = self.loaded_editor.as_ref()?;
        let recovery = self
            .item_editor
            .capture_recovery(&accepted.record, accepted.item_fields.as_ref()?)?;
        if recovery.id() != scope.id {
            return None;
        }
        complete_item_fields(&recovery)
    }

    fn recovered_text_context_eligible(&self) -> bool {
        if self.shell_mode != shell::Mode::Gm
            || self.busy()
            || self.dialog_pending()
            || self.failed
            || self.stop_requested
            || self.reconciling
            || self.reconcile_required.is_some()
            || self.editor_conflict.is_some()
            || self.recovery_draft.is_some()
            || self.draft_transition.is_some()
            || self.model.pending.is_some()
            || self.model.pending_workspace.is_some()
            || self.show_recovery
            || self.settings.is_some()
            || self.palette.is_some()
            || self.show_keyboard_help
            || self.tab_drag_active()
            || self.dock_gesture.is_some()
            || self.display_pointer.is_some()
            || self.sidebar_drag.is_some()
            || self.scroll_pending()
            || self.model.pending_resize.is_some()
            || self.model.pending_camera.is_some()
            || self
                .active_map
                .as_ref()
                .is_some_and(|map| map.canvas.gesture_active())
            || self
                .camera_queue
                .as_ref()
                .is_some_and(|q| q.remaining(Instant::now()).is_some())
            || self.active_path.is_some()
            || !self.campaign_dirty
            || self.model.workspace.as_ref().is_none_or(|w| w.persisted)
            || self.model.active()
            || self.player_window.is_some()
            || self.model.npc_draft_dirty()
            || self.model.map_label_dirty()
            || self.external_dirty()
            || self.stale_description.is_composing()
            || !self.stale_description.text.is_empty()
            || self.npc_edit_scope.is_some()
            || self.dossier_edit_scope.is_some()
            || self.item_edit_scope.is_some()
            || self.thread_edit_scope.is_some()
            || self.inventory_edit_scope.is_some()
            || self.session_editor.editing()
        {
            return false;
        }
        let Some(campaign) = self.campaign.as_ref() else {
            return false;
        };
        if self.recovered_review_campaign.as_ref() != Some(&campaign.id) {
            return false;
        }
        self.presenter.as_ref().is_some_and(|presenter| {
            presenter.campaign_id == campaign.id
                && presenter.status == Playback::Stopped
                && presenter.live_selection == (StageSelection::Blank {})
                && presenter.next_selection == (StageSelection::Blank {})
                && presenter.live == PublicFrame::Base(crate::client::PublicBaseFrame::Blank {})
                && presenter.next == PublicFrame::Base(crate::client::PublicBaseFrame::Blank {})
        })
    }

    fn eligible_npc_text_recovery(&self) -> Option<(NpcTextRecoveryOffer, NpcTextDraft)> {
        if !self.recovered_text_context_eligible() {
            return None;
        }
        let envelope = NpcTextDraft::parse_complete(&self.retired_host_texts)?;
        let scope = self.npc_reference_scope()?;
        let selected = self.selected.as_ref()?;
        let name = self.npc_name_draft.as_ref()?;
        if selected.id != envelope.npc_id
            || selected.id != scope.npc_id
            || selected.name != envelope.baseline_name
            || selected.public_description() != envelope.baseline_description
            || name.scope != scope
            || name.edit()?.text != selected.name
            || !self.selected_npc_matches_accepted(selected)
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            NpcTextRecoveryOffer {
                scope,
                generation: self.editor_generation,
                fields_digest,
            },
            envelope,
        ))
    }

    pub(crate) fn npc_text_recovery_offer(&self) -> Option<NpcTextRecoveryOffer> {
        self.eligible_npc_text_recovery().map(|(offer, _)| offer)
    }

    pub(crate) fn is_npc_text_recovery_metadata(label: &str) -> bool {
        label == LABEL
    }

    fn eligible_dossier_recovery(&self) -> Option<(DossierRecoveryOffer, DossierRecovery)> {
        if !self.recovered_text_context_eligible() || self.artwork_editor.guard().is_some() {
            return None;
        }
        let recovery = parse_complete_dossier(&self.retired_host_texts)?;
        let scope = self.dossier_page_scope()?;
        let accepted = self.loaded_editor.as_ref()?;
        if recovery.kind() != scope.kind
            || recovery.id() != scope.id
            || !self.dossier.can_restore_recovery(
                &recovery,
                &accepted.record,
                self.dossier_recovery_index(&recovery).as_ref(),
            )
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            DossierRecoveryOffer {
                scope,
                generation: self.editor_generation,
                fields_digest,
            },
            recovery,
        ))
    }

    pub(crate) fn dossier_recovery_offer(&self) -> Option<DossierRecoveryOffer> {
        self.eligible_dossier_recovery().map(|(offer, _)| offer)
    }

    pub(crate) fn is_dossier_recovery_metadata(label: &str) -> bool {
        label == DOSSIER_LABEL
    }

    pub(crate) fn restore_dossier_draft(&mut self, expected: &DossierRecoveryOffer) {
        let Some((offer, recovery)) = self.eligible_dossier_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        let index = self.dossier_recovery_index(&recovery);
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        // Ordinary Edit creates a new scoped draft incarnation. Revalidate
        // all local fields and parent against that newly mounted clean draft.
        self.begin_dossier_edit(&offer.scope);
        let restored = self.dossier_editing()
            && self.loaded_editor.as_ref().is_some_and(|accepted| {
                self.dossier
                    .restore_local_recovery(&recovery, &accepted.record, index.as_ref())
            });
        if !restored {
            self.dossier_edit_scope = None;
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            return;
        }
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "Dossier draft restored locally. Review and Apply or Cancel; Save remains separate."
                .into();
    }

    fn eligible_item_recovery(&self) -> Option<(ItemRecoveryOffer, ItemRecovery)> {
        if !self.recovered_text_context_eligible()
            || self.stale_item_editor.is_dirty()
            || self.artwork_editor.guard().is_some()
        {
            return None;
        }
        let recovery = parse_complete_item(&self.retired_host_texts)?;
        let scope = self.item_page_scope()?;
        let accepted = self.loaded_editor.as_ref()?;
        if recovery.id() != scope.id
            || !self.item_editor.can_restore_recovery(
                &recovery,
                &accepted.record,
                accepted.item_fields.as_ref()?,
            )
        {
            return None;
        }
        let fields_digest =
            Sha256::digest(serde_json::to_vec(&self.retired_host_texts).ok()?).into();
        Some((
            ItemRecoveryOffer {
                scope,
                generation: self.editor_generation,
                fields_digest,
            },
            recovery,
        ))
    }

    pub(crate) fn item_recovery_offer(&self) -> Option<ItemRecoveryOffer> {
        self.eligible_item_recovery().map(|(offer, _)| offer)
    }

    pub(crate) fn is_item_recovery_metadata(label: &str) -> bool {
        label == ITEM_LABEL
    }

    pub(crate) fn restore_item_draft(&mut self, expected: &ItemRecoveryOffer) {
        let Some((offer, recovery)) = self.eligible_item_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        self.begin_item_edit(&offer.scope);
        let restored = self.item_editing()
            && self.loaded_editor.as_ref().is_some_and(|accepted| {
                accepted.item_fields.as_ref().is_some_and(|definitions| {
                    self.item_editor.restore_local_recovery(
                        &recovery,
                        &accepted.record,
                        definitions,
                    )
                })
            });
        if !restored {
            self.item_edit_scope = None;
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            return;
        }
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "Item draft restored locally. Review and Apply or Cancel; Save remains separate."
                .into();
    }

    pub(crate) fn restore_npc_text_draft(&mut self, expected: &NpcTextRecoveryOffer) {
        let Some((offer, envelope)) = self.eligible_npc_text_recovery() else {
            return;
        };
        if &offer != expected {
            return;
        }
        // The normal Edit gate intentionally blocks retained review fields.
        // Temporarily remove only this strictly validated complete review;
        // if another local Edit guard rejects, retain the exact original
        // review bytes and leave the owner unchanged.
        let retained = std::mem::take(&mut self.retired_host_texts);
        let campaign = self.recovered_review_campaign.take();
        self.begin_npc_edit(&offer.scope);
        if !self.npc_editing() {
            self.retired_host_texts = retained;
            self.recovered_review_campaign = campaign;
            return;
        }
        if let Some(name) = envelope.name_input {
            // Existence and exact owner were checked above. Fail closed if
            // a future Edit transition ever invalidates that input.
            let Some(edit) = self.npc_name_draft.as_mut().and_then(NameDraft::edit_mut) else {
                self.npc_edit_scope = None;
                self.retired_host_texts = retained;
                self.recovered_review_campaign = campaign;
                return;
            };
            edit.replace_text(name);
        }
        if let Some(description) = envelope.description_input {
            self.model.description.replace_text(description);
        }
        self.model.external_draft_dirty = self.external_dirty();
        self.model.status =
            "NPC text draft restored locally. Review and Apply or Cancel; Save remains separate."
                .into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> NpcTextDraft {
        NpcTextDraft {
            version: 1,
            npc_id: "literal id".into(),
            baseline_name: "Accepted".into(),
            baseline_description: "Existing".into(),
            name_input: Some("  New  ".into()),
            description_input: Some("Line 1\nLine 2".into()),
        }
    }

    #[test]
    fn typed_recovery_requires_exact_complete_canonical_array() {
        let draft = example();
        let fields = draft.complete_fields().unwrap();
        assert_eq!(NpcTextDraft::parse_complete(&fields), Some(draft));
        let mut reordered = fields.clone();
        reordered.swap(0, 1);
        let mut duplicate = fields.clone();
        duplicate[0] = duplicate[1].clone();
        let mut unknown = fields.clone();
        unknown[2].1.pop();
        unknown[2].1.push_str(",\"unknown\":true}");
        let mut absent = fields.clone();
        absent[2].1 = absent[2].1.replace(",\"nameInput\":\"  New  \"", "");
        let mut altered = fields.clone();
        altered[0].1 = "different local text".into();
        for malformed in [
            reordered,
            duplicate,
            unknown,
            absent,
            altered,
            fields[1..].to_vec(),
        ] {
            assert!(NpcTextDraft::parse_complete(&malformed).is_none());
        }
    }

    #[test]
    fn typed_recovery_rejects_excessive_fields_and_serialized_budget() {
        let mut draft = example();
        draft.description_input = Some("x".repeat(MAX_DESCRIPTION_BYTES + 1));
        assert!(draft.complete_fields().is_none());
        draft.description_input = Some("\0".repeat(MAX_DESCRIPTION_BYTES));
        draft.baseline_description = "\x01".repeat(MAX_DESCRIPTION_BYTES);
        assert!(draft.valid());
        assert!(
            draft.complete_fields().is_none(),
            "JSON escaping exceeds private budget"
        );
        draft = example();
        draft.name_input = Some("x".repeat(MAX_NAME_CHARS + 1));
        assert!(draft.complete_fields().is_none());
    }

    #[test]
    fn dossier_recovery_requires_canonical_complete_fields_with_closed_kind_and_parent() {
        let recovery: DossierRecovery = serde_json::from_value(serde_json::json!({
            "version":1,"kind":"location","id":"harbor",
            "fields":[
                {"field":"name","baseline":"Harbor","input":"New"},
                {"field":"gmNotes","baseline":"Private","input":"PRIVATE new"}
            ],
            "parent":{"baseline":null,"input":"city"}
        }))
        .unwrap();
        let fields = complete_dossier_fields(&recovery).unwrap();
        assert_eq!(parse_complete_dossier(&fields), Some(recovery));
        let mut duplicate = fields.clone();
        duplicate[0] = duplicate[1].clone();
        let mut reordered = fields.clone();
        reordered.swap(0, 1);
        let mut changed = fields.clone();
        changed[1].1 = "mismatch".into();
        let mut unknown = fields.clone();
        unknown[3].1 = unknown[3].1.replace("\"gmNotes\"", "\"arbitrary\"");
        let mut missing_parent = fields.clone();
        missing_parent[3].1 = missing_parent[3].1.replace("\"baseline\":null,", "");
        for malformed in [
            duplicate,
            reordered,
            changed,
            unknown,
            missing_parent,
            fields[1..].to_vec(),
        ] {
            assert!(parse_complete_dossier(&malformed).is_none());
        }
    }

    #[test]
    fn item_recovery_requires_exact_closed_typed_review_and_presence() {
        let recovery: ItemRecovery = serde_json::from_value(serde_json::json!({
            "version":1,"id":"item","metadata":[{"field":"name","baseline":"Old","input":"New"}],
            "properties":[
                {"id":"missing","label":"Missing text","definitionSha256":"0".repeat(64),
                 "accepted":{"presence":"missing"},"buffer":{"kind":"text","set":true,"input":""}},
                {"id":"choice","label":"Choice","definitionSha256":"1".repeat(64),
                 "accepted":{"presence":"present","value":null},"buffer":{"kind":"choice","set":true,"optionId":"opt"}}
            ]
        })).unwrap();
        let fields = complete_item_fields(&recovery).unwrap();
        assert_eq!(parse_complete_item(&fields), Some(recovery));
        let mut reordered = fields.clone();
        reordered.swap(0, 1);
        let mut changed = fields.clone();
        changed[1].1 = "forged value".into();
        let mut missing_option = fields.clone();
        missing_option[3].1 = missing_option[3].1.replace(",\"optionId\":\"opt\"", "");
        let mut unknown_value = fields.clone();
        unknown_value[3].1 = unknown_value[3]
            .1
            .replace("\"presence\":\"missing\"", "\"presence\":\"unknown\"");
        for invalid in [
            reordered,
            changed,
            missing_option,
            unknown_value,
            fields[..3].to_vec(),
        ] {
            assert!(parse_complete_item(&invalid).is_none());
        }
        assert!(bounded_private_fields(vec![("x".into(), "y".into()); 513]).is_none());
    }
}
