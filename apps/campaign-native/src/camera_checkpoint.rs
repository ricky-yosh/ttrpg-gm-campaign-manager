//! Pure latest-only GM camera checkpoint policy. A local camera is a
//! workspace preference, not a campaign draft or a Presenter command.
//! The adapter keeps this queue on the UI thread, while the owned serial
//! worker submits only one immutable workspace.setPosition attempt.
//! Successful acknowledgements update the accepted workspace metadata
//! without replacing/resetting the live canvas or any in-progress pan.

use crate::{
    map_canvas::Camera,
    workspace::{Action, Id, Node, ViewPosition, WorkspaceStatus},
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

pub(crate) const QUIET: Duration = Duration::from_millis(150);

/// Stable exact canvas mount identity. Workspace revision is intentionally
/// independent: this mount stays valid across its own accepted camera write.
/// A Save As/open/layout/revision/record switch requires an explicit new mount.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub package_path: Option<PathBuf>,
    pub campaign_id: String,
    pub campaign_revision: u64,
    pub layout_id: Id,
    pub tab_id: Id,
    pub map_id: String,
    pub mount_epoch: u64,
}
impl Scope {
    fn valid(&self) -> bool {
        !self.campaign_id.trim().is_empty()
            && !self.map_id.trim().is_empty()
            && self.layout_id > 0
            && self.tab_id > 0
            && self.mount_epoch > 0
    }
    fn matches_workspace(&self, status: &WorkspaceStatus) -> bool {
        self.valid()
            && status.campaign_id == self.campaign_id
            && status.state.active_layout == self.layout_id
            && status.focused_tab().is_some_and(|tab| {
                tab.id == self.tab_id && tab.destination.map_id() == Some(self.map_id.as_str())
            })
    }
}
fn canonical(camera: Camera) -> bool {
    camera.normalized() == Some(camera)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Accepted {
    pub scope: Scope,
    pub workspace_revision: u64,
    pub position: ViewPosition,
}
impl Accepted {
    pub(crate) fn from_status(scope: Scope, status: &WorkspaceStatus) -> Result<Self, String> {
        if !scope.matches_workspace(status) {
            return Err("Camera checkpoint belongs to another workspace mount.".into());
        }
        let position = status
            .focused_tab()
            .expect("validated focused tab")
            .position
            .clone();
        if position.camera.is_some_and(|camera| !canonical(camera)) {
            return Err("Accepted workspace camera is outside native canonical bounds.".into());
        }
        Ok(Self {
            scope,
            workspace_revision: status.workspace_revision,
            position,
        })
    }
    pub(crate) fn camera(&self) -> Camera {
        self.position.camera.unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Desired {
    generation: u64,
    camera: Camera,
    due: Instant,
}
/// One immutable serial checkpoint. Only the requested camera is replaced;
/// all scroll, filter, inspector and selected identity fields are retained
/// from the authoritative tab position at dispatch.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Attempt {
    pub accepted: Accepted,
    generation: u64,
    requested: ViewPosition,
}
impl Attempt {
    pub(crate) fn action(&self) -> Action {
        Action::SetPosition {
            tab_id: self.accepted.scope.tab_id,
            position: self.requested.clone(),
        }
    }
    #[cfg(test)]
    pub(crate) fn camera(&self) -> Camera {
        self.requested.camera.expect("explicit desired camera")
    }
    #[cfg(test)]
    pub(crate) fn expected_revision(&self) -> u64 {
        self.accepted.workspace_revision
    }
    /// Validate the typed, independently accepted UI-visible workspace
    /// transition. The core owns private navigation history position refresh
    /// and named saved arrangements; layoutDirty may legitimately change
    /// in either direction. No other visible working/layout/focus metadata
    /// may change. An actual camera change requires exact +1 revision.
    pub(crate) fn validate_ack(
        &self,
        prior: &WorkspaceStatus,
        ack: &WorkspaceStatus,
    ) -> Result<Accepted, String> {
        let s = &self.accepted.scope;
        if Accepted::from_status(s.clone(), prior)? != self.accepted
            || !s.matches_workspace(ack)
            || self.accepted.workspace_revision.checked_add(1) != Some(ack.workspace_revision)
            || ack.state.active_layout != prior.state.active_layout
            || ack.state.working.focused_pane != prior.state.working.focused_pane
            || ack.state.working.sidebar.open != prior.state.working.sidebar.open
            || ack.state.working.sidebar.width != prior.state.working.sidebar.width
            || ack.can_go_back != prior.can_go_back
            || ack.can_go_forward != prior.can_go_forward
            || ack.persisted != (prior.persisted || s.package_path.is_some())
            || ack.state.layouts.len() != prior.state.layouts.len()
            || ack
                .state
                .layouts
                .iter()
                .zip(&prior.state.layouts)
                .any(|(a, b)| a.id != b.id || a.name != b.name)
            || !same_tree(
                &prior.state.working.tree,
                &ack.state.working.tree,
                s.tab_id,
                &self.requested,
            )
        {
            return Err(
                "Camera checkpoint acknowledgement changed unrelated workspace metadata.".into(),
            );
        }
        let accepted = Accepted::from_status(s.clone(), ack)?;
        if accepted.position != self.requested {
            return Err("Camera acknowledgement differs from submitted position.".into());
        }
        Ok(accepted)
    }
}

/// Exact UI-visible tree equality, except the one requested tab position.
/// Core's native workspace decoder already bounds depth and width, but
/// iterative traversal avoids recursion within this verifier as well.
pub(crate) fn same_tree(prior: &Node, ack: &Node, tab_id: Id, position: &ViewPosition) -> bool {
    let mut stack = vec![(prior, ack)];
    let mut count = 0usize;
    let mut found = false;
    while let Some((a, b)) = stack.pop() {
        count += 1;
        if count > 4096 {
            return false;
        }
        match (a, b) {
            (
                Node::Pane {
                    id: a_id,
                    tabs: a_tabs,
                    active_tab: a_active,
                },
                Node::Pane {
                    id: b_id,
                    tabs: b_tabs,
                    active_tab: b_active,
                },
            ) => {
                if a_id != b_id || a_active != b_active || a_tabs.len() != b_tabs.len() {
                    return false;
                }
                for (a, b) in a_tabs.iter().zip(b_tabs) {
                    if a.id != b.id || a.destination != b.destination {
                        return false;
                    }
                    if a.id == tab_id {
                        if found || &b.position != position {
                            return false;
                        }
                        found = true;
                    } else if a.position != b.position {
                        return false;
                    }
                }
            }
            (
                Node::Split {
                    id: a_id,
                    axis: a_axis,
                    ratio: a_ratio,
                    first: a_first,
                    second: a_second,
                },
                Node::Split {
                    id: b_id,
                    axis: b_axis,
                    ratio: b_ratio,
                    first: b_first,
                    second: b_second,
                },
            ) => {
                if a_id != b_id || a_axis != b_axis || a_ratio != b_ratio {
                    return false;
                }
                stack.push((a_first, b_first));
                stack.push((a_second, b_second));
            }
            _ => return false,
        }
    }
    found
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Adoption {
    /// Do not invoke set_camera, cancel, or replace canvas. Even when there
    /// is no newer *finished* event, a middle-pan may still be in progress.
    KeepLiveCanvas,
    /// Another explicit local camera change exists; retain its due time and
    /// submit latest only when the serial worker and any sticky Stop allow.
    KeepLiveCanvasAndPending,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rollback {
    /// Cancel current gesture before applying this accepted camera; no retry
    /// of the rejected generation or any coalesced newer input.
    pub camera: Camera,
}
#[derive(Clone, Debug)]
pub(crate) struct Queue {
    accepted: Accepted,
    generation: u64,
    latest: Option<Desired>,
    in_flight: Option<Attempt>,
    reconcile_required: bool,
}
impl Queue {
    pub(crate) fn new(accepted: Accepted) -> Self {
        Self {
            accepted,
            generation: 0,
            latest: None,
            in_flight: None,
            reconcile_required: false,
        }
    }
    pub(crate) fn accepted(&self) -> &Accepted {
        &self.accepted
    }
    pub(crate) fn pending_camera(&self) -> Option<Camera> {
        self.latest.as_ref().map(|v| v.camera)
    }
    pub(crate) fn in_flight(&self) -> bool {
        self.in_flight.is_some()
    }
    pub(crate) fn needs_reconcile(&self) -> bool {
        self.reconcile_required
    }
    fn exact_scope(&self, scope: &Scope) -> Result<(), String> {
        if scope != &self.accepted.scope || self.reconcile_required {
            Err("Camera checkpoint mount changed or needs reconciliation.".into())
        } else {
            Ok(())
        }
    }
    /// Just the newest local camera value, never an event backlog.
    /// During an outstanding attempt, even returning to the original
    /// accepted camera is a newer explicit desire: the old attempt may
    /// commit and must not erase that reversal.
    pub(crate) fn record(
        &mut self,
        scope: &Scope,
        camera: Camera,
        now: Instant,
    ) -> Result<(), String> {
        self.exact_scope(scope)?;
        if !canonical(camera) {
            return Err("Local camera is outside canonical bounds.".into());
        }
        let generation = self
            .generation
            .checked_add(1)
            .ok_or("Camera generation exhausted.")?;
        let due = now
            .checked_add(QUIET)
            .ok_or("Camera debounce deadline unavailable.")?;
        self.generation = generation;
        if self.in_flight.is_none() && self.accepted.position.camera == Some(camera) {
            self.latest = None;
        } else {
            self.latest = Some(Desired {
                generation,
                camera,
                due,
            });
        }
        Ok(())
    }
    pub(crate) fn remaining(&self, now: Instant) -> Option<Duration> {
        if self.reconcile_required || self.in_flight.is_some() {
            return None;
        }
        self.latest
            .as_ref()
            .map(|v| v.due.saturating_duration_since(now))
    }
    /// Called only after adapter evaluates fresh local scope, serial worker,
    /// dialog/critical failure and sticky Stop admission. force is for an
    /// explicit ordinary navigation/save/close preflush, never for Stop.
    pub(crate) fn begin(
        &mut self,
        current: &Accepted,
        now: Instant,
        force: bool,
    ) -> Result<Option<Attempt>, String> {
        self.exact_scope(&current.scope)?;
        if current != &self.accepted || self.in_flight.is_some() {
            return Err("Camera base position or workspace revision changed.".into());
        }
        let Some(latest) = self.latest.as_ref() else {
            return Ok(None);
        };
        if !force && now < latest.due {
            return Ok(None);
        }
        if current.position.camera == Some(latest.camera) {
            self.latest = None;
            return Ok(None);
        }
        current
            .workspace_revision
            .checked_add(1)
            .ok_or("Workspace revision exhausted.")?;
        let mut requested = current.position.clone();
        requested.camera = Some(latest.camera);
        let attempt = Attempt {
            accepted: current.clone(),
            generation: latest.generation,
            requested,
        };
        self.in_flight = Some(attempt.clone());
        Ok(Some(attempt))
    }
    fn exact_attempt(&self, scope: &Scope, attempt: &Attempt) -> Result<(), String> {
        self.exact_scope(scope)?;
        if self.in_flight.as_ref() != Some(attempt) {
            return Err("Stale or duplicate camera checkpoint completion.".into());
        }
        Ok(())
    }
    /// Known before-send refusal only. The local latest desire stays queued;
    /// no host invocation occurred, so this is not an uncertain retry.
    pub(crate) fn not_admitted(&mut self, scope: &Scope, attempt: &Attempt) -> Result<(), String> {
        self.exact_attempt(scope, attempt)?;
        self.in_flight = None;
        // A newer reversal may now equal the last accepted camera.
        if self
            .latest
            .as_ref()
            .is_some_and(|v| Some(v.camera) == self.accepted.position.camera)
        {
            self.latest = None;
        }
        Ok(())
    }
    /// Authoritative successful ack. Even if an in-progress pan has not
    /// emitted a finished camera event yet, NEVER restore old camera pixels.
    /// Merge only accepted workspace status; adapter owns live canvas.
    pub(crate) fn accept(
        &mut self,
        scope: &Scope,
        attempt: &Attempt,
        prior: &WorkspaceStatus,
        ack: &WorkspaceStatus,
    ) -> Result<Adoption, String> {
        self.exact_attempt(scope, attempt)?;
        let accepted = attempt.validate_ack(prior, ack)?;
        self.accepted = accepted;
        self.in_flight = None;
        if self.latest.as_ref().is_some_and(|v| {
            v.generation <= attempt.generation || Some(v.camera) == self.accepted.position.camera
        }) {
            self.latest = None;
        }
        Ok(if self.latest.is_some() {
            Adoption::KeepLiveCanvasAndPending
        } else {
            Adoption::KeepLiveCanvas
        })
    }
    /// Known rejected mutation, no authoritative change. Do not spin
    /// retrying a validation/storage failure. New explicit local input is
    /// allowed only after the adapter has actually rolled back/canceled.
    pub(crate) fn rejected(
        &mut self,
        scope: &Scope,
        attempt: &Attempt,
    ) -> Result<Rollback, String> {
        self.exact_attempt(scope, attempt)?;
        self.in_flight = None;
        self.latest = None;
        Ok(Rollback {
            camera: self.accepted.camera(),
        })
    }
    /// Conflict/unsupported ack/uncertainty. Last accepted camera can be
    /// restored for display, but no further checkpoint may be submitted
    /// until an explicit authoritative same-scope rebind or new mount.
    pub(crate) fn fault(&mut self, scope: &Scope, attempt: &Attempt) -> Result<Rollback, String> {
        let rollback = self.rejected(scope, attempt)?;
        self.reconcile_required = true;
        Ok(rollback)
    }
    /// Compound ordinary command preflushed the latest camera on its worker
    /// snapshot. Adopt its exact accepted same-mount camera only after the
    /// adapter independently verified the compound result. This is not used
    /// for Stop (which must never wait on a camera flush).
    pub(crate) fn rebase_preflushed(&mut self, current: Accepted) -> Result<(), String> {
        if self.reconcile_required
            || self.in_flight.is_some()
            || current.scope != self.accepted.scope
            || current.workspace_revision < self.accepted.workspace_revision
            || (current.workspace_revision == self.accepted.workspace_revision
                && current.position != self.accepted.position)
            || self
                .latest
                .as_ref()
                .is_some_and(|v| Some(v.camera) != current.position.camera)
        {
            return Err("Ordinary command did not acknowledge the pending camera; retain or roll back explicitly.".into());
        }
        self.accepted = current;
        self.latest = None;
        Ok(())
    }
    /// Explicit reconciled/rebased accepted snapshot after other host work.
    /// Never silently overwrite a local unsubmitted camera. A compound
    /// operation which preflushed it must provide the exact accepted target;
    /// otherwise adapter resolves rollback/reconcile explicitly.
    pub(crate) fn rebase_clean(&mut self, current: Accepted) -> Result<(), String> {
        if self.in_flight.is_some()
            || self.latest.is_some()
            || current.scope != self.accepted.scope
            || current.workspace_revision < self.accepted.workspace_revision
            || (current.workspace_revision == self.accepted.workspace_revision
                && current.position != self.accepted.position)
        {
            return Err("Camera queue has pending intent or a stale accepted scope.".into());
        }
        self.accepted = current;
        self.reconcile_required = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn scope() -> Scope {
        Scope {
            host_generation: 1,
            package_path: Some("/tmp/atlas.campaign".into()),
            campaign_id: "c".into(),
            campaign_revision: 7,
            layout_id: 1,
            tab_id: 3,
            map_id: "map".into(),
            mount_epoch: 1,
        }
    }
    fn status(rev: u64, camera: Option<Camera>) -> WorkspaceStatus {
        serde_json::from_value(json!({"campaignId":"c","workspaceRevision":rev,"persisted":true,"layoutDirty":true,
            "canGoBack":true,"canGoForward":false,"state":{"activeLayout":1,"layouts":[{"id":1,"name":"Default"}],
                "working":{"focusedPane":2,"sidebar":{"open":true,"width":240},"tree":{"kind":"split","id":7,"axis":"horizontal","ratio":0.6,
                    "first":{"kind":"pane","id":2,"activeTab":3,"tabs":[{"id":3,"destination":{"kind":"record","recordKind":"map","recordId":"map"},
                        "position":{"camera":camera,"scrollX":18,"scrollY":29,"filter":"preserve","selectedPinId":"pin"}}]},
                    "second":{"kind":"pane","id":4,"activeTab":5,"tabs":[{"id":5,"destination":{"kind":"inventory"},"position":{"scrollY":44}}]}}}}})).unwrap()
    }
    fn zoom(z: f64) -> Camera {
        Camera {
            x: 0.44,
            y: 0.61,
            zoom: z,
        }
    }
    fn queue() -> Queue {
        Queue::new(Accepted::from_status(scope(), &status(8, None)).unwrap())
    }
    #[test]
    fn burst_coalesces_latest_and_preserves_all_other_position_fields() {
        let mut q = queue();
        let t = Instant::now();
        let s = scope();
        q.record(&s, zoom(1.2), t).unwrap();
        q.record(&s, zoom(1.44), t + Duration::from_millis(90))
            .unwrap();
        q.record(&s, zoom(1.728), t + Duration::from_millis(140))
            .unwrap();
        assert_eq!(q.pending_camera(), Some(zoom(1.728)));
        assert_eq!(
            q.remaining(t + Duration::from_millis(289)),
            Some(Duration::from_millis(1))
        );
        assert!(
            q.begin(&q.accepted().clone(), t + Duration::from_millis(289), false)
                .unwrap()
                .is_none()
        );
        let a = q
            .begin(&q.accepted().clone(), t + Duration::from_millis(290), false)
            .unwrap()
            .unwrap();
        assert_eq!(a.camera(), zoom(1.728));
        let Action::SetPosition { tab_id, position } = a.action() else {
            panic!()
        };
        assert_eq!(tab_id, 3);
        assert_eq!(position.scroll_x, 18.);
        assert_eq!(position.scroll_y, 29.);
        assert_eq!(position.filter, "preserve");
        assert_eq!(position.selected_pin_id.as_deref(), Some("pin"));
        assert_eq!(a.expected_revision(), 8);
        assert!(
            q.begin(&q.accepted().clone(), t + Duration::from_secs(1), true)
                .is_err()
        );
    }
    #[test]
    fn ack_a_retains_newer_b_without_canvas_reset_and_coalesces_c() {
        let mut q = queue();
        let s = scope();
        let t = Instant::now();
        q.record(&s, zoom(2.), t).unwrap();
        let a = q.begin(&q.accepted().clone(), t, true).unwrap().unwrap();
        q.record(&s, zoom(3.), t + Duration::from_millis(10))
            .unwrap();
        q.record(&s, zoom(4.), t + Duration::from_millis(20))
            .unwrap();
        assert_eq!(q.remaining(t + Duration::from_secs(5)), None);
        assert_eq!(
            q.accept(&s, &a, &status(8, None), &status(9, Some(zoom(2.))))
                .unwrap(),
            Adoption::KeepLiveCanvasAndPending
        );
        assert_eq!(q.accepted().camera(), zoom(2.));
        assert_eq!(q.pending_camera(), Some(zoom(4.)));
        let c = q
            .begin(&q.accepted().clone(), t + Duration::from_secs(1), false)
            .unwrap()
            .unwrap();
        assert_eq!(c.camera(), zoom(4.));
        assert_eq!(c.expected_revision(), 9);
        assert_eq!(
            q.accept(
                &s,
                &c,
                &status(9, Some(zoom(2.))),
                &status(10, Some(zoom(4.)))
            )
            .unwrap(),
            Adoption::KeepLiveCanvas
        );
        assert!(q.pending_camera().is_none());
        // An unreported in-progress pan must never be reset by the ack;
        // adapter only receives KeepLiveCanvas, not an instruction to set it.
        assert_eq!(q.accepted().camera(), zoom(4.));
    }
    #[test]
    fn reversal_while_inflight_still_uses_new_generation() {
        let s = scope();
        let t = Instant::now();
        let mut q =
            Queue::new(Accepted::from_status(s.clone(), &status(8, Some(zoom(2.)))).unwrap());
        q.record(&s, zoom(4.), t).unwrap();
        let a = q.begin(&q.accepted().clone(), t, true).unwrap().unwrap();
        q.record(&s, zoom(2.), t).unwrap();
        assert_eq!(
            q.accept(
                &s,
                &a,
                &status(8, Some(zoom(2.))),
                &status(9, Some(zoom(4.)))
            )
            .unwrap(),
            Adoption::KeepLiveCanvasAndPending
        );
        let b = q.begin(&q.accepted().clone(), t, true).unwrap().unwrap();
        assert_eq!(b.camera(), zoom(2.));
        // If reversal was before actual submit admission, no host change
        // occurred and no redundant write remains.
        q.not_admitted(&s, &b).unwrap();
        assert_eq!(q.pending_camera(), Some(zoom(2.)));
        let b = q.begin(&q.accepted().clone(), t, true).unwrap().unwrap();
        assert_eq!(
            q.accept(
                &s,
                &b,
                &status(9, Some(zoom(4.))),
                &status(10, Some(zoom(2.)))
            )
            .unwrap(),
            Adoption::KeepLiveCanvas
        );
    }
    #[test]
    fn mismatched_ack_scope_revision_or_unrelated_tree_never_adopts() {
        let mut q = queue();
        let s = scope();
        let t = Instant::now();
        q.record(&s, zoom(2.), t).unwrap();
        let a = q.begin(&q.accepted().clone(), t, true).unwrap().unwrap();
        assert!(
            q.accept(&s, &a, &status(8, None), &status(10, Some(zoom(2.))))
                .is_err()
        );
        let mut bad = status(9, Some(zoom(2.)));
        bad.state.working.sidebar.width = 250.;
        assert!(q.accept(&s, &a, &status(8, None), &bad).is_err());
        let mut bad = status(9, Some(zoom(2.)));
        if let Node::Split { second, .. } = &mut bad.state.working.tree
            && let Node::Pane { tabs, .. } = second.as_mut()
        {
            tabs[0].position.scroll_y = 45.
        }
        assert!(q.accept(&s, &a, &status(8, None), &bad).is_err());
        let mut other = s.clone();
        other.package_path = Some("/tmp/copy.campaign".into());
        other.mount_epoch += 1;
        assert!(
            q.accept(&other, &a, &status(8, None), &status(9, Some(zoom(2.))))
                .is_err()
        );
        assert!(q.in_flight());
        assert!(q.accepted().position.camera.is_none());
        let rollback = q.fault(&s, &a).unwrap();
        assert_eq!(rollback.camera, Camera::default());
        assert!(q.needs_reconcile());
        assert!(q.pending_camera().is_none());
        assert!(q.record(&s, zoom(3.), t).is_err());
        q.rebase_clean(Accepted::from_status(s.clone(), &status(9, Some(zoom(2.)))).unwrap())
            .unwrap();
        assert!(!q.needs_reconcile());
    }
    #[test]
    fn known_rejection_clears_newer_intent_and_requires_new_gesture() {
        let mut q = queue();
        let s = scope();
        let t = Instant::now();
        q.record(&s, zoom(2.), t).unwrap();
        let a = q.begin(&q.accepted().clone(), t, true).unwrap().unwrap();
        q.record(&s, zoom(3.), t).unwrap();
        assert_eq!(q.rejected(&s, &a).unwrap().camera, Camera::default());
        assert!(q.pending_camera().is_none());
        assert!(!q.in_flight());
        assert!(!q.needs_reconcile());
        assert!(q.begin(&q.accepted().clone(), t, true).unwrap().is_none());
        q.record(&s, zoom(4.), t).unwrap();
        assert!(q.begin(&q.accepted().clone(), t, true).unwrap().is_some());
    }
    #[test]
    fn ordinary_preflush_must_match_latest_exposure_and_mount() {
        let mut q = queue();
        let s = scope();
        let t = Instant::now();
        q.record(&s, zoom(2.), t).unwrap();
        let wrong = Accepted::from_status(s.clone(), &status(9, Some(zoom(3.)))).unwrap();
        assert!(q.rebase_preflushed(wrong).is_err());
        assert_eq!(q.pending_camera(), Some(zoom(2.)));
        let same_revision = q.accepted().workspace_revision;
        let matching_stale =
            Accepted::from_status(s.clone(), &status(same_revision, Some(zoom(2.)))).unwrap();
        assert!(q.rebase_preflushed(matching_stale).is_err());
        let matching = Accepted::from_status(s.clone(), &status(9, Some(zoom(2.)))).unwrap();
        q.rebase_preflushed(matching).unwrap();
        assert!(q.pending_camera().is_none());
        assert_eq!(q.accepted().camera(), zoom(2.));
        let changed = Accepted::from_status(s.clone(), &status(9, Some(zoom(3.)))).unwrap();
        assert!(q.rebase_clean(changed).is_err());
        assert_eq!(q.accepted().camera(), zoom(2.));
    }
    #[test]
    fn real_host_compact_ack_exact_workspace() {
        use std::{
            io::{BufRead, BufReader, Write},
            process::{Child, ChildStdin, ChildStdout, Command, Stdio},
        };
        let Ok(host) = std::env::var("CAMPAIGN_CAMERA_TEST_HOST") else {
            return;
        };
        struct Host {
            child: Child,
            input: ChildStdin,
            output: BufReader<ChildStdout>,
            serial: u64,
        }
        impl Drop for Host {
            fn drop(&mut self) {
                let _ = self.child.kill();
                let _ = self.child.wait();
            }
        }
        impl Host {
            fn call(&mut self, method: &str, params: serde_json::Value) -> serde_json::Value {
                self.serial += 1;
                writeln!(
                    self.input,
                    "{}",
                    json!({"jsonrpc":"2.0","id":self.serial,"method":method,"params":params})
                )
                .unwrap();
                self.input.flush().unwrap();
                let mut line = String::new();
                assert!(self.output.read_line(&mut line).unwrap() > 0);
                let row: serde_json::Value = serde_json::from_str(&line).unwrap();
                assert_eq!(row["id"], self.serial);
                row.get("result")
                    .unwrap_or_else(|| panic!("{method}: {row}"))
                    .clone()
            }
        }
        let mut child = Command::new(host)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut h = Host {
            child,
            input,
            output,
            serial: 0,
        };
        let new = h.call(
            "campaign.new",
            json!({"name":"Synthetic camera queue","expectedRevision":0}),
        );
        let cid = new["campaign"]["id"].as_str().unwrap().to_owned();
        let rev = new["revision"].as_u64().unwrap();
        let map=h.call("map.create",json!({"name":"Synthetic atlas","kind":"World","image":{"type":"img","url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="},"width":4,"height":4,"expectedRevision":rev}));
        let mid = map["map"]["id"].as_str().unwrap().to_owned();
        let rev = map["revision"].as_u64().unwrap();
        let w: WorkspaceStatus =
            serde_json::from_value(h.call("workspace.status", json!({}))).unwrap();
        let workspace:WorkspaceStatus=serde_json::from_value(h.call("workspace.apply",json!({"campaignId":cid,"expectedWorkspaceRevision":w.workspace_revision,"action":{"kind":"open","destination":{"kind":"record","recordKind":"map","recordId":mid}}}))).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let pkg = dir.path().join("synthetic.campaign");
        let saved = h.call("campaign.save", json!({"expectedRevision":rev,"path":pkg}));
        let accepted_path = PathBuf::from(saved["path"].as_str().unwrap());
        let prior: WorkspaceStatus =
            serde_json::from_value(h.call("workspace.status", json!({}))).unwrap();
        let s = Scope {
            host_generation: 1,
            package_path: Some(accepted_path),
            campaign_id: cid.clone(),
            campaign_revision: rev,
            layout_id: prior.state.active_layout,
            tab_id: prior.focused_tab().unwrap().id,
            map_id: mid,
            mount_epoch: 1,
        };
        assert_eq!(workspace.focused_tab().unwrap().id, s.tab_id);
        let before = h.call("campaign.inspect", json!({}));
        let presenter = h.call("presentation.status", json!({}));
        let mut q = Queue::new(Accepted::from_status(s.clone(), &prior).unwrap());
        let t = Instant::now();
        q.record(&s, zoom(2.), t).unwrap();
        let a = q.begin(&q.accepted().clone(), t, true).unwrap().unwrap();
        q.record(&s, zoom(3.), t).unwrap();
        let ack:WorkspaceStatus=serde_json::from_value(h.call("workspace.apply",json!({"campaignId":cid,"expectedWorkspaceRevision":a.expected_revision(),"action":a.action()}))).unwrap();
        assert_eq!(
            q.accept(&s, &a, &prior, &ack).unwrap(),
            Adoption::KeepLiveCanvasAndPending
        );
        let b = q.begin(&q.accepted().clone(), t, true).unwrap().unwrap();
        let final_ack:WorkspaceStatus=serde_json::from_value(h.call("workspace.apply",json!({"campaignId":cid,"expectedWorkspaceRevision":b.expected_revision(),"action":b.action()}))).unwrap();
        assert_eq!(
            q.accept(&s, &b, &ack, &final_ack).unwrap(),
            Adoption::KeepLiveCanvas
        );
        assert_eq!(
            Accepted::from_status(s.clone(), &final_ack)
                .unwrap()
                .camera(),
            zoom(3.)
        );
        assert_eq!(h.call("campaign.inspect", json!({})), before);
        assert_eq!(h.call("presentation.status", json!({})), presenter);
        assert_eq!(
            h.call("presentation.live", json!({})),
            serde_json::Value::Null
        );
    }
}
