//! GM-only story thread draft. A "player reminder" is prose for the GM to
//! read/paraphrase; it is never a Presenter selection or public payload here.
//! The host's raw accepted thread remains authoritative, including all links
//! and unsupported Plate nodes. Apply constructs a revision-checked candidate.

use crate::{
    rich_notes::{NotePath, RichNoteDocument},
    rich_notes_view::{OwnerActions, RichNotesEditor, accepted_document_view, rich_notes_view},
    thread_origin_view::{OriginCatalog, OriginDraft, OriginInspection, OriginScope, origin_view},
};
use rune::{El, InputBudget, TextEdit, col, color::hex, row, text, text_input, tok::type_};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

const MAX_FIELD_CHARS: usize = 16_384;
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Idea,
    Active,
    OnHold,
    Resolved,
}

impl Status {
    fn parse(value: &Value) -> Result<Self, String> {
        match value.as_str() {
            Some("idea") => Ok(Self::Idea),
            Some("active") => Ok(Self::Active),
            Some("onHold") => Ok(Self::OnHold),
            Some("resolved") => Ok(Self::Resolved),
            _ => Err("Unrecognized story thread status.".into()),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Idea => "idea",
            Self::Active => "active",
            Self::OnHold => "onHold",
            Self::Resolved => "resolved",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Idea => "Idea",
            Self::Active => "Active",
            Self::OnHold => "On hold",
            Self::Resolved => "Resolved",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Link {
    target_id: String,
    label: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct ThreadLinkTarget {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct ThreadLinkIndex {
    pub npcs: Vec<ThreadLinkTarget>,
    pub locations: Vec<ThreadLinkTarget>,
    pub factions: Vec<ThreadLinkTarget>,
    #[serde(skip)]
    pub origin_catalog: Option<Arc<OriginCatalog>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Title,
    Reminder,
    Origin,
    SourceLabel,
}

impl Field {
    fn json_key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Reminder => "playerReminder",
            Self::Origin => "origin",
            Self::SourceLabel => "sourceLabel",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Reminder => "player-reminder",
            Self::Origin => "origin",
            Self::SourceLabel => "source-label",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Reminder => "Player reminder (GM-only read-aloud reference)",
            Self::Origin => "How it started",
            Self::SourceLabel => "Source label",
        }
    }

    fn multiline(self) -> bool {
        matches!(self, Self::Reminder | Self::Origin)
    }
}

struct FieldDraft {
    field: Field,
    original: String,
    edit: TextEdit,
    editable: bool,
}

impl FieldDraft {
    fn new(field: Field, original: String) -> Self {
        let editable = original.chars().count() <= MAX_FIELD_CHARS;
        let edit = TextEdit::new(if editable { &original } else { "" })
            .with_input_budget(InputBudget::chars(MAX_FIELD_CHARS));
        Self {
            field,
            original,
            edit,
            editable,
        }
    }

    fn value(&self) -> &str {
        if self.editable {
            &self.edit.text
        } else {
            &self.original
        }
    }

    fn dirty(&self) -> bool {
        self.editable && (self.edit.text != self.original || self.edit.is_composing())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) enum NoteSection {
    #[serde(rename = "currentSituation")]
    Current,
    #[serde(rename = "gmPossibilities")]
    Possibilities,
}

impl NoteSection {
    pub(crate) fn json_key(self) -> &'static str {
        match self {
            Self::Current => "currentSituation",
            Self::Possibilities => "gmPossibilities",
        }
    }

    pub(crate) fn recovery_label(self) -> &'static str {
        match self {
            Self::Current => "Where things stand note leaf",
            Self::Possibilities => "GM possibilities note leaf",
        }
    }
}

/// One exact existing private literal leaf, never a materialized document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ThreadNoteLeafInput {
    pub section: NoteSection,
    pub path: NotePath,
    pub baseline: String,
    pub text: String,
}

struct ThreadDraft {
    epoch: u64,
    campaign_id: String,
    revision: u64,
    id: String,
    original: Value,
    origin_ref: OriginDraft,
    status: Status,
    original_status: Status,
    fields: Vec<FieldDraft>,
    current: RichNotesEditor,
    possibilities: RichNotesEditor,
    people: Vec<Link>,
    locations: Vec<Link>,
    factions: Vec<Link>,
}

impl ThreadDraft {
    fn new(campaign_id: String, revision: u64, original: Value) -> Result<Self, String> {
        if campaign_id.trim().is_empty() || !original.is_object() {
            return Err("Expected an accepted campaign and story thread dossier.".into());
        }
        let id = required_text(&original, "id")?;
        if id.trim().is_empty() || required_text(&original, "title")?.trim().is_empty() {
            return Err("Story threads need a stable ID and nonempty title.".into());
        }
        let status = Status::parse(&original["status"])?;
        let mut fields = Vec::new();
        for field in [
            Field::Title,
            Field::Reminder,
            Field::Origin,
            Field::SourceLabel,
        ] {
            fields.push(FieldDraft::new(
                field,
                required_text(&original, field.json_key())?,
            ));
        }
        let note = |section: NoteSection| {
            let key = section.json_key();
            RichNoteDocument::from_value(original[key].clone())
                .map(RichNotesEditor::new)
                .map_err(|error| {
                    format!("Invalid {key}: {error}. Original note has not been changed.")
                })
        };
        let current = note(NoteSection::Current)?;
        let possibilities = note(NoteSection::Possibilities)?;
        let people = links(&original, "people")?;
        let locations = links(&original, "locations")?;
        let factions = links(&original, "factions")?;
        let epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
        let origin_ref = OriginDraft::new(
            OriginScope {
                campaign_id: campaign_id.clone(),
                thread_id: id.clone(),
                revision,
                epoch,
            },
            &original,
        )?;
        Ok(Self {
            epoch,
            origin_ref,
            campaign_id,
            revision,
            id,
            original,
            status,
            original_status: status,
            fields,
            current,
            possibilities,
            people,
            locations,
            factions,
        })
    }

