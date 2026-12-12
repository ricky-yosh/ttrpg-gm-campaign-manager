//! GM-only explicit historical session/beat origin selector. This module has
//! no RPC or persistence: a scoped local selection patches the same raw
//! thread.update candidate as its notes and metadata.
use rune::{El, InputBudget, TextEdit, col, color::hex, row, text, text_input, tok::type_};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::{collections::HashSet, sync::Arc};

const MAX_TITLE_BYTES: usize = 512;
const MAX_VISIBLE: usize = 128;
const MAX_SEARCH_CHARS: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum OriginRef {
    Session { session_id: String },
    Beat { session_id: String, beat_id: String },
}
impl OriginRef {
    fn session_id(&self) -> &str {
        match self {
            Self::Session { session_id } | Self::Beat { session_id, .. } => session_id,
        }
    }
    fn beat_id(&self) -> Option<&str> {
        match self {
            Self::Session { .. } => None,
            Self::Beat { beat_id, .. } => Some(beat_id),
        }
    }
    fn validate(&self) -> Result<(), String> {
        if self.session_id().trim().is_empty()
            || self.beat_id().is_some_and(|id| id.trim().is_empty())
        {
            return Err("An origin needs exact nonempty session and beat identities.".into());
        }
        Ok(())
    }
}

