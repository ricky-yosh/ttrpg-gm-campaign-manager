//! GM-only record lifecycle controls. Typed host DTOs and explicit user
//! gestures, never host calls. Archive is the default removal workflow;
//! permanent deletion requires a fresh preview and a second explicit press.
//! The integrating state must retain host worker/dirty guards and reconcile
//! acknowledged mutations even if a UI scope has since changed.

use rune::{El, TextStyle, col, color::hex, row, text};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_PAGE_SIZE: usize = 256;
const MAX_PAGE_BYTES: usize = 1024 * 1024;
const MAX_DISPLAY_BYTES: usize = 512;
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

fn epoch() -> u64 {
    NEXT_EPOCH.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum LifecycleKind {
    Npc,
    Location,
    Faction,
    Thread,
    Item,
    Session,
    Map,
    CreatureDefinition,
    CreatureInstance,
    Scene,
}

impl LifecycleKind {
    pub(crate) fn wire(self) -> &'static str {
        match self {
            Self::Npc => "npc",
            Self::Location => "location",
            Self::Faction => "faction",
            Self::Thread => "thread",
            Self::Item => "item",
            Self::Session => "session",
            Self::Map => "map",
            Self::CreatureDefinition => "creatureDefinition",
            Self::CreatureInstance => "creatureInstance",
            Self::Scene => "scene",
        }
    }
    pub(crate) const ALL: [Self; 10] = [
        Self::Npc,
        Self::Location,
        Self::Faction,
        Self::Thread,
        Self::Item,
        Self::Session,
        Self::Map,
        Self::CreatureDefinition,
        Self::CreatureInstance,
        Self::Scene,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Npc => "NPC",
            Self::Location => "Location",
            Self::Faction => "Faction",
            Self::Thread => "Thread",
            Self::Item => "Item",
            Self::Session => "Session",
            Self::Map => "Map",
            Self::CreatureDefinition => "Creature definition",
            Self::CreatureInstance => "Creature instance",
            Self::Scene => "Scene",
        }
    }
}

/// Exact host identity; never trim or substitute display names for IDs.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RecordTarget {
    pub kind: LifecycleKind,
    pub id: String,
}

impl RecordTarget {
    pub(crate) fn new(kind: LifecycleKind, id: impl Into<String>) -> Result<Self, String> {
        let target = Self {
            kind,
            id: id.into(),
        };
        target.validate()?;
        Ok(target)
    }