    fn notes(&self, section: NoteSection) -> &RichNotesEditor {
        match section {
            NoteSection::Current => &self.current,
            NoteSection::Possibilities => &self.possibilities,
        }
    }

    fn notes_mut(&mut self, section: NoteSection) -> &mut RichNotesEditor {
        match section {
            NoteSection::Current => &mut self.current,
            NoteSection::Possibilities => &mut self.possibilities,
        }
    }

    fn dirty(&self) -> bool {
        self.status != self.original_status
            || self.fields.iter().any(FieldDraft::dirty)
            || self.current.is_dirty()
            || self.possibilities.is_dirty()
            || self.origin_ref.is_dirty()
    }

    fn candidate(&self) -> Result<ThreadSubmission, String> {
        if self.fields.iter().any(|f| f.edit.is_composing())
            || self.origin_ref.has_composition()
            || self.current.has_composition()
            || self.possibilities.has_composition()
        {
            return Err("Finish story thread text composition before Apply.".into());
        }
        let mut thread = self.original.clone();
        for field in &self.fields {
            if field.field == Field::Title && field.value().trim().is_empty() {
                return Err("Story thread title must not be empty.".into());
            }
            if field.dirty() {
                if field.value().chars().count() > MAX_FIELD_CHARS {
                    return Err(format!("{} exceeds the editor limit.", field.field.label()));
                }
                thread[field.field.json_key()] = json!(field.value());
            }
        }
        if self.status != self.original_status {
            thread["status"] = json!(self.status.as_str());
        }
        for section in [NoteSection::Current, NoteSection::Possibilities] {
            let note = self.notes(section);
            if note.is_dirty() {
                thread[section.json_key()] = note
                    .candidate()
                    .map_err(|error| error.to_string())?
                    .into_value();
            }
        }
        self.origin_ref.patch(&mut thread)?;
        let (ack_revision, ack_thread) = self.origin_ref.expected_ack(&self.original, &thread)?;
        Ok(ThreadSubmission {
            ack_revision,
            ack_thread,
            epoch: self.epoch,
            campaign_id: self.campaign_id.clone(),
            expected_revision: self.revision,
            thread,
            original: self.original.clone(),
            scope: None,
        })
    }
}

fn required_text(raw: &Value, key: &str) -> Result<String, String> {
    raw.get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("Invalid story thread field {key}."))
}

fn links(raw: &Value, key: &str) -> Result<Vec<Link>, String> {
    // The original raw link values, including future attributes, are kept by
    // the containing draft and never rebuilt from this lightweight view.
    serde_json::from_value(raw[key].clone())
        .map_err(|_| format!("Invalid story thread {key} links."))
}

#[derive(Debug, Clone, PartialEq, Eq)]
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
pub(crate) struct ThreadSubmission {
    ack_revision: u64,
    ack_thread: Value,
    epoch: u64,
    pub campaign_id: String,
    pub expected_revision: u64,
    pub thread: Value,
    pub(crate) original: Value,
    pub(crate) scope: Option<PageScope>,
}

impl ThreadSubmission {
    pub(crate) fn matches_ack(&self, campaign: &str, revision: u64, record: &Value) -> bool {
        campaign == self.campaign_id && revision == self.ack_revision && record == &self.ack_thread
    }
    pub(crate) fn params(&self) -> Value {
        json!({"thread":self.thread,"expectedRevision":self.expected_revision})
    }
}

pub(crate) struct ThreadEditor {
    draft: Option<ThreadDraft>,
    stale_input: TextEdit,
    // RichNotesEditor has its own epoch guard. Old callbacks receive this
    // inert sink rather than targeting a new thread with the same note path.
    stale_notes: RichNotesEditor,
    stale_origin: OriginDraft,
}

impl Default for ThreadEditor {
    fn default() -> Self {
        Self {
            draft: None,
            stale_origin: OriginDraft::inert(),
            stale_input: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_FIELD_CHARS)),
            stale_notes: RichNotesEditor::new(
                RichNoteDocument::from_value(json!([
                    {"type":"p","children":[{"text":""}]}
                ]))
                .expect("well-formed inert note"),
            ),
        }
    }
}

impl ThreadEditor {
    pub(crate) fn open(
        &mut self,
        campaign_id: String,
        revision: u64,
        thread: Value,
    ) -> Result<(), String> {
        if self.is_dirty() {
            return Err(
                "Apply or discard the current story thread draft before navigating.".into(),
            );
        }
        let next = ThreadDraft::new(campaign_id, revision, thread)?;
        self.draft = Some(next);
        Ok(())
    }

    pub(crate) fn clear(&mut self) -> Result<(), String> {
        if self.is_dirty() {
            return Err(
                "Apply or discard the current story thread draft before navigating.".into(),
            );
        }
        self.draft = None;
        Ok(())
    }

    pub(crate) fn matches_clean_owner(
        &self,
        campaign_id: &str,
        revision: u64,
        id: &str,
        accepted: &Value,
    ) -> bool {
        self.draft.as_ref().is_some_and(|draft| {
            draft.campaign_id == campaign_id
                && draft.revision == revision
                && draft.id == id
                && &draft.original == accepted
                && !self.is_dirty()
        })
    }

    pub(crate) fn identity(&self) -> Option<(&str, &str)> {
        self.draft
            .as_ref()
            .map(|draft| (draft.campaign_id.as_str(), draft.id.as_str()))
    }

