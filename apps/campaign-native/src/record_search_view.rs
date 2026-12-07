//! Bounded, GM-only native record search. This module owns local search text,
//! filters, validated read-only results and guarded navigation intents. It
//! never calls the host, edits a record or publishes anything to Presenter.

use crate::record_lifecycle_view::{LifecycleKind, RecordStatus, RecordTarget};
use rune::{El, InputBudget, TextEdit, TextStyle, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_QUERY_BYTES: usize = 512;
const MAX_TERMS: usize = 32;
const MAX_PAGE_SIZE: usize = 256;
const MAX_PAGE_BYTES: usize = 1024 * 1024;
const MAX_DISPLAY_BYTES: usize = 512;
const PAGE_LIMIT: usize = 100;
const MAX_PREVIOUS_OFFSETS: usize = 4096;
const MAX_VISITED_IDENTITIES: usize = 65_536;
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

fn epoch() -> u64 {
    NEXT_EPOCH.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SearchScope {
    #[default]
    Active,
    Archived,
    All,
}
impl SearchScope {
    fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Archived => "Archived",
            Self::All => "All",
        }
    }
    fn includes(self, status: RecordStatus) -> bool {
        match self {
            Self::Active => status == RecordStatus::Active,
            Self::Archived => status == RecordStatus::Archived,
            Self::All => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SearchQuery {
    pub query: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<LifecycleKind>,
    pub scope: SearchScope,
    pub offset: usize,
    pub limit: usize,
}
impl SearchQuery {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.query.len() > MAX_QUERY_BYTES {
            return Err(format!(
                "Search query must not exceed {MAX_QUERY_BYTES} UTF-8 bytes."
            ));
        }
        if self.query.split_whitespace().count() > MAX_TERMS {
            return Err(format!("Search query must not exceed {MAX_TERMS} terms."));
        }
        if !(1..=MAX_PAGE_SIZE).contains(&self.limit) {
            return Err("Search page limit is out of range.".into());
        }
        Ok(())
    }

    fn same_filter(&self, other: &Self) -> bool {
        self.query == other.query
            && self.kind == other.kind
            && self.scope == other.scope
            && self.limit == other.limit
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SearchHit {
    pub target: RecordTarget,
    pub name: String,
    pub name_truncated: bool,
    pub status: RecordStatus,
    pub location_path: Option<String>,
    pub location_path_truncated: bool,
}

impl SearchHit {
    fn validate(&self, query: &SearchQuery) -> Result<(), String> {
        RecordTarget::new(self.target.kind, &self.target.id)?;
        if self.name.is_empty()
            || self.name.len() > MAX_DISPLAY_BYTES
            || query.kind.is_some_and(|kind| kind != self.target.kind)
            || !query.scope.includes(self.status)
        {
            return Err("Search result is malformed or outside the requested filters.".into());
        }
        match (&self.location_path, self.target.kind) {
            (Some(path), LifecycleKind::Location)
                if path.len() <= MAX_DISPLAY_BYTES
                    && (!path.is_empty() || !self.location_path_truncated) =>
            {
                Ok(())
            }
            (None, kind) if kind != LifecycleKind::Location && !self.location_path_truncated => {
                Ok(())
            }
            _ => Err("Invalid search location ancestry summary.".into()),
        }
    }

    pub(crate) fn display_name(&self) -> String {
        if self.name_truncated {
            format!("{}…", self.name)
        } else {
            self.name.clone()
        }
    }

    pub(crate) fn display_path(&self) -> Option<String> {
        self.location_path.as_ref().map(|path| {
            if path.is_empty() {
                "Root location".into()
            } else if self.location_path_truncated {
                format!("{path}…")
            } else {
                path.clone()
            }
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SearchPage {
    pub revision: u64,
    pub offset: usize,
    pub limit: usize,
    pub total: usize,
    pub next_offset: Option<usize>,
    pub records: Vec<SearchHit>,
}
impl SearchPage {
    pub(crate) fn validate(&self, query: &SearchQuery, revision: u64) -> Result<(), String> {
        query.validate()?;
        if self.revision != revision
            || self.offset != query.offset
            || self.limit != query.limit
            || self.records.len() > query.limit
        {
            return Err("Search page belongs to a different request or revision.".into());
        }
        if serde_json::to_vec(self)
            .map_err(|error| error.to_string())?
            .len()
            > MAX_PAGE_BYTES
        {
            return Err("Search response exceeds the page byte budget.".into());
        }
        let next = self.offset.saturating_add(self.records.len());
        if (!self.records.is_empty() && next > self.total)
            || self.next_offset != (next < self.total).then_some(next)
            || self.next_offset.is_some_and(|offset| offset <= self.offset)
        {
            return Err("Search page returned an invalid or nonadvancing continuation.".into());
        }
        let mut identities = HashSet::new();
        for record in &self.records {
            record.validate(query)?;
            if !identities.insert(&record.target) {
                return Err("Search page contains duplicate record identities.".into());
            }
        }
        Ok(())
    }
}

fn identity_fingerprint(target: &RecordTarget) -> Result<[u8; 32], String> {
    Ok(Sha256::digest(serde_json::to_vec(target).map_err(|e| e.to_string())?).into())
}
fn page_fingerprint(page: &SearchPage) -> Result<[u8; 32], String> {
    let bytes = serde_json::to_vec(page).map_err(|e| e.to_string())?;
    Ok(Sha256::digest(bytes).into())
}

/// Host generation remains the integrating worker's guard. Never reuse a
/// SearchPanel across a host replacement even if campaign ID/revision coincide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SearchContext {
    pub campaign_id: String,
    pub revision: u64,
}
impl SearchContext {
    pub(crate) fn new(campaign_id: impl Into<String>, revision: u64) -> Result<Self, String> {
        let campaign_id = campaign_id.into();
        if campaign_id.is_empty() {
            return Err("Open a campaign before searching.".into());
        }
        Ok(Self {
            campaign_id,
            revision,
        })
    }
}

/// Immutable local request; only query/kind/scope/offset/limit are sent on
/// the wire. Campaign identity and ticket bind local acceptance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SearchCommand {
    pub context: SearchContext,
    pub query: SearchQuery,
    ticket: u64,
    transition: Transition,
}
impl SearchCommand {
    pub(crate) fn method(&self) -> &'static str {
        "record.search"
    }
    pub(crate) fn params(&self) -> Value {
        json!(self.query)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SearchIntent {
    Query(SearchCommand),
    Open {
        context: SearchContext,
        target: RecordTarget,
        status: RecordStatus,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Transition {
    Fresh,
    First,
    Previous,
    Next,
}

#[derive(Clone, Debug)]
enum Gesture {
    Kind(Option<LifecycleKind>),
    Scope(SearchScope),
    Submit(SearchQuery),
    Page(SearchQuery),
    Focus {
        query: SearchQuery,
        target: RecordTarget,
        status: RecordStatus,
    },
    Open {
        query: SearchQuery,
        target: RecordTarget,
        status: RecordStatus,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct SearchEvent {
    context: SearchContext,
    generation: u64,
    gesture: Gesture,
}

struct AcceptedPage {
    query: SearchQuery,
    page: SearchPage,
}

struct PriorPage {
    offset: usize,
    fingerprint: [u8; 32],
    identities: Vec<[u8; 32]>,
}
pub(crate) struct SearchPanel {
    context: SearchContext,
    query: TextEdit,
    kind: Option<LifecycleKind>,
    scope: SearchScope,
    generation: u64,
    pending: Option<SearchCommand>,
    accepted: Option<AcceptedPage>,
    previous: Vec<PriorPage>,
    visited: HashSet<[u8; 32]>,
    stale_input: TextEdit,
    notice: Option<String>,
}
impl SearchPanel {
    pub(crate) fn new(context: SearchContext) -> Self {
        Self {
            context,
            query: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_QUERY_BYTES)),
            kind: None,
            scope: SearchScope::Active,
            generation: epoch(),
            pending: None,
            accepted: None,
            previous: Vec::new(),
            visited: HashSet::new(),
            stale_input: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_QUERY_BYTES)),
            notice: None,
        }
    }

    pub(crate) fn context(&self) -> &SearchContext {
        &self.context
    }
    pub(crate) fn pending(&self) -> Option<&SearchCommand> {
        self.pending.as_ref()
    }
    #[cfg(test)]
    pub(crate) fn page(&self) -> Option<&SearchPage> {
        if self.pending.is_some() {
            return None;
        }
        self.current_page().map(|accepted| &accepted.page)
    }

    /// Refresh on accepted authoring revision. Pagination is not a snapshot
    /// lock; invalidate previous results, retain local text for an explicit
    /// new search. A different campaign must never inherit its search text.
    pub(crate) fn sync_context(&mut self, context: SearchContext) {
        if self.context == context {
            return;
        }
        if self.context.campaign_id != context.campaign_id {
            *self = Self::new(context);
            return;
        }
        self.context = context;
        self.pending = None;
        self.accepted = None;
        self.clear_history();
        self.generation = epoch();
        self.notice = Some("Campaign changed. Search again for current results.".into());
    }

    fn clear_history(&mut self) {
        self.previous.clear();
        self.visited.clear();
    }

    fn draft_query(&self) -> SearchQuery {
        SearchQuery {
            query: self.query.text.clone(),
            kind: self.kind,
            scope: self.scope,
            offset: 0,
            limit: PAGE_LIMIT,
        }
    }

    fn can_advance(&self, accepted: &AcceptedPage) -> bool {
        self.previous.len() < MAX_PREVIOUS_OFFSETS
            && self
                .visited
                .len()
                .saturating_add(accepted.page.records.len())
                .saturating_add(accepted.query.limit)
                <= MAX_VISITED_IDENTITIES
    }

    fn current_page(&self) -> Option<&AcceptedPage> {
        if self.query.is_composing() {
            return None;
        }
        let accepted = self.accepted.as_ref()?;
        accepted
            .query
            .same_filter(&self.draft_query())
            .then_some(accepted)
    }

    fn event(&self, gesture: Gesture) -> SearchEvent {
        SearchEvent {
            context: self.context.clone(),
            generation: self.generation,
            gesture,
        }
    }

    pub(crate) fn input_for(&mut self, generation: u64) -> &mut TextEdit {
        if generation == self.generation && self.pending.is_none() {
            &mut self.query
        } else {
            // A retained event from another campaign, old filter, or a
            // pending search cannot mutate the current query text.
            &mut self.stale_input
        }
    }

    pub(crate) fn stale_input(&mut self) -> &mut TextEdit {
        &mut self.stale_input
    }

    /// Mutation-free admission. Search is explicit (not a host call per
    /// keystroke); external dirty/busy state remains the owner's guard.
    pub(crate) fn begin(
        &mut self,
        event: SearchEvent,
        current: &SearchContext,
        dirty_or_busy: bool,
    ) -> Result<Option<SearchIntent>, String> {
        if event.context != self.context
            || event.generation != self.generation
            || current != &self.context
        {
            return Err("Search control is stale. Refresh the campaign context first.".into());
        }
        if dirty_or_busy || self.pending.is_some() || self.query.is_composing() {
            return Err(
                "Finish current edits or wait for host work before searching or opening a result."
                    .into(),
            );
        }
        match event.gesture {
            Gesture::Kind(kind) => {
                if self.kind != kind {
                    self.kind = kind;
                    self.accepted = None;
                    self.clear_history();
                    self.notice = None;
                    self.generation = epoch();
                }
                Ok(None)
            }
            Gesture::Scope(scope) => {
                if self.scope != scope {
                    self.scope = scope;
                    self.accepted = None;
                    self.clear_history();
                    self.notice = None;
                    self.generation = epoch();
                }
                Ok(None)
            }
            Gesture::Submit(query) => {
                if query != self.draft_query() {
                    return Err("Search text or filters changed. Submit again.".into());
                }
                self.submit(query, Transition::Fresh)
                    .map(|command| Some(SearchIntent::Query(command)))
            }
            Gesture::Page(query) => {
                let accepted = self
                    .current_page()
                    .ok_or("Search text or filters changed; start a new search.")?;
                let transition = if self
                    .previous
                    .last()
                    .is_some_and(|p| p.offset == query.offset)
                {
                    Transition::Previous
                } else if query.offset == 0 && accepted.page.offset > 0 {
                    Transition::First
                } else if accepted.page.next_offset == Some(query.offset) {
                    Transition::Next
                } else {
                    return Err("Search page request is stale or not a valid continuation.".into());
                };
                if !query.same_filter(&accepted.query) {
                    return Err("Search text or filters changed; start a new search.".into());
                }
                if transition == Transition::Next && !self.can_advance(accepted) {
                    return Err(
                        "Search browsing budget reached; use First page or narrow the filters."
                            .into(),
                    );
                }
                self.submit(query, transition)
                    .map(|command| Some(SearchIntent::Query(command)))
            }
            gesture @ (Gesture::Open { .. } | Gesture::Focus { .. }) => {
                let (query, target, status, open) = match gesture {
                    Gesture::Open {
                        query,
                        target,
                        status,
                    } => (query, target, status, true),
                    Gesture::Focus {
                        query,
                        target,
                        status,
                    } => (query, target, status, false),
                    _ => unreachable!(),
                };
                let accepted = self
                    .current_page()
                    .ok_or("Search results are stale; search again.")?;
                if query != accepted.query
                    || !accepted
                        .page
                        .records
                        .iter()
                        .any(|result| result.target == target && result.status == status)
                {
                    return Err("Record is not on the current search page.".into());
                }
                Ok(open.then(|| SearchIntent::Open {
                    context: self.context.clone(),
                    target,
                    status,
                }))
            }
        }
    }

    fn submit(
        &mut self,
        query: SearchQuery,
        transition: Transition,
    ) -> Result<SearchCommand, String> {
        query.validate()?;
        let command = SearchCommand {
            context: self.context.clone(),
            query,
            ticket: epoch(),
            transition,
        };
        self.pending = Some(command.clone());
        self.notice = None;
        self.generation = epoch();
        Ok(command)
    }

    pub(crate) fn accept(
        &mut self,
        command: &SearchCommand,
        current: &SearchContext,
        page: SearchPage,
    ) -> Result<(), String> {
        if self.pending.as_ref() != Some(command)
            || current != &self.context
            || &command.context != current
            || !command.query.same_filter(&self.draft_query())
            || self.query.is_composing()
        {
            return Err(
                "Search reply is stale. Restart against the current campaign revision.".into(),
            );
        }
        page.validate(&command.query, current.revision)?;
        match command.transition {
            Transition::Fresh => self.clear_history(),
            transition => {
                let old = self
                    .current_page()
                    .ok_or("Accepted previous search page unavailable.")?;
                if page.total != old.page.total {
                    return Err("Search total changed without a new campaign revision.".into());
                }
                match transition {
                    Transition::First => {
                        if let Some(prior) = self.previous.iter().find(|p| p.offset == 0)
                            && prior.fingerprint != page_fingerprint(&page)?
                        {
                            return Err("First search page changed without a new revision.".into());
                        }
                        self.clear_history();
                    }
                    Transition::Previous => {
                        let prior = self
                            .previous
                            .last()
                            .ok_or("Previous search page unavailable.")?;
                        if prior.offset != page.offset
                            || prior.fingerprint != page_fingerprint(&page)?
                            || page.next_offset != Some(old.page.offset)
                        {
                            return Err("Previous search page does not match its exact accepted identity and continuation.".into());
                        }
                        if let Some(prior) = self.previous.pop() {
                            for id in prior.identities {
                                self.visited.remove(&id);
                            }
                        }
                    }
                    Transition::Next => {
                        let incoming = page
                            .records
                            .iter()
                            .map(|h| identity_fingerprint(&h.target))
                            .collect::<Result<Vec<_>, _>>()?;
                        let current = old
                            .page
                            .records
                            .iter()
                            .map(|h| identity_fingerprint(&h.target))
                            .collect::<Result<Vec<_>, _>>()?;
                        let current_set: HashSet<_> = current.iter().copied().collect();
                        if old.page.next_offset != Some(page.offset)
                            || incoming
                                .iter()
                                .any(|id| self.visited.contains(id) || current_set.contains(id))
                            || self.previous.len() >= MAX_PREVIOUS_OFFSETS
                            || self.visited.len() + current.len() + incoming.len()
                                > MAX_VISITED_IDENTITIES
                        {
                            return Err("Search continuation changed, repeated an earlier identity, or exceeded the browse budget.".into());
                        }
                        let prior = PriorPage {
                            offset: old.page.offset,
                            fingerprint: page_fingerprint(&old.page)?,
                            identities: current,
                        };
                        self.visited.extend(prior.identities.iter().copied());
                        self.previous.push(prior);
                    }
                    Transition::Fresh => unreachable!(),
                }
            }
        }
        self.accepted = Some(AcceptedPage {
            query: command.query.clone(),
            page,
        });
        self.pending = None;
        self.notice = None;
        self.generation = epoch();
        Ok(())
    }

    /// Read-only rejection never retries automatically. Retain the draft and
    /// any still-valid prior page; the owner can explicitly search again.
    pub(crate) fn rejected(
        &mut self,
        command: &SearchCommand,
        message: &str,
    ) -> Result<(), String> {
        if self.pending.as_ref() != Some(command) {
            return Err("Search rejection is stale.".into());
        }
        self.pending = None;
        self.notice = Some(message.chars().take(512).collect());
        self.generation = epoch();
        Ok(())
    }
}

fn tint(value: &str) -> rune::Color {
    hex(value).expect("static search tint")
}
fn muted(message: impl Into<String>) -> El {
    text(message)
        .font(TextStyle::new(13., 400.))
        .color(tint("#a3b2b9"))
        .wrap()
}
fn heading(message: impl Into<String>) -> El {
    text(message)
        .font(TextStyle::new(17., 600.))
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

/// GM directory pane only; opening a result emits an exact typed intent for
/// the normal workspace navigation/dirty guard, including archived status.
/// The integrating editor must obtain authoritative lifecycle status before
/// permitting edits (search alone never grants edit permission).
pub(crate) fn record_search_view<S: 'static>(
    panel: &SearchPanel,
    kit: &Kit,
    prefix: &str,
    current: &SearchContext,
    dirty_or_busy: bool,
    lens: impl for<'a> Fn(&'a mut S, u64) -> &'a mut TextEdit + 'static,
    dispatch: impl Fn(&mut S, SearchEvent) -> bool + 'static,
) -> El {
    let dispatch = Rc::new(dispatch);
    let enabled = current == panel.context()
        && panel.pending().is_none()
        && !dirty_or_busy
        && !panel.query.is_composing();
    let control = |suffix: &str, label: &str, primary: bool, enabled: bool, gesture: Gesture| {
        let dispatch = dispatch.clone();
        let event = panel.event(gesture);
        button(
            kit,
            format!("{prefix}-{suffix}"),
            label,
            primary,
            enabled,
            move |state| {
                dispatch(state, event.clone());
            },
        )
    };
    let query = panel.draft_query();
    let mut view=col().key(format!("{prefix}-search")).w_full().h_full().min_h(0.).min_w(0.).gap(8.).padding(10.)
        .child(heading("Find campaign records").key(format!("{prefix}-heading")))
        .child(muted("Search names, titles and location ancestry. Notes and private content are not searched.").key(format!("{prefix}-help")))
        .child(muted("Query").key(format!("{prefix}-query-label")));
    if current == panel.context() && panel.pending().is_none() {
        let generation = panel.generation;
        view = view.child(
            text_input(&panel.query, TextStyle::new(14., 400.))
                .key(format!("{prefix}-query"))
                .label("Search query")
                .placeholder("Name, title, or location path", tint("#81949d"))
                .single_line()
                .w_full()
                .min_w(0.)
                .min_h(32.)
                .padding(8.)
                .radius(6.)
                .fill(tint("#263239"))
                .border(1., tint("#677b80"))
                .color(tint("#eee7da"))
                .max_len(MAX_QUERY_BYTES)
                .on_edit(move |state: &mut S| lens(state, generation)),
        );
    } else {
        view = view
            .child(muted(format!("Query: {}", query.query)).key(format!("{prefix}-query-frozen")));
    }
    let query_error = query.validate().err();
    if let Some(error) = &query_error {
        view = view.child(muted(error).key(format!("{prefix}-query-budget")));
    } else {
        view = view.child(
            muted(format!(
                "{} / {MAX_QUERY_BYTES} bytes · {} / {MAX_TERMS} terms",
                query.query.len(),
                query.query.split_whitespace().count()
            ))
            .key(format!("{prefix}-query-budget")),
        );
    }
    let mut scopes = row().key(format!("{prefix}-scopes")).gap(5.).scroll_x();
    for (key, scope) in [
        ("scope-active", SearchScope::Active),
        ("scope-archived", SearchScope::Archived),
        ("scope-all", SearchScope::All),
    ] {
        scopes = scopes.child(control(
            key,
            scope.label(),
            query.scope == scope,
            enabled && query.scope != scope,
            Gesture::Scope(scope),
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
            Gesture::Kind(None),
        ));
    for (index, kind) in LifecycleKind::ALL.into_iter().enumerate() {
        kinds = kinds.child(control(
            &format!("kind-{index}"),
            kind.label(),
            query.kind == Some(kind),
            enabled && query.kind != Some(kind),
            Gesture::Kind(Some(kind)),
        ));
    }
    view = view.child(scopes).child(kinds).child(control(
        "submit",
        "Search",
        true,
        enabled && query_error.is_none(),
        Gesture::Submit(query),
    ));
    if let Some(notice) = &panel.notice {
        view = view.child(muted(notice).key(format!("{prefix}-notice")));
    }
    if panel.pending().is_some() {
        return view.child(muted("Searching campaign records…").key(format!("{prefix}-loading")));
    }
    if current != panel.context() {
        return view.child(
            muted("Campaign context changed. Refresh search.").key(format!("{prefix}-stale")),
        );
    }
    let Some(accepted) = panel.current_page() else {
        return view.child(
            muted("Enter terms or choose filters, then Search. Empty terms list matching records.")
                .key(format!("{prefix}-prompt")),
        );
    };
    view = view.child(
        muted(format!(
            "{} result(s) · offset {} · showing {}–{}",
            accepted.page.total,
            accepted.page.offset,
            if accepted.page.records.is_empty() {
                0
            } else {
                accepted.page.offset + 1
            },
            accepted.page.offset + accepted.page.records.len()
        ))
        .key(format!("{prefix}-count")),
    );
    if accepted.page.records.is_empty() {
        view = view.child(muted("No matching records.").key(format!("{prefix}-empty")));
    }
    if dirty_or_busy {
        view = view.child(
            muted("Finish current edits or wait for host work to open a result.")
                .key(format!("{prefix}-busy")),
        );
    }
    let pager = |suffix: &str| {
        let mut paging = row()
            .key(format!("{prefix}-paging{suffix}"))
            .gap(6.)
            .scroll_x();
        if accepted.page.offset > 0 {
            paging = paging.child(control(
                &format!("first{suffix}"),
                "First page",
                false,
                enabled,
                Gesture::Page(SearchQuery {
                    offset: 0,
                    ..accepted.query.clone()
                }),
            ));
        }
        if let Some(prior) = panel.previous.last() {
            let offset = prior.offset;
            paging = paging.child(control(
                &format!("previous{suffix}"),
                "Previous page",
                false,
                enabled,
                Gesture::Page(SearchQuery {
                    offset,
                    ..accepted.query.clone()
                }),
            ));
        }
        if let Some(offset) = accepted.page.next_offset {
            paging = paging.child(control(
                &format!("next{suffix}"),
                "Next page",
                true,
                enabled && panel.can_advance(accepted),
                Gesture::Page(SearchQuery {
                    offset,
                    ..accepted.query.clone()
                }),
            ));
        }
        paging
    };
    if accepted.page.next_offset.is_some() && !panel.can_advance(accepted) {
        view = view.child(muted(
            "Search browsing budget reached; use First page or narrow the filters.",
        ));
    }
    view = view.child(pager("")).child(muted(
        "Focus a result's Open button, then Up/Down selects a row and Enter opens it.",
    ));
    let results_key = format!("{prefix}-results");
    let mut results = col()
        .key(results_key.clone())
        .w_full()
        .grow(1.)
        .min_h(0.)
        .min_w(0.)
        .gap(4.)
        .scroll(rune::ScrollSpec::default());
    for (index, hit) in accepted.page.records.iter().enumerate() {
        let mut label = col()
            .grow(1.)
            .min_w(0.)
            .gap(3.)
            .child(heading(hit.display_name()))
            .child(muted(format!(
                "{} · {}",
                hit.target.kind.label(),
                hit.status.label()
            )));
        if let Some(path) = hit.display_path() {
            label = label.child(muted(path));
        }
        results = results.child(
            row()
                .key(format!("{prefix}-result-row-{}-{index}", panel.generation))
                .w_full()
                .center_y()
                .gap(8.)
                .padding(8.)
                .fill(tint("#202c33"))
                .child(label)
                .child(
                    control(
                        &format!("result-{index}"),
                        if hit.status == RecordStatus::Archived {
                            "Open read-only"
                        } else {
                            "Open"
                        },
                        false,
                        enabled,
                        Gesture::Open {
                            query: accepted.query.clone(),
                            target: hit.target.clone(),
                            status: hit.status,
                        },
                    )
                    .on_key_preview({
                        let prefix = prefix.to_owned();
                        let results_key = results_key.clone();
                        let len = accepted.page.records.len();
                        let dispatch = dispatch.clone();
                        let guard = panel.event(Gesture::Focus {
                            query: accepted.query.clone(),
                            target: hit.target.clone(),
                            status: hit.status,
                        });
                        let open = panel.event(Gesture::Open {
                            query: accepted.query.clone(),
                            target: hit.target.clone(),
                            status: hit.status,
                        });
                        move |state: &mut S, event, tx| {
                            if !enabled
                                || event.mods.shift
                                || event.mods.cmd
                                || event.mods.alt
                                || event.mods.ctrl
                                || event.mods.logo
                                || tx.key_modifier_state().alt_graph()
                            {
                                return false;
                            }
                            let next = match event.key {
                                rune::Key::Up => index.saturating_sub(1),
                                rune::Key::Down => (index + 1).min(len - 1),
                                rune::Key::Enter => {
                                    dispatch(state, open.clone());
                                    return true;
                                }
                                _ => return false,
                            };
                            if !dispatch(state, guard.clone()) {
                                return false;
                            }
                            let key = format!("{prefix}-result-{next}");
                            tx.scroll_into_view_in(results_key.clone(), key.clone());
                            tx.focus_when_shown(key, true);
                            true
                        }
                    }),
                ),
        );
    }
    view.child(results).child(pager("-bottom"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    fn context() -> SearchContext {
        SearchContext::new("synthetic-campaign", 17).unwrap()
    }
    fn target(kind: LifecycleKind, id: &str) -> RecordTarget {
        RecordTarget::new(kind, id).unwrap()
    }
    fn hit(kind: LifecycleKind, id: &str, status: RecordStatus) -> SearchHit {
        SearchHit {
            target: target(kind, id),
            name: "Market".into(),
            name_truncated: false,
            status,
            location_path: (kind == LifecycleKind::Location).then(|| "Coast › Village".into()),
            location_path_truncated: false,
        }
    }
    fn page(command: &SearchCommand, records: Vec<SearchHit>, total: usize) -> SearchPage {
        let next = command.query.offset + records.len();
        SearchPage {
            revision: command.context.revision,
            offset: command.query.offset,
            limit: command.query.limit,
            total,
            next_offset: (next < total).then_some(next),
            records,
        }
    }
    fn begin(panel: &mut SearchPanel, gesture: Gesture) -> Result<Option<SearchIntent>, String> {
        let current = panel.context().clone();
        panel.begin(panel.event(gesture), &current, false)
    }
    fn submit(panel: &mut SearchPanel) -> SearchCommand {
        let query = panel.draft_query();
        let Some(SearchIntent::Query(command)) = begin(panel, Gesture::Submit(query)).unwrap()
        else {
            panic!("search did not dispatch")
        };
        command
    }
    #[test]
    fn exact_wire_defaults_and_query_bounds() {
        let mut p = SearchPanel::new(context());
        let command = submit(&mut p);
        assert_eq!(command.method(), "record.search");
        assert_eq!(
            command.params(),
            json!({"query":"","scope":"active","offset":0,"limit":100})
        );
        p.rejected(&command, "Synthetic host rejection").unwrap();
        p.query.text = "😀".repeat(129);
        assert!(p.draft_query().validate().is_err());
        let invalid = p.draft_query();
        assert!(begin(&mut p, Gesture::Submit(invalid)).is_err());
        p.query.text = "word ".repeat(33);
        assert!(p.draft_query().validate().is_err());
        p.query.text = "Cöast Market".into();
        begin(&mut p, Gesture::Scope(SearchScope::Archived)).unwrap();
        begin(&mut p, Gesture::Kind(Some(LifecycleKind::Location))).unwrap();
        let command = submit(&mut p);
        assert_eq!(
            command.params(),
            json!({"query":"Cöast Market","kind":"location","scope":"archived","offset":0,"limit":100})
        );
    }

    #[test]
    fn stale_input_reply_query_and_navigation_are_rejected() {
        let mut p = SearchPanel::new(context());
        p.query.text = "market".into();
        let stale_submit = p.event(Gesture::Submit(p.draft_query()));
        p.query.text = "village".into();
        assert!(p.begin(stale_submit, &context(), false).is_err());
        let input_epoch = p.generation;
        let command = submit(&mut p);
        p.input_for(input_epoch).text = "stale input".into();
        assert_eq!(p.query.text, "village");
        let records = vec![
            hit(LifecycleKind::Npc, "shared", RecordStatus::Active),
            hit(LifecycleKind::Location, "shared", RecordStatus::Active),
        ];
        let reply = page(&command, records, 2);
        p.accept(&command, &context(), reply).unwrap();
        let open = p.event(Gesture::Open {
            query: command.query.clone(),
            target: target(LifecycleKind::Location, "shared"),
            status: RecordStatus::Active,
        });
        assert_eq!(
            p.begin(open.clone(), &context(), false).unwrap(),
            Some(SearchIntent::Open {
                context: context(),
                target: target(LifecycleKind::Location, "shared"),
                status: RecordStatus::Active
            })
        );
        assert!(p.begin(open.clone(), &context(), true).is_err());
        p.query.text = "different".into();
        assert!(p.page().is_none());
        assert!(p.begin(open, &context(), false).is_err());
        let command = submit(&mut p);
        let old_generation = p.generation;
        let newer = SearchContext::new("synthetic-campaign", 18).unwrap();
        p.sync_context(newer.clone());
        assert_eq!(p.query.text, "different");
        assert!(p.page().is_none());
        p.input_for(old_generation).text = "stale callback".into();
        assert_eq!(p.query.text, "different");
        assert!(
            p.accept(&command, &newer, page(&command, vec![], 0))
                .is_err()
        );
        p.sync_context(SearchContext::new("another-campaign", 1).unwrap());
        assert_eq!(p.query.text, "");
        assert_eq!(p.draft_query().scope, SearchScope::Active);
        assert!(p.pending().is_none());
    }

    #[test]
    fn page_validation_checks_filters_paths_identity_and_nonadvancing_continuation() {
        let mut p = SearchPanel::new(context());
        let command = submit(&mut p);
        let good = page(
            &command,
            vec![
                hit(LifecycleKind::Npc, "same", RecordStatus::Active),
                hit(LifecycleKind::Location, "same", RecordStatus::Active),
            ],
            3,
        );
        good.validate(&command.query, 17).unwrap();
        let mut duplicate = good.clone();
        duplicate.records[1] = duplicate.records[0].clone();
        assert!(duplicate.validate(&command.query, 17).is_err());
        let mut archive = good.clone();
        archive.records[0].status = RecordStatus::Archived;
        assert!(archive.validate(&command.query, 17).is_err());
        let mut malformed = good.clone();
        malformed.records[1].location_path = None;
        assert!(malformed.validate(&command.query, 17).is_err());
        malformed = good.clone();
        malformed.records[0].location_path = Some("Unexpected".into());
        assert!(malformed.validate(&command.query, 17).is_err());
        let mut wrong_offset = good.clone();
        wrong_offset.next_offset = Some(1);
        assert!(wrong_offset.validate(&command.query, 17).is_err());
        assert!(good.validate(&command.query, 18).is_err());
        let mut zero = good.clone();
        zero.records.clear();
        zero.next_offset = Some(0);
        assert!(zero.validate(&command.query, 17).is_err());
        p.accept(&command, &context(), good).unwrap();
        let next = SearchQuery {
            offset: 3,
            ..command.query.clone()
        };
        assert!(begin(&mut p, Gesture::Page(next)).is_err());
        let next = SearchQuery {
            offset: 2,
            ..command.query.clone()
        };
        let Some(SearchIntent::Query(next)) = begin(&mut p, Gesture::Page(next)).unwrap() else {
            panic!("missing continuation")
        };
        assert_eq!(next.query.offset, 2);
        assert_eq!(next.query.limit, 100);
    }

    #[test]
    fn variable_page_offsets_previous_exact_fingerprint_and_rejection() {
        let mut p = SearchPanel::new(context());
        let first = submit(&mut p);
        let h = |id| hit(LifecycleKind::Location, id, RecordStatus::Active);
        let first_page = page(&first, vec![h("a"), h("b")], 6);
        p.accept(&first, &context(), first_page.clone()).unwrap();
        let next = |p: &mut SearchPanel, offset| {
            let query = SearchQuery {
                offset,
                ..p.draft_query()
            };
            let Some(SearchIntent::Query(command)) = begin(p, Gesture::Page(query)).unwrap() else {
                panic!("expected page")
            };
            command
        };
        let second = next(&mut p, 2);
        let second_page = page(&second, vec![h("c")], 6);
        p.accept(&second, &context(), second_page.clone()).unwrap();
        let third = next(&mut p, 3);
        let duplicate = page(&third, vec![h("a"), h("d"), h("e")], 6);
        assert!(p.accept(&third, &context(), duplicate).is_err());
        p.rejected(&third, "read rejected").unwrap();
        assert_eq!(p.page(), Some(&second_page));
        let third = next(&mut p, 3);
        p.accept(
            &third,
            &context(),
            page(&third, vec![h("d"), h("e"), h("f")], 6),
        )
        .unwrap();
        let prior = next(&mut p, 2);
        assert!(
            p.accept(&prior, &context(), page(&prior, vec![h("different")], 6))
                .is_err()
        );
        p.rejected(&prior, "malformed previous").unwrap();
        assert_eq!(p.page().unwrap().offset, 3);
        let prior = next(&mut p, 2);
        p.accept(&prior, &context(), second_page.clone()).unwrap();
        assert_eq!(p.page(), Some(&second_page));
        let prior = next(&mut p, 0);
        p.accept(&prior, &context(), first_page.clone()).unwrap();
        assert_eq!(p.page(), Some(&first_page));
        assert!(p.previous.is_empty());
    }

    struct Fixture {
        panel: SearchPanel,
        current: SearchContext,
        busy: bool,
        intents: Vec<SearchIntent>,
        errors: Vec<String>,
    }
    fn fixture() -> Fixture {
        Fixture {
            panel: SearchPanel::new(context()),
            current: context(),
            busy: false,
            intents: vec![],
            errors: vec![],
        }
    }
    fn view(s: &Fixture, _: &mut Cx<Fixture>) -> El {
        col()
            .w_full()
            .h_full()
            .padding(12.)
            .fill(tint("#152027"))
            .child(record_search_view(
                &s.panel,
                &Kit::neutral(true),
                "find",
                &s.current,
                s.busy,
                |s: &mut Fixture, generation| s.panel.input_for(generation),
                |s, event| match s.panel.begin(event, &s.current, s.busy) {
                    Ok(Some(intent)) => {
                        s.intents.push(intent);
                        true
                    }
                    Ok(None) => true,
                    Err(error) => {
                        s.errors.push(error);
                        false
                    }
                },
            ))
    }
    fn settle(runtime: &mut Runtime<Fixture>) {
        for _ in 0..300 {
            if !runtime.frame(1. / 60.) && !runtime.has_pending_input() {
                return;
            }
        }
        panic!("Rune search fixture did not settle");
    }
    fn tap(runtime: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = runtime.find(key).expect("mounted search control");
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        settle(runtime);
    }
    fn latest_query(runtime: &Runtime<Fixture>) -> SearchCommand {
        let Some(SearchIntent::Query(command)) = runtime.state.intents.last() else {
            panic!("expected read-only search query")
        };
        command.clone()
    }

    #[test]
    fn actual_rune_input_filters_results_paging_and_navigation() {
        let mut runtime = Runtime::new(fixture(), view, (1500., 900.), Env::new(true, 1.));
        settle(&mut runtime);
        tap(&mut runtime, "find-query");
        runtime.paste("Coast Market");
        settle(&mut runtime);
        tap(&mut runtime, "find-kind-1"); // location
        tap(&mut runtime, "find-scope-archived");
        assert!(
            runtime.state.intents.is_empty(),
            "local filters do not call the host"
        );
        tap(&mut runtime, "find-submit");
        let command = latest_query(&runtime);
        assert_eq!(
            command.params(),
            json!({"query":"Coast Market","kind":"location","scope":"archived","offset":0,"limit":100})
        );
        assert!(
            runtime.find("find-query").is_none(),
            "pending query input must be frozen"
        );
        let first = page(
            &command,
            vec![
                hit(
                    LifecycleKind::Location,
                    " exact id ",
                    RecordStatus::Archived,
                ),
                hit(LifecycleKind::Location, "another", RecordStatus::Archived),
            ],
            3,
        );
        let current = runtime.state.current.clone();
        runtime
            .state
            .panel
            .accept(&command, &current, first)
            .unwrap();
        runtime.invalidate();
        settle(&mut runtime);
        tap(&mut runtime, "find-result-0");
        assert_eq!(
            runtime.state.intents.last().unwrap(),
            &SearchIntent::Open {
                context: context(),
                target: target(LifecycleKind::Location, " exact id "),
                status: RecordStatus::Archived
            }
        );
        runtime.key(rune::KeyEvent {
            key: rune::Key::Down,
            mods: rune::Mods::default(),
        });
        settle(&mut runtime);
        assert_eq!(runtime.presented_focus_key(), Some("find-result-1"));
        runtime.key(rune::KeyEvent {
            key: rune::Key::Enter,
            mods: rune::Mods::default(),
        });
        settle(&mut runtime);
        assert_eq!(
            runtime.state.intents.last().unwrap(),
            &SearchIntent::Open {
                context: context(),
                target: target(LifecycleKind::Location, "another"),
                status: RecordStatus::Archived
            }
        );
        tap(&mut runtime, "find-next");
        let next = latest_query(&runtime);
        assert_eq!(next.query.offset, 2);
        let last = page(
            &next,
            vec![hit(
                LifecycleKind::Location,
                "third",
                RecordStatus::Archived,
            )],
            3,
        );
        runtime.state.panel.accept(&next, &current, last).unwrap();
        runtime.invalidate();
        settle(&mut runtime);
        assert!(runtime.find("find-next").is_none());
        tap(&mut runtime, "find-first");
        let first = latest_query(&runtime);
        assert_eq!(first.query.offset, 0);
        runtime
            .state
            .panel
            .rejected(&first, "Synthetic query rejection")
            .unwrap();
        runtime.invalidate();
        settle(&mut runtime);
        tap(&mut runtime, "find-query");
        runtime.paste(" changed");
        settle(&mut runtime);
        assert!(
            runtime.find("find-result-0").is_none(),
            "edited query must hide stale results"
        );
        assert!(runtime.state.errors.is_empty());
    }

    #[test]
    fn actual_rune_composition_cannot_submit_page_or_filter() {
        let mut runtime = Runtime::new(fixture(), view, (1360., 900.), Env::new(true, 1.));
        settle(&mut runtime);
        tap(&mut runtime, "find-query");
        runtime.ime(rune::Ime::Preedit("未確定".into(), None, Vec::new()));
        settle(&mut runtime);
        assert!(runtime.state.panel.query.is_composing());
        let command = runtime.state.panel.draft_query();
        assert!(begin(&mut runtime.state.panel, Gesture::Submit(command)).is_err());
        assert!(
            begin(
                &mut runtime.state.panel,
                Gesture::Scope(SearchScope::Archived)
            )
            .is_err()
        );
        assert!(runtime.state.panel.query.is_composing());
        runtime.ime(rune::Ime::Commit("確定".into()));
        settle(&mut runtime);
        assert!(!runtime.state.panel.query.is_composing());
        assert_eq!(runtime.state.panel.query.text, "確定");
        tap(&mut runtime, "find-submit");
        assert_eq!(latest_query(&runtime).query.query, "確定");
    }

    #[test]
    fn actual_rune_disabled_query_when_byte_limit_or_busy() {
        let mut runtime = Runtime::new(fixture(), view, (1360., 900.), Env::new(true, 1.));
        settle(&mut runtime);
        tap(&mut runtime, "find-query");
        runtime.paste("😀".repeat(129));
        settle(&mut runtime);
        assert!(runtime.state.panel.draft_query().validate().is_err());
        tap(&mut runtime, "find-submit");
        assert!(
            runtime.state.intents.is_empty(),
            "byte-invalid query cannot dispatch"
        );
        runtime.state.panel.query =
            TextEdit::new("Market").with_input_budget(InputBudget::chars(MAX_QUERY_BYTES));
        runtime.state.busy = true;
        runtime.invalidate();
        settle(&mut runtime);
        tap(&mut runtime, "find-submit");
        assert!(
            runtime.state.intents.is_empty(),
            "busy owner cannot dispatch"
        );
    }
}
