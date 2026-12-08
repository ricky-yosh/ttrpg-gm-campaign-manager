//! GM-side local draft of the shared party inventory. All authored inventory
//! fields are player-facing, but this editor never publishes them itself.
//! The accepted host JSON is authoritative; edits preserve unmodified values
//! and unknown fields. Apply is a candidate for revision-checked host RPC.

use rune::{El, InputBudget, TextEdit, col, color::hex, row, text, text_input, tok::type_};
use rune_kit::{Button, ButtonVariant, Kit};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    io::{self, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

/// Match the backend's interoperable integer bound, not merely u64.
const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
const MAX_TEXT_CHARS: usize = 16_384;
const MAX_INTEGER_CHARS: usize = 20;
const MAX_ENTRIES: usize = 4096;
const MAX_RAW_BYTES: usize = 16 * 1024 * 1024;
// Keep overlong input visibly invalid instead of truncating it into a
// different, valid amount. The parse limit is deliberately lower.
const MAX_INTEGER_INPUT_CHARS: usize = 128;
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);
static NEXT_ENTRY: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EntryKind {
    Item,
    Material,
}

impl EntryKind {
    fn parse(value: &Value) -> Result<Self, String> {
        match value.as_str() {
            Some("item") => Ok(Self::Item),
            Some("material") => Ok(Self::Material),
            _ => Err("Inventory entry category must be item or material.".into()),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Material => "material",
        }
    }
}

/// Text may predate our editor limit. Such fields are displayed as retained
/// read-only values, never truncated or silently replaced.
struct DraftText {
    original: String,
    edit: TextEdit,
    editable: bool,
}

impl DraftText {
    fn new(original: String) -> Self {
        let editable = original.chars().count() <= MAX_TEXT_CHARS;
        let edit = TextEdit::new(if editable { &original } else { "" })
            .with_input_budget(InputBudget::chars(MAX_TEXT_CHARS));
        Self {
            original,
            edit,
            editable,
        }
    }

    fn text(&self) -> &str {
        if self.editable {
            &self.edit.text
        } else {
            &self.original
        }
    }

    fn dirty(&self) -> bool {
        self.editable && (self.edit.text != self.original || self.edit.is_composing())
    }

    fn validate(&self, field: &str) -> Result<(), String> {
        if self.edit.is_composing() {
            return Err(format!("Finish {field} input composition before applying."));
        }
        if self.editable && self.edit.text.chars().count() > MAX_TEXT_CHARS {
            return Err(format!("{field} exceeds this editor's input limit."));
        }
        Ok(())
    }
}

struct EntryDraft {
    // Kept verbatim so a field not being edited is never reconstructed.
    raw: Value,
    id: String,
    kind: EntryKind,
    original_kind: EntryKind,
    name: DraftText,
    quantity: TextEdit,
    original_quantity: u64,
    note: DraftText,
}

impl EntryDraft {
    fn new(raw: Value) -> Result<Self, String> {
        let id = required_string(&raw, "id")?;
        if id.trim().is_empty() {
            return Err("Inventory entries need a stable nonempty ID.".into());
        }
        let name = required_string(&raw, "name")?;
        let note = required_string(&raw, "note")?;
        let kind = EntryKind::parse(&raw["kind"])?;
        let quantity = accepted_integer(&raw["quantity"], false, "Entry quantity")?;
        Ok(Self {
            raw,
            id,
            kind,
            original_kind: kind,
            name: DraftText::new(name),
            quantity: integer_edit(quantity),
            original_quantity: quantity,
            note: DraftText::new(note),
        })
    }

    fn dirty(&self) -> bool {
        self.name.dirty()
            || self.note.dirty()
            || self.kind != self.original_kind
            || self.quantity.text != self.original_quantity.to_string()
            || self.quantity.is_composing()
    }

    fn candidate(&self) -> Result<Value, String> {
        self.name.validate("Entry name")?;
        self.note.validate("Public note")?;
        if self.name.text().trim().is_empty() {
            return Err("Every inventory entry needs a name.".into());
        }
        if self.quantity.is_composing() {
            return Err("Finish quantity composition before applying.".into());
        }
        let quantity = parse_integer(&self.quantity.text, false, "Entry quantity")?;
        let mut raw = self.raw.clone();
        if self.name.dirty() {
            raw["name"] = json!(self.name.text());
        }
        if self.note.dirty() {
            raw["note"] = json!(self.note.text());
        }
        if self.kind != self.original_kind {
            raw["kind"] = json!(self.kind.as_str());
        }
        if quantity != self.original_quantity {
            raw["quantity"] = json!(quantity);
        }
        Ok(raw)
    }
}

fn required_string(raw: &Value, field: &str) -> Result<String, String> {
    raw.get(field)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("Invalid inventory field {field}."))
}

fn accepted_integer(raw: &Value, allow_zero: bool, label: &str) -> Result<u64, String> {
    let value = raw
        .as_u64()
        .ok_or_else(|| format!("{label} must be a whole number."))?;
    check_integer(value, allow_zero, label)?;
    Ok(value)
}

fn check_integer(number: u64, allow_zero: bool, label: &str) -> Result<(), String> {
    if number > MAX_SAFE_INTEGER || (!allow_zero && number == 0) {
        return Err(format!(
            "{label} must be between {} and {MAX_SAFE_INTEGER}.",
            if allow_zero { 0 } else { 1 }
        ));
    }
    Ok(())
}

