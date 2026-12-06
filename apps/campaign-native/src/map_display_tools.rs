//! Isolated GM display controls for fictional artwork. All authoritative
//! scale/configuration/visibility edits and ruler results are host requests.
//! This module has no IO, publication, navigation, combat or targeting logic.
//! Exact floating-point acknowledgement requires round-trip JSON parsing at
//! both the native and core transport endpoints (serde_json float_roundtrip).
//! The adapter must compare a captured GestureScope with the current accepted
//! identity and viewport/camera on every canvas callback, and cancel pending
//! gestures on view changes, rather than manufacture a new scope at release.

use crate::map_canvas::{Camera, Geometry, Point, Viewport};
use base64::{Engine, engine::general_purpose::STANDARD};
use rune::{El, InputBudget, Pixels, TextEdit, col, color::hex, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering};

const MASK_SIDE: usize = 256;
const MASK_BYTES: usize = MASK_SIDE * MASK_SIDE / 8;
const MAX_STROKE: usize = 128;
const MAX_GRID_LINES: usize = 2048;
static EPOCH: AtomicU64 = AtomicU64::new(1);
fn epoch() -> u64 {
    EPOCH.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Units {
    Feet,
    Metres,
    Miles,
}
impl Units {
    const ALL: [Self; 3] = [Self::Feet, Self::Metres, Self::Miles];
    fn label(self) -> &'static str {
        match self {
            Self::Feet => "feet",
            Self::Metres => "metres",
            Self::Miles => "miles",
        }
    }
    fn metres_per_unit(self) -> f64 {
        match self {
            Self::Feet => 0.3048,
            Self::Metres => 1.0,
            Self::Miles => 1609.344,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GridMode {
    None,
    Square,
    Hex,
}
impl GridMode {
    const ALL: [Self; 3] = [Self::None, Self::Square, Self::Hex];
    fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Square => "Square",
            Self::Hex => "Hex",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HexOrientation {
    Pointy,
    Flat,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GridSettings {
    pub mode: GridMode,
    pub visible: bool,
    pub size: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub orientation: HexOrientation,
}
impl GridSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !self.size.is_finite()
            || self.size <= 0.
            || !self.offset_x.is_finite()
            || !self.offset_y.is_finite()
            || (self.mode == GridMode::Hex && !(3f64.sqrt() * self.size).is_finite())
        {
            return Err(
                "Grid size must be finite and positive; offsets must be finite image pixels."
                    .into(),
            );
        }
        Ok(())
    }
    // Exact read-only map.measure metadata returned by the core, distinct
    // from map.configure's writable grid DTO.
    fn query_json(&self) -> Value {
        let (meaning, spacing) = match (self.mode, self.orientation) {
            (GridMode::None, _) => ("inactive", Value::Null),
            (GridMode::Square, _) => ("squareSideLength", json!({"x":self.size,"y":self.size})),
            (GridMode::Hex, HexOrientation::Pointy) => (
                "hexCircumradius",
                json!({"x":3f64.sqrt()*self.size,"y":1.5*self.size}),
            ),
            (GridMode::Hex, HexOrientation::Flat) => (
                "hexCircumradius",
                json!({"x":1.5*self.size,"y":3f64.sqrt()*self.size}),
            ),
        };
        json!({"mode":self.mode,"visible":self.visible,"orientation":self.orientation,"size":self.size,
               "sizeUnit":"imagePixels","sizeMeaning":meaning,"offset":{"x":self.offset_x,"y":self.offset_y},
               "offsetUnit":"imagePixels","offsetMeaning":"centerOfCellZeroZero","centerSpacing":spacing})
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Calibration {
    pub units: Units,
    pub pixels_per_unit: f64,
}
impl Calibration {
    fn validate(&self) -> bool {
        self.pixels_per_unit.is_finite() && self.pixels_per_unit > 0.
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FogMode {
    Reveal,
    Conceal,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FogRect {
    pub min: Point,
    pub max: Point,
}
impl FogRect {
    fn valid(&self) -> bool {
        self.min.in_map() && self.max.in_map() && self.min.x < self.max.x && self.min.y < self.max.y
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FogMask(Vec<u8>);
impl FogMask {
    fn decode(raw: &Value) -> Result<Self, String> {
        let encoded = raw
            .pointer("/visibility/fog/revealed")
            .and_then(Value::as_str)
            .ok_or("No accepted fog mask.")?;
        if encoded.len() != 4 * MASK_BYTES.div_ceil(3) {
            return Err("Invalid fog mask length.".into());
        }
        let bytes = STANDARD
            .decode(encoded)
            .map_err(|_| "Invalid fog mask encoding.")?;
        if bytes.len() != MASK_BYTES || STANDARD.encode(&bytes) != encoded {
            return Err("Noncanonical fog mask.".into());
        }
        Ok(Self(bytes))
    }
    fn paint(&self, mode: FogMode, rects: &[FogRect]) -> Result<Self, String> {
        if rects.is_empty() || rects.len() > MAX_STROKE || rects.iter().any(|r| !r.valid()) {
            return Err("A fog stroke needs 1–128 valid, positive-area rectangles.".into());
        }
        let mut out = self.clone();
        for r in rects {
            let lower = |v: f64| match mode {
                FogMode::Reveal => (v * MASK_SIDE as f64).ceil(),
                FogMode::Conceal => (v * MASK_SIDE as f64).floor(),
            } as usize;
            let upper = |v: f64| match mode {
                FogMode::Reveal => (v * MASK_SIDE as f64).floor(),
                FogMode::Conceal => (v * MASK_SIDE as f64).ceil(),
            } as usize;
            for y in lower(r.min.y)..upper(r.max.y) {
                for x in lower(r.min.x)..upper(r.max.x) {
                    let i = y * MASK_SIDE + x;
                    let bit = 1u8 << (i % 8);
                    match mode {
                        FogMode::Reveal => out.0[i / 8] |= bit,
                        FogMode::Conceal => out.0[i / 8] &= !bit,
                    }
                }
            }
        }
        Ok(out)
    }
    pub fn is_revealed(&self, x: usize, y: usize) -> bool {
        if x >= MASK_SIDE || y >= MASK_SIDE {
            return false;
        }
        let i = y * MASK_SIDE + x;
        self.0[i / 8] & (1 << (i % 8)) != 0
    }
    /// A bounded GM-only translucent visualization of the *accepted* mask,
    /// not a player raster or a publication fallback. The adapter scales it
    /// over the accepted image rectangle using the normal canvas Geometry.
    pub fn gm_overlay(&self) -> Pixels {
        let mut rgba = Vec::with_capacity(MASK_SIDE * MASK_SIDE * 4);
        for y in 0..MASK_SIDE {
            for x in 0..MASK_SIDE {
                rgba.extend_from_slice(if self.is_revealed(x, y) {
                    &[0, 0, 0, 0]
                } else {
                    &[20, 27, 33, 145]
                });
            }
        }
        Pixels::from_rgba(MASK_SIDE as u32, MASK_SIDE as u32, rgba)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub campaign_id: String,
    pub map_id: String,
    pub revision: u64,
    pub epoch: u64,
    pub dimensions: [u32; 2],
}
#[derive(Clone, Debug)]
pub struct GestureScope {
    identity: Identity,
    tool: Tool,
    viewport: Viewport,
    camera: Camera,
    geometry: Geometry,
}
impl GestureScope {
    pub fn matches(&self, identity: &Identity, viewport: Viewport, camera: Camera) -> bool {
        &self.identity == identity && self.viewport == viewport && self.camera == camera
    }
    fn point(&self, screen: Point) -> Result<Point, String> {
        if !(0.0..=self.viewport.width).contains(&screen.x)
            || !(0.0..=self.viewport.height).contains(&screen.y)
        {
            return Err("Click within the artwork viewport.".into());
        }
        let p = self.geometry.screen_to_map(screen);
        if !p.in_map() {
            return Err("Click on the fictional artwork.".into());
        }
        Ok(p)
    }
}
#[derive(Clone, Debug)]
pub struct StrokeTicket {
    id: u64,
    scope: GestureScope,
    radius: f64,
}
impl StrokeTicket {
    #[cfg(test)]
    pub fn id(&self) -> u64 {
        self.id
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Idle,
    Configure,
    Calibrate,
    FogReveal,
    FogConceal,
    Ruler,
}
impl Tool {
    fn fog(self) -> Option<FogMode> {
        match self {
            Self::FogReveal => Some(FogMode::Reveal),
            Self::FogConceal => Some(FogMode::Conceal),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureParams {
    pub map_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub units: Option<Units>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid: Option<GridSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snap: Option<bool>,
    pub expected_revision: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalibrateParams {
    pub map_id: String,
    pub point_a: Point,
    pub point_b: Point,
    pub known_distance: f64,
    pub units: Units,
    pub expected_revision: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FogParams {
    pub map_id: String,
    pub mode: FogMode,
    pub rects: Vec<FogRect>,
    pub expected_revision: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Configure(ConfigureParams),
    Calibrate(CalibrateParams),
    Fog(FogParams),
}
impl Command {
    pub fn method(&self) -> &'static str {
        match self {
            Self::Configure(_) => "map.configure",
            Self::Calibrate(_) => "map.calibrate",
            Self::Fog(_) => "map.fog.paint",
        }
    }
    pub fn params(&self) -> Value {
        match self {
            Self::Configure(p) => json!(p),
            Self::Calibrate(p) => json!(p),
            Self::Fog(p) => json!(p),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Submission {
    pub identity: Identity,
    pub command: Command,
    before: Value,
    expected: Value,
}
impl Submission {
    pub fn matches_ack(&self, campaign_id: &str, revision: u64, map: &Value) -> bool {
        let expected_revision = if self.before == self.expected {
            Some(self.identity.revision)
        } else {
            self.identity.revision.checked_add(1)
        };
        campaign_id == self.identity.campaign_id
            && expected_revision == Some(revision)
            && map == &self.expected
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RulerMetric {
    Straight,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasureParams {
    pub map_id: String,
    pub points: [Point; 2],
    pub metric: RulerMetric,
    pub snap: bool,
}
fn required_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MeasureSegment {
    pub from: Point,
    pub to: Point,
    pub image_distance: f64,
    pub distance: f64,
    pub units: String,
    #[serde(deserialize_with = "required_option")]
    pub from_cell: Option<Value>,
    #[serde(deserialize_with = "required_option")]
    pub to_cell: Option<Value>,
    #[serde(deserialize_with = "required_option")]
    pub diagonal_steps: Option<u64>,
    #[serde(deserialize_with = "required_option")]
    pub next_diagonal_cost: Option<u8>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MeasureResult {
    pub revision: u64,
    pub map_id: String,
    pub metric: String,
    pub units: String,
    pub snap_requested: bool,
    pub snapped: bool,
    #[serde(deserialize_with = "required_option")]
    pub calibration: Option<Calibration>,
    pub grid: Value,
    pub points: Vec<Point>,
    pub segments: Vec<MeasureSegment>,
    pub image_total: f64,
    pub total: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct MeasureRequest {
    pub identity: Identity,
    pub params: MeasureParams,
    grid: GridSettings,
    calibration: Option<Calibration>,
}
impl MeasureRequest {
    pub const METHOD: &'static str = "map.measure";
    pub fn matches(&self, campaign_id: &str, result: &MeasureResult) -> bool {
        let units = self
            .calibration
            .as_ref()
            .map_or("imagePixels", |cal| cal.units.label());
        let [w, h] = self.identity.dimensions;
        let [a, b] = self.params.points;
        let image = (b.x * f64::from(w) - a.x * f64::from(w))
            .hypot(b.y * f64::from(h) - a.y * f64::from(h));
        let total = self
            .calibration
            .as_ref()
            .map_or(image, |cal| image / cal.pixels_per_unit);
        // Check only the generic straight visual ruler's scalar result.
        // No snapping/route/cell policies are calculated here.
        let equal_scalar = |expected: f64, observed: f64| {
            expected.is_finite()
                && observed.is_finite()
                && expected >= 0.
                && observed >= 0.
                && (expected == observed
                    || (expected > 0.
                        && observed > 0.
                        && (expected - observed).abs()
                            <= f64::EPSILON * 8. * expected.max(observed)))
        };
        campaign_id == self.identity.campaign_id
            && result.revision == self.identity.revision
            && result.map_id == self.identity.map_id
            && result.metric == "straight"
            && result.units == units
            && !result.snap_requested
            && !result.snapped
            && result.calibration == self.calibration
            && result.grid == self.grid.query_json()
            && result.points.as_slice() == self.params.points
            && result.segments.len() == 1
            && equal_scalar(image, result.image_total)
            && equal_scalar(total, result.total)
            && result.segments.first().is_some_and(|s| {
                s.from == self.params.points[0]
                    && s.to == self.params.points[1]
                    && s.image_distance == result.image_total
                    && s.distance == result.total
                    && s.units == units
                    && s.from_cell.is_none()
                    && s.to_cell.is_none()
                    && s.diagonal_steps.is_none()
                    && s.next_diagonal_cost.is_none()
            })
    }
}

struct Accepted {
    identity: Identity,
    raw: Value,
    grid: GridSettings,
    calibration: Option<Calibration>,
    snap: bool,
    fog: FogMask,
    fog_overlay: Pixels,
}
impl Accepted {
    fn parse(campaign_id: &str, revision: u64, raw: Value) -> Result<Self, String> {
        let id = raw["id"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or("No accepted map ID.")?
            .to_owned();
        let dim = |name: &str| {
            raw[name]
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .filter(|v| *v != 0)
                .ok_or("Invalid accepted artwork dimensions.")
        };
        let dimensions = [dim("width")?, dim("height")?];
        if campaign_id.trim().is_empty() {
            return Err("No active campaign.".into());
        }
        let grid: GridSettings =
            serde_json::from_value(raw["grid"].clone()).map_err(|e| e.to_string())?;
        grid.validate()?;
        let calibration: Option<Calibration> = serde_json::from_value(
            raw.get("calibration")
                .ok_or("Missing calibration.")?
                .clone(),
        )
        .map_err(|e| e.to_string())?;
        if calibration.as_ref().is_some_and(|c| !c.validate()) {
            return Err("Invalid accepted calibration.".into());
        }
        let snap = raw["snap"]
            .as_bool()
            .ok_or("Missing snapping preference.")?;
        let fog = FogMask::decode(&raw)?;
        let fog_overlay = fog.gm_overlay();
        Ok(Self {
            identity: Identity {
                campaign_id: campaign_id.into(),
                map_id: id,
                revision,
                epoch: epoch(),
                dimensions,
            },
            raw,
            grid,
            calibration,
            snap,
            fog,
            fog_overlay,
        })
    }
}
struct SettingsDraft {
    mode: GridMode,
    visible: bool,
    size: TextEdit,
    offset_x: TextEdit,
    offset_y: TextEdit,
    orientation: HexOrientation,
    snap: bool,
    units: Option<Units>,
}
fn number_edit(v: f64) -> TextEdit {
    let mut text = v.to_string();
    if text.len() > 64 {
        text = format!("{v:e}");
    }
    TextEdit::new(text).with_input_budget(InputBudget::chars(64))
}
impl SettingsDraft {
    fn from_accepted(a: &Accepted) -> Self {
        Self {
            mode: a.grid.mode,
            visible: a.grid.visible,
            size: number_edit(a.grid.size),
            offset_x: number_edit(a.grid.offset_x),
            offset_y: number_edit(a.grid.offset_y),
            orientation: a.grid.orientation,
            snap: a.snap,
            units: a.calibration.as_ref().map(|c| c.units),
        }
    }
    fn grid(&self) -> Result<GridSettings, String> {
        let parse = |e: &TextEdit| {
            e.text
                .trim()
                .parse::<f64>()
                .map_err(|_| "Enter a valid number.".to_owned())
        };
        let grid = GridSettings {
            mode: self.mode,
            visible: self.visible,
            size: parse(&self.size)?,
            offset_x: parse(&self.offset_x)?,
            offset_y: parse(&self.offset_y)?,
            orientation: self.orientation,
        };
        grid.validate()?;
        Ok(grid)
    }
}

#[derive(Default)]
pub struct MapDisplayTools {
    accepted: Option<Accepted>,
    tool: Tool,
    settings: Option<SettingsDraft>,
    points: Vec<Point>,
    distance: TextEdit,
    units: Option<Units>,
    stroke: Vec<FogRect>,
    stroke_scope: Option<StrokeTicket>,
    stroke_finished: bool,
    stroke_invalid: bool,
    measure: Option<MeasureResult>,
    stale_input: TextEdit,
}
impl MapDisplayTools {
    pub fn identity(&self) -> Option<&Identity> {
        self.accepted.as_ref().map(|a| &a.identity)
    }
    pub fn tool(&self) -> Tool {
        self.tool
    }
    pub fn is_dirty(&self) -> bool {
        matches!(
            self.tool,
            Tool::Configure | Tool::Calibrate | Tool::FogReveal | Tool::FogConceal
        )
    }
    pub fn open(&mut self, campaign_id: &str, revision: u64, raw: Value) -> Result<(), String> {
        if self.is_dirty() {
            return Err("Confirm or discard display-tool draft first.".into());
        }
        let accepted = Accepted::parse(campaign_id, revision, raw)?;
        self.accepted = Some(accepted);
        self.reset_local();
        Ok(())
    }
    pub fn rebase_clean(
        &mut self,
        campaign_id: &str,
        revision: u64,
        raw: Value,
    ) -> Result<(), String> {
        let old = self.identity().ok_or("No accepted map.")?;
        if old.campaign_id != campaign_id
            || revision < old.revision
            || raw["id"].as_str() != Some(old.map_id.as_str())
        {
            return Err("Display-tool refresh is stale.".into());
        }
        self.open(campaign_id, revision, raw)
    }
    pub fn clear(&mut self) -> Result<(), String> {
        if self.is_dirty() {
            return Err("Retain or discard display changes first.".into());
        }
        self.accepted = None;
        self.reset_local();
        Ok(())
    }
    fn reset_local(&mut self) {
        self.tool = Tool::Idle;
        self.settings = None;
        self.points.clear();
        self.distance = TextEdit::new("").with_input_budget(InputBudget::chars(64));
        self.units = None;
        self.stroke.clear();
        self.stroke_scope = None;
        self.stroke_finished = false;
        self.stroke_invalid = false;
        self.measure = None;
    }
    pub fn discard(&mut self) {
        self.reset_local();
        if let Some(a) = self.accepted.as_mut() {
            a.identity.epoch = epoch();
        }
    }
    pub fn begin(&mut self, tool: Tool) -> Result<(), String> {
        if self.is_dirty() {
            return Err("Confirm or discard the existing display draft.".into());
        }
        self.reset_local();
        let a = self.accepted.as_mut().ok_or("No accepted map.")?;
        a.identity.epoch = epoch();
        self.tool = tool;
        if tool == Tool::Configure {
            self.settings = Some(SettingsDraft::from_accepted(a));
        }
        if tool == Tool::Calibrate {
            self.units = Some(a.calibration.as_ref().map_or(Units::Metres, |c| c.units));
        }
        Ok(())
    }
    pub fn scope(&self, viewport: Viewport, camera: Camera) -> Result<GestureScope, String> {
        let id = self.identity().ok_or("No accepted map.")?;
        let geometry =
            Geometry::new(id.dimensions, viewport, camera).ok_or("Invalid artwork viewport.")?;
        Ok(GestureScope {
            identity: id.clone(),
            tool: self.tool,
            viewport,
            camera,
            geometry,
        })
    }
    fn current_scope(&self, scope: &GestureScope) -> bool {
        self.identity() == Some(&scope.identity) && scope.tool == self.tool
    }
    pub fn click(&mut self, scope: &GestureScope, screen: Point) -> Result<(), String> {
        if !self.current_scope(scope)
            || !matches!(self.tool, Tool::Calibrate | Tool::Ruler)
            || self.points.len() >= 2
        {
            return Err(
                "Stale tool or complete point selection; clear before selecting again.".into(),
            );
        }
        self.points.push(scope.point(screen)?);
        self.measure = None;
        Ok(())
    }
    /// A bounded rectangular brush in normalized fictional artwork space.
    /// No unseen interpolation or auto-confirming occurs; a failed/cancelled
    /// gesture cannot submit a partially sampled stroke.
    pub fn begin_stroke(
        &mut self,
        scope: &GestureScope,
        screen: Point,
        radius: f64,
    ) -> Result<StrokeTicket, String> {
        if !self.current_scope(scope)
            || self.tool.fog().is_none()
            || self.stroke_scope.is_some()
            || self.stroke_finished
            || !radius.is_finite()
            || radius <= 0.
            || radius > 0.25
        {
            return Err("Stale or already staged fog stroke; invalid brush size.".into());
        }
        self.stroke.clear();
        self.stroke_invalid = false;
        let ticket = StrokeTicket {
            id: epoch(),
            scope: scope.clone(),
            radius,
        };
        self.stroke_scope = Some(ticket.clone());
        if let Err(error) = self.sample_stroke(&ticket, scope, screen) {
            self.stroke_scope = None;
            self.stroke.clear();
            self.stroke_invalid = false;
            return Err(error);
        }
        Ok(ticket)
    }
    pub fn sample_stroke(
        &mut self,
        ticket: &StrokeTicket,
        scope: &GestureScope,
        screen: Point,
    ) -> Result<(), String> {
        // An obsolete ticket never cancels or appends to a later stroke.
        if self
            .stroke_scope
            .as_ref()
            .is_none_or(|active| active.id != ticket.id)
        {
            return Err("Obsolete fog gesture.".into());
        }
        if !self.current_scope(scope)
            || !ticket
                .scope
                .matches(&scope.identity, scope.viewport, scope.camera)
            || self.stroke_invalid
            || self.stroke_finished
        {
            self.stroke_invalid = true;
            return Err("Fog stroke scope changed.".into());
        }
        let p = match scope.point(screen) {
            Ok(p) => p,
            Err(e) => {
                self.stroke_invalid = true;
                return Err(e);
            }
        };
        let radius = ticket.radius;
        let rect = FogRect {
            min: Point::new((p.x - radius).max(0.), (p.y - radius).max(0.)),
            max: Point::new((p.x + radius).min(1.), (p.y + radius).min(1.)),
        };
        if self.stroke.last() == Some(&rect) {
            return Ok(());
        }
        if !rect.valid() || self.stroke.len() >= MAX_STROKE {
            self.stroke_invalid = true;
            return Err("Fog stroke exceeds 128 samples; cancel and use a shorter stroke.".into());
        }
        self.stroke.push(rect);
        Ok(())
    }
    pub fn finish_stroke(
        &mut self,
        ticket: &StrokeTicket,
        scope: &GestureScope,
        cancelled: bool,
    ) -> Result<(), String> {
        if self
            .stroke_scope
            .as_ref()
            .is_none_or(|active| active.id != ticket.id)
        {
            return Err("Obsolete fog gesture.".into());
        }
        let same = self.current_scope(scope)
            && ticket
                .scope
                .matches(&scope.identity, scope.viewport, scope.camera);
        self.stroke_scope = None;
        if cancelled || !same || self.stroke_invalid || self.stroke.is_empty() {
            self.stroke.clear();
            self.stroke_finished = false;
            self.stroke_invalid = false;
            return Err("Fog stroke canceled or stale; accepted map unchanged.".into());
        }
        self.stroke_finished = true;
        Ok(())
    }
    pub fn points(&self) -> &[Point] {
        &self.points
    }
    pub fn stroke_preview(&self) -> &[FogRect] {
        &self.stroke
    }
    pub fn accepted_fog_overlay(&self) -> Option<&Pixels> {
        self.accepted.as_ref().map(|a| &a.fog_overlay)
    }
    pub fn accepted_grid(&self) -> Option<&GridSettings> {
        self.accepted.as_ref().map(|a| &a.grid)
    }
    #[cfg(test)]
    pub fn accepted_fog(&self) -> Option<&FogMask> {
        self.accepted.as_ref().map(|a| &a.fog)
    }
    pub fn measure_result(&self) -> Option<&MeasureResult> {
        self.measure.as_ref()
    }
    pub fn measure_request(&self) -> Result<MeasureRequest, String> {
        let a = self.accepted.as_ref().ok_or("No accepted map.")?;
        if self.tool != Tool::Ruler || self.points.len() != 2 {
            return Err("Choose two artwork points for the read-only ruler.".into());
        }
        Ok(MeasureRequest {
            identity: a.identity.clone(),
            params: MeasureParams {
                map_id: a.identity.map_id.clone(),
                points: [self.points[0], self.points[1]],
                metric: RulerMetric::Straight,
                snap: false,
            },
            grid: a.grid.clone(),
            calibration: a.calibration.clone(),
        })
    }
    pub fn accept_measure(
        &mut self,
        request: &MeasureRequest,
        campaign_id: &str,
        result: MeasureResult,
    ) -> Result<(), String> {
        if !request.matches(campaign_id, &result) || self.measure_request().as_ref() != Ok(request)
        {
            return Err("Stale or invalid ruler result.".into());
        }
        self.measure = Some(result);
        Ok(())
    }
    pub fn can_confirm(&self) -> bool {
        match self.tool {
            Tool::Configure => self.settings.as_ref().is_some_and(|d| d.grid().is_ok()),
            Tool::Calibrate => {
                self.points.len() == 2
                    && self.points[0] != self.points[1]
                    && self.units.is_some()
                    && self
                        .distance
                        .text
                        .trim()
                        .parse::<f64>()
                        .is_ok_and(|v| v.is_finite() && v > 0.)
            }
            Tool::FogReveal | Tool::FogConceal => {
                self.stroke_finished
                    && !self.stroke_invalid
                    && self.stroke_scope.is_none()
                    && !self.stroke.is_empty()
            }
            _ => false,
        }
    }
    pub fn candidate(&self, campaign_id: &str, revision: u64) -> Result<Submission, String> {
        let a = self.accepted.as_ref().ok_or("No accepted map.")?;
        if a.identity.campaign_id != campaign_id || a.identity.revision != revision {
            return Err("Display draft is stale.".into());
        }
        let mut expected = a.raw.clone();
        let map_id = a.identity.map_id.clone();
        let command = match self.tool {
            Tool::Configure => {
                let d = self.settings.as_ref().ok_or("No configuration draft.")?;
                let grid = d.grid()?;
                let units = d
                    .units
                    .filter(|u| a.calibration.as_ref().is_some_and(|cal| cal.units != *u));
                if let Some(units) = units {
                    let old = a.calibration.as_ref().ok_or("Calibrate first.")?;
                    let cal = Calibration {
                        units,
                        pixels_per_unit: old.pixels_per_unit * units.metres_per_unit()
                            / old.units.metres_per_unit(),
                    };
                    if !cal.validate() {
                        return Err("Invalid scale conversion.".into());
                    }
                    expected["calibration"] = json!(cal);
                }
                let grid_change = (grid != a.grid).then_some(grid);
                if let Some(grid) = &grid_change {
                    expected["grid"] = json!(grid);
                }
                let snap = (d.snap != a.snap).then_some(d.snap);
                if let Some(snap) = snap {
                    expected["snap"] = json!(snap);
                }
                Command::Configure(ConfigureParams {
                    map_id,
                    units,
                    grid: grid_change,
                    snap,
                    expected_revision: revision,
                })
            }
            Tool::Calibrate => {
                if self.points.len() != 2 {
                    return Err("Choose two distinct artwork reference points.".into());
                }
                let known_distance = self
                    .distance
                    .text
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| "Enter known positive reference distance.")?;
                let units = self.units.ok_or("Choose scale units.")?;
                let (p, q) = (self.points[0], self.points[1]);
                let [w, h] = a.identity.dimensions;
                // Validate the exact host result with the same generic image
                // pixel conversion; the authoritative scale is not adopted
                // until the mutation acknowledgement is verified.
                let pixels = (q.x * f64::from(w) - p.x * f64::from(w))
                    .hypot(q.y * f64::from(h) - p.y * f64::from(h));
                let cal = Calibration {
                    units,
                    pixels_per_unit: pixels / known_distance,
                };
                if !known_distance.is_finite() || known_distance <= 0. || p == q || !cal.validate()
                {
                    return Err(
                        "Calibration requires distinct points and finite positive distance.".into(),
                    );
                }
                expected["calibration"] = json!(cal);
                Command::Calibrate(CalibrateParams {
                    map_id,
                    point_a: p,
                    point_b: q,
                    known_distance,
                    units,
                    expected_revision: revision,
                })
            }
            Tool::FogReveal | Tool::FogConceal => {
                if !self.stroke_finished || self.stroke_invalid || self.stroke_scope.is_some() {
                    return Err("Finish a valid fog stroke before confirming.".into());
                }
                let mode = self.tool.fog().expect("fog tool");
                let mask = a.fog.paint(mode, &self.stroke)?;
                expected["visibility"]["fog"]["revealed"] = json!(STANDARD.encode(mask.0));
                Command::Fog(FogParams {
                    map_id,
                    mode,
                    rects: self.stroke.clone(),
                    expected_revision: revision,
                })
            }
            _ => return Err("No confirmed authoring draft; ruler is read-only.".into()),
        };
        Ok(Submission {
            identity: a.identity.clone(),
            command,
            before: a.raw.clone(),
            expected,
        })
    }
    pub fn accept(
        &mut self,
        submission: &Submission,
        campaign_id: &str,
        revision: u64,
        map: Value,
    ) -> Result<(), String> {
        if !submission.matches_ack(campaign_id, revision, &map)
            || self
                .candidate(
                    &submission.identity.campaign_id,
                    submission.identity.revision,
                )
                .as_ref()
                != Ok(submission)
        {
            return Err(
                "Unexpected display-tool acknowledgement; retain draft and reconcile.".into(),
            );
        }
        let accepted = Accepted::parse(campaign_id, revision, map)?;
        self.accepted = Some(accepted);
        self.reset_local();
        Ok(())
    }
    fn field(&mut self, guard: u64, field: Field) -> &mut TextEdit {
        if self.identity().is_none_or(|i| i.epoch != guard) {
            return &mut self.stale_input;
        }
        if field == Field::Distance && self.tool == Tool::Calibrate {
            return &mut self.distance;
        }
        if let Some(d) = self.settings.as_mut() {
            return match field {
                Field::Size => &mut d.size,
                Field::OffsetX => &mut d.offset_x,
                Field::OffsetY => &mut d.offset_y,
                Field::Distance => &mut self.stale_input,
            };
        }
        &mut self.stale_input
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Size,
    OffsetX,
    OffsetY,
    Distance,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridLine {
    pub from: Point,
    pub to: Point,
}
fn clip_line(mut a: Point, mut b: Point, width: f64, height: f64) -> Option<(Point, Point)> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    if ![a.x, a.y, b.x, b.y, dx, dy].into_iter().all(f64::is_finite) {
        return None;
    }
    let (mut start, mut end) = (0.0_f64, 1.0_f64);
    for (p, q) in [
        (-dx, a.x),
        (dx, width - a.x),
        (-dy, a.y),
        (dy, height - a.y),
    ] {
        if p == 0. {
            if q < 0. {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0. {
                start = start.max(t);
            } else {
                end = end.min(t);
            }
            if start > end {
                return None;
            }
        }
    }
    b = Point::new(a.x + end * dx, a.y + end * dy);
    a = Point::new(a.x + start * dx, a.y + start * dy);
    Some((a, b))
}

/// Bounded generic visual grid overlay. It does not calculate snapped
/// placements, movement, traversal, or rules; the host owns those semantics.
/// Dense grids fail visibly instead of blocking the Rune render loop.
pub fn grid_lines(
    grid: &GridSettings,
    dimensions: [u32; 2],
    geometry: Geometry,
) -> Result<Vec<GridLine>, String> {
    grid.validate()?;
    if !grid.visible || grid.mode == GridMode::None {
        return Ok(vec![]);
    }
    let (w, h) = (f64::from(dimensions[0]), f64::from(dimensions[1]));
    if w <= 0. || h <= 0. {
        return Err("Artwork dimensions unavailable.".into());
    }
    let mut lines = Vec::new();
    let mut push = |a: Point, b: Point| -> Result<(), String> {
        if let Some((a, b)) = clip_line(a, b, w, h) {
            if lines.len() >= MAX_GRID_LINES {
                return Err("Grid is too dense for this native visual overlay.".into());
            }
            let from = geometry.map_to_screen(Point::new(a.x / w, a.y / h));
            let to = geometry.map_to_screen(Point::new(b.x / w, b.y / h));
            if ![from.x, from.y, to.x, to.y]
                .into_iter()
                .all(|v| v.is_finite() && v.abs() <= f32::MAX as f64)
            {
                return Err("Grid display geometry out of range.".into());
            }
            lines.push(GridLine { from, to });
        }
        Ok(())
    };
    let size = grid.size;
    const MAX_VISUAL_COORDINATE: f64 = 1_099_511_627_776.;
    if [grid.offset_x.abs(), grid.offset_y.abs(), w, h]
        .into_iter()
        .any(|v| v / size > MAX_VISUAL_COORDINATE)
    {
        return Err("Grid alignment exceeds meaningful display precision.".into());
    }
    if grid.mode == GridMode::Square {
        if (w / size).ceil() + (h / size).ceil() > MAX_GRID_LINES as f64 - 2. {
            return Err("Grid too dense for visual overlay.".into());
        }
        // Offsets are cell centres, so the visual boundaries are half a
        // cell from the accepted centre of cell zero.
        for (dimension, offset, vertical) in [(w, grid.offset_x, true), (h, grid.offset_y, false)] {
            let mut p = (offset.rem_euclid(size) - size / 2.).rem_euclid(size);
            let mut iterations = 0;
            while p <= dimension {
                if iterations >= MAX_GRID_LINES {
                    return Err("Grid too dense.".into());
                }
                if vertical {
                    push(Point::new(p, 0.), Point::new(p, h))?;
                } else {
                    push(Point::new(0., p), Point::new(w, p))?;
                }
                let next = p + size;
                if next <= p {
                    return Err("Grid spacing is below display precision.".into());
                }
                p = next;
                iterations += 1;
            }
        }
    } else {
        let (main_dim, cross_dim, main_offset, cross_offset) = match grid.orientation {
            HexOrientation::Pointy => (h, w, grid.offset_y, grid.offset_x),
            HexOrientation::Flat => (w, h, grid.offset_x, grid.offset_y),
        };
        let main_step = 1.5 * size;
        let cross_step = 3f64.sqrt() * size;
        if !main_step.is_finite()
            || !cross_step.is_finite()
            || !(2. * main_step).is_finite()
            || size > f32::MAX as f64
        {
            return Err("Grid visual geometry out of range.".into());
        }
        let main_count = (main_dim / main_step).ceil() + 4.;
        let cross_count = (cross_dim / cross_step).ceil() + 4.;
        if main_count * cross_count * 6. > MAX_GRID_LINES as f64 {
            return Err("Grid too dense for visual overlay.".into());
        }
        // A two-row periodic phase preserves the alternating visual hex
        // offsets without unbounded integer-coordinate calculations.
        let main_origin = main_offset.rem_euclid(2. * main_step);
        let cross_origin = cross_offset.rem_euclid(cross_step);
        for row in -3..main_count as i32 {
            let main = main_origin + f64::from(row) * main_step;
            if main < -size || main > main_dim + size {
                continue;
            }
            let stagger = if row.rem_euclid(2) == 0 {
                0.
            } else {
                cross_step / 2.
            };
            for col in -2..cross_count as i32 {
                let cross = cross_origin + stagger + f64::from(col) * cross_step;
                if cross < -size || cross > cross_dim + size {
                    continue;
                }
                let (cx, cy, angle) = match grid.orientation {
                    HexOrientation::Pointy => (cross, main, std::f64::consts::FRAC_PI_6),
                    HexOrientation::Flat => (main, cross, 0.),
                };
                let vertex = |k: i32| {
                    let theta = angle + f64::from(k) * std::f64::consts::PI / 3.;
                    Point::new(cx + size * theta.cos(), cy + size * theta.sin())
                };
                for edge in 0..6 {
                    push(vertex(edge), vertex(edge + 1))?;
                }
            }
        }
    }
    Ok(lines)
}

pub struct DisplayOverlay {
    pub shape: rune::Shape,
    pub grid_error: Option<String>,
}

impl MapDisplayTools {
    /// Draw accepted grid lines plus local visual selections; no draft
    /// replaces or modifies the accepted artwork or fog raster.
    pub fn geometry_overlay(&self, scope: &GestureScope) -> Result<DisplayOverlay, String> {
        if !self.current_scope(scope) {
            return Err("Stale display overlay scope.".into());
        }
        let accepted = self.accepted.as_ref().ok_or("No accepted map.")?;
        let mut shape = rune::Shape::new();
        let draw = |p: Point| {
            let p = scope.geometry.map_to_screen(p);
            [p.x as f32, p.y as f32]
        };
        let grid_color = hex("#d7e2d3").expect("static color").alpha(0.45);
        let grid_error =
            match grid_lines(&accepted.grid, accepted.identity.dimensions, scope.geometry) {
                Ok(lines) => {
                    for line in lines {
                        shape = shape.stroke(
                            [
                                [line.from.x as f32, line.from.y as f32],
                                [line.to.x as f32, line.to.y as f32],
                            ],
                            1.,
                            grid_color,
                        );
                    }
                    None
                }
                Err(error) => Some(error),
            };
        let ghost = hex("#f5df96").expect("static color");
        for p in &self.points {
            let [x, y] = draw(*p);
            shape = shape.stroke([[x - 5., y], [x + 5., y]], 2., ghost).stroke(
                [[x, y - 5.], [x, y + 5.]],
                2.,
                ghost,
            );
        }
        if self.points.len() == 2 {
            shape = shape.stroke([draw(self.points[0]), draw(self.points[1])], 2., ghost);
        }
        for r in &self.stroke {
            let corners = [
                r.min,
                Point::new(r.max.x, r.min.y),
                r.max,
                Point::new(r.min.x, r.max.y),
                r.min,
            ]
            .map(draw);
            shape = shape.stroke(corners, 1.5, ghost);
        }
        Ok(DisplayOverlay { shape, grid_error })
    }
}

fn label(message: impl Into<String>) -> El {
    text(message.into())
        .font(rune::tok::type_::BODY)
        .color(hex("#d1dce0").unwrap())
        .wrap()
}
fn button<S: 'static>(
    kit: &Kit,
    key: String,
    title: &str,
    active: bool,
    enabled: bool,
    callback: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(title)
        .variant(if active {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .disabled(!enabled)
        .on_press(callback)
        .build(kit)
        .key(key)
}
fn field_view<S: 'static>(
    key: String,
    title: &str,
    edit: &TextEdit,
    lens: impl Fn(&mut S) -> &mut TextEdit + 'static,
) -> El {
    text_input(edit, rune::tok::type_::BODY)
        .key(key)
        .label(title)
        .single_line()
        .w_full()
        .min_h(32.)
        .padding(8.)
        .fill(hex("#26343c").unwrap())
        .border(1., hex("#677b80").unwrap())
        .radius(5.)
        .color(hex("#e8e3d8").unwrap())
        .on_edit(lens)
}
pub struct Actions<S> {
    pub confirm: fn(&mut S),
    pub measure: fn(&mut S),
    pub discard: fn(&mut S),
}
/// The adapter owns actual pointer routing and invokes guarded candidate or
/// read-only measure_request on separate explicit buttons. No host calls
/// occur inside this isolated view.
pub fn display_tools_view<S: 'static>(
    tools: &MapDisplayTools,
    kit: &Kit,
    prefix: &str,
    lens: fn(&mut S) -> &mut MapDisplayTools,
    actions: Actions<S>,
) -> El {
    let Some(a) = tools.accepted.as_ref() else {
        return label("Open a fictional map.");
    };
    let guard = a.identity.epoch;
    let current = move |s: &mut S| lens(s).identity().is_some_and(|i| i.epoch == guard);
    let mut tab = row().key(format!("{prefix}-tools")).gap(4.).scroll_x();
    for (kind, title, key) in [
        (Tool::Configure, "Grid / units", "configure"),
        (Tool::Calibrate, "Calibrate artwork", "calibrate"),
        (Tool::Ruler, "Ruler (read only)", "ruler"),
        (Tool::FogReveal, "Reveal fog brush", "reveal"),
        (Tool::FogConceal, "Conceal fog brush", "conceal"),
    ] {
        tab = tab.child(button(
            kit,
            format!("{prefix}-{key}"),
            title,
            tools.tool == kind,
            !tools.is_dirty(),
            move |s| {
                if current(s) {
                    let _ = lens(s).begin(kind);
                }
            },
        ));
    }
    let mut pane = col()
        .key(format!("{prefix}-panel"))
        .w_full()
        .padding(8.)
        .gap(6.)
        .child(label(match &a.calibration {
            Some(c) => format!(
                "Accepted scale: {:.4} artwork pixels per {}",
                c.pixels_per_unit,
                c.units.label()
            ),
            None => "Artwork not calibrated; ruler uses image pixels.".into(),
        }))
        .child(tab);
    match tools.tool {
        Tool::Configure => {
            let Some(d) = tools.settings.as_ref() else {
                return pane;
            };
            let mut modes = row().gap(4.).scroll_x();
            for mode in GridMode::ALL {
                modes = modes.child(button(
                    kit,
                    format!("{prefix}-grid-{}", mode.label()),
                    mode.label(),
                    d.mode == mode,
                    true,
                    move |s| {
                        if current(s)
                            && let Some(d) = lens(s).settings.as_mut()
                        {
                            d.mode = mode;
                        }
                    },
                ));
            }
            pane = pane
                .child(label("Visual grid mode"))
                .child(modes)
                .child(button(
                    kit,
                    format!("{prefix}-show-grid"),
                    "Show grid",
                    d.visible,
                    true,
                    move |s| {
                        if current(s)
                            && let Some(d) = lens(s).settings.as_mut()
                        {
                            d.visible = !d.visible;
                        }
                    },
                ))
                .child(field_view(
                    format!("{prefix}-grid-size"),
                    "Grid size (image pixels)",
                    &d.size,
                    move |s| lens(s).field(guard, Field::Size),
                ))
                .child(field_view(
                    format!("{prefix}-grid-x"),
                    "Grid centre offset X (image pixels)",
                    &d.offset_x,
                    move |s| lens(s).field(guard, Field::OffsetX),
                ))
                .child(field_view(
                    format!("{prefix}-grid-y"),
                    "Grid centre offset Y (image pixels)",
                    &d.offset_y,
                    move |s| lens(s).field(guard, Field::OffsetY),
                ))
                .child(button(
                    kit,
                    format!("{prefix}-snap"),
                    "Host placement snapping preference",
                    d.snap,
                    true,
                    move |s| {
                        if current(s)
                            && let Some(d) = lens(s).settings.as_mut()
                        {
                            d.snap = !d.snap;
                        }
                    },
                ));
            if d.mode == GridMode::Hex {
                let mut r = row().gap(4.);
                for (orientation, name) in [
                    (HexOrientation::Pointy, "Pointy"),
                    (HexOrientation::Flat, "Flat"),
                ] {
                    r = r.child(button(
                        kit,
                        format!("{prefix}-hex-{name}"),
                        name,
                        d.orientation == orientation,
                        true,
                        move |s| {
                            if current(s)
                                && let Some(d) = lens(s).settings.as_mut()
                            {
                                d.orientation = orientation;
                            }
                        },
                    ));
                }
                pane = pane.child(r);
            }
            if d.units.is_some() {
                pane = pane.child(units_view(kit, prefix, d.units, move |s: &mut S, u| {
                    if current(s)
                        && let Some(d) = lens(s).settings.as_mut()
                    {
                        d.units = Some(u);
                    }
                }));
            }
        }
        Tool::Calibrate => {
            pane = pane
                .child(label(format!(
                    "Choose two reference points on artwork: {} / 2",
                    tools.points.len()
                )))
                .child(field_view(
                    format!("{prefix}-reference-distance"),
                    "Known reference distance",
                    &tools.distance,
                    move |s| lens(s).field(guard, Field::Distance),
                ))
                .child(units_view(kit, prefix, tools.units, move |s: &mut S, u| {
                    if current(s) {
                        lens(s).units = Some(u);
                    }
                }));
        }
        Tool::FogReveal | Tool::FogConceal => {
            pane=pane.child(label(format!("Local fog brush: {} / 128 rectangles. Accepted visibility changes only on Confirm.",tools.stroke.len())));
        }
        Tool::Ruler => {
            pane = pane.child(label(format!(
                "Choose two artwork points: {} / 2. Read-only straight ruler.",
                tools.points.len()
            )));
            if let Some(result) = tools.measure_result() {
                pane = pane.child(
                    label(format!(
                        "Ruler result: {:.3} {}",
                        result.total, result.units
                    ))
                    .key(format!("{prefix}-ruler-result")),
                );
            }
        }
        Tool::Idle => {}
    }
    if tools.tool != Tool::Idle {
        let confirm = actions.confirm;
        let measure = actions.measure;
        let discard = actions.discard;
        pane = pane.child(
            row()
                .gap(5.)
                .child(if tools.tool == Tool::Ruler {
                    button(
                        kit,
                        format!("{prefix}-measure"),
                        "Read ruler",
                        true,
                        tools.points.len() == 2,
                        move |s| {
                            if current(s) {
                                measure(s);
                            }
                        },
                    )
                } else {
                    button(
                        kit,
                        format!("{prefix}-confirm"),
                        "Confirm change",
                        true,
                        tools.can_confirm(),
                        move |s| {
                            if current(s) {
                                confirm(s);
                            }
                        },
                    )
                })
                .child(button(
                    kit,
                    format!("{prefix}-discard"),
                    "Cancel",
                    false,
                    true,
                    move |s| {
                        if current(s) {
                            discard(s);
                        }
                    },
                )),
        );
    }
    pane
}
fn units_view<S: 'static>(
    kit: &Kit,
    prefix: &str,
    selected: Option<Units>,
    action: impl Fn(&mut S, Units) + 'static,
) -> El {
    let action = std::rc::Rc::new(action);
    let mut r = row().gap(4.).scroll_x();
    for u in Units::ALL {
        let action = action.clone();
        r = r.child(button(
            kit,
            format!("{prefix}-units-{}", u.label()),
            u.label(),
            selected == Some(u),
            true,
            move |s| action(s, u),
        ));
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime, el};
    fn wire() -> Value {
        json!({"id":"fictional-map","name":"Illustrated garden","image":{"type":"img","url":"assets/synthetic.webp"},
               "width":400,"height":300,"locationIds":["garden"],"pins":[{"id":"retained-pin"}],"party":null,
               "grid":{"mode":"none","visible":false,"size":64.0,"offsetX":0.0,"offsetY":0.0,"orientation":"pointy"},
               "snap":false,"calibration":null,"tokens":[{"id":"retained-token"}],"templates":[{"id":"retained-art-overlay"}],
               "visibility":{"fog":{"revealed":STANDARD.encode([0u8;MASK_BYTES])},"pins":{},"tokens":{},"partyVisible":false,"publicTitle":"Fictional garden"},
               "futureHostSetting":{"retain":true}})
    }
    fn tools() -> MapDisplayTools {
        let mut t = MapDisplayTools::default();
        t.open("synthetic", 7, wire()).unwrap();
        t
    }
    fn view_scope(t: &MapDisplayTools) -> GestureScope {
        t.scope(Viewport::new(400., 300.), Camera::default())
            .unwrap()
    }
    #[test]
    fn calibration_configuration_exact_ack_preserves_every_other_raw_field() {
        let mut t = tools();
        t.begin(Tool::Calibrate).unwrap();
        let scope = view_scope(&t);
        t.click(&scope, Point::new(100., 100.)).unwrap();
        t.click(&scope, Point::new(200., 100.)).unwrap();
        t.distance.text = "10".into();
        t.units = Some(Units::Metres);
        let request = t.candidate("synthetic", 7).unwrap();
        assert_eq!(request.command.method(), "map.calibrate");
        assert_eq!(request.command.params()["knownDistance"], 10.);
        assert_eq!(
            request.expected["calibration"],
            json!({"units":"metres","pixelsPerUnit":10.0})
        );
        let mut bad = request.expected.clone();
        bad["tokens"] = json!([]);
        assert!(!request.matches_ack("synthetic", 8, &bad));
        t.accept(&request, "synthetic", 8, request.expected.clone())
            .unwrap();
        t.begin(Tool::Configure).unwrap();
        let d = t.settings.as_mut().unwrap();
        d.mode = GridMode::Square;
        d.visible = true;
        d.size.text = "50".into();
        d.snap = true;
        d.units = Some(Units::Feet);
        let request = t.candidate("synthetic", 8).unwrap();
        assert_eq!(request.command.method(), "map.configure");
        assert_eq!(request.command.params()["grid"]["size"], 50.);
        assert_eq!(
            request.expected["futureHostSetting"],
            wire()["futureHostSetting"]
        );
        assert_eq!(request.expected["visibility"], wire()["visibility"]);
        assert!(!request.matches_ack("synthetic", 8, &request.expected));
        t.accept(&request, "synthetic", 9, request.expected.clone())
            .unwrap();
        assert!(!t.is_dirty());
        assert!(t.rebase_clean("synthetic", 8, wire()).is_err());
        t.begin(Tool::Configure).unwrap();
        let noop = t.candidate("synthetic", 9).unwrap();
        assert!(noop.matches_ack("synthetic", 9, &noop.expected));
        t.discard();
    }
    #[test]
    fn bounded_fog_stroke_is_local_cancel_stale_and_exact_conservative_ack() {
        let mut t = tools();
        t.begin(Tool::FogReveal).unwrap();
        let scope = view_scope(&t);
        let ticket = t
            .begin_stroke(&scope, Point::new(100., 75.), 1. / 256.)
            .unwrap();
        assert!(t.candidate("synthetic", 7).is_err());
        assert!(!t.accepted_fog().unwrap().is_revealed(64, 64));
        t.finish_stroke(&ticket, &scope, false).unwrap();
        let mutation = t.candidate("synthetic", 7).unwrap();
        assert_eq!(mutation.command.method(), "map.fog.paint");
        let expected = FogMask::decode(&mutation.expected).unwrap();
        assert!(expected.is_revealed(64, 64) && expected.is_revealed(63, 63));
        assert!(!expected.is_revealed(65, 64));
        let mut wrong = mutation.expected.clone();
        wrong["visibility"]["partyVisible"] = json!(true);
        assert!(!mutation.matches_ack("synthetic", 8, &wrong));
        t.discard();
        assert!(!t.accepted_fog().unwrap().is_revealed(64, 64));
        t.begin(Tool::FogConceal).unwrap();
        let current = view_scope(&t);
        let first = t
            .begin_stroke(&current, Point::new(50., 50.), 0.03)
            .unwrap();
        assert!(t.finish_stroke(&first, &current, true).is_err());
        let second = t
            .begin_stroke(&current, Point::new(60., 60.), 0.03)
            .unwrap();
        assert_ne!(first.id(), second.id());
        assert!(
            t.sample_stroke(&first, &scope, Point::new(100., 100.))
                .is_err()
        );
        assert!(t.finish_stroke(&first, &scope, false).is_err());
        assert_eq!(t.stroke_preview().len(), 1);
        for i in 1..128 {
            t.sample_stroke(&second, &current, Point::new(60. + i as f64, 60.))
                .unwrap();
        }
        assert!(
            t.sample_stroke(&second, &current, Point::new(190., 60.))
                .is_err()
        );
        assert!(t.finish_stroke(&second, &current, false).is_err());
        assert!(t.candidate("synthetic", 7).is_err());
        assert!(t.stroke_preview().is_empty());
        t.discard();
    }
    #[test]
    fn stale_view_and_ruler_never_author_and_only_exact_response_is_accepted() {
        let mut t = tools();
        t.begin(Tool::Ruler).unwrap();
        let scope = view_scope(&t);
        assert!(!scope.matches(
            t.identity().unwrap(),
            Viewport::new(300., 300.),
            Camera::default()
        ));
        t.click(&scope, Point::new(100., 100.)).unwrap();
        t.click(&scope, Point::new(200., 100.)).unwrap();
        assert!(!t.is_dirty() && t.candidate("synthetic", 7).is_err());
        let r = t.measure_request().unwrap();
        assert_eq!(
            serde_json::to_value(&r.params).unwrap()["metric"],
            "straight"
        );
        let result:MeasureResult=serde_json::from_value(json!({"revision":7,"mapId":"fictional-map","metric":"straight","units":"imagePixels",
            "snapRequested":false,"snapped":false,"calibration":null,"grid":r.grid.query_json(),"points":r.params.points,
            "segments":[{"from":r.params.points[0],"to":r.params.points[1],"imageDistance":100.,"distance":100.,"units":"imagePixels","fromCell":null,"toCell":null,"diagonalSteps":null,"nextDiagonalCost":null}],
            "imageTotal":100.,"total":100.})).unwrap();
        let raw = json!({"revision":7,"mapId":"fictional-map","metric":"straight","units":"imagePixels",
            "snapRequested":false,"snapped":false,"calibration":null,"grid":r.grid.query_json(),"points":r.params.points,
            "segments":[{"from":r.params.points[0],"to":r.params.points[1],"imageDistance":100.,"distance":100.,"units":"imagePixels","fromCell":null,"toCell":null,"diagonalSteps":null,"nextDiagonalCost":null}],
            "imageTotal":100.,"total":100.});
        for key in ["fromCell", "toCell", "diagonalSteps", "nextDiagonalCost"] {
            let mut malformed = raw.clone();
            malformed["segments"][0]
                .as_object_mut()
                .unwrap()
                .remove(key);
            assert!(serde_json::from_value::<MeasureResult>(malformed).is_err());
        }
        let mut malformed = raw;
        malformed.as_object_mut().unwrap().remove("calibration");
        assert!(serde_json::from_value::<MeasureResult>(malformed).is_err());
        let mut wrong_distance = result.clone();
        wrong_distance.image_total = 0.;
        wrong_distance.total = 0.;
        wrong_distance.segments[0].distance = 0.;
        wrong_distance.segments[0].image_distance = 0.;
        assert!(!r.matches("synthetic", &wrong_distance));
        let mut invalid = result.clone();
        invalid.points.reverse();
        assert!(!r.matches("synthetic", &invalid));
        t.accept_measure(&r, "synthetic", result.clone()).unwrap();
        assert_eq!(t.measure_result().unwrap().total, 100.);
        t.open("another", 7, wire()).unwrap();
        assert!(t.accept_measure(&r, "another", result).is_err());
        assert!(t.click(&scope, Point::new(100., 100.)).is_err());
    }
    #[test]
    fn grid_overlay_is_visual_bounded_and_handles_square_and_hex() {
        let mut t = tools();
        let geometry = view_scope(&t).geometry;
        let mut grid = t.accepted_grid().unwrap().clone();
        grid.visible = true;
        grid.mode = GridMode::Square;
        grid.size = 100.;
        let lines = grid_lines(&grid, [400, 300], geometry).unwrap();
        assert_eq!(lines.len(), 7);
        assert!(lines.iter().any(|l| l.from.x == 50. && l.to.x == 50.));
        grid.mode = GridMode::Hex;
        grid.size = 50.;
        let p = grid_lines(&grid, [400, 300], geometry).unwrap();
        assert!(!p.is_empty() && p.len() <= MAX_GRID_LINES);
        grid.orientation = HexOrientation::Flat;
        assert_ne!(p, grid_lines(&grid, [400, 300], geometry).unwrap());
        grid.size = 1e-5;
        assert!(grid_lines(&grid, [400, 300], geometry).is_err());
        grid.size = 50.;
        grid.offset_x = 1e100;
        assert!(grid_lines(&grid, [400, 300], geometry).is_err());
        for v in [1e100, 1e-100] {
            let edit = number_edit(v);
            assert!(edit.text.len() <= 64);
            assert_eq!(edit.text.parse::<f64>().unwrap(), v);
        }
        assert_eq!(t.accepted_fog().unwrap().gm_overlay().size(), (256, 256));
        t.begin(Tool::Ruler).unwrap();
        assert!(t.geometry_overlay(&view_scope(&t)).is_ok());
    }

    #[test]
    fn actual_host_accepts_exact_synthetic_display_revisions() {
        use std::io::{BufRead, BufReader, Write};
        use std::process::{Command as Process, Stdio};
        let host = std::env::var_os("CAMPAIGN_HOST")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("../../target/debug/campaign"));
        let mut child = Process::new(host)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("build or set CAMPAIGN_HOST");
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut serial = 0u64;
        let mut call = |method: &str, params: Value| {
            serial += 1;
            writeln!(
                input,
                "{}",
                json!({"jsonrpc":"2.0","id":serial,"method":method,"params":params})
            )
            .unwrap();
            input.flush().unwrap();
            let mut response = String::new();
            output.read_line(&mut response).unwrap();
            let result: Value = serde_json::from_str(&response).unwrap();
            assert!(result.get("result").is_some(), "{method}: {result}");
            result["result"].clone()
        };
        let campaign = call(
            "campaign.new",
            json!({"expectedRevision":0,"name":"Illustrated synthetic garden"}),
        );
        let cid = campaign["campaign"]["id"].as_str().unwrap().to_owned();
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(400, 300)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let image = call(
            "asset.prepareImage",
            json!({"base64":STANDARD.encode(png.into_inner())}),
        );
        let created = call(
            "map.create",
            json!({"name":"Synthetic watercolor","kind":"Region","image":{"type":"img","url":image["dataUrl"]},
            "width":image["width"],"height":image["height"],"locationIds":[],"pins":[],"party":null,"expectedRevision":campaign["revision"]}),
        );
        let mut t = MapDisplayTools::default();
        t.open(
            &cid,
            created["revision"].as_u64().unwrap(),
            created["map"].clone(),
        )
        .unwrap();
        let revision = t.identity().unwrap().revision;
        t.begin(Tool::Calibrate).unwrap();
        let scope = view_scope(&t);
        // Non-axis-aligned, nonintegral scale exercises derived f64
        // calibration and subsequent unit conversion across the real wire.
        t.click(
            &scope,
            scope
                .geometry
                .map_to_screen(Point::new(0.17953566303149227, 0.25)),
        )
        .unwrap();
        t.click(&scope, Point::new(225., 150.)).unwrap();
        t.distance.text = "13.25".into();
        t.units = Some(Units::Metres);
        let request = t.candidate(&cid, revision).unwrap();
        let response = call(request.command.method(), request.command.params());
        t.accept(
            &request,
            &cid,
            response["revision"].as_u64().unwrap(),
            response["map"].clone(),
        )
        .unwrap();
        t.begin(Tool::Configure).unwrap();
        let d = t.settings.as_mut().unwrap();
        d.mode = GridMode::Hex;
        d.orientation = HexOrientation::Flat;
        d.visible = true;
        d.size.text = "48".into();
        d.snap = true;
        d.units = Some(Units::Feet);
        let request = t.candidate(&cid, t.identity().unwrap().revision).unwrap();
        let response = call(request.command.method(), request.command.params());
        t.accept(
            &request,
            &cid,
            response["revision"].as_u64().unwrap(),
            response["map"].clone(),
        )
        .unwrap();
        t.begin(Tool::FogReveal).unwrap();
        let scope = view_scope(&t);
        let ticket = t
            .begin_stroke(&scope, Point::new(100., 75.), 1. / 256.)
            .unwrap();
        t.finish_stroke(&ticket, &scope, false).unwrap();
        let request = t.candidate(&cid, t.identity().unwrap().revision).unwrap();
        let response = call(request.command.method(), request.command.params());
        t.accept(
            &request,
            &cid,
            response["revision"].as_u64().unwrap(),
            response["map"].clone(),
        )
        .unwrap();
        assert!(t.accepted_fog().unwrap().is_revealed(64, 64));
        t.begin(Tool::Ruler).unwrap();
        let scope = view_scope(&t);
        t.click(&scope, Point::new(100., 100.)).unwrap();
        t.click(&scope, Point::new(200., 100.)).unwrap();
        let query = t.measure_request().unwrap();
        let before_revision = t.identity().unwrap().revision;
        let result: MeasureResult =
            serde_json::from_value(call(MeasureRequest::METHOD, json!(query.params))).unwrap();
        t.accept_measure(&query, &cid, result).unwrap();
        assert_eq!(t.measure_result().unwrap().revision, before_revision);
        let history = call("history.status", json!({}));
        assert_eq!(history["revision"], before_revision);
        assert_eq!(history["history"]["undoLabel"], "Reveal map fog");
        // No Save/publication/import requested; EOF discards this synthetic campaign.
        drop(input);
        assert!(child.wait().unwrap().success());
    }

    struct Fixture {
        tools: MapDisplayTools,
        submissions: Vec<Submission>,
        queries: Vec<MeasureRequest>,
    }
    fn view(s: &Fixture, _: &mut Cx<Fixture>) -> El {
        let scope = view_scope(&s.tools);
        let point_count = s.tools.points().len();
        col()
            .child(display_tools_view(
                &s.tools,
                &Kit::neutral(true),
                "display",
                |s: &mut Fixture| &mut s.tools,
                Actions::<Fixture> {
                    confirm: |s| {
                        s.submissions
                            .push(s.tools.candidate("synthetic", 7).unwrap())
                    },
                    measure: |s| s.queries.push(s.tools.measure_request().unwrap()),
                    discard: |s| s.tools.discard(),
                },
            ))
            .child(
                el().key("fictional-canvas")
                    .size(400., 300.)
                    .fill(hex("#426557").unwrap())
                    .on_press(move |s: &mut Fixture| {
                        let point = if point_count == 0 {
                            Point::new(100., 100.)
                        } else {
                            Point::new(200., 100.)
                        };
                        s.tools.click(&scope, point).unwrap();
                    }),
            )
    }
    fn settle(rt: &mut Runtime<Fixture>) {
        for _ in 0..300 {
            if !rt.frame(1. / 60.) && !rt.has_pending_input() {
                return;
            }
        }
        panic!("Rune display helper did not settle.");
    }
    fn tap(rt: &mut Runtime<Fixture>, key: &str) {
        let (x, y) = rt
            .find(key)
            .unwrap_or_else(|| panic!("missing control {key}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(rt);
    }
    #[test]
    fn rune_controls_emit_explicit_configure_and_read_only_ruler_requests() {
        let mut rt = Runtime::new(
            Fixture {
                tools: tools(),
                submissions: vec![],
                queries: vec![],
            },
            view,
            (1100., 1400.),
            Env::new(true, 1.),
        );
        settle(&mut rt);
        tap(&mut rt, "display-configure");
        tap(&mut rt, "display-grid-Square");
        tap(&mut rt, "display-show-grid");
        assert!(rt.state.submissions.is_empty());
        tap(&mut rt, "display-confirm");
        assert_eq!(rt.state.submissions.len(), 1);
        assert_eq!(
            rt.state.submissions[0].command.params()["grid"]["mode"],
            "square"
        );
        tap(&mut rt, "display-discard");
        tap(&mut rt, "display-ruler");
        tap(&mut rt, "fictional-canvas");
        tap(&mut rt, "fictional-canvas");
        tap(&mut rt, "display-measure");
        assert_eq!(rt.state.queries.len(), 1);
        assert_eq!(rt.state.submissions.len(), 1);
    }
}
