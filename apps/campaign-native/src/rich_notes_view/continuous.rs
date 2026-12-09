//! Bounded lossless bridge from strictly canonical private Plate paragraph
//! runs and single H1/H2/H3 blocks in recognized root/column containers to Rune.
//! No HTML roundtrip of campaign data:
//! opaque nodes, unsupported metadata and non-canonical empty/false leaves
//! are barriers and never enter the editor. Existing leaf/structure controls
//! remain available for the rest of the document.

use crate::rich_note_structure::{
    canonical_heading_leaves, canonical_paragraph_leaves, continuous_block_siblings,
};
use crate::rich_notes::RichNoteDocument;
use rune::{Block, InputBudget, Mark, MarkRange, TextEdit};
use serde_json::{Value, json};

const MAX_STRUCTURAL_NODES: usize = 4096;
// Each recognized column-group/column step consumes two indices; do not
// recursively descend an unbounded document even if another parser accepts it.
const MAX_COLUMN_PATH: usize = 16;
const MAX_PARAGRAPH_BYTES: usize = 16 * 1024;
pub(crate) const MAX_RUN_BYTES: usize = 64 * 1024;
const MAX_RUN_LINES: usize = 128;
const MAX_RUN_LEAVES: usize = 1024;
const MAX_CLIPBOARD_HTML_BYTES: usize = 512 * 1024;