fn parse_integer(raw: &str, allow_zero: bool, label: &str) -> Result<u64, String> {
    // Reject negative signs, fractions, exponents, empty values and overflow.
    // No floating-point conversion, unchecked addition or saturating clamp.
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("{label} must be a whole number."));
    }
    if raw.len() > MAX_INTEGER_CHARS {
        return Err(format!("{label} exceeds the supported amount."));
    }
    let value = raw
        .parse::<u64>()
        .map_err(|_| format!("{label} exceeds the supported amount."))?;
    check_integer(value, allow_zero, label)?;
    Ok(value)
}

fn integer_edit(value: u64) -> TextEdit {
    TextEdit::new(value.to_string()).with_input_budget(InputBudget::chars(MAX_INTEGER_INPUT_CHARS))
}

fn next_entry_sequence() -> Result<u64, String> {
    let mut current = NEXT_ENTRY.load(Ordering::Relaxed);
    loop {
        let next = current
            .checked_add(1)
            .ok_or("No more local inventory identities available.")?;
        match NEXT_ENTRY.compare_exchange_weak(current, next, Ordering::Relaxed, Ordering::Relaxed)
        {
            Ok(_) => return Ok(current),
            Err(observed) => current = observed,
        }
    }
}

fn check_budget(raw: &Value) -> Result<(), String> {
    let entries = raw["entries"]
        .as_array()
        .ok_or("Invalid inventory entries.")?;
    if entries.len() > MAX_ENTRIES {
        return Err(
            "Inventory exceeds the local editor entry limit; stored data is retained.".into(),
        );
    }
    struct Budget(usize);
    impl Write for Budget {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 = self.0.checked_sub(bytes.len()).ok_or_else(|| {
                io::Error::other("Inventory exceeds the local editor byte limit.")
            })?;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    serde_json::to_writer(&mut Budget(MAX_RAW_BYTES), raw).map_err(|e| e.to_string())
}

struct InventoryDraft {
    epoch: u64,
    campaign_id: String,
    revision: u64,
    original: Value,
    original_gold: u64,
    gold: TextEdit,
    entries: Vec<EntryDraft>,
    // Retain removed IDs for the lifetime of this draft so no stale callback
    // can accidentally address a different newly added entry.
    reserved_ids: HashSet<String>,
}

impl InventoryDraft {
    fn new(campaign_id: String, revision: u64, original: Value) -> Result<Self, String> {
        if campaign_id.trim().is_empty() || !original.is_object() {
            return Err("Expected an accepted campaign and inventory object.".into());
        }
        check_budget(&original)?;
        let gold = accepted_integer(&original["gold"], true, "Gold")?;
        let raw_entries = original["entries"]
            .as_array()
            .ok_or("Invalid inventory entries.")?;
        let mut entries = Vec::with_capacity(raw_entries.len());
        let mut reserved_ids = HashSet::new();
        for raw in raw_entries {
            let entry = EntryDraft::new(raw.clone())?;
            if entry.name.text().trim().is_empty() || !reserved_ids.insert(entry.id.clone()) {
                return Err("Inventory entries need unique IDs and nonempty names.".into());
            }
            entries.push(entry);
        }
        Ok(Self {
            epoch: NEXT_EPOCH.fetch_add(1, Ordering::Relaxed),
            campaign_id,
            revision,
            original,
            original_gold: gold,
            gold: integer_edit(gold),
            entries,
            reserved_ids,
        })
    }

    fn dirty(&self) -> bool {
        self.gold.text != self.original_gold.to_string()
            || self.gold.is_composing()
            || self.entries.iter().any(EntryDraft::dirty)
            || self.original["entries"].as_array().is_none_or(|original| {
                original.len() != self.entries.len()
                    || original
                        .iter()
                        .zip(&self.entries)
                        .any(|(raw, entry)| raw["id"].as_str() != Some(&entry.id))
            })
    }

    fn candidate(&self) -> Result<InventorySubmission, String> {
        if self.gold.is_composing() {
            return Err("Finish gold composition before applying.".into());
        }
        let gold = parse_integer(&self.gold.text, true, "Gold")?;
        let mut raw = self.original.clone();
        if gold != self.original_gold {
            raw["gold"] = json!(gold);
        }
        raw["entries"] = Value::Array(
            self.entries
                .iter()
                .map(EntryDraft::candidate)
                .collect::<Result<_, _>>()?,
        );
        check_budget(&raw)?;
        Ok(InventorySubmission {
            epoch: self.epoch,
            campaign_id: self.campaign_id.clone(),
            expected_revision: self.revision,
            inventory: raw,
            original: self.original.clone(),
            scope: None,
        })
    }

    fn add_entry(&mut self) -> Result<String, String> {
        if self.entries.len() >= MAX_ENTRIES || self.reserved_ids.len() >= MAX_ENTRIES * 2 {
            return Err(
                "Local inventory draft entry/identity limit reached; apply or cancel first.".into(),
            );
        }
        // This legacy-shaped RPC accepts caller-assigned IDs. Use a
        // process+time+monotonic identity (not a security token), check it
        // against accepted and removed IDs, then keep it unchanged through
        // subsequent edits, Apply, saves and undo. No extra dependency.
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        loop {
            let sequence = next_entry_sequence()?;
            let id = format!(
                "inventory-{}-{timestamp:x}-{sequence:x}",
                std::process::id()
            );
            if self.reserved_ids.insert(id.clone()) {
                let entry = EntryDraft::new(
                    json!({"id":id,"name":"","kind":"item","quantity":1,"note":""}),
                )?;
                self.entries.push(entry);
                return Ok(id);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PageScope {
    pub host_generation: u64,
    pub mode_generation: u64,
    pub path: Option<PathBuf>,
    pub campaign_id: String,
    pub revision: u64,
    pub mount: (u32, u32, u32),
    pub editor_epoch: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct InventorySubmission {
    epoch: u64,
    pub campaign_id: String,
    pub expected_revision: u64,
    pub inventory: Value,
    pub original: Value,
    pub scope: Option<PageScope>,
}

impl InventorySubmission {
    pub(crate) fn matches_receipt(&self, revision: u64, inventory: &Value) -> bool {
        let mut expected = self.inventory.clone();
        let Some(entries) = expected["entries"].as_array_mut() else {
            return false;
        };
        for entry in entries {
            for field in ["name", "note"] {
                let Some(value) = entry[field].as_str() else {
                    return false;
                };
                entry[field] = json!(value.trim());
            }
        }
        let rev = if expected == self.original {
            Some(self.expected_revision)
        } else {
            self.expected_revision.checked_add(1)
        };
        rev == Some(revision) && inventory == &expected
    }
    pub(crate) fn params(&self) -> Value {
        json!({"inventory": self.inventory, "expectedRevision": self.expected_revision})
    }
}

#[derive(Clone, Copy)]
enum EntryField {
    Name,
    Quantity,
    Note,
}

/// Focused inventory editor with an inert input sink for old retained Rune
/// callbacks. Inventory is campaign-scoped, with no separate record ID.
pub(crate) struct InventoryEditor {
    draft: Option<InventoryDraft>,
    stale_input: TextEdit,
    error: Option<String>,
}

impl Default for InventoryEditor {
    fn default() -> Self {
        Self {
            draft: None,
            stale_input: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_TEXT_CHARS)),
            error: None,
        }
    }
}

impl InventoryEditor {
    pub(crate) fn open(
        &mut self,
        campaign_id: String,
        revision: u64,
        inventory: Value,
    ) -> Result<(), String> {
        if self.is_dirty() {
            return Err("Apply or discard the current inventory draft before navigating.".into());
        }
        let next = InventoryDraft::new(campaign_id, revision, inventory)?;
        self.draft = Some(next);
        self.error = None;
        Ok(())
    }

    pub(crate) fn clear(&mut self) -> Result<(), String> {
        if self.is_dirty() {
            return Err("Apply or discard the current inventory draft before navigating.".into());
        }
        self.draft = None;
        self.error = None;
        Ok(())
    }

    pub(crate) fn campaign_id(&self) -> Option<&str> {
        self.draft.as_ref().map(|draft| draft.campaign_id.as_str())
    }

    pub(crate) fn is_dirty(&self) -> bool {
        self.draft.as_ref().is_some_and(InventoryDraft::dirty) || self.detached_dirty()
    }
    pub(crate) fn detached_dirty(&self) -> bool {
        !self.stale_input.text.is_empty() || self.stale_input.is_composing()
    }
    pub(crate) fn epoch(&self) -> Option<u64> {
        self.draft.as_ref().map(|draft| draft.epoch)
    }

    pub(crate) fn candidate(
        &self,
        campaign_id: &str,
        revision: u64,
    ) -> Result<InventorySubmission, String> {
        let draft = self.draft.as_ref().ok_or("No focused inventory.")?;
        if self.detached_dirty() {
            return Err("Review detached inventory input before applying.".into());
        }
        if draft.campaign_id != campaign_id || draft.revision != revision {
            return Err(
                "Inventory revision or campaign no longer matches; reconcile before applying."
                    .into(),
            );
        }
        draft.candidate()
    }

    /// Only the exact outstanding submitted candidate may replace the
    /// editor, and only after a matching successful host response.
    pub(crate) fn accept(
        &mut self,
        submission: &InventorySubmission,
        campaign_id: &str,
        revision: u64,
        inventory: Value,
    ) -> Result<(), String> {
        let draft = self.draft.as_ref().ok_or("No focused inventory.")?;
        if self.detached_dirty()
            || draft.epoch != submission.epoch
            || draft.campaign_id != submission.campaign_id
            || draft.campaign_id != campaign_id
            || draft.revision != submission.expected_revision
            || draft.original != submission.original
            || !submission.matches_receipt(revision, &inventory)
            || draft.candidate()?.inventory != submission.inventory
        {
            return Err("Inventory response does not match the current draft.".into());
        }
        let next = InventoryDraft::new(draft.campaign_id.clone(), revision, inventory)?;
        self.draft = Some(next);
        self.error = None;
        Ok(())
    }

    pub(crate) fn discard(&mut self) {
        if let Some(draft) = &self.draft {
            self.draft = Some(
                InventoryDraft::new(
                    draft.campaign_id.clone(),
                    draft.revision,
                    draft.original.clone(),
                )
                .expect("accepted inventory"),
            );
        }
        self.stale_input = TextEdit::new("").with_input_budget(InputBudget::chars(MAX_TEXT_CHARS));
        self.error = None;
    }

    /// Refresh from a new accepted snapshot only if no draft is dirty.
    pub(crate) fn rebase_clean(
        &mut self,
        campaign_id: &str,
        revision: u64,
        inventory: Value,
    ) -> Result<(), String> {
        let draft = self.draft.as_ref().ok_or("No focused inventory.")?;
        if draft.campaign_id != campaign_id || revision < draft.revision || self.is_dirty() {
            return Err(
                "Inventory changed since the draft opened; apply or discard it explicitly.".into(),
            );
        }
        let next = InventoryDraft::new(campaign_id.into(), revision, inventory)?;
        self.draft = Some(next);
        self.error = None;
        Ok(())
    }

    pub(crate) fn retained_fields(&self) -> Vec<(String, String, Option<String>)> {
        let mut values = Vec::new();
        if let Some(draft) = self.draft.as_ref().filter(|d| d.dirty()) {
            values.push((
                "Gold".into(),
                draft.gold.text.clone(),
                draft.gold.preedit().map(|(s, _)| s.to_owned()),
            ));
            for entry in &draft.entries {
                let label = format!("Inventory entry {}", display_text(&entry.id));
                values.push((
                    format!("{label} name"),
                    display_text(entry.name.text()),
                    entry.name.edit.preedit().map(|(s, _)| s.to_owned()),
                ));
                values.push((
                    format!("{label} category"),
                    entry.kind.as_str().into(),
                    None,
                ));
                values.push((
                    format!("{label} quantity"),
                    entry.quantity.text.clone(),
                    entry.quantity.preedit().map(|(s, _)| s.to_owned()),
                ));
                values.push((
                    format!("{label} public note"),
                    display_text(entry.note.text()),
                    entry.note.edit.preedit().map(|(s, _)| s.to_owned()),
                ));
            }
            if let Some(original) = draft.original["entries"].as_array() {
                for row in original {
                    if let Some(id) = row["id"].as_str()
                        && !draft.entries.iter().any(|e| e.id == id)
                    {
                        values.push(("Removed inventory entry".into(), display_text(id), None));
                    }
                }
            }
        }
        if self.detached_dirty() {
            values.push((
                "Detached inventory input".into(),
                self.stale_input.text.clone(),
                self.stale_input.preedit().map(|(s, _)| s.to_owned()),
            ));
        }
        values
    }

    fn has_composition(&self) -> bool {
        self.stale_input.is_composing()
            || self.draft.as_ref().is_some_and(|d| {
                d.gold.is_composing()
                    || d.entries.iter().any(|e| {
                        e.name.edit.is_composing()
                            || e.quantity.is_composing()
                            || e.note.edit.is_composing()
                    })
            })
    }
    fn gold_for(&mut self, epoch: u64) -> &mut TextEdit {
        if let Some(draft) = &mut self.draft
            && draft.epoch == epoch
        {
            return &mut draft.gold;
        }
        &mut self.stale_input
    }

    fn input_for(&mut self, epoch: u64, id: &str, field: EntryField) -> &mut TextEdit {
        if let Some(draft) = &mut self.draft
            && draft.epoch == epoch
            && let Some(entry) = draft.entries.iter_mut().find(|entry| entry.id == id)
        {
            match field {
                EntryField::Name if entry.name.editable => return &mut entry.name.edit,
                EntryField::Note if entry.note.editable => return &mut entry.note.edit,
                EntryField::Quantity => return &mut entry.quantity,
                _ => {}
            }
        }
        &mut self.stale_input
    }

    fn choose_kind(&mut self, epoch: u64, id: &str, kind: EntryKind) {
        if self.has_composition() {
            self.error = Some("Finish inventory text composition first.".into());
            return;
        }
        if let Some(draft) = &mut self.draft
            && draft.epoch == epoch
            && let Some(entry) = draft.entries.iter_mut().find(|entry| entry.id == id)
        {
            entry.kind = kind;
        }
    }

    fn add(&mut self, epoch: u64) {
        if self.has_composition() {
            self.error = Some("Finish inventory text composition first.".into());
            return;
        }
        if let Some(draft) = &mut self.draft
            && draft.epoch == epoch
        {
            self.error = draft.add_entry().err();
        }
    }

    fn remove(&mut self, epoch: u64, id: &str) {
        if self.has_composition() {
            self.error = Some("Finish inventory text composition first.".into());
            return;
        }
        if let Some(draft) = &mut self.draft
            && draft.epoch == epoch
        {
            draft.entries.retain(|entry| entry.id != id);
        }
    }
}

fn tint(code: &str) -> rune::Color {
    hex(code).expect("static inventory color")
}

fn muted(label: impl Into<String>) -> El {
    text(label).font(type_::LABEL).color(tint("#a3b2b9")).wrap()
}

fn title(label: impl Into<String>) -> El {
    text(label)
        .font(rune::TextStyle::new(19.0, 600.0))
        .color(tint("#e8e3d8"))
        .wrap()
}

fn button<S: 'static>(
    kit: &Kit,
    key: String,
    label: &str,
    active: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(label)
        .variant(if active {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .on_press(on_press)
        .build(kit)
        .key(key)
}

fn field<S: 'static>(
    edit: &TextEdit,
    key: String,
    label: &str,
    multiline: bool,
    budget: usize,
    on_edit: impl Fn(&mut S) -> &mut TextEdit + 'static,
) -> El {
    let field = text_input(edit, type_::BODY)
        .key(key)
        .label(label)
        .w_full()
        .min_w(0.0)
        .padding(7.0)
        .radius(5.0)
        .fill(tint("#263239"))
        .border(1.0, tint("#52686e"))
        .color(tint("#e8e3d8"))
        .max_len(budget)
        .on_edit(on_edit);
    let field = if multiline {
        field.return_inserts_newline(true).min_h(62.0)
    } else {
        field.single_line().min_h(34.0)
    };
    col()
        .w_full()
        .min_w(0.0)
        .gap(4.0)
        .child(muted(label))
        .child(field)
}

fn entry_view<S: 'static>(
    draft: &InventoryDraft,
    entry: &EntryDraft,
    kit: &Kit,
    prefix: &str,
    lens: fn(&mut S) -> &mut InventoryEditor,
) -> El {
    let epoch = draft.epoch;
    let base = format!("{prefix}-entry-{}", entry.id);
    let mut panel = col()
        .key(base.clone())
        .w_full()
        .min_w(0.0)
        .gap(7.0)
        .padding(9.0)
        .fill(tint("#202c33"))
        .border(1.0, tint("#43555d"))
        .radius(6.0);
    if entry.name.editable {
        let id = entry.id.clone();
        panel = panel.child(field(
            &entry.name.edit,
            format!("{base}-name"),
            "Entry name",
            false,
            MAX_TEXT_CHARS,
            move |state: &mut S| lens(state).input_for(epoch, &id, EntryField::Name),
        ));
    } else {
        panel = panel.child(muted(
            "Entry name exceeds the editor limit; retained unchanged.",
        ));
    }
    let mut categories = row().gap(6.0).center_y().child(muted("Category"));
    for (kind, label) in [(EntryKind::Item, "Item"), (EntryKind::Material, "Material")] {
        let id = entry.id.clone();
        categories = categories.child(button(
            kit,
            format!("{base}-kind-{}", kind.as_str()),
            label,
            entry.kind == kind,
            move |state: &mut S| lens(state).choose_kind(epoch, &id, kind),
        ));
    }
    panel = panel.child(categories);
    let id = entry.id.clone();
    panel = panel.child(field(
        &entry.quantity,
        format!("{base}-quantity"),
        "Quantity (positive whole number)",
        false,
        MAX_INTEGER_INPUT_CHARS,
        move |state: &mut S| lens(state).input_for(epoch, &id, EntryField::Quantity),
    ));
    if entry.note.editable {
        let id = entry.id.clone();
        panel = panel.child(field(
            &entry.note.edit,
            format!("{base}-note"),
            "Public note",
            true,
            MAX_TEXT_CHARS,
            move |state: &mut S| lens(state).input_for(epoch, &id, EntryField::Note),
        ));
    } else {
        panel = panel.child(muted(
            "Existing public note exceeds the editor limit; retained unchanged.",
        ));
    }
    let id = entry.id.clone();
    panel.child(button(
        kit,
        format!("{base}-remove"),
        "Remove entry from draft",
        false,
        move |state: &mut S| lens(state).remove(epoch, &id),
    ))
}

fn display_text(value: &str) -> String {
    if value.chars().count() <= MAX_TEXT_CHARS {
        value.to_owned()
    } else {
        format!(
            "{}… (stored text retained unchanged)",
            value.chars().take(MAX_TEXT_CHARS).collect::<String>()
        )
    }
}

pub(crate) struct PageView<S> {
    pub editing: bool,
    pub edit_entry: bool,
    pub enabled: bool,
    pub lens: fn(&mut S) -> &mut InventoryEditor,
    pub begin: Box<dyn Fn(&mut S)>,
    pub apply: Box<dyn Fn(&mut S)>,
    pub discard: Box<dyn Fn(&mut S)>,
    pub undo: Box<dyn Fn(&mut S)>,
    pub redo: Box<dyn Fn(&mut S)>,
}

/// Read shows accepted working values, not a mutation surface. Local Edit
/// never publishes; only an explicit campaign Save can update saved Next.
pub(crate) fn inventory_view<S: 'static>(
    editor: &InventoryEditor,
    kit: &Kit,
    prefix: &str,
    page: PageView<S>,
) -> El {
    let Some(draft) = &editor.draft else {
        return muted("Open the party inventory.");
    };
    let epoch = draft.epoch;
    let mut panel = col().key(format!("{prefix}-editor")).w_full().min_w(0.).gap(11.).padding(12.)
        .child(title("Party inventory"))
        .child(muted("All inventory details are public when explicitly presented. Only campaign Save changes saved publication."));
    if !page.editing {
        panel = panel
            .child(
                row()
                    .gap(6.)
                    .flex_wrap()
                    .child(
                        button(
                            kit,
                            format!("{prefix}-edit"),
                            "Edit inventory",
                            true,
                            page.begin,
                        )
                        .disabled(!page.edit_entry),
                    )
                    .child(
                        button(
                            kit,
                            format!("{prefix}-undo"),
                            "Undo campaign edit",
                            false,
                            page.undo,
                        )
                        .disabled(!page.enabled),
                    )
                    .child(
                        button(
                            kit,
                            format!("{prefix}-redo"),
                            "Redo campaign edit",
                            false,
                            page.redo,
                        )
                        .disabled(!page.enabled),
                    ),
            )
            .child(muted("Read-only accepted inventory"))
            .child(
                title(format!("Gold: {}", draft.original_gold)).key(format!("{prefix}-gold-read")),
            )
            .child(title("Items & materials"));
        if draft.original["entries"]
            .as_array()
            .is_some_and(Vec::is_empty)
        {
            panel = panel.child(muted("No entries."));
        }
        // The accepted raw object is the read source, never local draft values.
        if let Some(entries) = draft.original["entries"].as_array() {
            for row in entries {
                let id = row["id"].as_str().unwrap_or("");
                let name = row["name"].as_str().unwrap_or("");
                let note = row["note"].as_str().unwrap_or("");
                let quantity = row["quantity"].as_u64().unwrap_or(0);
                let kind = if row["kind"].as_str() == Some("material") {
                    "Material"
                } else {
                    "Item"
                };
                let base = format!("{prefix}-entry-{id}");
                let mut card = col()
                    .w_full()
                    .min_w(0.)
                    .gap(5.)
                    .padding(9.)
                    .radius(6.)
                    .fill(tint("#202c33"))
                    .child(
                        text(display_text(name))
                            .font(type_::BODY)
                            .selectable(true)
                            .wrap()
                            .key(format!("{base}-name-read")),
                    )
                    .child(
                        muted(format!("{kind} · Quantity: {quantity}"))
                            .key(format!("{base}-quantity-read")),
                    );
                if !note.is_empty() {
                    card = card.child(
                        text(display_text(note))
                            .selectable(true)
                            .wrap()
                            .key(format!("{base}-note-read")),
                    );
                }
                panel = panel.child(card);
            }
        }
        return panel;
    }
    let lens = page.lens;
    panel = panel
        .child(muted(if editor.is_dirty() {
            "Unsaved inventory draft"
        } else {
            "Editing a local inventory draft"
        }))
        .child(
            row()
                .gap(6.)
                .flex_wrap()
                .child(
                    button(
                        kit,
                        format!("{prefix}-apply"),
                        "Apply changes",
                        true,
                        page.apply,
                    )
                    .disabled(!page.enabled),
                )
                .child(
                    button(
                        kit,
                        format!("{prefix}-discard"),
                        "Cancel",
                        false,
                        page.discard,
                    )
                    .disabled(!page.enabled),
                ),
        )
        .child(field(
            &draft.gold,
            format!("{prefix}-gold"),
            "Gold (nonnegative whole number)",
            false,
            MAX_INTEGER_INPUT_CHARS,
            move |s: &mut S| lens(s).gold_for(epoch),
        ))
        .child(
            row()
                .gap(8.)
                .center_y()
                .child(title("Items & materials"))
                .child(
                    button(
                        kit,
                        format!("{prefix}-add"),
                        "Add entry",
                        true,
                        move |s: &mut S| lens(s).add(epoch),
                    )
                    .disabled(!page.enabled),
                ),
        );
    if let Some(error) = &editor.error {
        panel = panel.child(muted(error));
    }
    if draft.entries.is_empty() {
        panel = panel.child(muted("No entries."));
    }
    for entry in &draft.entries {
        panel = panel.child(entry_view(draft, entry, kit, prefix, lens));
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    impl InventoryEditor {
        fn candidate_current(&self) -> Result<InventorySubmission, String> {
            let draft = self.draft.as_ref().ok_or("No focused test draft.")?;
            self.candidate(&draft.campaign_id, draft.revision)
        }
    }

    fn fixture() -> Value {
        json!({
            "gold":12,
            "entries":[
                {"id":"rope","name":"Rope","kind":"material","quantity":3,
                    "note":"Hemp","future":{"keep":true}},
                {"id":"lamp","name":"Lamp","kind":"item","quantity":1,
                    "note":"","other":["opaque"]}
            ],
            "futureInventory":{"keep":[1,true]}
        })
    }

    fn opened() -> InventoryEditor {
        let mut editor = InventoryEditor::default();
        editor.open("campaign-1".into(), 7, fixture()).unwrap();
        editor
    }

    fn epoch(editor: &InventoryEditor) -> u64 {
        editor.draft.as_ref().unwrap().epoch
    }

    fn edit(editor: &mut InventoryEditor, id: &str, field: EntryField, value: &str) {
        let current = epoch(editor);
        editor.input_for(current, id, field).text = value.into();
    }

    fn gold(editor: &mut InventoryEditor, value: &str) {
        let current = epoch(editor);
        editor.gold_for(current).text = value.into();
    }

    #[test]
    fn candidate_preserves_untouched_fields_and_uses_actual_rpc_shape() {
        let mut editor = opened();
        assert_eq!(editor.campaign_id(), Some("campaign-1"));
        assert_eq!(editor.candidate_current().unwrap().inventory, fixture());
        assert!(!editor.is_dirty());
        gold(&mut editor, "24");
        edit(&mut editor, "rope", EntryField::Name, " New rope ");
        edit(&mut editor, "rope", EntryField::Note, " Public note ");
        edit(&mut editor, "rope", EntryField::Quantity, "5");
        let current = epoch(&editor);
        editor.choose_kind(current, "rope", EntryKind::Item);
        assert!(editor.candidate("wrong-campaign", 7).is_err());
        assert!(editor.candidate("campaign-1", 8).is_err());
        let submission = editor.candidate_current().unwrap();
        let mut expected = fixture();
        expected["gold"] = json!(24);
        expected["entries"][0]["name"] = json!(" New rope ");
        expected["entries"][0]["note"] = json!(" Public note ");
        expected["entries"][0]["quantity"] = json!(5);
        expected["entries"][0]["kind"] = json!("item");
        assert_eq!(
            submission.params(),
            json!({"inventory":expected,"expectedRevision":7})
        );
        assert!(editor.is_dirty());
        assert!(editor.clear().is_err());
        assert!(editor.open("other".into(), 0, fixture()).is_err());
        let mut normalized = expected;
        normalized["entries"][0]["name"] = json!("New rope");
        normalized["entries"][0]["note"] = json!("Public note");
        assert!(
            editor
                .accept(&submission, "wrong-campaign", 8, normalized.clone())
                .is_err()
        );
        assert!(
            editor
                .accept(&submission, "campaign-1", 9, normalized.clone())
                .is_err()
        );
        assert!(
            editor
                .accept(&submission, "campaign-1", 6, normalized.clone())
                .is_err()
        );
        let mut unexpected = normalized.clone();
        unexpected["entries"][0]["id"] = json!("another-entry");
        assert!(
            editor
                .accept(&submission, "campaign-1", 8, unexpected)
                .is_err()
        );
        editor
            .accept(&submission, "campaign-1", 8, normalized.clone())
            .unwrap();
        assert_eq!(editor.candidate_current().unwrap().inventory, normalized);
        assert_eq!(editor.candidate_current().unwrap().expected_revision, 8);
        assert!(!editor.is_dirty());
    }

    #[test]
    fn checked_integer_bounds_match_backend_without_coercion() {
        assert_eq!(parse_integer("0", true, "Gold").unwrap(), 0);
        assert_eq!(
            parse_integer(&MAX_SAFE_INTEGER.to_string(), true, "Gold").unwrap(),
            MAX_SAFE_INTEGER
        );
        for invalid in [
            "",
            "-1",
            "+1",
            "1.2",
            "1e2",
            " 1",
            "1 ",
            "１２",
            "9007199254740992",
            "18446744073709551616",
            "0000000000000000000000001",
        ] {
            assert!(parse_integer(invalid, true, "Gold").is_err(), "{invalid}");
        }
        assert!(parse_integer("0", false, "Quantity").is_err());
        assert_eq!(parse_integer("1", false, "Quantity").unwrap(), 1);
        let mut editor = opened();
        gold(&mut editor, "-1");
        assert!(editor.candidate_current().is_err());
        assert!(editor.is_dirty());
        gold(&mut editor, "0");
        edit(&mut editor, "rope", EntryField::Quantity, "0");
        assert!(editor.candidate_current().is_err());
        edit(&mut editor, "rope", EntryField::Quantity, "4");
        assert_eq!(editor.candidate_current().unwrap().inventory["gold"], 0);
        assert_eq!(editor.draft.as_ref().unwrap().original, fixture());
        editor.discard();
        assert_eq!(editor.candidate_current().unwrap().inventory, fixture());
    }

    #[test]
    fn add_remove_keep_stable_ids_and_never_reuse_removed_identity_in_draft() {
        let mut editor = opened();
        let current = epoch(&editor);
        editor.add(current);
        let added = editor
            .draft
            .as_ref()
            .unwrap()
            .entries
            .last()
            .unwrap()
            .id
            .clone();
        assert!(editor.is_dirty());
        assert!(editor.candidate_current().is_err()); // new blank name must be filled
        edit(&mut editor, &added, EntryField::Name, "New rope");
        editor.choose_kind(current, &added, EntryKind::Material);
        let submission = editor.candidate_current().unwrap();
        assert_eq!(submission.inventory["entries"][2]["id"], added);
        editor.remove(current, &added);
        editor.input_for(current, &added, EntryField::Name).text = "stale".into();
        assert!(editor.detached_dirty());
        assert!(editor.candidate_current().is_err());
        editor.discard();
        let current = epoch(&editor);
        editor.remove(current, "rope");
        editor.add(current);
        let second = editor
            .draft
            .as_ref()
            .unwrap()
            .entries
            .last()
            .unwrap()
            .id
            .clone();
        assert_ne!(added, second);
        assert_ne!(second, "rope");
        edit(&mut editor, &second, EntryField::Name, "Replacement");
        let raw = editor.candidate_current().unwrap().inventory;
        assert_eq!(raw["entries"].as_array().unwrap().len(), 2);
        assert_eq!(raw["entries"][0], fixture()["entries"][1]);
        assert_eq!(raw["entries"][1]["id"], second);
        editor.discard();
        assert_eq!(editor.candidate_current().unwrap().inventory, fixture());
        editor.remove(current, "rope");
        editor.add(current);
        assert_eq!(editor.candidate_current().unwrap().inventory, fixture()); // stale callbacks ignored
    }

    #[test]
    fn async_response_and_clean_rebase_cannot_overwrite_a_later_local_draft() {
        let mut editor = opened();
        gold(&mut editor, "20");
        let submitted = editor.candidate_current().unwrap();
        gold(&mut editor, "30");
        assert!(
            editor
                .accept(&submitted, "campaign-1", 8, submitted.inventory.clone())
                .is_err()
        );
        assert_eq!(editor.candidate_current().unwrap().inventory["gold"], 30);
        assert!(editor.rebase_clean("campaign-1", 8, fixture()).is_err());
        editor.discard();
        assert!(editor.rebase_clean("other", 8, fixture()).is_err());
        assert!(editor.rebase_clean("campaign-1", 6, fixture()).is_err());
        editor.rebase_clean("campaign-1", 8, fixture()).unwrap();
        assert_eq!(editor.candidate_current().unwrap().expected_revision, 8);
        assert!(
            editor
                .accept(&submitted, "campaign-1", 8, submitted.inventory.clone())
                .is_err()
        );
        editor.clear().unwrap();
        assert!(editor.campaign_id().is_none());
    }

    #[test]
    fn malformed_accepted_input_rejected_and_oversized_text_retained() {
        let mut editor = opened();
        let mut duplicate = fixture();
        duplicate["entries"][1]["id"] = json!("rope");
        assert!(editor.open("campaign-1".into(), 8, duplicate).is_err());
        let mut bad_kind = fixture();
        bad_kind["entries"][1]["kind"] = json!("other");
        assert!(editor.open("campaign-1".into(), 8, bad_kind).is_err());
        assert_eq!(editor.candidate_current().unwrap().inventory, fixture());
        let mut huge = fixture();
        huge["entries"][0]["note"] = json!("x".repeat(MAX_TEXT_CHARS + 1));
        editor.open("campaign-1".into(), 8, huge.clone()).unwrap();
        edit(&mut editor, "rope", EntryField::Note, "must not truncate");
        assert!(editor.detached_dirty() && editor.candidate_current().is_err());
        editor.discard();
        gold(&mut editor, "13");
        huge["gold"] = json!(13);
        assert_eq!(editor.candidate_current().unwrap().inventory, huge);
    }

    struct Fixture {
        editor: InventoryEditor,
        accepted: Value,
        editing: bool,
    }
    impl Fixture {
        fn new() -> Self {
            Self {
                editor: opened(),
                accepted: fixture(),
                editing: false,
            }
        }
        fn apply(&mut self) {
            let submission = self.editor.candidate_current().unwrap();
            self.editor
                .accept(
                    &submission,
                    "campaign-1",
                    submission.expected_revision + 1,
                    submission.inventory.clone(),
                )
                .unwrap();
            self.accepted = submission.inventory;
            self.editing = false;
        }
        fn discard(&mut self) {
            self.editor.discard();
            self.editing = false;
        }
        fn begin(&mut self) {
            self.editor.discard();
            self.editing = true;
        }
    }

    fn view(state: &Fixture, _: &mut Cx<Fixture>) -> El {
        inventory_view(
            &state.editor,
            &Kit::neutral(true),
            "inventory",
            PageView {
                editing: state.editing,
                edit_entry: true,
                enabled: true,
                lens: |state: &mut Fixture| &mut state.editor,
                begin: Box::new(Fixture::begin),
                apply: Box::new(Fixture::apply),
                discard: Box::new(Fixture::discard),
                undo: Box::new(|_| {}),
                redo: Box::new(|_| {}),
            },
        )
    }

    fn settle(runtime: &mut Runtime<Fixture>) {
        for _ in 0..300 {
            if !runtime.frame(1.0 / 60.0) && !runtime.has_pending_input() {
                return;
            }
        }
        panic!("Rune inventory fixture did not settle");
    }

    fn click(runtime: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = runtime.find(key).unwrap_or_else(|| panic!("Missing {key}"));
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        settle(runtime);
    }

    #[test]
    fn real_rune_input_and_add_remove_apply_discard_are_explicit() {
        let mut runtime = Runtime::new(Fixture::new(), view, (800.0, 1600.0), Env::new(true, 1.0));
        settle(&mut runtime);
        assert!(runtime.find("inventory-gold").is_none());
        assert!(runtime.find("inventory-gold-read").is_some());
        click(&mut runtime, "inventory-edit");
        click(&mut runtime, "inventory-gold");
        runtime.paste("3");
        settle(&mut runtime);
        click(&mut runtime, "inventory-entry-rope-remove");
        click(&mut runtime, "inventory-entry-lamp-remove");
        click(&mut runtime, "inventory-add");
        let id = runtime.state.editor.draft.as_ref().unwrap().entries[0]
            .id
            .clone();
        click(&mut runtime, &format!("inventory-entry-{id}-name"));
        runtime.paste("New item");
        settle(&mut runtime);
        click(&mut runtime, &format!("inventory-entry-{id}-kind-material"));
        click(&mut runtime, &format!("inventory-entry-{id}-note"));
        runtime.paste("Public detail");
        settle(&mut runtime);
        assert!(runtime.state.editor.is_dirty());
        assert_eq!(runtime.state.accepted, fixture());
        let edited = runtime.state.editor.candidate_current().unwrap().inventory;
        assert_eq!(edited["gold"], 123);
        assert_eq!(
            edited["entries"][0],
            json!({"id":id,"name":"New item","kind":"material","quantity":1,"note":"Public detail"})
        );
        click(&mut runtime, "inventory-apply");
        assert_eq!(runtime.state.accepted, edited);
        assert!(!runtime.state.editor.is_dirty());
        assert!(runtime.find("inventory-edit").is_some());
        click(&mut runtime, "inventory-edit");
        click(&mut runtime, &format!("inventory-entry-{id}-remove"));
        assert!(runtime.state.editor.is_dirty());
        click(&mut runtime, "inventory-discard");
        assert_eq!(
            runtime.state.editor.candidate_current().unwrap().inventory,
            edited
        );
        assert!(!runtime.state.editor.is_dirty());
    }
}