    pub(crate) fn is_dirty(&self) -> bool {
        self.detached_dirty() || self.draft.as_ref().is_some_and(ThreadDraft::dirty)
    }
    #[cfg(test)]
    pub(crate) fn test_set_reminder(&mut self, text: &str) {
        let draft = self.draft.as_mut().expect("test thread draft");
        draft
            .fields
            .iter_mut()
            .find(|field| field.field == Field::Reminder)
            .expect("reminder field")
            .edit
            .text = text.into();
    }
    #[cfg(test)]
    pub(crate) fn test_preedit_reminder(&mut self, text: &str) {
        let draft = self.draft.as_mut().expect("test thread draft");
        draft
            .fields
            .iter_mut()
            .find(|field| field.field == Field::Reminder)
            .expect("reminder field")
            .edit
            .ime(&rune::Ime::Preedit(text.into(), None, Vec::new()));
    }
    #[cfg(test)]
    pub(crate) fn test_set_title(&mut self, text: &str) {
        let draft = self.draft.as_mut().expect("test thread draft");
        draft
            .fields
            .iter_mut()
            .find(|field| field.field == Field::Title)
            .expect("title field")
            .edit
            .text = text.into();
    }
    #[cfg(test)]
    pub(crate) fn test_change_status(&mut self) {
        let draft = self.draft.as_mut().expect("test thread draft");
        draft.status = if draft.original_status == Status::Idea {
            Status::Active
        } else {
            Status::Idea
        };
    }
    #[cfg(test)]
    pub(crate) fn test_change_origin(&mut self) {
        self.draft
            .as_mut()
            .expect("test thread draft")
            .origin_ref
            .test_choose_clear();
    }
    #[cfg(test)]
    pub(crate) fn test_make_current_notes_dirty(&mut self) {
        self.draft
            .as_mut()
            .expect("test thread draft")
            .current
            .test_make_dirty();
    }
    // Return a recoverable local draft only when the Player reminder is the
    // sole changed Thread field. Composition, rich notes, status, origin and
    // every other field remain outside this literal recovery contract.
    pub(crate) fn single_dirty_reminder(&self) -> Option<(String, String, String)> {
        if self.detached_dirty() {
            return None;
        }
        let draft = self.draft.as_ref()?;
        if draft.status != draft.original_status
            || draft.current.is_dirty()
            || draft.possibilities.is_dirty()
            || draft.origin_ref.is_dirty()
        {
            return None;
        }
        let changed: Vec<_> = draft.fields.iter().filter(|field| field.dirty()).collect();
        if changed.len() != 1
            || changed[0].field != Field::Reminder
            || changed[0].edit.is_composing()
        {
            return None;
        }
        Some((
            draft.id.clone(),
            changed[0].original.clone(),
            changed[0].edit.text.clone(),
        ))
    }

    pub(crate) fn restore_reminder_draft(
        &mut self,
        campaign_id: &str,
        revision: u64,
        id: &str,
        accepted: &Value,
        baseline: &str,
        text: &str,
    ) -> bool {
        if self.is_dirty() || self.detached_dirty() {
            return false;
        }
        let Some(draft) = self.draft.as_mut() else {
            return false;
        };
        if draft.campaign_id != campaign_id
            || draft.revision != revision
            || draft.id != id
            || &draft.original != accepted
        {
            return false;
        }
        let Some(field) = draft
            .fields
            .iter_mut()
            .find(|field| field.field == Field::Reminder)
        else {
            return false;
        };
        if field.original != baseline
            || !field.editable
            || text == baseline
            || text.chars().count() > MAX_FIELD_CHARS
            || field.edit.is_composing()
        {
            return false;
        }
        field.edit.text = text.to_owned();
        true
    }
    /// Only one literal leaf across both private Thread documents is recoverable.
    /// Metadata, origin changes, structural/media work and detached input remain
    /// in the manual retained-review flow.
    pub(crate) fn single_dirty_note_leaf(
        &self,
        campaign_id: &str,
        revision: u64,
        id: &str,
        accepted: &Value,
    ) -> Option<ThreadNoteLeafInput> {
        if self.detached_dirty() {
            return None;
        }
        let draft = self.draft.as_ref()?;
        if draft.campaign_id != campaign_id
            || draft.revision != revision
            || draft.id != id
            || &draft.original != accepted
            || draft.status != draft.original_status
            || draft.origin_ref.is_dirty()
            || draft.fields.iter().any(FieldDraft::dirty)
            || draft.current.document().as_value() != &accepted[NoteSection::Current.json_key()]
            || draft.possibilities.document().as_value()
                != &accepted[NoteSection::Possibilities.json_key()]
        {
            return None;
        }
        let section = match (draft.current.is_dirty(), draft.possibilities.is_dirty()) {
            (true, false) => NoteSection::Current,
            (false, true) => NoteSection::Possibilities,
            _ => return None,
        };
        let (path, baseline, text) = draft.notes(section).single_dirty_literal_leaf()?;
        Some(ThreadNoteLeafInput {
            section,
            path,
            baseline,
            text,
        })
    }

    pub(crate) fn can_restore_note_leaf(
        &self,
        campaign_id: &str,
        revision: u64,
        id: &str,
        accepted: &Value,
        input: &ThreadNoteLeafInput,
    ) -> bool {
        if !self.matches_clean_owner(campaign_id, revision, id, accepted) {
            return false;
        }
        let Some(draft) = self.draft.as_ref() else {
            return false;
        };
        let note = draft.notes(input.section);
        if draft.current.document().as_value() != &accepted[NoteSection::Current.json_key()]
            || draft.possibilities.document().as_value()
                != &accepted[NoteSection::Possibilities.json_key()]
        {
            return false;
        }
        let mut leaves = note
            .document()
            .text_leaves()
            .into_iter()
            .filter(|leaf| leaf.path == input.path);
        leaves.next().is_some_and(|leaf| {
            leaf.text == input.baseline && !leaf.caption && leaf.marks == Default::default()
        }) && leaves.next().is_none()
    }

    pub(crate) fn restore_note_leaf_draft(
        &mut self,
        campaign_id: &str,
        revision: u64,
        id: &str,
        accepted: &Value,
        input: &ThreadNoteLeafInput,
    ) -> bool {
        if !self.can_restore_note_leaf(campaign_id, revision, id, accepted, input) {
            return false;
        }
        self.draft.as_mut().is_some_and(|draft| {
            draft.notes_mut(input.section).restore_literal_leaf(
                &input.path,
                &input.baseline,
                &input.text,
            )
        })
    }

