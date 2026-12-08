//! Bounded lossless bridge from a strictly canonical private Plate paragraph
//! run to Rune's native rich text buffer. No HTML roundtrip of campaign data:
//! opaque nodes, unsupported metadata and non-canonical empty/false leaves
//! are barriers and never enter the editor. Existing leaf/structure controls
//! remain available for the rest of the document.

use crate::rich_note_structure::canonical_paragraph_leaves;
use crate::rich_notes::RichNoteDocument;
use rune::{Block, InputBudget, Mark, MarkRange, TextEdit};
use serde_json::{Value, json};

const MAX_ROOTS: usize = 4096;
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
pub(crate) struct Choice {
    pub start: usize,
    pub count: usize,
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

fn paragraph_bounds(value: &Value) -> Option<Bounds> {
    let leaves = canonical_paragraph_leaves(value)?;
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

/// Entire contiguous canonical runs only. An oversized run is not split into
/// adjacent artificial fields that could imply cross-field editing continuity.
pub(crate) fn choices(doc: &RichNoteDocument) -> Result<Vec<Choice>, String> {
    let roots = doc.as_value().as_array().ok_or("Invalid private note.")?;
    if roots.len() > MAX_ROOTS {
        return Err("Note exceeds the continuous editor bounds.".into());
    }
    let mut choices = Vec::new();
    let mut start = 0;
    let mut count = 0;
    let mut bounds = Bounds::default();
    for (index, raw) in roots.iter().enumerate() {
        if let Some(next) = paragraph_bounds(raw) {
            if count == 0 {
                start = index;
            }
            count += 1;
            bounds.include(next);
        } else {
            if count > 0 && bounds.fits() {
                choices.push(Choice { start, count });
            }
            count = 0;
            bounds = Bounds::default();
        }
    }
    if count > 0 && bounds.fits() {
        choices.push(Choice { start, count });
    }
    if choices.is_empty() {
        return Err(
            "No bounded canonical paragraph runs; existing fields retain this note unchanged."
                .into(),
        );
    }
    if choices.len() > 64 {
        return Err(
            "Too many separate paragraph runs for this editor; use the existing note fields."
                .into(),
        );
    }
    Ok(choices)
}

pub(crate) struct Run {
    pub start: usize,
    pub before: Vec<Value>,
    baseline: Vec<Value>,
    pub edit: TextEdit,
}
impl Run {
    pub(crate) fn open(doc: &RichNoteDocument, choice: Choice) -> Result<Self, String> {
        if !choices(doc)?.contains(&choice) {
            return Err("The chosen private paragraph run changed.".into());
        }
        let roots = doc.as_value().as_array().expect("checked note");
        let before = roots[choice.start..choice.start + choice.count].to_vec();
        let mut text = String::new();
        let mut marks = Vec::new();
        let mut soft_breaks = Vec::new();
        let mut line = 0;
        for (i, raw) in before.iter().enumerate() {
            if i > 0 {
                text.push('\n');
                line += 1;
            }
            for leaf in canonical_paragraph_leaves(raw).expect("checked paragraphs") {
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
        edit.set_marks(marks);
        edit.set_soft_breaks(soft_breaks);
        let baseline = encode(&edit)?;
        Ok(Self {
            start: choice.start,
            before,
            baseline,
            edit,
        })
    }

    /// Exact no-op leaves even redundant equivalent runs byte-identical.
    /// For real edits, retain untouched canonical-equivalent root prefix and
    /// suffix blocks (including their original adjacent leaf segmentation).
    pub(crate) fn replacement(&self) -> Result<Vec<Value>, String> {
        let mut after = encode(&self.edit)?;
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
        encode(&probe)?;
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
        encode(&candidate)?;
        self.edit = candidate;
        Ok(())
    }

    /// Crash snapshots retain the committed input model separately from the
    /// uncommitted preedit. An invalid/over-budget draft retains its literal
    /// text for review instead of silently losing it.
    pub(crate) fn recovery_text(&self) -> String {
        let mut edit = self.edit.clone();
        edit.cancel_composition();
        encode(&edit)
            .map(|blocks| Value::Array(blocks).to_string())
            .unwrap_or_else(|_| self.edit.text.clone())
    }
}

/// Convert the native model directly into canonical Plate leaves. Hard
/// paragraph separators become root boundaries; soft breaks remain literal
/// LF in their paragraph. Marks are clipped to each paragraph and segmented
/// only at valid UTF-8 mark boundaries; unsupported native tokens are rejected.
fn encode(edit: &TextEdit) -> Result<Vec<Value>, String> {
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
    if edit.blocks().iter().any(|b| *b != Block::Paragraph) {
        return Err("Only native paragraph blocks are supported in this mode.".into());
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
        blocks.push(json!({"type": "p", "children": leaves}));
    }
    Ok(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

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
            [Choice { start: 0, count: 2 }, Choice { start: 5, count: 1 }]
        );
        let run = Run::open(&doc, Choice { start: 0, count: 2 }).unwrap();
        assert_eq!(run.edit.text, "aβ\n🦊\n");
        assert_eq!(run.edit.soft_breaks(), &[1]);
        assert_eq!(run.replacement().unwrap(), raw.as_array().unwrap()[..2]);
        assert!(Run::open(&doc, Choice { start: 0, count: 3 }).is_err());
    }

    #[test]
    fn native_marks_cross_paragraphs_and_undo_preserves_raw_prefix() {
        let raw = json!([
            {"type":"p","children":[{"text":"a","bold":true},{"text":"b","bold":true}]},
            {"type":"p","children":[{"text":"βx"}]},
            {"type":"p","children":[{"text":"end"}]}
        ]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let mut run = Run::open(&doc, Choice { start: 0, count: 3 }).unwrap();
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
        let mut run = Run::open(&doc, Choice { start: 0, count: 1 }).unwrap();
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
