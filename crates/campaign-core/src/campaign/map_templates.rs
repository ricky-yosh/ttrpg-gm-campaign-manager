//! Pure tabletop map-overlay geometry. These private GM drawing aids have no
//! relationship to token targeting, combat rules, damage, or player output.
//!
//! Stored origins are normalized map coordinates; circles and circular sectors
//! are defined in image-pixel space so rectangular maps do not distort them.
//! Geometry is analytic and bounded: no sampled polygons, grid enumeration,
//! or allocations proportional to the radius.

use super::{map_geometry, CampaignMap, MapPoint};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub(super) const MAX_TEMPLATES_PER_MAP: usize = 128;
// A shape can extend beyond the image, but its radial extent is bounded
// relative to the authored map to keep coordinates practical for renderers.
const MAX_RADIAL_MAP_DIAGONALS: f64 = 16.0;
const MIN_APERTURE_DEGREES: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum TemplateUnits {
    Feet,
    Metres,
    Miles,
    ImagePixels,
}

impl TemplateUnits {
    fn as_str(self) -> &'static str {
        match self {
            Self::Feet => "feet",
            Self::Metres => "metres",
            Self::Miles => "miles",
            Self::ImagePixels => "imagePixels",
        }
    }
}

/// The authored radial length is retained in its explicit units. A subsequent
/// calibration change recomputes the image-space geometry, not the saved length.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum TemplateShape {
    Circle {
        radius: f64,
        units: TemplateUnits,
    },
    Cone {
        range: f64,
        units: TemplateUnits,
        #[serde(rename = "directionDegrees")]
        direction_degrees: f64,
        #[serde(rename = "apertureDegrees")]
        aperture_degrees: f64,
    },
}

impl TemplateShape {
    fn radial_length(&self) -> (f64, TemplateUnits) {
        match self {
            Self::Circle { radius, units } => (*radius, *units),
            Self::Cone { range, units, .. } => (*range, *units),
        }
    }
}

/// Retained overlay, owned by its containing map. A token-snapshot origin
/// is resolved at placement time, so this record never follows a token or
/// depends on that token continuing to exist.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct MapTemplate {
    pub(super) id: String,
    pub(super) origin: MapPoint,
    pub(super) shape: TemplateShape,
}

// Existing MapPoint is a shared map-coordinate type. Keep equality here so
// template no-ops and generic map-update echo checks need no changes to it.
impl PartialEq for MapTemplate {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.origin.x == other.origin.x
            && self.origin.y == other.origin.y
            && self.shape == other.shape
    }
}

impl MapTemplate {
    pub(super) fn geometry(&self, map: &CampaignMap) -> Result<TemplateGeometry, String> {
        geometry(map, &self.origin, &self.shape)
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum TemplateOrigin {
    Point {
        point: MapPoint,
        #[serde(default)]
        snap: Option<bool>,
    },
    TokenSnapshot {
        #[serde(rename = "tokenId")]
        token_id: String,
    },
}

/// Both requested and accepted points are returned for interactive previews.
/// Token snapshots use the current accepted placement without resnapping it.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ResolvedOrigin {
    pub(super) requested: MapPoint,
    pub(super) effective: MapPoint,
    pub(super) snapped: bool,
}

pub(super) fn resolve_origin(
    map: &CampaignMap,
    origin: &TemplateOrigin,
) -> Result<ResolvedOrigin, String> {
    match origin {
        TemplateOrigin::Point { point, snap } => {
            let result =
                map_geometry::snap_point(map, point, snap.unwrap_or(map.snap), "Template origin")?;
            Ok(ResolvedOrigin {
                requested: result.requested,
                effective: result.effective,
                snapped: result.snapped,
            })
        }
        TemplateOrigin::TokenSnapshot { token_id } => {
            let token = map
                .tokens
                .iter()
                .find(|token| &token.id == token_id)
                .ok_or("Template origin token not found on this map.")?;
            let point = MapPoint {
                x: token.x,
                y: token.y,
            };
            map_geometry::validate_point(&point, "Template token origin")?;
            Ok(ResolvedOrigin {
                requested: point.clone(),
                effective: point,
                snapped: false,
            })
        }
    }
}

/// A geometric pair may be in image pixels or outside the normalized map.
/// Field names at the output boundary identify which coordinate space it uses.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct GeometryPoint {
    pub(super) x: f64,
    pub(super) y: f64,
}

