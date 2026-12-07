//! Bounded private Presenter view tabs and public normalized viewport.
//! Tabs are instructions, not cached authoring records or player payloads.

use super::{JsonBudget, Selection};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const MAX_TABS: usize = 32;
const MAX_VISITS: usize = 64;
const MAX_RECENT: usize = 16;
const MAX_TAB_BYTES: usize = 1024 * 1024;
type TabId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Viewport {
    Map {
        #[serde(rename = "centerX")]
        center_x: f64,
        #[serde(rename = "centerY")]
        center_y: f64,
        zoom: f64,
    },
    Scroll {
        position: f64,
    },
}

impl Viewport {
    fn validate(self, selection: &Selection) -> Result<(), String> {
        let normalized = |value: f64| value.is_finite() && (0.0..=1.0).contains(&value);
        match (self, selection) {
            (
                Self::Map {
                    center_x,
                    center_y,
                    zoom,
                },
                Selection::Map { .. },
            ) if normalized(center_x)
                && normalized(center_y)
                && zoom.is_finite()
                && (1.0..=16.0).contains(&zoom) =>
            {
                Ok(())
            }
            (
                Self::Scroll { position },
                Selection::Npc { .. }
                | Selection::Location { .. }
                | Selection::Faction { .. }
                | Selection::Item { .. }
                | Selection::Thread { .. }
                | Selection::Inventory {}
                | Selection::Directory { .. },
            ) if normalized(position) => Ok(()),
            _ => {
                Err("Invalid viewport kind or normalized position for this Presenter view.".into())
            }
        }
    }

    pub(super) fn normalize(
        viewport: Option<Self>,
        selection: &Selection,
    ) -> Result<Option<Self>, String> {
        if let Some(viewport) = viewport {
            viewport.validate(selection)?;
            match viewport {
                Self::Map {
                    center_x: 0.5,
                    center_y: 0.5,
                    zoom: 1.0,
                }
                | Self::Scroll { position: 0.0 } => return Ok(None),
                _ => {}
            }
        }
        Ok(viewport)
    }