const MARKS: [(&str, Mark); 5] = [
    ("bold", Mark::Bold),
    ("italic", Mark::Italic),
    ("underline", Mark::Underline),
    ("strikethrough", Mark::Strike),
    ("code", Mark::Code),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunKind {
    Paragraph,
    Heading1,
    Heading2,
    Heading3,
}
impl RunKind {
    fn node(self) -> &'static str {
        match self {
            Self::Paragraph => "p",
            Self::Heading1 => "h1",
            Self::Heading2 => "h2",
            Self::Heading3 => "h3",
        }
    }
    pub(crate) fn heading_level(self) -> Option<u8> {
        match self {
            Self::Paragraph => None,
            Self::Heading1 => Some(1),
            Self::Heading2 => Some(2),
            Self::Heading3 => Some(3),
        }
    }
    fn is_heading(self) -> bool {
        self.heading_level().is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    /// Empty for roots; otherwise exact alternating group and column indices.
    pub parent: Vec<usize>,
    pub kind: RunKind,
    pub start: usize,
    pub count: usize,
}
impl Choice {
    pub(crate) fn label(&self) -> String {
        let mut label = String::new();
        for pair in self.parent.as_chunks::<2>().0 {
            use std::fmt::Write;
            write!(label, "Block {} / Column {} / ", pair[0] + 1, pair[1] + 1)
                .expect("String writes cannot fail");
        }
        if self.parent.is_empty() {
            label.push_str("Root ");
        }
        match self.kind {
            RunKind::Paragraph => label.push_str(&format!(
                "paragraphs {}–{}",
                self.start + 1,
                self.start + self.count
            )),
            RunKind::Heading1 => label.push_str(&format!("H1 heading {}", self.start + 1)),
            RunKind::Heading2 => label.push_str(&format!("H2 heading {}", self.start + 1)),
            RunKind::Heading3 => label.push_str(&format!("H3 heading {}", self.start + 1)),
        }
        label
    }

    pub(crate) fn key(&self) -> String {
        if self.kind == RunKind::Paragraph && self.parent.is_empty() {
            return format!("continuous-run-{}", self.start);
        }
        let path = self
            .parent
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join("-");
        let suffix = self
            .kind
            .heading_level()
            .map(|level| format!("-h{level}"))
            .unwrap_or_default();
        if self.parent.is_empty() {
            return format!("continuous-run{}-{}", suffix, self.start);
        }
        format!(
            "continuous-run-column-{path}-start-{}{}",
            self.start, suffix
        )
    }
}

#[derive(Default)]
struct Bounds {
    bytes: usize,
    lines: usize,
    leaves: usize,
}
impl Bounds {
    fn include(&mut self, other: Self) {
        self.bytes += other.bytes + usize::from(self.lines > 0);
        self.lines += other.lines;
        self.leaves += other.leaves;
    }
    fn fits(&self) -> bool {
        self.bytes <= MAX_RUN_BYTES && self.lines <= MAX_RUN_LINES && self.leaves <= MAX_RUN_LEAVES
    }
}

fn block_bounds(value: &Value, kind: RunKind) -> Option<Bounds> {
    let leaves = match kind {
        RunKind::Paragraph => canonical_paragraph_leaves(value)?,
        RunKind::Heading1 | RunKind::Heading2 | RunKind::Heading3 => {
            canonical_heading_leaves(value, kind.node())?
        }
    };
    if leaves.len() > MAX_RUN_LEAVES {
        return None;
    }
    let mut total = Bounds {
        lines: 1,
        leaves: leaves.len(),
        ..Bounds::default()
    };
    for leaf in leaves {
        let literal = leaf["text"].as_str()?;
        // False marks and empty marked leaves cannot be represented by Rune's
        // mark ranges; do not normalize or discard such stored distinctions.
        if literal.is_empty() && (leaves.len() != 1 || leaf.as_object()?.len() != 1)
            || kind.is_heading() && literal.contains('\n')
            || MARKS
                .iter()
                .any(|(key, _)| leaf.get(key) == Some(&Value::Bool(false)))
            || literal.len() > MAX_PARAGRAPH_BYTES.saturating_sub(total.bytes)
            || literal
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
        {
            return None;
        }
        total.bytes += literal.len();
        total.lines += literal.bytes().filter(|b| *b == b'\n').count();
    }
    total.fits().then_some(total)
}

fn consume_nodes(remaining: &mut usize, count: usize) -> Result<(), String> {
    *remaining = remaining
        .checked_sub(count)
        .ok_or("Note exceeds the continuous block traversal budget.")?;
    Ok(())
}
fn push_choice(
    choices: &mut Vec<Choice>,
    parent: &[usize],
    kind: RunKind,
    start: usize,
    count: usize,
) -> Result<(), String> {
    if choices.len() >= 64 {
        return Err(
            "Too many separate rich text runs for this editor; use the existing note fields."
                .into(),
        );
    }
    choices.push(Choice {
        parent: parent.to_vec(),
        kind,
        start,
        count,
    });
    Ok(())
}
fn collect_choices(
    doc: &RichNoteDocument,
    parent: &[usize],
    remaining: &mut usize,
    choices: &mut Vec<Choice>,
) -> Result<(), String> {
    let siblings = continuous_block_siblings(doc, parent)?;
    consume_nodes(remaining, siblings.len())?;
    let mut start = 0;
    let mut count = 0;
    let mut bounds = Bounds::default();
    for (index, raw) in siblings.iter().enumerate() {
        if let Some(next) = block_bounds(raw, RunKind::Paragraph) {
            if count == 0 {
                start = index;
            }
            count += 1;
            bounds.include(next);
        } else {
            if count > 0 && bounds.fits() {
                push_choice(choices, parent, RunKind::Paragraph, start, count)?;
            }
            count = 0;
            bounds = Bounds::default();
            // Each exact H1/H2/H3 is its own run, in sibling document order.
            // Never invent heading split or mixed heading/body semantics.
            for kind in [RunKind::Heading1, RunKind::Heading2, RunKind::Heading3] {
                if block_bounds(raw, kind).is_some() {
                    push_choice(choices, parent, kind, index, 1)?;
                    break;
                }
            }
        }
    }
    if count > 0 && bounds.fits() {
        push_choice(choices, parent, RunKind::Paragraph, start, count)?;
    }
    if parent.len() + 2 > MAX_COLUMN_PATH {
        return Ok(());
    }
    for (index, raw) in siblings.iter().enumerate() {
        if raw.get("text").is_some()
            || !matches!(
                raw.get("type").and_then(Value::as_str),
                Some("column_group" | "columnGroup")
            )
        {
            continue; // never traverse unsupported elements/lists/images
        }
        let Some(columns) = raw.get("children").and_then(Value::as_array) else {
            continue;
        };
        consume_nodes(remaining, columns.len())?;
        for (column_index, column) in columns.iter().enumerate() {
            if column.get("type").and_then(Value::as_str) != Some("column")
                || column.get("text").is_some()
                || column
                    .get("children")
                    .and_then(Value::as_array)
                    .is_none_or(Vec::is_empty)
            {
                continue;
            }
            let mut column_parent = parent.to_vec();
            column_parent.extend([index, column_index]);
            // The same structural validator used by history must admit the
            // exact path, not merely a coincidental children array.
            collect_choices(doc, &column_parent, remaining, choices)?;
        }
    }
    Ok(())
}

/// Entire contiguous canonical runs within one exact recognized block
/// container. Never cross a column boundary or split an oversized run.
pub(crate) fn choices(doc: &RichNoteDocument) -> Result<Vec<Choice>, String> {
    let mut choices = Vec::new();
    let mut remaining = MAX_STRUCTURAL_NODES;
    collect_choices(doc, &[], &mut remaining, &mut choices)?;
    if choices.is_empty() {
        return Err(
            "No bounded canonical paragraph or H1/H2/H3 runs; existing fields retain this note unchanged."
                .into(),
        );
    }
    Ok(choices)
}

pub(crate) struct Run {
    pub parent: Vec<usize>,
    pub start: usize,
    pub kind: RunKind,
    pub before: Vec<Value>,
    baseline: Vec<Value>,
    pub edit: TextEdit,
}
impl Run {
    pub(crate) fn open(doc: &RichNoteDocument, choice: Choice) -> Result<Self, String> {
        if !choices(doc)?.contains(&choice) {
            return Err("The chosen private text run changed.".into());
        }
        let siblings = continuous_block_siblings(doc, &choice.parent)?;
        let before = siblings[choice.start..choice.start + choice.count].to_vec();
        if choice.kind.is_heading() && before.len() != 1 {
            return Err("Continuous heading mode edits one exact heading block.".into());
        }
        let mut text = String::new();
        let mut marks = Vec::new();
        let mut soft_breaks = Vec::new();
        let mut line = 0;
        for (i, raw) in before.iter().enumerate() {
            if i > 0 {
                text.push('\n');
                line += 1;
            }
            let leaves = match choice.kind {
                RunKind::Paragraph => canonical_paragraph_leaves(raw),
                RunKind::Heading1 | RunKind::Heading2 | RunKind::Heading3 => {
                    canonical_heading_leaves(raw, choice.kind.node())
                }
            };
            for leaf in leaves.expect("checked canonical block") {
                let literal = leaf["text"].as_str().expect("checked text");
                let start = text.len();
                text.push_str(literal);
                for (key, mark) in &MARKS {
                    if leaf.get(key) == Some(&Value::Bool(true)) {
                        marks.push(MarkRange::new(start..text.len(), mark.clone()));
                    }
                }
                for _ in literal.bytes().filter(|b| *b == b'\n') {
                    line += 1;
                    soft_breaks.push(line);
                }
            }
        }
        let mut edit = TextEdit::new(text)
            .rich()
            .allow_marks(MARKS.iter().map(|(_, mark)| mark.clone()))
            .allow_blocks([Block::Paragraph])
            .with_input_budget(InputBudget::chars(MAX_RUN_BYTES));
        if choice.kind.is_heading() {
            // Rune Heading blocks deliberately strip explicit redundant Bold
            // ranges. Plate preserves those literal marks, so use a bounded
            // paragraph model for single-line input and retain the exact heading
            // node kind independently in the scoped replacement.
            edit.set_return_inserts_newline(false);
        }
        edit.set_marks(marks);
        edit.set_soft_breaks(soft_breaks);
        let baseline = encode(&edit, choice.kind)?;
        Ok(Self {
            parent: choice.parent,
            start: choice.start,
            kind: choice.kind,
            before,
            baseline,
            edit,
        })
    }
    pub(crate) fn label(&self) -> String {
        Choice {
            parent: self.parent.clone(),
            start: self.start,
            kind: self.kind,
            count: self.before.len(),
        }
        .label()
    }

    /// Exact no-op leaves even redundant equivalent runs byte-identical.
    /// For real edits, retain untouched canonical-equivalent root prefix and
    /// suffix blocks (including their original adjacent leaf segmentation).
    pub(crate) fn replacement(&self) -> Result<Vec<Value>, String> {
        let mut after = encode(&self.edit, self.kind)?;
        let prefix = self
            .baseline
            .iter()
            .zip(&after)
            .take_while(|(old, new)| old == new)
            .count();
        let suffix = self.baseline[prefix..]
            .iter()
            .rev()
            .zip(after[prefix..].iter().rev())
            .take_while(|(old, new)| old == new)
            .count();
        after[..prefix].clone_from_slice(&self.before[..prefix]);
        let end = after.len();
        after[end - suffix..].clone_from_slice(&self.before[self.before.len() - suffix..]);
        Ok(after)
    }

    /// Rune's generic length-limited field intentionally falls back to
    /// plain paste whenever any InputBudget is active. Keep that budget on
    /// the mounted field, but permit rich HTML on an isolated clone only
    /// after bounding the supplied clipboard forms. Restore the budget and
    /// validate the complete resulting Plate representation before replacing
    /// the local buffer. An invalid paste cannot consume its selection,
    /// alter the undo history, or silently lose the supported formatting.
    pub(crate) fn paste_html(&mut self, html: &str, plain: &str) -> Result<(), String> {
        if html.len() > MAX_CLIPBOARD_HTML_BYTES || plain.len() > MAX_RUN_BYTES {
            return Err("Rich clipboard exceeds the bounded private paragraph editor.".into());
        }
        if self.edit.is_composing() {
            return Err("Finish the private input composition before pasting rich text.".into());
        }
        // Inspect the native parser's supported model before the target's
        // mark/block allow-lists could silently down-convert known rich
        // content (links, colors, list/heading blocks, inline tokens).
        // External markup is already sanitized by Rune. If its literal
        // plain fallback disagrees with parsed text, refuse the ambiguous
        // rich paste rather than quietly normalizing away whitespace.
        let probe = TextEdit::from_html_with_color(html);
        encode(&probe, self.kind)?;
        if probe.text.is_empty() {
            return Err("Rich clipboard has no supported paragraph text to paste.".into());
        }
        if !plain.is_empty() && probe.text != plain.replace("\r\n", "\n") {
            return Err("Rich clipboard text differs from its plain representation; paste plain text explicitly instead.".into());
        }
        let mut candidate = self.edit.clone();
        candidate.set_input_budget(None);
        // The parsed text and any supplied plain fallback already agreed.
        // Supplying an empty fallback forces Rune to preserve even a
        // mark-free rich fragment's soft-break distinction.
        candidate.paste_html(html, "");
        candidate.set_input_budget(Some(InputBudget::chars(MAX_RUN_BYTES)));
        encode(&candidate, self.kind)?;
        self.edit = candidate;
        Ok(())
    }

    /// Crash snapshots retain the committed input model separately from the
    /// uncommitted preedit. An invalid/over-budget draft retains its literal
    /// text for review instead of silently losing it.
    pub(crate) fn recovery_text(&self) -> String {
        let mut edit = self.edit.clone();
        edit.cancel_composition();
        encode(&edit, self.kind)
            .map(|blocks| Value::Array(blocks).to_string())
            .unwrap_or_else(|_| self.edit.text.clone())
    }
}

/// Convert the native model directly into canonical Plate leaves. Hard
/// paragraph separators become root boundaries; soft breaks remain literal
/// LF in their paragraph. Marks are clipped to each paragraph and segmented
/// only at valid UTF-8 mark boundaries; unsupported native tokens are rejected.
fn encode(edit: &TextEdit, kind: RunKind) -> Result<Vec<Value>, String> {
    if edit.is_composing() {
        return Err("Finish the private input composition before keeping this edit.".into());
    }
    if edit.text.len() > MAX_RUN_BYTES
        || edit
            .text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
        || edit.text.bytes().filter(|b| *b == b'\n').count() >= MAX_RUN_LINES
        || edit.marks().len() > MAX_RUN_LEAVES * MARKS.len()
    {
        return Err(
            "Continuous text exceeds the bounded UTF-8 paragraph editor; undo or shorten it."
                .into(),
        );
    }
    if edit.blocks().iter().any(|b| *b != Block::Paragraph)
        || kind.is_heading() && (edit.blocks().len() != 1 || edit.text.contains('\n'))
    {
        return Err(if kind.is_heading() {
            "Heading editing is single-line; undo the block change or newline."
        } else {
            "Only native paragraph blocks are supported in this mode."
        }
        .into());
    }
    for range in edit.marks() {
        if range.start >= range.end
            || range.end > edit.text.len()
            || !edit.text.is_char_boundary(range.start)
            || !edit.text.is_char_boundary(range.end)
            || !MARKS.iter().any(|(_, mark)| *mark == range.mark)
        {
            return Err(
                "Unsupported native formatting or inline token; undo it before keeping.".into(),
            );
        }
    }
    let mut paragraphs: Vec<std::ops::Range<usize>> = Vec::new();
    for paragraph in edit.paragraphs() {
        if paragraph.soft_break
            && let Some(previous) = paragraphs.last_mut()
        {
            previous.end = paragraph.range.end;
        } else {
            paragraphs.push(paragraph.range);
        }
    }
    if kind.is_heading() && paragraphs.len() != 1 {
        return Err(
            "Heading editing accepts one heading; hard paragraph splits are refused.".into(),
        );
    }
    let mut blocks = Vec::new();
    let mut leaf_count = 0;
    for paragraph in paragraphs {
        if paragraph.len() > MAX_PARAGRAPH_BYTES {
            return Err("A paragraph exceeds the bounded 16 KiB native editing budget.".into());
        }
        let mut boundaries = vec![paragraph.start, paragraph.end];
        for mark in edit.marks() {
            if mark.start < paragraph.end && mark.end > paragraph.start {
                boundaries.push(mark.start.max(paragraph.start));
                boundaries.push(mark.end.min(paragraph.end));
            }
        }
        boundaries.sort_unstable();
        boundaries.dedup();
        let mut leaves = Vec::new();
        for pair in boundaries.windows(2) {
            let (start, end) = (pair[0], pair[1]);
            let mut leaf = json!({"text": &edit.text[start..end]});
            for (key, mark) in &MARKS {
                if edit
                    .marks()
                    .iter()
                    .any(|range| range.start <= start && range.end >= end && &range.mark == mark)
                {
                    leaf[*key] = Value::Bool(true);
                }
            }
            leaves.push(leaf);
        }
        if leaves.is_empty() {
            leaves.push(json!({"text": ""}));
        }
        leaf_count += leaves.len();
        if leaf_count > MAX_RUN_LEAVES {
            return Err("Too many formatted text runs; undo or simplify the formatting.".into());
        }
        blocks.push(json!({"type": kind.node(), "children": leaves}));
    }
    Ok(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_canonical_h2_retains_type_when_filled() {
        let raw = json!([{"type":"h2","children":[{"text":""}]}]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let choice = choices(&doc).unwrap().pop().unwrap();
        assert_eq!(choice.kind, RunKind::Heading2);
        let mut run = Run::open(&doc, choice).unwrap();
        assert_eq!(run.replacement().unwrap(), raw.as_array().unwrap().clone());
        run.edit.insert("New private heading");
        assert_eq!(
            run.replacement().unwrap(),
            vec![json!({"type":"h2","children":[{"text":"New private heading"}]})]
        );
    }

    #[test]
    fn canonical_h2_is_single_block_lossless_and_hard_split_is_refused() {
        let raw = json!([
            {"type":"h2","children":[{"text":"PRIVATE title ","bold":true},{"text":"β"}]},
            {"type":"p","children":[{"text":"untouched paragraph"}]},
            {"type":"h2","children":[{"text":"metadata barrier"}],"future":{"keep":true}},
            {"type":"column_group","metadata":{"keep":true},"children":[
                {"type":"column","width":"37%","children":[{"type":"h2","children":[{"text":"left heading"}]}]},
                {"type":"column","width":"63%","children":[{"type":"h2","children":[{"text":"right heading"}]}]}
            ]}
        ]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let choices = choices(&doc).unwrap();
        assert_eq!(choices[0].kind, RunKind::Heading2);
        assert_eq!(choices[0].start, 0);
        assert_eq!(choices[1].kind, RunKind::Paragraph);
        assert_eq!(choices[1].start, 1);
        assert!(choices.contains(&Choice {
            kind: RunKind::Heading2,
            parent: vec![],
            start: 0,
            count: 1
        }));
        assert!(choices.contains(&Choice {
            kind: RunKind::Heading2,
            parent: vec![3, 0],
            start: 0,
            count: 1
        }));
        assert!(choices.contains(&Choice {
            kind: RunKind::Heading2,
            parent: vec![3, 1],
            start: 0,
            count: 1
        }));
        let mut left = Run::open(
            &doc,
            Choice {
                kind: RunKind::Heading2,
                parent: vec![3, 0],
                start: 0,
                count: 1,
            },
        )
        .unwrap();
        assert_eq!(left.parent, [3, 0]);
        left.edit.set_caret(left.edit.text.len());
        left.edit.insert("!");
        assert_eq!(left.replacement().unwrap()[0]["type"], "h2");
        assert_eq!(
            left.replacement().unwrap()[0]["children"][0]["text"],
            "left heading!"
        );
        assert!(
            Run::open(
                &doc,
                Choice {
                    kind: RunKind::Heading2,
                    parent: vec![],
                    start: 2,
                    count: 1
                }
            )
            .is_err()
        );
        let mut run = Run::open(
            &doc,
            Choice {
                kind: RunKind::Heading2,
                parent: vec![],
                start: 0,
                count: 1,
            },
        )
        .unwrap();
        assert_eq!(run.edit.blocks(), &[Block::Paragraph]);
        assert_eq!(run.replacement().unwrap(), vec![raw[0].clone()]);
        run.edit.set_selection(0, run.edit.text.len());
        run.edit.toggle_mark(Mark::Italic);
        let changed = run.replacement().unwrap();
        assert_eq!(changed[0]["type"], "h2");
        assert_eq!(
            changed[0]["children"][0],
            json!({"text":"PRIVATE title ","bold":true,"italic":true})
        );
        assert_eq!(
            raw[1],
            json!({"type":"p","children":[{"text":"untouched paragraph"}]})
        );
        run.edit.undo();
        assert_eq!(run.replacement().unwrap(), vec![raw[0].clone()]);
        run.edit.redo();
        assert_eq!(run.replacement().unwrap()[0]["type"], "h2");

        let mut paste = Run::open(
            &doc,
            Choice {
                kind: RunKind::Heading2,
                parent: vec![],
                start: 0,
                count: 1,
            },
        )
        .unwrap();
        let paste_before = paste.edit.text.clone();
        assert!(
            paste
                .paste_html("<h2>One</h2><h2>Two</h2>", "One\nTwo")
                .is_err()
        );
        // Rune's H2 HTML parser can discard explicit redundant Bold; refuse
        // that block wrapper rather than accepting normalized markup.
        assert!(paste.paste_html("<h2><b>One</b></h2>", "One").is_err());
        assert_eq!(paste.edit.text, paste_before);

        // The UI uses a single-line field. The encoder is the final guard
        // if another operation introduces a hard split into the paragraph
        // input model: it must never convert the second block to a separate p.
        let mut split = Run::open(
            &doc,
            Choice {
                kind: RunKind::Heading2,
                parent: vec![],
                start: 0,
                count: 1,
            },
        )
        .unwrap();
        split.edit.set_caret(4);
        split.edit.insert("\n");
        assert!(split.replacement().is_err());
    }

    #[test]
    fn canonical_h1_h3_keep_exact_kind_marks_scope_and_single_line_guard() {
        let raw = json!([
            {"type":"h1","children":[{"text":"PRIVATE root ","bold":true},{"text":"title"}]},
            {"type":"h1","children":[{"text":"metadata barrier"}],"future":{"keep":true}},
            {"type":"column_group","metadata":{"keep":true},"children":[
                {"type":"column","width":"42%","children":[{"type":"h3","children":[{"text":"PRIVATE left"}]}]},
                {"type":"column","width":"58%","children":[{"type":"h2","children":[{"text":"untouched h2"}]}]}
            ]}
        ]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let all = choices(&doc).unwrap();
        let root = all
            .iter()
            .find(|c| c.parent.is_empty() && c.start == 0)
            .unwrap();
        assert_eq!(root.kind, RunKind::Heading1);
        assert!(
            all.iter()
                .any(|c| c.kind == RunKind::Heading3 && c.parent == [2, 0])
        );
        assert!(
            all.iter()
                .any(|c| c.kind == RunKind::Heading2 && c.parent == [2, 1])
        );
        assert!(!all.iter().any(|c| c.parent.is_empty() && c.start == 1));
        assert_eq!(root.key(), "continuous-run-h1-0");

        let mut run = Run::open(&doc, root.clone()).unwrap();
        assert_eq!(run.replacement().unwrap(), vec![raw[0].clone()]);
        run.edit.set_caret(run.edit.text.len());
        run.edit.insert("!");
        assert_eq!(run.replacement().unwrap()[0]["type"], "h1");
        run.edit.undo();
        assert_eq!(run.replacement().unwrap(), vec![raw[0].clone()]);
        run.edit.redo();
        assert_eq!(run.replacement().unwrap()[0]["type"], "h1");
        let split = Run::open(&doc, root.clone()).unwrap();
        let mut split = split;
        split.edit.set_caret(3);
        split.edit.insert("\n");
        assert!(split.replacement().is_err());

        let left_choice = all
            .into_iter()
            .find(|c| c.kind == RunKind::Heading3)
            .unwrap();
        let mut left = Run::open(&doc, left_choice).unwrap();
        left.edit.set_selection(0, left.edit.text.len());
        left.edit.toggle_mark(Mark::Italic);
        let changed = left.replacement().unwrap();
        assert_eq!(changed[0]["type"], "h3");
        assert_eq!(
            changed[0]["children"][0],
            json!({"text":"PRIVATE left","italic":true})
        );
        assert_eq!(raw[2]["metadata"], json!({"keep":true}));
        assert_eq!(raw[2]["children"][1]["children"][0]["type"], "h2");
    }

    #[test]
    fn canonical_h1_h3_clipboard_guards_keep_raw_type_marks_and_history() {
        for (node, kind) in [("h1", RunKind::Heading1), ("h3", RunKind::Heading3)] {
            let raw = json!([{
                "type": node,
                "children": [{"text": "Marked", "bold": true}, {"text": " end"}]
            }]);
            let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
            let choice = choices(&doc).unwrap().pop().unwrap();
            assert_eq!(choice.kind, kind);
            let mut run = Run::open(&doc, choice).unwrap();
            run.edit.set_caret(run.edit.text.len());
            run.paste_html("<p>pasted</p>", "pasted").unwrap();
            let pasted = run.replacement().unwrap();
            assert_eq!(pasted[0]["type"], node);
            assert_eq!(
                pasted[0]["children"],
                json!([{"text":"Marked","bold":true},{"text":" endpasted"}])
            );
            run.edit.undo();
            assert_eq!(run.replacement().unwrap(), raw.as_array().unwrap().clone());
            run.edit.redo();
            assert_eq!(run.replacement().unwrap(), pasted);

            let before_invalid = run.edit.clone();
            assert!(
                run.paste_html("<p>First</p><p>Second</p>", "First\nSecond")
                    .is_err()
            );
            assert_eq!(run.edit, before_invalid);
            assert!(
                run.paste_html(
                    &format!("<{node}>Heading wrapper</{node}>"),
                    "Heading wrapper"
                )
                .is_err()
            );
            assert_eq!(run.edit, before_invalid);
            assert!(
                run.paste_html(
                    &format!("<{node}>One</{node}><{node}>Two</{node}>"),
                    "One\nTwo"
                )
                .is_err()
            );
            assert_eq!(run.edit, before_invalid);

            run.edit.set_selection(0, run.edit.text.len());
            run.edit.insert("\nsecond line");
            assert!(run.replacement().is_err());
            // An invalid hard split cannot rewrite the accepted raw block or
            // consume history; undo returns to the exact H1/H3 clipboard result.
            run.edit.undo();
            assert_eq!(run.replacement().unwrap(), pasted);
            assert_eq!(doc.as_value(), &raw);
        }
    }

    #[test]
    fn exact_round_trip_false_empty_metadata_barriers_and_soft_breaks() {
        let raw = json!([
            {"type":"p","children":[{"text":"a","bold":true},{"text":"β\n","bold":true},{"text":"🦊","italic":true}]},
            {"type":"p","children":[{"text":""}]},
            {"type":"p","children":[{"text":"explicit false","underline":false}]},
            {"type":"p","children":[{"text":"","bold":true}]},
            {"type":"p","children":[{"text":"kept"}],"future":{"keep":true}},
            {"type":"p","children":[{"text":"tail"}]}
        ]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        assert_eq!(
            choices(&doc).unwrap(),
            [
                Choice {
                    kind: RunKind::Paragraph,
                    parent: vec![],
                    start: 0,
                    count: 2
                },
                Choice {
                    kind: RunKind::Paragraph,
                    parent: vec![],
                    start: 5,
                    count: 1
                }
            ]
        );
        let run = Run::open(
            &doc,
            Choice {
                kind: RunKind::Paragraph,
                parent: vec![],
                start: 0,
                count: 2,
            },
        )
        .unwrap();
        assert_eq!(run.edit.text, "aβ\n🦊\n");
        assert_eq!(run.edit.soft_breaks(), &[1]);
        assert_eq!(run.replacement().unwrap(), raw.as_array().unwrap()[..2]);
        assert!(
            Run::open(
                &doc,
                Choice {
                    kind: RunKind::Paragraph,
                    parent: vec![],
                    start: 0,
                    count: 3
                }
            )
            .is_err()
        );
    }

    #[test]
    fn nested_column_choices_never_cross_columns_or_enter_opaque_or_list_nodes() {
        let raw = json!([
            {"type":"p","children":[{"text":"root"}]},
            {"type":"column_group","metadata":{"group":"unchanged"},"children":[
                {"type":"column","width":"39%","children":[
                    {"type":"p","children":[{"text":"left α","bold":true}]},
                    {"type":"p","children":[{"text":"left β"}]},
                    {"type":"p","children":[{"text":"false barrier","bold":false}]},
                    {"type":"p","children":[{"text":"left after barrier"}]}
                ]},
                {"type":"column","width":"61%","children":[
                    {"type":"columnGroup","children":[
                        {"type":"column","width":"50%","children":[{"type":"p","children":[{"text":"nested"}]}]},
                        {"type":"column","width":"50%","children":[{"type":"p","children":[{"text":"nested other"}]}]}
                    ]},
                    {"type":"p","children":[{"text":"right"}]}
                ]}
            ]},
            {"type":"futureWidget","children":[{"type":"column_group","children":[
                {"type":"column","children":[{"type":"p","children":[{"text":"never enter opaque"}]}]}
            ]}]},
            {"type":"ul","children":[{"type":"li","children":[{"type":"lic","children":[{"text":"never enter list"}]}]}]}
        ]);
        let doc = RichNoteDocument::from_value(raw).unwrap();
        let choice = |parent: &[usize], start, count| Choice {
            kind: RunKind::Paragraph,
            parent: parent.to_vec(),
            start,
            count,
        };
        assert_eq!(
            choices(&doc).unwrap(),
            [
                choice(&[], 0, 1),
                choice(&[1, 0], 0, 2),
                choice(&[1, 0], 3, 1),
                choice(&[1, 1], 1, 1),
                choice(&[1, 1, 0, 0], 0, 1),
                choice(&[1, 1, 0, 1], 0, 1)
            ]
        );
        let left = Run::open(&doc, choice(&[1, 0], 0, 2)).unwrap();
        assert_eq!(left.edit.text, "left α\nleft β");
        assert_eq!(left.label(), "Block 2 / Column 1 / paragraphs 1–2");
        assert!(Run::open(&doc, choice(&[1, 0], 0, 3)).is_err());
        assert!(Run::open(&doc, choice(&[1, 9], 0, 1)).is_err());
        assert!(Run::open(&doc, choice(&[2, 0, 0], 0, 1)).is_err());
        assert!(Run::open(&doc, choice(&[3, 0], 0, 1)).is_err());
    }

    #[test]
    fn native_marks_cross_paragraphs_and_undo_preserves_raw_prefix() {
        let raw = json!([
            {"type":"p","children":[{"text":"a","bold":true},{"text":"b","bold":true}]},
            {"type":"p","children":[{"text":"βx"}]},
            {"type":"p","children":[{"text":"end"}]}
        ]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let mut run = Run::open(
            &doc,
            Choice {
                kind: RunKind::Paragraph,
                parent: vec![],
                start: 0,
                count: 3,
            },
        )
        .unwrap();
        run.edit.set_selection(3, 7); // both βx and the hard newline
        run.edit.toggle_mark(Mark::Italic);
        assert_eq!(
            run.replacement().unwrap(),
            json!([
                raw[0].clone(),
                {"type":"p","children":[{"text":"βx","italic":true}]},
                raw[2].clone()
            ])
            .as_array()
            .unwrap()
            .clone()
        );
        run.edit.undo();
        assert_eq!(run.replacement().unwrap(), raw.as_array().unwrap().clone());
        run.edit.redo();
        assert_ne!(run.replacement().unwrap(), raw.as_array().unwrap().clone());
    }

    #[test]
    fn budgeted_rich_paste_uses_exact_validated_candidate_and_rejects_oversized() {
        let raw = json!([{"type":"p","children":[{"text":"original"}]}]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let mut run = Run::open(
            &doc,
            Choice {
                kind: RunKind::Paragraph,
                parent: vec![],
                start: 0,
                count: 1,
            },
        )
        .unwrap();
        run.edit.set_selection(0, 8);
        run.paste_html(
            "<p><strong>First</strong></p><p><em>Second</em></p>",
            "First\nSecond",
        )
        .unwrap();
        assert_eq!(
            run.edit.input_budget(),
            Some(InputBudget::chars(MAX_RUN_BYTES))
        );
        assert_eq!(
            run.replacement().unwrap(),
            json!([
                {"type":"p","children":[{"text":"First","bold":true}]},
                {"type":"p","children":[{"text":"Second","italic":true}]}
            ])
            .as_array()
            .unwrap()
            .clone()
        );
        run.edit.undo();
        assert_eq!(run.replacement().unwrap(), raw.as_array().unwrap().clone());
        run.edit.redo();
        let before = run.edit.clone();
        let oversized = "x".repeat(MAX_PARAGRAPH_BYTES + 1);
        assert!(
            run.paste_html(&format!("<b>{oversized}</b>"), &oversized)
                .is_err()
        );
        assert_eq!(run.edit, before);
        assert!(
            run.paste_html(&"x".repeat(MAX_CLIPBOARD_HTML_BYTES + 1), "x")
                .is_err()
        );
        assert_eq!(run.edit, before);
        assert!(
            run.paste_html("<a href=\"https://example.invalid\">link</a>", "link")
                .is_err()
        );
        assert_eq!(run.edit, before);
        assert!(run.paste_html("<ul><li>item</li></ul>", "item").is_err());
        assert_eq!(run.edit, before);
        assert!(run.paste_html("<b>one</b>", "different").is_err());
        assert_eq!(run.edit, before);
        run.edit.undo();
        assert_eq!(run.replacement().unwrap(), raw.as_array().unwrap().clone());
        run.edit.set_selection(0, run.edit.text.len());
        run.paste_html("<p>line<br>second</p>", "line\nsecond")
            .unwrap();
        assert_eq!(
            run.replacement().unwrap(),
            json!([{"type":"p","children":[{"text":"line\nsecond"}]}])
                .as_array()
                .unwrap()
                .clone()
        );
    }
}
