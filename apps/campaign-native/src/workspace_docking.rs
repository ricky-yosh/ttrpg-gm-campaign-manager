//! Pure local drag-docking geometry and admission for the single GM window.
//! A Rune adapter supplies a complete, measured pane-body map (window points)
//! and handles same-strip reorder. No tree edits or workspace revision changes
//! happen during hover; a matching released intent becomes one host
//! workspace.apply Move/Split. This helper never changes Presenter output.
use std::{collections::HashSet, path::PathBuf};
type Id = u32;
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub campaign_id: String,
    pub path: Option<PathBuf>,
    pub campaign_revision: u64,
    pub workspace_revision: u64,
    pub layout_id: Id,
    /// Increment on pane-body geometry changes, including scale/resize.
    pub geometry_generation: u64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
impl Rect {
    fn right(self) -> f32 {
        self.x + self.width
    }
    fn bottom(self) -> f32 {
        self.y + self.height
    }
    fn valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.
            && self.height > 0.
            && self.right().is_finite()
            && self.bottom().is_finite()
            && self.right() > self.x
            && self.bottom() > self.y
    }
    fn contains(self, p: [f32; 2]) -> bool {
        p[0] >= self.x && p[0] < self.right() && p[1] >= self.y && p[1] < self.bottom()
    }
    fn overlaps(self, other: Rect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pane {
    pub id: Id,
    pub body: Rect,
    pub tabs: Vec<Id>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Layout {
    pub scope: Scope,
    panes: Vec<Pane>,
}
impl Layout {
    /// No guessed/missing/overlapping bounds. The caller includes all current
    /// panes or withholds docking until Rune reports a complete layout pass.
    pub(crate) fn new(scope: Scope, panes: Vec<Pane>) -> Result<Self, String> {
        if scope.campaign_id.is_empty() || scope.layout_id == 0 || panes.is_empty() {
            return Err("Dock layout identity unavailable.".into());
        }
        let mut pane_ids = HashSet::new();
        let mut tab_ids = HashSet::new();
        for (index, pane) in panes.iter().enumerate() {
            if pane.id == 0
                || !pane_ids.insert(pane.id)
                || !pane.body.valid()
                || pane.tabs.iter().any(|id| *id == 0 || !tab_ids.insert(*id))
                || panes[..index]
                    .iter()
                    .any(|other| pane.body.overlaps(other.body))
            {
                return Err("Incomplete or ambiguous measured workspace pane layout.".into());
            }
        }
        Ok(Self { scope, panes })
    }
    pub(crate) fn pane(&self, id: Id) -> Option<&Pane> {
        self.panes.iter().find(|p| p.id == id)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Intent {
    /// Center drop. Append to the other pane, never clone the tab.
    Move {
        tab_id: Id,
        pane_id: Id,
        index: usize,
    },
    /// Edge drop. Host determines split axis/side and performs the tree edit:
    /// Left/Right => horizontal before/after; Top/Bottom => vertical before/after.
    Split {
        tab_id: Id,
        target_pane_id: Id,
        edge: Edge,
    },
}
impl Intent {
    pub(crate) fn pane(&self) -> Id {
        match self {
            Self::Move { pane_id, .. } => *pane_id,
            Self::Split { target_pane_id, .. } => *target_pane_id,
        }
    }
}
fn edge(rect: Rect, p: [f32; 2]) -> Option<Edge> {
    // Each edge is at most 20% of that dimension and 48 logical points.
    // Nearest physical edge wins at a corner; ties use left/right/top/bottom
    // order, consistently across hover and release.
    let x_band = (rect.width * 0.2).min(48.);
    let y_band = (rect.height * 0.2).min(48.);
    let distances = [
        (Edge::Left, p[0] - rect.x, x_band),
        (Edge::Right, rect.right() - p[0], x_band),
        (Edge::Top, p[1] - rect.y, y_band),
        (Edge::Bottom, rect.bottom() - p[1], y_band),
    ];
    distances
        .into_iter()
        .filter(|(_, distance, band)| *distance <= *band)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(edge, _, _)| edge)
}
fn resolve(
    layout: &Layout,
    source: Id,
    source_index: usize,
    tab: Id,
    point: [f32; 2],
) -> Option<Intent> {
    if !point.iter().all(|v| v.is_finite()) {
        return None;
    }
    let src = layout.pane(source)?;
    if src.tabs.get(source_index) != Some(&tab) {
        return None;
    }
    let target = layout.panes.iter().find(|p| p.body.contains(point))?;
    if let Some(edge) = edge(target.body, point) {
        // Show no invalid edge hint when the target would be emptied by the
        // drag. The host independently validates all tree/capacity rules.
        if target.tabs.len() <= usize::from(source == target.id) {
            return None;
        }
        Some(Intent::Split {
            tab_id: tab,
            target_pane_id: target.id,
            edge,
        })
    } else if source != target.id {
        Some(Intent::Move {
            tab_id: tab,
            pane_id: target.id,
            index: target.tabs.len(),
        })
    } else {
        None
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Gesture {
    measured: Layout,
    source_pane: Id,
    source_index: usize,
    tab_id: Id,
    preview: Option<Intent>,
    invalidated: bool,
}
impl Gesture {
    /// Start only from a real TabStrip tear-move payload, after its drag
    /// threshold; ordinary mouse-down and mere focus are never gestures.
    pub(crate) fn begin(
        measured: &Layout,
        source_pane: Id,
        source_index: usize,
        tab_id: Id,
        blocked: bool,
    ) -> Result<Self, String> {
        if blocked
            || measured
                .pane(source_pane)
                .and_then(|p| p.tabs.get(source_index))
                != Some(&tab_id)
        {
            return Err("Stale or blocked docking gesture.".into());
        }
        Ok(Self {
            measured: measured.clone(),
            source_pane,
            source_index,
            tab_id,
            preview: None,
            invalidated: false,
        })
    }
    pub(crate) fn source_matches(&self, pane: Id, index: usize, tab: Id) -> bool {
        self.source_pane == pane && self.source_index == index && self.tab_id == tab
    }
    pub(crate) fn preview(&self) -> Option<&Intent> {
        self.preview.as_ref()
    }
    pub(crate) fn hover(
        &mut self,
        current: &Layout,
        point: [f32; 2],
        blocked: bool,
    ) -> Option<&Intent> {
        if blocked || &self.measured != current {
            self.invalidated = true;
        }
        self.preview = if !self.invalidated {
            resolve(
                current,
                self.source_pane,
                self.source_index,
                self.tab_id,
                point,
            )
        } else {
            None
        };
        self.preview.as_ref()
    }
    /// Consume once on actual TabTearOut release. Require the exact scope,
    /// complete unchanged geometry and previously shown intent; stale/unknown
    /// release or pointer outside all panes is a cancellation. The adapter
    /// must cancel the gesture on Escape, reattach, focus loss or layout
    /// change, and never route the release as a second reorder.
    pub(crate) fn release(
        self,
        current: &Layout,
        source_pane: Id,
        source_index: usize,
        tab_id: Id,
        point: Option<[f32; 2]>,
        blocked: bool,
    ) -> Option<Intent> {
        if blocked
            || self.invalidated
            || &self.measured != current
            || source_pane != self.source_pane
            || source_index != self.source_index
            || tab_id != self.tab_id
        {
            return None;
        }
        let actual = resolve(current, source_pane, source_index, tab_id, point?)?;
        (self.preview.as_ref() == Some(&actual)).then_some(actual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn layout() -> Layout {
        Layout::new(
            Scope {
                host_generation: 7,
                campaign_id: "c".into(),
                path: Some("/fixture.campaign".into()),
                campaign_revision: 3,
                workspace_revision: 8,
                layout_id: 2,
                geometry_generation: 9,
            },
            vec![
                Pane {
                    id: 1,
                    body: Rect {
                        x: 10.,
                        y: 60.,
                        width: 300.,
                        height: 300.,
                    },
                    tabs: vec![3, 4],
                },
                Pane {
                    id: 2,
                    body: Rect {
                        x: 320.,
                        y: 60.,
                        width: 240.,
                        height: 300.,
                    },
                    tabs: vec![5],
                },
                Pane {
                    id: 7,
                    body: Rect {
                        x: 10.,
                        y: 370.,
                        width: 550.,
                        height: 200.,
                    },
                    tabs: vec![6],
                },
            ],
        )
        .unwrap()
    }
    fn target(l: &Layout, source: Id, index: usize, tab: Id, p: [f32; 2]) -> Option<Intent> {
        let mut g = Gesture::begin(l, source, index, tab, false).unwrap();
        g.hover(l, p, false);
        g.release(l, source, index, tab, Some(p), false)
    }
    #[test]
    fn center_move_preserves_identity_appends_and_accepts_lone_source() {
        let l = layout();
        assert_eq!(
            target(&l, 2, 0, 5, [150., 200.]),
            Some(Intent::Move {
                tab_id: 5,
                pane_id: 1,
                index: 2
            })
        );
        assert_eq!(
            target(&l, 1, 0, 3, [440., 200.]),
            Some(Intent::Move {
                tab_id: 3,
                pane_id: 2,
                index: 1
            })
        );
        assert_eq!(target(&l, 1, 0, 3, [150., 200.]), None);
        assert_eq!(l.pane(2).unwrap().tabs, [5]);
    }
    #[test]
    fn all_four_edges_nested_geometry_and_lone_own_rejection() {
        let l = layout();
        for (p, edge) in [
            ([322., 210.], Edge::Left),
            ([558., 210.], Edge::Right),
            ([430., 61.], Edge::Top),
            ([430., 359.], Edge::Bottom),
        ] {
            assert_eq!(
                target(&l, 1, 0, 3, p),
                Some(Intent::Split {
                    tab_id: 3,
                    target_pane_id: 2,
                    edge
                })
            );
        }
        assert_eq!(target(&l, 2, 0, 5, [330., 200.]), None);
        assert_eq!(
            target(&l, 1, 0, 3, [11., 200.]),
            Some(Intent::Split {
                tab_id: 3,
                target_pane_id: 1,
                edge: Edge::Left
            })
        );
        assert_eq!(
            target(&l, 2, 0, 5, [275., 371.]),
            Some(Intent::Split {
                tab_id: 5,
                target_pane_id: 7,
                edge: Edge::Top
            })
        );
        // At exact corner tie, horizontal before vertical.
        assert_eq!(
            target(&l, 1, 0, 3, [321., 61.]),
            Some(Intent::Split {
                tab_id: 3,
                target_pane_id: 2,
                edge: Edge::Left
            })
        );
    }
    #[test]
    fn gap_outside_stale_geometry_or_scope_and_wrong_release_cancel() {
        let l = layout();
        for p in [[315., 200.], [100., 40.], [f32::NAN, 0.], [560., 200.]] {
            assert_eq!(target(&l, 1, 0, 3, p), None)
        }
        let p = [440., 200.];
        let mut g = Gesture::begin(&l, 1, 0, 3, false).unwrap();
        g.hover(&l, p, false);
        assert_eq!(g.preview().unwrap().pane(), 2);
        let mut interrupted = g.clone();
        assert!(interrupted.hover(&l, p, true).is_none());
        assert!(interrupted.hover(&l, p, false).is_none());
        assert!(interrupted.release(&l, 1, 0, 3, Some(p), false).is_none());
        g.hover(&l, p, false);
        let mut stale = l.clone();
        stale.scope.geometry_generation += 1;
        assert_eq!(g.clone().release(&stale, 1, 0, 3, Some(p), false), None);
        stale = l.clone();
        stale.scope.path = Some("/copy.campaign".into());
        assert_eq!(g.clone().release(&stale, 1, 0, 3, Some(p), false), None);
        stale = l.clone();
        stale.scope.workspace_revision += 1;
        assert_eq!(g.clone().release(&stale, 1, 0, 3, Some(p), false), None);
        assert_eq!(g.clone().release(&l, 1, 1, 3, Some(p), false), None);
        assert_eq!(g.clone().release(&l, 1, 0, 3, Some(p), true), None);
        assert_eq!(g.clone().release(&l, 1, 0, 3, None, false), None);
        assert_eq!(g.release(&l, 1, 0, 3, Some([322., 200.]), false), None);
    }
    #[test]
    fn no_preview_no_commit_and_ambiguous_layout_rejected() {
        let l = layout();
        let g = Gesture::begin(&l, 1, 0, 3, false).unwrap();
        assert_eq!(g.release(&l, 1, 0, 3, Some([440., 200.]), false), None);
        assert!(Gesture::begin(&l, 1, 1, 3, false).is_err());
        assert!(Gesture::begin(&l, 1, 0, 3, true).is_err());
        let mut overlap = l.panes.clone();
        overlap[1].body.x = 20.;
        assert!(Layout::new(l.scope.clone(), overlap).is_err());
        let mut dup = l.panes.clone();
        dup[1].tabs.push(3);
        assert!(Layout::new(l.scope.clone(), dup).is_err());
        let mut bad = l.panes.clone();
        bad[0].body.width = f32::INFINITY;
        assert!(Layout::new(l.scope.clone(), bad).is_err());
    }
}
