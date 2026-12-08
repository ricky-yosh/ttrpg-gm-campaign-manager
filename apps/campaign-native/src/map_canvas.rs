//! Renderer-local map camera, hit testing, and gesture adapter.
//!
//! Accepted map positions come from the host. This module does not calculate
//! grid snapping, movement distances, visibility, traversal cost, or modify
//! records. A completed token drag requests a backend movement preview; only a
//! verified preview can be consumed once for a semantic token.move request.

use rune::{
    Color, Drag, El, MagnifyEvent, Phase, Pixels, PointerButton, Shape, Tx, WheelEvent, canvas, el,
    text,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_DISPLAY_GESTURE: AtomicU64 = AtomicU64::new(1);
fn display_gesture_id(drag: &mut Drag) -> Option<u64> {
    if drag.phase == Phase::Down {
        let id = NEXT_DISPLAY_GESTURE.fetch_add(1, Ordering::Relaxed);
        // Rune's drag scratch is retained with the actual pointer claim
        // across frames/handler rerenders. Four exact 16-bit components
        // preserve the full gesture ID, rather than a renderer-local float.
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

const MIN_ZOOM: f64 = 0.2;
const MAX_ZOOM: f64 = 12.0;
const MAX_CENTER: f64 = 1_000_000.0;
const MAX_VIEWPORT: f64 = 1_000_000.0;
const DRAG_THRESHOLD: f64 = 4.0;
const MAX_PREVIEW_POINTS: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    fn finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    pub fn in_map(self) -> bool {
        (0.0..=1.0).contains(&self.x) && (0.0..=1.0).contains(&self.y)
    }

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }

    fn subtract(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }

    fn distance_squared(self, other: Self) -> f64 {
        (self.x - other.x).powi(2) + (self.y - other.y).powi(2)
    }

    fn draw(self) -> [f32; 2] {
        [self.x as f32, self.y as f32]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub width: f64,
    pub height: f64,
}

impl Viewport {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    fn valid(self) -> bool {
        (1e-6..=MAX_VIEWPORT).contains(&self.width) && (1e-6..=MAX_VIEWPORT).contains(&self.height)
    }

    fn contains(self, point: Point, margin: f64) -> bool {
        (-margin..=self.width + margin).contains(&point.x)
            && (-margin..=self.height + margin).contains(&point.y)
    }

    fn center(self) -> Point {
        Point::new(self.width / 2.0, self.height / 2.0)
    }
}

/// Normalized image center and zoom relative to the fitted map. The layout
/// checkpoint stores the same three values independent of viewport dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            x: 0.5,
            y: 0.5,
            zoom: 1.0,
        }
    }
}

impl Camera {
    pub fn normalized(self) -> Option<Self> {
        if !self.x.is_finite() || !self.y.is_finite() || !self.zoom.is_finite() || self.zoom <= 0.0
        {
            return None;
        }
        Some(Self {
            x: self.x.clamp(-MAX_CENTER, MAX_CENTER),
            y: self.y.clamp(-MAX_CENTER, MAX_CENTER),
            zoom: self.zoom.clamp(MIN_ZOOM, MAX_ZOOM),
        })
    }
}

/// Rendering geometry. Map points are normalized over original image pixels
/// while screen points are viewport-local Rune layout points (not device px).
#[derive(Debug, Clone, Copy)]
pub struct Geometry {
    viewport: Viewport,
    camera: Camera,
    image_scale: f64,
    drawn_width: f64,
    drawn_height: f64,
}

impl Geometry {
    pub fn new(image: [u32; 2], viewport: Viewport, camera: Camera) -> Option<Self> {
        if image[0] == 0 || image[1] == 0 || !viewport.valid() {
            return None;
        }
        let camera = camera.normalized()?;
        Self::with_camera(image, viewport, camera)
    }

    // Public framing has its own core-authoritative [1,16] zoom range
    // and bounded normalized center, independent of GM canvas gestures.
    pub fn new_public(image: [u32; 2], viewport: Viewport, camera: Camera) -> Option<Self> {
        if image[0] == 0
            || image[1] == 0
            || !viewport.valid()
            || !(0.0..=1.0).contains(&camera.x)
            || !(0.0..=1.0).contains(&camera.y)
            || !(1.0..=16.0).contains(&camera.zoom)
        {
            return None;
        }
        Self::with_camera(image, viewport, camera)
    }

    fn with_camera(image: [u32; 2], viewport: Viewport, camera: Camera) -> Option<Self> {
        let image_width = f64::from(image[0]);
        let image_height = f64::from(image[1]);
        let image_scale =
            (viewport.width / image_width).min(viewport.height / image_height) * camera.zoom;
        let drawn_width = image_width * image_scale;
        let drawn_height = image_height * image_scale;
        if !image_scale.is_finite()
            || image_scale <= 0.0
            || !drawn_width.is_finite()
            || !drawn_height.is_finite()
        {
            return None;
        }
        Some(Self {
            viewport,
            camera,
            image_scale,
            drawn_width,
            drawn_height,
        })
    }

    pub fn image_scale(self) -> f64 {
        self.image_scale
    }

    pub fn map_to_screen(self, point: Point) -> Point {
        let center = self.viewport.center();
        Point::new(
            center.x + (point.x - self.camera.x) * self.drawn_width,
            center.y + (point.y - self.camera.y) * self.drawn_height,
        )
    }

    /// The inverse is deliberately not clamped: pointer-centered zoom needs
    /// points in the letterbox, and panning can place the center off-map.
    pub fn screen_to_map(self, point: Point) -> Point {
        let center = self.viewport.center();
        Point::new(
            self.camera.x + (point.x - center.x) / self.drawn_width,
            self.camera.y + (point.y - center.y) / self.drawn_height,
        )
    }

    pub fn image_rect(self) -> [f64; 4] {
        let origin = self.map_to_screen(Point::new(0.0, 0.0));
        [origin.x, origin.y, self.drawn_width, self.drawn_height]
    }

    /// Content follows the pointer; camera center moves the opposite way.
    pub fn pan(self, delta: Point) -> Option<Camera> {
        Camera {
            x: self.camera.x - delta.x / self.drawn_width,
            y: self.camera.y - delta.y / self.drawn_height,
            zoom: self.camera.zoom,
        }
        .normalized()
    }

