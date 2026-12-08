//! Isolated GM-only artwork preparation for eight record slots.
//! No file I/O on the UI thread, no implicit save, stage or publication.
//! The caller must mount an authoritative same-revision full dossier and
//! serialize this draft with all other editor drafts. Unknown untouched
//! record fields and legacy image references remain byte/value-exact.
use base64::{Engine, engine::general_purpose::STANDARD};
use rune::{El, InputBudget, TextEdit, col, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde_json::{Value, json};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_PATH_BYTES: usize = 32_768;
const HEADER: &str = "data:image/webp;base64,";
static EPOCH: AtomicU64 = AtomicU64::new(1);
fn epoch() -> u64 {
    EPOCH.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Npc,
    Location,
    Faction,
    Item,
}
impl Kind {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Npc => "npc",
            Self::Location => "location",
            Self::Faction => "faction",
            Self::Item => "item",
        }
    }
    fn method(self) -> &'static str {
        match self {
            Self::Npc => "npc.update",
            Self::Location => "location.update",
            Self::Faction => "faction.update",
            Self::Item => "item.update",
        }
    }
    pub(crate) fn slots(self) -> &'static [Slot] {
        match self {
            Self::Npc => &[Slot::NpcBanner, Slot::NpcPortrait, Slot::NpcToken],
            Self::Location => &[Slot::LocationBanner, Slot::LocationImage],
            Self::Faction => &[Slot::FactionBanner, Slot::FactionImage],
            Self::Item => &[Slot::ItemImage],
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    NpcBanner,
    NpcPortrait,
    NpcToken,
    LocationBanner,
    LocationImage,
    FactionBanner,
    FactionImage,
    ItemImage,
}
impl Slot {
    pub(crate) fn kind(self) -> Kind {
        match self {
            Self::NpcBanner | Self::NpcPortrait | Self::NpcToken => Kind::Npc,
            Self::LocationBanner | Self::LocationImage => Kind::Location,
            Self::FactionBanner | Self::FactionImage => Kind::Faction,
            Self::ItemImage => Kind::Item,
        }
    }
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::NpcBanner => "NPC banner (GM)",
            Self::NpcPortrait => "NPC portrait (player-card eligible)",
            Self::NpcToken => "NPC token artwork",
            Self::LocationBanner => "Location banner (GM)",
            Self::LocationImage => "Location image (player-card eligible)",
            Self::FactionBanner => "Faction banner (GM only)",
            Self::FactionImage => "Faction image (player-card eligible)",
            Self::ItemImage => "Item artwork (GM)",
        }
    }
    fn player_eligible(self) -> bool {
        matches!(
            self,
            Self::NpcPortrait | Self::LocationImage | Self::FactionImage
        )
    }
    pub(crate) fn pointer(self) -> &'static str {
        match self {
            Self::NpcBanner => "/presentation/banner",
            Self::NpcPortrait => "/presentation/portrait",
            Self::NpcToken => "/presentation/statblock/tokenImage",
            Self::LocationBanner => "/banner",
            Self::FactionBanner => "/gmBanner",
            Self::LocationImage | Self::FactionImage | Self::ItemImage => "/image",
        }
    }
    // The v28 GM banner is optional on the wire; absent means no banner.
    pub(crate) fn value(self, record: &Value) -> Option<&Value> {
        record
            .pointer(self.pointer())
            .or_else(|| (self == Self::FactionBanner && record.is_object()).then_some(&Value::Null))
    }
    pub(crate) fn set(self, record: &mut Value, value: Value) -> Result<(), String> {
        if self == Self::FactionBanner && record.is_object() {
            record["gmBanner"] = value;
            return Ok(());
        }
        *record
            .pointer_mut(self.pointer())
            .ok_or("Artwork slot no longer exists.")? = value;
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub campaign_id: String,
    pub path: Option<PathBuf>,
    pub revision: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Guard {
    pub scope: Scope,
    pub record_id: String,
    pub slot: Slot,
    pub draft_epoch: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PickerTicket {
    pub guard: Guard,
    prior_path: String,
    request: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PrepareTicket {
    pub guard: Guard,
    pub path: String,
    request: u64,
}
fn valid_path(path: &str) -> bool {
    !path.trim().is_empty() && path.len() <= MAX_PATH_BYTES && !path.contains('\0')
}

/// An exact verified prepared image. No arbitrary URL can construct this type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Prepared {
    url: String,
    width: u32,
    height: u32,
    slot: Slot,
}
impl Prepared {
    /// Worker only. Verify an actual shared media result, preserving exact
    /// still-WebP bytes. Explicit newly authored player-eligible artwork
    /// must be clean of ancillary metadata; legacy untouched refs are kept.
    pub(crate) fn verify(slot: Slot, url: String, width: u32, height: u32) -> Result<Self, String> {
        if url.len() > HEADER.len() + MAX_IMAGE_BYTES.div_ceil(3) * 4 {
            return Err("Prepared artwork exceeds 10 MiB.".into());
        }
        let encoded = url
            .strip_prefix(HEADER)
            .ok_or("Expected explicitly prepared WebP artwork.")?;
        let checked = if slot.player_eligible() {
            campaign_media::validate_prepared_scene_base64(encoded)
        } else {
            campaign_media::prepare_image_base64(encoded)
        }?;
        if checked.data_url != url || (checked.width, checked.height) != (width, height) {
            return Err("Prepared artwork bytes or dimensions differ.".into());
        }
        Ok(Self {
            url,
            width,
            height,
            slot,
        })
    }
    /// Worker only. The path is from explicit picker/manual input, never an
    /// existing record image URL. Regular file and bounded read; raw bytes
    /// determine the format on the same shared Rust media path as the host.
    pub(crate) fn read_and_prepare(ticket: &PrepareTicket) -> Result<Self, String> {
        if !valid_path(&ticket.path) {
            return Err("Choose an artwork file.".into());
        }
        let path = Path::new(&ticket.path);
        if !path
            .metadata()
            .map_err(|_| "Artwork file is unavailable.")?
            .is_file()
        {
            return Err("Choose a regular image file.".into());
        }
        let file = File::open(path).map_err(|_| "Artwork file could not be opened.")?;
        if !file
            .metadata()
            .map_err(|_| "Artwork file is unavailable.")?
            .is_file()
        {
            return Err("Choose a regular image file.".into());
        }
        let mut bytes = Vec::new();
        file.take((MAX_IMAGE_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| "Artwork file could not be read.")?;
        if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
            return Err("Artwork file must contain 1 byte to 10 MiB.".into());
        }
        let p = campaign_media::prepare_image_base64(&STANDARD.encode(&bytes))?;
        Self::verify(ticket.guard.slot, p.data_url, p.width, p.height)
    }
    fn node(&self) -> Value {
        json!({"type":"img","url":self.url})
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Candidate {
    Retain,
    Remove,
    Prepared { path: String, image: Prepared },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Submission {
    pub guard: Guard,
    before: Value,
    after: Value,
    item_fields: Option<Value>,
    candidate: Candidate,
}
impl Submission {
    pub(crate) fn prepared_path(&self) -> Option<&str> {
        match &self.candidate {
            Candidate::Prepared { path, .. } => Some(path),
            _ => None,
        }
    }
    pub(crate) fn slot_value(&self) -> &Value {
        self.after
            .pointer(self.guard.slot.pointer())
            .expect("verified artwork slot")
    }
    pub(crate) fn method(&self) -> &'static str {
        self.guard.slot.kind().method()
    }
    pub(crate) fn params(&self) -> Value {
        match self.guard.slot.kind() {
            Kind::Npc => {
                json!({"npcId":self.guard.record_id,"presentation":self.after["presentation"],"expectedRevision":self.guard.scope.revision})
            }
            kind => json!({(kind.key()):self.after,"expectedRevision":self.guard.scope.revision}),
        }
    }
    /// Verify exact record, revision, and auxiliary result data. The caller
    /// additionally cross-checks independently refreshed campaign identity,
    /// registry and readback before adopting. Never auto-retry an uncertain ack.
    pub(crate) fn verify_ack(&self, scope: &Scope, response: Value) -> Result<Ack, String> {
        let kind = self.guard.slot.kind();
        let mut expected_record = self.after.clone();
        if self.guard.slot == Slot::FactionBanner && expected_record["gmBanner"].is_null() {
            expected_record.as_object_mut().unwrap().remove("gmBanner");
        }
        let object = response
            .as_object()
            .ok_or("Malformed artwork acknowledgement.")?;
        let expected = self
            .guard
            .scope
            .revision
            .checked_add(1)
            .ok_or("Revision exhausted.")?;
        let keys = match kind {
            Kind::Npc => &["revision", "npc", "history"][..],
            Kind::Item => &["revision", "item", "itemFields"][..],
            Kind::Location => &["revision", "location"][..],
            Kind::Faction => &["revision", "faction"][..],
        };
        let extra_valid = match kind {
            Kind::Npc => {
                let h = &response["history"];
                h.as_object().is_some_and(|o| o.len() == 5)
                    && h["npc"] == self.after
                    && h["canUndo"].is_boolean()
                    && h["canRedo"].is_boolean()
                    && ["undoLabel", "redoLabel"]
                        .into_iter()
                        .all(|k| h.get(k).is_some_and(|v| v.is_null() || v.is_string()))
            }
            Kind::Item => self.item_fields.as_ref() == response.get("itemFields"),
            _ => true,
        };
        if scope.host_generation != self.guard.scope.host_generation
            || scope.path != self.guard.scope.path
            || scope.campaign_id != self.guard.scope.campaign_id
            || scope.revision != expected
            || object.len() != keys.len()
            || !keys.iter().all(|k| object.contains_key(*k))
            || response["revision"].as_u64() != Some(expected)
            || response[kind.key()] != expected_record
            || !extra_valid
        {
            return Err(
                "Artwork acknowledgement differs from submitted record. Reconcile; do not retry."
                    .into(),
            );
        }
        Ok(Ack {
            submission: self.clone(),
            revision: expected,
            scope: scope.clone(),
        })
    }
    pub(crate) fn original_record(&self) -> &Value {
        &self.before
    }
    pub(crate) fn item_fields(&self) -> Option<&Value> {
        self.item_fields.as_ref()
    }
    pub(crate) fn expected_record(&self) -> &Value {
        &self.after
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Ack {
    submission: Submission,
    pub revision: u64,
    scope: Scope,
}
struct Draft {
    guard: Guard,
    record: Value,
    item_fields: Option<Value>,
    path: TextEdit,
    candidate: Candidate,
    pending: Option<PrepareTicket>,
    picker: Option<PickerTicket>,
}
#[derive(Default)]
pub(crate) struct Editor {
    draft: Option<Draft>,
    stale: TextEdit,
}
fn valid_node(v: &Value) -> bool {
    v.is_null()
        || v.as_object().is_some_and(|o| {
            o.len() == 2
                && v["type"] == "img"
                && v["url"].as_str().is_some_and(|s| !s.trim().is_empty())
        })
}
impl Editor {
    /// The accepted full record is an exact same-revision host readback.
    /// The item field catalog is required only for Item ack verification.
    pub(crate) fn begin(
        &mut self,
        scope: Scope,
        slot: Slot,
        record: Value,
        item_fields: Option<Value>,
    ) -> Result<(), String> {
        if self.draft.is_some() {
            return Err("Apply or discard the existing artwork draft first.".into());
        }
        let id = record["id"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or("Artwork record has invalid identity.")?;
        if scope.campaign_id.is_empty()
            || !slot.value(&record).is_some_and(valid_node)
            || match slot.kind() {
                Kind::Item => !item_fields.as_ref().is_some_and(Value::is_array),
                _ => item_fields.is_some(),
            }
        {
            return Err("Artwork draft needs an exact accepted record and field registry.".into());
        }
        self.draft = Some(Draft {
            guard: Guard {
                scope,
                record_id: id.into(),
                slot,
                draft_epoch: epoch(),
            },
            record,
            item_fields,
            path: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_PATH_BYTES)),
            candidate: Candidate::Retain,
            pending: None,
            picker: None,
        });
        Ok(())
    }
    pub(crate) fn guard(&self) -> Option<&Guard> {
        self.draft.as_ref().map(|d| &d.guard)
    }
    #[cfg(test)]
    pub(crate) fn path(&self) -> Option<&str> {
        self.draft.as_ref().map(|d| d.path.text.as_str())
    }
    /// Copyable recovery content; never submit an unfinished composition.
    pub(crate) fn retained_path(&self) -> Option<(&str, Option<&str>)> {
        self.draft
            .as_ref()
            .map(|d| (d.path.text.as_str(), d.path.preedit().map(|(s, _)| s)))
    }
    /// The picker callback must carry this exact ticket, including on Cancel.
    pub(crate) fn begin_picker(&mut self, guard: &Guard) -> Result<PickerTicket, String> {
        let d = self
            .draft
            .as_mut()
            .filter(|d| &d.guard == guard && d.pending.is_none())
            .ok_or("Artwork draft is stale or busy.")?;
        if d.path.is_composing() {
            return Err("Finish or cancel path composition first.".into());
        }
        // A fresh local edit model makes edit-away-and-back detectable even
        // when the prior path is empty. Focus/caret queries do not mutate it.
        let still_valid = match &d.candidate {
            Candidate::Prepared { path, .. } => &d.path.text == path && d.path.is_pristine(),
            Candidate::Remove => d.path.text.is_empty() && !d.path.has_history(),
            Candidate::Retain => true,
        };
        if !still_valid {
            d.candidate = Candidate::Retain;
        }
        let prior_path = d.path.text.clone();
        d.path =
            TextEdit::new(prior_path.clone()).with_input_budget(InputBudget::chars(MAX_PATH_BYTES));
        let ticket = PickerTicket {
            guard: d.guard.clone(),
            prior_path,
            request: epoch(),
        };
        d.picker = Some(ticket.clone());
        Ok(ticket)
    }
    pub(crate) fn complete_picker(
        &mut self,
        ticket: &PickerTicket,
        current: &Scope,
        path: Option<String>,
    ) -> bool {
        let Some(d) = self
            .draft
            .as_mut()
            .filter(|d| d.picker.as_ref() == Some(ticket))
        else {
            return false;
        };
        d.picker = None;
        if &ticket.guard.scope != current
            || d.path.is_composing()
            || d.path.text != ticket.prior_path
            || d.path.has_history()
            || (!d.path.text.is_empty() && !d.path.is_pristine())
        {
            return false;
        }
        match path {
            Some(path) => self.choose_path(&ticket.guard, path),
            None => true,
        }
    }
    pub(crate) fn choose_path(&mut self, guard: &Guard, path: String) -> bool {
        let Some(d) = self
            .draft
            .as_mut()
            .filter(|d| &d.guard == guard && d.pending.is_none())
        else {
            return false;
        };
        if !valid_path(&path) || d.path.is_composing() {
            return false;
        }
        d.picker = None;
        d.path = TextEdit::new(path).with_input_budget(InputBudget::chars(MAX_PATH_BYTES));
        d.candidate = Candidate::Retain;
        true
    }
    pub(crate) fn start_prepare(&mut self, guard: &Guard) -> Result<PrepareTicket, String> {
        let d = self
            .draft
            .as_mut()
            .filter(|d| &d.guard == guard && d.pending.is_none())
            .ok_or("Artwork draft is stale or busy.")?;
        if d.path.is_composing() || !valid_path(&d.path.text) {
            return Err("Finish composition and choose an artwork file first.".into());
        }
        d.path = TextEdit::new(d.path.text.clone())
            .with_input_budget(InputBudget::chars(MAX_PATH_BYTES));
        let ticket = PrepareTicket {
            guard: d.guard.clone(),
            path: d.path.text.clone(),
            request: epoch(),
        };
        d.picker = None;
        d.pending = Some(ticket.clone());
        d.candidate = Candidate::Retain;
        Ok(ticket)
    }
    pub(crate) fn complete_prepare(
        &mut self,
        ticket: &PrepareTicket,
        current: &Scope,
        result: Result<Prepared, String>,
    ) -> Result<(), String> {
        let d = self
            .draft
            .as_mut()
            .filter(|d| d.pending.as_ref() == Some(ticket))
            .ok_or("Stale artwork preparation ignored.")?;
        d.pending = None;
        if &ticket.guard.scope != current
            || d.guard != ticket.guard
            || d.path.text != ticket.path
            || !d.path.is_pristine()
            || d.path.is_composing()
        {
            return Err("Stale artwork preparation ignored.".into());
        }
        let image = result?;
        if image.slot != d.guard.slot {
            return Err("Prepared artwork is for a different slot.".into());
        }
        d.candidate = Candidate::Prepared {
            path: ticket.path.clone(),
            image,
        };
        Ok(())
    }
    pub(crate) fn cancel_prepare(&mut self, ticket: &PrepareTicket) -> bool {
        let Some(d) = self
            .draft
            .as_mut()
            .filter(|d| d.pending.as_ref() == Some(ticket))
        else {
            return false;
        };
        d.pending = None;
        true
    }
    pub(crate) fn stage_remove(&mut self, guard: &Guard) -> bool {
        let Some(d) = self
            .draft
            .as_mut()
            .filter(|d| &d.guard == guard && d.pending.is_none())
        else {
            return false;
        };
        d.picker = None;
        d.path = TextEdit::new("").with_input_budget(InputBudget::chars(MAX_PATH_BYTES));
        d.candidate = Candidate::Remove;
        true
    }
    pub(crate) fn clear_candidate(&mut self, guard: &Guard) -> bool {
        let Some(d) = self
            .draft
            .as_mut()
            .filter(|d| &d.guard == guard && d.pending.is_none())
        else {
            return false;
        };
        d.picker = None;
        d.path = TextEdit::new("").with_input_budget(InputBudget::chars(MAX_PATH_BYTES));
        d.candidate = Candidate::Retain;
        true
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.draft.as_ref().is_some_and(|d| {
            !d.path.text.is_empty()
                || d.path.is_composing()
                || d.candidate != Candidate::Retain
                || d.pending.is_some()
        })
    }
    pub(crate) fn can_submit(&self) -> bool {
        let Some(d) = self
            .draft
            .as_ref()
            .filter(|d| d.pending.is_none() && d.picker.is_none() && !d.path.is_composing())
        else {
            return false;
        };
        let Some(old) = d.guard.slot.value(&d.record) else {
            return false;
        };
        match &d.candidate {
            Candidate::Prepared { path, image } => {
                &d.path.text == path
                    && d.path.is_pristine()
                    && old["url"].as_str() != Some(image.url.as_str())
            }
            Candidate::Remove => d.path.text.is_empty() && !d.path.has_history() && !old.is_null(),
            Candidate::Retain => false,
        }
    }
    pub(crate) fn submission(&self, scope: &Scope) -> Result<Submission, String> {
        let d = self
            .draft
            .as_ref()
            .filter(|d| {
                &d.guard.scope == scope
                    && d.pending.is_none()
                    && d.picker.is_none()
                    && !d.path.is_composing()
            })
            .ok_or("Artwork draft is stale or busy.")?;
        let value = match &d.candidate {
            Candidate::Prepared { path, image } if &d.path.text == path && d.path.is_pristine() => {
                image.node()
            }
            Candidate::Remove if d.path.text.is_empty() && !d.path.has_history() => Value::Null,
            _ => return Err("Prepare a replacement or explicitly remove existing artwork.".into()),
        };
        let mut after = d.record.clone();
        d.guard.slot.set(&mut after, value)?;
        if after == d.record {
            return Err("Artwork is unchanged.".into());
        }
        Ok(Submission {
            guard: d.guard.clone(),
            before: d.record.clone(),
            after,
            item_fields: d.item_fields.clone(),
            candidate: d.candidate.clone(),
        })
    }
    pub(crate) fn accept(&mut self, current_scope: &Scope, ack: Ack) -> Result<(), String> {
        if &ack.scope != current_scope {
            return Err("Artwork acknowledgement belongs to another host/package scope.".into());
        }
        let current = self.submission(&ack.submission.guard.scope)?;
        if current != ack.submission {
            return Err("Artwork acknowledgement belongs to an older draft.".into());
        }
        self.draft = None;
        Ok(())
    }
    pub(crate) fn discard(&mut self, guard: &Guard) -> bool {
        if self.guard() != Some(guard) {
            return false;
        };
        self.draft = None;
        true
    }
    pub(crate) fn late_path(&self) -> (&str, Option<&str>) {
        (&self.stale.text, self.stale.preedit().map(|(s, _)| s))
    }
    pub(crate) fn has_late_path(&self) -> bool {
        !self.stale.text.is_empty() || self.stale.is_composing()
    }
    pub(crate) fn path_field(&mut self, guard: &Guard, input_blocked: bool) -> &mut TextEdit {
        if let Some(d) = self
            .draft
            .as_mut()
            .filter(|d| &d.guard == guard && d.pending.is_none() && !input_blocked)
        {
            &mut d.path
        } else {
            &mut self.stale
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Actions<S> {
    pub lens: fn(&mut S) -> &mut Editor,
    pub input_lens: fn(&mut S) -> &mut Editor,
    pub browse: fn(&mut S, &mut rune::Tx),
    pub prepare: fn(&mut S),
    pub apply: fn(&mut S),
    pub discard: fn(&mut S),
    pub cancel: fn(&mut S, &PrepareTicket),
}
/// Render an explicit selected artwork slot. The adapter owns picker/worker
/// and mutation admission; stale callbacks never mutate a newer draft.
pub(crate) fn view<S: 'static>(
    editor: &Editor,
    kit: &Kit,
    prefix: &str,
    actions: Actions<S>,
    blocked: bool,
    input_blocked: bool,
) -> El {
    let lens = actions.lens;
    let input_lens = actions.input_lens;
    let Some(d) = &editor.draft else {
        return text("Choose an artwork slot to edit.");
    };
    let guard = d.guard.clone();
    let field_guard = guard.clone();
    let button = |key: &str, label: &str, enabled: bool, callback: fn(&mut S)| {
        let g = guard.clone();
        Button::new(label)
            .variant(ButtonVariant::Ghost)
            .disabled(blocked || !enabled)
            .on_press(move |s: &mut S| {
                if lens(s).guard() == Some(&g) {
                    callback(s)
                }
            })
            .build(kit)
            .key(format!("{prefix}-{key}"))
    };
    let browse_guard = guard.clone();
    let clear_guard = guard.clone();
    let remove_guard = guard.clone();
    let ready = editor.can_submit();
    let cancellation = d.pending.clone();
    let can_cancel = cancellation.is_some();
    let state = match &d.candidate {
        Candidate::Prepared { path, image }
            if path == &d.path.text && d.path.is_pristine() && !d.path.is_composing() =>
        {
            format!("Prepared replacement · {} × {}", image.width, image.height)
        }
        Candidate::Remove
            if d.path.text.is_empty() && !d.path.has_history() && !d.path.is_composing() =>
        {
            "Removal staged; not applied".into()
        }
        _ if d.pending.is_some() => "Preparing artwork…".into(),
        _ if guard.slot.value(&d.record).is_some_and(|v| !v.is_null()) => {
            "Accepted artwork retained".into()
        }
        _ => "No accepted artwork".into(),
    };
    col().key(format!("{prefix}-artwork")).w_full().gap(6.)
        .child(text(guard.slot.label()))
        .child(text(if guard.slot.kind() != Kind::Item { "Preparing artwork changes nothing. Apply artwork stages only this slot in the local dossier page; Apply to campaign and Save are separate." } else { "Preparing artwork changes nothing. Apply updates only this slot; Save is separate. No automatic staging or publishing." }).wrap())
        .child(text_input(&d.path,rune::tok::type_::BODY).key(format!("{prefix}-path"))
            .label("Explicit artwork file path").single_line().w_full().min_h(32.)
            .on_edit(move|s:&mut S|input_lens(s).path_field(&field_guard,input_blocked)))
        .child(text(state))
        .child(row().gap(5.).flex_wrap()
            .child(Button::new("Browse…").variant(ButtonVariant::Ghost).disabled(blocked||d.pending.is_some()).on_press_tx(move|s:&mut S,tx|{
                if lens(s).guard()==Some(&browse_guard){(actions.browse)(s,tx)}
            }).build(kit).key(format!("{prefix}-browse")))
            .child(button("prepare","Prepare image",d.pending.is_none()&&valid_path(&d.path.text),actions.prepare))
            .child(Button::new("Cancel pending result").variant(ButtonVariant::Ghost).disabled(!can_cancel).on_press(move|s:&mut S|{
                if let Some(ticket) = &cancellation {
                    (actions.cancel)(s,ticket);
                }
            }).build(kit).key(format!("{prefix}-cancel-prepare")))
            .child(Button::new("Remove artwork").variant(ButtonVariant::Ghost).disabled(blocked||d.pending.is_some()).on_press(move|s:&mut S|{
                lens(s).stage_remove(&remove_guard);
            }).build(kit).key(format!("{prefix}-remove")))
            .child(Button::new("Clear candidate").variant(ButtonVariant::Ghost).disabled(blocked||d.pending.is_some()).on_press(move|s:&mut S|{
                lens(s).clear_candidate(&clear_guard);
            }).build(kit).key(format!("{prefix}-clear"))))
        .child(row().gap(5.).child(button("apply","Apply artwork",ready,actions.apply))
            .child(button("discard","Discard",true,actions.discard)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope(revision: u64) -> Scope {
        Scope {
            host_generation: 1,
            campaign_id: "c".into(),
            path: Some("/test.campaign".into()),
            revision,
        }
    }
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==";
    fn image(slot: Slot) -> Prepared {
        let prepared = campaign_media::prepare_image_base64(PNG).unwrap();
        Prepared::verify(slot, prepared.data_url, prepared.width, prepared.height).unwrap()
    }
    fn baseline(kind: Kind) -> (Value, Option<Value>) {
        let old = json!({"type":"img","url":"assets/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.png"});
        match kind {
            Kind::Npc => (
                json!({"id":"n","name":"NPC","notes":[{"opaque":"PRIVATE"}],"presentation":{
                    "banner":old,"portrait":old,"statblock":{"tokenImage":old,"fieldSetId":"legacy","fieldSetVersion":5,"data":{"opaque":42}},
                    "playerDescription":"public","gmReference":{"secrets":"PRIVATE"},"relationships":[],"nativeFactionAffiliations":true,
                }}),
                None,
            ),
            Kind::Location => (
                json!({"id":"l","name":"Location","image":old,"banner":old,"parentId":"parent","gmNotes":"PRIVATE","associatedNpcs":[]}),
                None,
            ),
            Kind::Faction => (
                json!({"id":"f","name":"Faction","image":old,"structure":{"opaque":"PRIVATE"}}),
                None,
            ),
            Kind::Item => (
                json!({"id":"i","name":"Item","image":old,"description":"PRIVATE","values":{"v":"opaque"},"publicCard":{"title":"Public","description":"Separate","revealed":false}}),
                Some(json!([{"id":"v","label":"Value","kind":"text","options":[]}])),
            ),
        }
    }
    fn ready(slot: Slot) -> (Editor, Submission) {
        let (record, fields) = baseline(slot.kind());
        let mut editor = Editor::default();
        editor.begin(scope(7), slot, record, fields).unwrap();
        let guard = editor.guard().unwrap().clone();
        assert!(editor.choose_path(&guard, "synthetic.png".into()));
        let ticket = editor.start_prepare(&guard).unwrap();
        assert!(editor.submission(&scope(7)).is_err());
        editor
            .complete_prepare(&ticket, &scope(7), Ok(image(slot)))
            .unwrap();
        assert!(editor.can_submit() && editor.is_dirty());
        let sub = editor.submission(&scope(7)).unwrap();
        (editor, sub)
    }
    fn acknowledgement(sub: &Submission) -> Value {
        let kind = sub.guard.slot.kind();
        let mut resp = json!({"revision":8,(kind.key()):sub.expected_record()});
        if kind == Kind::Npc {
            resp["history"] = json!({"npc":sub.expected_record(),"canUndo":true,"canRedo":false,"undoLabel":"Edit NPC","redoLabel":null});
        }
        if kind == Kind::Item {
            resp["itemFields"] = sub.item_fields.clone().unwrap();
        }
        resp
    }
    #[test]
    fn eight_slots_replace_only_exact_field_and_verify_ack() {
        for kind in [Kind::Npc, Kind::Location, Kind::Faction, Kind::Item] {
            for &slot in kind.slots() {
                let (mut editor, sub) = ready(slot);
                let (base, _) = baseline(kind);
                let mut back = sub.expected_record().clone();
                if slot == Slot::FactionBanner && base.get("gmBanner").is_none() {
                    back.as_object_mut().unwrap().remove("gmBanner");
                } else {
                    slot.set(&mut back, slot.value(&base).unwrap().clone())
                        .unwrap();
                }
                assert_eq!(back, base, "{slot:?}");
                let p = sub.params();
                assert_eq!(sub.method(), kind.method());
                assert_eq!(p["expectedRevision"], 7);
                if kind == Kind::Npc {
                    assert_eq!(p["presentation"], sub.expected_record()["presentation"]);
                    assert!(p.get("name").is_none() && p.get("notes").is_none());
                    assert_eq!(p["npcId"], base["id"]);
                } else {
                    assert_eq!(p[kind.key()], *sub.expected_record())
                }
                assert!(
                    sub.verify_ack(
                        &Scope {
                            campaign_id: "other".into(),
                            ..scope(8)
                        },
                        acknowledgement(&sub)
                    )
                    .is_err()
                );
                assert!(
                    sub.verify_ack(
                        &Scope {
                            host_generation: 2,
                            ..scope(8)
                        },
                        acknowledgement(&sub)
                    )
                    .is_err()
                );
                assert!(
                    editor
                        .submission(&Scope {
                            path: Some("/different.campaign".into()),
                            ..scope(7)
                        })
                        .is_err()
                );
                let mut wrong = acknowledgement(&sub);
                wrong[kind.key()]["name"] = json!("Unexpected");
                assert!(sub.verify_ack(&scope(8), wrong).is_err());
                let mut stale = acknowledgement(&sub);
                stale["revision"] = json!(7);
                assert!(sub.verify_ack(&scope(8), stale).is_err());
                let ack = sub.verify_ack(&scope(8), acknowledgement(&sub)).unwrap();
                assert_eq!(ack.revision, 8);
                editor.accept(&scope(8), ack).unwrap();
                assert!(!editor.is_dirty() && editor.guard().is_none());
            }
        }
    }
    #[test]
    fn remove_clear_cancel_and_stale_results_are_explicit() {
        let (mut e, sub) = ready(Slot::NpcBanner);
        let old = e.guard().unwrap().clone();
        let ack = sub.verify_ack(&scope(8), acknowledgement(&sub)).unwrap();
        assert!(e.clear_candidate(&old));
        assert!(!e.can_submit() && !e.is_dirty());
        assert!(e.accept(&scope(8), ack).is_err());
        assert!(e.stage_remove(&old));
        assert_eq!(
            e.submission(&scope(7)).unwrap().expected_record()["presentation"]["banner"],
            Value::Null
        );
        assert!(e.submission(&scope(8)).is_err());
        assert!(e.choose_path(&old, "old.png".into()));
        let ticket = e.start_prepare(&old).unwrap();
        assert!(e.cancel_prepare(&ticket));
        assert!(
            e.complete_prepare(&ticket, &scope(7), Ok(image(Slot::NpcBanner)))
                .is_err()
        );
        assert!(e.discard(&old));
        let (record, fields) = baseline(Kind::Npc);
        e.begin(scope(7), Slot::NpcPortrait, record, fields)
            .unwrap();
        assert!(!e.choose_path(&old, "wrong.png".into()));
        assert!(
            e.complete_prepare(&ticket, &scope(7), Ok(image(Slot::NpcBanner)))
                .is_err()
        );
        assert!(!e.is_dirty());
    }
    #[test]
    fn picker_cancel_and_out_of_order_response_keep_exact_draft() {
        let (record, fields) = baseline(Kind::Faction);
        let mut e = Editor::default();
        e.begin(scope(7), Slot::FactionImage, record, fields)
            .unwrap();
        let g = e.guard().unwrap().clone();
        let old = e.begin_picker(&g).unwrap();
        let fresh = e.begin_picker(&g).unwrap();
        assert!(!e.complete_picker(&old, &scope(7), Some("old.png".into())));
        assert!(e.complete_picker(&fresh, &scope(7), None));
        let replaced = e.begin_picker(&g).unwrap();
        assert!(!e.complete_picker(
            &replaced,
            &Scope {
                host_generation: 2,
                ..scope(7)
            },
            Some("wrong-scope.png".into())
        ));
        assert!(!e.is_dirty());
        let late = e.begin_picker(&g).unwrap();
        assert!(e.choose_path(&g, "manual.png".into()));
        assert!(!e.complete_picker(&late, &scope(7), Some("late.png".into())));
        assert_eq!(e.path(), Some("manual.png"));
        let pending = e.begin_picker(&g).unwrap();
        let edit = e.path_field(&g, false);
        edit.insert("x");
        edit.undo();
        assert_eq!(e.path(), Some("manual.png"));
        assert!(!e.complete_picker(&pending, &scope(7), Some("stale.png".into())));
    }
    #[test]
    fn actual_file_preparation_is_bounded_and_checks_slot_dimensions() {
        let (record, fields) = baseline(Kind::Item);
        let mut e = Editor::default();
        e.begin(scope(7), Slot::ItemImage, record, fields).unwrap();
        let g = e.guard().unwrap().clone();
        let temp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(temp.path(), STANDARD.decode(PNG).unwrap()).unwrap();
        assert!(e.choose_path(&g, temp.path().to_string_lossy().into_owned()));
        let ticket = e.start_prepare(&g).unwrap();
        let prepared = Prepared::read_and_prepare(&ticket).unwrap();
        assert_eq!((prepared.width, prepared.height), (4, 4));
        assert!(Prepared::verify(Slot::ItemImage, prepared.url.clone(), 5, 4).is_err());
        assert!(
            e.complete_prepare(&ticket, &scope(7), Ok(image(Slot::FactionImage)))
                .is_err()
        );
        let ticket = e.start_prepare(&g).unwrap();
        e.complete_prepare(&ticket, &scope(7), Ok(prepared))
            .unwrap();
        assert!(e.can_submit());
        let unused = tempfile::NamedTempFile::new().unwrap();
        unused
            .as_file()
            .set_len((MAX_IMAGE_BYTES + 1) as u64)
            .unwrap();
        assert!(e.choose_path(&g, unused.path().to_string_lossy().into_owned()));
        let ticket = e.start_prepare(&g).unwrap();
        assert!(Prepared::read_and_prepare(&ticket).is_err());
        assert!(
            e.complete_prepare(&ticket, &scope(7), Err("failure".into()))
                .is_err()
        );
        assert!(!e.can_submit());
    }
    struct Fixture {
        editor: Editor,
        submissions: Vec<Submission>,
    }
    fn fixture(s: &Fixture, _: &mut rune::Cx<Fixture>) -> El {
        view(
            &s.editor,
            &Kit::neutral(true),
            "art",
            Actions::<Fixture> {
                lens: |s| &mut s.editor,
                input_lens: |s| &mut s.editor,
                browse: |s, _| {
                    let g = s.editor.guard().unwrap().clone();
                    let t = s.editor.begin_picker(&g).unwrap();
                    assert!(
                        s.editor
                            .complete_picker(&t, &scope(7), Some("picked.png".into()))
                    );
                },
                prepare: |s| {
                    let g = s.editor.guard().unwrap().clone();
                    let t = s.editor.start_prepare(&g).unwrap();
                    s.editor
                        .complete_prepare(&t, &scope(7), Ok(image(g.slot)))
                        .unwrap();
                },
                cancel: |s, t| {
                    s.editor.cancel_prepare(t);
                },
                apply: |s| s.submissions.push(s.editor.submission(&scope(7)).unwrap()),
                discard: |s| {
                    let g = s.editor.guard().unwrap().clone();
                    s.editor.discard(&g);
                },
            },
            false,
            false,
        )
    }
    fn settle(rt: &mut rune::Runtime<Fixture>) {
        for _ in 0..300 {
            if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                return;
            }
        }
        panic!("Artwork fixture did not settle")
    }
    fn tap(rt: &mut rune::Runtime<Fixture>, key: &str) {
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt)
    }
    #[test]
    fn rune_focus_is_pure_and_ime_retains_path_without_applying() {
        let (editor, sub) = ready(Slot::LocationImage);
        let ack = sub.verify_ack(&scope(8), acknowledgement(&sub)).unwrap();
        let mut rt = rune::Runtime::new(
            Fixture {
                editor,
                submissions: vec![],
            },
            fixture,
            (800., 500.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "art-path");
        assert!(
            rt.state.editor.can_submit(),
            "mere focus must not discard prepared artwork"
        );
        rt.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt);
        assert!(rt.state.editor.is_dirty());
        assert_eq!(
            rt.state.editor.retained_path(),
            Some(("synthetic.png", Some("追加")))
        );
        assert!(rt.state.editor.submission(&scope(7)).is_err());
        assert!(rt.state.editor.accept(&scope(8), ack).is_err());
        assert_eq!(rt.state.editor.retained_path().unwrap().1, Some("追加"));
        rt.ime(rune::Ime::Commit("追加".into()));
        settle(&mut rt);
        assert!(!rt.state.editor.can_submit());
    }
    #[test]
    fn rune_browse_prepare_apply_are_independent() {
        let mut e = Editor::default();
        let (r, f) = baseline(Kind::Npc);
        e.begin(scope(7), Slot::NpcToken, r, f).unwrap();
        let mut rt = rune::Runtime::new(
            Fixture {
                editor: e,
                submissions: vec![],
            },
            fixture,
            (800., 500.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "art-browse");
        assert_eq!(rt.state.editor.path(), Some("picked.png"));
        assert!(rt.state.submissions.is_empty());
        tap(&mut rt, "art-prepare");
        assert!(rt.state.submissions.is_empty());
        tap(&mut rt, "art-apply");
        assert_eq!(rt.state.submissions.len(), 1);
        tap(&mut rt, "art-clear");
        assert!(!rt.state.editor.is_dirty());
        tap(&mut rt, "art-remove");
        tap(&mut rt, "art-apply");
        assert_eq!(
            rt.state.submissions[1].expected_record()["presentation"]["statblock"]["tokenImage"],
            Value::Null
        );
        tap(&mut rt, "art-discard");
        assert!(rt.state.editor.guard().is_none());
    }
}
