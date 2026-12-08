//! Isolated local Plate-compatible note image authoring.
//!
//! The owning editor materializes the current text candidate and applies the
//! resulting exact JSON through its existing bounded StructureHistory as ONE
//! local structural change. This helper owns no undo stack, host command,
//! asset import, persistence, filesystem URL resolver, or Presenter action.
//! The caller uses the existing explicit picker, bounded worker file read and
//! shared media preparation. Raw paths never enter the note document.
use crate::rich_notes::{ImageSource, NotePath, PathStep, RichNoteDocument};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{self, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_PATH_BYTES: usize = 32768;
// Same conservative local source/candidate limits as rich_note_structure.
// The outer record RPC has its own full-document plus envelope budget.
const MAX_DOCUMENT_BYTES: usize = 16 * 1024 * 1024;
const MAX_DOCUMENT_VALUES: usize = 128 * 1024;
const MAX_JSON_DEPTH: usize = 128;
const MAX_PATH_DEPTH: usize = 64;
#[cfg(test)]
const HEADER: &str = "data:image/webp;base64,";
static REQUEST: AtomicU64 = AtomicU64::new(1);
fn request_id() -> u64 {
    REQUEST.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionField {
    WhereLeftOff,
    Prep,
    Happened,
    Summary,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ThreadField {
    CurrentSituation,
    GmPossibilities,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    Npc {
        record_id: String,
    },
    Session {
        record_id: String,
        field: SessionField,
    },
    SessionBeat {
        record_id: String,
        beat_id: String,
        selection_epoch: u64,
    },
    Thread {
        record_id: String,
        field: ThreadField,
    },
}
impl Owner {
    pub(crate) fn id(&self) -> &str {
        match self {
            Self::Npc { record_id }
            | Self::Session { record_id, .. }
            | Self::SessionBeat { record_id, .. }
            | Self::Thread { record_id, .. } => record_id,
        }
    }
    pub(crate) fn field(&self) -> &'static str {
        match self {
            Self::Npc { .. } => "notes",
            Self::Session { field, .. } => match field {
                SessionField::WhereLeftOff => "whereLeftOff",
                SessionField::Prep => "prep",
                SessionField::Happened => "happened",
                SessionField::Summary => "summary",
            },
            Self::SessionBeat { .. } => "beatNotes",
            Self::Thread { field, .. } => match field {
                ThreadField::CurrentSituation => "currentSituation",
                ThreadField::GmPossibilities => "gmPossibilities",
            },
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub campaign_id: String,
    pub path: Option<PathBuf>,
    pub revision: u64,
    pub owner: Owner,
    /// Exact owning editor and current StructureHistory epoch.
    pub editor_epoch: u64,
    pub structure_epoch: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edit {
    InsertBefore,
    InsertAfter,
    ReplaceImage,
}
type Fingerprint = [u8; 32];
struct BoundedHash {
    bytes: usize,
    digest: Sha256,
}
impl Write for BoundedHash {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.bytes = self
            .bytes
            .checked_add(bytes.len())
            .filter(|n| *n <= MAX_DOCUMENT_BYTES)
            .ok_or_else(|| {
                io::Error::other("Note image candidate exceeds 16 MiB local document budget.")
            })?;
        self.digest.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn fingerprint(value: &Value) -> Result<Fingerprint, String> {
    let mut stack = vec![(value, 0usize)];
    let mut visited = 0usize;
    while let Some((v, depth)) = stack.pop() {
        visited += 1;
        if depth > MAX_JSON_DEPTH || visited > MAX_DOCUMENT_VALUES {
            return Err("Note image candidate exceeds local value/depth budget.".into());
        }
        let count = match v {
            Value::Array(a) => a.len(),
            Value::Object(o) => o.len(),
            _ => 0,
        };
        if visited
            .checked_add(stack.len())
            .and_then(|n| n.checked_add(count))
            .is_none_or(|n| n > MAX_DOCUMENT_VALUES)
        {
            return Err("Note image candidate exceeds local value budget.".into());
        }
        match v {
            Value::Array(a) => stack.extend(a.iter().map(|v| (v, depth + 1))),
            Value::Object(o) => stack.extend(o.values().map(|v| (v, depth + 1))),
            _ => {}
        }
    }
    let mut writer = BoundedHash {
        bytes: 0,
        digest: Sha256::new(),
    };
    serde_json::to_writer(&mut writer, value).map_err(|e| e.to_string())?;
    Ok(writer.digest.finalize().into())
}
fn path_indices(path: &NotePath) -> Result<Vec<usize>, String> {
    if path.steps.len() >= MAX_PATH_DEPTH {
        return Err("Note image anchor path is too deep.".into());
    }
    let mut indices = vec![path.root];
    for step in &path.steps {
        match step {
            PathStep::Child(i) => indices.push(*i),
            PathStep::Caption(_) => {
                return Err("Choose a root or column block, not a caption leaf.".into());
            }
        }
    }
    Ok(indices)
}
/// Only root blocks and explicitly recognized column block lists are
/// editable. Lists, inline links, media void children, captions and opaque
/// descendants cannot be media insertion/replacement targets.
fn siblings<'a>(document: &'a Value, parent: &[usize]) -> Result<&'a Vec<Value>, String> {
    let mut siblings = document
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("Expected a nonempty Plate document.")?;
    let mut inside_columns = false;
    for index in parent {
        let node = siblings
            .get(*index)
            .ok_or("Note image anchor parent unavailable.")?;
        let kind = node.get("type").and_then(Value::as_str);
        inside_columns = match (inside_columns, kind) {
            (false, Some("column_group" | "columnGroup")) => true,
            (true, Some("column")) => false,
            _ => return Err("Note image anchor enters unsupported or opaque content.".into()),
        };
        if node.get("text").is_some() {
            return Err("A text leaf is not a structural container.".into());
        }
        siblings = node
            .get("children")
            .and_then(Value::as_array)
            .filter(|a| !a.is_empty())
            .ok_or("Image anchor parent has no accepted children.")?;
    }
    if inside_columns {
        return Err("Column membership and widths cannot be edited here.".into());
    }
    Ok(siblings)
}
fn siblings_mut<'a>(
    document: &'a mut Value,
    parent: &[usize],
) -> Result<&'a mut Vec<Value>, String> {
    siblings(document, parent)?;
    let mut nodes = document.as_array_mut().ok_or("Expected Plate document.")?;
    for index in parent {
        nodes = nodes
            .get_mut(*index)
            .and_then(|node| node.get_mut("children"))
            .and_then(Value::as_array_mut)
            .ok_or("Note image anchor disappeared.")?;
    }
    Ok(nodes)
}
fn valid_image_anchor(node: &Value) -> bool {
    node.get("type").and_then(Value::as_str) == Some("img")
        && node.get("text").is_none()
        && node
            .get("url")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
        && node
            .get("children")
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty())
}
/// A recognized private raster image block, never an external/opaque URL.
pub(crate) fn removable_image(node: &Value) -> bool {
    valid_image_anchor(node)
        && node["children"].as_array().is_some_and(|children| {
            children.len() == 1
                && children[0].get("text").and_then(Value::as_str) == Some("")
                && children[0].get("children").is_none()
                && children[0].get("type").is_none()
        })
        && !matches!(
            ImageSource::from_url(node.get("url").and_then(Value::as_str)),
            ImageSource::Unsupported
        )
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Selection {
    scope: Scope,
    anchor: NotePath,
    edit: Edit,
    document: Fingerprint,
}
impl Selection {
    pub(crate) fn scope(&self) -> &Scope {
        &self.scope
    }
    pub(crate) fn anchor(&self) -> &NotePath {
        &self.anchor
    }
    pub(crate) fn edit(&self) -> Edit {
        self.edit
    }
    pub(crate) fn new(
        scope: Scope,
        document: &RichNoteDocument,
        anchor: NotePath,
        edit: Edit,
    ) -> Result<Self, String> {
        if scope.campaign_id.is_empty() || scope.owner.id().is_empty() {
            return Err("No accepted note owner.".into());
        }
        let digest = fingerprint(document.as_value())?;
        let indices = path_indices(&anchor)?;
        let (index, parent) = indices.split_last().ok_or("Missing note image anchor.")?;
        let node = siblings(document.as_value(), parent)?
            .get(*index)
            .ok_or("Note image anchor unavailable.")?;
        if edit == Edit::ReplaceImage && !valid_image_anchor(node) {
            return Err("Choose an existing recognized image block to replace.".into());
        }
        Ok(Self {
            scope,
            anchor,
            edit,
            document: digest,
        })
    }
    pub(crate) fn current(&self, scope: &Scope, document: &RichNoteDocument) -> Result<(), String> {
        if &self.scope != scope || fingerprint(document.as_value())? != self.document {
            return Err(
                "Note owner, epoch, path or document changed; select the current block again."
                    .into(),
            );
        }
        Ok(())
    }
    /// Result focus after insertion/replacement for history's field remapping.
    pub(crate) fn focus(&self) -> Result<NotePath, String> {
        let mut focus = self.anchor.clone();
        if self.edit == Edit::InsertAfter {
            if let Some(step) = focus.steps.last_mut() {
                let PathStep::Child(index) = step else {
                    return Err("Invalid image anchor.".into());
                };
                *index = index.checked_add(1).ok_or("Image index exhausted.")?;
            } else {
                focus.root = focus.root.checked_add(1).ok_or("Image index exhausted.")?;
            }
        }
        Ok(focus)
    }
}
/// Worker-verified exact prepared still WebP; no other constructor permits
/// an arbitrary URL or a managed path from another package. Private notes
/// follow the ordinary shared media contract; never repurpose their pixels
/// as a player Scene or public card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreparedImage {
    url: String,
    width: u32,
    height: u32,
}
impl PreparedImage {
    pub(crate) fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    fn from_media(p: campaign_media::PreparedImage) -> Self {
        Self {
            url: p.data_url,
            width: p.width,
            height: p.height,
        }
    }
    /// Worker only: caller obtains bytes using the existing explicit,
    /// bounded regular-file picker read. No path is serialized.
    pub(crate) fn prepare_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
            return Err("Choose a nonempty image no larger than 10 MiB.".into());
        }
        campaign_media::prepare_image_base64(&STANDARD.encode(bytes)).map(Self::from_media)
    }
    /// Clipboard MIME alone is untrusted. Accept only actual bounded PNG bytes;
    /// never interpret text, a file list, or a URL as a clipboard image.
    pub(crate) fn prepare_clipboard_png(bytes: &[u8]) -> Result<Self, String> {
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err("Clipboard does not contain a PNG image.".into());
        }
        Self::prepare_bytes(bytes)
    }
    /// Worker only: verify exact typed asset.prepareImage result if the
    /// caller uses host preparation. Canonical still-WebP bytes and actual
    /// dimensions must agree; no fallback conversion of arbitrary data URL.
    #[cfg(test)]
    pub(crate) fn verify(url: String, width: u32, height: u32) -> Result<Self, String> {
        if url.len() > HEADER.len() + MAX_IMAGE_BYTES.div_ceil(3) * 4 {
            return Err("Prepared note image exceeds 10 MiB.".into());
        }
        let encoded = url
            .strip_prefix(HEADER)
            .ok_or("Expected explicit prepared still WebP.")?;
        let accepted = campaign_media::prepare_image_base64(encoded)?;
        if accepted.data_url != url || (accepted.width, accepted.height) != (width, height) {
            return Err("Prepared note image bytes or dimensions disagree.".into());
        }
        Ok(Self::from_media(accepted))
    }
    fn node(&self) -> Value {
        // Plate media insertImage: type=img, url, void text child; Caption
        // textarea writes flat [{text:...}]. Start editable blank caption.
        // Do not invent display width or copy private source filename.
        json!({"type":"img","url":self.url,"caption":[{"text":""}],"children":[{"text":""}]})
    }
}
/// Exact single local structural transformation; the owning history adapter
/// must verify current before/after and add one Insert/ReplaceBlock patch.
/// No mutation of the supplied document, even on failure.
pub(crate) fn transform(
    selection: &Selection,
    current: &Scope,
    document: &RichNoteDocument,
    prepared: &PreparedImage,
) -> Result<Value, String> {
    selection.current(current, document)?;
    let indices = path_indices(&selection.anchor)?;
    let (index, parent) = indices.split_last().ok_or("Missing image anchor.")?;
    let mut candidate = document.as_value().clone();
    let siblings = siblings_mut(&mut candidate, parent)?;
    match selection.edit {
        Edit::InsertBefore | Edit::InsertAfter => {
            if *index >= siblings.len() {
                return Err("Image anchor unavailable.".into());
            }
            let offset = usize::from(selection.edit == Edit::InsertAfter);
            siblings.insert(index + offset, prepared.node());
        }
        Edit::ReplaceImage => {
            let node = siblings
                .get_mut(*index)
                .filter(|n| valid_image_anchor(n))
                .ok_or("Selected image block unavailable.")?;
            // Only the URL changes. Caption, id, width, alt, children and
            // arbitrary metadata (including legacy nodes) are untouched.
            node["url"] = Value::String(prepared.url.clone());
        }
    }
    fingerprint(&candidate)?;
    Ok(candidate)
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PrepareSource {
    File(String),
    ClipboardPng,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PrepareTicket {
    selection: Selection,
    source: PrepareSource,
    request: u64,
}
impl PrepareTicket {
    pub(crate) fn selection(&self) -> &Selection {
        &self.selection
    }
    pub(crate) fn source(&self) -> &PrepareSource {
        &self.source
    }
}
/// Isolated explicit preparation state, not an undo stack. The outer text
/// input/picker adapter must submit only committed literal UTF-8 paths
/// (finish/cancel IME composition), rechecking current State and owner.
pub(crate) struct Draft {
    selection: Selection,
    source: Option<PrepareSource>,
    pending: Option<PrepareTicket>,
    ready: Option<PreparedImage>,
}
impl Draft {
    pub(crate) fn selection(&self) -> &Selection {
        &self.selection
    }
    pub(crate) fn new(selection: Selection) -> Self {
        Self {
            selection,
            source: None,
            pending: None,
            ready: None,
        }
    }
    #[cfg(test)]
    pub(crate) fn path(&self) -> Option<&str> {
        match &self.source {
            Some(PrepareSource::File(path)) => Some(path),
            _ => None,
        }
    }
    #[cfg(test)]
    pub(crate) fn is_dirty(&self) -> bool {
        self.source.is_some() || self.pending.is_some() || self.ready.is_some()
    }
    pub(crate) fn choose_path(
        &mut self,
        scope: &Scope,
        document: &RichNoteDocument,
        path: String,
    ) -> Result<(), String> {
        self.selection.current(scope, document)?;
        if path.trim().is_empty()
            || path.len() > MAX_PATH_BYTES
            || path.chars().any(char::is_control)
        {
            return Err("Choose a nonempty UTF-8 image filename.".into());
        }
        self.source = Some(PrepareSource::File(path));
        self.pending = None;
        self.ready = None;
        Ok(())
    }
    pub(crate) fn start_prepare(
        &mut self,
        scope: &Scope,
        document: &RichNoteDocument,
    ) -> Result<PrepareTicket, String> {
        self.selection.current(scope, document)?;
        if self.pending.is_some() {
            return Err("Image preparation already pending.".into());
        }
        let ticket = PrepareTicket {
            selection: self.selection.clone(),
            source: self.source.clone().ok_or("Choose an image first.")?,
            request: request_id(),
        };
        self.ready = None;
        self.pending = Some(ticket.clone());
        Ok(ticket)
    }
    pub(crate) fn start_clipboard(
        &mut self,
        scope: &Scope,
        document: &RichNoteDocument,
    ) -> Result<PrepareTicket, String> {
        self.selection.current(scope, document)?;
        if self.pending.is_some() {
            return Err("Image preparation already pending.".into());
        }
        self.source = Some(PrepareSource::ClipboardPng);
        self.start_prepare(scope, document)
    }
    pub(crate) fn pending_matches(&self, ticket: &PrepareTicket) -> bool {
        self.pending.as_ref() == Some(ticket)
    }
    pub(crate) fn preparing(&self) -> bool {
        self.pending.is_some()
    }
    pub(crate) fn cancel_prepare(&mut self, ticket: &PrepareTicket) -> bool {
        if self.pending.as_ref() != Some(ticket) {
            return false;
        }
        self.pending = None;
        true
    }
    pub(crate) fn complete_prepare(
        &mut self,
        ticket: &PrepareTicket,
        scope: &Scope,
        document: &RichNoteDocument,
        result: Result<PreparedImage, String>,
    ) -> Result<(), String> {
        if self.pending.as_ref() != Some(ticket) {
            return Err("Stale image preparation ignored.".into());
        }
        self.pending = None;
        self.selection.current(scope, document)?;
        if ticket.selection != self.selection || self.source.as_ref() != Some(&ticket.source) {
            return Err("Stale image preparation ignored.".into());
        }
        self.ready = Some(result?);
        Ok(())
    }
    pub(crate) fn dimensions(&self) -> Option<(u32, u32)> {
        self.ready.as_ref().map(PreparedImage::dimensions)
    }
    /// Called only from separate explicit Apply. Caller checks local editing
    /// admission/IME and hands this Value to the existing structural history.
    pub(crate) fn candidate(
        &self,
        scope: &Scope,
        document: &RichNoteDocument,
    ) -> Result<Value, String> {
        if self.pending.is_some() {
            return Err("Wait for image preparation or cancel.".into());
        }
        let image = self.ready.as_ref().ok_or("Prepare image before Apply.")?;
        transform(&self.selection, scope, document, image)
    }
    #[cfg(test)]
    pub(crate) fn clear(&mut self) {
        self.source = None;
        self.pending = None;
        self.ready = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==";
    fn image() -> PreparedImage {
        PreparedImage::prepare_bytes(&STANDARD.decode(PNG).unwrap()).unwrap()
    }
    fn scope(owner: Owner) -> Scope {
        Scope {
            host_generation: 4,
            campaign_id: "c".into(),
            path: Some("/synthetic.campaign".into()),
            revision: 7,
            owner,
            editor_epoch: 3,
            structure_epoch: 12,
        }
    }
    fn npc() -> Scope {
        scope(Owner::Npc {
            record_id: "same".into(),
        })
    }
    fn doc(value: Value) -> RichNoteDocument {
        RichNoteDocument::from_value(value).unwrap()
    }
    fn fixture() -> RichNoteDocument {
        doc(json!([
            {"type":"p","id":"p1","children":[{"text":"private literal","bold":true,"opaque":[1,null]}]},
            {"type":"img","url":"assets/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.webp",
             "caption":[{"text":"private caption","italic":true}],"width":"55%","alt":"keep alt","id":"keep-id",
             "children":[{"text":"","unknown":true}],"legacy":{"unknown":[null,3]}},
            {"type":"column_group","id":"columns","children":[
                {"type":"column","width":"45%","children":[{"type":"p","children":[{"text":"column 1"}]}]},
                {"type":"column","width":"55%","unknown":"keep","children":[
                    {"type":"p","children":[{"text":"column 2"}]},
                    {"type":"img","url":"legacy_external_reference","caption":[{"text":"legacy"}],"children":[{"text":""}],"opaque":true}
                ]}
            ]},
            {"type":"ul","children":[{"type":"li","children":[{"type":"lic","children":[{"text":"list"}]}]}]},
            {"type":"opaque","children":[{"type":"img","url":"never-fetch","children":[{"text":""}]}],"secret":true}
        ]))
    }
    #[test]
    fn clipboard_only_png_and_bounded_still_media_are_accepted() {
        let png = STANDARD.decode(PNG).unwrap();
        assert_eq!(PreparedImage::prepare_clipboard_png(&png).unwrap(), image());
        for rejected in [
            b"https://example.invalid/a.png".to_vec(),
            b"/tmp/a.png".to_vec(),
            b"data:image/png;base64,ignored".to_vec(),
            b"RIFFfake".to_vec(),
            b"\x89PNG\r\n\x1a\n".to_vec(),
        ] {
            assert!(PreparedImage::prepare_clipboard_png(&rejected).is_err());
        }
        let mut too_large = png;
        too_large.resize(MAX_IMAGE_BYTES + 1, 0);
        assert!(PreparedImage::prepare_clipboard_png(&too_large).is_err());
    }

    #[test]
    fn canonical_insert_root_and_column_preserve_all_other_raw_values() {
        let before = fixture();
        let s = npc();
        let prepared = image();
        assert_eq!(prepared.dimensions(), (4, 4));
        for (anchor, edit) in [
            (NotePath::root(0), Edit::InsertAfter),
            (NotePath::root(2).child(1).child(0), Edit::InsertBefore),
        ] {
            let selected = Selection::new(s.clone(), &before, anchor.clone(), edit).unwrap();
            assert_eq!(selected.scope(), &s);
            assert_eq!(selected.anchor(), &anchor);
            assert_eq!(selected.edit(), edit);
            let candidate = transform(&selected, &s, &before, &prepared).unwrap();
            let mut restored = candidate.clone();
            let path = path_indices(&selected.focus().unwrap()).unwrap();
            let (index, parent) = path.split_last().unwrap();
            let added = siblings_mut(&mut restored, parent).unwrap().remove(*index);
            assert_eq!(restored, *before.as_value());
            assert_eq!(
                added,
                json!({"type":"img","url":prepared.url,"caption":[{"text":""}],"children":[{"text":""}]})
            );
            let inserted = doc(candidate);
            assert!(
                inserted
                    .text_leaves()
                    .iter()
                    .any(|leaf| leaf.path == selected.focus().unwrap().caption(0)
                        && leaf.caption
                        && leaf.text.is_empty())
            );
        }
    }
    #[test]
    fn replace_only_exact_url_preserving_captions_width_children_and_unknown() {
        let before = fixture();
        let s = npc();
        let prepared = image();
        for path in [NotePath::root(1), NotePath::root(2).child(1).child(1)] {
            let selected =
                Selection::new(s.clone(), &before, path.clone(), Edit::ReplaceImage).unwrap();
            let mut candidate = transform(&selected, &s, &before, &prepared).unwrap();
            let p = path_indices(&path).unwrap();
            let (index, parent) = p.split_last().unwrap();
            let node = siblings_mut(&mut candidate, parent)
                .unwrap()
                .get_mut(*index)
                .unwrap();
            assert_eq!(node["url"], prepared.url);
            node["url"] = siblings(before.as_value(), parent).unwrap()[*index]["url"].clone();
            assert_eq!(candidate, *before.as_value());
        }
        // Existing image may be unavailable/raw legacy URL; replacement
        // uses the newly prepared bytes, without any read of old URL.
        assert_eq!(
            before.as_value()[2]["children"][1]["children"][1]["url"],
            "legacy_external_reference"
        );
    }
    #[test]
    fn reject_lists_opaque_descendants_caption_void_children_and_stale_doc_scope() {
        let before = fixture();
        let s = npc();
        for path in [
            NotePath::root(3).child(0),
            NotePath::root(4).child(0),
            NotePath::root(1).caption(0),
            NotePath::root(1).child(0),
            NotePath::root(2).child(0),
            NotePath::root(0).child(0),
        ] {
            assert!(Selection::new(s.clone(), &before, path, Edit::InsertAfter).is_err());
        }
        assert!(Selection::new(s.clone(), &before, NotePath::root(0), Edit::ReplaceImage).is_err());
        let selected =
            Selection::new(s.clone(), &before, NotePath::root(1), Edit::ReplaceImage).unwrap();
        let prepared = image();
        let mut edited = before.as_value().clone();
        edited[0]["children"][0]["text"] = json!("late text");
        assert!(transform(&selected, &s, &doc(edited), &prepared).is_err());
        for stale in [
            Scope {
                host_generation: 5,
                ..s.clone()
            },
            Scope {
                path: Some("/copy.campaign".into()),
                ..s.clone()
            },
            Scope {
                revision: 8,
                ..s.clone()
            },
            Scope {
                editor_epoch: 4,
                ..s.clone()
            },
            Scope {
                structure_epoch: 13,
                ..s.clone()
            },
            Scope {
                owner: Owner::Session {
                    record_id: "same".into(),
                    field: SessionField::Prep,
                },
                ..s.clone()
            },
        ] {
            assert!(transform(&selected, &stale, &before, &prepared).is_err());
        }
    }
    #[test]
    fn prepared_selection_cancel_failure_stale_and_apply_are_explicit() {
        let before = fixture();
        let s = npc();
        let selected =
            Selection::new(s.clone(), &before, NotePath::root(0), Edit::InsertAfter).unwrap();
        let mut draft = Draft::new(selected.clone());
        assert_eq!(draft.selection(), &selected);
        assert!(!draft.is_dirty());
        assert!(draft.candidate(&s, &before).is_err());
        assert!(draft.choose_path(&s, &before, "\n".into()).is_err());
        draft
            .choose_path(&s, &before, "/tmp/private filename.png".into())
            .unwrap();
        assert_eq!(draft.path(), Some("/tmp/private filename.png"));
        let first = draft.start_prepare(&s, &before).unwrap();
        assert_eq!(first.selection(), &selected);
        assert_eq!(
            first.source(),
            &PrepareSource::File("/tmp/private filename.png".into())
        );
        assert!(draft.cancel_prepare(&first));
        assert!(
            draft
                .complete_prepare(&first, &s, &before, Ok(image()))
                .is_err()
        );
        let failure = draft.start_prepare(&s, &before).unwrap();
        assert!(
            draft
                .complete_prepare(&failure, &s, &before, Err("bad image".into()))
                .is_err()
        );
        assert!(draft.candidate(&s, &before).is_err());
        let old = draft.start_prepare(&s, &before).unwrap();
        draft
            .choose_path(&s, &before, "/tmp/private filename.png".into())
            .unwrap();
        let fresh = draft.start_prepare(&s, &before).unwrap();
        assert!(
            draft
                .complete_prepare(&old, &s, &before, Ok(image()))
                .is_err()
        );
        draft
            .complete_prepare(&fresh, &s, &before, Ok(image()))
            .unwrap();
        assert_eq!(draft.dimensions(), Some((4, 4)));
        // The source remains unchanged until the caller explicitly accepts
        // the Value through local structure history.
        let candidate = draft.candidate(&s, &before).unwrap();
        assert_ne!(candidate, *before.as_value());
        assert!(!candidate.to_string().contains("private filename.png"));
        draft.clear();
        assert!(!draft.is_dirty());
        assert!(draft.candidate(&s, &before).is_err());
    }
    #[test]
    fn media_verifies_actual_dimensions_and_bounds_document() {
        let valid = image();
        assert!(PreparedImage::verify(valid.url.clone(), 4, 4).is_ok());
        assert!(PreparedImage::verify(valid.url.clone(), 8, 4).is_err());
        for url in [
            "assets/abc.webp",
            "https://example.invalid/image.webp",
            "file:///tmp/private.png",
            "data:image/webp;base64,AAAA",
        ] {
            assert!(PreparedImage::verify(url.into(), 4, 4).is_err());
        }
        assert!(PreparedImage::prepare_bytes(&[]).is_err());
        assert!(PreparedImage::prepare_bytes(&vec![0; MAX_IMAGE_BYTES + 1]).is_err());
        let large =
            doc(json!([{"type":"p","children":[{"text":"x".repeat(MAX_DOCUMENT_BYTES-100)}]}]));
        let s = npc();
        let select =
            Selection::new(s.clone(), &large, NotePath::root(0), Edit::InsertAfter).unwrap();
        assert!(transform(&select, &s, &large, &valid).is_err());
    }
    #[test]
    fn every_typed_note_owner_maps_existing_private_field() {
        let expected = [
            (
                Owner::Npc {
                    record_id: "n".into(),
                },
                "notes",
            ),
            (
                Owner::Session {
                    record_id: "s".into(),
                    field: SessionField::WhereLeftOff,
                },
                "whereLeftOff",
            ),
            (
                Owner::Session {
                    record_id: "s".into(),
                    field: SessionField::Prep,
                },
                "prep",
            ),
            (
                Owner::Session {
                    record_id: "s".into(),
                    field: SessionField::Happened,
                },
                "happened",
            ),
            (
                Owner::Session {
                    record_id: "s".into(),
                    field: SessionField::Summary,
                },
                "summary",
            ),
            (
                Owner::Thread {
                    record_id: "t".into(),
                    field: ThreadField::CurrentSituation,
                },
                "currentSituation",
            ),
            (
                Owner::Thread {
                    record_id: "t".into(),
                    field: ThreadField::GmPossibilities,
                },
                "gmPossibilities",
            ),
        ];
        for (owner, key) in expected {
            assert_eq!(owner.field(), key);
            assert!(!owner.id().is_empty());
        }
    }
}
