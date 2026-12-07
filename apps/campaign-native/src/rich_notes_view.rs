//! GM-only, lossless constrained text editing; never fetches image URLs.
//! The host owns record identity, revision checks, saving and scrolling.

use crate::rich_note_structure::{
    self as structure, Action, Guard, Mark, MarkGuard, MarkRange, NewBlock, Removal, SelectionInfo,
    StructureHistory,
};
use crate::rich_notes::{
    BlockKind, DisplayWidth, ImageSource, NoteError, NoteNode, NotePath, PathStep,
    RichNoteDocument, TextPatch,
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
    SelectBlock(NotePath),
    SelectLeaf(NotePath),
    Apply(Action),
    ArmRemove,
    Format {
        mark: Mark,
        enabled: bool,
        selection: bool,
    },
    Undo,
    Redo,
    DiscardDetached,
}

pub(crate) struct RichNotesEditor {
    document: Arc<RichNoteDocument>, // accepted raw baseline, never a draft
    working: Arc<RichNoteDocument>,
    working_changed: bool,
    drafts: Vec<Draft>,
    indices: HashMap<NotePath, usize>,
    epoch: u64,
    nonce: u64,
    last_input_path: Option<NotePath>,
    editing_structure: bool,
    selection: Option<Selection>,
    history: StructureHistory,
    error: Option<String>,
    stale_input: TextEdit,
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
    pub(crate) fn new(document: RichNoteDocument) -> Self {
        let (drafts, indices) = Self::mount(&document);
        let document = Arc::new(document);
        Self {
            working: Arc::clone(&document),
            document,
            working_changed: false,
            drafts,
            indices,
            epoch: NEXT_EPOCH.fetch_add(1, Ordering::Relaxed),
            nonce: 0,
            last_input_path: None,
            editing_structure: false,
            selection: None,
            history: StructureHistory::default(),
            error: None,
            stale_input: TextEdit::new("")
                .with_input_budget(rune::InputBudget::chars(MAX_LEAF_CHARS)),
        }
    }
    pub(crate) fn document(&self) -> &RichNoteDocument {
        &self.document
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
        self.drafts.iter().any(|d| d.edit.is_composing()) || self.stale_input.is_composing()
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.working_changed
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
        if self.detached_dirty() {
            return Err(NoteError::DetachedInput);
        }
        if self.has_composition() {
            return Err(NoteError::UncommittedInput);
        }
        self.materialized()
    }
    pub(crate) fn replace_document(&mut self, document: RichNoteDocument) {
        *self = Self::new(document);
    }
    pub(crate) fn discard(&mut self) {
        self.replace_document(self.document.as_ref().clone());
    }
    fn input_for(&mut self, epoch: u64, path: &NotePath) -> &mut TextEdit {
        if epoch == self.epoch
            && let Some(&index) = self.indices.get(path)
        {
            self.last_input_path = Some(path.clone());
            return &mut self.drafts[index].edit;
        }
        &mut self.stale_input
    }
    fn ui_guard(&self) -> UiGuard {
        UiGuard {
            epoch: self.epoch,
            nonce: self.nonce,
        }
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
    fn apply_event(&mut self, event: Event) -> Result<(), String> {
        match event {
            Event::Toggle => {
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
            Event::SelectBlock(path) => {
                let guard = self.history.guard(&doc, path)?;
                let info = self.history.selection_info(&doc, &guard)?;
                self.selection = Some(Selection::Block {
                    guard,
                    info,
                    armed: false,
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
                let Some(Selection::Block { guard, info, armed }) = &mut self.selection else {
                    return Err("Select a sibling block.".into());
                };
                if info.removal != Removal::ConfirmAccepted
                    || !self.history.removal_needs_confirmation(&doc, guard)?
                {
                    return Err("This block cannot be confirmed for removal.".into());
                }
                *armed = true;
            }
            Event::Apply(action) => {
                let Some(Selection::Block { guard, armed, .. }) = &self.selection else {
                    return Err("Select a sibling block.".into());
                };
                if matches!(
                    action,
                    Action::Remove {
                        confirmed_existing: true
                    }
                ) && !*armed
                {
                    return Err("Confirm removal explicitly.".into());
                }
                let change = self.history.apply(&doc, guard, action)?;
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
            Event::Toggle | Event::DiscardDetached => unreachable!(),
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
type Lens<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut RichNotesEditor>;
type Admission<S> = Rc<dyn Fn(&S) -> bool>;

/// GM-only per-field rich note editor with explicit local structural controls.
/// Structural actions are never host actions; the owner Apply boundary
/// submits exactly one materialized raw document along with the dossier.
pub(crate) fn rich_notes_view<S: 'static>(
    editor: &RichNotesEditor,
    prefix: &str,
    lens: impl for<'a> Fn(&'a mut S) -> &'a mut RichNotesEditor + 'static,
    admission: impl Fn(&S) -> bool + 'static,
) -> El {
    let mut renderer = Renderer {
        editor,
        prefix,
        lens: Some(Rc::new(lens)),
        admission: Some(Rc::new(admission)),
        composing: editor.has_composition(),
        remaining: MAX_NODES,
        read_bytes: 0,
    };
    let mut body=col().w_full().min_w(0.).gap(8.)
        .child(muted("Private notes · edit text fields or open explicit structure and formatting controls. Apply the owner draft to commit.").key(format!("{prefix}-intro")))
        .child(renderer.button("structure-toggle",if editor.editing_structure {"Close structure controls"} else {"Structure & format"},true,Event::Toggle));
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
pub(crate) fn rich_notes_read_view(editor: &RichNotesEditor, prefix: &str) -> El {
    read_document_view(editor, &editor.working, prefix)
}
fn read_document_view(editor: &RichNotesEditor, document: &RichNoteDocument, prefix: &str) -> El {
    let mut renderer = Renderer::<()> {
        editor,
        prefix,
        lens: None,
        admission: None,
        composing: false,
        remaining: MAX_NODES,
        read_bytes: 512 * 1024,
    };
    renderer.stack(&document.nodes(), Style::default())
}
/// Recovery shows the retained materialized local draft and detached input
/// without mounting a hidden editor or making a host request.
pub(crate) fn retained_note_view(editor: &RichNotesEditor, prefix: &str) -> El {
    let mut panel = col().w_full().gap(5.);
    if let Ok(doc) = editor.materialized() {
        panel = panel.child(read_document_view(editor, &doc, prefix));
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
    composing: bool,
    remaining: usize,
    read_bytes: usize,
}
impl<S: 'static> Renderer<'_, S> {
    fn button(&self, key: &str, label: &str, enabled: bool, event: Event) -> El {
        let guard = self.editor.ui_guard();
        let lens = self.lens.as_ref().map(Rc::clone);
        let admission = self.admission.as_ref().map(Rc::clone);
        Button::new(label)
            .variant(ButtonVariant::Ghost)
            .disabled(
                !enabled
                    || lens.is_none()
                    || self.composing && !matches!(event, Event::DiscardDetached),
            )
            .on_press(move |s: &mut S| {
                if let (Some(gate), Some(lens)) = (&admission, &lens)
                    && gate(s)
                {
                    lens(s).event(guard, event.clone());
                }
            })
            .build(&Kit::neutral(true))
            .key(format!("{}-{key}", self.prefix))
    }
    fn path_suffix(&self, path: &NotePath) -> String {
        leaf_key("", path).trim_start_matches("-leaf-").to_owned()
    }
    fn block_controls(&self, path: &NotePath) -> El {
        let suffix = self.path_suffix(path);
        let mut controls = col().w_full().gap(3.);
        let selected = match self.editor.selection.as_ref() {
            Some(Selection::Block { guard, info, armed }) if guard.path() == path => {
                Some((info, *armed))
            }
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
        if let Some((info, armed)) = selected {
            controls = controls.child(muted(format!(
                "Selected {} · sibling {} of {}",
                info.label,
                info.index + 1,
                info.siblings
            )));
            let mut move_row = row().gap(3.);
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
            if info.text_style {
                controls = controls.child(
                    row()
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
                Removal::Unavailable => controls.child(muted(
                    "Removal unavailable; opaque, media, metadata or last sibling retained.",
                )),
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
                    ))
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
                let epoch = self.editor.epoch;
                let lens = Rc::clone(lens);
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
                    .on_edit(move |state: &mut S| lens(state).input_for(epoch, &path));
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
                        let status = match source {
                            ImageSource::EmbeddedRaster(_) => {
                                "Embedded raster · preview unavailable"
                            }
                            ImageSource::ManagedAsset(_) => "Managed image · preview unavailable",
                            ImageSource::Unsupported => "Unsupported image · retained unchanged",
                        };
                        let label = match alt {
                            Some(alt) if !alt.is_empty() => {
                                format!("{status}\n{}", alt.chars().take(160).collect::<String>())
                            }
                            _ => status.into(),
                        };
                        let mut image = placeholder(label).min_h(54.0);
                        image = match width {
                            Some(DisplayWidth::Pixels(p)) => {
                                image.max_w((*p as f32).clamp(80.0, 700.0))
                            }
                            Some(DisplayWidth::Percent(p)) => image.w_frac(*p as f32 / 100.0),
                            None => image,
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

    fn settle(rt: &mut Runtime<Fixture>) {
        for _ in 0..300 {
            if !rt.frame(1.0 / 60.0) && !rt.has_pending_input() {
                return;
            }
        }
        panic!("Rune note fixture never settled");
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
}
