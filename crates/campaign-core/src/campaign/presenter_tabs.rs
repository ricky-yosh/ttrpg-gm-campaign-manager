//! Bounded private Presenter view tabs and public normalized viewport.
//! Tabs are instructions, not cached authoring records or player payloads.

use super::{JsonBudget, Selection};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const MAX_TABS: usize = 32;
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
struct Tab {
    id: TabId,
    selection: Selection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Viewport")]
    viewport: Option<Viewport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Tabs {
    next_id: TabId,
    active_tab_id: Option<TabId>,
    tabs: Vec<Tab>,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            next_id: 1,
            active_tab_id: None,
            tabs: Vec::new(),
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
        JsonBudget::new(
            MAX_TAB_BYTES,
            "Presenter tabs exceed the 1 MiB serialized byte limit.",
        )
        .charge(self)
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
        self.active_tab_id = Some(tab_id);
        Ok((tab.selection.clone(), tab.viewport))
    }

    pub(super) fn open(&mut self, selection: Selection) -> Result<Option<Viewport>, String> {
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
        self.tabs.push(Tab {
            id,
            selection,
            viewport: None,
        });
        self.active_tab_id = Some(id);
        Ok(None)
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
        self.tabs.remove(index);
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
