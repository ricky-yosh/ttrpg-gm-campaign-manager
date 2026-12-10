//! Isolated GM-only ordered session beat authoring. This component patches
//! only the beats array of the existing whole-session draft, never places,
//! visits, links or thread origins. Add/remove/format are local; the owner
//! submits one explicit session.update. No automatic save or publication.

use crate::{
    note_image_authoring as media,
    rich_notes::{NotePath, RichNoteDocument},
    rich_notes_view::{RichNotesEditor, retained_note_view, rich_notes_view_guarded_image},
    thread_origin_view::OriginRef,
};
use rune::{El, InputBudget, TextEdit, TextStyle, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

const MAX_BEATS: usize = 4096;
const MAX_MOUNTED: usize = 128;
// Each image-editing note has an existing bounded 24 MiB structural history.
// Do not silently clear those histories merely because another beat is selected.
const MAX_IMAGE_HISTORY_NOTES: usize = 4;
const MAX_SESSION_JSON_BYTES: usize = 16 * 1024 * 1024 - 1024;
const MAX_TITLE: usize = 16 * 1024;
const MAX_IDS: usize = 128 * 1024;
const MAX_ID_BYTES: usize = 4096;
const PAGE: usize = 16;
fn id_valid(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= MAX_ID_BYTES
}
fn uuid_v4(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b[14] == b'4'
        && matches!(b[19], b'8' | b'9' | b'a' | b'b')
        && b.iter().enumerate().all(|(i, ch)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                *ch == b'-'
            } else {
                ch.is_ascii_digit() || (b'a'..=b'f').contains(ch)
            }
        })
}
fn blank_value() -> Value {
    json!([{"type":"p","children":[{"text":""}]}])
}
fn blank_document() -> RichNoteDocument {
    RichNoteDocument::from_value(blank_value()).expect("blank note")
}
fn text_field(value: &str) -> TextEdit {
    TextEdit::new(value).with_input_budget(InputBudget::chars(MAX_TITLE))
}
fn display(s: &str) -> String {
    let mut t: String = s.chars().take(120).collect();
    if t.len() < s.len() {
        t.push('…');
    }
    t
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub package_path: Option<PathBuf>,
    pub campaign_id: String,
    pub revision: u64,
    pub session_id: String,
    pub owner_epoch: u64,
    pub mount: (u32, u32, u32),
}
impl Scope {
    fn valid(&self) -> bool {
        id_valid(&self.campaign_id) && id_valid(&self.session_id) && self.owner_epoch > 0
    }
    fn successor(&self, next: &Self, revision: u64) -> bool {
        self.host_generation == next.host_generation
            && self.package_path == next.package_path
            && self.campaign_id == next.campaign_id
            && self.session_id == next.session_id
            && self.mount == next.mount
            && next.revision == revision
            && next.owner_epoch > self.owner_epoch
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ThreadOriginEntry {
    pub thread_id: String,
    pub origin_ref: Option<OriginRef>,
}
/// Adapter supplies every accepted retained thread's exact origin (including
/// archived and already unavailable references), read from the same revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Origins {
    scope: Scope,
    entries: Vec<ThreadOriginEntry>,
    reserved: HashSet<String>,
    references: HashMap<String, usize>,
}
impl Origins {
    pub(crate) fn new(scope: Scope, entries: Vec<ThreadOriginEntry>) -> Result<Self, String> {
        if !scope.valid() || entries.len() > MAX_IDS {
            return Err("Invalid retained thread origin catalog.".into());
        }
        let mut seen = HashSet::new();
        let mut reserved = HashSet::new();
        let mut references = HashMap::new();
        for e in &entries {
            if !id_valid(&e.thread_id) || !seen.insert(&e.thread_id) {
                return Err("Duplicate or missing retained thread identity.".into());
            }
            match &e.origin_ref {
                Some(OriginRef::Session { session_id }) if !id_valid(session_id) => {
                    return Err("Invalid historical session origin.".into());
                }
                Some(OriginRef::Beat {
                    session_id,
                    beat_id,
                }) => {
                    if !id_valid(session_id) || !id_valid(beat_id) {
                        return Err("Invalid historical composite beat origin.".into());
                    }
                    if session_id == &scope.session_id {
                        reserved.insert(beat_id.clone());
                        *references.entry(beat_id.clone()).or_insert(0) += 1;
                    }
                }
                _ => {}
            }
        }
        Ok(Self {
            scope,
            entries,
            reserved,
            references,
        })
    }
    pub(crate) fn entries(&self) -> &[ThreadOriginEntry] {
        &self.entries
    }
    pub(crate) fn references(&self, id: &str) -> usize {
        self.references.get(id).copied().unwrap_or(0)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Planned,
    Happened,
    Skipped,
}
impl Status {
    fn parse(v: &Value) -> Result<Self, String> {
        match v.as_str() {
            Some("planned") => Ok(Self::Planned),
            Some("happened") => Ok(Self::Happened),
            Some("skipped") => Ok(Self::Skipped),
            _ => Err("Invalid accepted beat status.".into()),
        }
    }
    fn wire(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Happened => "happened",
            Self::Skipped => "skipped",
        }
    }
}
struct Beat {
    id: String,
    original_index: Option<usize>,
    initial_title: String,
    title: TextEdit,
    title_editable: bool,
    status: Status,
    original_status: Status,
    notes: Option<RichNotesEditor>,
}
impl Beat {
    fn title(&self) -> &str {
        if self.title_editable {
            &self.title.text
        } else {
            &self.initial_title
        }
    }
    fn title_dirty(&self) -> bool {
        self.title_editable && (self.title.text != self.initial_title || self.title.is_composing())
    }
    fn composing(&self) -> bool {
        self.title.is_composing()
            || self
                .notes
                .as_ref()
                .is_some_and(RichNotesEditor::has_composition)
    }
    fn dirty(&self) -> bool {
        self.original_index.is_none()
            || self.title_dirty()
            || self.status != self.original_status
            || self.notes.as_ref().is_some_and(RichNotesEditor::is_dirty)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Guard {
    pub scope: Scope,
    nonce: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    Add,
    Select(String),
    Page(usize),
    Status { beat_id: String, status: Status },
    Move { beat_id: String, to: usize },
    ReviewRemove(String),
    ConfirmRemove,
    CancelRemove,
    DiscardDetached,
}
/// Read-mode actions are deliberately disjoint from authoring actions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReadEvent {
    Select(String),
    Page(usize),
}
#[derive(Clone, Debug, PartialEq)]
struct Removal {
    beat_id: String,
    raw: Value,
}
pub(crate) struct Editor {
    scope: Scope,
    original: Arc<Value>,
    origins: Origins,
    /// Includes accepted, historical-origin and all ever allocated local IDs.
    /// Carry across same-owner rebase, even after undo/removal. Persisted
    /// historical origins are independently included on every fresh open.
    reserved: HashSet<String>,
    beats: Vec<Beat>,
    selected: Option<String>,
    page: usize,
    removal: Option<Removal>,
    nonce: u64,
    stale_title: TextEdit,
    stale_notes: RichNotesEditor,
}
impl Editor {
    pub(crate) fn new(
        scope: Scope,
        original: Value,
        origins: Origins,
        retired: HashSet<String>,
    ) -> Result<Self, String> {
        if !scope.valid()
            || origins.scope != scope
            || original["id"].as_str() != Some(scope.session_id.as_str())
            || !original["links"].is_array()
            || !original["visits"].is_array()
            || retired.len() > MAX_IDS
            || retired.iter().any(|id| !id_valid(id))
        {
            return Err("Accepted session identity or historical origins differ.".into());
        }
        let raw = original["beats"]
            .as_array()
            .ok_or("Missing accepted session beats.")?;
        if raw.len() > MAX_BEATS {
            return Err("Session beat authoring exceeds its local budget.".into());
        }
        let mut reserved = retired;
        reserved.extend(origins.reserved.iter().cloned());
        let mut seen = HashSet::new();
        let mut beats = Vec::with_capacity(raw.len());
        for (index, node) in raw.iter().enumerate() {
            let id = node["id"]
                .as_str()
                .filter(|s| id_valid(s))
                .ok_or("Invalid accepted beat ID.")?;
            if !seen.insert(id) {
                return Err("Duplicate accepted beat identity.".into());
            }
            let title = node["title"]
                .as_str()
                .ok_or("Missing accepted beat title.")?;
            let status = Status::parse(&node["status"])?;
            if node["notes"].as_array().is_none_or(Vec::is_empty) {
                return Err("Invalid accepted beat note document.".into());
            }
            if node.get("place").is_none() {
                return Err("Missing accepted beat place field.".into());
            }
            let editable = title.chars().count() <= MAX_TITLE;
            beats.push(Beat {
                id: id.into(),
                original_index: Some(index),
                initial_title: title.into(),
                title: text_field(if editable { title } else { "" }),
                title_editable: editable,
                status,
                original_status: status,
                notes: None,
            });
            reserved.insert(id.into());
        }
        if reserved.len() > MAX_IDS {
            return Err("Beat reservation budget exceeded.".into());
        }
        Ok(Self {
            scope,
            original: Arc::new(original),
            origins,
            reserved,
            beats,
            selected: None,
            page: 0,
            removal: None,
            nonce: 0,
            stale_title: text_field(""),
            stale_notes: RichNotesEditor::new(blank_document()),
        })
    }
    pub(crate) fn origins(&self) -> &Origins {
        &self.origins
    }
    pub(crate) fn scope(&self) -> &Scope {
        &self.scope
    }
    pub(crate) fn guard(&self) -> Guard {
        Guard {
            scope: self.scope.clone(),
            nonce: self.nonce,
        }
    }
    /// Only the currently mounted, exact selected beat can own private image
    /// work. The selection nonce also distinguishes leaving/reselecting it.
    pub(crate) fn image_selection(&self) -> Option<(&str, u64)> {
        if self.removal.is_some() {
            return None;
        }
        let id = self.selected.as_deref()?;
        self.beats[self.index(id).ok()?].notes.as_ref()?;
        Some((id, self.nonce))
    }
    pub(crate) fn image_notes(&self, id: &str, nonce: u64) -> Option<&RichNotesEditor> {
        if self.image_selection() != Some((id, nonce)) {
            return None;
        }
        self.beats[self.index(id).ok()?].notes.as_ref()
    }
    pub(crate) fn image_notes_mut(&mut self, id: &str, nonce: u64) -> Option<&mut RichNotesEditor> {
        if self.image_selection() != Some((id, nonce)) {
            return None;
        }
        let i = self.index(id).ok()?;
        self.beats[i].notes.as_mut()
    }
    pub(crate) fn bind_images(&mut self, scope: Option<media::Scope>) -> bool {
        let selected = self
            .image_selection()
            .map(|(id, epoch)| (id.to_owned(), epoch));
        let mut changed = false;
        for beat in &mut self.beats {
            if let Some(notes) = &mut beat.notes {
                let scope = scope.as_ref().filter(|s| {
                    matches!(&s.owner, media::Owner::SessionBeat { record_id, beat_id, selection_epoch }
                        if record_id == &self.scope.session_id
                            && beat_id == &beat.id
                            && selected.as_ref().is_some_and(|(id, epoch)| id == beat_id && epoch == selection_epoch))
                }).cloned();
                changed |= notes.bind_images(scope);
            }
        }
        changed
    }
    fn image_edit_pending(&self) -> bool {
        self.beats
            .iter()
            .filter_map(|b| b.notes.as_ref())
            .any(RichNotesEditor::image_edit_pending)
    }
    fn range_edit_pending(&self) -> bool {
        self.beats
            .iter()
            .filter_map(|b| b.notes.as_ref())
            .any(RichNotesEditor::range_edit_pending)
    }
    pub(crate) fn reservations(&self) -> &HashSet<String> {
        &self.reserved
    }
    pub(crate) fn original(&self) -> &Value {
        &self.original
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.removal.is_some()
            || self.detached_dirty()
            || self.beats.len()
                != self.original["beats"]
                    .as_array()
                    .expect("accepted array")
                    .len()
            || self
                .beats
                .iter()
                .enumerate()
                .any(|(index, b)| b.original_index != Some(index) || b.dirty())
    }
    pub(crate) fn detached_dirty(&self) -> bool {
        !self.stale_title.text.is_empty()
            || self.stale_title.is_composing()
            || self.stale_notes.detached_dirty()
            || self.beats.iter().any(|b| {
                b.notes
                    .as_ref()
                    .is_some_and(RichNotesEditor::detached_dirty)
            })
    }
    pub(crate) fn detached_title(&self) -> (&str, Option<&str>) {
        (
            &self.stale_title.text,
            self.stale_title.preedit().map(|(s, _)| s),
        )
    }
    pub(crate) fn detached_notes(&self) -> impl Iterator<Item = &RichNotesEditor> {
        std::iter::once(&self.stale_notes)
            .chain(self.beats.iter().filter_map(|b| b.notes.as_ref()))
            .filter(|n| n.detached_dirty())
    }
    pub(crate) fn retained_titles(&self) -> impl Iterator<Item = (&str, &str, Option<&str>)> {
        self.beats.iter().filter(|b| b.title_dirty()).map(|b| {
            (
                b.id.as_str(),
                b.title.text.as_str(),
                b.title.preedit().map(|(s, _)| s),
            )
        })
    }
    /// Return one literal title draft only when every other beat operation is clean.
    pub(crate) fn single_dirty_title(&self) -> Option<(&str, &str, &str)> {
        if self.removal.is_some()
            || self.detached_dirty()
            || self.composing()
            || self.beats.len() != self.original["beats"].as_array()?.len()
            || self
                .beats
                .iter()
                .enumerate()
                .any(|(index, beat)| beat.original_index != Some(index))
        {
            return None;
        }
        let mut dirty = self.beats.iter().filter(|beat| beat.title_dirty());
        let beat = dirty.next()?;
        if dirty.next().is_some()
            || self
                .beats
                .iter()
                .any(|other| other.id != beat.id && other.dirty())
            || beat.original_index.is_none()
            || !beat.title_editable
            || beat.status != beat.original_status
            || beat.notes.as_ref().is_some_and(RichNotesEditor::is_dirty)
        {
            return None;
        }
        Some((
            beat.id.as_str(),
            beat.initial_title.as_str(),
            beat.title.text.as_str(),
        ))
    }
    /// One existing literal beat leaf only, with unchanged beat identities,
    /// ordering, metadata and other note editors. Unsupported structural/media
    /// drafts remain generic private recovery review, never rehydrated.
    pub(crate) fn single_dirty_note_leaf(&self) -> Option<(&str, NotePath, String, String)> {
        if self.removal.is_some()
            || self.detached_dirty()
            || self.composing()
            || self.image_edit_pending()
            || self.range_edit_pending()
            || self.beats.len() != self.original["beats"].as_array()?.len()
            || self.beats.iter().enumerate().any(|(i, b)| {
                b.original_index != Some(i) || b.title_dirty() || b.status != b.original_status
            })
        {
            return None;
        }
        let mut dirty = self
            .beats
            .iter()
            .filter(|b| b.notes.as_ref().is_some_and(RichNotesEditor::is_dirty));
        let beat = dirty.next()?;
        if dirty.next().is_some() {
            return None;
        }
        let (path, baseline, text) = beat.notes.as_ref()?.single_dirty_literal_leaf()?;
        Some((&beat.id, path, baseline, text))
    }
    /// Prepare a new clean editor from the exact accepted raw beat note,
    /// prove the literal path and baseline, then adopt only that local buffer.
    /// No other mounted beat or source record is changed.
    pub(crate) fn restore_note_leaf(
        &mut self,
        id: &str,
        path: &NotePath,
        baseline: &str,
        text: &str,
    ) -> bool {
        if self.is_dirty()
            || self.composing()
            || self.removal.is_some()
            || self.image_edit_pending()
            || self.range_edit_pending()
        {
            return false;
        }
        let Ok(index) = self.index(id) else {
            return false;
        };
        let Some(original_index) = self.beats[index].original_index else {
            return false;
        };
        if self.beats[index].notes.is_none()
            && self.beats.iter().filter(|b| b.notes.is_some()).count() >= MAX_MOUNTED
        {
            return false;
        }
        let Ok(document) =
            RichNoteDocument::from_value(self.original["beats"][original_index]["notes"].clone())
        else {
            return false;
        };
        let mut candidate = RichNotesEditor::new(document);
        if !candidate.restore_literal_leaf(path, baseline, text) {
            return false;
        }
        let Ok(notes) = candidate.candidate() else {
            return false;
        };
        // Preview the entire accepted Session with exactly this one local
        // note replacement before adopting any buffer or selection.
        let Ok(whole) =
            self.merge_override(&self.scope, &self.original, Some((id, notes.as_value())))
        else {
            return false;
        };
        if check_session_budget(&whole).is_err() || self.bump().is_err() {
            return false;
        }
        self.selected = Some(id.to_owned());
        self.page = index / PAGE;
        self.beats[index].notes = Some(candidate);
        true
    }
    #[cfg(test)]
    pub(crate) fn test_set_note_leaf(&mut self, id: &str, text: &str) {
        self.select(id).unwrap();
        let i = self.index(id).unwrap();
        self.beats[i]
            .notes
            .as_mut()
            .unwrap()
            .test_set_first_leaf_text(text);
    }

