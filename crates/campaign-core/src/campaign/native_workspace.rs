//! Native, renderer-independent workspace state.
//!
//! A named layout has an explicitly saved arrangement and a working copy. Tabs,
//! navigation and view positions identify records rather than containing record
//! data. Nothing in this module edits campaign records or the projector.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[path = "native_workspace_legacy.rs"]
mod legacy_import;

const MAX_LAYOUTS: usize = 16;
const MAX_TABS: usize = 128;
const MAX_DEPTH: usize = 16;
const MAX_HISTORY: usize = 100;
const MAX_RECENT: usize = 32;

type Id = u32;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum RecordKind {
    Npc,
    Creature,
    /// Creature catalog definition; existing "creature" remains an instance.
    CreatureDefinition,
    Scene,
    Location,
    Faction,
    Map,
    Item,
    Thread,
    Session,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum DirectoryKind {
    Characters,
    Locations,
    Factions,
    Maps,
    Items,
    Threads,
    Sessions,
    Search,
    Archive,
    Puzzles,
    Scenes,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum Destination {
    Record {
        record_kind: RecordKind,
        record_id: String,
    },
    Directory {
        directory: DirectoryKind,
    },
    Inventory {},
    Settings {},
}

impl Destination {
    fn validate(&self) -> Result<(), String> {
        if let Self::Record { record_id, .. } = self {
            if record_id.is_empty() || record_id.len() > 256 {
                return Err("Invalid workspace record ID.".into());
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ViewPosition {
    #[serde(default)]
    pub scroll_x: f64,
    #[serde(default)]
    pub scroll_y: f64,
    #[serde(default)]
    pub camera: Option<Camera>,
    #[serde(default)]
    pub selected_pin_id: Option<String>,
    #[serde(default)]
    pub selected_record_id: Option<String>,
    #[serde(default)]
    pub inspector: Option<Inspector>,
    #[serde(default)]
    pub catalog: Option<CatalogPosition>,
    #[serde(default)]
    pub filter: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Camera {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Inspector {
    pub open: bool,
    pub width: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CatalogPosition {
    pub column_ids: Vec<String>,
    pub sort_key: Option<String>,
    pub descending: bool,
}

impl ViewPosition {
    fn validate(&self) -> Result<(), String> {
        let invalid_id = |id: &String| id.is_empty() || id.len() > 256;
        if !(0.0..=1e9).contains(&self.scroll_x)
            || !(0.0..=1e9).contains(&self.scroll_y)
            || self.filter.len() > 1024
            || self.selected_pin_id.as_ref().is_some_and(invalid_id)
            || self.selected_record_id.as_ref().is_some_and(invalid_id)
            || self
                .inspector
                .as_ref()
                .is_some_and(|inspector| !(160.0..=1000.0).contains(&inspector.width))
            || self.catalog.as_ref().is_some_and(|catalog| {
                catalog.column_ids.len() > 64
                    || catalog.sort_key.as_ref().is_some_and(invalid_id)
                    || catalog.column_ids.iter().any(invalid_id)
                    || catalog.column_ids.iter().collect::<HashSet<_>>().len()
                        != catalog.column_ids.len()
            })
            || self.camera.as_ref().is_some_and(|camera| {
                // The normalized viewport center can extend past the map
                // edges while panning or zooming at the pointer.
                !(-1e6..=1e6).contains(&camera.x)
                    || !(-1e6..=1e6).contains(&camera.y)
                    || !(0.001..=1000.0).contains(&camera.zoom)
            })
        {
            return Err("Invalid workspace view position.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Tab {
    id: Id,
    destination: Destination,
    position: ViewPosition,
}

impl Tab {
    fn validate(&self) -> Result<(), String> {
        self.destination.validate()?;
        self.position.validate()?;
        if self.position.catalog.is_some()
            && !matches!(
                self.destination,
                Destination::Directory {
                    directory: DirectoryKind::Items
                }
            )
        {
            return Err("Catalog view options belong to an item directory tab.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum Side {
    Before,
    After,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Node {
    Pane {
        id: Id,
        tabs: Vec<Tab>,
        active_tab: Option<Id>,
    },
    Split {
        id: Id,
        axis: Axis,
        ratio: f64,
        first: Box<Node>,
        second: Box<Node>,
    },
}

impl Node {
    fn empty_pane(id: Id) -> Self {
        Self::Pane {
            id,
            tabs: Vec::new(),
            active_tab: None,
        }
    }

    fn pane(&self, pane_id: Id) -> Option<&Self> {
        match self {
            Self::Pane { id, .. } => (*id == pane_id).then_some(self),
            Self::Split { first, second, .. } => {
                first.pane(pane_id).or_else(|| second.pane(pane_id))
            }
        }
    }

    fn pane_mut(&mut self, pane_id: Id) -> Option<&mut Self> {
        match self {
            Self::Pane { id, .. } if *id == pane_id => Some(self),
            Self::Pane { .. } => None,
            Self::Split { first, second, .. } => {
                first.pane_mut(pane_id).or_else(|| second.pane_mut(pane_id))
            }
        }
    }

    fn first_pane(&self) -> Id {
        match self {
            Self::Pane { id, .. } => *id,
            Self::Split { first, .. } => first.first_pane(),
        }
    }

    fn find_tab(&self, tab_id: Id) -> Option<(Id, &Tab)> {
        match self {
            Self::Pane { id, tabs, .. } => tabs
                .iter()
                .find(|tab| tab.id == tab_id)
                .map(|tab| (*id, tab)),
            Self::Split { first, second, .. } => {
                first.find_tab(tab_id).or_else(|| second.find_tab(tab_id))
            }
        }
    }

    fn contains_id(&self, id: Id) -> bool {
        match self {
            Self::Pane {
                id: pane_id, tabs, ..
            } => *pane_id == id || tabs.iter().any(|tab| tab.id == id),
            Self::Split {
                id: split_id,
                first,
                second,
                ..
            } => *split_id == id || first.contains_id(id) || second.contains_id(id),
        }
    }

    fn find_destination(&self, destination: &Destination) -> Option<(Id, &Tab)> {
        match self {
            Self::Pane { id, tabs, .. } => tabs
                .iter()
                .find(|tab| &tab.destination == destination)
                .map(|tab| (*id, tab)),
            Self::Split { first, second, .. } => first
                .find_destination(destination)
                .or_else(|| second.find_destination(destination)),
        }
    }

    fn tab_count(&self) -> usize {
        match self {
            Self::Pane { tabs, .. } => tabs.len(),
            Self::Split { first, second, .. } => first.tab_count() + second.tab_count(),
        }
    }

    fn tabs(&self, result: &mut Vec<(Id, Tab)>) {
        match self {
            Self::Pane { id, tabs, .. } => {
                result.extend(tabs.iter().cloned().map(|tab| (*id, tab)));
            }
            Self::Split { first, second, .. } => {
                first.tabs(result);
                second.tabs(result);
            }
        }
    }

    fn focus(&mut self, pane_id: Id, tab_id: Id) {
        if let Some(Self::Pane { active_tab, .. }) = self.pane_mut(pane_id) {
            *active_tab = Some(tab_id);
        }
    }

    fn remove_tab(&mut self, pane_id: Id, tab_id: Id) -> Result<Tab, String> {
        let Some(Self::Pane {
            tabs, active_tab, ..
        }) = self.pane_mut(pane_id)
        else {
            return Err("Workspace pane not found.".into());
        };
        let position = tabs
            .iter()
            .position(|tab| tab.id == tab_id)
            .ok_or("Workspace tab not found.")?;
        let removed = tabs.remove(position);
        if *active_tab == Some(tab_id) {
            *active_tab = tabs
                .get(position.min(tabs.len().saturating_sub(1)))
                .map(|tab| tab.id);
        }
        Ok(removed)
    }

    fn insert_tab(&mut self, pane_id: Id, tab: Tab, index: Option<usize>) -> Result<(), String> {
        let Some(Self::Pane {
            tabs, active_tab, ..
        }) = self.pane_mut(pane_id)
        else {
            return Err("Workspace pane not found.".into());
        };
        let index = index.unwrap_or(tabs.len());
        if index > tabs.len() {
            return Err("Workspace tab index is out of range.".into());
        }
        *active_tab = Some(tab.id);
        tabs.insert(index, tab);
        Ok(())
    }

    // Empty leaves collapse into their sibling, but an entirely empty layout
    // still retains one pane as a usable destination for the next opened tab.
    fn collapse_empty(&mut self) {
        let mut replacement = None;
        if let Self::Split { first, second, .. } = self {
            first.collapse_empty();
            second.collapse_empty();
            if first.tab_count() == 0 {
                replacement = Some(std::mem::replace(second, Box::new(Self::empty_pane(0))));
            } else if second.tab_count() == 0 {
                replacement = Some(std::mem::replace(first, Box::new(Self::empty_pane(0))));
            }
        }
        if let Some(node) = replacement {
            *self = *node;
        }
    }

    fn resize(&mut self, split_id: Id, new_ratio: f64) -> bool {
        match self {
            Self::Split { id, ratio, .. } if *id == split_id => {
                *ratio = new_ratio;
                true
            }
            Self::Split { first, second, .. } => {
                first.resize(split_id, new_ratio) || second.resize(split_id, new_ratio)
            }
            Self::Pane { .. } => false,
        }
    }

    fn validate(
        &self,
        depth: usize,
        next_id: Id,
        ids: &mut HashSet<Id>,
        destinations: &mut HashSet<Destination>,
    ) -> Result<(), String> {
        if depth > MAX_DEPTH {
            return Err("Workspace split depth limit exceeded.".into());
        }
        let mut add_id = |id| {
            if id == 0 || id >= next_id || !ids.insert(id) {
                Err("Invalid or duplicate workspace node/tab ID.".to_owned())
            } else {
                Ok(())
            }
        };
        match self {
            Self::Pane {
                id,
                tabs,
                active_tab,
            } => {
                add_id(*id)?;
                if tabs.len() > MAX_TABS
                    || tabs.is_empty() != active_tab.is_none()
                    || active_tab.is_some_and(|id| !tabs.iter().any(|tab| tab.id == id))
                    || (depth > 1 && tabs.is_empty())
                {
                    return Err("Invalid workspace pane/tab selection.".into());
                }
                for tab in tabs {
                    add_id(tab.id)?;
                    tab.validate()?;
                    if !destinations.insert(tab.destination.clone())
                        || destinations.len() > MAX_TABS
                    {
                        return Err("Duplicate destination or workspace tab limit exceeded.".into());
                    }
                }
            }
            Self::Split {
                id,
                ratio,
                first,
                second,
                ..
            } => {
                add_id(*id)?;
                if !(0.05..=0.95).contains(ratio) {
                    return Err("Workspace split ratio must be between 0.05 and 0.95.".into());
                }
                first.validate(depth + 1, next_id, ids, destinations)?;
                second.validate(depth + 1, next_id, ids, destinations)?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Sidebar {
    open: bool,
    #[schemars(range(min = 200, max = 400))]
    width: f64,
}

impl Sidebar {
    fn is_default(&self) -> bool {
        self == &Self::default()
    }
    fn valid(&self) -> bool {
        (200.0..=400.0).contains(&self.width)
    }
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            open: true,
            width: 256.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Arrangement {
    tree: Node,
    focused_pane: Id,
    sidebar: Sidebar,
}

impl Arrangement {
    fn empty(pane_id: Id) -> Self {
        Self {
            tree: Node::empty_pane(pane_id),
            focused_pane: pane_id,
            sidebar: Sidebar::default(),
        }
    }

    fn active_tab(&self) -> Option<&Tab> {
        let Some(Node::Pane {
            active_tab: Some(active),
            tabs,
            ..
        }) = self.tree.pane(self.focused_pane)
        else {
            return None;
        };
        tabs.iter().find(|tab| tab.id == *active)
    }

    fn repair_focus(&mut self) {
        if self.tree.pane(self.focused_pane).is_none() {
            self.focused_pane = self.tree.first_pane();
        }
    }

    fn validate(&self, next_id: Id, layout_ids: &HashSet<Id>) -> Result<(), String> {
        // Layout identities are reserved even when the same arrangement is
        // copied into another named layout. Node/tab IDs may be shared between
        // those copies, but not confused with a layout identity.
        self.tree
            .validate(1, next_id, &mut layout_ids.clone(), &mut HashSet::new())?;
        if self.tree.pane(self.focused_pane).is_none() || !self.sidebar.valid() {
            return Err("Invalid workspace focused pane or sidebar.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct NamedLayout {
    id: Id,
    name: String,
    saved: Arrangement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Visit {
    layout_id: Id,
    pane_id: Id,
    // Retain view position even after closure. All entries for this tab are
    // refreshed on position changes; history never restores record versions.
    tab: Tab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum SwitchDisposition {
    Save,
    Discard,
    KeepEditing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum Direction {
    Back,
    Forward,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum Action {
    Open {
        destination: Destination,
        pane_id: Option<Id>,
    },
    Focus {
        tab_id: Id,
    },
    Close {
        tab_id: Id,
    },
    Reopen {
        disposition: Option<SwitchDisposition>,
    },
    /// Reopen a specific retained visit instead of choosing the latest.
    /// Layout and tab IDs together identify the private workspace visit.
    ReopenRecent {
        layout_id: Id,
        tab_id: Id,
        disposition: Option<SwitchDisposition>,
    },
    Move {
        tab_id: Id,
        pane_id: Id,
        index: usize,
    },
    Split {
        tab_id: Id,
        target_pane_id: Id,
        axis: Axis,
        side: Side,
    },
    Resize {
        split_id: Id,
        ratio: f64,
    },
    SetPosition {
        tab_id: Id,
        position: ViewPosition,
    },
    SetSidebar {
        open: bool,
        width: f64,
    },
    /// Private Presenter-shell preference, not a presentation command and
    /// not part of any named GM layout.
    SetPresenterSidebar {
        open: bool,
        #[schemars(range(min = 200, max = 400))]
        width: f64,
    },
    Navigate {
        direction: Direction,
        disposition: Option<SwitchDisposition>,
    },
    CreateLayout {
        name: String,
        disposition: Option<SwitchDisposition>,
    },
    SaveLayout {},
    SaveLayoutAs {
        name: String,
    },
    SwitchLayout {
        layout_id: Id,
        disposition: Option<SwitchDisposition>,
    },
    RenameLayout {
        layout_id: Id,
        name: String,
    },
    DeleteLayout {
        layout_id: Id,
    },
    RevertLayout {},
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct State {
    next_id: Id,
    active_layout: Id,
    layouts: Vec<NamedLayout>,
    working: Arrangement,
    history: Vec<Visit>,
    history_index: Option<usize>,
    recently_closed: Vec<Visit>,
    // v27 private mode preference. Omit the default to preserve the exact
    // historical v1–26 workspace representation and recovery digest.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_presenter_sidebar"
    )]
    #[schemars(with = "Sidebar")]
    presenter_sidebar: Option<Sidebar>,
}

// Preserve presence for format-version guards (even an explicitly supplied
// default), while retaining direct typed duplicate-field rejection. A present
// preference must be an object, never null.
fn deserialize_presenter_sidebar<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Sidebar>, D::Error> {
    Sidebar::deserialize(deserializer).map(Some)
}

impl Default for State {
    fn default() -> Self {
        let arrangement = Arrangement::empty(2);
        Self {
            next_id: 3,
            active_layout: 1,
            layouts: vec![NamedLayout {
                id: 1,
                name: "Default".into(),
                saved: arrangement.clone(),
            }],
            working: arrangement,
            history: Vec::new(),
            history_index: None,
            recently_closed: Vec::new(),
            presenter_sidebar: None,
        }
    }
}

impl State {
    /// Recovery v1 captures GM workspace only, never Presenter mode state.
    /// Do not mutate the original workspace or change the historic wire.
    pub(super) fn gm_recovery_snapshot(&self) -> Self {
        let mut snapshot = self.clone();
        snapshot.presenter_sidebar = None;
        snapshot
    }
    pub(super) fn has_presenter_sidebar_preference(&self) -> bool {
        self.presenter_sidebar.is_some()
    }

    /// Best-effort import of an earlier Dockview arrangement; the caller keeps
    /// the original workspace document untouched. Only known semantic
    /// destinations and bounded view positions cross this boundary.
    pub(super) fn import_legacy(
        workspace: &serde_json::Value,
        sidebar_open: bool,
        sidebar_width: f64,
        available: impl Fn(&Destination) -> bool,
    ) -> Self {
        legacy_import::import(workspace, sidebar_open, sidebar_width, &available)
    }

    fn allocate(&mut self) -> Result<Id, String> {
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or("Workspace ID limit reached.")?;
        Ok(id)
    }

    fn layout(&self, id: Id) -> Option<&NamedLayout> {
        self.layouts.iter().find(|layout| layout.id == id)
    }

    pub(super) fn layout_dirty(&self) -> bool {
        self.layout(self.active_layout)
            .is_some_and(|layout| layout.saved != self.working)
    }

    // A name is a display label only; IDs identify layouts and destinations.
    fn check_name(&self, name: &str, excluding: Option<Id>) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() || name.len() > 120 {
            return Err("Workspace layout name must be between 1 and 120 bytes.".into());
        }
        if self.layouts.iter().any(|layout| {
            Some(layout.id) != excluding && layout.name.to_lowercase() == name.to_lowercase()
        }) {
            return Err("Workspace layout name is already in use.".into());
        }
        Ok(name.into())
    }

    fn save_layout(&mut self) {
        let layout = self
            .layouts
            .iter_mut()
            .find(|layout| layout.id == self.active_layout)
            .expect("validated active layout");
        layout.saved = self.working.clone();
    }

    fn prepare_switch(&mut self, disposition: Option<SwitchDisposition>) -> Result<bool, String> {
        if disposition == Some(SwitchDisposition::KeepEditing) {
            return Ok(false);
        }
        if self.layout_dirty() {
            match disposition {
                Some(SwitchDisposition::Save) => self.save_layout(),
                Some(SwitchDisposition::Discard) => {}
                Some(SwitchDisposition::KeepEditing) => unreachable!(),
                None => {
                    return Err(
                        "Current workspace layout has unsaved changes; choose save or discard."
                            .into(),
                    )
                }
            }
        }
        Ok(true)
    }

    fn switch(&mut self, id: Id, disposition: Option<SwitchDisposition>) -> Result<bool, String> {
        if self.active_layout == id {
            return Ok(true);
        }
        let arrangement = self
            .layout(id)
            .ok_or("Workspace layout not found.")?
            .saved
            .clone();
        if !self.prepare_switch(disposition)? {
            return Ok(false);
        }
        self.active_layout = id;
        self.working = arrangement;
        self.refresh_restored_tabs();
        Ok(true)
    }

    fn record_visit(&mut self) {
        let Some(tab) = self.working.active_tab() else {
            return;
        };
        let visit = Visit {
            layout_id: self.active_layout,
            pane_id: self.working.focused_pane,
            tab: tab.clone(),
        };
        if self
            .history_index
            .and_then(|index| self.history.get(index))
            .is_some_and(|current| {
                current.layout_id == visit.layout_id
                    && current.tab.destination == visit.tab.destination
            })
        {
            return;
        }
        self.history
            .truncate(self.history_index.map_or(0, |index| index + 1));
        self.history.push(visit);
        if self.history.len() > MAX_HISTORY {
            self.history.remove(0);
        }
        self.history_index = Some(self.history.len() - 1);
    }

    fn record_closed(&mut self, pane_id: Id, tab: Tab) {
        self.recently_closed.retain(|visit| {
            visit.layout_id != self.active_layout || visit.tab.destination != tab.destination
        });
        self.recently_closed.push(Visit {
            layout_id: self.active_layout,
            pane_id,
            tab,
        });
        if self.recently_closed.len() > MAX_RECENT {
            self.recently_closed.remove(0);
        }
    }

    fn remove_closed(&mut self, destination: &Destination) {
        self.recently_closed.retain(|visit| {
            visit.layout_id != self.active_layout || &visit.tab.destination != destination
        });
    }

    fn refresh_history(&mut self, pane_id: Id, tab: &Tab) {
        for visit in self.history.iter_mut().chain(&mut self.recently_closed) {
            if visit.layout_id == self.active_layout && visit.tab.destination == tab.destination {
                visit.pane_id = pane_id;
                visit.tab = tab.clone();
            }
        }
    }

    fn refresh_restored_tabs(&mut self) {
        let mut tabs = Vec::new();
        self.working.tree.tabs(&mut tabs);
        for (pane, tab) in tabs {
            self.refresh_history(pane, &tab);
            self.remove_closed(&tab.destination);
        }
    }

    fn focus_tab(&mut self, pane_id: Id, tab_id: Id) {
        self.working.tree.focus(pane_id, tab_id);
        self.working.focused_pane = pane_id;
    }

    fn open(
        &mut self,
        destination: Destination,
        pane_id: Option<Id>,
        remembered: Option<Tab>,
    ) -> Result<(), String> {
        if let Some((pane, tab)) = self.working.tree.find_destination(&destination) {
            let tab = tab.clone();
            self.focus_tab(pane, tab.id);
            self.refresh_history(pane, &tab);
        } else {
            let pane = pane_id.unwrap_or(self.working.focused_pane);
            let tab = match remembered {
                Some(tab) if !self.working.tree.contains_id(tab.id) => tab,
                Some(tab) => Tab {
                    id: self.allocate()?,
                    ..tab
                },
                None => Tab {
                    id: self.allocate()?,
                    destination: destination.clone(),
                    position: ViewPosition::default(),
                },
            };
            self.working.tree.insert_tab(pane, tab.clone(), None)?;
            self.working.focused_pane = pane;
            self.refresh_history(pane, &tab);
        }
        self.remove_closed(&destination);
        Ok(())
    }

    fn nav_index(
        &self,
        direction: Direction,
        available: &impl Fn(&Destination) -> bool,
    ) -> Option<usize> {
        let index = self.history_index?;
        let valid = |index: &usize| {
            let visit = &self.history[*index];
            self.layout(visit.layout_id).is_some()
                && available(&visit.tab.destination)
                && !(visit.layout_id == self.active_layout
                    && self
                        .working
                        .active_tab()
                        .is_some_and(|tab| tab.destination == visit.tab.destination))
        };
        match direction {
            Direction::Back => {
                // Closing/rearranging a tab may change focus without a visit.
                // In that case the last visited destination is the Back target.
                (0..=index).rev().find(valid)
            }
            Direction::Forward => (index + 1..self.history.len()).find(valid),
        }
    }

    pub(super) fn can_navigate(
        &self,
        direction: Direction,
        available: &impl Fn(&Destination) -> bool,
    ) -> bool {
        self.nav_index(direction, available).is_some()
    }

    fn restore_visit(
        &mut self,
        visit: Visit,
        disposition: Option<SwitchDisposition>,
    ) -> Result<bool, String> {
        if !self.switch(visit.layout_id, disposition)? {
            return Ok(false);
        }
        let pane = self.working.tree.pane(visit.pane_id).map(|_| visit.pane_id);
        self.open(visit.tab.destination.clone(), pane, Some(visit.tab))?;
        Ok(true)
    }

    fn can_reopen_visit(&self, visit: &Visit, available: &impl Fn(&Destination) -> bool) -> bool {
        if !available(&visit.tab.destination) {
            return false;
        }
        let arrangement = if visit.layout_id == self.active_layout {
            &self.working
        } else if let Some(layout) = self.layout(visit.layout_id) {
            &layout.saved
        } else {
            return false;
        };
        arrangement
            .tree
            .find_destination(&visit.tab.destination)
            .is_none()
    }

    /// Validate structural invariants before accepting a persisted snapshot;
    /// missing domain records are expected and are skipped during navigation.
    pub(super) fn validate(&self) -> Result<(), String> {
        if self
            .presenter_sidebar
            .as_ref()
            .is_some_and(|sidebar| !sidebar.valid() || sidebar.is_default())
            || self.next_id < 3
            || self.layouts.is_empty()
            || self.layouts.len() > MAX_LAYOUTS
            || self.layout(self.active_layout).is_none()
            || self.history.len() > MAX_HISTORY
            || self.recently_closed.len() > MAX_RECENT
            || self.history.is_empty() != self.history_index.is_none()
            || self
                .history_index
                .is_some_and(|index| index >= self.history.len())
        {
            return Err("Invalid native workspace state.".into());
        }
        let mut layout_ids = HashSet::new();
        let mut names = HashSet::new();
        for layout in &self.layouts {
            if layout.id == 0
                || layout.id >= self.next_id
                || !layout_ids.insert(layout.id)
                || layout.name.trim() != layout.name
                || layout.name.is_empty()
                || layout.name.len() > 120
                || !names.insert(layout.name.to_lowercase())
            {
                return Err("Invalid or duplicate workspace layout identity/name.".into());
            }
        }
        // Reserve IDs of deleted layouts still present in navigation history,
        // too: generated IDs are monotonic and never recycled.
        for visit in self.history.iter().chain(&self.recently_closed) {
            if visit.layout_id == 0
                || visit.layout_id >= self.next_id
                || visit.pane_id == 0
                || visit.pane_id >= self.next_id
                || visit.tab.id == 0
                || visit.tab.id >= self.next_id
            {
                return Err("Invalid workspace visit identity.".into());
            }
            layout_ids.insert(visit.layout_id);
            visit.tab.validate()?;
        }
        for layout in &self.layouts {
            layout.saved.validate(self.next_id, &layout_ids)?;
        }
        self.working.validate(self.next_id, &layout_ids)?;
        for visit in self.history.iter().chain(&self.recently_closed) {
            if layout_ids.contains(&visit.pane_id) || layout_ids.contains(&visit.tab.id) {
                return Err("Workspace visit conflicts with a layout identity.".into());
            }
        }
        Ok(())
    }

    /// Execute a semantic action atomically. A rejected action leaves layout,
    /// selection, history and generated IDs unchanged.
    pub(super) fn apply(
        &mut self,
        action: Action,
        available: impl Fn(&Destination) -> bool,
    ) -> Result<bool, String> {
        let mut next = self.clone();
        next.execute(action, &available)?;
        next.validate()?;
        let changed = next != *self;
        *self = next;
        Ok(changed)
    }

    fn execute(
        &mut self,
        action: Action,
        available: &impl Fn(&Destination) -> bool,
    ) -> Result<(), String> {
        match action {
            Action::Open {
                destination,
                pane_id,
            } => {
                if !available(&destination) {
                    return Err("Workspace destination is unavailable.".into());
                }
                if pane_id.is_some_and(|id| self.working.tree.pane(id).is_none()) {
                    return Err("Workspace pane not found.".into());
                }
                if self
                    .working
                    .active_tab()
                    .is_some_and(|tab| tab.destination == destination)
                {
                    return Ok(());
                }
                let remembered = self
                    .recently_closed
                    .iter()
                    .rev()
                    .chain(self.history.iter().rev())
                    .find(|visit| {
                        visit.layout_id == self.active_layout
                            && visit.tab.destination == destination
                    })
                    .map(|visit| visit.tab.clone());
                self.open(destination, pane_id, remembered)?;
                self.record_visit();
            }
            Action::Focus { tab_id } => {
                let (pane, tab) = self
                    .working
                    .tree
                    .find_tab(tab_id)
                    .ok_or("Workspace tab not found.")?;
                if !available(&tab.destination) {
                    return Err("Workspace destination is unavailable.".into());
                }
                if self
                    .working
                    .active_tab()
                    .is_some_and(|active| active.id == tab_id)
                {
                    return Ok(());
                }
                self.focus_tab(pane, tab_id);
                self.record_visit();
            }
            Action::Close { tab_id } => {
                let (pane, _) = self
                    .working
                    .tree
                    .find_tab(tab_id)
                    .ok_or("Workspace tab not found.")?;
                let tab = self.working.tree.remove_tab(pane, tab_id)?;
                self.record_closed(pane, tab);
                self.working.tree.collapse_empty();
                self.working.repair_focus();
            }
            Action::Reopen { disposition } => {
                let candidate = self
                    .recently_closed
                    .iter()
                    .rev()
                    .find(|visit| self.can_reopen_visit(visit, available))
                    .cloned();
                if let Some(visit) = candidate {
                    if self.restore_visit(visit, disposition)? {
                        self.record_visit();
                    }
                }
            }
            Action::ReopenRecent {
                layout_id,
                tab_id,
                disposition,
            } => {
                let mut matching = self
                    .recently_closed
                    .iter()
                    .filter(|visit| visit.layout_id == layout_id && visit.tab.id == tab_id);
                let visit = matching
                    .next()
                    .filter(|visit| self.can_reopen_visit(visit, available))
                    .cloned()
                    .ok_or("Recently closed workspace tab is unavailable.")?;
                if matching.next().is_some() {
                    return Err("Recently closed workspace tab identity is ambiguous.".into());
                }
                if self.restore_visit(visit, disposition)? {
                    self.record_visit();
                }
            }
            Action::Move {
                tab_id,
                pane_id,
                index,
            } => {
                let (source, _) = self
                    .working
                    .tree
                    .find_tab(tab_id)
                    .ok_or("Workspace tab not found.")?;
                if self.working.tree.pane(pane_id).is_none() {
                    return Err("Workspace pane not found.".into());
                }
                let tab = self.working.tree.remove_tab(source, tab_id)?;
                self.working
                    .tree
                    .insert_tab(pane_id, tab.clone(), Some(index))?;
                self.working.tree.collapse_empty();
                self.working.focused_pane = pane_id;
                self.refresh_history(pane_id, &tab);
            }
            Action::Split {
                tab_id,
                target_pane_id,
                axis,
                side,
            } => {
                let (source, _) = self
                    .working
                    .tree
                    .find_tab(tab_id)
                    .ok_or("Workspace tab not found.")?;
                let target = self
                    .working
                    .tree
                    .pane(target_pane_id)
                    .ok_or("Workspace pane not found.")?;
                if target.tab_count() == usize::from(source == target_pane_id) {
                    return Err("Cannot split a pane without a remaining tab.".into());
                }
                let tab = self.working.tree.remove_tab(source, tab_id)?;
                self.working.tree.collapse_empty();
                let new_pane_id = self.allocate()?;
                let split_id = self.allocate()?;
                let target = self
                    .working
                    .tree
                    .pane_mut(target_pane_id)
                    .ok_or("Workspace pane not found.")?;
                let old = std::mem::replace(target, Node::empty_pane(0));
                let new = Node::Pane {
                    id: new_pane_id,
                    tabs: vec![tab.clone()],
                    active_tab: Some(tab_id),
                };
                let (first, second) = match side {
                    Side::Before => (new, old),
                    Side::After => (old, new),
                };
                *target = Node::Split {
                    id: split_id,
                    axis,
                    ratio: 0.5,
                    first: Box::new(first),
                    second: Box::new(second),
                };
                self.working.focused_pane = new_pane_id;
                self.refresh_history(new_pane_id, &tab);
            }
            Action::Resize { split_id, ratio } => {
                if !self.working.tree.resize(split_id, ratio) {
                    return Err("Workspace split not found.".into());
                }
            }
            Action::SetPosition { tab_id, position } => {
                position.validate()?;
                let (pane, _) = self
                    .working
                    .tree
                    .find_tab(tab_id)
                    .ok_or("Workspace tab not found.")?;
                let Some(Node::Pane { tabs, .. }) = self.working.tree.pane_mut(pane) else {
                    unreachable!()
                };
                let tab = tabs
                    .iter_mut()
                    .find(|tab| tab.id == tab_id)
                    .expect("tab checked");
                tab.position = position;
                let tab = tab.clone();
                self.refresh_history(pane, &tab);
            }
            Action::SetSidebar { open, width } => self.working.sidebar = Sidebar { open, width },
            Action::SetPresenterSidebar { open, width } => {
                let sidebar = Sidebar { open, width };
                self.presenter_sidebar = (!sidebar.is_default()).then_some(sidebar);
            }
            Action::Navigate {
                direction,
                disposition,
            } => {
                if let Some(index) = self.nav_index(direction, available) {
                    let visit = self.history[index].clone();
                    if self.restore_visit(visit, disposition)? {
                        self.history_index = Some(index);
                    }
                }
            }
            Action::CreateLayout { name, disposition } => {
                let name = self.check_name(&name, None)?;
                if self.prepare_switch(disposition)? {
                    let id = self.allocate()?;
                    let pane_id = self.allocate()?;
                    let saved = Arrangement::empty(pane_id);
                    self.layouts.push(NamedLayout {
                        id,
                        name,
                        saved: saved.clone(),
                    });
                    self.active_layout = id;
                    self.working = saved;
                }
            }
            Action::SaveLayout {} => self.save_layout(),
            Action::SaveLayoutAs { name } => {
                let name = self.check_name(&name, None)?;
                let id = self.allocate()?;
                // Save As does not overwrite the previous named arrangement.
                self.layouts.push(NamedLayout {
                    id,
                    name,
                    saved: self.working.clone(),
                });
                self.active_layout = id;
                self.record_visit();
            }
            Action::SwitchLayout {
                layout_id,
                disposition,
            } => {
                if self.active_layout == layout_id {
                    return Ok(());
                }
                if self.switch(layout_id, disposition)?
                    && self
                        .working
                        .active_tab()
                        .is_some_and(|tab| available(&tab.destination))
                {
                    self.record_visit();
                }
            }
            Action::RenameLayout { layout_id, name } => {
                let name = self.check_name(&name, Some(layout_id))?;
                self.layouts
                    .iter_mut()
                    .find(|layout| layout.id == layout_id)
                    .ok_or("Workspace layout not found.")?
                    .name = name;
            }
            Action::DeleteLayout { layout_id } => {
                if layout_id == self.active_layout {
                    return Err("Switch away from the active layout before deleting it.".into());
                }
                let index = self
                    .layouts
                    .iter()
                    .position(|layout| layout.id == layout_id)
                    .ok_or("Workspace layout not found.")?;
                self.layouts.remove(index);
                // Leave historical destinations until the bounded list evicts
                // them; they are skipped and never recreated as layouts.
                self.recently_closed
                    .retain(|visit| visit.layout_id != layout_id);
            }
            Action::RevertLayout {} => {
                self.working = self
                    .layout(self.active_layout)
                    .expect("validated active layout")
                    .saved
                    .clone();
                self.refresh_restored_tabs();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str) -> Destination {
        Destination::Record {
            record_kind: RecordKind::Npc,
            record_id: id.into(),
        }
    }

    fn apply(state: &mut State, action: Action) -> bool {
        state.apply(action, |_| true).unwrap()
    }

    #[test]
    fn presenter_sidebar_is_exact_independent_and_default_omitted() {
        use serde_json::json;
        let mut state = State::default();
        let historical = serde_json::to_value(&state).unwrap();
        assert!(historical.get("presenterSidebar").is_none());
        let restored: State = serde_json::from_value(historical.clone()).unwrap();
        assert_eq!(restored, state);
        assert!(!apply(
            &mut state,
            Action::SetPresenterSidebar {
                open: true,
                width: 256.0
            }
        ));
        assert!(apply(
            &mut state,
            Action::SetPresenterSidebar {
                open: false,
                width: 333.25
            }
        ));
        let actual = serde_json::to_value(&state).unwrap();
        let mut expected = historical.clone();
        expected["presenterSidebar"] = json!({"open":false,"width":333.25});
        assert_eq!(actual, expected);
        assert!(!state.layout_dirty());
        assert_eq!(state.gm_recovery_snapshot(), restored);
        for width in [199.99, 400.01, f64::NAN, f64::INFINITY] {
            assert!(state
                .apply(Action::SetPresenterSidebar { open: true, width }, |_| true)
                .is_err());
            assert_eq!(serde_json::to_value(&state).unwrap(), expected);
        }
        assert!(!apply(
            &mut state,
            Action::SetPresenterSidebar {
                open: false,
                width: 333.25
            }
        ));
        assert!(apply(
            &mut state,
            Action::SetSidebar {
                open: true,
                width: 275.
            }
        ));
        assert!(state.layout_dirty());
        assert!(apply(
            &mut state,
            Action::CreateLayout {
                name: "Other".into(),
                disposition: Some(SwitchDisposition::Discard)
            }
        ));
        assert_eq!(
            state.presenter_sidebar,
            Some(Sidebar {
                open: false,
                width: 333.25
            })
        );
        assert_eq!(state.working.sidebar, Sidebar::default());
        assert!(apply(
            &mut state,
            Action::SetPresenterSidebar {
                open: true,
                width: 256.
            }
        ));
        assert!(serde_json::to_value(&state)
            .unwrap()
            .get("presenterSidebar")
            .is_none());
        assert!(!state.layout_dirty());
        let mut malformed = historical;
        malformed["presenterSidebar"] = json!({"open":true,"width":401});
        assert!(serde_json::from_value::<State>(malformed.clone())
            .unwrap()
            .validate()
            .is_err());
        malformed["presenterSidebar"]["private"] = json!(true);
        assert!(serde_json::from_value::<State>(malformed).is_err());
        let mut explicit = serde_json::to_value(State::default()).unwrap();
        explicit["presenterSidebar"] = json!({"open":true,"width":256});
        assert!(serde_json::from_value::<State>(explicit.clone())
            .unwrap()
            .validate()
            .is_err());
        let duplicate = format!(
            "{},\"presenterSidebar\":{{\"open\":false,\"width\":320}}}}",
            explicit.to_string().strip_suffix('}').unwrap()
        );
        assert!(serde_json::from_str::<serde_json::Value>(&duplicate).is_ok());
        assert!(serde_json::from_str::<State>(&duplicate).is_err());
        explicit["presenterSidebar"] = serde_json::Value::Null;
        assert!(serde_json::from_value::<State>(explicit).is_err());
    }
    fn open(state: &mut State, id: &str) -> Id {
        apply(
            state,
            Action::Open {
                destination: record(id),
                pane_id: None,
            },
        );
        state.working.active_tab().unwrap().id
    }

    fn active(state: &State) -> Option<Destination> {
        state
            .working
            .active_tab()
            .map(|tab| tab.destination.clone())
    }

    fn navigate(state: &mut State, direction: Direction) -> bool {
        apply(
            state,
            Action::Navigate {
                direction,
                disposition: None,
            },
        )
    }

    #[test]
    fn navigation_restores_closed_tab_position_without_replaying_layout_or_edits() {
        let mut state = State::default();
        let a = open(&mut state, "a");
        let b = open(&mut state, "b");
        assert!(navigate(&mut state, Direction::Back));
        assert_eq!(active(&state), Some(record("a")));
        assert!(navigate(&mut state, Direction::Forward));
        let position = ViewPosition {
            scroll_y: 123.0,
            ..Default::default()
        };
        apply(
            &mut state,
            Action::SetPosition {
                tab_id: b,
                position: position.clone(),
            },
        );
        assert_eq!(state.history.len(), 2);
        apply(&mut state, Action::Focus { tab_id: a });
        assert!(!apply(&mut state, Action::Focus { tab_id: a }));
        apply(&mut state, Action::Close { tab_id: b });
        assert_eq!(state.history.len(), 3);
        assert!(navigate(&mut state, Direction::Back));
        assert_eq!(active(&state), Some(record("b")));
        assert_eq!(state.working.active_tab().unwrap().position, position);
        assert_eq!(state.working.active_tab().unwrap().id, b);
        assert_eq!(state.history.len(), 3);
        open(&mut state, "c");
        assert!(!state.can_navigate(Direction::Forward, &|_| true));
        assert_eq!(state.history.len(), 3);
        let restored: State =
            serde_json::from_value(serde_json::to_value(&state).unwrap()).unwrap();
        assert_eq!(restored, state);
        restored.validate().unwrap();
    }

    #[test]
    fn exact_recent_visit_reopens_nonlatest_and_rejects_stale_or_unavailable() {
        let mut state = State::default();
        let layout_id = state.active_layout;
        let first = open(&mut state, "same-name-record-a");
        let second = open(&mut state, "same-name-record-b");
        let position = ViewPosition {
            scroll_y: 137.0,
            filter: "remembered".into(),
            ..Default::default()
        };
        apply(
            &mut state,
            Action::SetPosition {
                tab_id: first,
                position: position.clone(),
            },
        );
        apply(&mut state, Action::Close { tab_id: first });
        apply(&mut state, Action::Close { tab_id: second });
        assert_eq!(state.recently_closed.last().unwrap().tab.id, second);
        let reopen = |tab_id| Action::ReopenRecent {
            layout_id,
            tab_id,
            disposition: None,
        };
        // A malformed historical snapshot must not permit an ambiguous
        // exact row identity to reopen an arbitrary duplicate.
        let duplicate = state.recently_closed[0].clone();
        state.recently_closed.push(duplicate);
        let ambiguous = state.clone();
        assert!(state.apply(reopen(first), |_| true).is_err());
        assert_eq!(state, ambiguous);
        assert!(state.recently_closed.pop().is_some());
        assert!(apply(&mut state, reopen(first)));
        let active = state.working.active_tab().unwrap();
        assert_eq!(active.id, first);
        assert_eq!(active.destination, record("same-name-record-a"));
        assert_eq!(active.position, position);
        assert_eq!(state.recently_closed.len(), 1);
        assert_eq!(state.recently_closed[0].tab.id, second);
        let before = state.clone();
        assert!(state.apply(reopen(first), |_| true).is_err());
        assert_eq!(state, before);
        assert!(state.apply(reopen(second), |_| false).is_err());
        assert_eq!(state, before);
        assert!(state
            .apply(
                Action::ReopenRecent {
                    layout_id: layout_id + 100,
                    tab_id: second,
                    disposition: None,
                },
                |_| true,
            )
            .is_err());
        assert_eq!(state, before);
        assert!(apply(&mut state, Action::Reopen { disposition: None }));
        assert_eq!(state.working.active_tab().unwrap().id, second);
    }

    #[test]
    fn exact_recent_visit_cross_layout_obeys_explicit_disposition() {
        let mut state = State::default();
        let original = state.active_layout;
        let first = open(&mut state, "original");
        apply(&mut state, Action::Close { tab_id: first });
        apply(
            &mut state,
            Action::CreateLayout {
                name: "Other".into(),
                disposition: Some(SwitchDisposition::Discard),
            },
        );
        open(&mut state, "other");
        assert_ne!(state.active_layout, original);
        assert!(state.layout_dirty());
        let reopen = |disposition| Action::ReopenRecent {
            layout_id: original,
            tab_id: first,
            disposition,
        };
        let before = state.clone();
        assert!(state.apply(reopen(None), |_| true).is_err());
        assert_eq!(state, before);
        assert!(!apply(
            &mut state,
            reopen(Some(SwitchDisposition::KeepEditing)),
        ));
        assert_eq!(state, before);
        assert!(apply(&mut state, reopen(Some(SwitchDisposition::Discard)),));
        assert_eq!(state.active_layout, original);
        assert_eq!(state.working.active_tab().unwrap().id, first);
        assert_eq!(active(&state), Some(record("original")));
        assert!(state.recently_closed.is_empty());
    }

    #[test]
    fn splits_move_resize_and_collapse_are_atomic_and_not_visits() {
        let mut state = State::default();
        let a = open(&mut state, "a");
        let b = open(&mut state, "b");
        apply(
            &mut state,
            Action::Split {
                tab_id: b,
                target_pane_id: 2,
                axis: Axis::Horizontal,
                side: Side::After,
            },
        );
        let b_pane = state.working.focused_pane;
        let Node::Split { id: split_id, .. } = state.working.tree else {
            panic!("split")
        };
        apply(
            &mut state,
            Action::Resize {
                split_id,
                ratio: 0.25,
            },
        );
        let c = open(&mut state, "c");
        apply(
            &mut state,
            Action::Split {
                tab_id: c,
                target_pane_id: b_pane,
                axis: Axis::Vertical,
                side: Side::Before,
            },
        );
        assert_eq!(state.history.len(), 3);
        let before = state.clone();
        assert!(state
            .apply(
                Action::Resize {
                    split_id,
                    ratio: f64::NAN
                },
                |_| true
            )
            .is_err());
        assert_eq!(state, before);
        assert!(state
            .apply(
                Action::Move {
                    tab_id: a,
                    pane_id: b_pane,
                    index: 500
                },
                |_| true
            )
            .is_err());
        assert_eq!(state, before);
        apply(&mut state, Action::Close { tab_id: a });
        assert_eq!(state.history.len(), 3);
        assert!(state.working.tree.pane(2).is_none());
        apply(
            &mut state,
            Action::Move {
                tab_id: c,
                pane_id: b_pane,
                index: 0,
            },
        );
        assert!(matches!(state.working.tree, Node::Pane { id, .. } if id == b_pane));
        apply(&mut state, Action::Close { tab_id: b });
        assert!(apply(&mut state, Action::Reopen { disposition: None }));
        assert_eq!(active(&state), Some(record("b")));
    }

    #[test]
    fn named_layout_switch_save_discard_revert_and_save_as() {
        let mut state = State::default();
        open(&mut state, "a");
        let before = state.clone();
        assert!(state
            .apply(
                Action::CreateLayout {
                    name: "Map".into(),
                    disposition: None
                },
                |_| true
            )
            .is_err());
        assert_eq!(state, before);
        assert!(!apply(
            &mut state,
            Action::CreateLayout {
                name: "Map".into(),
                disposition: Some(SwitchDisposition::KeepEditing)
            }
        ));
        apply(
            &mut state,
            Action::CreateLayout {
                name: "Map".into(),
                disposition: Some(SwitchDisposition::Save),
            },
        );
        let map_id = state.active_layout;
        let map = open(&mut state, "map");
        apply(&mut state, Action::SaveLayout {});
        assert!(!state.layout_dirty());
        apply(
            &mut state,
            Action::SetPosition {
                tab_id: map,
                position: ViewPosition {
                    scroll_y: 10.0,
                    ..Default::default()
                },
            },
        );
        assert!(state.layout_dirty());
        apply(&mut state, Action::RevertLayout {});
        assert_eq!(state.working.active_tab().unwrap().position.scroll_y, 0.0);
        open(&mut state, "b");
        apply(
            &mut state,
            Action::SaveLayoutAs {
                name: "Prep".into(),
            },
        );
        let prep_id = state.active_layout;
        assert!(!state.layout_dirty());
        let before = state.clone();
        assert!(state
            .apply(
                Action::SaveLayoutAs {
                    name: " MAP ".into()
                },
                |_| true
            )
            .is_err());
        assert_eq!(state, before);
        apply(
            &mut state,
            Action::SwitchLayout {
                layout_id: map_id,
                disposition: None,
            },
        );
        assert_eq!(active(&state), Some(record("map")));
        open(&mut state, "discard");
        apply(
            &mut state,
            Action::SwitchLayout {
                layout_id: prep_id,
                disposition: Some(SwitchDisposition::Discard),
            },
        );
        assert_eq!(active(&state), Some(record("b")));
        apply(
            &mut state,
            Action::SwitchLayout {
                layout_id: map_id,
                disposition: None,
            },
        );
        assert!(state
            .working
            .tree
            .find_destination(&record("discard"))
            .is_none());
        apply(
            &mut state,
            Action::SwitchLayout {
                layout_id: 1,
                disposition: None,
            },
        );
        assert_eq!(active(&state), Some(record("a")));
        apply(&mut state, Action::DeleteLayout { layout_id: prep_id });
        assert!(state.layout(prep_id).is_none());
    }

    #[test]
    fn history_skips_unavailable_records_and_deleted_layouts_and_is_bounded() {
        let mut state = State::default();
        open(&mut state, "a");
        open(&mut state, "missing");
        open(&mut state, "c");
        let available = |destination: &Destination| destination != &record("missing");
        assert!(state
            .apply(
                Action::Navigate {
                    direction: Direction::Back,
                    disposition: None
                },
                available
            )
            .unwrap());
        assert_eq!(active(&state), Some(record("a")));
        assert!(state
            .apply(
                Action::Navigate {
                    direction: Direction::Forward,
                    disposition: None
                },
                available
            )
            .unwrap());
        assert_eq!(active(&state), Some(record("c")));
        for i in 0..MAX_HISTORY + 10 {
            open(&mut state, if i % 2 == 0 { "c" } else { "a" });
        }
        assert_eq!(state.history.len(), MAX_HISTORY);
        apply(
            &mut state,
            Action::CreateLayout {
                name: "Extra".into(),
                disposition: Some(SwitchDisposition::Save),
            },
        );
        let deleted_id = state.active_layout;
        open(&mut state, "extra");
        apply(
            &mut state,
            Action::SwitchLayout {
                layout_id: 1,
                disposition: Some(SwitchDisposition::Discard),
            },
        );
        apply(
            &mut state,
            Action::DeleteLayout {
                layout_id: deleted_id,
            },
        );
        assert!(navigate(&mut state, Direction::Back));
        assert_eq!(state.active_layout, 1);
        assert_ne!(active(&state), Some(record("extra")));
    }

    #[test]
    fn positional_and_structural_bounds_reject_atomically() {
        let mut state = State::default();
        let tab_id = open(&mut state, "map");
        let position = ViewPosition {
            camera: Some(Camera {
                x: -0.4,
                y: 1.2,
                zoom: 5.0,
            }),
            selected_record_id: Some("village".into()),
            selected_pin_id: Some("pin".into()),
            inspector: Some(Inspector {
                open: true,
                width: 360.0,
            }),
            filter: "search".into(),
            ..Default::default()
        };
        assert!(apply(
            &mut state,
            Action::SetPosition {
                tab_id,
                position: position.clone()
            }
        ));
        assert!(!apply(
            &mut state,
            Action::SetPosition {
                tab_id,
                position: position.clone()
            }
        ));
        assert_eq!(state.history.len(), 1);
        let before = state.clone();
        let mut bad_position = position;
        bad_position.camera.as_mut().unwrap().zoom = f64::INFINITY;
        assert!(state
            .apply(
                Action::SetPosition {
                    tab_id,
                    position: bad_position
                },
                |_| true
            )
            .is_err());
        assert_eq!(state, before);
        assert!(state
            .apply(
                Action::Open {
                    destination: record("unavailable"),
                    pane_id: None
                },
                |_| false
            )
            .is_err());
        assert_eq!(state, before);
        for i in 1..MAX_TABS {
            open(&mut state, &format!("record-{i}"));
        }
        let before = state.clone();
        assert!(state
            .apply(
                Action::Open {
                    destination: record("overflow"),
                    pane_id: None
                },
                |_| true
            )
            .is_err());
        assert_eq!(state, before);
        let mut malformed = serde_json::to_value(&state).unwrap();
        malformed["working"]["focusedPane"] = serde_json::json!(999_999);
        let malformed: State = serde_json::from_value(malformed).unwrap();
        assert!(malformed.validate().is_err());
    }

    #[test]
    fn typed_action_wire_format_and_auto_focus_do_not_create_visits() {
        let action = serde_json::json!({
            "kind": "open",
            "destination": { "kind": "record", "recordKind": "map", "recordId": "map-id" },
            "paneId": 2
        });
        let mut state = State::default();
        assert!(apply(
            &mut state,
            serde_json::from_value(action.clone()).unwrap()
        ));
        let mut bad_action = action;
        bad_action["recordData"] = serde_json::json!({});
        assert!(serde_json::from_value::<Action>(bad_action).is_err());
        let schema = serde_json::to_value(schemars::schema_for!(Action)).unwrap();
        assert!(schema.is_object());
        let active = state.working.active_tab().unwrap().id;
        let second = open(&mut state, "second");
        apply(&mut state, Action::Close { tab_id: second });
        assert_eq!(state.working.active_tab().unwrap().id, active);
        // The automatic selection is not a new visit, even if the user then
        // clicks the already-active tab.
        assert!(!apply(&mut state, Action::Focus { tab_id: active }));
        assert_eq!(state.history.len(), 2);
        assert!(navigate(&mut state, Direction::Back));
        assert_eq!(state.working.active_tab().unwrap().id, second);
    }

    #[test]
    fn empty_action_and_destination_variants_reject_unknown_fields() {
        for kind in ["saveLayout", "revertLayout"] {
            assert!(serde_json::from_value::<Action>(serde_json::json!({"kind": kind})).is_ok());
            assert!(serde_json::from_value::<Action>(
                serde_json::json!({"kind": kind, "unknown": true})
            )
            .is_err());
        }
        for kind in ["inventory", "settings"] {
            assert!(
                serde_json::from_value::<Destination>(serde_json::json!({"kind": kind})).is_ok()
            );
            assert!(serde_json::from_value::<Destination>(
                serde_json::json!({"kind": kind, "unknown": true})
            )
            .is_err());
        }
    }

    #[test]
    fn layout_identity_is_disjoint_from_nodes_and_tabs_but_arrangements_can_be_copied() {
        let mut state = State::default();
        let tab_id = open(&mut state, "a");
        apply(&mut state, Action::SaveLayout {});
        apply(
            &mut state,
            Action::SaveLayoutAs {
                name: "Copy".into(),
            },
        );
        let copy_id = state.active_layout;
        assert_eq!(
            state.layout(1).unwrap().saved,
            state.layout(copy_id).unwrap().saved
        );
        state.validate().unwrap();
        // Both named copies legitimately retain pane and tab identities, but
        // no distinct layout can use either of those identities as its ID.
        let mut invalid = state.clone();
        invalid.layouts[1].id = tab_id;
        invalid.active_layout = tab_id;
        assert!(invalid.validate().is_err());
        let mut invalid = state.clone();
        invalid.layouts[0].id = 2;
        assert!(invalid.validate().is_err());
        let mut invalid = state;
        let Node::Pane { id, .. } = &mut invalid.working.tree else {
            panic!("expected pane")
        };
        *id = copy_id;
        invalid.working.focused_pane = copy_id;
        assert!(invalid.validate().is_err());
    }
}
