//! Lossless Plate JSON adapter for a native GM note-editing proof.
//!
//! The original JSON is authoritative. Descriptors borrow only understood
//! display fields; editing replaces an explicitly selected text leaf, never
//! reconstructs a paragraph or serializes a simplified document. Unsupported
//! nodes remain opaque, including their children. This is not a full rich-text
//! editor engine or a player-safe projection.

use serde_json::Value;
use std::{collections::HashSet, fmt};

const MAX_DESCRIPTOR_DEPTH: usize = 64;
const MAX_RASTER_DATA_URL: usize = 14 * 1024 * 1024;

/// A typed path from the top-level Slate/Plate array. A caption is distinct
/// from an image's structural (void) children. Arbitrary JSON property names
/// and pointers cannot be supplied as text-edit paths.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct NotePath {
    pub root: usize,
    pub steps: Vec<PathStep>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum PathStep {
    Child(usize),
    Caption(usize),
}

impl NotePath {
    pub(crate) fn root(index: usize) -> Self {
        Self {
            root: index,
            steps: Vec::new(),
        }
    }

    pub(crate) fn child(&self, index: usize) -> Self {
        self.extend(PathStep::Child(index))
    }

    pub(crate) fn caption(&self, index: usize) -> Self {
        self.extend(PathStep::Caption(index))
    }

    fn extend(&self, step: PathStep) -> Self {
        let mut result = self.clone();
        result.steps.push(step);
        result
    }
}

/// Known formatting for the first native view. Additional marks and arbitrary
/// properties are preserved in the raw leaf, regardless of renderer support.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct TextMarks {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub code: bool,
}

