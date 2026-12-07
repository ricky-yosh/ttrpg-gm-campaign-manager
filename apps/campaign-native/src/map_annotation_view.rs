//! Private decorative artwork annotation subset of template.*.
//! Only image-pixel circles and circular sectors with explicitly chosen
//! normalized artwork points are editable/rendered here. No calibrated
//! units, token-derived origins, gameplay/actor queries or public projection.
//! Existing other overlays remain opaque and unchanged. Color is a local
//! presentation preference, not a persisted core property.

use crate::map_canvas::{Camera, Geometry, Point, Viewport};
use rune::{
    El, InputBudget, Shape as DrawShape, TextEdit, TextStyle, col, color::hex, row, text,
    text_input,
};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashSet, path::PathBuf, sync::Arc};

const MAX_ANNOTATIONS: usize = 128;
const MAX_KNOWN: usize = 128 * 1024;
const MAX_ID: usize = 4096;
fn valid_id(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= MAX_ID
}
fn finite(p: Point) -> bool {
    p.x.is_finite() && p.y.is_finite()
}
fn near(a: f64, b: f64) -> bool {
    a.is_finite()
        && b.is_finite()
        && (a - b).abs() <= 8.0 * f64::EPSILON * a.abs().max(b.abs()).max(1.0)
}
fn near_point(a: Point, b: Point) -> bool {
    near(a.x, b.x) && near(a.y, b.y)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum PixelUnit {
    #[serde(rename = "imagePixels")]
    Pixels,
}
/// Exact existing wire shape restricted to artwork-pixel decorative sizes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub(crate) enum PixelShape {
    #[serde(rename = "circle")]
    Circle {
        #[serde(rename = "radius")]
        size_pixels: f64,
        units: PixelUnit,
    },
    #[serde(rename = "cone")]
    Sector {
        #[serde(rename = "range")]
        size_pixels: f64,
        units: PixelUnit,
        #[serde(rename = "directionDegrees")]
        rotation_degrees: f64,
        #[serde(rename = "apertureDegrees")]
        opening_degrees: f64,
    },
}
impl PixelShape {
    pub(crate) fn circle(size: f64) -> Self {
        Self::Circle {
            size_pixels: size,
            units: PixelUnit::Pixels,
        }
    }
    pub(crate) fn sector(size: f64, rotation: f64, opening: f64) -> Self {
        Self::Sector {
            size_pixels: size,
            units: PixelUnit::Pixels,
            rotation_degrees: rotation,
            opening_degrees: opening,
        }
    }
    fn size(&self) -> f64 {
        match self {
            Self::Circle { size_pixels, .. } | Self::Sector { size_pixels, .. } => *size_pixels,
        }
    }
    fn valid(&self, dimensions: [u32; 2]) -> bool {
        // Deliberately limited to ordinary artwork decoration sizes.
        let diagonal = f64::from(dimensions[0]).hypot(f64::from(dimensions[1]));
        self.size().is_finite()
            && (0.25..=diagonal).contains(&self.size())
            && match self {
                Self::Circle { .. } => true,
                Self::Sector {
                    rotation_degrees,
                    opening_degrees,
                    ..
                } => {
                    (0.0..360.0).contains(rotation_degrees)
                        && (1.0..=359.0).contains(opening_degrees)
                }
            }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Template {
    id: String,
    origin: Point,
    shape: PixelShape,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bounds {
    min: Point,
    max: Point,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
enum Outline {
    #[serde(rename = "circle")]
    Circle {},
    #[serde(rename = "cone")]
    Sector {
        #[serde(rename = "startDegrees")]
        start_degrees: f64,
        #[serde(rename = "sweepDegrees")]
        sweep_degrees: f64,
        #[serde(rename = "arcStartNormalized")]
        arc_start: Point,
        #[serde(rename = "arcEndNormalized")]
        arc_end: Point,
    },
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ArtworkGeometry {
    origin_normalized: Point,
    origin_image_pixels: Point,
    radial_image_pixels: f64,
    normalized_radii: Point,
    outline: Outline,
    bounds_normalized: Bounds,
    extends_outside_map: bool,
}
impl ArtworkGeometry {
    fn valid(&self, shape: &PixelShape, point: Point, dimensions: [u32; 2]) -> bool {
        if !shape.valid(dimensions)
            || !point.in_map()
            || self.origin_normalized != point
            || self.radial_image_pixels != shape.size()
        {
            return false;
        }
        let [w, h] = dimensions.map(f64::from);
        let radii = Point::new(shape.size() / w, shape.size() / h);
        if !near_point(
            self.origin_image_pixels,
            Point::new(point.x * w, point.y * h),
        ) || !near_point(self.normalized_radii, radii)
        {
            return false;
        }
        let min = self.bounds_normalized.min;
        let max = self.bounds_normalized.max;
        let lo = Point::new(point.x - radii.x, point.y - radii.y);
        let hi = Point::new(point.x + radii.x, point.y + radii.y);
        let contained =
            |p: Point| finite(p) && p.x >= min.x && p.x <= max.x && p.y >= min.y && p.y <= max.y;
        if !finite(min)
            || !finite(max)
            || !contained(point)
            || min.x < lo.x - 1e-10
            || min.y < lo.y - 1e-10
            || max.x > hi.x + 1e-10
            || max.y > hi.y + 1e-10
            || self.extends_outside_map != (min.x < 0. || min.y < 0. || max.x > 1. || max.y > 1.)
        {
            return false;
        }
        match (shape, &self.outline) {
            (PixelShape::Circle { .. }, Outline::Circle {}) => {
                near_point(min, lo) && near_point(max, hi)
            }
            (
                PixelShape::Sector {
                    rotation_degrees,
                    opening_degrees,
                    ..
                },
                Outline::Sector {
                    start_degrees,
                    sweep_degrees,
                    arc_start,
                    arc_end,
                },
            ) => {
                let raw = (rotation_degrees - opening_degrees / 2.).rem_euclid(360.);
                let start = if raw >= 360. { 0. } else { raw };
                (0.0..360.0).contains(start_degrees)
                    && near(*start_degrees, start)
                    && *sweep_degrees == *opening_degrees
                    && contained(*arc_start)
                    && contained(*arc_end)
                    && near_point(*arc_start, arc_point(point, radii, *start_degrees))
                    && near_point(
                        *arc_end,
                        arc_point(point, radii, *start_degrees + *sweep_degrees),
                    )
            }
            _ => false,
        }
    }
}
fn arc_point(center: Point, radii: Point, degrees: f64) -> Point {
    let radians = degrees.to_radians();
    Point::new(
        center.x + radii.x * radians.cos(),
        center.y + radii.y * radians.sin(),
    )
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ResolvedOrigin {
    requested: Point,
    effective: Point,
    snapped: bool,
}
impl ResolvedOrigin {
    fn exact(&self, p: Point) -> bool {
        self.requested == p && self.effective == p && !self.snapped
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PreviewReply {
    pub revision: u64,
    pub map_id: String,
    origin: ResolvedOrigin,
    pub geometry: ArtworkGeometry,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListRow {
    template: Value,
    geometry: Value,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ListReply {
    pub revision: u64,
    pub map_id: String,
    templates: Vec<ListRow>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct GetReply {
    pub revision: u64,
    pub map_id: String,
    pub template: Value,
    geometry: Value,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct EditReply {
    pub revision: u64,
    pub map_id: String,
    pub template: Value,
    #[serde(deserialize_with = "Option::<ResolvedOrigin>::deserialize")]
    origin: Option<ResolvedOrigin>,
    pub geometry: ArtworkGeometry,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RemoveReply {
    pub revision: u64,
    pub map_id: String,
    pub removed: bool,
    pub template: Value,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MapReply {
    pub revision: u64,
    pub map: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub mode_generation: u64,
    pub package_path: Option<PathBuf>,
    pub campaign_id: String,
    pub revision: u64,
    pub map_id: String,
    pub layout_id: u32,
    pub pane_id: u32,
    pub tab_id: u32,
    pub map_mount_epoch: u64,
    pub mount_epoch: u64,
}
impl Scope {
    fn valid(&self) -> bool {
        valid_id(&self.campaign_id)
            && valid_id(&self.map_id)
            && self.layout_id > 0
            && self.pane_id > 0
            && self.tab_id > 0
            && self.mode_generation > 0
            && self.map_mount_epoch > 0
            && self.mount_epoch > 0
    }
    fn successor(&self, other: &Self, revision: u64) -> bool {
        self.host_generation == other.host_generation
            && self.mode_generation == other.mode_generation
            && self.map_mount_epoch == other.map_mount_epoch
            && self.package_path == other.package_path
            && self.campaign_id == other.campaign_id
            && self.map_id == other.map_id
            && self.layout_id == other.layout_id
            && self.pane_id == other.pane_id
            && self.tab_id == other.tab_id
            && other.revision == revision
            && other.mount_epoch > self.mount_epoch
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Retained {
    id: String,
    decorative: Option<(Template, ArtworkGeometry)>,
}
impl Retained {
    pub(crate) fn id(&self) -> &str {
        &self.id
    }
    pub(crate) fn geometry(&self) -> Option<&ArtworkGeometry> {
        self.decorative.as_ref().map(|(_, g)| g)
    }
    pub(crate) fn editable(&self) -> bool {
        self.decorative.is_some()
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AcceptedMap {
    scope: Scope,
    raw: Arc<Value>,
    dimensions: [u32; 2],
    rows: Vec<Retained>,
    known_ids: Arc<HashSet<String>>,
}
impl AcceptedMap {
    pub(crate) fn new(
        scope: Scope,
        raw: Value,
        list: ListReply,
        known_ids: HashSet<String>,
        active: bool,
    ) -> Result<Self, String> {
        if !active
            || !scope.valid()
            || raw["id"].as_str() != Some(scope.map_id.as_str())
            || list.revision != scope.revision
            || list.map_id != scope.map_id
            || known_ids.len() > MAX_KNOWN
            || known_ids
                .iter()
                .any(|id| id.is_empty() || id.len() > MAX_ID)
        {
            return Err("Accepted active artwork annotation scope differs.".into());
        }
        let dim = |k: &str| {
            raw[k]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .filter(|n| *n > 0)
                .ok_or("Missing artwork dimensions.")
        };
        let dimensions = [dim("width")?, dim("height")?];
        let stored = raw["templates"]
            .as_array()
            .ok_or("Missing accepted overlay list.")?;
        if stored.len() > MAX_ANNOTATIONS || stored.len() != list.templates.len() {
            return Err("Accepted overlay list size differs.".into());
        }
        let mut rows = Vec::with_capacity(stored.len());
        let mut seen = HashSet::new();
        for (value, row) in stored.iter().zip(list.templates) {
            let id = value["id"]
                .as_str()
                .filter(|s| valid_id(s))
                .ok_or("Invalid retained overlay ID.")?;
            if *value != row.template || !seen.insert(id) || !known_ids.contains(id) {
                return Err("Exact retained overlay registry differs.".into());
            }
            // Calibrated/future overlays remain opaque. No authoring or
            // geometry projection of those records through this helper.
            let decorative = if value["shape"]["units"] == "imagePixels"
                && matches!(value["shape"]["kind"].as_str(), Some("circle" | "cone"))
            {
                let raw_template: Template = serde_json::from_value(value.clone())
                    .map_err(|_| "Malformed artwork overlay.")?;
                if json!(raw_template) != *value || !raw_template.origin.in_map() {
                    return Err("Invalid artwork overlay record.".into());
                }
                if raw_template.shape.valid(dimensions) {
                    let geometry: ArtworkGeometry = serde_json::from_value(row.geometry)
                        .map_err(|_| "Malformed artwork overlay geometry.")?;
                    if !geometry.valid(&raw_template.shape, raw_template.origin, dimensions) {
                        return Err("Artwork overlay geometry differs.".into());
                    }
                    Some((raw_template, geometry))
                } else {
                    None
                }
            } else {
                None
            };
            rows.push(Retained {
                id: id.into(),
                decorative,
            });
        }
        Ok(Self {
            scope,
            raw: Arc::new(raw),
            dimensions,
            rows,
            known_ids: Arc::new(known_ids),
        })
    }
    pub(crate) fn scope(&self) -> &Scope {
        &self.scope
    }
    pub(crate) fn raw(&self) -> &Value {
        &self.raw
    }
    pub(crate) fn retained(&self) -> &[Retained] {
        &self.rows
    }
    fn row(&self, id: &str) -> Option<&Retained> {
        self.rows.iter().find(|r| r.id == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ColorChoice {
    Mint,
    Lavender,
    Ochre,
}
impl ColorChoice {
    fn color(self) -> rune::Color {
        hex(match self {
            Self::Mint => "#86c8b7",
            Self::Lavender => "#c3afe0",
            Self::Ochre => "#d5c78e",
        })
        .expect("static color")
    }
}
/// Generic clipped decorative line drawing; no hit test, area query or
/// association with any other map object. Adapter supplies current GM
/// artwork geometry, not a player frame. Fixed sample count only for display.
pub(crate) fn draw_annotation(
    value: &ArtworkGeometry,
    view: Geometry,
    color: ColorChoice,
) -> DrawShape {
    let center = value.origin_normalized;
    let radii = value.normalized_radii;
    let point = |degrees: f64| {
        let radians = degrees.to_radians();
        Point::new(
            center.x + radii.x * radians.cos(),
            center.y + radii.y * radians.sin(),
        )
    };
    let mut points = Vec::with_capacity(68);
    match &value.outline {
        Outline::Circle {} => {
            for i in 0..=64 {
                points.push(point(360. * f64::from(i) / 64.));
            }
        }
        Outline::Sector {
            start_degrees,
            sweep_degrees,
            arc_start,
            arc_end,
        } => {
            points.push(center);
            points.push(*arc_start);
            for i in 1..64 {
                points.push(point(start_degrees + sweep_degrees * f64::from(i) / 64.));
            }
            points.push(*arc_end);
            points.push(center);
        }
    }
    let mut drawing = DrawShape::new();
    for pair in points.windows(2) {
        if let Some((a, b)) = clip_line(pair[0], pair[1]) {
            let a = view.map_to_screen(a);
            let b = view.map_to_screen(b);
            if finite(a) && finite(b) && [a.x, a.y, b.x, b.y].iter().all(|v| v.abs() <= 1e8) {
                drawing = drawing.stroke(
                    vec![[a.x as f32, a.y as f32], [b.x as f32, b.y as f32]],
                    2.,
                    color.color(),
                );
            }
        }
    }
    drawing
}
/// Clip line art to the unit artwork rectangle, purely for rendering.
fn clip_line(a: Point, b: Point) -> Option<(Point, Point)> {
    if !finite(a) || !finite(b) {
        return None;
    }
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let (mut start, mut end) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a.x), (dx, 1. - a.x), (-dy, a.y), (dy, 1. - a.y)] {
        if p == 0. {
            if q < 0. {
                return None;
            }
        } else {
            let ratio = q / p;
            if p < 0. {
                start = start.max(ratio);
            } else {
                end = end.min(ratio);
            }
            if start > end {
                return None;
            }
        }
    }
    Some((
        Point::new(a.x + dx * start, a.y + dy * start),
        Point::new(a.x + dx * end, a.y + dy * end),
    ))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Guard {
    pub scope: Scope,
    instance: u64,
    nonce: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CanvasGuard {
    guard: Guard,
    viewport: Viewport,
    camera: Camera,
}
impl CanvasGuard {
    pub(crate) fn guard(&self) -> &Guard {
        &self.guard
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Create,
    Edit(String),
    Remove(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Circle,
    Sector,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Size,
    Rotation,
    Opening,
}
#[derive(Clone, Debug, PartialEq)]
struct Proposal {
    point: Point,
    shape: PixelShape,
}
fn origin_wire(point: Point) -> Value {
    json!({"kind":"point","point":point,"snap":false})
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PreviewTicket {
    guard: Guard,
    accepted: AcceptedMap,
    proposal: Proposal,
}
impl PreviewTicket {
    pub(crate) fn guard(&self) -> &Guard {
        &self.guard
    }
    pub(crate) fn method(&self) -> &'static str {
        "template.preview"
    }
    pub(crate) fn params(&self) -> Value {
        json!({"mapId":self.guard.scope.map_id,"origin":origin_wire(self.proposal.point),"shape":self.proposal.shape})
    }
    pub(crate) fn validate_source(&self, current: &AcceptedMap) -> bool {
        current == &self.accepted && current.scope == self.guard.scope
    }
    fn matches(&self, reply: &PreviewReply) -> bool {
        reply.revision == self.guard.scope.revision
            && reply.map_id == self.guard.scope.map_id
            && reply.origin.exact(self.proposal.point)
            && reply.geometry.valid(
                &self.proposal.shape,
                self.proposal.point,
                self.accepted.dimensions,
            )
    }
}
#[derive(Clone, Debug, PartialEq)]
enum Expected {
    Create {
        proposal: Proposal,
        geometry: ArtworkGeometry,
    },
    Edit {
        before: Template,
        after: Template,
        geometry: ArtworkGeometry,
        origin_changed: bool,
    },
    Remove {
        before: Template,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Submission {
    guard: Guard,
    accepted: AcceptedMap,
    expected: Expected,
    revision: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ack {
    Edited(EditReply),
    Removed(RemoveReply),
}
impl Submission {
    pub(crate) fn guard(&self) -> &Guard {
        &self.guard
    }
    pub(crate) fn method(&self) -> &'static str {
        match self.expected {
            Expected::Create { .. } => "template.create",
            Expected::Edit { .. } => "template.update",
            Expected::Remove { .. } => "template.remove",
        }
    }
    pub(crate) fn params(&self) -> Value {
        let mut p =
            json!({"mapId":self.guard.scope.map_id,"expectedRevision":self.guard.scope.revision});
        match &self.expected {
            Expected::Create { proposal, .. } => {
                p["origin"] = origin_wire(proposal.point);
                p["shape"] = json!(proposal.shape);
            }
            Expected::Edit {
                before,
                after,
                origin_changed,
                ..
            } => {
                p["templateId"] = json!(before.id);
                p["shape"] = json!(after.shape);
                if *origin_changed {
                    p["origin"] = origin_wire(after.origin);
                }
            }
            Expected::Remove { before } => {
                p["templateId"] = json!(before.id);
            }
        }
        p
    }
    pub(crate) fn expected_revision(&self) -> u64 {
        self.revision
    }
    pub(crate) fn validate_source(&self, current: &AcceptedMap) -> bool {
        current == &self.accepted && current.scope == self.guard.scope
    }
    fn predict(&self, ack: &Ack) -> Result<(Value, String), String> {
        let mut map = self.accepted.raw.as_ref().clone();
        let templates = map["templates"]
            .as_array_mut()
            .ok_or("Accepted overlay list unavailable.")?;
        let id = match (&self.expected, ack) {
            (Expected::Create { proposal, geometry }, Ack::Edited(reply)) => {
                let id = reply.template["id"]
                    .as_str()
                    .filter(|s| valid_id(s) && s.trim() == *s)
                    .ok_or("Allocated decoration identity unavailable.")?;
                let expected = json!(Template {
                    id: id.into(),
                    origin: proposal.point,
                    shape: proposal.shape.clone()
                });
                if self.accepted.known_ids.contains(id)
                    || reply.revision != self.revision
                    || reply.map_id != self.guard.scope.map_id
                    || reply.template != expected
                    || reply
                        .origin
                        .as_ref()
                        .is_none_or(|o| !o.exact(proposal.point))
                    || &reply.geometry != geometry
                {
                    return Err("New artwork annotation acknowledgement differs.".into());
                }
                templates.push(expected);
                id.to_owned()
            }
            (
                Expected::Edit {
                    before,
                    after,
                    geometry,
                    origin_changed,
                },
                Ack::Edited(reply),
            ) => {
                if reply.revision != self.revision
                    || reply.map_id != self.guard.scope.map_id
                    || reply.template != json!(after)
                    || &reply.geometry != geometry
                    || if *origin_changed {
                        reply.origin.as_ref().is_none_or(|o| !o.exact(after.origin))
                    } else {
                        reply.origin.is_some()
                    }
                {
                    return Err("Edited artwork annotation acknowledgement differs.".into());
                }
                let entry = templates
                    .iter_mut()
                    .find(|v| v["id"] == before.id)
                    .ok_or("Accepted decoration missing.")?;
                if *entry != json!(before) {
                    return Err("Accepted decoration changed.".into());
                }
                *entry = json!(after);
                before.id.clone()
            }
            (Expected::Remove { before }, Ack::Removed(reply)) => {
                if reply.revision != self.revision
                    || reply.map_id != self.guard.scope.map_id
                    || !reply.removed
                    || reply.template != json!(before)
                {
                    return Err("Removed artwork annotation acknowledgement differs.".into());
                }
                let index = templates
                    .iter()
                    .position(|v| v == &json!(before))
                    .ok_or("Accepted decoration missing.")?;
                templates.remove(index);
                before.id.clone()
            }
            _ => return Err("Unexpected artwork annotation reply.".into()),
        };
        Ok((map, id))
    }
    pub(crate) fn predicted_map(&self, ack: &Ack) -> Result<(Value, String), String> {
        self.predict(ack)
    }
    pub(crate) fn matches_ack(&self, ack: &Ack) -> bool {
        self.predict(ack).is_ok()
    }
    /// Same-revision independent map.get/template.list and (where retained)
    /// exact template.get. Core geometry remains authoritative; no local
    /// projection can be substituted for the readback.
    pub(crate) fn matches_readback(
        &self,
        ack: &Ack,
        next: &AcceptedMap,
        map: &MapReply,
        get: Option<&GetReply>,
    ) -> bool {
        let Ok((expected, id)) = self.predict(ack) else {
            return false;
        };
        if !self.guard.scope.successor(next.scope(), self.revision)
            || map.revision != self.revision
            || map.map != expected
            || next.raw() != &expected
        {
            return false;
        }
        let mut known = self.accepted.known_ids.as_ref().clone();
        match &self.expected {
            Expected::Create { .. } => {
                known.insert(id.clone());
                if next.known_ids.as_ref() != &known {
                    return false;
                }
            }
            Expected::Edit { .. } => {
                if next.known_ids.as_ref() != &known {
                    return false;
                }
            }
            Expected::Remove { .. } => {
                known.remove(&id);
                let mut actual = next.known_ids.as_ref().clone();
                actual.remove(&id);
                if actual != known {
                    return false;
                }
            }
        }
        if self
            .accepted
            .rows
            .iter()
            .filter(|r| r.id != id)
            .any(|prior| next.row(&prior.id) != Some(prior))
        {
            return false;
        }
        match ack {
            Ack::Edited(reply) => {
                next.row(&id).is_some_and(|r| {
                    r.decorative
                        .as_ref()
                        .is_some_and(|(t, g)| json!(t) == reply.template && g == &reply.geometry)
                }) && get.is_some_and(|g| {
                    g.revision == self.revision
                        && g.map_id == self.guard.scope.map_id
                        && g.template == reply.template
                        && serde_json::from_value::<ArtworkGeometry>(g.geometry.clone())
                            .is_ok_and(|v| v == reply.geometry)
                })
            }
            Ack::Removed(_) => next.row(&id).is_none() && get.is_none(),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Event {
    Kind(Kind),
    Color(ColorChoice),
    ArmPoint,
    Preview,
    Confirm,
    Back,
    Cancel,
    DiscardDetached,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Effect {
    None,
    Armed(CanvasGuard),
    Preview(Box<PreviewTicket>),
    Submit(Box<Submission>),
    Cancelled,
}
#[derive(Clone, Debug, PartialEq)]
enum Phase {
    Form,
    Armed(CanvasGuard),
    Previewing(Box<PreviewTicket>),
    Reviewed(Box<(PreviewTicket, PreviewReply)>),
    Submitted(Box<Submission>),
    Closed,
}
fn numeric(value: &str) -> TextEdit {
    TextEdit::new(value).with_input_budget(InputBudget::chars(48))
}
pub(crate) struct Draft {
    accepted: AcceptedMap,
    mode: Mode,
    phase: Phase,
    instance: u64,
    nonce: u64,
    kind: Kind,
    color: ColorChoice,
    point: Option<Point>,
    size: TextEdit,
    rotation: TextEdit,
    opening: TextEdit,
    stale: [TextEdit; 3],
}
impl Draft {
    pub(crate) fn new(accepted: AcceptedMap, mode: Mode, instance: u64) -> Result<Self, String> {
        if instance == 0 {
            return Err("Missing artwork draft instance.".into());
        }
        let (point, kind, size, rotation, opening) = match &mode {
            Mode::Create => {
                if accepted.rows.len() >= MAX_ANNOTATIONS {
                    return Err("Artwork decoration limit reached.".into());
                }
                (None, Kind::Circle, "8".into(), "0".into(), "90".into())
            }
            Mode::Edit(id) | Mode::Remove(id) => {
                let (t, _) = accepted
                    .row(id)
                    .and_then(|r| r.decorative.as_ref())
                    .ok_or("Choose a supported artwork-pixel decoration.")?;
                match t.shape {
                    PixelShape::Circle { size_pixels, .. } => (
                        Some(t.origin),
                        Kind::Circle,
                        size_pixels.to_string(),
                        "0".into(),
                        "90".into(),
                    ),
                    PixelShape::Sector {
                        size_pixels,
                        rotation_degrees,
                        opening_degrees,
                        ..
                    } => (
                        Some(t.origin),
                        Kind::Sector,
                        size_pixels.to_string(),
                        rotation_degrees.to_string(),
                        opening_degrees.to_string(),
                    ),
                }
            }
        };
        Ok(Self {
            accepted,
            mode,
            phase: Phase::Form,
            instance,
            nonce: 0,
            kind,
            color: ColorChoice::Lavender,
            point,
            size: numeric(&size),
            rotation: numeric(&rotation),
            opening: numeric(&opening),
            stale: [numeric(""), numeric(""), numeric("")],
        })
    }
    pub(crate) fn guard(&self) -> Guard {
        Guard {
            scope: self.accepted.scope.clone(),
            instance: self.instance,
            nonce: self.nonce,
        }
    }
    pub(crate) fn is_dirty(&self) -> bool {
        !matches!(self.phase, Phase::Closed) || self.detached_dirty()
    }
    pub(crate) fn detached_dirty(&self) -> bool {
        self.stale
            .iter()
            .any(|e| !e.text.is_empty() || e.is_composing())
    }
    pub(crate) fn accepted(&self) -> &AcceptedMap {
        &self.accepted
    }
    pub(crate) fn retained_mode_point(&self) -> (&Mode, Kind, Option<Point>) {
        (&self.mode, self.kind, self.point)
    }
    pub(crate) fn retained(&self) -> [(&str, &str, Option<&str>); 6] {
        [
            ("Artwork pixel size", &self.size),
            ("Rotation", &self.rotation),
            ("Opening", &self.opening),
            ("Detached size", &self.stale[0]),
            ("Detached rotation", &self.stale[1]),
            ("Detached opening", &self.stale[2]),
        ]
        .map(|(name, e)| (name, e.text.as_str(), e.preedit().map(|(s, _)| s)))
    }
    pub(crate) fn in_flight(&self) -> bool {
        matches!(self.phase, Phase::Previewing(_) | Phase::Submitted(_))
    }
    pub(crate) fn canvas_guard(&self) -> Option<&CanvasGuard> {
        if let Phase::Armed(g) = &self.phase {
            Some(g)
        } else {
            None
        }
    }
    pub(crate) fn preview_geometry(&self) -> Option<&ArtworkGeometry> {
        match &self.phase {
            Phase::Reviewed(pair) => Some(&pair.1.geometry),
            Phase::Submitted(s) => match &s.expected {
                Expected::Create { geometry, .. } | Expected::Edit { geometry, .. } => {
                    Some(geometry)
                }
                _ => None,
            },
            _ => None,
        }
    }
    pub(crate) fn color(&self) -> ColorChoice {
        self.color
    }
    fn validate(&self, current: &AcceptedMap, g: &Guard) -> Result<(), String> {
        if current != &self.accepted || g != &self.guard() {
            Err("Artwork annotation scope or draft changed.".into())
        } else {
            Ok(())
        }
    }
    fn rotate(&mut self) -> Result<(), String> {
        self.nonce = self
            .nonce
            .checked_add(1)
            .ok_or("Annotation draft generation exhausted.")?;
        Ok(())
    }
    fn composing(&self) -> bool {
        [&self.size, &self.rotation, &self.opening]
            .iter()
            .any(|e| e.is_composing())
            || self.stale.iter().any(TextEdit::is_composing)
    }
    pub(crate) fn input(
        &mut self,
        current: &AcceptedMap,
        g: &Guard,
        field: Field,
        allowed: bool,
    ) -> &mut TextEdit {
        let valid = allowed
            && self.validate(current, g).is_ok()
            && matches!(self.phase, Phase::Form)
            && !matches!(self.mode, Mode::Remove(_));
        match (valid, field) {
            (true, Field::Size) => &mut self.size,
            (true, Field::Rotation) => &mut self.rotation,
            (true, Field::Opening) => &mut self.opening,
            (false, Field::Size) => &mut self.stale[0],
            (false, Field::Rotation) => &mut self.stale[1],
            (false, Field::Opening) => &mut self.stale[2],
        }
    }
    fn clean_input(&self) -> Result<(), String> {
        if self.detached_dirty() || self.composing() {
            Err("Finish composition or resolve detached annotation input first.".into())
        } else {
            Ok(())
        }
    }
    fn proposal(&self) -> Result<Proposal, String> {
        self.clean_input()?;
        let parse = |e: &TextEdit| {
            e.text
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .ok_or("Enter a finite artwork size or angle.")
        };
        let size = parse(&self.size)?;
        let shape = match self.kind {
            Kind::Circle => PixelShape::circle(size),
            Kind::Sector => PixelShape::sector(size, parse(&self.rotation)?, parse(&self.opening)?),
        };
        let point = self
            .point
            .filter(|p| p.in_map())
            .ok_or("Choose an explicit point inside the artwork.")?;
        if !shape.valid(self.accepted.dimensions) {
            return Err("Choose bounded artwork-pixel size and decorative angles.".into());
        }
        Ok(Proposal { point, shape })
    }
    pub(crate) fn event(
        &mut self,
        current: &AcceptedMap,
        g: &Guard,
        event: Event,
        viewport: Viewport,
        camera: Camera,
        allowed: bool,
    ) -> Result<Effect, String> {
        self.validate(current, g)?;
        if !allowed || matches!(self.phase, Phase::Submitted(_)) {
            return Err("Artwork annotation draft is blocked.".into());
        }
        if event == Event::DiscardDetached {
            self.rotate()?;
            self.stale = [numeric(""), numeric(""), numeric("")];
            return Ok(Effect::None);
        }
        if matches!(self.phase, Phase::Closed) {
            return Err("Artwork annotation draft closed.".into());
        }
        if event == Event::Cancel {
            self.rotate()?;
            self.phase = Phase::Closed;
            self.stale = [numeric(""), numeric(""), numeric("")];
            self.size = numeric("");
            self.rotation = numeric("");
            self.opening = numeric("");
            return Ok(Effect::Cancelled);
        }
        if event == Event::Back
            && matches!(
                self.phase,
                Phase::Armed(_) | Phase::Reviewed(_) | Phase::Previewing(_)
            )
        {
            self.rotate()?;
            self.phase = Phase::Form;
            return Ok(Effect::None);
        }
        self.clean_input()?;
        if let Event::Color(color) = event {
            if !matches!(self.phase, Phase::Previewing(_)) {
                self.color = color;
                return Ok(Effect::None);
            } else {
                return Err("Wait for the read-only preview.".into());
            }
        }
        if event == Event::Confirm {
            let expected = match (&self.mode, &self.phase) {
                (Mode::Remove(id), Phase::Form) => {
                    let (before, _) = self
                        .accepted
                        .row(id)
                        .and_then(|r| r.decorative.as_ref())
                        .ok_or("Selected decoration unavailable.")?;
                    Expected::Remove {
                        before: before.clone(),
                    }
                }
                (Mode::Create, Phase::Reviewed(pair)) => {
                    if self.proposal()? != pair.0.proposal {
                        return Err("Annotation changed after preview.".into());
                    }
                    Expected::Create {
                        proposal: pair.0.proposal.clone(),
                        geometry: pair.1.geometry.clone(),
                    }
                }
                (Mode::Edit(id), Phase::Reviewed(pair)) => {
                    if self.proposal()? != pair.0.proposal {
                        return Err("Annotation changed after preview.".into());
                    }
                    let (before, _) = self
                        .accepted
                        .row(id)
                        .and_then(|r| r.decorative.as_ref())
                        .ok_or("Selected decoration unavailable.")?;
                    let after = Template {
                        id: id.clone(),
                        origin: pair.0.proposal.point,
                        shape: pair.0.proposal.shape.clone(),
                    };
                    Expected::Edit {
                        before: before.clone(),
                        origin_changed: before.origin != after.origin,
                        after,
                        geometry: pair.1.geometry.clone(),
                    }
                }
                _ => return Err("Review a verified artwork preview before confirming.".into()),
            };
            let changed = !matches!(&expected,Expected::Edit{before,after,..} if before==after);
            let revision = self
                .accepted
                .scope
                .revision
                .checked_add(u64::from(changed))
                .ok_or("Revision exhausted.")?;
            self.rotate()?;
            let sub = Submission {
                guard: self.guard(),
                accepted: self.accepted.clone(),
                expected,
                revision,
            };
            self.phase = Phase::Submitted(Box::new(sub.clone()));
            return Ok(Effect::Submit(Box::new(sub)));
        }
        if !matches!(self.phase, Phase::Form) || matches!(self.mode, Mode::Remove(_)) {
            return Err("Return to the annotation form.".into());
        }
        match event {
            Event::Kind(kind) => {
                self.rotate()?;
                self.kind = kind;
                Ok(Effect::None)
            }
            Event::ArmPoint => {
                if camera.normalized() != Some(camera)
                    || Geometry::new(self.accepted.dimensions, viewport, camera).is_none()
                {
                    return Err("Current artwork viewport unavailable.".into());
                }
                self.rotate()?;
                let canvas = CanvasGuard {
                    guard: self.guard(),
                    viewport,
                    camera,
                };
                self.phase = Phase::Armed(canvas.clone());
                Ok(Effect::Armed(canvas))
            }
            Event::Preview => {
                let proposal = self.proposal()?;
                self.rotate()?;
                let ticket = PreviewTicket {
                    guard: self.guard(),
                    accepted: self.accepted.clone(),
                    proposal,
                };
                self.phase = Phase::Previewing(Box::new(ticket.clone()));
                Ok(Effect::Preview(Box::new(ticket)))
            }
            _ => Err("Unavailable artwork annotation action.".into()),
        }
    }
    pub(crate) fn stage_point(
        &mut self,
        current: &AcceptedMap,
        captured: &CanvasGuard,
        viewport: Viewport,
        camera: Camera,
        point: Point,
        allowed: bool,
    ) -> Result<(), String> {
        self.validate(current, captured.guard())?;
        self.clean_input()?;
        if !allowed
            || self.canvas_guard() != Some(captured)
            || viewport != captured.viewport
            || camera != captured.camera
            || !point.in_map()
        {
            return Err("Stale or invalid artwork point.".into());
        }
        self.rotate()?;
        self.point = Some(point);
        self.phase = Phase::Form;
        Ok(())
    }
    pub(crate) fn accept_preview(
        &mut self,
        current: &AcceptedMap,
        ticket: &PreviewTicket,
        reply: PreviewReply,
    ) -> Result<(), String> {
        if !ticket.validate_source(current)
            || !matches!(&self.phase,Phase::Previewing(p) if p.as_ref()==ticket)
            || self.guard() != ticket.guard
            || self.clean_input().is_err()
            || !ticket.matches(&reply)
        {
            return Err("Stale or inconsistent artwork preview; no mutation.".into());
        }
        self.rotate()?;
        self.phase = Phase::Reviewed(Box::new((ticket.clone(), reply)));
        Ok(())
    }
    pub(crate) fn preview_rejected(&mut self, ticket: &PreviewTicket) -> Result<(), String> {
        if !matches!(&self.phase,Phase::Previewing(p) if p.as_ref()==ticket) {
            return Err("Stale artwork preview completion.".into());
        }
        self.rotate()?;
        self.phase = Phase::Form;
        Ok(())
    }
    /// ONLY known rejected or before-send mutation; uncertainty retains
    /// submitted candidate, and adapter reconciles without automatic retry.
    pub(crate) fn rejected(&mut self, sub: &Submission) -> Result<(), String> {
        if !matches!(&self.phase,Phase::Submitted(p) if p.as_ref()==sub) {
            return Err("Stale annotation rejection.".into());
        }
        self.rotate()?;
        self.phase = Phase::Form;
        Ok(())
    }
    pub(crate) fn accept(
        &mut self,
        sub: &Submission,
        ack: &Ack,
        next: AcceptedMap,
        map: &MapReply,
        get: Option<&GetReply>,
    ) -> Result<(), String> {
        if !matches!(&self.phase,Phase::Submitted(p) if p.as_ref()==sub)
            || self.clean_input().is_err()
            || !sub.matches_readback(ack, &next, map, get)
        {
            return Err(
                "Artwork annotation result differs; retain and reconcile without retry.".into(),
            );
        }
        self.rotate()?;
        self.phase = Phase::Closed;
        self.accepted = next;
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Admission {
    pub actions_blocked: bool,
    pub input_blocked: bool,
}
pub(crate) struct ViewActions<S> {
    pub event: fn(&mut S, Guard, Event),
    pub input: for<'a> fn(&'a mut S, &Guard, Field) -> &'a mut TextEdit,
}
fn tint(s: &str) -> rune::Color {
    hex(s).expect("static color")
}
fn subtle(s: impl Into<String>) -> El {
    text(s)
        .font(TextStyle::new(13., 400.))
        .color(tint("#a9bbc0"))
        .wrap()
}
/// GM-only directory; the dynamic adapter verifies this exact scope again
/// before opening a local form. Unsupported overlays remain unchanged.
pub(crate) fn directory_view<S: 'static>(
    a: &AcceptedMap,
    kit: &Kit,
    prefix: &str,
    blocked: bool,
    emit: fn(&mut S, Scope, Mode),
) -> El {
    let button = |key: &str, title: &str, mode: Mode| {
        let scope = a.scope.clone();
        Button::new(title)
            .variant(ButtonVariant::Ghost)
            .disabled(blocked)
            .on_press(move |s: &mut S| emit(s, scope.clone(), mode.clone()))
            .build(kit)
            .key(format!("{prefix}-{key}"))
    };
    let mut panel=col().w_full().min_w(0.).gap(6.)
        .child(text("Private artwork annotations").font(TextStyle::new(16.,600.)))
        .child(subtle("Decorative outlines on fictional map artwork only, in image pixels. Never shown to players. Other retained overlays are preserved unchanged."))
        .child(button("add","Add decorative annotation",Mode::Create));
    for (i, r) in a.retained().iter().enumerate() {
        if let Some((t, _)) = &r.decorative {
            panel = panel.child(
                row()
                    .gap(5.)
                    .child(
                        subtle(format!(
                            "{} · {}",
                            if matches!(t.shape, PixelShape::Circle { .. }) {
                                "Circle"
                            } else {
                                "Sector"
                            },
                            r.id()
                        ))
                        .grow(1.),
                    )
                    .child(button(
                        &format!("edit-{i}"),
                        "Edit outline",
                        Mode::Edit(r.id.clone()),
                    ))
                    .child(button(
                        &format!("remove-{i}"),
                        "Review remove…",
                        Mode::Remove(r.id.clone()),
                    )),
            );
        } else {
            panel = panel.child(subtle(format!(
                "Other retained overlay · {} · unchanged",
                r.id()
            )));
        }
    }
    panel
}
pub(crate) fn draft_view<S: 'static>(
    draft: &Draft,
    kit: &Kit,
    prefix: &str,
    admission: Admission,
    actions: ViewActions<S>,
) -> El {
    let guard = draft.guard();
    let blocked = admission.actions_blocked || matches!(draft.phase, Phase::Submitted(_));
    let clean = draft.clean_input().is_ok();
    let button = |key: &str, title: &str, event: Event, enabled: bool, primary: bool| {
        let g = guard.clone();
        let emit = actions.event;
        Button::new(title)
            .variant(if primary {
                ButtonVariant::Contrast
            } else {
                ButtonVariant::Ghost
            })
            .disabled(blocked || !enabled)
            .on_press(move |s: &mut S| emit(s, g.clone(), event.clone()))
            .build(kit)
            .key(format!("{prefix}-{key}"))
    };
    let input = |key: &str, title: &str, field: Field, edit: &TextEdit| {
        let g = guard.clone();
        let lens = actions.input;
        let t = text_input(edit, rune::tok::type_::BODY)
            .key(format!("{prefix}-{key}"))
            .label(title)
            .w_full()
            .min_w(0.)
            .min_h(34.)
            .max_len(48)
            .single_line()
            .fill(tint("#27343b"))
            .color(tint("#e8e3d8"))
            .padding(8.)
            .on_edit(move |s: &mut S| lens(s, &g, field));
        if admission.input_blocked {
            t.inert()
        } else {
            t
        }
    };
    let mut panel=col().w_full().min_w(0.).gap(7.).padding(8.).border(1.,tint("#52686e")).radius(5.)
        .child(text("Private decorative annotation").font(TextStyle::new(16.,600.)))
        .child(subtle("Image-pixel artwork outlines only. Preview is read-only; Confirm changes only the retained private outline. Color is local display, not saved."));
    if draft.detached_dirty() {
        panel = panel.child(subtle("Detached late input · copy or discard explicitly."));
        for (name, value, composition) in draft.retained().into_iter().skip(3) {
            if !value.is_empty() {
                panel = panel
                    .child(subtle(name))
                    .child(text(value).selectable(true).wrap());
            }
            if let Some(c) = composition {
                panel = panel
                    .child(subtle(format!("{name} · unfinished composition")))
                    .child(text(c).selectable(true).wrap());
            }
        }
        panel = panel.child(button(
            "discard-detached",
            "Discard detached input",
            Event::DiscardDetached,
            true,
            false,
        ));
    }
    if matches!(draft.phase, Phase::Closed) {
        return panel.child(subtle("Local annotation draft closed."));
    }
    if let Mode::Remove(id) = &draft.mode {
        panel=panel.child(subtle("Remove only this exact decorative outline? Other artwork and map records remain unchanged.")).child(text(id).selectable(true).wrap());
        return panel.child(
            row()
                .gap(5.)
                .child(button(
                    "confirm-remove",
                    "Confirm removal",
                    Event::Confirm,
                    clean,
                    true,
                ))
                .child(button("cancel", "Cancel draft", Event::Cancel, true, false)),
        );
    }
    if matches!(draft.phase, Phase::Form) {
        panel = panel
            .child(
                row()
                    .gap(5.)
                    .child(button(
                        "circle",
                        "Circle",
                        Event::Kind(Kind::Circle),
                        clean,
                        draft.kind == Kind::Circle,
                    ))
                    .child(button(
                        "sector",
                        "Circular sector",
                        Event::Kind(Kind::Sector),
                        clean,
                        draft.kind == Kind::Sector,
                    )),
            )
            .child(input(
                "size",
                "Artwork-pixel size",
                Field::Size,
                &draft.size,
            ));
        if draft.kind == Kind::Sector {
            panel = panel
                .child(input(
                    "rotation",
                    "Artwork rotation (degrees)",
                    Field::Rotation,
                    &draft.rotation,
                ))
                .child(input(
                    "opening",
                    "Opening (degrees)",
                    Field::Opening,
                    &draft.opening,
                ));
        }
        panel = panel
            .child(subtle(if draft.point.is_some() {
                "Point selected on artwork."
            } else {
                "Choose an explicit point on the artwork."
            }))
            .child(button(
                "arm-point",
                "Choose artwork point",
                Event::ArmPoint,
                clean,
                false,
            ))
            .child(button(
                "preview",
                "Preview decorative outline",
                Event::Preview,
                draft.proposal().is_ok(),
                true,
            ));
    } else if matches!(draft.phase, Phase::Armed(_)) {
        panel = panel.child(subtle(
            "Choose a normalized point inside the current artwork.",
        ));
    } else if matches!(draft.phase, Phase::Previewing(_)) {
        panel = panel.child(subtle("Waiting for read-only artwork preview."));
    } else if let Some(geometry) = draft.preview_geometry() {
        panel = panel
            .child(subtle(if geometry.extends_outside_map {
                "Verified outline; drawing clipped to artwork edge."
            } else {
                "Verified outline on artwork."
            }))
            .child(button(
                "confirm",
                "Confirm retained outline",
                Event::Confirm,
                clean && matches!(draft.phase, Phase::Reviewed(_)),
                true,
            ));
    }
    if !matches!(draft.phase, Phase::Previewing(_) | Phase::Submitted(_)) {
        let mut colors = row().gap(4.);
        for (key, name, c) in [
            ("mint", "Mint", ColorChoice::Mint),
            ("lavender", "Lavender", ColorChoice::Lavender),
            ("ochre", "Ochre", ColorChoice::Ochre),
        ] {
            colors = colors.child(button(key, name, Event::Color(c), clean, draft.color == c));
        }
        panel = panel.child(subtle("Local outline color")).child(colors);
    }
    panel.child(
        row()
            .gap(5.)
            .child(button(
                "back",
                "Edit form",
                Event::Back,
                matches!(
                    draft.phase,
                    Phase::Armed(_) | Phase::Reviewed(_) | Phase::Previewing(_)
                ),
                false,
            ))
            .child(button("cancel", "Cancel draft", Event::Cancel, true, false)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};
    fn scope() -> Scope {
        Scope {
            host_generation: 3,
            mode_generation: 1,
            package_path: None,
            campaign_id: "c".into(),
            revision: 7,
            map_id: "fictional-artwork".into(),
            layout_id: 1,
            pane_id: 1,
            tab_id: 2,
            map_mount_epoch: 1,
            mount_epoch: 1,
        }
    }
    fn accepted() -> AcceptedMap {
        let scope = scope();
        let opaque = json!({"id":"opaque","origin":{"x":0.2,"y":0.3},"shape":{"kind":"future","units":"opaque"}});
        let raw = json!({"id":scope.map_id,"width":200,"height":100,"name":"Fictional paper artwork","templates":[opaque],"party":null,"tokens":[],"pins":[],"visibility":{"pins":{},"tokens":{}},"future":{"keep":[1,null]}});
        let list = ListReply {
            revision: scope.revision,
            map_id: scope.map_id.clone(),
            templates: vec![ListRow {
                template: opaque,
                geometry: json!({"future":"opaque"}),
            }],
        };
        AcceptedMap::new(
            scope,
            raw,
            list,
            HashSet::from([
                "fictional-artwork".into(),
                "opaque".into(),
                "other-id".into(),
                "   ".into(), // historical exact known identity, not selectable
            ]),
            true,
        )
        .unwrap()
    }
    fn viewport() -> Viewport {
        Viewport::new(600., 400.)
    }
    fn camera() -> Camera {
        Camera::default()
    }
    fn event(d: &mut Draft, a: &AcceptedMap, e: Event) -> Result<Effect, String> {
        let g = d.guard();
        d.event(a, &g, e, viewport(), camera(), true)
    }
    fn circle_geometry(p: Point, size: f64, dimensions: [u32; 2]) -> Value {
        let [w, h] = dimensions.map(f64::from);
        let radii = Point::new(size / w, size / h);
        let min = Point::new(p.x - radii.x, p.y - radii.y);
        let max = Point::new(p.x + radii.x, p.y + radii.y);
        json!({"originNormalized":p,"originImagePixels":{"x":p.x*w,"y":p.y*h},"radialImagePixels":size,"normalizedRadii":radii,
            "outline":{"kind":"circle"},"boundsNormalized":{"min":min,"max":max},"extendsOutsideMap": min.x<0.||min.y<0.||max.x>1.||max.y>1.})
    }
    fn reply(ticket: &PreviewTicket) -> (PreviewReply, Value) {
        let p = ticket.proposal.point;
        let geometry = circle_geometry(p, ticket.proposal.shape.size(), ticket.accepted.dimensions);
        let wire = json!({"revision":ticket.guard.scope.revision,"mapId":ticket.guard.scope.map_id,"origin":{"requested":p,"effective":p,"snapped":false},"geometry":geometry});
        (serde_json::from_value(wire).unwrap(), geometry)
    }
    fn stage(d: &mut Draft, a: &AcceptedMap, size: &str, point: Point) -> PreviewTicket {
        let g = d.guard();
        d.input(a, &g, Field::Size, true).replace_text(size);
        let Effect::Armed(c) = event(d, a, Event::ArmPoint).unwrap() else {
            panic!("armed")
        };
        assert!(
            d.stage_point(a, &c, Viewport::new(601., 400.), camera(), point, true)
                .is_err()
        );
        assert!(
            d.stage_point(a, &c, viewport(), camera(), Point::new(-0.1, 0.2), true)
                .is_err()
        );
        d.stage_point(a, &c, viewport(), camera(), point, true)
            .unwrap();
        let Effect::Preview(t) = event(d, a, Event::Preview).unwrap() else {
            panic!("preview")
        };
        *t
    }
    #[test]
    fn explicit_preview_exact_ack_and_preserved_opaque_map() {
        let a = accepted();
        assert!(!a.retained()[0].editable());
        assert!(Draft::new(a.clone(), Mode::Edit("opaque".into()), 1).is_err());
        assert!(
            serde_json::from_value::<PixelShape>(
                json!({"kind":"circle","radius":1,"units":"unsupported"})
            )
            .is_err()
        );
        let mut d = Draft::new(a.clone(), Mode::Create, 1).unwrap();
        assert!(event(&mut d, &a, Event::Confirm).is_err());
        let ticket = stage(&mut d, &a, "30", Point::new(0.4, 0.6));
        assert_eq!(
            ticket.params()["origin"],
            json!({"kind":"point","point":{"x":0.4,"y":0.6},"snap":false})
        );
        let (preview, geometry) = reply(&ticket);
        let mut bad = preview.clone();
        bad.origin.snapped = true;
        assert!(d.accept_preview(&a, &ticket, bad).is_err());
        let mut bad = preview.clone();
        bad.geometry.radial_image_pixels = 31.;
        assert!(d.accept_preview(&a, &ticket, bad).is_err());
        d.accept_preview(&a, &ticket, preview.clone()).unwrap();
        let drawing = draw_annotation(
            d.preview_geometry().unwrap(),
            Geometry::new([200, 100], viewport(), camera()).unwrap(),
            d.color(),
        );
        assert_eq!(drawing.ops.len(), 64);
        let Effect::Submit(sub) = event(&mut d, &a, Event::Confirm).unwrap() else {
            panic!("submit")
        };
        assert_eq!(sub.method(), "template.create");
        assert_eq!(sub.params()["shape"]["units"], "imagePixels");
        let template = json!({"id":"new-decoration","origin":ticket.proposal.point,"shape":ticket.proposal.shape});
        let edit = EditReply {
            revision: 8,
            map_id: a.scope.map_id.clone(),
            template: template.clone(),
            origin: Some(preview.origin.clone()),
            geometry: preview.geometry.clone(),
        };
        let mut bad = edit.clone();
        bad.template["id"] = json!("other-id");
        assert!(!sub.matches_ack(&Ack::Edited(bad)));
        let ack = Ack::Edited(edit.clone());
        assert!(sub.matches_ack(&ack));
        let mut expected = a.raw().clone();
        expected["templates"]
            .as_array_mut()
            .unwrap()
            .push(template.clone());
        let mut s = a.scope.clone();
        s.revision += 1;
        s.mount_epoch += 1;
        let list = ListReply {
            revision: 8,
            map_id: s.map_id.clone(),
            templates: vec![
                ListRow {
                    template: expected["templates"][0].clone(),
                    geometry: Value::Null,
                },
                ListRow {
                    template: template.clone(),
                    geometry: geometry.clone(),
                },
            ],
        };
        let mut ids = a.known_ids.as_ref().clone();
        ids.insert("new-decoration".into());
        let next = AcceptedMap::new(s, expected.clone(), list, ids, true).unwrap();
        let map = MapReply {
            revision: 8,
            map: expected.clone(),
        };
        let get = GetReply {
            revision: 8,
            map_id: a.scope.map_id.clone(),
            template,
            geometry,
        };
        assert!(sub.matches_readback(&ack, &next, &map, Some(&get)));
        let mut changed = map.clone();
        changed.map["party"] = json!({"x":0.2,"y":0.2});
        assert!(!sub.matches_readback(&ack, &next, &changed, Some(&get)));
        d.accept(&sub, &ack, next, &map, Some(&get)).unwrap();
        assert!(!d.is_dirty());
        // Two distinct retained outlines, same directory mount. Canceling
        // removal then opening a different outline cannot revive the stale
        // first draft's nonce-zero Confirm action.
        let first = d.accepted();
        let mut raw = first.raw().clone();
        let mut second = get.template.clone();
        second["id"] = json!("second-decoration");
        raw["templates"]
            .as_array_mut()
            .unwrap()
            .push(second.clone());
        let mut ids = first.known_ids.as_ref().clone();
        ids.insert("second-decoration".into());
        let list = ListReply {
            revision: first.scope().revision,
            map_id: first.scope().map_id.clone(),
            templates: vec![
                ListRow {
                    template: raw["templates"][0].clone(),
                    geometry: Value::Null,
                },
                ListRow {
                    template: get.template.clone(),
                    geometry: get.geometry.clone(),
                },
                ListRow {
                    template: second,
                    geometry: get.geometry.clone(),
                },
            ],
        };
        let accepted = AcceptedMap::new(first.scope().clone(), raw, list, ids, true).unwrap();
        let mut old =
            Draft::new(accepted.clone(), Mode::Remove("new-decoration".into()), 8).unwrap();
        let stale = old.guard();
        assert_eq!(
            event(&mut old, &accepted, Event::Cancel).unwrap(),
            Effect::Cancelled
        );
        let mut current = Draft::new(
            accepted.clone(),
            Mode::Remove("second-decoration".into()),
            9,
        )
        .unwrap();
        assert!(
            current
                .event(
                    &accepted,
                    &stale,
                    Event::Confirm,
                    viewport(),
                    camera(),
                    true
                )
                .is_err()
        );
        assert!(!current.in_flight());
        let Effect::Submit(sub) = event(&mut current, &accepted, Event::Confirm).unwrap() else {
            panic!("current confirm")
        };
        assert_eq!(sub.params()["templateId"], "second-decoration");
    }
    #[test]
    fn cancel_and_stale_late_input_never_turn_preview_into_mutation() {
        let a = accepted();
        let mut d = Draft::new(a.clone(), Mode::Create, 1).unwrap();
        let old = d.guard();
        let t = stage(&mut d, &a, "20", Point::new(0.1, 0.2));
        let (p, _) = reply(&t);
        assert!(d.preview_geometry().is_none());
        event(&mut d, &a, Event::Cancel).unwrap();
        assert!(!d.is_dirty());
        assert!(d.accept_preview(&a, &t, p).is_err());
        d.input(&a, &old, Field::Size, true).replace_text("late");
        assert!(d.detached_dirty());
        event(&mut d, &a, Event::DiscardDetached).unwrap();
        assert!(!d.is_dirty());
        let mut d = Draft::new(a.clone(), Mode::Create, 1).unwrap();
        let t = stage(&mut d, &a, "20", Point::new(0.1, 0.2));
        let (p, _) = reply(&t);
        d.accept_preview(&a, &t, p).unwrap();
        let old = d.guard();
        d.input(&a, &old, Field::Size, true).replace_text("late");
        assert!(event(&mut d, &a, Event::Confirm).is_err());
        assert!(d.is_dirty());
        assert_eq!(
            clip_line(Point::new(-0.2, 0.5), Point::new(0.2, 0.5)),
            Some((Point::new(0., 0.5), Point::new(0.2, 0.5)))
        );
    }
    struct Fixture {
        draft: Draft,
        a: AcceptedMap,
        ticket: Option<PreviewTicket>,
        submitted: Option<Submission>,
        blocked: bool,
        error: Option<String>,
    }
    fn view(s: &Fixture, _: &mut Cx<Fixture>) -> El {
        let panel = draft_view(
            &s.draft,
            &Kit::neutral(true),
            "annotation",
            Admission {
                actions_blocked: s.blocked,
                input_blocked: false,
            },
            ViewActions {
                event: |s: &mut Fixture, g, e| match s.draft.event(
                    &s.a,
                    &g,
                    e,
                    viewport(),
                    camera(),
                    !s.blocked,
                ) {
                    Ok(Effect::Preview(t)) => s.ticket = Some(*t),
                    Ok(Effect::Submit(sub)) => s.submitted = Some(*sub),
                    Ok(_) => {}
                    Err(e) => s.error = Some(e),
                },
                input: |s: &mut Fixture, g, f| s.draft.input(&s.a, g, f, true),
            },
        );
        if let Some(geometry) = s.draft.preview_geometry() {
            panel.child(
                rune::canvas(draw_annotation(
                    geometry,
                    Geometry::new([200, 100], Viewport::new(400., 200.), Camera::default())
                        .unwrap(),
                    s.draft.color(),
                ))
                .key("annotation-preview-canvas")
                .w(400.)
                .h(200.),
            )
        } else {
            panel
        }
    }
    fn settle(rt: &mut Runtime<Fixture>) {
        for _ in 0..120 {
            if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                break;
            }
        }
    }
    fn tap(rt: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }
    #[test]
    fn actual_rune_decorative_form_and_read_only_preview_then_confirm() {
        let a = accepted();
        let mut rt = Runtime::new(
            Fixture {
                draft: Draft::new(a.clone(), Mode::Create, 1).unwrap(),
                a,
                ticket: None,
                submitted: None,
                blocked: false,
                error: None,
            },
            view,
            (900., 1000.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "annotation-size");
        rt.key(rune::KeyEvent {
            key: rune::Key::Command('a'),
            mods: rune::Mods {
                cmd: true,
                ..Default::default()
            },
        });
        settle(&mut rt);
        rt.paste("2");
        settle(&mut rt);
        rt.state.blocked = true;
        rt.invalidate();
        settle(&mut rt);
        rt.ime(rune::Ime::Preedit("5".into(), None, Vec::new()));
        settle(&mut rt);
        assert!(rt.state.draft.clean_input().is_err());
        rt.ime(rune::Ime::Commit("5".into()));
        settle(&mut rt);
        rt.state.blocked = false;
        rt.invalidate();
        settle(&mut rt);
        tap(&mut rt, "annotation-lavender");
        assert_eq!(rt.state.draft.color(), ColorChoice::Lavender);
        tap(&mut rt, "annotation-arm-point");
        let canvas = rt.state.draft.canvas_guard().unwrap().clone();
        rt.state
            .draft
            .stage_point(
                &rt.state.a,
                &canvas,
                viewport(),
                camera(),
                Point::new(0.4, 0.6),
                true,
            )
            .unwrap();
        rt.invalidate();
        settle(&mut rt);
        tap(&mut rt, "annotation-preview");
        assert!(rt.state.submitted.is_none());
        let ticket = rt.state.ticket.as_ref().unwrap().clone();
        let (p, _) = reply(&ticket);
        rt.state
            .draft
            .accept_preview(&rt.state.a, &ticket, p)
            .unwrap();
        rt.invalidate();
        settle(&mut rt);
        assert!(rt.find("annotation-preview-canvas").is_some());
        tap(&mut rt, "annotation-confirm");
        let sub = rt.state.submitted.as_ref().unwrap();
        assert_eq!(
            sub.params()["shape"],
            json!({"kind":"circle","radius":25.,"units":"imagePixels"})
        );
        assert!(rt.state.error.is_none());
    }
}

#[cfg(test)]
mod host_tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    };
    struct Host {
        child: Child,
        input: ChildStdin,
        output: BufReader<ChildStdout>,
        serial: u64,
    }
    impl Host {
        fn spawn(path: &str) -> Self {
            let mut child = Command::new(path)
                .arg("serve")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let input = child.stdin.take().unwrap();
            let output = BufReader::new(child.stdout.take().unwrap());
            Self {
                child,
                input,
                output,
                serial: 0,
            }
        }
        fn call(&mut self, method: &str, params: Value) -> Value {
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
            let reply: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(reply["id"], self.serial);
            reply
                .get("result")
                .unwrap_or_else(|| panic!("{method}: {reply}"))
                .clone()
        }
        fn accepted(&mut self, map_id: &str, epoch: u64) -> AcceptedMap {
            let inspect = self.call("campaign.inspect", json!({}));
            let c = &inspect["campaign"];
            let scope = Scope {
                host_generation: 1,
                mode_generation: 1,
                campaign_id: c["id"].as_str().unwrap().into(),
                package_path: inspect["path"].as_str().map(PathBuf::from),
                revision: inspect["revision"].as_u64().unwrap(),
                map_id: map_id.into(),
                layout_id: 1,
                pane_id: 1,
                tab_id: 2,
                map_mount_epoch: 1,
                mount_epoch: epoch,
            };
            let mut ids = HashSet::new();
            ids.insert(scope.campaign_id.clone());
            for map in c["maps"].as_array().unwrap() {
                ids.insert(map["id"].as_str().unwrap().into());
                for t in map["templates"].as_array().unwrap() {
                    ids.insert(t["id"].as_str().unwrap().into());
                }
            }
            let map = self.call("map.get", json!({"mapId":map_id}));
            assert_eq!(map["revision"], scope.revision);
            let list = serde_json::from_value(self.call("template.list", json!({"mapId":map_id})))
                .unwrap();
            AcceptedMap::new(scope, map["map"].clone(), list, ids, true).unwrap()
        }
        fn accept(
            &mut self,
            d: &mut Draft,
            sub: &Submission,
            ack: &Ack,
            epoch: u64,
        ) -> AcceptedMap {
            let map_id = &sub.guard.scope.map_id;
            let map: MapReply =
                serde_json::from_value(self.call("map.get", json!({"mapId":map_id}))).unwrap();
            let get = match ack {
                Ack::Edited(reply) => Some(
                    serde_json::from_value(self.call(
                        "template.get",
                        json!({"mapId":map_id,"templateId":reply.template["id"]}),
                    ))
                    .unwrap(),
                ),
                Ack::Removed(_) => None,
            };
            let next = self.accepted(map_id, epoch);
            d.accept(sub, ack, next.clone(), &map, get.as_ref())
                .unwrap();
            next
        }
    }
    impl Drop for Host {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
    fn event(d: &mut Draft, a: &AcceptedMap, e: Event) -> Effect {
        let g = d.guard();
        d.event(a, &g, e, Viewport::new(600., 400.), Camera::default(), true)
            .unwrap()
    }
    fn set(d: &mut Draft, a: &AcceptedMap, f: Field, v: &str) {
        let g = d.guard();
        d.input(a, &g, f, true).replace_text(v);
    }
    fn preview(h: &mut Host, d: &mut Draft, a: &AcceptedMap) {
        let Effect::Preview(t) = event(d, a, Event::Preview) else {
            panic!("preview")
        };
        assert!(t.validate_source(a));
        let p: PreviewReply = serde_json::from_value(h.call(t.method(), t.params())).unwrap();
        d.accept_preview(a, &t, p).unwrap();
    }
    fn confirm(d: &mut Draft, a: &AcceptedMap) -> Box<Submission> {
        let Effect::Submit(s) = event(d, a, Event::Confirm) else {
            panic!("submit")
        };
        s
    }
    #[test]
    fn actual_host_private_artwork_outline_lifecycle_and_reopen() {
        let Ok(host) = std::env::var("CAMPAIGN_ARTWORK_ANNOTATION_TEST_HOST") else {
            return;
        };
        let mut h = Host::spawn(&host);
        const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==";
        let new = h.call(
            "campaign.new",
            json!({"name":"Synthetic decorative paper artwork","expectedRevision":0}),
        );
        let map=h.call("map.create",json!({"name":"Abstract paper art","kind":"World","image":{"type":"img","url":PNG},"width":4,"height":4,"expectedRevision":new["revision"]}));
        let mid = map["map"]["id"].as_str().unwrap().to_owned();
        let configured=h.call("map.configure",json!({"mapId":mid,"expectedRevision":map["revision"],"grid":{"mode":"square","visible":true,"size":1.0,"offsetX":0.0,"offsetY":0.0,"orientation":"pointy"},"snap":true}));
        let folder = tempfile::tempdir().unwrap();
        let package = folder.path().join("synthetic.campaign");
        h.call(
            "campaign.save",
            json!({"path":package,"expectedRevision":configured["revision"]}),
        );
        let original = h.accepted(&mid, 1);
        let before = h.call("campaign.inspect", json!({}));
        let presenter = h.call("presentation.status", json!({}));
        let workspace = h.call("workspace.status", json!({}));
        let history = h.call("history.status", json!({}));
        let mut d = Draft::new(original.clone(), Mode::Create, 1).unwrap();
        set(&mut d, &original, Field::Size, "1.25");
        let Effect::Armed(g) = event(&mut d, &original, Event::ArmPoint) else {
            panic!("armed")
        };
        let point = Point::new(0.37, 0.58);
        d.stage_point(
            &original,
            &g,
            Viewport::new(600., 400.),
            Camera::default(),
            point,
            true,
        )
        .unwrap();
        preview(&mut h, &mut d, &original);
        assert_eq!(h.call("campaign.inspect", json!({})), before);
        assert_eq!(event(&mut d, &original, Event::Cancel), Effect::Cancelled);
        assert_eq!(h.call("history.status", json!({})), history);
        let mut d = Draft::new(original.clone(), Mode::Create, 1).unwrap();
        set(&mut d, &original, Field::Size, "1.25");
        let Effect::Armed(g) = event(&mut d, &original, Event::ArmPoint) else {
            panic!("armed")
        };
        d.stage_point(
            &original,
            &g,
            Viewport::new(600., 400.),
            Camera::default(),
            point,
            true,
        )
        .unwrap();
        preview(&mut h, &mut d, &original);
        let sub = confirm(&mut d, &original);
        assert!(sub.validate_source(&original));
        let reply: EditReply = serde_json::from_value(h.call(sub.method(), sub.params())).unwrap();
        let id = reply.template["id"].as_str().unwrap().to_owned();
        assert_eq!(reply.template["origin"], json!(point));
        let a = h.accept(&mut d, &sub, &Ack::Edited(reply), 2);
        assert_eq!(a.raw()["templates"].as_array().unwrap().len(), 1);
        let mut d = Draft::new(a.clone(), Mode::Edit(id.clone()), 1).unwrap();
        event(&mut d, &a, Event::Kind(Kind::Sector));
        set(&mut d, &a, Field::Size, "1.1");
        set(&mut d, &a, Field::Rotation, "35");
        set(&mut d, &a, Field::Opening, "110");
        preview(&mut h, &mut d, &a);
        assert!(
            !draw_annotation(
                d.preview_geometry().unwrap(),
                Geometry::new([4, 4], Viewport::new(400., 400.), Camera::default()).unwrap(),
                ColorChoice::Ochre
            )
            .ops
            .is_empty()
        );
        let sub = confirm(&mut d, &a);
        assert!(sub.params().get("origin").is_none());
        let ack: EditReply = serde_json::from_value(h.call(sub.method(), sub.params())).unwrap();
        let a = h.accept(&mut d, &sub, &Ack::Edited(ack), 3);
        let mut d = Draft::new(a.clone(), Mode::Edit(id.clone()), 1).unwrap();
        preview(&mut h, &mut d, &a);
        let sub = confirm(&mut d, &a);
        assert_eq!(sub.expected_revision(), a.scope.revision);
        let ack: EditReply = serde_json::from_value(h.call(sub.method(), sub.params())).unwrap();
        let a = h.accept(&mut d, &sub, &Ack::Edited(ack), 4);
        assert_eq!(h.call("presentation.status", json!({})), presenter);
        assert_eq!(h.call("workspace.status", json!({})), workspace);
        let hist = h.call("history.status", json!({}));
        assert_eq!(
            hist["history"]["length"].as_u64().unwrap(),
            history["history"]["length"].as_u64().unwrap() + 2
        );
        let saved = h.call(
            "campaign.save",
            json!({"expectedRevision":a.scope.revision}),
        );
        let a = h.accepted(&mid, 5);
        assert_eq!(a.scope.revision, saved["revision"]);
        drop(h);
        let mut fresh = Host::spawn(&host);
        fresh.call(
            "campaign.open",
            json!({"path":package,"expectedRevision":0}),
        );
        let reopened = fresh.accepted(&mid, 1);
        assert_eq!(reopened.raw(), a.raw());
        assert_eq!(fresh.call("presentation.live", json!({})), Value::Null);
        let mut d = Draft::new(reopened.clone(), Mode::Remove(id), 1).unwrap();
        let sub = confirm(&mut d, &reopened);
        let ack: RemoveReply =
            serde_json::from_value(fresh.call(sub.method(), sub.params())).unwrap();
        let removed = fresh.accept(&mut d, &sub, &Ack::Removed(ack), 2);
        assert_eq!(removed.raw(), original.raw());
        assert_eq!(fresh.call("presentation.live", json!({})), Value::Null);
    }
}