    fn validate(&self) -> Result<(), String> {
        if self.id.is_empty() || self.id.len() > MAX_PAGE_BYTES {
            Err("Record identity is empty or exceeds the host response budget.".into())
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum RecordStatus {
    Active,
    Archived,
}
impl RecordStatus {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Archived => "Archived",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct LifecycleSummary {
    pub target: RecordTarget,
    pub name: String,
    pub name_truncated: bool,
    pub status: RecordStatus,
}
impl LifecycleSummary {
    fn validate(&self) -> Result<(), String> {
        self.target.validate()?;
        if self.name.is_empty() || self.name.len() > MAX_DISPLAY_BYTES {
            return Err("Invalid bounded record display summary.".into());
        }
        Ok(())
    }

    pub(crate) fn display_name(&self) -> String {
        if self.name_truncated {
            format!("{}…", self.name)
        } else {
            self.name.clone()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct LifecycleRecordResponse {
    pub revision: u64,
    pub record: LifecycleSummary,
}

/// Campaign identity is a local guard, not an extra field of the lifecycle
/// RPC payload. The integrating worker must also bind its host generation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RecordScope {
    pub campaign_id: String,
    pub revision: u64,
    pub target: RecordTarget,
}
impl RecordScope {
    pub(crate) fn new(
        campaign_id: impl Into<String>,
        revision: u64,
        target: RecordTarget,
    ) -> Result<Self, String> {
        let scope = Self {
            campaign_id: campaign_id.into(),
            revision,
            target,
        };
        scope.target.validate()?;
        if scope.campaign_id.is_empty() {
            return Err("Lifecycle requires an active campaign.".into());
        }
        Ok(scope)
    }

    pub(crate) fn status_params(&self) -> Value {
        json!({"target":self.target})
    }

    fn validate_response(&self, response: &LifecycleRecordResponse) -> Result<(), String> {
        response.record.validate()?;
        if response.revision != self.revision || response.record.target != self.target {
            return Err(
                "Lifecycle response belongs to a different record or campaign revision.".into(),
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DeleteImpact {
    pub detached_children: usize,
    pub map_attachments_removed: usize,
    pub map_pins_removed: usize,
    pub map_tokens_removed: usize,
    pub incoming_map_shortcuts_cleared: usize,
    pub pin_visibility_targets_reset: usize,
    pub token_visibility_targets_reset: usize,
    pub knowledge_membership_removed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DeletePreview {
    pub revision: u64,
    pub record: LifecycleSummary,
    pub impact: DeleteImpact,
    pub confirmation_message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DeleteResponse {
    pub revision: u64,
    pub deleted: bool,
    pub impact: DeleteImpact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LifecycleOperation {
    Archive,
    Restore,
    PreviewDelete,
    DeletePermanent,
}
impl LifecycleOperation {
    pub(crate) fn method(self) -> &'static str {
        match self {
            Self::Archive => "record.archive",
            Self::Restore => "record.restore",
            Self::PreviewDelete => "record.deletePreview",
            Self::DeletePermanent => "record.deletePermanent",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LifecycleCommand {
    pub scope: RecordScope,
    pub operation: LifecycleOperation,
    ticket: u64,
    impact: Option<DeleteImpact>,
}
impl LifecycleCommand {
    pub(crate) fn method(&self) -> &'static str {
        self.operation.method()
    }

    pub(crate) fn params(&self) -> Value {
        match self.operation {
            LifecycleOperation::Archive | LifecycleOperation::Restore => {
                json!({"target":self.scope.target,"expectedRevision":self.scope.revision})
            }
            LifecycleOperation::PreviewDelete => self.scope.status_params(),
            LifecycleOperation::DeletePermanent => {
                json!({"target":self.scope.target,"expectedRevision":self.scope.revision,
                    "confirmation":{"target":self.scope.target,"confirmed":true}})
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gesture {
    Archive,
    Restore,
    ReviewDelete,
    CancelDelete,
    ConfirmDelete,
}

/// An event is valid only for the mounted panel generation. Replacing a
/// record, accepting a preview, or canceling rotates the generation, so
/// retained callbacks cannot confirm a newer preview of even the same ID.
#[derive(Clone, Debug)]
pub(crate) struct LifecycleEvent {
    scope: RecordScope,
    generation: u64,
    gesture: Gesture,
}

#[derive(Clone)]
pub(crate) struct LifecyclePanel {
    scope: RecordScope,
    record: Option<LifecycleSummary>,
    generation: u64,
    pending: Option<LifecycleCommand>,
    preview: Option<DeletePreview>,
}

impl LifecyclePanel {
    pub(crate) fn new(
        scope: RecordScope,
        response: LifecycleRecordResponse,
    ) -> Result<Self, String> {
        scope.validate_response(&response)?;
        Ok(Self {
            scope,
            record: Some(response.record),
            generation: epoch(),
            pending: None,
            preview: None,
        })
    }

    pub(crate) fn scope(&self) -> &RecordScope {
        &self.scope
    }
    pub(crate) fn record(&self) -> Option<&LifecycleSummary> {
        self.record.as_ref()
    }
    pub(crate) fn preview(&self) -> Option<&DeletePreview> {
        self.preview.as_ref()
    }
    pub(crate) fn pending(&self) -> Option<&LifecycleCommand> {
        self.pending.as_ref()
    }

    /// Integrating editor must render read-only unless this returns true.
    /// Dirty/busy owner state is an additional guard for authoring actions.
    pub(crate) fn may_edit(&self, current: &RecordScope) -> bool {
        &self.scope == current
            && self.pending.is_none()
            && self.preview.is_none()
            && self
                .record
                .as_ref()
                .is_some_and(|record| record.status == RecordStatus::Active)
    }

    fn event(&self, gesture: Gesture) -> LifecycleEvent {
        LifecycleEvent {
            scope: self.scope.clone(),
            generation: self.generation,
            gesture,
        }
    }

    /// Admission is separate from rendering disabled buttons. Stale retained
    /// handlers, a dirty editor, an outstanding worker request, or mismatched
    /// campaign/revision/selection may not dispatch any command.
    pub(crate) fn begin(
        &mut self,
        event: LifecycleEvent,
        current: &RecordScope,
        dirty_or_busy: bool,
    ) -> Result<Option<LifecycleCommand>, String> {
        if event.generation != self.generation
            || event.scope != self.scope
            || current != &self.scope
        {
            return Err("Lifecycle control is stale. Refresh the selected record.".into());
        }
        if self.pending.is_some() {
            return Err("Wait for the outstanding lifecycle command.".into());
        }
        if event.gesture == Gesture::CancelDelete {
            self.preview = None;
            self.generation = epoch();
            return Ok(None);
        }
        if dirty_or_busy {
            return Err(
                "Apply or discard local edits, and wait for outstanding host work first.".into(),
            );
        }
        let record = self
            .record
            .as_ref()
            .ok_or("Record was removed; refresh the directory.")?;
        let operation = match event.gesture {
            Gesture::Archive if record.status == RecordStatus::Active && self.preview.is_none() => {
                LifecycleOperation::Archive
            }
            Gesture::Restore
                if record.status == RecordStatus::Archived && self.preview.is_none() =>
            {
                LifecycleOperation::Restore
            }
            Gesture::ReviewDelete if self.preview.is_none() => LifecycleOperation::PreviewDelete,
            Gesture::ConfirmDelete if self.preview.is_some() => LifecycleOperation::DeletePermanent,
            _ => return Err("Lifecycle action is not available in the current state.".into()),
        };
        let impact = if operation == LifecycleOperation::DeletePermanent {
            let preview = self
                .preview
                .take()
                .ok_or("Review permanent deletion first.")?;
            if preview.revision != self.scope.revision || preview.record != *record {
                return Err("Deletion preview is stale; review it again.".into());
            }
            Some(preview.impact)
        } else {
            None
        };
        let command = LifecycleCommand {
            scope: self.scope.clone(),
            operation,
            ticket: epoch(),
            impact,
        };
        self.pending = Some(command.clone());
        self.generation = epoch();
        Ok(Some(command))
    }

    fn check_reply(&self, command: &LifecycleCommand, current: &RecordScope) -> Result<(), String> {
        if self.pending.as_ref() != Some(command)
            || &command.scope != current
            || &self.scope != current
        {
            return Err(
                "Lifecycle reply no longer matches the pending record. Reconcile with the host."
                    .into(),
            );
        }
        Ok(())
    }

    /// A read-only preview is never permission to delete automatically.
    pub(crate) fn accept_preview(
        &mut self,
        command: &LifecycleCommand,
        current: &RecordScope,
        preview: DeletePreview,
    ) -> Result<(), String> {
        self.check_reply(command, current)?;
        preview.record.validate()?;
        if command.operation != LifecycleOperation::PreviewDelete
            || preview.revision != current.revision
            || self.record.as_ref() != Some(&preview.record)
        {
            return Err("Deletion preview does not match the current lifecycle record.".into());
        }
        self.pending = None;
        self.preview = Some(preview);
        self.generation = epoch();
        Ok(())
    }

    /// Accepted mutation updates the current guard. A mismatched ack is not
    /// assumed to be a rejection: the integrating worker must inspect and
    /// reconcile authoritative state, not automatically retry.
    pub(crate) fn accept_status(
        &mut self,
        command: &LifecycleCommand,
        current: &RecordScope,
        response: LifecycleRecordResponse,
    ) -> Result<(), String> {
        self.check_reply(command, current)?;
        let expected = match command.operation {
            LifecycleOperation::Archive => RecordStatus::Archived,
            LifecycleOperation::Restore => RecordStatus::Active,
            _ => return Err("Unexpected lifecycle acknowledgement.".into()),
        };
        response.record.validate()?;
        let previous = self.record.as_ref().ok_or("Selected record was removed.")?;
        if current.revision.checked_add(1) != Some(response.revision)
            || response.record.target != current.target
            || response.record.status != expected
            || response.record.name != previous.name
            || response.record.name_truncated != previous.name_truncated
        {
            return Err("Lifecycle acknowledgement does not match the submitted mutation. Reconcile with the host.".into());
        }
        self.scope.revision = response.revision;
        self.record = Some(response.record);
        self.pending = None;
        self.preview = None;
        self.generation = epoch();
        Ok(())
    }

    pub(crate) fn accept_deleted(
        &mut self,
        command: &LifecycleCommand,
        current: &RecordScope,
        response: DeleteResponse,
    ) -> Result<(), String> {
        self.check_reply(command, current)?;
        if command.operation != LifecycleOperation::DeletePermanent
            || !response.deleted
            || current.revision.checked_add(1) != Some(response.revision)
            || command.impact.as_ref() != Some(&response.impact)
        {
            return Err(
                "Deletion acknowledgement is inconsistent. Reconcile with the host.".into(),
            );
        }
        self.scope.revision = response.revision;
        self.record = None;
        self.pending = None;
        self.preview = None;
        self.generation = epoch();
        Ok(())
    }

    /// An authoritative rejection or pre-send failure clears the pending
    /// control. A failed delete must be previewed again; never retry it
    /// automatically. Uncertain outcome requires worker reconciliation.
    pub(crate) fn rejected(&mut self, command: &LifecycleCommand) -> Result<(), String> {
        if self.pending.as_ref() != Some(command) {
            return Err("Lifecycle rejection is stale.".into());
        }
        self.pending = None;
        self.preview = None;
        self.generation = epoch();
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct LifecycleListQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<LifecycleKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<RecordStatus>,
    pub offset: usize,
    pub limit: usize,
}
impl Default for LifecycleListQuery {
    fn default() -> Self {
        Self {
            kind: None,
            status: Some(RecordStatus::Archived),
            offset: 0,
            limit: 100,
        }
    }
}
impl LifecycleListQuery {
    pub(crate) fn params(&self) -> Value {
        json!(self)
    }
    fn validate(&self) -> Result<(), String> {
        if (1..=MAX_PAGE_SIZE).contains(&self.limit) {
            Ok(())
        } else {
            Err("Lifecycle directory page limit is out of range.".into())
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct LifecyclePageResponse {
    pub revision: u64,
    pub offset: usize,
    pub limit: usize,
    pub total: usize,
    pub next_offset: Option<usize>,
    pub records: Vec<LifecycleSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DirectoryIntent {
    Query(LifecycleListQuery),
    Open {
        target: RecordTarget,
        status: RecordStatus,
    },
}
#[derive(Clone, Debug)]
pub(crate) struct DirectoryEvent {
    generation: u64,
    intent: DirectoryIntent,
}

#[derive(Clone)]
pub(crate) struct LifecycleDirectory {
    campaign_id: String,
    query: LifecycleListQuery,
    page: LifecyclePageResponse,
    generation: u64,
}
impl LifecycleDirectory {
    pub(crate) fn new(
        campaign_id: impl Into<String>,
        revision: u64,
        query: LifecycleListQuery,
        page: LifecyclePageResponse,
    ) -> Result<Self, String> {
        let campaign_id = campaign_id.into();
        query.validate()?;
        if serde_json::to_vec(&page)
            .map_err(|error| error.to_string())?
            .len()
            > MAX_PAGE_BYTES
        {
            return Err("Lifecycle directory response exceeds its byte budget.".into());
        }
        if campaign_id.is_empty()
            || page.revision != revision
            || page.offset != query.offset
            || page.limit != query.limit
            || page.records.len() > query.limit
        {
            return Err("Lifecycle directory response is stale or malformed.".into());
        }
        let next = query.offset.saturating_add(page.records.len());
        // Offset may legitimately exceed the total after an advanced query.
        // When a continuation is needed, however, it must make progress.
        if (!page.records.is_empty() && next > page.total)
            || page.next_offset != (next < page.total).then_some(next)
            || page
                .next_offset
                .is_some_and(|offset| offset <= query.offset)
        {
            return Err("Invalid lifecycle page continuation.".into());
        }
        let mut ids = HashSet::new();
        for record in &page.records {
            record.validate()?;
            if !ids.insert(&record.target)
                || query.kind.is_some_and(|kind| kind != record.target.kind)
                || query.status.is_some_and(|status| status != record.status)
            {
                return Err("Lifecycle directory response does not match its filter.".into());
            }
        }
        Ok(Self {
            campaign_id,
            query,
            page,
            generation: epoch(),
        })
    }

    pub(crate) fn records(&self) -> &[LifecycleSummary] {
        &self.page.records
    }
    pub(crate) fn query(&self) -> &LifecycleListQuery {
        &self.query
    }
    pub(crate) fn revision(&self) -> u64 {
        self.page.revision
    }

    fn event(&self, intent: DirectoryIntent) -> DirectoryEvent {
        DirectoryEvent {
            generation: self.generation,
            intent,
        }
    }

    pub(crate) fn handle(
        &self,
        event: DirectoryEvent,
        campaign_id: &str,
        revision: u64,
        dirty_or_busy: bool,
    ) -> Result<DirectoryIntent, String> {
        if event.generation != self.generation
            || campaign_id != self.campaign_id
            || revision != self.page.revision
        {
            return Err("Lifecycle directory changed; restart from the first page.".into());
        }
        if dirty_or_busy {
            return Err("Apply or discard edits, and wait for host work before navigating.".into());
        }
        match &event.intent {
            DirectoryIntent::Query(query) => query.validate()?,
            DirectoryIntent::Open { target, status } => {
                if !self
                    .page
                    .records
                    .iter()
                    .any(|record| record.target == *target && record.status == *status)
                {
                    return Err("Selected lifecycle record is no longer on this page.".into());
                }
            }
        }
        Ok(event.intent)
    }
}

/// Summary as returned by GM-only record.references/backlinks. Availability
/// and archival are independent: archived remains an existing historical
/// identity; unavailable never becomes a guessed or recycled identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct HistoricalEndpoint {
    pub kind: LifecycleKind,
    pub id: String,
    pub name: Option<String>,
    pub name_truncated: bool,
    pub available: bool,
    pub archived: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HistoricalStatus {
    Active,
    Archived,
    Unavailable,
}
impl HistoricalStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Archived => "Archived · historical link retained",
            Self::Unavailable => "Unavailable · historical link retained",
        }
    }
}
impl HistoricalEndpoint {
    pub(crate) fn status(&self) -> Result<HistoricalStatus, String> {
        RecordTarget::new(self.kind, &self.id)?;
        match (
            &self.name,
            self.available,
            self.archived,
            self.name_truncated,
        ) {
            (Some(name), true, archived, _)
                if !name.is_empty() && name.len() <= MAX_DISPLAY_BYTES =>
            {
                Ok(if archived {
                    HistoricalStatus::Archived
                } else {
                    HistoricalStatus::Active
                })
            }
            (None, false, false, false) => Ok(HistoricalStatus::Unavailable),
            _ => Err("Historical link availability is inconsistent.".into()),
        }
    }
    pub(crate) fn target(&self) -> Result<Option<RecordTarget>, String> {
        match self.status()? {
            HistoricalStatus::Unavailable => Ok(None),
            _ => Ok(Some(RecordTarget::new(self.kind, &self.id)?)),
        }
    }
    fn display_name(&self) -> String {
        match &self.name {
            Some(name) if self.name_truncated => format!("{name}…"),
            Some(name) => name.clone(),
            None => format!("Missing {}", self.kind.label()),
        }
    }
}

fn tint(value: &str) -> rune::Color {
    hex(value).expect("static lifecycle tint")
}
fn muted(message: impl Into<String>) -> El {
    text(message)
        .font(TextStyle::new(13., 400.))
        .color(tint("#a3b2b9"))
        .wrap()
}
fn title(message: impl Into<String>) -> El {
    text(message)
        .font(TextStyle::new(16., 600.))
        .color(tint("#eee7da"))
        .wrap()
}
fn button<S: 'static>(
    kit: &Kit,
    key: String,
    label: &str,
    primary: bool,
    enabled: bool,
    action: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(label)
        .variant(if primary {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .disabled(!enabled)
        .on_press(action)
        .build(kit)
        .key(key)
}

/// Embed next to the focused GM record; archived records may be inspected
/// but the parent editor must not mount editable fields.
pub(crate) fn lifecycle_view<S: 'static>(
    panel: &LifecyclePanel,
    kit: &Kit,
    prefix: &str,
    current: &RecordScope,
    dirty_or_busy: bool,
    dispatch: impl Fn(&mut S, LifecycleEvent) + 'static,
) -> El {
    let dispatch = Rc::new(dispatch);
    let enabled = current == panel.scope() && panel.pending().is_none() && !dirty_or_busy;
    let control = |suffix: &str, label: &str, primary: bool, enabled: bool, gesture: Gesture| {
        let dispatch = dispatch.clone();
        let event = panel.event(gesture);
        button(
            kit,
            format!("{prefix}-{suffix}"),
            label,
            primary,
            enabled,
            move |state| dispatch(state, event.clone()),
        )
    };
    let mut view = col()
        .key(format!("{prefix}-lifecycle"))
        .w_full()
        .gap(8.)
        .padding(10.)
        .fill(tint("#202c33"));
    let Some(record) = panel.record() else {
        return view.child(title("Record permanently removed")).child(muted(
            "Historical references may remain unavailable. Undo may restore the record.",
        ));
    };
    view = view
        .child(title(format!(
            "{} · {}",
            record.target.kind.label(),
            record.status.label()
        )))
        .child(muted(record.display_name()));
    if record.status == RecordStatus::Archived {
        view = view.child(muted(
            "Archived — read-only. Restore before editing or staging. Historical links remain.",
        ));
    } else {
        view = view.child(muted("Archive preserves this record, notes, placements and historical links. This is the default removal action."));
    }
    if let Some(preview) = panel.preview() {
        let impact = &preview.impact;
        return view.child(
            col().key(format!("{prefix}-confirmation")).w_full().gap(6.).padding(10.)
                .fill(tint("#392c2c"))
                .child(title("Confirm permanent deletion"))
                .child(text(format!("Remove {} · {} from the working campaign?", record.target.kind.label(), record.display_name())).wrap())
                .child(muted("This is a destructive edit, not a privacy purge. Undo may restore it; history and existing backups may retain the record. Historical links remain."))
                .child(muted(format!("Child locations detached: {}", impact.detached_children)))
                .child(muted(format!("Map attachments removed: {}", impact.map_attachments_removed)))
                .child(muted(format!("Map pins removed: {}", impact.map_pins_removed)))
                .child(muted(format!("Map tokens removed: {}", impact.map_tokens_removed)))
                .child(muted(format!("Incoming map shortcuts cleared: {}", impact.incoming_map_shortcuts_cleared)))
                .child(muted(format!("Pin visibility resets: {} · Token visibility resets: {}", impact.pin_visibility_targets_reset, impact.token_visibility_targets_reset)))
                .child(muted(format!("Party knowledge membership removed: {}", if impact.knowledge_membership_removed {"Yes"} else {"No"})))
                .child(row().gap(6.)
                    .child(control("cancel-delete", "Cancel", true, current == panel.scope() && panel.pending().is_none(), Gesture::CancelDelete))
                    .child(control("confirm-delete", "Permanently delete", false, enabled, Gesture::ConfirmDelete)))
        );
    }
    if let Some(pending) = panel.pending() {
        return view.child(muted(format!("Waiting for {}…", pending.method())));
    }
    view.child(
        row()
            .gap(6.)
            .child(if record.status == RecordStatus::Active {
                control("archive", "Archive", true, enabled, Gesture::Archive)
            } else {
                control("restore", "Restore", true, enabled, Gesture::Restore)
            })
            .child(control(
                "review-delete",
                "Review permanent deletion…",
                false,
                enabled,
                Gesture::ReviewDelete,
            )),
    )
}

pub(crate) fn lifecycle_directory_view<S: 'static>(
    directory: &LifecycleDirectory,
    kit: &Kit,
    prefix: &str,
    campaign_id: &str,
    revision: u64,
    dirty_or_busy: bool,
    dispatch: impl Fn(&mut S, DirectoryEvent) + 'static,
) -> El {
    let dispatch = Rc::new(dispatch);
    let enabled =
        directory.campaign_id == campaign_id && directory.revision() == revision && !dirty_or_busy;
    let control =
        |key: &str, label: &str, primary: bool, enabled: bool, intent: DirectoryIntent| {
            let dispatch = dispatch.clone();
            let event = directory.event(intent);
            button(
                kit,
                format!("{prefix}-{key}"),
                label,
                primary,
                enabled,
                move |state| dispatch(state, event.clone()),
            )
        };
    let query = directory.query();
    let mut statuses = row().key(format!("{prefix}-statuses")).gap(5.).scroll_x();
    for (key, label, status) in [
        ("filter-active", "Active", Some(RecordStatus::Active)),
        ("filter-archived", "Archived", Some(RecordStatus::Archived)),
        ("filter-all", "All", None),
    ] {
        statuses = statuses.child(control(
            key,
            label,
            query.status == status,
            enabled && query.status != status,
            DirectoryIntent::Query(LifecycleListQuery {
                status,
                offset: 0,
                ..query.clone()
            }),
        ));
    }
    let mut kinds = row()
        .key(format!("{prefix}-kinds"))
        .gap(5.)
        .scroll_x()
        .child(control(
            "kind-all",
            "All kinds",
            query.kind.is_none(),
            enabled && query.kind.is_some(),
            DirectoryIntent::Query(LifecycleListQuery {
                kind: None,
                offset: 0,
                ..query.clone()
            }),
        ));
    for (index, kind) in LifecycleKind::ALL.into_iter().enumerate() {
        kinds = kinds.child(control(
            &format!("kind-{index}"),
            kind.label(),
            query.kind == Some(kind),
            enabled && query.kind != Some(kind),
            DirectoryIntent::Query(LifecycleListQuery {
                kind: Some(kind),
                offset: 0,
                ..query.clone()
            }),
        ));
    }
    let mut view = col()
        .key(format!("{prefix}-directory"))
        .w_full()
        .gap(8.)
        .padding(10.)
        .child(title("Record lifecycle directory"))
        .child(muted("Archived records remain read-only until restored."))
        .child(statuses)
        .child(kinds)
        .child(muted(format!(
            "{} record(s) · offset {}",
            directory.page.total, directory.page.offset
        )));
    if !enabled {
        view = view.child(
            muted("Directory actions are unavailable while stale, editing, or busy.")
                .key(format!("{prefix}-disabled")),
        );
    }
    if directory.records().is_empty() {
        view = view.child(muted("No matching records.").key(format!("{prefix}-empty")));
    }
    for (index, record) in directory.records().iter().enumerate() {
        view = view.child(
            row()
                .key(format!("{prefix}-entry-{}-{index}", directory.generation))
                .w_full()
                .center_y()
                .gap(8.)
                .padding(8.)
                .fill(tint("#202c33"))
                .child(
                    col()
                        .grow(1.)
                        .min_w(0.)
                        .gap(3.)
                        .child(title(record.display_name()))
                        .child(muted(format!(
                            "{} · {}",
                            record.target.kind.label(),
                            record.status.label()
                        ))),
                )
                .child(control(
                    &format!("record-{index}"),
                    "Open",
                    false,
                    enabled,
                    DirectoryIntent::Open {
                        target: record.target.clone(),
                        status: record.status,
                    },
                )),
        );
    }
    let mut paging = row().key(format!("{prefix}-paging")).gap(6.);
    if query.offset > 0 {
        paging = paging.child(control(
            "first",
            "First page",
            false,
            enabled,
            DirectoryIntent::Query(LifecycleListQuery {
                offset: 0,
                ..query.clone()
            }),
        ));
    }
    if let Some(offset) = directory.page.next_offset {
        paging = paging.child(control(
            "next",
            "Next page",
            true,
            enabled,
            DirectoryIntent::Query(LifecycleListQuery {
                offset,
                ..query.clone()
            }),
        ));
    }
    view.child(paging)
}

/// GM-only historical endpoint status. Names/labels never enter Presenter.
pub(crate) fn historical_endpoint_view(endpoint: &HistoricalEndpoint, prefix: &str) -> El {
    let status = endpoint.status();
    col()
        .key(prefix)
        .gap(4.)
        .child(title(endpoint.display_name()))
        .child(muted(match status {
            Ok(status) => status.label(),
            Err(_) => "Inconsistent historical link — refresh",
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    fn target(kind: LifecycleKind, id: &str) -> RecordTarget {
        RecordTarget::new(kind, id).unwrap()
    }
    fn summary(kind: LifecycleKind, id: &str, status: RecordStatus) -> LifecycleSummary {
        LifecycleSummary {
            target: target(kind, id),
            name: "Synthetic lantern hall".into(),
            name_truncated: false,
            status,
        }
    }
    fn scope() -> RecordScope {
        RecordScope::new(
            "synthetic-campaign",
            17,
            target(LifecycleKind::Location, " exact id "),
        )
        .unwrap()
    }
    fn response(scope: &RecordScope, status: RecordStatus) -> LifecycleRecordResponse {
        LifecycleRecordResponse {
            revision: scope.revision,
            record: summary(scope.target.kind, &scope.target.id, status),
        }
    }
    fn panel() -> LifecyclePanel {
        let scope = scope();
        LifecyclePanel::new(scope.clone(), response(&scope, RecordStatus::Active)).unwrap()
    }
    fn impact() -> DeleteImpact {
        serde_json::from_value(json!({
            "detachedChildren":2,"mapAttachmentsRemoved":1,"mapPinsRemoved":3,"mapTokensRemoved":0,
            "incomingMapShortcutsCleared":0,"pinVisibilityTargetsReset":3,"tokenVisibilityTargetsReset":0,
            "knowledgeMembershipRemoved":false
        })).unwrap()
    }
    fn preview(panel: &LifecyclePanel) -> DeletePreview {
        DeletePreview {
            revision: panel.scope().revision,
            record: panel.record().unwrap().clone(),
            impact: impact(),
            confirmation_message: "Synthetic preview; retained history and backups".into(),
        }
    }
    fn begin(panel: &mut LifecyclePanel, gesture: Gesture) -> LifecycleCommand {
        let current = panel.scope().clone();
        panel
            .begin(panel.event(gesture), &current, false)
            .unwrap()
            .unwrap()
    }
    #[test]
    fn archive_and_restore_acknowledgement_guard_readonly_and_exact_identity() {
        let mut p = panel();
        let current = p.scope().clone();
        assert!(p.may_edit(&current));
        let old_event = p.event(Gesture::Archive);
        assert!(p.begin(old_event.clone(), &current, true).is_err());
        let command = p
            .begin(old_event.clone(), &current, false)
            .unwrap()
            .unwrap();
        assert_eq!(command.method(), "record.archive");
        assert_eq!(
            command.params(),
            json!({"target":{"kind":"location","id":" exact id "},"expectedRevision":17})
        );
        assert!(!p.may_edit(&current));
        let mut wrong = response(&current, RecordStatus::Archived);
        wrong.revision += 1;
        wrong.record.target.kind = LifecycleKind::Npc;
        assert!(p.accept_status(&command, &current, wrong).is_err());
        assert!(
            p.pending().is_some(),
            "mismatched ack requires reconciliation"
        );
        let mut archived = response(&current, RecordStatus::Archived);
        archived.revision += 1;
        p.accept_status(&command, &current, archived).unwrap();
        let current = p.scope().clone();
        assert_eq!(current.revision, 18);
        assert!(!p.may_edit(&current));
        assert!(p.begin(old_event, &current, false).is_err());
        let restore = begin(&mut p, Gesture::Restore);
        let mut active = response(&current, RecordStatus::Active);
        active.revision += 1;
        p.accept_status(&restore, &current, active).unwrap();
        assert!(p.may_edit(p.scope()));
        let mut different_campaign = p.scope().clone();
        different_campaign.campaign_id = "another-campaign".into();
        assert!(!p.may_edit(&different_campaign));
        assert!(
            p.begin(p.event(Gesture::Archive), &different_campaign, false)
                .is_err()
        );
    }

    #[test]
    fn deletion_requires_current_preview_explicit_second_gesture_and_matching_ack() {
        let mut p = panel();
        let current = p.scope().clone();
        assert!(
            p.begin(p.event(Gesture::ConfirmDelete), &current, false)
                .is_err()
        );
        let review = begin(&mut p, Gesture::ReviewDelete);
        assert_eq!(review.method(), "record.deletePreview");
        assert_eq!(
            review.params(),
            json!({"target":{"kind":"location","id":" exact id "}})
        );
        let mut stale = preview(&p);
        stale.revision -= 1;
        assert!(p.accept_preview(&review, &current, stale).is_err());
        p.rejected(&review).unwrap();
        let review = begin(&mut p, Gesture::ReviewDelete);
        p.accept_preview(&review, &current, preview(&p)).unwrap();
        let stale_confirm = p.event(Gesture::ConfirmDelete);
        assert!(p.begin(stale_confirm.clone(), &current, true).is_err());
        assert!(
            p.begin(p.event(Gesture::CancelDelete), &current, false)
                .unwrap()
                .is_none()
        );
        let review = begin(&mut p, Gesture::ReviewDelete);
        p.accept_preview(&review, &current, preview(&p)).unwrap();
        assert!(p.begin(stale_confirm, &current, false).is_err());
        let deletion = begin(&mut p, Gesture::ConfirmDelete);
        assert_eq!(deletion.method(), "record.deletePermanent");
        assert_eq!(
            deletion.params(),
            json!({"target":{"kind":"location","id":" exact id "},"expectedRevision":17,
            "confirmation":{"target":{"kind":"location","id":" exact id "},"confirmed":true}})
        );
        assert!(p.preview().is_none());
        assert!(!p.may_edit(&current));
        let mut rejected_impact = impact();
        rejected_impact.map_pins_removed += 1;
        assert!(
            p.accept_deleted(
                &deletion,
                &current,
                DeleteResponse {
                    revision: 18,
                    deleted: true,
                    impact: rejected_impact
                }
            )
            .is_err()
        );
        p.accept_deleted(
            &deletion,
            &current,
            DeleteResponse {
                revision: 18,
                deleted: true,
                impact: impact(),
            },
        )
        .unwrap();
        assert!(p.record().is_none());
        assert!(!p.may_edit(p.scope()));
        assert_eq!(p.scope().revision, 18);
    }

    fn directory() -> LifecycleDirectory {
        let query = LifecycleListQuery {
            kind: None,
            status: Some(RecordStatus::Archived),
            offset: 0,
            limit: 3,
        };
        LifecycleDirectory::new(
            "synthetic-campaign",
            17,
            query,
            LifecyclePageResponse {
                revision: 17,
                offset: 0,
                limit: 3,
                total: 5,
                next_offset: Some(2),
                records: vec![
                    summary(LifecycleKind::Npc, "shared", RecordStatus::Archived),
                    summary(LifecycleKind::Location, "shared", RecordStatus::Archived),
                ],
            },
        )
        .unwrap()
    }
    #[test]
    fn directory_pages_preserve_kind_qualified_ids_and_reject_stale_or_malformed() {
        let d = directory();
        assert_eq!(d.records().len(), 2);
        let a = d.event(DirectoryIntent::Open {
            target: target(LifecycleKind::Location, "shared"),
            status: RecordStatus::Archived,
        });
        assert_eq!(
            d.handle(a.clone(), "synthetic-campaign", 17, false)
                .unwrap(),
            DirectoryIntent::Open {
                target: target(LifecycleKind::Location, "shared"),
                status: RecordStatus::Archived
            }
        );
        assert!(
            d.handle(a.clone(), "synthetic-campaign", 18, false)
                .is_err()
        );
        assert!(
            d.handle(a.clone(), "different-campaign", 17, false)
                .is_err()
        );
        assert!(d.handle(a, "synthetic-campaign", 17, true).is_err());
        let mut malformed = d.page.clone();
        malformed.next_offset = Some(0);
        assert!(
            LifecycleDirectory::new("synthetic-campaign", 17, d.query.clone(), malformed).is_err()
        );
        let mut malformed = d.page.clone();
        malformed.records[1] = malformed.records[0].clone();
        assert!(
            LifecycleDirectory::new("synthetic-campaign", 17, d.query.clone(), malformed).is_err()
        );
        let mut malformed = d.page.clone();
        malformed.records[0].status = RecordStatus::Active;
        assert!(
            LifecycleDirectory::new("synthetic-campaign", 17, d.query.clone(), malformed).is_err()
        );
        assert_eq!(
            LifecycleListQuery::default().params(),
            json!({"status":"archived","offset":0,"limit":100})
        );
    }
    #[test]
    fn historical_endpoint_distinguishes_archive_from_missing() {
        let archived:HistoricalEndpoint=serde_json::from_value(json!({
            "kind":"npc","id":"shared","name":"Guide","nameTruncated":false,"available":true,"archived":true
        })).unwrap();
        assert_eq!(archived.status().unwrap(), HistoricalStatus::Archived);
        assert_eq!(
            archived.target().unwrap(),
            Some(target(LifecycleKind::Npc, "shared"))
        );
        let missing:HistoricalEndpoint=serde_json::from_value(json!({
            "kind":"npc","id":"shared","name":null,"nameTruncated":false,"available":false,"archived":false
        })).unwrap();
        assert_eq!(missing.status().unwrap(), HistoricalStatus::Unavailable);
        assert!(missing.target().unwrap().is_none());
        let mut invalid = missing;
        invalid.archived = true;
        assert!(invalid.status().is_err());
    }

    struct Fixture {
        panel: LifecyclePanel,
        current: RecordScope,
        busy: bool,
        commands: Vec<LifecycleCommand>,
        errors: Vec<String>,
    }
    fn fixture() -> Fixture {
        Fixture {
            panel: panel(),
            current: scope(),
            busy: false,
            commands: vec![],
            errors: vec![],
        }
    }
    fn view(s: &Fixture, _: &mut Cx<Fixture>) -> El {
        col()
            .w_full()
            .h_full()
            .padding(12.)
            .fill(tint("#152027"))
            .child(lifecycle_view(
                &s.panel,
                &Kit::neutral(true),
                "record",
                &s.current,
                s.busy,
                |s: &mut Fixture, event| match s.panel.begin(event, &s.current, s.busy) {
                    Ok(Some(command)) => s.commands.push(command),
                    Ok(None) => {}
                    Err(error) => s.errors.push(error),
                },
            ))
    }
    fn settle<S: 'static>(runtime: &mut Runtime<S>) {
        for _ in 0..300 {
            if !runtime.frame(1. / 60.) && !runtime.has_pending_input() {
                return;
            }
        }
        panic!("Rune lifecycle fixture did not settle");
    }
    fn tap<S: 'static>(runtime: &mut Runtime<S>, key: &str) {
        let (x, y) = runtime.find(key).expect("mounted lifecycle action");
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        settle(runtime);
    }
    #[test]
    fn actual_rune_archive_restore_then_explicit_preview_cancel_confirm() {
        let mut runtime = Runtime::new(fixture(), view, (880., 880.), Env::new(true, 1.));
        settle(&mut runtime);
        assert!(runtime.find("record-confirm-delete").is_none());
        tap(&mut runtime, "record-archive");
        assert_eq!(runtime.state.commands.len(), 1);
        let command = runtime.state.commands[0].clone();
        assert_eq!(command.method(), "record.archive");
        let current = runtime.state.current.clone();
        let mut archived = response(&current, RecordStatus::Archived);
        archived.revision += 1;
        runtime
            .state
            .panel
            .accept_status(&command, &current, archived)
            .unwrap();
        runtime.state.current = runtime.state.panel.scope().clone();
        runtime.invalidate();
        settle(&mut runtime);
        assert!(!runtime.state.panel.may_edit(&runtime.state.current));
        assert!(runtime.find("record-archive").is_none());
        tap(&mut runtime, "record-restore");
        let command = runtime.state.commands.last().unwrap().clone();
        let current = runtime.state.current.clone();
        let mut active = response(&current, RecordStatus::Active);
        active.revision += 1;
        runtime
            .state
            .panel
            .accept_status(&command, &current, active)
            .unwrap();
        runtime.state.current = runtime.state.panel.scope().clone();
        runtime.invalidate();
        settle(&mut runtime);
        assert!(runtime.state.panel.may_edit(&runtime.state.current));
        tap(&mut runtime, "record-review-delete");
        assert_eq!(
            runtime.state.commands.last().unwrap().method(),
            "record.deletePreview"
        );
        assert!(
            runtime.find("record-confirm-delete").is_none(),
            "no preview yet"
        );
        let command = runtime.state.commands.last().unwrap().clone();
        let current = runtime.state.current.clone();
        let preview_reply = preview(&runtime.state.panel);
        runtime
            .state
            .panel
            .accept_preview(&command, &current, preview_reply)
            .unwrap();
        runtime.invalidate();
        settle(&mut runtime);
        let count = runtime.state.commands.len();
        assert!(runtime.find("record-confirm-delete").is_some());
        tap(&mut runtime, "record-cancel-delete");
        assert_eq!(runtime.state.commands.len(), count);
        assert!(runtime.find("record-confirm-delete").is_none());
        tap(&mut runtime, "record-review-delete");
        let command = runtime.state.commands.last().unwrap().clone();
        let preview_reply = preview(&runtime.state.panel);
        runtime
            .state
            .panel
            .accept_preview(&command, &current, preview_reply)
            .unwrap();
        runtime.invalidate();
        settle(&mut runtime);
        assert!(
            runtime
                .state
                .commands
                .iter()
                .all(|command| command.operation != LifecycleOperation::DeletePermanent)
        );
        tap(&mut runtime, "record-confirm-delete");
        let delete = runtime.state.commands.last().unwrap();
        assert_eq!(delete.method(), "record.deletePermanent");
        assert_eq!(
            delete.params(),
            json!({"target":{"kind":"location","id":" exact id "},"expectedRevision":19,
            "confirmation":{"target":{"kind":"location","id":" exact id "},"confirmed":true}})
        );
        assert!(runtime.state.errors.is_empty());
    }

    struct DirectoryFixture {
        directory: LifecycleDirectory,
        intents: Vec<DirectoryIntent>,
    }
    fn directory_view(s: &DirectoryFixture, _: &mut Cx<DirectoryFixture>) -> El {
        col()
            .w_full()
            .h_full()
            .padding(10.)
            .child(lifecycle_directory_view(
                &s.directory,
                &Kit::neutral(true),
                "archive-dir",
                "synthetic-campaign",
                17,
                false,
                |s: &mut DirectoryFixture, event| {
                    s.intents.push(
                        s.directory
                            .handle(event, "synthetic-campaign", 17, false)
                            .unwrap(),
                    )
                },
            ))
            .child(historical_endpoint_view(
                &HistoricalEndpoint {
                    kind: LifecycleKind::Npc,
                    id: "missing".into(),
                    name: None,
                    name_truncated: false,
                    available: false,
                    archived: false,
                },
                "historical-missing",
            ))
    }
    #[test]
    fn actual_rune_directory_selects_exact_archived_kind_and_follows_host_offset() {
        let mut runtime = Runtime::new(
            DirectoryFixture {
                directory: directory(),
                intents: vec![],
            },
            directory_view,
            (1380., 880.),
            Env::new(true, 1.),
        );
        settle(&mut runtime);
        tap(&mut runtime, "archive-dir-record-1");
        assert_eq!(
            runtime.state.intents[0],
            DirectoryIntent::Open {
                target: target(LifecycleKind::Location, "shared"),
                status: RecordStatus::Archived
            }
        );
        tap(&mut runtime, "archive-dir-next");
        assert_eq!(
            runtime.state.intents[1],
            DirectoryIntent::Query(LifecycleListQuery {
                offset: 2,
                ..runtime.state.directory.query().clone()
            })
        );
        tap(&mut runtime, "archive-dir-filter-all");
        assert_eq!(
            runtime.state.intents[2],
            DirectoryIntent::Query(LifecycleListQuery {
                status: None,
                offset: 0,
                ..runtime.state.directory.query().clone()
            })
        );
        assert!(runtime.find("historical-missing").is_some());
    }
}

/// Bounded, text-only GM inspection of an archived or not-yet-editable record.
/// Artwork and opaque image URLs remain in storage; this view never decodes or
/// publishes them. The original authoring DTO is not mutated.
#[derive(Clone)]
pub(crate) struct ReadOnlyRecord {
    pub scope: RecordScope,
    pub detail: String,
    pub references: ConnectionPage,
    pub backlinks: ConnectionPage,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ConnectionPage {
    revision: u64,
    record: HistoricalEndpoint,
    offset: usize,
    limit: usize,
    total: usize,
    next_offset: Option<usize>,
    edges: Vec<ConnectionEdge>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ConnectionEdge {
    source: HistoricalEndpoint,
    target: HistoricalEndpoint,
    relation: String,
    label: Option<String>,
    label_truncated: bool,
    context: Option<Value>,
}

impl ConnectionPage {
    pub(crate) fn validate(&self, scope: &RecordScope, incoming: bool) -> Result<(), String> {
        self.validate_at(scope, incoming, 0, false)
    }
    pub(crate) fn validate_note_backlinks(
        &self,
        scope: &RecordScope,
        offset: usize,
    ) -> Result<(), String> {
        self.validate_at(scope, true, offset, true)
    }
    fn validate_at(
        &self,
        scope: &RecordScope,
        incoming: bool,
        offset: usize,
        only_mentions: bool,
    ) -> Result<(), String> {
        if self.revision != scope.revision
            || self.record.target()?.as_ref() != Some(&scope.target)
            || self.offset != offset
            || self.limit != 20
            || self.edges.len() > self.limit
            || self.offset.saturating_add(self.edges.len()) > self.total
            || self.next_offset
                != (offset.saturating_add(self.edges.len()) < self.total)
                    .then_some(offset.saturating_add(self.edges.len()))
            || self.next_offset == Some(0)
        {
            return Err("Stale or invalid historical relationship page.".into());
        }
        let mut seen = std::collections::HashSet::new();
        for edge in &self.edges {
            if only_mentions {
                let context = edge
                    .context
                    .as_ref()
                    .ok_or("Missing exact mention document context.")?;
                let field = context["field"].as_str().ok_or("Missing note field.")?;
                let beat = context.get("beatId").ok_or("Missing exact beat context.")?;
                let valid = match edge.source.kind {
                    LifecycleKind::Npc => field == "notes" && beat.is_null(),
                    LifecycleKind::Thread => {
                        matches!(field, "currentSituation" | "gmPossibilities") && beat.is_null()
                    }
                    LifecycleKind::Session => {
                        if field == "beatNotes" {
                            beat.as_str().is_some_and(|s| !s.is_empty())
                        } else {
                            matches!(field, "whereLeftOff" | "prep" | "happened" | "summary")
                                && beat.is_null()
                        }
                    }
                    _ => false,
                };
                if context.as_object().is_none_or(|o| o.len() != 3)
                    || context["kind"].as_str() != Some("noteMention")
                    || !valid
                    || !seen.insert((
                        edge.source.kind,
                        edge.source.id.as_str(),
                        field,
                        beat.as_str(),
                    ))
                {
                    return Err("Malformed or duplicate private note backlink context.".into());
                }
            }
            edge.source.status()?;
            edge.target.status()?;
            if (if incoming { &edge.target } else { &edge.source })
                .target()?
                .as_ref()
                != Some(&scope.target)
                || (only_mentions && edge.relation != "noteMention")
                || edge.relation.is_empty()
                || edge.relation.len() > 64
                || edge
                    .label
                    .as_ref()
                    .is_some_and(|label| label.len() > MAX_DISPLAY_BYTES)
                || (edge.label.is_none() && edge.label_truncated)
                || edge
                    .context
                    .as_ref()
                    .is_some_and(|context| !context.is_object())
            {
                return Err("Malformed historical relationship.".into());
            }
        }
        Ok(())
    }
    pub(crate) fn note_backlink_rows(
        &self,
    ) -> impl Iterator<Item = (&HistoricalEndpoint, &str, Option<&str>)> {
        self.edges.iter().filter_map(|edge| {
            let context = edge.context.as_ref()?;
            if edge.relation != "noteMention" || context["kind"].as_str() != Some("noteMention") {
                return None;
            }
            Some((
                &edge.source,
                context["field"].as_str()?,
                context["beatId"].as_str(),
            ))
        })
    }
    pub(crate) fn total(&self) -> usize {
        self.total
    }
    pub(crate) fn next_offset(&self) -> Option<usize> {
        self.next_offset
    }
}

impl ReadOnlyRecord {
    pub(crate) fn summarize(record: &Value) -> String {
        const MAX: usize = 16 * 1024;
        // Include authored textual/scalar fields and note structure, omit
        // image source URLs and internal IDs from the read-only text panel.
        fn append<'a>(
            value: &'a Value,
            path: &mut Vec<&'a str>,
            depth: usize,
            output: &mut String,
            truncated: &mut bool,
        ) {
            if output.len() >= MAX || depth > 48 {
                *truncated = true;
                return;
            }
            fn push(output: &mut String, text: &str, truncated: &mut bool) {
                let mut end = text.len().min(MAX.saturating_sub(output.len()));
                while !text.is_char_boundary(end) {
                    end -= 1;
                }
                *truncated |= end != text.len();
                output.push_str(&text[..end]);
            }
            fn line(output: &mut String, path: &[&str], value: &str, truncated: &mut bool) {
                for (index, key) in path.iter().enumerate() {
                    if index > 0 {
                        push(output, " / ", truncated);
                    }
                    push(output, key, truncated);
                }
                if !path.is_empty() {
                    push(output, ": ", truncated);
                }
                push(output, value, truncated);
                push(output, "\n", truncated);
            }
            match value {
                Value::String(s) => {
                    if !s.trim().is_empty() && !s.starts_with("data:") && !s.starts_with("assets/")
                    {
                        line(output, path, s, truncated);
                    }
                }
                Value::Bool(_) | Value::Number(_) => {
                    line(output, path, &value.to_string(), truncated)
                }
                Value::Array(values) => {
                    for value in values {
                        if output.len() >= MAX {
                            *truncated = true;
                            break;
                        }
                        append(value, path, depth + 1, output, truncated);
                    }
                }
                Value::Object(fields) => {
                    if fields.get("type").and_then(Value::as_str) == Some("img") {
                        return;
                    }
                    for (key, value) in fields {
                        if output.len() >= MAX {
                            *truncated = true;
                            break;
                        }
                        if matches!(
                            key.as_str(),
                            "type"
                                | "id"
                                | "url"
                                | "image"
                                | "portrait"
                                | "banner"
                                | "tokenImage"
                                | "visibility"
                                | "dataUrl"
                        ) || key.ends_with("Id")
                            || value.is_null()
                        {
                            continue;
                        }
                        let label = key != "children" && key != "text";
                        if label {
                            path.push(key);
                        }
                        append(value, path, depth + 1, output, truncated);
                        if label {
                            path.pop();
                        }
                    }
                }
                Value::Null => {}
            }
        }
        let mut text = String::new();
        let mut truncated = false;
        append(record, &mut Vec::new(), 0, &mut text, &mut truncated);
        if truncated {
            text.push_str("\n… (read-only summary truncated)");
        }
        text
    }
}

pub(crate) fn read_only_record_view(record: &ReadOnlyRecord) -> El {
    let mut view = col()
        .w_full()
        .min_w(0.)
        .gap(8.)
        .padding(10.)
        .child(title("GM record details · read only"))
        .child(text(&record.detail).wrap().selectable(true));
    for (incoming, page) in [(false, &record.references), (true, &record.backlinks)] {
        view = view.child(title(format!(
            "{} ({})",
            if incoming {
                "Historical backlinks"
            } else {
                "Historical references"
            },
            page.total
        )));
        for (index, edge) in page.edges.iter().enumerate() {
            let endpoint = if incoming { &edge.source } else { &edge.target };
            view = view.child(
                col()
                    .gap(4.)
                    .child(muted(format!(
                        "{}{}",
                        edge.relation,
                        edge.label
                            .as_ref()
                            .map(|label| format!(
                                " · {label}{}",
                                if edge.label_truncated { "…" } else { "" }
                            ))
                            .unwrap_or_default()
                    )))
                    .child(historical_endpoint_view(
                        endpoint,
                        &format!("history-{incoming}-{index}"),
                    )),
            );
        }
        if page.next_offset.is_some() {
            view=view.child(muted("Showing first bounded page; further relationship browsing is available in the host."));
        }
    }
    view
}

#[cfg(test)]
#[test]
fn read_only_summary_omits_image_payloads_and_bounds_unicode() {
    let record = json!({"name":"Synthetic","notes":[{"type":"p","children":[{"text":"Private note"}]},
        {"type":"img","url":"data:image/png;base64,NOT_IN_SUMMARY"}],"image":{"type":"img","url":"assets/private"},"empty":[]});
    let summary = ReadOnlyRecord::summarize(&record);
    assert!(summary.contains("name: Synthetic") && summary.contains("notes: Private note"));
    assert!(
        !summary.contains("NOT_IN_SUMMARY")
            && !summary.contains("assets/private")
            && !summary.contains("empty")
    );
    let long = ReadOnlyRecord::summarize(&json!({"notes":"λ".repeat(20_000)}));
    assert!(long.ends_with("… (read-only summary truncated)") && long.len() <= 16 * 1024 + 40);
}
