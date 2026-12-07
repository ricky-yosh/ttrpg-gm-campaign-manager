//! GM-only, lossless constrained text editing; never fetches image URLs.
//! The host owns record identity, revision checks, saving and scrolling.

use crate::rich_notes::{
    BlockKind, DisplayWidth, ImageSource, NoteError, NoteNode, NotePath, PathStep,
    RichNoteDocument, TextPatch,
};
use rune::{El, TextEdit, TextStyle, col, color::hex, row, text, text_input};
use std::{
    collections::HashMap,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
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

pub(crate) struct RichNotesEditor {
    document: RichNoteDocument,
    drafts: Vec<Draft>,
    indices: HashMap<NotePath, usize>,
    epoch: u64,
    stale_input: TextEdit,
}

impl RichNotesEditor {
    pub(crate) fn new(document: RichNoteDocument) -> Self {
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
        Self {
            document,
            drafts,
            indices,
            epoch: NEXT_EPOCH.fetch_add(1, Ordering::Relaxed),
            stale_input: TextEdit::new(""),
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

    pub(crate) fn is_dirty(&self) -> bool {
        self.drafts
            .iter()
            .any(|draft| draft.edit.text != draft.expected)
    }

    /// A candidate is not acceptance: the host must check the record and
    /// revision and keep drafts if persistence fails.
    pub(crate) fn candidate(&self) -> Result<RichNoteDocument, NoteError> {
        let mut candidate = self.document.clone();
        candidate.apply_text_patches(&self.patches())?;
        Ok(candidate)
    }

    pub(crate) fn replace_document(&mut self, document: RichNoteDocument) {
        *self = Self::new(document);
    }

    pub(crate) fn discard(&mut self) {
        self.replace_document(self.document.clone());
    }

    fn input_for(&mut self, epoch: u64, path: &NotePath) -> &mut TextEdit {
        if epoch == self.epoch
            && let Some(&index) = self.indices.get(path)
        {
            return &mut self.drafts[index].edit;
        }
        // Retained Rune callbacks must not edit an unrelated replacement
        // record that happens to have the same structural path.
        &mut self.stale_input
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

type Lens<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut RichNotesEditor>;

/// This view edits only known existing text leaves. Formatting is rendered
/// per field, not as one continuous rich-text caret. Structure, unsupported
/// nodes, images and formatting changes remain outside its editing surface.
pub(crate) fn rich_notes_view<S: 'static>(
    editor: &RichNotesEditor,
    prefix: &str,
    lens: impl for<'a> Fn(&'a mut S) -> &'a mut RichNotesEditor + 'static,
) -> El {
    let mut renderer = Renderer {
        editor,
        prefix,
        lens: Some(Rc::new(lens)),
        remaining: MAX_NODES,
        read_bytes: 0,
    };
    col()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(muted(
            "Edit existing text fields. Formatting and document structure are preserved.",
        ))
        .child(renderer.stack(&editor.document.nodes(), Style::default()))
}

/// Read-only GM note projection. It uses the same understood structure and
/// opaque/image placeholders, never text input lenses or publication.
pub(crate) fn rich_notes_read_view(editor: &RichNotesEditor, prefix: &str) -> El {
    let mut renderer = Renderer::<()> {
        editor,
        prefix,
        lens: None,
        remaining: MAX_NODES,
        read_bytes: 512 * 1024,
    };
    renderer.stack(&editor.document.nodes(), Style::default())
}

struct Renderer<'a, S> {
    editor: &'a RichNotesEditor,
    prefix: &'a str,
    lens: Option<Lens<S>>,
    remaining: usize,
    read_bytes: usize,
}

impl<S: 'static> Renderer<'_, S> {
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
        rich_notes_view(&s.editor, "notes", |s: &mut Fixture| &mut s.editor)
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
        assert!(!editor.is_dirty());
        assert_eq!(editor.candidate().unwrap().as_value(), &raw);
    }
}
