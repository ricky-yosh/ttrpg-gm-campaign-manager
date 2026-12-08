//! Strict native DTO and private tab commands for persisted Presenter framing.
use crate::client::{PresenterStatus, PublicBaseFrame, StageSelection};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum Viewport {
    Map {
        center_x: f64,
        center_y: f64,
        zoom: f64,
    },
    Scroll {
        position: f64,
    },
}
impl Viewport {
    fn normalized(x: f64) -> bool {
        x.is_finite() && (0.0..=1.0).contains(&x)
    }
    pub(crate) fn valid(self, base: &PublicBaseFrame) -> bool {
        match self {
            Self::Map {
                center_x,
                center_y,
                zoom,
            } => {
                matches!(base, PublicBaseFrame::Map { .. })
                    && Self::normalized(center_x)
                    && Self::normalized(center_y)
                    && zoom.is_finite()
                    && (1.0..=16.0).contains(&zoom)
                    && (center_x, center_y, zoom) != (0.5, 0.5, 1.0)
            }
            Self::Scroll { position } => {
                matches!(
                    base,
                    PublicBaseFrame::Npc { .. }
                        | PublicBaseFrame::Location { .. }
                        | PublicBaseFrame::Faction { .. }
                        | PublicBaseFrame::Item { .. }
                        | PublicBaseFrame::Thread { .. }
                        | PublicBaseFrame::Inventory { .. }
                        | PublicBaseFrame::Directory { .. }
                ) && Self::normalized(position)
                    && position != 0.0
            }
        }
    }
    fn valid_selection(self, selection: &StageSelection) -> bool {
        match self {
            Self::Map {
                center_x,
                center_y,
                zoom,
            } => {
                matches!(selection, StageSelection::Map { .. })
                    && Self::normalized(center_x)
                    && Self::normalized(center_y)
                    && zoom.is_finite()
                    && (1.0..=16.0).contains(&zoom)
                    && (center_x, center_y, zoom) != (0.5, 0.5, 1.0)
            }
            Self::Scroll { position } => {
                matches!(
                    selection,
                    StageSelection::Npc { .. }
                        | StageSelection::Location { .. }
                        | StageSelection::Faction { .. }
                        | StageSelection::Item { .. }
                        | StageSelection::Thread { .. }
                        | StageSelection::Inventory {}
                        | StageSelection::Directory { .. }
                ) && Self::normalized(position)
                    && position != 0.0
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Tab {
    pub id: u32,
    pub selection: StageSelection,
    pub viewport: Option<Viewport>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Tabs {
    pub next_id: u32,
    pub active_tab_id: Option<u32>,
    pub tabs: Vec<Tab>,
}
impl Default for Tabs {
    fn default() -> Self {
        Self {
            next_id: 1,
            active_tab_id: None,
            tabs: vec![],
        }
    }
}
impl Tabs {
    pub(crate) fn valid(&self, next: &StageSelection, viewport: Option<Viewport>) -> bool {
        let mut ids = HashSet::new();
        self.next_id > 0
            && self.tabs.len() <= 32
            && self.tabs.iter().enumerate().all(|(i, t)| {
                t.id > 0
                    && t.id < self.next_id
                    && ids.insert(t.id)
                    && !self.tabs[..i]
                        .iter()
                        .any(|prior| prior.selection == t.selection)
                    && t.viewport.is_none_or(|v| v.valid_selection(&t.selection))
            })
            && self.active_tab_id.is_none_or(|id| {
                self.tabs
                    .iter()
                    .any(|t| t.id == id && &t.selection == next && t.viewport == viewport)
            })
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Action {
    Open { selection: StageSelection },
    Activate { tab_id: u32 },
    Close { tab_id: u32 },
    Reorder { tab_ids: Vec<u32> },
    SetViewport { viewport: Option<Viewport> },
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Request {
    pub campaign_id: String,
    pub expected_presentation_revision: u64,
    pub action: Action,
}
impl Request {
    pub(crate) const METHOD: &'static str = "presentation.tabs.apply";
    pub(crate) fn accepts(&self, prior: &PresenterStatus, ack: &PresenterStatus) -> bool {
        ack.campaign_id == self.campaign_id
            && prior.campaign_id == self.campaign_id
            && prior.presentation_revision == self.expected_presentation_revision
            && (self.expected_presentation_revision
                ..=self.expected_presentation_revision.saturating_add(1))
                .contains(&ack.presentation_revision)
            && prior.status == ack.status
            && prior.checkpoint_paused == ack.checkpoint_paused
            && (!prior.checkpoint_paused
                || (prior.live == ack.live && prior.live_selection == ack.live_selection))
            && ack.tabs.valid(&ack.next_selection, ack.next.viewport())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tab_ack_requires_exact_guard_and_preserves_paused_live() {
        let mut wire = json!({"campaignId":"c","presentationRevision":7,"status":"paused","checkpointPaused":true,"elapsedMs":20,
            "liveSelection":{"kind":"blank"},"nextSelection":{"kind":"inventory"},"live":{"kind":"blank"},
            "next":{"kind":"inventory","inventory":{"gold":0,"entries":[]}}});
        let prior: PresenterStatus = serde_json::from_value(wire.clone()).unwrap();
        let request = Request {
            campaign_id: "c".into(),
            expected_presentation_revision: 7,
            action: Action::Open {
                selection: StageSelection::Inventory {},
            },
        };
        wire["presentationRevision"] = json!(8);
        wire["tabs"] =
            json!({"nextId":2,"activeTabId":1,"tabs":[{"id":1,"selection":{"kind":"inventory"}}]});
        let accepted: PresenterStatus = serde_json::from_value(wire.clone()).unwrap();
        assert!(request.accepts(&prior, &accepted));
        for (field, value) in [
            ("campaignId", json!("other")),
            ("presentationRevision", json!(9)),
            ("status", json!("live")),
            ("checkpointPaused", json!(false)),
            (
                "live",
                json!({"kind":"inventory","inventory":{"gold":5,"entries":[]}}),
            ),
            (
                "tabs",
                json!({"nextId":2,"activeTabId":1,"tabs":[{"id":1,"selection":{"kind":"blank"}}]}),
            ),
        ] {
            let mut malformed = wire.clone();
            malformed[field] = value;
            let ack: PresenterStatus = serde_json::from_value(malformed).unwrap();
            assert!(!request.accepts(&prior, &ack), "{field}");
        }
    }
}
