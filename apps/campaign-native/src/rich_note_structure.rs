//! Local, bounded structural operations over the original Plate JSON tree.
//! Only explicitly selected sibling nodes are changed. Opaque elements,
//! media, captions, column metadata and unsupported descendants are never
//! reconstructed. No operation commits a record or contacts the host.
//!
//! The UI materializes its current text candidate before calling this
//! helper and retains the separate accepted document. A guard belongs to
//! one local structure epoch, one exact path and one exact raw candidate.
//! After a structural edit the UI remaps/rebuilds mounted field paths and
//! rejects callbacks carrying the obsolete epoch.

use crate::rich_notes::{DisplayWidth, NotePath, PathStep, RichNoteDocument};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, VecDeque},
    io::{self, Write},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

const MAX_DOCUMENT_BYTES: usize = 16 * 1024 * 1024;
const MAX_DOCUMENT_VALUES: usize = 128 * 1024;
const MAX_JSON_DEPTH: usize = 128;
const MAX_PATH_DEPTH: usize = 64;
const MAX_CREATED_PATHS: usize = 4096;
const MAX_HISTORY_BYTES: usize = 24 * 1024 * 1024;
const MAX_HISTORY_ENTRIES: usize = 32;
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

fn epoch() -> u64 {
    NEXT_EPOCH.fetch_add(1, Ordering::Relaxed)
}