    /// Keep the actual normalized image point under the pointer invariant,
    /// including when the zoom factor is clamped to the supported range.
    pub fn zoom_about(self, pointer: Point, factor: f64) -> Option<Camera> {
        if !pointer.finite() || !factor.is_finite() || factor <= 0.0 {
            return None;
        }
        let next_zoom = (self.camera.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if next_zoom == self.camera.zoom {
            return Some(self.camera);
        }
        let ratio = next_zoom / self.camera.zoom;
        let before = self.screen_to_map(pointer);
        let center = self.viewport.center();
        Camera {
            x: before.x - (pointer.x - center.x) / (self.drawn_width * ratio),
            y: before.y - (pointer.y - center.y) / (self.drawn_height * ratio),
            zoom: next_zoom,
        }
        .normalized()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnchorKind {
    Pin,
    Party,
    Token,
}

impl AnchorKind {
    fn rank(self) -> u8 {
        match self {
            Self::Pin => 0,
            Self::Party => 1,
            Self::Token => 2,
        }
    }

    fn radius(self) -> f64 {
        match self {
            Self::Pin => 10.0,
            Self::Party => 12.0,
            Self::Token => 14.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AnchorKey {
    pub kind: AnchorKind,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Anchor {
    pub key: AnchorKey,
    /// Accepted center position from the host, not a local proposed movement.
    pub point: Point,
    pub label: String,
    pub draggable: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    map_id: String,
    revision: u64,
    image: [u32; 2],
    anchors: Vec<Anchor>,
}

impl Scene {
    pub fn new(
        map_id: String,
        revision: u64,
        image: [u32; 2],
        anchors: Vec<Anchor>,
    ) -> Result<Self, &'static str> {
        if map_id.is_empty() || image[0] == 0 || image[1] == 0 {
            return Err("Invalid map canvas identity or image dimensions.");
        }
        let mut seen = HashSet::new();
        if anchors.iter().any(|anchor| {
            anchor.key.id.is_empty() || !anchor.point.in_map() || !seen.insert(&anchor.key)
        }) {
            return Err("Invalid or duplicate map canvas anchor.");
        }
        Ok(Self {
            map_id,
            revision,
            image,
            anchors,
        })
    }

    pub fn map_id(&self) -> &str {
        &self.map_id
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn image_size(&self) -> [u32; 2] {
        self.image
    }
    pub fn anchors(&self) -> &[Anchor] {
        &self.anchors
    }

    fn anchor(&self, key: &AnchorKey) -> Option<&Anchor> {
        self.anchors.iter().find(|anchor| &anchor.key == key)
    }
}

/// Visual hit order is deterministic: tokens above party above pins, then
/// later anchors of the same kind. Logical point hit areas remain usable at
/// every camera zoom; tactical footprints are not inferred here.
pub fn hit_test(scene: &Scene, geometry: Geometry, pointer: Point) -> Option<&Anchor> {
    if !geometry.viewport.contains(pointer, 0.0) {
        return None;
    }
    scene
        .anchors
        .iter()
        .enumerate()
        .filter(|(_, anchor)| {
            let center = geometry.map_to_screen(anchor.point);
            pointer.distance_squared(center) <= (anchor.key.kind.radius() + 4.0).powi(2)
        })
        .max_by_key(|(index, anchor)| (anchor.key.kind.rank(), *index))
        .map(|(_, anchor)| anchor)
}

/// The wire-compatible single completed straight-segment proposal. Its start
/// is the exact accepted token anchor captured when the drag began.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenProposal {
    pub map_id: String,
    pub token_id: String,
    pub expected_revision: u64,
    pub points: Vec<Point>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenPreviewRequest<'a> {
    pub map_id: &'a str,
    pub token_id: &'a str,
    pub points: &'a [Point],
}

impl TokenProposal {
    /// token.previewMove takes the path and IDs, not expectedRevision.
    pub fn preview_request(&self) -> TokenPreviewRequest<'_> {
        TokenPreviewRequest {
            map_id: &self.map_id,
            token_id: &self.token_id,
            points: &self.points,
        }
    }
}

/// Adapted from the host's read-only token.previewMove result. Effective
/// points, ghost, and optional formatted measurement are host-owned.
#[derive(Debug, Clone, PartialEq)]
pub struct BackendPreview {
    pub map_id: String,
    pub token_id: String,
    pub revision: u64,
    pub requested_points: Vec<Point>,
    pub effective_points: Vec<Point>,
    pub ghost: Point,
    pub measurement_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnchorMove {
    pub map_id: String,
    pub expected_revision: u64,
    pub anchor: AnchorKey,
    pub original: Point,
    pub destination: Point,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPhase {
    Down,
    Move,
    Up,
}
#[derive(Debug, Clone, PartialEq)]
pub enum CanvasEvent {
    CameraChanged(Camera),
    SelectionChanged(Option<AnchorKey>),
    /// Call token.previewMove; do not commit token.move until Confirm.
    TokenPreviewRequested(TokenProposal),
    /// Pin/party movement intent for the owning map-update adapter.
    AnchorMoveRequested(AnchorMove),
    /// Armed authoring tool, actual viewport-local click only (not a drag).
    PlacementClicked(Point),
    DisplayGesture {
        gesture_id: u64,
        phase: DisplayPhase,
        point: Point,
        cancelled: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerMode {
    SelectOrDrag,
    Pan,
    Place,
}

#[derive(Debug, Clone)]
enum Gesture {
    Place {
        start: Point,
        moved: bool,
    },
    Pan {
        original: Camera,
        start: Point,
        camera_only: bool,
        original_selection: Option<AnchorKey>,
    },
    Anchor {
        key: AnchorKey,
        origin: Point,
        grab_offset: Point,
        start: Point,
        current: Option<Point>,
        draggable: bool,
        original_selection: Option<AnchorKey>,
    },
}

#[derive(Debug, Clone)]
enum PendingPreview {
    Awaiting(TokenProposal),
    Verified {
        proposal: TokenProposal,
        result: BackendPreview,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ghost {
    pub anchor: AnchorKey,
    pub endpoint: Point,
    pub path: Vec<Point>,
    /// False means a tentative point is outside the image. It is rendered
    /// visibly invalid and releasing there never emits a movement request.
    pub valid: bool,
    /// False means tentative pointer position, not a snapped host result.
    pub verified: bool,
    pub measurement_label: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MapCanvas {
    scene: Scene,
    viewport: Viewport,
    camera: Camera,
    selected: Option<AnchorKey>,
    gesture: Option<Gesture>,
    pending: Option<PendingPreview>,
}

impl MapCanvas {
    pub fn new(scene: Scene, restored_camera: Option<Camera>) -> Self {
        Self {
            scene,
            viewport: Viewport::new(0.0, 0.0),
            camera: restored_camera
                .and_then(Camera::normalized)
                .unwrap_or_default(),
            selected: None,
            gesture: None,
            pending: None,
        }
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }
    pub fn camera(&self) -> Camera {
        self.camera
    }
    pub fn selected(&self) -> Option<&AnchorKey> {
        self.selected.as_ref()
    }

    pub(crate) fn select_accepted_pin(&mut self, key: AnchorKey) -> Result<(), String> {
        if key.kind != AnchorKind::Pin
            || self.scene.anchor(&key).is_none()
            || self.gesture.is_some()
            || self.pending.is_some()
        {
            return Err("Accepted pin selection is unavailable.".into());
        }
        self.selected = Some(key);
        Ok(())
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    pub fn geometry(&self) -> Option<Geometry> {
        Geometry::new(self.scene.image, self.viewport, self.camera)
    }

    /// Apply authoritative accepted state, never a tentative drag position.
    /// Changing map or revision invalidates any outstanding preview.
    pub fn replace_scene(&mut self, scene: Scene, restored_camera: Option<Camera>) {
        let different_map = scene.map_id != self.scene.map_id;
        if scene != self.scene {
            self.cancel();
        }
        self.scene = scene;
        if different_map {
            self.camera = restored_camera
                .and_then(Camera::normalized)
                .unwrap_or_default();
            self.selected = None;
        } else if self
            .selected
            .as_ref()
            .is_some_and(|key| self.scene.anchor(key).is_none())
        {
            self.selected = None;
        }
    }

    pub fn set_viewport(&mut self, viewport: Viewport) {
        if self.viewport == viewport {
            return;
        }
        // A resize changes the screen/map transform mid-gesture. Cancel only
        // the pointer gesture; normalized verified proposals are unaffected.
        self.cancel_gesture();
        self.viewport = if viewport.valid() {
            viewport
        } else {
            Viewport::new(0.0, 0.0)
        };
    }

    pub fn fit(&mut self) -> Option<CanvasEvent> {
        self.cancel_gesture();
        self.set_camera(Camera::default())
    }

    pub fn set_camera(&mut self, camera: Camera) -> Option<CanvasEvent> {
        let camera = camera.normalized()?;
        if self.camera == camera {
            return None;
        }
        self.cancel_gesture();
        self.camera = camera;
        Some(CanvasEvent::CameraChanged(camera))
    }

    pub fn pan(&mut self, delta: Point) -> Option<CanvasEvent> {
        if self.gesture.is_some() {
            return None;
        }
        let camera = self.geometry()?.pan(delta)?;
        self.set_camera(camera)
    }

    pub fn zoom_about(&mut self, pointer: Point, factor: f64) -> Option<CanvasEvent> {
        if self.gesture.is_some() {
            return None;
        }
        let camera = self.geometry()?.zoom_about(pointer, factor)?;
        self.set_camera(camera)
    }

    pub fn begin_drag(&mut self, pointer: Point, mode: PointerMode) {
        self.cancel_gesture();
        let Some(geometry) = self.geometry() else {
            return;
        };
        if !geometry.viewport.contains(pointer, 0.0) {
            return;
        }
        if mode == PointerMode::Place {
            self.pending = None;
            self.gesture = Some(Gesture::Place {
                start: pointer,
                moved: false,
            });
            return;
        }
        let original_selection = self.selected.clone();
        if mode == PointerMode::SelectOrDrag {
            self.pending = None;
            if let Some(anchor) = hit_test(&self.scene, geometry, pointer) {
                self.selected = Some(anchor.key.clone());
                self.gesture = Some(Gesture::Anchor {
                    key: anchor.key.clone(),
                    origin: anchor.point,
                    grab_offset: anchor.point.subtract(geometry.screen_to_map(pointer)),
                    start: pointer,
                    current: Some(anchor.point),
                    draggable: anchor.draggable,
                    original_selection,
                });
                return;
            }
            self.selected = None;
        }
        self.gesture = Some(Gesture::Pan {
            original: self.camera,
            start: pointer,
            camera_only: mode == PointerMode::Pan,
            original_selection,
        });
    }

    pub fn update_drag(&mut self, pointer: Point) {
        if !pointer.finite() {
            return;
        }
        let Some(geometry) = self.geometry() else {
            return;
        };
        match &mut self.gesture {
            Some(Gesture::Place { start, moved }) => {
                *moved |= start.distance_squared(pointer) >= DRAG_THRESHOLD.powi(2);
            }
            Some(Gesture::Pan {
                original, start, ..
            }) => {
                if let Some(camera) = Geometry::new(self.scene.image, self.viewport, *original)
                    .and_then(|geometry| geometry.pan(pointer.subtract(*start)))
                {
                    self.camera = camera;
                }
            }
            Some(Gesture::Anchor {
                grab_offset,
                current,
                draggable,
                ..
            }) if *draggable => {
                // Preserve the actual requested center, even outside the
                // map. Silently snapping or clipping it would commit a
                // different position from the user's gesture.
                let point = geometry.screen_to_map(pointer).add(*grab_offset);
                *current = point.finite().then_some(point);
            }
            _ => {}
        }
    }

    /// Emit at most one semantic event, and only at release. Cancelled
    /// gestures restore local camera/selection and never request a mutation.
    /// A selection-only click emits SelectionChanged; completed movement
    /// events identify the selected anchor, and CameraChanged accompanies a
    /// successful pan. The owning view may read selected() after any accepted
    /// event to checkpoint the resulting view selection.
    pub fn finish_drag(&mut self, pointer: Point, cancelled: bool) -> Option<CanvasEvent> {
        if cancelled || !pointer.finite() {
            self.cancel_gesture();
            return None;
        }
        self.update_drag(pointer);
        match self.gesture.take()? {
            Gesture::Place { moved, .. } => (!moved
                && self.geometry()?.viewport.contains(pointer, 0.))
            .then_some(CanvasEvent::PlacementClicked(pointer)),
            Gesture::Pan {
                original,
                original_selection,
                ..
            } => {
                if self.camera != original {
                    Some(CanvasEvent::CameraChanged(self.camera))
                } else if self.selected != original_selection {
                    Some(CanvasEvent::SelectionChanged(None))
                } else {
                    None
                }
            }
            Gesture::Anchor {
                key,
                origin,
                start,
                current,
                draggable,
                original_selection,
                ..
            } => {
                if !draggable || pointer.distance_squared(start) < DRAG_THRESHOLD.powi(2) {
                    return Some(CanvasEvent::SelectionChanged(Some(key)));
                }
                let Some(current) = current.filter(|point| point.in_map()) else {
                    // An off-map release cancels, not a move to the nearest
                    // edge. Restore the local selection as on Escape.
                    self.selected = original_selection;
                    return None;
                };
                if current == origin {
                    return Some(CanvasEvent::SelectionChanged(Some(key)));
                }
                if key.kind == AnchorKind::Token {
                    let proposal = TokenProposal {
                        map_id: self.scene.map_id.clone(),
                        token_id: key.id,
                        expected_revision: self.scene.revision,
                        points: vec![origin, current],
                    };
                    self.pending = Some(PendingPreview::Awaiting(proposal.clone()));
                    Some(CanvasEvent::TokenPreviewRequested(proposal))
                } else {
                    Some(CanvasEvent::AnchorMoveRequested(AnchorMove {
                        map_id: self.scene.map_id.clone(),
                        expected_revision: self.scene.revision,
                        anchor: key,
                        original: origin,
                        destination: current,
                    }))
                }
            }
        }
    }

    fn cancel_gesture(&mut self) {
        match self.gesture.take() {
            Some(Gesture::Pan {
                original,
                original_selection,
                ..
            }) => {
                self.camera = original;
                self.selected = original_selection;
            }
            Some(Gesture::Anchor {
                original_selection, ..
            }) => {
                self.selected = original_selection;
            }
            Some(Gesture::Place { .. }) | None => {}
        }
    }

    pub fn cancel(&mut self) {
        self.cancel_gesture();
        self.pending = None;
    }
    pub(crate) fn cancel_pan(&mut self) {
        if matches!(self.gesture, Some(Gesture::Pan { .. })) {
            self.cancel_gesture();
        }
    }
    /// Primary selection/placement/drag cannot cross a compact checkpoint
    /// admission boundary. Only an already active dedicated middle pan may
    /// continue while the serial camera acknowledgement is outstanding.
    pub(crate) fn gesture_active(&self) -> bool {
        self.gesture.is_some()
    }
    pub(crate) fn cancel_non_camera_gesture(&mut self) {
        if self.gesture.as_ref().is_some_and(|g| {
            !matches!(
                g,
                Gesture::Pan {
                    camera_only: true,
                    ..
                }
            )
        }) {
            self.cancel_gesture();
        }
    }

    /// Accept only the exact outstanding proposal's host response. Stale or
    /// out-of-order results cannot replace a newer candidate, and no result
    /// changes the authoritative Scene anchors.
    pub fn install_preview(&mut self, result: BackendPreview) -> bool {
        let Some(PendingPreview::Awaiting(proposal)) = &self.pending else {
            return false;
        };
        if result.map_id != self.scene.map_id
            || result.revision != self.scene.revision
            || result.map_id != proposal.map_id
            || result.token_id != proposal.token_id
            || result.revision != proposal.expected_revision
            || result.requested_points != proposal.points
            || result.effective_points.len() != proposal.points.len()
            || result.effective_points.len() < 2
            || result.effective_points.len() > MAX_PREVIEW_POINTS
            || !result.effective_points.iter().all(|point| point.in_map())
            || result.effective_points.last() != Some(&result.ghost)
        {
            return false;
        }
        self.pending = Some(PendingPreview::Verified {
            proposal: proposal.clone(),
            result,
        });
        true
    }

    pub fn can_commit(&self) -> bool {
        matches!(&self.pending, Some(PendingPreview::Verified { proposal, .. })
            if proposal.expected_revision == self.scene.revision && proposal.map_id == self.scene.map_id)
    }

    /// Explicit Confirm consumes the same requested path once. The host
    /// recomputes authoritative snapping/distance and checks the revision.
    pub fn take_commit(&mut self) -> Option<TokenProposal> {
        if !self.can_commit() {
            return None;
        }
        let Some(PendingPreview::Verified { proposal, .. }) = self.pending.take() else {
            return None;
        };
        Some(proposal)
    }

    pub fn ghost(&self) -> Option<Ghost> {
        if let Some(Gesture::Anchor {
            key,
            origin,
            current: Some(current),
            draggable: true,
            ..
        }) = &self.gesture
            && origin != current
        {
            return Some(Ghost {
                anchor: key.clone(),
                endpoint: *current,
                path: vec![*origin, *current],
                valid: current.in_map(),
                verified: false,
                measurement_label: None,
            });
        }
        match self.pending.as_ref()? {
            PendingPreview::Awaiting(proposal) => Some(Ghost {
                anchor: AnchorKey {
                    kind: AnchorKind::Token,
                    id: proposal.token_id.clone(),
                },
                endpoint: *proposal.points.last()?,
                path: proposal.points.clone(),
                valid: true,
                verified: false,
                measurement_label: None,
            }),
            PendingPreview::Verified { proposal, result } => Some(Ghost {
                anchor: AnchorKey {
                    kind: AnchorKind::Token,
                    id: proposal.token_id.clone(),
                },
                endpoint: result.ghost,
                path: result.effective_points.clone(),
                valid: true,
                verified: true,
                measurement_label: result.measurement_label.clone(),
            }),
        }
    }
}

fn tint(value: &str) -> Color {
    rune::color::hex(value).expect("static map color")
}

fn circle(center: Point, radius: f64) -> Vec<[f32; 2]> {
    (0..32)
        .map(|index| {
            let angle = std::f64::consts::TAU * f64::from(index) / 32.0;
            Point::new(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
            .draw()
        })
        .collect()
}

fn anchor_color(kind: AnchorKind) -> Color {
    match kind {
        AnchorKind::Pin => tint("#eac46f"),
        AnchorKind::Party => tint("#77d7ba"),
        AnchorKind::Token => tint("#df8676"),
    }
}

fn ghost_center(ghost: &Ghost, geometry: Geometry) -> Point {
    let point = geometry.map_to_screen(ghost.endpoint);
    if ghost.valid {
        return point;
    }
    // Keep an invalid-drop indicator visible when the pointer travels beyond
    // the clipped viewport. This bounds drawing only, never its raw map
    // coordinate or the semantic movement request (which is rejected).
    let x_margin = ghost
        .anchor
        .kind
        .radius()
        .min(geometry.viewport.width / 2.0);
    let y_margin = ghost
        .anchor
        .kind
        .radius()
        .min(geometry.viewport.height / 2.0);
    Point::new(
        point.x.clamp(x_margin, geometry.viewport.width - x_margin),
        point.y.clamp(y_margin, geometry.viewport.height - y_margin),
    )
}

fn overlay(state: &MapCanvas, geometry: Geometry) -> Shape {
    let mut shape = Shape::new();
    // Draw the tentative or backend-owned route before accepted anchors.
    if let Some(ghost) = state.ghost() {
        let color = if !ghost.valid {
            tint("#f26d6d")
        } else if ghost.verified {
            tint("#79d9f3")
        } else {
            tint("#dbd7bb").alpha(0.75)
        };
        shape = shape.stroke(
            ghost
                .path
                .iter()
                .enumerate()
                .map(|(index, point)| {
                    if index + 1 == ghost.path.len() {
                        ghost_center(&ghost, geometry).draw()
                    } else {
                        geometry.map_to_screen(*point).draw()
                    }
                })
                .collect::<Vec<_>>(),
            2.0,
            color,
        );
    }
    for kind in [AnchorKind::Pin, AnchorKind::Party, AnchorKind::Token] {
        for anchor in state
            .scene
            .anchors
            .iter()
            .filter(|anchor| anchor.key.kind == kind)
        {
            let center = geometry.map_to_screen(anchor.point);
            let radius = kind.radius();
            if !geometry.viewport.contains(center, radius + 3.0) {
                continue;
            }
            let selected = state.selected.as_ref() == Some(&anchor.key);
            shape = shape
                .fill(
                    circle(center, radius + if selected { 3.0 } else { 1.5 }),
                    if selected {
                        Color::WHITE
                    } else {
                        tint("#101b22")
                    },
                )
                .fill(circle(center, radius), anchor_color(kind));
            if kind == AnchorKind::Token {
                shape = shape.fill(circle(center, radius * 0.45), tint("#552622"));
            }
        }
    }
    if let Some(ghost) = state.ghost() {
        let center = ghost_center(&ghost, geometry);
        let radius = ghost.anchor.kind.radius();
        let color = if !ghost.valid {
            tint("#f26d6d")
        } else if ghost.verified {
            tint("#79d9f3")
        } else {
            tint("#f1e8bf")
        };
        let mut points = circle(center, radius);
        points.push(points[0]);
        shape = shape
            .fill(circle(center, radius), color.alpha(0.28))
            .stroke(points, 2.0, color);
    }
    shape
}

// Rune keeps the image/marker layers under a clipped viewport; handlers run
// on that unscaled viewport so Drag and WheelEvent local points match Geometry.
// The image argument is already decoded Pixels from the GM adapter, not a URL
// and not arbitrary private data in a player window.
#[cfg(test)]
pub fn map_canvas_view<S: 'static>(
    state: &MapCanvas,
    image: Option<&Pixels>,
    key: &str,
    lens: impl for<'a> Fn(&'a mut S) -> &'a mut MapCanvas + 'static,
    on_event: impl Fn(&mut S, CanvasEvent) + 'static,
) -> El {
    let lens = Rc::new(lens);
    let camera_lens = lens.clone();
    let on_event = Rc::new(on_event);
    let on_camera = on_event.clone();
    map_canvas_authoring_view(
        state,
        image,
        key,
        CanvasDecorations::default(),
        (move |app| lens(app), move |app, event| on_event(app, event)),
        (
            move |app| camera_lens(app),
            move |app, event| on_camera(app, event),
        ),
    )
}

#[derive(Default)]
pub struct CanvasDecorations<'a> {
    pub placement_armed: bool,
    pub authoring_ghost: Option<Point>,
    pub display_armed: bool,
    pub display_shape: Option<Shape>,
    pub private_decorative_shapes: Vec<Shape>,
    pub fog_overlay: Option<&'a Pixels>,
}
pub fn map_canvas_authoring_view<S: 'static>(
    state: &MapCanvas,
    image: Option<&Pixels>,
    key: &str,
    decorations: CanvasDecorations<'_>,
    primary: (
        impl for<'a> Fn(&'a mut S) -> &'a mut MapCanvas + 'static,
        impl Fn(&mut S, CanvasEvent) + 'static,
    ),
    camera: (
        impl for<'a> Fn(&'a mut S) -> &'a mut MapCanvas + 'static,
        impl Fn(&mut S, CanvasEvent) + 'static,
    ),
) -> El {
    let (lens, on_event) = primary;
    let (camera_lens, on_camera) = camera;
    let CanvasDecorations {
        placement_armed,
        authoring_ghost,
        display_armed,
        display_shape,
        private_decorative_shapes,
        fog_overlay,
    } = decorations;
    let lens = Rc::new(lens);
    let camera_lens = Rc::new(camera_lens);
    let on_event = Rc::new(on_event);
    let on_camera = Rc::new(on_camera);
    let layout_lens = camera_lens.clone();
    let wheel_lens = camera_lens.clone();
    let wheel_output = on_camera.clone();
    let magnify_lens = camera_lens.clone();
    let magnify_output = on_camera.clone();
    let mut view = el()
        .key(key)
        .label("GM map canvas")
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .fill(tint("#152128"))
        .clip_soft(0.0)
        .on_layout(move |app: &mut S, rect| {
            layout_lens(app).set_viewport(Viewport::new(f64::from(rect[2]), f64::from(rect[3])));
        })
        .pointer_buttons([PointerButton::Primary, PointerButton::Middle])
        .on_drag(move |app: &mut S, drag: &mut Drag, tx: &mut Tx| {
            let pointer = Point::new(f64::from(drag.x), f64::from(drag.y));
            if display_armed && tx.button() != PointerButton::Middle {
                let Some(gesture_id) = display_gesture_id(drag) else {
                    return;
                };
                let phase = match drag.phase {
                    Phase::Down => DisplayPhase::Down,
                    Phase::Move => DisplayPhase::Move,
                    Phase::Up => DisplayPhase::Up,
                };
                on_event(
                    app,
                    CanvasEvent::DisplayGesture {
                        gesture_id,
                        phase,
                        point: pointer,
                        cancelled: drag.cancelled(),
                    },
                );
                return;
            }
            let middle = tx.button() == PointerButton::Middle;
            let event = {
                let canvas = if middle { camera_lens(app) } else { lens(app) };
                match drag.phase {
                    Phase::Down => {
                        canvas.begin_drag(
                            pointer,
                            if tx.button() == PointerButton::Middle {
                                PointerMode::Pan
                            } else if placement_armed {
                                PointerMode::Place
                            } else {
                                PointerMode::SelectOrDrag
                            },
                        );
                        None
                    }
                    Phase::Move => {
                        canvas.update_drag(pointer);
                        None
                    }
                    Phase::Up => canvas.finish_drag(pointer, drag.cancelled()),
                }
            };
            if let Some(event) = event {
                if middle {
                    on_camera(app, event);
                } else {
                    on_event(app, event);
                }
            }
        })
        .on_wheel(move |app: &mut S, event: WheelEvent, _| {
            let canvas = wheel_lens(app);
            let result = if event.precise || event.touch {
                canvas.pan(Point::new(f64::from(event.dx), f64::from(event.dy)))
            } else {
                let factor = event
                    .ticks
                    .map(|ticks| 1.2f64.powf(f64::from(ticks)))
                    .unwrap_or_else(|| (f64::from(event.dy) / 200.0).clamp(-4.0, 4.0).exp());
                canvas.zoom_about(Point::new(f64::from(event.x), f64::from(event.y)), factor)
            };
            // The application may debounce camera checkpoint writes while a
            // wheel gesture is ongoing; these events never edit map records.
            if let Some(result) = result {
                wheel_output(app, result);
            }
            true
        })
        .on_magnify(move |app: &mut S, event: MagnifyEvent, _| {
            let result = magnify_lens(app).zoom_about(
                Point::new(f64::from(event.x), f64::from(event.y)),
                1.0 + f64::from(event.delta),
            );
            if let Some(result) = result {
                magnify_output(app, result);
            }
            true
        });
    if let Some(geometry) = state.geometry() {
        let rect = geometry.image_rect();
        let mut artwork = el()
            .key(format!("{key}-image"))
            .absolute(rect[0] as f32, rect[1] as f32)
            .size(rect[2] as f32, rect[3] as f32)
            .fill(tint("#34454c"));
        let image_size = state.scene.image_size();
        if let Some(image) = image.filter(|image| image.size() == (image_size[0], image_size[1])) {
            artwork = artwork.pixels(image);
        } else {
            artwork = artwork
                .center()
                .child(text("Map image unavailable").color(tint("#d0dbdb")));
        }
        let mut shapes = overlay(state, geometry);
        if let Some(point) = authoring_ghost.filter(|point| point.in_map()) {
            let center = geometry.map_to_screen(point);
            let color = tint("#f1e8bf");
            let mut outline = circle(center, 11.0);
            outline.push(outline[0]);
            shapes = shapes
                .fill(circle(center, 11.0), color.alpha(0.3))
                .stroke(outline, 2.0, color);
        }
        view = view.child(artwork);
        if let Some(fog) = fog_overlay.filter(|p| p.size() == (256, 256)) {
            view = view.child(
                el().key(format!("{key}-gm-fog"))
                    .absolute(rect[0] as f32, rect[1] as f32)
                    .size(rect[2] as f32, rect[3] as f32)
                    .pixels(fog),
            );
        }
        if let Some(display) = display_shape {
            view = view.child(
                canvas(display)
                    .key(format!("{key}-display-overlay"))
                    .absolute(0., 0.)
                    .size(
                        geometry.viewport.width as f32,
                        geometry.viewport.height as f32,
                    ),
            );
        }
        for (i, decoration) in private_decorative_shapes.into_iter().enumerate() {
            view = view.child(
                canvas(decoration)
                    .key(format!("{key}-private-decorative-{i}"))
                    .absolute(0., 0.)
                    .size(
                        geometry.viewport.width as f32,
                        geometry.viewport.height as f32,
                    )
                    .inert(),
            );
        }
        view = view.child(
            canvas(shapes)
                .key(format!("{key}-anchors"))
                .absolute(0.0, 0.0)
                .size(
                    geometry.viewport.width as f32,
                    geometry.viewport.height as f32,
                ),
        );
        // Small on-screen labels are not part of hit geometry and cannot
        // alter normalized anchors. Cull offscreen labels with their markers.
        for anchor in state.scene.anchors() {
            let center = geometry.map_to_screen(anchor.point);
            if anchor.label.is_empty() || !geometry.viewport.contains(center, 0.0) {
                continue;
            }
            let radius = anchor.key.kind.radius();
            view = view.child(
                text(anchor.label.clone())
                    .key(format!(
                        "{key}-label-{}-{}",
                        anchor.key.kind.rank(),
                        anchor.key.id
                    ))
                    .font(rune::TextStyle::new(11.0, 600.0))
                    .color(tint("#f4f1e6"))
                    .absolute((center.x + radius + 4.0) as f32, (center.y - 7.0) as f32),
            );
        }
        if let Some(ghost) = state.ghost() {
            let label = if !ghost.valid {
                "Outside map · release cancels".into()
            } else {
                ghost.measurement_label.unwrap_or_else(|| {
                    if ghost.verified {
                        "Verified preview"
                    } else {
                        "Tentative · unsnapped"
                    }
                    .into()
                })
            };
            view = view.child(
                text(label)
                    .key(format!("{key}-preview-label"))
                    .font(rune::TextStyle::new(12.0, 600.0))
                    .color(if ghost.valid {
                        tint("#dce9e8")
                    } else {
                        tint("#f26d6d")
                    })
                    .absolute(12.0, 12.0),
            );
        }
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};
    use serde_json::json;

    #[test]
    fn normalized_point_json_roundtrip_preserves_exact_bits() {
        // Exact arbitrary normalized positions from an actual core/CLI
        // one-ULP parser regression, not decimal rounding tolerances.
        let point = Point::new(
            f64::from_bits(0x3fdeb851eb851eb9),
            f64::from_bits(0x3fb7be310c285d48),
        );
        // Match native JSON-RPC's Value envelope then typed DTO decoding.
        let wire = serde_json::to_vec(&json!({"point":point})).unwrap();
        let envelope: serde_json::Value = serde_json::from_slice(&wire).unwrap();
        let decoded: Point = serde_json::from_value(envelope["point"].clone()).unwrap();
        assert_eq!(decoded.x.to_bits(), point.x.to_bits());
        assert_eq!(decoded.y.to_bits(), point.y.to_bits());
        let typed_wire = serde_json::to_string(&point).unwrap();
        let decoded: Point = serde_json::from_str(&typed_wire).unwrap();
        assert_eq!(decoded.x.to_bits(), point.x.to_bits());
        assert_eq!(decoded.y.to_bits(), point.y.to_bits());
    }

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-8, "{actual} != {expected}");
    }

    fn same_point(actual: Point, expected: Point) {
        close(actual.x, expected.x);
        close(actual.y, expected.y);
    }

    fn anchor(kind: AnchorKind, id: &str, point: Point, label: &str) -> Anchor {
        Anchor {
            key: AnchorKey {
                kind,
                id: id.into(),
            },
            point,
            label: label.into(),
            draggable: true,
        }
    }

    fn scene(revision: u64) -> Scene {
        Scene::new(
            "synthetic-map".into(),
            revision,
            [1000, 500],
            vec![
                anchor(AnchorKind::Pin, "same", Point::new(0.25, 0.25), "Gate"),
                anchor(AnchorKind::Token, "same", Point::new(0.25, 0.25), "Scout"),
                anchor(AnchorKind::Party, "party", Point::new(0.75, 0.6), "Party"),
            ],
        )
        .unwrap()
    }

    fn measured_scene() -> MapCanvas {
        let mut canvas = MapCanvas::new(scene(7), None);
        canvas.set_viewport(Viewport::new(900.0, 600.0));
        canvas
    }

    fn proposal_for_move(canvas: &mut MapCanvas) -> TokenProposal {
        let origin = Point::new(0.25, 0.25);
        let screen = canvas.geometry().unwrap().map_to_screen(origin);
        let grab = screen.add(Point::new(6.0, -4.0));
        let target = grab.add(Point::new(90.0, 45.0));
        canvas.begin_drag(grab, PointerMode::SelectOrDrag);
        canvas.update_drag(target);
        let ghost = canvas.ghost().unwrap();
        assert!(!ghost.verified);
        assert!(ghost.valid);
        same_point(ghost.endpoint, Point::new(0.35, 0.35));
        assert_eq!(canvas.scene.anchors()[1].point, origin);
        let Some(CanvasEvent::TokenPreviewRequested(proposal)) = canvas.finish_drag(target, false)
        else {
            panic!("completed token drag did not request a preview");
        };
        assert_eq!(proposal.map_id, "synthetic-map");
        assert_eq!(proposal.token_id, "same");
        assert_eq!(proposal.expected_revision, 7);
        assert_eq!(proposal.points[0], origin);
        same_point(proposal.points[1], Point::new(0.35, 0.35));
        proposal
    }

    fn preview(proposal: &TokenProposal, ghost: Point) -> BackendPreview {
        BackendPreview {
            map_id: proposal.map_id.clone(),
            token_id: proposal.token_id.clone(),
            revision: proposal.expected_revision,
            requested_points: proposal.points.clone(),
            effective_points: vec![proposal.points[0], ghost],
            ghost,
            measurement_label: Some("Host fixture: 15 ft".into()),
        }
    }

    #[test]
    fn non_square_fit_inverse_pointer_zoom_and_pan_preserve_normalized_coordinates() {
        let image = [1000, 500];
        let viewport = Viewport::new(900.0, 600.0);
        let geometry = Geometry::new(image, viewport, Camera::default()).unwrap();
        assert_eq!(geometry.image_rect(), [0.0, 75.0, 900.0, 450.0]);
        close(geometry.image_scale(), 0.9);
        let point = Point::new(0.2, 0.8);
        same_point(geometry.map_to_screen(point), Point::new(180.0, 435.0));
        same_point(geometry.screen_to_map(geometry.map_to_screen(point)), point);
        let pointer = Point::new(120.0, 20.0); // Pointer can be in the letterbox.
        let world = geometry.screen_to_map(pointer);
        assert!(world.y < 0.0);
        for factor in [0.001, 0.75, 2.0, 999.0] {
            let camera = geometry.zoom_about(pointer, factor).unwrap();
            let zoomed = Geometry::new(image, viewport, camera).unwrap();
            same_point(zoomed.screen_to_map(pointer), world);
            same_point(zoomed.map_to_screen(world), pointer);
        }
        let delta = Point::new(-34.0, 20.0);
        let camera = geometry.pan(delta).unwrap();
        let panned = Geometry::new(image, viewport, camera).unwrap();
        same_point(
            panned.map_to_screen(point),
            geometry.map_to_screen(point).add(delta),
        );
        assert!(Geometry::new([0, 200], viewport, Camera::default()).is_none());
        assert!(Geometry::new(image, Viewport::new(f64::NAN, 500.0), Camera::default()).is_none());
        assert!(geometry.zoom_about(pointer, 0.0).is_none());
        assert_eq!(geometry.zoom_about(pointer, 1.0), Some(Camera::default()));
        assert!(geometry.pan(Point::new(f64::INFINITY, 0.0)).is_none());
    }

    #[test]
    fn hits_use_drawn_centers_stable_kind_identity_and_topmost_order() {
        let scene = scene(7);
        let viewport = Viewport::new(900.0, 600.0);
        for zoom in [0.2, 1.0, 3.0, 12.0] {
            let geometry = Geometry::new(
                scene.image_size(),
                viewport,
                Camera {
                    x: 0.25,
                    y: 0.25,
                    zoom,
                },
            )
            .unwrap();
            let pointer = geometry.map_to_screen(Point::new(0.25, 0.25));
            let token = hit_test(&scene, geometry, pointer).unwrap();
            assert_eq!(token.key.kind, AnchorKind::Token);
            assert_eq!(token.key.id, "same");
            assert_eq!(
                hit_test(&scene, geometry, pointer.add(Point::new(17.0, 0.0)))
                    .unwrap()
                    .key
                    .kind,
                AnchorKind::Token
            );
            assert!(hit_test(&scene, geometry, Point::new(-1.0, 10.0)).is_none());
        }
        let mut anchors = scene.anchors().to_vec();
        anchors.push(anchors[0].clone());
        assert!(Scene::new("duplicate".into(), 0, [1000, 500], anchors).is_err());
    }

    #[test]
    fn semantic_token_drag_requires_exact_host_preview_before_single_confirm() {
        let mut canvas = measured_scene();
        let proposal = proposal_for_move(&mut canvas);
        assert_eq!(
            serde_json::to_value(proposal.preview_request()).unwrap(),
            json!({
                "mapId":"synthetic-map","tokenId":"same","points":proposal.points
            })
        );
        assert_eq!(
            serde_json::to_value(&proposal).unwrap()["expectedRevision"],
            7
        );
        assert!(!canvas.can_commit());
        assert!(canvas.take_commit().is_none());
        let mut stale = preview(&proposal, Point::new(0.4, 0.4));
        stale.revision -= 1;
        assert!(!canvas.install_preview(stale));
        let mut mismatched = preview(&proposal, Point::new(0.4, 0.4));
        mismatched.requested_points[1] = Point::new(0.1, 0.1);
        assert!(!canvas.install_preview(mismatched));
        let mut wrong_length = preview(&proposal, Point::new(0.4, 0.4));
        wrong_length
            .effective_points
            .insert(1, Point::new(0.3, 0.3));
        assert!(!canvas.install_preview(wrong_length));
        let mut too_short = preview(&proposal, Point::new(0.4, 0.4));
        too_short.effective_points.remove(0);
        assert!(!canvas.install_preview(too_short));
        assert!(!canvas.ghost().unwrap().verified);
        let verified = preview(&proposal, Point::new(0.4, 0.4));
        assert!(canvas.install_preview(verified));
        let ghost = canvas.ghost().unwrap();
        assert!(ghost.verified);
        assert_eq!(ghost.endpoint, Point::new(0.4, 0.4));
        assert_eq!(
            ghost.measurement_label.as_deref(),
            Some("Host fixture: 15 ft")
        );
        assert_eq!(canvas.scene.anchors()[1].point, Point::new(0.25, 0.25));
        assert_eq!(canvas.take_commit().unwrap(), proposal);
        assert!(canvas.take_commit().is_none());
        assert!(canvas.ghost().is_none());
        // The accepted token stays put until the real host refresh replaces it.
        assert_eq!(canvas.scene.anchors()[1].point, Point::new(0.25, 0.25));
    }

    #[test]
    fn canceled_and_stale_drags_never_request_edits_and_camera_fit_restores() {
        let mut canvas = measured_scene();
        let start = canvas
            .geometry()
            .unwrap()
            .map_to_screen(Point::new(0.25, 0.25));
        let end = start.add(Point::new(70.0, 40.0));
        canvas.begin_drag(start, PointerMode::SelectOrDrag);
        canvas.update_drag(end);
        assert!(canvas.ghost().is_some());
        assert!(canvas.finish_drag(end, true).is_none());
        assert!(canvas.ghost().is_none());
        canvas.begin_drag(start, PointerMode::Pan);
        canvas.update_drag(end);
        assert_ne!(canvas.camera(), Camera::default());
        assert!(canvas.finish_drag(end, true).is_none());
        assert_eq!(canvas.camera(), Camera::default());
        canvas.begin_drag(start, PointerMode::SelectOrDrag);
        canvas.update_drag(end);
        canvas.set_viewport(Viewport::new(800.0, 500.0));
        assert!(canvas.finish_drag(end, false).is_none());
        canvas.set_viewport(Viewport::new(900.0, 600.0));
        let proposal = proposal_for_move(&mut canvas);
        assert!(canvas.install_preview(preview(&proposal, Point::new(0.4, 0.4))));
        canvas.replace_scene(scene(8), None);
        assert!(canvas.take_commit().is_none());
        assert!(canvas.ghost().is_none());
        canvas.pan(Point::new(30.0, 20.0)).unwrap();
        canvas.zoom_about(Point::new(100.0, 100.0), 2.0).unwrap();
        assert_eq!(
            canvas.fit(),
            Some(CanvasEvent::CameraChanged(Camera::default()))
        );
        assert!(canvas.fit().is_none());
    }

    #[test]
    fn pin_or_party_drag_returns_one_request_without_local_mutation() {
        let mut canvas = measured_scene();
        let party = &canvas.scene.anchors()[2];
        let original = party.point;
        let key = party.key.clone();
        let start = canvas.geometry().unwrap().map_to_screen(original);
        canvas.begin_drag(start, PointerMode::SelectOrDrag);
        let destination = Point::new(0.85, 0.55);
        let end = canvas.geometry().unwrap().map_to_screen(destination);
        canvas.update_drag(end);
        same_point(canvas.ghost().unwrap().endpoint, destination);
        let Some(CanvasEvent::AnchorMoveRequested(movement)) = canvas.finish_drag(end, false)
        else {
            panic!("party request");
        };
        assert_eq!(movement.anchor, key);
        assert_eq!(movement.original, original);
        same_point(movement.destination, destination);
        assert_eq!(movement.expected_revision, 7);
        assert_eq!(canvas.scene.anchors()[2].point, original);
        assert!(canvas.finish_drag(end, false).is_none());
    }

    #[test]
    fn off_map_release_and_canceled_gestures_restore_selection_without_request() {
        let mut canvas = measured_scene();
        let party = canvas.scene.anchors()[2].clone();
        let party_screen = canvas.geometry().unwrap().map_to_screen(party.point);
        canvas.begin_drag(party_screen, PointerMode::SelectOrDrag);
        assert_eq!(
            canvas.finish_drag(party_screen, false),
            Some(CanvasEvent::SelectionChanged(Some(party.key.clone())))
        );
        let start = canvas
            .geometry()
            .unwrap()
            .map_to_screen(Point::new(0.25, 0.25));
        // The point lies in the letterbox, above the map, but still in the
        // viewport. A red invalid ghost retains the actual off-map input.
        let end = Point::new(360.0, 20.0);
        canvas.begin_drag(start, PointerMode::SelectOrDrag);
        assert_eq!(canvas.selected().unwrap().kind, AnchorKind::Token);
        canvas.update_drag(end);
        let ghost = canvas.ghost().unwrap();
        assert!(!ghost.valid);
        same_point(
            ghost.endpoint,
            canvas.geometry().unwrap().screen_to_map(end),
        );
        assert!(ghost.endpoint.y < 0.0);
        same_point(ghost_center(&ghost, canvas.geometry().unwrap()), end);
        assert!(canvas.finish_drag(end, false).is_none());
        assert_eq!(canvas.selected(), Some(&party.key));
        assert!(canvas.ghost().is_none());
        assert!(!canvas.can_commit());
        assert_eq!(canvas.scene.anchors()[1].point, Point::new(0.25, 0.25));

        // Escape or viewport loss restore the previously selected anchor.
        canvas.begin_drag(start, PointerMode::SelectOrDrag);
        canvas.update_drag(start.add(Point::new(40.0, 20.0)));
        assert!(canvas.finish_drag(start, true).is_none());
        assert_eq!(canvas.selected(), Some(&party.key));
        canvas.begin_drag(start, PointerMode::SelectOrDrag);
        canvas.set_viewport(Viewport::new(500.0, 400.0));
        assert_eq!(canvas.selected(), Some(&party.key));
        canvas.set_viewport(Viewport::new(900.0, 600.0));
        let blank = Point::new(500.0, 550.0);
        canvas.begin_drag(blank, PointerMode::SelectOrDrag);
        assert!(canvas.selected().is_none());
        assert!(canvas.finish_drag(blank, true).is_none());
        assert_eq!(canvas.selected(), Some(&party.key));

        // Also reject a non-token move and a far-outside viewport drop.
        canvas.begin_drag(party_screen, PointerMode::SelectOrDrag);
        canvas.update_drag(Point::new(2000.0, -500.0));
        let ghost = canvas.ghost().unwrap();
        assert!(!ghost.valid);
        assert!(ghost.endpoint.x > 1.0 && ghost.endpoint.y < 0.0);
        assert!(
            canvas
                .geometry()
                .unwrap()
                .viewport
                .contains(ghost_center(&ghost, canvas.geometry().unwrap()), 0.0)
        );
        assert!(
            canvas
                .finish_drag(Point::new(2000.0, -500.0), false)
                .is_none()
        );
        assert_eq!(canvas.scene.anchors()[2].point, party.point);
    }

    struct Fixture {
        canvas: MapCanvas,
        image: Pixels,
        events: Vec<CanvasEvent>,
    }

    fn fixture_view(state: &Fixture, _: &mut Cx<Fixture>) -> El {
        map_canvas_view(
            &state.canvas,
            Some(&state.image),
            "map-fixture",
            |state: &mut Fixture| &mut state.canvas,
            |state, event| {
                if let CanvasEvent::TokenPreviewRequested(proposal) = &event {
                    // Synthetic backend response, not client-side snapping.
                    assert!(
                        state
                            .canvas
                            .install_preview(preview(proposal, Point::new(0.4, 0.4)))
                    );
                }
                state.events.push(event);
            },
        )
    }

    fn settle(runtime: &mut Runtime<Fixture>) {
        for _ in 0..300 {
            if !runtime.frame(1.0 / 60.0) && !runtime.has_pending_input() {
                return;
            }
        }
        panic!("Rune canvas fixture never settled");
    }

    #[test]
    fn rune_pointer_and_pinch_events_drive_real_canvas_without_mutating_map() {
        let mut rgba = Vec::with_capacity(1000 * 500 * 4);
        for y in 0..500 {
            for x in 0..1000 {
                let tile = ((x / 50 + y / 50) % 2) as u8;
                rgba.extend_from_slice(&[65 + tile * 25, 90 + tile * 20, 85 + tile * 12, 255]);
            }
        }
        let image = Pixels::from_rgba(1000, 500, rgba);
        let mut runtime = Runtime::new(
            Fixture {
                canvas: MapCanvas::new(scene(7), None),
                image,
                events: Vec::new(),
            },
            fixture_view,
            (900.0, 600.0),
            Env::new(true, 1.0),
        );
        settle(&mut runtime);
        let image_rect = runtime
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("map-fixture-image"))
            .unwrap()
            .rect;
        assert_eq!(image_rect, [0.0, 75.0, 900.0, 450.0]);
        let [x, y] = runtime
            .state
            .canvas
            .geometry()
            .unwrap()
            .map_to_screen(Point::new(0.25, 0.25))
            .draw();
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        settle(&mut runtime);
        runtime.pointer_move(x + 45.0, y + 25.0);
        settle(&mut runtime);
        assert!(runtime.state.events.is_empty(), "no request before release");
        assert!(runtime.state.canvas.ghost().is_some());
        runtime.pointer_move(x + 90.0, y + 45.0);
        settle(&mut runtime);
        runtime.pointer_up(x + 90.0, y + 45.0);
        settle(&mut runtime);
        assert_eq!(runtime.state.events.len(), 1);
        assert!(matches!(
            &runtime.state.events[0],
            CanvasEvent::TokenPreviewRequested(_)
        ));
        assert!(runtime.state.canvas.can_commit());
        assert!(
            runtime
                .elements()
                .into_iter()
                .any(|element| element.key.as_deref() == Some("map-fixture-preview-label"))
        );
        assert_eq!(
            runtime.state.canvas.scene.anchors()[1].point,
            Point::new(0.25, 0.25)
        );
        runtime.state.canvas.take_commit().unwrap();
        runtime.invalidate();
        settle(&mut runtime);
        let [party_x, party_y] = runtime
            .state
            .canvas
            .geometry()
            .unwrap()
            .map_to_screen(Point::new(0.75, 0.6))
            .draw();
        runtime.pointer_move(party_x, party_y);
        runtime.pointer_down(party_x, party_y);
        runtime.pointer_up(party_x, party_y);
        settle(&mut runtime);
        assert_eq!(
            runtime.state.canvas.selected().unwrap().kind,
            AnchorKind::Party
        );
        let count = runtime.state.events.len();
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        runtime.pointer_move(360.0, 20.0);
        settle(&mut runtime);
        assert!(!runtime.state.canvas.ghost().unwrap().valid);
        assert!(
            runtime
                .elements()
                .into_iter()
                .any(|element| element.key.as_deref() == Some("map-fixture-preview-label"))
        );
        runtime.pointer_up(360.0, 20.0);
        settle(&mut runtime);
        assert_eq!(runtime.state.events.len(), count);
        assert_eq!(
            runtime.state.canvas.selected().unwrap().kind,
            AnchorKind::Party
        );
        assert!(runtime.state.canvas.ghost().is_none());
        let pointer = Point::new(100.0, 120.0);
        let world = runtime
            .state
            .canvas
            .geometry()
            .unwrap()
            .screen_to_map(pointer);
        runtime.magnify_event(MagnifyEvent::new(0.5).at(pointer.x as f32, pointer.y as f32));
        settle(&mut runtime);
        same_point(
            runtime
                .state
                .canvas
                .geometry()
                .unwrap()
                .screen_to_map(pointer),
            world,
        );
        assert!(matches!(
            runtime.state.events.last().unwrap(),
            CanvasEvent::CameraChanged(_)
        ));
        let [x, y] = runtime
            .state
            .canvas
            .geometry()
            .unwrap()
            .map_to_screen(Point::new(0.25, 0.25))
            .draw();
        let count = runtime.state.events.len();
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        runtime.pointer_move(x + 30.0, y + 30.0);
        settle(&mut runtime);
        runtime.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        settle(&mut runtime);
        runtime.pointer_up(x + 30.0, y + 30.0);
        settle(&mut runtime);
        assert_eq!(
            runtime.state.events.len(),
            count,
            "Escape does not commit a gesture"
        );
        assert!(runtime.state.canvas.ghost().is_none());
        let position = Point::new(0.25, 0.25);
        let old_screen = runtime
            .state
            .canvas
            .geometry()
            .unwrap()
            .map_to_screen(position);
        runtime.button_down(400.0, 420.0, PointerButton::Middle);
        runtime.pointer_move(430.0, 440.0);
        settle(&mut runtime);
        assert_eq!(
            runtime.state.events.len(),
            count,
            "pan checkpoints only at release"
        );
        runtime.button_up(460.0, 450.0, PointerButton::Middle);
        settle(&mut runtime);
        assert_eq!(runtime.state.events.len(), count + 1);
        assert!(matches!(
            runtime.state.events.last(),
            Some(CanvasEvent::CameraChanged(_))
        ));
        same_point(
            runtime
                .state
                .canvas
                .geometry()
                .unwrap()
                .map_to_screen(position),
            old_screen.add(Point::new(60.0, 30.0)),
        );
        let old_screen = runtime
            .state
            .canvas
            .geometry()
            .unwrap()
            .map_to_screen(position);
        runtime.wheel_event(WheelEvent::new(-30.0, 20.0).at(100.0, 100.0).precise(true));
        settle(&mut runtime);
        same_point(
            runtime
                .state
                .canvas
                .geometry()
                .unwrap()
                .map_to_screen(position),
            old_screen.add(Point::new(-30.0, 20.0)),
        );
    }
}