// Option fields on this read-only response must be present even when null;
// ordinary serde Option would silently accept a missing required key.
fn nullable<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d)
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct OriginInspection {
    pub revision: u64,
    pub thread_id: String,
    #[serde(deserialize_with = "nullable")]
    pub origin_ref: Option<OriginRef>,
    #[serde(deserialize_with = "nullable")]
    pub resolved: Option<ResolvedOrigin>,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ResolvedOrigin {
    session_id: String,
    #[serde(deserialize_with = "nullable")]
    session_title: Option<String>,
    session_title_truncated: bool,
    session_available: bool,
    session_archived: bool,
    #[serde(deserialize_with = "nullable")]
    beat_id: Option<String>,
    #[serde(deserialize_with = "nullable")]
    beat_title: Option<String>,
    beat_title_truncated: bool,
    #[serde(deserialize_with = "nullable")]
    beat_available: Option<bool>,
}
impl OriginInspection {
    pub(crate) fn validate_record(
        &self,
        campaign_id: &str,
        revision: u64,
        thread: &Value,
    ) -> Result<(), String> {
        let id = thread
            .get("id")
            .and_then(Value::as_str)
            .ok_or("Missing thread identity.")?;
        self.validate(
            &OriginScope {
                campaign_id: campaign_id.into(),
                thread_id: id.into(),
                revision,
                epoch: 0,
            },
            &thread.get("originRef").cloned(),
        )
    }
    fn validate(&self, scope: &OriginScope, raw: &Option<Value>) -> Result<(), String> {
        if self.revision != scope.revision || self.thread_id != scope.thread_id {
            return Err("Origin inspection belongs to a different record or revision.".into());
        }
        let raw = raw
            .as_ref()
            .filter(|v| !v.is_null())
            .map(|v| {
                serde_json::from_value::<OriginRef>(v.clone())
                    .map_err(|_| "Unsupported historical origin")
            })
            .transpose()?;
        if self.origin_ref != raw {
            return Err("Origin inspection differs from the accepted thread.".into());
        }
        match (&self.origin_ref, &self.resolved) {
            (None, None) => Ok(()),
            (Some(reference), Some(r)) => {
                reference.validate()?;
                let title_ok = |title: &Option<String>, available: bool, truncated: bool| {
                    title.is_some() == available
                        && title.as_ref().is_none_or(|s| s.len() <= MAX_TITLE_BYTES)
                        && (!truncated || available)
                };
                if r.session_id != reference.session_id()
                    || r.beat_id.as_deref() != reference.beat_id()
                    || r.beat_available.is_some() != reference.beat_id().is_some()
                    || !title_ok(
                        &r.session_title,
                        r.session_available,
                        r.session_title_truncated,
                    )
                    || (!r.session_available && r.session_archived)
                    || !title_ok(
                        &r.beat_title,
                        r.beat_available.unwrap_or(false),
                        r.beat_title_truncated,
                    )
                    || (!r.session_available && r.beat_available == Some(true))
                {
                    return Err("Malformed or inconsistent historical origin resolution.".into());
                }
                Ok(())
            }
            _ => Err("Origin inspection has inconsistent nullable resolution.".into()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OriginScope {
    pub campaign_id: String,
    pub thread_id: String,
    pub revision: u64,
    pub epoch: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct BeatChoice {
    pub id: String,
    pub title: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct SessionChoice {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub beats: Vec<BeatChoice>,
}
/// Adapter supplies only active session choices from the same accepted
/// authoring revision. The host revalidates new links on compound update.
#[derive(Clone, Debug)]
pub(crate) struct OriginCatalog {
    campaign_id: String,
    revision: u64,
    sessions: Vec<SessionChoice>,
}
impl OriginCatalog {
    pub(crate) fn new(
        campaign_id: String,
        revision: u64,
        sessions: Vec<SessionChoice>,
    ) -> Result<Self, String> {
        let mut ids = HashSet::new();
        if campaign_id.trim().is_empty()
            || sessions.iter().any(|s| {
                let mut beats = HashSet::new();
                s.id.trim().is_empty()
                    || s.title.trim().is_empty()
                    || !ids.insert(&s.id)
                    || s.beats
                        .iter()
                        .any(|b| b.id.trim().is_empty() || !beats.insert(&b.id))
            })
        {
            return Err("Invalid active session/beat catalog identities.".into());
        }
        Ok(Self {
            campaign_id,
            revision,
            sessions,
        })
    }
    fn matches(&self, s: &OriginScope) -> bool {
        self.campaign_id == s.campaign_id && self.revision == s.revision
    }
    fn session(&self, id: &str) -> Option<&SessionChoice> {
        self.sessions.iter().find(|s| s.id == id)
    }
    fn contains(&self, r: &OriginRef) -> bool {
        self.session(r.session_id()).is_some_and(|s| {
            r.beat_id()
                .is_none_or(|id| s.beats.iter().any(|b| b.id == id))
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Choice {
    Unchanged,
    Set(OriginRef),
    Clear,
}

/// Raw origin field presence is kept independently of its display projection.
/// A future unknown reference can be retained while the selector is disabled.
pub(crate) struct OriginDraft {
    scope: OriginScope,
    raw: Option<Value>,
    inspection: Option<OriginInspection>,
    choice: Choice,
    browse_session: Option<String>,
    session_query: TextEdit,
    beat_query: TextEdit,
    stale_input: TextEdit,
}
impl OriginDraft {
    pub(crate) fn new(scope: OriginScope, thread: &Value) -> Result<Self, String> {
        if scope.campaign_id.trim().is_empty()
            || scope.thread_id.trim().is_empty()
            || thread.get("id").and_then(Value::as_str) != Some(&scope.thread_id)
        {
            return Err("Origin draft identity does not match an accepted story thread.".into());
        }
        Ok(Self {
            scope,
            raw: thread.get("originRef").cloned(),
            inspection: None,
            choice: Choice::Unchanged,
            browse_session: None,
            session_query: TextEdit::new("")
                .with_input_budget(InputBudget::chars(MAX_SEARCH_CHARS)),
            beat_query: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_SEARCH_CHARS)),
            stale_input: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_SEARCH_CHARS)),
        })
    }
    /// An old view callback gets this inert sink rather than a different
    /// thread's live draft. No inspection is installed; every author action
    /// rejects and text goes to the stale input.
    pub(crate) fn inert() -> Self {
        Self::new(
            OriginScope {
                campaign_id: "inert".into(),
                thread_id: "inert".into(),
                revision: 0,
                epoch: 0,
            },
            &serde_json::json!({"id":"inert"}),
        )
        .expect("static inert origin")
    }
    pub(crate) fn accepted_inspection(&self) -> Option<OriginInspection> {
        self.inspection.clone()
    }
    pub(crate) fn install_inspection(
        &mut self,
        inspection: OriginInspection,
    ) -> Result<(), String> {
        inspection.validate(&self.scope, &self.raw)?;
        self.browse_session = inspection
            .origin_ref
            .as_ref()
            .map(|r| r.session_id().to_owned());
        self.inspection = Some(inspection);
        Ok(())
    }
    #[cfg(test)]
    pub(crate) fn test_choose_clear(&mut self) {
        self.choice = Choice::Clear;
    }
    pub(crate) fn is_dirty(&self) -> bool {
        self.choice != Choice::Unchanged || self.has_composition() || self.detached_dirty()
    }
    pub(crate) fn detached_dirty(&self) -> bool {
        !self.stale_input.text.is_empty() || self.stale_input.is_composing()
    }
    pub(crate) fn has_composition(&self) -> bool {
        self.session_query.is_composing()
            || self.beat_query.is_composing()
            || self.stale_input.is_composing()
    }
    pub(crate) fn retained_choice(&self) -> Option<String> {
        match &self.choice {
            Choice::Unchanged => None,
            Choice::Clear => Some("Clear historical origin".into()),
            Choice::Set(r) => serde_json::to_string(r).ok(),
        }
    }
    pub(crate) fn retained_inputs(&self) -> Vec<(String, String, Option<String>)> {
        [
            ("Origin session search", &self.session_query),
            ("Origin beat search", &self.beat_query),
            ("Detached origin input", &self.stale_input),
        ]
        .into_iter()
        .filter(|(_, f)| f.is_composing() || !f.text.is_empty())
        .map(|(label, f)| {
            (
                label.to_owned(),
                f.text.clone(),
                f.preedit().map(|(s, _)| s.to_owned()),
            )
        })
        .collect()
    }
    pub(crate) fn rotate_epoch(&mut self, epoch: u64) {
        self.scope.epoch = epoch;
    }
    pub(crate) fn accepted_label(&self) -> Option<String> {
        self.inspection
            .as_ref()
            .and_then(|i| i.resolved.as_ref())
            .map(|r| {
                let identity = match &r.beat_id {
                    Some(beat) => {
                        format!("{} / {}", bounded_title(&r.session_id), bounded_title(beat))
                    }
                    None => bounded_title(&r.session_id),
                };
                format!("{} · {identity}", resolved_label(r))
            })
            .or_else(|| {
                self.raw
                    .as_ref()
                    .filter(|v| !v.is_null())
                    .map(|_| "Historical reference retained; inspection unavailable.".into())
            })
    }
    pub(crate) fn discard(&mut self) {
        self.choice = Choice::Unchanged;
        self.browse_session = self
            .inspection
            .as_ref()
            .and_then(|i| i.origin_ref.as_ref())
            .map(|r| r.session_id().to_owned());
        self.session_query =
            TextEdit::new("").with_input_budget(InputBudget::chars(MAX_SEARCH_CHARS));
        self.beat_query = TextEdit::new("").with_input_budget(InputBudget::chars(MAX_SEARCH_CHARS));
    }
    fn ensure_scope(&self, scope: &OriginScope) -> Result<(), String> {
        if self.scope != *scope || self.inspection.is_none() {
            return Err("Origin selector is unavailable or belongs to a stale thread.".into());
        }
        Ok(())
    }
    fn browse(
        &mut self,
        scope: &OriginScope,
        catalog: &OriginCatalog,
        id: &str,
    ) -> Result<(), String> {
        self.ensure_scope(scope)?;
        if self.has_composition() {
            return Err("Finish origin search composition first.".into());
        }
        if !catalog.matches(scope) || catalog.session(id).is_none() {
            return Err("Choose an active session from this campaign revision.".into());
        }
        self.browse_session = Some(id.to_owned());
        self.beat_query = TextEdit::new("").with_input_budget(InputBudget::chars(MAX_SEARCH_CHARS));
        Ok(())
    }
    /// Explicitly choose a link; merely browsing a session never changes it.
    pub(crate) fn set(
        &mut self,
        scope: &OriginScope,
        catalog: &OriginCatalog,
        reference: OriginRef,
    ) -> Result<(), String> {
        self.ensure_scope(scope)?;
        if self.has_composition() {
            return Err("Finish origin search composition first.".into());
        }
        reference.validate()?;
        if !catalog.matches(scope)
            || !catalog.contains(&reference)
            || self.browse_session.as_deref() != Some(reference.session_id())
        {
            return Err("Choose an active session or an exact beat within that session.".into());
        }
        self.choice =
            if self.inspection.as_ref().and_then(|i| i.origin_ref.as_ref()) == Some(&reference) {
                Choice::Unchanged
            } else {
                Choice::Set(reference)
            };
        Ok(())
    }
    pub(crate) fn clear(&mut self, scope: &OriginScope) -> Result<(), String> {
        self.ensure_scope(scope)?;
        if self.has_composition() {
            return Err("Finish origin search composition first.".into());
        }
        self.choice = if self
            .inspection
            .as_ref()
            .and_then(|i| i.origin_ref.as_ref())
            .is_some()
        {
            Choice::Clear
        } else {
            Choice::Unchanged
        };
        Ok(())
    }
    /// Apply only the authored change. Existing omission, null, a historical
    /// unavailable ID, or unknown future wire shape is retained byte-for-value
    /// on unrelated edits because the caller clones its accepted raw record.
    pub(crate) fn patch(&self, thread: &mut Value) -> Result<(), String> {
        if self.has_composition() || self.detached_dirty() {
            return Err("Finish or recover detached origin input before applying.".into());
        }
        if thread.get("id").and_then(Value::as_str) != Some(&self.scope.thread_id)
            || thread.get("originRef") != self.raw.as_ref()
        {
            return Err("Origin candidate no longer matches its accepted raw dossier.".into());
        }
        match &self.choice {
            Choice::Unchanged => {}
            Choice::Clear => thread["originRef"] = Value::Null,
            Choice::Set(reference) => {
                thread["originRef"] = serde_json::to_value(reference).map_err(|e| e.to_string())?
            }
        }
        Ok(())
    }
    /// The v18 host accepts explicit null in an update, but its record
    /// serialization omits an absent optional origin. The inspection query,
    /// conversely, returns required null. Preserve raw request omission/null;
    /// only normalize the expected record response when that capability is
    /// confirmed.
    pub(crate) fn normalize_expected_ack(&self, expected: &mut Value) {
        if self.inspection.is_some()
            && expected.get("originRef").is_some_and(Value::is_null)
            && let Some(object) = expected.as_object_mut()
        {
            object.remove("originRef");
        }
    }
    /// Exact whole-thread acknowledgement and revision for the immutable
    /// compound submission. This shares normalization between worker and
    /// UI, so an origin link never gets its own mutation/history step.
    pub(crate) fn expected_ack(
        &self,
        original: &Value,
        submitted: &Value,
    ) -> Result<(u64, Value), String> {
        let mut patched = original.clone();
        self.patch(&mut patched)?;
        if patched.get("id") != submitted.get("id")
            || patched.get("originRef") != submitted.get("originRef")
        {
            return Err("Submitted thread origin differs from local draft.".into());
        }
        let mut expected = submitted.clone();
        let title = expected
            .get("title")
            .and_then(Value::as_str)
            .ok_or("Invalid submitted thread title.")?
            .trim()
            .to_owned();
        if title.is_empty() {
            return Err("Thread title must be nonempty.".into());
        }
        expected["title"] = Value::String(title);
        self.normalize_expected_ack(&mut expected);
        let mut accepted = original.clone();
        self.normalize_expected_ack(&mut accepted);
        let revision = if expected == accepted {
            self.scope.revision
        } else {
            self.scope
                .revision
                .checked_add(1)
                .ok_or("Thread revision exhausted.")?
        };
        Ok((revision, expected))
    }
    fn effective(&self) -> Option<&OriginRef> {
        match &self.choice {
            Choice::Unchanged => self.inspection.as_ref()?.origin_ref.as_ref(),
            Choice::Clear => None,
            Choice::Set(r) => Some(r),
        }
    }
    fn input(&mut self, scope: &OriginScope, beats: bool) -> &mut TextEdit {
        if self.ensure_scope(scope).is_ok() {
            if beats {
                &mut self.beat_query
            } else {
                &mut self.session_query
            }
        } else {
            &mut self.stale_input
        }
    }
}

fn bounded_title(title: &str) -> String {
    let mut end = title.len().min(MAX_TITLE_BYTES);
    while !title.is_char_boundary(end) {
        end -= 1;
    }
    let mut s = title[..end].to_owned();
    if end < title.len() {
        s.push('…');
    }
    s
}
fn choice_title(title: &str, id: &str) -> String {
    let title = if title.trim().is_empty() {
        "(Untitled beat)"
    } else {
        title
    };
    format!("{} · {}", bounded_title(title), bounded_title(id))
}
fn title_matches(title: &str, id: &str, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    title.to_lowercase().contains(&query) || id.to_lowercase().contains(&query)
}
fn muted(label: impl Into<String>) -> El {
    text(label)
        .font(type_::LABEL)
        .color(hex("#a3b2b9").unwrap())
        .wrap()
}
fn button<S: 'static>(
    kit: &Kit,
    key: String,
    label: &str,
    active: bool,
    action: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(label)
        .variant(if active {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .on_press(action)
        .build(kit)
        .key(key)
}
fn input<S: 'static>(
    key: String,
    label: &str,
    value: &TextEdit,
    on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    text_input(value, type_::BODY)
        .key(key)
        .label(label)
        .placeholder(label, hex("#81949d").unwrap())
        .w_full()
        .min_w(0.)
        .min_h(31.)
        .padding(6.)
        .radius(4.)
        .single_line()
        .color(hex("#e8e3d8").unwrap())
        .fill(hex("#263239").unwrap())
        .border(1., hex("#52686e").unwrap())
        .max_len(MAX_SEARCH_CHARS)
        .on_edit(on_edit)
}
fn resolved_label(r: &ResolvedOrigin) -> String {
    let session = match &r.session_title {
        Some(title) => format!(
            "{}{}",
            title,
            if r.session_title_truncated { "…" } else { "" }
        ),
        None => format!("Unavailable session ({})", bounded_title(&r.session_id)),
    };
    let session = if r.session_archived {
        format!("{session} · archived")
    } else {
        session
    };
    if let Some(beat_id) = &r.beat_id {
        let beat = match &r.beat_title {
            Some(title) => format!(
                "{}{}",
                if title.trim().is_empty() {
                    "(Untitled beat)"
                } else {
                    title
                },
                if r.beat_title_truncated { "…" } else { "" }
            ),
            None => format!("Unavailable beat ({})", bounded_title(beat_id)),
        };
        format!("{session} / {beat}")
    } else {
        session
    }
}

/// This view changes only draft state. It never invokes host or publication.
/// Pass an inert fallback from an old ThreadEditor epoch through the lens.
pub(crate) fn origin_view<S: 'static>(
    draft: &OriginDraft,
    catalog: Option<&Arc<OriginCatalog>>,
    kit: &Kit,
    prefix: &str,
    lens: impl for<'a> Fn(&'a mut S) -> &'a mut OriginDraft + Clone + 'static,
) -> El {
    let mut panel=col().w_full().min_w(0.).gap(6.).padding(7.)
        .border(1.,hex("#52686e").unwrap()).radius(4.)
        .child(text("Historical origin link").font(rune::TextStyle::new(16.,600.)).color(hex("#e8e3d8").unwrap()))
        .child(muted("Optional GM-only session or exact beat. Written origin/source label and session history are independent."));
    let Some(inspection) = &draft.inspection else {
        return panel.child(muted(if draft.raw.as_ref().is_some_and(|v| !v.is_null()) {
            "Historical reference retained; compatible origin inspection unavailable."
        } else {
            "Origin selection requires a compatible host inspection."
        }));
    };
    panel = panel
        .child(muted(
            inspection
                .resolved
                .as_ref()
                .map_or("Accepted origin: none".into(), |r| {
                    format!("Accepted: {}", resolved_label(r))
                }),
        ))
        .child(muted(match &draft.choice {
            Choice::Unchanged => "Origin unchanged".into(),
            Choice::Clear => "Draft: clear origin (not applied)".into(),
            Choice::Set(reference) => {
                let session = catalog
                    .filter(|c| c.matches(&draft.scope))
                    .and_then(|c| c.session(reference.session_id()));
                let session_label = session.map_or_else(
                    || bounded_title(reference.session_id()),
                    |s| choice_title(&s.title, &s.id),
                );
                let beat = reference.beat_id().map_or("".into(), |id| {
                    let label = session
                        .and_then(|s| s.beats.iter().find(|b| b.id == id))
                        .map_or_else(|| bounded_title(id), |b| choice_title(&b.title, &b.id));
                    format!(" / {label}")
                });
                format!("Draft: {session_label}{beat} (not applied)")
            }
        }));
    let scope = draft.scope.clone();
    let bound = lens.clone();
    if draft.effective().is_some() {
        let clear_scope = scope.clone();
        panel = panel.child(button(
            kit,
            format!("{prefix}-clear"),
            "Clear origin",
            false,
            move |s| {
                let _ = bound(s).clear(&clear_scope);
            },
        ));
    }
    if draft.is_dirty() {
        let bound = lens.clone();
        let reset_scope = scope.clone();
        panel = panel.child(button(
            kit,
            format!("{prefix}-restore"),
            "Restore accepted origin",
            false,
            move |s| {
                let editor = bound(s);
                if editor.ensure_scope(&reset_scope).is_ok() {
                    editor.discard();
                }
            },
        ));
    }
    let Some(catalog) = catalog.filter(|c| c.matches(&scope)) else {
        return panel.child(muted(
            "Active session choices unavailable at this revision.",
        ));
    };
    let query_scope = scope.clone();
    let bound = lens.clone();
    panel = panel.child(input(
        format!("{prefix}-session-search"),
        "Find a session",
        &draft.session_query,
        move |s| bound(s).input(&query_scope, false),
    ));
    let mut matches = catalog
        .sessions
        .iter()
        .enumerate()
        .filter(|(_, s)| title_matches(&s.title, &s.id, &draft.session_query.text));
    let mut list = col().w_full().min_w(0.).gap(3.);
    for (index, session) in matches.by_ref().take(MAX_VISIBLE) {
        let id = session.id.clone();
        let bound = lens.clone();
        let catalog = Arc::clone(catalog);
        let scope = scope.clone();
        list = list.child(button(
            kit,
            format!("{prefix}-browse-{index}"),
            &choice_title(&session.title, &session.id),
            draft.browse_session.as_ref() == Some(&session.id),
            move |s| {
                let _ = bound(s).browse(&scope, &catalog, &id);
            },
        ));
    }
    if matches.next().is_some() {
        list = list.child(muted("More sessions match; narrow your search."));
    }
    panel = panel.child(list);
    let Some(session) = draft
        .browse_session
        .as_deref()
        .and_then(|id| catalog.session(id))
    else {
        return panel;
    };
    let session_ref = OriginRef::Session {
        session_id: session.id.clone(),
    };
    let bound = lens.clone();
    let catalog_c = Arc::clone(catalog);
    let select_scope = scope.clone();
    panel = panel.child(button(
        kit,
        format!("{prefix}-link-session"),
        "Link selected session",
        draft.effective() == Some(&session_ref),
        move |s| {
            let _ = bound(s).set(&select_scope, &catalog_c, session_ref.clone());
        },
    ));
    let query_scope = scope.clone();
    let bound = lens.clone();
    panel = panel.child(input(
        format!("{prefix}-beat-search"),
        "Find a beat in this session",
        &draft.beat_query,
        move |s| bound(s).input(&query_scope, true),
    ));
    let mut beats = session
        .beats
        .iter()
        .enumerate()
        .filter(|(_, b)| title_matches(&b.title, &b.id, &draft.beat_query.text));
    let mut list = col().w_full().gap(3.);
    for (index, beat) in beats.by_ref().take(MAX_VISIBLE) {
        let reference = OriginRef::Beat {
            session_id: session.id.clone(),
            beat_id: beat.id.clone(),
        };
        let bound = lens.clone();
        let catalog = Arc::clone(catalog);
        let scope = scope.clone();
        list = list.child(button(
            kit,
            format!("{prefix}-link-beat-{index}"),
            &choice_title(&beat.title, &beat.id),
            draft.effective() == Some(&reference),
            move |s| {
                let _ = bound(s).set(&scope, &catalog, reference.clone());
            },
        ));
    }
    if beats.next().is_some() {
        list = list.child(muted("More beats match; narrow your search."));
    }
    panel
        .child(row().child(muted("Select a beat to set a draft link.")))
        .child(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};
    use serde_json::json;
    fn scope() -> OriginScope {
        OriginScope {
            campaign_id: "campaign".into(),
            thread_id: "thread".into(),
            revision: 7,
            epoch: 1,
        }
    }
    fn catalog() -> Arc<OriginCatalog> {
        Arc::new(
            OriginCatalog::new(
                "campaign".into(),
                7,
                vec![
                    SessionChoice {
                        id: "first".into(),
                        title: "First session".into(),
                        beats: vec![
                            BeatChoice {
                                id: "same".into(),
                                title: "First beat".into(),
                            },
                            BeatChoice {
                                id: "untitled".into(),
                                title: "".into(),
                            },
                        ],
                    },
                    SessionChoice {
                        id: "second".into(),
                        title: "Second session".into(),
                        beats: vec![BeatChoice {
                            id: "same".into(),
                            title: "Second beat".into(),
                        }],
                    },
                ],
            )
            .unwrap(),
        )
    }
    fn empty_inspection() -> OriginInspection {
        serde_json::from_value(
            json!({"revision":7,"threadId":"thread","originRef":null,"resolved":null}),
        )
        .unwrap()
    }
    fn missing_inspection() -> OriginInspection {
        serde_json::from_value(json!({
            "revision":7,"threadId":"thread","originRef":{"kind":"beat","sessionId":"missing","beatId":"same"},
            "resolved":{"sessionId":"missing","sessionTitle":null,"sessionTitleTruncated":false,"sessionAvailable":false,"sessionArchived":false,
                "beatId":"same","beatTitle":null,"beatTitleTruncated":false,"beatAvailable":false}
        })).unwrap()
    }

    #[test]
    fn preserves_omitted_null_unknown_and_historical_unavailable_on_unrelated_edit() {
        let omitted = json!({"id":"thread","title":"Thread","origin":"written","sourceLabel":"source","other":{"keep":[1,null]}});
        let mut explicit = omitted.clone();
        explicit["originRef"] = Value::Null;
        let mut unknown = omitted.clone();
        unknown["originRef"] = json!({"kind":"future","opaque":{"keep":true}});
        let mut historical = omitted.clone();
        historical["originRef"] = json!({"kind":"beat","sessionId":"missing","beatId":"same"});
        for raw in [
            omitted.clone(),
            explicit.clone(),
            unknown.clone(),
            historical.clone(),
        ] {
            let mut draft = OriginDraft::new(scope(), &raw).unwrap();
            if raw == historical {
                draft.install_inspection(missing_inspection()).unwrap();
            }
            if raw == explicit {
                draft.install_inspection(empty_inspection()).unwrap();
            }
            let mut candidate = raw.clone();
            candidate["title"] = json!("New title");
            draft.patch(&mut candidate).unwrap();
            assert_eq!(candidate.get("originRef"), raw.get("originRef"));
            assert_eq!(candidate["other"], raw["other"]);
            assert_eq!(candidate["origin"], "written");
            draft.normalize_expected_ack(&mut candidate);
            if raw.get("originRef").is_some_and(Value::is_null) {
                assert!(candidate.get("originRef").is_none());
            } else {
                assert_eq!(candidate.get("originRef"), raw.get("originRef"));
            }
        }
        let mut draft = OriginDraft::new(scope(), &omitted).unwrap();
        draft.install_inspection(empty_inspection()).unwrap();
        let mut candidate = omitted.clone();
        draft.patch(&mut candidate).unwrap();
        assert!(candidate.get("originRef").is_none());
        draft.normalize_expected_ack(&mut candidate);
        assert!(candidate.get("originRef").is_none());
        draft.clear(&scope()).unwrap();
        assert!(!draft.is_dirty());
    }
    #[test]
    fn compound_expected_ack_handles_old_omission_and_exact_revision() {
        let raw = json!({"id":"thread","title":"Thread","written":"private"});
        let mut draft = OriginDraft::new(scope(), &raw).unwrap();
        let (rev, ack) = draft.expected_ack(&raw, &raw).unwrap();
        assert_eq!(rev, 7);
        assert!(ack.get("originRef").is_none());
        draft.install_inspection(empty_inspection()).unwrap();
        let (rev, ack) = draft.expected_ack(&raw, &raw).unwrap();
        assert_eq!(rev, 7);
        assert!(ack.get("originRef").is_none());
        draft.browse(&scope(), &catalog(), "second").unwrap();
        draft
            .set(
                &scope(),
                &catalog(),
                OriginRef::Beat {
                    session_id: "second".into(),
                    beat_id: "same".into(),
                },
            )
            .unwrap();
        let mut submitted = raw.clone();
        submitted["title"] = json!(" Revised ");
        draft.patch(&mut submitted).unwrap();
        let (rev, expected) = draft.expected_ack(&raw, &submitted).unwrap();
        assert_eq!(rev, 8);
        assert_eq!(expected["title"], "Revised");
        assert_eq!(
            expected["originRef"],
            json!({"kind":"beat","sessionId":"second","beatId":"same"})
        );
        assert_eq!(expected["written"], "private");
        assert!(draft.expected_ack(&raw, &raw).is_err());
        let historical = json!({"id":"thread","title":"Thread","originRef":{"kind":"beat","sessionId":"missing","beatId":"same"},"written":"private"});
        let mut clearing = OriginDraft::new(scope(), &historical).unwrap();
        clearing.install_inspection(missing_inspection()).unwrap();
        clearing.clear(&scope()).unwrap();
        let mut submitted = historical.clone();
        clearing.patch(&mut submitted).unwrap();
        assert_eq!(submitted.get("originRef"), Some(&Value::Null));
        let (rev, ack) = clearing.expected_ack(&historical, &submitted).unwrap();
        assert_eq!(rev, 8);
        assert!(ack.get("originRef").is_none());
        assert_eq!(ack["written"], "private");
        let mut inert = OriginDraft::inert();
        assert!(inert.clear(&scope()).is_err());
    }
    #[test]
    fn exact_composite_set_clear_discard_and_stale_scope() {
        let raw = json!({"id":"thread","originRef":{"kind":"beat","sessionId":"missing","beatId":"same"}});
        let mut draft = OriginDraft::new(scope(), &raw).unwrap();
        assert!(
            draft
                .set(
                    &scope(),
                    &catalog(),
                    OriginRef::Session {
                        session_id: "first".into()
                    }
                )
                .is_err()
        );
        draft.install_inspection(missing_inspection()).unwrap();
        assert!(!draft.is_dirty());
        draft.browse(&scope(), &catalog(), "first").unwrap();
        assert!(!draft.is_dirty());
        let first = OriginRef::Beat {
            session_id: "first".into(),
            beat_id: "same".into(),
        };
        let second = OriginRef::Beat {
            session_id: "second".into(),
            beat_id: "same".into(),
        };
        assert!(draft.set(&scope(), &catalog(), second.clone()).is_err());
        draft.set(&scope(), &catalog(), first).unwrap();
        let mut candidate = raw.clone();
        draft.patch(&mut candidate).unwrap();
        assert_eq!(
            candidate["originRef"],
            json!({"kind":"beat","sessionId":"first","beatId":"same"})
        );
        assert!(draft.is_dirty());
        draft.browse(&scope(), &catalog(), "second").unwrap();
        draft.set(&scope(), &catalog(), second).unwrap();
        let mut candidate = raw.clone();
        draft.patch(&mut candidate).unwrap();
        assert_eq!(candidate["originRef"]["sessionId"], "second");
        let mut stale = scope();
        stale.epoch += 1;
        assert!(draft.clear(&stale).is_err());
        assert!(draft.is_dirty());
        draft.clear(&scope()).unwrap();
        let mut candidate = raw.clone();
        draft.patch(&mut candidate).unwrap();
        assert_eq!(candidate.get("originRef"), Some(&Value::Null));
        draft.discard();
        let mut candidate = raw.clone();
        draft.patch(&mut candidate).unwrap();
        assert_eq!(candidate, raw);
    }
    #[test]
    fn strict_inspection_requires_null_keys_exact_identity_and_consistent_resolution() {
        for invalid in [
            json!({"revision":7,"threadId":"thread","resolved":null}),
            json!({"revision":7,"threadId":"thread","originRef":null}),
            json!({"revision":7,"threadId":"thread","originRef":null,"resolved":null,"other":"private"}),
            json!({"revision":7,"threadId":"thread","originRef":{"kind":"session","sessionId":"s","beatId":"bad"},"resolved":null}),
        ] {
            assert!(serde_json::from_value::<OriginInspection>(invalid).is_err());
        }
        let raw = json!({"id":"thread","originRef":{"kind":"beat","sessionId":"missing","beatId":"same"}});
        let mut draft = OriginDraft::new(scope(), &raw).unwrap();
        let mut bad = missing_inspection();
        bad.resolved.as_mut().unwrap().session_id = "different".into();
        assert!(draft.install_inspection(bad).is_err());
        let mut bad = missing_inspection();
        bad.resolved.as_mut().unwrap().beat_available = Some(true);
        assert!(draft.install_inspection(bad).is_err());
        let mut stale = missing_inspection();
        stale.revision += 1;
        assert!(draft.install_inspection(stale).is_err());
        draft.install_inspection(missing_inspection()).unwrap();
        assert!(
            resolved_label(
                draft
                    .inspection
                    .as_ref()
                    .unwrap()
                    .resolved
                    .as_ref()
                    .unwrap()
            )
            .contains("Unavailable beat")
        );
        let mut archived = missing_inspection();
        let r = archived.resolved.as_mut().unwrap();
        r.session_available = true;
        r.session_archived = true;
        r.session_title = Some("Archived".into());
        r.beat_available = Some(true);
        r.beat_title = Some("".into());
        draft.install_inspection(archived).unwrap();
        let info = resolved_label(
            draft
                .inspection
                .as_ref()
                .unwrap()
                .resolved
                .as_ref()
                .unwrap(),
        );
        assert!(info.contains("archived") && info.contains("Untitled"));
        let mut oversized = missing_inspection();
        let r = oversized.resolved.as_mut().unwrap();
        r.session_available = true;
        r.session_title = Some("é".repeat(257));
        assert!(draft.install_inspection(oversized).is_err());
    }
    struct Fixture {
        draft: OriginDraft,
        catalog: Arc<OriginCatalog>,
    }
    fn fixture() -> Fixture {
        let raw = json!({"id":"thread","originRef":null});
        let mut draft = OriginDraft::new(scope(), &raw).unwrap();
        draft.install_inspection(empty_inspection()).unwrap();
        Fixture {
            draft,
            catalog: catalog(),
        }
    }
    fn view(s: &Fixture, _: &mut Cx<Fixture>) -> El {
        origin_view(
            &s.draft,
            Some(&s.catalog),
            &Kit::neutral(true),
            "origin",
            |s: &mut Fixture| &mut s.draft,
        )
    }
    fn settle(rt: &mut Runtime<Fixture>) {
        for _ in 0..300 {
            if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                return;
            }
        }
        panic!("origin selector did not settle");
    }
    fn tap(rt: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }
    #[test]
    fn real_rune_selector_browsing_is_read_only_until_explicit_beat_choice() {
        let mut rt = Runtime::new(fixture(), view, (800., 800.), Env::new(true, 1.));
        settle(&mut rt);
        tap(&mut rt, "origin-browse-0");
        assert!(!rt.state.draft.is_dirty());
        tap(&mut rt, "origin-browse-1");
        assert!(!rt.state.draft.is_dirty());
        tap(&mut rt, "origin-link-beat-0");
        assert!(rt.state.draft.is_dirty());
        let mut candidate = json!({"id":"thread","originRef":null,"title":"same combined draft","notes":{"unknown":true}});
        rt.state.draft.patch(&mut candidate).unwrap();
        assert_eq!(
            candidate["originRef"],
            json!({"kind":"beat","sessionId":"second","beatId":"same"})
        );
        assert_eq!(candidate["notes"], json!({"unknown":true}));
        tap(&mut rt, "origin-restore");
        assert!(!rt.state.draft.is_dirty());
        tap(&mut rt, "origin-browse-1");
        tap(&mut rt, "origin-link-beat-0");
        tap(&mut rt, "origin-clear");
        assert!(!rt.state.draft.is_dirty()); // old link was null
    }
}