impl From<&MapPoint> for GeometryPoint {
    fn from(point: &MapPoint) -> Self {
        Self {
            x: point.x,
            y: point.y,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct GeometryBounds {
    pub(super) min: GeometryPoint,
    pub(super) max: GeometryPoint,
}

impl GeometryBounds {
    fn at(point: GeometryPoint) -> Self {
        Self {
            min: point,
            max: point,
        }
    }

    fn include(&mut self, point: GeometryPoint) {
        self.min.x = self.min.x.min(point.x);
        self.min.y = self.min.y.min(point.y);
        self.max.x = self.max.x.max(point.x);
        self.max.y = self.max.y.max(point.y);
    }

    fn extends_outside_map(&self) -> bool {
        self.min.x < 0.0 || self.min.y < 0.0 || self.max.x > 1.0 || self.max.y > 1.0
    }
}

/// A cone is an ordinary circular sector in image pixels. Direction 0° is
/// right (+x), and increasing degrees turn clockwise (+y is down). The
/// start is canonical in [0, 360), and sweep is the full aperture.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum TemplateOutline {
    Circle,
    Cone {
        #[serde(rename = "startDegrees")]
        start_degrees: f64,
        #[serde(rename = "sweepDegrees")]
        sweep_degrees: f64,
        #[serde(rename = "arcStartNormalized")]
        arc_start_normalized: GeometryPoint,
        #[serde(rename = "arcEndNormalized")]
        arc_end_normalized: GeometryPoint,
    },
}

/// Analytic render instructions. The bounds are not clamped or rescaled;
/// clip drawing to the image rectangle. No raster coverage or token list.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct TemplateGeometry {
    pub(super) origin_normalized: GeometryPoint,
    pub(super) origin_image_pixels: GeometryPoint,
    pub(super) radial_image_pixels: f64,
    pub(super) normalized_radii: GeometryPoint,
    pub(super) outline: TemplateOutline,
    pub(super) bounds_normalized: GeometryBounds,
    pub(super) extends_outside_map: bool,
}

fn radial_pixels(map: &CampaignMap, shape: &TemplateShape) -> Result<f64, String> {
    if map.width == 0 || map.height == 0 {
        return Err("Template geometry requires positive map dimensions.".into());
    }
    let (length, units) = shape.radial_length();
    if !length.is_finite() || length <= 0.0 {
        return Err("Template radius or range must be a finite positive number.".into());
    }
    let pixels = if units == TemplateUnits::ImagePixels {
        length
    } else {
        let calibration = map
            .calibration
            .as_ref()
            .ok_or("Calibrate the map before using physical template units.")?;
        map_geometry::validate_calibration(calibration)?;
        let authored_metres = map_geometry::metres_per_unit(units.as_str())
            .ok_or("Unsupported template distance units.")?;
        let calibrated_metres = map_geometry::metres_per_unit(&calibration.units)
            .ok_or("Unsupported map calibration units.")?;
        let pixels_per_authored_unit =
            calibration.pixels_per_unit * (authored_metres / calibrated_metres);
        length * pixels_per_authored_unit
    };
    let diagonal = f64::from(map.width).hypot(f64::from(map.height));
    // A positive physical length may still underflow or be too small to
    // represent as a distinct point relative to this image's coordinates.
    let minimum = diagonal * 8.0 * f64::EPSILON;
    if !pixels.is_finite() || pixels < minimum || pixels > diagonal * MAX_RADIAL_MAP_DIAGONALS {
        return Err(format!(
            "Template geometry exceeds the supported numeric range (maximum {MAX_RADIAL_MAP_DIAGONALS} map diagonals)."
        ));
    }
    Ok(pixels)
}

fn angle_in_turn(degrees: f64) -> f64 {
    let reduced = degrees.rem_euclid(360.0);
    // Floating remainder rounding near a full turn can produce exactly 360.
    if reduced >= 360.0 {
        0.0
    } else {
        reduced
    }
}

fn arc_point(origin: GeometryPoint, radii: GeometryPoint, degrees: f64) -> GeometryPoint {
    let (sin, cos) = match angle_in_turn(degrees) {
        // Exact cardinal vectors avoid trigonometric residue on map edges.
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        angle => angle.to_radians().sin_cos(),
    };
    GeometryPoint {
        x: origin.x + radii.x * cos,
        y: origin.y + radii.y * sin,
    }
}

/// Compute preview and retained geometry by the same code path. Existing
/// accepted origins are not snapped again after a grid/scale change.
pub(super) fn geometry(
    map: &CampaignMap,
    origin: &MapPoint,
    shape: &TemplateShape,
) -> Result<TemplateGeometry, String> {
    map_geometry::validate_point(origin, "Template origin")?;
    let radial_image_pixels = radial_pixels(map, shape)?;
    let origin_normalized = GeometryPoint::from(origin);
    let (x, y) = map_geometry::image_point(map, origin);
    let origin_image_pixels = GeometryPoint { x, y };
    let normalized_radii = GeometryPoint {
        x: radial_image_pixels / f64::from(map.width),
        y: radial_image_pixels / f64::from(map.height),
    };
    let (outline, bounds_normalized) = match shape {
        TemplateShape::Circle { .. } => (
            TemplateOutline::Circle,
            GeometryBounds {
                min: GeometryPoint {
                    x: origin_normalized.x - normalized_radii.x,
                    y: origin_normalized.y - normalized_radii.y,
                },
                max: GeometryPoint {
                    x: origin_normalized.x + normalized_radii.x,
                    y: origin_normalized.y + normalized_radii.y,
                },
            },
        ),
        TemplateShape::Cone {
            direction_degrees,
            aperture_degrees,
            ..
        } => {
            if !direction_degrees.is_finite() || !(0.0..360.0).contains(direction_degrees) {
                return Err(
                    "Template direction must be finite and within [0, 360) degrees.".into(),
                );
            }
            if !aperture_degrees.is_finite()
                || !(MIN_APERTURE_DEGREES..360.0).contains(aperture_degrees)
            {
                return Err(format!(
                    "Template aperture must be at least {MIN_APERTURE_DEGREES} and less than 360 degrees."
                ));
            }
            let start_degrees = angle_in_turn(direction_degrees - aperture_degrees / 2.0);
            let arc_start_normalized =
                arc_point(origin_normalized, normalized_radii, start_degrees);
            let arc_end_normalized = arc_point(
                origin_normalized,
                normalized_radii,
                start_degrees + aperture_degrees,
            );
            let mut bounds = GeometryBounds::at(origin_normalized);
            bounds.include(arc_start_normalized);
            bounds.include(arc_end_normalized);
            // The only extrema of a circular arc occur at its endpoints
            // or cardinal angles within its clockwise sweep.
            for cardinal in [0.0, 90.0, 180.0, 270.0] {
                if angle_in_turn(cardinal - start_degrees) <= *aperture_degrees {
                    bounds.include(arc_point(origin_normalized, normalized_radii, cardinal));
                }
            }
            (
                TemplateOutline::Cone {
                    start_degrees,
                    sweep_degrees: *aperture_degrees,
                    arc_start_normalized,
                    arc_end_normalized,
                },
                bounds,
            )
        }
    };
    let extends_outside_map = bounds_normalized.extends_outside_map();
    Ok(TemplateGeometry {
        origin_normalized,
        origin_image_pixels,
        radial_image_pixels,
        normalized_radii,
        outline,
        bounds_normalized,
        extends_outside_map,
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TemplatePreview {
    pub(super) origin: ResolvedOrigin,
    pub(super) geometry: TemplateGeometry,
}

pub(super) fn preview(
    map: &CampaignMap,
    origin: &TemplateOrigin,
    shape: &TemplateShape,
) -> Result<TemplatePreview, String> {
    let origin = resolve_origin(map, origin)?;
    let geometry = geometry(map, &origin.effective, shape)?;
    Ok(TemplatePreview { origin, geometry })
}

/// Validate all retained records with the current map calibration and bounds.
/// Call from campaign validation so recalibration and history replay cannot
/// commit a map whose retained geometry is no longer representable.
pub(super) fn validate_templates(
    map: &CampaignMap,
    templates: &[MapTemplate],
) -> Result<(), String> {
    if templates.len() > MAX_TEMPLATES_PER_MAP {
        return Err(format!(
            "A map supports at most {MAX_TEMPLATES_PER_MAP} retained templates."
        ));
    }
    let mut ids = HashSet::new();
    for template in templates {
        if template.id.trim().is_empty() || !ids.insert(&template.id) {
            return Err("Map templates require unique nonempty IDs.".into());
        }
        template.geometry(map)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn map() -> CampaignMap {
        serde_json::from_value(json!({
            "id":"map","name":"Synthetic map","kind":"City",
            "image":{"type":"img","url":"data:image/png;base64,bWFw"},
            "width":1000,"height":500,"locationIds":[],"pins":[],"party":null
        }))
        .unwrap()
    }

    fn point(x: f64, y: f64) -> MapPoint {
        MapPoint { x, y }
    }

    fn circle(radius: f64, units: TemplateUnits) -> TemplateShape {
        TemplateShape::Circle { radius, units }
    }

    fn cone(range: f64, direction_degrees: f64, aperture_degrees: f64) -> TemplateShape {
        TemplateShape::Cone {
            range,
            units: TemplateUnits::ImagePixels,
            direction_degrees,
            aperture_degrees,
        }
    }

    fn close(left: f64, right: f64) {
        assert!((left - right).abs() < 1e-10, "{left} != {right}");
    }

    #[test]
    fn calibrated_circle_on_rectangular_map_has_equal_pixel_radii() {
        let mut map = map();
        map.calibration = Some(
            map_geometry::calibration_from_points(
                &map,
                &point(0.0, 0.0),
                &point(0.1, 0.0),
                10.0,
                "feet",
            )
            .unwrap(),
        );
        let origin = point(0.4, 0.6);
        let feet = geometry(&map, &origin, &circle(5.0, TemplateUnits::Feet)).unwrap();
        let metres = geometry(&map, &origin, &circle(1.524, TemplateUnits::Metres)).unwrap();
        close(feet.radial_image_pixels, 50.0);
        close(metres.radial_image_pixels, feet.radial_image_pixels);
        close(feet.origin_image_pixels.x, 400.0);
        close(feet.origin_image_pixels.y, 300.0);
        close(feet.normalized_radii.x, 0.05);
        close(feet.normalized_radii.y, 0.1);
        close(feet.bounds_normalized.min.x, 0.35);
        close(feet.bounds_normalized.max.y, 0.7);
        assert!(!feet.extends_outside_map);

        let retained = MapTemplate {
            id: "template".into(),
            origin,
            shape: circle(5.0, TemplateUnits::Feet),
        };
        map.calibration = Some(
            map_geometry::convert_calibration_units(map.calibration.as_ref().unwrap(), "metres")
                .unwrap(),
        );
        close(retained.geometry(&map).unwrap().radial_image_pixels, 50.0);
        map.calibration.as_mut().unwrap().pixels_per_unit *= 2.0;
        let recalibrated = retained.geometry(&map).unwrap();
        close(recalibrated.radial_image_pixels, 100.0);
        assert_eq!(retained.shape, circle(5.0, TemplateUnits::Feet));
        close(recalibrated.origin_normalized.x, 0.4);
        close(recalibrated.origin_normalized.y, 0.6);
    }

    #[test]
    fn circular_sector_wrap_and_cardinal_bounds_use_image_coordinates() {
        let map = map();
        let origin = point(0.5, 0.5);
        let east = geometry(&map, &origin, &cone(100.0, 0.0, 90.0)).unwrap();
        let TemplateOutline::Cone {
            start_degrees,
            sweep_degrees,
            arc_start_normalized,
            arc_end_normalized,
        } = east.outline
        else {
            panic!("expected sector");
        };
        assert_eq!(start_degrees, 315.0);
        assert_eq!(sweep_degrees, 90.0);
        close(arc_start_normalized.x, arc_end_normalized.x);
        assert!(arc_start_normalized.y < 0.5 && arc_end_normalized.y > 0.5);
        close(east.bounds_normalized.min.x, 0.5);
        close(east.bounds_normalized.max.x, 0.6); // cardinal +x
        close(east.bounds_normalized.min.y, 0.5 - 0.2 / 2.0_f64.sqrt());
        close(east.bounds_normalized.max.y, 0.5 + 0.2 / 2.0_f64.sqrt());

        let south = geometry(&map, &origin, &cone(100.0, 90.0, 180.0)).unwrap();
        close(south.bounds_normalized.min.y, 0.5);
        close(south.bounds_normalized.max.y, 0.7);
        close(south.bounds_normalized.min.x, 0.4);
        close(south.bounds_normalized.max.x, 0.6);
        let broad = geometry(&map, &origin, &cone(100.0, 180.0, 300.0)).unwrap();
        close(broad.bounds_normalized.min.x, 0.4);
        close(broad.bounds_normalized.max.y, 0.7);
        close(broad.bounds_normalized.min.y, 0.3);
        close(
            broad.bounds_normalized.max.x,
            0.5 + 0.1 * (30.0_f64.to_radians().cos()),
        );
    }

    #[test]
    fn edge_origin_preserves_unclipped_geometry_and_flags_extension() {
        let map = map();
        let origin = point(0.0, 0.0);
        let circle = geometry(&map, &origin, &circle(100.0, TemplateUnits::ImagePixels)).unwrap();
        assert!(circle.extends_outside_map);
        close(circle.bounds_normalized.min.x, -0.1);
        close(circle.bounds_normalized.min.y, -0.2);
        let inward = geometry(&map, &origin, &cone(100.0, 45.0, 90.0)).unwrap();
        assert!(!inward.extends_outside_map);
        assert_eq!(
            inward.bounds_normalized.min,
            GeometryPoint { x: 0.0, y: 0.0 }
        );
        let outward = geometry(&map, &origin, &cone(100.0, 225.0, 90.0)).unwrap();
        assert!(outward.extends_outside_map);
        close(outward.bounds_normalized.min.x, -0.1);
        close(outward.bounds_normalized.min.y, -0.2);
    }

    #[test]
    fn previews_snap_free_origin_once_and_token_snapshot_never_follows() {
        let mut map = map();
        map.grid.mode = "square".into();
        map.grid.size = 100.0;
        map.snap = true;
        let requested = TemplateOrigin::Point {
            point: point(0.12, 0.28),
            snap: None,
        };
        let shape = circle(100.0, TemplateUnits::ImagePixels);
        let first = preview(&map, &requested, &shape).unwrap();
        assert!(first.origin.snapped);
        close(first.origin.requested.x, 0.12);
        close(first.origin.effective.x, 0.1);
        close(first.origin.effective.y, 0.2);
        assert_eq!(
            first.geometry,
            preview(&map, &requested, &shape).unwrap().geometry
        );
        let retained = MapTemplate {
            id: "template".into(),
            origin: first.origin.effective.clone(),
            shape: shape.clone(),
        };
        assert_eq!(retained.geometry(&map).unwrap(), first.geometry);
        map.grid.size = 55.0;
        assert_eq!(retained.geometry(&map).unwrap(), first.geometry);

        let free = TemplateOrigin::Point {
            point: point(0.12, 0.28),
            snap: Some(false),
        };
        let unsnapped = preview(&map, &free, &shape).unwrap();
        assert!(!unsnapped.origin.snapped);
        close(unsnapped.origin.effective.x, 0.12);
        map.tokens.push(
            serde_json::from_value(json!({
                "id":"token","sourceKind":"npc","sourceId":"fixture",
                "x":0.123,"y":0.456
            }))
            .unwrap(),
        );
        let snapshot = TemplateOrigin::TokenSnapshot {
            token_id: "token".into(),
        };
        let from_token = preview(&map, &snapshot, &shape).unwrap();
        assert!(!from_token.origin.snapped);
        let fixed = MapTemplate {
            id: "snapshot".into(),
            origin: from_token.origin.effective,
            shape,
        };
        map.tokens[0].x = 0.75;
        close(fixed.geometry(&map).unwrap().origin_normalized.x, 0.123);
        map.tokens.clear();
        close(fixed.geometry(&map).unwrap().origin_normalized.y, 0.456);
        assert!(resolve_origin(&map, &snapshot).is_err());
    }

    #[test]
    fn invalid_lengths_angles_and_origins_fail_with_bounded_geometry() {
        let mut map = map();
        let origin = point(0.5, 0.5);
        assert!(geometry(&map, &origin, &circle(5.0, TemplateUnits::Feet)).is_err());
        for radius in [
            0.0,
            -1.0,
            f64::NAN,
            f64::INFINITY,
            f64::MAX,
            f64::MIN_POSITIVE,
        ] {
            assert!(geometry(&map, &origin, &circle(radius, TemplateUnits::ImagePixels)).is_err());
        }
        for direction in [-1.0, 360.0, f64::NAN, f64::INFINITY] {
            assert!(geometry(&map, &origin, &cone(100.0, direction, 90.0)).is_err());
        }
        for aperture in [
            0.0,
            360.0,
            f64::NAN,
            f64::INFINITY,
            MIN_APERTURE_DEGREES / 2.0,
        ] {
            assert!(geometry(&map, &origin, &cone(100.0, 45.0, aperture)).is_err());
        }
        assert!(geometry(&map, &point(-0.01, 0.5), &cone(100.0, 0.0, 90.0)).is_err());
        map.calibration = Some(super::super::MapCalibration {
            units: "feet".into(),
            pixels_per_unit: f64::MAX,
        });
        assert!(geometry(&map, &origin, &circle(5.0, TemplateUnits::Miles)).is_err());
        map.width = 0;
        assert!(geometry(&map, &origin, &circle(5.0, TemplateUnits::ImagePixels)).is_err());
        assert!(serde_json::from_value::<TemplateShape>(
            json!({"kind":"circle","radius":100,"units":"imagePixels","targets":[]})
        )
        .is_err());
        assert!(serde_json::from_value::<TemplateOrigin>(
            json!({"kind":"tokenSnapshot","tokenId":"fixture","snap":true})
        )
        .is_err());
    }

    #[test]
    fn retained_records_validate_deduplicate_and_serialize_strictly() {
        let map = map();
        let template = MapTemplate {
            id: "fixture".into(),
            origin: point(0.5, 0.5),
            shape: cone(100.0, 45.0, 90.0),
        };
        assert_eq!(
            serde_json::from_value::<MapTemplate>(serde_json::to_value(&template).unwrap())
                .unwrap(),
            template
        );
        assert!(validate_templates(&map, std::slice::from_ref(&template)).is_ok());
        assert!(validate_templates(&map, &[template.clone(), template.clone()]).is_err());
        let many: Vec<_> = (0..MAX_TEMPLATES_PER_MAP + 1)
            .map(|index| MapTemplate {
                id: index.to_string(),
                ..template.clone()
            })
            .collect();
        assert!(validate_templates(&map, &many[..MAX_TEMPLATES_PER_MAP]).is_ok());
        assert!(validate_templates(&map, &many).is_err());
    }
}