impl TextMarks {
    fn from_leaf(node: &Value) -> Self {
        let enabled = |name: &str| node.get(name).and_then(Value::as_bool) == Some(true);
        Self {
            bold: enabled("bold"),
            italic: enabled("italic"),
            underline: enabled("underline"),
            strikethrough: enabled("strikethrough"),
            code: enabled("code"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextLeaf<'document> {
    pub path: NotePath,
    pub text: &'document str,
    pub marks: TextMarks,
    pub caption: bool,
}

/// A recognized numeric pixel size or percentage. Unrecognized width syntax
/// remains in JSON without being interpreted as executable styling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum DisplayWidth {
    Pixels(f64),
    Percent(f64),
}

impl DisplayWidth {
    pub(crate) fn from_value(value: Option<&Value>) -> Option<Self> {
        let value = value?;
        if let Some(pixels) = value.as_f64() {
            return (pixels.is_finite() && pixels > 0.0).then_some(Self::Pixels(pixels));
        }
        let percent = value.as_str()?.strip_suffix('%')?.parse::<f64>().ok()?;
        (percent.is_finite() && percent > 0.0 && percent <= 100.0).then_some(Self::Percent(percent))
    }
}

/// A local raster candidate for a GM-only renderer. This classifies the URL
/// shape, not its bytes: the renderer must still decode with dimensions and
/// allocation limits. Never fetch arbitrary URLs, resolve a path outside the
/// campaign package, or use an image as public output based on this descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImageSource<'document> {
    EmbeddedRaster(&'document str),
    ManagedAsset(&'document str),
    Unsupported,
}

impl<'document> ImageSource<'document> {
    pub(crate) fn from_url(url: Option<&'document str>) -> Self {
        let Some(url) = url else {
            return Self::Unsupported;
        };
        for prefix in [
            "data:image/png;base64,",
            "data:image/jpeg;base64,",
            "data:image/webp;base64,",
        ] {
            if let Some(payload) = url.strip_prefix(prefix) {
                return if !payload.is_empty() && url.len() <= MAX_RASTER_DATA_URL {
                    Self::EmbeddedRaster(url)
                } else {
                    Self::Unsupported
                };
            }
        }
        let Some(filename) = url.strip_prefix("assets/") else {
            return Self::Unsupported;
        };
        let Some((hash, extension)) = filename.split_once('.') else {
            return Self::Unsupported;
        };
        if hash.len() == 64
            && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
            && matches!(extension, "png" | "jpg" | "webp")
        {
            Self::ManagedAsset(url)
        } else {
            Self::Unsupported
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BlockKind<'document> {
    Paragraph,
    Heading(u8),
    Quote,
    BulletedList,
    NumberedList,
    ListItem,
    ListItemContent,
    ColumnGroup,
    Column {
        width: Option<DisplayWidth>,
    },
    Link,
    Mention(crate::note_mentions::Mention<'document>),
    Image {
        source: ImageSource<'document>,
        width: Option<DisplayWidth>,
        alt: Option<&'document str>,
    },
    Divider,
}

impl BlockKind<'_> {
    fn follows_children(&self) -> bool {
        !matches!(self, Self::Image { .. } | Self::Divider | Self::Mention(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnsupportedReason {
    UnknownNodeType,
    MalformedNode,
    UnsupportedCaption,
    DepthLimit,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Block<'document> {
    pub path: NotePath,
    pub kind: BlockKind<'document>,
    /// For an image, these are caption nodes only; its placeholder children
    /// are kept in the raw document and are not editable text.
    pub children: Vec<NoteNode<'document>>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NoteNode<'document> {
    Text(TextLeaf<'document>),
    Block(Block<'document>),
    Unsupported {
        path: NotePath,
        node_type: Option<&'document str>,
        reason: UnsupportedReason,
    },
}

/// A text patch identifies the expected current value as well as the path.
/// It cannot be applied to a leaf changed since the draft field was created.
/// The UI must separately retain record identity and the host's revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextPatch {
    pub path: NotePath,
    pub expected: String,
    pub replacement: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NoteError {
    InvalidDocument,
    InvalidPath(NotePath),
    StaleText(NotePath),
    DuplicatePath(NotePath),
    UncommittedInput,
    ImageDraftPending,
    RangeDraftPending,
    ContinuousDraftPending,
    WidthDraftPending,
    DetachedInput,
}

impl fmt::Display for NoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDocument => f.write_str("Expected a nonempty Plate document array."),
            Self::ImageDraftPending => f.write_str("Insert, replace or discard the pending private note image before applying or saving the owner."),
            Self::RangeDraftPending => f.write_str("Confirm or discard the pending private text range before applying or saving the owner."),
            Self::ContinuousDraftPending => f.write_str("Keep or discard the pending continuous private note edit before applying or saving the owner."),
            Self::WidthDraftPending => f.write_str("Apply or discard the pending private width input before applying or saving the owner."),
            Self::UncommittedInput => f.write_str("Finish the private note input composition before submitting or changing structure."),
            Self::DetachedInput => f.write_str("Late private note input retained; copy or discard it explicitly before continuing."),
            Self::InvalidPath(path) => {
                write!(f, "Note path is not an editable text leaf: {path:?}.")
            }
            Self::StaleText(path) => {
                write!(f, "Note text changed since the draft was opened: {path:?}.")
            }
            Self::DuplicatePath(path) => {
                write!(f, "Note edit contains a duplicate text path: {path:?}.")
            }
        }
    }
}

impl std::error::Error for NoteError {}

/// Lossless structured document; no normalization or editor-format conversion.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RichNoteDocument {
    value: Value,
}

impl RichNoteDocument {
    pub(crate) fn from_value(value: Value) -> Result<Self, NoteError> {
        if value.as_array().is_none_or(Vec::is_empty) {
            return Err(NoteError::InvalidDocument);
        }
        Ok(Self { value })
    }

    pub(crate) fn as_value(&self) -> &Value {
        &self.value
    }

    pub(crate) fn into_value(self) -> Value {
        self.value
    }

    /// Build a read-only outline of supported blocks and their editable leaves.
    /// Unknown or deeply nested content receives an opaque placeholder, not
    /// a flattened/reconstructed representation.
    pub(crate) fn nodes(&self) -> Vec<NoteNode<'_>> {
        self.value
            .as_array()
            .expect("RichNoteDocument always holds an array")
            .iter()
            .enumerate()
            .map(|(index, node)| describe(node, NotePath::root(index), false))
            .collect()
    }

    /// Convenience for a constrained native text-leaf editor.
    pub(crate) fn text_leaves(&self) -> Vec<TextLeaf<'_>> {
        fn collect<'a>(node: NoteNode<'a>, leaves: &mut Vec<TextLeaf<'a>>) {
            match node {
                NoteNode::Text(leaf) => leaves.push(leaf),
                NoteNode::Block(block) => {
                    for child in block.children {
                        collect(child, leaves);
                    }
                }
                NoteNode::Unsupported { .. } => {}
            }
        }
        let mut leaves = Vec::new();
        for node in self.nodes() {
            collect(node, &mut leaves);
        }
        leaves
    }

    /// Apply an entire draft atomically. Validate every path and expected text
    /// before replacing any field. No-op edits preserve the identical JSON.
    /// The only writable value is the selected leaf's existing "text" string.
    pub(crate) fn apply_text_patches(&mut self, patches: &[TextPatch]) -> Result<bool, NoteError> {
        let mut seen = HashSet::new();
        let mut changed = false;
        for patch in patches {
            if !seen.insert(&patch.path) {
                return Err(NoteError::DuplicatePath(patch.path.clone()));
            }
            let current = editable_text(&self.value, &patch.path)
                .ok_or_else(|| NoteError::InvalidPath(patch.path.clone()))?;
            if current != patch.expected {
                return Err(NoteError::StaleText(patch.path.clone()));
            }
            changed |= current != patch.replacement;
        }
        if !changed {
            return Ok(false);
        }

        // Work on a candidate for failure atomicity. No patch can change the
        // structure or identity of another path because only strings change.
        let mut candidate = self.value.clone();
        for patch in patches {
            if patch.expected == patch.replacement {
                continue;
            }
            let text = mutable_leaf_text(&mut candidate, &patch.path)
                .ok_or_else(|| NoteError::InvalidPath(patch.path.clone()))?;
            *text = Value::String(patch.replacement.clone());
        }
        self.value = candidate;
        Ok(true)
    }

    #[cfg(test)]
    pub(crate) fn replace_text(
        &mut self,
        path: &NotePath,
        expected: &str,
        replacement: &str,
    ) -> Result<bool, NoteError> {
        self.apply_text_patches(&[TextPatch {
            path: path.clone(),
            expected: expected.to_owned(),
            replacement: replacement.to_owned(),
        }])
    }
}

fn leaf_text(node: &Value) -> Option<&str> {
    // A typed element with a coincidental "text" property is not a leaf.
    // Future/unknown node shapes must not become editable accidentally.
    let object = node.as_object()?;
    if object.contains_key("type") || object.contains_key("children") {
        return None;
    }
    object.get("text")?.as_str()
}

fn block_kind(node: &Value) -> Option<BlockKind<'_>> {
    let kind = node.get("type")?.as_str()?;
    // Every accepted Plate element has children, even a void image. A
    // malformed element is preserved but cannot be edited by this adapter.
    if node.get("children")?.as_array()?.is_empty() {
        return None;
    }
    Some(match kind {
        "p" => BlockKind::Paragraph,
        "h1" => BlockKind::Heading(1),
        "h2" => BlockKind::Heading(2),
        "h3" => BlockKind::Heading(3),
        "h4" => BlockKind::Heading(4),
        "h5" => BlockKind::Heading(5),
        "h6" => BlockKind::Heading(6),
        "blockquote" => BlockKind::Quote,
        "ul" => BlockKind::BulletedList,
        "ol" => BlockKind::NumberedList,
        "li" => BlockKind::ListItem,
        "lic" => BlockKind::ListItemContent,
        "column_group" | "columnGroup" => BlockKind::ColumnGroup,
        "column" => BlockKind::Column {
            width: DisplayWidth::from_value(node.get("width")),
        },
        "a" => BlockKind::Link,
        crate::note_mentions::TYPE => BlockKind::Mention(crate::note_mentions::parse(node)?),
        "img" => BlockKind::Image {
            source: ImageSource::from_url(node.get("url").and_then(Value::as_str)),
            width: DisplayWidth::from_value(node.get("width")),
            alt: node.get("alt").and_then(Value::as_str),
        },
        "hr" => BlockKind::Divider,
        _ => return None,
    })
}

fn describe(node: &Value, path: NotePath, caption: bool) -> NoteNode<'_> {
    let node_type = node.get("type").and_then(Value::as_str);
    let unsupported = |path: NotePath, reason| NoteNode::Unsupported {
        path,
        node_type,
        reason,
    };
    if path.steps.len() > MAX_DESCRIPTOR_DEPTH {
        return unsupported(path, UnsupportedReason::DepthLimit);
    }
    if let Some(text) = leaf_text(node) {
        return NoteNode::Text(TextLeaf {
            path,
            text,
            marks: TextMarks::from_leaf(node),
            caption,
        });
    }
    // Plate's current image caption is an array of text leaves. Preserve
    // other caption encodings opaquely rather than guessing their semantics.
    if caption {
        return unsupported(path, UnsupportedReason::UnsupportedCaption);
    }
    let Some(kind) = block_kind(node) else {
        let reason = if node_type.is_some() {
            UnsupportedReason::UnknownNodeType
        } else {
            UnsupportedReason::MalformedNode
        };
        return unsupported(path, reason);
    };
    let children = if matches!(kind, BlockKind::Image { .. }) {
        node.get("caption")
            .and_then(Value::as_array)
            .map(|caption| {
                caption
                    .iter()
                    .enumerate()
                    .map(|(index, child)| describe(child, path.caption(index), true))
                    .collect()
            })
            .unwrap_or_default()
    } else if kind.follows_children() {
        node.get("children")
            .and_then(Value::as_array)
            .expect("block_kind checked children")
            .iter()
            .enumerate()
            .map(|(index, child)| describe(child, path.child(index), false))
            .collect()
    } else {
        Vec::new()
    };
    NoteNode::Block(Block {
        path,
        kind,
        children,
    })
}

/// Revalidate the path against the same block/leaf policy as the outline,
/// instead of treating any JSON object containing "text" as editable.
fn editable_text<'document>(document: &'document Value, path: &NotePath) -> Option<&'document str> {
    if path.steps.len() > MAX_DESCRIPTOR_DEPTH {
        return None;
    }
    let mut node = document.as_array()?.get(path.root)?;
    for (index, step) in path.steps.iter().enumerate() {
        let kind = block_kind(node)?;
        node = match *step {
            PathStep::Child(child) if kind.follows_children() => {
                node.get("children")?.as_array()?.get(child)?
            }
            PathStep::Caption(child)
                if matches!(kind, BlockKind::Image { .. }) && index + 1 == path.steps.len() =>
            {
                node.get("caption")?.as_array()?.get(child)?
            }
            _ => return None,
        };
    }
    leaf_text(node)
}

/// Called only after policy validation against the original document. Walk a
/// candidate using typed array steps; no text edit can invalidate this path.
fn mutable_leaf_text<'document>(
    document: &'document mut Value,
    path: &NotePath,
) -> Option<&'document mut Value> {
    let mut node = document.as_array_mut()?.get_mut(path.root)?;
    for step in &path.steps {
        let (field, index) = match *step {
            PathStep::Child(index) => ("children", index),
            PathStep::Caption(index) => ("caption", index),
        };
        node = node.get_mut(field)?.as_array_mut()?.get_mut(index)?;
    }
    let text = node.as_object_mut()?.get_mut("text")?;
    text.is_string().then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rich_fixture() -> Value {
        json!([
            {"type":"h2","id":"heading","children":[{"text":"Session prep","bold":true}]},
            {"type":"p","id":"first","align":"center","children":[
                {"text":"Meet ","italic":true,"futureMark":{"color":"copper"}},
                {"type":"a","url":"https://example.invalid/reference","children":[{"text":"the courier","underline":true}]},
                {"text":" by the dock."}
            ]},
            {"type":"column_group","id":"columns","gap":12,"children":[
                {"type":"column","width":"42%","children":[
                    {"type":"p","children":[{"text":"First column","bold":true}]}
                ]},
                {"type":"column","width":"58%","children":[
                    {"type":"p","children":[{"text":"Second column","code":true}]},
                    {"type":"futureWidget","custom":{"text":"DO NOT EDIT metadata"},"children":[{"text":"Unsupported widget content"}]}
                ]}
            ]},
            {"type":"img","id":"portrait","url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.webp",
                "width":245,"alt":"A sketch","caption":[{"text":"The harbor","italic":true},{"text":" at night"}],
                "children":[{"text":""}],"resizeMetadata":{"locked":true}},
            {"type":"ul","children":[{"type":"li","children":[{"type":"lic","children":[{"text":"A clue","strikethrough":true}]}]}]},
            {"type":"customMention","targetId":"npc-secret","children":[{"text":"Hidden authoring representation"}],
                "metadata":{"text":"Opaque unknown node","future":[1,true,null]}}
        ])
    }

    #[test]
    fn parses_and_round_trips_an_entire_rich_document_without_normalizing() {
        let original = rich_fixture();
        let bytes = serde_json::to_vec(&original).unwrap();
        let document =
            RichNoteDocument::from_value(serde_json::from_slice(&bytes).unwrap()).unwrap();
        assert_eq!(document.as_value(), &original);
        assert_eq!(document.clone().into_value(), original);
        assert_eq!(serde_json::to_vec(document.as_value()).unwrap(), bytes);
        let outline = document.nodes();
        assert_eq!(outline.len(), 6);
        let NoteNode::Block(group) = &outline[2] else {
            panic!("expected columns")
        };
        assert_eq!(group.kind, BlockKind::ColumnGroup);
        let NoteNode::Block(column) = &group.children[0] else {
            panic!("expected column")
        };
        assert_eq!(
            column.kind,
            BlockKind::Column {
                width: Some(DisplayWidth::Percent(42.0))
            }
        );
        let NoteNode::Block(image) = &outline[3] else {
            panic!("expected image")
        };
        assert!(matches!(
            image.kind,
            BlockKind::Image {
                source: ImageSource::ManagedAsset(_),
                width: Some(DisplayWidth::Pixels(245.0)),
                alt: Some("A sketch")
            }
        ));
        assert_eq!(image.children.len(), 2);
        assert!(matches!(
            &outline[5],
            NoteNode::Unsupported {
                node_type: Some("customMention"),
                ..
            }
        ));
        let leaves = document.text_leaves();
        assert_eq!(
            leaves.iter().map(|leaf| leaf.text).collect::<Vec<_>>(),
            [
                "Session prep",
                "Meet ",
                "the courier",
                " by the dock.",
                "First column",
                "Second column",
                "The harbor",
                " at night",
                "A clue"
            ]
        );
        assert!(leaves[0].marks.bold);
        assert!(leaves[1].marks.italic);
        assert!(leaves[2].marks.underline);
        assert!(leaves[5].marks.code);
        assert!(leaves[6].caption);
        assert!(leaves[8].marks.strikethrough);
        assert!(!leaves.iter().any(|leaf| leaf.text.contains("DO NOT EDIT")));
    }

    #[test]
    fn targeted_edit_preserves_every_other_leaf_block_and_metadata() {
        let original = rich_fixture();
        let mut document = RichNoteDocument::from_value(original.clone()).unwrap();
        let path = NotePath::root(1).child(0);
        assert!(document.replace_text(&path, "Meet ", "Find the ").unwrap());
        let mut expected = original;
        expected[1]["children"][0]["text"] = json!("Find the ");
        assert_eq!(document.as_value(), &expected);
        assert!(
            !document
                .replace_text(&path, "Find the ", "Find the ")
                .unwrap()
        );
        assert_eq!(document.as_value(), &expected);
        // Committing/reopening the JSON does not drop unsupported fields.
        let reopened = RichNoteDocument::from_value(
            serde_json::from_str(&document.into_value().to_string()).unwrap(),
        )
        .unwrap();
        assert_eq!(reopened.as_value(), &expected);
    }

    #[test]
    fn multiple_edits_address_columns_and_captions_without_reconstructing_structure() {
        let original = rich_fixture();
        let mut document = RichNoteDocument::from_value(original.clone()).unwrap();
        let changes = [
            TextPatch {
                path: NotePath::root(2).child(0).child(0).child(0),
                expected: "First column".into(),
                replacement: "Revised column".into(),
            },
            TextPatch {
                path: NotePath::root(3).caption(0),
                expected: "The harbor".into(),
                replacement: "Harbor at dawn".into(),
            },
            TextPatch {
                path: NotePath::root(1).child(1).child(0),
                expected: "the courier".into(),
                replacement: "a witness".into(),
            },
        ];
        assert!(document.apply_text_patches(&changes).unwrap());
        let mut expected = original;
        expected[2]["children"][0]["children"][0]["children"][0]["text"] = json!("Revised column");
        expected[3]["caption"][0]["text"] = json!("Harbor at dawn");
        expected[1]["children"][1]["children"][0]["text"] = json!("a witness");
        assert_eq!(document.into_value(), expected);
    }

    #[test]
    fn rejected_paths_stale_values_and_duplicate_batch_are_atomic() {
        let original = rich_fixture();
        let mut document = RichNoteDocument::from_value(original.clone()).unwrap();
        for path in [
            NotePath::root(50),
            NotePath::root(0),
            NotePath::root(1).child(99),
            NotePath::root(3).child(0), // image placeholder is not editable
            NotePath::root(1).caption(0), // not an image
            NotePath::root(5).child(0), // unsupported subtree
            NotePath::root(2).child(1).child(1).child(0),
        ] {
            assert_eq!(
                document.replace_text(&path, "", "new"),
                Err(NoteError::InvalidPath(path))
            );
            assert_eq!(document.as_value(), &original);
        }
        let valid = TextPatch {
            path: NotePath::root(0).child(0),
            expected: "Session prep".into(),
            replacement: "New title".into(),
        };
        let stale = TextPatch {
            path: NotePath::root(1).child(0),
            expected: "old draft".into(),
            replacement: "must not apply".into(),
        };
        assert_eq!(
            document.apply_text_patches(&[valid.clone(), stale.clone()]),
            Err(NoteError::StaleText(stale.path))
        );
        assert_eq!(document.as_value(), &original);
        assert_eq!(
            document.apply_text_patches(&[valid.clone(), valid.clone()]),
            Err(NoteError::DuplicatePath(valid.path))
        );
        assert_eq!(document.as_value(), &original);
        assert!(!document.apply_text_patches(&[]).unwrap());
        assert_eq!(document.as_value(), &original);
    }

    #[test]
    fn malformed_and_unsupported_content_is_opaque_and_image_urls_are_local_candidates() {
        let original = json!([
            {"type":"future","text":"not a leaf","children":[{"text":"opaque"}]},
            {"type":"img","url":"https://example.invalid/remote.png","caption":[
                {"type":"custom","children":[{"text":"opaque caption"}]}
            ],"children":[{"text":""}]},
            {"type":"img","url":"assets/../../outside.png","children":[{"text":""}]},
            {"type":"img","url":"data:image/svg+xml;base64,PHN2Zy8+","children":[{"text":""}]},
            {"type":"p","children":[]},
            {"type":"img","url":"data:image/png;base64,AA==","children":[{"text":""}]},
            {"text":"top-level leaf","customMark":true}
        ]);
        let mut document = RichNoteDocument::from_value(original.clone()).unwrap();
        let nodes = document.nodes();
        for index in [1, 2, 3] {
            let NoteNode::Block(block) = &nodes[index] else {
                panic!("expected image")
            };
            assert!(matches!(
                block.kind,
                BlockKind::Image {
                    source: ImageSource::Unsupported,
                    ..
                }
            ));
        }
        let NoteNode::Block(embedded) = &nodes[5] else {
            panic!("expected image")
        };
        assert!(matches!(
            embedded.kind,
            BlockKind::Image {
                source: ImageSource::EmbeddedRaster(_),
                ..
            }
        ));
        assert_eq!(document.text_leaves().len(), 1);
        assert_eq!(document.text_leaves()[0].text, "top-level leaf");
        let unsupported_caption = NotePath::root(1).caption(0).child(0);
        assert!(matches!(
            document.replace_text(&unsupported_caption, "opaque caption", "new"),
            Err(NoteError::InvalidPath(_))
        ));
        assert_eq!(document.as_value(), &original);
        assert_eq!(
            RichNoteDocument::from_value(json!([])),
            Err(NoteError::InvalidDocument)
        );
        assert_eq!(
            RichNoteDocument::from_value(json!({"text":"not a document array"})),
            Err(NoteError::InvalidDocument)
        );
    }

    #[test]
    fn deep_content_is_preserved_without_exposing_unbounded_edit_paths() {
        let mut node = json!({"text":"Deep leaf"});
        for _ in 0..MAX_DESCRIPTOR_DEPTH + 1 {
            node = json!({"type":"p","children":[node]});
        }
        let original = json!([node]);
        let mut document = RichNoteDocument::from_value(original.clone()).unwrap();
        assert!(document.text_leaves().is_empty());
        let path = NotePath {
            root: 0,
            steps: vec![PathStep::Child(0); MAX_DESCRIPTOR_DEPTH + 1],
        };
        assert!(matches!(
            document.replace_text(&path, "Deep leaf", "new"),
            Err(NoteError::InvalidPath(_))
        ));
        assert_eq!(document.into_value(), original);
    }
}