type Indices = Vec<usize>;
type Fingerprint = [u8; 32];
type CreatedPaths = BTreeSet<Indices>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NewBlock {
    Paragraph,
    Heading(u8),
    Quote,
    BulletedList,
    NumberedList,
    /// Canonical Plate layout plugin: two empty root columns at equal widths.
    TwoColumns,
    /// Only a direct item of an accepted classic ul/ol list.
    ListItem,
}
impl NewBlock {
    fn value(self) -> Result<Value, String> {
        let text = || json!([{"text":""}]);
        let item = || json!({"type":"li","children":[{"type":"lic","children":text()}]});
        Ok(match self {
            Self::Paragraph => json!({"type":"p","children":text()}),
            Self::Heading(n @ 1..=6) => json!({"type":format!("h{n}"),"children":text()}),
            Self::Heading(_) => return Err("Heading level must be 1–6.".into()),
            Self::Quote => json!({"type":"blockquote","children":text()}),
            Self::BulletedList => json!({"type":"ul","children":[item()]}),
            Self::NumberedList => json!({"type":"ol","children":[item()]}),
            Self::TwoColumns => json!({"type":"column_group","children":[
                {"type":"column","width":"50%","children":[{"type":"p","children":text()}]},
                {"type":"column","width":"50%","children":[{"type":"p","children":text()}]}
            ]}),
            Self::ListItem => item(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    InsertBefore(NewBlock),
    InsertAfter(NewBlock),
    /// Change a simple text block's paragraph/heading/quote style only.
    /// No wrap/unwrap of lists or metadata-bearing blocks.
    SetTextBlock(NewBlock),
    /// Final sibling index in the same parent, after removing the source.
    Move {
        to_index: usize,
    },
    /// New safe blocks may be removed without a second confirmation;
    /// removing an accepted safe block requires explicit confirmation.
    /// Opaque/media/column or metadata-bearing blocks cannot be removed
    /// through this initial helper, even if confirmed.
    Remove {
        confirmed_existing: bool,
    },
    /// A separately confirmed exact recognized private image block.
    RemoveImage {
        confirmed: bool,
    },
    SetImageWidth(ImageWidth),
    SetColumnRatio {
        left_percent: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImageWidth {
    Auto,
    Percent(u8),
    Pixels(u16),
}
impl ImageWidth {
    fn value(self) -> Result<Option<Value>, String> {
        match self {
            Self::Auto => Ok(None),
            Self::Percent(value @ 1..=100) => Ok(Some(json!(format!("{value}%")))),
            Self::Pixels(value @ 1..=700) => Ok(Some(json!(value))),
            _ => Err("Image width must be auto, 1–100%, or 1–700px.".into()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum WidthControl {
    Image { current: String },
    TwoColumns { left: String, right: String },
}
impl WidthControl {
    pub(crate) fn parse(&self, input: &str) -> Result<Action, String> {
        let input = input.trim();
        match self {
            Self::Image { .. } => {
                let width = if input.eq_ignore_ascii_case("auto") {
                    ImageWidth::Auto
                } else if let Some(percent) = input.strip_suffix('%') {
                    ImageWidth::Percent(
                        percent
                            .parse()
                            .map_err(|_| "Enter a whole image width percent.")?,
                    )
                } else if let Some(px) = input.strip_suffix("px") {
                    ImageWidth::Pixels(
                        px.parse()
                            .map_err(|_| "Enter a whole image width in pixels.")?,
                    )
                } else {
                    return Err("Enter auto, 1–100%, or 1–700px (including the unit).".into());
                };
                width.value()?;
                Ok(Action::SetImageWidth(width))
            }
            Self::TwoColumns { .. } => {
                let left = input
                    .strip_suffix('%')
                    .unwrap_or(input)
                    .parse::<u8>()
                    .map_err(|_| "Enter a whole left-column percent.")?;
                if !(5..=95).contains(&left) {
                    return Err(
                        "Left column must be 5–95%; the right column gets the remainder.".into(),
                    );
                }
                Ok(Action::SetColumnRatio { left_percent: left })
            }
        }
    }
}

/// Explicit formatting only; raw unknown marks are never interpreted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    Code,
}
impl Mark {
    fn key(self) -> &'static str {
        match self {
            Self::Bold => "bold",
            Self::Italic => "italic",
            Self::Underline => "underline",
            Self::Strikethrough => "strikethrough",
            Self::Code => "code",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarkRange {
    /// Explicit whole-field formatting, including an empty editable leaf.
    EntireLeaf,
    /// Exact UTF-8 byte boundaries from the focused Rune text field.
    Selection { start: usize, end: usize },
}
#[derive(Clone, Debug)]
pub(crate) struct MarkGuard {
    epoch: u64,
    path: NotePath,
    expected: Arc<Value>,
    document: Fingerprint,
}
impl MarkGuard {
    pub(crate) fn epoch(&self) -> u64 {
        self.epoch
    }
    pub(crate) fn path(&self) -> &NotePath {
        &self.path
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InsertKind {
    RootBlock,
    ColumnBlock,
    ListItem,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Removal {
    Unavailable,
    NewSafe,
    ConfirmAccepted,
    ConfirmImage,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SelectionInfo {
    pub index: usize,
    pub siblings: usize,
    pub insertion: InsertKind,
    pub removal: Removal,
    pub text_style: bool,
    pub label: String,
    pub width: Option<WidthControl>,
}
#[derive(Clone, Debug)]
pub(crate) struct Guard {
    epoch: u64,
    path: NotePath,
    expected: Arc<Value>,
    document: Fingerprint,
}
impl Guard {
    pub(crate) fn epoch(&self) -> u64 {
        self.epoch
    }
    pub(crate) fn path(&self) -> &NotePath {
        &self.path
    }
}

/// Explicit collapsed caret in one canonical paragraph's concatenated literal
/// leaves. `parent` is an exact recognized block container; ranges never cross
/// sibling containers or infer endpoints from flattened multi-node selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RangeEndpoint {
    pub parent: Vec<usize>,
    pub index: usize,
    pub byte: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RangeGuard {
    epoch: u64,
    document: Fingerprint,
    start: RangeEndpoint,
    end: RangeEndpoint,
    before: Arc<Vec<Value>>,
    removed: String,
}
impl RangeGuard {
    pub(crate) fn removed(&self) -> &str {
        &self.removed
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RangeKind {
    Paste,
    Delete,
    Cut,
}
enum RangeReplacement<'a> {
    Paste(&'a str),
    Rich(&'a [Value]),
    Delete,
}
impl RangeReplacement<'_> {
    fn kind(&self) -> RangeKind {
        match self {
            Self::Paste(_) | Self::Rich(_) => RangeKind::Paste,
            Self::Delete => RangeKind::Delete,
        }
    }
}
#[derive(Clone, Debug)]
pub(crate) struct RangePlan {
    kind: RangeKind,
    guard: RangeGuard,
    after: Arc<Vec<Value>>,
    result: String,
    cut_fragment: Option<Arc<Vec<u8>>>,
}
impl RangePlan {
    pub(crate) fn kind(&self) -> RangeKind {
        self.kind
    }
    pub(crate) fn removed(&self) -> &str {
        self.guard.removed()
    }
    pub(crate) fn result(&self) -> &str {
        &self.result
    }
    pub(crate) fn guard(&self) -> &RangeGuard {
        &self.guard
    }
    pub(crate) fn cut_fragment(&self) -> Option<&[u8]> {
        self.cut_fragment.as_deref().map(Vec::as_slice)
    }
}
const MAX_RANGE_PARAGRAPHS: usize = 128;
const MAX_RANGE_BYTES: usize = 64 * 1024;
const MAX_RANGE_LEAVES: usize = 1024;
const MAX_RANGE_ROOTS: usize = 4096;
const MAX_REPLACEMENT_BYTES: usize = 16 * 1024;
const MAX_REPLACEMENT_PARAGRAPHS: usize = 32;

pub(crate) fn validate_range_replacement(value: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > MAX_REPLACEMENT_BYTES
        || value.split('\n').count() > MAX_REPLACEMENT_PARAGRAPHS
        || value
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        return Err("Paste nonempty UTF-8 plain text, at most 16 KiB and 32 LF-separated paragraphs; no other control characters.".into());
    }
    Ok(())
}
/// Clipboard MIME text can use transport CRLF (GTK emits it even when
/// its source is LF). Convert those pairs before review; bare CR and all
/// other unsupported controls still fail the exact replacement validator.
pub(crate) fn decode_range_clipboard(bytes: Vec<u8>) -> Result<(String, bool), String> {
    if bytes.len() > MAX_REPLACEMENT_BYTES {
        return Err("Clipboard exceeds the bounded 16 KiB plain-text payload.".into());
    }
    let text = String::from_utf8(bytes).map_err(|_| "Clipboard plain text is not valid UTF-8.")?;
    let normalized = text.contains("\r\n");
    let text = if normalized {
        text.replace("\r\n", "\n")
    } else {
        text
    };
    validate_range_replacement(&text)?;
    Ok((text, normalized))
}
#[derive(Debug)]
pub(crate) struct Change {
    pub document: RichNoteDocument,
    pub focus: NotePath,
    pub changed: bool,
    pub epoch: u64,
}

/// Bounded streaming serialization: hash the complete raw value without
/// allocating its JSON string. The hash is a stale-document guard, not
/// authentication. The selected subtree is also compared as exact Value.
struct CountHash {
    bytes: usize,
    hash: Sha256,
}
impl Write for CountHash {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.bytes = self
            .bytes
            .checked_add(bytes.len())
            .filter(|size| *size <= MAX_DOCUMENT_BYTES)
            .ok_or_else(|| {
                io::Error::other("Structure candidate exceeds the 16 MiB local limit")
            })?;
        self.hash.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn fingerprint(value: &Value) -> Result<(Fingerprint, usize), String> {
    // Check value/depth bounds before recursively cloning or serializing.
    // The original over-budget document is still retained by its owner.
    let mut stack = vec![(value, 0usize)];
    let mut visited = 0usize;
    while let Some((node, depth)) = stack.pop() {
        visited += 1;
        if depth > MAX_JSON_DEPTH || visited > MAX_DOCUMENT_VALUES {
            return Err("Structure candidate exceeds the local depth or value limit.".into());
        }
        let count = match node {
            Value::Array(values) => values.len(),
            Value::Object(values) => values.len(),
            _ => 0,
        };
        if visited
            .checked_add(stack.len())
            .and_then(|n| n.checked_add(count))
            .is_none_or(|n| n > MAX_DOCUMENT_VALUES)
        {
            return Err("Structure candidate exceeds the local value limit.".into());
        }
        match node {
            Value::Array(values) => stack.extend(values.iter().map(|v| (v, depth + 1))),
            Value::Object(values) => stack.extend(values.values().map(|v| (v, depth + 1))),
            _ => {}
        }
    }
    let mut writer = CountHash {
        bytes: 0,
        hash: Sha256::new(),
    };
    serde_json::to_writer(&mut writer, value).map_err(|e| e.to_string())?;
    // Serialized size plus conservative per-Value allocation cost for retained history.
    Ok((writer.hash.finalize().into(), writer.bytes + visited * 128))
}

fn indices(path: &NotePath) -> Result<Indices, String> {
    if path.steps.len() >= MAX_PATH_DEPTH {
        return Err("Structural path is too deep.".into());
    }
    let mut result = vec![path.root];
    for step in &path.steps {
        match step {
            PathStep::Child(index) => result.push(*index),
            PathStep::Caption(_) => {
                return Err("Captions are text fields, not structural siblings.".into());
            }
        }
    }
    Ok(result)
}

fn note_path(path: &[usize]) -> NotePath {
    let mut path = path.iter();
    let root = *path.next().expect("nonempty structural node path");
    NotePath {
        root,
        steps: path.map(|index| PathStep::Child(*index)).collect(),
    }
}
fn node_kind(value: &Value) -> Option<&str> {
    value.get("type").and_then(Value::as_str)
}

/// Store only width fields in local inverse history, never duplicate an
/// embedded raster, caption, unknown metadata, or an entire column subtree.
#[derive(Debug, Clone, PartialEq, Eq)]
enum WidthSnapshot {
    Image(Option<Value>),
    TwoColumns([Option<Value>; 2]),
}
fn checked_width(node: &Value) -> Option<Option<Value>> {
    let Some(raw) = node.get("width") else {
        return Some(None);
    };
    if raw.as_str().is_some_and(|s| s.len() > 32) {
        return None;
    }
    DisplayWidth::from_value(Some(raw))?;
    Some(Some(raw.clone()))
}
fn width_snapshot(raw: &Value) -> Option<WidthSnapshot> {
    if crate::note_image_authoring::removable_image(raw) {
        return Some(WidthSnapshot::Image(checked_width(raw)?));
    }
    if raw.get("text").is_some() || !matches!(node_kind(raw), Some("column_group" | "columnGroup"))
    {
        return None;
    }
    let columns = raw.get("children")?.as_array()?;
    let [left, right] = columns.as_slice() else {
        return None;
    };
    for column in [left, right] {
        if node_kind(column) != Some("column")
            || column.get("text").is_some()
            || column.get("children")?.as_array()?.is_empty()
        {
            return None;
        }
    }
    Some(WidthSnapshot::TwoColumns([
        checked_width(left)?,
        checked_width(right)?,
    ]))
}
fn width_label(width: &Option<Value>) -> String {
    match width {
        None => "auto".into(),
        Some(raw) => raw
            .as_str()
            .map_or_else(|| format!("{raw}px"), str::to_owned),
    }
}
impl WidthSnapshot {
    fn control(&self) -> WidthControl {
        match self {
            Self::Image(width) => WidthControl::Image {
                current: width_label(width),
            },
            Self::TwoColumns([left, right]) => WidthControl::TwoColumns {
                left: width_label(left),
                right: width_label(right),
            },
        }
    }
    fn changed(&self, action: Action) -> Result<Self, String> {
        match (self, action) {
            (Self::Image(_), Action::SetImageWidth(width)) => Ok(Self::Image(width.value()?)),
            (
                Self::TwoColumns(_),
                Action::SetColumnRatio {
                    left_percent: left @ 5..=95,
                },
            ) => Ok(Self::TwoColumns([
                Some(json!(format!("{left}%"))),
                Some(json!(format!("{}%", 100 - left))),
            ])),
            _ => Err("Width control does not match this exact supported block or ratio.".into()),
        }
    }
    fn install(&self, raw: &mut Value) -> Result<(), String> {
        fn set(node: &mut Value, width: &Option<Value>) -> Result<(), String> {
            let object = node
                .as_object_mut()
                .ok_or("Width block is no longer an object.")?;
            if let Some(width) = width {
                object.insert("width".into(), width.clone());
            } else {
                object.remove("width");
            }
            Ok(())
        }
        match self {
            Self::Image(width) => set(raw, width),
            Self::TwoColumns(widths) => {
                let columns = raw
                    .get_mut("children")
                    .and_then(Value::as_array_mut)
                    .ok_or("Column group changed.")?;
                if columns.len() != 2 {
                    return Err("Exact two-column group changed.".into());
                }
                for (column, width) in columns.iter_mut().zip(widths) {
                    set(column, width)?;
                }
                Ok(())
            }
        }
    }
    fn retained_bytes(&self) -> Result<usize, String> {
        let values: &[Option<Value>] = match self {
            Self::Image(width) => std::slice::from_ref(width),
            Self::TwoColumns(widths) => widths,
        };
        values.iter().flatten().try_fold(0usize, |bytes, value| {
            bytes
                .checked_add(fingerprint(value)?.1)
                .ok_or_else(|| "Width history budget exceeded.".into())
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Container {
    Blocks,
    Columns,
    ListItems,
}

/// The permitted structural routes are root document blocks, the block
/// children of an explicitly recognized column, and direct classic list
/// items. A column group's membership/widths are not editable here. No path
/// traverses an opaque element, inline link, media void child or list leaf.
fn siblings<'a>(
    document: &'a Value,
    parent: &[usize],
) -> Result<(&'a Vec<Value>, Container), String> {
    let mut siblings = document
        .as_array()
        .filter(|nodes| !nodes.is_empty())
        .ok_or("Expected a nonempty Plate document.")?;
    let mut kind = Container::Blocks;
    for index in parent {
        let node = siblings
            .get(*index)
            .ok_or("Structural parent is unavailable.")?;
        if node.get("text").is_some() {
            return Err("Text leaves are not structural containers.".into());
        }
        kind = match (kind, node_kind(node)) {
            (Container::Blocks, Some("column_group" | "columnGroup")) => Container::Columns,
            (Container::Columns, Some("column")) => Container::Blocks,
            (Container::Blocks, Some("ul" | "ol")) => Container::ListItems,
            _ => return Err("Structural path enters an unsupported or opaque container.".into()),
        };
        siblings = node
            .get("children")
            .and_then(Value::as_array)
            .filter(|nodes| !nodes.is_empty())
            .ok_or("Structural parent has no supported children.")?;
    }
    if kind == Container::Columns {
        return Err("Column membership and widths are retained unchanged.".into());
    }
    Ok((siblings, kind))
}

/// Only called after `siblings` validated the identical raw document path.
fn siblings_mut<'a>(
    document: &'a mut Value,
    parent: &[usize],
) -> Result<&'a mut Vec<Value>, String> {
    siblings(document, parent)?;
    let mut nodes = document.as_array_mut().ok_or("Expected Plate document.")?;
    for index in parent {
        nodes = nodes
            .get_mut(*index)
            .and_then(|n| n.get_mut("children"))
            .and_then(Value::as_array_mut)
            .ok_or("Structural parent disappeared.")?;
    }
    Ok(nodes)
}

/// Continuous text runs use the same recognized block-container traversal
/// as existing structural editing. Only root or a chain of recognized
/// column-group/column children is admissible, never an opaque element or
/// a classic list's item/leaf container.
pub(crate) fn continuous_block_siblings<'a>(
    document: &'a RichNoteDocument,
    parent: &[usize],
) -> Result<&'a [Value], String> {
    let (nodes, kind) = siblings(document.as_value(), parent)?;
    if kind != Container::Blocks {
        return Err("Continuous text requires a recognized block container.".into());
    }
    Ok(nodes.as_slice())
}

fn split_node(path: &[usize]) -> Result<(&[usize], usize), String> {
    let (index, parent) = path.split_last().ok_or("Missing structural node path.")?;
    Ok((parent, *index))
}

fn simple_leaf(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("text").is_some_and(Value::is_string)
            && object.iter().all(|(key, v)| {
                key == "text"
                    || (matches!(
                        key.as_str(),
                        "bold" | "italic" | "underline" | "strikethrough" | "code"
                    ) && v.is_boolean())
            })
    })
}
fn exact_element<'a>(value: &'a Value, kind: &str) -> Option<&'a Vec<Value>> {
    let object = value.as_object()?;
    if object.len() != 2 || node_kind(value) != Some(kind) {
        return None;
    }
    object
        .get("children")?
        .as_array()
        .filter(|children| !children.is_empty())
}
/// Canonical root paragraph whose only leaf metadata consists of understood
/// boolean text marks. Copy mode never crosses an opaque node or mark.
pub(crate) fn canonical_paragraph_leaves(value: &Value) -> Option<&[Value]> {
    let leaves = exact_element(value, "p")?;
    leaves.iter().all(simple_leaf).then_some(leaves.as_slice())
}
/// Canonical direct text quote accepted by the bounded continuous body editor.
/// Nested or metadata-bearing quote elements stay outside this projection.
pub(crate) fn canonical_quote_leaves(value: &Value) -> Option<&[Value]> {
    let leaves = exact_element(value, "blockquote")?;
    leaves.iter().all(simple_leaf).then_some(leaves.as_slice())
}
/// Canonical heading block accepted by the bounded continuous heading editor.
pub(crate) fn canonical_heading_leaves<'a>(value: &'a Value, heading: &str) -> Option<&'a [Value]> {
    if !matches!(heading, "h1" | "h2" | "h3") {
        return None;
    }
    let leaves = exact_element(value, heading)?;
    leaves.iter().all(simple_leaf).then_some(leaves.as_slice())
}
/// A narrow mutation subset of copyable paragraphs: every direct leaf
/// is nonempty so boundary offsets cannot silently consume empty marked
/// leaves. Refuse opaque metadata and preserve each surviving raw leaf.
fn range_paragraph(value: &Value) -> Result<(&[Value], String), String> {
    let leaves = canonical_paragraph_leaves(value)
        .ok_or("Range crosses an unsupported or metadata-bearing paragraph.")?;
    let mut text = String::new();
    if leaves.len() > MAX_RANGE_LEAVES {
        return Err("Range exceeds the bounded direct text leaf limit.".into());
    }
    for leaf in leaves {
        let literal = leaf["text"].as_str().expect("canonical leaf");
        if literal.is_empty()
            || literal.len() > MAX_REPLACEMENT_BYTES.saturating_sub(text.len())
            || literal
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
        {
            return Err("Range contains empty marked leaves, unsupported controls or an oversized paragraph.".into());
        }
        text.push_str(literal);
    }
    if text.trim().is_empty() {
        return Err("Whitespace-only paragraphs are barriers to replacement.".into());
    }
    Ok((leaves, text))
}
fn retained_prefix(leaves: &[Value], at: usize) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    let mut remaining = at;
    for leaf in leaves {
        let literal = leaf["text"].as_str().expect("canonical leaf");
        if remaining >= literal.len() {
            out.push(leaf.clone());
            remaining -= literal.len();
        } else if remaining > 0 {
            let prefix = literal
                .get(..remaining)
                .ok_or("Start caret is not a UTF-8 boundary.")?;
            let mut kept = leaf.clone();
            kept["text"] = json!(prefix);
            out.push(kept);
            remaining = 0;
            break;
        } else {
            break;
        }
    }
    if remaining != 0 {
        return Err("Start caret is outside the paragraph.".into());
    }
    Ok(out)
}
fn retained_suffix(leaves: &[Value], at: usize) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    let mut remaining = at;
    for leaf in leaves {
        let literal = leaf["text"].as_str().expect("canonical leaf");
        if remaining >= literal.len() {
            remaining -= literal.len();
        } else if remaining > 0 {
            let suffix = literal
                .get(remaining..)
                .ok_or("End caret is not a UTF-8 boundary.")?;
            let mut kept = leaf.clone();
            kept["text"] = json!(suffix);
            out.push(kept);
            remaining = 0;
        } else {
            out.push(leaf.clone());
        }
    }
    if remaining != 0 {
        return Err("End caret is outside the paragraph.".into());
    }
    Ok(out)
}
/// Private application-specific clipboard format; no HTML interpretation.
pub(crate) const RICH_RANGE_MIME: &str = "application/x-campaign-private-note-fragment+json";
const MAX_RICH_FRAGMENT_BYTES: usize = 128 * 1024;

fn validate_rich_fragment(blocks: &[Value]) -> Result<String, String> {
    if blocks.is_empty() || blocks.len() > MAX_REPLACEMENT_PARAGRAPHS {
        return Err("Rich clipboard requires 1–32 canonical paragraphs.".into());
    }
    let mut leaf_count = 0usize;
    for block in blocks {
        let leaves = canonical_paragraph_leaves(block)
            .ok_or("Rich clipboard contains unsupported or metadata-bearing blocks or marks.")?;
        leaf_count += leaves.len();
        if leaf_count > MAX_RANGE_LEAVES
            || leaves.iter().any(|leaf| {
                leaf["text"].as_str().unwrap().is_empty()
                    && (leaves.len() != 1 || leaf.as_object().unwrap().len() != 1)
            })
        {
            return Err("Rich clipboard contains too many leaves or ambiguous empty marks.".into());
        }
    }
    let literal = range_result_text(blocks);
    validate_range_replacement(&literal)?;
    if serde_json::to_vec(blocks).map_err(|e| e.to_string())?.len() > MAX_RICH_FRAGMENT_BYTES {
        return Err("Rich clipboard exceeds the bounded fragment budget.".into());
    }
    Ok(literal)
}

pub(crate) fn decode_rich_fragment(bytes: Vec<u8>) -> Result<(Vec<Value>, String), String> {
    if bytes.len() > MAX_RICH_FRAGMENT_BYTES {
        return Err("Rich clipboard exceeds the bounded fragment budget.".into());
    }
    let blocks: Vec<Value> =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid private rich clipboard JSON.")?;
    // Only accept the exact canonical encoding emitted by our native copy
    // action. In particular a duplicate JSON object key must not collapse.
    if serde_json::to_vec(&blocks).map_err(|e| e.to_string())? != bytes {
        return Err("Rich clipboard JSON is not in exact canonical native format.".into());
    }
    let text = validate_rich_fragment(&blocks)?;
    Ok((blocks, text))
}

/// Deterministic interoperable projection for a validated native rich range.
/// The exact private JSON format remains authoritative; HTML is omitted when
/// explicit-false marks or normalization-sensitive whitespace would be lost
/// by a standard HTML paste.
pub(crate) fn rich_fragment_html(blocks: &[Value]) -> Option<Vec<u8>> {
    validate_rich_fragment(blocks).ok()?;
    if blocks.iter().any(|block| {
        canonical_paragraph_leaves(block).is_none_or(|leaves| {
            let mut paragraph = String::new();
            for leaf in leaves {
                let Some(text) = leaf["text"].as_str() else {
                    return true;
                };
                if leaf.as_object().is_some_and(|object| {
                    object.iter().any(|(key, value)| {
                        key != "text" && value.as_bool() == Some(false)
                    })
                }) || (text.contains('\n') && leaf.as_object().is_some_and(|object| {
                    // HTML <br> imports as an unmarked soft break, even
                    // inside an inline style tag. Preserve marked newlines
                    // exactly in the private MIME; omit the lossy projection.
                    object.iter().any(|(key, value)| key != "text" && value.as_bool() == Some(true))
                })) || text.chars().any(|character| character.is_control() && character != '\n')
                    // Leading/trailing spaces at a leaf boundary can be
                    // normalized away when HTML consumers reopen inline tags.
                    || text.starts_with(' ')
                    || text.ends_with(' ')
                    || text.contains("  ")
                    || text
                        .split('\n')
                        .any(|line| line.starts_with(' ') || line.ends_with(' '))
                {
                    return true;
                }
                paragraph.push_str(text);
            }
            paragraph
                .split('\n')
                .any(|line| line.starts_with(' ') || line.ends_with(' ') || line.contains("  "))
        })
    }) {
        return None;
    }

    fn escape(text: &str, html: &mut String) {
        for character in text.chars() {
            match character {
                '&' => html.push_str("&amp;"),
                '<' => html.push_str("&lt;"),
                '>' => html.push_str("&gt;"),
                '"' => html.push_str("&quot;"),
                '\'' => html.push_str("&#39;"),
                '\n' => html.push_str("<br>"),
                _ => html.push(character),
            }
        }
    }

    let mut html = String::new();
    for block in blocks {
        html.push_str("<p>");
        for leaf in canonical_paragraph_leaves(block)? {
            let marks = [
                ("bold", "strong"),
                ("italic", "em"),
                ("underline", "u"),
                ("strikethrough", "s"),
                ("code", "code"),
            ];
            let active: Vec<_> = marks
                .iter()
                .filter(|(mark, _)| leaf[*mark].as_bool() == Some(true))
                .map(|(_, tag)| *tag)
                .collect();
            for tag in &active {
                html.push('<');
                html.push_str(tag);
                html.push('>');
            }
            escape(leaf["text"].as_str()?, &mut html);
            for tag in active.iter().rev() {
                html.push_str("</");
                html.push_str(tag);
                html.push('>');
            }
        }
        html.push_str("</p>");
        if html.len() > MAX_RICH_FRAGMENT_BYTES {
            return None;
        }
    }
    Some(html.into_bytes())
}

pub(crate) fn rich_fragment_html_from_bytes(bytes: &[u8]) -> Option<Vec<u8>> {
    let (blocks, _) = decode_rich_fragment(bytes.to_vec()).ok()?;
    rich_fragment_html(&blocks)
}

fn range_after(
    guard: &RangeGuard,
    replacement: RangeReplacement<'_>,
) -> Result<Vec<Value>, String> {
    // Empty clipboard text is never deletion. Only this explicit typed
    // deletion path may merge the surviving boundary leaves without insertion.
    let inserted = match replacement {
        RangeReplacement::Paste(text) => {
            validate_range_replacement(text)?;
            text.split('\n')
                .map(|line| {
                    if line.is_empty() {
                        vec![]
                    } else {
                        vec![json!({"text":line})]
                    }
                })
                .collect::<Vec<_>>()
        }
        RangeReplacement::Rich(blocks) => {
            validate_rich_fragment(blocks)?;
            blocks
                .iter()
                .map(|block| {
                    canonical_paragraph_leaves(block)
                        .expect("validated")
                        .iter()
                        .filter(|leaf| !leaf["text"].as_str().unwrap().is_empty())
                        .cloned()
                        .collect()
                })
                .collect()
        }
        RangeReplacement::Delete => vec![vec![]],
    };
    let (first, _) = range_paragraph(guard.before.first().ok_or("Range unavailable.")?)?;
    let (last, _) = range_paragraph(guard.before.last().ok_or("Range unavailable.")?)?;
    let prefix = retained_prefix(first, guard.start.byte)?;
    let suffix = retained_suffix(last, guard.end.byte)?;
    let count = inserted.len();
    let mut result = Vec::new();
    for (i, line) in inserted.into_iter().enumerate() {
        let mut leaves = if i == 0 { prefix.clone() } else { Vec::new() };
        leaves.extend(line);
        if i + 1 == count {
            leaves.extend(suffix.iter().cloned());
        }
        if leaves.is_empty() {
            leaves.push(json!({"text":""}));
        }
        result.push(json!({"type":"p","children":leaves}));
    }
    Ok(result)
}
fn range_result_text(paragraphs: &[Value]) -> String {
    paragraphs
        .iter()
        .map(|p| {
            p["children"]
                .as_array()
                .expect("new canonical p")
                .iter()
                .map(|l| l["text"].as_str().expect("new canonical leaf"))
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn simple_item(value: &Value) -> bool {
    let Some(children) = exact_element(value, "li") else {
        return false;
    };
    children.len() == 1
        && exact_element(&children[0], "lic").is_some_and(|leaves| leaves.iter().all(simple_leaf))
}
fn text_style_kind(block: NewBlock) -> Result<String, String> {
    match block {
        NewBlock::Paragraph => Ok("p".into()),
        NewBlock::Heading(n @ 1..=6) => Ok(format!("h{n}")),
        NewBlock::Quote => Ok("blockquote".into()),
        _ => Err("Choose a paragraph, heading (1–6), or quote.".into()),
    }
}
fn style_editable(value: &Value, container: Container) -> bool {
    container == Container::Blocks
        && node_kind(value).is_some_and(|kind| {
            matches!(
                kind,
                "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote"
            ) && exact_element(value, kind).is_some_and(|leaves| leaves.iter().all(simple_leaf))
        })
}

fn safe_block(value: &Value, container: Container) -> bool {
    match container {
        Container::ListItems => simple_item(value),
        Container::Columns => false,
        Container::Blocks => {
            let Some(kind) = node_kind(value) else {
                return false;
            };
            match kind {
                "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" => {
                    exact_element(value, kind).is_some_and(|leaves| {
                        leaves.iter().all(simple_leaf)
                            || (kind == "p"
                                && leaves.len() == 1
                                && crate::note_mentions::parse(&leaves[0]).is_some())
                    })
                }
                "ul" | "ol" => {
                    exact_element(value, kind).is_some_and(|items| items.iter().all(simple_item))
                }
                _ => false,
            }
        }
    }
}

// Formatting targets only actual editable leaves exposed by RichNoteDocument.
// The last step selects a leaf within a recognized parent's children/caption
// array. Exact digest and raw equality are checked before mutable traversal.
fn leaf_siblings<'a>(
    document: &'a Value,
    path: &NotePath,
) -> Result<(&'a Vec<Value>, usize), String> {
    if path.steps.len() >= MAX_PATH_DEPTH {
        return Err("Formatting path is too deep.".into());
    }
    let (last, parents) = path
        .steps
        .split_last()
        .ok_or("Root text leaves cannot be structurally formatted.")?;
    let mut node = document
        .as_array()
        .and_then(|a| a.get(path.root))
        .ok_or("Formatting root unavailable.")?;
    for step in parents {
        let (key, i) = match step {
            PathStep::Child(i) => ("children", *i),
            PathStep::Caption(i) => ("caption", *i),
        };
        node = node
            .get(key)
            .and_then(Value::as_array)
            .and_then(|a| a.get(i))
            .ok_or("Formatting parent unavailable.")?;
    }
    let (key, index) = match last {
        PathStep::Child(i) => ("children", *i),
        PathStep::Caption(i) => ("caption", *i),
    };
    let leaves = node
        .get(key)
        .and_then(Value::as_array)
        .ok_or("Formatting leaf array unavailable.")?;
    Ok((leaves, index))
}
fn leaf_siblings_mut<'a>(
    document: &'a mut Value,
    path: &NotePath,
) -> Result<(&'a mut Vec<Value>, usize), String> {
    leaf_siblings(document, path)?;
    let (last, parents) = path
        .steps
        .split_last()
        .ok_or("Root text leaves cannot be structurally formatted.")?;
    let mut node = document
        .as_array_mut()
        .and_then(|a| a.get_mut(path.root))
        .ok_or("Formatting root unavailable.")?;
    for step in parents {
        let (key, i) = match step {
            PathStep::Child(i) => ("children", *i),
            PathStep::Caption(i) => ("caption", *i),
        };
        node = node
            .get_mut(key)
            .and_then(Value::as_array_mut)
            .and_then(|a| a.get_mut(i))
            .ok_or("Formatting parent unavailable.")?;
    }
    let (key, index) = match last {
        PathStep::Child(i) => ("children", *i),
        PathStep::Caption(i) => ("caption", *i),
    };
    Ok((
        node.get_mut(key)
            .and_then(Value::as_array_mut)
            .ok_or("Formatting leaf array unavailable.")?,
        index,
    ))
}
fn offset_leaf(path: &NotePath, offset: usize) -> NotePath {
    let mut path = path.clone();
    match path.steps.last_mut().expect("validated leaf path") {
        PathStep::Child(i) | PathStep::Caption(i) => *i += offset,
    }
    path
}
fn apply_mark(
    raw: &Value,
    mark: Mark,
    enabled: bool,
    range: MarkRange,
) -> Result<Option<(Vec<Value>, usize)>, String> {
    let object = raw.as_object().ok_or("Invalid editable text leaf.")?;
    let text = object
        .get("text")
        .and_then(Value::as_str)
        .ok_or("Invalid editable text leaf.")?;
    let current = match object.get(mark.key()) {
        None => false,
        Some(v) => v
            .as_bool()
            .ok_or("Existing mark uses an unknown representation; preserve it.")?,
    };
    let (start, end) = match range {
        MarkRange::EntireLeaf => (0, text.len()),
        MarkRange::Selection { start, end } => {
            if start >= end
                || end > text.len()
                || !text.is_char_boundary(start)
                || !text.is_char_boundary(end)
            {
                return Err(
                    "Choose a nonempty valid UTF-8 selection within one text field.".into(),
                );
            }
            (start, end)
        }
    };
    if current == enabled {
        return Ok(None);
    }
    let whole = start == 0 && end == text.len();
    // Copying unknown leaf metadata into multiple fragments could duplicate
    // identities or unknown editor semantics. Whole-leaf marks preserve it;
    // partial splits are restricted to exact known marks/text objects.
    if !whole && !simple_leaf(raw) {
        return Err("Partial formatting of metadata-bearing leaves is unavailable; select the whole leaf to preserve opaque properties.".into());
    }
    let segment = |value: &str, selected: bool| {
        let mut leaf = raw.clone();
        leaf["text"] = json!(value);
        if selected {
            leaf[mark.key()] = json!(enabled);
        }
        leaf
    };
    let mut after = vec![];
    if start > 0 {
        after.push(segment(&text[..start], false));
    }
    let focus = after.len();
    after.push(segment(&text[start..end], true));
    if end < text.len() {
        after.push(segment(&text[end..], false));
    }
    Ok(Some((after, focus)))
}

#[derive(Clone, Debug)]
enum Patch {
    Insert {
        parent: Indices,
        index: usize,
        node: Arc<Value>,
    },
    Remove {
        parent: Indices,
        index: usize,
        node: Arc<Value>,
    },
    Move {
        parent: Indices,
        from: usize,
        to: usize,
    },
    ReplaceBlock {
        parent: Indices,
        index: usize,
        before: Arc<Value>,
        after: Arc<Value>,
    },
    ReplaceBlockRange {
        parent: Indices,
        index: usize,
        before: Arc<Vec<Value>>,
        after: Arc<Vec<Value>>,
    },
    WidthFields {
        parent: Indices,
        index: usize,
        before: WidthSnapshot,
        after: WidthSnapshot,
    },
    MarkLeaf {
        path: NotePath,
        before: Arc<Value>,
        after: Arc<Vec<Value>>,
        focus_offset: usize,
    },
}
impl Patch {
    fn node_path(parent: &[usize], index: usize) -> NotePath {
        let mut path = parent.to_vec();
        path.push(index);
        note_path(&path)
    }
    fn apply(&self, document: &mut Value, forward: bool) -> Result<NotePath, String> {
        match self {
            Self::Insert {
                parent,
                index,
                node,
            }
            | Self::Remove {
                parent,
                index,
                node,
            } => {
                let insertion = matches!(self, Self::Insert { .. }) == forward;
                let siblings = siblings_mut(document, parent)?;
                if insertion {
                    if *index > siblings.len() {
                        return Err("Insertion position is unavailable.".into());
                    }
                    siblings.insert(*index, node.as_ref().clone());
                    Ok(Self::node_path(parent, *index))
                } else {
                    if siblings.len() <= 1 || siblings.get(*index) != Some(node.as_ref()) {
                        return Err("Removal target differs or would empty its container.".into());
                    }
                    siblings.remove(*index);
                    Ok(Self::node_path(parent, (*index).min(siblings.len() - 1)))
                }
            }
            Self::Move { parent, from, to } => {
                let (from, to) = if forward { (*from, *to) } else { (*to, *from) };
                let siblings = siblings_mut(document, parent)?;
                if from >= siblings.len() || to >= siblings.len() {
                    return Err("Move position is unavailable.".into());
                }
                let raw = siblings.remove(from);
                siblings.insert(to, raw);
                Ok(Self::node_path(parent, to))
            }
            Self::ReplaceBlock {
                parent,
                index,
                before,
                after,
            } => {
                let (expected, replacement) = if forward {
                    (before, after)
                } else {
                    (after, before)
                };
                let nodes = siblings_mut(document, parent)?;
                let node = nodes
                    .get_mut(*index)
                    .filter(|node| *node == expected.as_ref())
                    .ok_or("Text block changed.")?;
                *node = replacement.as_ref().clone();
                Ok(Self::node_path(parent, *index))
            }
            Self::ReplaceBlockRange {
                parent,
                index,
                before,
                after,
            } => {
                let (expected, replacement) = if forward {
                    (before, after)
                } else {
                    (after, before)
                };
                // The exact validated parent remains a block container on
                // both replay directions; neither column membership nor
                // metadata is reconstructed.
                let (_, kind) = siblings(document, parent)?;
                if kind != Container::Blocks {
                    return Err("Replacement range is not in a block container.".into());
                }
                let nodes = siblings_mut(document, parent)?;
                let end = index
                    .checked_add(expected.len())
                    .ok_or("Range exceeds block container bounds.")?;
                if expected.is_empty()
                    || replacement.is_empty()
                    || nodes.get(*index..end) != Some(expected.as_slice())
                {
                    return Err("Exact replacement paragraph range changed.".into());
                }
                nodes.splice(*index..end, replacement.iter().cloned());
                Ok(Self::node_path(parent, *index))
            }
            Self::WidthFields {
                parent,
                index,
                before,
                after,
            } => {
                let (expected, replacement) = if forward {
                    (before, after)
                } else {
                    (after, before)
                };
                let (_, kind) = siblings(document, parent)?;
                if kind != Container::Blocks {
                    return Err("Private width target is not in a block container.".into());
                }
                let raw = siblings_mut(document, parent)?
                    .get_mut(*index)
                    .ok_or("Private width target is unavailable.")?;
                if width_snapshot(raw).as_ref() != Some(expected) {
                    return Err("Exact private width target or values changed.".into());
                }
                replacement.install(raw)?;
                Ok(Self::node_path(parent, *index))
            }
            Self::MarkLeaf {
                path,
                before,
                after,
                focus_offset,
            } => {
                let (leaves, index) = leaf_siblings_mut(document, path)?;
                if forward {
                    if leaves.get(index) != Some(before.as_ref()) {
                        return Err("Formatting leaf changed.".into());
                    }
                    leaves.splice(index..index + 1, after.iter().cloned());
                    Ok(offset_leaf(path, *focus_offset))
                } else {
                    let end = index
                        .checked_add(after.len())
                        .ok_or("Formatting leaf range exceeds bounds.")?;
                    if leaves.get(index..end) != Some(after.as_slice()) {
                        return Err("Formatted leaves changed; cannot undo.".into());
                    }
                    leaves.splice(index..end, [before.as_ref().clone()]);
                    Ok(path.clone())
                }
            }
        }
    }
    fn parent(&self) -> &[usize] {
        match self {
            Self::Insert { parent, .. }
            | Self::Remove { parent, .. }
            | Self::Move { parent, .. }
            | Self::ReplaceBlock { parent, .. }
            | Self::ReplaceBlockRange { parent, .. }
            | Self::WidthFields { parent, .. } => parent,
            Self::MarkLeaf { .. } => &[],
        }
    }
    fn path_index(&self, index: usize) -> Option<usize> {
        match self {
            Self::Insert { index: at, .. } => Some(if index >= *at { index + 1 } else { index }),
            Self::Remove { index: at, .. } => {
                if index == *at {
                    None
                } else {
                    Some(if index > *at { index - 1 } else { index })
                }
            }
            Self::Move { from, to, .. } => {
                if index == *from {
                    Some(*to)
                } else if from < to && index > *from && index <= *to {
                    Some(index - 1)
                } else if to < from && index >= *to && index < *from {
                    Some(index + 1)
                } else {
                    Some(index)
                }
            }
            Self::ReplaceBlockRange {
                index: at,
                before,
                after,
                ..
            } => {
                if index < *at {
                    Some(index)
                } else if index < at + before.len() {
                    None
                } else {
                    Some(index - before.len() + after.len())
                }
            }
            Self::MarkLeaf { .. } | Self::ReplaceBlock { .. } | Self::WidthFields { .. } => {
                Some(index)
            }
        }
    }
    fn remap_created(&self, created: &CreatedPaths) -> Result<CreatedPaths, String> {
        if matches!(
            self,
            Self::MarkLeaf { .. } | Self::ReplaceBlock { .. } | Self::WidthFields { .. }
        ) {
            return Ok(created.clone());
        }
        let parent = self.parent();
        let mut out = CreatedPaths::new();
        for path in created {
            if path.len() > parent.len() && path.starts_with(parent) {
                let index = path[parent.len()];
                if let Some(index) = self.path_index(index) {
                    let mut path = path.clone();
                    path[parent.len()] = index;
                    out.insert(path);
                }
            } else {
                out.insert(path.clone());
            }
        }
        if let Self::Insert { parent, index, .. } = self {
            let mut path = parent.clone();
            path.push(*index);
            out.insert(path);
        }
        if out.len() > MAX_CREATED_PATHS {
            return Err("Too many newly staged structural nodes; apply or discard first.".into());
        }
        Ok(out)
    }
    fn retained_bytes(&self) -> Result<usize, String> {
        if let Self::WidthFields {
            parent,
            before,
            after,
            ..
        } = self
        {
            return before
                .retained_bytes()?
                .checked_add(after.retained_bytes()?)
                .and_then(|n| n.checked_add(std::mem::size_of_val(parent.as_slice()) + 128))
                .ok_or("Width history budget exceeded.".into());
        }
        if let Self::ReplaceBlockRange {
            parent,
            before,
            after,
            ..
        } = self
        {
            let mut bytes = 128usize + std::mem::size_of_val(parent.as_slice());
            for node in before.iter().chain(after.iter()) {
                bytes = bytes
                    .checked_add(fingerprint(node)?.1)
                    .ok_or("Range history budget exceeded.")?;
            }
            return Ok(bytes);
        }
        if let Self::MarkLeaf {
            path,
            before,
            after,
            ..
        } = self
        {
            let mut bytes = fingerprint(before.as_ref())?.1
                + std::mem::size_of_val(path.steps.as_slice())
                + 128;
            for leaf in after.iter() {
                bytes = bytes
                    .checked_add(fingerprint(leaf)?.1)
                    .ok_or("Formatting history budget exceeded.")?;
            }
            return Ok(bytes);
        }
        if let Self::ReplaceBlock {
            parent,
            before,
            after,
            ..
        } = self
        {
            return fingerprint(before.as_ref())?
                .1
                .checked_add(fingerprint(after.as_ref())?.1)
                .and_then(|n| n.checked_add(std::mem::size_of_val(parent.as_slice()) + 128))
                .ok_or("Text block history budget exceeded.".into());
        }
        let node = match self {
            Self::Insert { node, .. } | Self::Remove { node, .. } => Some(node.as_ref()),
            _ => None,
        };
        Ok(match node {
            Some(node) => fingerprint(node)?.1,
            None => 0,
        } + std::mem::size_of_val(self.parent())
            + 128)
    }
}

#[derive(Debug)]
struct HistoryEntry {
    patch: Patch,
    before: Fingerprint,
    after: Fingerprint,
    created_before: CreatedPaths,
    created_after: CreatedPaths,
    bytes: usize,
}
fn path_set_bytes(paths: &CreatedPaths) -> usize {
    paths
        .iter()
        .map(|p| 64 + p.len() * std::mem::size_of::<usize>())
        .sum()
}

/// Per-note local history. The owning editor must call reset only after an
/// acknowledged replacement/discard, not as a substitute for submitting
/// local edits. Undo checks the whole current candidate digest before
/// applying an inverse; later text/structural edits are never overwritten
/// silently. A later text edit must be undone first in its field.
pub(crate) struct StructureHistory {
    epoch: u64,
    created: CreatedPaths,
    // Newly-created status is only valid for this exact materialized tree.
    // A caller that materializes later external text patches must re-confirm
    // removal; an out-of-band structural replacement cannot inherit a new path.
    bound: Option<Fingerprint>,
    undo: VecDeque<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    bytes: usize,
}
impl Default for StructureHistory {
    fn default() -> Self {
        Self {
            epoch: epoch(),
            created: CreatedPaths::new(),
            bound: None,
            undo: VecDeque::new(),
            redo: vec![],
            bytes: 0,
        }
    }
}
impl StructureHistory {
    pub(crate) fn epoch(&self) -> u64 {
        self.epoch
    }
    #[cfg(test)]
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
    /// Cheap render-time route check; no hashing or subtree clones.
    pub(crate) fn selectable(document: &RichNoteDocument, path: &NotePath) -> bool {
        let Ok(indices) = indices(path) else {
            return false;
        };
        let Ok((parent, index)) = split_node(&indices) else {
            return false;
        };
        let Ok((nodes, kind)) = siblings(document.as_value(), parent) else {
            return false;
        };
        nodes
            .get(index)
            .is_some_and(|node| kind != Container::ListItems || node_kind(node) == Some("li"))
    }
    pub(crate) fn guard(
        &self,
        document: &RichNoteDocument,
        path: NotePath,
    ) -> Result<Guard, String> {
        let indices = indices(&path)?;
        let (parent, index) = split_node(&indices)?;
        let document_hash = fingerprint(document.as_value())?.0;
        let (siblings, kind) = siblings(document.as_value(), parent)?;
        let target = siblings
            .get(index)
            .ok_or("Structural target is unavailable.")?;
        if kind == Container::ListItems && node_kind(target) != Some("li") {
            return Err("Only direct classic-list items are structural targets here.".into());
        }
        Ok(Guard {
            epoch: self.epoch,
            path,
            expected: Arc::new(target.clone()),
            document: document_hash,
        })
    }
    fn current<'a>(
        &self,
        document: &'a RichNoteDocument,
        guard: &Guard,
    ) -> Result<(Indices, Container, &'a Value, usize), String> {
        if guard.epoch() != self.epoch {
            return Err("Stale structural epoch; select the current block.".into());
        }
        if fingerprint(document.as_value())?.0 != guard.document {
            return Err("Note changed since this structural selection; select again.".into());
        }
        let path = indices(&guard.path)?;
        let (parent, index) = split_node(&path)?;
        let (siblings, kind) = siblings(document.as_value(), parent)?;
        let raw = siblings
            .get(index)
            .ok_or("Structural target is unavailable.")?;
        if raw != guard.expected.as_ref() {
            return Err("Structural target differs from the selected raw block.".into());
        }
        if kind == Container::ListItems && node_kind(raw) != Some("li") {
            return Err("Only direct classic-list items are structural targets here.".into());
        }
        Ok((path, kind, raw, siblings.len()))
    }
    fn newly_created(&self, path: &[usize], document: Fingerprint) -> bool {
        self.bound == Some(document) && self.created.iter().any(|p| path.starts_with(p))
    }
    pub(crate) fn removal_needs_confirmation(
        &self,
        document: &RichNoteDocument,
        guard: &Guard,
    ) -> Result<bool, String> {
        let (path, container, raw, len) = self.current(document, guard)?;
        if len <= 1 || !safe_block(raw, container) {
            return Err("Only a safe recognized text block/item may be removed, and the container must remain nonempty.".into());
        }
        Ok(!self.newly_created(&path, guard.document))
    }
    pub(crate) fn image_removal_allowed(
        &self,
        document: &RichNoteDocument,
        guard: &Guard,
    ) -> Result<(), String> {
        let (_, container, raw, len) = self.current(document, guard)?;
        if len <= 1
            || container != Container::Blocks
            || !crate::note_image_authoring::removable_image(raw)
        {
            return Err("Only a recognized private raster image may be removed, and the container must remain nonempty.".into());
        }
        Ok(())
    }
    pub(crate) fn preview_image_removal(
        &self,
        document: &RichNoteDocument,
        guard: &Guard,
    ) -> Result<Value, String> {
        self.image_removal_allowed(document, guard)?;
        let path = indices(guard.path())?;
        let (parent, index) = split_node(&path)?;
        let mut candidate = document.as_value().clone();
        Patch::Remove {
            parent: parent.to_vec(),
            index,
            node: Arc::clone(&guard.expected),
        }
        .apply(&mut candidate, true)?;
        Ok(candidate)
    }
    pub(crate) fn selection_info(
        &self,
        document: &RichNoteDocument,
        guard: &Guard,
    ) -> Result<SelectionInfo, String> {
        let (path, container, raw, len) = self.current(document, guard)?;
        let (parent, index) = split_node(&path)?;
        let removal = if len > 1
            && container == Container::Blocks
            && crate::note_image_authoring::removable_image(raw)
        {
            Removal::ConfirmImage
        } else if len <= 1 || !safe_block(raw, container) {
            Removal::Unavailable
        } else if self.newly_created(&path, guard.document) {
            Removal::NewSafe
        } else {
            Removal::ConfirmAccepted
        };
        let insertion = match container {
            Container::ListItems => InsertKind::ListItem,
            Container::Blocks if parent.is_empty() => InsertKind::RootBlock,
            Container::Blocks => InsertKind::ColumnBlock,
            Container::Columns => return Err("Column membership preserved.".into()),
        };
        Ok(SelectionInfo {
            index,
            siblings: len,
            insertion,
            removal,
            text_style: style_editable(raw, container),
            label: node_kind(raw)
                .unwrap_or("opaque")
                .chars()
                .take(80)
                .collect(),
            width: (container == Container::Blocks)
                .then(|| width_snapshot(raw).map(|width| width.control()))
                .flatten(),
        })
    }
    fn width_patch(
        &self,
        document: &RichNoteDocument,
        guard: &Guard,
        action: Action,
    ) -> Result<Patch, String> {
        let (path, container, raw, _) = self.current(document, guard)?;
        if container != Container::Blocks {
            return Err("Private width edits require a root or recognized column block.".into());
        }
        let (parent, index) = split_node(&path)?;
        let before = width_snapshot(raw)
            .ok_or("Unsupported private width values or block shape; original retained.")?;
        let after = before.changed(action)?;
        Ok(Patch::WidthFields {
            parent: parent.to_vec(),
            index,
            before,
            after,
        })
    }
    pub(crate) fn preview_width_edit(
        &self,
        document: &RichNoteDocument,
        guard: &Guard,
        action: Action,
    ) -> Result<Value, String> {
        let patch = self.width_patch(document, guard, action)?;
        let mut raw = document.as_value().clone();
        patch.apply(&mut raw, true)?;
        fingerprint(&raw)?;
        Ok(raw)
    }
    pub(crate) fn apply(
        &mut self,
        document: &RichNoteDocument,
        guard: &Guard,
        action: Action,
    ) -> Result<Change, String> {
        let (path, container, raw, len) = self.current(document, guard)?;
        let (parent, index) = split_node(&path)?;
        let patch = match action {
            Action::InsertBefore(block) | Action::InsertAfter(block) => {
                if block == NewBlock::TwoColumns && container != Container::Blocks {
                    return Err("Insert a new column group only beside a document or recognized column block.".into());
                }
                // A canonical group adds column, paragraph, and text-leaf
                // path steps to its insertion path. Keep its editable leaves
                // within the same path budget enforced by `indices`.
                if block == NewBlock::TwoColumns && guard.path.steps.len() + 3 >= MAX_PATH_DEPTH {
                    return Err(
                        "This column depth leaves no room for editable nested column text.".into(),
                    );
                }
                if (container == Container::ListItems) != (block == NewBlock::ListItem) {
                    return Err("Insert a list item only in a classic list; insert a block in a document or column.".into());
                }
                Patch::Insert {
                    parent: parent.to_vec(),
                    index: if matches!(action, Action::InsertAfter(_)) {
                        index + 1
                    } else {
                        index
                    },
                    node: Arc::new(block.value()?),
                }
            }
            Action::SetTextBlock(block) => {
                if !style_editable(raw, container) {
                    return Err("Only simple recognized paragraph/heading/quote blocks can change style; opaque metadata is retained.".into());
                }
                let kind = text_style_kind(block)?;
                if node_kind(raw) == Some(kind.as_str()) {
                    return Ok(Change {
                        document: document.clone(),
                        focus: guard.path.clone(),
                        changed: false,
                        epoch: self.epoch,
                    });
                }
                let mut after = raw.clone();
                after["type"] = json!(kind);
                Patch::ReplaceBlock {
                    parent: parent.to_vec(),
                    index,
                    before: Arc::clone(&guard.expected),
                    after: Arc::new(after),
                }
            }
            Action::Move { to_index } => {
                if to_index >= len {
                    return Err("Move target must be an existing sibling index.".into());
                }
                if to_index == index {
                    return Ok(Change {
                        document: document.clone(),
                        focus: guard.path.clone(),
                        changed: false,
                        epoch: self.epoch,
                    });
                }
                Patch::Move {
                    parent: parent.to_vec(),
                    from: index,
                    to: to_index,
                }
            }
            Action::RemoveImage { confirmed } => {
                if !confirmed {
                    return Err("Confirm removal of this exact image block explicitly.".into());
                }
                self.image_removal_allowed(document, guard)?;
                Patch::Remove {
                    parent: parent.to_vec(),
                    index,
                    node: Arc::clone(&guard.expected),
                }
            }
            Action::Remove { confirmed_existing } => {
                if len <= 1 || !safe_block(raw, container) {
                    return Err("Only a safe recognized text block/item may be removed, and the container must remain nonempty.".into());
                }
                if !self.newly_created(&path, guard.document) && !confirmed_existing {
                    return Err("Confirm removal of this accepted text block explicitly.".into());
                }
                Patch::Remove {
                    parent: parent.to_vec(),
                    index,
                    node: Arc::clone(&guard.expected),
                }
            }
            Action::SetImageWidth(_) | Action::SetColumnRatio { .. } => {
                self.width_patch(document, guard, action)?
            }
        };
        self.commit_patch(document, guard.document, guard.path.clone(), patch)
    }
    pub(crate) fn append_mention(
        &mut self,
        document: &RichNoteDocument,
        block: Value,
    ) -> Result<Change, String> {
        let children = exact_element(&block, "p").ok_or("Invalid mention paragraph.")?;
        if children.len() != 1 || crate::note_mentions::parse(&children[0]).is_none() {
            return Err("Invalid private mention paragraph.".into());
        }
        let index = document
            .as_value()
            .as_array()
            .ok_or("Invalid note document.")?
            .len();
        self.commit_patch(
            document,
            fingerprint(document.as_value())?.0,
            NotePath::root(index.saturating_sub(1)),
            Patch::Insert {
                parent: vec![],
                index,
                node: Arc::new(block),
            },
        )
    }
    /// Integrate the reviewed exact image transformation into the same single
    /// structural history. Verify replay equality before touching history.
    pub(crate) fn apply_image(
        &mut self,
        document: &RichNoteDocument,
        scope: &crate::note_image_authoring::Scope,
        draft: &crate::note_image_authoring::Draft,
    ) -> Result<Change, String> {
        use crate::note_image_authoring::Edit;
        let selection = draft.selection();
        if selection.scope() != scope || scope.structure_epoch != self.epoch {
            return Err("Note image history scope changed.".into());
        }
        let expected = draft.candidate(scope, document)?;
        let guard = self.guard(document, selection.anchor().clone())?;
        let (path, container, raw, _) = self.current(document, &guard)?;
        if container != Container::Blocks {
            return Err("Images may only be placed among root or column blocks.".into());
        }
        let (parent, index) = split_node(&path)?;
        let (after, _) = siblings(&expected, parent)?;
        let patch = match selection.edit() {
            Edit::InsertBefore | Edit::InsertAfter => {
                let index = index + usize::from(selection.edit() == Edit::InsertAfter);
                Patch::Insert {
                    parent: parent.to_vec(),
                    index,
                    node: Arc::new(after.get(index).ok_or("Missing inserted image.")?.clone()),
                }
            }
            Edit::ReplaceImage => Patch::ReplaceBlock {
                parent: parent.to_vec(),
                index,
                before: Arc::new(raw.clone()),
                after: Arc::new(
                    after
                        .get(index)
                        .ok_or("Missing replacement image.")?
                        .clone(),
                ),
            },
        };
        let mut replay = document.as_value().clone();
        if patch.apply(&mut replay, true)? != selection.focus()? || replay != expected {
            return Err("Image structural replay differed from the exact candidate.".into());
        }
        self.commit_patch(document, guard.document, guard.path, patch)
    }
    pub(crate) fn mark_guard(
        &self,
        document: &RichNoteDocument,
        path: NotePath,
    ) -> Result<MarkGuard, String> {
        let document_hash = fingerprint(document.as_value())?.0;
        if !document.text_leaves().iter().any(|leaf| leaf.path == path) {
            return Err("Formatting requires a supported editable text leaf.".into());
        }
        let (leaves, index) = leaf_siblings(document.as_value(), &path)?;
        let leaf = leaves.get(index).ok_or("Formatting target unavailable.")?;
        Ok(MarkGuard {
            epoch: self.epoch,
            path,
            expected: Arc::new(leaf.clone()),
            document: document_hash,
        })
    }
    pub(crate) fn format(
        &mut self,
        document: &RichNoteDocument,
        guard: &MarkGuard,
        mark: Mark,
        enabled: bool,
        range: MarkRange,
    ) -> Result<Change, String> {
        if guard.epoch() != self.epoch || fingerprint(document.as_value())?.0 != guard.document {
            return Err("Formatting selection or note changed; select again.".into());
        }
        let (leaves, index) = leaf_siblings(document.as_value(), &guard.path)?;
        let raw = leaves
            .get(index)
            .filter(|leaf| *leaf == guard.expected.as_ref())
            .ok_or("Formatting leaf differs from selected raw value.")?;
        let Some((after, focus_offset)) = apply_mark(raw, mark, enabled, range)? else {
            return Ok(Change {
                document: document.clone(),
                focus: guard.path.clone(),
                changed: false,
                epoch: self.epoch,
            });
        };
        self.commit_patch(
            document,
            guard.document,
            guard.path.clone(),
            Patch::MarkLeaf {
                path: guard.path.clone(),
                before: Arc::clone(&guard.expected),
                after: Arc::new(after),
                focus_offset,
            },
        )
    }
    pub(crate) fn range_identity(&self, document: &RichNoteDocument) -> Result<[u8; 32], String> {
        Ok(fingerprint(document.as_value())?.0)
    }
    pub(crate) fn range_guard(
        &self,
        document: &RichNoteDocument,
        start: RangeEndpoint,
        end: RangeEndpoint,
    ) -> Result<RangeGuard, String> {
        if start.parent != end.parent
            || !(start.parent.is_empty() || start.parent.len() == 2 || start.parent.len() == 4)
            || start.index > end.index
            || (start.index == end.index && start.byte >= end.byte)
            || end.index - start.index >= MAX_RANGE_PARAGRAPHS
        {
            return Err(
                "Choose ordered endpoints in one root, direct-column, or one-level nested-column run."
                    .into(),
            );
        }
        let document_hash = fingerprint(document.as_value())?.0;
        let root_count = document
            .as_value()
            .as_array()
            .ok_or("Private note unavailable.")?
            .len();
        if root_count > MAX_RANGE_ROOTS {
            return Err("Note exceeds replacement root bounds.".into());
        }
        let roots = continuous_block_siblings(document, &start.parent)?;
        if roots.len() > MAX_RANGE_ROOTS {
            return Err("Sibling container exceeds replacement bounds.".into());
        }
        let raw = roots
            .get(start.index..=end.index)
            .ok_or("Selected canonical paragraphs unavailable.")?;
        let mut bytes = 0usize;
        let mut leaf_count = 0usize;
        let mut removed = String::new();
        for (i, root) in raw.iter().enumerate() {
            let (leaves, literal) = range_paragraph(root)?;
            bytes = bytes
                .checked_add(literal.len() + 1)
                .ok_or("Range text budget exceeded.")?;
            leaf_count = leaf_count
                .checked_add(leaves.len())
                .ok_or("Range leaf budget exceeded.")?;
            if bytes > MAX_RANGE_BYTES || leaf_count > MAX_RANGE_LEAVES {
                return Err("Selected range exceeds its bounded text/leaf limit.".into());
            }
            let piece = if raw.len() == 1 {
                literal
                    .get(start.byte..end.byte)
                    .ok_or("Selected carets are outside UTF-8 boundaries.")?
            } else if i == 0 {
                literal
                    .get(start.byte..)
                    .ok_or("Start caret is outside UTF-8 boundaries.")?
            } else if i + 1 == raw.len() {
                literal
                    .get(..end.byte)
                    .ok_or("End caret is outside UTF-8 boundaries.")?
            } else {
                literal.as_str()
            };
            if i > 0 {
                removed.push('\n');
            }
            removed.push_str(piece);
        }
        Ok(RangeGuard {
            epoch: self.epoch,
            document: document_hash,
            start: start.clone(),
            end: end.clone(),
            before: Arc::new(raw.to_vec()),
            removed,
        })
    }
    pub(crate) fn range_current(
        &self,
        document: &RichNoteDocument,
        guard: &RangeGuard,
    ) -> Result<(), String> {
        if guard.epoch != self.epoch
            || fingerprint(document.as_value())?.0 != guard.document
            || continuous_block_siblings(document, &guard.start.parent)
                .ok()
                .and_then(|r| r.get(guard.start.index..=guard.end.index))
                != Some(guard.before.as_slice())
        {
            return Err("Private range changed; choose exact endpoints again.".into());
        }
        Ok(())
    }
    pub(crate) fn review_range(
        &self,
        document: &RichNoteDocument,
        guard: RangeGuard,
        replacement: &str,
    ) -> Result<RangePlan, String> {
        self.review_range_edit(document, guard, RangeReplacement::Paste(replacement))
    }
    pub(crate) fn copy_rich_range(
        &self,
        document: &RichNoteDocument,
        guard: &RangeGuard,
    ) -> Result<Vec<u8>, String> {
        self.range_current(document, guard)?;
        let count = guard.before.len();
        let mut blocks = Vec::new();
        for (i, block) in guard.before.iter().enumerate() {
            let (leaves, _) = range_paragraph(block)?;
            let from = if i == 0 { guard.start.byte } else { 0 };
            let mut selected = retained_suffix(leaves, from)?;
            if i + 1 == count {
                selected = retained_prefix(&selected, guard.end.byte - from)?;
            }
            if selected.is_empty() {
                selected.push(json!({"text":""}));
            }
            blocks.push(json!({"type":"p","children":selected}));
        }
        let literal = validate_rich_fragment(&blocks)?;
        if literal != guard.removed() {
            return Err("Rich clipboard selection no longer matches the exact range.".into());
        }
        serde_json::to_vec(&blocks).map_err(|e| e.to_string())
    }
    pub(crate) fn review_rich_range(
        &self,
        document: &RichNoteDocument,
        guard: RangeGuard,
        blocks: &[Value],
    ) -> Result<RangePlan, String> {
        self.review_range_edit(document, guard, RangeReplacement::Rich(blocks))
    }
    pub(crate) fn review_range_deletion(
        &self,
        document: &RichNoteDocument,
        guard: RangeGuard,
    ) -> Result<RangePlan, String> {
        self.review_range_edit(document, guard, RangeReplacement::Delete)
    }
    /// Cut is a distinct review: the exact rich fragment must be writable
    /// before the existing lossless deletion patch is even eligible.
    pub(crate) fn review_range_cut(
        &self,
        document: &RichNoteDocument,
        guard: RangeGuard,
    ) -> Result<RangePlan, String> {
        let fragment = self.copy_rich_range(document, &guard)?;
        let mut plan = self.review_range_deletion(document, guard)?;
        plan.kind = RangeKind::Cut;
        plan.cut_fragment = Some(Arc::new(fragment));
        Ok(plan)
    }
    fn review_range_edit(
        &self,
        document: &RichNoteDocument,
        guard: RangeGuard,
        replacement: RangeReplacement<'_>,
    ) -> Result<RangePlan, String> {
        self.range_current(document, &guard)?;
        let kind = replacement.kind();
        let after = Arc::new(range_after(&guard, replacement)?);
        let result = range_result_text(&after);
        let plan = RangePlan {
            kind,
            guard,
            after,
            result,
            cut_fragment: None,
        };
        self.preview_range(document, &plan)?;
        Ok(plan)
    }
    fn range_patch(plan: &RangePlan) -> Patch {
        Patch::ReplaceBlockRange {
            parent: plan.guard.start.parent.clone(),
            index: plan.guard.start.index,
            before: plan.guard.before.clone(),
            after: plan.after.clone(),
        }
    }
    pub(crate) fn preview_range(
        &self,
        document: &RichNoteDocument,
        plan: &RangePlan,
    ) -> Result<Value, String> {
        self.range_current(document, &plan.guard)?;
        let mut candidate = document.as_value().clone();
        Self::range_patch(plan).apply(&mut candidate, true)?;
        fingerprint(&candidate)?;
        let checked = RichNoteDocument::from_value(candidate).map_err(|e| e.to_string())?;
        if checked
            .as_value()
            .as_array()
            .is_none_or(|r| r.len() > MAX_RANGE_ROOTS)
            || checked.text_leaves().len() > MAX_RANGE_LEAVES
        {
            return Err("Replacement exceeds native note root/leaf editing bounds.".into());
        }
        Ok(checked.into_value())
    }
    pub(crate) fn apply_range(
        &mut self,
        document: &RichNoteDocument,
        plan: &RangePlan,
    ) -> Result<Change, String> {
        if plan.kind == RangeKind::Cut {
            return Err("Cut requires its acknowledged clipboard path.".into());
        }
        self.apply_range_plan(document, plan)
    }
    /// Continuous native rich editing is a local replacement of exactly one
    /// previously admitted canonical paragraph/quote run or single H1–H3
    /// in a recognized root or column block container. It never reconstructs
    /// sibling blocks or parent metadata or weakens the exact raw + epoch checks.
    fn continuous_patch(
        &self,
        document: &RichNoteDocument,
        expected_epoch: u64,
        baseline: Fingerprint,
        run: &crate::rich_notes_view::continuous::Run,
    ) -> Result<Patch, String> {
        if self.epoch != expected_epoch || self.range_identity(document)? != baseline {
            return Err("Private note changed since the continuous editor opened.".into());
        }
        let choices = crate::rich_notes_view::continuous::choices(document)?;
        if !choices.contains(&crate::rich_notes_view::continuous::Choice {
            parent: run.parent.clone(),
            kind: run.kind,
            start: run.start,
            count: run.before.len(),
        }) {
            return Err("The exact canonical text run is unavailable.".into());
        }
        Ok(Patch::ReplaceBlockRange {
            parent: run.parent.clone(),
            index: run.start,
            before: Arc::new(run.before.clone()),
            after: Arc::new(run.replacement()?),
        })
    }
    pub(crate) fn preview_continuous(
        &self,
        document: &RichNoteDocument,
        expected_epoch: u64,
        baseline: Fingerprint,
        run: &crate::rich_notes_view::continuous::Run,
    ) -> Result<Value, String> {
        let patch = self.continuous_patch(document, expected_epoch, baseline, run)?;
        let mut candidate = document.as_value().clone();
        patch.apply(&mut candidate, true)?;
        fingerprint(&candidate)?;
        let checked = RichNoteDocument::from_value(candidate).map_err(|e| e.to_string())?;
        if checked != *document
            && (checked
                .as_value()
                .as_array()
                .is_none_or(|roots| roots.len() > MAX_RANGE_ROOTS)
                || checked.text_leaves().len() > MAX_RANGE_LEAVES)
        {
            return Err("Continuous edit exceeds native note root/leaf editing bounds.".into());
        }
        Ok(checked.into_value())
    }
    pub(crate) fn apply_continuous(
        &mut self,
        document: &RichNoteDocument,
        expected_epoch: u64,
        baseline: Fingerprint,
        run: &crate::rich_notes_view::continuous::Run,
    ) -> Result<Change, String> {
        self.preview_continuous(document, expected_epoch, baseline, run)?;
        self.commit_patch(
            document,
            baseline,
            Patch::node_path(&run.parent, run.start),
            self.continuous_patch(document, expected_epoch, baseline, run)?,
        )
    }
    /// Caller has verified the exact clipboard ticket and its successful
    /// write receipt, plus the current compound owner budget.
    pub(crate) fn apply_acknowledged_cut(
        &mut self,
        document: &RichNoteDocument,
        plan: &RangePlan,
    ) -> Result<Change, String> {
        if plan.kind != RangeKind::Cut || plan.cut_fragment().is_none() {
            return Err("Exact rich Cut review unavailable.".into());
        }
        self.apply_range_plan(document, plan)
    }
    fn apply_range_plan(
        &mut self,
        document: &RichNoteDocument,
        plan: &RangePlan,
    ) -> Result<Change, String> {
        self.preview_range(document, plan)?;
        self.commit_patch(
            document,
            plan.guard.document,
            Patch::node_path(&plan.guard.start.parent, plan.guard.start.index),
            Self::range_patch(plan),
        )
    }
    fn commit_patch(
        &mut self,
        document: &RichNoteDocument,
        before_hash: Fingerprint,
        original_focus: NotePath,
        patch: Patch,
    ) -> Result<Change, String> {
        let created_before = if self.bound == Some(before_hash) {
            self.created.clone()
        } else {
            CreatedPaths::new()
        };
        let created_after = patch.remap_created(&created_before)?;
        let entry_bytes = patch
            .retained_bytes()?
            .checked_add(path_set_bytes(&created_before))
            .and_then(|n| n.checked_add(path_set_bytes(&created_after)))
            .ok_or("Structural history budget exceeded.")?;
        if entry_bytes > MAX_HISTORY_BYTES {
            return Err("Structural action exceeds the bounded local undo budget.".into());
        }
        let mut candidate = document.as_value().clone();
        let focus = patch.apply(&mut candidate, true)?;
        let after = fingerprint(&candidate)?.0;
        if after == before_hash {
            // Swapping identical raw siblings is not an authoring change.
            // Do not change transient new-node eligibility or history either.
            return Ok(Change {
                document: document.clone(),
                focus: original_focus.clone(),
                changed: false,
                epoch: self.epoch,
            });
        }
        let document = RichNoteDocument::from_value(candidate).map_err(|e| e.to_string())?;
        // Commit local history only after the entire candidate was validated.
        let entry = HistoryEntry {
            patch,
            before: before_hash,
            after,
            created_before,
            created_after: created_after.clone(),
            bytes: entry_bytes,
        };
        self.redo.clear();
        self.bytes = self.undo.iter().map(|e| e.bytes).sum();
        while self.undo.len() >= MAX_HISTORY_ENTRIES || self.bytes + entry_bytes > MAX_HISTORY_BYTES
        {
            let old = self.undo.pop_front().expect("entry fits bounded history");
            self.bytes -= old.bytes;
        }
        self.bytes += entry_bytes;
        self.undo.push_back(entry);
        self.created = created_after;
        self.bound = Some(after);
        self.epoch = epoch();
        Ok(Change {
            document,
            focus,
            changed: true,
            epoch: self.epoch,
        })
    }
    pub(crate) fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub(crate) fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    fn history_candidate(
        document: &RichNoteDocument,
        entry: &HistoryEntry,
        forward: bool,
    ) -> Result<(RichNoteDocument, NotePath), String> {
        let expected = if forward { entry.before } else { entry.after };
        let final_hash = if forward { entry.after } else { entry.before };
        if fingerprint(document.as_value())?.0 != expected {
            return Err("The note has later or divergent edits. Undo those text edits first; structural history did not change.".into());
        }
        let mut candidate = document.as_value().clone();
        let focus = entry.patch.apply(&mut candidate, forward)?;
        if fingerprint(&candidate)?.0 != final_hash {
            return Err("Structural history target differs; no change.".into());
        }
        Ok((
            RichNoteDocument::from_value(candidate).map_err(|e| e.to_string())?,
            focus,
        ))
    }
    pub(crate) fn undo(&mut self, document: &RichNoteDocument) -> Result<Change, String> {
        let entry = self.undo.back().ok_or("No structural undo available.")?;
        let (document, focus) = Self::history_candidate(document, entry, false)?;
        let entry = self.undo.pop_back().expect("validated history entry");
        self.created = entry.created_before.clone();
        self.bound = Some(entry.before);
        self.redo.push(entry);
        self.epoch = epoch();
        Ok(Change {
            document,
            focus,
            changed: true,
            epoch: self.epoch,
        })
    }
    pub(crate) fn redo(&mut self, document: &RichNoteDocument) -> Result<Change, String> {
        let entry = self.redo.last().ok_or("No structural redo available.")?;
        let (document, focus) = Self::history_candidate(document, entry, true)?;
        let entry = self.redo.pop().expect("validated history entry");
        self.created = entry.created_after.clone();
        self.bound = Some(entry.after);
        self.undo.push_back(entry);
        self.epoch = epoch();
        Ok(Change {
            document,
            focus,
            changed: true,
            epoch: self.epoch,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn range_clipboard_normalizes_transport_crlf_only_and_rejects_invalid_bytes() {
        assert_eq!(
            decode_range_clipboard("α\r\nβ\nγ".as_bytes().to_vec()).unwrap(),
            ("α\nβ\nγ".into(), true)
        );
        assert_eq!(
            decode_range_clipboard("α\nβ\tγ".as_bytes().to_vec()).unwrap(),
            ("α\nβ\tγ".into(), false)
        );
        for invalid in [
            b"".to_vec(),
            b"x\ry".to_vec(),
            b"x\r\ny\rz".to_vec(),
            b"x\0y".to_vec(),
            vec![0xff],
            vec![b'x'; 16 * 1024 + 1],
        ] {
            assert!(decode_range_clipboard(invalid).is_err());
        }
    }
    #[test]
    fn exact_root_range_preserves_marks_opaque_siblings_and_inverse() {
        let raw = json!([
            {"type":"futureWidget","children":[{"text":"OPAQUE BEFORE"}],"future":[null,7]},
            {"type":"p","children":[{"text":"left αX","bold":true},{"text":"START","italic":false}]},
            {"type":"p","children":[{"text":"MIDDLE","code":true}]},
            {"type":"p","children":[{"text":"END β tail","underline":true},{"text":" kept","code":false}]},
            {"type":"p","children":[{"text":"UNKNOWN AFTER","futureMark":{"keep":[1,null]}}]},
            {"type":"img","url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.webp","children":[{"text":""}],"caption":[{"text":"CAPTION","future":true}]}
        ]);
        let original = RichNoteDocument::from_value(raw.clone()).unwrap();
        let mut history = StructureHistory::default();
        let start = RangeEndpoint {
            parent: vec![],
            index: 1,
            byte: "left α".len(),
        };
        let end = RangeEndpoint {
            parent: vec![],
            index: 3,
            byte: "END β".len(),
        };
        let guard = history.range_guard(&original, start, end).unwrap();
        assert_eq!(
            guard.removed(),
            "XSTART
MIDDLE
END β"
        );
        let plan = history
            .review_range(
                &original,
                guard,
                "NEW γ
line",
            )
            .unwrap();
        assert_eq!(
            plan.result(),
            "left αNEW γ
line tail kept"
        );
        let expected = json!([
            raw[0],
            {"type":"p","children":[{"text":"left α","bold":true},{"text":"NEW γ"}]},
            {"type":"p","children":[{"text":"line"},{"text":" tail","underline":true},{"text":" kept","code":false}]},
            raw[4], raw[5]
        ]);
        assert_eq!(history.preview_range(&original, &plan).unwrap(), expected);
        assert_eq!(original.as_value(), &raw);
        let change = history.apply_range(&original, &plan).unwrap();
        assert!(change.changed);
        assert_eq!(change.document.as_value(), &expected);
        assert!(history.apply_range(&change.document, &plan).is_err());
        let mut diverse = change.document.as_value().clone();
        diverse[1]["children"][0]["text"] = json!("divergent");
        assert!(
            history
                .undo(&RichNoteDocument::from_value(diverse).unwrap())
                .is_err()
        );
        let undone = history.undo(&change.document).unwrap();
        assert_eq!(undone.document.as_value(), &raw);
        let redone = history.redo(&undone.document).unwrap();
        assert_eq!(redone.document.as_value(), &expected);
    }

    #[test]
    fn explicit_range_deletion_merges_surviving_raw_leaves_and_retains_empty_root() {
        let raw = json!([
            {"type":"futureWidget","children":[{"text":"OPAQUE BEFORE"}],"future":[null,7]},
            {"type":"p","children":[{"text":"left αX","bold":true},{"text":"START","italic":false}]},
            {"type":"p","children":[{"text":"MIDDLE","code":true}]},
            {"type":"p","children":[{"text":"END β tail","underline":true},{"text":" kept","code":false}]},
            {"type":"p","children":[{"text":"UNKNOWN AFTER","futureMark":{"keep":[1,null]}}]},
            {"type":"img","url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.webp","children":[{"text":""}],"caption":[{"text":"CAPTION","future":true}]}
        ]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let mut h = StructureHistory::default();
        let start = RangeEndpoint {
            parent: vec![],
            index: 1,
            byte: "left α".len(),
        };
        let end = RangeEndpoint {
            parent: vec![],
            index: 3,
            byte: "END β".len(),
        };
        let guard = h.range_guard(&doc, start, end).unwrap();
        assert_eq!(guard.removed(), "XSTART\nMIDDLE\nEND β");
        assert!(h.review_range(&doc, guard.clone(), "").is_err());
        let plan = h.review_range_deletion(&doc, guard).unwrap();
        assert_eq!(plan.kind(), RangeKind::Delete);
        assert_eq!(plan.result(), "left α tail kept");
        let expected = json!([
            raw[0],
            {"type":"p","children":[{"text":"left α","bold":true},{"text":" tail","underline":true},{"text":" kept","code":false}]},
            raw[4],raw[5]
        ]);
        assert_eq!(h.preview_range(&doc, &plan).unwrap(), expected);
        let changed = h.apply_range(&doc, &plan).unwrap();
        assert_eq!(changed.document.as_value(), &expected);
        assert!(h.apply_range(&changed.document, &plan).is_err());
        let undone = h.undo(&changed.document).unwrap();
        assert_eq!(undone.document.as_value(), &raw);
        let redone = h.redo(&undone.document).unwrap();
        assert_eq!(redone.document.as_value(), &expected);
        let undone = h.undo(&redone.document).unwrap();
        let full = h
            .range_guard(
                &undone.document,
                RangeEndpoint {
                    parent: vec![],
                    index: 1,
                    byte: 0,
                },
                RangeEndpoint {
                    parent: vec![],
                    index: 3,
                    byte: "END β tail kept".len(),
                },
            )
            .unwrap();
        let empty = h.review_range_deletion(&undone.document, full).unwrap();
        assert!(empty.result().is_empty());
        assert_eq!(
            h.preview_range(&undone.document, &empty).unwrap(),
            json!([
                raw[0],{"type":"p","children":[{"text":""}]},raw[4],raw[5]
            ])
        );
        let join = h
            .range_guard(
                &undone.document,
                RangeEndpoint {
                    parent: vec![],
                    index: 1,
                    byte: "left αXSTART".len(),
                },
                RangeEndpoint {
                    parent: vec![],
                    index: 2,
                    byte: 0,
                },
            )
            .unwrap();
        assert_eq!(join.removed(), "\n");
        let merge = h.review_range_deletion(&undone.document, join).unwrap();
        assert_eq!(
            h.preview_range(&undone.document, &merge).unwrap()[1],
            json!({
                "type":"p","children":[{"text":"left αX","bold":true},{"text":"START","italic":false},{"text":"MIDDLE","code":true}]
            })
        );
    }

    #[test]
    fn exact_same_column_range_preserves_group_metadata_and_rejects_other_columns() {
        let raw = json!([
            {"type":"p","children":[{"text":"outside"}]},
            {"type":"column_group","metadata":{"keep":[null,7]},"gap":13,"children":[
                {"type":"column","width":"41%","extra":{"left":true},"children":[
                    {"type":"p","children":[{"text":"left αX","bold":true},{"text":"CUT","italic":false}]},
                    {"type":"p","children":[{"text":"END β tail","underline":true},{"text":" kept","code":false}]},
                    {"type":"futureBlock","children":[{"text":"opaque barrier"}],"future":{"stay":true}},
                    {"type":"p","children":[{"text":"after barrier"}]}
                ]},
                {"type":"column","width":"59%","extra":{"right":[null,"retain"]},"children":[
                    {"type":"p","children":[{"text":"right private sentinel"}]}
                ]}
            ]}
        ]);
        let document = RichNoteDocument::from_value(raw.clone()).unwrap();
        let mut history = StructureHistory::default();
        let parent = vec![1, 0];
        let start = RangeEndpoint {
            parent: parent.clone(),
            index: 0,
            byte: "left α".len(),
        };
        let end = RangeEndpoint {
            parent: parent.clone(),
            index: 1,
            byte: "END β".len(),
        };
        let guard = history
            .range_guard(&document, start.clone(), end.clone())
            .unwrap();
        assert_eq!(guard.removed(), "XCUT\nEND β");
        let plan = history.review_range_deletion(&document, guard).unwrap();
        let expected = json!([
            raw[0],
            {"type":"column_group","metadata":{"keep":[null,7]},"gap":13,"children":[
                {"type":"column","width":"41%","extra":{"left":true},"children":[
                    {"type":"p","children":[{"text":"left α","bold":true},{"text":" tail","underline":true},{"text":" kept","code":false}]},
                    raw[1]["children"][0]["children"][2],
                    raw[1]["children"][0]["children"][3]
                ]},
                raw[1]["children"][1]
            ]}
        ]);
        assert_eq!(history.preview_range(&document, &plan).unwrap(), expected);
        let changed = history.apply_range(&document, &plan).unwrap();
        assert_eq!(changed.document.as_value(), &expected);
        let undone = history.undo(&changed.document).unwrap();
        assert_eq!(undone.document.as_value(), &raw);
        let redone = history.redo(&undone.document).unwrap();
        assert_eq!(redone.document.as_value(), &expected);

        let right = RangeEndpoint {
            parent: vec![1, 1],
            index: 0,
            byte: 1,
        };
        assert!(
            history
                .range_guard(&document, start.clone(), right)
                .is_err()
        );
        let through_barrier = RangeEndpoint {
            parent,
            index: 2,
            byte: 1,
        };
        assert!(
            history
                .range_guard(&document, end, through_barrier)
                .is_err()
        );
        let unsupported_container = RangeEndpoint {
            parent: vec![1, 0, 2, 0],
            index: 0,
            byte: 1,
        };
        assert!(
            history
                .range_guard(
                    &document,
                    unsupported_container.clone(),
                    unsupported_container
                )
                .is_err()
        );
    }

    #[test]
    fn exact_nested_column_range_preserves_both_group_metadata_and_rejects_barriers() {
        let raw = json!([
            {"type":"p","children":[{"text":"root sentinel"}]},
            {"type":"column_group","outerMeta":{"keep":[true,null]},"children":[
                {"type":"column","width":"42%","outerColumn":{"keep":1},"children":[
                    {"type":"p","children":[{"text":"before nested"}]},
                    {"type":"columnGroup","innerMeta":{"retain":"yes"},"gap":17,"children":[
                        {"type":"column","width":"35%","innerColumn":"left","children":[
                            {"type":"p","children":[{"text":"left αX","bold":true},{"text":"CUT","italic":false}]},
                            {"type":"p","children":[{"text":"END β tail","underline":true},{"text":" kept","code":false}]},
                            {"type":"futureBlock","children":[{"text":"opaque barrier"}],"future":{"keep":true}},
                            {"type":"p","children":[{"text":"after barrier"}]}
                        ]},
                        {"type":"column","width":"65%","innerColumn":"right","children":[
                            {"type":"p","children":[{"text":"right nested sentinel"}]}
                        ]}
                    ]},
                    {"type":"p","children":[{"text":"after nested group"}]}
                ]},
                {"type":"column","width":"58%","children":[
                    {"type":"p","children":[{"text":"outer right sentinel"}]}
                ]}
            ]},
            {"type":"p","children":[{"text":"root after"}]}
        ]);
        let document = RichNoteDocument::from_value(raw.clone()).unwrap();
        let mut history = StructureHistory::default();
        let parent = vec![1, 0, 1, 0];
        let start = RangeEndpoint {
            parent: parent.clone(),
            index: 0,
            byte: "left α".len(),
        };
        let end = RangeEndpoint {
            parent: parent.clone(),
            index: 1,
            byte: "END β".len(),
        };
        let guard = history
            .range_guard(&document, start.clone(), end.clone())
            .unwrap();
        assert_eq!(guard.removed(), "XCUT\nEND β");
        let plan = history.review_range_deletion(&document, guard).unwrap();
        let expected = json!([
            raw[0],
            {"type":"column_group","outerMeta":{"keep":[true,null]},"children":[
                {"type":"column","width":"42%","outerColumn":{"keep":1},"children":[
                    raw[1]["children"][0]["children"][0],
                    {"type":"columnGroup","innerMeta":{"retain":"yes"},"gap":17,"children":[
                        {"type":"column","width":"35%","innerColumn":"left","children":[
                            {"type":"p","children":[{"text":"left α","bold":true},{"text":" tail","underline":true},{"text":" kept","code":false}]},
                            raw[1]["children"][0]["children"][1]["children"][0]["children"][2],
                            raw[1]["children"][0]["children"][1]["children"][0]["children"][3]
                        ]},
                        raw[1]["children"][0]["children"][1]["children"][1]
                    ]},
                    raw[1]["children"][0]["children"][2]
                ]},
                raw[1]["children"][1]
            ]},
            raw[2]
        ]);
        assert_eq!(history.preview_range(&document, &plan).unwrap(), expected);
        let changed = history.apply_range(&document, &plan).unwrap();
        assert_eq!(changed.document.as_value(), &expected);
        let undone = history.undo(&changed.document).unwrap();
        assert_eq!(undone.document.as_value(), &raw);
        let redone = history.redo(&undone.document).unwrap();
        assert_eq!(redone.document.as_value(), &expected);

        let other_inner = RangeEndpoint {
            parent: vec![1, 0, 1, 1],
            index: 0,
            byte: 1,
        };
        assert!(
            history
                .range_guard(&document, start.clone(), other_inner)
                .is_err()
        );
        let outer_sibling = RangeEndpoint {
            parent: vec![1, 1],
            index: 0,
            byte: 1,
        };
        assert!(
            history
                .range_guard(&document, start.clone(), outer_sibling)
                .is_err()
        );
        let barrier = RangeEndpoint {
            parent: parent.clone(),
            index: 2,
            byte: 1,
        };
        assert!(
            history
                .range_guard(&document, end.clone(), barrier)
                .is_err()
        );
        let unsupported = RangeEndpoint {
            parent: vec![1, 0, 1, 0, 2, 0],
            index: 0,
            byte: 1,
        };
        assert!(
            history
                .range_guard(&document, unsupported.clone(), unsupported)
                .is_err()
        );
        let cross_group = RangeEndpoint {
            parent: vec![1, 0, 2, 0],
            index: 0,
            byte: 1,
        };
        assert!(
            history
                .range_guard(&document, start.clone(), cross_group)
                .is_err()
        );
        let malformed_depth = RangeEndpoint {
            parent: vec![1, 0, 1],
            index: 0,
            byte: 1,
        };
        assert!(
            history
                .range_guard(&document, malformed_depth.clone(), malformed_depth)
                .is_err()
        );
    }

    #[test]
    fn native_rich_fragment_preserves_exact_marks_and_same_paragraph_boundaries() {
        let raw = json!([
            {"type":"p","children":[{"text":"αLEFT","bold":true},{"text":"RIGHT β","italic":false}]},
            {"type":"future","opaque":{"keep":true}},
            {"type":"p","children":[{"text":"QsourceZ","underline":true}]}
        ]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let mut h = StructureHistory::default();
        let source = h
            .range_guard(
                &doc,
                RangeEndpoint {
                    parent: vec![],
                    index: 0,
                    byte: "α".len(),
                },
                RangeEndpoint {
                    parent: vec![],
                    index: 0,
                    byte: "αLEFTRIGHT".len(),
                },
            )
            .unwrap();
        assert_eq!(source.removed(), "LEFTRIGHT");
        let bytes = h.copy_rich_range(&doc, &source).unwrap();
        let (fragment, literal) = decode_rich_fragment(bytes).unwrap();
        assert_eq!(literal, "LEFTRIGHT");
        assert_eq!(
            json!(fragment),
            json!([{"type":"p","children":[{"text":"LEFT","bold":true},{"text":"RIGHT","italic":false}]}])
        );
        let target = h
            .range_guard(
                &doc,
                RangeEndpoint {
                    parent: vec![],
                    index: 2,
                    byte: 1,
                },
                RangeEndpoint {
                    parent: vec![],
                    index: 2,
                    byte: 7,
                },
            )
            .unwrap();
        let plan = h.review_rich_range(&doc, target, &fragment).unwrap();
        let change = h.apply_range(&doc, &plan).unwrap();
        assert_eq!(
            change.document.as_value(),
            &json!([raw[0],raw[1],{"type":"p","children":[{"text":"Q","underline":true},{"text":"LEFT","bold":true},{"text":"RIGHT","italic":false},{"text":"Z","underline":true}]}])
        );
        assert!(h.copy_rich_range(&change.document, &source).is_err());
        let undo = h.undo(&change.document).unwrap();
        assert_eq!(undo.document.as_value(), &raw);
        let redo = h.redo(&undo.document).unwrap();
        assert_eq!(redo.document, change.document);
        for invalid in [
            json!([{"type":"p","children":[{"text":"x","future":true}]}]),
            json!([{"type":"p","children":[{"text":"","bold":true}]}]),
            json!([{"type":"p","children":[{"text":"x","bold":"yes"}]}]),
            json!([{"type":"img","children":[{"text":"x"}]}]),
            json!([{"type":"p","children":[{"text":"x"}],"id":"unexpected"}]),
            json!([{"type":"p","children":[{"text":"x\0"}]}]),
        ] {
            assert!(
                decode_rich_fragment(serde_json::to_vec(&invalid).unwrap()).is_err(),
                "{invalid}"
            );
        }
        assert!(decode_rich_fragment(vec![b' '; MAX_RICH_FRAGMENT_BYTES + 1]).is_err());
        assert!(
            decode_rich_fragment(
                br#"[{"children":[{"bold":true,"bold":false,"text":"x"}],"type":"p"}]"#.to_vec()
            )
            .is_err()
        );
    }

    #[test]
    fn canonical_rich_fragment_html_is_escaped_bounded_and_loss_aware() {
        let supported = json!([
            {"type":"p","children":[{"text":"α<&\"'","bold":true,"italic":true,"underline":true,"strikethrough":true,"code":true},{"text":"soft\nbreak"}]},
            {"type":"p","children":[{"text":"second"}]}
        ]);
        assert_eq!(
            rich_fragment_html(supported.as_array().unwrap()).unwrap(),
            b"<p><strong><em><u><s><code>\xce\xb1&lt;&amp;&quot;&#39;</code></s></u></em></strong>soft<br>break</p><p>second</p>"
        );
        assert!(
            rich_fragment_html(
                json!([
                    {"type":"p","children":[{"text":"literal","bold":false}]}
                ])
                .as_array()
                .unwrap()
            )
            .is_none()
        );
        for unsupported in [
            json!([{"type":"p","children":[{"text":"x","future":true}]}]),
            json!([{"type":"p","children":[{"text":"x"}],"metadata":{}}]),
            json!([{"type":"img","children":[{"text":"x"}]}]),
        ] {
            assert!(
                rich_fragment_html(unsupported.as_array().unwrap()).is_none(),
                "{unsupported}"
            );
        }
        let whitespace_ambiguous = [
            json!([{"type":"p","children":[{"text":"two  spaces"}]}]),
            json!([{"type":"p","children":[{"text":" leading"}]}]),
            json!([{"type":"p","children":[{"text":"trailing "}]}]),
            json!([{"type":"p","children":[{"text":"before \nafter"}]}]),
            json!([{"type":"p","children":[{"text":"before\n after"}]}]),
            json!([{"type":"p","children":[{"text":"marked ","bold":true},{"text":"boundary"}]}]),
            json!([{"type":"p","children":[{"text":"a\tb"}]}]),
            json!([{"type":"p","children":[{"text":"marked\nsoft break","italic":true}]}]),
            json!([{"type":"p","children":[{"text":"line "}]},{"type":"p","children":[{"text":" next"}]}]),
        ];
        for ambiguous in whitespace_ambiguous {
            assert!(
                rich_fragment_html(ambiguous.as_array().unwrap()).is_none(),
                "{ambiguous}"
            );
        }
        // The input is valid and within the exact private fragment budget,
        // but escaping quotes and adding all five tags per leaf expands HTML
        // beyond that output budget.
        let leaf = json!({"text":"\"".repeat(16),"bold":true,"italic":true,
            "underline":true,"strikethrough":true,"code":true});
        let oversized_html = vec![json!({"type":"p","children":vec![leaf; MAX_RANGE_LEAVES]})];
        assert!(validate_rich_fragment(&oversized_html).is_ok());
        assert!(serde_json::to_vec(&oversized_html).unwrap().len() < MAX_RICH_FRAGMENT_BYTES);
        assert!(rich_fragment_html(&oversized_html).is_none());
    }

    #[test]
    fn explicit_boundary_range_preserves_both_leaves_and_rejects_ambiguities() {
        let raw = json!([
            {"type":"p","children":[{"text":"α","bold":false}]},
            {"type":"p","children":[{"text":"β","italic":true}]},
            {"type":"p","children":[{"text":"empty barrier"},{"text":"","bold":true}]},
            {"type":"p","children":[{"text":"UNKNOWN","future":{"x":2}}]},
            {"type":"p","children":[{"text":"other"}]}
        ]);
        let doc = RichNoteDocument::from_value(raw.clone()).unwrap();
        let mut h = StructureHistory::default();
        let start = RangeEndpoint {
            parent: vec![],
            index: 0,
            byte: "α".len(),
        };
        let end = RangeEndpoint {
            parent: vec![],
            index: 1,
            byte: 0,
        };
        let g = h.range_guard(&doc, start.clone(), end.clone()).unwrap();
        assert_eq!(g.removed(), "\n");
        let plan = h.review_range(&doc, g, " + ").unwrap();
        let changed = h.apply_range(&doc, &plan).unwrap();
        assert_eq!(
            changed.document.as_value(),
            &json!([
                {"type":"p","children":[{"text":"α","bold":false},{"text":" + "},{"text":"β","italic":true}]},
                raw[2],raw[3],raw[4]
            ])
        );
        let original = h.undo(&changed.document).unwrap();
        assert_eq!(original.document.as_value(), &raw);
        for (a, b) in [
            (
                RangeEndpoint {
                    parent: vec![],
                    index: 0,
                    byte: 1,
                },
                end.clone(),
            ),
            (
                start.clone(),
                RangeEndpoint {
                    parent: vec![],
                    index: 1,
                    byte: 1,
                },
            ),
            (
                start.clone(),
                RangeEndpoint {
                    parent: vec![],
                    index: 2,
                    byte: 2,
                },
            ),
            (
                start.clone(),
                RangeEndpoint {
                    parent: vec![],
                    index: 4,
                    byte: 2,
                },
            ),
            (
                start.clone(),
                RangeEndpoint {
                    parent: vec![],
                    index: 0,
                    byte: 0,
                },
            ),
        ] {
            assert!(h.range_guard(&original.document, a, b).is_err());
        }
        let g = h.range_guard(&original.document, start, end).unwrap();
        for invalid in [
            "",
            "\r",
            "\0",
            &"x".repeat(16 * 1024 + 1),
            &"x\n".repeat(33),
        ] {
            assert!(
                h.review_range(&original.document, g.clone(), invalid)
                    .is_err()
            );
        }
        // Explicit empty newline-separated replacement paragraphs are not collapsed.
        let plan = h.review_range(&original.document, g, "\n\n").unwrap();
        assert_eq!(
            h.preview_range(&original.document, &plan).unwrap()[1],
            json!({"type":"p","children":[{"text":""}]})
        );
    }
    use super::*;
    use crate::rich_notes::TextPatch;

    fn document(raw: Value) -> RichNoteDocument {
        RichNoteDocument::from_value(raw).unwrap()
    }
    fn p(text: &str) -> Value {
        json!({"type":"p","children":[{"text":text}]})
    }
    fn list_item(text: &str) -> Value {
        json!({"type":"li","children":[{"type":"lic","children":[{"text":text}]}]})
    }
    fn fixture() -> RichNoteDocument {
        document(json!([
            {"type":"p","children":[{"text":"Plain"}]},
            {"type":"h2","id":"keep-heading","children":[{"text":"Marked","bold":true,"unknown":{"keep":true}}]},
            {"type":"column_group","id":"keep-columns","gap":12,"children":[
                {"type":"column","width":"42%","children":[{"type":"p","children":[{"text":"First column"}]}]},
                {"type":"column","width":"58%","children":[{"type":"opaque","children":[{"text":"Never edit"}],"future":true}]}
            ]},
            {"type":"img","url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.webp",
                "id":"keep-image","width":245,"caption":[{"text":"Caption","italic":true}],"children":[{"text":""}],"unknown":{"keep":[1,null]}},
            {"type":"ul","children":[{"type":"li","children":[{"type":"lic","children":[{"text":"Existing item"}]}]}]},
            {"type":"customWidget","children":[{"text":"Opaque"}],"future":{"id":"keep-widget","metadata":[1,2]}}
        ]))
    }
    fn action(
        h: &mut StructureHistory,
        doc: &RichNoteDocument,
        path: NotePath,
        action: Action,
    ) -> RichNoteDocument {
        let guard = h.guard(doc, path).unwrap();
        let result = h.apply(doc, &guard, action).unwrap();
        assert!(result.changed);
        assert_eq!(result.epoch, h.epoch());
        result.document
    }

    #[test]
    fn insert_every_canonical_block_and_preserve_other_raw_nodes() {
        let original = fixture();
        let mut doc = original.clone();
        let mut h = StructureHistory::default();
        let additions = [
            (NewBlock::Paragraph, p("")),
            (
                NewBlock::Heading(3),
                json!({"type":"h3","children":[{"text":""}]}),
            ),
            (
                NewBlock::Quote,
                json!({"type":"blockquote","children":[{"text":""}]}),
            ),
            (
                NewBlock::BulletedList,
                json!({"type":"ul","children":[list_item("")]}),
            ),
            (
                NewBlock::NumberedList,
                json!({"type":"ol","children":[list_item("")]}),
            ),
        ];
        for (index, (kind, expected)) in additions.iter().enumerate() {
            let anchor = NotePath::root(index);
            doc = action(&mut h, &doc, anchor, Action::InsertAfter(*kind));
            assert_eq!(doc.as_value()[index + 1], *expected);
        }
        let got = doc.as_value().as_array().unwrap();
        let before = original.as_value().as_array().unwrap();
        assert_eq!(&got[6..], &before[1..]);
        let g = h.guard(&doc, NotePath::root(0)).unwrap();
        assert!(
            h.apply(&doc, &g, Action::InsertBefore(NewBlock::Heading(7)))
                .is_err()
        );
        assert!(
            h.apply(&doc, &g, Action::InsertBefore(NewBlock::ListItem))
                .is_err()
        );
        assert_eq!(g.epoch(), h.epoch());
        for _ in 0..additions.len() {
            doc = h.undo(&doc).unwrap().document;
        }
        assert_eq!(doc, original);
        assert!(!h.can_undo() && h.can_redo());
        for _ in 0..additions.len() {
            doc = h.redo(&doc).unwrap().document;
        }
        assert_eq!(doc.as_value().as_array().unwrap().len(), 11);
    }

    #[test]
    fn raw_move_exact_media_opaque_and_nested_columns_without_reconstruction() {
        let original = fixture();
        let mut h = StructureHistory::default();
        let doc = action(
            &mut h,
            &original,
            NotePath::root(3),
            Action::Move { to_index: 0 },
        );
        assert_eq!(doc.as_value()[0], original.as_value()[3]);
        let doc = action(
            &mut h,
            &doc,
            NotePath::root(5),
            Action::Move { to_index: 1 },
        );
        assert_eq!(doc.as_value()[1], original.as_value()[5]);
        let group = doc
            .as_value()
            .as_array()
            .unwrap()
            .iter()
            .position(|n| node_kind(n) == Some("column_group"))
            .unwrap();
        let before_group = doc.as_value()[group].clone();
        let doc = action(
            &mut h,
            &doc,
            NotePath::root(group).child(0).child(0),
            Action::InsertAfter(NewBlock::Heading(2)),
        );
        let mut expected_group = before_group;
        expected_group["children"][0]["children"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type":"h2","children":[{"text":""}]}));
        assert_eq!(doc.as_value()[group], expected_group);
        assert_eq!(doc.as_value()[0], original.as_value()[3]);
        assert_eq!(doc.as_value()[1], original.as_value()[5]);
        assert!(h.guard(&doc, NotePath::root(group).child(0)).is_err());
        assert!(h.guard(&doc, NotePath::root(0).caption(0)).is_err());
        assert!(h.guard(&doc, NotePath::root(0).child(0)).is_err());
        assert!(h.guard(&doc, NotePath::root(1).child(0)).is_err());
        let mut undo = doc;
        for _ in 0..3 {
            undo = h.undo(&undo).unwrap().document;
        }
        assert_eq!(undo, original);
    }

    #[test]
    fn list_items_and_new_path_remap_require_safe_nonempty_containers() {
        let mut h = StructureHistory::default();
        let raw = document(json!([p("A"),p("B"),{"type":"ol","children":[list_item("One")]}]));
        let doc = action(
            &mut h,
            &raw,
            NotePath::root(2).child(0),
            Action::InsertAfter(NewBlock::ListItem),
        );
        assert_eq!(doc.as_value()[2]["children"][1], list_item(""));
        let doc = action(
            &mut h,
            &doc,
            NotePath::root(2),
            Action::Move { to_index: 0 },
        );
        let g = h.guard(&doc, NotePath::root(0).child(1)).unwrap();
        assert!(!h.removal_needs_confirmation(&doc, &g).unwrap());
        let doc = h
            .apply(
                &doc,
                &g,
                Action::Remove {
                    confirmed_existing: false,
                },
            )
            .unwrap()
            .document;
        let g = h.guard(&doc, NotePath::root(0).child(0)).unwrap();
        assert!(
            h.apply(
                &doc,
                &g,
                Action::Remove {
                    confirmed_existing: true
                }
            )
            .is_err()
        );
        assert!(
            h.apply(&doc, &g, Action::InsertAfter(NewBlock::Paragraph))
                .is_err()
        );
        let g = h.guard(&doc, NotePath::root(1)).unwrap();
        assert!(h.removal_needs_confirmation(&doc, &g).unwrap());
        assert!(
            h.apply(
                &doc,
                &g,
                Action::Remove {
                    confirmed_existing: false
                }
            )
            .is_err()
        );
        let after = h
            .apply(
                &doc,
                &g,
                Action::Remove {
                    confirmed_existing: true,
                },
            )
            .unwrap()
            .document;
        assert_eq!(after.as_value().as_array().unwrap().len(), 2);
        assert_eq!(h.undo(&after).unwrap().document, doc);
    }

    #[test]
    fn no_removal_of_opaque_media_columns_or_unknown_metadata_even_confirmed() {
        let doc = fixture();
        let mut h = StructureHistory::default();
        for i in [1, 2, 3, 5] {
            let guard = h.guard(&doc, NotePath::root(i)).unwrap();
            assert!(h.removal_needs_confirmation(&doc, &guard).is_err());
            assert!(
                h.apply(
                    &doc,
                    &guard,
                    Action::Remove {
                        confirmed_existing: true
                    }
                )
                .is_err()
            );
        }
        assert!(!h.can_undo());
        let single = document(json!([p("only")]));
        let g = h.guard(&single, NotePath::root(0)).unwrap();
        assert!(
            h.apply(
                &single,
                &g,
                Action::Remove {
                    confirmed_existing: true
                }
            )
            .is_err()
        );
        let malformed = document(
            json!([{"type":"p","children":[{"text":"known","futureMark":{"keep":true}}]},p("other")]),
        );
        let g = h.guard(&malformed, NotePath::root(0)).unwrap();
        assert!(
            h.apply(
                &malformed,
                &g,
                Action::Remove {
                    confirmed_existing: true
                }
            )
            .is_err()
        );
    }

    #[test]
    fn confirmed_private_image_removal_is_exact_reversible_and_opaque_safe() {
        let image = json!({"type":"img",
            "url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.webp",
            "caption":[{"text":"private","italic":true,"future":1}],"children":[{"text":"","future":true}],
            "width":"42%","unknown":{"keep":[null,3]}});
        let opaque =
            json!({"type":"img","url":"https://example.invalid/a.png","children":[{"text":""}]});
        let original = document(json!([image.clone(), opaque.clone(), p("same"),
            {"type":"column_group","metadata":9,"children":[
                {"type":"column","width":"50%","children":[image.clone(),p("column")]},
                {"type":"column","width":"50%","children":[image.clone()]},
            ]},
            {"type":"img","url":image["url"],"children":[p("opaque child")]}
        ]));
        for path in [NotePath::root(0), NotePath::root(3).child(0).child(0)] {
            let mut h = StructureHistory::default();
            let g = h.guard(&original, path).unwrap();
            assert_eq!(
                h.selection_info(&original, &g).unwrap().removal,
                Removal::ConfirmImage
            );
            assert!(
                h.apply(&original, &g, Action::RemoveImage { confirmed: false })
                    .is_err()
            );
            let expected = h.preview_image_removal(&original, &g).unwrap();
            let changed = h
                .apply(&original, &g, Action::RemoveImage { confirmed: true })
                .unwrap()
                .document;
            assert_eq!(changed.as_value(), &expected);
            assert_eq!(h.undo(&changed).unwrap().document, original);
            assert_eq!(h.redo(&original).unwrap().document, changed);
            assert!(
                h.apply(&changed, &g, Action::RemoveImage { confirmed: true })
                    .is_err()
            );
        }
        let mut h = StructureHistory::default();
        for path in [
            NotePath::root(1),
            NotePath::root(3).child(1).child(0),
            NotePath::root(4),
        ] {
            let g = h.guard(&original, path).unwrap();
            assert_eq!(
                h.selection_info(&original, &g).unwrap().removal,
                Removal::Unavailable
            );
            assert!(
                h.apply(&original, &g, Action::RemoveImage { confirmed: true })
                    .is_err()
            );
        }
        assert!(!h.can_undo());
    }

    #[test]
    fn stale_path_epoch_raw_or_new_document_cannot_retarget_duplicate_nodes() {
        let raw = document(json!([p("same"), p("same"), p("other")]));
        let mut h = StructureHistory::default();
        let g = h.guard(&raw, NotePath::root(1)).unwrap();
        assert_eq!(g.path(), &NotePath::root(1));
        let other = StructureHistory::default();
        assert_ne!(g.epoch(), other.epoch());
        let same = h.apply(&raw, &g, Action::Move { to_index: 0 }).unwrap();
        assert!(!same.changed);
        assert_eq!(same.document, raw);
        assert_eq!(same.epoch, g.epoch());
        assert!(!h.can_undo());
        let mut changed = raw.clone();
        changed
            .apply_text_patches(&[TextPatch {
                path: NotePath::root(2).child(0),
                expected: "other".into(),
                replacement: "later".into(),
            }])
            .unwrap();
        assert!(h.apply(&changed, &g, Action::Move { to_index: 0 }).is_err());
        let inserted = action(
            &mut h,
            &raw,
            NotePath::root(0),
            Action::InsertBefore(NewBlock::Paragraph),
        );
        assert!(
            h.apply(&inserted, &g, Action::Move { to_index: 0 })
                .is_err()
        );
        let mut changed = inserted.clone();
        changed
            .apply_text_patches(&[TextPatch {
                path: NotePath::root(0).child(0),
                expected: "".into(),
                replacement: "typed".into(),
            }])
            .unwrap();
        let fresh = h.guard(&changed, NotePath::root(0)).unwrap();
        // A changed materialized candidate cannot inherit unconfirmed new-node
        // eligibility at the same path. The user must explicitly confirm removal.
        assert!(h.removal_needs_confirmation(&changed, &fresh).unwrap());
        assert!(
            h.apply(
                &changed,
                &fresh,
                Action::Remove {
                    confirmed_existing: false
                }
            )
            .is_err()
        );
        assert!(h.can_undo());
    }

    #[test]
    fn history_undo_never_erases_later_text_edits_and_redo_is_branch_guarded() {
        let original = document(json!([p("Before"), p("Same")]));
        let mut h = StructureHistory::default();
        let g = h.guard(&original, NotePath::root(0)).unwrap();
        let epoch = h.epoch();
        let noop = h
            .apply(&original, &g, Action::Move { to_index: 0 })
            .unwrap();
        assert!(!noop.changed);
        assert_eq!(noop.epoch, epoch);
        assert!(!h.can_undo());
        let doc = action(
            &mut h,
            &original,
            NotePath::root(0),
            Action::InsertAfter(NewBlock::Paragraph),
        );
        let mut later = doc.clone();
        later
            .apply_text_patches(&[TextPatch {
                path: NotePath::root(1).child(0),
                expected: "".into(),
                replacement: "later unsent text".into(),
            }])
            .unwrap();
        let epoch = h.epoch();
        assert!(h.undo(&later).is_err());
        assert_eq!(h.epoch(), epoch);
        assert!(h.can_undo() && !h.can_redo());
        assert_eq!(
            later.as_value()[1]["children"][0]["text"],
            "later unsent text"
        );
        let undo = h.undo(&doc).unwrap();
        assert_eq!(undo.document, original);
        assert!(h.can_redo() && !h.can_undo());
        let redo = h.redo(&undo.document).unwrap();
        assert_eq!(redo.document, doc);
        let undo = h.undo(&redo.document).unwrap();
        let branch = action(
            &mut h,
            &undo.document,
            NotePath::root(0),
            Action::InsertAfter(NewBlock::Quote),
        );
        assert!(!h.can_redo());
        assert_eq!(branch.as_value()[1]["type"], "blockquote");
        h.reset();
        assert!(!h.can_undo() && !h.can_redo());
    }

    #[test]
    fn bounded_local_history_and_oversized_document_stays_untouched() {
        let mut doc = document(json!([p("Start")]));
        let mut h = StructureHistory::default();
        for _ in 0..MAX_HISTORY_ENTRIES + 3 {
            let last = doc.as_value().as_array().unwrap().len() - 1;
            doc = action(
                &mut h,
                &doc,
                NotePath::root(last),
                Action::InsertAfter(NewBlock::Paragraph),
            );
        }
        assert_eq!(h.undo.len(), MAX_HISTORY_ENTRIES);
        assert!(h.bytes <= MAX_HISTORY_BYTES);
        for _ in 0..MAX_HISTORY_ENTRIES {
            doc = h.undo(&doc).unwrap().document;
        }
        assert!(!h.can_undo());
        assert_eq!(doc.as_value().as_array().unwrap().len(), 4);
        let oversized = document(json!([p(&"x".repeat(MAX_DOCUMENT_BYTES)), p("keep")]));
        let mut fresh = StructureHistory::default();
        assert!(fresh.guard(&oversized, NotePath::root(1)).is_err());
        assert!(!fresh.can_undo());
        assert_eq!(oversized.as_value()[1], p("keep"));
        fresh.reset();
    }
    #[test]
    fn partial_unicode_format_preserves_literal_text_and_known_marks_exactly() {
        let original = document(json!([
            {"type":"p","id":"parent-kept","children":[{"text":"Aé🙂B <img>","bold":false,"underline":true},{"text":" unchanged","italic":true}]},
            {"type":"customWidget","children":[{"text":"Opaque"}],"future":{"keep":true}}
        ]));
        let mut h = StructureHistory::default();
        let path = NotePath::root(0).child(0);
        let guard = h.mark_guard(&original, path.clone()).unwrap();
        assert_eq!(guard.epoch(), h.epoch());
        assert_eq!(guard.path(), &path);
        // Byte range for é🙂, not Unicode scalar offsets.
        let change = h
            .format(
                &original,
                &guard,
                Mark::Bold,
                true,
                MarkRange::Selection {
                    start: 1,
                    end: "Aé🙂".len(),
                },
            )
            .unwrap();
        assert!(change.changed);
        assert_eq!(change.focus, NotePath::root(0).child(1));
        let mut expected = original.as_value().clone();
        expected[0]["children"] = json!([
            {"text":"A","bold":false,"underline":true},
            {"text":"é🙂","bold":true,"underline":true},
            {"text":"B <img>","bold":false,"underline":true},
            {"text":" unchanged","italic":true}
        ]);
        assert_eq!(change.document.as_value(), &expected);
        assert!(
            h.format(
                &change.document,
                &guard,
                Mark::Italic,
                true,
                MarkRange::EntireLeaf
            )
            .is_err()
        );
        let undone = h.undo(&change.document).unwrap();
        assert_eq!(undone.document, original);
        assert_eq!(undone.focus, path);
        let redone = h.redo(&undone.document).unwrap();
        assert_eq!(redone.document.as_value(), &expected);
        assert_eq!(redone.focus, NotePath::root(0).child(1));
    }

    #[test]
    fn whole_metadata_leaf_format_requires_exact_supported_mark_and_no_metadata_duplication() {
        let original = fixture();
        let mut h = StructureHistory::default();
        let path = NotePath::root(1).child(0);
        let g = h.mark_guard(&original, path.clone()).unwrap();
        assert!(
            h.format(
                &original,
                &g,
                Mark::Italic,
                true,
                MarkRange::Selection { start: 0, end: 2 }
            )
            .is_err()
        );
        assert!(!h.can_undo());
        let changed = h
            .format(&original, &g, Mark::Bold, false, MarkRange::EntireLeaf)
            .unwrap();
        let mut expected = original.as_value().clone();
        expected[1]["children"][0]["bold"] = json!(false);
        assert_eq!(changed.document.as_value(), &expected);
        assert_eq!(h.undo(&changed.document).unwrap().document, original);
        let raw = document(
            json!([{"type":"p","children":[{"text":"Keep","code":{"unknown":true}},{"text":"Other"}]}]),
        );
        let g = h.mark_guard(&raw, NotePath::root(0).child(0)).unwrap();
        assert!(
            h.format(&raw, &g, Mark::Code, true, MarkRange::EntireLeaf)
                .is_err()
        );
        assert!(h.mark_guard(&original, NotePath::root(5).child(0)).is_err());
        assert!(h.mark_guard(&original, NotePath::root(3).child(0)).is_err());
        assert!(
            h.mark_guard(&document(json!([{"text":"root"}])), NotePath::root(0))
                .is_err()
        );
    }

    #[test]
    fn format_captions_columns_lists_and_links_without_reconstructing_elements() {
        let original = fixture();
        let mut h = StructureHistory::default();
        let mut doc = original.clone();
        for (path, mark) in [
            (NotePath::root(3).caption(0), Mark::Underline),
            (NotePath::root(2).child(0).child(0).child(0), Mark::Code),
            (
                NotePath::root(4).child(0).child(0).child(0),
                Mark::Strikethrough,
            ),
        ] {
            let g = h.mark_guard(&doc, path).unwrap();
            doc = h
                .format(&doc, &g, mark, true, MarkRange::EntireLeaf)
                .unwrap()
                .document;
        }
        let mut expected = original.as_value().clone();
        expected[3]["caption"][0]["underline"] = json!(true);
        expected[2]["children"][0]["children"][0]["children"][0]["code"] = json!(true);
        expected[4]["children"][0]["children"][0]["children"][0]["strikethrough"] = json!(true);
        assert_eq!(doc.as_value(), &expected);
        for _ in 0..3 {
            doc = h.undo(&doc).unwrap().document;
        }
        assert_eq!(doc, original);
        let link = document(
            json!([{"type":"p","children":[{"type":"a","url":"https://example.invalid","unknown":{"keep":true},"children":[{"text":"Literal link"}]}]}]),
        );
        let g = h
            .mark_guard(&link, NotePath::root(0).child(0).child(0))
            .unwrap();
        let changed = h
            .format(
                &link,
                &g,
                Mark::Italic,
                true,
                MarkRange::Selection { start: 0, end: 7 },
            )
            .unwrap()
            .document;
        assert_eq!(
            changed.as_value()[0]["children"][0]["url"],
            link.as_value()[0]["children"][0]["url"]
        );
        assert_eq!(
            changed.as_value()[0]["children"][0]["unknown"],
            link.as_value()[0]["children"][0]["unknown"]
        );
        assert_eq!(
            changed.as_value()[0]["children"][0]["children"],
            json!([{"text":"Literal","italic":true},{"text":" link"}])
        );
    }

    #[test]
    fn format_selection_bounds_noop_and_divergent_text_preserve_history() {
        let original = document(json!([{"type":"p","children":[{"text":"éX","bold":true}]}]));
        let mut h = StructureHistory::default();
        let path = NotePath::root(0).child(0);
        let g = h.mark_guard(&original, path.clone()).unwrap();
        for range in [
            MarkRange::Selection { start: 1, end: 2 },
            MarkRange::Selection { start: 2, end: 2 },
            MarkRange::Selection { start: 0, end: 9 },
        ] {
            assert!(h.format(&original, &g, Mark::Italic, true, range).is_err());
        }
        let no = h
            .format(
                &original,
                &g,
                Mark::Bold,
                true,
                MarkRange::Selection { start: 0, end: 2 },
            )
            .unwrap();
        assert!(!no.changed);
        assert_eq!(no.document, original);
        assert_eq!(no.epoch, g.epoch());
        assert!(!h.can_undo());
        let changed = h
            .format(&original, &g, Mark::Italic, true, MarkRange::EntireLeaf)
            .unwrap()
            .document;
        let mut divergent = changed.clone();
        divergent
            .apply_text_patches(&[TextPatch {
                path: path.clone(),
                expected: "éX".into(),
                replacement: "Paste literal <img>
next"
                    .into(),
            }])
            .unwrap();
        assert!(h.undo(&divergent).is_err());
        assert!(h.can_undo());
        assert_eq!(h.undo(&changed).unwrap().document, original);
        let empty = document(json!([p("")]));
        let g = h.mark_guard(&empty, NotePath::root(0).child(0)).unwrap();
        let marked = h
            .format(&empty, &g, Mark::Code, true, MarkRange::EntireLeaf)
            .unwrap();
        assert_eq!(
            marked.document.as_value()[0]["children"][0],
            json!({"text":"","code":true})
        );
    }
    #[test]
    fn private_width_fields_exact_reversible_and_fail_closed() {
        let image = json!({"type":"img","url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.webp",
            "caption":[{"text":"private caption","future":null}],"children":[{"text":""}],
            "width":"25%","future":{"keep":[null,7]}});
        let raw = json!([p("root"),{"type":"column_group","future":true,"children":[
            {"type":"column","width":"40%","future":"left","children":[image,p("left")]},
            {"type":"column","width":"60%","future":"right","children":[p("right")]}
        ]}, {"type":"img","url":"https://invalid.example/x.png","width":"10%","children":[{"text":""}]}]);
        let original = document(raw.clone());
        let mut history = StructureHistory::default();
        let path = NotePath::root(1).child(0).child(0);
        let guard = history.guard(&original, path.clone()).unwrap();
        let control = history
            .selection_info(&original, &guard)
            .unwrap()
            .width
            .unwrap();
        assert!(control.parse("101%").is_err());
        assert!(control.parse("701px").is_err());
        let action = control.parse("67%").unwrap();
        let mut expected = raw.clone();
        expected[1]["children"][0]["children"][0]["width"] = json!("67%");
        assert_eq!(
            history
                .preview_width_edit(&original, &guard, action)
                .unwrap(),
            expected
        );
        let changed = history.apply(&original, &guard, action).unwrap().document;
        assert_eq!(changed.as_value(), &expected);
        assert!(history.apply(&changed, &guard, action).is_err());
        let group = history.guard(&changed, NotePath::root(1)).unwrap();
        let control = history
            .selection_info(&changed, &group)
            .unwrap()
            .width
            .unwrap();
        assert!(control.parse("4%").is_err());
        let action = control.parse("65%").unwrap();
        expected[1]["children"][0]["width"] = json!("65%");
        expected[1]["children"][1]["width"] = json!("35%");
        let resized = history.apply(&changed, &group, action).unwrap().document;
        assert_eq!(resized.as_value(), &expected);
        assert_eq!(history.undo(&resized).unwrap().document, changed);
        assert_eq!(history.undo(&changed).unwrap().document, original);
        assert_eq!(history.redo(&original).unwrap().document, changed);
        assert_eq!(history.redo(&changed).unwrap().document, resized);
        let bad = history.guard(&resized, NotePath::root(2)).unwrap();
        assert!(
            history
                .selection_info(&resized, &bad)
                .unwrap()
                .width
                .is_none()
        );
        assert!(
            history
                .apply(&resized, &bad, Action::SetImageWidth(ImageWidth::Auto))
                .is_err()
        );
        let mut malformed = raw;
        malformed[1]["children"][0]["children"][0]["width"] = json!(null);
        let malformed = document(malformed);
        let mut history = StructureHistory::default();
        let guard = history.guard(&malformed, path).unwrap();
        assert!(
            history
                .selection_info(&malformed, &guard)
                .unwrap()
                .width
                .is_none()
        );
        assert!(
            history
                .apply(&malformed, &guard, Action::SetImageWidth(ImageWidth::Auto))
                .is_err()
        );
        assert!(!history.can_undo());
    }

    #[test]
    fn canonical_root_two_columns_and_nested_block_edit_preserve_widths() {
        let original = fixture();
        let mut h = StructureHistory::default();
        let root = h.guard(&original, NotePath::root(0)).unwrap();
        let info = h.selection_info(&original, &root).unwrap();
        assert_eq!(info.insertion, InsertKind::RootBlock);
        assert_eq!(info.removal, Removal::ConfirmAccepted);
        assert!(info.text_style);
        let doc = h
            .apply(&original, &root, Action::InsertAfter(NewBlock::TwoColumns))
            .unwrap()
            .document;
        let col = json!({"type":"column","width":"50%","children":[p("")]});
        assert_eq!(
            doc.as_value()[1],
            json!({"type":"column_group","children":[col.clone(),col]})
        );
        let nested = h.guard(&doc, NotePath::root(1).child(0).child(0)).unwrap();
        let info = h.selection_info(&doc, &nested).unwrap();
        assert_eq!(info.insertion, InsertKind::ColumnBlock);
        assert_eq!(info.removal, Removal::Unavailable);
        let nested_group = h
            .apply(&doc, &nested, Action::InsertAfter(NewBlock::TwoColumns))
            .unwrap()
            .document;
        let mut expected_nested = doc.as_value().clone();
        expected_nested[1]["children"][0]["children"]
            .as_array_mut()
            .unwrap()
            .insert(
                1,
                json!({
                    "type":"column_group","children":[
                        {"type":"column","width":"50%","children":[p("")]},
                        {"type":"column","width":"50%","children":[p("")]}
                    ]
                }),
            );
        assert_eq!(nested_group.as_value(), &expected_nested);
        assert_eq!(
            nested_group.as_value()[1]["children"][0]["children"][1],
            json!({
                "type":"column_group","children":[
                    {"type":"column","width":"50%","children":[p("")]},
                    {"type":"column","width":"50%","children":[p("")]}
                ]
            })
        );
        assert!(
            !StructureHistory::selectable(&nested_group, &NotePath::root(1).child(0)),
            "column membership is not a block sibling container"
        );
        assert!(h.guard(&nested_group, NotePath::root(1).child(0)).is_err());
        let list_item = h.guard(&doc, NotePath::root(5).child(0)).unwrap();
        assert!(
            h.apply(&doc, &list_item, Action::InsertAfter(NewBlock::TwoColumns))
                .is_err()
        );
        assert!(
            h.guard(&doc, NotePath::root(6).child(0)).is_err(),
            "opaque container children are not an insertion route"
        );
        let inner = h
            .guard(
                &nested_group,
                NotePath::root(1).child(0).child(1).child(0).child(0),
            )
            .unwrap();
        let inner_changed = h
            .apply(
                &nested_group,
                &inner,
                Action::SetTextBlock(NewBlock::Heading(2)),
            )
            .unwrap()
            .document;
        assert_eq!(
            inner_changed.as_value()[1]["children"][0]["children"][1]["children"][0]["children"][0],
            json!({"type":"h2","children":[{"text":""}]})
        );
        assert_eq!(h.undo(&inner_changed).unwrap().document, nested_group);
        assert_eq!(h.undo(&nested_group).unwrap().document, doc);
        assert_eq!(h.redo(&doc).unwrap().document, nested_group);
        assert_eq!(h.redo(&nested_group).unwrap().document, inner_changed);
        assert_eq!(h.undo(&inner_changed).unwrap().document, nested_group);
        assert_eq!(h.undo(&nested_group).unwrap().document, doc);
        let nested = h.guard(&doc, NotePath::root(1).child(0).child(0)).unwrap();
        let changed = h
            .apply(&doc, &nested, Action::SetTextBlock(NewBlock::Heading(2)))
            .unwrap()
            .document;
        assert_eq!(changed.as_value()[1]["children"][0]["width"], "50%");
        assert_eq!(
            changed.as_value()[1]["children"][0]["children"][0],
            json!({"type":"h2","children":[{"text":""}]})
        );
        assert_eq!(
            changed.as_value()[1]["children"][1],
            doc.as_value()[1]["children"][1]
        );
        let doc = h.undo(&changed).unwrap().document;
        assert_eq!(h.undo(&doc).unwrap().document, original);
    }

    #[test]
    fn nested_column_insertion_respects_editable_path_budget() {
        let mut nested = p("");
        for _ in 0..31 {
            nested = json!({"type":"column_group","children":[
                {"type":"column","width":"50%","children":[nested]},
                {"type":"column","width":"50%","children":[p("")]}
            ]});
        }
        let document = document(json!([nested]));
        let mut steps = Vec::new();
        for _ in 0..31 {
            steps.extend([PathStep::Child(0), PathStep::Child(0)]);
        }
        let path = NotePath { root: 0, steps };
        let mut history = StructureHistory::default();
        let guard = history.guard(&document, path).unwrap();
        assert!(
            history
                .apply(&document, &guard, Action::InsertAfter(NewBlock::TwoColumns))
                .is_err()
        );
        assert!(!history.can_undo());
    }

    #[test]
    fn explicit_simple_text_style_changes_only_type_and_undoes_exactly() {
        let raw = document(
            json!([{"type":"p","children":[{"text":"Marked","bold":true},{"text":"literal <img>"}]},
            {"type":"p","future":{"keep":true},"children":[{"text":"Opaque block metadata"}]},p("Other")]),
        );
        let mut h = StructureHistory::default();
        let g = h.guard(&raw, NotePath::root(0)).unwrap();
        let changed = h
            .apply(&raw, &g, Action::SetTextBlock(NewBlock::Heading(3)))
            .unwrap();
        let mut expected = raw.as_value().clone();
        expected[0]["type"] = json!("h3");
        assert_eq!(changed.document.as_value(), &expected);
        let g = h.guard(&changed.document, NotePath::root(1)).unwrap();
        assert!(!h.selection_info(&changed.document, &g).unwrap().text_style);
        assert!(
            h.apply(&changed.document, &g, Action::SetTextBlock(NewBlock::Quote))
                .is_err()
        );
        let g = h.guard(&changed.document, NotePath::root(0)).unwrap();
        assert!(
            h.apply(
                &changed.document,
                &g,
                Action::SetTextBlock(NewBlock::BulletedList)
            )
            .is_err()
        );
        let no = h
            .apply(
                &changed.document,
                &g,
                Action::SetTextBlock(NewBlock::Heading(3)),
            )
            .unwrap();
        assert!(!no.changed);
        assert_eq!(no.epoch, g.epoch());
        assert_eq!(h.undo(&changed.document).unwrap().document, raw);
    }
}
