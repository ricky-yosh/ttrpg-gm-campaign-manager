//! Independent GM-shell and Presenter-shell sidebar preferences. Neither mode
//! changes a player frame. A resize is local until an exact, qualified release.
use crate::{
    shell_shortcuts::Mode,
    workspace::{Action, Sidebar, WorkspaceStatus},
};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub mode_generation: u64,
    pub mode: Mode,
    pub campaign_id: String,
    pub campaign_revision: u64,
    pub path: Option<PathBuf>,
    pub workspace_revision: u64,
    pub active_layout: u32,
    pub preference: Sidebar,
}
impl Scope {
    pub fn action(&self, preference: Sidebar) -> Action {
        match self.mode {
            Mode::Gm => Action::SetSidebar {
                open: preference.open,
                width: preference.width,
            },
            Mode::Presenter => Action::SetPresenterSidebar {
                open: preference.open,
                width: preference.width,
            },
        }
    }
    pub fn matches(&self, status: &WorkspaceStatus) -> bool {
        status.campaign_id == self.campaign_id
            && status.workspace_revision == self.workspace_revision
            && status.state.active_layout == self.active_layout
            && status.state.sidebar(self.mode) == self.preference
    }
    /// Verify the *complete* authoritative workspace result, not just its
    /// sidebar DTO; saved baselines, histories and navigation cannot change.
    pub fn expected(&self, before: &Value, proposal: Sidebar) -> Result<Value, String> {
        let current: WorkspaceStatus = serde_json::from_value(before.clone())
            .map_err(|_| "Invalid workspace status before sidebar checkpoint.")?;
        if !self.matches(&current) || !proposal.valid() || proposal == self.preference {
            return Err(
                "Sidebar scope/preference changed; retry only with a fresh explicit action.".into(),
            );
        }
        let mut expected = before.clone();
        expected["workspaceRevision"] = json!(
            self.workspace_revision
                .checked_add(1)
                .ok_or("Workspace revision overflow.")?
        );
        expected["persisted"] = json!(self.path.is_some());
        let preference = json!({"open":proposal.open,"width":proposal.width});
        match self.mode {
            Mode::Gm => {
                let state = expected["state"]
                    .as_object_mut()
                    .ok_or("Missing workspace state.")?;
                let working = state
                    .get_mut("working")
                    .and_then(Value::as_object_mut)
                    .ok_or("Missing working arrangement.")?;
                working.insert("sidebar".into(), preference);
                let saved = state
                    .get("layouts")
                    .and_then(Value::as_array)
                    .and_then(|ls| {
                        ls.iter()
                            .find(|l| l["id"].as_u64() == Some(u64::from(self.active_layout)))
                    })
                    .and_then(|l| l.get("saved"))
                    .ok_or("Missing saved arrangement.")?;
                let dirty = state.get("working") != Some(saved);
                expected["layoutDirty"] = json!(dirty);
            }
            Mode::Presenter => {
                let state = expected["state"]
                    .as_object_mut()
                    .ok_or("Missing workspace state.")?;
                if proposal == Sidebar::default() {
                    state.remove("presenterSidebar");
                } else {
                    state.insert("presenterSidebar".into(), preference);
                }
            }
        }
        Ok(expected)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct DragState {
    pub id: u64,
    pub scope: Scope,
    pub width: f64,
}
impl DragState {
    pub fn new(scope: Scope, id: u64) -> Self {
        Self {
            id,
            width: scope.preference.width,
            scope,
        }
    }
    pub fn proposal(&mut self, dx: f32) -> Option<Sidebar> {
        if !dx.is_finite() {
            return None;
        }
        self.width = (self.scope.preference.width + f64::from(dx)).clamp(200., 400.);
        Some(Sidebar {
            open: true,
            width: self.width,
        })
    }
}

/// The optional (usually omitted) output member is not a capability flag.
/// Match exactly the advertised guarded schema for the deliberate mutation.
pub(crate) fn supported(description: &Value) -> bool {
    let Some(actions) = description
        .pointer("/methods/workspace.apply/$defs/Action/oneOf")
        .and_then(Value::as_array)
    else {
        return false;
    };
    let mut found = actions.iter().filter(|a| {
        a.pointer("/properties/kind/const").and_then(Value::as_str) == Some("setPresenterSidebar")
    });
    let Some(action) = found.next() else {
        return false;
    };
    found.next().is_none()
        && action["type"] == "object"
        && action["additionalProperties"] == false
        && action["required"] == json!(["kind", "open", "width"])
        && action["properties"]
            == json!({"kind":{"const":"setPresenterSidebar","type":"string"},"open":{"type":"boolean"},"width":{"format":"double","maximum":400,"minimum":200,"type":"number"}})
        && description["mutations"]
            .as_array()
            .is_some_and(|ms| ms.iter().any(|m| m == "workspace.apply"))
        && description["queries"]
            .as_array()
            .is_some_and(|ms| ms.iter().any(|m| m == "workspace.status"))
}

// Rune preserves this drag scratch across rerenders; stale releases cannot
// complete a different actual pointer gesture, even within the same scope.
static NEXT_GESTURE: AtomicU64 = AtomicU64::new(1);
pub(crate) fn gesture_id(drag: &mut rune::Drag) -> Option<u64> {
    if drag.phase == rune::Phase::Down {
        let id = NEXT_GESTURE.fetch_add(1, Ordering::Relaxed);
        if id == 0 {
            return None;
        }
        drag.set_data_rect(std::array::from_fn(|i| ((id >> (i * 16)) & 0xffff) as f32));
        return Some(id);
    }
    let parts = drag.data_rect();
    if parts
        .iter()
        .any(|v| !v.is_finite() || *v < 0. || *v > 65535. || v.fract() != 0.)
    {
        return None;
    }
    let id = parts
        .into_iter()
        .enumerate()
        .fold(0u64, |id, (i, v)| id | ((v as u64) << (i * 16)));
    (id != 0).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Value {
        let arrangement = json!({"tree":{"kind":"pane","id":2,"activeTab":null,"tabs":[]},"focusedPane":2,"sidebar":{"open":true,"width":256.0}});
        json!({"campaignId":"campaign","workspaceRevision":8,"persisted":false,"layoutDirty":false,"canGoBack":false,"canGoForward":false,"state":{"activeLayout":1,"nextId":3,"layouts":[{"id":1,"name":"Default","saved":arrangement}],"working":arrangement,"history":[],"historyIndex":null,"recentlyClosed":[]}})
    }
    fn scope(mode: Mode) -> Scope {
        Scope {
            host_generation: 1,
            mode_generation: 2,
            mode,
            campaign_id: "campaign".into(),
            campaign_revision: 3,
            path: Some("/synthetic.campaign".into()),
            workspace_revision: 8,
            active_layout: 1,
            preference: Sidebar::default(),
        }
    }
    #[test]
    fn exact_transitions_separate_preferences_and_saved_baseline() {
        let before = fixture();
        let proposal = Sidebar {
            open: false,
            width: 321.25,
        };
        let gm = scope(Mode::Gm).expected(&before, proposal).unwrap();
        assert_eq!(
            gm["state"]["working"]["sidebar"],
            json!({"open":false,"width":321.25})
        );
        assert_eq!(gm["state"]["layouts"], before["state"]["layouts"]);
        assert_eq!(gm["state"]["history"], before["state"]["history"]);
        assert_eq!(gm["layoutDirty"], true);
        assert_eq!(gm["persisted"], true);
        assert!(gm["state"].get("presenterSidebar").is_none());
        let presenter = scope(Mode::Presenter).expected(&before, proposal).unwrap();
        assert_eq!(presenter["state"]["working"], before["state"]["working"]);
        assert_eq!(presenter["state"]["layouts"], before["state"]["layouts"]);
        assert_eq!(presenter["layoutDirty"], false);
        assert_eq!(presenter["workspaceRevision"], 9);
        let mut reset = scope(Mode::Presenter);
        reset.workspace_revision = 9;
        reset.preference = proposal;
        assert!(
            reset.expected(&presenter, Sidebar::default()).unwrap()["state"]
                .get("presenterSidebar")
                .is_none()
        );
        assert!(reset.expected(&before, Sidebar::default()).is_err());
        assert!(
            scope(Mode::Presenter)
                .expected(&before, Sidebar::default())
                .is_err()
        );
        assert!(
            scope(Mode::Presenter)
                .expected(
                    &before,
                    Sidebar {
                        open: false,
                        width: f64::NAN
                    }
                )
                .is_err()
        );
    }
    #[test]
    fn strict_optional_preference_old_wire_and_drag_bounds() {
        let mut raw = fixture();
        assert_eq!(
            serde_json::from_value::<WorkspaceStatus>(raw.clone())
                .unwrap()
                .state
                .sidebar(Mode::Presenter),
            Sidebar::default()
        );
        for value in [
            json!(null),
            json!({"open":true,"width":256}),
            json!({"open":false,"width":199.9}),
            json!({"open":false,"width":401}),
            json!({"open":false,"width":300,"private":true}),
        ] {
            raw["state"]["presenterSidebar"] = value;
            assert!(serde_json::from_value::<WorkspaceStatus>(raw.clone()).is_err());
        }
        raw["state"]["presenterSidebar"] = json!({"open":false,"width":301.25});
        assert_eq!(
            serde_json::from_value::<WorkspaceStatus>(raw)
                .unwrap()
                .state
                .sidebar(Mode::Presenter),
            Sidebar {
                open: false,
                width: 301.25
            }
        );
        let mut drag = DragState::new(scope(Mode::Gm), 42);
        assert_eq!(drag.proposal(48.).unwrap().width, 304.);
        assert_eq!(drag.proposal(200.).unwrap().width, 400.);
        assert_eq!(drag.proposal(-500.).unwrap().width, 200.);
        assert!(drag.proposal(f32::NAN).is_none());
    }
    #[test]
    fn capability_requires_exact_schema_not_optional_default() {
        let action = json!({"type":"object","additionalProperties":false,"required":["kind","open","width"],"properties":{"kind":{"const":"setPresenterSidebar","type":"string"},"open":{"type":"boolean"},"width":{"format":"double","maximum":400,"minimum":200,"type":"number"}}});
        let mut described = json!({"queries":["workspace.status"],"mutations":["workspace.apply"],"methods":{"workspace.apply":{"$defs":{"Action":{"oneOf":[action]}}}}});
        assert!(supported(&described));
        described["methods"]["workspace.apply"]["$defs"]["Action"]["oneOf"][0]["properties"]["width"]
            ["maximum"] = json!(500);
        assert!(!supported(&described));
        assert!(!supported(
            &json!({"presenterSidebar":{"open":false,"width":300}})
        ));
    }
}