    pub(super) fn validate_stored(
        viewport: Option<Self>,
        selection: &Selection,
    ) -> Result<(), String> {
        if Self::normalize(viewport, selection)? != viewport {
            return Err("Default Presenter viewport must be omitted.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Tab {
    id: TabId,
    selection: Selection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Viewport")]
    viewport: Option<Viewport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Tabs {
    next_id: TabId,
    active_tab_id: Option<TabId>,
    tabs: Vec<Tab>,
    #[serde(default, skip_serializing_if = "Navigation::is_empty")]
    navigation: Navigation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Navigation {
    visits: Vec<Visit>,
    history_index: Option<usize>,
    recent_closed: Vec<Tab>,
}

impl Navigation {
    fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Visit {
    selection: Selection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    viewport: Option<Viewport>,
}

/// Keep the existing status tab wire unchanged. Navigation has its own query.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(rename = "Tabs")]
pub(super) struct TabsView<'a> {
    next_id: TabId,
    active_tab_id: Option<TabId>,
    tabs: &'a [Tab],
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Direction {
    Back,
    Forward,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecentView<'a> {
    tab: &'a Tab,
    available: bool,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct NavigationView<'a> {
    campaign_id: &'a str,
    presentation_revision: u64,
    history_index: Option<usize>,
    #[schemars(range(max = 64))]
    visit_count: usize,
    can_go_back: bool,
    can_go_forward: bool,
    can_reopen: bool,
    #[schemars(length(max = 16))]
    recently_closed: Vec<RecentView<'a>>,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            next_id: 1,
            active_tab_id: None,
            tabs: Vec::new(),
            navigation: Navigation::default(),
        }
    }
}

impl Tabs {
    pub(super) fn is_default(&self) -> bool {
        self == &Self::default()
    }

    pub(super) fn validate(
        &self,
        next_selection: &Selection,
        next_viewport: Option<Viewport>,
    ) -> Result<(), String> {
        if self.next_id == 0 || self.tabs.len() > MAX_TABS {
            return Err("Invalid Presenter tab capacity or next ID.".into());
        }
        // Reject aggregate metadata before repeatedly comparing long selectors.
        JsonBudget::new(
            MAX_TAB_BYTES,
            "Presenter tabs exceed the 1 MiB serialized byte limit.",
        )
        .charge(self)?;
        let mut ids = HashSet::new();
        for (index, tab) in self.tabs.iter().enumerate() {
            if tab.id == 0
                || tab.id >= self.next_id
                || !ids.insert(tab.id)
                || self.tabs[..index]
                    .iter()
                    .any(|previous| previous.selection == tab.selection)
            {
                return Err("Presenter tab IDs and exact selections must be unique.".into());
            }
            tab.selection.validate_budget()?;
            Viewport::validate_stored(tab.viewport, &tab.selection)?;
        }
        if let Some(id) = self.active_tab_id {
            let tab = self
                .tabs
                .iter()
                .find(|tab| tab.id == id)
                .ok_or("Active Presenter tab is missing.")?;
            if &tab.selection != next_selection || tab.viewport != next_viewport {
                return Err("Active Presenter tab does not match staged Next.".into());
            }
        }
        let nav = &self.navigation;
        if nav.visits.len() > MAX_VISITS
            || nav.recent_closed.len() > MAX_RECENT
            || match nav.history_index {
                Some(i) => i >= nav.visits.len(),
                None => !nav.visits.is_empty(),
            }
        {
            return Err("Invalid Presenter navigation capacity or cursor.".into());
        }
        for (index, visit) in nav.visits.iter().enumerate() {
            visit.selection.validate_budget()?;
            Viewport::validate_stored(visit.viewport, &visit.selection)?;
            if index > 0 && nav.visits[index - 1].selection == visit.selection {
                return Err("Presenter history contains duplicate consecutive visits.".into());
            }
            // Every snapshot of a destination remembers the latest viewport.
            if nav.visits[..index]
                .iter()
                .any(|prior| prior.selection == visit.selection && prior.viewport != visit.viewport)
                || self
                    .tabs
                    .iter()
                    .chain(nav.recent_closed.iter())
                    .any(|tab| tab.selection == visit.selection && tab.viewport != visit.viewport)
            {
                return Err("Inconsistent Presenter navigation viewport.".into());
            }
        }
        for (index, tab) in nav.recent_closed.iter().enumerate() {
            if tab.id == 0
                || tab.id >= self.next_id
                || !ids.insert(tab.id)
                || self
                    .tabs
                    .iter()
                    .chain(nav.recent_closed[..index].iter())
                    .any(|prior| prior.selection == tab.selection)
            {
                return Err("Invalid or duplicate recently closed Presenter tab.".into());
            }
            tab.selection.validate_budget()?;
            Viewport::validate_stored(tab.viewport, &tab.selection)?;
        }
        Ok(())
    }

    pub(super) fn view(&self) -> TabsView<'_> {
        TabsView {
            next_id: self.next_id,
            active_tab_id: self.active_tab_id,
            tabs: &self.tabs,
        }
    }

    fn remember_initial_active(&mut self) {
        if self.navigation.visits.is_empty() {
            if let Some(tab) = self
                .tabs
                .iter()
                .find(|tab| Some(tab.id) == self.active_tab_id)
            {
                self.navigation.visits.push(Visit {
                    selection: tab.selection.clone(),
                    viewport: tab.viewport,
                });
                self.navigation.history_index = Some(0);
            }
        }
    }

    fn remember_visit(&mut self, selection: &Selection, viewport: Option<Viewport>) {
        let nav = &mut self.navigation;
        if nav
            .history_index
            .is_some_and(|index| &nav.visits[index].selection == selection)
        {
            return;
        }
        nav.visits
            .truncate(nav.history_index.map_or(0, |index| index + 1));
        nav.visits.push(Visit {
            selection: selection.clone(),
            viewport,
        });
        if nav.visits.len() > MAX_VISITS {
            nav.visits.remove(0);
        }
        nav.history_index = Some(nav.visits.len() - 1);
    }

    fn active_selection(&self) -> Option<&Selection> {
        self.tabs
            .iter()
            .find(|tab| Some(tab.id) == self.active_tab_id)
            .map(|tab| &tab.selection)
    }

    pub(super) fn activate(
        &mut self,
        tab_id: TabId,
    ) -> Result<(Selection, Option<Viewport>), String> {
        let tab = self
            .tabs
            .iter()
            .find(|tab| tab.id == tab_id)
            .ok_or("Presenter tab not found.")?;
        let selection = tab.selection.clone();
        let viewport = tab.viewport;
        let changed = self.active_tab_id != Some(tab_id);
        if changed {
            self.remember_initial_active();
        }
        self.active_tab_id = Some(tab_id);
        if changed {
            self.remember_visit(&selection, viewport);
        }
        Ok((selection, viewport))
    }

    /// Open or restore exact selection with the latest viewport, but always
    /// allocate a fresh monotonic ID when the old tab is closed.
    fn focus(
        &mut self,
        selection: Selection,
        fallback: Option<Viewport>,
    ) -> Result<Option<Viewport>, String> {
        selection.validate_budget()?;
        if let Some(tab) = self.tabs.iter().find(|tab| tab.selection == selection) {
            self.active_tab_id = Some(tab.id);
            return Ok(tab.viewport);
        }
        if self.tabs.len() == MAX_TABS {
            return Err("Presenter supports at most 32 open tabs.".into());
        }
        let id = self.next_id;
        self.next_id = id
            .checked_add(1)
            .ok_or("Presenter tab IDs are exhausted.")?;
        let viewport = self
            .navigation
            .recent_closed
            .iter()
            .find(|tab| tab.selection == selection)
            .map(|tab| tab.viewport)
            .or_else(|| {
                self.navigation
                    .visits
                    .iter()
                    .rev()
                    .find(|visit| visit.selection == selection)
                    .map(|visit| visit.viewport)
            })
            .unwrap_or(fallback);
        self.navigation
            .recent_closed
            .retain(|tab| tab.selection != selection);
        self.tabs.push(Tab {
            id,
            selection,
            viewport,
        });
        self.active_tab_id = Some(id);
        Ok(viewport)
    }

    pub(super) fn open(&mut self, selection: Selection) -> Result<Option<Viewport>, String> {
        let changed = self.active_selection() != Some(&selection);
        if changed {
            self.remember_initial_active();
        }
        let viewport = self.focus(selection.clone(), None)?;
        if changed {
            self.remember_visit(&selection, viewport);
        }
        Ok(viewport)
    }

    pub(super) fn select_deliberate(&mut self, selection: &Selection) -> Option<Option<Viewport>> {
        let changed = self.active_selection() != Some(selection);
        // An unmatched raw Stage is outside the tab workspace.
        if !self.tabs.iter().any(|tab| &tab.selection == selection) {
            return self.select(selection);
        }
        if changed {
            self.remember_initial_active();
        }
        let viewport = self.select(selection);
        if changed {
            self.remember_visit(selection, viewport.flatten());
        }
        viewport
    }

    fn destination(
        &self,
        direction: Direction,
        available: impl Fn(&Selection) -> bool,
    ) -> Option<usize> {
        let index = self.navigation.history_index?;
        let visits = &self.navigation.visits;
        match direction {
            Direction::Back => (0..index).rev().find(|i| available(&visits[*i].selection)),
            Direction::Forward => {
                (index + 1..visits.len()).find(|i| available(&visits[*i].selection))
            }
        }
    }

    pub(super) fn navigate(
        &mut self,
        direction: Direction,
        available: impl Fn(&Selection) -> bool,
    ) -> Result<Option<(Selection, Option<Viewport>)>, String> {
        let Some(index) = self.destination(direction, available) else {
            return Ok(None);
        };
        let visit = self.navigation.visits[index].clone();
        let viewport = self.focus(visit.selection.clone(), visit.viewport)?;
        self.navigation.history_index = Some(index);
        Ok(Some((visit.selection, viewport)))
    }

    pub(super) fn reopen(
        &mut self,
        tab_id: Option<TabId>,
        available: impl Fn(&Selection) -> bool,
    ) -> Result<Option<(Selection, Option<Viewport>)>, String> {
        let tab = match tab_id {
            Some(id) => {
                let tab = self
                    .navigation
                    .recent_closed
                    .iter()
                    .find(|tab| tab.id == id)
                    .ok_or("Recently closed Presenter tab not found.")?;
                if !available(&tab.selection) {
                    return Err("Recently closed Presenter destination is unavailable.".into());
                }
                Some(tab)
            }
            None => self
                .navigation
                .recent_closed
                .iter()
                .rev()
                .find(|tab| available(&tab.selection)),
        };
        let Some(tab) = tab.cloned() else {
            return Ok(None);
        };
        self.remember_initial_active();
        let viewport = self.focus(tab.selection.clone(), tab.viewport)?;
        self.remember_visit(&tab.selection, viewport);
        Ok(Some((tab.selection, viewport)))
    }

    pub(super) fn navigation_view<'a>(
        &'a self,
        campaign_id: &'a str,
        presentation_revision: u64,
        available: impl Fn(&Selection) -> bool,
    ) -> NavigationView<'a> {
        let can_navigate = |direction| {
            self.destination(direction, &available).is_some_and(|i| {
                (self.tabs.len() < MAX_TABS && self.next_id < TabId::MAX)
                    || self
                        .tabs
                        .iter()
                        .any(|tab| tab.selection == self.navigation.visits[i].selection)
            })
        };
        NavigationView {
            campaign_id,
            presentation_revision,
            history_index: self.navigation.history_index,
            visit_count: self.navigation.visits.len(),
            can_go_back: can_navigate(Direction::Back),
            can_go_forward: can_navigate(Direction::Forward),
            can_reopen: self.tabs.len() < MAX_TABS
                && self.next_id < TabId::MAX
                && self
                    .navigation
                    .recent_closed
                    .iter()
                    .any(|tab| available(&tab.selection)),
            recently_closed: self
                .navigation
                .recent_closed
                .iter()
                .rev()
                .map(|tab| RecentView {
                    tab,
                    available: available(&tab.selection),
                })
                .collect(),
        }
    }

    /// Stage outside the workspace: deliberate selection picks a matching open
    /// tab, otherwise leaves no active tab. Return both match and viewport.
    pub(super) fn select(&mut self, selection: &Selection) -> Option<Option<Viewport>> {
        let tab = self.tabs.iter().find(|tab| &tab.selection == selection);
        self.active_tab_id = tab.map(|tab| tab.id);
        tab.map(|tab| tab.viewport)
    }

    pub(super) fn set_active_viewport(&mut self, viewport: Option<Viewport>) {
        if let Some(id) = self.active_tab_id {
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                tab.viewport = viewport;
                for visit in &mut self.navigation.visits {
                    if visit.selection == tab.selection {
                        visit.viewport = viewport;
                    }
                }
            }
        }
    }