    #[cfg(test)]
    pub(crate) fn test_set_detached_input(&mut self, text: &str) {
        self.stale_input.text = text.into();
    }
    #[cfg(test)]
    pub(crate) fn test_reset_status(&mut self) {
        let draft = self.draft.as_mut().expect("test thread draft");
        draft.status = draft.original_status;
    }

    pub(crate) fn epoch(&self) -> Option<u64> {
        self.draft.as_ref().map(|d| d.epoch)
    }
    pub(crate) fn detached_dirty(&self) -> bool {
        !self.stale_input.text.is_empty()
            || self.stale_input.is_composing()
            || self.stale_origin.detached_dirty()
            || self.detached_notes().next().is_some()
            || self
                .draft
                .as_ref()
                .is_some_and(|d| d.origin_ref.detached_dirty())
    }
    pub(crate) fn rotate_epoch(&mut self) {
        if let Some(d) = self.draft.as_mut() {
            d.epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
            d.origin_ref.rotate_epoch(d.epoch);
            d.current.revoke_owner_mount();
            d.possibilities.revoke_owner_mount();
        }
    }
    pub(crate) fn retained_fields(&self) -> Vec<(String, String, Option<String>)> {
        let mut rows = vec![];
        if let Some(d) = &self.draft {
            for f in d.fields.iter().filter(|f| f.dirty()) {
                rows.push((
                    f.field.label().into(),
                    f.edit.text.clone(),
                    f.edit.preedit().map(|(s, _)| s.to_owned()),
                ));
            }
            if d.status != d.original_status {
                rows.push(("Status draft".into(), d.status.label().into(), None));
            }
            if let Some(choice) = d.origin_ref.retained_choice() {
                rows.push(("Historical origin draft".into(), choice, None));
            }
            if d.origin_ref.is_dirty() {
                rows.extend(d.origin_ref.retained_inputs());
            }
        }
        if !self.stale_input.text.is_empty() || self.stale_input.is_composing() {
            rows.push((
                "Detached thread input".into(),
                self.stale_input.text.clone(),
                self.stale_input.preedit().map(|(s, _)| s.to_owned()),
            ));
        }
        if self.stale_origin.detached_dirty() {
            rows.extend(self.stale_origin.retained_inputs());
        }
        rows
    }
    pub(crate) fn detached_notes(&self) -> impl Iterator<Item = &RichNotesEditor> {
        std::iter::once(&self.stale_notes)
            .chain(
                self.draft
                    .iter()
                    .flat_map(|d| [&d.current, &d.possibilities]),
            )
            .filter(|n| n.detached_dirty())
    }
    pub(crate) fn dirty_notes(&self) -> impl Iterator<Item = (&'static str, &RichNotesEditor)> {
        self.draft
            .iter()
            .flat_map(|d| {
                [
                    ("Where things stand", &d.current),
                    ("GM possibilities", &d.possibilities),
                ]
            })
            .filter(|(_, n)| n.is_dirty())
    }
    pub(crate) fn discard_detached_notes(&mut self) {
        self.stale_notes.discard_detached();
        if let Some(d) = &mut self.draft {
            d.current.discard_detached();
            d.possibilities.discard_detached();
        }
    }

    pub(crate) fn candidate(
        &self,
        campaign_id: &str,
        revision: u64,
    ) -> Result<ThreadSubmission, String> {
        if self.detached_dirty() {
            return Err("Copy or discard detached private thread input first.".into());
        }
        let draft = self.draft.as_ref().ok_or("No focused story thread.")?;
        if draft.campaign_id != campaign_id || draft.revision != revision {
            return Err(
                "Story thread revision or campaign no longer matches; reconcile before applying."
                    .into(),
            );
        }
        draft.candidate()
    }

    pub(crate) fn accept(
        &mut self,
        submission: &ThreadSubmission,
        campaign_id: &str,
        revision: u64,
        thread: Value,
    ) -> Result<(), String> {
        let draft = self.draft.as_ref().ok_or("No focused story thread.")?;
        if self.detached_dirty()
            || draft.epoch != submission.epoch
            || draft.campaign_id != submission.campaign_id
            || draft.campaign_id != campaign_id
            || draft.revision != submission.expected_revision
            || !submission.matches_ack(campaign_id, revision, &thread)
            || draft.candidate()?.thread != submission.thread
        {
            return Err("Story thread response does not match the current draft.".into());
        }
        let next = ThreadDraft::new(draft.campaign_id.clone(), revision, thread)?;
        self.draft = Some(next);
        Ok(())
    }

    pub(crate) fn discard(&mut self) {
        self.discard_detached_notes();
        self.stale_input = TextEdit::new("").with_input_budget(InputBudget::chars(MAX_FIELD_CHARS));
        self.stale_origin = OriginDraft::inert();
        if let Some(draft) = &self.draft {
            let mut next = ThreadDraft::new(
                draft.campaign_id.clone(),
                draft.revision,
                draft.original.clone(),
            )
            .expect("accepted thread");
            if let Some(inspection) = draft.origin_ref.accepted_inspection() {
                next.origin_ref
                    .install_inspection(inspection)
                    .expect("accepted origin");
            }
            self.draft = Some(next);
        }
    }

    pub(crate) fn rebase_clean(
        &mut self,
        campaign_id: &str,
        revision: u64,
        thread: Value,
    ) -> Result<(), String> {
        let draft = self.draft.as_ref().ok_or("No focused story thread.")?;
        if self.is_dirty()
            || draft.campaign_id != campaign_id
            || revision < draft.revision
            || thread.get("id").and_then(Value::as_str) != Some(&draft.id)
        {
            return Err(
                "Story thread changed since the draft opened; apply or discard it explicitly."
                    .into(),
            );
        }
        let next = ThreadDraft::new(campaign_id.into(), revision, thread)?;
        self.draft = Some(next);
        Ok(())
    }

