//! GM-only Presenter navigation, independent of the record workspace and
//! player output. A local mode toggle never creates a command. Back/Forward
//! destinations are private host history; v25 exposes cursor/availability,
//! not its complete visits. Verify the resulting active tab and fresh query.
use crate::{
    client::{Playback, PresenterStatus, PublicBaseFrame, PublicFrame, StageSelection},
    presenter_tabs::{Tab, Tabs, Viewport},
};
use rune::{El, col, text};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::{
    collections::HashSet,
    io::{self, Write},
    path::PathBuf,
    sync::Arc,
};

const MAX_VISITS: usize = 64;
const MAX_RECENT: usize = 16;
const MAX_OPEN: usize = 32;
const MAX_RESPONSE: usize = 2 * 1024 * 1024;
const MAX_SELECTOR: usize = 1024 * 1024;
fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
fn present_viewport<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Viewport>, D::Error> {
    Viewport::deserialize(d).map(Some)
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ClosedTab {
    pub id: u32,
    pub selection: StageSelection,
    #[serde(default, deserialize_with = "present_viewport")]
    pub viewport: Option<Viewport>,
}
impl ClosedTab {
    fn as_tab(&self) -> Tab {
        Tab {
            id: self.id,
            selection: self.selection.clone(),
            viewport: self.viewport,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Recent {
    pub tab: ClosedTab,
    pub available: bool,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Navigation {
    pub campaign_id: String,
    pub presentation_revision: u64,
    #[serde(deserialize_with = "required_option")]
    pub history_index: Option<usize>,
    pub visit_count: usize,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub can_reopen: bool,
    pub recently_closed: Vec<Recent>,
}
struct Budget(usize, usize);
impl Write for Budget {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self
            .0
            .checked_add(bytes.len())
            .filter(|n| *n <= self.1)
            .ok_or_else(|| io::Error::other("Presenter navigation metadata exceeds budget."))?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn bounded(value: &impl Serialize, limit: usize) -> bool {
    serde_json::to_writer(Budget(0, limit), value).is_ok()
}
fn selection_matches(selection: &StageSelection, frame: &PublicFrame) -> bool {
    match (selection, frame.base()) {
        (StageSelection::Scene { .. }, PublicBaseFrame::Scene { .. })
        | (StageSelection::Blank {}, PublicBaseFrame::Blank {})
        | (StageSelection::Npc { .. }, PublicBaseFrame::Npc { .. })
        | (StageSelection::Location { .. }, PublicBaseFrame::Location { .. })
        | (StageSelection::Faction { .. }, PublicBaseFrame::Faction { .. })
        | (StageSelection::Item { .. }, PublicBaseFrame::Item { .. })
        | (StageSelection::Thread { .. }, PublicBaseFrame::Thread { .. })
        | (StageSelection::Inventory {}, PublicBaseFrame::Inventory { .. })
        | (StageSelection::Map { .. }, PublicBaseFrame::Map { .. }) => true,
        (
            StageSelection::Directory { directory_kind: a },
            PublicBaseFrame::Directory {
                directory_kind: b, ..
            },
        ) => a == b,
        _ => false,
    }
}
fn same_overlay(a: &PublicFrame, b: &PublicFrame) -> bool {
    match (a, b) {
        (PublicFrame::Composition(a), PublicFrame::Composition(b)) => {
            a.spotlight == b.spotlight && a.presence == b.presence
        }
        (PublicFrame::Composition(a), PublicFrame::Base(_))
        | (PublicFrame::Base(_), PublicFrame::Composition(a)) => {
            a.spotlight.is_none() && a.presence.is_none()
        }
        _ => true,
    }
}
impl Navigation {
    pub(crate) const METHOD: &'static str = "presentation.tabs.navigation";
    pub(crate) fn decode(raw: Value) -> Result<Self, String> {
        if !bounded(&raw, MAX_RESPONSE) {
            return Err("Presenter navigation exceeds wire budget.".into());
        }
        if raw
            .get("recentlyClosed")
            .and_then(Value::as_array)
            .is_none_or(|a| a.len() > MAX_RECENT)
        {
            return Err("Presenter recent-tab list is invalid.".into());
        }
        serde_json::from_value(raw).map_err(|_| "Unsupported Presenter navigation response.".into())
    }
    fn validate(&self, status: &PresenterStatus) -> bool {
        // Status and navigation are separate envelopes. Bound combined known
        // selector bytes before quadratic identity comparisons or cloning;
        // core's entire private open/closed/history metadata has a 1 MiB cap.
        if status.tabs.tabs.len() > MAX_OPEN
            || self.recently_closed.len() > MAX_RECENT
            || !bounded(&status.next_selection, MAX_SELECTOR)
            || !bounded(&status.live_selection, MAX_SELECTOR)
        {
            return false;
        }
        let mut selector_budget = Budget(0, MAX_SELECTOR);
        if status
            .tabs
            .tabs
            .iter()
            .map(|t| &t.selection)
            .chain(self.recently_closed.iter().map(|r| &r.tab.selection))
            .any(|selection| serde_json::to_writer(&mut selector_budget, selection).is_err())
        {
            return false;
        }
        if self.campaign_id != status.campaign_id
            || self.presentation_revision != status.presentation_revision
            || !selection_matches(&status.next_selection, &status.next)
            || !selection_matches(&status.live_selection, &status.live)
            || (status.status == Playback::Paused && !status.checkpoint_paused)
            || (status.status == Playback::Live && status.checkpoint_paused)
            || (!status.checkpoint_paused
                && (status.live != status.next
                    || status.live_selection != status.next_selection
                    || status.live_layers != status.next_layers
                    || status.live_hint_remaining_ms != status.next_hint_remaining_ms))
            || !status
                .tabs
                .valid(&status.next_selection, status.next.viewport())
            || self.visit_count > MAX_VISITS
            || self.recently_closed.len() > MAX_RECENT
            || self
                .history_index
                .is_some_and(|index| index >= self.visit_count)
            || self.history_index.is_none() != (self.visit_count == 0)
            || self.can_go_back && self.history_index.is_none_or(|i| i == 0)
            || self.can_go_forward && self.history_index.is_none_or(|i| i + 1 >= self.visit_count)
        {
            return false;
        }
        let can_create = status.tabs.tabs.len() < MAX_OPEN && status.tabs.next_id < u32::MAX;
        if self.can_reopen != (can_create && self.recently_closed.iter().any(|r| r.available)) {
            return false;
        }
        let mut ids = status
            .tabs
            .tabs
            .iter()
            .map(|t| t.id)
            .collect::<HashSet<_>>();
        self.recently_closed.iter().enumerate().all(|(i, r)| {
            let t = &r.tab;
            if t.id == 0
                || t.id >= status.tabs.next_id
                || !ids.insert(t.id)
                || !bounded(&t.selection, MAX_SELECTOR)
                || status.tabs.tabs.iter().any(|o| o.selection == t.selection)
                || self.recently_closed[..i]
                    .iter()
                    .any(|o| o.tab.selection == t.selection)
            {
                return false;
            }
            Tabs {
                next_id: status.tabs.next_id,
                active_tab_id: Some(t.id),
                tabs: vec![t.as_tab()],
            }
            .valid(&t.selection, t.viewport)
        })
    }
}
/// Campaign revision is independent of the checkpoint revision and catches
/// a same-ID Save/Restore/refresh as well as a presentation switch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    /// Increment on every local GM/Presenter mode transition.
    pub mode_generation: u64,
    pub package_path: PathBuf,
    pub campaign_id: String,
    pub campaign_revision: u64,
    pub presentation_revision: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Snapshot {
    pub scope: Scope,
    pub navigation: Arc<Navigation>,
    next_selection: Arc<StageSelection>,
    next_viewport: Option<Viewport>,
    tabs: Arc<Tabs>,
}
impl Snapshot {
    pub(crate) fn accept(
        scope: Scope,
        status: &PresenterStatus,
        navigation: Navigation,
    ) -> Result<Self, String> {
        if scope.host_generation == 0
            || !scope.package_path.is_absolute()
            || scope.campaign_id.is_empty()
            || scope.campaign_id != status.campaign_id
            || scope.presentation_revision != status.presentation_revision
            || !navigation.validate(status)
        {
            return Err("Presenter navigation does not match accepted status.".into());
        }
        Ok(Self {
            scope,
            navigation: Arc::new(navigation),
            next_selection: Arc::new(status.next_selection.clone()),
            next_viewport: status.next.viewport(),
            tabs: Arc::new(status.tabs.clone()),
        })
    }
    pub(crate) fn matches(&self, scope: &Scope, status: &PresenterStatus) -> bool {
        self.scope == *scope
            && status.campaign_id == scope.campaign_id
            && status.presentation_revision == scope.presentation_revision
            && &status.next_selection == self.next_selection.as_ref()
            && status.next.viewport() == self.next_viewport
            && &status.tabs == self.tabs.as_ref()
            && self.navigation.validate(status)
    }
    pub(crate) fn enabled(&self, action: &Action) -> bool {
        if self.scope.presentation_revision == u64::MAX {
            return false;
        }
        match action {
            Action::Navigate {
                direction: Direction::Back,
            } => self.navigation.can_go_back,
            Action::Navigate {
                direction: Direction::Forward,
            } => self.navigation.can_go_forward,
            Action::Reopen { tab_id: None } => self.navigation.can_reopen,
            Action::Reopen { tab_id: Some(id) } => {
                self.navigation.can_reopen
                    && self
                        .navigation
                        .recently_closed
                        .iter()
                        .any(|r| r.tab.id == *id && r.available)
            }
        }
    }
    pub(crate) fn event(&self, action: Action) -> Event {
        Event {
            before: Arc::new(self.clone()),
            action,
        }
    }
    pub(crate) fn candidate(
        &self,
        scope: &Scope,
        status: &PresenterStatus,
        event: &Event,
        admission: Admission,
    ) -> Result<Submission, String> {
        if !admission.allowed()
            || !self.matches(scope, status)
            || event.before.as_ref() != self
            || !self.enabled(&event.action)
        {
            return Err("Presenter navigation is unavailable or stale.".into());
        }
        Ok(Submission {
            before: self.clone(),
            action: event.action.clone(),
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Admission {
    pub presenter_mode: bool,
    pub blocked: bool,
    /// Pending UI draft/IME/gesture (not merely a dirty saved working campaign).
    pub dirty: bool,
}
impl Admission {
    pub(crate) fn allowed(self) -> bool {
        self.presenter_mode && !self.blocked && !self.dirty
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Direction {
    Back,
    Forward,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Action {
    Navigate {
        direction: Direction,
    },
    Reopen {
        #[serde(skip_serializing_if = "Option::is_none")]
        tab_id: Option<u32>,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Event {
    before: Arc<Snapshot>,
    action: Action,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Submission {
    before: Snapshot,
    action: Action,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Params<'a> {
    campaign_id: &'a str,
    expected_presentation_revision: u64,
    action: &'a Action,
}
impl Submission {
    pub(crate) const METHOD: &'static str = "presentation.tabs.apply";
    pub(crate) fn scope(&self) -> &Scope {
        &self.before.scope
    }
    pub(crate) fn params(&self) -> Value {
        serde_json::to_value(Params {
            campaign_id: &self.scope().campaign_id,
            expected_presentation_revision: self.scope().presentation_revision,
            action: &self.action,
        })
        .expect("typed Presenter navigation action")
    }
    /// Serial worker re-queries exact current status and navigation before
    /// sending; a changed snapshot cannot be rebound or replayed.
    pub(crate) fn matches_before(
        &self,
        scope: &Scope,
        status: &PresenterStatus,
        navigation: &Navigation,
    ) -> bool {
        self.before.matches(scope, status)
            && self.before.navigation.as_ref() == navigation
            && self.before.enabled(&self.action)
    }
    fn target_recent(&self) -> Option<&Recent> {
        let Action::Reopen { tab_id } = self.action else {
            return None;
        };
        self.before
            .navigation
            .recently_closed
            .iter()
            .find(|r| r.available && tab_id.is_none_or(|id| id == r.tab.id))
    }
    /// Verify exact acknowledged state and independent fresh navigation query.
    /// Preserve authoritative mutation revision on later failure; reconcile
    /// without retry and suppress publication. eligible is a current saved
    /// source guard where known locally; None means the guarded core query
    /// remains authoritative (e.g. maps without a native saved manifest).
    pub(crate) fn verify(
        &self,
        prior: &PresenterStatus,
        scope: Scope,
        ack: &PresenterStatus,
        navigation: Navigation,
        eligible: impl Fn(&StageSelection) -> Option<bool>,
    ) -> Result<Snapshot, String> {
        let old = &self.before.scope;
        if !self.before.matches(old, prior)
            || scope.host_generation != old.host_generation
            || scope.mode_generation != old.mode_generation
            || scope.package_path != old.package_path
            || scope.campaign_id != old.campaign_id
            || scope.campaign_revision != old.campaign_revision
            || old.presentation_revision.checked_add(1) != Some(scope.presentation_revision)
            || prior.status != ack.status
            || ack.elapsed_ms < prior.elapsed_ms
            || (prior.status == Playback::Stopped && ack.elapsed_ms != prior.elapsed_ms)
            || prior.checkpoint_paused != ack.checkpoint_paused
            || ack.next_layers != prior.next_layers
            || !same_overlay(&ack.next, &prior.next)
            || (prior.checkpoint_paused
                && (ack.live != prior.live
                    || ack.live_selection != prior.live_selection
                    || ack.live_layers != prior.live_layers
                    || ack.live_hint_remaining_ms != prior.live_hint_remaining_ms
                    || ack.next_hint_remaining_ms != prior.next_hint_remaining_ms))
            || (!prior.checkpoint_paused
                && (ack.live != ack.next
                    || ack.live_selection != ack.next_selection
                    || ack.live_layers != ack.next_layers
                    || ack.live_hint_remaining_ms != ack.next_hint_remaining_ms))
            || eligible(&ack.next_selection) == Some(false)
        {
            return Err(
                "Unexpected Presenter navigation acknowledgement; reconcile without retry.".into(),
            );
        }
        let after = Snapshot::accept(scope, ack, navigation)?;
        let old_nav = &self.before.navigation;
        let new_nav = &after.navigation;
        let old_tabs = &self.before.tabs;
        let new_tabs = &after.tabs;
        let Some(active) = new_tabs
            .active_tab_id
            .and_then(|id| new_tabs.tabs.iter().find(|t| t.id == id))
        else {
            return Err("Presenter navigation did not activate a tab.".into());
        };
        let prior_active = old_tabs
            .tabs
            .iter()
            .find(|t| t.selection == active.selection);
        if let Some(existing) = prior_active {
            if existing != active
                || new_tabs.tabs != old_tabs.tabs
                || new_tabs.next_id != old_tabs.next_id
            {
                return Err("Presenter navigation changed unrelated open tabs.".into());
            }
        } else if new_tabs.tabs.len() != old_tabs.tabs.len() + 1
            || new_tabs.tabs[..old_tabs.tabs.len()] != old_tabs.tabs[..]
            || new_tabs.tabs.last() != Some(active)
            || active.id != old_tabs.next_id
            || old_tabs.next_id.checked_add(1) != Some(new_tabs.next_id)
        {
            return Err("Presenter navigation did not preserve fresh tab identity.".into());
        }
        let expected_recent = old_nav
            .recently_closed
            .iter()
            .filter(|r| r.tab.selection != active.selection)
            .cloned()
            .collect::<Vec<_>>();
        if new_nav.recently_closed != expected_recent {
            return Err("Presenter navigation changed unrelated closed tabs.".into());
        }
        match self.action {
            Action::Navigate { direction } => {
                let (Some(i), Some(j)) = (old_nav.history_index, new_nav.history_index) else {
                    return Err("Presenter history cursor missing.".into());
                };
                if old_nav.visit_count != new_nav.visit_count
                    || (direction == Direction::Back && j >= i)
                    || (direction == Direction::Forward && j <= i)
                {
                    return Err("Presenter history cursor moved incorrectly.".into());
                }
                if let Some(recent) = old_nav
                    .recently_closed
                    .iter()
                    .find(|r| r.tab.selection == active.selection)
                    && (!recent.available || recent.tab.viewport != active.viewport)
                {
                    return Err(
                        "Presenter restored an unavailable or differently framed tab.".into(),
                    );
                }
            }
            Action::Reopen { .. } => {
                let target = self
                    .target_recent()
                    .ok_or("Recently closed target no longer available.")?;
                if prior_active.is_some()
                    || active.selection != target.tab.selection
                    || active.viewport != target.tab.viewport
                {
                    return Err(
                        "Presenter reopened a different closed destination or framing.".into(),
                    );
                }
                // A branch truncates then appends, unless the hidden current
                // visit already equals the reopened destination.
                let expected_count = old_nav
                    .history_index
                    .map_or(1 + usize::from(old_tabs.active_tab_id.is_some()), |i| {
                        (i + 2).min(MAX_VISITS)
                    });
                let same = old_nav.history_index.is_some()
                    && old_nav.history_index == new_nav.history_index
                    && old_nav.visit_count == new_nav.visit_count;
                if !same
                    && (new_nav.visit_count != expected_count
                        || new_nav.history_index != Some(expected_count - 1)
                        || new_nav.can_go_forward)
                {
                    return Err("Presenter reopen history branch is inconsistent.".into());
                }
            }
        }
        Ok(after)
    }
}
fn generic_label(s: &StageSelection) -> &'static str {
    match s {
        StageSelection::Scene { .. } => "Scene cue",
        StageSelection::Blank {} => "Blank",
        StageSelection::Npc { .. } => "NPC card",
        StageSelection::Location { .. } => "Location card",
        StageSelection::Faction { .. } => "Faction card",
        StageSelection::Item { .. } => "Item card",
        StageSelection::Thread { .. } => "Story card",
        StageSelection::Inventory {} => "Inventory",
        StageSelection::Directory { .. } => "Directory",
        StageSelection::Map { .. } => "Map",
    }
}
/// Shared shell navigation uses the same scoped event and admission as the
/// detailed recent-tab list.
pub(crate) fn navigation_button<S: 'static>(
    snapshot: Option<&Snapshot>,
    kit: &Kit,
    key: &str,
    label: &str,
    admission: Admission,
    action: Action,
    on_event: fn(&mut S, Event),
) -> El {
    let event = snapshot.map(|s| Event {
        before: Arc::new(s.clone()),
        action: action.clone(),
    });
    Button::new(label)
        .variant(ButtonVariant::Ghost)
        .disabled(!admission.allowed() || snapshot.is_none_or(|s| !s.enabled(&action)))
        .on_press(move |state: &mut S| {
            if let Some(event) = &event {
                on_event(state, event.clone());
            }
        })
        .build(kit)
        .key(key)
}
/// Visible only in explicit local GM Presenter mode. Name labels come from
/// the saved GM catalog, never from a player window.
pub(crate) fn view<S: 'static>(
    snapshot: Option<&Snapshot>,
    kit: &Kit,
    prefix: &str,
    admission: Admission,
    label: impl Fn(&StageSelection) -> Option<String>,
    on_event: fn(&mut S, Event),
) -> El {
    let mut result = col().key(format!("{prefix}-navigation")).gap(6.).w_full();
    if !admission.presenter_mode {
        return result;
    }
    let shared = snapshot.map(|s| Arc::new(s.clone()));
    result = result.child(navigation_button(
        snapshot,
        kit,
        &format!("{prefix}-reopen"),
        "Reopen latest",
        admission,
        Action::Reopen { tab_id: None },
        on_event,
    ));
    let Some(snapshot) = snapshot else {
        return result.child(text(
            "Presenter navigation unavailable; refresh saved checkpoint.",
        ));
    };
    if snapshot.navigation.recently_closed.is_empty() {
        return result;
    }
    result = result.child(text("Recently closed Presenter tabs"));
    for recent in &snapshot.navigation.recently_closed {
        let action = Action::Reopen {
            tab_id: Some(recent.tab.id),
        };
        let event = Event {
            before: Arc::clone(shared.as_ref().expect("accepted snapshot")),
            action: action.clone(),
        };
        let display = label(&recent.tab.selection)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| generic_label(&recent.tab.selection).into())
            .chars()
            .take(120)
            .collect::<String>();
        let name = if recent.available {
            format!("Reopen {display}")
        } else {
            format!("{display} (unavailable)")
        };
        result = result.child(
            Button::new(name)
                .variant(ButtonVariant::Ghost)
                .disabled(!admission.allowed() || !snapshot.enabled(&action))
                .on_press(move |state: &mut S| on_event(state, event.clone()))
                .build(kit)
                .key(format!("{prefix}-recent-{}", recent.tab.id)),
        );
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn admission() -> Admission {
        Admission {
            presenter_mode: true,
            blocked: false,
            dirty: false,
        }
    }
    fn status() -> PresenterStatus {
        serde_json::from_value(json!({"campaignId":"c","presentationRevision":7,"status":"paused","checkpointPaused":true,"elapsedMs":100,
            "liveSelection":{"kind":"blank"},"nextSelection":{"kind":"inventory"},
            "live":{"kind":"blank"},"next":{"kind":"inventory","inventory":{"gold":0,"entries":[]}},
            "tabs":{"nextId":4,"activeTabId":3,"tabs":[{"id":3,"selection":{"kind":"inventory"}}]}})).unwrap()
    }
    fn nav() -> Value {
        json!({"campaignId":"c","presentationRevision":7,"historyIndex":1,"visitCount":2,"canGoBack":true,"canGoForward":false,"canReopen":true,
       "recentlyClosed":[{"tab":{"id":2,"selection":{"kind":"npc","npcId":"old"},"viewport":{"kind":"scroll","position":0.25}},"available":true},
                        {"tab":{"id":1,"selection":{"kind":"npc","npcId":"unavailable"}},"available":false}]})
    }
    fn scope() -> Scope {
        Scope {
            host_generation: 1,
            mode_generation: 1,
            package_path: "/tmp/synthetic.campaign".into(),
            campaign_id: "c".into(),
            campaign_revision: 5,
            presentation_revision: 7,
        }
    }
    fn snapshot() -> Snapshot {
        Snapshot::accept(scope(), &status(), Navigation::decode(nav()).unwrap()).unwrap()
    }
    #[test]
    fn strict_navigation_shape_cursor_and_disjoint_closed_tabs() {
        let initial = nav();
        let mut invalid = status();
        invalid.checkpoint_paused = false;
        assert!(
            Snapshot::accept(
                scope(),
                &invalid,
                Navigation::decode(initial.clone()).unwrap()
            )
            .is_err()
        );
        let mut invalid = status();
        invalid.status = Playback::Live;
        assert!(
            Snapshot::accept(
                scope(),
                &invalid,
                Navigation::decode(initial.clone()).unwrap()
            )
            .is_err()
        );
        let mut invalid = status();
        invalid.live_selection = StageSelection::Inventory {};
        assert!(
            Snapshot::accept(
                scope(),
                &invalid,
                Navigation::decode(initial.clone()).unwrap()
            )
            .is_err()
        );
        let mut invalid = scope();
        invalid.package_path = "relative.campaign".into();
        assert!(
            Snapshot::accept(
                invalid,
                &status(),
                Navigation::decode(initial.clone()).unwrap()
            )
            .is_err()
        );
        for (key, value) in [
            ("historyIndex", json!(2)),
            ("visitCount", json!(65)),
            ("canGoForward", json!(true)),
            ("campaignId", json!("other")),
            ("presentationRevision", json!(6)),
            ("canReopen", json!(false)),
        ] {
            let mut raw = initial.clone();
            raw[key] = value;
            assert!(
                Snapshot::accept(scope(), &status(), Navigation::decode(raw).unwrap()).is_err(),
                "{key}"
            );
        }
        let mut raw = initial.clone();
        raw.as_object_mut().unwrap().remove("historyIndex");
        assert!(Navigation::decode(raw).is_err());
        let mut raw = initial.clone();
        raw["recentlyClosed"][1]["tab"]["viewport"] = Value::Null;
        assert!(Navigation::decode(raw).is_err());
        let mut raw = initial.clone();
        raw["recentlyClosed"][1]["tab"]["id"] = json!(3);
        assert!(Snapshot::accept(scope(), &status(), Navigation::decode(raw).unwrap()).is_err());
        let mut raw = initial.clone();
        raw["unknown"] = "private".into();
        assert!(Navigation::decode(raw).is_err());
        let mut raw = initial.clone();
        raw["recentlyClosed"][0]["tab"]["viewport"]["position"] = json!(0.);
        assert!(Snapshot::accept(scope(), &status(), Navigation::decode(raw).unwrap()).is_err());
    }
    #[test]
    fn mode_dirty_blocked_stale_scope_and_unavailable_reopen_never_submit() {
        let s = snapshot();
        let st = status();
        let action = Action::Reopen { tab_id: Some(2) };
        let event = s.event(action);
        let sub = s.candidate(&scope(), &st, &event, admission()).unwrap();
        assert_eq!(
            sub.params(),
            json!({"campaignId":"c","expectedPresentationRevision":7,"action":{"kind":"reopen","tabId":2}})
        );
        for admission in [
            Admission {
                presenter_mode: false,
                ..admission()
            },
            Admission {
                blocked: true,
                ..admission()
            },
            Admission {
                dirty: true,
                ..admission()
            },
        ] {
            assert!(s.candidate(&scope(), &st, &event, admission).is_err());
        }
        for action in [
            Action::Reopen { tab_id: Some(1) },
            Action::Reopen { tab_id: Some(99) },
            Action::Navigate {
                direction: Direction::Forward,
            },
        ] {
            assert!(
                s.candidate(&scope(), &st, &s.event(action), admission())
                    .is_err()
            );
        }
        let mut next = scope();
        next.host_generation += 1;
        assert!(!s.matches(&next, &st));
        next = scope();
        next.campaign_revision += 1;
        assert!(s.candidate(&next, &st, &event, admission()).is_err());
        next = scope();
        next.mode_generation += 1;
        assert!(s.candidate(&next, &st, &event, admission()).is_err());
    }
    #[test]
    fn exact_reopen_ack_new_id_and_held_live() {
        let s = snapshot();
        let prior = status();
        let sub = s
            .candidate(
                &scope(),
                &prior,
                &s.event(Action::Reopen { tab_id: None }),
                admission(),
            )
            .unwrap();
        let mut after = prior.clone();
        after.presentation_revision = 8;
        after.next_selection = StageSelection::Npc {
            npc_id: "old".into(),
        };
        after.next=serde_json::from_value(json!({"kind":"composition","base":{"kind":"npc","name":"Guide","description":"Public","portraitUrl":null},
            "spotlight":null,"presence":null,"hint":null,"viewport":{"kind":"scroll","position":0.25}})).unwrap();
        after.tabs.next_id = 5;
        after.tabs.active_tab_id = Some(4);
        after.tabs.tabs.push(Tab {
            id: 4,
            selection: after.next_selection.clone(),
            viewport: after.next.viewport(),
        });
        let mut next_scope = scope();
        next_scope.presentation_revision = 8;
        let mut n = nav();
        n["presentationRevision"] = json!(8);
        n["historyIndex"] = json!(2);
        n["visitCount"] = json!(3);
        n["canReopen"] = json!(false);
        n["recentlyClosed"].as_array_mut().unwrap().remove(0);
        let nav = Navigation::decode(n).unwrap();
        assert!(
            sub.verify(&prior, next_scope.clone(), &after, nav.clone(), |_| Some(
                true
            ))
            .is_ok()
        );
        let mut wrong = after.clone();
        wrong.elapsed_ms = prior.elapsed_ms - 1;
        assert!(
            sub.verify(&prior, next_scope.clone(), &wrong, nav.clone(), |_| Some(
                true
            ))
            .is_err()
        );
        let mut wrong = after.clone();
        wrong.next_hint_remaining_ms = Some(10);
        assert!(
            sub.verify(&prior, next_scope.clone(), &wrong, nav.clone(), |_| Some(
                true
            ))
            .is_err()
        );
        let mut wrong = after.clone();
        wrong.live = wrong.next.clone();
        assert!(
            sub.verify(&prior, next_scope.clone(), &wrong, nav.clone(), |_| Some(
                true
            ))
            .is_err()
        );
        let mut wrong = after.clone();
        wrong.tabs.tabs[1].id = 2;
        wrong.tabs.active_tab_id = Some(2);
        assert!(
            sub.verify(&prior, next_scope.clone(), &wrong, nav.clone(), |_| Some(
                true
            ))
            .is_err()
        );
        assert!(
            sub.verify(&prior, next_scope, &after, nav, |_| Some(false))
                .is_err()
        );
    }
    #[test]
    fn actual_rune_mode_and_navigation_buttons_issue_only_explicit_event() {
        struct Fixture {
            snapshot: Snapshot,
            status: PresenterStatus,
            mode: bool,
            commands: Vec<Submission>,
        }
        fn event(f: &mut Fixture, event: Event) {
            if let Ok(sub) = f.snapshot.candidate(
                &f.snapshot.scope,
                &f.status,
                &event,
                Admission {
                    presenter_mode: f.mode,
                    ..admission()
                },
            ) {
                f.commands.push(sub);
            }
        }
        fn body(f: &Fixture, _: &mut rune::Cx<Fixture>) -> El {
            let kit = Kit::neutral(true);
            let admission = Admission {
                presenter_mode: f.mode,
                ..admission()
            };
            let mut panel = col();
            if f.mode {
                for (key, label, direction) in [
                    ("presenter-nav-back", "Back", Direction::Back),
                    ("presenter-nav-forward", "Forward", Direction::Forward),
                ] {
                    panel = panel.child(navigation_button(
                        Some(&f.snapshot),
                        &kit,
                        key,
                        label,
                        admission,
                        Action::Navigate { direction },
                        event,
                    ));
                }
            }
            panel.child(view(
                Some(&f.snapshot),
                &kit,
                "presenter-nav",
                admission,
                |_| None,
                event,
            ))
        }
        let mut rt = rune::Runtime::new(
            Fixture {
                snapshot: snapshot(),
                status: status(),
                mode: false,
                commands: vec![],
            },
            body,
            (640., 480.),
            rune::Env::new(true, 1.),
        );
        for _ in 0..20 {
            rt.frame(1. / 60.);
        }
        assert!(rt.find("presenter-nav-back").is_none());
        rt.update(|f, _| f.mode = true);
        for _ in 0..20 {
            rt.frame(1. / 60.);
        }
        assert!(rt.state.commands.is_empty());
        let tap = |rt: &mut rune::Runtime<Fixture>, key: &str| {
            let (x, y) = rt.find(key).unwrap();
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            for _ in 0..20 {
                rt.frame(1. / 60.);
            }
        };
        tap(&mut rt, "presenter-nav-forward");
        tap(&mut rt, "presenter-nav-recent-1");
        assert!(rt.state.commands.is_empty());
        tap(&mut rt, "presenter-nav-back");
        tap(&mut rt, "presenter-nav-recent-2");
        assert_eq!(rt.state.commands.len(), 2);
        assert_eq!(
            rt.state.commands[0].params()["action"],
            json!({"kind":"navigate","direction":"back"})
        );
        assert_eq!(
            rt.state.commands[1].params()["action"],
            json!({"kind":"reopen","tabId":2})
        );
    }
    #[test]
    fn real_host_paused_back_forward_close_reopen_and_saved_revocation() {
        use std::{
            io::{BufRead, BufReader, Write},
            process::{Command, Stdio},
        };
        let host = std::env::var_os("CAMPAIGN_HOST")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/campaign")
            });
        let dir = tempfile::tempdir().unwrap();
        let package = dir.path().join("presentation-navigation.campaign");
        let mut child = Command::new(host)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("build campaign host or set CAMPAIGN_HOST");
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut serial = 0;
        let mut call = |method: &str, params: Value| {
            serial += 1;
            writeln!(
                input,
                "{}",
                json!({"jsonrpc":"2.0","id":serial,"method":method,"params":params})
            )
            .unwrap();
            input.flush().unwrap();
            let mut line = String::new();
            output.read_line(&mut line).unwrap();
            let row: Value = serde_json::from_str(&line).unwrap();
            assert!(row.get("result").is_some(), "{method}: {row}");
            row["result"].clone()
        };
        let c = call(
            "campaign.new",
            json!({"name":"Synthetic navigation","expectedRevision":0}),
        );
        let first = call(
            "npc.create",
            json!({"name":"First","expectedRevision":c["revision"]}),
        );
        let second = call(
            "npc.create",
            json!({"name":"Second","expectedRevision":first["revision"]}),
        );
        let save = call(
            "campaign.save",
            json!({"path":package,"expectedRevision":second["revision"]}),
        );
        let mut scope = Scope {
            host_generation: 1,
            mode_generation: 1,
            package_path: package.clone(),
            campaign_id: save["campaign"]["id"].as_str().unwrap().into(),
            campaign_revision: save["revision"].as_u64().unwrap(),
            presentation_revision: 0,
        };
        let first_id = first["npc"]["id"].as_str().unwrap().to_owned();
        let second_id = second["npc"]["id"].as_str().unwrap().to_owned();
        let mut st: PresenterStatus =
            serde_json::from_value(call("presentation.status", json!({}))).unwrap();
        let params = |st: &PresenterStatus, action: Value| json!({"campaignId":st.campaign_id,"expectedPresentationRevision":st.presentation_revision,"action":action});
        st = serde_json::from_value(call(
            Submission::METHOD,
            params(
                &st,
                json!({"kind":"open","selection":{"kind":"npc","npcId":first_id}}),
            ),
        ))
        .unwrap();
        for m in ["presentation.play", "presentation.pause"] {
            st=serde_json::from_value(call(m,json!({"campaignId":st.campaign_id,"expectedPresentationRevision":st.presentation_revision}))).unwrap();
        }
        let held = st.live.clone();
        st = serde_json::from_value(call(
            Submission::METHOD,
            params(
                &st,
                json!({"kind":"open","selection":{"kind":"npc","npcId":second_id}}),
            ),
        ))
        .unwrap();
        st = serde_json::from_value(call(
            Submission::METHOD,
            params(
                &st,
                json!({"kind":"setViewport","viewport":{"kind":"scroll","position":0.42}}),
            ),
        ))
        .unwrap();
        for action in [
            Action::Navigate {
                direction: Direction::Back,
            },
            Action::Navigate {
                direction: Direction::Forward,
            },
        ] {
            scope.presentation_revision = st.presentation_revision;
            let n = Navigation::decode(call(Navigation::METHOD, json!({}))).unwrap();
            let s = Snapshot::accept(scope.clone(), &st, n.clone()).unwrap();
            let sub = s
                .candidate(&scope, &st, &s.event(action), admission())
                .unwrap();
            assert!(sub.matches_before(&scope, &st, &n));
            let ack: PresenterStatus =
                serde_json::from_value(call(Submission::METHOD, sub.params())).unwrap();
            scope.presentation_revision = ack.presentation_revision;
            let after = Navigation::decode(call(Navigation::METHOD, json!({}))).unwrap();
            sub.verify(&st, scope.clone(), &ack, after, |_| Some(true))
                .unwrap();
            assert_eq!(ack.live, held);
            st = ack;
        }
        assert_eq!(
            st.next_selection,
            StageSelection::Npc {
                npc_id: second_id.clone()
            }
        );
        let closed = st.tabs.active_tab_id.unwrap();
        st = serde_json::from_value(call(
            Submission::METHOD,
            params(&st, json!({"kind":"close","tabId":closed})),
        ))
        .unwrap();
        scope.presentation_revision = st.presentation_revision;
        let s = Snapshot::accept(
            scope.clone(),
            &st,
            Navigation::decode(call(Navigation::METHOD, json!({}))).unwrap(),
        )
        .unwrap();
        let sub = s
            .candidate(
                &scope,
                &st,
                &s.event(Action::Reopen {
                    tab_id: Some(closed),
                }),
                admission(),
            )
            .unwrap();
        let ack: PresenterStatus =
            serde_json::from_value(call(Submission::METHOD, sub.params())).unwrap();
        scope.presentation_revision = ack.presentation_revision;
        let after = Navigation::decode(call(Navigation::METHOD, json!({}))).unwrap();
        sub.verify(&st, scope.clone(), &ack, after, |_| Some(true))
            .unwrap();
        assert_ne!(ack.tabs.active_tab_id, Some(closed));
        assert_eq!(
            ack.next.viewport(),
            Some(Viewport::Scroll { position: 0.42 })
        );
        assert_eq!(ack.live, held);
        let new_id = ack.tabs.active_tab_id.unwrap();
        st = serde_json::from_value(call(
            Submission::METHOD,
            params(&ack, json!({"kind":"close","tabId":new_id})),
        ))
        .unwrap();
        assert_eq!(st.tabs.active_tab_id, None);
        assert_eq!(st.live, held);
        let archive = call(
            "record.archive",
            json!({"target":{"kind":"npc","id":second_id},"expectedRevision":scope.campaign_revision}),
        );
        let saved = call(
            "campaign.save",
            json!({"expectedRevision":archive["revision"]}),
        );
        scope.campaign_revision = saved["revision"].as_u64().unwrap();
        st = serde_json::from_value(call("presentation.status", json!({}))).unwrap();
        scope.presentation_revision = st.presentation_revision;
        let after = Snapshot::accept(
            scope.clone(),
            &st,
            Navigation::decode(call(Navigation::METHOD, json!({}))).unwrap(),
        )
        .unwrap();
        assert!(
            after
                .navigation
                .recently_closed
                .iter()
                .any(|r| r.tab.id == new_id && !r.available)
        );
        assert!(!after.enabled(&Action::Reopen {
            tab_id: Some(new_id)
        }));
        call(
            "presentation.stop",
            json!({"campaignId":st.campaign_id,"expectedPresentationRevision":st.presentation_revision}),
        );
        assert!(call("presentation.live", json!({})).is_null());
        drop(call);
        drop(input);
        assert!(child.wait().unwrap().success());
    }
}
