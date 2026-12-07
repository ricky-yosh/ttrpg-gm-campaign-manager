//! GM-only immutable recovery workflow. The adapter must execute requests on
//! the host worker, preserve accepted mutation acknowledgements before any
//! refresh, and never auto-apply editor drafts, save, merge, or delete files.
use rune::{
    El, FileDialogOptions, InputBudget, TextEdit, TextStyle, Tx, col, color::hex, row, text,
    text_input, tok::type_,
};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const SUFFIX: &str = ".campaign-recovery.json";
const MAX_BYTES: u64 = 112 * 1024 * 1024;
const MAX_PATH_CHARS: usize = 16384;
static NEXT: AtomicU64 = AtomicU64::new(1);
fn epoch() -> u64 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RecoverySource {
    pub package_path: String,
    pub saved_authoring_sha256: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RecoverySummary {
    pub path: PathBuf,
    pub campaign_id: String,
    pub campaign_name: String,
    pub campaign_name_truncated: bool,
    pub captured_at: String,
    pub captured_revision: u64,
    #[serde(deserialize_with = "Option::<RecoverySource>::deserialize")]
    pub source: Option<RecoverySource>,
    pub integrity_sha256: String,
    pub bytes: u64,
    #[serde(default)]
    pub draft_field_count: usize,
    #[serde(default)]
    pub draft_fields_sha256: Option<String>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AutoRecoveryList {
    pub snapshots: Vec<RecoverySummary>,
    pub warnings: Vec<String>,
}
fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn literal(path: &Path) -> Result<(), String> {
    let text = path.to_str().ok_or("Choose a UTF-8 recovery path.")?;
    if text.chars().count() > MAX_PATH_CHARS
        || text.chars().any(char::is_control)
        || !path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.ends_with(SUFFIX) && s.len() > SUFFIX.len())
    {
        return Err(format!("Choose an exact filename ending in {SUFFIX}."));
    }
    Ok(())
}
impl RecoverySummary {
    pub(crate) fn validate(&self) -> Result<(), String> {
        literal(&self.path)?;
        if !self.path.is_absolute()
            || self.campaign_id.is_empty()
            || self.campaign_name.len() > 512
            || self.captured_at.is_empty()
            || self.captured_at.len() > 128
            || !digest(&self.integrity_sha256)
            || self.draft_field_count > 512
            || (self.draft_field_count == 0) != self.draft_fields_sha256.is_none()
            || self
                .draft_fields_sha256
                .as_ref()
                .is_some_and(|s| !digest(s))
            || self.bytes == 0
            || self.bytes > MAX_BYTES
            || self.source.as_ref().is_some_and(|s| {
                !Path::new(&s.package_path).is_absolute() || !digest(&s.saved_authoring_sha256)
            })
        {
            return Err("Invalid verified recovery summary.".into());
        }
        Ok(())
    }
    pub(crate) fn validate_draft_fields(&self, fields: &[(String, String)]) -> Result<(), String> {
        use sha2::{Digest, Sha256};
        if fields.len() != self.draft_field_count
            || fields.len() > 512
            || fields.iter().any(|(label, value)| {
                label.is_empty() || label.len() > 512 || value.len() > 4 * 1024 * 1024
            })
        {
            return Err("Recovery private draft field count or label differs.".into());
        }
        if fields.is_empty() {
            return if self.draft_fields_sha256.is_none() {
                Ok(())
            } else {
                Err("Unexpected private draft digest.".into())
            };
        }
        let encoded = serde_json::to_vec(fields).map_err(|e| e.to_string())?;
        if encoded.len() > 4 * 1024 * 1024
            || self.draft_fields_sha256.as_deref()
                != Some(format!("{:x}", Sha256::digest(&encoded)).as_str())
        {
            return Err("Recovery private draft content differs from inspected digest or exceeds its budget.".into());
        }
        Ok(())
    }
    fn display_name(&self) -> String {
        format!(
            "{}{}",
            self.campaign_name,
            if self.campaign_name_truncated {
                "…"
            } else {
                ""
            }
        )
    }
}

/// Capture all switch-sensitive state from the authoritative UI model.
/// Workspace revision and draft generation are local guards, not extra RPC fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RecoveryGuard {
    pub host_generation: u64,
    pub campaign_id: Option<String>,
    pub campaign_revision: u64,
    pub workspace_revision: u64,
    pub active_path: Option<PathBuf>,
    pub accepted_dirty: bool,
    pub local_draft_dirty: bool,
    pub draft_generation: u64,
    pub presentation_revision: u64,
    pub presentation_active: bool,
    pub blocked: bool,
}
impl RecoveryGuard {
    fn same_context(&self, other: &Self) -> bool {
        let mut prior = self.clone();
        prior.blocked = other.blocked;
        prior == *other
    }
    fn checkpoint(&self) -> bool {
        !self.blocked
            && self.campaign_id.is_some()
            && self.accepted_dirty
            && !self.local_draft_dirty
    }
    fn restore(&self) -> bool {
        !self.blocked
            && !self.accepted_dirty
            && !self.local_draft_dirty
            && !self.presentation_active
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    Checkpoint,
    Inspect,
}
pub(crate) fn dialog_options(purpose: Purpose, directory: Option<PathBuf>) -> FileDialogOptions {
    let mut opt = FileDialogOptions {
        title: match purpose {
            Purpose::Checkpoint => "Choose an unused recovery filename",
            Purpose::Inspect => "Choose an existing recovery file",
        }
        .into(),
        directory,
        ..FileDialogOptions::default()
    }
    .add_to_recent(false)
    .filter("Campaign recovery JSON", &["json"]);
    if purpose == Purpose::Checkpoint {
        opt.file_name = Some(format!("draft{SUFFIX}"));
    }
    opt
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    ChooseCheckpoint,
    ChooseInspect,
    Checkpoint,
    Inspect,
    ArmRestore,
    ConfirmRestore,
    CancelRestore,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ScopedAction {
    pub action: Action,
    pub epoch: u64,
    pub guard: RecoveryGuard,
    literal_path: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PickerTicket {
    id: u64,
    purpose: Purpose,
    epoch: u64,
    guard: RecoveryGuard,
    old_path: String,
}
impl PickerTicket {
    pub(crate) fn purpose(&self) -> Purpose {
        self.purpose
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    Checkpoint {
        guard: RecoveryGuard,
        epoch: u64,
        path: PathBuf,
    },
    Inspect {
        guard: RecoveryGuard,
        epoch: u64,
        path: PathBuf,
    },
    Restore {
        guard: RecoveryGuard,
        epoch: u64,
        path: PathBuf,
        summary: Box<RecoverySummary>,
    },
}
impl Request {
    pub(crate) fn method(&self) -> &'static str {
        match self {
            Self::Checkpoint { .. } => "recovery.checkpoint",
            Self::Inspect { .. } => "recovery.inspect",
            Self::Restore { .. } => "recovery.restore",
        }
    }
    pub(crate) fn guard(&self) -> &RecoveryGuard {
        match self {
            Self::Checkpoint { guard, .. }
            | Self::Inspect { guard, .. }
            | Self::Restore { guard, .. } => guard,
        }
    }
    fn epoch(&self) -> u64 {
        match self {
            Self::Checkpoint { epoch, .. }
            | Self::Inspect { epoch, .. }
            | Self::Restore { epoch, .. } => *epoch,
        }
    }
    pub(crate) fn path(&self) -> &Path {
        match self {
            Self::Checkpoint { path, .. }
            | Self::Inspect { path, .. }
            | Self::Restore { path, .. } => path,
        }
    }
    pub(crate) fn params(&self) -> Value {
        match self {
            Self::Checkpoint { guard, path, .. } => {
                json!({"path":path,"expectedRevision":guard.campaign_revision})
            }
            Self::Inspect { path, .. } => json!({"path":path}),
            Self::Restore {
                guard,
                path,
                summary,
                ..
            } => {
                json!({"path":path,"expectedRevision":guard.campaign_revision,"discardChanges":false,"expectedIntegritySha256":summary.integrity_sha256})
            }
        }
    }
    /// Worker-only. Resolve the expected absolute path independently for
    /// acknowledgement comparison. No create, write, remove or source open.
    /// The core owns final no-clobber and verified-file races.
    pub(crate) fn expected_path(&self) -> Result<PathBuf, String> {
        literal(self.path())?;
        let path = self.path();
        if matches!(self, Self::Checkpoint { .. }) {
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .canonicalize()
                .map_err(|e| e.to_string())?;
            Ok(parent.join(path.file_name().expect("validated filename")))
        } else {
            path.canonicalize().map_err(|e| e.to_string())
        }
    }
    pub(crate) fn validate_summary(
        &self,
        expected_path: &Path,
        summary: &RecoverySummary,
    ) -> Result<(), String> {
        summary.validate()?;
        if summary.path != expected_path {
            return Err("Recovery acknowledgement path differs from the explicit request.".into());
        }
        match self {
            Self::Checkpoint { guard, .. } => {
                if Some(&summary.campaign_id) != guard.campaign_id.as_ref()
                    || summary.captured_revision != guard.campaign_revision
                    || summary.source.as_ref().map(|s| Path::new(&s.package_path))
                        != guard.active_path.as_deref()
                {
                    return Err(
                        "Recovery acknowledgement does not match the accepted checkpoint source."
                            .into(),
                    );
                }
            }
            Self::Inspect { .. } => {}
            Self::Restore { .. } => {
                return Err(
                    "Restore returns a campaign inspection, not a recovery summary.".into(),
                );
            }
        }
        Ok(())
    }
    /// Validate the essential mutation acknowledgement before adopting it,
    /// even if subsequent workspace/presenter refresh fails. Adapter should
    /// also parse its existing typed CampaignState, reset editors, verify
    /// empty history/Presenter, and reconcile any failed refresh.
    pub(crate) fn validate_restore_ack(&self, raw: &Value) -> Result<(), String> {
        let Self::Restore { guard, summary, .. } = self else {
            return Err("Not a restore request.".into());
        };
        let obj = raw
            .as_object()
            .ok_or("Invalid restored campaign inspection.")?;
        let campaign = obj
            .get("campaign")
            .and_then(Value::as_object)
            .ok_or("Missing restored campaign.")?;
        let id = campaign
            .get("id")
            .and_then(Value::as_str)
            .ok_or("Missing restored identity.")?;
        let name = campaign
            .get("name")
            .and_then(Value::as_str)
            .ok_or("Missing restored title.")?;
        let name_ok = if summary.campaign_name_truncated {
            name.starts_with(&summary.campaign_name) && name.len() > summary.campaign_name.len()
        } else {
            name == summary.campaign_name
        };
        if obj.len() != 4
            || guard.campaign_revision.checked_add(1) != obj.get("revision").and_then(Value::as_u64)
            || obj.get("dirty") != Some(&Value::Bool(true))
            || obj.get("path") != Some(&Value::Null)
            || id.is_empty()
            || id == summary.campaign_id
            || guard.campaign_id.as_deref() == Some(id)
            || !name_ok
        {
            return Err("Restore did not acknowledge a fresh unsaved detached campaign.".into());
        }
        Ok(())
    }
}
#[derive(Debug)]
struct Inspected {
    guard: RecoveryGuard,
    epoch: u64,
    literal_path: String,
    summary: RecoverySummary,
}
pub(crate) struct RecoveryView {
    epoch: u64,
    checkpoint_path: TextEdit,
    inspect_path: TextEdit,
    stale: TextEdit,
    inspected: Option<Inspected>,
    armed: bool,
    checkpoint_result: Option<RecoverySummary>,
    pending_picker: Option<PickerTicket>,
    pending_picker_edit: Option<TextEdit>,
}
fn path_edit(s: &str) -> TextEdit {
    TextEdit::new(s).with_input_budget(InputBudget::chars(MAX_PATH_CHARS))
}
impl Default for RecoveryView {
    fn default() -> Self {
        Self {
            epoch: epoch(),
            checkpoint_path: path_edit(""),
            inspect_path: path_edit(""),
            stale: path_edit(""),
            inspected: None,
            armed: false,
            checkpoint_result: None,
            pending_picker: None,
            pending_picker_edit: None,
        }
    }
}
impl RecoveryView {
    pub(crate) fn select_inspect_path(&mut self, path: &Path) -> Result<(), String> {
        literal(path)?;
        self.invalidate();
        self.inspect_path = path_edit(path.to_str().ok_or("Non-UTF-8 recovery path")?);
        Ok(())
    }
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
    pub(crate) fn picker_busy(&self) -> bool {
        self.pending_picker.is_some()
    }
    /// Invalidate stale consent/tickets without dismissing the actual modal.
    pub(crate) fn invalidate(&mut self) {
        self.epoch = epoch();
        self.inspected = None;
        self.armed = false;
    }

    fn path(&self, purpose: Purpose) -> &TextEdit {
        match purpose {
            Purpose::Checkpoint => &self.checkpoint_path,
            Purpose::Inspect => &self.inspect_path,
        }
    }
    fn path_mut(&mut self, purpose: Purpose) -> &mut TextEdit {
        match purpose {
            Purpose::Checkpoint => &mut self.checkpoint_path,
            Purpose::Inspect => &mut self.inspect_path,
        }
    }
    fn scope(&self, guard: &RecoveryGuard, action: Action) -> ScopedAction {
        ScopedAction {
            action,
            epoch: self.epoch,
            guard: guard.clone(),
            literal_path: self
                .path(
                    if matches!(action, Action::ChooseCheckpoint | Action::Checkpoint) {
                        Purpose::Checkpoint
                    } else {
                        Purpose::Inspect
                    },
                )
                .text
                .clone(),
        }
    }
    fn matches(&self, scope: &ScopedAction, guard: &RecoveryGuard) -> bool {
        scope.epoch == self.epoch
            && &scope.guard == guard
            && !guard.blocked
            && scope.literal_path
                == self
                    .path(
                        if matches!(scope.action, Action::ChooseCheckpoint | Action::Checkpoint) {
                            Purpose::Checkpoint
                        } else {
                            Purpose::Inspect
                        },
                    )
                    .text
    }
    pub(crate) fn input(
        &mut self,
        purpose: Purpose,
        captured_epoch: u64,
        captured: &RecoveryGuard,
        current: &RecoveryGuard,
    ) -> &mut TextEdit {
        if captured_epoch != self.epoch || !captured.same_context(current) {
            return &mut self.stale;
        }
        // Rune may resolve a mutable lens several times during a single
        // focus/IME batch. Do not mutate scope here. A verified path is
        // marked pristine on submission; actual editing permanently
        // invalidates consent even if the text later matches again.
        self.path_mut(purpose)
    }
    pub(crate) fn begin_picker(
        &mut self,
        scope: &ScopedAction,
        current: &RecoveryGuard,
    ) -> Result<PickerTicket, String> {
        if !self.matches(scope, current) {
            return Err("Stale recovery control.".into());
        }
        let purpose = match scope.action {
            Action::ChooseCheckpoint => Purpose::Checkpoint,
            Action::ChooseInspect => Purpose::Inspect,
            _ => return Err("Not a file selection.".into()),
        };
        if self.pending_picker.is_some() {
            return Err("A recovery file dialog is already pending.".into());
        }
        if self.path(purpose).is_composing() {
            return Err("Finish or cancel the path input composition first.".into());
        }
        let ticket = PickerTicket {
            id: epoch(),
            purpose,
            epoch: self.epoch,
            guard: current.clone(),
            old_path: self.path(purpose).text.clone(),
        };
        self.pending_picker_edit = Some(self.path(purpose).clone());
        self.pending_picker = Some(ticket.clone());
        Ok(ticket)
    }
    /// Native dialog callback only fills exact candidate path. No filesystem
    /// IO, no extension rewriting, no implicit operation, cancel is inert.
    pub(crate) fn complete_picker(
        &mut self,
        ticket: PickerTicket,
        current: &RecoveryGuard,
        selected: Option<PathBuf>,
    ) -> Result<bool, String> {
        if self.pending_picker.as_ref() != Some(&ticket) {
            return Ok(false);
        }
        self.pending_picker = None;
        let original_edit = self.pending_picker_edit.take();
        let current_edit = self.path(ticket.purpose);
        if original_edit.as_ref().is_none_or(|old| {
            !current_edit.same_model(old) || current_edit.is_pristine() != old.is_pristine()
        }) || current_edit.is_composing()
        {
            return Ok(false);
        }
        if ticket.epoch != self.epoch
            || &ticket.guard != current
            || current.blocked
            || self.path(ticket.purpose).text != ticket.old_path
        {
            return Ok(false);
        }
        let Some(path) = selected else {
            return Ok(false);
        };
        literal(&path)?;
        *self.path_mut(ticket.purpose) = path_edit(path.to_str().expect("validated UTF-8"));
        self.epoch = epoch();
        if ticket.purpose == Purpose::Inspect {
            self.inspected = None;
            self.armed = false;
        }
        Ok(true)
    }
    fn rotate_inspection_scope(&mut self) {
        self.epoch = epoch();
        if let Some(i) = &mut self.inspected {
            i.epoch = self.epoch;
        }
    }
    fn current_inspection(&self, guard: &RecoveryGuard) -> Option<&RecoverySummary> {
        self.inspected
            .as_ref()
            .filter(|i| {
                i.epoch == self.epoch
                    && i.guard.same_context(guard)
                    && i.literal_path == self.inspect_path.text
                    && self.inspect_path.is_pristine()
                    && !self.inspect_path.is_composing()
            })
            .map(|i| &i.summary)
    }
    /// Explicit local arm then confirmation. Dirty/presenting current package
    /// is safely rejected; save/close/discard must be separate acknowledged
    /// workflows. Never use recovery.restore discardChanges=true.
    pub(crate) fn activate(
        &mut self,
        scope: &ScopedAction,
        guard: &RecoveryGuard,
    ) -> Result<Option<Request>, String> {
        if self.pending_picker.is_some() || !self.matches(scope, guard) {
            return Err("Stale recovery control.".into());
        }
        if (matches!(scope.action, Action::Checkpoint) && self.checkpoint_path.is_composing())
            || (matches!(
                scope.action,
                Action::Inspect | Action::ArmRestore | Action::ConfirmRestore
            ) && self.inspect_path.is_composing())
        {
            return Err("Finish or cancel the path input composition first.".into());
        }
        match scope.action {
            Action::Checkpoint if guard.checkpoint() => {
                let path = PathBuf::from(&self.checkpoint_path.text); literal(&path)?;
                self.checkpoint_path.replace_text(self.checkpoint_path.text.clone());
                self.epoch = epoch();
                Ok(Some(Request::Checkpoint{guard:guard.clone(),epoch:self.epoch,path}))
            }
            Action::Inspect => {
                let path = PathBuf::from(&self.inspect_path.text); literal(&path)?;
                self.inspect_path.replace_text(self.inspect_path.text.clone());
                self.inspected = None; self.armed = false; self.epoch = epoch();
                Ok(Some(Request::Inspect{guard:guard.clone(),epoch:self.epoch,path}))
            }
            Action::ArmRestore if guard.restore() && self.current_inspection(guard).is_some() => { self.armed = true; self.rotate_inspection_scope(); Ok(None) }
            Action::CancelRestore => { self.armed = false; self.rotate_inspection_scope(); Ok(None) }
            Action::ConfirmRestore if guard.restore() && self.armed => {
                let summary = self.current_inspection(guard).ok_or("Inspect the recovery file again.")?.clone();
                self.armed = false; self.inspected = None; self.epoch = epoch();
                Ok(Some(Request::Restore{guard:guard.clone(),epoch:self.epoch,path:summary.path.clone(),summary:Box::new(summary)}))
            }
            _ => Err("Resolve dirty drafts or active presentation separately; inspect and explicitly confirm a current recovery.".into())
        }
    }
    /// Call only after worker validation of canonical path and summary. A
    /// stale completion may still represent an accepted checkpoint file;
    /// adapter must report its captured path, never retry or delete it.
    pub(crate) fn adopt_summary(
        &mut self,
        request: &Request,
        current: &RecoveryGuard,
        expected_path: &Path,
        summary: RecoverySummary,
    ) -> bool {
        if request.epoch() != self.epoch
            || request.guard() != current
            || current.blocked
            || request.validate_summary(expected_path, &summary).is_err()
        {
            return false;
        }
        match request {
            Request::Checkpoint { path, .. }
                if path.as_os_str() == Path::new(&self.checkpoint_path.text).as_os_str()
                    && self.checkpoint_path.is_pristine()
                    && !self.checkpoint_path.is_composing() =>
            {
                self.checkpoint_result = Some(summary);
                true
            }
            Request::Inspect { path, .. }
                if path.as_os_str() == Path::new(&self.inspect_path.text).as_os_str()
                    && self.inspect_path.is_pristine()
                    && !self.inspect_path.is_composing() =>
            {
                self.inspected = Some(Inspected {
                    guard: current.clone(),
                    epoch: self.epoch,
                    literal_path: self.inspect_path.text.clone(),
                    summary,
                });
                true
            }
            _ => false,
        }
    }
}
fn muted(s: impl Into<String>) -> El {
    text(s.into())
        .font(TextStyle::new(13., 400.))
        .color(hex("#a9bbc0").unwrap())
}
fn button<S: 'static>(
    kit: &Kit,
    key: &str,
    label: &str,
    enabled: bool,
    emit: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    Button::new(label)
        .variant(ButtonVariant::Contrast)
        .disabled(!enabled)
        .on_press_tx(emit)
        .build(kit)
        .key(key.to_owned())
}
fn input<S: 'static>(
    value: &TextEdit,
    key: String,
    label: &str,
    on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    text_input(value, type_::BODY)
        .key(key)
        .label(label)
        .w_full()
        .min_w(0.)
        .min_h(31.)
        .padding(6.)
        .single_line()
        .color(hex("#e8e3d8").unwrap())
        .fill(hex("#263239").unwrap())
        .border(1., hex("#52686e").unwrap())
        .max_len(MAX_PATH_CHARS)
        .on_edit(on_edit)
}
/// GM panel. Adapter's edit lens must compute current guard and delegate
/// to RecoveryView::input; emit applies captured action via activate or picker.
pub(crate) fn recovery_view<S: 'static>(
    model: &RecoveryView,
    guard: &RecoveryGuard,
    kit: &Kit,
    prefix: &str,
    edit: impl for<'a> Fn(&'a mut S, Purpose, u64, &RecoveryGuard) -> &'a mut TextEdit + Clone + 'static,
    emit: impl Fn(&mut S, ScopedAction, &mut Tx) + Clone + 'static,
) -> El {
    let path_input = |purpose, label, key| {
        let edit = edit.clone();
        let captured = guard.clone();
        let e = model.epoch;
        input(
            model.path(purpose),
            format!("{prefix}-{key}"),
            label,
            move |s| edit(s, purpose, e, &captured),
        )
    };
    let control = |action, label, key, enabled| {
        let emit = emit.clone();
        let scope = model.scope(guard, action);
        button(
            kit,
            &format!("{prefix}-{key}"),
            label,
            enabled && !guard.blocked,
            move |s, tx| emit(s, scope.clone(), tx),
        )
    };
    let mut panel=col().w_full().min_w(0.).gap(6.).padding(8.)
        .child(text("Recovery snapshots").font(TextStyle::new(18.,600.)))
        .child(muted("Explicit immutable GM checkpoints and bounded automatic accepted-authoring snapshots are separate from Save. Unapplied editor drafts are not captured."))
        .child(path_input(Purpose::Checkpoint,"New .campaign-recovery.json filename","checkpoint-path"))
        .child(row().gap(6.).child(control(Action::ChooseCheckpoint,"Choose filename","choose-checkpoint",true)).child(control(Action::Checkpoint,"Create immutable checkpoint","checkpoint",guard.checkpoint())));
    if !guard.checkpoint() {
        panel = panel.child(muted(
            "Checkpoint requires accepted unsaved authoring and no unapplied local editor draft.",
        ));
    }
    if let Some(s) = &model.checkpoint_result {
        panel = panel.child(muted(format!(
            "Last checkpoint written: {} · {} bytes",
            s.path.display(),
            s.bytes
        )));
    }
    panel=panel.child(muted("Inspect a recovery file read-only. Restoring creates a new unsaved campaign, never opens or merges the source."))
        .child(path_input(Purpose::Inspect,"Existing .campaign-recovery.json filename","inspect-path"))
        .child(row().gap(6.).child(control(Action::ChooseInspect,"Choose file","choose-inspect",true)).child(control(Action::Inspect,"Inspect verified file","inspect",true)));
    if let Some(s) = model.current_inspection(guard) {
        panel = panel
            .child(text(s.display_name()))
            .child(muted(format!(
                "{} · revision {} · {} bytes",
                s.captured_at, s.captured_revision, s.bytes
            )))
            .child(muted(format!(
                "Private unapplied editor fields: {} (review only, never applied automatically)",
                s.draft_field_count
            )))
            .child(muted(format!("Verified file: {}", s.path.display())))
            .child(muted(format!("Integrity SHA-256: {}", s.integrity_sha256)))
            .child(muted(
                s.source
                    .as_ref()
                    .map_or("Source: unsaved campaign".into(), |source| {
                        format!("Informational source only: {}", source.package_path)
                    }),
            ));
        if model.armed && guard.restore() {
            panel=panel.child(muted("Confirm detached restoration? Current clean campaign will close. The source and snapshot stay unchanged."))
                .child(row().gap(6.).child(control(Action::ConfirmRestore,"Confirm restore detached draft","confirm",true)).child(control(Action::CancelRestore,"Cancel","cancel",true)));
        } else {
            panel = panel.child(control(
                Action::ArmRestore,
                "Restore as detached draft…",
                "arm",
                guard.restore(),
            ));
        }
    }
    if !guard.restore() {
        panel=panel.child(muted("Stop presentation and resolve unsaved changes or local drafts before restoration. Inspect remains read-only."));
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::*;
    fn guard() -> RecoveryGuard {
        RecoveryGuard {
            host_generation: 1,
            campaign_id: Some("old".into()),
            campaign_revision: 12,
            workspace_revision: 3,
            active_path: Some("/tmp/old.campaign".into()),
            accepted_dirty: false,
            local_draft_dirty: false,
            draft_generation: 4,
            presentation_revision: 1,
            presentation_active: false,
            blocked: false,
        }
    }
    fn summary() -> RecoverySummary {
        RecoverySummary {
            path: "/tmp/  Élan.campaign-recovery.json".into(),
            campaign_id: "captured".into(),
            campaign_name: "Recovered".into(),
            campaign_name_truncated: false,
            captured_at: "2026-12-06T09:00:00Z".into(),
            captured_revision: 7,
            source: None,
            integrity_sha256: "a".repeat(64),
            bytes: 100,
            draft_field_count: 0,
            draft_fields_sha256: None,
        }
    }
    #[test]
    fn private_draft_summary_rejects_same_count_changed_text() {
        use sha2::{Digest, Sha256};
        let fields = vec![("Synthetic owner note".to_string(), "Private C".to_string())];
        let mut s = summary();
        s.draft_field_count = 1;
        s.draft_fields_sha256 = Some(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&fields).unwrap())
        ));
        assert!(s.validate().is_ok());
        assert!(s.validate_draft_fields(&fields).is_ok());
        let mut altered = fields.clone();
        altered[0].1 = "Changed C".into();
        assert!(s.validate_draft_fields(&altered).is_err());
        assert!(s.validate_draft_fields(&[]).is_err());
    }
    fn action(
        v: &mut RecoveryView,
        g: &RecoveryGuard,
        a: Action,
    ) -> Result<Option<Request>, String> {
        v.activate(&v.scope(g, a), g)
    }
    fn inspected(v: &mut RecoveryView, g: &RecoveryGuard) -> RecoverySummary {
        let s = summary();
        v.inspect_path = path_edit(s.path.to_str().unwrap());
        let r = action(v, g, Action::Inspect).unwrap().unwrap();
        assert_eq!(r.method(), "recovery.inspect");
        assert_eq!(r.params(), json!({"path":s.path}));
        r.validate_summary(&s.path, &s).unwrap();
        assert!(v.adopt_summary(&r, g, &s.path, s.clone()));
        s
    }
    #[test]
    fn rune_path_input_and_ime_survive_elapsed_only_busy_guard() {
        struct Fixture {
            view: RecoveryView,
            guard: RecoveryGuard,
        }
        fn render(s: &Fixture, _: &mut rune::Cx<Fixture>) -> El {
            recovery_view(
                &s.view,
                &s.guard,
                &Kit::neutral(true),
                "recovery",
                |s: &mut Fixture, p, e, g| s.view.input(p, e, g, &s.guard),
                |_, _, _| {},
            )
        }
        fn settle(rt: &mut rune::Runtime<Fixture>) {
            for _ in 0..300 {
                if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                    return;
                }
            }
            panic!("Recovery fixture never settled")
        }
        let mut rt = rune::Runtime::new(
            Fixture {
                view: RecoveryView::default(),
                guard: guard(),
            },
            render,
            (1000., 720.),
            rune::Env::new(true, 1.),
        );
        settle(&mut rt);
        let (x, y) = rt.find("recovery-inspect-path").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(&mut rt);
        rt.paste("/tmp/  Élan.campaign-recovery.json");
        settle(&mut rt);
        rt.ime(rune::Ime::Preedit("追加".into(), None, Vec::new()));
        settle(&mut rt);
        rt.state.guard.blocked = true;
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(
            rt.state.view.inspect_path.preedit().map(|(s, _)| s),
            Some("追加")
        );
        // A busy-only guard change must not rebind the local lens to scratch.
        rt.ime(rune::Ime::Preedit("追加文字".into(), None, Vec::new()));
        settle(&mut rt);
        assert_eq!(
            rt.state.view.inspect_path.preedit().map(|(s, _)| s),
            Some("追加文字")
        );
        rt.state.guard.blocked = false;
        rt.invalidate();
        settle(&mut rt);
        let g = rt.state.guard.clone();
        assert!(action(&mut rt.state.view, &g, Action::Inspect).is_err());
        assert_eq!(
            rt.state.view.inspect_path.text,
            "/tmp/  Élan.campaign-recovery.json"
        );
    }
    #[test]
    fn selecting_discovered_path_revokes_previous_restore_consent() {
        let mut v = RecoveryView::default();
        let g = guard();
        inspected(&mut v, &g);
        action(&mut v, &g, Action::ArmRestore).unwrap();
        let stale = v.scope(&g, Action::ConfirmRestore);
        let candidate = Path::new("/tmp/auto-another.campaign-recovery.json");
        v.select_inspect_path(candidate).unwrap();
        assert!(v.current_inspection(&g).is_none());
        assert!(v.activate(&stale, &g).is_err());
        let request = action(&mut v, &g, Action::Inspect).unwrap().unwrap();
        assert_eq!(request.path(), candidate);
    }
    #[test]
    fn strict_summary_and_checkpoint_ack() {
        let mut s = summary();
        let raw = serde_json::to_value(&s).unwrap();
        let mut malformed = raw.clone();
        malformed.as_object_mut().unwrap().remove("source");
        assert!(serde_json::from_value::<RecoverySummary>(malformed).is_err());
        let mut malformed = raw.clone();
        malformed["campaign"] = json!({});
        assert!(serde_json::from_value::<RecoverySummary>(malformed).is_err());
        s.integrity_sha256 = "A".repeat(64);
        assert!(s.validate().is_err());
        s = summary();
        s.bytes = MAX_BYTES + 1;
        assert!(s.validate().is_err());
        let mut v = RecoveryView::default();
        let mut g = guard();
        s = summary();
        v.checkpoint_path = path_edit(s.path.to_str().unwrap());
        assert!(action(&mut v, &g, Action::Checkpoint).is_err());
        g.accepted_dirty = true;
        g.local_draft_dirty = true;
        assert!(action(&mut v, &g, Action::Checkpoint).is_err());
        g.local_draft_dirty = false;
        let r = action(&mut v, &g, Action::Checkpoint).unwrap().unwrap();
        assert_eq!(r.params(), json!({"path":s.path,"expectedRevision":12}));
        assert!(r.validate_summary(&s.path, &s).is_err());
        s.campaign_id = "old".into();
        s.captured_revision = 12;
        s.source = Some(RecoverySource {
            package_path: "/tmp/old.campaign".into(),
            saved_authoring_sha256: "b".repeat(64),
        });
        assert!(
            r.validate_summary(Path::new("/tmp/different.campaign-recovery.json"), &s)
                .is_err()
        );
        r.validate_summary(&s.path, &s).unwrap();
        assert!(v.adopt_summary(&r, &g, &s.path.clone(), s));
        assert!(v.current_inspection(&g).is_none());
    }
    #[test]
    fn explicit_digest_consent_and_fresh_detached_identity() {
        let mut v = RecoveryView::default();
        let g = guard();
        let s = inspected(&mut v, &g);
        assert!(action(&mut v, &g, Action::ConfirmRestore).is_err());
        action(&mut v, &g, Action::ArmRestore).unwrap();
        let old_confirm = v.scope(&g, Action::ConfirmRestore);
        action(&mut v, &g, Action::CancelRestore).unwrap();
        action(&mut v, &g, Action::ArmRestore).unwrap();
        assert!(v.activate(&old_confirm, &g).is_err());
        let r = action(&mut v, &g, Action::ConfirmRestore).unwrap().unwrap();
        assert_eq!(r.method(), "recovery.restore");
        assert_eq!(
            r.params(),
            json!({"path":s.path,"expectedRevision":12,"discardChanges":false,"expectedIntegritySha256":s.integrity_sha256})
        );
        let valid = json!({"revision":13,"dirty":true,"path":null,"campaign":{"id":"fresh","name":"Recovered"}});
        r.validate_restore_ack(&valid).unwrap();
        for (field, value) in [
            ("revision", json!(12)),
            ("dirty", json!(false)),
            ("path", json!("/tmp/old.campaign")),
            ("campaign", json!({"id":"captured","name":"Recovered"})),
            ("campaign", json!({"id":"old","name":"Recovered"})),
        ] {
            let mut bad = valid.clone();
            bad[field] = value;
            assert!(r.validate_restore_ack(&bad).is_err(), "{field}");
        }
        assert!(action(&mut v, &g, Action::ConfirmRestore).is_err());
    }
    #[test]
    fn stale_path_picker_drafts_and_active_presenter_never_restore() {
        let mut v = RecoveryView::default();
        let g = guard();
        let s = inspected(&mut v, &g);
        action(&mut v, &g, Action::ArmRestore).unwrap();
        let confirm = v.scope(&g, Action::ConfirmRestore);
        let mut newer = g.clone();
        newer.workspace_revision += 1;
        assert!(v.activate(&confirm, &newer).is_err());
        let e = v.epoch;
        v.input(Purpose::Inspect, e, &g, &g).mark_edited();
        assert!(v.current_inspection(&g).is_none());
        let ticket = v
            .begin_picker(&v.scope(&g, Action::ChooseInspect), &g)
            .unwrap();
        assert!(!v.complete_picker(ticket.clone(), &g, None).unwrap());
        assert!(
            !v.complete_picker(ticket.clone(), &newer, Some(s.path.clone()))
                .unwrap()
        );
        assert!(!v.complete_picker(ticket, &g, Some(s.path.clone())).unwrap());
        let ticket = v
            .begin_picker(&v.scope(&g, Action::ChooseInspect), &g)
            .unwrap();
        assert!(v.complete_picker(ticket, &g, Some(s.path.clone())).unwrap());
        let ticket = v
            .begin_picker(&v.scope(&g, Action::ChooseInspect), &g)
            .unwrap();
        let same = v.inspect_path.text.clone();
        v.inspect_path.replace_text("temporary candidate");
        v.inspect_path.replace_text(same);
        assert!(
            !v.complete_picker(ticket, &g, Some("/tmp/other.campaign-recovery.json".into()))
                .unwrap()
        );
        assert_eq!(v.inspect_path.text, s.path.to_str().unwrap());
        {
            let mut blocked = g.clone();
            blocked.accepted_dirty = true;
            inspected(&mut v, &blocked);
            assert!(action(&mut v, &blocked, Action::ArmRestore).is_err());
        }
        {
            let mut blocked = g.clone();
            blocked.presentation_active = true;
            inspected(&mut v, &blocked);
            assert!(action(&mut v, &blocked, Action::ArmRestore).is_err());
        }
        let mut dirty = g.clone();
        dirty.local_draft_dirty = true;
        inspected(&mut v, &dirty);
        assert!(action(&mut v, &dirty, Action::ArmRestore).is_err());
    }
}