    pub(crate) fn install_origin_inspection(
        &mut self,
        inspection: OriginInspection,
    ) -> Result<(), String> {
        self.draft
            .as_mut()
            .ok_or("No focused thread")?
            .origin_ref
            .install_inspection(inspection)
    }
    fn origin_for(&mut self, epoch: u64) -> &mut OriginDraft {
        if let Some(draft) = &mut self.draft
            && draft.epoch == epoch
        {
            return &mut draft.origin_ref;
        }
        &mut self.stale_origin
    }
    fn matches_epoch(&self, epoch: u64) -> bool {
        self.draft
            .as_ref()
            .is_some_and(|draft| draft.epoch == epoch)
    }

    fn input_for(&mut self, epoch: u64, field: Field) -> &mut TextEdit {
        if let Some(draft) = &mut self.draft
            && draft.epoch == epoch
            && let Some(field) = draft
                .fields
                .iter_mut()
                .find(|candidate| candidate.field == field && candidate.editable)
        {
            return &mut field.edit;
        }
        &mut self.stale_input
    }

    fn set_status(&mut self, epoch: u64, status: Status) {
        if let Some(draft) = &mut self.draft
            && draft.epoch == epoch
        {
            draft.status = status;
        }
    }

    pub(crate) fn image_notes(&self, index: usize) -> Option<&RichNotesEditor> {
        let d = self.draft.as_ref()?;
        match index {
            0 => Some(&d.current),
            1 => Some(&d.possibilities),
            _ => None,
        }
    }
    pub(crate) fn image_notes_mut(&mut self, index: usize) -> Option<&mut RichNotesEditor> {
        let d = self.draft.as_mut()?;
        match index {
            0 => Some(&mut d.current),
            1 => Some(&mut d.possibilities),
            _ => None,
        }
    }
    fn notes_for(&mut self, epoch: u64, section: NoteSection) -> &mut RichNotesEditor {
        if let Some(draft) = &mut self.draft
            && draft.epoch == epoch
        {
            return draft.notes_mut(section);
        }
        &mut self.stale_notes
    }
}

fn tint(code: &str) -> rune::Color {
    hex(code).expect("static thread color")
}
fn muted(label: impl Into<String>) -> El {
    text(label).font(type_::LABEL).color(tint("#a3b2b9")).wrap()
}
fn title(label: impl Into<String>) -> El {
    text(label)
        .font(rune::TextStyle::new(19.0, 600.0))
        .color(tint("#e8e3d8"))
        .wrap()
}

fn button<S: 'static>(
    kit: &Kit,
    key: String,
    label: &str,
    active: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(label)
        .variant(if active {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .on_press(on_press)
        .build(kit)
        .key(key)
}

fn field<S: 'static>(
    draft: &ThreadDraft,
    field: &FieldDraft,
    prefix: &str,
    lens: fn(&mut S) -> &mut ThreadEditor,
) -> El {
    let mut panel = col()
        .w_full()
        .min_w(0.0)
        .gap(4.0)
        .child(muted(field.field.label()));
    if !field.editable {
        return panel.child(muted(
            "Existing text exceeds this editor's input limit. Retained unchanged.",
        ));
    }
    let epoch = draft.epoch;
    let kind = field.field;
    let editor = text_input(&field.edit, type_::BODY)
        .key(format!("{prefix}-{}", kind.key()))
        .label(kind.label())
        .w_full()
        .min_w(0.0)
        .padding(7.0)
        .radius(5.0)
        .fill(tint("#263239"))
        .border(1.0, tint("#52686e"))
        .color(tint("#e8e3d8"))
        .max_len(MAX_FIELD_CHARS)
        .on_edit(move |state: &mut S| lens(state).input_for(epoch, kind));
    panel = panel.child(if kind.multiline() {
        editor.return_inserts_newline(true).min_h(68.0)
    } else {
        editor.single_line().min_h(34.0)
    });
    panel
}

fn connection_view(draft: &ThreadDraft, index: &ThreadLinkIndex) -> El {
    let mut panel = col()
        .w_full()
        .min_w(0.0)
        .gap(5.0)
        .child(title("Connections · read only"));
    for (label, links, targets) in [
        ("People involved", &draft.people, &index.npcs),
        ("Locations involved", &draft.locations, &index.locations),
        ("Factions involved", &draft.factions, &index.factions),
    ] {
        panel = panel.child(muted(label));
        if links.is_empty() {
            panel = panel.child(muted("None"));
        }
        for link in links.iter().take(128) {
            let target = targets
                .iter()
                .find(|target| target.id == link.target_id)
                .map(|target| target.name.clone())
                .unwrap_or_else(|| format!("Unavailable ({})", link.target_id));
            panel = panel.child(muted(if link.label.is_empty() {
                bounded(&target)
            } else {
                format!("{} — {}", bounded(&target), bounded(&link.label))
            }));
        }
    }
    panel
}

