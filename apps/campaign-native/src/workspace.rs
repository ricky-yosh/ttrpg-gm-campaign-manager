//! Typed semantic GM workspace protocol and renderer helpers.
//! The host owns the tree, identities, history, layout decisions and persistence.
//! No complete layout snapshot is written by the native UI.

use crate::map_canvas::Camera;
use serde::{Deserialize, Serialize};

pub type Id = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RecordKind {
    Npc,
    Creature,
    CreatureDefinition,
    Scene,
    Location,
    Faction,
    Map,
    Item,
    Thread,
    Session,
}

impl RecordKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Npc => "NPC",
            Self::Creature => "Creature instance",
            Self::CreatureDefinition => "Creature definition",
            Self::Scene => "Scene",
            Self::Location => "Location",
            Self::Faction => "Faction",
            Self::Map => "Map",
            Self::Item => "Item",
            Self::Thread => "Story thread",
            Self::Session => "Session",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DirectoryKind {
    Characters,
    Locations,
    Factions,
    Maps,
    Scenes,
    Items,
    Threads,
    Sessions,
    Puzzles,
    Search,
    Archive,
}

impl DirectoryKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Characters => "Characters",
            Self::Locations => "Locations",
            Self::Factions => "Factions",
            Self::Maps => "Maps",
            Self::Scenes => "Scenes",
            Self::Items => "Items",
            Self::Threads => "Story threads",
            Self::Sessions => "Sessions",
            Self::Puzzles => "Puzzles",
            Self::Search => "Search",
            Self::Archive => "Archive",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Destination {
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
    pub fn npc(id: String) -> Self {
        Self::Record {
            record_kind: RecordKind::Npc,
            record_id: id,
        }
    }

    pub fn npc_id(&self) -> Option<&str> {
        match self {
            Self::Record {
                record_kind: RecordKind::Npc,
                record_id,
            } => Some(record_id),
            _ => None,
        }
    }

    pub fn map(id: String) -> Self {
        Self::Record {
            record_kind: RecordKind::Map,
            record_id: id,
        }
    }

    pub fn map_id(&self) -> Option<&str> {
        match self {
            Self::Record {
                record_kind: RecordKind::Map,
                record_id,
            } => Some(record_id),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Tab {
    pub id: Id,
    pub destination: Destination,
    #[serde(default)]
    pub position: ViewPosition,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ViewPosition {
    pub scroll_x: f64,
    pub scroll_y: f64,
    pub camera: Option<Camera>,
    pub selected_pin_id: Option<String>,
    pub selected_record_id: Option<String>,
    pub inspector: Option<Inspector>,
    pub catalog: Option<CatalogPosition>,
    pub filter: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Inspector {
    pub open: bool,
    pub width: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogPosition {
    pub column_ids: Vec<String>,
    pub sort_key: Option<String>,
    pub descending: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Before,
    After,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Node {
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
    pub(crate) fn destination_tab(&self, dest: &Destination) -> Option<(Id, &Tab)> {
        match self {
            Self::Pane { id, tabs, .. } => tabs
                .iter()
                .find(|t| &t.destination == dest)
                .map(|t| (*id, t)),
            Self::Split { first, second, .. } => first
                .destination_tab(dest)
                .or_else(|| second.destination_tab(dest)),
        }
    }
    pub fn item_detail_pane(&self, except: Id) -> Option<Id> {
        match self {
            Self::Pane { id, tabs, .. } => (*id != except
                && tabs.iter().any(|tab| {
                    matches!(
                        tab.destination,
                        Destination::Record {
                            record_kind: RecordKind::Item,
                            ..
                        }
                    )
                }))
            .then_some(*id),
            Self::Split { first, second, .. } => first
                .item_detail_pane(except)
                .or_else(|| second.item_detail_pane(except)),
        }
    }
    pub fn has_catalog(&self) -> bool {
        match self {
            Self::Pane { tabs, .. } => tabs.iter().any(|tab| {
                matches!(
                    tab.destination,
                    Destination::Directory {
                        directory: DirectoryKind::Items
                    } | Destination::Record {
                        record_kind: RecordKind::Item,
                        ..
                    }
                )
            }),
            Self::Split { first, second, .. } => first.has_catalog() || second.has_catalog(),
        }
    }

    pub fn collect_panes(&self, out: &mut Vec<Id>) {
        match self {
            Self::Pane { id, .. } => out.push(*id),
            Self::Split { first, second, .. } => {
                first.collect_panes(out);
                second.collect_panes(out);
            }
        }
    }

    pub fn active_tab(&self, pane_id: Id) -> Option<&Tab> {
        match self {
            Self::Pane {
                id,
                tabs,
                active_tab,
            } => {
                if *id != pane_id {
                    return None;
                }
                tabs.iter().find(|tab| Some(tab.id) == *active_tab)
            }
            Self::Split { first, second, .. } => first
                .active_tab(pane_id)
                .or_else(|| second.active_tab(pane_id)),
        }
    }

    pub fn split_ratio(&self, split_id: Id) -> Option<f64> {
        match self {
            Self::Pane { .. } => None,
            Self::Split {
                id,
                ratio,
                first,
                second,
                ..
            } => {
                if *id == split_id {
                    Some(*ratio)
                } else {
                    first
                        .split_ratio(split_id)
                        .or_else(|| second.split_ratio(split_id))
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sidebar {
    pub open: bool,
    #[serde(deserialize_with = "sidebar_width")]
    pub width: f64,
}
fn sidebar_width<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    let width = f64::deserialize(d)?;
    if (200.0..=400.0).contains(&width) {
        Ok(width)
    } else {
        Err(serde::de::Error::custom("Sidebar width outside 200–400."))
    }
}
impl Default for Sidebar {
    fn default() -> Self {
        Self {
            open: true,
            width: 256.,
        }
    }
}
impl Sidebar {
    pub(crate) fn valid(self) -> bool {
        (200.0..=400.0).contains(&self.width)
    }
}
fn optional_sidebar<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Sidebar>, D::Error> {
    let sidebar = Sidebar::deserialize(d)?;
    if sidebar == Sidebar::default() {
        return Err(serde::de::Error::custom(
            "Default Presenter sidebar must be omitted.",
        ));
    }
    Ok(Some(sidebar))
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Arrangement {
    pub tree: Node,
    pub focused_pane: Id,
    pub sidebar: Sidebar,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Layout {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub saved: Option<Arrangement>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentVisit {
    pub layout_id: Id,
    pub tab: Tab,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceState {
    pub active_layout: Id,
    pub layouts: Vec<Layout>,
    pub working: Arrangement,
    #[serde(default)]
    pub recently_closed: Vec<RecentVisit>,
    #[serde(default, deserialize_with = "optional_sidebar")]
    pub presenter_sidebar: Option<Sidebar>,
}
impl WorkspaceState {
    pub(crate) fn sidebar(&self, mode: crate::shell_shortcuts::Mode) -> Sidebar {
        match mode {
            crate::shell_shortcuts::Mode::Gm => self.working.sidebar,
            crate::shell_shortcuts::Mode::Presenter => self.presenter_sidebar.unwrap_or_default(),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceStatus {
    pub campaign_id: String,
    pub workspace_revision: u64,
    pub persisted: bool,
    pub layout_dirty: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub state: WorkspaceState,
}

impl WorkspaceStatus {
    pub fn focused_tab(&self) -> Option<&Tab> {
        self.state
            .working
            .tree
            .active_tab(self.state.working.focused_pane)
    }

    /// Match the exact retained identity, not a name or a mutable index.
    /// A saved inactive layout might already contain that destination.
    pub fn recent_reopenable(&self, layout_id: Id, tab_id: Id) -> Option<&RecentVisit> {
        let mut visits = self
            .state
            .recently_closed
            .iter()
            .filter(|visit| visit.layout_id == layout_id && visit.tab.id == tab_id);
        let visit = visits.next()?;
        if visits.next().is_some() {
            return None;
        }
        let arrangement = if layout_id == self.state.active_layout {
            &self.state.working
        } else {
            self.state
                .layouts
                .iter()
                .find(|layout| layout.id == layout_id)?
                .saved
                .as_ref()?
        };
        arrangement
            .tree
            .destination_tab(&visit.tab.destination)
            .is_none()
            .then_some(visit)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Disposition {
    Save,
    Discard,
    KeepEditing,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Back,
    Forward,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Action {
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
        disposition: Option<Disposition>,
    },
    ReopenRecent {
        layout_id: Id,
        tab_id: Id,
        disposition: Option<Disposition>,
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
    SetPresenterSidebar {
        open: bool,
        width: f64,
    },
    Navigate {
        direction: Direction,
        disposition: Option<Disposition>,
    },
    CreateLayout {
        name: String,
        disposition: Option<Disposition>,
    },
    SaveLayout {},
    SaveLayoutAs {
        name: String,
    },
    SwitchLayout {
        layout_id: Id,
        disposition: Option<Disposition>,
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

impl Action {
    pub fn may_change_focus(&self) -> bool {
        !matches!(
            self,
            Self::Resize { .. }
                | Self::SetPosition { .. }
                | Self::SetSidebar { .. }
                | Self::SetPresenterSidebar { .. }
                | Self::SaveLayout {}
                | Self::RenameLayout { .. }
        )
    }

    pub fn with_disposition(mut self, value: Disposition) -> Option<Self> {
        match &mut self {
            Self::Reopen { disposition }
            | Self::ReopenRecent { disposition, .. }
            | Self::Navigate { disposition, .. }
            | Self::CreateLayout { disposition, .. }
            | Self::SwitchLayout { disposition, .. } => *disposition = Some(value),
            _ => return None,
        }
        Some(self)
    }

    pub fn confirmation_label(&self) -> Option<&'static str> {
        match self {
            Self::SaveLayout {} => Some("Replace this named layout with the working arrangement?"),
            Self::RevertLayout {} => Some("Discard working changes and restore the saved layout?"),
            Self::DeleteLayout { .. } => Some("Delete this saved named layout?"),
            _ => None,
        }
    }
}

impl Destination {
    pub(crate) fn record_target(&self) -> Option<crate::record_lifecycle_view::RecordTarget> {
        use crate::record_lifecycle_view::{LifecycleKind as K, RecordTarget};
        let Self::Record {
            record_kind,
            record_id,
        } = self
        else {
            return None;
        };
        let kind = match record_kind {
            RecordKind::Npc => K::Npc,
            RecordKind::Creature => K::CreatureInstance,
            RecordKind::CreatureDefinition => K::CreatureDefinition,
            RecordKind::Scene => K::Scene,
            RecordKind::Location => K::Location,
            RecordKind::Faction => K::Faction,
            RecordKind::Map => K::Map,
            RecordKind::Item => K::Item,
            RecordKind::Thread => K::Thread,
            RecordKind::Session => K::Session,
        };
        RecordTarget::new(kind, record_id).ok()
    }
    pub(crate) fn from_target(target: crate::record_lifecycle_view::RecordTarget) -> Self {
        use crate::record_lifecycle_view::LifecycleKind as K;
        let record_kind = match target.kind {
            K::Npc => RecordKind::Npc,
            K::CreatureInstance => RecordKind::Creature,
            K::CreatureDefinition => RecordKind::CreatureDefinition,
            K::Scene => RecordKind::Scene,
            K::Location => RecordKind::Location,
            K::Faction => RecordKind::Faction,
            K::Map => RecordKind::Map,
            K::Item => RecordKind::Item,
            K::Thread => RecordKind::Thread,
            K::Session => RecordKind::Session,
        };
        Self::Record {
            record_kind,
            record_id: target.id,
        }
    }
}
