//! GM-only session draft. The accepted record is authoritative; submission
//! patches only edited metadata, existing beat order/title/status and note
//! leaves. Visits, planned places, references and opaque fields are retained.
//! The host owns revision validation, update RPC and persistence.

use crate::rich_notes::{NotePath, PathStep};
use crate::{
    rich_notes::RichNoteDocument,
    rich_notes_view::{OwnerActions, RichNotesEditor, rich_notes_view},
    session_beats_view as beats,
};
use rune::{El, InputBudget, TextEdit, TextStyle, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_FIELD_CHARS: usize = 16_384;
const MAX_CAPTURE_BYTES: usize = 64 * 1024;
const MAX_VISIBLE_BEATS: usize = 256;
const NOTE_KEYS: [&str; 4] = ["whereLeftOff", "prep", "happened", "summary"];
const NOTE_LABELS: [&str; 4] = [
    "Where we left off",
    "Preparation",
    "What happened",
    "Player summary (GM draft)",
];
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

/// A closed identity for the four independent Session note documents.
/// Player summary is a local GM-owned draft, not a Presenter selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum NoteSection {
    WhereLeftOff,
    Prep,
    Happened,
    Summary,
}
impl NoteSection {
    pub(crate) const ALL: [Self; 4] = [
        Self::WhereLeftOff,
        Self::Prep,
        Self::Happened,
        Self::Summary,
    ];
    fn index(self) -> usize {
        match self {
            Self::WhereLeftOff => 0,
            Self::Prep => 1,
            Self::Happened => 2,
            Self::Summary => 3,
        }
    }
    pub(crate) fn record_key(self) -> &'static str {
        NOTE_KEYS[self.index()]
    }
    pub(crate) fn label(self) -> &'static str {
        NOTE_LABELS[self.index()]
    }
}

struct Field {
    original: String,
    edit: TextEdit,
    editable: bool,
}
impl Field {
    fn new(original: String) -> Self {
        let editable = original.chars().count() <= MAX_FIELD_CHARS;
        let edit = TextEdit::new(if editable { original.as_str() } else { "" })
            .with_input_budget(InputBudget::chars(MAX_FIELD_CHARS));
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
            return Err("Finish composing the session field.".into());
        }
        if !self.dirty() {
            return Ok(None);
        }
        if self.edit.text.chars().count() > MAX_FIELD_CHARS {
            return Err("Session field exceeds the editing limit.".into());
        }
        Ok(Some(&self.edit.text))
    }
}

struct Draft {
    epoch: u64,
    campaign_id: String,
    revision: u64,
    id: String,
    original: Value,
    title: Field,
    number: Field,
    date: Field,
    previous: bool,
    original_previous: bool,
    notes: [RichNotesEditor; 4],
    beats: Option<beats::Editor>,
    beat_error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RecoveryNotePath {
    pub root: usize,
    /// `false` is a child step. Caption paths are deliberately unsupported.
    pub children: Vec<usize>,
}

fn string(record: &Value, key: &str) -> Result<String, String> {
    record
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("Invalid accepted session {key}."))
}
fn blank_notes() -> RichNoteDocument {
    RichNoteDocument::from_value(json!([{"type":"p","children":[{"text":""}]}]))
        .expect("static blank note")
}