fn bounded(s: &str) -> String {
    let mut end = s.len().min(MAX_FIELD_CHARS * 4);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    if end < s.len() {
        format!("{}… (retained unchanged)", &s[..end])
    } else {
        s.to_owned()
    }
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn thread_read_view<S: 'static>(
    editor: &ThreadEditor,
    index: &ThreadLinkIndex,
    kit: &Kit,
    prefix: &str,
    editable: bool,
    wide: bool,
    edit: impl Fn(&mut S) + 'static,
    mention_navigation: impl Fn(&str) -> Option<crate::rich_notes_view::MentionNavigation<S>>,
) -> El {
    let Some(d) = &editor.draft else {
        return muted("Open a story thread.");
    };
    let panel = col()
        .w_full()
        .min_w(0.)
        .padding(12.)
        .gap(10.)
        .child(title(bounded(&d.fields[0].original)))
        .child(muted(format!(
            "{} · GM-only story thread",
            d.original_status.label()
        )))
        .child(
            button(kit, format!("{prefix}-edit"), "Edit thread", true, edit).disabled(!editable),
        );
    let mut narrative = col().min_w(0.).gap(8.);
    for f in d
        .fields
        .iter()
        .filter(|f| f.field != Field::Title && !f.original.is_empty())
    {
        narrative = narrative.child(title(f.field.label())).child(
            text(bounded(&f.original))
                .key(format!("{prefix}-read-{}", f.field.key()))
                .wrap()
                .selectable(true),
        );
    }
    if let Some(label) = d.origin_ref.accepted_label() {
        narrative = narrative
            .child(title("Historical origin link"))
            .child(muted(label).key(format!("{prefix}-read-origin-link")));
    }
    let connections = connection_view(d, index);
    let mut longer = col().min_w(0.).gap(8.);
    for (section, label, key) in [
        (NoteSection::Current, "Where things stand", "current"),
        (
            NoteSection::Possibilities,
            "GM possibilities",
            "possibilities",
        ),
    ] {
        let n = d.notes(section);
        // Read is normally clean. If temporarily hidden while a draft is
        // retained, project the immutable accepted document, not local work.
        let view = if n.is_dirty() {
            accepted_document_view(
                &Arc::new(n.document().clone()),
                &format!("{prefix}-read-{key}"),
            )
        } else {
            crate::rich_notes_view::rich_notes_read_with_navigation(
                n,
                &format!("{prefix}-read-{key}"),
                mention_navigation(match section {
                    NoteSection::Current => "currentSituation",
                    NoteSection::Possibilities => "gmPossibilities",
                }),
            )
        };
        longer = longer.child(title(label)).child(view);
    }
    if wide {
        panel.child(
            row()
                .key(format!("{prefix}-read-wide"))
                .w_full()
                .gap(12.)
                .child(
                    col()
                        .w(0.)
                        .grow(1.)
                        .min_w(0.)
                        .gap(9.)
                        .child(narrative)
                        .child(longer),
                )
                .child(col().w(0.).grow(1.).min_w(0.).child(connections)),
        )
    } else {
        panel.child(
            col()
                .key(format!("{prefix}-read-narrow"))
                .w_full()
                .min_w(0.)
                .gap(10.)
                .child(narrative)
                .child(connections)
                .child(longer),
        )
    }
}

