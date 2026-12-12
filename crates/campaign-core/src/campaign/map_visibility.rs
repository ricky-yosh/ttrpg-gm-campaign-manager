//! GM-authored terrain reveal and placement visibility. This state is separate
//! from party knowledge, tactical snapping and presentation playback.
//!
//! A fixed normalized mask makes fog deterministic across renderer, zoom and
//! image dimensions. Defaults deliberately conceal everything; showing an
//! object does not reveal the terrain beneath it or its linked record.
use super::{assets, CampaignMap, MapPin, MapPoint, MapToken};
use base64::{engine::general_purpose::STANDARD, Engine};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
};

pub(super) const FOG_RESOLUTION: usize = 256;
const FOG_BYTES: usize = FOG_RESOLUTION * FOG_RESOLUTION / 8;
const MAX_STROKE_RECTS: usize = 128;
const MAX_PUBLIC_LABEL_CHARS: usize = 120;

/// Canonical, row-major, least-significant-bit first revealed terrain tiles.
/// All zeroes means fully concealed. Coordinates refer to the normalized map,
/// never to the current canvas camera or to the tactical distance grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct FogMask {
    revealed: String,
}

impl Default for FogMask {
    fn default() -> Self {
        Self {
            revealed: STANDARD.encode([0; FOG_BYTES]),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum FogMode {
    Reveal,
    Conceal,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct FogPoint {
    x: f64,
    y: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct FogRect {
    min: FogPoint,
    max: FogPoint,
}

impl FogRect {
    fn validate(&self) -> Result<(), String> {
        let coordinates = [self.min.x, self.min.y, self.max.x, self.max.y];
        if coordinates
            .iter()
            .any(|coordinate| !coordinate.is_finite() || !(0.0..=1.0).contains(coordinate))
            || self.min.x >= self.max.x
            || self.min.y >= self.max.y
        {
            return Err(
                "Fog rectangles require finite, ordered normalized coordinates and positive area."
                    .into(),
            );
        }
        Ok(())
    }

    /// Reveal only fully covered tiles; conceal every intersected tile. Thus a
    /// boundary stroke cannot accidentally expose adjacent concealed terrain.
    /// Exact tile-edge contact alone does not count as area intersection.
    fn tile_bounds(&self, mode: FogMode) -> (usize, usize, usize, usize) {
        let dimension = FOG_RESOLUTION as f64;
        let lower = |value: f64| match mode {
            FogMode::Reveal => value.ceil(),
            FogMode::Conceal => value.floor(),
        };
        let upper = |value: f64| match mode {
            FogMode::Reveal => value.floor(),
            FogMode::Conceal => value.ceil(),
        };
        (
            lower(self.min.x * dimension) as usize,
            lower(self.min.y * dimension) as usize,
            upper(self.max.x * dimension) as usize,
            upper(self.max.y * dimension) as usize,
        )
    }
}

/// Validated decoded mask, reusable for a projection of many markers and the
/// media redactor without decoding the stored JSON string at every point.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct FogTiles([u8; FOG_BYTES]);

impl FogTiles {
    pub(super) fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    fn revealed(&self, x: usize, y: usize) -> bool {
        let index = y * FOG_RESOLUTION + x;
        self.0[index / 8] & (1 << (index % 8)) != 0
    }

    fn set(&mut self, x: usize, y: usize, revealed: bool) {
        let index = y * FOG_RESOLUTION + x;
        let byte = &mut self.0[index / 8];
        let mask = 1 << (index % 8);
        if revealed {
            *byte |= mask;
        } else {
            *byte &= !mask;
        }
    }

    /// Normalized point membership is half-open except at the map's outer
    /// edge. Object anchors exactly on an interior fog edge require both
    /// adjacent tiles to be revealed, a conservative first-slice policy.
    /// This tests a point anchor, not the renderer's marker glyph footprint or
    /// media redactor's full source-pixel footprint: on a low-resolution map,
    /// an authorized anchor may be visible while its larger raster pixel is
    /// concealed because that pixel intersects an unrevealed tile.
    pub(super) fn contains_point(&self, x: f64, y: f64) -> bool {
        fn touching_axis(coordinate: f64) -> Option<(usize, usize)> {
            if !coordinate.is_finite() || !(0.0..=1.0).contains(&coordinate) {
                return None;
            }
            let scaled = coordinate * FOG_RESOLUTION as f64;
            let upper = (scaled.floor() as usize).min(FOG_RESOLUTION - 1);
            let lower = if scaled.fract() == 0.0 && scaled > 0.0 && scaled < FOG_RESOLUTION as f64 {
                upper - 1
            } else {
                upper
            };
            Some((lower, upper))
        }
        let Some((x0, x1)) = touching_axis(x) else {
            return false;
        };
        let Some((y0, y1)) = touching_axis(y) else {
            return false;
        };
        (y0..=y1).all(|y| (x0..=x1).all(|x| self.revealed(x, y)))
    }
}

impl FogMask {
    pub(super) fn tiles(&self) -> Result<FogTiles, String> {
        // Check the exact canonical length before decoding to bound allocation.
        if self.revealed.len() != FOG_BYTES.div_ceil(3) * 4 {
            return Err("Fog mask has the wrong encoded size.".into());
        }
        let bytes = STANDARD
            .decode(&self.revealed)
            .map_err(|_| "Fog mask is not canonical base64.".to_string())?;
        let bytes: [u8; FOG_BYTES] = bytes
            .try_into()
            .map_err(|_| "Fog mask has the wrong decoded size.".to_string())?;
        if STANDARD.encode(bytes) != self.revealed {
            return Err("Fog mask is not canonical base64.".into());
        }
        Ok(FogTiles(bytes))
    }

    /// One bounded stroke, all rectangles checked before anything changes.
    /// Returns true exactly when the accepted terrain mask changed.
    pub(super) fn paint(&mut self, mode: FogMode, rects: &[FogRect]) -> Result<bool, String> {
        if rects.is_empty() || rects.len() > MAX_STROKE_RECTS {
            return Err(format!(
                "A fog stroke needs 1–{MAX_STROKE_RECTS} rectangles."
            ));
        }
        for rect in rects {
            rect.validate()?;
        }
        let mut tiles = self.tiles()?;
        let original = tiles.clone();
        for rect in rects {
            let (x0, y0, x1, y1) = rect.tile_bounds(mode);
            for y in y0..y1 {
                for x in x0..x1 {
                    tiles.set(x, y, mode == FogMode::Reveal);
                }
            }
        }
        if tiles == original {
            return Ok(false);
        }
        self.revealed = STANDARD.encode(tiles.as_bytes());
        Ok(true)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MarkerVisibility {
    #[serde(default)]
    visible: bool,
    #[serde(default)]
    public_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum VisibilityTarget {
    Pin {
        #[serde(rename = "pinId")]
        pin_id: String,
    },
    Token {
        #[serde(rename = "tokenId")]
        token_id: String,
    },
    Party {},
}

/// A separate allowlist, never a serialization of MapPin, MapToken or a linked
/// source record. Public labels are independently GM-authored; a private label
/// or source name is never a fallback. Marker order follows the authored map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum PublicMarker {
    Pin {
        x: f64,
        y: f64,
        label: Option<String>,
    },
    Token {
        x: f64,
        y: f64,
        label: Option<String>,
    },
    Party {
        x: f64,
        y: f64,
    },
}

impl PublicMarker {
    pub(super) fn validate(&self) -> Result<(), String> {
        let (x, y, label) = match self {
            Self::Pin { x, y, label } | Self::Token { x, y, label } => (*x, *y, label.as_ref()),
            Self::Party { x, y } => (*x, *y, None),
        };
        if !x.is_finite()
            || !y.is_finite()
            || !(0.0..=1.0).contains(&x)
            || !(0.0..=1.0).contains(&y)
        {
            return Err("Player map marker is outside the normalized map.".into());
        }
        if normalize_public_text(label.cloned())?.as_ref() != label {
            return Err("Player map marker label is not canonical.".into());
        }
        Ok(())
    }
}

/// Verify equal art geometry, including the compatibility case where a legacy
/// snapshot carries hydrated data and the persisted map carries an asset URL.
pub(super) fn same_artwork(
    left: &CampaignMap,
    right: &CampaignMap,
    folder: Option<&Path>,
) -> Result<bool, String> {
    if left.width != right.width
        || left.height != right.height
        || left.image.kind != right.image.kind
    {
        return Ok(false);
    }
    if left.image.url == right.image.url {
        return Ok(true);
    }
    let Some(folder) = folder else {
        return Ok(false);
    };
    match (
        left.image.url.starts_with("data:"),
        right.image.url.starts_with("data:"),
    ) {
        (true, false) => {
            Ok(left.image.url.as_str() == assets::read_image_data_url(&right.image.url, folder)?)
        }
        (false, true) => {
            Ok(assets::read_image_data_url(&left.image.url, folder)? == right.image.url.as_str())
        }
        _ => Ok(false),
    }
}

/// Sparse explicit per-placement overrides. Missing entries always mean hidden.
/// Generic map updates must preserve these settings for unchanged placements,
/// not accept them as arbitrary replacement input.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct MapVisibility {
    #[serde(default)]
    pub(super) fog: FogMask,
    #[serde(default)]
    pins: BTreeMap<String, MarkerVisibility>,
    #[serde(default)]
    tokens: BTreeMap<String, MarkerVisibility>,
    #[serde(default)]
    party_visible: bool,
    #[serde(default)]
    public_title: Option<String>,
}

fn normalize_public_text(text: Option<String>) -> Result<Option<String>, String> {
    let Some(text) = text else {
        return Ok(None);
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_PUBLIC_LABEL_CHARS
        || trimmed
            .chars()
            .any(|character| character.is_control() || matches!(character, '\u{2028}' | '\u{2029}'))
    {
        return Err(format!(
            "Public map labels and titles must be single-line text of at most {MAX_PUBLIC_LABEL_CHARS} characters."
        ));
    }
    Ok(Some(trimmed.to_owned()))
}

pub(super) fn validate_public_title(title: &str) -> Result<(), String> {
    if normalize_public_text(Some(title.to_owned()))?.as_deref() != Some(title) {
        return Err("Player map title is not canonical.".into());
    }
    Ok(())
}

impl MapVisibility {
    /// Reject malformed persisted state, dangling overrides and noncanonical
    /// labels. New/legacy maps can use Default without revealing anything.
    pub(super) fn validate(
        &self,
        pins: &[MapPin],
        tokens: &[MapToken],
        party: Option<&MapPoint>,
    ) -> Result<(), String> {
        self.fog.tiles()?;
        if normalize_public_text(self.public_title.clone())? != self.public_title {
            return Err("Public map title is not canonical.".into());
        }
        let pin_ids: HashSet<&str> = pins.iter().map(|pin| pin.id.as_str()).collect();
        let token_ids: HashSet<&str> = tokens.iter().map(|token| token.id.as_str()).collect();
        for (overrides, known_ids) in [(&self.pins, pin_ids), (&self.tokens, token_ids)] {
            for (id, marker) in overrides {
                if !known_ids.contains(id.as_str()) {
                    return Err("Map visibility references a missing placement.".into());
                }
                if marker == &MarkerVisibility::default() {
                    return Err(
                        "Default hidden visibility must not have a redundant override.".into(),
                    );
                }
                if normalize_public_text(marker.public_label.clone())? != marker.public_label {
                    return Err("Public marker label is not canonical.".into());
                }
            }
        }
        if self.party_visible && party.is_none() {
            return Err("Party visibility requires a party marker.".into());
        }
        Ok(())
    }

    /// Return the explicit public title (or a neutral label), never a private
    /// map or location name. Title setting does not publish or reveal terrain.
    pub(super) fn title(&self) -> &str {
        self.public_title.as_deref().unwrap_or("Map")
    }

    pub(super) fn explicit_title(&self) -> Option<&str> {
        self.public_title.as_deref()
    }

    pub(super) fn pin_is_public(&self, pin: &MapPin) -> bool {
        self.pins
            .get(&pin.id)
            .is_some_and(|visibility| visibility.visible)
            && self
                .fog
                .tiles()
                .is_ok_and(|tiles| tiles.contains_point(pin.x, pin.y))
    }

    pub(super) fn set_title(&mut self, title: Option<String>) -> Result<bool, String> {
        let title = normalize_public_text(title)?;
        if self.public_title == title {
            return Ok(false);
        }
        self.public_title = title;
        Ok(true)
    }

    /// A full replacement of this placement's override. None clears its public
    /// label, including while hidden; callers can explicitly retain a label.
    pub(super) fn set_marker(
        &mut self,
        target: &VisibilityTarget,
        visible: bool,
        public_label: Option<String>,
        pins: &[MapPin],
        tokens: &[MapToken],
        party: Option<&MapPoint>,
    ) -> Result<bool, String> {
        let public_label = normalize_public_text(public_label)?;
        let (overrides, id) = match target {
            VisibilityTarget::Pin { pin_id } => {
                if !pins.iter().any(|pin| &pin.id == pin_id) {
                    return Err("Map pin not found.".into());
                }
                (&mut self.pins, pin_id)
            }
            VisibilityTarget::Token { token_id } => {
                if !tokens.iter().any(|token| &token.id == token_id) {
                    return Err("Map token not found.".into());
                }
                (&mut self.tokens, token_id)
            }
            VisibilityTarget::Party {} => {
                if party.is_none() {
                    return Err("Party marker not found.".into());
                }
                if public_label.is_some() {
                    return Err("The party marker uses a generic public identity.".into());
                }
                if self.party_visible == visible {
                    return Ok(false);
                }
                self.party_visible = visible;
                return Ok(true);
            }
        };
        let marker = MarkerVisibility {
            visible,
            public_label,
        };
        if marker == MarkerVisibility::default() {
            return Ok(overrides.remove(id).is_some());
        }
        if overrides.get(id) == Some(&marker) {
            return Ok(false);
        }
        overrides.insert(id.clone(), marker);
        Ok(true)
    }

    /// Preserve visibility across ordinary moves but discard it when a
    /// placement disappears or its identity/link changes. A reused ID cannot
    /// inherit the previously linked source's visibility or public label.
    pub(super) fn retain_unchanged_placements(
        &mut self,
        previous_pins: &[MapPin],
        current_pins: &[MapPin],
        previous_tokens: &[MapToken],
        current_tokens: &[MapToken],
        previous_party: Option<&MapPoint>,
        current_party: Option<&MapPoint>,
    ) {
        let prior_pins: HashMap<_, _> = previous_pins
            .iter()
            .map(|pin| (pin.id.as_str(), pin))
            .collect();
        let new_pins: HashMap<_, _> = current_pins
            .iter()
            .map(|pin| (pin.id.as_str(), pin))
            .collect();
        self.pins.retain(|id, _| {
            matches!((prior_pins.get(id.as_str()), new_pins.get(id.as_str())), (Some(old), Some(new))
                if old.location_id == new.location_id && old.destination_map_id == new.destination_map_id)
        });
        let prior_tokens: HashMap<_, _> = previous_tokens
            .iter()
            .map(|token| (token.id.as_str(), token))
            .collect();
        let new_tokens: HashMap<_, _> = current_tokens
            .iter()
            .map(|token| (token.id.as_str(), token))
            .collect();
        self.tokens.retain(|id, _| {
            matches!((prior_tokens.get(id.as_str()), new_tokens.get(id.as_str())), (Some(old), Some(new))
                if old.source_kind == new.source_kind && old.source_id == new.source_id)
        });
        if previous_party.is_none() || current_party.is_none() {
            self.party_visible = false;
        }
    }

    pub(super) fn forget_token(&mut self, token_id: &str) {
        self.tokens.remove(token_id);
    }

    /// A changed artwork/dimension mapping must not inherit old reveals or
    /// labels implicitly. Integration can require an explicit reset first.
    pub(super) fn is_default_hidden(&self) -> bool {
        *self == Self::default()
    }

    /// Both independent gates are required: deliberate placement visibility
    /// and revealed terrain at the placement anchor. No source record lookup.
    #[cfg(test)]
    pub(super) fn public_markers(
        &self,
        tiles: &FogTiles,
        pins: &[MapPin],
        tokens: &[MapToken],
        party: Option<&MapPoint>,
    ) -> Vec<PublicMarker> {
        let mut markers = Vec::new();
        self.visit_public_markers(tiles, pins, tokens, party, (|_| true, |_| true), |marker| {
            markers.push(marker);
            Ok(())
        })
        .expect("unbounded test collector cannot fail");
        markers
    }

    /// Lifecycle filtering narrows the existing explicit visibility + fog
    /// gates. The fallible visitor lets the Presenter stop at its byte budget
    /// without ever accumulating an unbounded marker vector.
    pub(super) fn visit_public_markers(
        &self,
        tiles: &FogTiles,
        pins: &[MapPin],
        tokens: &[MapToken],
        party: Option<&MapPoint>,
        filters: (impl Fn(&MapPin) -> bool, impl Fn(&MapToken) -> bool),
        mut push: impl FnMut(PublicMarker) -> Result<(), String>,
    ) -> Result<(), String> {
        let (include_pin, include_token) = filters;
        for pin in pins.iter().filter(|pin| include_pin(pin)) {
            if let Some(visibility) = self.pins.get(&pin.id) {
                if visibility.visible && tiles.contains_point(pin.x, pin.y) {
                    push(PublicMarker::Pin {
                        x: pin.x,
                        y: pin.y,
                        label: visibility.public_label.clone(),
                    })?;
                }
            }
        }
        for token in tokens.iter().filter(|token| include_token(token)) {
            if let Some(visibility) = self.tokens.get(&token.id) {
                if visibility.visible && tiles.contains_point(token.x, token.y) {
                    push(PublicMarker::Token {
                        x: token.x,
                        y: token.y,
                        label: visibility.public_label.clone(),
                    })?;
                }
            }
        }
        if self.party_visible {
            if let Some(party) = party {
                if tiles.contains_point(party.x, party.y) {
                    push(PublicMarker::Party {
                        x: party.x,
                        y: party.y,
                    })?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> FogRect {
        FogRect {
            min: FogPoint { x: x0, y: y0 },
            max: FogPoint { x: x1, y: y1 },
        }
    }

    fn pin(id: &str, x: f64) -> MapPin {
        MapPin {
            id: id.into(),
            x,
            y: 0.25,
            location_id: format!("PRIVATE_LOCATION_{id}"),
            label: format!("PRIVATE_LABEL_{id}"),
            destination_map_id: Some(format!("PRIVATE_DEST_{id}")),
        }
    }

    fn token(id: &str, x: f64) -> MapToken {
        MapToken {
            id: id.into(),
            source_kind: "creature".into(),
            source_id: format!("PRIVATE_SOURCE_{id}"),
            x,
            y: 0.25,
            anchor: "center".into(),
            footprint: 1,
        }
    }

    #[test]
    fn default_concealed_and_canonical_mask_round_trip() {
        let visibility: MapVisibility = serde_json::from_value(json!({})).unwrap();
        assert!(visibility.is_default_hidden());
        assert_eq!(visibility.title(), "Map");
        assert!(!visibility.fog.tiles().unwrap().contains_point(0.0, 0.0));
        let value = serde_json::to_value(&visibility).unwrap();
        assert_eq!(
            serde_json::from_value::<MapVisibility>(value).unwrap(),
            visibility
        );
        let malformed = FogMask {
            revealed: "AA==".into(),
        };
        assert!(malformed.tiles().is_err());
        let malformed = FogMask {
            revealed: "!".repeat(FOG_BYTES.div_ceil(3) * 4),
        };
        assert!(malformed.tiles().is_err());
    }

    #[test]
    fn bounded_stroke_rounds_reveal_inward_and_conceal_outward() {
        let mut fog = FogMask::default();
        let tile = 1.0 / FOG_RESOLUTION as f64;
        let partial = rect(tile / 2.0, 0.0, tile * 2.5, tile);
        assert!(fog
            .paint(FogMode::Reveal, std::slice::from_ref(&partial))
            .unwrap());
        assert!(!fog.paint(FogMode::Reveal, &[partial]).unwrap());
        let tiles = fog.tiles().unwrap();
        assert!(!tiles.revealed(0, 0));
        assert!(tiles.revealed(1, 0));
        assert!(!tiles.revealed(2, 0));
        assert!(tiles.contains_point(1.5 * tile, tile / 2.0));
        assert!(!tiles.contains_point(tile, tile / 2.0)); // fog boundary
        assert!(fog
            .paint(
                FogMode::Conceal,
                &[rect(tile * 1.25, 0.0, tile * 1.5, tile / 2.0)]
            )
            .unwrap());
        assert_eq!(fog, FogMask::default());
        assert!(!fog
            .paint(FogMode::Reveal, &[rect(0.0, 0.0, tile / 2.0, tile / 2.0)])
            .unwrap());
        assert!(fog
            .paint(FogMode::Reveal, &[rect(0.0, 0.0, 1.0, 1.0)])
            .unwrap());
        let tiles = fog.tiles().unwrap();
        assert!(tiles.contains_point(0.0, 0.0));
        assert!(tiles.contains_point(1.0, 1.0));
        assert!(tiles.contains_point(0.5, 0.5));
        assert!(!tiles.contains_point(1.00001, 0.0));
        assert!(!tiles.contains_point(f64::NAN, 0.0));
        assert!(fog
            .paint(FogMode::Conceal, &[rect(0.0, 0.0, 1.0, 1.0)])
            .unwrap());
        assert_eq!(fog, FogMask::default());
    }

    #[test]
    fn malformed_strokes_do_not_partially_mutate_fog() {
        let mut fog = FogMask::default();
        let good = rect(0.0, 0.0, 0.5, 0.5);
        for bad in [
            rect(-0.01, 0.0, 0.5, 0.5),
            rect(0.0, 0.0, 2.0, 0.5),
            rect(0.5, 0.0, 0.5, 0.5),
            rect(0.8, 0.0, 0.2, 0.5),
            rect(f64::NAN, 0.0, 0.5, 0.5),
        ] {
            assert!(fog.paint(FogMode::Reveal, &[good.clone(), bad]).is_err());
            assert_eq!(fog, FogMask::default());
        }
        assert!(fog.paint(FogMode::Reveal, &[]).is_err());
        assert!(fog
            .paint(FogMode::Reveal, &vec![good; MAX_STROKE_RECTS + 1])
            .is_err());
    }

    #[test]
    fn visibility_gates_are_independent_and_projection_has_no_private_fields() {
        let pins = vec![
            pin("PRIVATE_PIN_1", 0.25),
            pin("PRIVATE_PIN_2", 0.25),
            pin("PRIVATE_PIN_3", 0.75),
        ];
        let tokens = vec![
            token("PRIVATE_TOKEN_1", 0.25),
            token("PRIVATE_TOKEN_2", 0.25),
            token("PRIVATE_TOKEN_3", 0.75),
        ];
        let party = MapPoint { x: 0.25, y: 0.25 };
        let mut visibility = MapVisibility::default();
        visibility
            .fog
            .paint(FogMode::Reveal, &[rect(0.0, 0.0, 0.5, 1.0)])
            .unwrap();
        assert!(visibility
            .public_markers(
                &visibility.fog.tiles().unwrap(),
                &pins,
                &tokens,
                Some(&party)
            )
            .is_empty());
        for id in [&pins[0].id, &pins[2].id] {
            visibility
                .set_marker(
                    &VisibilityTarget::Pin { pin_id: id.clone() },
                    true,
                    Some("  Public door  ".into()),
                    &pins,
                    &tokens,
                    Some(&party),
                )
                .unwrap();
        }
        for id in [&tokens[0].id, &tokens[2].id] {
            visibility
                .set_marker(
                    &VisibilityTarget::Token {
                        token_id: id.clone(),
                    },
                    true,
                    None,
                    &pins,
                    &tokens,
                    Some(&party),
                )
                .unwrap();
        }
        visibility
            .set_marker(
                &VisibilityTarget::Party {},
                true,
                None,
                &pins,
                &tokens,
                Some(&party),
            )
            .unwrap();
        assert!(!visibility
            .set_marker(
                &VisibilityTarget::Party {},
                true,
                None,
                &pins,
                &tokens,
                Some(&party)
            )
            .unwrap());
        visibility.validate(&pins, &tokens, Some(&party)).unwrap();
        let markers = visibility.public_markers(
            &visibility.fog.tiles().unwrap(),
            &pins,
            &tokens,
            Some(&party),
        );
        let output = serde_json::to_value(&markers).unwrap();
        assert_eq!(
            output,
            json!([
                {"kind":"pin","x":0.25,"y":0.25,"label":"Public door"},
                {"kind":"token","x":0.25,"y":0.25,"label":null},
                {"kind":"party","x":0.25,"y":0.25}
            ])
        );
        assert!(!output.to_string().contains("PRIVATE_"));
        visibility
            .fog
            .paint(FogMode::Conceal, &[rect(0.0, 0.0, 1.0, 1.0)])
            .unwrap();
        assert!(visibility
            .public_markers(
                &visibility.fog.tiles().unwrap(),
                &pins,
                &tokens,
                Some(&party)
            )
            .is_empty());
        visibility
            .fog
            .paint(FogMode::Reveal, &[rect(0.0, 0.0, 1.0, 1.0)])
            .unwrap();
        assert_eq!(
            visibility
                .public_markers(
                    &visibility.fog.tiles().unwrap(),
                    &pins,
                    &tokens,
                    Some(&party)
                )
                .len(),
            5
        );
    }

    #[test]
    fn placement_replacement_does_not_inherit_reveal() {
        let pins = vec![pin("pin", 0.25)];
        let tokens = vec![token("token", 0.25)];
        let party = MapPoint { x: 0.25, y: 0.25 };
        let mut visibility = MapVisibility::default();
        visibility
            .set_marker(
                &VisibilityTarget::Pin {
                    pin_id: "pin".into(),
                },
                true,
                Some("Door".into()),
                &pins,
                &tokens,
                Some(&party),
            )
            .unwrap();
        visibility
            .set_marker(
                &VisibilityTarget::Token {
                    token_id: "token".into(),
                },
                true,
                None,
                &pins,
                &tokens,
                Some(&party),
            )
            .unwrap();
        visibility
            .set_marker(
                &VisibilityTarget::Party {},
                true,
                None,
                &pins,
                &tokens,
                Some(&party),
            )
            .unwrap();
        let before = visibility.clone();
        let mut moved_pins = pins.clone();
        moved_pins[0].x = 0.75;
        let mut moved_tokens = tokens.clone();
        moved_tokens[0].x = 0.75;
        visibility.retain_unchanged_placements(
            &pins,
            &moved_pins,
            &tokens,
            &moved_tokens,
            Some(&party),
            Some(&party),
        );
        assert_eq!(visibility, before);
        moved_pins[0].location_id = "different".into();
        moved_tokens[0].source_id = "different".into();
        visibility.retain_unchanged_placements(
            &pins,
            &moved_pins,
            &tokens,
            &moved_tokens,
            Some(&party),
            None,
        );
        assert_eq!(visibility, MapVisibility::default());
        visibility
            .set_marker(
                &VisibilityTarget::Token {
                    token_id: "token".into(),
                },
                true,
                None,
                &pins,
                &tokens,
                None,
            )
            .unwrap();
        visibility.forget_token("token");
        assert!(visibility.is_default_hidden());
    }

    #[test]
    fn invalid_visibility_targets_and_labels_leave_state_unchanged() {
        let pins = vec![pin("pin", 0.25)];
        let mut visibility = MapVisibility::default();
        assert!(visibility
            .set_marker(
                &VisibilityTarget::Pin {
                    pin_id: "missing".into()
                },
                true,
                None,
                &pins,
                &[],
                None
            )
            .is_err());
        assert!(visibility
            .set_marker(
                &VisibilityTarget::Pin {
                    pin_id: "pin".into()
                },
                true,
                Some("x\ny".into()),
                &pins,
                &[],
                None
            )
            .is_err());
        assert!(visibility
            .set_marker(&VisibilityTarget::Party {}, true, None, &pins, &[], None)
            .is_err());
        assert!(visibility
            .set_title(Some("x".repeat(MAX_PUBLIC_LABEL_CHARS + 1)))
            .is_err());
        for separator in ['\u{2028}', '\u{2029}'] {
            assert!(visibility
                .set_title(Some(format!("x{separator}y")))
                .is_err());
        }
        assert_eq!(visibility, MapVisibility::default());
        assert!(visibility
            .set_title(Some("  Public title  ".into()))
            .unwrap());
        assert!(!visibility.set_title(Some("Public title".into())).unwrap());
        assert_eq!(visibility.title(), "Public title");
        visibility
            .set_marker(
                &VisibilityTarget::Pin {
                    pin_id: "pin".into(),
                },
                true,
                None,
                &pins,
                &[],
                None,
            )
            .unwrap();
        assert!(visibility.validate(&[], &[], None).is_err());
        assert!(serde_json::from_value::<VisibilityTarget>(
            json!({"kind":"party","includePrivate":true})
        )
        .is_err());
    }
}