    /// Restore a reviewed title into an exact clean accepted beat. The baseline
    /// may be nonempty, but must still equal both accepted and mounted values.
    pub(crate) fn restore_title_draft(&mut self, id: &str, baseline: &str, text: &str) -> bool {
        if self.is_dirty()
            || self.composing()
            || self.removal.is_some()
            || text.chars().count() > MAX_TITLE
            || text.chars().any(char::is_control)
        {
            return false;
        }
        let Ok(index) = self.index(id) else {
            return false;
        };
        let beat = &self.beats[index];
        if !beat.title_editable
            || beat.initial_title != baseline
            || beat.title.text != baseline
            || text == baseline
            || beat.original_index.is_none()
        {
            return false;
        }
        if self.bump().is_err() {
            return false;
        }
        self.selected = Some(id.to_owned());
        self.page = index / PAGE;
        self.beats[index].title.replace_text(text.to_owned());
        self.beats[index].title.text != baseline
    }
    #[cfg(test)]
    pub(crate) fn test_set_title(&mut self, id: &str, text: &str) {
        let index = self.index(id).expect("test beat");
        self.beats[index].title.replace_text(text.to_owned());
    }
    pub(crate) fn pending_removal(&self) -> Option<(&str, &Value)> {
        self.removal.as_ref().map(|r| (r.beat_id.as_str(), &r.raw))
    }
    pub(crate) fn retained_notes(&self) -> impl Iterator<Item = (&str, &RichNotesEditor)> {
        self.beats.iter().filter_map(|b| {
            b.notes
                .as_ref()
                .filter(|n| n.is_dirty())
                .map(|n| (b.id.as_str(), n))
        })
    }
    pub(crate) fn retained_view(&self, prefix: &str) -> El {
        let mut panel = col()
            .w_full()
            .gap(5.)
            .child(muted("Retained ordered private beats (copy only)"));
        for (i, b) in self.beats.iter().enumerate() {
            panel = panel.child(
                text(format!(
                    "{}. {} · {} · {}",
                    i + 1,
                    b.title(),
                    b.status.wire(),
                    b.id
                ))
                .selectable(true)
                .wrap(),
            );
        }
        for (id, title, preedit) in self.retained_titles() {
            panel = panel.child(
                text(format!("Edited title for {id}: {title}"))
                    .selectable(true)
                    .wrap(),
            );
            if let Some(p) = preedit {
                panel = panel.child(text(p).selectable(true).wrap());
            }
        }
        if let Some((id, raw)) = self.pending_removal() {
            panel = panel.child(
                text(format!("Pending removal {id}: {}", raw))
                    .selectable(true)
                    .wrap(),
            );
        }
        let (title, preedit) = self.detached_title();
        if !title.is_empty() {
            panel = panel.child(text(title).selectable(true).wrap());
        }
        if let Some(p) = preedit {
            panel = panel.child(text(p).selectable(true).wrap());
        }
        for (i, (id, n)) in self.retained_notes().enumerate() {
            panel = panel
                .child(text(id).selectable(true).wrap())
                .child(retained_note_view(
                    n,
                    &format!("{prefix}-beat-retained-{i}"),
                ));
        }
        panel
    }
    pub(crate) fn discard_detached(&mut self) {
        self.stale_title = text_field("");
        self.stale_notes.discard_detached();
        for b in &mut self.beats {
            if let Some(n) = &mut b.notes {
                n.discard_detached();
            }
        }
    }
    fn composing(&self) -> bool {
        self.stale_title.is_composing()
            || self.stale_notes.has_composition()
            || self.beats.iter().any(Beat::composing)
    }
    fn validate(&self, current: &Scope, g: &Guard) -> Result<(), String> {
        if &self.scope != current || &self.guard() != g {
            Err("Session beat draft or owner changed.".into())
        } else {
            Ok(())
        }
    }
    fn bump(&mut self) -> Result<(), String> {
        self.nonce = self
            .nonce
            .checked_add(1)
            .ok_or("Beat draft generation exhausted.")?;
        // A selection/mount generation changes immediately, not on the next
        // worker poll; no previous private raster remains bound in between.
        self.bind_images(None);
        Ok(())
    }
    fn index(&self, id: &str) -> Result<usize, String> {
        self.beats
            .iter()
            .position(|b| b.id == id)
            .ok_or_else(|| "Beat no longer available.".into())
    }
    fn raw_beat(&self, b: &Beat) -> Result<Value, String> {
        self.raw_beat_override(b, None)
    }
    fn raw_beat_override(&self, b: &Beat, notes: Option<&Value>) -> Result<Value, String> {
        if b.composing() {
            return Err("Finish beat input composition before applying.".into());
        }
        let mut raw = b.original_index.map_or_else(
            || json!({"id":b.id,"title":"","status":"planned","notes":blank_value(),"place":null}),
            |i| self.original["beats"][i].clone(),
        );
        if b.title_editable && b.title.text.chars().count() > MAX_TITLE {
            return Err("Beat title exceeds its editing limit.".into());
        }
        if b.title_dirty() {
            raw["title"] = json!(b.title.text);
        }
        if b.status != b.original_status {
            raw["status"] = json!(b.status.wire());
        }
        if let Some(notes) = notes {
            raw["notes"] = notes.clone();
        } else if let Some(n) = &b.notes
            && n.is_dirty()
        {
            raw["notes"] = n.candidate().map_err(|e| e.to_string())?.into_value();
        }
        Ok(raw)
    }
    fn mount_note(&mut self, i: usize) -> Result<(), String> {
        if self.beats[i].notes.is_some() {
            return Ok(());
        }
        if self.beats.iter().filter(|b| b.notes.is_some()).count() >= MAX_MOUNTED {
            return Err(
                "Apply or discard current beat drafts before opening more note editors.".into(),
            );
        }
        let raw = self.beats[i]
            .original_index
            .map_or_else(blank_value, |n| self.original["beats"][n]["notes"].clone());
        self.beats[i].notes = Some(RichNotesEditor::new(
            RichNoteDocument::from_value(raw).map_err(|e| e.to_string())?,
        ));
        Ok(())
    }
    /// Dynamic adapter must check current owner/host/input admission; old
    /// callbacks bind to the inert retained scratch rather than another beat.
    pub(crate) fn title_input(
        &mut self,
        current: &Scope,
        g: &Guard,
        id: &str,
        allowed: bool,
    ) -> &mut TextEdit {
        if allowed
            && self.validate(current, g).is_ok()
            && self.removal.is_none()
            && self.selected.as_deref() == Some(id)
            && let Ok(i) = self.index(id)
            && self.beats[i].title_editable
        {
            return &mut self.beats[i].title;
        }
        &mut self.stale_title
    }
    pub(crate) fn notes_input(
        &mut self,
        current: &Scope,
        g: &Guard,
        id: &str,
        allowed: bool,
    ) -> &mut RichNotesEditor {
        if allowed
            && self.validate(current, g).is_ok()
            && self.removal.is_none()
            && self.selected.as_deref() == Some(id)
            && let Ok(i) = self.index(id)
            && let Some(n) = &mut self.beats[i].notes
        {
            return n;
        }
        &mut self.stale_notes
    }
    fn select(&mut self, id: &str) -> Result<(), String> {
        let i = self.index(id)?;
        self.mount_note(i)?;
        self.bump()?;
        self.selected = Some(id.into());
        self.page = i / PAGE;
        Ok(())
    }
    /// Browse one accepted note at a time without allocating an editor
    /// draft history or changing the accepted beats. A stale or invisible
    /// row may not switch selection after page/mount/owner replacement.
    pub(crate) fn read_event(
        &mut self,
        current: &Scope,
        g: &Guard,
        event: ReadEvent,
    ) -> Result<(), String> {
        self.validate(current, g)?;
        if self.is_dirty()
            || self.composing()
            || self.image_edit_pending()
            || self.range_edit_pending()
        {
            return Err("Resolve the private beat draft before browsing accepted notes.".into());
        }
        match event {
            ReadEvent::Page(page) => {
                if page == self.page || page > self.beats.len().saturating_sub(1) / PAGE {
                    return Err("Unavailable accepted beat page.".into());
                }
                self.bump()?;
                self.page = page;
                self.selected = None;
            }
            ReadEvent::Select(id) => {
                let i = self.index(&id)?;
                if i / PAGE != self.page {
                    return Err("Accepted beat is no longer on the visible page.".into());
                }
                // Prepare before replacing the old clean read mount. A bad or
                // over-budget note leaves the previous selection intact.
                let note = if self.selected.as_deref() == Some(id.as_str()) {
                    None
                } else {
                    Some(RichNotesEditor::new(
                        RichNoteDocument::from_value(self.original["beats"][i]["notes"].clone())
                            .map_err(|e| e.to_string())?,
                    ))
                };
                self.bump()?;
                // Read-only browsing must not consume the editable mounting
                // budget or retain another beat's private raster/history.
                for beat in &mut self.beats {
                    beat.notes = None;
                }
                self.selected = note.as_ref().map(|_| id);
                self.beats[i].notes = note;
                return Ok(());
            }
        }
        for beat in &mut self.beats {
            beat.notes = None;
        }
        Ok(())
    }