    pub(super) fn clear_active(&mut self) {
        self.active_tab_id = None;
    }

    /// A lifecycle fallback may blank Next, but is never a tab navigation.
    pub(super) fn reconcile(
        &mut self,
        next_selection: &Selection,
        next_viewport: Option<Viewport>,
    ) {
        if self.active_tab_id.is_some_and(|id| {
            !self.tabs.iter().any(|tab| {
                tab.id == id && &tab.selection == next_selection && tab.viewport == next_viewport
            })
        }) {
            self.clear_active();
        }
    }

    pub(super) fn close(&mut self, tab_id: TabId) -> Result<(), String> {
        let index = self
            .tabs
            .iter()
            .position(|tab| tab.id == tab_id)
            .ok_or("Presenter tab not found.")?;
        let closed = self.tabs.remove(index);
        self.navigation
            .recent_closed
            .retain(|tab| tab.selection != closed.selection);
        self.navigation.recent_closed.push(closed);
        if self.navigation.recent_closed.len() > MAX_RECENT {
            self.navigation.recent_closed.remove(0);
        }
        if self.active_tab_id == Some(tab_id) {
            self.clear_active();
        }
        Ok(())
    }

    pub(super) fn reorder(&mut self, tab_ids: Vec<TabId>) -> Result<(), String> {
        if tab_ids.len() != self.tabs.len()
            || tab_ids.iter().copied().collect::<HashSet<_>>().len() != tab_ids.len()
        {
            return Err(
                "Presenter tab reorder must include every open tab ID exactly once.".into(),
            );
        }
        let ordered = tab_ids
            .into_iter()
            .map(|id| {
                self.tabs
                    .iter()
                    .find(|tab| tab.id == id)
                    .cloned()
                    .ok_or("Presenter tab reorder includes an unknown ID.")
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.tabs = ordered;
        Ok(())
    }
}

/// Required JSON field accepting either a typed viewport or literal null.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub(crate) enum RequiredViewport {
    Set(Viewport),
    Clear(()),
}

impl RequiredViewport {
    pub(super) fn into_option(self) -> Option<Viewport> {
        match self {
            Self::Set(viewport) => Some(viewport),
            Self::Clear(()) => None,
        }
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum TabsAction {
    Open {
        selection: Selection,
    },
    Activate {
        #[serde(rename = "tabId")]
        tab_id: TabId,
    },
    Close {
        #[serde(rename = "tabId")]
        tab_id: TabId,
    },
    Reorder {
        #[serde(rename = "tabIds")]
        tab_ids: Vec<TabId>,
    },
    SetViewport {
        viewport: RequiredViewport,
    },
    Navigate {
        direction: Direction,
    },
    Reopen {
        #[serde(default, rename = "tabId")]
        tab_id: Option<TabId>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn npc(id: impl Into<String>) -> Selection {
        Selection::Npc { npc_id: id.into() }
    }

    #[test]
    fn tab_identity_capacity_order_and_aggregate_are_strict() {
        let mut tabs = Tabs::default();
        for index in 0..32 {
            let selection = npc(format!(" {index} "));
            tabs.open(selection.clone()).unwrap();
            tabs.validate(&selection, None).unwrap();
        }
        assert!(tabs.open(npc("overflow")).is_err());
        assert_eq!(tabs.open(npc(" 0 ")).unwrap(), None);
        assert_eq!(tabs.active_tab_id, Some(1));
        assert!(tabs.reorder(vec![1; 32]).is_err());
        tabs.reorder((1..=32).rev().collect()).unwrap();
        assert_eq!(tabs.active_tab_id, Some(1));
        tabs.close(1).unwrap();
        assert_eq!(tabs.active_tab_id, None);
        tabs.open(npc(" 0 ")).unwrap();
        assert_eq!(tabs.active_tab_id, Some(33));
        tabs.validate(&npc(" 0 "), None).unwrap();

        let mut huge = Tabs::default();
        huge.open(npc("A".repeat(600_000))).unwrap();
        let second = npc("B".repeat(600_000));
        huge.open(second.clone()).unwrap();
        assert!(huge.validate(&second, None).unwrap_err().contains("1 MiB"));
        assert!(tabs.validate(&npc("0"), None).is_err());
    }

    #[test]
    fn navigation_retention_and_metadata_validation_are_bounded() {
        let mut tabs = Tabs::default();
        for index in 0..80 {
            let selection = npc(format!("exact {index} "));
            tabs.open(selection.clone()).unwrap();
            let id = tabs.active_tab_id.unwrap();
            tabs.close(id).unwrap();
        }
        assert_eq!(tabs.navigation.visits.len(), MAX_VISITS);
        assert_eq!(tabs.navigation.recent_closed.len(), MAX_RECENT);
        assert_eq!(tabs.navigation.history_index, Some(MAX_VISITS - 1));
        tabs.validate(&Selection::default(), None).unwrap();
        let (selection, _) = tabs
            .navigate(Direction::Back, |s| s == &npc("exact 20 "))
            .unwrap()
            .unwrap();
        assert_eq!(selection, npc("exact 20 "));
        assert_eq!(tabs.active_tab_id, Some(81));
        tabs.validate(&selection, None).unwrap();
        let original = tabs.clone();
        let mut invalid = original.clone();
        invalid.navigation.history_index = Some(MAX_VISITS);
        assert!(invalid.validate(&selection, None).is_err());
        let mut invalid = original.clone();
        invalid.navigation.recent_closed[0].id = 81;
        assert!(invalid.validate(&selection, None).is_err());
        let mut invalid = original.clone();
        invalid.navigation.visits[0].viewport = Some(Viewport::Map {
            center_x: 0.5,
            center_y: 0.5,
            zoom: 2.0,
        });
        assert!(invalid.validate(&selection, None).is_err());
        let mut invalid = original.clone();
        invalid.navigation.visits[1] = invalid.navigation.visits[0].clone();
        assert!(invalid.validate(&selection, None).is_err());
        let mut invalid = original.clone();
        invalid.navigation.visits.push(Visit {
            selection: npc("overflow"),
            viewport: None,
        });
        assert!(invalid.validate(&selection, None).is_err());
        // Same destination's latest viewport applies in every retained visit.
        tabs.open(npc("branch")).unwrap();
        assert_eq!(
            tabs.navigation.visits.last().unwrap().selection,
            npc("branch")
        );
        assert!(tabs.destination(Direction::Forward, |_| true).is_none());
        tabs.validate(&npc("branch"), None).unwrap();
    }

    #[test]
    fn viewport_wire_is_required_nullable_and_category_checked() {
        let schema = serde_json::to_value(schemars::schema_for!(TabsAction)).unwrap();
        assert!(
            schema["$defs"]["RequiredViewport"]["anyOf"]
                .as_array()
                .unwrap()
                .contains(&json!({"type":"null"})),
            "{schema}"
        );

        assert!(serde_json::from_value::<TabsAction>(json!({"kind":"setViewport"})).is_err());
        assert!(serde_json::from_value::<TabsAction>(
            json!({"kind":"setViewport","viewport":null})
        )
        .is_ok());
        assert!(serde_json::from_value::<TabsAction>(json!({"kind":"setViewport","viewport":{"kind":"map","centerX":0.5,"centerY":0.5,"zoom":1.0,"recordId":"private"}})).is_err());
        let map = Selection::Map {
            map_id: "map".into(),
        };
        assert_eq!(
            Viewport::normalize(
                Some(Viewport::Map {
                    center_x: 0.5,
                    center_y: 0.5,
                    zoom: 1.0
                }),
                &map
            )
            .unwrap(),
            None
        );
        assert!(Viewport::normalize(
            Some(Viewport::Map {
                center_x: f64::NAN,
                center_y: 0.5,
                zoom: 1.0
            }),
            &map
        )
        .is_err());
        assert!(Viewport::normalize(
            Some(Viewport::Map {
                center_x: 0.5,
                center_y: 0.5,
                zoom: 16.1
            }),
            &map
        )
        .is_err());
        assert!(
            Viewport::normalize(Some(Viewport::Scroll { position: 1.1 }), &npc("npc")).is_err()
        );
        assert!(Viewport::normalize(Some(Viewport::Scroll { position: 0.5 }), &map).is_err());
        assert!(Viewport::normalize(
            Some(Viewport::Scroll { position: 0.5 }),
            &Selection::default()
        )
        .is_err());
        let mut tabs = Tabs::default();
        tabs.open(npc("npc")).unwrap();
        tabs.set_active_viewport(Some(Viewport::Scroll { position: 0.8 }));
        assert!(tabs.validate(&npc("npc"), None).is_err());
        tabs.reconcile(&Selection::default(), None);
        assert_eq!(tabs.active_tab_id, None);
        tabs.validate(&Selection::default(), None).unwrap();
    }
}
