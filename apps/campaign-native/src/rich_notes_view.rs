//! GM-only, lossless constrained text editing; never fetches image URLs.
//! The host owns record identity, revision checks, saving and scrolling.

pub(crate) mod continuous;

use crate::rich_note_structure::{
    self as structure, Action, Guard, Mark, MarkGuard, MarkRange, NewBlock, RangeEndpoint,
    RangeGuard, RangeKind, RangePlan, Removal, SelectionInfo, StructureHistory,
};
use crate::rich_notes::{
    BlockKind, DisplayWidth, ImageSource, NoteError, NoteNode, NotePath, PathStep,
    RichNoteDocument, TextPatch,
};
use crate::{
    note_image_authoring as media, note_image_rendering as raster, note_plain_copy as plain,
};
use rune::{El, TextEdit, TextStyle, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use std::{
    collections::HashMap,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

const MAX_LEAVES: usize = 1024;
// Rune counts Unicode scalars, not UTF-8 bytes. Four UTF-8 bytes per
// scalar gives a worst-case 64 KiB per editable leaf.
const MAX_LEAF_CHARS: usize = 16 * 1024;
const MAX_NODES: usize = 4096;
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

struct Draft {
    path: NotePath,
    expected: String,
    edit: TextEdit,
}

#[derive(Clone, Debug)]
enum Selection {
    Block {
        guard: Guard,
        info: SelectionInfo,
        armed: bool,
        width: Option<Box<TextEdit>>,
    },
    Leaf {
        guard: MarkGuard,
        selected: Option<(usize, usize)>,
        excerpt: Option<String>,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct UiGuard {
    epoch: u64,
    nonce: u64,
}
#[derive(Clone, Debug)]
enum Event {
    Toggle,
    OpenContinuous,
    ChooseContinuous(continuous::Choice),
    KeepContinuous,
    DiscardContinuous,
    ContinuousMark(rune::Mark),
    ContinuousBlockStyle(rune::Block),
    ApplyWidth,
    DiscardWidth,
    OpenCopy,
    CloseCopy,
    BeginRange {
        parent: Vec<usize>,
        start: usize,
    },
    RangeParagraph {
        side: RangeSide,
        index: usize,
    },
    SetRangeCaret(RangeSide),
    ReviewRange(RangeKind),
    ConfirmRange(RangeKind),
    DiscardRange,
    SelectBlock(NotePath),
    SelectLeaf(NotePath),
    Apply(Action),
    ArmRemove,
    CancelRemove,
    Format {
        mark: Mark,
        enabled: bool,
        selection: bool,
    },
    Undo,
    Redo,
    DiscardDetached,
    BeginImage(media::Edit),
    BrowseImage,
    PrepareImage,
    PasteImage,
    ApplyImage,
    DiscardImage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImageRequest {
    Browse,
    Prepare,
    Paste,
}

struct ImageWork {
    draft: media::Draft,
    path: TextEdit,
    prepared_source: Option<media::PrepareSource>,
    request: Option<ImageRequest>,
}

impl ImageWork {
    fn matches_source(&self, source: &media::PrepareSource) -> bool {
        match source {
            media::PrepareSource::File(path) => self.path.text == *path,
            media::PrepareSource::ClipboardPng => self.path.text.is_empty(),
        }
    }
    fn prepared_current(&self) -> bool {
        self.prepared_source
            .as_ref()
            .is_some_and(|source| self.matches_source(source))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CopyScope {
    pub owner: media::Scope,
    pub mode_generation: u64,
    pub mount_epoch: u64,
    pub authority: plain::Authority,
    pub mount: (
        crate::workspace::Id,
        crate::workspace::Id,
        crate::workspace::Id,
    ),
}
struct CopyMode {
    nonce: u64,
    authority: plain::Authority,
    projection: plain::Projection,
}
struct ContinuousWork {
    scope: CopyScope,
    active: bool,
    nonce: u64,
    structure_epoch: u64,
    baseline: [u8; 32],
    choices: Vec<continuous::Choice>,
    run: Option<continuous::Run>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RangeSide {
    Start,
    End,
}
struct RangePicker {
    index: usize,
    edit: TextEdit,
    chosen: Option<RangeEndpoint>,
}
impl RangePicker {
    fn new(run: &plain::Run, index: usize) -> Result<Self, String> {
        let literal = run
            .paragraphs
            .get(index)
            .ok_or("Paragraph no longer available.")?;
        let mut edit = TextEdit::new(literal);
        edit.set_caret(0);
        Ok(Self {
            index,
            edit,
            chosen: None,
        })
    }
    fn choose(&mut self, run: &plain::Run) -> Result<(), String> {
        let expected = run
            .paragraphs
            .get(self.index)
            .ok_or("Paragraph unavailable.")?;
        let byte = self.edit.focus;
        if &self.edit.text != expected
            || self.edit.anchor != byte
            || byte > expected.len()
            || !expected.is_char_boundary(byte)
            || self.edit.is_composing()
        {
            return Err(
                "Choose one collapsed caret in the exact paragraph, then Set endpoint.".into(),
            );
        }
        self.chosen = Some(RangeEndpoint {
            parent: run.parent.clone(),
            index: run.start + self.index,
            byte,
        });
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RangePendingKind {
    Paste,
    Cut,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct RangeTicket {
    purpose: RangePendingKind,
    work_nonce: u64,
    ui: UiGuard,
    scope: CopyScope,
    guard: RangeGuard,
}
struct RangeWork {
    scope: CopyScope,
    nonce: u64,
    baseline: [u8; 32],
    run: Rc<plain::Run>,
    start: RangePicker,
    end: RangePicker,
    active: bool,
    pending: Option<RangeTicket>,
    replacement: Option<String>,
    rich_replacement: Option<Vec<serde_json::Value>>,
    normalized_crlf: bool,
    review: Option<RangePlan>,
}
impl RangeWork {
    fn picker_mut(&mut self, side: RangeSide) -> &mut RangePicker {
        match side {
            RangeSide::Start => &mut self.start,
            RangeSide::End => &mut self.end,
        }
    }
    fn endpoints(&self) -> Result<(RangeEndpoint, RangeEndpoint), String> {
        Ok((
            self.start
                .chosen
                .clone()
                .ok_or("Set the exact start caret first.")?,
            self.end
                .chosen
                .clone()
                .ok_or("Set the exact end caret first.")?,
        ))
    }
    fn invalidate(&mut self) {
        self.active = false;
        self.pending = None;
        self.review = None;
    }
}
pub(crate) struct RichNotesEditor {
    document: Arc<RichNoteDocument>, // accepted raw baseline, never a draft
    working: Arc<RichNoteDocument>,
    working_changed: bool,
    drafts: Vec<Draft>,
    indices: HashMap<NotePath, usize>,
    epoch: u64,
    input_epoch: u64,
    nonce: u64,
    last_input_path: Option<NotePath>,
    editing_structure: bool,
    selection: Option<Selection>,
    history: StructureHistory,
    error: Option<String>,
    stale_input: TextEdit,
    image_scope: Option<media::Scope>,
    image_cache: Option<Arc<raster::PrivateNoteImages>>,
    image_work: Option<ImageWork>,
    image_history_retained: bool,
    copy_scope: Option<CopyScope>,
    copy_mode: Option<CopyMode>,
    range_work: Option<RangeWork>,
    continuous_work: Option<ContinuousWork>,
}

impl RichNotesEditor {
    fn mount(document: &RichNoteDocument) -> (Vec<Draft>, HashMap<NotePath, usize>) {
        let drafts: Vec<_> = document
            .text_leaves()
            .into_iter()
            .filter(|leaf| leaf.text.chars().count() <= MAX_LEAF_CHARS)
            .take(MAX_LEAVES)
            .map(|leaf| Draft {
                path: leaf.path,
                expected: leaf.text.to_owned(),
                edit: TextEdit::new(leaf.text)
                    .with_input_budget(rune::InputBudget::chars(MAX_LEAF_CHARS)),
            })
            .collect();
        let indices = drafts
            .iter()
            .enumerate()
            .map(|(index, draft)| (draft.path.clone(), index))
            .collect();
        (drafts, indices)
    }
    fn accepted_only(document: Arc<RichNoteDocument>) -> Self {
        Self {
            working: Arc::clone(&document),
            document,
            working_changed: false,
            drafts: vec![],
            indices: HashMap::new(),
            epoch: 0,
            input_epoch: 0,
            nonce: 0,
            last_input_path: None,
            editing_structure: false,
            selection: None,
            history: StructureHistory::default(),
            error: None,
            stale_input: TextEdit::new(""),
            image_scope: None,
            image_cache: None,
            image_work: None,
            image_history_retained: false,
            copy_scope: None,
            copy_mode: None,
            range_work: None,
            continuous_work: None,
        }
    }
    pub(crate) fn new(document: RichNoteDocument) -> Self {
        let (drafts, indices) = Self::mount(&document);
        let document = Arc::new(document);
        let epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
        Self {
            working: Arc::clone(&document),
            document,
            working_changed: false,
            drafts,
            indices,
            epoch,
            input_epoch: epoch,
            nonce: 0,
            last_input_path: None,
            editing_structure: false,
            selection: None,
            history: StructureHistory::default(),
            error: None,
            image_scope: None,
            image_cache: None,
            image_work: None,
            image_history_retained: false,
            copy_scope: None,
            copy_mode: None,
            range_work: None,
            continuous_work: None,
            stale_input: TextEdit::new("")
                .with_input_budget(rune::InputBudget::chars(MAX_LEAF_CHARS)),
        }
    }
    pub(crate) fn document(&self) -> &RichNoteDocument {
        &self.document
    }
    #[cfg(test)]
    pub(crate) fn test_make_dirty(&mut self) {
        if let Some(draft) = self.drafts.first_mut() {
            draft.edit.text.push('x');
        } else {
            self.working_changed = true;
        }
    }
    #[cfg(test)]
    pub(crate) fn test_set_first_leaf_text(&mut self, text: &str) {
        if let Some(draft) = self.drafts.first_mut() {
            draft.edit.text = text.to_owned();
        }
    }
    pub(crate) fn patches(&self) -> Vec<TextPatch> {
        self.drafts
            .iter()
            .filter(|draft| draft.edit.text != draft.expected)
            .map(|draft| TextPatch {
                path: draft.path.clone(),
                expected: draft.expected.clone(),
                replacement: draft.edit.text.clone(),
            })
            .collect()
    }
    /// Return the one changed plain text leaf eligible for the deliberately
    /// narrow Session recovery path. This never materializes or applies JSON.
    pub(crate) fn single_dirty_literal_leaf(&self) -> Option<(NotePath, String, String)> {
        if self.working_changed
            || self.has_composition()
            || self.detached_dirty()
            || self.image_work.is_some()
            || self.range_work.is_some()
            || self.continuous_work.is_some()
            || self.width_pending()
            || self.selection.is_some()
        {
            return None;
        }
        let mut patches = self.patches().into_iter();
        let patch = patches.next()?;
        if patches.next().is_some()
            || patch.expected.chars().any(|c| c == '\n' || c == '\r')
            || patch.replacement.chars().any(|c| c == '\n' || c == '\r')
            || patch.expected.chars().any(char::is_control)
            || patch.replacement.chars().any(char::is_control)
        {
            return None;
        }
        let mut leaves = self.document.text_leaves().into_iter();
        let leaf = leaves.find(|leaf| leaf.path == patch.path)?;
        if leaf.text != patch.expected || leaf.caption || leaf.marks != Default::default() {
            return None;
        }
        Some((patch.path, patch.expected, patch.replacement))
    }

    /// Restore only a literal leaf into the existing mounted edit buffer.
    /// The accepted document and working JSON remain untouched.
    pub(crate) fn restore_literal_leaf(
        &mut self,
        path: &NotePath,
        expected: &str,
        replacement: &str,
    ) -> bool {
        if self.is_dirty()
            || self.has_composition()
            || self.image_work.is_some()
            || self.range_work.is_some()
            || self.continuous_work.is_some()
            || self.width_pending()
            || self.selection.is_some()
            || self.working_changed
            || replacement == expected
            || expected.chars().any(|c| c == '\n' || c == '\r')
            || replacement.chars().any(|c| c == '\n' || c == '\r')
            || expected.chars().any(char::is_control)
            || replacement.chars().any(char::is_control)
        {
            return false;
        }
        let Some(leaf) = self
            .document
            .text_leaves()
            .into_iter()
            .find(|leaf| &leaf.path == path)
        else {
            return false;
        };
        if leaf.text != expected || leaf.caption || leaf.marks != Default::default() {
            return false;
        }
        let Some(&index) = self.indices.get(path) else {
            return false;
        };
        self.drafts[index].edit.text = replacement.to_owned();
        true
    }
    /// Private crash-recovery text only. Never resolves media or applies a patch.
    pub(crate) fn recovery_fields(&self, label: &str) -> Vec<(String, String)> {
        let mut fields = Vec::new();
        if self.working_changed {
            fields.push((
                format!("{label} (local document JSON)"),
                self.working.as_value().to_string(),
            ));
        }
        for draft in &self.drafts {
            if draft.edit.text != draft.expected || draft.edit.is_composing() {
                let field = format!("{label} leaf {:?}", draft.path);
                fields.push((field.clone(), draft.edit.text.clone()));
                if let Some((preedit, _)) = draft.edit.preedit() {
                    fields.push((format!("{field} (composition)"), preedit.into()));
                }
            }
        }
        if self.detached_dirty() {
            fields.push((
                format!("{label} detached input"),
                self.stale_input.text.clone(),
            ));
            if let Some((preedit, _)) = self.stale_input.preedit() {
                fields.push((format!("{label} detached composition"), preedit.into()));
            }
        }
        if let Some(work) = &self.range_work {
            if let Some(blocks) = &work.rich_replacement {
                fields.push((
                    format!("{label} unapplied rich range fragment"),
                    serde_json::Value::Array(blocks.clone()).to_string(),
                ));
            } else if let Some(replacement) = &work.replacement {
                fields.push((
                    format!("{label} unapplied range replacement"),
                    replacement.clone(),
                ));
            }
        }
        if let Some(run) = self
            .continuous_work
            .as_ref()
            .and_then(|work| work.run.as_ref())
        {
            fields.push((
                format!("{label} pending continuous {}", run.label()),
                run.recovery_text(),
            ));
            if let Some((preedit, _)) = run.edit.preedit() {
                fields.push((
                    format!("{label} continuous input composition"),
                    preedit.into(),
                ));
            }
        }
        if let Some(Selection::Block {
            guard,
            width: Some(width),
            ..
        }) = &self.selection
            && (!width.text.is_empty() || width.is_composing())
        {
            fields.push((
                format!("{label} private width input {:?}", guard.path()),
                width.text.clone(),
            ));
            if let Some((preedit, _)) = width.preedit() {
                fields.push((format!("{label} private width composition"), preedit.into()));
            }
        }
        fields
    }
    pub(crate) fn detached_dirty(&self) -> bool {
        !self.stale_input.text.is_empty() || self.stale_input.is_composing()
    }
    pub(crate) fn discard_detached(&mut self) {
        self.stale_input =
            TextEdit::new("").with_input_budget(rune::InputBudget::chars(MAX_LEAF_CHARS));
    }
    pub(crate) fn retained_detached(&self) -> (&str, Option<&str>) {
        (
            &self.stale_input.text,
            self.stale_input.preedit().map(|(s, _)| s),
        )
    }
    pub(crate) fn has_composition(&self) -> bool {
        self.drafts.iter().any(|d| d.edit.is_composing())
            || self.stale_input.is_composing()
            || self
                .image_work
                .as_ref()
                .is_some_and(|w| w.path.is_composing())
            || self
                .range_work
                .as_ref()
                .is_some_and(|w| w.start.edit.is_composing() || w.end.edit.is_composing())
            || self
                .continuous_work
                .as_ref()
                .and_then(|w| w.run.as_ref())
                .is_some_and(|r| r.edit.is_composing())
            || matches!(&self.selection, Some(Selection::Block { width: Some(width), .. }) if width.is_composing())
    }
    pub(crate) fn image_history_retained(&self) -> bool {
        self.image_history_retained
    }
    pub(crate) fn image_edit_pending(&self) -> bool {
        self.image_work.is_some()
    }
    pub(crate) fn range_edit_pending(&self) -> bool {
        self.range_work.is_some() || self.continuous_work.is_some() || self.width_pending()
    }
    fn width_pending(&self) -> bool {
        matches!(&self.selection, Some(Selection::Block { width: Some(width), .. }) if !width.text.is_empty() || width.is_composing())
    }
    pub(crate) fn image_removal_armed(&self) -> bool {
        matches!(&self.selection, Some(Selection::Block { info, armed: true, .. })
            if info.removal == Removal::ConfirmImage)
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.working_changed
            || self.image_work.is_some()
            || self.range_work.is_some()
            || self.continuous_work.is_some()
            || self.width_pending()
            || self.detached_dirty()
            || self
                .drafts
                .iter()
                .any(|draft| draft.edit.text != draft.expected || draft.edit.is_composing())
    }
    fn materialized(&self) -> Result<RichNoteDocument, NoteError> {
        let mut candidate = self.working.as_ref().clone();
        candidate.apply_text_patches(&self.patches())?;
        Ok(candidate)
    }
    /// Candidate remains private local until the one owner update is acknowledged.
    pub(crate) fn candidate(&self) -> Result<RichNoteDocument, NoteError> {
        if self.image_work.is_some() {
            return Err(NoteError::ImageDraftPending);
        }
        if self.range_work.is_some() {
            return Err(NoteError::RangeDraftPending);
        }
        if self.continuous_work.is_some() {
            return Err(NoteError::ContinuousDraftPending);
        }
        if self.width_pending() {
            return Err(NoteError::WidthDraftPending);
        }
        self.image_document()
    }
    fn image_document(&self) -> Result<RichNoteDocument, NoteError> {
        if self.detached_dirty() {
            return Err(NoteError::DetachedInput);
        }
        if self.has_composition() {
            return Err(NoteError::UncommittedInput);
        }
        self.materialized()
    }
    /// Retain the private local draft, but revoke callbacks from an old
    /// owner-page mount (including clipboard/range/media leases).
    pub(crate) fn revoke_owner_mount(&mut self) {
        self.epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
        self.input_epoch = self.epoch;
        self.nonce = self.nonce.wrapping_add(1);
        self.bind_images(None);
        self.bind_copy(None);
        self.invalidate_range();
    }
    pub(crate) fn image_scope(&self, mut scope: media::Scope) -> media::Scope {
        scope.editor_epoch = self.epoch;
        scope.structure_epoch = self.history.epoch();
        scope
    }
    pub(crate) fn bind_images(&mut self, scope: Option<media::Scope>) -> bool {
        if self.image_scope == scope {
            return false;
        }
        self.image_scope = scope;
        self.image_cache = None;
        // Old rendered copy providers must lose their lease before any
        // replacement owner or revision can mount selection.
        self.bind_copy(None);
        // A confirmation belongs to the exact mounted owner scope. A new
        // revision, package or editor binding cannot inherit its armed tap.
        if let Some(Selection::Block { info, armed, .. }) = &mut self.selection
            && info.removal == Removal::ConfirmImage
        {
            *armed = false;
            self.nonce = self.nonce.wrapping_add(1);
        }
        // A click queued behind another local worker job cannot resume
        // automatically after Stop, mode/owner change, or rebinding.
        if let Some(work) = &mut self.image_work {
            work.request = None;
        }
        true
    }
    pub(crate) fn image_render_request(&self) -> Option<raster::Request> {
        // Only a bounded raw hint on the UI thread. Descriptor construction
        // and every image byte check/decode remain worker-side.
        fn possible_image(value: &serde_json::Value) -> bool {
            let mut stack = vec![value];
            let mut remaining = 4096usize;
            while let Some(value) = stack.pop() {
                if remaining == 0 {
                    return true;
                }
                remaining -= 1;
                if value.get("type").and_then(serde_json::Value::as_str) == Some("img") {
                    return true;
                }
                let children = value
                    .as_array()
                    .or_else(|| value.get("children").and_then(serde_json::Value::as_array));
                if let Some(children) = children {
                    if children.len() > remaining.saturating_sub(stack.len()) {
                        return true;
                    }
                    stack.extend(children);
                }
            }
            false
        }
        let scope = self.image_scope.clone()?;
        if !possible_image(self.working.as_value()) {
            return None;
        }
        Some(raster::Request::new(scope, Arc::clone(&self.working)))
    }
    pub(crate) fn install_image_cache(
        &mut self,
        scope: &media::Scope,
        cache: Arc<raster::PrivateNoteImages>,
    ) {
        if self.image_scope.as_ref() == Some(scope) {
            self.image_cache = Some(cache);
        }
    }
    pub(crate) fn image_request(&self) -> Option<ImageRequest> {
        self.image_work.as_ref()?.request
    }
    pub(crate) fn image_request_take(&mut self) -> Option<ImageRequest> {
        self.image_work.as_mut()?.request.take()
    }
    pub(crate) fn image_pick_snapshot(&self) -> Result<(media::Selection, String), String> {
        let doc = self.image_document().map_err(|e| e.to_string())?;
        let scope = self
            .image_scope
            .as_ref()
            .ok_or("Private note editor unavailable.")?;
        let work = self
            .image_work
            .as_ref()
            .ok_or("Select an image operation.")?;
        work.draft.selection().current(scope, &doc)?;
        Ok((work.draft.selection().clone(), work.path.text.clone()))
    }
    pub(crate) fn accept_image_path(
        &mut self,
        selection: &media::Selection,
        previous: &str,
        path: String,
    ) -> Result<(), String> {
        let doc = self.image_document().map_err(|e| e.to_string())?;
        let scope = self
            .image_scope
            .as_ref()
            .ok_or("Private note editor unavailable.")?;
        let work = self.image_work.as_mut().ok_or("Image operation closed.")?;
        if work.draft.selection() != selection || work.path.text != previous {
            return Err("Stale image picker answer ignored.".into());
        }
        work.draft.choose_path(scope, &doc, path.clone())?;
        work.path = TextEdit::new(&path).with_input_budget(rune::InputBudget::chars(8192));
        work.prepared_source = None;
        Ok(())
    }
    pub(crate) fn start_image_prepare(&mut self) -> Result<media::PrepareTicket, String> {
        let doc = self.image_document().map_err(|e| e.to_string())?;
        let scope = self
            .image_scope
            .as_ref()
            .ok_or("Private note editor unavailable.")?;
        let work = self.image_work.as_mut().ok_or("Image operation closed.")?;
        work.draft
            .choose_path(scope, &doc, work.path.text.clone())?;
        work.prepared_source = None;
        work.draft.start_prepare(scope, &doc)
    }
    pub(crate) fn start_clipboard_prepare(&mut self) -> Result<media::PrepareTicket, String> {
        let doc = self.image_document().map_err(|e| e.to_string())?;
        let scope = self
            .image_scope
            .as_ref()
            .ok_or("Private note editor unavailable.")?;
        let work = self.image_work.as_mut().ok_or("Image operation closed.")?;
        let ticket = work.draft.start_clipboard(scope, &doc)?;
        // Explicit clipboard selection replaces—not interprets—the filename.
        work.path = TextEdit::new("").with_input_budget(rune::InputBudget::chars(8192));
        work.prepared_source = None;
        Ok(ticket)
    }
    pub(crate) fn image_prepare_pending(&self, ticket: &media::PrepareTicket) -> bool {
        self.image_work
            .as_ref()
            .is_some_and(|work| work.draft.pending_matches(ticket))
    }
    pub(crate) fn image_prepare_current(&self, ticket: &media::PrepareTicket) -> bool {
        let Some(work) = &self.image_work else {
            return false;
        };
        let Some(scope) = &self.image_scope else {
            return false;
        };
        work.draft.pending_matches(ticket)
            && work.matches_source(ticket.source())
            && ticket
                .selection()
                .current(
                    scope,
                    &match self.image_document() {
                        Ok(document) => document,
                        Err(_) => return false,
                    },
                )
                .is_ok()
    }
    pub(crate) fn complete_image_prepare(
        &mut self,
        ticket: &media::PrepareTicket,
        result: Result<media::PreparedImage, String>,
    ) -> Result<(), String> {
        let live = self.image_document().map_err(|e| e.to_string());
        let scope = self
            .image_scope
            .as_ref()
            .ok_or("Private note editor unavailable.");
        let work = self.image_work.as_mut().ok_or("Image operation closed.")?;
        if !work.matches_source(ticket.source()) || live.is_err() || scope.is_err() {
            work.draft.cancel_prepare(ticket);
            return Err("Stale private note image preparation ignored.".into());
        }
        work.draft
            .complete_prepare(ticket, scope?, &live?, result)?;
        work.prepared_source = Some(ticket.source().clone());
        Ok(())
    }
    pub(crate) fn cancel_image_prepare(&mut self, ticket: &media::PrepareTicket) -> bool {
        self.image_work
            .as_mut()
            .is_some_and(|work| work.draft.cancel_prepare(ticket))
    }
    pub(crate) fn set_image_error(&mut self, error: Option<String>) {
        self.error = error;
    }
    fn image_path_input(
        &mut self,
        g: UiGuard,
        scope: &media::Scope,
        admitted: bool,
    ) -> &mut TextEdit {
        if admitted
            && self.image_scope.as_ref() == Some(scope)
            && self.ui_guard() == g
            && let Some(work) = &mut self.image_work
        {
            return &mut work.path;
        }
        &mut self.stale_input
    }
    pub(crate) fn replace_document(&mut self, document: RichNoteDocument) {
        *self = Self::new(document);
    }
    pub(crate) fn discard(&mut self) {
        self.replace_document(self.document.as_ref().clone());
    }
    pub(crate) fn bind_copy(&mut self, scope: Option<CopyScope>) -> bool {
        let detached = self.revoke_copy_if_detached();
        let scope = scope.filter(|scope| {
            scope.authority.current()
                && self.image_scope.as_ref() == Some(&scope.owner)
                && scope.owner.editor_epoch == self.epoch
                && scope.owner.structure_epoch == self.history.epoch()
        });
        if self.copy_scope == scope {
            return detached;
        }
        self.copy_scope = scope;
        // Invalidate exact event guards even when copy was not opened.
        self.nonce = self.nonce.wrapping_add(1);
        self.close_copy_mode();
        self.invalidate_range();
        if let Some(work) = &mut self.continuous_work {
            work.active = false;
        }
        true
    }
    fn invalidate_range(&mut self) {
        if let Some(work) = &mut self.range_work {
            work.invalidate();
        }
    }
    fn discard_range(&mut self) {
        if self.range_work.take().is_some() {
            self.input_epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
        }
    }
    fn close_copy_mode(&mut self) {
        if self.copy_mode.take().is_some() {
            self.input_epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
        }
    }
    fn revoke_copy_if_detached(&mut self) -> bool {
        let mut continuous_changed = false;
        if self.detached_dirty()
            && let Some(work) = &mut self.continuous_work
            && work.active
        {
            work.active = false;
            continuous_changed = true;
            self.nonce = self.nonce.wrapping_add(1);
        }
        if (self.copy_mode.is_some() || self.range_work.as_ref().is_some_and(|w| w.active))
            && (self.detached_dirty() || self.has_composition())
        {
            self.close_copy_mode();
            self.invalidate_range();
            self.nonce = self.nonce.wrapping_add(1);
            true
        } else {
            continuous_changed
        }
    }
    fn input_for(&mut self, epoch: u64, path: &NotePath) -> &mut TextEdit {
        if self.copy_mode.is_none()
            && self.range_work.is_none()
            && self.continuous_work.is_none()
            && epoch == self.input_epoch
            && let Some(&index) = self.indices.get(path)
        {
            self.last_input_path = Some(path.clone());
            return &mut self.drafts[index].edit;
        }
        // Rune can request an old field merely to retire its selection on
        // focus loss. Route it to detached input, but do not close copy mode
        // for this harmless borrow. Actual late text/composition is retained
        // and revokes the mode via change notification or the mounted poll.
        &mut self.stale_input
    }
    fn continuous_scope_current(&self, work: &ContinuousWork) -> bool {
        work.active
            && work.scope.authority.current()
            && self.copy_scope.as_ref() == Some(&work.scope)
            && self.image_scope.as_ref() == Some(&work.scope.owner)
            && work.scope.owner.editor_epoch == self.epoch
            && work.structure_epoch == self.history.epoch()
            && work.nonce == self.input_epoch
            && !self.detached_dirty()
    }
    fn open_continuous(&mut self) -> Result<(), String> {
        if self.copy_mode.is_some() || self.range_work.is_some() || self.continuous_work.is_some() {
            return Err("Close the current private note mode first.".into());
        }
        let scope = self
            .copy_scope
            .as_ref()
            .filter(|scope| {
                scope.authority.current()
                    && self.image_scope.as_ref() == Some(&scope.owner)
                    && scope.owner.editor_epoch == self.epoch
                    && scope.owner.structure_epoch == self.history.epoch()
            })
            .cloned()
            .ok_or("Exact private note edit scope unavailable.")?;
        let doc = self.candidate().map_err(|e| e.to_string())?;
        let choices = continuous::choices(&doc)?;
        let only = match choices.as_slice() {
            [choice] => Some(continuous::Run::open(&doc, choice.clone())?),
            _ => None,
        };
        let baseline = self.history.range_identity(&doc)?;
        self.editing_structure = false;
        self.selection = None;
        self.last_input_path = None;
        self.input_epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
        self.continuous_work = Some(ContinuousWork {
            scope,
            active: true,
            nonce: self.input_epoch,
            structure_epoch: self.history.epoch(),
            baseline,
            choices,
            run: only,
        });
        Ok(())
    }
    fn choose_continuous(&mut self, choice: continuous::Choice) -> Result<(), String> {
        let work = self
            .continuous_work
            .as_ref()
            .filter(|w| self.continuous_scope_current(w) && w.run.is_none())
            .ok_or("Private paragraph choice is no longer current.")?;
        let document = self.materialized().map_err(|e| e.to_string())?;
        if !work.choices.contains(&choice)
            || self.history.range_identity(&document)? != work.baseline
        {
            return Err("Private note changed; discard and open the editor again.".into());
        }
        let run = continuous::Run::open(&document, choice)?;
        self.continuous_work.as_mut().expect("checked work").run = Some(run);
        Ok(())
    }
    fn continuous_input(&mut self, nonce: u64, admitted: bool) -> &mut TextEdit {
        if admitted
            && self.continuous_work.as_ref().is_some_and(|work| {
                work.nonce == nonce && self.continuous_scope_current(work) && work.run.is_some()
            })
        {
            return &mut self
                .continuous_work
                .as_mut()
                .expect("checked work")
                .run
                .as_mut()
                .expect("checked run")
                .edit;
        }
        &mut self.stale_input
    }
    fn paste_continuous(
        &mut self,
        nonce: u64,
        admitted: bool,
        content: &rune::ClipboardContent,
    ) -> bool {
        if !admitted
            || !self.continuous_work.as_ref().is_some_and(|work| {
                work.nonce == nonce && self.continuous_scope_current(work) && work.run.is_some()
            })
        {
            // A clipboard callback may arrive after a modal or owner mount
            // change. Consume it without writing into any replacement field.
            return true;
        }
        let run = self
            .continuous_work
            .as_mut()
            .expect("checked work")
            .run
            .as_mut()
            .expect("checked run");
        let Some(html) = content.html() else {
            // Rune's single-line input normalizes pasted line breaks to
            // spaces before the encoder can see them. Refuse such a paste
            // instead of silently changing the user's literal heading text.
            if run.kind.heading_level().is_some()
                && content.text().chars().any(|c| matches!(c, '\r' | '\n'))
            {
                self.error = Some(
                    "Heading editing is single-line; undo the block change or newline.".into(),
                );
                return true;
            }
            return false; // normal bounded plain input
        };
        self.error = run.paste_html(html, content.text()).err();
        true
    }
    fn discard_continuous(&mut self) {
        if self.continuous_work.take().is_some() {
            self.input_epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
        }
    }
    fn current_continuous(&self) -> Result<&ContinuousWork, String> {
        let work = self
            .continuous_work
            .as_ref()
            .filter(|w| self.continuous_scope_current(w) && w.run.is_some())
            .ok_or(
                "Private paragraph editor is stale; discard the editor or review retained input.",
            )?;
        if self.has_composition() {
            return Err(NoteError::UncommittedInput.to_string());
        }
        Ok(work)
    }
    fn preview_continuous_candidate(&self, g: UiGuard) -> Result<serde_json::Value, String> {
        if self.ui_guard() != g {
            return Err("Private paragraph editor changed.".into());
        }
        let work = self.current_continuous()?;
        let doc = self.materialized().map_err(|e| e.to_string())?;
        self.history.preview_continuous(
            &doc,
            work.structure_epoch,
            work.baseline,
            work.run.as_ref().expect("checked run"),
        )
    }
    fn keep_continuous(&mut self) -> Result<(), String> {
        // Split borrows explicitly: the exact materialized document and
        // pending run remain intact if history admission rejects the edit.
        self.current_continuous()?;
        let doc = self.materialized().map_err(|e| e.to_string())?;
        let work = self.continuous_work.as_ref().expect("checked work");
        let change = self.history.apply_continuous(
            &doc,
            work.structure_epoch,
            work.baseline,
            work.run.as_ref().expect("checked run"),
        )?;
        self.discard_continuous();
        self.editing_structure = true;
        self.install(change);
        Ok(())
    }
    fn begin_range(&mut self, parent: Vec<usize>, start: usize) -> Result<(), String> {
        let scope = self
            .copy_scope
            .clone()
            .filter(|s| s.authority.current())
            .ok_or("Private note range scope unavailable.")?;
        let mode = self
            .copy_mode
            .as_ref()
            .filter(|m| m.authority.current())
            .ok_or("Open the exact copy view first.")?;
        let run = mode
            .projection
            .sections
            .iter()
            .find_map(|section| match section {
                plain::Section::Run(run)
                    if run.parent == parent && run.start == start && !run.paragraphs.is_empty() =>
                {
                    Some(run.clone())
                }
                _ => None,
            })
            .ok_or("Choose an adjacent canonical paragraph run.")?;
        let document = self.candidate().map_err(|e| e.to_string())?;
        let baseline = self.history.range_identity(&document)?;
        if !plain::project(&document)?
            .iter()
            .any(|s| matches!(s, plain::Section::Run(current) if current.as_ref() == run.as_ref()))
        {
            return Err("Private copy run changed; open it again.".into());
        }
        let start = RangePicker::new(&run, 0)?;
        let end = RangePicker::new(&run, usize::from(run.paragraphs.len() > 1))?;
        // Retire the selectable copy projection. Endpoints are now chosen in
        // separate read-only caret fields, not inferred from copied text.
        self.close_copy_mode();
        self.range_work = Some(RangeWork {
            scope,
            nonce: NEXT_EPOCH.fetch_add(1, Ordering::Relaxed),
            baseline,
            run,
            start,
            end,
            active: true,
            pending: None,
            replacement: None,
            rich_replacement: None,
            normalized_crlf: false,
            review: None,
        });
        Ok(())
    }
    fn range_scope_current(&self, work: &RangeWork) -> bool {
        work.active
            && work.scope.authority.current()
            && self.copy_scope.as_ref() == Some(&work.scope)
            && self.image_scope.as_ref() == Some(&work.scope.owner)
            && work.scope.owner.editor_epoch == self.epoch
            && work.scope.owner.structure_epoch == self.history.epoch()
            && !self.detached_dirty()
            && !self.has_composition()
    }
    fn range_document(&self) -> Result<RichNoteDocument, String> {
        let work = self
            .range_work
            .as_ref()
            .filter(|w| self.range_scope_current(w))
            .ok_or("Private range is no longer current; discard the retained preview.")?;
        let doc = self.image_document().map_err(|e| e.to_string())?;
        if self.history.range_identity(&doc)? != work.baseline {
            return Err(
                "Private note changed since opening the range; discard and start again.".into(),
            );
        }
        Ok(doc)
    }
    fn range_picker_input(&mut self, g: UiGuard, side: RangeSide) -> &mut TextEdit {
        let admitted = self.ui_guard() == g
            && self
                .range_work
                .as_ref()
                .is_some_and(|w| self.range_scope_current(w) && w.pending.is_none());
        if admitted {
            return &mut self
                .range_work
                .as_mut()
                .expect("exact range")
                .picker_mut(side)
                .edit;
        }
        &mut self.stale_input
    }
    fn range_choose(&mut self, side: RangeSide) -> Result<(), String> {
        self.range_document()?;
        let work = self.range_work.as_mut().expect("range checked");
        if work.pending.is_some() {
            return Err("Wait for or discard the pending clipboard read.".into());
        }
        let run = work.run.clone();
        work.picker_mut(side).choose(&run)?;
        work.review = None;
        Ok(())
    }
    fn range_paragraph(&mut self, side: RangeSide, index: usize) -> Result<(), String> {
        self.range_document()?;
        let work = self.range_work.as_mut().expect("range checked");
        if work.pending.is_some() {
            return Err("Wait for or discard the pending clipboard read.".into());
        }
        let picker = RangePicker::new(&work.run, index)?;
        *work.picker_mut(side) = picker;
        work.review = None;
        Ok(())
    }
    fn start_range_paste(&mut self, g: UiGuard) -> Result<RangeTicket, String> {
        if self.ui_guard() != g {
            return Err("Private range control changed.".into());
        }
        let doc = self.range_document()?;
        let work = self.range_work.as_ref().expect("range checked");
        if work.pending.is_some() {
            return Err("A clipboard read is already pending.".into());
        }
        let (start, end) = work.endpoints()?;
        let guard = self.history.range_guard(&doc, start, end)?;
        let work_nonce = work.nonce;
        let scope = work.scope.clone();
        self.nonce = self.nonce.wrapping_add(1);
        let ticket = RangeTicket {
            purpose: RangePendingKind::Paste,
            work_nonce,
            ui: self.ui_guard(),
            scope,
            guard,
        };
        let work = self.range_work.as_mut().expect("range checked");
        work.pending = Some(ticket.clone());
        work.review = None;
        self.error = None;
        Ok(ticket)
    }
    fn cancel_range_paste(&mut self, ticket: RangeTicket) {
        // A denied callback may reach a stale lens. Only the exact still
        // pending request can be canceled; never retain its bytes or retry.
        if ticket.purpose == RangePendingKind::Paste
            && let Some(work) = &mut self.range_work
            && work.pending.as_ref() == Some(&ticket)
            && work.nonce == ticket.work_nonce
            && work.scope == ticket.scope
        {
            work.pending = None;
            work.review = None;
            self.nonce = self.nonce.wrapping_add(1);
            self.error = Some(if work.replacement.is_some() {
                "Clipboard read canceled; previous pasted text retained. Review it or explicitly paste again.".into()
            } else {
                "Clipboard read canceled; no text inserted. Explicitly paste again if still current.".into()
            });
        }
    }
    fn finish_range_paste(&mut self, ticket: RangeTicket, bytes: Option<Vec<u8>>) {
        if ticket.purpose != RangePendingKind::Paste
            || self.ui_guard() != ticket.ui
            || self.range_work.as_ref().is_none_or(|w| {
                w.pending.as_ref() != Some(&ticket)
                    || w.nonce != ticket.work_nonce
                    || w.scope != ticket.scope
            })
        {
            return;
        }
        let result = (|| {
            let doc = self.range_document()?;
            self.history.range_current(&doc, &ticket.guard)?;
            let bytes = bytes.ok_or(
                "Clipboard has no bounded UTF-8 plain-text payload; no fallback was read.",
            )?;
            structure::decode_range_clipboard(bytes)
        })();
        let work = self.range_work.as_mut().expect("exact pending ticket");
        work.pending = None;
        match result {
            Ok((value, normalized_crlf)) => {
                work.replacement = Some(value);
                work.rich_replacement = None;
                work.normalized_crlf = normalized_crlf;
                self.error = None;
            }
            Err(error) => {
                self.error = Some(if work.replacement.is_some() {
                    format!(
                        "{error} Previous pasted text retained; review it or explicitly paste again."
                    )
                } else {
                    error
                })
            }
        }
        self.nonce = self.nonce.wrapping_add(1);
    }
    fn rich_range_offer(&self, g: UiGuard) -> Result<rune::ClipboardOffer, String> {
        if self.ui_guard() != g {
            return Err("Private range control changed.".into());
        }
        let doc = self.range_document()?;
        let work = self.range_work.as_ref().expect("range checked");
        if work.pending.is_some() {
            return Err("Wait for the pending clipboard read.".into());
        }
        let (start, end) = work.endpoints()?;
        let guard = self.history.range_guard(&doc, start, end)?;
        let bytes = self.history.copy_rich_range(&doc, &guard)?;
        let html = structure::rich_fragment_html_from_bytes(&bytes);
        let mut offer = rune::ClipboardOffer::new()
            .mime(structure::RICH_RANGE_MIME, bytes)
            .text(guard.removed());
        if let Some(html) = html {
            offer = offer.mime("text/html", html);
        }
        Ok(offer)
    }
    fn finish_rich_range_paste(&mut self, ticket: RangeTicket, bytes: Option<Vec<u8>>) {
        if ticket.purpose != RangePendingKind::Paste
            || self.ui_guard() != ticket.ui
            || self.range_work.as_ref().is_none_or(|w| {
                w.pending.as_ref() != Some(&ticket)
                    || w.nonce != ticket.work_nonce
                    || w.scope != ticket.scope
            })
        {
            return;
        }
        let result = (|| {
            let doc = self.range_document()?;
            self.history.range_current(&doc, &ticket.guard)?;
            let bytes = bytes.ok_or(
                "Clipboard has no native private rich fragment; no other format was read.",
            )?;
            structure::decode_rich_fragment(bytes)
        })();
        let work = self.range_work.as_mut().expect("exact pending ticket");
        work.pending = None;
        match result {
            Ok((blocks, text)) => {
                work.replacement = Some(text);
                work.rich_replacement = Some(blocks);
                work.normalized_crlf = false;
                self.error = None;
            }
            Err(error) => {
                self.error = Some(if work.replacement.is_some() {
                    format!(
                        "{error} Previous pasted text retained; review it or explicitly paste again."
                    )
                } else {
                    error
                });
            }
        }
        self.nonce = self.nonce.wrapping_add(1);
    }
    fn review_range(&mut self, kind: RangeKind) -> Result<(), String> {
        let doc = self.range_document()?;
        let work = self.range_work.as_ref().expect("range checked");
        if work.pending.is_some() {
            return Err("Wait for or discard the pending clipboard read.".into());
        }
        let (start, end) = work.endpoints()?;
        let replacement = work.replacement.clone();
        let rich_replacement = work.rich_replacement.clone();
        self.range_work.as_mut().expect("range checked").review = None;
        let guard = self.history.range_guard(&doc, start, end)?;
        let plan = match kind {
            RangeKind::Paste if rich_replacement.is_some() => self.history.review_rich_range(
                &doc,
                guard,
                rich_replacement.as_deref().expect("rich checked"),
            )?,
            RangeKind::Paste => self.history.review_range(
                &doc,
                guard,
                replacement.as_deref().ok_or("Paste plain text first.")?,
            )?,
            RangeKind::Delete => self.history.review_range_deletion(&doc, guard)?,
            RangeKind::Cut => self.history.review_range_cut(&doc, guard)?,
        };
        self.range_work.as_mut().expect("range checked").review = Some(plan);
        Ok(())
    }
    fn preview_range_candidate(
        &self,
        g: UiGuard,
        kind: RangeKind,
    ) -> Result<serde_json::Value, String> {
        if self.ui_guard() != g {
            return Err("Private range review changed.".into());
        }
        let doc = self.range_document()?;
        let work = self.range_work.as_ref().expect("range checked");
        let plan = work
            .review
            .as_ref()
            .filter(|plan| work.pending.is_none() && plan.kind() == kind)
            .ok_or("Review the exact range operation before confirming.")?;
        self.history.preview_range(&doc, plan)
    }
    fn confirm_range(&mut self, kind: RangeKind) -> Result<(), String> {
        if kind == RangeKind::Cut {
            return Err("Confirm Cut through the acknowledged clipboard operation.".into());
        }
        let doc = self.range_document()?;
        let work = self.range_work.as_ref().expect("range checked");
        let plan = work
            .review
            .as_ref()
            .filter(|plan| work.pending.is_none() && plan.kind() == kind)
            .ok_or("Review the exact range operation before confirming.")?;
        let change = self.history.apply_range(&doc, plan)?;
        self.discard_range();
        self.editing_structure = true;
        self.install(change);
        Ok(())
    }
    fn start_range_cut(
        &mut self,
        g: UiGuard,
    ) -> Result<(RangeTicket, rune::ClipboardOffer), String> {
        self.preview_range_candidate(g, RangeKind::Cut)?;
        let doc = self.range_document()?;
        let work = self.range_work.as_ref().expect("range checked");
        let plan = work.review.as_ref().expect("cut review checked");
        let (start, end) = work.endpoints()?;
        let guard = self.history.range_guard(&doc, start, end)?;
        if &guard != plan.guard() {
            return Err("Private cut selection changed; review again.".into());
        }
        let fragment = plan
            .cut_fragment()
            .ok_or("Exact cut fragment unavailable.")?;
        let fragment = fragment.to_vec();
        let mut offer = rune::ClipboardOffer::new()
            .mime(structure::RICH_RANGE_MIME, fragment.clone())
            .text(plan.removed());
        if let Some(html) = structure::rich_fragment_html_from_bytes(&fragment) {
            offer = offer.mime("text/html", html);
        }
        let work_nonce = work.nonce;
        let scope = work.scope.clone();
        self.nonce = self.nonce.wrapping_add(1);
        let ticket = RangeTicket {
            purpose: RangePendingKind::Cut,
            work_nonce,
            ui: self.ui_guard(),
            scope,
            guard,
        };
        self.range_work.as_mut().expect("range checked").pending = Some(ticket.clone());
        self.error = None;
        Ok((ticket, offer))
    }
    fn range_cut_ticket_current(&self, ticket: &RangeTicket) -> bool {
        ticket.purpose == RangePendingKind::Cut
            && self.ui_guard() == ticket.ui
            && self.range_work.as_ref().is_some_and(|work| {
                work.pending.as_ref() == Some(ticket)
                    && work.nonce == ticket.work_nonce
                    && work.scope == ticket.scope
            })
    }
    fn preview_pending_range_cut(&self, ticket: &RangeTicket) -> Result<serde_json::Value, String> {
        if !self.range_cut_ticket_current(ticket) {
            return Err("Private cut acknowledgement no longer belongs to this range.".into());
        }
        let doc = self.range_document()?;
        let work = self.range_work.as_ref().expect("cut ticket checked");
        let (start, end) = work.endpoints()?;
        let guard = self.history.range_guard(&doc, start, end)?;
        let plan = work
            .review
            .as_ref()
            .filter(|plan| {
                plan.kind() == RangeKind::Cut
                    && plan.guard() == &ticket.guard
                    && guard == ticket.guard
                    && plan.cut_fragment().is_some()
            })
            .ok_or("Private cut review changed; note was not deleted.")?;
        self.history.preview_range(&doc, plan)
    }
    fn cancel_range_cut(&mut self, ticket: RangeTicket, error: String) {
        if ticket.purpose == RangePendingKind::Cut
            && let Some(work) = &mut self.range_work
            && work.pending.as_ref() == Some(&ticket)
            && work.nonce == ticket.work_nonce
            && work.scope == ticket.scope
        {
            work.pending = None;
            work.review = None;
            self.nonce = self.nonce.wrapping_add(1);
            self.error = Some(format!(
                "{error} No text was deleted. Review the range again explicitly."
            ));
        }
    }
    fn finish_range_cut(&mut self, ticket: RangeTicket, acknowledged: Result<(), String>) {
        // No deletion path exists before successful clipboard ACK. A late
        // or mismatched ACK cannot consume a newer review or edit.
        if !self.range_cut_ticket_current(&ticket) {
            self.cancel_range_cut(ticket, "Private cut acknowledgement is stale.".into());
            return;
        }
        let result = acknowledged.and_then(|()| {
            self.preview_pending_range_cut(&ticket)?;
            let doc = self.range_document()?;
            let plan = self
                .range_work
                .as_ref()
                .and_then(|work| work.review.as_ref())
                .ok_or("Private cut review unavailable.")?;
            self.history.apply_acknowledged_cut(&doc, plan)
        });
        match result {
            Ok(change) => {
                self.discard_range();
                self.editing_structure = true;
                self.install(change);
                self.error = None;
                self.nonce = self.nonce.wrapping_add(1);
            }
            Err(error) => self.cancel_range_cut(ticket, error),
        }
    }
    fn ui_guard(&self) -> UiGuard {
        UiGuard {
            epoch: self.epoch,
            nonce: self.nonce,
        }
    }
    pub(crate) fn append_mention(
        &mut self,
        target: &crate::record_lifecycle_view::RecordTarget,
        label: &str,
    ) -> Result<(), String> {
        let doc = self.candidate().map_err(|e| e.to_string())?;
        let block = crate::note_mentions::block(target, label)?;
        let change = self.history.append_mention(&doc, block)?;
        self.install(change);
        Ok(())
    }
    fn install(&mut self, change: structure::Change) {
        debug_assert_eq!(change.epoch, self.history.epoch());
        if change.changed {
            debug_assert!(
                change.focus.root
                    < change
                        .document
                        .as_value()
                        .as_array()
                        .expect("note array")
                        .len()
            );
            let (drafts, indices) = Self::mount(&change.document);
            self.working_changed = change.document != *self.document;
            self.working = Arc::new(change.document);
            self.drafts = drafts;
            self.indices = indices;
            self.epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
            self.input_epoch = self.epoch;
            self.bind_copy(None);
            self.image_scope = None;
            self.image_cache = None;
            // Path indices changed, so no old selection/caret callback can
            // address the rebuilt document. A fresh selection is explicit.
            self.selection = None;
            self.last_input_path = None;
        }
    }
    fn event(&mut self, g: UiGuard, event: Event) {
        if self.ui_guard() != g {
            return;
        }
        self.nonce = self.nonce.wrapping_add(1);
        let result = self.apply_event(event);
        self.error = result.err();
    }
    fn width_input(&mut self, g: UiGuard, path: &NotePath, admitted: bool) -> &mut TextEdit {
        if admitted
            && self.ui_guard() == g
            && self.editing_structure
            && self.image_work.is_none()
            && self.copy_mode.is_none()
            && self.range_work.is_none()
            && self.continuous_work.is_none()
            && let Some(Selection::Block {
                guard,
                width: Some(width),
                ..
            }) = &mut self.selection
            && guard.path() == path
        {
            return width;
        }
        &mut self.stale_input
    }
    fn width_action(&self) -> Result<(Guard, Action), String> {
        if !self.editing_structure
            || self.image_work.is_some()
            || self.copy_mode.is_some()
            || self.range_work.is_some()
            || self.continuous_work.is_some()
        {
            return Err("Close the other private editor operation before applying width.".into());
        }
        let Some(Selection::Block {
            guard,
            info,
            width: Some(width),
            ..
        }) = &self.selection
        else {
            return Err("Select an exact private width block first.".into());
        };
        let control = info
            .width
            .as_ref()
            .ok_or("Private width controls unavailable.")?;
        Ok((guard.clone(), control.parse(&width.text)?))
    }
    fn discard_width(&mut self) {
        if let Some(Selection::Block {
            width: Some(width), ..
        }) = &mut self.selection
        {
            **width = TextEdit::new("").with_input_budget(rune::InputBudget::chars(16));
        }
    }
    fn preview_width_candidate(&self, g: UiGuard) -> Result<serde_json::Value, String> {
        if self.ui_guard() != g {
            return Err("Private width selection changed.".into());
        }
        let doc = self.image_document().map_err(|e| e.to_string())?;
        let (guard, action) = self.width_action()?;
        self.history.preview_width_edit(&doc, &guard, action)
    }
    fn keep_width(&mut self) -> Result<(), String> {
        let doc = self.image_document().map_err(|e| e.to_string())?;
        let (guard, action) = self.width_action()?;
        let change = self.history.apply(&doc, &guard, action)?;
        self.discard_width();
        self.install(change);
        Ok(())
    }
    /// Compute the exact prepared image candidate without modifying this note
    /// or its history; a compound owner may impose an aggregate preflight.
    fn preview_image_candidate(&self, guard: UiGuard) -> Result<serde_json::Value, String> {
        if self.ui_guard() != guard {
            return Err("Private note selection changed.".into());
        }
        let doc = self.image_document().map_err(|e| e.to_string())?;
        let scope = self
            .image_scope
            .as_ref()
            .ok_or("Private note editor unavailable.")?;
        let work = self
            .image_work
            .as_ref()
            .ok_or("Select an image operation.")?;
        if !work.prepared_current() {
            return Err("Prepare the selected private image source first.".into());
        }
        work.draft.candidate(scope, &doc)
    }
    fn preview_image_removal(&self, guard: UiGuard) -> Result<serde_json::Value, String> {
        if self.ui_guard() != guard || self.image_scope.is_none() {
            return Err("Private note selection changed.".into());
        }
        let doc = self.candidate().map_err(|e| e.to_string())?;
        let Some(Selection::Block {
            guard,
            armed: true,
            info,
            ..
        }) = &self.selection
        else {
            return Err("Confirm removal explicitly.".into());
        };
        if info.removal != Removal::ConfirmImage {
            return Err("Select a recognized image block.".into());
        }
        self.history.preview_image_removal(&doc, guard)
    }
    fn reject_image_candidate(&mut self, guard: UiGuard, error: String) {
        if self.ui_guard() == guard {
            self.error = Some(error);
        }
    }
    fn apply_event(&mut self, event: Event) -> Result<(), String> {
        match event {
            Event::ApplyWidth => return self.keep_width(),
            Event::DiscardWidth => {
                self.discard_width();
                return Ok(());
            }
            Event::DiscardDetached if self.width_pending() => {
                self.discard_detached();
                return Ok(());
            }
            _ if self.width_pending() => {
                return Err("Apply or discard the pending private width input first.".into());
            }
            Event::OpenContinuous => return self.open_continuous(),
            Event::ChooseContinuous(choice) => return self.choose_continuous(choice),
            Event::KeepContinuous => return self.keep_continuous(),
            Event::DiscardContinuous => {
                self.discard_continuous();
                return Ok(());
            }
            Event::ContinuousMark(mark) => {
                self.current_continuous()?;
                self.continuous_work
                    .as_mut()
                    .expect("checked work")
                    .run
                    .as_mut()
                    .expect("checked run")
                    .edit
                    .toggle_mark(mark);
                return Ok(());
            }
            Event::ContinuousBlockStyle(block) => {
                self.current_continuous()?;
                return self
                    .continuous_work
                    .as_mut()
                    .expect("checked work")
                    .run
                    .as_mut()
                    .expect("checked run")
                    .set_body_block(block);
            }
            Event::DiscardDetached if self.continuous_work.is_some() => {
                self.discard_detached();
                return Ok(());
            }
            _ if self.continuous_work.is_some() => {
                return Err("Keep or discard the continuous note edit first.".into());
            }
            Event::BeginRange { parent, start } => return self.begin_range(parent, start),
            Event::RangeParagraph { side, index } => return self.range_paragraph(side, index),
            Event::SetRangeCaret(side) => return self.range_choose(side),
            Event::ReviewRange(kind) => return self.review_range(kind),
            Event::ConfirmRange(kind) => return self.confirm_range(kind),
            Event::DiscardRange => {
                self.discard_range();
                return Ok(());
            }
            Event::OpenCopy => {
                let scope = self
                    .copy_scope
                    .as_ref()
                    .filter(|scope| {
                        scope.authority.current()
                            && self.image_scope.as_ref() == Some(&scope.owner)
                            && scope.owner.editor_epoch == self.epoch
                            && scope.owner.structure_epoch == self.history.epoch()
                    })
                    .ok_or("Exact private note copy scope unavailable.")?;
                if self.copy_mode.is_some() {
                    return Err("Close the current private copy view first.".into());
                }
                let authority = scope.authority.clone();
                let document = self.candidate().map_err(|e| e.to_string())?;
                let projection = plain::Projection::new(&document)?;
                self.editing_structure = false;
                self.selection = None;
                self.last_input_path = None;
                self.input_epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
                self.copy_mode = Some(CopyMode {
                    nonce: self.input_epoch,
                    authority,
                    projection,
                });
                return Ok(());
            }
            Event::CloseCopy => {
                self.close_copy_mode();
                return Ok(());
            }
            _ if self.copy_mode.is_some() || self.range_work.is_some() => {
                return Err("Close the copy view or confirm/discard the pending range before editing this note.".into());
            }
            Event::DiscardImage => {
                self.image_work = None;
                return Ok(());
            }
            Event::BrowseImage | Event::PrepareImage | Event::PasteImage => {
                self.image_pick_snapshot()?;
                let work = self
                    .image_work
                    .as_mut()
                    .ok_or("Select an image operation.")?;
                if work.draft.preparing() || work.request.is_some() {
                    return Err("Image preparation already pending; discard to cancel.".into());
                }
                work.request = Some(match event {
                    Event::BrowseImage => ImageRequest::Browse,
                    Event::PrepareImage => ImageRequest::Prepare,
                    Event::PasteImage => ImageRequest::Paste,
                    _ => unreachable!(),
                });
                return Ok(());
            }
            Event::ApplyImage => {
                let doc = self.image_document().map_err(|e| e.to_string())?;
                let scope = self
                    .image_scope
                    .as_ref()
                    .ok_or("Private note editor unavailable.")?;
                let work = self
                    .image_work
                    .as_ref()
                    .ok_or("Select an image operation.")?;
                if !work.prepared_current() {
                    return Err("Prepare the selected private image source first.".into());
                }
                let change = self.history.apply_image(&doc, scope, &work.draft)?;
                self.image_work = None;
                self.image_history_retained |= change.changed;
                self.install(change);
                return Ok(());
            }
            Event::Toggle => {
                if self.image_work.is_some() {
                    return Err("Insert, replace or discard the pending image first.".into());
                }
                if self.has_composition() {
                    return Err(NoteError::UncommittedInput.to_string());
                }
                self.editing_structure = !self.editing_structure;
                self.selection = None;
                return Ok(());
            }
            Event::DiscardDetached => {
                self.discard_detached();
                return Ok(());
            }
            _ => {}
        }
        if !self.editing_structure {
            return Err("Open structure controls first.".into());
        }
        let doc = self.candidate().map_err(|e| e.to_string())?;
        match event {
            Event::BeginImage(edit) => {
                let Some(Selection::Block { guard, .. }) = &self.selection else {
                    return Err("Select a sibling block.".into());
                };
                self.history.selection_info(&doc, guard)?;
                let scope = self
                    .image_scope
                    .clone()
                    .ok_or("Private note editor unavailable.")?;
                let selection = media::Selection::new(scope, &doc, guard.path().clone(), edit)?;
                self.image_work = Some(ImageWork {
                    draft: media::Draft::new(selection),
                    path: TextEdit::new("").with_input_budget(rune::InputBudget::chars(8192)),
                    prepared_source: None,
                    request: None,
                });
            }
            Event::SelectBlock(path) => {
                let guard = self.history.guard(&doc, path)?;
                let info = self.history.selection_info(&doc, &guard)?;
                let width = info.width.as_ref().map(|_| {
                    Box::new(TextEdit::new("").with_input_budget(rune::InputBudget::chars(16)))
                });
                self.selection = Some(Selection::Block {
                    guard,
                    info,
                    armed: false,
                    width,
                });
            }
            Event::SelectLeaf(path) => {
                let index = *self
                    .indices
                    .get(&path)
                    .ok_or("Text field no longer available.")?;
                let edit = &self.drafts[index].edit;
                // Selection is the exact byte range of the explicitly selected
                // current field. Buttons can take focus, but never infer a range
                // from another field or a previous structural epoch.
                let (a, b) = (edit.anchor.min(edit.focus), edit.anchor.max(edit.focus));
                let selected = (self.last_input_path.as_ref() == Some(&path)
                    && a < b
                    && b <= edit.text.len()
                    && edit.text.is_char_boundary(a)
                    && edit.text.is_char_boundary(b))
                .then_some((a, b));
                let excerpt = selected.map(|(a, b)| {
                    let value = &edit.text[a..b];
                    let mut snippet: String = value.chars().take(120).collect();
                    if snippet.len() < value.len() {
                        snippet.push('…');
                    }
                    snippet
                });
                let guard = self.history.mark_guard(&doc, path)?;
                self.selection = Some(Selection::Leaf {
                    guard,
                    selected,
                    excerpt,
                });
            }

            Event::ArmRemove => {
                let Some(Selection::Block {
                    guard, info, armed, ..
                }) = &mut self.selection
                else {
                    return Err("Select a sibling block.".into());
                };
                match info.removal {
                    Removal::ConfirmImage if self.image_scope.is_some() => {
                        self.history.image_removal_allowed(&doc, guard)?
                    }
                    Removal::ConfirmAccepted
                        if self.history.removal_needs_confirmation(&doc, guard)? => {}
                    _ => return Err("This block cannot be confirmed for removal.".into()),
                }
                *armed = true;
            }
            Event::CancelRemove => {
                let Some(Selection::Block { armed, .. }) = &mut self.selection else {
                    return Err("Select a block first.".into());
                };
                *armed = false;
            }
            Event::Apply(action) => {
                let Some(Selection::Block { guard, armed, .. }) = &self.selection else {
                    return Err("Select a sibling block.".into());
                };
                if matches!(
                    action,
                    Action::Remove {
                        confirmed_existing: true
                    } | Action::RemoveImage { .. }
                ) && !*armed
                {
                    return Err("Confirm removal explicitly.".into());
                }
                if matches!(action, Action::RemoveImage { .. }) && self.image_scope.is_none() {
                    return Err("Private note owner unavailable.".into());
                }
                let change = self.history.apply(&doc, guard, action)?;
                if matches!(action, Action::RemoveImage { .. }) {
                    self.image_history_retained |= change.changed;
                }
                self.install(change);
            }
            Event::Format {
                mark,
                enabled,
                selection,
            } => {
                let Some(Selection::Leaf {
                    guard, selected, ..
                }) = &self.selection
                else {
                    return Err("Select a text field.".into());
                };
                let range = if selection {
                    let (start, end) = selected.ok_or("Select text in this field first.")?;
                    MarkRange::Selection { start, end }
                } else {
                    MarkRange::EntireLeaf
                };
                let change = self.history.format(&doc, guard, mark, enabled, range)?;
                self.install(change);
            }
            Event::Undo => {
                let change = self.history.undo(&doc)?;
                self.install(change);
            }
            Event::Redo => {
                let change = self.history.redo(&doc)?;
                self.install(change);
            }
            Event::Toggle
            | Event::OpenContinuous
            | Event::ChooseContinuous(_)
            | Event::KeepContinuous
            | Event::DiscardContinuous
            | Event::ContinuousMark(_)
            | Event::ContinuousBlockStyle(_)
            | Event::ApplyWidth
            | Event::DiscardWidth
            | Event::OpenCopy
            | Event::CloseCopy
            | Event::BeginRange { .. }
            | Event::RangeParagraph { .. }
            | Event::SetRangeCaret(_)
            | Event::ReviewRange(_)
            | Event::ConfirmRange(_)
            | Event::DiscardRange
            | Event::DiscardDetached
            | Event::BrowseImage
            | Event::PrepareImage
            | Event::PasteImage
            | Event::ApplyImage
            | Event::DiscardImage => unreachable!(),
        }
        Ok(())
    }
}

pub(crate) fn leaf_key(prefix: &str, path: &NotePath) -> String {
    let mut key = format!("{prefix}-leaf-{}", path.root);
    for step in &path.steps {
        match step {
            PathStep::Child(index) => key.push_str(&format!("-c{index}")),
            PathStep::Caption(index) => key.push_str(&format!("-p{index}")),
        }
    }
    key
}

fn tint(code: &str) -> rune::Color {
    hex(code).expect("static note color")
}

fn muted(message: impl Into<String>) -> El {
    text(message)
        .font(TextStyle::new(12.0, 400.0))
        .color(tint("#a3b2b9"))
        .wrap()
}

fn placeholder(message: impl Into<String>) -> El {
    col()
        .w_full()
        .min_w(0.0)
        .padding(8.0)
        .radius(5.0)
        .fill(tint("#292f34"))
        .border(1.0, tint("#596166"))
        .child(muted(message))
}

#[derive(Clone, Copy)]
struct Style {
    size: f32,
    bold: bool,
    italic: bool,
    link: bool,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            size: 14.0,
            bold: false,
            italic: false,
            link: false,
        }
    }
}

pub(crate) struct OwnerActions<S> {
    pub apply: fn(&mut S),
    pub discard: fn(&mut S),
    pub note_admission: fn(&S) -> bool,
}
type MentionOpen<S> = Rc<dyn Fn(&mut S, crate::record_lifecycle_view::RecordTarget)>;
pub(crate) struct MentionNavigation<S> {
    pub targets:
        std::collections::HashMap<crate::record_lifecycle_view::RecordTarget, (String, bool)>,
    pub open: MentionOpen<S>,
}
type Lens<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut RichNotesEditor>;
type Admission<S> = Rc<dyn Fn(&S) -> bool>;
type ImagePreflight<S> = Rc<dyn Fn(&mut S, &serde_json::Value) -> Result<(), String>>;

/// GM-only per-field rich note editor with explicit local structural controls.
/// Structural actions are never host actions; the owner Apply boundary
/// submits exactly one materialized raw document along with the dossier.
pub(crate) fn rich_notes_view<S: 'static>(
    editor: &RichNotesEditor,
    prefix: &str,
    lens: impl for<'a> Fn(&'a mut S) -> &'a mut RichNotesEditor + 'static,
    admission: impl Fn(&S) -> bool + 'static,
) -> El {
    rich_notes_view_inner(editor, prefix, lens, admission, None)
}
/// Additional aggregate owner preflight for a prepared local image, before
/// its single structural history entry is installed.
pub(crate) fn rich_notes_view_guarded_image<S: 'static>(
    editor: &RichNotesEditor,
    prefix: &str,
    lens: impl for<'a> Fn(&'a mut S) -> &'a mut RichNotesEditor + 'static,
    admission: impl Fn(&S) -> bool + 'static,
    image_preflight: impl Fn(&mut S, &serde_json::Value) -> Result<(), String> + 'static,
) -> El {
    rich_notes_view_inner(
        editor,
        prefix,
        lens,
        admission,
        Some(Rc::new(image_preflight)),
    )
}
fn copy_parent_label(parent: &[usize]) -> String {
    parent
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| format!("Block {} / Column {}", pair[0] + 1, pair[1] + 1))
        .collect::<Vec<_>>()
        .join(" / ")
}

fn copy_parent_key(parent: &[usize]) -> String {
    if parent.is_empty() {
        "root".into()
    } else {
        parent
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join("-")
    }
}

fn rich_notes_view_inner<S: 'static>(
    editor: &RichNotesEditor,
    prefix: &str,
    lens: impl for<'a> Fn(&'a mut S) -> &'a mut RichNotesEditor + 'static,
    admission: impl Fn(&S) -> bool + 'static,
    image_preflight: Option<ImagePreflight<S>>,
) -> El {
    let mut renderer = Renderer {
        editor,
        prefix,
        lens: Some(Rc::new(lens)),
        admission: Some(Rc::new(admission)),
        image_preflight,
        mention_navigation: None,
        composing: editor.has_composition(),
        remaining: MAX_NODES,
        read_bytes: 0,
        render_private_images: true,
    };
    if let Some(work) = &editor.continuous_work {
        return renderer.continuous_view(work);
    }
    if let Some(work) = &editor.range_work {
        return renderer.range_view(work);
    }
    if let Some(mode) = &editor.copy_mode {
        let mut body = col().w_full().min_w(0.).gap(8.)
            .key(format!("{prefix}-copy-mode-{}", mode.nonce))
            .child(muted("Private plain-text copy · select across adjacent recognized paragraphs by drag or Shift+arrow, then Ctrl/Cmd+C. Formatting is not copied; unsupported blocks separate ranges. This view cannot edit or paste."))
            .child(renderer.button("copy-close", "Close copy view", true, Event::CloseCopy));
        if let Some(error) = &editor.error {
            body = body.child(muted(error.clone()).key(format!("{prefix}-structure-error")));
        }
        for section in &mode.projection.sections {
            match section {
                plain::Section::Barrier {
                    parent,
                    start,
                    count,
                } => {
                    let context = copy_parent_label(parent);
                    body = body.child(
                        placeholder(format!(
                            "{}{}{} unavailable in copy view · retained unchanged",
                            if context.is_empty() {
                                String::new()
                            } else {
                                format!("{context} · ")
                            },
                            if *count == 1 {
                                "Block ".to_string()
                            } else {
                                "Blocks ".to_string()
                            },
                            if *count == 1 {
                                format!("{}", start + 1)
                            } else {
                                format!("{}–{}", start + 1, start + count)
                            }
                        ))
                        .key(if parent.is_empty() {
                            format!("{prefix}-copy-barrier-{start}-{}", mode.nonce)
                        } else {
                            format!(
                                "{prefix}-copy-barrier-{}-{start}-{}",
                                copy_parent_key(parent),
                                mode.nonce
                            )
                        }),
                    );
                }
                plain::Section::Run(run) => {
                    let keys: Vec<_> = (0..run.paragraphs.len())
                        .map(|i| {
                            if run.parent.is_empty() {
                                format!("{prefix}-copy-para-{}-{}", run.start + i, mode.nonce)
                            } else {
                                format!(
                                    "{prefix}-copy-para-{}-{}-{}",
                                    copy_parent_key(&run.parent),
                                    run.start + i,
                                    mode.nonce
                                )
                            }
                        })
                        .collect();
                    let parent_label = copy_parent_label(&run.parent);
                    let parent_key = copy_parent_key(&run.parent);
                    let mut group = col()
                        .w_full()
                        .min_w(0.)
                        .gap(5.)
                        .padding(8.)
                        .fill(tint("#27343b"))
                        .radius(4.)
                        .key(if run.parent.is_empty() {
                            format!("{prefix}-copy-run-{}-{}", run.start, mode.nonce)
                        } else {
                            format!(
                                "{prefix}-copy-run-{}-{}-{}",
                                parent_key, run.start, mode.nonce
                            )
                        })
                        .label(format!(
                            "Private copy range, {}paragraphs {} to {}",
                            if parent_label.is_empty() {
                                String::new()
                            } else {
                                format!("{parent_label} / ")
                            },
                            run.start + 1,
                            run.start + run.paragraphs.len()
                        ))
                        .selection_group(true)
                        .caret_browsing(true);
                    for (paragraph, key) in run.paragraphs.iter().zip(&keys) {
                        group = group.child(
                            text(paragraph)
                                .key(key.clone())
                                .w_full()
                                .min_w(0.)
                                .wrap()
                                .font(TextStyle::new(14., 400.))
                                .color(tint("#eee7da"))
                                .selectable(true),
                        );
                    }
                    let run_start = run.start;
                    let run_parent = run.parent.clone();
                    let paragraph_count = run.paragraphs.len();
                    let run = run.clone();
                    let live = mode.projection.lease();
                    let authority = mode.authority.clone();
                    // Always answer, even to an invalid/stale selection, so
                    // Rune cannot fall back to synthetic HTML or other data.
                    group = group
                        .selection_copy(move |selection| {
                            Some(if authority.current() {
                                run.copy(&live, &keys, selection)
                            } else {
                                String::new()
                            })
                        })
                        .selection_copy_html(|_| None);
                    body = body.child(group);
                    if paragraph_count >= 1 {
                        body = body.child(renderer.button(
                            &if run_parent.is_empty() {
                                format!("range-open-{run_start}")
                            } else {
                                format!("range-open-{}-{run_start}", parent_key)
                            },
                            "Edit or copy exact rich text range…",
                            true,
                            Event::BeginRange {
                                parent: run_parent,
                                start: run_start,
                            },
                        ));
                    }
                }
            }
        }
        return body;
    }
    let mut body=col().w_full().min_w(0.).gap(8.).key(format!("{prefix}-edit-root"))
        .child(muted("Private notes · edit text fields or open explicit structure and formatting controls. Apply the owner draft to commit.").key(format!("{prefix}-intro")))
        .child(row().gap(4.)
            .child(renderer.button("structure-toggle",if editor.editing_structure {"Close structure controls"} else {"Structure & format"},true,Event::Toggle))
            .child(renderer.button("copy-open", "Copy text range", editor.copy_scope.is_some() && editor.image_work.is_none() && !editor.detached_dirty(), Event::OpenCopy)));
    if editor.copy_scope.is_some() {
        body = body.child(renderer.button(
            "continuous-open",
            "Continuous paragraph, quote or heading editor…",
            editor.image_work.is_none() && !editor.detached_dirty(),
            Event::OpenContinuous,
        ));
    }
    if let Some(error) = &editor.error {
        body = body.child(muted(error.clone()).key(format!("{prefix}-structure-error")));
    }
    if editor.detached_dirty() {
        body = body
            .child(detached_view(editor, prefix).key(format!("{prefix}-detached")))
            .child(renderer.button(
                "detach-discard",
                "Discard detached note input",
                true,
                Event::DiscardDetached,
            ));
    }
    if let Some(work) = &editor.image_work {
        let mut panel = col().w_full().gap(4.).child(muted("Private note image · choose a local still image and Prepare, or Paste image for clipboard PNG. Then insert or replace in this note only."));
        let guard = editor.ui_guard();
        let lens = Rc::clone(renderer.lens.as_ref().expect("mounted editor lens"));
        let admission = Rc::clone(
            renderer
                .admission
                .as_ref()
                .expect("mounted editor admission"),
        );
        let scope = work.draft.selection().scope().clone();
        panel = panel.child(
            text_input(&work.path, TextStyle::new(13., 400.))
                .w_full()
                .min_h(32.)
                .padding(5.)
                .border(1., tint("#52686e"))
                .label("Private note image filename")
                .key(format!("{prefix}-image-path"))
                .max_len(8192)
                .on_edit(move |s: &mut S| {
                    let admitted = admission(s);
                    lens(s).image_path_input(guard, &scope, admitted)
                }),
        );
        panel = panel.child(
            row()
                .gap(4.)
                .child(renderer.button(
                    "image-browse",
                    "Browse…",
                    !work.draft.preparing(),
                    Event::BrowseImage,
                ))
                .child(renderer.button(
                    "image-prepare",
                    "Prepare private image",
                    !work.draft.preparing() && !work.path.text.trim().is_empty(),
                    Event::PrepareImage,
                ))
                .child(renderer.button(
                    "image-paste",
                    "Paste image",
                    !work.draft.preparing(),
                    Event::PasteImage,
                ))
                .child(renderer.button(
                    "image-discard",
                    "Discard image draft",
                    true,
                    Event::DiscardImage,
                )),
        );
        if work.draft.preparing() {
            panel = panel.child(muted("Preparing private image…"));
        }
        if let Some((w, h)) = work.draft.dimensions().filter(|_| work.prepared_current()) {
            panel = panel
                .child(muted(format!(
                    "Prepared {w} × {h} · not inserted or saved."
                )))
                .child(renderer.button(
                    "image-apply",
                    if work.draft.selection().edit() == media::Edit::ReplaceImage {
                        "Replace image in note"
                    } else {
                        "Insert image in note"
                    },
                    true,
                    Event::ApplyImage,
                ));
        }
        body = body.child(panel.key(format!("{prefix}-image-panel")));
    }
    if editor.editing_structure {
        body=body.child(row().gap(5.).key(format!("{prefix}-history")).child(renderer.button("structure-undo","Undo structure",editor.history.can_undo(),Event::Undo)).child(renderer.button("structure-redo","Redo structure",editor.history.can_redo(),Event::Redo)))
            .child(muted("Select a block or text field. Text remains separate fields; structural undo/redo requires the exact local document. Undo intervening text changes first.").key(format!("{prefix}-structure-help")));
    }
    body.child(
        renderer
            .stack(&editor.working.nodes(), Style::default())
            .key(format!("{prefix}-mount-{}", editor.epoch)),
    )
}

fn detached_view(editor: &RichNotesEditor, prefix: &str) -> El {
    let (text_value, composition) = editor.retained_detached();
    let mut panel=col().w_full().gap(4.).child(muted("Detached late private note input · copy or explicitly discard; never merged automatically."));
    if !text_value.is_empty() {
        panel = panel.child(
            text(text_value)
                .key(format!("{prefix}-detached-text"))
                .selectable(true)
                .wrap(),
        );
    }
    if let Some(composition) = composition {
        panel = panel.child(muted("Uncommitted composition")).child(
            text(composition)
                .key(format!("{prefix}-detached-composition"))
                .selectable(true)
                .wrap(),
        );
    }
    panel
}
/// Read-only GM note projection, with opaque/image placeholders.
pub(crate) fn rich_notes_read_with_navigation<S: 'static>(
    editor: &RichNotesEditor,
    prefix: &str,
    navigation: Option<MentionNavigation<S>>,
) -> El {
    let mut renderer = Renderer::<S> {
        editor,
        prefix,
        lens: None,
        admission: None,
        image_preflight: None,
        mention_navigation: navigation,
        composing: false,
        remaining: MAX_NODES,
        read_bytes: 512 * 1024,
        render_private_images: true,
    };
    renderer
        .stack(&editor.working.nodes(), Style::default())
        .key(format!("{prefix}-read-root"))
}
/// Immutable accepted document projection: no editor mount, callbacks, or cache.
pub(crate) fn accepted_document_view(doc: &Arc<RichNoteDocument>, prefix: &str) -> El {
    let accepted = RichNotesEditor::accepted_only(Arc::clone(doc));
    read_document_view(&accepted, doc, prefix, false)
}
fn read_document_view(
    editor: &RichNotesEditor,
    document: &RichNoteDocument,
    prefix: &str,
    render_private_images: bool,
) -> El {
    let mut renderer = Renderer::<()> {
        editor,
        prefix,
        lens: None,
        admission: None,
        image_preflight: None,
        mention_navigation: None,
        composing: false,
        remaining: MAX_NODES,
        read_bytes: 512 * 1024,
        render_private_images,
    };
    renderer.stack(&document.nodes(), Style::default())
}
/// Recovery shows the retained materialized local draft and detached input
/// without mounting a hidden editor or making a host request.
pub(crate) fn retained_note_view(editor: &RichNotesEditor, prefix: &str) -> El {
    let mut panel = col().w_full().gap(5.);
    if let Ok(doc) = editor.materialized() {
        panel = panel.child(read_document_view(editor, &doc, prefix, false));
    }
    for (i, draft) in editor.drafts.iter().enumerate() {
        if let Some((composition, _)) = draft.edit.preedit() {
            panel = panel
                .child(muted("Uncommitted private note composition"))
                .child(
                    text(composition)
                        .key(format!("{prefix}-preedit-{i}"))
                        .selectable(true)
                        .wrap(),
                );
        }
    }
    if editor.width_pending()
        && let Some(Selection::Block {
            width: Some(width), ..
        }) = &editor.selection
    {
        panel = panel
            .child(muted(
                "Unapplied private width input · retained for review, not applied.",
            ))
            .child(text(&width.text).selectable(true).wrap());
        if let Some((preedit, _)) = width.preedit() {
            panel = panel.child(text(preedit).selectable(true).wrap());
        }
    }
    if let Some(work) = &editor.image_work {
        panel = panel.child(muted("Unapplied private note image filename · copy if needed, never inserted automatically."))
            .child(text(&work.path.text).selectable(true).wrap());
        if let Some((preedit, _)) = work.path.preedit() {
            panel = panel.child(text(preedit).selectable(true).wrap());
        }
    }
    if let Some(work) = &editor.range_work {
        panel = panel.child(muted(
            "Unapplied private range replacement · retained for explicit review or discard.",
        ));
        if let Some(value) = &work.replacement {
            panel = panel.child(text(value).selectable(true).wrap());
        }
    }
    if editor.detached_dirty() {
        panel = panel.child(detached_view(editor, prefix));
    }
    panel
}
struct Renderer<'a, S> {
    editor: &'a RichNotesEditor,
    prefix: &'a str,
    lens: Option<Lens<S>>,
    admission: Option<Admission<S>>,
    image_preflight: Option<ImagePreflight<S>>,
    mention_navigation: Option<MentionNavigation<S>>,
    composing: bool,
    remaining: usize,
    read_bytes: usize,
    render_private_images: bool,
}
impl<S: 'static> Renderer<'_, S> {
    fn button(&self, key: &str, label: &str, enabled: bool, event: Event) -> El {
        let guard = self.editor.ui_guard();
        let lens = self.lens.as_ref().map(Rc::clone);
        let admission = self.admission.as_ref().map(Rc::clone);
        let preflight = self.image_preflight.as_ref().map(Rc::clone);
        Button::new(label)
            .variant(ButtonVariant::Ghost)
            .disabled(
                !enabled
                    || lens.is_none()
                    || self.composing
                        && !matches!(
                            event,
                            Event::DiscardDetached
                                | Event::DiscardImage
                                | Event::DiscardRange
                                | Event::DiscardContinuous
                                | Event::DiscardWidth
                        )
                    || (self.editor.image_work.is_some()
                        && !matches!(
                            event,
                            Event::DiscardDetached
                                | Event::BrowseImage
                                | Event::PrepareImage
                                | Event::PasteImage
                                | Event::ApplyImage
                                | Event::DiscardImage
                        ))
                    || (self.editor.width_pending()
                        && !matches!(
                            event,
                            Event::ApplyWidth | Event::DiscardWidth | Event::DiscardDetached
                        )),
            )
            .on_press(move |s: &mut S| {
                if let (Some(gate), Some(lens)) = (&admission, &lens)
                    && gate(s)
                {
                    if matches!(
                        event,
                        Event::ApplyImage
                            | Event::Apply(Action::RemoveImage { .. })
                            | Event::ConfirmRange(_)
                            | Event::KeepContinuous
                            | Event::ApplyWidth
                    ) && let Some(check) = &preflight
                    {
                        // No mutation until both the exact local candidate
                        // and the compound owner budget have passed.
                        let candidate = if matches!(event, Event::ApplyImage) {
                            lens(s).preview_image_candidate(guard)
                        } else if let Event::ConfirmRange(kind) = &event {
                            lens(s).preview_range_candidate(guard, *kind)
                        } else if matches!(event, Event::KeepContinuous) {
                            lens(s).preview_continuous_candidate(guard)
                        } else if matches!(event, Event::ApplyWidth) {
                            lens(s).preview_width_candidate(guard)
                        } else {
                            lens(s).preview_image_removal(guard)
                        };
                        let result = candidate.and_then(|candidate| check(s, &candidate));
                        if let Err(error) = result {
                            lens(s).reject_image_candidate(guard, error);
                            return;
                        }
                    }
                    lens(s).event(guard, event.clone());
                }
            })
            .build(&Kit::neutral(true))
            .key(format!("{}-{key}", self.prefix))
    }
    fn continuous_view(&self, work: &ContinuousWork) -> El {
        let current = self.editor.continuous_scope_current(work);
        let mut panel = col()
            .w_full()
            .min_w(0.)
            .gap(8.)
            .key(format!("{}-continuous-{}", self.prefix, work.nonce))
            .child(muted(
                "Private continuous text · edit one canonical paragraph/quote run or one H1/H2/H3 heading in a root or column block. Native selection, basic marks, clipboard and local Undo/Redo share this input. Paragraph and Quote styles work in body runs only; select a whole soft-break block to change its style. Partial rich paste merges into the retained boundary block style. Other columns, images, mentions, opaque blocks and unsupported marks stay separate.",
            ))
            .child(self.button(
                "continuous-discard",
                "Discard continuous edit",
                true,
                Event::DiscardContinuous,
            ));
        if let Some(error) = &self.editor.error {
            panel =
                panel.child(muted(error.clone()).key(format!("{}-structure-error", self.prefix)));
        }
        if self.editor.detached_dirty() {
            panel = panel
                .child(detached_view(self.editor, self.prefix))
                .child(self.button(
                    "detach-discard",
                    "Discard detached note input",
                    true,
                    Event::DiscardDetached,
                ));
        }
        if !current {
            panel = panel.child(muted(
                "The original private edit scope is no longer current. Retained local input is read-only; discard this continuous mode before editing again.",
            ));
            if let Some(run) = &work.run {
                panel = panel.child(text(&run.edit.text).wrap());
                if let Some((preedit, _)) = run.edit.preedit() {
                    panel = panel
                        .child(muted("Uncommitted input composition"))
                        .child(text(preedit).wrap());
                }
            }
            return panel;
        }
        let Some(run) = &work.run else {
            panel = panel.child(muted(
                "Choose one canonical paragraph/quote run or one H1/H2/H3 heading. Other content stays unchanged.",
            ));
            for choice in &work.choices {
                panel = panel.child(self.button(
                    &choice.key(),
                    &format!("Edit {}", choice.label()),
                    true,
                    Event::ChooseContinuous(choice.clone()),
                ));
            }
            return panel;
        };
        let mut first = row().gap(4.);
        for (key, title, mark) in [
            ("bold", "Bold", rune::Mark::Bold),
            ("italic", "Italic", rune::Mark::Italic),
            ("underline", "Underline", rune::Mark::Underline),
        ] {
            first = first.child(self.button(
                &format!("continuous-{key}"),
                title,
                true,
                Event::ContinuousMark(mark),
            ));
        }
        let mut second = row().gap(4.);
        for (key, title, mark) in [
            ("strike", "Strike", rune::Mark::Strike),
            ("code", "Code", rune::Mark::Code),
        ] {
            second = second.child(self.button(
                &format!("continuous-{key}"),
                title,
                true,
                Event::ContinuousMark(mark),
            ));
        }
        let lens = Rc::clone(self.lens.as_ref().expect("mounted note lens"));
        let notification_lens = Rc::clone(&lens);
        let admission = Rc::clone(self.admission.as_ref().expect("mounted note admission"));
        let paste_lens = Rc::clone(&lens);
        let paste_admission = Rc::clone(&admission);
        let nonce = work.nonce;
        let mut field = text_input(
            &run.edit,
            TextStyle::new(
                match run.kind.heading_level() {
                    Some(1) => 20.,
                    Some(2) => 18.,
                    Some(3) => 16.,
                    _ => 14.,
                },
                400.,
            ),
        )
        .key(format!("{}-continuous-input", self.prefix))
        .label(match run.kind.heading_level() {
            Some(level) => format!("Continuous private H{level} heading"),
            None if run.kind == continuous::RunKind::MixedBody => {
                "Continuous private note paragraphs and quotes".to_string()
            }
            None => "Continuous private note paragraphs".to_string(),
        })
        .w_full()
        .min_w(0.)
        .min_h(if run.kind.heading_level().is_some() {
            42.
        } else {
            96.
        })
        .padding(7.)
        .radius(4.)
        .fill(tint("#27343b"))
        .border(1., tint("#52686e"))
        .color(tint("#eee7da"))
        .max_len(continuous::MAX_RUN_BYTES)
        .return_inserts_newline(run.kind.heading_level().is_none())
        .on_edit(move |s: &mut S| {
            let allowed = admission(s);
            lens(s).continuous_input(nonce, allowed)
        })
        .on_input_paste(move |s: &mut S, content, _| {
            let allowed = paste_admission(s);
            paste_lens(s).paste_continuous(nonce, allowed, content)
        })
        .on_input_change(move |s: &mut S, _| {
            notification_lens(s).revoke_copy_if_detached();
        });
        if run.kind.heading_level().is_some() {
            field = field.single_line();
        }
        panel = panel
            .child(muted(format!(
                "Editing original {} · Keep only updates the owner draft, not the campaign or player output.",
                run.label(),
            )))
            .child(first)
            .child(second);
        if run.kind.heading_level().is_none() {
            panel = panel.child(
                row()
                    .gap(4.)
                    .child(self.button(
                        "continuous-paragraph",
                        "Paragraph",
                        true,
                        Event::ContinuousBlockStyle(rune::Block::Paragraph),
                    ))
                    .child(self.button(
                        "continuous-quote",
                        "Quote",
                        true,
                        Event::ContinuousBlockStyle(rune::Block::Quote),
                    )),
            );
        }
        panel.child(field).child(self.button(
            "continuous-keep",
            "Keep rich edit in owner draft",
            true,
            Event::KeepContinuous,
        ))
    }
    fn range_picker(&self, work: &RangeWork, side: RangeSide, current: bool) -> El {
        let (name, key, picker) = match side {
            RangeSide::Start => ("Start", "start", &work.start),
            RangeSide::End => ("End", "end", &work.end),
        };
        let allowed = current && work.pending.is_none();
        let guard = self.editor.ui_guard();
        let lens = self.lens.as_ref().map(Rc::clone);
        let admission = self.admission.as_ref().map(Rc::clone);
        let mut panel = col()
            .w_full()
            .gap(4.)
            .child(muted(format!(
                "{name} paragraph {} · click to place a caret, then Set {name}",
                work.run.start + picker.index + 1
            )))
            .child(
                row()
                    .gap(4.)
                    .child(self.button(
                        &format!("range-{key}-prev"),
                        "Previous paragraph",
                        allowed && picker.index > 0,
                        Event::RangeParagraph {
                            side,
                            index: picker.index.saturating_sub(1),
                        },
                    ))
                    .child(self.button(
                        &format!("range-{key}-next"),
                        "Next paragraph",
                        allowed && picker.index + 1 < work.run.paragraphs.len(),
                        Event::RangeParagraph {
                            side,
                            index: picker.index + 1,
                        },
                    )),
            );
        if let (Some(lens), Some(admission)) = (lens, admission) {
            panel = panel.child(
                text_input(&picker.edit, TextStyle::new(14., 400.))
                    .w_full()
                    .min_w(0.)
                    .min_h(36.)
                    .padding(5.)
                    .border(1., tint("#52686e"))
                    .fill(tint("#27343b"))
                    .color(tint("#eee7da"))
                    .read_only(true)
                    .label(format!("Private {name} caret paragraph"))
                    .key(format!(
                        "{}-range-{key}-caret-{}-{}",
                        self.prefix, work.nonce, picker.index
                    ))
                    .disabled(!allowed)
                    .on_edit(move |s: &mut S| {
                        let allowed = admission(s);
                        let editor = lens(s);
                        if allowed {
                            editor.range_picker_input(guard, side)
                        } else {
                            &mut editor.stale_input
                        }
                    }),
            );
        }
        panel = panel.child(self.button(
            &format!("range-{key}-set"),
            &format!("Set {name} caret"),
            allowed,
            Event::SetRangeCaret(side),
        ));
        let label = picker.chosen.clone().map_or_else(
            || format!("{name} not set"),
            |p| {
                format!(
                    "{name} set: {}paragraph {} · UTF-8 byte {}",
                    if p.parent.is_empty() {
                        String::new()
                    } else {
                        format!("{} / ", copy_parent_label(&p.parent))
                    },
                    p.index + 1,
                    p.byte
                )
            },
        );
        panel.child(muted(label).key(format!("{}-range-{key}-chosen", self.prefix)))
    }
    fn confirm_cut_button(&self, work: &RangeWork) -> El {
        let guard = self.editor.ui_guard();
        let lens = self.lens.as_ref().map(Rc::clone);
        let gate = self.admission.as_ref().map(Rc::clone);
        let preflight = self.image_preflight.as_ref().map(Rc::clone);
        Button::new("Confirm local Cut")
            .variant(ButtonVariant::Ghost)
            .disabled(work.pending.is_some() || self.composing || lens.is_none())
            .on_press_tx(move |s: &mut S, tx| {
                let (Some(lens), Some(gate)) = (&lens, &gate) else {
                    return;
                };
                if !gate(s) {
                    return;
                }
                if let Some(check) = &preflight {
                    let candidate = lens(s).preview_range_candidate(guard, RangeKind::Cut);
                    if let Err(error) = candidate.and_then(|candidate| check(s, &candidate)) {
                        lens(s).reject_image_candidate(guard, error);
                        return;
                    }
                }
                match lens(s).start_range_cut(guard) {
                    Ok((ticket, offer)) => {
                        let lens = lens.clone();
                        let gate = gate.clone();
                        let preflight = preflight.clone();
                        tx.copy_formats_then::<S>(offer, move |s, result, _| {
                            if !gate(s) {
                                lens(s).cancel_range_cut(
                                    ticket,
                                    "Private cut owner no longer admitted.".into(),
                                );
                                return;
                            }
                            let result = result
                                .map_err(|error| format!("Clipboard Cut write failed: {error}."));
                            let result = result.and_then(|()| {
                                let candidate = lens(s).preview_pending_range_cut(&ticket)?;
                                if let Some(check) = &preflight {
                                    check(s, &candidate)?;
                                }
                                Ok(())
                            });
                            lens(s).finish_range_cut(ticket, result);
                        });
                    }
                    Err(error) => lens(s).reject_image_candidate(guard, error),
                }
            })
            .build(&Kit::neutral(true))
            .key(format!("{}-range-confirm-cut", self.prefix))
    }
    fn range_view(&self, work: &RangeWork) -> El {
        let current = self.editor.range_scope_current(work);
        let mut panel = col().w_full().min_w(0.).gap(8.)
            .key(format!("{}-range-panel-{}", self.prefix, work.nonce))
            .child(muted("Private range draft · choose explicit collapsed caret endpoints. Copy or Cut exact rich text, replace with plain or native rich text, or review deletion without touching the clipboard. Retained leaf marks and other raw blocks stay unchanged. Nothing changes until local Confirm."))
            .child(self.button("range-discard", "Discard range draft", true, Event::DiscardRange));
        if let Some(error) = &self.editor.error {
            panel =
                panel.child(muted(error.clone()).key(format!("{}-structure-error", self.prefix)));
        }
        if !current {
            panel = panel.child(muted("Private range owner or mount changed. Copy retained replacement if needed, then discard; it cannot be applied."));
        } else {
            panel = panel
                .child(self.range_picker(work, RangeSide::Start, current))
                .child(self.range_picker(work, RangeSide::End, current));
            let guard = self.editor.ui_guard();
            let lens = self.lens.as_ref().map(Rc::clone);
            let gate = self.admission.as_ref().map(Rc::clone);
            let paste = Button::new("Paste plain text")
                .variant(ButtonVariant::Ghost)
                .disabled(work.pending.is_some() || work.endpoints().is_err() || lens.is_none())
                .on_press_tx(move |s: &mut S, tx| {
                    let (Some(lens), Some(gate)) = (&lens, &gate) else {
                        return;
                    };
                    if !gate(s) {
                        return;
                    }
                    match lens(s).start_range_paste(guard) {
                        Ok(ticket) => {
                            let lens = lens.clone();
                            let gate = gate.clone();
                            tx.read_clipboard_format::<S>(
                                "text/plain;charset=utf-8",
                                move |s, bytes, _| {
                                    if gate(s) {
                                        lens(s).finish_range_paste(ticket, bytes);
                                    } else {
                                        // Even a transient denial must consume the
                                        // matching ticket; never accept these bytes.
                                        lens(s).cancel_range_paste(ticket);
                                    }
                                },
                            );
                        }
                        Err(error) => {
                            lens(s).reject_image_candidate(guard, error);
                        }
                    }
                })
                .build(&Kit::neutral(true))
                .key(format!("{}-range-paste", self.prefix));
            let lens = self.lens.as_ref().map(Rc::clone);
            let gate = self.admission.as_ref().map(Rc::clone);
            let copy = Button::new("Copy rich range")
                .variant(ButtonVariant::Ghost)
                .disabled(work.pending.is_some() || work.endpoints().is_err() || lens.is_none())
                .on_press_tx(move |s: &mut S, tx| {
                    let (Some(lens), Some(gate)) = (&lens, &gate) else {
                        return;
                    };
                    if !gate(s) {
                        return;
                    }
                    match lens(s).rich_range_offer(guard) {
                        Ok(offer) => tx.copy_formats(offer),
                        Err(error) => lens(s).reject_image_candidate(guard, error),
                    }
                })
                .build(&Kit::neutral(true))
                .key(format!("{}-range-copy-rich", self.prefix));
            let lens = self.lens.as_ref().map(Rc::clone);
            let gate = self.admission.as_ref().map(Rc::clone);
            let rich_paste = Button::new("Paste rich range")
                .variant(ButtonVariant::Ghost)
                .disabled(work.pending.is_some() || work.endpoints().is_err() || lens.is_none())
                .on_press_tx(move |s: &mut S, tx| {
                    let (Some(lens), Some(gate)) = (&lens, &gate) else {
                        return;
                    };
                    if !gate(s) {
                        return;
                    }
                    match lens(s).start_range_paste(guard) {
                        Ok(ticket) => {
                            let lens = lens.clone();
                            let gate = gate.clone();
                            tx.read_clipboard_format::<S>(
                                structure::RICH_RANGE_MIME,
                                move |s, bytes, _| {
                                    if gate(s) {
                                        lens(s).finish_rich_range_paste(ticket, bytes);
                                    } else {
                                        lens(s).cancel_range_paste(ticket);
                                    }
                                },
                            );
                        }
                        Err(error) => lens(s).reject_image_candidate(guard, error),
                    }
                })
                .build(&Kit::neutral(true))
                .key(format!("{}-range-paste-rich", self.prefix));
            panel = panel.child(copy).child(rich_paste);
            panel = panel.child(paste);
            if let Some(ticket) = &work.pending {
                panel = panel.child(
                    muted(if ticket.purpose == RangePendingKind::Cut {
                        "Waiting for clipboard Cut acknowledgement… note unchanged."
                    } else {
                        "Waiting for explicit clipboard read…"
                    })
                    .key(format!("{}-range-pending", self.prefix)),
                );
            }
        }
        if let Some(replacement) = &work.replacement {
            if work.normalized_crlf {
                panel = panel.child(muted("Clipboard transport CRLF pairs converted to LF paragraph breaks; review the resulting text.")
                    .key(format!("{}-range-normalized", self.prefix)));
            }
            panel = panel
                .child(muted(if work.rich_replacement.is_some() {
                    "Pasted native rich text · marks retained · not inserted"
                } else {
                    "Pasted plain text · not inserted"
                }))
                .child(
                    text(replacement)
                        .selectable(true)
                        .wrap()
                        .key(format!("{}-range-replacement", self.prefix)),
                );
        }
        if let Some(blocks) = &work.rich_replacement {
            panel = panel
                .child(muted("Exact native fragment and mark values"))
                .child(
                    text(serde_json::Value::Array(blocks.clone()).to_string())
                        .selectable(true)
                        .wrap()
                        .key(format!("{}-range-rich-fragment", self.prefix)),
                );
        }
        if current {
            panel = panel
                .child(self.button(
                    "range-review",
                    "Review replacement",
                    work.pending.is_none()
                        && work.replacement.is_some()
                        && work.endpoints().is_ok(),
                    Event::ReviewRange(RangeKind::Paste),
                ))
                .child(self.button(
                    "range-review-delete",
                    "Review deletion",
                    work.pending.is_none() && work.endpoints().is_ok(),
                    Event::ReviewRange(RangeKind::Delete),
                ))
                .child(self.button(
                    "range-review-cut",
                    "Review rich Cut",
                    work.pending.is_none() && work.endpoints().is_ok(),
                    Event::ReviewRange(RangeKind::Cut),
                ));
            if let Some(plan) = &work.review {
                let cutting = plan.kind() == RangeKind::Cut;
                let deleting = matches!(plan.kind(), RangeKind::Delete | RangeKind::Cut);
                if cutting {
                    panel = panel.child(muted("Cut review · copy exact private rich fragment and plain text to the OS clipboard; remove only after acceptance, never save automatically.")
                        .key(format!("{}-range-cut-review", self.prefix)));
                    if let Some(fragment) = plan.cut_fragment() {
                        panel = panel
                            .child(muted("Exact native fragment and mark values"))
                            .child(
                                text(String::from_utf8_lossy(fragment).into_owned())
                                    .selectable(true)
                                    .wrap()
                                    .key(format!("{}-range-cut-fragment", self.prefix)),
                            );
                    }
                } else if deleting {
                    panel = panel.child(
                        muted("Deletion review · no clipboard access or insertion.")
                            .key(format!("{}-range-delete-review", self.prefix)),
                    );
                }
                panel = panel
                    .child(muted("Exact text to remove (including paragraph break)"))
                    .child(
                        text(plan.removed())
                            .selectable(true)
                            .wrap()
                            .key(format!("{}-range-removed", self.prefix)),
                    )
                    .child(muted(if deleting {
                        "Resulting merged paragraph; surviving marks preserved, no inserted text"
                    } else {
                        "Resulting paragraph text; retained marks preserved, new text unmarked"
                    }))
                    .child(
                        text(if deleting && plan.result().is_empty() {
                            "(One empty canonical paragraph remains)"
                        } else {
                            plan.result()
                        })
                        .selectable(true)
                        .wrap()
                        .key(format!("{}-range-result", self.prefix)),
                    )
                    .child(if cutting {
                        self.confirm_cut_button(work)
                    } else {
                        self.button(
                            if deleting {
                                "range-confirm-delete"
                            } else {
                                "range-confirm"
                            },
                            if deleting {
                                "Confirm local deletion"
                            } else {
                                "Confirm local replacement"
                            },
                            work.pending.is_none(),
                            Event::ConfirmRange(plan.kind()),
                        )
                    });
            }
        }
        panel
    }
    fn path_suffix(&self, path: &NotePath) -> String {
        leaf_key("", path).trim_start_matches("-leaf-").to_owned()
    }
    fn width_controls(
        &self,
        path: &NotePath,
        control: &structure::WidthControl,
        edit: &TextEdit,
    ) -> El {
        let (current, hint, label) = match control {
            structure::WidthControl::Image { current } => (
                format!("Private image display width: {current}"),
                "Enter auto, 1–100%, or 1–700px. Only the display width changes; image bytes and caption are retained.",
                "Private image display width",
            ),
            structure::WidthControl::TwoColumns { left, right } => (
                format!("Private two-column widths: {left} / {right}"),
                "Enter the left-column ratio from 5–95%; the right column receives the remainder. All content and metadata remain.",
                "Private left-column ratio",
            ),
        };
        let suffix = self.path_suffix(path);
        let path = path.clone();
        let guard = self.editor.ui_guard();
        let lens = Rc::clone(self.lens.as_ref().expect("mounted width editor lens"));
        let notification = Rc::clone(&lens);
        let admission = Rc::clone(self.admission.as_ref().expect("mounted width admission"));
        col()
            .w_full()
            .min_w(0.)
            .gap(4.)
            .child(muted(current).key(format!("{}-width-current-{suffix}", self.prefix)))
            .child(muted(hint))
            .child(
                text_input(edit, TextStyle::new(13., 400.))
                    .key(format!("{}-width-input-{suffix}", self.prefix))
                    .label(label)
                    .w_full()
                    .min_w(0.)
                    .min_h(30.)
                    .padding(5.)
                    .fill(tint("#27343b"))
                    .border(1., tint("#52686e"))
                    .color(tint("#eee7da"))
                    .max_len(16)
                    .on_edit(move |state: &mut S| {
                        let admitted = admission(state);
                        lens(state).width_input(guard, &path, admitted)
                    })
                    .on_input_change(move |state: &mut S, _| {
                        notification(state).revoke_copy_if_detached();
                    }),
            )
            .child(
                row()
                    .gap(4.)
                    .child(self.button(
                        &format!("width-apply-{suffix}"),
                        "Apply private width",
                        !edit.text.trim().is_empty(),
                        Event::ApplyWidth,
                    ))
                    .child(self.button(
                        &format!("width-discard-{suffix}"),
                        "Discard width input",
                        !edit.text.is_empty() || edit.is_composing(),
                        Event::DiscardWidth,
                    )),
            )
    }
    fn block_controls(&self, path: &NotePath) -> El {
        let suffix = self.path_suffix(path);
        let mut controls = col().w_full().gap(3.);
        let selected = match self.editor.selection.as_ref() {
            Some(Selection::Block {
                guard,
                info,
                armed,
                width,
            }) if guard.path() == path => Some((info, *armed, width.as_deref())),
            _ => None,
        };
        controls = controls.child(self.button(
            &format!("select-block-{suffix}"),
            if selected.is_some() {
                "Reselect block"
            } else {
                "Select block"
            },
            true,
            Event::SelectBlock(path.clone()),
        ));
        if let Some((info, armed, width)) = selected {
            controls = controls.child(
                muted(format!(
                    "Selected {} · sibling {} of {}",
                    info.label,
                    info.index + 1,
                    info.siblings
                ))
                .key(format!("{}-block-selected-{suffix}", self.prefix)),
            );
            if self.editor.image_work.is_none()
                && let (Some(control), Some(edit)) = (&info.width, width)
            {
                controls = controls.child(
                    self.width_controls(path, control, edit)
                        .key(format!("{}-block-width-panel-{suffix}", self.prefix)),
                );
            } else if matches!(info.label.as_str(), "img" | "column_group" | "columnGroup")
                && info.width.is_none()
            {
                controls = controls.child(muted("Width controls unavailable for unsupported sizing values or block shape; original retained.")
                    .key(format!("{}-block-width-unavailable-{suffix}",self.prefix)));
            }
            let mut move_row = row()
                .key(format!("{}-block-move-group-{suffix}", self.prefix))
                .gap(3.);
            if info.index > 0 {
                move_row = move_row.child(self.button(
                    &format!("move-up-{suffix}"),
                    "Move up",
                    true,
                    Event::Apply(Action::Move {
                        to_index: info.index - 1,
                    }),
                ));
            }
            if info.index + 1 < info.siblings {
                move_row = move_row.child(self.button(
                    &format!("move-down-{suffix}"),
                    "Move down",
                    true,
                    Event::Apply(Action::Move {
                        to_index: info.index + 1,
                    }),
                ));
            }
            controls = controls.child(move_row);
            let kinds: Vec<(&str, NewBlock)> = match info.insertion {
                structure::InsertKind::ListItem => vec![("list-item", NewBlock::ListItem)],
                structure::InsertKind::ColumnBlock => vec![
                    ("paragraph", NewBlock::Paragraph),
                    ("heading", NewBlock::Heading(2)),
                    ("quote", NewBlock::Quote),
                    ("bullets", NewBlock::BulletedList),
                    ("numbered", NewBlock::NumberedList),
                    ("columns", NewBlock::TwoColumns),
                ],
                structure::InsertKind::RootBlock => vec![
                    ("paragraph", NewBlock::Paragraph),
                    ("heading", NewBlock::Heading(2)),
                    ("quote", NewBlock::Quote),
                    ("bullets", NewBlock::BulletedList),
                    ("numbered", NewBlock::NumberedList),
                    ("columns", NewBlock::TwoColumns),
                ],
            };
            for (label, kind) in kinds {
                controls = controls.child(
                    row()
                        .key(format!(
                            "{}-block-insert-group-{label}-{suffix}",
                            self.prefix
                        ))
                        .gap(3.)
                        .child(self.button(
                            &format!("insert-before-{label}-{suffix}"),
                            &format!("Insert {label} before"),
                            true,
                            Event::Apply(Action::InsertBefore(kind)),
                        ))
                        .child(self.button(
                            &format!("insert-after-{label}-{suffix}"),
                            &format!("Insert {label} after"),
                            true,
                            Event::Apply(Action::InsertAfter(kind)),
                        )),
                );
            }
            if self.editor.image_scope.is_some()
                && info.insertion != structure::InsertKind::ListItem
            {
                controls = controls.child(
                    row()
                        .key(format!("{}-block-image-group-{suffix}", self.prefix))
                        .gap(3.)
                        .child(self.button(
                            &format!("image-before-{suffix}"),
                            "Insert image before…",
                            true,
                            Event::BeginImage(media::Edit::InsertBefore),
                        ))
                        .child(self.button(
                            &format!("image-after-{suffix}"),
                            "Insert image after…",
                            true,
                            Event::BeginImage(media::Edit::InsertAfter),
                        )),
                );
                if info.label == "img" {
                    controls = controls.child(self.button(
                        &format!("image-replace-{suffix}"),
                        "Replace image…",
                        true,
                        Event::BeginImage(media::Edit::ReplaceImage),
                    ));
                }
            }
            if info.text_style {
                controls = controls.child(
                    row()
                        .key(format!("{}-block-style-group-{suffix}", self.prefix))
                        .gap(3.)
                        .child(self.button(
                            &format!("style-paragraph-{suffix}"),
                            "Paragraph",
                            true,
                            Event::Apply(Action::SetTextBlock(NewBlock::Paragraph)),
                        ))
                        .child(self.button(
                            &format!("style-heading-{suffix}"),
                            "Heading",
                            true,
                            Event::Apply(Action::SetTextBlock(NewBlock::Heading(2))),
                        ))
                        .child(self.button(
                            &format!("style-quote-{suffix}"),
                            "Quote",
                            true,
                            Event::Apply(Action::SetTextBlock(NewBlock::Quote)),
                        )),
                );
            }
            controls = match info.removal {
                Removal::ConfirmImage if self.editor.image_scope.is_none() => controls,
                Removal::ConfirmImage if !armed => controls.child(self.button(
                    &format!("arm-remove-image-{suffix}"),
                    "Remove image block…", true, Event::ArmRemove,
                )),
                Removal::ConfirmImage => controls
                    .child(muted("Remove this exact private image block, including its caption and attributes, from the local draft? Undo restores it.")
                        .key(format!("{}-block-image-remove-review-{suffix}",self.prefix)))
                    .child(self.button(
                        &format!("confirm-remove-image-{suffix}"),
                        "Confirm remove image block", true,
                        Event::Apply(Action::RemoveImage { confirmed: true }),
                    ))
                    .child(self.button(
                        &format!("cancel-remove-image-{suffix}"),
                        "Cancel removal", true, Event::CancelRemove,
                    )),
                Removal::Unavailable => controls.child(muted(
                    "Removal unavailable; opaque, media, metadata or last sibling retained.",
                ).key(format!("{}-block-remove-unavailable-{suffix}",self.prefix))),
                Removal::NewSafe => controls.child(self.button(
                    &format!("remove-new-{suffix}"),
                    "Remove new block",
                    true,
                    Event::Apply(Action::Remove {
                        confirmed_existing: false,
                    }),
                )),
                Removal::ConfirmAccepted if !armed => controls.child(self.button(
                    &format!("arm-remove-{suffix}"),
                    "Remove accepted block…",
                    true,
                    Event::ArmRemove,
                )),
                Removal::ConfirmAccepted => controls
                    .child(muted(
                        "Delete this exact accepted text block from the local draft?",
                    ).key(format!("{}-block-remove-review-{suffix}",self.prefix)))
                    .child(self.button(
                        &format!("confirm-remove-{suffix}"),
                        "Confirm remove block",
                        true,
                        Event::Apply(Action::Remove {
                            confirmed_existing: true,
                        }),
                    )),
            };
        }
        controls
    }
    fn leaf_controls(&self, path: &NotePath) -> El {
        let suffix = self.path_suffix(path);
        let mut controls = col().w_full().gap(3.).child(self.button(
            &format!("select-leaf-{suffix}"),
            "Select field for formatting",
            true,
            Event::SelectLeaf(path.clone()),
        ));
        if let Some(Selection::Leaf {
            guard,
            selected,
            excerpt,
        }) = self.editor.selection.as_ref()
            && guard.path() == path
        {
            controls=controls.child(muted(match selected{Some((a,b))=>format!("Selected text (bytes {a}–{b}): ‘{}’. Or format the entire field.",excerpt.as_deref().unwrap_or("")),None=>"Format the entire text field. To format selected text, select it in this field then reselect.".into()}));
            for (name, mark) in [
                ("Bold", Mark::Bold),
                ("Italic", Mark::Italic),
                ("Underline", Mark::Underline),
                ("Strike", Mark::Strikethrough),
                ("Code", Mark::Code),
            ] {
                let key = name.to_ascii_lowercase();
                let mut buttons = row()
                    .gap(3.)
                    .child(self.button(
                        &format!("mark-{key}-whole-{suffix}"),
                        &format!("{name} field"),
                        true,
                        Event::Format {
                            mark,
                            enabled: true,
                            selection: false,
                        },
                    ))
                    .child(self.button(
                        &format!("unmark-{key}-whole-{suffix}"),
                        &format!("Clear {name}"),
                        true,
                        Event::Format {
                            mark,
                            enabled: false,
                            selection: false,
                        },
                    ));
                if selected.is_some() {
                    buttons = buttons
                        .child(self.button(
                            &format!("mark-{key}-selection-{suffix}"),
                            &format!("{name} selection"),
                            true,
                            Event::Format {
                                mark,
                                enabled: true,
                                selection: true,
                            },
                        ))
                        .child(self.button(
                            &format!("unmark-{key}-selection-{suffix}"),
                            &format!("Clear selected {name}"),
                            true,
                            Event::Format {
                                mark,
                                enabled: false,
                                selection: true,
                            },
                        ));
                }
                controls = controls.child(buttons);
            }
        }
        controls
    }
    fn children(&mut self, nodes: &[NoteNode<'_>], style: Style, mut container: El) -> El {
        for node in nodes {
            if self.remaining == 0 {
                return container.child(placeholder(
                    "Additional content retained unchanged (display limit).",
                ));
            }
            container = container.child(self.node(node, style));
        }
        container
    }

    fn stack(&mut self, nodes: &[NoteNode<'_>], style: Style) -> El {
        self.children(nodes, style, col().w_full().min_w(0.0).gap(5.0))
    }

    fn node(&mut self, node: &NoteNode<'_>, style: Style) -> El {
        if self.remaining == 0 {
            return placeholder("Additional content retained unchanged (display limit).");
        }
        self.remaining -= 1;
        let body = self.node_body(node, style);
        if self.lens.is_none() {
            return body;
        }
        let path = match node {
            NoteNode::Text(leaf) => &leaf.path,
            NoteNode::Block(block) => &block.path,
            NoteNode::Unsupported { path, .. } => path,
        };
        let suffix = self.path_suffix(path);
        let mut panel = col()
            .min_w(0.)
            .gap(3.)
            .key(format!("{}-node-{suffix}", self.prefix));
        if self.editor.editing_structure && StructureHistory::selectable(&self.editor.working, path)
        {
            panel = panel.child(
                self.block_controls(path)
                    .key(format!("{}-block-controls-{suffix}", self.prefix)),
            );
        }
        panel = panel.child(
            col()
                .min_w(0.)
                .child(body)
                .key(format!("{}-node-body-{suffix}", self.prefix)),
        );
        if self.editor.editing_structure
            && matches!(node, NoteNode::Text(_))
            && self.editor.indices.contains_key(path)
        {
            panel = panel.child(
                self.leaf_controls(path)
                    .key(format!("{}-leaf-controls-{suffix}", self.prefix)),
            );
        }
        panel
    }

    fn node_body(&mut self, node: &NoteNode<'_>, style: Style) -> El {
        match node {
            NoteNode::Text(leaf) => {
                let size = if leaf.caption { 12.0 } else { style.size };
                let mut font = TextStyle::new(
                    size,
                    if leaf.marks.bold || style.bold {
                        600.0
                    } else {
                        400.0
                    },
                );
                if leaf.marks.italic || leaf.caption || style.italic {
                    font = font.italic();
                }
                if leaf.marks.code {
                    font = font.mono();
                }
                let color = tint(if style.link { "#9dd9ed" } else { "#eee7da" });
                let Some(lens) = self.lens.as_ref() else {
                    let mut end = leaf.text.len().min(64 * 1024).min(self.read_bytes);
                    while !leaf.text.is_char_boundary(end) {
                        end -= 1;
                    }
                    self.read_bytes -= end;
                    let mut line = text(&leaf.text[..end])
                        .key(leaf_key(self.prefix, &leaf.path))
                        .font(font)
                        .color(color)
                        .wrap()
                        .selectable(true);
                    if end > 0 && (leaf.marks.underline || style.link) {
                        line = line.spans(vec![rune::Span::new(0, end).underline(color)]);
                    }
                    if end > 0 && leaf.marks.strikethrough {
                        line = line.strike(0, end, Some(color));
                    }
                    return if end < leaf.text.len() {
                        col()
                            .gap(4.)
                            .child(line)
                            .child(muted("Additional accepted text retained (display limit)."))
                    } else {
                        line
                    };
                };
                let Some(&index) = self.editor.indices.get(&leaf.path) else {
                    return placeholder("Text retained unchanged (editing limit).");
                };
                let draft = &self.editor.drafts[index];
                let path = leaf.path.clone();
                let epoch = self.editor.input_epoch;
                let lens = Rc::clone(lens);
                let change = Rc::clone(&lens);
                let mut field = text_input(&draft.edit, font)
                    .key(leaf_key(self.prefix, &path))
                    .label(if leaf.caption {
                        "Image caption"
                    } else {
                        "Note text leaf"
                    })
                    .w_full()
                    .min_w(0.0)
                    .min_h(size + 15.0)
                    .padding(5.0)
                    .radius(4.0)
                    .fill(tint(if leaf.marks.code {
                        "#1d252a"
                    } else {
                        "#27343b"
                    }))
                    .border(1.0, tint("#52686e"))
                    .color(color)
                    .max_len(MAX_LEAF_CHARS)
                    .return_inserts_newline(true)
                    .on_edit(move |state: &mut S| lens(state).input_for(epoch, &path))
                    .on_input_change(move |state: &mut S, _| {
                        change(state).revoke_copy_if_detached();
                    });
                let len = draft.edit.text.len();
                if len > 0 && (leaf.marks.underline || style.link) {
                    field = field.spans(vec![rune::Span::new(0, len).underline(color)]);
                }
                if len > 0 && leaf.marks.strikethrough {
                    field = field.strike(0, len, Some(color));
                }
                field
            }
            NoteNode::Unsupported {
                node_type, reason, ..
            } => {
                let name: String = node_type.unwrap_or("untyped").chars().take(80).collect();
                placeholder(format!(
                    "Unsupported content: {name} ({reason:?}) · retained unchanged"
                ))
            }
            NoteNode::Block(block) => {
                let children = &block.children;
                match &block.kind {
                    BlockKind::Paragraph | BlockKind::ListItem | BlockKind::ListItemContent => {
                        self.stack(children, style)
                    }
                    BlockKind::Mention(mention) => {
                        let key =
                            format!("{}-mention-{}", self.prefix, self.path_suffix(&block.path));
                        if let Some(nav) = &self.mention_navigation
                            && let Ok(target) = mention.target()
                            && let Some((name, enabled)) = nav.targets.get(&target)
                        {
                            let open = Rc::clone(&nav.open);
                            return Button::new(format!("@{name} · {}", mention.kind.label()))
                                .variant(ButtonVariant::Ghost)
                                .disabled(!enabled)
                                .on_press(move |s: &mut S| open(s, target.clone()))
                                .build(&Kit::neutral(true))
                                .key(key);
                        }
                        text(format!("@{} · {}", mention.label, mention.kind.label()))
                            .key(key)
                            .color(tint("#9dd9ed"))
                            .wrap()
                    }
                    BlockKind::Heading(level) => self.stack(
                        children,
                        Style {
                            size: (27.0 - f32::from(*level) * 2.0).max(15.0),
                            bold: true,
                            ..style
                        },
                    ),
                    BlockKind::Quote => row()
                        .w_full()
                        .min_w(0.0)
                        .gap(8.0)
                        .child(col().w(3.0).fill(tint("#78989c")))
                        .child(
                            self.stack(
                                children,
                                Style {
                                    italic: true,
                                    ..style
                                },
                            )
                            .grow(1.0),
                        ),
                    BlockKind::BulletedList | BlockKind::NumberedList => {
                        let mut list = col().w_full().min_w(0.0).gap(5.0);
                        for (index, child) in children.iter().enumerate() {
                            if self.remaining == 0 {
                                list = list.child(placeholder(
                                    "Additional list content retained unchanged.",
                                ));
                                break;
                            }
                            let marker = if matches!(block.kind, BlockKind::NumberedList) {
                                format!("{}.", index + 1)
                            } else {
                                "•".into()
                            };
                            list = list.child(
                                row()
                                    .w_full()
                                    .min_w(0.0)
                                    .gap(8.0)
                                    .items_start()
                                    .child(
                                        text(marker)
                                            .font(TextStyle::new(14.0, 500.0))
                                            .color(tint("#ccd8d7"))
                                            .w(24.0),
                                    )
                                    .child(self.node(child, style).grow(1.0)),
                            );
                        }
                        list
                    }
                    BlockKind::ColumnGroup => {
                        let mut columns = row().w_full().min_w(0.0).gap(8.0).items_start();
                        for child in children {
                            if self.remaining == 0 {
                                columns = columns
                                    .child(placeholder("Additional columns retained unchanged."));
                                break;
                            }
                            let weight = match child {
                                NoteNode::Block(column) => match column.kind {
                                    BlockKind::Column {
                                        width: Some(DisplayWidth::Percent(p)),
                                    } => (p as f32 / 50.0).max(0.1),
                                    BlockKind::Column {
                                        width: Some(DisplayWidth::Pixels(p)),
                                    } => (p as f32 / 250.0).clamp(0.1, 8.0),
                                    _ => 1.0,
                                },
                                _ => 1.0,
                            };
                            columns = columns.child(self.node(child, style).grow(weight));
                        }
                        columns
                    }
                    BlockKind::Column { .. } => col()
                        .min_w(0.0)
                        .gap(5.0)
                        .padding(5.0)
                        .border(1.0, tint("#42545b"))
                        .radius(5.0)
                        .child(self.stack(children, style)),
                    BlockKind::Link => self.stack(
                        children,
                        Style {
                            link: true,
                            ..style
                        },
                    ),
                    BlockKind::Image { source, width, alt } => {
                        let image = if self.render_private_images
                            && let Some((scope, cache)) = self
                                .editor
                                .image_scope
                                .as_ref()
                                .zip(self.editor.image_cache.as_ref())
                        {
                            raster::image_view(
                                cache,
                                scope,
                                &block.path,
                                *source,
                                *width,
                                *alt,
                                &format!("{}-image-{}", self.prefix, self.path_suffix(&block.path)),
                            )
                        } else {
                            let status = match source {
                                ImageSource::EmbeddedRaster(_) => {
                                    "Embedded raster · preview unavailable"
                                }
                                ImageSource::ManagedAsset(_) => {
                                    "Managed image · preview unavailable"
                                }
                                ImageSource::Unsupported => {
                                    "Unsupported image · retained unchanged"
                                }
                            };
                            let label = match alt {
                                Some(alt) if !alt.is_empty() => format!(
                                    "{status}\n{}",
                                    alt.chars().take(160).collect::<String>()
                                ),
                                _ => status.into(),
                            };
                            let mut image = placeholder(label).min_h(54.);
                            image = match width {
                                Some(DisplayWidth::Pixels(p)) => {
                                    image.max_w((*p as f32).clamp(80., 700.))
                                }
                                Some(DisplayWidth::Percent(p)) => image.w_frac(*p as f32 / 100.),
                                None => image,
                            };
                            image
                        };
                        col()
                            .w_full()
                            .min_w(0.0)
                            .gap(4.0)
                            .child(image)
                            .child(self.stack(children, style))
                    }
                    BlockKind::Divider => col().w_full().h(1.0).fill(tint("#64767b")),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};
    use serde_json::{Value, json};

    fn fixture() -> Value {
        json!([
            {"type":"h2","children":[{"text":"Session prep","bold":true}]},
            {"type":"p","children":[{"text":"Find the courier","italic":true,"futureMark":{"color":"copper"}},{"type":"a","url":"https://example.invalid","children":[{"text":"At the harbor","underline":true}]}]},
            {"type":"column_group","children":[
                {"type":"column","width":"42%","children":[{"type":"p","children":[{"text":"Clue one","code":true}]}]},
                {"type":"column","width":"58%","children":[{"type":"p","children":[{"text":"Clue two","strikethrough":true}]}]}
            ]},
            {"type":"ul","children":[{"type":"li","children":[{"type":"lic","children":[{"text":"Speak to the guard"}]}]}]},
            {"type":"ol","children":[{"type":"li","children":[{"type":"lic","children":[{"text":"Return tomorrow"}]}]}]},
            {"type":"img","url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.webp","width":"55%","alt":"Sketch of the dock","caption":[{"text":"Caption"}],"children":[{"text":""}]},
            {"type":"customWidget","children":[{"text":"Opaque"}],"metadata":{"keep":true}}
        ])
    }

    struct Fixture {
        editor: RichNotesEditor,
    }

    fn view(s: &Fixture, _: &mut Cx<Fixture>) -> El {
        rich_notes_view(
            &s.editor,
            "notes",
            |s: &mut Fixture| &mut s.editor,
            |_| true,
        )
    }

    fn settle<S: 'static>(rt: &mut Runtime<S>) {
        for _ in 0..300 {
            if !rt.frame(1.0 / 60.0) && !rt.has_pending_input() {
                return;
            }
        }
        panic!("Rune note fixture never settled");
    }

    #[test]
    fn read_and_edit_roots_are_distinct_and_edit_focus_survives_rerender() {
        use rune::{Key, KeyEvent, Mods};

        struct ModeFixture {
            editor: RichNotesEditor,
            editing: bool,
            pulse: bool,
        }

        fn mode_view(s: &ModeFixture, _: &mut Cx<ModeFixture>) -> El {
            let content = if s.editing {
                rich_notes_view(
                    &s.editor,
                    "notes",
                    |s: &mut ModeFixture| &mut s.editor,
                    |_| true,
                )
            } else {
                rich_notes_read_with_navigation::<ModeFixture>(&s.editor, "notes", None)
            };
            col()
                .key("mode-test-shell")
                .w_full()
                .gap(8.)
                .child(muted(if s.pulse { "Pulse one" } else { "Pulse zero" }).key("pulse"))
                .child(content)
        }

        let raw = json!([
            {"type":"p","children":[{"text":"Accepted"}]},
            {"type":"futureRoot","children":[{"text":"Opaque"}],"metadata":{"keep":true}}
        ]);
        let mut rt = Runtime::new(
            ModeFixture {
                editor: RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap()),
                editing: false,
                pulse: false,
            },
            mode_view,
            (900., 800.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        assert!(rt.find("notes-read-root").is_some());
        assert!(rt.find("notes-edit-root").is_none());

        rt.update(|s, _| s.editing = true);
        settle(&mut rt);
        assert!(rt.find("notes-edit-root").is_some());
        assert!(rt.find("notes-read-root").is_none());
        assert!(rt.find("notes-leaf-0-c0").is_some());
        rt.update(|_, tx| tx.focus_when_shown("notes-leaf-0-c0", true));
        settle(&mut rt);
        rt.key(KeyEvent {
            key: Key::End,
            mods: Mods::default(),
        });
        settle(&mut rt);
        rt.paste(" one");
        settle(&mut rt);
        let mut expected = raw.clone();
        expected[0]["children"][0]["text"] = json!("Accepted one");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);

        // A same-mode update must not retire the focused input.
        rt.update(|s, _| s.pulse = true);
        settle(&mut rt);
        rt.paste(" two");
        settle(&mut rt);
        expected[0]["children"][0]["text"] = json!("Accepted one two");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
        assert_eq!(rt.state.editor.document().as_value(), &raw);

        rt.update(|s, _| {
            s.editor.discard();
            s.editing = false;
        });
        settle(&mut rt);
        assert!(rt.find("notes-read-root").is_some());
        assert!(rt.find("notes-edit-root").is_none());
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
    }

    #[test]
    fn session_recovery_leaf_api_rejects_marks_captions_opaque_and_composition() {
        let plain = json!([{"type":"p","children":[{"text":"accepted"}]}]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(plain.clone()).unwrap());
        editor.drafts[0].edit.text = "recovered".into();
        let (path, baseline, text) = editor.single_dirty_literal_leaf().unwrap();
        assert_eq!(
            (baseline.as_str(), text.as_str()),
            ("accepted", "recovered")
        );
        let mut clean = RichNotesEditor::new(RichNoteDocument::from_value(plain).unwrap());
        assert!(clean.restore_literal_leaf(&path, "accepted", "recovered"));
        assert_eq!(
            clean.document().as_value(),
            &json!([{"type":"p","children":[{"text":"accepted"}]}])
        );
        assert_eq!(clean.patches().len(), 1);

        for raw in [
            json!([{"type":"p","children":[{"text":"accepted","bold":true}]}]),
            json!([{"type":"img","url":"opaque","children":[{"text":""}],"caption":[{"text":"caption"}]}]),
            json!([{"type":"future","children":[{"text":"opaque"}]}]),
        ] {
            let mut candidate = RichNotesEditor::new(RichNoteDocument::from_value(raw).unwrap());
            if let Some(draft) = candidate.drafts.first_mut() {
                draft.edit.text.push('!');
            }
            assert!(candidate.single_dirty_literal_leaf().is_none());
        }
        use rune::Ime;
        let mut composing = Runtime::new(
            Fixture {
                editor: RichNotesEditor::new(
                    RichNoteDocument::from_value(
                        json!([{"type":"p","children":[{"text":"accepted"}]}]),
                    )
                    .unwrap(),
                ),
            },
            view,
            (600., 400.),
            Env::new(true, 1.),
        );
        settle(&mut composing);
        composing.update(|_, tx| tx.focus_when_shown("notes-leaf-0-c0", true));
        settle(&mut composing);
        composing.ime(Ime::Preedit("preedit".into(), None, Vec::new()));
        settle(&mut composing);
        assert!(composing.state.editor.has_composition());
        assert!(composing.state.editor.single_dirty_literal_leaf().is_none());
        assert!(
            !composing
                .state
                .editor
                .restore_literal_leaf(&path, "accepted", "recovered")
        );

        let raw = json!([
            {"type":"img","url":"legacy","children":[{"text":""}]},
            {"type":"p","children":[{"text":"accepted"}]}
        ]);
        let mut media_pending = RichNotesEditor::new(RichNoteDocument::from_value(raw).unwrap());
        select_image(&mut media_pending, media::Edit::ReplaceImage);
        assert!(!media_pending.restore_literal_leaf(
            &NotePath::root(1).child(0),
            "accepted",
            "recovered"
        ));
    }

    #[test]
    fn real_rune_edit_produces_only_typed_leaf_patch() {
        let raw = fixture();
        let mut runtime = Runtime::new(
            Fixture {
                editor: RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap()),
            },
            view,
            (900.0, 800.0),
            Env::new(true, 1.0),
        );
        settle(&mut runtime);
        let path = NotePath::root(1).child(0);
        let (x, y) = runtime
            .find(&leaf_key("notes", &path))
            .expect("mounted text field");
        let (left, _) = runtime
            .find(&leaf_key(
                "notes",
                &NotePath::root(2).child(0).child(0).child(0),
            ))
            .expect("left column");
        let (right, _) = runtime
            .find(&leaf_key(
                "notes",
                &NotePath::root(2).child(1).child(0).child(0),
            ))
            .expect("right column");
        assert!(left < right, "columns are side by side");
        assert!(
            runtime
                .find(&leaf_key("notes", &NotePath::root(6).child(0)))
                .is_none()
        );
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        settle(&mut runtime);
        runtime.paste(" — revised clue");
        settle(&mut runtime);
        let editor = &runtime.state.editor;
        assert!(editor.is_dirty());
        assert_eq!(
            editor.patches(),
            vec![TextPatch {
                path,
                expected: "Find the courier".into(),
                replacement: "Find the courier — revised clue".into()
            }]
        );
        assert_eq!(editor.document().as_value(), &raw);
        let mut expected = raw;
        expected[1]["children"][0]["text"] = json!("Find the courier — revised clue");
        assert_eq!(editor.candidate().unwrap().as_value(), &expected);
    }

    #[test]
    fn multibyte_leaf_budget_is_consistent_before_and_after_acceptance() {
        let at_limit = "😀".repeat(MAX_LEAF_CHARS - 1);
        let oversized = "😀".repeat(MAX_LEAF_CHARS + 1);
        let original = json!([
            {"type":"p","children":[{"text":at_limit}]},
            {"type":"p","children":[{"text":oversized}]}
        ]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(original).unwrap());
        let path = NotePath::root(0).child(0);
        let oversized_path = NotePath::root(1).child(0);
        assert!(editor.indices.contains_key(&path));
        assert!(!editor.indices.contains_key(&oversized_path));
        let epoch = editor.epoch;
        let input = editor.input_for(epoch, &path);
        input.insert("🦊🐈");
        assert_eq!(input.text.chars().count(), MAX_LEAF_CHARS);
        assert_eq!(input.text.len(), MAX_LEAF_CHARS * 4);
        let candidate = editor.candidate().unwrap();
        editor.replace_document(candidate);
        assert!(editor.indices.contains_key(&path));
        assert!(!editor.indices.contains_key(&oversized_path));
        assert!(!editor.is_dirty());
    }

    #[test]
    fn replacement_and_discard_invalidate_old_callbacks_and_keep_opaque_json() {
        let raw = fixture();
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let old_epoch = editor.epoch;
        let path = NotePath::root(5).caption(0);
        editor.input_for(old_epoch, &path).text = "Changed".into();
        assert!(editor.is_dirty());
        editor.discard();
        editor.input_for(old_epoch, &path).text = "Late callback".into();
        assert!(editor.is_dirty());
        assert!(matches!(editor.candidate(), Err(NoteError::DetachedInput)));
        assert_eq!(editor.retained_detached().0, "Late callback");
        editor.event(editor.ui_guard(), Event::DiscardDetached);
        assert!(!editor.is_dirty());
        assert_eq!(editor.candidate().unwrap().as_value(), &raw);
    }
    fn click(rt: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = rt
            .find(key)
            .unwrap_or_else(|| panic!("Missing control {key}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }
    #[test]
    fn private_mention_append_keeps_unknown_nodes_and_label_read_only() {
        use crate::record_lifecycle_view::{LifecycleKind, RecordTarget};
        let original = json!([{"type":"p","children":[{"text":"Private note"}]},{"type":"futureWidget","children":[{"text":"Opaque"}],"unknown":{"keep":true}}]);
        let mut editor =
            RichNotesEditor::new(RichNoteDocument::from_value(original.clone()).unwrap());
        let target = RecordTarget::new(LifecycleKind::Faction, "same-id").unwrap();
        editor.append_mention(&target, "Exact label").unwrap();
        assert!(editor.is_dirty());
        let candidate = editor.candidate().unwrap();
        assert_eq!(
            &candidate.as_value().as_array().unwrap()[..2],
            original.as_array().unwrap()
        );
        let links = crate::note_mentions::collect(candidate.as_value());
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].target().unwrap(), target);
        assert!(
            candidate
                .text_leaves()
                .iter()
                .all(|leaf| leaf.text != "Exact label")
        );
    }
    #[test]
    fn actual_rune_structure_and_partial_mark_clipboard_ime() {
        use rune::{Key, KeyEvent, Mods};
        let raw = json!([
            {"type":"p","children":[{"text":"Alpha omega"}]},
            {"type":"customWidget","children":[{"text":"Opaque"}],"metadata":{"keep":[1,null]}},
            {"type":"img","url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.webp","width":"55%","caption":[{"text":"Keep caption"}],"children":[{"text":""}],"future":{"keep":true}}
        ]);
        let mut rt = Runtime::new(
            Fixture {
                editor: RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap()),
            },
            view,
            (1200., 2200.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        click(&mut rt, "notes-structure-toggle");
        click(&mut rt, "notes-select-block-0");
        click(&mut rt, "notes-insert-after-heading-0");
        assert!(rt.state.editor.is_dirty());
        assert_eq!(rt.state.editor.document().as_value(), &raw);
        let mut expected = raw.clone();
        expected
            .as_array_mut()
            .unwrap()
            .insert(1, json!({"type":"h2","children":[{"text":""}]}));
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
        click(&mut rt, "notes-structure-undo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
        click(&mut rt, "notes-structure-redo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
        click(&mut rt, "notes-leaf-0-c0");
        rt.key(KeyEvent {
            key: Key::Home,
            mods: Mods::default(),
        });
        settle(&mut rt);
        for _ in 0..5 {
            rt.key(KeyEvent {
                key: Key::Right,
                mods: Mods {
                    shift: true,
                    ..Default::default()
                },
            });
        }
        settle(&mut rt);
        assert_eq!(rt.state.editor.drafts[0].edit.selected(), "Alpha");
        click(&mut rt, "notes-select-leaf-0-c0");
        click(&mut rt, "notes-mark-bold-selection-0-c0");
        expected[0]["children"] = json!([{"text":"Alpha","bold":true},{"text":" omega"}]);
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
        click(&mut rt, "notes-leaf-1-c0");
        rt.paste("Private 🐈");
        settle(&mut rt);
        rt.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt);
        assert!(rt.state.editor.is_dirty());
        assert!(matches!(
            rt.state.editor.candidate(),
            Err(NoteError::UncommittedInput)
        ));
        let g = rt.state.editor.ui_guard();
        rt.state.editor.event(g, Event::Undo);
        assert!(
            rt.state
                .editor
                .error
                .as_ref()
                .unwrap()
                .contains("composition")
        );
        rt.ime(rune::Ime::Commit("追加".into()));
        settle(&mut rt);
        expected[1]["children"][0]["text"] = json!("Private 🐈追加");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
        assert_eq!(rt.state.editor.document().as_value(), &raw);
    }
    #[test]
    fn explicit_removal_confirmation_and_stale_structure_or_text_rejected() {
        let raw = json!([{"type":"p","children":[{"text":"Accepted"}]},{"type":"customWidget","children":[{"text":"Opaque"}],"future":{"keep":true}}]);
        let mut e = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let event = |e: &mut RichNotesEditor, a| {
            let g = e.ui_guard();
            e.event(g, a);
        };
        event(&mut e, Event::Toggle);
        event(&mut e, Event::SelectBlock(NotePath::root(0)));
        event(
            &mut e,
            Event::Apply(Action::Remove {
                confirmed_existing: true,
            }),
        );
        assert!(e.error.is_some());
        assert_eq!(e.candidate().unwrap().as_value(), &raw);
        event(&mut e, Event::ArmRemove);
        let old = e.ui_guard();
        event(
            &mut e,
            Event::Apply(Action::Remove {
                confirmed_existing: true,
            }),
        );
        assert_eq!(e.candidate().unwrap().as_value(), &json!([raw[1].clone()]));
        e.event(old, Event::Undo);
        assert_eq!(e.candidate().unwrap().as_value(), &json!([raw[1].clone()]));
        event(&mut e, Event::Undo);
        assert_eq!(e.candidate().unwrap().as_value(), &raw);
        let stale = old.epoch;
        e.input_for(stale, &NotePath::root(0).child(0))
            .replace_text("LATE_PRIVATE");
        assert!(matches!(e.candidate(), Err(NoteError::DetachedInput)));
        e.discard_detached();
        assert_eq!(e.candidate().unwrap().as_value(), &raw);
    }
    fn image_scope_for(e: &RichNotesEditor) -> media::Scope {
        e.image_scope(media::Scope {
            host_generation: 7,
            campaign_id: "synthetic".into(),
            path: Some("/tmp/synthetic.campaign".into()),
            revision: 5,
            owner: media::Owner::Npc {
                record_id: "npc".into(),
            },
            editor_epoch: 0,
            structure_epoch: 0,
        })
    }
    fn copy_scope_for(e: &RichNotesEditor) -> CopyScope {
        CopyScope {
            owner: image_scope_for(e),
            mode_generation: 3,
            mount_epoch: 5,
            authority: plain::AuthorityEpoch::default().issue(),
            mount: (1, 2, 3),
        }
    }
    #[test]
    fn real_rune_continuous_rich_edit_clipboard_ime_and_single_owner_history() {
        use rune::{ClipboardContent, Key, KeyEvent, Mods};
        let raw = json!([
            {"type":"p","children":[{"text":"Alpha ","bold":true},{"text":"omega"}]},
            {"type":"p","children":[{"text":"βeta"}]},
            {"type":"futureWidget","children":[{"text":"PRIVATE OPAQUE"}],"metadata":{"keep":true}},
            {"type":"p","children":[{"text":"False mark","italic":false}]},
            {"type":"img","url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.webp","caption":[{"text":"Private caption"}],"children":[{"text":""}]}
        ]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let scope = copy_scope_for(&editor);
        editor.bind_images(Some(scope.owner.clone()));
        editor.bind_copy(Some(scope));
        let mut rt = Runtime::new(Fixture { editor }, view, (900., 900.), Env::new(true, 1.));
        let board = rune::clipboard::memory();
        rt.use_clipboard(&board);
        settle(&mut rt);
        click(&mut rt, "notes-continuous-open");
        assert_eq!(
            rt.state.editor.candidate(),
            Err(NoteError::ContinuousDraftPending)
        );
        assert!(rt.find("notes-leaf-0-c0").is_none());
        rt.update(|_, tx| tx.focus_when_shown("notes-continuous-input", true));
        settle(&mut rt);
        let command = |rt: &mut Runtime<Fixture>, ch| {
            rt.key(KeyEvent {
                key: Key::Command(ch),
                mods: Mods {
                    cmd: true,
                    ..Mods::default()
                },
            });
            settle(rt);
        };
        command(&mut rt, 'a');
        let edit = |r: &Runtime<Fixture>| {
            r.state
                .editor
                .continuous_work
                .as_ref()
                .unwrap()
                .run
                .as_ref()
                .unwrap()
                .edit
                .clone()
        };
        assert_eq!(edit(&rt).selected(), "Alpha omega\nβeta");
        command(&mut rt, 'i');
        assert!(
            edit(&rt)
                .marks()
                .iter()
                .any(|m| m.mark == rune::Mark::Italic)
        );
        command(&mut rt, 'c');
        let copied = board.content().unwrap();
        assert_eq!(copied.text(), "Alpha omega\nβeta");
        assert!(copied.html().unwrap().contains("<em>") || copied.html().unwrap().contains("<i>"));
        command(&mut rt, 'x');
        assert_eq!(edit(&rt).text, "");
        command(&mut rt, 'z');
        assert_eq!(edit(&rt).text, "Alpha omega\nβeta");
        command(&mut rt, 'a');
        rt.paste_content(
            ClipboardContent::new("First\nSecond")
                .with_html("<p><strong>First</strong></p><p><em>Second</em></p>"),
        );
        settle(&mut rt);
        assert_eq!(edit(&rt).text, "First\nSecond");
        assert!(
            edit(&rt)
                .marks()
                .iter()
                .any(|m| m.mark == rune::Mark::Bold && m.start == 0 && m.end == 5)
        );
        assert!(
            edit(&rt)
                .marks()
                .iter()
                .any(|m| m.mark == rune::Mark::Italic && m.start == 6 && m.end == 12)
        );
        rt.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt);
        assert!(rt.state.editor.has_composition());
        assert!(
            rt.state
                .editor
                .preview_continuous_candidate(rt.state.editor.ui_guard())
                .is_err()
        );
        let recovery = rt.state.editor.recovery_fields("note");
        assert!(
            recovery
                .iter()
                .any(|(key, text)| key.contains("continuous input composition") && text == "追加")
        );
        rt.ime(rune::Ime::Commit("追加".into()));
        settle(&mut rt);
        assert_eq!(edit(&rt).text, "First\nSecond追加");
        let exact = rt
            .state
            .editor
            .preview_continuous_candidate(rt.state.editor.ui_guard())
            .unwrap();
        assert_eq!(
            &exact.as_array().unwrap()[2..],
            &raw.as_array().unwrap()[2..]
        );
        assert_eq!(rt.state.editor.document().as_value(), &raw);
        click(&mut rt, "notes-continuous-keep");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &exact);
        assert_eq!(rt.state.editor.document().as_value(), &raw);
        assert!(rt.state.editor.history.can_undo());
        click(&mut rt, "notes-structure-undo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
        click(&mut rt, "notes-structure-redo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &exact);
    }

    #[test]
    fn actual_rune_continuous_mixed_body_cross_block_format_clipboard_ime_and_history() {
        use rune::{Block, ClipboardContent, Key, KeyEvent, Mark, Mods};
        let raw = json!([
            {"type":"column_group","future":{"keep":true},"children":[
                {"type":"column","width":"39%","children":[
                    {"type":"p","children":[{"text":"PRIVATE body","bold":true}]},
                    {"type":"blockquote","children":[{"text":"PRIVATE quote"}]},
                    {"type":"h1","children":[{"text":"Untouched heading","bold":true}]},
                    {"type":"blockquote","children":[{"text":"False mark barrier","italic":false}]},
                    {"type":"futureWidget","children":[{"text":"Opaque"}],"metadata":{"keep":[1,null]}}
                ]},
                {"type":"column","width":"61%","extra":true,"children":[{"type":"p","children":[{"text":"Other column","underline":true}]}]}
            ]},
            {"type":"img","url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.webp","caption":[{"text":"Private caption"}],"children":[{"text":""}]}
        ]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let scope = copy_scope_for(&editor);
        editor.bind_images(Some(scope.owner.clone()));
        editor.bind_copy(Some(scope));
        let mut rt = Runtime::new(Fixture { editor }, view, (1000., 1800.), Env::new(true, 1.));
        let board = rune::clipboard::memory();
        rt.use_clipboard(&board);
        settle(&mut rt);
        click(&mut rt, "notes-continuous-open");
        assert!(
            rt.find("notes-continuous-run-column-0-0-start-2-h1")
                .is_some()
        );
        assert!(rt.find("notes-continuous-run-column-0-1-start-0").is_some());
        assert!(
            rt.find("notes-continuous-run-column-0-0-start-3-body")
                .is_none()
        );
        click(&mut rt, "notes-continuous-run-column-0-0-start-0-body");
        assert!(rt.find("notes-continuous-quote").is_some());
        assert!(rt.find("notes-continuous-paragraph").is_some());
        let focus = |rt: &mut Runtime<Fixture>| {
            rt.update(|_, tx| tx.focus_when_shown("notes-continuous-input", true));
            settle(rt);
        };
        let command = |rt: &mut Runtime<Fixture>, ch| {
            rt.key(KeyEvent {
                key: Key::Command(ch),
                mods: Mods {
                    cmd: true,
                    ..Mods::default()
                },
            });
            settle(rt);
        };
        let edit = |r: &Runtime<Fixture>| {
            r.state
                .editor
                .continuous_work
                .as_ref()
                .unwrap()
                .run
                .as_ref()
                .unwrap()
                .edit
                .clone()
        };
        focus(&mut rt);
        command(&mut rt, 'a');
        assert_eq!(edit(&rt).selected(), "PRIVATE body\nPRIVATE quote");
        assert_eq!(edit(&rt).blocks(), &[Block::Paragraph, Block::Quote]);
        command(&mut rt, 'i');
        let marked = edit(&rt);
        for (start, end) in [
            (0, "PRIVATE body".len()),
            ("PRIVATE body\n".len(), marked.text.len()),
        ] {
            assert!(
                marked
                    .marks()
                    .iter()
                    .any(|m| m.mark == Mark::Italic && m.start <= start && m.end >= end)
            );
        }
        click(&mut rt, "notes-continuous-quote");
        assert_eq!(edit(&rt).blocks(), &[Block::Quote, Block::Quote]);
        assert_eq!(edit(&rt).marks(), marked.marks());
        focus(&mut rt);
        command(&mut rt, 'a');
        click(&mut rt, "notes-continuous-paragraph");
        assert_eq!(edit(&rt).blocks(), &[Block::Paragraph, Block::Paragraph]);
        assert_eq!(edit(&rt).marks(), marked.marks());
        focus(&mut rt);
        command(&mut rt, 'z');
        assert_eq!(edit(&rt).blocks(), &[Block::Quote, Block::Quote]);
        command(&mut rt, 'z');
        assert_eq!(edit(&rt).blocks(), &[Block::Paragraph, Block::Quote]);
        command(&mut rt, 'a');
        command(&mut rt, 'c');
        let copied = board.content().unwrap();
        assert_eq!(copied.text(), "PRIVATE body\nPRIVATE quote");
        let html = copied.html().unwrap();
        assert!(html.contains("<p") && html.contains("<blockquote"));
        command(&mut rt, 'x');
        assert!(edit(&rt).text.is_empty());
        command(&mut rt, 'z');
        assert_eq!(edit(&rt).blocks(), &[Block::Paragraph, Block::Quote]);
        command(&mut rt, 'a');
        rt.paste_content(
            ClipboardContent::new("First\nSecond")
                .with_html("<p><strong>First</strong></p><blockquote><em>Second</em></blockquote>"),
        );
        settle(&mut rt);
        assert_eq!(edit(&rt).text, "First\nSecond");
        assert_eq!(edit(&rt).blocks(), &[Block::Paragraph, Block::Quote]);
        rt.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt);
        assert!(rt.state.editor.has_composition());
        assert!(
            rt.state
                .editor
                .preview_continuous_candidate(rt.state.editor.ui_guard())
                .is_err()
        );
        rt.ime(rune::Ime::Commit("追加".into()));
        settle(&mut rt);
        assert_eq!(edit(&rt).text, "First\nSecond追加");
        assert_eq!(edit(&rt).blocks(), &[Block::Paragraph, Block::Quote]);
        rt.set_viewport((520., 1800.), 1.);
        settle(&mut rt);
        let active = rt.state.editor.continuous_work.as_ref().unwrap();
        assert!(rt.state.editor.continuous_scope_current(active));
        let edited_blocks = active.run.as_ref().unwrap().replacement().unwrap();
        assert_eq!(
            edited_blocks[0],
            json!({"type":"p","children":[{"text":"First","bold":true}]})
        );
        assert_eq!(edited_blocks[1]["type"], "blockquote");
        let quote_leaves = edited_blocks[1]["children"].as_array().unwrap();
        assert_eq!(
            quote_leaves
                .iter()
                .map(|leaf| leaf["text"].as_str().unwrap())
                .collect::<String>(),
            "Second追加"
        );
        assert!(quote_leaves.iter().any(|leaf| {
            leaf["italic"] == true
                && leaf["text"]
                    .as_str()
                    .is_some_and(|text| text.contains("Second"))
        }));
        let mut expected = raw.clone();
        expected[0]["children"][0]["children"][0] = edited_blocks[0].clone();
        expected[0]["children"][0]["children"][1] = edited_blocks[1].clone();
        assert_eq!(
            rt.state
                .editor
                .preview_continuous_candidate(rt.state.editor.ui_guard())
                .unwrap(),
            expected
        );
        assert_eq!(rt.state.editor.document().as_value(), &raw);
        click(&mut rt, "notes-continuous-keep");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
        click(&mut rt, "notes-structure-undo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
        click(&mut rt, "notes-structure-redo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
    }

    #[test]
    fn continuous_mixed_body_stale_mount_cannot_keep_or_restyle() {
        let raw = json!([
            {"type":"p","children":[{"text":"One"}]},
            {"type":"blockquote","children":[{"text":"Two"}]}
        ]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let scope = copy_scope_for(&editor);
        editor.bind_images(Some(scope.owner.clone()));
        editor.bind_copy(Some(scope.clone()));
        editor.apply_event(Event::OpenContinuous).unwrap();
        let nonce = editor.continuous_work.as_ref().unwrap().nonce;
        editor
            .continuous_input(nonce, true)
            .insert(" Private input");
        let staged = editor
            .continuous_work
            .as_ref()
            .unwrap()
            .run
            .as_ref()
            .unwrap()
            .edit
            .clone();
        editor.bind_copy(None);
        editor.bind_copy(Some(scope));
        assert!(
            editor
                .apply_event(Event::ContinuousBlockStyle(rune::Block::Quote))
                .is_err()
        );
        assert!(editor.keep_continuous().is_err());
        assert_eq!(
            editor
                .continuous_work
                .as_ref()
                .unwrap()
                .run
                .as_ref()
                .unwrap()
                .edit,
            staged
        );
        editor.continuous_input(nonce, true).insert("LATE");
        assert_eq!(editor.retained_detached().0, "LATE");
        editor.discard_continuous();
        editor.discard_detached();
        assert_eq!(editor.candidate().unwrap().as_value(), &raw);
    }

    #[test]
    fn continuous_scope_revocation_retains_input_but_never_rebinds_or_commits() {
        let raw = json!([
            {"type":"p","children":[{"text":"One"}]},
            {"type":"p","children":[{"text":"Two"}]}
        ]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let scope = copy_scope_for(&editor);
        editor.bind_images(Some(scope.owner.clone()));
        editor.bind_copy(Some(scope.clone()));
        editor.apply_event(Event::OpenContinuous).unwrap();
        let nonce = editor.continuous_work.as_ref().unwrap().nonce;
        editor
            .continuous_input(nonce, true)
            .insert(" private unsaved");
        let staged = editor
            .continuous_work
            .as_ref()
            .unwrap()
            .run
            .as_ref()
            .unwrap()
            .edit
            .text
            .clone();
        editor.bind_copy(None);
        editor.bind_copy(Some(scope));
        assert!(!editor.continuous_scope_current(editor.continuous_work.as_ref().unwrap()));
        editor.continuous_input(nonce, true).insert("LATE");
        assert_eq!(editor.retained_detached().0, "LATE");
        assert_eq!(
            editor
                .continuous_work
                .as_ref()
                .unwrap()
                .run
                .as_ref()
                .unwrap()
                .edit
                .text,
            staged
        );
        assert!(editor.keep_continuous().is_err());
        assert!(
            editor
                .recovery_fields("note")
                .iter()
                .any(|(_, value)| value.contains("private unsaved"))
        );
        editor.discard_continuous();
        assert_eq!(editor.candidate(), Err(NoteError::DetachedInput));
        editor.discard_detached();
        assert_eq!(editor.candidate().unwrap().as_value(), &raw);
    }

    #[test]
    fn actual_rune_private_width_draft_requires_apply_or_discard() {
        let raw = json!([{"type":"p","children":[{"text":"Root"}]},
        {"type":"column_group","future":true,"children":[
            {"type":"column","width":"40%","children":[{"type":"p","children":[{"text":"Left"}]}]},
            {"type":"column","width":"60%","children":[{"type":"p","children":[{"text":"Right"}]}]}
        ]}]);
        let mut rt = Runtime::new(
            Fixture {
                editor: RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap()),
            },
            view,
            (1200., 2200.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        click(&mut rt, "notes-structure-toggle");
        click(&mut rt, "notes-select-block-1");
        rt.update(|_, tx| tx.focus_when_shown("notes-width-input-1", true));
        settle(&mut rt);
        rt.paste("101%");
        settle(&mut rt);
        assert!(rt.state.editor.width_pending());
        assert!(rt.state.editor.candidate().is_err());
        click(&mut rt, "notes-width-apply-1");
        assert!(rt.state.editor.error.is_some());
        assert!(rt.state.editor.width_pending());
        click(&mut rt, "notes-width-discard-1");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
        rt.update(|_, tx| tx.focus_when_shown("notes-width-input-1", true));
        settle(&mut rt);
        rt.paste("65%");
        settle(&mut rt);
        assert!(rt.state.editor.width_pending());
        click(&mut rt, "notes-width-apply-1");
        let mut expected = raw.clone();
        expected[1]["children"][0]["width"] = json!("65%");
        expected[1]["children"][1]["width"] = json!("35%");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
        click(&mut rt, "notes-structure-undo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
        click(&mut rt, "notes-structure-redo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
    }

    #[test]
    fn actual_rune_continuous_column_run_resize_and_exact_scoped_history() {
        use rune::{ClipboardContent, Key, KeyEvent, Mods};
        let raw = json!([
            {"type":"p","children":[{"text":"Root paragraph"}]},
            {"type":"column_group","future":{"keep":[null,1]},"children":[
                {"type":"column","width":"39%","extra":"left","children":[
                    {"type":"p","children":[{"text":"Left α","bold":true}]},
                    {"type":"p","children":[{"text":"Left β"}]},
                    {"type":"futureWidget","children":[{"text":"Private barrier"}],"metadata":{"keep":true}},
                    {"type":"p","children":[{"text":"Left retained false","italic":false}]}
                ]},
                {"type":"column","width":"61%","extra":{"keep":2},"children":[
                    {"type":"p","children":[{"text":"Other column","underline":true}]}
                ]}
            ]},
            {"type":"p","children":[{"text":"Root retained","italic":false}]}
        ]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let scope = copy_scope_for(&editor);
        editor.bind_images(Some(scope.owner.clone()));
        editor.bind_copy(Some(scope));
        let mut rt = Runtime::new(Fixture { editor }, view, (1000., 1700.), Env::new(true, 1.));
        settle(&mut rt);
        click(&mut rt, "notes-continuous-open");
        assert!(
            rt.find("notes-continuous-input").is_none(),
            "choose exact container before mounting input"
        );
        assert!(rt.find("notes-continuous-run-0").is_some());
        assert!(rt.find("notes-continuous-run-column-1-1-start-0").is_some());
        click(&mut rt, "notes-continuous-run-column-1-0-start-0");
        let active = rt
            .state
            .editor
            .continuous_work
            .as_ref()
            .unwrap()
            .run
            .as_ref()
            .unwrap();
        assert_eq!(active.parent, [1, 0]);
        assert_eq!(active.edit.text, "Left α\nLeft β");
        rt.update(|_, tx| tx.focus_when_shown("notes-continuous-input", true));
        settle(&mut rt);
        rt.key(KeyEvent {
            key: Key::Command('a'),
            mods: Mods {
                cmd: true,
                ..Mods::default()
            },
        });
        settle(&mut rt);
        rt.paste_content(
            ClipboardContent::new("Nested rewritten")
                .with_html("<p><strong>Nested rewritten</strong></p>"),
        );
        settle(&mut rt);
        // A narrow viewport must not normalize the original widths or
        // rebind the continuous draft to another column.
        rt.set_viewport((520., 1700.), 1.);
        settle(&mut rt);
        let active = rt.state.editor.continuous_work.as_ref().unwrap();
        assert!(rt.state.editor.continuous_scope_current(active));
        assert_eq!(active.run.as_ref().unwrap().edit.text, "Nested rewritten");
        let mut expected = raw.clone();
        expected[1]["children"][0]["children"] = json!([
            {"type":"p","children":[{"text":"Nested rewritten","bold":true}]},
            raw[1]["children"][0]["children"][2].clone(),
            raw[1]["children"][0]["children"][3].clone()
        ]);
        assert_eq!(
            rt.state
                .editor
                .preview_continuous_candidate(rt.state.editor.ui_guard())
                .unwrap(),
            expected
        );
        click(&mut rt, "notes-continuous-keep");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
        assert_eq!(rt.state.editor.document().as_value(), &raw);
        click(&mut rt, "notes-structure-undo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
        click(&mut rt, "notes-structure-redo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
    }

    #[test]
    fn actual_rune_single_h2_edit_blocks_hard_split_and_keeps_exact_type_history() {
        use rune::{Key, KeyEvent, Mods};
        let mut raw = fixture();
        raw[0] = serde_json::json!({"type":"h2","children":[{"text":"Session prep"}]});
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let scope = copy_scope_for(&editor);
        editor.bind_images(Some(scope.owner.clone()));
        editor.bind_copy(Some(scope));
        let mut rt = Runtime::new(Fixture { editor }, view, (1000., 1700.), Env::new(true, 1.));
        settle(&mut rt);
        click(&mut rt, "notes-continuous-open");
        assert!(rt.find("notes-continuous-run-h2-0").is_some());
        click(&mut rt, "notes-continuous-run-h2-0");
        let (kind, blocks, original_text) = {
            let active = rt
                .state
                .editor
                .continuous_work
                .as_ref()
                .unwrap()
                .run
                .as_ref()
                .unwrap();
            (
                active.kind,
                active.edit.blocks().to_vec(),
                active.edit.text.clone(),
            )
        };
        assert_eq!(kind, continuous::RunKind::Heading2);
        assert_eq!(blocks, [rune::Block::Paragraph]);
        rt.update(|_, tx| tx.focus_when_shown("notes-continuous-input", true));
        settle(&mut rt);
        rt.key(KeyEvent {
            key: Key::End,
            mods: Mods::default(),
        });
        settle(&mut rt);
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        settle(&mut rt);
        assert_eq!(
            rt.state
                .editor
                .continuous_work
                .as_ref()
                .unwrap()
                .run
                .as_ref()
                .unwrap()
                .edit
                .text,
            original_text
        );
        assert_eq!(
            rt.state
                .editor
                .continuous_work
                .as_ref()
                .unwrap()
                .run
                .as_ref()
                .unwrap()
                .edit
                .blocks(),
            &[rune::Block::Paragraph]
        );
        rt.update(|_, tx| tx.focus_when_shown("notes-continuous-input", true));
        settle(&mut rt);
        rt.key(KeyEvent {
            key: Key::Text(" edited".into()),
            mods: Mods::default(),
        });
        settle(&mut rt);
        let mut expected = raw.clone();
        expected[0]["children"][0]["text"] = "Session prep edited".into();
        assert_eq!(
            rt.state
                .editor
                .preview_continuous_candidate(rt.state.editor.ui_guard())
                .unwrap(),
            expected
        );
        click(&mut rt, "notes-continuous-keep");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
        assert_eq!(rt.state.editor.document().as_value(), &raw);
        click(&mut rt, "notes-structure-undo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
        click(&mut rt, "notes-structure-redo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
    }

    #[test]
    fn actual_rune_h1_and_h3_edits_stay_single_line_and_keep_exact_type_history() {
        use rune::{ClipboardContent, Key, KeyEvent, Mods};
        for (node, key, kind) in [
            (
                "h1",
                "notes-continuous-run-h1-0",
                continuous::RunKind::Heading1,
            ),
            (
                "h2",
                "notes-continuous-run-h2-0",
                continuous::RunKind::Heading2,
            ),
            (
                "h3",
                "notes-continuous-run-h3-0",
                continuous::RunKind::Heading3,
            ),
        ] {
            let mut raw = fixture();
            raw[0] = serde_json::json!({
                "type": node,
                "children": [
                    {"text": "Session prep", "bold": true},
                    {"text": " end"}
                ]
            });
            let mut editor =
                RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
            let scope = copy_scope_for(&editor);
            editor.bind_images(Some(scope.owner.clone()));
            editor.bind_copy(Some(scope));
            let mut rt = Runtime::new(Fixture { editor }, view, (1000., 1700.), Env::new(true, 1.));
            settle(&mut rt);
            click(&mut rt, "notes-continuous-open");
            assert!(rt.find(key).is_some(), "missing exact {node} choice");
            click(&mut rt, key);
            let active = rt
                .state
                .editor
                .continuous_work
                .as_ref()
                .unwrap()
                .run
                .as_ref()
                .unwrap();
            assert_eq!(active.kind, kind);
            assert_eq!(active.edit.blocks(), &[rune::Block::Paragraph]);
            let original = active.edit.text.clone();
            rt.update(|_, tx| tx.focus_when_shown("notes-continuous-input", true));
            settle(&mut rt);
            rt.key(KeyEvent {
                key: Key::End,
                mods: Mods::default(),
            });
            settle(&mut rt);
            rt.key(KeyEvent {
                key: Key::Enter,
                mods: Mods::default(),
            });
            settle(&mut rt);
            assert_eq!(
                rt.state
                    .editor
                    .continuous_work
                    .as_ref()
                    .unwrap()
                    .run
                    .as_ref()
                    .unwrap()
                    .edit
                    .text,
                original
            );
            rt.update(|_, tx| tx.focus_when_shown("notes-continuous-input", true));
            settle(&mut rt);
            rt.paste_content(ClipboardContent::new(" pasted"));
            settle(&mut rt);
            let mut expected = raw.clone();
            expected[0]["children"] = serde_json::json!([
                {"text": "Session prep", "bold": true},
                {"text": " end pasted"}
            ]);
            assert_eq!(
                rt.state
                    .editor
                    .preview_continuous_candidate(rt.state.editor.ui_guard())
                    .unwrap(),
                expected
            );
            let current_edit = |r: &Runtime<Fixture>| {
                r.state
                    .editor
                    .continuous_work
                    .as_ref()
                    .unwrap()
                    .run
                    .as_ref()
                    .unwrap()
                    .edit
                    .clone()
            };
            let before_invalid = current_edit(&rt);
            rt.paste_content(
                ClipboardContent::new("Heading wrapper")
                    .with_html(format!("<{node}>Heading wrapper</{node}>")),
            );
            settle(&mut rt);
            assert_eq!(current_edit(&rt), before_invalid);
            rt.paste_content(
                ClipboardContent::new("One\nTwo")
                    .with_html(format!("<{node}>One</{node}><{node}>Two</{node}>")),
            );
            settle(&mut rt);
            assert_eq!(current_edit(&rt), before_invalid);
            rt.paste_content(
                ClipboardContent::new("First\nSecond").with_html("<p>First</p><p>Second</p>"),
            );
            settle(&mut rt);
            assert_eq!(current_edit(&rt), before_invalid);
            rt.paste_content(ClipboardContent::new("\nSecond line"));
            settle(&mut rt);
            assert_eq!(current_edit(&rt), before_invalid);
            assert_eq!(
                rt.state.editor.error.as_deref(),
                Some("Heading editing is single-line; undo the block change or newline.")
            );
            assert_eq!(rt.state.editor.document().as_value(), &raw);
            assert_eq!(
                rt.state
                    .editor
                    .preview_continuous_candidate(rt.state.editor.ui_guard())
                    .unwrap(),
                expected
            );
            click(&mut rt, "notes-continuous-keep");
            assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
            assert_eq!(rt.state.editor.document().as_value(), &raw);
            click(&mut rt, "notes-structure-undo");
            assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
            click(&mut rt, "notes-structure-redo");
            assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
        }
    }

    #[test]
    fn continuous_noop_does_not_normalize_or_create_history_and_stale_candidate_rejects() {
        let raw = json!([
            {"type":"p","children":[{"text":"A","bold":true},{"text":"B","bold":true}]},
            {"type":"p","children":[{"text":"C"}]}
        ]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let scope = copy_scope_for(&editor);
        editor.bind_images(Some(scope.owner.clone()));
        editor.bind_copy(Some(scope));
        editor.open_continuous().unwrap();
        editor.keep_continuous().unwrap();
        assert_eq!(editor.candidate().unwrap().as_value(), &raw);
        assert!(!editor.is_dirty());
        assert!(!editor.history.can_undo());
        editor.open_continuous().unwrap();
        // An impossible edit from another path must invalidate the exact
        // document guard instead of replacing whichever root now occupies it.
        editor.drafts[0].edit.text = "changed underneath".into();
        assert!(editor.keep_continuous().is_err());
        assert_eq!(editor.document().as_value(), &raw);
        assert!(!editor.history.can_undo());
    }
    #[test]
    fn explicit_range_carets_preview_confirm_raw_history_and_ticket_cancellation() {
        use rune::{Key, KeyEvent, Mods};
        let raw = json!([
            {"type":"p","children":[{"text":"left αX","bold":true},{"text":"START","italic":false}]},
            {"type":"p","children":[{"text":"END β tail","underline":true},{"text":" kept","code":false}]},
            {"type":"futureWidget","children":[{"text":"PRIVATE OPAQUE"}],"metadata":{"keep":[null,1]}}
        ]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let scope = copy_scope_for(&editor);
        editor.bind_images(Some(scope.owner.clone()));
        editor.bind_copy(Some(scope.clone()));
        let mut rt = Runtime::new(Fixture { editor }, view, (900., 800.), Env::new(true, 1.));
        settle(&mut rt);
        click(&mut rt, "notes-copy-open");
        click(&mut rt, "notes-range-open-0");
        assert!(matches!(
            rt.state.editor.candidate(),
            Err(NoteError::RangeDraftPending)
        ));
        let nonce = rt.state.editor.range_work.as_ref().unwrap().nonce;
        let start_key = format!("notes-range-start-caret-{nonce}-0");
        let end_key = format!("notes-range-end-caret-{nonce}-1");
        rt.update(|_, tx| tx.focus_when_shown(start_key.clone(), true));
        settle(&mut rt);
        for _ in 0.."left α".chars().count() {
            rt.key(KeyEvent {
                key: Key::Right,
                mods: Mods::default(),
            });
            settle(&mut rt);
        }
        assert_eq!(
            rt.state
                .editor
                .range_work
                .as_ref()
                .unwrap()
                .start
                .edit
                .focus,
            "left α".len()
        );
        rt.ime(rune::Ime::Preedit("PRIVATE_IME".into(), None, Vec::new()));
        settle(&mut rt);
        assert!(
            !rt.state
                .editor
                .range_work
                .as_ref()
                .unwrap()
                .start
                .edit
                .is_composing()
        );
        assert_eq!(
            rt.state.editor.range_work.as_ref().unwrap().start.edit.text,
            "left αXSTART"
        );

        // A highlighted rather than collapsed caret is rejected.
        rt.key(KeyEvent {
            key: Key::Right,
            mods: Mods {
                shift: true,
                ..Mods::default()
            },
        });
        settle(&mut rt);
        assert!(rt.state.editor.range_choose(RangeSide::Start).is_err());
        rt.key(KeyEvent {
            key: Key::Left,
            mods: Mods::default(),
        });
        settle(&mut rt);
        click(&mut rt, "notes-range-start-set");
        assert_eq!(
            rt.state.editor.range_work.as_ref().unwrap().start.chosen,
            Some(RangeEndpoint {
                parent: vec![],
                index: 0,
                byte: "left α".len()
            })
        );
        rt.update(|_, tx| tx.focus_when_shown(end_key.clone(), true));
        settle(&mut rt);
        for _ in 0.."END β".chars().count() {
            rt.key(KeyEvent {
                key: Key::Right,
                mods: Mods::default(),
            });
            settle(&mut rt);
        }
        click(&mut rt, "notes-range-end-set");
        assert_eq!(
            rt.state.editor.range_work.as_ref().unwrap().end.chosen,
            Some(RangeEndpoint {
                parent: vec![],
                index: 1,
                byte: "END β".len()
            })
        );
        let guard = rt.state.editor.ui_guard();
        let denied = rt.state.editor.start_range_paste(guard).unwrap();
        rt.state.editor.cancel_range_paste(denied.clone());
        assert!(
            rt.state
                .editor
                .range_work
                .as_ref()
                .unwrap()
                .pending
                .is_none()
        );
        let fresh = rt
            .state
            .editor
            .start_range_paste(rt.state.editor.ui_guard())
            .unwrap();
        rt.state
            .editor
            .finish_range_paste(denied, Some(b"NEVER".to_vec()));
        assert_eq!(
            rt.state
                .editor
                .range_work
                .as_ref()
                .unwrap()
                .pending
                .as_ref(),
            Some(&fresh)
        );
        rt.state
            .editor
            .finish_range_paste(fresh, Some("NEW γ\nline".as_bytes().to_vec()));
        let wrong = rt
            .state
            .editor
            .start_range_paste(rt.state.editor.ui_guard())
            .unwrap();
        rt.state.editor.finish_range_paste(wrong, None);
        assert!(
            rt.state
                .editor
                .error
                .as_deref()
                .unwrap()
                .contains("Previous pasted text retained")
        );
        assert_eq!(
            rt.state
                .editor
                .range_work
                .as_ref()
                .unwrap()
                .replacement
                .as_deref(),
            Some("NEW γ\nline")
        );
        rt.state.editor.review_range(RangeKind::Paste).unwrap();
        assert_eq!(rt.state.editor.materialized().unwrap().as_value(), &raw);
        let confirmed = rt
            .state
            .editor
            .preview_range_candidate(rt.state.editor.ui_guard(), RangeKind::Paste)
            .unwrap();
        assert_eq!(
            confirmed,
            json!([
                {"type":"p","children":[{"text":"left α","bold":true},{"text":"NEW γ"}]},
                {"type":"p","children":[{"text":"line"},{"text":" tail","underline":true},{"text":" kept","code":false}]},
                raw[2]
            ])
        );
        rt.state.editor.confirm_range(RangeKind::Paste).unwrap();
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &confirmed);
        assert!(rt.state.editor.is_dirty());
        rt.state.editor.apply_event(Event::Undo).unwrap();
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
        rt.state.editor.apply_event(Event::Redo).unwrap();
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &confirmed);
    }

    #[test]
    fn range_delete_requires_distinct_review_and_exact_confirmation_never_empty_clipboard() {
        let raw = json!([
            {"type":"p","children":[{"text":"left αX","bold":true},{"text":"START","italic":false}]},
            {"type":"p","children":[{"text":"END β tail","underline":true},{"text":" kept","code":false}]},
            {"type":"futureWidget","children":[{"text":"PRIVATE OPAQUE"}],"metadata":{"keep":[null,1]}}
        ]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let scope = copy_scope_for(&editor);
        editor.bind_images(Some(scope.owner.clone()));
        editor.bind_copy(Some(scope.clone()));
        editor.apply_event(Event::OpenCopy).unwrap();
        editor.begin_range(vec![], 0).unwrap();
        let work = editor.range_work.as_mut().unwrap();
        work.start.edit.set_caret("left α".len());
        work.end.edit.set_caret("END β".len());
        editor.range_choose(RangeSide::Start).unwrap();
        editor.range_choose(RangeSide::End).unwrap();
        assert!(editor.confirm_range(RangeKind::Delete).is_err());

        let ticket = editor.start_range_paste(editor.ui_guard()).unwrap();
        assert!(editor.review_range(RangeKind::Delete).is_err());
        editor.finish_range_paste(ticket, Some(Vec::new()));
        assert!(editor.range_work.as_ref().unwrap().replacement.is_none());
        assert!(editor.review_range(RangeKind::Paste).is_err());
        assert_eq!(editor.materialized().unwrap().as_value(), &raw);

        editor.event(editor.ui_guard(), Event::ReviewRange(RangeKind::Delete));
        let review = editor.ui_guard();
        let expected = json!([
            {"type":"p","children":[{"text":"left α","bold":true},{"text":" tail","underline":true},{"text":" kept","code":false}]},
            raw[2]
        ]);
        assert_eq!(
            editor
                .preview_range_candidate(review, RangeKind::Delete)
                .unwrap(),
            expected
        );
        assert!(
            editor
                .preview_range_candidate(review, RangeKind::Paste)
                .is_err()
        );
        assert!(editor.confirm_range(RangeKind::Paste).is_err());
        assert_eq!(editor.materialized().unwrap().as_value(), &raw);

        // Re-setting an endpoint retires the rendered review and its old
        // Confirm callback even when the user chose the same caret.
        editor.event(editor.ui_guard(), Event::SetRangeCaret(RangeSide::End));
        editor.event(review, Event::ConfirmRange(RangeKind::Delete));
        assert_eq!(editor.materialized().unwrap().as_value(), &raw);
        assert!(editor.confirm_range(RangeKind::Delete).is_err());
        editor.event(editor.ui_guard(), Event::ReviewRange(RangeKind::Delete));
        editor.event(editor.ui_guard(), Event::ConfirmRange(RangeKind::Delete));
        assert_eq!(editor.candidate().unwrap().as_value(), &expected);
        editor.event(editor.ui_guard(), Event::Undo);
        assert_eq!(editor.candidate().unwrap().as_value(), &raw);
        editor.event(editor.ui_guard(), Event::Redo);
        assert_eq!(editor.candidate().unwrap().as_value(), &expected);
    }

    fn cut_fixture() -> (
        RichNotesEditor,
        serde_json::Value,
        serde_json::Value,
        serde_json::Value,
    ) {
        let raw = json!([
            {"type":"p","children":[{"text":"left αX","bold":true},{"text":"START","italic":false}]},
            {"type":"p","children":[{"text":"END β tail","underline":true},{"text":" kept","code":false}]},
            {"type":"p","children":[{"text":"PRIVATE UNKNOWN MARK","futureMark":{"keep":true}}]},
            {"type":"futureWidget","children":[{"text":"PRIVATE OPAQUE"}],"metadata":{"keep":[null,1]}}
        ]);
        let expected = json!([
            {"type":"p","children":[{"text":"left α","bold":true},{"text":" tail","underline":true},{"text":" kept","code":false}]},
            raw[2], raw[3]
        ]);
        let fragment = json!([
            {"type":"p","children":[{"text":"X","bold":true},{"text":"START","italic":false}]},
            {"type":"p","children":[{"text":"END β","underline":true}]}
        ]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let scope = copy_scope_for(&editor);
        editor.bind_images(Some(scope.owner.clone()));
        editor.bind_copy(Some(scope));
        editor.apply_event(Event::OpenCopy).unwrap();
        editor.begin_range(vec![], 0).unwrap();
        let work = editor.range_work.as_mut().unwrap();
        work.start.edit.set_caret("left α".len());
        work.end.edit.set_caret("END β".len());
        editor.range_choose(RangeSide::Start).unwrap();
        editor.range_choose(RangeSide::End).unwrap();
        (editor, raw, expected, fragment)
    }

    #[test]
    fn acknowledged_cut_requires_distinct_review_and_exact_current_ticket() {
        let (mut editor, raw, expected, fragment) = cut_fixture();
        assert!(editor.start_range_cut(editor.ui_guard()).is_err());
        editor.review_range(RangeKind::Cut).unwrap();
        let review = editor.ui_guard();
        let doc = editor.materialized().unwrap();
        let plan = editor.range_work.as_ref().unwrap().review.as_ref().unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(plan.cut_fragment().unwrap()).unwrap(),
            fragment
        );
        assert_eq!(plan.removed(), "XSTART\nEND β");
        assert!(editor.history.apply_range(&doc, plan).is_err());
        assert!(editor.confirm_range(RangeKind::Cut).is_err());
        assert!(editor.confirm_range(RangeKind::Delete).is_err());
        let (failed, _) = editor.start_range_cut(review).unwrap();
        assert_eq!(editor.materialized().unwrap().as_value(), &raw);
        assert!(!editor.history.can_undo());
        assert!(editor.start_range_paste(editor.ui_guard()).is_err());
        assert!(editor.review_range(RangeKind::Delete).is_err());
        editor.finish_range_paste(failed.clone(), Some(b"WRONG_CALLBACK".to_vec()));
        assert!(editor.range_work.as_ref().unwrap().pending.is_some());
        editor.finish_range_cut(failed.clone(), Err("clipboard failed or superseded".into()));
        assert_eq!(editor.materialized().unwrap().as_value(), &raw);
        assert!(!editor.history.can_undo());
        assert!(editor.range_work.as_ref().unwrap().review.is_none());
        assert!(
            editor
                .error
                .as_ref()
                .unwrap()
                .contains("No text was deleted")
        );

        editor.review_range(RangeKind::Cut).unwrap();
        let (valid, _) = editor.start_range_cut(editor.ui_guard()).unwrap();
        editor.finish_range_cut(failed, Ok(()));
        assert!(editor.range_work.as_ref().unwrap().pending.as_ref() == Some(&valid));
        assert_eq!(editor.materialized().unwrap().as_value(), &raw);
        // A changed document after a successful OS copy must not delete
        // the old range, even while the exact ticket is still pending.
        editor.drafts[0].edit.text.push('!');
        editor.finish_range_cut(valid, Ok(()));
        assert!(
            editor.materialized().unwrap().as_value()[0]["children"][0]["text"]
                .as_str()
                .unwrap()
                .ends_with('!')
        );
        assert!(!editor.history.can_undo());

        let (mut editor, _, _, _) = cut_fixture();
        editor.review_range(RangeKind::Cut).unwrap();
        let (stale, _) = editor.start_range_cut(editor.ui_guard()).unwrap();
        editor.revoke_owner_mount();
        editor.finish_range_cut(stale, Ok(()));
        assert_eq!(editor.materialized().unwrap().as_value(), &raw);
        assert!(!editor.history.can_undo());

        let (mut editor, _, _, _) = cut_fixture();
        editor.review_range(RangeKind::Cut).unwrap();
        let (valid, _) = editor.start_range_cut(editor.ui_guard()).unwrap();
        assert_eq!(editor.preview_pending_range_cut(&valid).unwrap(), expected);
        editor.finish_range_cut(valid.clone(), Ok(()));
        assert_eq!(editor.candidate().unwrap().as_value(), &expected);
        assert_eq!(editor.document().as_value(), &raw);
        editor.finish_range_cut(valid, Ok(()));
        editor.event(editor.ui_guard(), Event::Undo);
        assert_eq!(editor.candidate().unwrap().as_value(), &raw);
        editor.event(editor.ui_guard(), Event::Redo);
        assert_eq!(editor.candidate().unwrap().as_value(), &expected);
    }

    #[test]
    fn real_rune_rich_cut_copies_loss_aware_formats_then_changes_only_local_document() {
        let (editor, raw, expected, fragment) = cut_fixture();
        let mut rt = Runtime::new(Fixture { editor }, view, (1000., 1250.), Env::new(true, 1.));
        let board = rune::clipboard::memory();
        rt.use_clipboard(&board);
        board.set_text("before");
        settle(&mut rt);
        click(&mut rt, "notes-range-review-cut");
        assert_eq!(board.content().unwrap().text(), "before");
        assert_eq!(rt.state.editor.materialized().unwrap().as_value(), &raw);
        board.fail_writes(Some("synthetic clipboard rejection"));
        click(&mut rt, "notes-range-confirm-cut");
        settle(&mut rt);
        assert_eq!(board.content().unwrap().text(), "before");
        assert!(board.read_format(structure::RICH_RANGE_MIME).is_none());
        assert_eq!(rt.state.editor.materialized().unwrap().as_value(), &raw);
        assert!(!rt.state.editor.history.can_undo());
        assert!(
            rt.state
                .editor
                .error
                .as_ref()
                .unwrap()
                .contains("No text was deleted")
        );
        board.fail_writes(None);
        click(&mut rt, "notes-range-review-cut");
        click(&mut rt, "notes-range-confirm-cut");
        settle(&mut rt);
        assert_eq!(board.content().unwrap().text(), "XSTART\nEND β");
        assert!(board.read_format("text/html").is_none());
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(
                &board.read_format(structure::RICH_RANGE_MIME).unwrap()
            )
            .unwrap(),
            fragment
        );
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
        assert_eq!(rt.state.editor.document().as_value(), &raw);
        click(&mut rt, "notes-structure-undo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
        click(&mut rt, "notes-structure-redo");
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &expected);
    }

    #[test]
    fn range_scope_change_retains_only_authorized_preview_and_retires_pending_bytes() {
        let raw = json!([{"type":"p","children":[{"text":"first"}]}, {"type":"p","children":[{"text":"second"}]}]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let scope = copy_scope_for(&editor);
        editor.bind_images(Some(scope.owner.clone()));
        editor.bind_copy(Some(scope.clone()));
        editor.apply_event(Event::OpenCopy).unwrap();
        editor.begin_range(vec![], 0).unwrap();
        // Explicit default zero caret endpoints are valid choices.
        editor.range_choose(RangeSide::Start).unwrap();
        editor.range_work.as_mut().unwrap().end.edit.set_caret(3);
        editor.range_choose(RangeSide::End).unwrap();
        let ticket = editor.start_range_paste(editor.ui_guard()).unwrap();
        editor.finish_range_paste(ticket, Some(b"RETAINED".to_vec()));
        editor.review_range(RangeKind::Paste).unwrap();
        let later = editor.start_range_paste(editor.ui_guard()).unwrap();
        let mut moved = scope;
        moved.mount.1 += 1;
        editor.bind_copy(Some(moved));
        let work = editor.range_work.as_ref().unwrap();
        assert!(!work.active && work.pending.is_none() && work.review.is_none());
        editor.finish_range_paste(later, Some(b"STALE".to_vec()));
        assert_eq!(
            editor.range_work.as_ref().unwrap().replacement.as_deref(),
            Some("RETAINED")
        );
        assert!(editor.confirm_range(RangeKind::Paste).is_err());
        assert!(matches!(
            editor.candidate(),
            Err(NoteError::RangeDraftPending)
        ));
        editor.discard_range();
        assert_eq!(editor.candidate().unwrap().as_value(), &raw);
    }

    #[test]
    fn real_rune_plain_copy_group_keyboard_and_exact_raw_late_input() {
        use rune::{Key, KeyEvent, Mods};
        let raw = json!([
            {"type":"p","children":[{"text":"Alpha ","bold":true},{"text":"omega","italic":true}]},
            {"type":"p","children":[{"text":"Beta gamma","underline":true}]},
            {"type":"p","children":[{"text":"PRIVATE_BARRIER","futureMark":{"keep":true}}]},
            {"type":"p","children":[{"text":"Other run"}]}
        ]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        let old_input = editor.input_epoch;
        let old_guard = editor.ui_guard();
        let scope = copy_scope_for(&editor);
        editor.bind_images(Some(scope.owner.clone()));
        editor.bind_copy(Some(scope.clone()));
        editor.event(old_guard, Event::OpenCopy);
        assert!(
            editor.copy_mode.is_none(),
            "pre-binding event cannot open copy"
        );
        let mut rt = Runtime::new(Fixture { editor }, view, (900., 650.), Env::new(true, 1.));
        let board = rune::clipboard::memory();
        rt.use_clipboard(&board);
        settle(&mut rt);
        click(&mut rt, "notes-copy-open");
        let mode = rt.state.editor.copy_mode.as_ref().unwrap();
        let lease = mode.projection.lease();
        let nonce = mode.nonce;
        let key = format!("notes-copy-run-0-{nonce}");
        assert!(rt.find("notes-leaf-0-c0").is_none());
        assert!(rt.find(&format!("notes-copy-para-2-{nonce}")).is_none());
        assert!(rt.find(&format!("notes-copy-para-3-{nonce}")).is_some());
        // Select real text using the group caret, not a fabricated callback.
        rt.update(|_, tx| tx.focus_when_shown(key, true));
        settle(&mut rt);
        for _ in 0..6 {
            rt.key(KeyEvent {
                key: Key::Right,
                mods: Mods::default(),
            });
            settle(&mut rt);
        }
        rt.key(KeyEvent {
            key: Key::Down,
            mods: Mods {
                shift: true,
                ..Mods::default()
            },
        });
        settle(&mut rt);
        let expected = rt.selected_text().unwrap();
        assert!(expected.starts_with("omega\nBeta"), "{expected:?}");
        rt.key(KeyEvent {
            key: Key::Command('c'),
            mods: Mods {
                cmd: true,
                ..Mods::default()
            },
        });
        settle(&mut rt);
        assert_eq!(board.content().unwrap().text(), expected);
        // An ordinary paste cannot edit the read-only copy surface.
        rt.paste("PRIVATE_NEVER_INSERTED");
        settle(&mut rt);
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
        assert!(!rt.state.editor.is_dirty());
        assert!(!rt.state.editor.history.can_undo());
        click(&mut rt, "notes-copy-close");
        assert!(!lease.get());
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
        assert!(rt.find("notes-leaf-0-c0").is_some());
        // A stale input still belongs to detached retention, not this note.
        rt.state
            .editor
            .input_for(old_input, &NotePath::root(0).child(0))
            .replace_text("LATE_PRIVATE");
        assert!(rt.state.editor.detached_dirty());
        rt.state.editor.discard_detached();
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);

        rt.state.editor.apply_event(Event::OpenCopy).unwrap();
        let lease = rt
            .state
            .editor
            .copy_mode
            .as_ref()
            .unwrap()
            .projection
            .lease();
        // A former focused field can be borrowed solely to clear focus. It
        // is not a document mutation and must not destroy the copy view.
        let _ = rt
            .state
            .editor
            .input_for(old_input, &NotePath::root(0).child(0));
        assert!(lease.get() && !rt.state.editor.revoke_copy_if_detached());
        rt.state
            .editor
            .input_for(old_input, &NotePath::root(0).child(0))
            .replace_text("LATE_PRIVATE");
        assert!(rt.state.editor.revoke_copy_if_detached());
        assert!(!lease.get() && rt.state.editor.detached_dirty());
        rt.state.editor.discard_detached();
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);

        rt.state.editor.apply_event(Event::OpenCopy).unwrap();
        let lease = rt
            .state
            .editor
            .copy_mode
            .as_ref()
            .unwrap()
            .projection
            .lease();
        let mut replacement = scope;
        replacement.mount.1 += 1;
        rt.state.editor.bind_copy(Some(replacement));
        assert!(!lease.get() && rt.state.editor.copy_mode.is_none());
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
    }
    fn prepared_image() -> media::PreparedImage {
        use base64::Engine as _;
        let png = base64::engine::general_purpose::STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==").unwrap();
        media::PreparedImage::prepare_bytes(&png).unwrap()
    }
    fn select_image(e: &mut RichNotesEditor, edit: media::Edit) {
        let scope = image_scope_for(e);
        e.bind_images(Some(scope));
        if !e.editing_structure {
            e.apply_event(Event::Toggle).unwrap();
        }
        e.apply_event(Event::SelectBlock(NotePath::root(0)))
            .unwrap();
        e.apply_event(Event::BeginImage(edit)).unwrap();
        e.image_work
            .as_mut()
            .unwrap()
            .path
            .replace_text("/tmp/private.png");
    }
    #[test]
    fn selected_block_root_keys_preserve_controls_when_image_work_hides_width() {
        // The exact image-work transition used to remove one unkeyed direct
        // child ahead of the move/insertion rows (10 -> 9). Keys on those
        // parent rows must preserve the existing nested action identities.
        fn paths(rt: &Runtime<Fixture>) -> (Vec<String>, bool) {
            let elements = rt.elements();
            let root = elements
                .iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some("notes-block-controls-0"))
                .unwrap();
            let children = elements
                .iter()
                .filter(|e| {
                    !e.exiting
                        && e.path
                            .rsplit_once('/')
                            .is_some_and(|(parent, _)| parent == root.path.as_str())
                })
                .collect::<Vec<_>>();
            assert!(!children.is_empty() && children.iter().all(|e| e.key.is_some()));
            let persistent = [
                "notes-block-selected-0",
                "notes-block-move-group-0",
                "notes-block-insert-group-paragraph-0",
                "notes-block-insert-group-heading-0",
                "notes-block-insert-group-quote-0",
                "notes-block-insert-group-bullets-0",
                "notes-block-insert-group-numbered-0",
                "notes-block-insert-group-columns-0",
                "notes-block-image-group-0",
                "notes-image-replace-0",
                "notes-move-down-0",
                "notes-insert-before-paragraph-0",
                "notes-insert-after-quote-0",
                "notes-image-before-0",
            ]
            .iter()
            .map(|key| {
                let matches = elements
                    .iter()
                    .filter(|e| !e.exiting && e.key.as_deref() == Some(*key))
                    .collect::<Vec<_>>();
                assert_eq!(matches.len(), 1, "exact persistent block control {key}");
                matches[0].path.clone()
            })
            .collect();
            let width = children
                .iter()
                .any(|e| e.key.as_deref() == Some("notes-block-width-panel-0"));
            (persistent, width)
        }

        let raw = json!([
            {"type":"img","url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.webp",
                "width":"40%","alt":"Old alt","caption":[{"text":"Private caption"}],
                "children":[{"text":""}],"opaque":{"keep":true}},
            {"type":"p","children":[{"text":"Retained private text"}]}
        ]);
        let mut editor = RichNotesEditor::new(RichNoteDocument::from_value(raw.clone()).unwrap());
        editor.bind_images(Some(image_scope_for(&editor)));
        let mut rt = Runtime::new(Fixture { editor }, view, (1200., 2200.), Env::new(true, 1.));
        settle(&mut rt);
        click(&mut rt, "notes-structure-toggle");
        click(&mut rt, "notes-select-block-0");
        let (before, width) = paths(&rt);
        assert!(width);
        assert!(rt.find("notes-width-input-0").is_some());

        click(&mut rt, "notes-image-replace-0");
        let (during, width) = paths(&rt);
        assert_eq!(during, before);
        assert!(!width && rt.find("notes-width-input-0").is_none());
        assert!(rt.state.editor.image_work.is_some());
        assert_eq!(
            rt.state.editor.candidate().unwrap_err(),
            NoteError::ImageDraftPending
        );
        assert_eq!(rt.state.editor.working.as_value(), &raw);
        assert_eq!(rt.state.editor.document().as_value(), &raw);
        // Real literal image path input stays local; nothing is prepared or
        // applied in this identity regression.
        click(&mut rt, "notes-image-path");
        rt.paste("/tmp/private literal image.png");
        settle(&mut rt);
        rt.update(|_, _| {});
        settle(&mut rt);
        assert_eq!(paths(&rt), (before.clone(), false));
        assert_eq!(rt.presented_focus_key(), Some("notes-image-path"));
        assert_eq!(
            rt.state.editor.image_work.as_ref().unwrap().path.text,
            "/tmp/private literal image.png"
        );
        click(&mut rt, "notes-image-discard");
        assert!(rt.state.editor.image_work.is_none());
        assert_eq!(paths(&rt), (before, true));
        assert!(rt.find("notes-width-input-0").is_some());
        assert_eq!(rt.state.editor.candidate().unwrap().as_value(), &raw);
        assert_eq!(rt.state.editor.document().as_value(), &raw);
        assert!(!rt.state.editor.is_dirty());
    }

    #[test]
    fn note_images_share_exact_single_local_history_and_preserve_metadata() {
        let original = json!([
            {"type":"img","url":"legacy","width":"40%","alt":"old alt","children":[{"text":""}],"caption":[{"text":"private caption", "italic":true}],"unknown":{"keep":[true, null]}},
            {"type":"p","children":[{"text":"private unchanged"}]}
        ]);
        let mut editor =
            RichNotesEditor::new(RichNoteDocument::from_value(original.clone()).unwrap());
        select_image(&mut editor, media::Edit::ReplaceImage);
        assert!(editor.is_dirty());
        assert_eq!(
            editor.candidate().unwrap_err(),
            NoteError::ImageDraftPending
        );
        let ticket = editor.start_image_prepare().unwrap();
        editor
            .complete_image_prepare(&ticket, Ok(prepared_image()))
            .unwrap();
        assert_eq!(editor.working.as_value(), &original);
        editor.apply_event(Event::ApplyImage).unwrap();
        let replaced = editor.candidate().unwrap().into_value();
        let mut expected = original.clone();
        expected[0]["url"] = replaced[0]["url"].clone();
        assert!(
            expected[0]["url"]
                .as_str()
                .unwrap()
                .starts_with("data:image/webp;base64,")
        );
        assert_eq!(replaced, expected);
        editor.apply_event(Event::Undo).unwrap();
        assert_eq!(editor.candidate().unwrap().as_value(), &original);
        assert!(!editor.history.can_undo());
        editor.apply_event(Event::Redo).unwrap();
        assert_eq!(editor.candidate().unwrap().as_value(), &expected);
        select_image(&mut editor, media::Edit::InsertAfter);
        let ticket = editor.start_image_prepare().unwrap();
        editor
            .complete_image_prepare(&ticket, Ok(prepared_image()))
            .unwrap();
        editor.apply_event(Event::ApplyImage).unwrap();
        let inserted = editor.candidate().unwrap().into_value();
        assert_eq!(inserted[0], expected[0]);
        assert_eq!(inserted[2], expected[1]);
        assert_eq!(inserted[1]["type"], "img");
        editor.apply_event(Event::Undo).unwrap();
        assert_eq!(editor.candidate().unwrap().as_value(), &expected);
        assert_eq!(editor.document().as_value(), &original);
    }
    #[test]
    fn clipboard_ticket_exact_source_scope_and_discarded_draft_are_not_reused() {
        let original = json!([{"type":"p","children":[{"text":"private unchanged"}]}]);
        let mut editor =
            RichNotesEditor::new(RichNoteDocument::from_value(original.clone()).unwrap());
        select_image(&mut editor, media::Edit::InsertAfter);
        let old = editor.start_clipboard_prepare().unwrap();
        assert!(editor.image_prepare_current(&old));
        assert!(editor.start_clipboard_prepare().is_err());
        editor.apply_event(Event::DiscardImage).unwrap();
        select_image(&mut editor, media::Edit::InsertAfter);
        let fresh = editor.start_clipboard_prepare().unwrap();
        assert_ne!(old, fresh);
        assert!(!editor.image_prepare_pending(&old));
        assert!(
            editor
                .complete_image_prepare(&old, Ok(prepared_image()))
                .is_err()
        );
        assert!(editor.image_prepare_current(&fresh));
        editor
            .complete_image_prepare(&fresh, Ok(prepared_image()))
            .unwrap();
        assert_eq!(editor.working.as_value(), &original);
        editor.apply_event(Event::ApplyImage).unwrap();
        let inserted = editor.candidate().unwrap().into_value();
        assert_eq!(inserted[0], original[0]);
        assert_eq!(inserted[1]["type"], "img");
        editor.apply_event(Event::Undo).unwrap();
        assert_eq!(editor.candidate().unwrap().as_value(), &original);
        editor.apply_event(Event::Redo).unwrap();
        assert_eq!(editor.candidate().unwrap().as_value(), &inserted);

        select_image(&mut editor, media::Edit::InsertAfter);
        let stale = editor.start_clipboard_prepare().unwrap();
        editor
            .image_work
            .as_mut()
            .unwrap()
            .path
            .replace_text("file.png");
        assert!(!editor.image_prepare_current(&stale));
        assert!(
            editor
                .complete_image_prepare(&stale, Ok(prepared_image()))
                .is_err()
        );
        assert!(editor.apply_event(Event::ApplyImage).is_err());
        editor.apply_event(Event::DiscardImage).unwrap();
        select_image(&mut editor, media::Edit::InsertAfter);
        let stale = editor.start_clipboard_prepare().unwrap();
        let mut scope = image_scope_for(&editor);
        scope.revision += 1;
        editor.bind_images(Some(scope));
        assert!(!editor.image_prepare_current(&stale));
        assert!(
            editor
                .complete_image_prepare(&stale, Ok(prepared_image()))
                .is_err()
        );
    }
    #[test]
    fn explicit_image_removal_confirmation_cancel_and_scope_rebind() {
        let original = json!([
            {"type":"img","url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.webp",
             "caption":[{"text":"private"}],"children":[{"text":""}],"future":[1,null]},
            {"type":"p","children":[{"text":"keep"}]}
        ]);
        let mut editor =
            RichNotesEditor::new(RichNoteDocument::from_value(original.clone()).unwrap());
        editor.bind_images(Some(image_scope_for(&editor)));
        editor.apply_event(Event::Toggle).unwrap();
        editor
            .apply_event(Event::SelectBlock(NotePath::root(0)))
            .unwrap();
        let remove = Event::Apply(Action::RemoveImage { confirmed: true });
        assert!(editor.apply_event(remove.clone()).is_err());
        editor.apply_event(Event::ArmRemove).unwrap();
        editor.apply_event(Event::CancelRemove).unwrap();
        assert!(editor.apply_event(remove.clone()).is_err());
        editor.apply_event(Event::ArmRemove).unwrap();
        let old_guard = editor.ui_guard();
        let mut scope = image_scope_for(&editor);
        scope.host_generation += 1;
        editor.bind_images(Some(scope));
        editor.event(old_guard, remove.clone());
        assert_eq!(editor.candidate().unwrap().as_value(), &original);
        assert!(editor.apply_event(remove.clone()).is_err());
        editor.apply_event(Event::ArmRemove).unwrap();
        editor.apply_event(remove).unwrap();
        let removed = json!([original[1].clone()]);
        assert_eq!(editor.candidate().unwrap().as_value(), &removed);
        assert!(editor.image_history_retained());
        editor.apply_event(Event::Undo).unwrap();
        assert_eq!(editor.candidate().unwrap().as_value(), &original);
        editor.apply_event(Event::Redo).unwrap();
        assert_eq!(editor.candidate().unwrap().as_value(), &removed);
    }

    #[test]
    fn note_image_scope_document_filename_and_late_path_are_not_rebound() {
        let original = json!([{"type":"p","children":[{"text":"opaque private"}]}]);
        let mut editor =
            RichNotesEditor::new(RichNoteDocument::from_value(original.clone()).unwrap());
        select_image(&mut editor, media::Edit::InsertAfter);
        let (selection, previous) = editor.image_pick_snapshot().unwrap();
        editor
            .image_work
            .as_mut()
            .unwrap()
            .path
            .replace_text("/tmp/new.png");
        assert!(
            editor
                .accept_image_path(&selection, &previous, "/tmp/picked.png".into())
                .is_err()
        );
        let ticket = editor.start_image_prepare().unwrap();
        editor
            .image_work
            .as_mut()
            .unwrap()
            .path
            .replace_text("/tmp/changed.png");
        assert!(
            editor
                .complete_image_prepare(&ticket, Ok(prepared_image()))
                .is_err()
        );
        let ticket = editor.start_image_prepare().unwrap();
        editor.drafts[0].edit.replace_text("changed");
        assert!(
            editor
                .complete_image_prepare(&ticket, Ok(prepared_image()))
                .is_err()
        );
        assert!(editor.apply_event(Event::ApplyImage).is_err());
        editor.apply_event(Event::DiscardImage).unwrap();
        assert_eq!(
            editor.candidate().unwrap().as_value()[0]["children"][0]["text"],
            "changed"
        );
        select_image(&mut editor, media::Edit::InsertAfter);
        let ticket = editor.start_image_prepare().unwrap();
        let mut next = image_scope_for(&editor);
        next.host_generation += 1;
        assert!(editor.apply_event(Event::PrepareImage).is_err());
        assert!(editor.cancel_image_prepare(&ticket));
        editor.apply_event(Event::PrepareImage).unwrap();
        assert!(editor.image_request().is_some());
        editor.bind_images(Some(next));
        assert!(editor.image_request().is_none());
        assert!(
            editor
                .complete_image_prepare(&ticket, Ok(prepared_image()))
                .is_err()
        );
        assert!(editor.apply_event(Event::ApplyImage).is_err());
        let guard = editor.ui_guard();
        editor.event(guard, Event::DiscardImage);
        let stale = image_scope_for(&editor);
        editor
            .image_path_input(guard, &stale, false)
            .replace_text("/tmp/late.png");
        assert!(editor.detached_dirty());
        assert!(editor.candidate().is_err());
        editor.discard_detached();
        assert_eq!(editor.document().as_value(), &original);
    }
}