    /// Fresh ID source is injected. It is called only after explicit Add,
    /// never during render or mere selection. Reject malformed/colliding
    /// UUIDs, including an exact previously removed historical beat.
    pub(crate) fn event(
        &mut self,
        current: &Scope,
        g: &Guard,
        event: Event,
        allowed: bool,
        mut fresh_id: impl FnMut() -> Result<String, String>,
    ) -> Result<(), String> {
        self.validate(current, g)?;
        if !allowed {
            return Err("Beat authoring is blocked.".into());
        }
        if event == Event::DiscardDetached {
            self.bump()?;
            self.discard_detached();
            return Ok(());
        }
        if event == Event::CancelRemove && self.removal.is_some() {
            self.bump()?;
            self.removal = None;
            return Ok(());
        }
        if self.detached_dirty() || self.composing() {
            return Err("Finish beat composition or resolve detached input first.".into());
        }
        if self.image_edit_pending() {
            return Err("Insert or discard the selected beat image draft first.".into());
        }
        if self.range_edit_pending() {
            return Err("Confirm or discard the selected beat text range first.".into());
        }
        if let Some(removal) = &self.removal {
            if event != Event::ConfirmRemove {
                return Err("Confirm or cancel the exact pending beat removal.".into());
            }
            let i = self.index(&removal.beat_id)?;
            if self.raw_beat(&self.beats[i])? != removal.raw {
                return Err("Beat changed during removal review; select again.".into());
            }
            self.bump()?;
            self.beats.remove(i);
            self.removal = None;
            self.selected = None;
            self.page = self.page.min(self.beats.len().saturating_sub(1) / PAGE);
            return Ok(());
        }
        match event {
            Event::Add => {
                if self.beats.len() >= MAX_BEATS
                    || self.reserved.len() >= MAX_IDS
                    || self.beats.iter().filter(|b| b.notes.is_some()).count() >= MAX_MOUNTED
                {
                    return Err("Beat draft budget reached; apply or discard first.".into());
                }
                let mut allocated = None;
                for _ in 0..8 {
                    let id = fresh_id()?;
                    if uuid_v4(&id) && !self.reserved.contains(&id) {
                        allocated = Some(id);
                        break;
                    }
                }
                let id = allocated
                    .ok_or("Fresh UUID source did not provide an unused beat identity.")?;
                self.bump()?;
                self.reserved.insert(id.clone());
                self.beats.push(Beat {
                    id: id.clone(),
                    original_index: None,
                    initial_title: String::new(),
                    title: text_field(""),
                    title_editable: true,
                    status: Status::Planned,
                    original_status: Status::Planned,
                    notes: Some(RichNotesEditor::new(blank_document())),
                });
                self.selected = Some(id);
                self.page = (self.beats.len() - 1) / PAGE;
                Ok(())
            }
            Event::Select(id) => self.select(&id),
            Event::Page(page) if page <= self.beats.len().saturating_sub(1) / PAGE => {
                self.bump()?;
                self.page = page;
                Ok(())
            }
            Event::Status { beat_id, status } => {
                let i = self.index(&beat_id)?;
                if self.selected.as_deref() != Some(&beat_id) {
                    return Err("Select the exact beat before changing status.".into());
                }
                self.bump()?;
                self.beats[i].status = status;
                Ok(())
            }
            Event::Move { beat_id, to } => {
                let i = self.index(&beat_id)?;
                if to >= self.beats.len() || self.selected.as_deref() != Some(&beat_id) {
                    return Err("Choose an existing target index for the selected beat.".into());
                }
                self.bump()?;
                let value = self.beats.remove(i);
                self.beats.insert(to, value);
                self.page = to / PAGE;
                Ok(())
            }
            Event::ReviewRemove(id) => {
                let i = self.index(&id)?;
                if self.selected.as_deref() != Some(&id) {
                    return Err("Select the exact beat to review removal.".into());
                }
                let raw = self.raw_beat(&self.beats[i])?;
                self.bump()?;
                self.removal = Some(Removal { beat_id: id, raw });
                Ok(())
            }
            _ => Err("Unavailable beat authoring action.".into()),
        }
    }
    /// The owner merges this array into its other existing metadata/note
    /// candidate. The original beats and accepted record ID must still match;
    /// visits, plans, links, thread origins are not reconstructed here.
    pub(crate) fn image_preflight(
        &self,
        guard: &Guard,
        id: &str,
        notes: &Value,
        base: &Value,
    ) -> Result<(), String> {
        self.validate(&self.scope, guard)?;
        let editor = self
            .image_notes(id, guard.nonce)
            .ok_or("Selected beat changed.")?;
        let image = editor.image_edit_pending() || editor.image_removal_armed();
        if !image && !editor.range_edit_pending() {
            return Err("No prepared image or reviewed text range for this beat.".into());
        }
        if image
            && !editor.image_history_retained()
            && self
                .beats
                .iter()
                .filter_map(|b| b.notes.as_ref())
                .filter(|n| n.image_history_retained())
                .count()
                >= MAX_IMAGE_HISTORY_NOTES
        {
            return Err("Four beat image histories are already retained. Apply or discard the whole session before editing images in another beat.".into());
        }
        let candidate = self.merge_override(&self.scope, base, Some((id, notes)))?;
        check_session_budget(&candidate)
    }
    pub(crate) fn merge(&self, current: &Scope, base: &Value) -> Result<Value, String> {
        self.merge_override(current, base, None)
    }
    fn merge_override(
        &self,
        current: &Scope,
        base: &Value,
        notes: Option<(&str, &Value)>,
    ) -> Result<Value, String> {
        if current != &self.scope
            || base["id"].as_str() != Some(self.scope.session_id.as_str())
            || base["beats"] != self.original["beats"]
            || base["visits"] != self.original["visits"]
        {
            return Err("Beat candidate no longer matches the exact accepted owner.".into());
        }
        if self.removal.is_some() {
            return Err("Confirm or cancel pending beat removal before applying.".into());
        }
        if self.detached_dirty() || self.composing() {
            return Err("Resolve beat composition and detached input before applying.".into());
        }
        let mut result = base.clone();
        result["beats"] = Value::Array(
            self.beats
                .iter()
                .map(|b| {
                    self.raw_beat_override(
                        b,
                        notes.filter(|(id, _)| *id == b.id).map(|(_, value)| value),
                    )
                })
                .collect::<Result<Vec<_>, _>>()?,
        );
        Ok(result)
    }
    pub(crate) fn candidate(&self, current: &Scope, base: &Value) -> Result<Submission, String> {
        let proposed = self.merge(current, base)?;
        let mut expected = proposed.clone();
        normalize(&mut expected)?;
        let expected_revision = self
            .scope
            .revision
            .checked_add(u64::from(expected != *self.original))
            .ok_or("Session revision exhausted.")?;
        Ok(Submission {
            guard: self.guard(),
            original: Arc::clone(&self.original),
            base: base.clone(),
            proposed,
            expected,
            expected_revision,
        })
    }
    /// Optional standalone exact owner acknowledgement helper. Integrated
    /// SessionEditor already checks its whole compound candidate and can
    /// rebuild from the same accepted record while carrying reservations.
    pub(crate) fn accept(
        &mut self,
        sub: &Submission,
        next: Scope,
        ack: &Reply,
        independent: &Reply,
        origins: Origins,
    ) -> Result<(), String> {
        if self.guard() != sub.guard
            || self.candidate(&self.scope, &sub.base)? != *sub
            || !sub.matches_ack(&next, ack)
            || ack != independent
            || origins.scope != next
            || origins.entries != self.origins.entries
        {
            return Err("Whole-session acknowledgement or retained origins differ; preserve draft and reconcile.".into());
        }
        let replacement = Self::new(next, ack.session.clone(), origins, self.reserved.clone())?;
        *self = replacement;
        Ok(())
    }
}

/// Count the exact proposed owner serialization without allocating a second
/// unbounded wire buffer. Leave a conservative 1KiB for the JSON-RPC envelope.
pub(crate) fn check_session_budget(session: &Value) -> Result<(), String> {
    struct Count(usize);
    impl std::io::Write for Count {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0 = self
                .0
                .checked_add(bytes.len())
                .filter(|n| *n <= MAX_SESSION_JSON_BYTES)
                .ok_or_else(|| std::io::Error::other("Session exceeds local size budget."))?;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    serde_json::to_writer(Count(0), session).map_err(|_| "Whole-session draft exceeds the 16 MiB RPC budget (including envelope reserve). Keep the existing draft or discard the pending image.".into())
}

/// Core normalizes session title/date and each retained/new beat title only.
/// Exact legacy link IDs/labels, places, notes and visits are not trimmed.
pub(crate) fn normalize(value: &mut Value) -> Result<(), String> {
    fn trim(v: &mut Value, key: &str) -> Result<(), String> {
        let text = v[key]
            .as_str()
            .ok_or("Invalid session text.")?
            .trim()
            .to_owned();
        v[key] = json!(text);
        Ok(())
    }
    trim(value, "title")?;
    trim(value, "date")?;
    for beat in value["beats"]
        .as_array_mut()
        .ok_or("Missing proposed beats.")?
    {
        trim(beat, "title")?;
    }
    Ok(())
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Submission {
    guard: Guard,
    original: Arc<Value>,
    base: Value,
    proposed: Value,
    expected: Value,
    expected_revision: u64,
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Reply {
    pub revision: u64,
    pub session: Value,
}
impl Submission {
    pub(crate) fn proposed(&self) -> &Value {
        &self.proposed
    }
    pub(crate) fn guard(&self) -> &Guard {
        &self.guard
    }
    pub(crate) fn method(&self) -> &'static str {
        "session.update"
    }
    pub(crate) fn params(&self) -> Value {
        json!({"session":self.proposed,"expectedRevision":self.guard.scope.revision})
    }
    pub(crate) fn expected_revision(&self) -> u64 {
        self.expected_revision
    }
    pub(crate) fn validate_source(&self, scope: &Scope, original: &Value) -> Result<(), String> {
        if &self.guard.scope != scope || self.original.as_ref() != original {
            return Err("Session source changed before submission.".into());
        }
        Ok(())
    }
    pub(crate) fn matches_ack(&self, next: &Scope, ack: &Reply) -> bool {
        self.guard.scope.successor(next, self.expected_revision)
            && ack.revision == self.expected_revision
            && ack.session == self.expected
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Admission {
    pub actions_blocked: bool,
    pub input_blocked: bool,
}
pub(crate) struct ViewActions<S, C> {
    pub context: C,
    pub event: fn(C, &mut S, Guard, Event),
    pub title: for<'a> fn(C, &'a mut S, &Guard, &str) -> &'a mut TextEdit,
    pub notes: for<'a> fn(C, &'a mut S, &Guard, &str) -> &'a mut RichNotesEditor,
    pub note_admission: fn(&S) -> bool,
    pub image_preflight: fn(C, &mut S, &Guard, &str, &Value) -> Result<(), String>,
}
fn tint(s: &str) -> rune::Color {
    hex(s).expect("static color")
}
fn muted(s: impl Into<String>) -> El {
    text(s)
        .font(TextStyle::new(13., 400.))
        .color(tint("#a9bbc0"))
        .wrap()
}
/// Bounded accepted beat browser. The expanded note renderer has no edit
/// lens; private mention navigation is the only note-content action.
pub(crate) fn read_view<S: 'static>(
    editor: &Editor,
    kit: &Kit,
    prefix: &str,
    allowed: bool,
    emit: impl Fn(&mut S, Guard, ReadEvent) + Copy + 'static,
    navigation: Option<crate::rich_notes_view::MentionNavigation<S>>,
) -> El {
    let guard = editor.guard();
    let button = |suffix: &str, label: &str, event: ReadEvent, enabled: bool, selected: bool| {
        let g = guard.clone();
        Button::new(label)
            .variant(if selected {
                ButtonVariant::Contrast
            } else {
                ButtonVariant::Ghost
            })
            .disabled(!allowed || !enabled)
            .on_press(move |s: &mut S| emit(s, g.clone(), event.clone()))
            .build(kit)
            .key(format!("{prefix}-{suffix}"))
    };
    let total = editor.beats.len();
    let start = editor.page * PAGE;
    let end = (start + PAGE).min(total);
    let mut panel = col().w_full().min_w(0.).gap(4.).child(muted(
        "Read accepted private beat notes. Select again to close.",
    ));
    if total == 0 {
        return panel.child(muted("No story beats yet."));
    }
    if total > PAGE {
        panel = panel.child(
            row()
                .gap(4.)
                .center_y()
                .child(button(
                    "prev",
                    "Previous beats",
                    ReadEvent::Page(editor.page.saturating_sub(1)),
                    editor.page > 0,
                    false,
                ))
                .child(muted(format!("{}–{} of {total}", start + 1, end)))
                .child(button(
                    "next",
                    "Next beats",
                    ReadEvent::Page(editor.page + 1),
                    end < total,
                    false,
                )),
        );
    }
    for (index, beat) in editor.beats.iter().enumerate().skip(start).take(PAGE) {
        let title = if beat.title().is_empty() {
            "Untitled beat".into()
        } else {
            display(beat.title())
        };
        let selected = editor.selected.as_ref() == Some(&beat.id);
        panel = panel.child(button(
            &format!("row-{index}"),
            &format!(
                "{}. {} · {} · {}",
                index + 1,
                title,
                beat.status.wire(),
                display(&beat.id),
            ),
            ReadEvent::Select(beat.id.clone()),
            true,
            selected,
        ));
    }
    if let Some(id) = editor.selected.as_deref()
        && let Ok(index) = editor.index(id)
        && let Some(note) = &editor.beats[index].notes
    {
        panel = panel.child(
            col()
                .key(format!(
                    "{prefix}-detail-{}-{}",
                    guard.scope.owner_epoch, guard.nonce
                ))
                .w_full()
                .min_w(0.)
                .gap(4.)
                .child(muted(format!(
                    "Read-only private beat {} · {}",
                    index + 1,
                    id
                )))
                .child(crate::rich_notes_view::rich_notes_read_with_navigation(
                    note,
                    &format!("{prefix}-notes"),
                    navigation,
                )),
        );
    }
    panel
}

/// The parent owner still owns Apply/Discard and the actual host operation.
/// This view only emits local beat edits with exact owner/beat guards.
pub(crate) fn editor_view<S: 'static, C: Copy + 'static>(
    editor: &Editor,
    kit: &Kit,
    prefix: &str,
    admission: Admission,
    actions: ViewActions<S, C>,
) -> El {
    let context = actions.context;
    let guard = editor.guard();
    let blocked = admission.actions_blocked;
    let clean_input = !editor.composing()
        && !editor.detached_dirty()
        && !editor.image_edit_pending()
        && !editor.range_edit_pending();
    let button = |suffix: &str, title: &str, event: Event, enabled: bool, primary: bool| {
        let g = guard.clone();
        let emit = actions.event;
        Button::new(title)
            .variant(if primary {
                ButtonVariant::Contrast
            } else {
                ButtonVariant::Ghost
            })
            .disabled(blocked || !enabled)
            .on_press(move |s: &mut S| emit(context, s, g.clone(), event.clone()))
            .build(kit)
            .key(format!("{prefix}-{suffix}"))
    };
    let mut panel=col().w_full().min_w(0.).gap(7.).padding(8.).border(1.,tint("#52686e")).radius(5.)
      .child(text(format!("Ordered private beats ({})",editor.beats.len())).font(TextStyle::new(16.,600.)))
      .child(muted("Add, edit, move or explicitly remove a beat in the local session draft. Apply the whole session once. Recorded visits and historical thread origins are never rewritten."));
    if editor.image_edit_pending() {
        panel = panel.child(muted(
            "Insert or discard the selected beat image draft before changing beats.",
        ));
    }
    if editor.range_edit_pending() {
        panel = panel.child(muted(
            "Confirm or discard the selected beat text range before changing beats.",
        ));
    }
    if editor.detached_dirty() {
        panel = panel.child(muted(
            "Detached late private beat input · copy or discard explicitly.",
        ));
        let (title, preedit) = editor.detached_title();
        if !title.is_empty() {
            panel = panel.child(text(title).selectable(true).wrap());
        }
        if let Some(s) = preedit {
            panel = panel
                .child(muted("Uncommitted title composition"))
                .child(text(s).selectable(true).wrap());
        }
        for (i, note) in editor.detached_notes().enumerate() {
            let (value, preedit) = note.retained_detached();
            if !value.is_empty() {
                panel = panel.child(
                    text(value)
                        .selectable(true)
                        .wrap()
                        .key(format!("{prefix}-detached-note-{i}")),
                );
            }
            if let Some(s) = preedit {
                panel = panel.child(muted("Uncommitted note composition")).child(
                    text(s)
                        .selectable(true)
                        .wrap()
                        .key(format!("{prefix}-detached-note-ime-{i}")),
                );
            }
        }
        panel = panel.child(button(
            "discard-detached",
            "Discard detached input",
            Event::DiscardDetached,
            true,
            false,
        ));
    }
    if let Some(removal) = &editor.removal {
        panel=panel.child(muted("Confirm removal of this exact beat, including its private note and any associated plan. Historical thread origins stay attached to the original ID and will be unavailable."))
            .child(text(removal.raw["title"].as_str().unwrap_or("")).selectable(true).wrap())
            .child(text(&removal.beat_id).selectable(true).wrap())
            .child(muted(format!("Retained thread origins: {} · planned place: {}",editor.origins.references(&removal.beat_id),if removal.raw["place"].is_null(){"none"}else{"included in removal"})));
        if let Ok(i) = editor.index(&removal.beat_id)
            && let Some(note) = &editor.beats[i].notes
        {
            panel = panel.child(retained_note_view(note, &format!("{prefix}-remove-note")));
        }
        return panel.child(
            row()
                .gap(5.)
                .child(button(
                    "remove-confirm",
                    "Confirm remove beat",
                    Event::ConfirmRemove,
                    clean_input,
                    true,
                ))
                .child(button(
                    "remove-cancel",
                    "Keep beat",
                    Event::CancelRemove,
                    true,
                    false,
                )),
        );
    }
    panel = panel.child(button(
        "add",
        "Add blank beat",
        Event::Add,
        clean_input && editor.beats.len() < MAX_BEATS,
        true,
    ));
    let last = editor.beats.len().saturating_sub(1) / PAGE;
    panel = panel.child(muted(format!("Page {} of {}", editor.page + 1, last + 1)));
    if editor.page > 0 {
        panel = panel.child(button(
            "prev",
            "Previous beats",
            Event::Page(editor.page - 1),
            clean_input,
            false,
        ));
    }
    if editor.page < last {
        panel = panel.child(button(
            "next",
            "More beats",
            Event::Page(editor.page + 1),
            clean_input,
            false,
        ));
    }
    for (i, b) in editor
        .beats
        .iter()
        .enumerate()
        .skip(editor.page * PAGE)
        .take(PAGE)
    {
        let title = if b.title().is_empty() {
            "Untitled beat".into()
        } else {
            display(b.title())
        };
        panel = panel.child(button(
            &format!("row-{i}"),
            &format!(
                "{}. {} · {} · {}",
                i + 1,
                title,
                b.status.wire(),
                display(&b.id)
            ),
            Event::Select(b.id.clone()),
            clean_input,
            editor.selected.as_ref() == Some(&b.id),
        ));
    }
    let Some(id) = editor.selected.as_deref() else {
        return panel;
    };
    let Ok(i) = editor.index(id) else {
        return panel;
    };
    let beat = &editor.beats[i];
    let g = guard.clone();
    let beat_id = beat.id.clone();
    let lens = actions.title;
    let title = text_input(&beat.title, rune::tok::type_::BODY)
        .key(format!("{prefix}-title"))
        .label("Beat title")
        .w_full()
        .min_w(0.)
        .min_h(34.)
        .padding(8.)
        .fill(tint("#26343c"))
        .color(tint("#e8e3d8"))
        .max_len(MAX_TITLE)
        .single_line()
        .on_edit(move |s: &mut S| lens(context, s, &g, &beat_id));
    let mut detail = col()
        .w_full()
        .min_w(0.)
        .gap(6.)
        .key(format!(
            "{prefix}-detail-{}-{}",
            guard.scope.owner_epoch, guard.nonce
        ))
        .child(muted(format!("Beat {} · exact identity", i + 1)))
        .child(text(&beat.id).selectable(true).wrap())
        .child(if beat.title_editable {
            if admission.input_blocked {
                title.inert()
            } else {
                title
            }
        } else {
            text(beat.title()).selectable(true).wrap()
        })
        .child(muted(format!(
            "Retained thread origins: {}",
            editor.origins.references(&beat.id)
        )))
        .child(muted(
            if beat
                .original_index
                .is_some_and(|n| !editor.original["beats"][n]["place"].is_null())
            {
                "Existing beat plan retained; use Session Places to change it."
            } else {
                "No beat plan. This editor does not assign places."
            },
        ));
    let mut statuses = row().gap(4.);
    for (suffix, status, label) in [
        ("planned", Status::Planned, "Planned"),
        ("happened", Status::Happened, "Happened"),
        ("skipped", Status::Skipped, "Skipped"),
    ] {
        statuses = statuses.child(button(
            suffix,
            label,
            Event::Status {
                beat_id: beat.id.clone(),
                status,
            },
            clean_input,
            beat.status == status,
        ));
    }
    detail = detail.child(statuses).child(
        row()
            .gap(4.)
            .child(button(
                "move-up",
                "Move up",
                Event::Move {
                    beat_id: beat.id.clone(),
                    to: i.saturating_sub(1),
                },
                clean_input && i > 0,
                false,
            ))
            .child(button(
                "move-down",
                "Move down",
                Event::Move {
                    beat_id: beat.id.clone(),
                    to: i + 1,
                },
                clean_input && i + 1 < editor.beats.len(),
                false,
            ))
            .child(button(
                "remove-review",
                "Review remove…",
                Event::ReviewRemove(beat.id.clone()),
                clean_input,
                false,
            )),
    );
    if let Some(note) = &beat.notes {
        let g = guard.clone();
        let id = beat.id.clone();
        let lens = actions.notes;
        let preflight = actions.image_preflight;
        let image_guard = g.clone();
        let image_id = id.clone();
        let note_ui = rich_notes_view_guarded_image(
            note,
            &format!("{prefix}-notes"),
            move |s: &mut S| lens(context, s, &g, &id),
            actions.note_admission,
            move |s: &mut S, notes| preflight(context, s, &image_guard, &image_id, notes),
        );
        detail = detail.child(if admission.input_blocked {
            note_ui.inert()
        } else {
            note_ui
        });
    }
    panel.child(detail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};
    const OLD: &str = "00000000-0000-4000-8000-000000000001";
    const HISTORICAL: &str = "00000000-0000-4000-8000-000000000002";
    const FRESH: &str = "00000000-0000-4000-8000-000000000003";
    const SECOND: &str = "00000000-0000-4000-8000-000000000004";
    fn scope() -> Scope {
        Scope {
            host_generation: 2,
            package_path: Some("/tmp/synthetic.campaign".into()),
            campaign_id: "campaign".into(),
            revision: 9,
            session_id: "session".into(),
            owner_epoch: 1,
            mount: (1, 2, 3),
        }
    }
    fn fixture() -> Value {
        json!({"id":"session","title":"Session","number":1,"date":"", "previous":false,
        "whereLeftOff":blank_value(),"prep":blank_value(),"happened":blank_value(),"summary":blank_value(),
        "beats":[{"id":OLD,"title":"Keep beat","status":"planned","notes":[{"type":"p","children":[{"text":"Private marked","italic":true,"futureMark":{"keep":true}}]},{"type":"opaque","children":[{"text":"Private opaque"}],"future":{"keep":[1,null]}}],"place":{"kind":"pin","mapId":" map ","pinId":" pin "}},
                 {"id":" remove ","title":"Remove explicitly","status":"skipped","notes":blank_value(),"place":{"kind":"location","locationId":" loc "}}],
        "links":[{"kind":"npc","targetId":" npc ","label":"  historic  "}],"visits":[{"id":"visit","note":"Keep visit"}],
        "future":{"keep":[1,null]}})
    }
    fn origins(s: Scope) -> Origins {
        Origins::new(
            s,
            vec![
                ThreadOriginEntry {
                    thread_id: "t1".into(),
                    origin_ref: Some(OriginRef::Beat {
                        session_id: "session".into(),
                        beat_id: " remove ".into(),
                    }),
                },
                ThreadOriginEntry {
                    thread_id: "t2".into(),
                    origin_ref: Some(OriginRef::Beat {
                        session_id: "session".into(),
                        beat_id: HISTORICAL.into(),
                    }),
                },
                ThreadOriginEntry {
                    thread_id: "other".into(),
                    origin_ref: Some(OriginRef::Beat {
                        session_id: "other".into(),
                        beat_id: " remove ".into(),
                    }),
                },
            ],
        )
        .unwrap()
    }
    fn editor() -> Editor {
        let scope = scope();
        Editor::new(scope.clone(), fixture(), origins(scope), HashSet::new()).unwrap()
    }
    #[test]
    fn restored_literal_beat_note_checks_whole_session_budget_before_adopting() {
        let s = scope();
        let mut raw = fixture();
        raw["future"] = json!("");
        let overhead = serde_json::to_vec(&raw).unwrap().len();
        raw["future"] = json!("x".repeat(MAX_SESSION_JSON_BYTES - overhead - 4));
        assert!(check_session_budget(&raw).is_ok());
        let mut e =
            Editor::new(s.clone(), raw.clone(), origins(s.clone()), HashSet::new()).unwrap();
        let guard = e.guard();
        let path = NotePath::root(0).child(0);
        assert!(!e.restore_note_leaf(
            " remove ",
            &path,
            "",
            "recovered text too long for whole session"
        ));
        assert_eq!(e.guard(), guard);
        assert!(e.selected.is_none() && !e.is_dirty());
        assert_eq!(e.merge(&s, &raw).unwrap(), raw);
        // A replacement within the residual aggregate budget succeeds.
        assert!(e.restore_note_leaf(" remove ", &path, "", "ok"));
        let mut expected = raw.clone();
        expected["beats"][1]["notes"][0]["children"][0]["text"] = json!("ok");
        assert_eq!(e.merge(&s, &raw).unwrap(), expected);
    }

    #[test]
    fn read_beats_keep_exact_accepted_notes_and_bound_clean_mounts_across_pages() {
        let s = scope();
        let mut raw = fixture();
        let beats = raw["beats"].as_array_mut().unwrap();
        // Beyond the old 256-row read summary, with identical titles and
        // unambiguous identity. Browse every clean note without exhausting
        // the editable mounting budget.
        for i in 2..273 {
            beats.push(json!({
                "id": format!("historical-{i}"),
                "title": "Duplicate title",
                "status": "planned",
                "notes": [{"type":"p","children":[{"text":format!("Private beat {i}")}]}],
                "place": null
            }));
        }
        let mut e =
            Editor::new(s.clone(), raw.clone(), origins(s.clone()), HashSet::new()).unwrap();
        let first = e.guard();
        assert!(
            e.read_event(&s, &first, ReadEvent::Select("historical-256".into()))
                .is_err()
        );
        let mut wrong = s.clone();
        wrong.mount.2 += 1;
        assert!(
            e.read_event(&wrong, &first, ReadEvent::Select(OLD.into()))
                .is_err()
        );
        e.read_event(&s, &first, ReadEvent::Select(OLD.into()))
            .unwrap();
        let (id, nonce) = e.image_selection().unwrap();
        assert_eq!(id, OLD);
        assert_eq!(
            e.image_notes(id, nonce).unwrap().document().as_value(),
            &raw["beats"][0]["notes"]
        );
        assert!(e.read_event(&s, &first, ReadEvent::Page(1)).is_err());
        e.read_event(&s, &e.guard(), ReadEvent::Select(OLD.into()))
            .unwrap();
        assert!(e.image_selection().is_none());
        assert!(e.beats.iter().all(|b| b.notes.is_none()));
        for page in 0..=17 {
            if page > 0 {
                e.read_event(&s, &e.guard(), ReadEvent::Page(page)).unwrap();
            }
            for index in (page * PAGE)..((page + 1) * PAGE).min(273) {
                let id = raw["beats"][index]["id"].as_str().unwrap();
                e.read_event(&s, &e.guard(), ReadEvent::Select(id.into()))
                    .unwrap();
                let (selected, nonce) = e.image_selection().unwrap();
                assert_eq!(selected, id);
                assert_eq!(
                    e.image_notes(id, nonce).unwrap().document().as_value(),
                    &raw["beats"][index]["notes"]
                );
                assert_eq!(e.beats.iter().filter(|b| b.notes.is_some()).count(), 1);
                assert!(!e.is_dirty());
            }
        }
        assert_eq!(e.merge(&s, &raw).unwrap(), raw);
    }

    fn event(e: &mut Editor, a: Event) -> Result<(), String> {
        let scope = e.scope.clone();
        let g = e.guard();
        e.event(&scope, &g, a, true, || panic!("unexpected ID allocation"))
    }
    fn select(e: &mut Editor, id: &str) {
        event(e, Event::Select(id.into())).unwrap();
    }
    fn title(e: &mut Editor, id: &str, value: &str) {
        let s = e.scope.clone();
        let g = e.guard();
        e.title_input(&s, &g, id, true).replace_text(value);
    }
    fn add(e: &mut Editor, ids: &[&str]) -> Result<(), String> {
        let scope = e.scope.clone();
        let g = e.guard();
        let mut ids = ids.iter();
        e.event(&scope, &g, Event::Add, true, || {
            Ok(ids.next().unwrap_or(&"bad").to_string())
        })
    }
    #[test]
    fn exact_composite_reservations_and_deliberate_remove_are_local() {
        let mut e = editor();
        let original = fixture();
        assert!(add(&mut e, &[HISTORICAL, OLD, "not uuid"]).is_err());
        assert!(!e.is_dirty());
        add(&mut e, &[HISTORICAL, OLD, FRESH]).unwrap();
        assert!(e.reservations().contains(HISTORICAL));
        assert!(e.reservations().contains(FRESH));
        title(&mut e, FRESH, "  New private beat  ");
        event(
            &mut e,
            Event::Status {
                beat_id: FRESH.into(),
                status: Status::Happened,
            },
        )
        .unwrap();
        event(
            &mut e,
            Event::Move {
                beat_id: FRESH.into(),
                to: 0,
            },
        )
        .unwrap();
        select(&mut e, " remove ");
        assert_eq!(e.origins.references(" remove "), 1);
        let before = e.merge(e.scope(), &original).unwrap();
        event(&mut e, Event::ReviewRemove(" remove ".into())).unwrap();
        assert!(e.merge(e.scope(), &original).is_err());
        event(&mut e, Event::CancelRemove).unwrap();
        assert_eq!(e.merge(e.scope(), &original).unwrap(), before);
        event(&mut e, Event::ReviewRemove(" remove ".into())).unwrap();
        event(&mut e, Event::ConfirmRemove).unwrap();
        assert!(e.reservations().contains(" remove "));
        let mut base = original.clone();
        base["title"] = json!(" Revised session ");
        let sub = e.candidate(e.scope(), &base).unwrap();
        assert_eq!(
            sub.params()["session"]["beats"][0],
            json!({"id":FRESH,"title":"  New private beat  ","status":"happened","notes":blank_value(),"place":null})
        );
        assert_eq!(sub.params()["session"]["beats"][1], original["beats"][0]);
        assert_eq!(sub.params()["session"]["links"], original["links"]);
        assert_eq!(sub.params()["session"]["visits"], original["visits"]);
        assert_eq!(sub.expected["title"], "Revised session");
        assert_eq!(sub.expected["beats"][0]["title"], "New private beat");
        let mut next_scope = e.scope.clone();
        next_scope.revision += 1;
        next_scope.owner_epoch += 1;
        let ack = Reply {
            revision: 10,
            session: sub.expected.clone(),
        };
        assert!(sub.matches_ack(&next_scope, &ack));
        sub.validate_source(e.scope(), &original).unwrap();
        let mut wrong = ack.clone();
        wrong.session["beats"][1]["place"] = Value::Null;
        assert!(
            e.accept(
                &sub,
                next_scope.clone(),
                &ack,
                &wrong,
                origins(next_scope.clone())
            )
            .is_err()
        );
        let mut bad_origins = origins(next_scope.clone());
        bad_origins.entries.pop();
        assert!(
            e.accept(&sub, next_scope.clone(), &ack, &ack, bad_origins)
                .is_err()
        );
        e.accept(&sub, next_scope.clone(), &ack, &ack, origins(next_scope))
            .unwrap();
        assert!(!e.is_dirty());
        assert!(e.reservations().contains(" remove "));
        assert!(e.reservations().contains(HISTORICAL));
        select(&mut e, FRESH);
        event(&mut e, Event::ReviewRemove(FRESH.into())).unwrap();
        event(&mut e, Event::ConfirmRemove).unwrap();
        add(&mut e, &[FRESH, SECOND]).unwrap();
        assert_eq!(e.selected.as_deref(), Some(SECOND));
    }
    #[test]
    fn stale_callbacks_and_modified_scope_never_retarget_or_submit() {
        let mut e = editor();
        select(&mut e, OLD);
        let stale = e.guard();
        select(&mut e, " remove ");
        let s = e.scope.clone();
        e.title_input(&s, &stale, OLD, true)
            .replace_text("late private text");
        assert!(e.detached_dirty());
        assert!(e.merge(e.scope(), &fixture()).is_err());
        assert_eq!(e.detached_title().0, "late private text");
        event(&mut e, Event::DiscardDetached).unwrap();
        assert!(!e.is_dirty());
        let mut wrong = s.clone();
        wrong.package_path = Some("/tmp/other.campaign".into());
        let g = e.guard();
        assert!(
            e.event(&wrong, &g, Event::Add, true, || panic!("stale factory"))
                .is_err()
        );
        assert!(
            e.event(&s, &g, Event::Add, false, || panic!("blocked factory"))
                .is_err()
        );
        assert!(e.merge(&wrong, &fixture()).is_err());
        let mut bad = fixture();
        bad["beats"][0]["place"] = Value::Null;
        assert!(e.merge(&s, &bad).is_err());
    }
    struct Fixture {
        editor: Editor,
        blocked: bool,
        error: Option<String>,
    }
    fn view(s: &Fixture, _: &mut Cx<Fixture>) -> El {
        editor_view(
            &s.editor,
            &Kit::neutral(true),
            "beats",
            Admission {
                actions_blocked: s.blocked,
                input_blocked: false,
            },
            ViewActions {
                context: (),
                event: |(), s: &mut Fixture, g, event| {
                    let scope = s.editor.scope.clone();
                    s.error = s
                        .editor
                        .event(&scope, &g, event, !s.blocked, || Ok(FRESH.into()))
                        .err();
                },
                title: |(), s: &mut Fixture, g, id| {
                    let scope = s.editor.scope.clone();
                    s.editor.title_input(&scope, g, id, true)
                },
                notes: |(), s: &mut Fixture, g, id| {
                    let scope = s.editor.scope.clone();
                    s.editor.notes_input(&scope, g, id, true)
                },
                note_admission: |_| true,
                image_preflight: |(), s, g, id, notes| {
                    s.editor.image_preflight(g, id, notes, s.editor.original())
                },
            },
        )
    }
    fn settle(rt: &mut Runtime<Fixture>) {
        for _ in 0..120 {
            if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                break;
            }
        }
    }
    fn tap(rt: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }
    #[test]
    fn selected_beat_image_aggregate_owner_and_history_budget_refuse_without_discard() {
        use base64::Engine as _;
        let s = scope();
        let mut original = fixture();
        for i in 0..4 {
            original["beats"].as_array_mut().unwrap().push(json!({
                "id":format!(" extra {i} "), "title":"Extra", "status":"planned",
                "notes":blank_value(), "place":null
            }));
        }
        let mut rt = Runtime::new(
            Fixture {
                editor: Editor::new(s.clone(), original.clone(), origins(s), HashSet::new())
                    .unwrap(),
                blocked: false,
                error: None,
            },
            view,
            (1200., 2100.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        let png = base64::engine::general_purpose::STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==").unwrap();
        let prepared = media::PreparedImage::prepare_bytes(&png).unwrap();
        for i in 0..=MAX_IMAGE_HISTORY_NOTES {
            tap(&mut rt, &format!("beats-row-{i}"));
            let (id, nonce) = rt.state.editor.image_selection().unwrap();
            let id = id.to_owned();
            let scope = rt
                .state
                .editor
                .image_notes(&id, nonce)
                .unwrap()
                .image_scope(media::Scope {
                    host_generation: 2,
                    campaign_id: "campaign".into(),
                    path: Some("/tmp/synthetic.campaign".into()),
                    revision: 9,
                    owner: media::Owner::SessionBeat {
                        record_id: "session".into(),
                        beat_id: id.clone(),
                        selection_epoch: nonce,
                    },
                    editor_epoch: 0,
                    structure_epoch: 0,
                });
            rt.state.editor.bind_images(Some(scope));
            rt.invalidate();
            settle(&mut rt);
            tap(&mut rt, "beats-notes-structure-toggle");
            tap(&mut rt, "beats-notes-select-block-0");
            tap(&mut rt, "beats-notes-image-after-0");
            tap(&mut rt, "beats-notes-image-path");
            rt.paste("/tmp/synthetic.png");
            settle(&mut rt);
            let n = rt.state.editor.image_notes_mut(&id, nonce).unwrap();
            let ticket = n.start_image_prepare().unwrap();
            n.complete_image_prepare(&ticket, Ok(prepared.clone()))
                .unwrap();
            // Measure the exact owner candidate with the selected note override,
            // not merely the edited field or the prepared image bytes.
            if i == 0 {
                let mut over = original.clone();
                over["summary"] =
                    json!([{"type":"p","children":[{"text":"x".repeat(MAX_SESSION_JSON_BYTES)}]}]);
                let err = rt
                    .state
                    .editor
                    .image_preflight(
                        &rt.state.editor.guard(),
                        &id,
                        &json!([{"type":"p","children":[{"text":"candidate"}]}]),
                        &over,
                    )
                    .unwrap_err();
                assert!(err.contains("16 MiB"));
                assert!(
                    rt.state
                        .editor
                        .image_notes(&id, nonce)
                        .unwrap()
                        .image_edit_pending()
                );
            }
            rt.invalidate();
            settle(&mut rt);
            tap(&mut rt, "beats-notes-image-apply");
            if i == MAX_IMAGE_HISTORY_NOTES {
                assert!(
                    rt.state
                        .editor
                        .image_notes(&id, nonce)
                        .unwrap()
                        .image_edit_pending()
                );
                assert!(
                    rt.state
                        .editor
                        .merge(rt.state.editor.scope(), &original)
                        .is_err()
                );
                tap(&mut rt, "beats-notes-image-discard");
                assert!(
                    !rt.state
                        .editor
                        .image_notes(&id, nonce)
                        .unwrap()
                        .image_history_retained()
                );
            } else {
                assert!(
                    rt.state
                        .editor
                        .image_notes(&id, nonce)
                        .unwrap()
                        .image_history_retained()
                );
                // Even an undone, currently clean image note retains its redo
                // history; do not silently clear it when selecting another beat.
                tap(&mut rt, "beats-notes-structure-undo");
                assert!(
                    rt.state
                        .editor
                        .image_notes(&id, nonce)
                        .unwrap()
                        .image_history_retained()
                );
            }
        }
        assert_eq!(
            rt.state
                .editor
                .merge(rt.state.editor.scope(), &original)
                .unwrap(),
            original
        );
        assert_eq!(
            rt.state
                .editor
                .beats
                .iter()
                .filter_map(|b| b.notes.as_ref())
                .filter(|n| n.image_history_retained())
                .count(),
            MAX_IMAGE_HISTORY_NOTES
        );
    }

    #[test]
    fn selected_beat_image_draft_history_and_selection_are_exact() {
        use base64::Engine as _;
        let mut rt = Runtime::new(
            Fixture {
                editor: editor(),
                blocked: false,
                error: None,
            },
            view,
            (1200., 1900.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "beats-row-0");
        let (id, nonce) = rt.state.editor.image_selection().unwrap();
        assert_eq!(id, OLD);
        assert!(rt.state.editor.image_notes(" remove ", nonce).is_none());
        let scope = rt
            .state
            .editor
            .image_notes(OLD, nonce)
            .unwrap()
            .image_scope(media::Scope {
                host_generation: 2,
                campaign_id: "campaign".into(),
                path: Some("/tmp/synthetic.campaign".into()),
                revision: 9,
                owner: media::Owner::SessionBeat {
                    record_id: "session".into(),
                    beat_id: OLD.into(),
                    selection_epoch: nonce,
                },
                editor_epoch: 0,
                structure_epoch: 0,
            });
        assert!(rt.state.editor.bind_images(Some(scope)));
        rt.invalidate();
        settle(&mut rt);
        tap(&mut rt, "beats-notes-structure-toggle");
        tap(&mut rt, "beats-notes-select-block-0");
        tap(&mut rt, "beats-notes-image-after-0");
        tap(&mut rt, "beats-notes-image-path");
        rt.paste("/tmp/synthetic.png");
        settle(&mut rt);
        assert!(rt.state.editor.is_dirty());
        assert!(
            rt.state
                .editor
                .merge(rt.state.editor.scope(), &fixture())
                .is_err()
        );
        assert!(event(&mut rt.state.editor, Event::Select(" remove ".into())).is_err());
        assert!(event(&mut rt.state.editor, Event::ReviewRemove(OLD.into())).is_err());
        assert_eq!(rt.state.editor.image_selection(), Some((OLD, nonce)));
        let note = rt.state.editor.image_notes_mut(OLD, nonce).unwrap();
        let ticket = note.start_image_prepare().unwrap();
        let png = base64::engine::general_purpose::STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==").unwrap();
        note.complete_image_prepare(
            &ticket,
            Ok(media::PreparedImage::prepare_bytes(&png).unwrap()),
        )
        .unwrap();
        rt.invalidate();
        settle(&mut rt);
        tap(&mut rt, "beats-notes-image-apply");
        let changed = rt
            .state
            .editor
            .merge(rt.state.editor.scope(), &fixture())
            .unwrap();
        assert_eq!(changed["beats"][0]["notes"][1]["type"], "img");
        assert_eq!(
            changed["beats"][0]["notes"][0],
            fixture()["beats"][0]["notes"][0]
        );
        assert_eq!(
            changed["beats"][0]["notes"][2],
            fixture()["beats"][0]["notes"][1]
        );
        assert_eq!(changed["beats"][1], fixture()["beats"][1]);
        tap(&mut rt, "beats-notes-structure-undo");
        assert_eq!(
            rt.state
                .editor
                .merge(rt.state.editor.scope(), &fixture())
                .unwrap(),
            fixture()
        );
        tap(&mut rt, "beats-notes-structure-redo");
        assert_eq!(
            rt.state
                .editor
                .merge(rt.state.editor.scope(), &fixture())
                .unwrap(),
            changed
        );
        select(&mut rt.state.editor, " remove ");
        assert!(rt.state.editor.image_notes(OLD, nonce).is_none());
        rt.state.editor.bind_images(None);
        select(&mut rt.state.editor, OLD);
        assert!(rt.state.editor.image_notes(OLD, nonce).is_none());
        assert!(rt.state.editor.image_notes_mut(OLD, nonce).is_none());
        assert_eq!(
            rt.state
                .editor
                .merge(rt.state.editor.scope(), &fixture())
                .unwrap(),
            changed
        );
    }

    #[test]
    fn single_beat_title_recovery_preserves_intentional_empty_buffer() {
        let mut draft = editor();
        let baseline = draft.beats[0].initial_title.clone();
        assert!(!baseline.is_empty());
        assert!(draft.restore_title_draft(OLD, &baseline, ""));
        assert_eq!(
            draft.single_dirty_title(),
            Some((OLD, baseline.as_str(), ""))
        );
    }

    #[test]
    fn single_beat_title_recovery_rejects_structural_edits() {
        let mut draft = editor();
        draft.test_set_title(OLD, "Changed literal title");
        assert!(draft.single_dirty_title().is_some());
        draft.beats.swap(0, 1);
        assert!(draft.single_dirty_title().is_none());
        draft.beats.swap(0, 1);
        assert!(draft.single_dirty_title().is_some());
        draft.beats.remove(1);
        assert!(draft.single_dirty_title().is_none());
        add(&mut draft, &[FRESH]).unwrap();
        assert!(draft.single_dirty_title().is_none());
        let mut added = editor();
        added.test_set_title(OLD, "Changed literal title");
        add(&mut added, &[FRESH]).unwrap();
        assert!(added.single_dirty_title().is_none());
    }

    #[test]
    fn actual_rune_single_beat_title_buffer_refuses_composition() {
        let mut rt = Runtime::new(
            Fixture {
                editor: editor(),
                blocked: false,
                error: None,
            },
            view,
            (1200., 1900.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "beats-row-0");
        tap(&mut rt, "beats-title");
        rt.paste(" recovered");
        settle(&mut rt);
        assert_eq!(rt.state.editor.single_dirty_title().unwrap().0, OLD);
        rt.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
        settle(&mut rt);
        assert!(rt.state.editor.single_dirty_title().is_none());
    }

    #[test]
    fn actual_rune_new_beat_structural_note_and_ime_existing_note() {
        let mut rt = Runtime::new(
            Fixture {
                editor: editor(),
                blocked: false,
                error: None,
            },
            view,
            (1200., 1900.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "beats-add");
        tap(&mut rt, "beats-title");
        rt.paste("New");
        settle(&mut rt);
        rt.state.blocked = true;
        rt.invalidate();
        settle(&mut rt);
        rt.paste(" beat");
        settle(&mut rt);
        rt.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt);
        assert!(
            rt.state
                .editor
                .merge(rt.state.editor.scope(), &fixture())
                .is_err()
        );
        rt.ime(rune::Ime::Commit("追加".into()));
        settle(&mut rt);
        rt.state.blocked = false;
        rt.invalidate();
        settle(&mut rt);
        tap(&mut rt, "beats-notes-structure-toggle");
        tap(&mut rt, "beats-notes-select-block-0");
        tap(&mut rt, "beats-notes-insert-after-heading-0");
        tap(&mut rt, "beats-notes-leaf-1-c0");
        rt.paste("Private 🦉");
        settle(&mut rt);
        tap(&mut rt, "beats-happened");
        let candidate = rt
            .state
            .editor
            .merge(rt.state.editor.scope(), &fixture())
            .unwrap();
        assert_eq!(candidate["beats"][2]["title"], "New beat追加");
        assert_eq!(candidate["beats"][2]["status"], "happened");
        assert_eq!(
            candidate["beats"][2]["notes"],
            json!([{"type":"p","children":[{"text":""}]},{"type":"h2","children":[{"text":"Private 🦉"}]}])
        );
        tap(&mut rt, "beats-row-0");
        tap(&mut rt, "beats-notes-leaf-0-c0");
        rt.paste(" revised");
        settle(&mut rt);
        let candidate = rt
            .state
            .editor
            .merge(rt.state.editor.scope(), &fixture())
            .unwrap();
        let mut expected = fixture()["beats"][0].clone();
        expected["notes"][0]["children"][0]["text"] = json!("Private marked revised");
        assert_eq!(candidate["beats"][0], expected);
        tap(&mut rt, "beats-row-1");
        tap(&mut rt, "beats-remove-review");
        assert!(
            rt.state
                .editor
                .merge(rt.state.editor.scope(), &fixture())
                .is_err()
        );
        tap(&mut rt, "beats-remove-cancel");
        assert_eq!(
            rt.state
                .editor
                .merge(rt.state.editor.scope(), &fixture())
                .unwrap(),
            candidate
        );
        tap(&mut rt, "beats-remove-review");
        tap(&mut rt, "beats-remove-confirm");
        let after = rt
            .state
            .editor
            .merge(rt.state.editor.scope(), &fixture())
            .unwrap();
        assert_eq!(
            after["beats"],
            json!([candidate["beats"][0], candidate["beats"][2]])
        );
        assert!(rt.state.error.is_none());
    }
}

#[cfg(test)]
mod host_tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    };
    const OLD: &str = "00000000-0000-4000-8000-000000000001";
    const NEW: &str = "00000000-0000-4000-8000-000000000003";
    struct Host {
        child: Child,
        input: ChildStdin,
        output: BufReader<ChildStdout>,
        serial: u64,
    }
    impl Host {
        fn spawn(path: &str) -> Self {
            let mut child = Command::new(path)
                .arg("serve")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let input = child.stdin.take().unwrap();
            let output = BufReader::new(child.stdout.take().unwrap());
            Self {
                child,
                input,
                output,
                serial: 0,
            }
        }
        fn call(&mut self, method: &str, params: Value) -> Value {
            self.serial += 1;
            writeln!(
                self.input,
                "{}",
                json!({"jsonrpc":"2.0","id":self.serial,"method":method,"params":params})
            )
            .unwrap();
            self.input.flush().unwrap();
            let mut line = String::new();
            assert!(self.output.read_line(&mut line).unwrap() > 0);
            let reply: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(reply["id"], self.serial);
            reply
                .get("result")
                .unwrap_or_else(|| panic!("{method}: {reply}"))
                .clone()
        }
        fn read(&mut self, id: &str, epoch: u64) -> (Scope, Value, Origins) {
            let snapshot = self.call("campaign.inspect", json!({}));
            let c = &snapshot["campaign"];
            let scope = Scope {
                host_generation: 1,
                package_path: snapshot["path"].as_str().map(PathBuf::from),
                campaign_id: c["id"].as_str().unwrap().into(),
                revision: snapshot["revision"].as_u64().unwrap(),
                session_id: id.into(),
                owner_epoch: epoch,
                mount: (1, 2, 3),
            };
            let entries = c["threads"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| ThreadOriginEntry {
                    thread_id: t["id"].as_str().unwrap().into(),
                    origin_ref: t
                        .get("originRef")
                        .filter(|v| !v.is_null())
                        .map(|v| serde_json::from_value(v.clone()).unwrap()),
                })
                .collect();
            let origins = Origins::new(scope.clone(), entries).unwrap();
            let raw = self.call("session.get", json!({"sessionId":id}));
            assert_eq!(raw["revision"], scope.revision);
            (scope, raw["session"].clone(), origins)
        }
    }
    impl Drop for Host {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
    #[test]
    fn actual_host_whole_session_add_remove_undo_and_historical_origin() {
        let Ok(host) = std::env::var("CAMPAIGN_SESSION_BEATS_TEST_HOST") else {
            return;
        };
        let mut h = Host::spawn(&host);
        let new = h.call(
            "campaign.new",
            json!({"name":"Synthetic beat authoring","expectedRevision":0}),
        );
        let loc = h.call(
            "location.create",
            json!({"name":"Harbor","expectedRevision":new["revision"]}),
        );
        let lid = loc["location"]["id"].as_str().unwrap().to_owned();
        let npc = h.call(
            "npc.create",
            json!({"name":"Scribe","expectedRevision":loc["revision"]}),
        );
        let nid = npc["npc"]["id"].as_str().unwrap().to_owned();
        let created=h.call("session.create",json!({"title":"Private session","expectedRevision":npc["revision"],
            "beats":[{"id":OLD,"title":"Remove me","status":"skipped","notes":[{"type":"p","children":[{"text":"PRIVATE_REMOVED","futureMark":{"keep":true}}]}]},
                     {"id":"keep","title":"Keep exact","status":"happened","notes":[{"type":"p","children":[{"text":"PRIVATE_KEEP","italic":true}]},{"type":"customWidget","children":[{"text":"PRIVATE_OPAQUE"}],"future":{"keep":[1,null]}}]}],
            "links":[{"kind":"npc","targetId":nid,"label":"  literal historical  "}]}));
        let sid = created["session"]["id"].as_str().unwrap().to_owned();
        let placed=h.call("session.beat.setPlace",json!({"sessionId":sid,"beatId":OLD,"place":{"kind":"location","locationId":lid},"expectedRevision":created["revision"]}));
        let placed=h.call("session.beat.setPlace",json!({"sessionId":sid,"beatId":"keep","place":{"kind":"location","locationId":lid},"expectedRevision":placed["revision"]}));
        let visited=h.call("session.visit.record",json!({"sessionId":sid,"place":{"kind":"location","locationId":lid},"note":"Private historical visit","expectedRevision":placed["revision"]}));
        let thread = h.call(
            "thread.create",
            json!({"title":"Historical origin","expectedRevision":visited["revision"]}),
        );
        let mut raw_thread = thread["thread"].clone();
        let tid = raw_thread["id"].as_str().unwrap().to_owned();
        raw_thread["originRef"] = json!({"kind":"beat","sessionId":sid,"beatId":OLD});
        let thread = h.call(
            "thread.update",
            json!({"thread":raw_thread,"expectedRevision":thread["revision"]}),
        );
        raw_thread = thread["thread"].clone();
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("synthetic.campaign");
        h.call(
            "campaign.save",
            json!({"path":path,"expectedRevision":thread["revision"]}),
        );
        let (scope, original, origins) = h.read(&sid, 1);
        let mut e = Editor::new(scope.clone(), original.clone(), origins, HashSet::new()).unwrap();
        assert_eq!(e.origins.references(OLD), 1);
        let before = h.call("campaign.inspect", json!({}));
        let history = h.call("history.status", json!({}));
        let workspace = h.call("workspace.status", json!({}));
        let presenter = h.call("presentation.status", json!({}));
        let act = |e: &mut Editor, a| {
            let g = e.guard();
            e.event(&scope, &g, a, true, || panic!("no allocation"))
                .unwrap();
        };
        act(&mut e, Event::Select(OLD.into()));
        act(&mut e, Event::ReviewRemove(OLD.into()));
        act(&mut e, Event::CancelRemove);
        assert!(!e.is_dirty());
        assert_eq!(h.call("campaign.inspect", json!({})), before);
        act(&mut e, Event::ReviewRemove(OLD.into()));
        act(&mut e, Event::ConfirmRemove);
        let mut ids = [OLD, NEW].into_iter();
        let g = e.guard();
        e.event(&scope, &g, Event::Add, true, || {
            Ok(ids.next().expect("ID attempt").into())
        })
        .unwrap();
        let g = e.guard();
        e.title_input(&scope, &g, NEW, true)
            .replace_text(" New beat ");
        act(
            &mut e,
            Event::Status {
                beat_id: NEW.into(),
                status: Status::Planned,
            },
        );
        act(
            &mut e,
            Event::Move {
                beat_id: NEW.into(),
                to: 0,
            },
        );
        let sub = e.candidate(&scope, &original).unwrap();
        sub.validate_source(&scope, &original).unwrap();
        let ack: Reply = serde_json::from_value(h.call(sub.method(), sub.params())).unwrap();
        let readback: Reply =
            serde_json::from_value(h.call("session.get", json!({"sessionId":sid}))).unwrap();
        let (next, _, origins) = h.read(&sid, 2);
        e.accept(&sub, next, &ack, &readback, origins).unwrap();
        assert!(!e.is_dirty());
        assert!(e.reservations().contains(OLD));
        assert_eq!(ack.session["beats"][0]["id"], NEW);
        assert!(ack.session["beats"][0]["place"].is_null());
        assert_eq!(ack.session["beats"][1], original["beats"][1]);
        assert_eq!(ack.session["visits"], original["visits"]);
        assert_eq!(ack.session["links"], original["links"]);
        let resolved = h.call("thread.origin.get", json!({"threadId":tid}));
        assert_eq!(resolved["originRef"], raw_thread["originRef"]);
        assert_eq!(resolved["resolved"]["beatAvailable"], false);
        assert_eq!(
            h.call("thread.get", json!({"threadId":tid}))["thread"],
            raw_thread
        );
        assert_eq!(h.call("workspace.status", json!({})), workspace);
        assert_eq!(h.call("presentation.status", json!({})), presenter);
        let hist = h.call("history.status", json!({}));
        assert_eq!(
            hist["history"]["length"].as_u64().unwrap(),
            history["history"]["length"].as_u64().unwrap() + 1
        );
        let undone = h.call("history.undo", json!({"expectedRevision":ack.revision}));
        assert_eq!(
            h.call("session.get", json!({"sessionId":sid}))["session"],
            original
        );
        assert_eq!(
            h.call("thread.origin.get", json!({"threadId":tid}))["resolved"]["beatAvailable"],
            true
        );
        let redone = h.call(
            "history.redo",
            json!({"expectedRevision":undone["revision"]}),
        );
        assert_eq!(
            h.call("session.get", json!({"sessionId":sid}))["session"],
            ack.session
        );
        assert_eq!(
            h.call("thread.origin.get", json!({"threadId":tid}))["resolved"]["beatAvailable"],
            false
        );
        h.call(
            "campaign.save",
            json!({"expectedRevision":redone["revision"]}),
        );
        drop(h);
        let mut fresh = Host::spawn(&host);
        fresh.call("campaign.open", json!({"path":path,"expectedRevision":0}));
        assert_eq!(
            fresh.call("session.get", json!({"sessionId":sid}))["session"],
            ack.session
        );
        assert_eq!(
            fresh.call("thread.origin.get", json!({"threadId":tid}))["resolved"]["beatAvailable"],
            false
        );
        assert_eq!(fresh.call("presentation.live", json!({})), Value::Null);
    }
}