pub(crate) struct ThreadAdmission {
    pub commit_allowed: bool,
    pub input_allowed: bool,
    pub wide: bool,
}
pub(crate) fn thread_view<S: 'static>(
    editor: &ThreadEditor,
    index: &ThreadLinkIndex,
    kit: &Kit,
    prefix: &str,
    lens: fn(&mut S) -> &mut ThreadEditor,
    actions: OwnerActions<S>,
    admission: ThreadAdmission,
) -> El {
    let OwnerActions {
        apply,
        discard,
        note_admission,
    } = actions;
    let Some(draft) = &editor.draft else {
        return muted("Open a story thread.");
    };
    let epoch = draft.epoch;
    let mut panel = col()
        .key(format!("{prefix}-editor"))
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .padding(12.0)
        .child(title("Story thread"))
        .child(muted(
            "GM-only preparation and reference. The player reminder is not published.",
        ))
        .child(muted(if draft.dirty() {
            "Unsaved story thread draft"
        } else {
            "Accepted working thread"
        }))
        .child(
            row()
                .gap(6.0)
                .child(
                    button(
                        kit,
                        format!("{prefix}-apply"),
                        "Apply changes",
                        true,
                        move |state: &mut S| {
                            if lens(state).matches_epoch(epoch) {
                                apply(state)
                            }
                        },
                    )
                    .disabled(
                        !admission.commit_allowed
                            || draft.fields.iter().any(|f| f.edit.is_composing())
                            || draft.origin_ref.has_composition()
                            || draft.current.has_composition()
                            || draft.possibilities.has_composition(),
                    ),
                )
                .child(
                    button(
                        kit,
                        format!("{prefix}-discard"),
                        "Cancel",
                        false,
                        move |state: &mut S| {
                            if lens(state).matches_epoch(epoch) {
                                discard(state)
                            }
                        },
                    )
                    .disabled(!admission.commit_allowed),
                ),
        );
    let mut choices = row()
        .w_full()
        .gap(6.0)
        .scroll_x()
        .center_y()
        .child(muted("Status"));
    for status in [
        Status::Idea,
        Status::Active,
        Status::OnHold,
        Status::Resolved,
    ] {
        choices = choices.child(
            button(
                kit,
                format!("{prefix}-status-{}", status.as_str()),
                status.label(),
                status == draft.status,
                move |state: &mut S| lens(state).set_status(epoch, status),
            )
            .disabled(!admission.input_allowed),
        );
    }
    panel = panel.child(choices);
    let mut narrative = col().min_w(0.).gap(9.);
    for item in &draft.fields {
        narrative = narrative.child(field(draft, item, prefix, lens));
    }
    narrative = narrative.child(origin_view(
        &draft.origin_ref,
        index.origin_catalog.as_ref(),
        kit,
        &format!("{prefix}-origin-link"),
        move |state: &mut S| lens(state).origin_for(epoch),
    ));
    let connections = connection_view(draft, index);
    let mut longer = col().min_w(0.).gap(9.);
    for (section, label, key) in [
        (NoteSection::Current, "Where things stand", "current"),
        (
            NoteSection::Possibilities,
            "GM possibilities",
            "possibilities",
        ),
    ] {
        longer = longer.child(title(label)).child(rich_notes_view(
            draft.notes(section),
            &format!("{prefix}-{key}"),
            move |state: &mut S| lens(state).notes_for(epoch, section),
            note_admission,
        ));
    }
    if admission.wide {
        panel.child(
            row()
                .key(format!("{prefix}-edit-wide"))
                .w_full()
                .gap(12.)
                .child(
                    col()
                        .w(0.)
                        .grow(1.)
                        .min_w(0.)
                        .gap(9.)
                        .child(narrative)
                        .child(longer),
                )
                .child(col().w(0.).grow(1.).min_w(0.).child(connections)),
        )
    } else {
        panel.child(
            col()
                .key(format!("{prefix}-edit-narrow"))
                .w_full()
                .min_w(0.)
                .gap(10.)
                .child(narrative)
                .child(connections)
                .child(longer),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rich_notes::NotePath;
    use crate::rich_notes_view::leaf_key;
    use rune::{Cx, Env, Runtime};

    impl ThreadEditor {
        fn candidate_current(&self) -> Result<ThreadSubmission, String> {
            let draft = self.draft.as_ref().ok_or("No focused test draft.")?;
            self.candidate(&draft.campaign_id, draft.revision)
        }
    }

    fn fixture() -> Value {
        json!({
            "id":"thread-1","title":"Missing ship","status":"idea",
            "playerReminder":"The ship did not arrive.","origin":"An old rumor",
            "sourceLabel":"Rumor",
            "currentSituation":[
                {"type":"p","children":[{"text":"Find the cargo","bold":true,"futureMark":{"retain":1}}]},
                {"type":"customWidget","children":[{"text":"Opaque content"}],"metadata":{"retain":true}}
            ],
            "gmPossibilities":[
                {"type":"p","children":[{"text":"Private clue","italic":true}]},
                {"type":"img","url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef.webp",
                    "caption":[{"text":"Harbor sketch"}],"children":[{"text":""}],"width":245}
            ],
            "people":[{"targetId":"npc-1","label":"Witness","futureLink":{"keep":true}}],
            "locations":[{"targetId":"loc-1","label":"Harbor"}],
            "factions":[{"targetId":"missing-faction","label":"Unknown involvement"}],
            "futureThread":{"keep":[1,true]}
        })
    }
    fn opened() -> ThreadEditor {
        let mut editor = ThreadEditor::default();
        editor.open("campaign-1".into(), 7, fixture()).unwrap();
        editor
    }
    fn epoch(editor: &ThreadEditor) -> u64 {
        editor.draft.as_ref().unwrap().epoch
    }
    fn edit(editor: &mut ThreadEditor, field: Field, value: &str) {
        let epoch = epoch(editor);
        editor.input_for(epoch, field).text = value.into();
    }

    #[test]
    fn reminder_recovery_requires_the_sole_literal_field() {
        let mut editor = opened();
        let accepted = fixture();
        let id = "thread-1";
        let baseline = "The ship did not arrive.";
        let text = "Read this reminder";
        edit(&mut editor, Field::Reminder, text);
        assert_eq!(
            editor.single_dirty_reminder(),
            Some((id.into(), baseline.into(), text.into()))
        );
        editor.discard();
        assert!(editor.restore_reminder_draft("campaign-1", 7, id, &accepted, baseline, text));
        assert_eq!(
            editor.single_dirty_reminder(),
            Some((id.into(), baseline.into(), text.into()))
        );
        edit(&mut editor, Field::Title, "Mixed title");
        assert!(editor.single_dirty_reminder().is_none());
    }

    #[test]
    fn metadata_candidate_preserves_links_notes_and_unknown_fields() {
        let mut editor = opened();
        assert_eq!(editor.identity(), Some(("campaign-1", "thread-1")));
        assert_eq!(editor.candidate_current().unwrap().thread, fixture());
        edit(&mut editor, Field::Title, " Revised title ");
        edit(&mut editor, Field::Reminder, "Read this aloud.");
        edit(&mut editor, Field::Origin, "A witness");
        edit(&mut editor, Field::SourceLabel, "Witness");
        let epoch = epoch(&editor);
        editor.set_status(epoch, Status::OnHold);
        assert!(editor.candidate("wrong-campaign", 7).is_err());
        assert!(editor.candidate("campaign-1", 8).is_err());
        let candidate = editor.candidate_current().unwrap();
        let mut expected = fixture();
        expected["title"] = json!(" Revised title ");
        expected["playerReminder"] = json!("Read this aloud.");
        expected["origin"] = json!("A witness");
        expected["sourceLabel"] = json!("Witness");
        expected["status"] = json!("onHold");
        assert_eq!(
            candidate.params(),
            json!({"thread":expected,"expectedRevision":7})
        );
        assert!(editor.is_dirty());
        assert!(editor.clear().is_err());
        assert!(editor.open("other".into(), 1, fixture()).is_err());
        assert!(
            editor
                .accept(&candidate, "wrong-campaign", 8, expected.clone())
                .is_err()
        );
        assert!(
            editor
                .accept(&candidate, "campaign-1", 9, expected.clone())
                .is_err()
        );
        assert!(
            editor
                .accept(&candidate, "campaign-1", 6, expected.clone())
                .is_err()
        );
        let mut accepted = expected;
        accepted["title"] = json!("Revised title");
        let mut rejected = accepted.clone();
        rejected["people"] = json!([]);
        assert!(
            editor
                .accept(&candidate, "campaign-1", 8, rejected)
                .is_err()
        );
        editor
            .accept(&candidate, "campaign-1", 8, accepted.clone())
            .unwrap();
        assert_eq!(editor.candidate_current().unwrap().thread, accepted);
        assert_eq!(editor.candidate_current().unwrap().expected_revision, 8);
        assert!(!editor.is_dirty());
    }

    #[test]
    fn stale_callbacks_and_async_acceptance_do_not_overwrite_later_drafts() {
        let mut editor = opened();
        let e = epoch(&editor);
        edit(&mut editor, Field::Origin, "Draft one");
        let submission = editor.candidate_current().unwrap();
        edit(&mut editor, Field::Origin, "Draft two");
        assert!(
            editor
                .accept(&submission, "campaign-1", 8, submission.thread.clone())
                .is_err()
        );
        assert_eq!(
            editor.candidate_current().unwrap().thread["origin"],
            "Draft two"
        );
        assert!(editor.rebase_clean("campaign-1", 8, fixture()).is_err());
        editor.discard();
        editor.input_for(e, Field::Title).text = "late".into();
        editor.set_status(e, Status::Resolved);
        assert!(editor.detached_dirty());
        assert!(editor.candidate_current().is_err());
        assert!(
            editor
                .retained_fields()
                .iter()
                .any(|(_, text, _)| text == "late")
        );
        editor.discard();
        assert_eq!(editor.candidate_current().unwrap().thread, fixture());
        assert!(
            editor
                .accept(&submission, "campaign-1", 8, submission.thread.clone())
                .is_err()
        );
        assert!(editor.rebase_clean("wrong", 8, fixture()).is_err());
        let mut wrong = fixture();
        wrong["id"] = json!("other");
        assert!(editor.rebase_clean("campaign-1", 8, wrong).is_err());
        editor.rebase_clean("campaign-1", 8, fixture()).unwrap();
        assert_eq!(editor.candidate_current().unwrap().expected_revision, 8);
        editor.clear().unwrap();
        assert!(editor.identity().is_none());
    }

    #[test]
    fn malformed_documents_and_oversized_legacy_text_fail_closed_or_retain_original() {
        let mut editor = opened();
        let mut malformed = fixture();
        malformed["currentSituation"] = json!({"text":"not an array"});
        assert!(editor.open("campaign-1".into(), 8, malformed).is_err());
        let mut invalid = fixture();
        invalid["status"] = json!("other");
        assert!(editor.open("campaign-1".into(), 8, invalid).is_err());
        assert_eq!(editor.candidate_current().unwrap().thread, fixture());
        edit(&mut editor, Field::Title, "   ");
        assert!(editor.candidate_current().is_err());
        editor.discard();
        let mut large = fixture();
        large["origin"] = json!("x".repeat(MAX_FIELD_CHARS + 1));
        editor.open("campaign-1".into(), 8, large.clone()).unwrap();
        edit(&mut editor, Field::Origin, "do not replace");
        assert!(editor.detached_dirty() && editor.candidate_current().is_err());
        editor.discard();
        edit(&mut editor, Field::Title, "Change title");
        large["title"] = json!("Change title");
        assert_eq!(editor.candidate_current().unwrap().thread, large);
    }

    struct Fixture {
        editor: ThreadEditor,
        index: ThreadLinkIndex,
        accepted: Value,
    }
    impl Fixture {
        fn new() -> Self {
            let index = serde_json::from_value(json!({
                "npcs":[{"id":"npc-1","name":"Guide"}],
                "locations":[{"id":"loc-1","name":"Dock"}],
                "factions":[]
            }))
            .unwrap();
            Self {
                editor: opened(),
                index,
                accepted: fixture(),
            }
        }
        fn apply(&mut self) {
            let submission = self.editor.candidate_current().unwrap();
            self.editor
                .accept(
                    &submission,
                    "campaign-1",
                    submission.expected_revision + 1,
                    submission.thread.clone(),
                )
                .unwrap();
            self.accepted = submission.thread;
        }
        fn discard(&mut self) {
            self.editor.discard();
        }
    }
    fn view(state: &Fixture, _: &mut Cx<Fixture>) -> El {
        thread_view(
            &state.editor,
            &state.index,
            &Kit::neutral(true),
            "thread",
            |state: &mut Fixture| &mut state.editor,
            OwnerActions {
                apply: Fixture::apply,
                discard: Fixture::discard,
                note_admission: |_| true,
            },
            ThreadAdmission {
                commit_allowed: true,
                input_allowed: true,
                wide: false,
            },
        )
    }
    fn settle(runtime: &mut Runtime<Fixture>) {
        for _ in 0..300 {
            if !runtime.frame(1.0 / 60.0) && !runtime.has_pending_input() {
                return;
            }
        }
        panic!("Rune story thread fixture never settled");
    }
    fn click(runtime: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = runtime.find(key).unwrap_or_else(|| panic!("Missing {key}"));
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        settle(runtime);
    }

    #[test]
    fn real_rune_thread_edit_preserves_opaque_plate_and_gm_only_reference() {
        let mut runtime = Runtime::new(Fixture::new(), view, (900.0, 1600.0), Env::new(true, 1.0));
        settle(&mut runtime);
        click(&mut runtime, "thread-status-active");
        click(&mut runtime, "thread-title");
        runtime.paste(" revised");
        settle(&mut runtime);
        let current = leaf_key("thread-current", &NotePath::root(0).child(0));
        click(&mut runtime, &current);
        runtime.paste(" today");
        settle(&mut runtime);
        let secret = leaf_key("thread-possibilities", &NotePath::root(0).child(0));
        click(&mut runtime, &secret);
        runtime.paste(" tomorrow");
        settle(&mut runtime);
        assert!(
            runtime
                .find(&leaf_key("thread-current", &NotePath::root(1).child(0)))
                .is_none()
        );
        assert!(runtime.state.editor.is_dirty());
        assert_eq!(runtime.state.accepted, fixture());
        let mut expected = fixture();
        expected["status"] = json!("active");
        expected["title"] = json!("Missing ship revised");
        expected["currentSituation"][0]["children"][0]["text"] = json!("Find the cargo today");
        expected["gmPossibilities"][0]["children"][0]["text"] = json!("Private clue tomorrow");
        assert_eq!(
            runtime.state.editor.candidate_current().unwrap().thread,
            expected
        );
        click(&mut runtime, "thread-apply");
        assert!(!runtime.state.editor.is_dirty());
        assert_eq!(runtime.state.accepted, expected);
        click(&mut runtime, "thread-status-resolved");
        click(&mut runtime, &current);
        runtime.paste(" ignored");
        settle(&mut runtime);
        assert!(runtime.state.editor.is_dirty());
        click(&mut runtime, "thread-discard");
        assert_eq!(
            runtime.state.editor.candidate_current().unwrap().thread,
            expected
        );
        assert!(!runtime.state.editor.is_dirty());
    }
}
