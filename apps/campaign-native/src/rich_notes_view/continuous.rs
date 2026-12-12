//! Bounded lossless bridge from strictly canonical private Plate paragraph/
//! quote runs and single H1/H2/H3 blocks in recognized root/column containers to Rune.
//! No HTML roundtrip of campaign data:
//! opaque nodes, unsupported metadata and non-canonical empty/false leaves
//! are barriers and never enter the editor. Existing leaf/structure controls
//! remain available for the rest of the document.

use crate::rich_note_structure::{
    canonical_heading_leaves, canonical_paragraph_leaves, canonical_quote_leaves,
    continuous_block_siblings,
};
use crate::rich_notes::RichNoteDocument;
use rune::{Block, InputBudget, Mark, MarkRange, TextEdit};
use serde_json::{Value, json};

const MAX_STRUCTURAL_NODES: usize = 4096;
const MAX_CHOICES: usize = 64;
const CHOICE_LIMIT_ERROR: &str =
    "Too many separate rich text runs for this editor; use the existing note fields.";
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
    MixedBody,
    Heading1,
    Heading2,
    Heading3,
}
impl RunKind {
    fn node(self) -> &'static str {
        match self {
            Self::Paragraph | Self::MixedBody => "p",
            Self::Heading1 => "h1",
            Self::Heading2 => "h2",
            Self::Heading3 => "h3",
        }
    }
    pub(crate) fn heading_level(self) -> Option<u8> {
        match self {
            Self::Paragraph | Self::MixedBody => None,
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
            RunKind::MixedBody => label.push_str(&format!(
                "paragraph/quote blocks {}–{}",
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
        let suffix = if self.kind == RunKind::MixedBody {
            "-body".to_string()
        } else {
            self.kind
                .heading_level()
                .map(|level| format!("-h{level}"))
                .unwrap_or_default()
        };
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

fn body_leaves(value: &Value) -> Option<(Block, &[Value])> {
    if let Some(leaves) = canonical_paragraph_leaves(value) {
        Some((Block::Paragraph, leaves))
    } else {
        Some((Block::Quote, canonical_quote_leaves(value)?))
    }
}

fn block_bounds(value: &Value, kind: RunKind) -> Option<Bounds> {
    let leaves = match kind {
        RunKind::Paragraph => canonical_paragraph_leaves(value)?,
        RunKind::MixedBody => body_leaves(value)?.1,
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
    if choices.len() >= MAX_CHOICES {
        return Err(CHOICE_LIMIT_ERROR.into());
    }
    choices.push(Choice {
        parent: parent.to_vec(),
        kind,
        start,
        count,
    });
    Ok(())
}
/// A mixed run must fit as one exact selection. If a quote made an
/// otherwise supported paragraph run exceed the aggregate limit, preserve
/// the old paragraph access by falling back only at actual block-kind
/// transitions (never arbitrary byte/paragraph-count truncation).
fn push_body_choices(
    choices: &mut Vec<Choice>,
    parent: &[usize],
    siblings: &[Value],
    start: usize,
    count: usize,
    includes_quote: bool,
    bounds: &Bounds,
) -> Result<(), String> {
    if count == 0 {
        return Ok(());
    }
    if bounds.fits() {
        let kind = if includes_quote {
            RunKind::MixedBody
        } else {
            RunKind::Paragraph
        };
        return push_choice(choices, parent, kind, start, count);
    }
    if !includes_quote {
        return Ok(());
    }
    let end = start + count;
    let mut first = start;
    while first < end {
        let block = body_leaves(&siblings[first])
            .expect("admitted body block")
            .0;
        let mut next = first;
        let mut sub_bounds = Bounds::default();
        while next < end
            && body_leaves(&siblings[next]).is_some_and(|(candidate, _)| candidate == block)
        {
            sub_bounds.include(
                block_bounds(&siblings[next], RunKind::MixedBody).expect("admitted body bounds"),
            );
            next += 1;
        }
        if sub_bounds.fits() {
            let kind = if block == Block::Quote {
                RunKind::MixedBody
            } else {
                RunKind::Paragraph
            };
            push_choice(choices, parent, kind, first, next - first)?;
        }
        first = next;
    }
    Ok(())
}

fn collect_choices(
    doc: &RichNoteDocument,
    parent: &[usize],
    remaining: &mut usize,
    choices: &mut Vec<Choice>,
    include_quotes: bool,
) -> Result<(), String> {
    let siblings = continuous_block_siblings(doc, parent)?;
    consume_nodes(remaining, siblings.len())?;
    let mut start = 0;
    let mut count = 0;
    let mut includes_quote = false;
    let mut bounds = Bounds::default();
    let admitted_body = if include_quotes {
        RunKind::MixedBody
    } else {
        RunKind::Paragraph
    };
    for (index, raw) in siblings.iter().enumerate() {
        if let Some(next) = block_bounds(raw, admitted_body) {
            if count == 0 {
                start = index;
            }
            count += 1;
            includes_quote |= raw["type"] == "blockquote";
            bounds.include(next);
        } else {
            push_body_choices(
                choices,
                parent,
                siblings,
                start,
                count,
                includes_quote,
                &bounds,
            )?;
            count = 0;
            includes_quote = false;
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
    push_body_choices(
        choices,
        parent,
        siblings,
        start,
        count,
        includes_quote,
        &bounds,
    )?;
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
            collect_choices(doc, &column_parent, remaining, choices, include_quotes)?;
        }
    }
    Ok(())
}

/// Entire contiguous canonical runs within one exact recognized block
/// container. Never cross a column boundary or split an oversized run.
pub(crate) fn choices(doc: &RichNoteDocument) -> Result<Vec<Choice>, String> {
    let mut choices = Vec::new();
    let mut remaining = MAX_STRUCTURAL_NODES;
    match collect_choices(doc, &[], &mut remaining, &mut choices, true) {
        Ok(()) => {}
        Err(error) if error == CHOICE_LIMIT_ERROR => {
            // Adding Quote support must not make an older valid paragraph/
            // heading choice disappear merely because the expanded bounded
            // list is too long. Retry the complete legacy collector without
            // quotes, not a truncated or accidentally reordered choice list.
            choices.clear();
            remaining = MAX_STRUCTURAL_NODES;
            collect_choices(doc, &[], &mut remaining, &mut choices, false)?;
        }
        Err(error) => return Err(error),
    }
    if choices.is_empty() {
        return Err(
            "No bounded canonical paragraph/quote or H1/H2/H3 runs; existing fields retain this note unchanged."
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
        let mut blocks = Vec::new();
        let mut line = 0;
        for (i, raw) in before.iter().enumerate() {
            if i > 0 {
                text.push('\n');
                line += 1;
            }
            // Rune headings normalize away explicit Bold, so the existing
            // single heading mode still uses the paragraph model. The mixed
            // body mode carries actual paragraph/quote kinds on each line.
            let (block, leaves) = match choice.kind {
                RunKind::Paragraph | RunKind::MixedBody => body_leaves(raw),
                RunKind::Heading1 | RunKind::Heading2 | RunKind::Heading3 => {
                    canonical_heading_leaves(raw, choice.kind.node())
                        .map(|leaves| (Block::Paragraph, leaves))
                }
            }
            .expect("checked canonical block");
            blocks.push(block);
            for leaf in leaves {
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
                    blocks.push(block);
                }
            }
        }
        let edit = TextEdit::new(text)
            .rich()
            .allow_marks(MARKS.iter().map(|(_, mark)| mark.clone()))
            .with_input_budget(InputBudget::chars(MAX_RUN_BYTES));
        let mut edit = if choice.kind.is_heading() {
            edit.allow_blocks([Block::Paragraph])
        } else {
            edit.allow_blocks([Block::Paragraph, Block::Quote])
        };
        if choice.kind.is_heading() {
            // Rune Heading blocks deliberately strip explicit redundant Bold
            // ranges. Plate preserves those literal marks, so use a bounded
            // paragraph model for single-line input and retain the exact heading
            // node kind independently in the scoped replacement.
            edit.set_return_inserts_newline(false);
        }
        edit.set_blocks(blocks);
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

    /// Explicit style change of the paragraphs touched by the native selection.
    /// Some soft-break selections require the whole stored Plate block; do
    /// not let a half-converted native soft line silently lose its block type.
    pub(crate) fn set_body_block(&mut self, block: Block) -> Result<(), String> {
        if self.kind.is_heading() || !matches!(block, Block::Paragraph | Block::Quote) {
            return Err("Choose Paragraph or Quote only in a private body run.".into());
        }
        if self.edit.is_composing() {
            return Err("Finish private input composition before changing block style.".into());
        }
        let paragraphs = self.edit.paragraphs();
        let mut blocks = self.edit.blocks().to_vec();
        if blocks.len() != paragraphs.len() {
            return Err(
                "The native paragraph model is unavailable; reopen the private editor.".into(),
            );
        }
        let (a, b) = self.edit.range();
        let line_of = |byte| {
            self.edit
                .text
                .as_bytes()
                .get(..byte)
                .map(|prefix| prefix.iter().filter(|&&c| c == b'\n').count())
                .ok_or("Invalid private selection boundary.")
        };
        let first = line_of(a)?;
        // Match Rune's ordinary hard-line endpoint rule: selection ending
        // immediately after a LF does not select the next independent block.
        // A trailing empty *soft* line is part of the same stored block and
        // is handled by complete byte coverage below.
        let last = line_of(
            if b > a && self.edit.text.as_bytes().get(b - 1) == Some(&b'\n') {
                b - 1
            } else {
                b
            },
        )?
        .max(first);
        let mut start = 0;
        while start < paragraphs.len() {
            let mut end = start + 1;
            while end < paragraphs.len() && paragraphs[end].soft_break {
                end += 1;
            }
            if first < end && last >= start && blocks[start..end].iter().any(|kind| *kind != block)
            {
                let all_lines = first <= start && last >= end - 1;
                // This fixes an exact whole quote such as "Quote\n" where
                // the final zero-byte soft line cannot be reached by Rune's
                // selected_line_range without losing the hard-block rule.
                let whole_block = a < b
                    && a <= paragraphs[start].range.start
                    && b >= paragraphs[end - 1].range.end;
                if !all_lines && !whole_block {
                    return Err(
                        "Select the whole soft-break paragraph or quote before changing its style."
                            .into(),
                    );
                }
                blocks[start..end].fill(block);
            }
            start = end;
        }
        if blocks.as_slice() == self.edit.blocks() {
            encode(&self.edit, self.kind)?;
            return Ok(());
        }
        let mut candidate = self.edit.clone();
        // set_blocks restores exact per-line kinds without altering selection.
        // The native undo group records their full changed metadata as one
        // operation, including the otherwise unreachable trailing soft line.
        candidate.undo_group(|edit| edit.set_blocks(blocks));
        encode(&candidate, self.kind)?;
        self.edit = candidate;
        Ok(())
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
        let source_blocks = encode(&probe, self.kind)?;
        if probe.text.is_empty() {
            return Err("Rich clipboard has no supported paragraph text to paste.".into());
        }
        if !plain.is_empty() && probe.text != plain.replace("\r\n", "\n") {
            return Err("Rich clipboard text differs from its plain representation; paste plain text explicitly instead.".into());
        }
        let whole_body = !self.kind.is_heading() && self.edit.range() == (0, self.edit.text.len());
        let mut candidate = self.edit.clone();
        candidate.set_input_budget(None);
        // The parsed text and any supplied plain fallback already agreed.
        // Supplying an empty fallback forces Rune to preserve even a
        // mark-free rich fragment's soft-break distinction.
        candidate.paste_html(html, "");
        candidate.set_input_budget(Some(InputBudget::chars(MAX_RUN_BYTES)));
        let pasted = encode(&candidate, self.kind)?;
        // Rune intentionally merges partial HTML fragments into retained
        // destination text using native boundary block style (interior blocks
        // retain their parsed type). This is not arbitrary HTML roundtrip
        // semantics. For an entire mixed-body replacement there is no
        // retained destination text to justify normalizing the parsed source
        // text, marks, soft breaks or block types; fail closed in that case.
        if whole_body && pasted != source_blocks {
            return Err("Rich paste would change the complete body fragment; select Paragraph or Quote explicitly, or paste plain text instead.".into());
        }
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
    if edit
        .blocks()
        .iter()
        .any(|b| *b != Block::Paragraph && (kind.is_heading() || *b != Block::Quote))
        || kind.is_heading() && (edit.blocks().len() != 1 || edit.text.contains('\n'))
    {
        return Err(if kind.is_heading() {
            "Heading editing is single-line; undo the block change or newline."
        } else {
            "Only native paragraph and quote blocks are supported in this mode."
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
    let mut paragraphs: Vec<(std::ops::Range<usize>, Block)> = Vec::new();
    for paragraph in edit.paragraphs() {
        if paragraph.soft_break
            && let Some((previous, block)) = paragraphs.last_mut()
        {
            if *block != paragraph.block {
                return Err("A soft-break paragraph or quote must retain one exact block style; select the whole block or undo the style change.".into());
            }
            previous.end = paragraph.range.end;
        } else {
            paragraphs.push((paragraph.range, paragraph.block));
        }
    }
    if kind.is_heading() && paragraphs.len() != 1 {
        return Err(
            "Heading editing accepts one heading; hard paragraph splits are refused.".into(),
        );
    }
    let mut blocks = Vec::new();
    let mut leaf_count = 0;
    for (paragraph, block) in paragraphs {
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
        let node = if kind.is_heading() {
            kind.node()
        } else if block == Block::Quote {
            "blockquote"
        } else {
            "p"
        };
        blocks.push(json!({"type": node, "children": leaves}));
    }
    Ok(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_rich_fragment_html_round_trips_supported_marks_and_boundaries() {
        let expected = json!([
            {"type":"p","children":[{"text":"α<&\"'","bold":true},{"text":"italic","italic":true},{"text":"soft\nbreak"}]},
            {"type":"p","children":[{"text":"second","code":true}]}
        ]);
        let html = String::from_utf8(
            crate::rich_note_structure::rich_fragment_html(expected.as_array().unwrap()).unwrap(),
        )
        .unwrap();
        let parsed = TextEdit::from_html_with_color(&html);
        assert_eq!(
            encode(&parsed, RunKind::Paragraph).unwrap().as_slice(),
            expected.as_array().unwrap().as_slice()
        );
    }

    #[test]
    fn continuous_mixed_body_choices_are_exact_and_preserve_barriers_and_soft_types() {
        let raw = json!([
            {"type":"p","children":[{"text":"Lead "},{"text":"α"}]},
            {"type":"blockquote","children":[{"text":"Quote β\ncontinued","bold":true}]},
            {"type":"h1","children":[{"text":"Separate heading","bold":true}]},
            {"type":"blockquote","children":[{"text":"false barrier","italic":false}]},
            {"type":"blockquote","children":[{"text":"","bold":true}]},
            {"type":"blockquote","children":[{"type":"p","children":[{"text":"nested unsupported"}]}]},
            {"type":"blockquote","children":[{"text":"metadata retained"}],"future":{"keep":true}},
            {"type":"futureWidget","children":[{"text":"opaque"}]},
            {"type":"column_group","future":true,"children":[
                {"type":"column","width":"40%","children":[
                    {"type":"p","children":[{"text":"Left"}]},
                    {"type":"blockquote","children":[{"text":"Left quote","underline":true}]}
                ]},
                {"type":"column","width":"60%","children":[
                    {"type":"p","children":[{"text":"Right isolated"}]}
                ]}
            ]},
            {"type":"blockquote","children":[{"text":""}]}
        ]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let all = choices(&doc).unwrap();
        let root = Choice {
            parent: vec![],
            kind: RunKind::MixedBody,
            start: 0,
            count: 2,
        };
        let left = Choice {
            parent: vec![8, 0],
            kind: RunKind::MixedBody,
            start: 0,
            count: 2,
        };
        assert_eq!(
            all,
            [
                root.clone(),
                Choice {
                    parent: vec![],
                    kind: RunKind::Heading1,
                    start: 2,
                    count: 1
                },
                Choice {
                    parent: vec![],
                    kind: RunKind::MixedBody,
                    start: 9,
                    count: 1
                },
                left.clone(),
                Choice {
                    parent: vec![8, 1],
                    kind: RunKind::Paragraph,
                    start: 0,
                    count: 1
                }
            ]
        );
        assert_eq!(root.key(), "continuous-run-body-0");
        assert_eq!(left.key(), "continuous-run-column-8-0-start-0-body");
        assert_eq!(
            Run::open(&doc, left).unwrap().replacement().unwrap(),
            raw[8]["children"][0]["children"]
                .as_array()
                .unwrap()
                .clone()
        );
        assert!(
            Run::open(
                &doc,
                Choice {
                    count: 3,
                    ..root.clone()
                }
            )
            .is_err()
        );
        let mut run = Run::open(&doc, root).unwrap();
        assert_eq!(run.edit.text, "Lead α\nQuote β\ncontinued");
        assert_eq!(
            run.edit.blocks(),
            &[Block::Paragraph, Block::Quote, Block::Quote]
        );
        assert_eq!(run.edit.soft_breaks(), &[2]);
        assert_eq!(run.replacement().unwrap(), raw.as_array().unwrap()[..2]);
        run.edit.set_caret("Lead α\nQuote β\n".len());
        let original = run.edit.clone();
        assert!(
            run.set_body_block(Block::Paragraph).is_err(),
            "half of a soft-break block must not normalize"
        );
        assert_eq!(run.edit, original);
        run.edit
            .set_selection("Lead α\n".len(), run.edit.text.len());
        run.set_body_block(Block::Paragraph).unwrap();
        let changed = run.replacement().unwrap();
        assert_eq!(changed[0], raw[0]);
        assert_eq!(
            changed[1],
            json!({"type":"p","children":[{"text":"Quote β\ncontinued","bold":true}]})
        );
        run.edit.undo();
        assert_eq!(run.replacement().unwrap(), raw.as_array().unwrap()[..2]);
        run.edit.redo();
        assert_eq!(run.replacement().unwrap(), changed);
        assert_eq!(doc.as_value(), &raw);
    }

    #[test]
    fn continuous_mixed_body_overbudget_keeps_prior_paragraph_run_access() {
        let paragraph = |value| json!({"type":"p","children":[{"text":value}]});
        let raw = json!([
            paragraph("a".repeat(16 * 1024)), paragraph("b".repeat(16 * 1024)), paragraph("c".repeat(16 * 1024)),
            {"type":"blockquote","children":[{"text":"q".repeat(16 * 1024)}]},
            paragraph("tail".into())
        ]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let all = choices(&doc).unwrap();
        assert_eq!(
            all,
            [
                Choice {
                    parent: vec![],
                    kind: RunKind::Paragraph,
                    start: 0,
                    count: 3
                },
                Choice {
                    parent: vec![],
                    kind: RunKind::MixedBody,
                    start: 3,
                    count: 1
                },
                Choice {
                    parent: vec![],
                    kind: RunKind::Paragraph,
                    start: 4,
                    count: 1
                }
            ]
        );
        assert!(
            Run::open(
                &doc,
                Choice {
                    parent: vec![],
                    kind: RunKind::MixedBody,
                    start: 0,
                    count: 5
                }
            )
            .is_err()
        );
        for choice in all {
            let expected =
                raw.as_array().unwrap()[choice.start..choice.start + choice.count].to_vec();
            assert_eq!(
                Run::open(&doc, choice).unwrap().replacement().unwrap(),
                expected
            );
        }
    }

    #[test]
    fn continuous_mixed_body_choice_cap_retries_complete_legacy_collector() {
        // 129 alternating nonempty blocks exceed both the mixed line and
        // fallback choice budget. The pre-Quote collector had exactly 64
        // eligible paragraph runs, and every one must remain discoverable.
        let raw = Value::Array(
            (0..129)
                .map(|index| {
                    let kind = if index % 2 == 0 { "blockquote" } else { "p" };
                    json!({"type": kind, "children": [{"text": format!("literal {index}")}]})
                })
                .collect(),
        );
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let all = choices(&doc).unwrap();
        let expected: Vec<_> = (1..129)
            .step_by(2)
            .map(|start| Choice {
                parent: vec![],
                kind: RunKind::Paragraph,
                start,
                count: 1,
            })
            .collect();
        assert_eq!(all, expected);
        assert_eq!(all.len(), MAX_CHOICES);
        assert!(
            Run::open(
                &doc,
                Choice {
                    kind: RunKind::MixedBody,
                    parent: vec![],
                    start: 0,
                    count: 1
                }
            )
            .is_err()
        );
        for choice in all {
            let expected = raw[choice.start].clone();
            assert_eq!(
                Run::open(&doc, choice).unwrap().replacement().unwrap(),
                [expected]
            );
        }
    }

    #[test]
    fn continuous_mixed_body_whole_trailing_soft_line_styles_once_but_hard_neighbor_isolated() {
        let raw = json!([
            {"type":"blockquote","children":[{"text":"Quote\n","bold":true}]}
        ]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let mut run = Run::open(&doc, choices(&doc).unwrap().pop().unwrap()).unwrap();
        assert_eq!(run.edit.blocks(), &[Block::Quote, Block::Quote]);
        assert_eq!(run.edit.soft_breaks(), &[1]);
        run.edit.set_selection(0, 5);
        let before_partial = run.edit.clone();
        assert!(run.set_body_block(Block::Paragraph).is_err());
        assert_eq!(run.edit, before_partial);
        run.edit.set_selection(0, run.edit.text.len());
        let select = run.edit.range();
        run.set_body_block(Block::Paragraph).unwrap();
        assert_eq!(run.edit.range(), select);
        assert_eq!(run.edit.blocks(), &[Block::Paragraph, Block::Paragraph]);
        assert_eq!(run.edit.soft_breaks(), &[1]);
        let changed = vec![json!({"type":"p","children":[{"text":"Quote\n","bold":true}]})];
        assert_eq!(run.replacement().unwrap(), changed);
        // Reapplying same type is a true no-op, not an extra history step.
        run.set_body_block(Block::Paragraph).unwrap();
        run.edit.undo();
        assert_eq!(run.edit.range(), select);
        assert_eq!(run.replacement().unwrap(), raw.as_array().unwrap().clone());
        run.edit.redo();
        assert_eq!(run.replacement().unwrap(), changed);

        let raw = json!([
            {"type":"p","children":[{"text":"Body"}]},
            {"type":"p","children":[{"text":""}]}
        ]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let mut run = Run::open(&doc, choices(&doc).unwrap().pop().unwrap()).unwrap();
        run.edit.set_selection(0, run.edit.text.len());
        // Identical bytes to a trailing soft LF are not equivalent geometry:
        // an empty independent hard paragraph is not selected by its prior LF.
        run.set_body_block(Block::Quote).unwrap();
        assert!(run.edit.soft_breaks().is_empty());
        assert_eq!(
            run.replacement().unwrap(),
            [
                json!({"type":"blockquote","children":[{"text":"Body"}]}),
                raw[1].clone()
            ]
        );
    }

    #[test]
    fn continuous_mixed_body_partial_external_html_merges_into_retained_boundary_style() {
        let raw = json!([{"type":"p","children":[{"text":"before  after"}]}]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let mut run = Run::open(&doc, choices(&doc).unwrap().pop().unwrap()).unwrap();
        run.edit.set_caret("before ".len());
        run.paste_html("<blockquote><em>inside</em></blockquote>", "inside")
            .unwrap();
        assert_eq!(run.edit.blocks(), &[Block::Paragraph]);
        // The pasted quote is merged into a retained destination paragraph;
        // its inline mark remains, and no new block boundary is inferred.
        assert_eq!(
            run.replacement().unwrap(),
            [
                json!({"type":"p","children":[{"text":"before "},{"text":"inside","italic":true},{"text":" after"}]})
            ]
        );
        run.edit.undo();
        assert_eq!(run.replacement().unwrap(), raw.as_array().unwrap().clone());
    }

    #[test]
    fn continuous_mixed_body_clipboard_styles_and_rejection_are_atomic() {
        let raw = json!([{"type":"p","children":[{"text":"original"}]}]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let mut run = Run::open(&doc, choices(&doc).unwrap().pop().unwrap()).unwrap();
        assert_eq!(
            run.kind,
            RunKind::Paragraph,
            "legacy pure paragraph choice stays stable"
        );
        run.edit.set_selection(0, run.edit.text.len());
        run.paste_html(
            "<p><strong>First</strong></p><blockquote><em>Second</em></blockquote>",
            "First\nSecond",
        )
        .unwrap();
        let pasted = vec![
            json!({"type":"p","children":[{"text":"First","bold":true}]}),
            json!({"type":"blockquote","children":[{"text":"Second","italic":true}]}),
        ];
        assert_eq!(run.replacement().unwrap(), pasted);
        assert_eq!(
            run.edit.input_budget(),
            Some(InputBudget::chars(MAX_RUN_BYTES))
        );
        let before = run.edit.clone();
        assert!(
            run.paste_html("<h2><b>heading</b></h2>", "heading")
                .is_err()
        );
        assert_eq!(run.edit, before);
        assert!(run.paste_html("<ul><li>list</li></ul>", "list").is_err());
        assert_eq!(run.edit, before);
        assert!(
            run.paste_html("<blockquote>mismatched</blockquote>", "different")
                .is_err()
        );
        assert_eq!(run.edit, before);
        assert!(run.set_body_block(Block::Heading(2)).is_err());
        assert_eq!(run.edit, before);
        run.edit.undo();
        assert_eq!(run.replacement().unwrap(), raw.as_array().unwrap().clone());
        run.edit.redo();
        assert_eq!(run.replacement().unwrap(), pasted);
        run.edit.set_selection(0, run.edit.text.len());
        run.set_body_block(Block::Quote).unwrap();
        let quoted = run.replacement().unwrap();
        assert!(quoted.iter().all(|v| v["type"] == "blockquote"));
        // Full replacement of a Quote destination by Paragraph HTML must
        // not silently inherit the previous Quote style.
        let before = run.edit.clone();
        assert!(
            run.paste_html("<p>Plain replacement</p>", "Plain replacement")
                .is_err()
        );
        assert_eq!(run.edit, before);
        assert_eq!(run.replacement().unwrap(), quoted);
        run.set_body_block(Block::Paragraph).unwrap();
        assert!(run.replacement().unwrap().iter().all(|v| v["type"] == "p"));
    }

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