impl Draft {
    fn new(campaign_id: String, revision: u64, original: Value) -> Result<Self, String> {
        let id = string(&original, "id")?;
        if campaign_id.trim().is_empty() || id.trim().is_empty() {
            return Err("Expected accepted campaign and session identity.".into());
        }
        let title = Field::new(string(&original, "title")?);
        let number = original
            .get("number")
            .and_then(Value::as_u64)
            .filter(|n| *n > 0 && *n <= u64::from(u32::MAX))
            .ok_or("Invalid accepted session number.")?;
        let date = Field::new(string(&original, "date")?);
        let previous = original
            .get("previous")
            .and_then(Value::as_bool)
            .ok_or("Invalid accepted session previous flag.")?;
        let mut notes = Vec::new();
        for key in NOTE_KEYS {
            let value = original
                .get(key)
                .ok_or_else(|| format!("Missing accepted session {key}."))?
                .clone();
            notes.push(RichNotesEditor::new(
                RichNoteDocument::from_value(value).map_err(|e| e.to_string())?,
            ));
        }
        let notes: [RichNotesEditor; 4] = notes.try_into().ok().expect("four note documents");
        let _accepted_beats = original
            .get("beats")
            .and_then(Value::as_array)
            .ok_or("Invalid accepted session beats.")?;
        for key in ["visits", "links"] {
            if !original.get(key).is_some_and(Value::is_array) {
                return Err(format!("Invalid accepted session {key}."));
            }
        }
        Ok(Self {
            epoch: NEXT_EPOCH.fetch_add(1, Ordering::Relaxed),
            campaign_id,
            revision,
            id,
            original,
            title,
            number: Field::new(number.to_string()),
            date,
            previous,
            original_previous: previous,
            notes,
            beats: None,
            beat_error: None,
        })
    }
    fn dirty(&self) -> bool {
        self.title.dirty()
            || self.number.dirty()
            || self.date.dirty()
            || self.previous != self.original_previous
            || self.notes.iter().any(RichNotesEditor::is_dirty)
            || self.beats.as_ref().is_some_and(beats::Editor::is_dirty)
    }
    fn candidate_base(&self) -> Result<Value, String> {
        let mut session = self.original.clone();
        if let Some(title) = self.title.changed()? {
            if title.trim().is_empty() {
                return Err("Session title must not be empty.".into());
            }
            session["title"] = json!(title.trim());
        }
        if let Some(number) = self.number.changed()? {
            let number: u32 = number
                .trim()
                .parse()
                .ok()
                .filter(|n| *n > 0)
                .ok_or("Session number must be a positive 32-bit integer.")?;
            session["number"] = json!(number);
        }
        if let Some(date) = self.date.changed()? {
            session["date"] = json!(date.trim());
        }
        if self.previous != self.original_previous {
            session["previous"] = json!(self.previous);
        }
        for (key, editor) in NOTE_KEYS.into_iter().zip(&self.notes) {
            if editor.is_dirty() {
                session[key] = editor.candidate().map_err(|e| e.to_string())?.into_value();
            }
        }
        Ok(session)
    }
    fn candidate(&self) -> Result<SessionSubmission, String> {
        let mut session = self.candidate_base()?;
        let beat_submission = self
            .beats
            .as_ref()
            .map(|b| b.candidate(b.scope(), &session))
            .transpose()?;
        if let Some(b) = &beat_submission {
            session = b.proposed().clone();
        }
        beats::check_session_budget(&session)?;
        let mut expected = session.clone();
        beats::normalize(&mut expected)?;
        let accepted_revision = self
            .revision
            .checked_add(u64::from(expected != self.original))
            .ok_or("Revision exhausted")?;
        debug_assert!(
            beat_submission
                .as_ref()
                .is_none_or(|b| b.expected_revision() == accepted_revision)
        );
        Ok(SessionSubmission {
            epoch: self.epoch,
            campaign_id: self.campaign_id.clone(),
            expected_revision: self.revision,
            session,
            original: self.original.clone(),
            expected,
            accepted_revision,
            beats: beat_submission,
            origins: self.beats.as_ref().map(|b| b.origins().entries().to_vec()),
        })
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SessionSubmission {
    epoch: u64,
    campaign_id: String,
    expected_revision: u64,
    session: Value,
    original: Value,
    expected: Value,
    accepted_revision: u64,
    beats: Option<beats::Submission>,
    origins: Option<Vec<beats::ThreadOriginEntry>>,
}
impl SessionSubmission {
    pub(crate) fn campaign_id(&self) -> &str {
        &self.campaign_id
    }
    pub(crate) fn expected_revision(&self) -> u64 {
        self.expected_revision
    }
    pub(crate) fn session(&self) -> &Value {
        &self.session
    }
    pub(crate) fn original(&self) -> &Value {
        &self.original
    }
    pub(crate) fn origins(&self) -> Option<&[beats::ThreadOriginEntry]> {
        self.origins.as_deref()
    }
    pub(crate) fn validate_beat_source(
        &self,
        scope: &beats::Scope,
        original: &Value,
    ) -> Result<(), String> {
        self.beats
            .as_ref()
            .ok_or("Missing beat source.")?
            .validate_source(scope, original)
    }
    pub(crate) fn beat_scope(&self) -> Option<&beats::Scope> {
        self.beats.as_ref().map(|b| &b.guard().scope)
    }
    pub(crate) fn matches_ack(&self, campaign: &str, revision: u64, raw: &Value) -> bool {
        campaign == self.campaign_id && revision == self.accepted_revision && raw == &self.expected
    }
    pub(crate) fn params(&self) -> Value {
        if let Some(b) = &self.beats {
            debug_assert_eq!(b.method(), "session.update");
            return b.params();
        }
        json!({"session":self.session,"expectedRevision":self.expected_revision})
    }
}

#[derive(Debug, Clone)]
pub(crate) struct CaptureSubmission {
    epoch: u64,
    campaign_id: String,
    expected_revision: u64,
    session_id: String,
    text: String,
    original: Value,
    expected: Value,
}
impl CaptureSubmission {
    pub(crate) fn campaign_id(&self) -> &str {
        &self.campaign_id
    }
    pub(crate) fn expected_revision(&self) -> u64 {
        self.expected_revision
    }
    pub(crate) fn session_id(&self) -> &str {
        &self.session_id
    }
    pub(crate) fn original(&self) -> &Value {
        &self.original
    }
    pub(crate) fn params(&self) -> Value {
        json!({"sessionId":self.session_id,"text":self.text,"expectedRevision":self.expected_revision})
    }
    pub(crate) fn matches_ack(&self, campaign_id: &str, revision: u64, record: &Value) -> bool {
        campaign_id == self.campaign_id
            && self.expected_revision.checked_add(1) == Some(revision)
            && record == &self.expected
    }
}
fn capture_input() -> TextEdit {
    TextEdit::new("").with_input_budget(InputBudget::chars(MAX_CAPTURE_BYTES))
}
#[derive(Clone, Copy)]
enum Metadata {
    Title,
    Number,
    Date,
}

/// Literal local metadata changes only. The closed variants distinguish the
/// previous/upcoming flag from arbitrary text (including invalid intermediate
/// title/number input, which must remain subject to the ordinary Apply gate).
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(tag = "field", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum SessionMetadataChange {
    Title { baseline: String, text: String },
    Number { baseline: String, text: String },
    Date { baseline: String, text: String },
    Previous { baseline: bool, value: bool },
}
impl SessionMetadataChange {
    fn rank(&self) -> u8 {
        match self {
            Self::Title { .. } => 0,
            Self::Number { .. } => 1,
            Self::Date { .. } => 2,
            Self::Previous { .. } => 3,
        }
    }
    fn valid(&self) -> bool {
        match self {
            Self::Title { baseline, text }
            | Self::Number { baseline, text }
            | Self::Date { baseline, text } => {
                baseline != text
                    && baseline.chars().count() <= MAX_FIELD_CHARS
                    && text.chars().count() <= MAX_FIELD_CHARS
                    && !baseline.chars().any(char::is_control)
                    && !text.chars().any(char::is_control)
            }
            Self::Previous { baseline, value } => baseline != value,
        }
    }
    pub(crate) fn review_field(&self) -> (&'static str, String) {
        match self {
            Self::Title { text, .. } => ("Session title", text.clone()),
            Self::Number { text, .. } => ("Session number", text.clone()),
            Self::Date { text, .. } => ("Session date", text.clone()),
            Self::Previous { value, .. } => ("Session previous", value.to_string()),
        }
    }
    pub(crate) fn canonical(changes: &[Self]) -> bool {
        !changes.is_empty()
            && changes.len() <= 4
            && changes.iter().all(Self::valid)
            && changes
                .windows(2)
                .all(|pair| pair[0].rank() < pair[1].rank())
    }
    pub(crate) fn matches_accepted(&self, accepted: &Value) -> bool {
        match self {
            Self::Title { baseline, .. } => accepted["title"].as_str() == Some(baseline.as_str()),
            Self::Number { baseline, .. } => accepted["number"]
                .as_u64()
                .is_some_and(|number| number.to_string() == *baseline),
            Self::Date { baseline, .. } => accepted["date"].as_str() == Some(baseline.as_str()),
            Self::Previous { baseline, .. } => accepted["previous"].as_bool() == Some(*baseline),
        }
    }
}

pub(crate) struct SessionEditor {
    draft: Option<Draft>,
    stale_input: TextEdit,
    stale_notes: RichNotesEditor,
    editing: bool,
    capture: TextEdit,
    retired: HashSet<String>,
    retired_owner: Option<(String, String)>,
    stale_beat_title: TextEdit,
}
impl Default for SessionEditor {
    fn default() -> Self {
        Self {
            draft: None,
            editing: false,
            capture: capture_input(),
            retired: HashSet::new(),
            retired_owner: None,
            stale_beat_title: TextEdit::new(""),
            stale_input: TextEdit::new(""),
            stale_notes: RichNotesEditor::new(blank_notes()),
        }
    }
}
impl SessionEditor {
    pub(crate) fn open(
        &mut self,
        campaign_id: String,
        revision: u64,
        session: Value,
    ) -> Result<(), String> {
        if self.is_dirty() || self.capture_dirty() {
            return Err("Apply or discard the current session draft before navigating.".into());
        }
        let owner = (campaign_id.clone(), string(&session, "id")?);
        if self.retired_owner.as_ref() != Some(&owner) {
            self.retired.clear();
            self.retired_owner = Some(owner);
        }
        self.draft = Some(Draft::new(campaign_id, revision, session)?);
        self.editing = false;
        self.capture = capture_input();
        Ok(())
    }
    pub(crate) fn clear(&mut self) -> Result<(), String> {
        if self.is_dirty() || self.capture_dirty() {
            return Err("Apply or discard the current session draft before navigating.".into());
        }
        self.keep_reservations();
        self.draft = None;
        self.editing = false;
        self.capture = capture_input();
        Ok(())
    }
    pub(crate) fn identity(&self) -> Option<(&str, &str)> {
        self.draft
            .as_ref()
            .map(|d| (d.campaign_id.as_str(), d.id.as_str()))
    }
    pub(crate) fn is_dirty(&self) -> bool {
        !self.stale_beat_title.text.is_empty()
            || self.stale_beat_title.is_composing()
            || self.stale_notes.detached_dirty()
            || self.draft.as_ref().is_some_and(Draft::dirty)
    }
    pub(crate) fn detached_notes(&self) -> impl Iterator<Item = &RichNotesEditor> {
        std::iter::once(&self.stale_notes)
            .chain(self.draft.iter().flat_map(|d| d.notes.iter()))
            .chain(
                self.draft
                    .iter()
                    .filter_map(|d| d.beats.as_ref())
                    .flat_map(beats::Editor::detached_notes),
            )
            .filter(|n| n.detached_dirty())
    }
    pub(crate) fn recovery_fields(&self, owner: &str) -> Vec<(String, String)> {
        let mut fields = Vec::new();
        let mut text = |label: &str, value: &str, composition: Option<&str>| {
            fields.push((format!("{owner}: {label}"), value.into()));
            if let Some(preedit) = composition {
                fields.push((format!("{owner}: {label} (composition)"), preedit.into()));
            }
        };
        if let Some(d) = &self.draft {
            for (label, field) in [
                ("Session title", &d.title),
                ("Session number", &d.number),
                ("Session date", &d.date),
            ] {
                if field.dirty() {
                    text(
                        label,
                        &field.edit.text,
                        field.edit.preedit().map(|(s, _)| s),
                    );
                }
            }
            if d.previous != d.original_previous {
                text("Session previous", &d.previous.to_string(), None);
            }
            if let Some(beats) = &d.beats {
                for (id, title, preedit) in beats.retained_titles() {
                    text(&format!("Beat {id} title"), title, preedit);
                }
            }
        }
        if !self.stale_input.text.is_empty() || self.stale_input.is_composing() {
            text(
                "Detached session input",
                &self.stale_input.text,
                self.stale_input.preedit().map(|(s, _)| s),
            );
        }
        if !self.stale_beat_title.text.is_empty() || self.stale_beat_title.is_composing() {
            text(
                "Detached beat title",
                &self.stale_beat_title.text,
                self.stale_beat_title.preedit().map(|(s, _)| s),
            );
        }
        if let Some(beats) = self.draft.as_ref().and_then(|d| d.beats.as_ref()) {
            for (id, note) in beats.retained_notes() {
                fields.extend(note.recovery_fields(&format!("{owner}: beat {id} notes")));
            }
        }
        fields
    }

    pub(crate) fn dirty_notes(&self) -> impl Iterator<Item = (&'static str, &RichNotesEditor)> {
        self.draft
            .iter()
            .flat_map(|d| NOTE_LABELS.into_iter().zip(d.notes.iter()))
            .filter(|(_, n)| n.is_dirty())
    }
    pub(crate) fn discard_detached_notes(&mut self) {
        self.stale_notes.discard_detached();
        self.stale_beat_title = TextEdit::new("");
        if let Some(d) = &mut self.draft {
            if let Some(b) = &mut d.beats {
                b.discard_detached();
            }
            for n in &mut d.notes {
                n.discard_detached();
            }
        }
    }
    pub(crate) fn candidate(
        &self,
        campaign_id: &str,
        revision: u64,
    ) -> Result<SessionSubmission, String> {
        if self.detached_notes().next().is_some()
            || !self.stale_beat_title.text.is_empty()
            || self.stale_beat_title.is_composing()
        {
            return Err("Copy or discard detached private note input first.".into());
        }
        if self.capture_dirty() {
            return Err("Capture or discard the private note explicitly first.".into());
        }
        let draft = self.draft.as_ref().ok_or("No focused session.")?;
        if draft.campaign_id != campaign_id || draft.revision != revision {
            return Err(
                "Session draft revision or campaign no longer matches; reconcile before applying."
                    .into(),
            );
        }
        draft.candidate()
    }
    /// Host reports authoritative accepted revision separately even if this
    /// draft guard rejects adoption (e.g. a new local edit while in flight).
    pub(crate) fn accept(
        &mut self,
        submission: &SessionSubmission,
        campaign_id: &str,
        revision: u64,
        session: Value,
    ) -> Result<(), String> {
        let d = self.draft.as_ref().ok_or("No focused session.")?;
        if self.detached_notes().next().is_some()
            || self.detached_beat_titles().next().is_some()
            || self.capture_dirty()
            || d.epoch != submission.epoch
            || d.campaign_id != submission.campaign_id
            || d.campaign_id != campaign_id
            || d.revision != submission.expected_revision
            || revision < d.revision
            || revision > d.revision.saturating_add(1)
            || session.get("id").and_then(Value::as_str) != Some(d.id.as_str())
            || d.candidate()?.session != submission.session
        {
            return Err("Session response does not match the current draft.".into());
        }
        if !submission.matches_ack(campaign_id, revision, &session) {
            return Err("Session response does not preserve the submitted fields.".into());
        }
        let mut replacement = Draft::new(campaign_id.to_owned(), revision, session.clone())?;
        if let (Some(mut beat), Some(sub)) = (
            self.draft.as_mut().and_then(|d| d.beats.take()),
            &submission.beats,
        ) {
            let mut scope = beat.scope().clone();
            scope.revision = revision;
            scope.owner_epoch = replacement.epoch;
            let origins = beats::Origins::new(scope.clone(), beat.origins().entries().to_vec())?;
            let ack = beats::Reply { revision, session };
            if let Err(e) = beat.accept(sub, scope, &ack, &ack, origins) {
                self.draft.as_mut().unwrap().beats = Some(beat);
                return Err(e);
            }
            self.retired.extend(beat.reservations().iter().cloned());
            replacement.beats = Some(beat);
        }
        self.draft = Some(replacement);
        Ok(())
    }
    pub(crate) fn rebase_clean(
        &mut self,
        campaign_id: &str,
        revision: u64,
        session: Value,
    ) -> Result<(), String> {
        let d = self.draft.as_ref().ok_or("No focused session.")?;
        if self.detached_notes().next().is_some()
            || self.detached_beat_titles().next().is_some()
            || self.capture_dirty()
            || d.dirty()
            || d.campaign_id != campaign_id
            || revision < d.revision
            || session.get("id").and_then(Value::as_str) != Some(d.id.as_str())
        {
            return Err(
                "Session changed since the draft opened; apply or discard it explicitly.".into(),
            );
        }
        self.keep_reservations();
        self.draft = Some(Draft::new(campaign_id.to_owned(), revision, session)?);
        Ok(())
    }
    pub(crate) fn discard(&mut self) {
        self.keep_reservations();
        self.discard_detached_notes();
        self.capture = capture_input();
        if let Some(d) = &self.draft {
            self.draft = Some(
                Draft::new(d.campaign_id.clone(), d.revision, d.original.clone())
                    .expect("accepted session"),
            );
        }
    }
    pub(crate) fn mode_epoch(&self) -> Option<u64> {
        self.draft.as_ref().map(|draft| draft.epoch)
    }
    pub(crate) fn editing(&self) -> bool {
        self.editing
    }
    pub(crate) fn capture_dirty(&self) -> bool {
        !self.capture.text.is_empty() || self.capture.preedit().is_some()
    }
    pub(crate) fn retained_capture(&self) -> &str {
        &self.capture.text
    }
    #[cfg(test)]
    pub(crate) fn test_set_capture(&mut self, text: &str) {
        let epoch = self.draft.as_ref().expect("accepted session draft").epoch;
        self.capture_for(epoch).text = text.to_owned();
    }
    pub(crate) fn retained_capture_preedit(&self) -> Option<&str> {
        self.capture.preedit().map(|(text, _)| text)
    }
    pub(crate) fn dirty_metadata_changes(&self) -> Option<Vec<SessionMetadataChange>> {
        use SessionMetadataChange as Change;
        if !self.editing
            || self.capture_dirty()
            || self.detached_input_dirty()
            || self.detached_notes().next().is_some()
            || self.detached_beat_titles().next().is_some()
        {
            return None;
        }
        let draft = self.draft.as_ref()?;
        if draft.notes.iter().any(RichNotesEditor::is_dirty)
            || draft.beats.as_ref().is_some_and(beats::Editor::is_dirty)
            || [&draft.title, &draft.number, &draft.date]
                .iter()
                .any(|field| field.edit.is_composing())
        {
            return None;
        }
        let mut changes = Vec::new();
        for (metadata, field) in [
            (Metadata::Title, &draft.title),
            (Metadata::Number, &draft.number),
            (Metadata::Date, &draft.date),
        ] {
            if !field.dirty() {
                continue;
            }
            let (baseline, text) = (field.original.clone(), field.edit.text.clone());
            changes.push(match metadata {
                Metadata::Title => Change::Title { baseline, text },
                Metadata::Number => Change::Number { baseline, text },
                Metadata::Date => Change::Date { baseline, text },
            });
        }
        if draft.previous != draft.original_previous {
            changes.push(Change::Previous {
                baseline: draft.original_previous,
                value: draft.previous,
            });
        }
        (Change::canonical(&changes)
            && changes
                .iter()
                .all(|change| change.matches_accepted(&draft.original)))
        .then_some(changes)
    }

    pub(crate) fn restore_metadata_draft(
        &mut self,
        campaign_id: &str,
        revision: u64,
        session_id: &str,
        accepted: &Value,
        changes: &[SessionMetadataChange],
    ) -> bool {
        use SessionMetadataChange as Change;
        if !self.editing
            || self.is_dirty()
            || self.capture_dirty()
            || self.detached_input_dirty()
            || self.detached_notes().next().is_some()
            || self.detached_beat_titles().next().is_some()
            || !self.matches_owner(campaign_id, revision, session_id, accepted)
            || !Change::canonical(changes)
            || !changes
                .iter()
                .all(|change| change.matches_accepted(accepted))
        {
            return false;
        }
        let Some(draft) = self.draft.as_mut() else {
            return false;
        };
        // Preflight every field and prepare independent buffers. Never
        // partially install a recovered draft if any one field is invalid.
        let mut replacement = Vec::new();
        let mut previous = None;
        for change in changes {
            let (metadata, field, baseline, text) = match change {
                Change::Title { baseline, text } => (Metadata::Title, &draft.title, baseline, text),
                Change::Number { baseline, text } => {
                    (Metadata::Number, &draft.number, baseline, text)
                }
                Change::Date { baseline, text } => (Metadata::Date, &draft.date, baseline, text),
                Change::Previous { baseline, value } => {
                    if draft.original_previous != *baseline || draft.previous != *baseline {
                        return false;
                    }
                    previous = Some(*value);
                    continue;
                }
            };
            if !field.editable || field.original != *baseline || field.edit.text != *baseline {
                return false;
            }
            let mut edit = field.edit.clone();
            edit.replace_text(text.clone());
            if edit.text != *text {
                return false;
            }
            replacement.push((metadata, edit));
        }
        for (metadata, edit) in replacement {
            let field = match metadata {
                Metadata::Title => &mut draft.title,
                Metadata::Number => &mut draft.number,
                Metadata::Date => &mut draft.date,
            };
            field.edit = edit;
        }
        if let Some(previous) = previous {
            draft.previous = previous;
        }
        true
    }

    #[cfg(test)]
    pub(crate) fn test_set_metadata(
        &mut self,
        title: &str,
        number: &str,
        date: &str,
        previous: bool,
    ) {
        let draft = self.draft.as_mut().expect("session draft");
        draft.title.edit.replace_text(title);
        draft.number.edit.replace_text(number);
        draft.date.edit.replace_text(date);
        draft.previous = previous;
    }

    pub(crate) fn single_dirty_beat_title(&self) -> Option<(String, String, String)> {
        if !self.editing
            || self.capture_dirty()
            || self.stale_beat_title_dirty()
            || self.stale_notes.detached_dirty()
        {
            return None;
        }
        let draft = self.draft.as_ref()?;
        if draft.title.dirty()
            || draft.number.dirty()
            || draft.date.dirty()
            || draft.previous != draft.original_previous
            || draft.notes.iter().any(RichNotesEditor::is_dirty)
        {
            return None;
        }
        let beats = draft.beats.as_ref()?;
        let (id, baseline, text) = beats.single_dirty_title()?;
        Some((id.to_owned(), baseline.to_owned(), text.to_owned()))
    }

    pub(crate) fn single_dirty_beat_note_leaf(
        &self,
    ) -> Option<(String, RecoveryNotePath, String, String)> {
        if !self.editing
            || self.capture_dirty()
            || self.detached_input_dirty()
            || self.stale_beat_title_dirty()
            || self.stale_notes.detached_dirty()
        {
            return None;
        }
        let draft = self.draft.as_ref()?;
        if draft.title.dirty()
            || draft.number.dirty()
            || draft.date.dirty()
            || draft.previous != draft.original_previous
            || draft.notes.iter().any(RichNotesEditor::is_dirty)
        {
            return None;
        }
        let (id, path, baseline, text) = draft.beats.as_ref()?.single_dirty_note_leaf()?;
        let children = path
            .steps
            .into_iter()
            .map(|step| match step {
                PathStep::Child(index) => Some(index),
                PathStep::Caption(_) => None,
            })
            .collect::<Option<Vec<_>>>()?;
        Some((
            id.to_owned(),
            RecoveryNotePath {
                root: path.root,
                children,
            },
            baseline,
            text,
        ))
    }
    pub(crate) fn restore_beat_note_leaf(
        &mut self,
        campaign_id: &str,
        revision: u64,
        session_id: &str,
        accepted: &Value,
        (beat_id, path, baseline, text): (&str, &RecoveryNotePath, &str, &str),
    ) -> bool {
        if !self.editing
            || self.is_dirty()
            || self.capture_dirty()
            || self.detached_input_dirty()
            || !self.matches_owner(campaign_id, revision, session_id, accepted)
        {
            return false;
        }
        let path = NotePath {
            root: path.root,
            steps: path.children.iter().copied().map(PathStep::Child).collect(),
        };
        self.draft
            .as_mut()
            .and_then(|d| d.beats.as_mut())
            .is_some_and(|beats| beats.restore_note_leaf(beat_id, &path, baseline, text))
    }
    #[cfg(test)]
    pub(crate) fn test_set_beat_note_leaf(&mut self, id: &str, text: &str) {
        self.draft
            .as_mut()
            .expect("session draft")
            .beats
            .as_mut()
            .expect("beat editor")
            .test_set_note_leaf(id, text);
    }

    pub(crate) fn detached_input_dirty(&self) -> bool {
        !self.stale_input.text.is_empty() || self.stale_input.is_composing()
    }
    #[cfg(test)]
    pub(crate) fn test_set_detached_input(&mut self, text: &str) {
        self.stale_input.text = text.to_owned();
    }
    pub(crate) fn single_dirty_note_leaf(
        &self,
    ) -> Option<(NoteSection, RecoveryNotePath, String, String)> {
        if !self.editing
            || self.capture_dirty()
            || self.detached_input_dirty()
            || self.stale_beat_title_dirty()
            || self.stale_notes.detached_dirty()
        {
            return None;
        }
        let draft = self.draft.as_ref()?;
        if draft.title.dirty()
            || draft.number.dirty()
            || draft.date.dirty()
            || draft.previous != draft.original_previous
            || draft.beats.as_ref().is_some_and(beats::Editor::is_dirty)
        {
            return None;
        }
        let mut dirty = NoteSection::ALL
            .into_iter()
            .zip(&draft.notes)
            .filter(|(_, editor)| editor.is_dirty());
        let (section, editor) = dirty.next()?;
        if dirty.next().is_some() {
            return None;
        }
        let (path, baseline, text) = editor.single_dirty_literal_leaf()?;
        let children = path
            .steps
            .into_iter()
            .map(|step| match step {
                PathStep::Child(index) => Some(index),
                PathStep::Caption(_) => None,
            })
            .collect::<Option<Vec<_>>>()?;
        Some((
            section,
            RecoveryNotePath {
                root: path.root,
                children,
            },
            baseline,
            text,
        ))
    }
    #[cfg(test)]
    pub(crate) fn test_set_where_left_off_text(&mut self, text: &str) {
        self.test_set_note_leaf_text(NoteSection::WhereLeftOff, text);
    }

    #[cfg(test)]
    pub(crate) fn test_set_note_leaf_text(&mut self, section: NoteSection, text: &str) {
        self.draft.as_mut().expect("session draft").notes[section.index()]
            .test_set_first_leaf_text(text);
    }

    pub(crate) fn restore_note_leaf(
        &mut self,
        campaign_id: &str,
        revision: u64,
        session_id: &str,
        accepted: &Value,
        (section, path, baseline, text): (NoteSection, &RecoveryNotePath, &str, &str),
    ) -> bool {
        if !self.editing
            || self.capture_dirty()
            || self.is_dirty()
            || self.detached_input_dirty()
            || !self.matches_owner(campaign_id, revision, session_id, accepted)
        {
            return false;
        }
        let Some(draft) = self.draft.as_mut() else {
            return false;
        };
        let path = NotePath {
            root: path.root,
            steps: path.children.iter().copied().map(PathStep::Child).collect(),
        };
        draft.notes[section.index()].restore_literal_leaf(&path, baseline, text)
    }
    pub(crate) fn restore_beat_title_draft(
        &mut self,
        campaign_id: &str,
        revision: u64,
        session_id: &str,
        accepted: &Value,
        (beat_id, baseline, text): (&str, &str, &str),
    ) -> bool {
        if !self.editing
            || self.is_dirty()
            || self.capture_dirty()
            || !self.matches_owner(campaign_id, revision, session_id, accepted)
        {
            return false;
        }
        self.draft
            .as_mut()
            .and_then(|draft| draft.beats.as_mut())
            .is_some_and(|beats| beats.restore_title_draft(beat_id, baseline, text))
    }
    #[cfg(test)]
    pub(crate) fn test_set_beat_title(&mut self, id: &str, text: &str) {
        self.draft
            .as_mut()
            .expect("session draft")
            .beats
            .as_mut()
            .expect("beat editor")
            .test_set_title(id, text);
    }
    // Recovery capture must bind to the complete exact mounted accepted
    // Session, not just its ID or an equal leaf on a stale sibling snapshot.
    pub(crate) fn matches_note_recovery_owner(
        &self,
        campaign_id: &str,
        revision: u64,
        session_id: &str,
        accepted: &Value,
    ) -> bool {
        self.editing && self.matches_owner(campaign_id, revision, session_id, accepted)
    }
    fn matches_owner(
        &self,
        campaign_id: &str,
        revision: u64,
        session_id: &str,
        accepted: &Value,
    ) -> bool {
        self.draft.as_ref().is_some_and(|draft| {
            draft.campaign_id == campaign_id
                && draft.revision == revision
                && draft.id == session_id
                && &draft.original == accepted
        })
    }
    pub(crate) fn matches_clean_capture_owner(
        &self,
        campaign_id: &str,
        revision: u64,
        session_id: &str,
        accepted: &Value,
    ) -> bool {
        !self.capture_dirty()
            && self.matches_capture_owner(campaign_id, revision, session_id, accepted)
    }
    pub(crate) fn matches_capture_owner(
        &self,
        campaign_id: &str,
        revision: u64,
        session_id: &str,
        accepted: &Value,
    ) -> bool {
        self.draft.as_ref().is_some_and(|draft| {
            !self.editing
                && !self.is_dirty()
                && draft.campaign_id == campaign_id
                && draft.revision == revision
                && draft.id == session_id
                && &draft.original == accepted
        })
    }
    pub(crate) fn restore_capture_text(
        &mut self,
        campaign_id: &str,
        revision: u64,
        session_id: &str,
        accepted: &Value,
        text: String,
    ) -> bool {
        if text.is_empty()
            || text.len() > MAX_CAPTURE_BYTES
            || text.chars().count() > MAX_CAPTURE_BYTES
        {
            return false;
        }
        if !self.matches_clean_capture_owner(campaign_id, revision, session_id, accepted) {
            return false;
        }
        self.capture.replace_text(text);
        self.capture_dirty()
    }
    pub(crate) fn set_editing(&mut self, editing: bool) -> Result<(), String> {
        if self.editing == editing {
            return Ok(());
        }
        if self.is_dirty() || self.capture_dirty() {
            return Err("Apply or discard the current draft before changing session mode.".into());
        }
        self.keep_reservations();
        let d = self.draft.as_mut().ok_or("No focused session.")?;
        d.epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
        if let Some(b) = d.beats.take() {
            let mut scope = b.scope().clone();
            scope.owner_epoch = d.epoch;
            let origins = beats::Origins::new(scope.clone(), b.origins().entries().to_vec())?;
            d.beats = Some(beats::Editor::new(
                scope,
                d.original.clone(),
                origins,
                self.retired.clone(),
            )?);
        }
        self.editing = editing;
        Ok(())
    }
    fn capture_for(&mut self, epoch: u64) -> &mut TextEdit {
        if !self.editing && self.matches(epoch) {
            return &mut self.capture;
        }
        &mut self.stale_input
    }
    pub(crate) fn discard_capture(&mut self) {
        self.capture = capture_input();
        if let Some(d) = &mut self.draft {
            d.epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
        }
    }
    pub(crate) fn capture_candidate(
        &self,
        campaign_id: &str,
        revision: u64,
    ) -> Result<CaptureSubmission, String> {
        let d = self.draft.as_ref().ok_or("No focused session.")?;
        if self.editing || self.is_dirty() || d.campaign_id != campaign_id || d.revision != revision
        {
            return Err(
                "Quick Capture requires the clean, exact active session in Read mode.".into(),
            );
        }
        if self.capture.preedit().is_some() {
            return Err("Finish composing the note before capture.".into());
        }
        if self.capture.text.len() > MAX_CAPTURE_BYTES || self.capture.text.trim().is_empty() {
            return Err("Private note must contain 1–65536 UTF-8 bytes (before trimming).".into());
        }
        let mut expected = d.original.clone();
        expected["happened"]
            .as_array_mut()
            .ok_or("Invalid accepted What happened document.")?
            .push(json!({"type":"p","children":[{"text":self.capture.text.trim()}]}));
        Ok(CaptureSubmission {
            epoch: d.epoch,
            campaign_id: campaign_id.into(),
            expected_revision: revision,
            session_id: d.id.clone(),
            text: self.capture.text.clone(),
            original: d.original.clone(),
            expected,
        })
    }
    pub(crate) fn accept_capture(
        &mut self,
        submission: &CaptureSubmission,
        campaign_id: &str,
        revision: u64,
        record: Value,
    ) -> Result<(), String> {
        if !submission.matches_ack(campaign_id, revision, &record) {
            return Err("Unexpected capture acknowledgement; reconcile before continuing.".into());
        }
        let current = self.capture_candidate(&submission.campaign_id, submission.expected_revision);
        if !current.is_ok_and(|candidate| {
            candidate.epoch == submission.epoch
                && candidate.params() == submission.params()
                && candidate.original == submission.original
        }) {
            return Err("Private capture was acknowledged, but the local draft changed. Review retained text; do not resend the accepted note.".into());
        }
        self.keep_reservations();
        self.draft = Some(Draft::new(campaign_id.into(), revision, record)?);
        self.capture = capture_input();
        self.editing = false;
        Ok(())
    }
    fn matches(&self, epoch: u64) -> bool {
        self.draft.as_ref().is_some_and(|d| d.epoch == epoch)
    }
    fn input(&mut self, epoch: u64, field: Metadata) -> &mut TextEdit {
        if let Some(d) = &mut self.draft
            && d.epoch == epoch
        {
            let field = match field {
                Metadata::Title => &mut d.title,
                Metadata::Number => &mut d.number,
                Metadata::Date => &mut d.date,
            };
            if field.editable {
                return &mut field.edit;
            }
        }
        &mut self.stale_input
    }
    pub(crate) fn image_notes(&self, index: usize) -> Option<&RichNotesEditor> {
        self.draft.as_ref()?.notes.get(index)
    }
    pub(crate) fn image_notes_mut(&mut self, index: usize) -> Option<&mut RichNotesEditor> {
        self.draft.as_mut()?.notes.get_mut(index)
    }
    // Selected accepted read-mode notes may render private artwork and
    // navigate mentions, but never acquire a mutable authoring lens.
    pub(crate) fn beat_image_selection(&self) -> Option<(&str, u64)> {
        self.draft.as_ref()?.beats.as_ref()?.image_selection()
    }
    pub(crate) fn beat_image_notes(&self, id: &str, nonce: u64) -> Option<&RichNotesEditor> {
        self.draft.as_ref()?.beats.as_ref()?.image_notes(id, nonce)
    }
    pub(crate) fn beat_image_notes_mut(
        &mut self,
        id: &str,
        nonce: u64,
    ) -> Option<&mut RichNotesEditor> {
        if !self.editing {
            return None;
        }
        self.draft
            .as_mut()?
            .beats
            .as_mut()?
            .image_notes_mut(id, nonce)
    }
    /// Install only a worker-produced raster cache for the exact currently
    /// selected beat. Read mode must not expose a mutable authoring lens.
    pub(crate) fn install_beat_render_cache(
        &mut self,
        scope: &crate::note_image_authoring::Scope,
        cache: std::sync::Arc<crate::note_image_rendering::PrivateNoteImages>,
    ) -> bool {
        let crate::note_image_authoring::Owner::SessionBeat {
            record_id,
            beat_id,
            selection_epoch,
        } = &scope.owner
        else {
            return false;
        };
        let Some(draft) = self.draft.as_mut() else {
            return false;
        };
        let Some(beats) = draft.beats.as_mut() else {
            return false;
        };
        let owner = beats.scope();
        if owner.session_id != *record_id
            || owner.campaign_id != scope.campaign_id
            || owner.revision != scope.revision
            || owner.host_generation != scope.host_generation
            || owner.package_path != scope.path
        {
            return false;
        }
        let Some(note) = beats.image_notes_mut(beat_id, *selection_epoch) else {
            return false;
        };
        if note.image_scope(scope.clone()) != *scope {
            return false;
        }
        note.install_image_cache(scope, cache);
        true
    }
    pub(crate) fn beat_image_preflight(
        &self,
        guard: &beats::Guard,
        id: &str,
        notes: &Value,
        allowed: bool,
    ) -> Result<(), String> {
        if !allowed
            || !self.editing
            || self.capture_dirty()
            || self.detached_notes().next().is_some()
            || self.stale_beat_title_dirty()
        {
            return Err("Resolve private session input before applying the beat image.".into());
        }
        let draft = self.draft.as_ref().ok_or("Session editor unavailable.")?;
        let base = draft.candidate_base()?;
        draft
            .beats
            .as_ref()
            .ok_or("Beat editor unavailable.")?
            .image_preflight(guard, id, notes, &base)
    }
    pub(crate) fn bind_beat_images(
        &mut self,
        scope: Option<crate::note_image_authoring::Scope>,
    ) -> bool {
        self.draft
            .as_mut()
            .and_then(|d| d.beats.as_mut())
            .is_some_and(|b| b.bind_images(scope))
    }
    fn notes(&mut self, epoch: u64, index: usize) -> &mut RichNotesEditor {
        if let Some(d) = &mut self.draft
            && d.epoch == epoch
            && let Some(editor) = d.notes.get_mut(index)
        {
            return editor;
        }
        &mut self.stale_notes
    }
    pub(crate) fn beat_scope(&self) -> Option<&beats::Scope> {
        self.draft
            .as_ref()?
            .beats
            .as_ref()
            .map(beats::Editor::scope)
    }
    pub(crate) fn detached_beat_titles(&self) -> impl Iterator<Item = (&str, Option<&str>)> {
        std::iter::once((
            self.stale_beat_title.text.as_str(),
            self.stale_beat_title.preedit().map(|(s, _)| s),
        ))
        .chain(
            self.draft
                .iter()
                .filter_map(|d| d.beats.as_ref())
                .map(beats::Editor::detached_title),
        )
        .filter(|(text, preedit)| !text.is_empty() || preedit.is_some())
    }
    pub(crate) fn stale_beat_title_dirty(&self) -> bool {
        !self.stale_beat_title.text.is_empty() || self.stale_beat_title.is_composing()
    }
    pub(crate) fn retained_beats_view(&self, prefix: &str) -> El {
        let mut panel = col().w_full().gap(5.);
        if self.stale_beat_title_dirty() {
            panel = panel
                .child(muted("Detached late beat title"))
                .child(text(&self.stale_beat_title.text).selectable(true).wrap());
            if let Some((p, _)) = self.stale_beat_title.preedit() {
                panel = panel.child(text(p).selectable(true).wrap());
            }
        }
        if let Some(b) = self
            .draft
            .as_ref()
            .and_then(|d| d.beats.as_ref())
            .filter(|b| b.is_dirty())
        {
            panel = panel.child(b.retained_view(prefix));
        }
        panel
    }
    fn keep_reservations(&mut self) {
        if let Some(b) = self.draft.as_ref().and_then(|d| d.beats.as_ref()) {
            self.retired.extend(b.reservations().iter().cloned());
        }
    }
    pub(crate) fn mount_beats(
        &mut self,
        generation: u64,
        path: Option<std::path::PathBuf>,
        mount: (u32, u32, u32),
        entries: Vec<beats::ThreadOriginEntry>,
    ) {
        let Some(d) = &self.draft else {
            return;
        };
        let mut scope = beats::Scope {
            host_generation: generation,
            package_path: path,
            campaign_id: d.campaign_id.clone(),
            revision: d.revision,
            session_id: d.id.clone(),
            owner_epoch: d.epoch,
            mount,
        };
        if d.beats.as_ref().is_some_and(|b| {
            b.scope() == &scope && b.original() == &d.original && b.origins().entries() == entries
        }) || d.dirty()
        {
            return;
        }
        self.keep_reservations();
        let d = self.draft.as_mut().unwrap();
        if d.beats.is_some() {
            d.epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
            scope.owner_epoch = d.epoch;
        }
        match beats::Origins::new(scope.clone(), entries).and_then(|origins| {
            beats::Editor::new(scope, d.original.clone(), origins, self.retired.clone())
        }) {
            Ok(b) => {
                d.beats = Some(b);
                d.beat_error = None;
            }
            Err(e) => {
                d.beats = None;
                d.beat_error = Some(e);
            }
        }
    }
    pub(crate) fn read_beat_event(
        &mut self,
        epoch: u64,
        guard: beats::Guard,
        event: beats::ReadEvent,
    ) -> Result<(), String> {
        if self.editing || self.capture_dirty() || self.is_dirty() || !self.matches(epoch) {
            return Err("Exact clean accepted Session required for beat browsing.".into());
        }
        let d = self.draft.as_mut().ok_or("Session unavailable.")?;
        let b = d
            .beats
            .as_mut()
            .ok_or("Accepted beat browser unavailable.")?;
        let scope = b.scope().clone();
        let result = b.read_event(&scope, &guard, event);
        d.beat_error = result.as_ref().err().cloned();
        result
    }

    pub(crate) fn beat_event(
        &mut self,
        guard: beats::Guard,
        event: beats::Event,
        allowed: bool,
    ) -> Result<(), String> {
        if let Some(d) = self.draft.as_mut()
            && let Some(b) = d.beats.as_mut()
        {
            let scope = b.scope().clone();
            let result = b.event(&scope, &guard, event, allowed && self.editing, || {
                let mut bytes = [0; 16];
                getrandom::fill(&mut bytes)
                    .map_err(|e| format!("Could not create a fresh beat ID: {e}"))?;
                Ok(uuid::Builder::from_random_bytes(bytes)
                    .into_uuid()
                    .to_string())
            });
            d.beat_error = result.as_ref().err().cloned();
            result
        } else {
            Err("Beat editor not mounted.".into())
        }
    }
    pub(crate) fn beat_title_input(
        &mut self,
        guard: &beats::Guard,
        id: &str,
        allowed: bool,
    ) -> &mut TextEdit {
        if let Some(b) = self.draft.as_mut().and_then(|d| d.beats.as_mut()) {
            let scope = b.scope().clone();
            return b.title_input(&scope, guard, id, allowed && self.editing);
        }
        &mut self.stale_beat_title
    }
    pub(crate) fn beat_notes_input(
        &mut self,
        guard: &beats::Guard,
        id: &str,
        allowed: bool,
    ) -> &mut RichNotesEditor {
        if let Some(b) = self.draft.as_mut().and_then(|d| d.beats.as_mut()) {
            let scope = b.scope().clone();
            return b.notes_input(&scope, guard, id, allowed && self.editing);
        }
        &mut self.stale_notes
    }
}

fn tint(hex_code: &str) -> rune::Color {
    hex(hex_code).expect("static session color")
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
fn field<S: 'static>(
    key: String,
    label: &str,
    field: &Field,
    access: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    let body = if field.editable {
        text_input(&field.edit, TextStyle::new(14., 400.))
            .key(key)
            .label(label)
            .single_line()
            .w_full()
            .min_w(0.)
            .min_h(30.)
            .padding(6.)
            .radius(4.)
            .fill(tint("#263239"))
            .border(1., tint("#52686e"))
            .color(tint("#eee7da"))
            .max_len(MAX_FIELD_CHARS)
            .on_edit(access)
    } else {
        muted("Existing value retained unchanged (editing limit).")
    };
    col()
        .w_full()
        .min_w(0.)
        .gap(3.)
        .child(muted(label))
        .child(body)
}

fn read_excerpt(value: &str) -> String {
    let mut end = value.len().min(1024);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    let mut text = value[..end].to_owned();
    if end < value.len() {
        text.push('…');
    }
    text
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn session_read_view<S: 'static>(
    editor: &SessionEditor,
    kit: &Kit,
    prefix: &str,
    lens: fn(&mut S) -> &mut SessionEditor,
    capture: fn(&mut S),
    edit: fn(&mut S),
    discard: fn(&mut S),
    mention_navigation: impl Fn(&str) -> Option<crate::rich_notes_view::MentionNavigation<S>>,
    mode_change_allowed: bool,
    beat_admission: bool,
    read_beat: fn(&mut S, u64, beats::Guard, beats::ReadEvent),
) -> El {
    let Some(d) = &editor.draft else {
        return muted("Select a game session.");
    };
    let epoch = d.epoch;
    let valid = !editor.capture.text.trim().is_empty()
        && editor.capture.text.len() <= MAX_CAPTURE_BYTES
        && editor.capture.preedit().is_none()
        && !d.dirty();
    let mut panel=col().key(format!("{prefix}-session-read-panel")).w_full().min_w(0.).gap(10.).padding(10.)
        .child(heading(format!("Game session · {}",read_excerpt(&d.title.original))))
        .child(muted(format!("Session {} · {} · {}",d.number.original,if d.date.original.is_empty(){"No date".into()}else{read_excerpt(&d.date.original)},if d.original_previous{"Previous"}else{"Upcoming/current"})))
        .child(button(kit,format!("{prefix}-edit"),"Edit session",false,mode_change_allowed && !editor.is_dirty() && !editor.capture_dirty(),move|s|{if lens(s).matches(epoch){edit(s);}}))
        .child(heading("Private Quick Capture"))
        .child(muted("Append one literal private paragraph to What happened. Capture does not save or publish."))
        .child(text_input(&editor.capture,TextStyle::new(14.,400.))
            .key(format!("{prefix}-capture-text")).label("Private quick capture text").w_full().min_w(0.).min_h(80.).padding(7.).radius(4.)
            .fill(tint("#263239")).border(1.,tint("#52686e")).color(tint("#eee7da"))
            .max_len(MAX_CAPTURE_BYTES).return_inserts_newline(true).on_edit(move|s:&mut S|lens(s).capture_for(epoch)))
        .child(muted(format!("{} / {} UTF-8 bytes",editor.capture.text.len(),MAX_CAPTURE_BYTES)))
        .child(row().gap(6.)
            .child(button(kit,format!("{prefix}-capture-submit"),"Capture private note",true,valid,move|s|{if lens(s).matches(epoch){capture(s);}}))
            .child(button(kit,format!("{prefix}-capture-discard"),"Discard capture",false,editor.capture_dirty(),move|s|{if lens(s).matches(epoch){discard(s);}})));
    for (i, (key, label)) in NOTE_KEYS.into_iter().zip(NOTE_LABELS).enumerate() {
        panel = panel.child(heading(label)).child(
            crate::rich_notes_view::rich_notes_read_with_navigation(
                &d.notes[i],
                &format!("{prefix}-read-{key}"),
                mention_navigation(key),
            ),
        );
    }
    let accepted_beats = d.original["beats"].as_array().expect("accepted beats");
    panel = panel.child(heading(format!("Planned beats ({})", accepted_beats.len())));
    if let Some(beats) = &d.beats {
        panel = panel.child(beats::read_view(
            beats,
            kit,
            &format!("{prefix}-read-beats"),
            beat_admission,
            move |s, g, event| read_beat(s, epoch, g, event),
            mention_navigation("beatNotes"),
        ));
    } else {
        // Existing oversized/opaque accepted records retain the bounded
        // title/status summary rather than silently losing their display.
        for beat in accepted_beats.iter().take(MAX_VISIBLE_BEATS) {
            panel = panel.child(muted(format!(
                "{} · {}",
                read_excerpt(beat["title"].as_str().unwrap_or("")),
                beat["status"].as_str().unwrap_or("")
            )));
        }
    }
    if let Some(error) = &d.beat_error {
        panel = panel.child(muted(error));
    }
    panel.child(muted(format!(
        "{} recorded visits and {} references retained unchanged.",
        d.original["visits"].as_array().map_or(0, Vec::len),
        d.original["links"].as_array().map_or(0, Vec::len)
    )))
}

/// Explicit host callbacks; they must submit the candidate with its accepted
/// revision or discard it. This helper never invokes an RPC itself.
pub(crate) fn session_view<S: 'static>(
    editor: &SessionEditor,
    kit: &Kit,
    prefix: &str,
    lens: fn(&mut S) -> &mut SessionEditor,
    actions: OwnerActions<S>,
) -> El {
    let OwnerActions {
        apply,
        discard,
        note_admission,
    } = actions;
    let Some(d) = &editor.draft else {
        return muted("Select a game session.");
    };
    let epoch = d.epoch;
    let mut panel = col()
        .key(format!("{prefix}-session-edit-panel"))
        .w_full()
        .min_w(0.)
        .gap(10.)
        .padding(10.)
        .child(heading("Game session"))
        .child(muted(if d.dirty() {
            "Unsaved session draft"
        } else {
            "Accepted working session"
        }))
        .child(
            row()
                .gap(6.)
                .child(button(
                    kit,
                    format!("{prefix}-apply"),
                    "Apply changes",
                    true,
                    d.dirty(),
                    move |s: &mut S| {
                        if lens(s).matches(epoch) {
                            apply(s);
                        }
                    },
                ))
                .child(button(
                    kit,
                    format!("{prefix}-discard"),
                    "Discard draft",
                    false,
                    d.dirty(),
                    move |s: &mut S| {
                        if lens(s).matches(epoch) {
                            discard(s);
                        }
                    },
                )),
        )
        .child(field(
            format!("{prefix}-title"),
            "Session title",
            &d.title,
            move |s: &mut S| lens(s).input(epoch, Metadata::Title),
        ))
        .child(
            row()
                .gap(6.)
                .child(
                    field(
                        format!("{prefix}-number"),
                        "Number",
                        &d.number,
                        move |s: &mut S| lens(s).input(epoch, Metadata::Number),
                    )
                    .grow(1.),
                )
                .child(
                    field(
                        format!("{prefix}-date"),
                        "Date",
                        &d.date,
                        move |s: &mut S| lens(s).input(epoch, Metadata::Date),
                    )
                    .grow(2.),
                ),
        )
        .child(button(
            kit,
            format!("{prefix}-previous"),
            if d.previous {
                "Previous session ✓"
            } else {
                "Upcoming/current session"
            },
            d.previous,
            true,
            move |s: &mut S| {
                if let Some(d) = &mut lens(s).draft
                    && d.epoch == epoch
                {
                    d.previous = !d.previous;
                }
            },
        ))
        .child(heading("Session notes"));
    for (i, (key, label)) in NOTE_KEYS.into_iter().zip(NOTE_LABELS).enumerate() {
        panel = panel.child(
            col()
                .w_full()
                .min_w(0.)
                .gap(5.)
                .child(heading(label))
                .child(rich_notes_view(
                    &d.notes[i],
                    &format!("{prefix}-{key}"),
                    move |s: &mut S| lens(s).notes(epoch, i),
                    note_admission,
                )),
        );
    }
    if let Some(e) = &d.beat_error {
        panel = panel.child(muted(e));
    }
    if prefix == "retained-session" {
        panel = panel.child(editor.retained_beats_view(prefix));
    } else if let Some(b) = &d.beats {
        panel = panel.child(beats::editor_view(
            b,
            kit,
            &format!("{prefix}-beats"),
            beats::Admission {
                actions_blocked: !editor.editing,
                input_blocked: !editor.editing,
            },
            beats::ViewActions {
                context: (lens, note_admission),
                event: |(lens, note_admission), s: &mut S, g, e| {
                    let allowed = note_admission(s);
                    let _ = lens(s).beat_event(g, e, allowed);
                },
                title: |(lens, note_admission), s: &mut S, g: &beats::Guard, id: &str| {
                    let allowed = note_admission(s);
                    lens(s).beat_title_input(g, id, allowed)
                },
                notes: |(lens, note_admission), s: &mut S, g: &beats::Guard, id: &str| {
                    let allowed = note_admission(s);
                    lens(s).beat_notes_input(g, id, allowed)
                },
                note_admission,
                image_preflight: |(lens, note_admission), s: &mut S, g, id, notes| {
                    let allowed = note_admission(s);
                    lens(s).beat_image_preflight(g, id, notes, allowed)
                },
            },
        ));
    } else {
        panel =
            panel.child(muted(d.beat_error.as_deref().unwrap_or(
                "Beat editing unavailable until the exact owner is mounted.",
            )));
    }
    panel.child(muted(format!("{} recorded visits and {} references retained unchanged. Visit/place authoring is separate; no recorded visits or party knowledge changes from this editor.",d.original["visits"].as_array().map_or(0,Vec::len),d.original["links"].as_array().map_or(0,Vec::len))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    fn fixture() -> Value {
        json!({
            "id":"session-1","title":"Market day","number":7,"date":"2026-12-05","previous":false,
            "whereLeftOff":[{"type":"p","children":[{"text":"Reached the town","bold":true}]}],
            "prep":[{"type":"h2","children":[{"text":"Private clue","italic":true,"futureMark":{"keep":true}}]},
                {"type":"custom","children":[{"text":"Opaque"}],"unknown":3}],
            "happened":[{"type":"p","children":[{"text":"Talked to a guard"}]}],
            "summary":[{"type":"p","children":[{"text":"Public recap"}]}],
            "beats":[
                {"id":"beat-a","title":"Find the courier","status":"planned","notes":[{"type":"p","children":[{"text":"Retain notes"}]}],"place":{"kind":"location","locationId":"old-place"},"future":{"keep":true}},
                {"id":"beat-b","title":"Return to market","status":"happened","notes":[{"type":"p","children":[{"text":"History"}]}],"place":{"kind":"pin","mapId":"old-map","pinId":"old-pin"}}
            ],
            "visits":[{"id":"visit-old","locationId":"old-place","pin":{"mapId":"old-map","pinId":"old-pin"},"note":"Exact history"}],
            "links":[{"kind":"npc","targetId":"missing-npc","label":"Preserve historical reference"}],
            "futureOpaque":{"fields":[3,true,null]}
        })
    }

    fn editor() -> SessionEditor {
        let mut editor = SessionEditor::default();
        editor.open("campaign-1".into(), 8, fixture()).unwrap();
        editor.mount_beats(1, None, (1, 2, 3), vec![]);
        editor
    }

    #[test]
    fn metadata_recovery_keeps_literal_invalid_input_and_exact_accepted_record() {
        let mut source = editor();
        source.set_editing(true).unwrap();
        source.test_set_metadata("  New title 🐉  ", "not a number", "", true);
        let changes = source.dirty_metadata_changes().unwrap();
        assert_eq!(changes.len(), 4);
        assert!(source.candidate("campaign-1", 8).is_err());
        let accepted = fixture();
        let mut target = editor();
        target.set_editing(true).unwrap();
        let mut mismatched = changes.clone();
        mismatched[1] = SessionMetadataChange::Number {
            baseline: "8".into(),
            text: "not a number".into(),
        };
        assert!(!target.restore_metadata_draft(
            "campaign-1",
            8,
            "session-1",
            &accepted,
            &mismatched
        ));
        assert!(!target.is_dirty());
        assert!(!target.restore_metadata_draft("campaign-1", 9, "session-1", &accepted, &changes));
        assert!(!target.restore_metadata_draft("campaign-1", 8, "wrong", &accepted, &changes));
        assert!(target.restore_metadata_draft("campaign-1", 8, "session-1", &accepted, &changes));
        assert_eq!(target.dirty_metadata_changes(), Some(changes));
        assert!(target.candidate("campaign-1", 8).is_err());
        target.test_set_metadata("  New title 🐉  ", "12", "", true);
        let mut expected = accepted.clone();
        expected["title"] = json!("New title 🐉");
        expected["number"] = json!(12);
        expected["date"] = json!("");
        expected["previous"] = json!(true);
        assert_eq!(
            target.candidate("campaign-1", 8).unwrap().session(),
            &expected
        );
        assert_eq!(accepted, fixture());
        target.discard();
        assert!(!target.is_dirty());
        assert_eq!(
            target.candidate("campaign-1", 8).unwrap().session(),
            &accepted
        );
    }

    #[test]
    fn metadata_recovery_declines_mixed_note_and_detached_input() {
        let mut editor = editor();
        editor.set_editing(true).unwrap();
        editor.test_set_metadata("New title", "7", "2026-12-05", false);
        assert_eq!(editor.dirty_metadata_changes().unwrap().len(), 1);
        editor.test_set_where_left_off_text("Mixed private note");
        assert!(editor.dirty_metadata_changes().is_none());
        editor.discard();
        editor.test_set_metadata("New title", "7", "2026-12-05", false);
        editor.test_set_detached_input("detached");
        assert!(editor.dirty_metadata_changes().is_none());
    }

    #[test]
    fn exact_where_left_off_literal_recovers_only_in_local_edit_buffer() {
        let mut accepted = fixture();
        accepted["whereLeftOff"] = json!([{"type":"p","children":[{"text":"Accepted baseline"}]}]);
        let mut editor = SessionEditor::default();
        editor
            .open("campaign-1".into(), 8, accepted.clone())
            .unwrap();
        editor.set_editing(true).unwrap();
        editor.test_set_where_left_off_text("Local recovered 🐉");
        let (section, path, baseline, text) = editor.single_dirty_note_leaf().unwrap();
        assert_eq!(section, NoteSection::WhereLeftOff);
        assert_eq!(
            (baseline.as_str(), text.as_str()),
            ("Accepted baseline", "Local recovered 🐉")
        );
        editor.discard();
        editor
            .open("campaign-1".into(), 8, accepted.clone())
            .unwrap();
        editor.set_editing(true).unwrap();
        assert!(editor.restore_note_leaf(
            "campaign-1",
            8,
            "session-1",
            &accepted,
            (section, &path, &baseline, &text)
        ));
        assert_eq!(
            editor.candidate("campaign-1", 8).unwrap().session["whereLeftOff"],
            json!([{"type":"p","children":[{"text":"Local recovered 🐉"}]}])
        );
        assert_eq!(
            accepted["whereLeftOff"],
            json!([{"type":"p","children":[{"text":"Accepted baseline"}]}])
        );
        assert!(!editor.restore_note_leaf(
            "campaign-1",
            9,
            "session-1",
            &accepted,
            (section, &path, &baseline, &text)
        ));
    }

    #[test]
    fn exact_session_note_recovery_each_section_preserves_whole_raw_record() {
        for section in NoteSection::ALL {
            let mut accepted = fixture();
            let key = section.record_key();
            accepted[key] = json!([
                {"type":"p","children":[{"text":"Accepted exact literal"}]},
                {"type":"future","children":[{"text":"KEEP OPAQUE"}],"extra":{"exact":[false,0,null]}}
            ]);
            let mut editor = SessionEditor::default();
            editor
                .open("campaign-1".into(), 8, accepted.clone())
                .unwrap();
            editor.set_editing(true).unwrap();
            editor.test_set_note_leaf_text(section, "Recovered 🐉");
            let (captured, path, baseline, text) = editor.single_dirty_note_leaf().unwrap();
            assert_eq!(captured, section);
            assert_eq!(baseline, "Accepted exact literal");
            assert_eq!(text, "Recovered 🐉");
            editor.discard();
            editor
                .open("campaign-1".into(), 8, accepted.clone())
                .unwrap();
            editor.set_editing(true).unwrap();
            let wrong = NoteSection::ALL
                .into_iter()
                .find(|other| *other != section)
                .unwrap();
            assert!(!editor.restore_note_leaf(
                "campaign-1",
                8,
                "session-1",
                &accepted,
                (wrong, &path, &baseline, &text),
            ));
            assert!(editor.restore_note_leaf(
                "campaign-1",
                8,
                "session-1",
                &accepted,
                (section, &path, &baseline, &text),
            ));
            let mut expected = accepted.clone();
            expected[key][0]["children"][0]["text"] = json!("Recovered 🐉");
            assert_eq!(editor.candidate("campaign-1", 8).unwrap().session, expected);
            // Explicit discard retains every accepted field and opaque node.
            editor.discard();
            editor
                .open("campaign-1".into(), 8, accepted.clone())
                .unwrap();
            editor.set_editing(true).unwrap();
            assert_eq!(editor.candidate("campaign-1", 8).unwrap().session, accepted);
        }
    }

    #[test]
    fn exact_session_note_recovery_refuses_two_dirty_sections_or_a_marked_leaf() {
        let mut accepted = fixture();
        for key in ["whereLeftOff", "prep"] {
            accepted[key] = json!([{"type":"p","children":[{"text":"Accepted"}]}]);
        }
        let mut editor = SessionEditor::default();
        editor.open("campaign-1".into(), 8, accepted).unwrap();
        editor.set_editing(true).unwrap();
        editor.test_set_note_leaf_text(NoteSection::WhereLeftOff, "Changed one");
        editor.test_set_note_leaf_text(NoteSection::Prep, "Changed two");
        assert!(editor.single_dirty_note_leaf().is_none());

        let mut marked = SessionEditor::default();
        marked.open("campaign-1".into(), 8, fixture()).unwrap();
        marked.set_editing(true).unwrap();
        marked.test_set_note_leaf_text(NoteSection::Prep, "Changed marked leaf");
        assert!(marked.single_dirty_note_leaf().is_none());
    }

    #[test]
    fn candidate_edits_only_fields_and_reorders_whole_beat_records() {
        let mut editor = editor();
        editor.set_editing(true).unwrap();
        assert_eq!(
            editor.candidate("campaign-1", 8).unwrap().session,
            fixture()
        );
        let epoch = editor.draft.as_ref().unwrap().epoch;
        editor.input(epoch, Metadata::Title).text = " Revised market ".into();
        editor.input(epoch, Metadata::Number).text = "9".into();
        editor.input(epoch, Metadata::Date).text = "2026-12-06".into();
        let guard = editor
            .draft
            .as_ref()
            .unwrap()
            .beats
            .as_ref()
            .unwrap()
            .guard();
        editor
            .beat_event(guard, beats::Event::Select("beat-a".into()), true)
            .unwrap();
        let guard = editor
            .draft
            .as_ref()
            .unwrap()
            .beats
            .as_ref()
            .unwrap()
            .guard();
        editor.beat_title_input(&guard, "beat-a", true).text = "Changed title".into();
        editor
            .beat_event(
                guard,
                beats::Event::Status {
                    beat_id: "beat-a".into(),
                    status: beats::Status::Skipped,
                },
                true,
            )
            .unwrap();
        let guard = editor
            .draft
            .as_ref()
            .unwrap()
            .beats
            .as_ref()
            .unwrap()
            .guard();
        editor
            .beat_event(
                guard,
                beats::Event::Move {
                    beat_id: "beat-a".into(),
                    to: 1,
                },
                true,
            )
            .unwrap();
        let submission = editor.candidate("campaign-1", 8).unwrap();
        let mut expected = fixture();
        expected["title"] = json!("Revised market");
        expected["number"] = json!(9);
        expected["date"] = json!("2026-12-06");
        expected["beats"][0]["title"] = json!("Changed title");
        expected["beats"][0]["status"] = json!("skipped");
        expected["beats"].as_array_mut().unwrap().swap(0, 1);
        assert_eq!(submission.session, expected);
        assert_eq!(submission.params()["expectedRevision"], 8);
        assert_eq!(submission.campaign_id(), "campaign-1");
        assert_eq!(submission.expected_revision(), 8);
        assert_eq!(submission.session(), &expected);
        assert!(
            editor
                .accept(&submission, "campaign-1", 10, expected.clone())
                .is_err()
        );
        assert!(
            editor
                .accept(&submission, "other-campaign", 9, expected.clone())
                .is_err()
        );
        assert!(editor.is_dirty());
        assert!(editor.clear().is_err());
        assert!(editor.candidate("campaign-2", 8).is_err());
        assert!(editor.candidate("campaign-1", 9).is_err());
        editor
            .accept(&submission, "campaign-1", 9, expected.clone())
            .unwrap();
        assert!(!editor.is_dirty());
        assert_eq!(editor.candidate("campaign-1", 9).unwrap().session, expected);
        // Old callbacks do not edit replacement record or its note leaves.
        editor.input(epoch, Metadata::Title).text = "late".into();

        assert!(!editor.is_dirty());
    }

    #[test]
    fn exact_retained_session_links_accept_only_unmodified_id_and_label() {
        let mut raw = fixture();
        raw["links"] = json!([{"kind":"npc","targetId":" same ","label":"  historic  "},{"kind":"npc","targetId":"same","label":"different"}]);
        let mut editor = SessionEditor::default();
        editor.open("campaign-1".into(), 8, raw.clone()).unwrap();
        let epoch = editor.draft.as_ref().unwrap().epoch;
        editor.input(epoch, Metadata::Title).text = " revised ".into();
        let submitted = editor.candidate("campaign-1", 8).unwrap();
        let mut response = submitted.session().clone();
        assert_eq!(response["links"], raw["links"]);
        response["links"][0]["targetId"] = json!("same");
        assert!(
            editor
                .accept(&submitted, "campaign-1", 9, response)
                .is_err()
        );
        editor
            .accept(&submitted, "campaign-1", 9, submitted.session().clone())
            .unwrap();
    }
    #[test]
    fn invalid_number_and_stale_completion_never_erase_draft() {
        let mut editor = editor();
        let epoch = editor.draft.as_ref().unwrap().epoch;
        editor.input(epoch, Metadata::Number).text = "0".into();
        assert!(editor.candidate("campaign-1", 8).is_err());
        editor.input(epoch, Metadata::Number).text = "10".into();
        let submitted = editor.candidate("campaign-1", 8).unwrap();
        let mut dropped = submitted.session().clone();
        dropped["visits"] = json!([]);
        assert!(editor.accept(&submitted, "campaign-1", 9, dropped).is_err());
        let mut dropped = submitted.session().clone();
        dropped["beats"][0]["place"] = Value::Null;
        assert!(editor.accept(&submitted, "campaign-1", 9, dropped).is_err());
        assert_eq!(
            editor.candidate("campaign-1", 8).unwrap().session(),
            submitted.session()
        );

        editor.input(epoch, Metadata::Title).text = "New local draft".into();
        assert!(
            editor
                .accept(&submitted, "campaign-1", 9, submitted.session.clone())
                .is_err()
        );
        assert_eq!(
            editor.candidate("campaign-1", 8).unwrap().session["title"],
            "New local draft"
        );
        editor.discard();
        assert_eq!(
            editor.candidate("campaign-1", 8).unwrap().session,
            fixture()
        );
        editor.clear().unwrap();
        assert!(editor.identity().is_none());
    }

    #[test]
    fn private_capture_exact_raw_append_utf8_bound_and_stale_ack() {
        let mut editor = editor();
        let original = fixture();
        let epoch = editor.draft.as_ref().unwrap().epoch;
        editor.capture_for(epoch).text = "   ".into();
        assert!(editor.capture_candidate("campaign-1", 8).is_err());
        assert!(editor.capture_dirty());
        editor.capture_for(epoch).text = "🦀".repeat(MAX_CAPTURE_BYTES / 4);
        assert!(editor.capture_candidate("campaign-1", 8).is_ok());
        editor.capture_for(epoch).text.push(' ');
        assert!(editor.capture_candidate("campaign-1", 8).is_err());
        editor.discard_capture();
        let epoch = editor.draft.as_ref().unwrap().epoch;
        editor.capture_for(epoch).text = "  <img> literal
PRIVATE_CAPTURE_CANARY   "
            .into();
        assert!(editor.set_editing(true).is_err());
        assert!(editor.candidate("campaign-1", 8).is_err());
        let submission = editor.capture_candidate("campaign-1", 8).unwrap();
        assert_eq!(
            submission.params()["text"],
            "  <img> literal
PRIVATE_CAPTURE_CANARY   "
        );
        let mut expected = original.clone();
        expected["happened"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type":"p","children":[{"text":"<img> literal
PRIVATE_CAPTURE_CANARY"}]}));
        assert!(submission.matches_ack("campaign-1", 9, &expected));
        assert!(!submission.matches_ack("campaign-1", 8, &expected));
        let mut altered = expected.clone();
        altered["visits"] = json!([]);
        assert!(!submission.matches_ack("campaign-1", 9, &altered));
        editor.capture_for(epoch).text.push_str("late");
        assert!(
            editor
                .accept_capture(&submission, "campaign-1", 9, expected.clone())
                .is_err()
        );
        assert!(editor.retained_capture().ends_with("late"));
        editor.capture_for(epoch).text = submission.text.clone();
        editor
            .accept_capture(&submission, "campaign-1", 9, expected.clone())
            .unwrap();
        assert!(!editor.capture_dirty());
        assert!(!editor.editing());
        assert_eq!(editor.draft.as_ref().unwrap().original, expected);
        editor.capture_for(epoch).text = "stale".into();
        assert!(!editor.capture_dirty());
        editor.set_editing(true).unwrap();
        let new_epoch = editor.draft.as_ref().unwrap().epoch;
        editor.input(new_epoch, Metadata::Title).text = "dirty whole session".into();
        assert!(editor.set_editing(false).is_err());
        assert!(editor.capture_candidate("campaign-1", 9).is_err());
    }
    #[test]
    fn recovered_private_capture_restores_only_to_exact_clean_read_session() {
        let mut editor = editor();
        let original = fixture();
        let text = "  recovered literal 🐉\nPRIVATE_CAPTURE_CANARY  ".to_owned();
        assert!(!editor.restore_capture_text(
            "other-campaign",
            8,
            "session-1",
            &original,
            text.clone()
        ));
        assert!(!editor.restore_capture_text(
            "campaign-1",
            9,
            "session-1",
            &original,
            text.clone()
        ));
        assert!(!editor.restore_capture_text(
            "campaign-1",
            8,
            "other-session",
            &original,
            text.clone()
        ));
        assert!(!editor.restore_capture_text(
            "campaign-1",
            8,
            "session-1",
            &json!({"id":"session-1"}),
            text.clone()
        ));
        assert!(!editor.restore_capture_text(
            "campaign-1",
            8,
            "session-1",
            &original,
            "x".repeat(MAX_CAPTURE_BYTES + 1)
        ));
        assert!(!editor.capture_dirty());
        assert!(editor.restore_capture_text("campaign-1", 8, "session-1", &original, text.clone()));
        assert_eq!(editor.retained_capture(), text);
        let submission = editor.capture_candidate("campaign-1", 8).unwrap();
        assert_eq!(submission.params()["text"], text);
        assert_eq!(original, fixture());
        assert_eq!(submission.original(), &original);

        editor.discard_capture();
        editor.set_editing(true).unwrap();
        let epoch = editor.draft.as_ref().unwrap().epoch;
        editor.input(epoch, Metadata::Title).text = "another local draft".into();
        assert!(!editor.restore_capture_text(
            "campaign-1",
            8,
            "session-1",
            &original,
            "must remain absent".into()
        ));
        assert_eq!(editor.retained_capture(), "");
        assert_eq!(
            editor.capture_candidate("campaign-1", 8).unwrap_err(),
            "Quick Capture requires the clean, exact active session in Read mode."
        );
    }
    #[test]
    fn accepted_beat_read_events_never_mount_mutable_input_and_revoke_on_mode_change() {
        let mut editor = editor();
        let draft = editor.draft.as_ref().unwrap();
        let epoch = draft.epoch;
        let guard = draft.beats.as_ref().unwrap().guard();
        editor
            .read_beat_event(
                epoch,
                guard.clone(),
                beats::ReadEvent::Select("beat-b".into()),
            )
            .unwrap();
        assert!(!editor.is_dirty());
        let (id, nonce) = editor.beat_image_selection().unwrap();
        let id = id.to_owned();
        assert_eq!(id, "beat-b");
        assert_eq!(
            editor
                .beat_image_notes(&id, nonce)
                .unwrap()
                .document()
                .as_value(),
            &fixture()["beats"][1]["notes"]
        );
        assert!(editor.beat_image_notes_mut(&id, nonce).is_none());
        assert!(
            editor
                .read_beat_event(
                    epoch,
                    guard.clone(),
                    beats::ReadEvent::Select("beat-a".into())
                )
                .is_err()
        );
        assert_eq!(
            editor.candidate("campaign-1", 8).unwrap().session,
            fixture()
        );
        editor.set_editing(true).unwrap();
        assert!(editor.beat_image_selection().is_none());
        assert!(
            editor
                .read_beat_event(epoch, guard, beats::ReadEvent::Select("beat-a".into()))
                .is_err()
        );
        assert!(!editor.is_dirty());
    }

    #[test]
    fn accepted_beat_read_raster_install_is_exact_and_does_not_admit_mutable_notes() {
        use crate::{note_image_authoring as media, note_image_rendering as raster};
        use base64::{Engine, engine::general_purpose::STANDARD};
        let mut raw = fixture();
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            24,
            16,
            image::Rgba([201, 23, 174, 255]),
        ))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
        let url = format!(
            "data:image/png;base64,{}",
            STANDARD.encode(bytes.into_inner())
        );
        raw["beats"][0]["notes"] = json!([{"type":"img","url":url,"children":[{"text":""}]}]);
        let mut editor = SessionEditor::default();
        editor.open("campaign-1".into(), 8, raw.clone()).unwrap();
        editor.mount_beats(1, None, (1, 2, 3), vec![]);
        let draft = editor.draft.as_ref().unwrap();
        editor
            .read_beat_event(
                draft.epoch,
                draft.beats.as_ref().unwrap().guard(),
                beats::ReadEvent::Select("beat-a".into()),
            )
            .unwrap();
        let (id, nonce) = editor.beat_image_selection().unwrap();
        let id = id.to_owned();
        let scope = editor
            .beat_image_notes(&id, nonce)
            .unwrap()
            .image_scope(media::Scope {
                host_generation: 1,
                campaign_id: "campaign-1".into(),
                path: None,
                revision: 8,
                owner: media::Owner::SessionBeat {
                    record_id: "session-1".into(),
                    beat_id: id.clone(),
                    selection_epoch: nonce,
                },
                editor_epoch: 0,
                structure_epoch: 0,
            });
        editor.bind_beat_images(Some(scope.clone()));
        let request = editor
            .beat_image_notes(&id, nonce)
            .unwrap()
            .image_render_request()
            .unwrap();
        let cache = std::sync::Arc::new(raster::PrivateNoteImages::prepare(vec![request]).unwrap());
        let mut stale = scope.clone();
        if let media::Owner::SessionBeat {
            selection_epoch, ..
        } = &mut stale.owner
        {
            *selection_epoch += 1;
        }
        assert!(!editor.install_beat_render_cache(&stale, cache.clone()));
        stale = scope.clone();
        stale.revision += 1;
        assert!(!editor.install_beat_render_cache(&stale, cache.clone()));
        stale = scope.clone();
        stale.editor_epoch += 1;
        assert!(!editor.install_beat_render_cache(&stale, cache.clone()));
        assert!(editor.install_beat_render_cache(&scope, cache));
        assert!(editor.beat_image_notes_mut(&id, nonce).is_none());
        assert!(!editor.is_dirty());
        assert_eq!(editor.candidate("campaign-1", 8).unwrap().session, raw);
        fn read_image(s: &Fixture, _: &mut Cx<Fixture>) -> El {
            beats::read_view(
                s.editor.draft.as_ref().unwrap().beats.as_ref().unwrap(),
                &Kit::neutral(true),
                "beat-read",
                true,
                |_: &mut Fixture, _, _| {},
                None,
            )
        }
        let mut rt = Runtime::new(
            Fixture { editor },
            read_image,
            (1000., 800.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        assert!(
            rt.find("beat-read-notes-image-0").is_some(),
            "exact read-only raster rendered"
        );
    }

    #[test]
    fn rune_read_capture_retains_composition_and_literal_text() {
        fn read(s: &Fixture, _: &mut Cx<Fixture>) -> El {
            session_read_view(
                &s.editor,
                &Kit::neutral(true),
                "session",
                |s: &mut Fixture| &mut s.editor,
                |_| {},
                |s| {
                    s.editor.set_editing(true).unwrap();
                },
                |s| s.editor.discard_capture(),
                |_| None,
                true,
                !s.editor.capture_dirty() && !s.editor.is_dirty(),
                |s, epoch, g, event| {
                    s.editor.read_beat_event(epoch, g, event).unwrap();
                },
            )
        }
        let mut rt = Runtime::new(
            Fixture { editor: editor() },
            read,
            (1000., 1800.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        assert!(rt.find("session-title").is_none());
        tap(&mut rt, "session-read-beats-row-1");
        assert_eq!(rt.state.editor.beat_image_selection().unwrap().0, "beat-b");
        assert!(rt.find("session-beats-title").is_none());
        assert!(!rt.state.editor.is_dirty());
        tap(&mut rt, "session-read-beats-row-1");
        assert!(rt.state.editor.beat_image_selection().is_none());
        tap(&mut rt, "session-capture-text");
        rt.paste("Private note");
        settle(&mut rt);
        let submission = rt.state.editor.capture_candidate("campaign-1", 8).unwrap();
        // A composition that races a successful acknowledgement must remain
        // recoverable separately from the submitted literal text.
        rt.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt);
        assert_eq!(rt.state.editor.retained_capture(), "Private note");
        assert_eq!(rt.state.editor.retained_capture_preedit(), Some("追加"));
        assert!(rt.state.editor.capture_candidate("campaign-1", 8).is_err());
        assert!(
            rt.state
                .editor
                .accept_capture(&submission, "campaign-1", 9, submission.expected.clone())
                .is_err()
        );
        assert_eq!(rt.state.editor.retained_capture_preedit(), Some("追加"));
    }
    struct Fixture {
        editor: SessionEditor,
    }
    fn view(s: &Fixture, _: &mut Cx<Fixture>) -> El {
        session_view(
            &s.editor,
            &Kit::neutral(true),
            "session",
            |s: &mut Fixture| &mut s.editor,
            OwnerActions {
                apply: |_| {},
                discard: |s: &mut Fixture| s.editor.discard(),
                note_admission: |_| true,
            },
        )
    }
    fn settle(rt: &mut Runtime<Fixture>) {
        for _ in 0..300 {
            if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                return;
            }
        }
        panic!("Rune session fixture never settled");
    }
    fn tap(rt: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = rt.find(key).expect("mounted session control");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }
    #[test]
    fn session_read_and_edit_root_identity_retains_same_mode_input_and_exact_record() {
        use rune::{Key, KeyEvent, Mods};

        fn mode_view(s: &Fixture, cx: &mut Cx<Fixture>) -> El {
            let panel = if s.editor.editing() {
                view(s, cx)
            } else {
                session_read_view(
                    &s.editor,
                    &Kit::neutral(true),
                    "session",
                    |s: &mut Fixture| &mut s.editor,
                    |_| {},
                    |s| s.editor.set_editing(true).unwrap(),
                    |s| s.editor.discard_capture(),
                    |_| None,
                    true,
                    !s.editor.capture_dirty() && !s.editor.is_dirty(),
                    |s, epoch, guard, event| {
                        s.editor.read_beat_event(epoch, guard, event).unwrap();
                    },
                )
            };
            // The ordinary outer owner stays mounted across the change. The
            // two incompatible mode roots must have distinct semantic paths.
            col()
                .key("session-mode-test-owner")
                .w_full()
                .gap(6.)
                .child(panel)
        }

        fn live_path(rt: &Runtime<Fixture>, key: &str) -> String {
            let elements = rt.elements();
            let found = elements
                .iter()
                .filter(|element| !element.exiting && element.key.as_deref() == Some(key))
                .collect::<Vec<_>>();
            assert_eq!(found.len(), 1, "exact mounted key {key}");
            found[0].path.clone()
        }

        let mut rt = Runtime::new(
            Fixture { editor: editor() },
            mode_view,
            (1200., 2000.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        let read_path = live_path(&rt, "session-session-read-panel");
        assert!(rt.find("session-session-edit-panel").is_none());
        assert!(rt.find("session-title").is_none());
        let capture_path = live_path(&rt, "session-capture-text");
        tap(&mut rt, "session-capture-text");
        rt.paste("Private literal capture");
        settle(&mut rt);
        rt.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
        settle(&mut rt);
        rt.update(|_, _| {});
        settle(&mut rt);
        assert_eq!(live_path(&rt, "session-session-read-panel"), read_path);
        assert_eq!(live_path(&rt, "session-capture-text"), capture_path);
        assert_eq!(rt.presented_focus_key(), Some("session-capture-text"));
        assert_eq!(
            rt.state.editor.retained_capture(),
            "Private literal capture"
        );
        assert_eq!(rt.state.editor.retained_capture_preedit(), Some("未確定"));
        assert!(rt.state.editor.set_editing(true).is_err());
        rt.update(|s, _| {
            s.editor.capture.cancel_composition();
        });
        settle(&mut rt);
        tap(&mut rt, "session-capture-discard");
        assert!(!rt.state.editor.capture_dirty());
        assert_eq!(rt.state.editor.draft.as_ref().unwrap().original, fixture());

        // The real Read control transitions to the existing guarded edit
        // mode. No positional root is reused between these different views.
        tap(&mut rt, "session-edit");
        let edit_path = live_path(&rt, "session-session-edit-panel");
        assert_ne!(edit_path, read_path);
        assert!(rt.find("session-session-read-panel").is_none());
        assert!(rt.find("session-capture-text").is_none());
        let title_path = live_path(&rt, "session-title");
        tap(&mut rt, "session-title");
        rt.key(KeyEvent {
            key: Key::End,
            mods: Mods::default(),
        });
        settle(&mut rt);
        rt.paste(" revised");
        settle(&mut rt);
        rt.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt);
        rt.update(|_, _| {});
        settle(&mut rt);
        assert_eq!(live_path(&rt, "session-session-edit-panel"), edit_path);
        assert_eq!(live_path(&rt, "session-title"), title_path);
        assert_eq!(rt.presented_focus_key(), Some("session-title"));
        let title = &rt.state.editor.draft.as_ref().unwrap().title.edit;
        assert_eq!(title.text, "Market day revised");
        assert_eq!(title.preedit().map(|(text, _)| text), Some("追加"));
        assert!(rt.state.editor.candidate("campaign-1", 8).is_err());
        rt.update(|s, _| {
            s.editor
                .draft
                .as_mut()
                .unwrap()
                .title
                .edit
                .cancel_composition();
        });
        settle(&mut rt);
        assert_eq!(rt.state.editor.draft.as_ref().unwrap().original, fixture());
        let mut expected = fixture();
        expected["title"] = json!("Market day revised");
        assert_eq!(
            rt.state
                .editor
                .candidate("campaign-1", 8)
                .unwrap()
                .session(),
            &expected
        );
        assert!(rt.state.editor.set_editing(false).is_err());

        tap(&mut rt, "session-discard");
        rt.update(|s, _| s.editor.set_editing(false).unwrap());
        settle(&mut rt);
        assert_eq!(live_path(&rt, "session-session-read-panel"), read_path);
        assert!(rt.find("session-session-edit-panel").is_none());
        assert_eq!(
            rt.state
                .editor
                .candidate("campaign-1", 8)
                .unwrap()
                .session(),
            &fixture()
        );
        assert!(!rt.state.editor.is_dirty() && !rt.state.editor.capture_dirty());
    }

    #[test]
    fn rune_input_produces_lossless_nested_note_and_status_changes() {
        let mut editor = editor();
        editor.set_editing(true).unwrap();
        let mut rt = Runtime::new(Fixture { editor }, view, (1000., 1800.), Env::new(true, 1.));
        settle(&mut rt);
        tap(&mut rt, "session-prep-leaf-0-c0");
        rt.paste(" — revised");
        settle(&mut rt);
        tap(&mut rt, "session-beats-row-0");
        tap(&mut rt, "session-beats-skipped");
        tap(&mut rt, "session-beats-move-down");
        let mut expected = fixture();
        expected["prep"][0]["children"][0]["text"] = json!("Private clue — revised");
        expected["beats"][0]["status"] = json!("skipped");
        expected["beats"].as_array_mut().unwrap().swap(0, 1);
        assert_eq!(
            rt.state.editor.candidate("campaign-1", 8).unwrap().session,
            expected
        );
        assert!(rt.state.editor.is_dirty());
    }
}
