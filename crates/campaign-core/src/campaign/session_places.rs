//! Session-owned planned places and explicitly recorded party visits.
//!
//! A planned pin refers to its current placement, while a recorded visit
//! retains the location ID resolved when the GM recorded (or explicitly
//! corrected) it. Neither storage validation nor inspection rewrites a
//! reference when a target is renamed, moved, relinked or removed.

use super::{Campaign, CampaignMap, Location, MapPin};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub(super) const MAX_VISITS: usize = 2048;
const MAX_NOTE_BYTES: usize = 4096;
const MAX_ID_BYTES: usize = 1024;

/// IDs are exact identities, not display strings. Existing map pins can
/// legitimately have authored whitespace in their IDs, so never trim them
/// before lookup; only reject whitespace-only IDs and unreasonable lengths.
fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= MAX_ID_BYTES
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SessionPinRef {
    pub map_id: String,
    pub pin_id: String,
}

impl SessionPinRef {
    fn validate(&self) -> Result<(), String> {
        if valid_id(&self.map_id) && valid_id(&self.pin_id) {
            Ok(())
        } else {
            Err("Session pin references need nonempty, bounded map and pin IDs.".into())
        }
    }

    fn map<'a>(&self, campaign: &'a Campaign) -> Option<&'a CampaignMap> {
        campaign.maps.iter().find(|map| map.id == self.map_id)
    }

    fn pin<'a>(&self, map: &'a CampaignMap) -> Option<&'a MapPin> {
        map.pins.iter().find(|pin| pin.id == self.pin_id)
    }

    fn resolve<'a>(&self, campaign: &'a Campaign) -> Option<(&'a CampaignMap, &'a MapPin)> {
        let map = self.map(campaign)?;
        Some((map, self.pin(map)?))
    }
}

/// Pin IDs are unique within a map, not necessarily throughout a campaign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum SessionPlaceRef {
    Location { location_id: String },
    Pin { map_id: String, pin_id: String },
}

impl SessionPlaceRef {
    pub(super) fn validate(&self) -> Result<(), String> {
        match self {
            Self::Location { location_id } if valid_id(location_id) => Ok(()),
            Self::Location { .. } => {
                Err("Session location references need a nonempty, bounded location ID.".into())
            }
            Self::Pin { map_id, pin_id } => SessionPinRef {
                map_id: map_id.clone(),
                pin_id: pin_id.clone(),
            }
            .validate(),
        }
    }

    pub(super) fn as_pin(&self) -> Option<SessionPinRef> {
        match self {
            Self::Location { .. } => None,
            Self::Pin { map_id, pin_id } => Some(SessionPinRef {
                map_id: map_id.clone(),
                pin_id: pin_id.clone(),
            }),
        }
    }

    /// Validate a newly authored place against the current campaign. Storage
    /// validation uses `validate` alone so deleted targets remain meaningful.
    pub(super) fn ensure_existing(&self, campaign: &Campaign) -> Result<String, PlaceError> {
        self.validate().map_err(PlaceError::Validation)?;
        match self {
            Self::Location { location_id } => {
                campaign
                    .record_lifecycle
                    .require_active(super::record_connections::RecordKind::Location, location_id)
                    .map_err(PlaceError::Validation)?;
                find_location(campaign, location_id)
                    .map(|location| location.id.clone())
                    .ok_or_else(|| PlaceError::NotFound("Session place location not found.".into()))
            }
            Self::Pin { map_id, pin_id } => {
                let reference = SessionPinRef {
                    map_id: map_id.clone(),
                    pin_id: pin_id.clone(),
                };
                campaign
                    .record_lifecycle
                    .require_active(super::record_connections::RecordKind::Map, map_id)
                    .map_err(PlaceError::Validation)?;
                let map = reference
                    .map(campaign)
                    .ok_or_else(|| PlaceError::NotFound("Session place map not found.".into()))?;
                let pin = reference.pin(map).ok_or_else(|| {
                    PlaceError::NotFound("Session place pin not found on this map.".into())
                })?;
                campaign
                    .record_lifecycle
                    .require_active(
                        super::record_connections::RecordKind::Location,
                        &pin.location_id,
                    )
                    .map_err(PlaceError::Validation)?;
                find_location(campaign, &pin.location_id)
                    .map(|location| location.id.clone())
                    .ok_or_else(|| {
                        PlaceError::NotFound("Session place pin location not found.".into())
                    })
            }
        }
    }

    /// A planned pin follows its exact composite identity. Current linked
    /// location is resolved on inspection rather than saved in the plan.
    pub(super) fn describe(&self, campaign: &Campaign) -> PlaceResolution {
        match self {
            Self::Location { location_id } => {
                let location = find_location(campaign, location_id);
                PlaceResolution {
                    place: self.clone(),
                    available: location.is_some(),
                    location_id: Some(location_id.clone()),
                    location_name: location.map(|location| location.name.clone()),
                    map_name: None,
                    pin_label: None,
                }
            }
            Self::Pin { map_id, pin_id } => {
                let reference = SessionPinRef {
                    map_id: map_id.clone(),
                    pin_id: pin_id.clone(),
                };
                let map = reference.map(campaign);
                let pin = map.and_then(|map| reference.pin(map));
                let location = pin.and_then(|pin| find_location(campaign, &pin.location_id));
                PlaceResolution {
                    place: self.clone(),
                    available: pin.is_some() && location.is_some(),
                    location_id: pin.map(|pin| pin.location_id.clone()),
                    location_name: location.map(|location| location.name.clone()),
                    map_name: map.map(|map| map.name.clone()),
                    pin_label: pin.map(|pin| pin.label.clone()),
                }
            }
        }
    }

    /// A location query matches direct authored location references (even
    /// unavailable ones) and plans for pins currently linked to that location.
    /// A pin query matches only the exact map/pin pair, never other placements.
    pub(super) fn matches_query(&self, campaign: &Campaign, query: &Self) -> bool {
        match query {
            Self::Location { location_id } => match self {
                Self::Location {
                    location_id: planned,
                } => planned == location_id,
                Self::Pin { .. } => self
                    .as_pin()
                    .and_then(|reference| reference.resolve(campaign))
                    .is_some_and(|(_, pin)| &pin.location_id == location_id),
            },
            Self::Pin { .. } => self == query,
        }
    }
}

/// A newly authored reference can fail validation or resolve to a missing
/// target. Keep those distinct when the RPC adapter builds structured errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PlaceError {
    Validation(String),
    NotFound(String),
}

/// Lightweight GM-only planned-place descriptor. `available` refers to the
/// target as a whole. A missing map/pin can still retain its authored identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PlaceResolution {
    pub place: SessionPlaceRef,
    pub available: bool,
    pub location_id: Option<String>,
    pub location_name: Option<String>,
    pub map_name: Option<String>,
    pub pin_label: Option<String>,
}

/// Session-owned ordered event. `pin` is optional historical provenance;
/// `location_id` is the location actually recorded and does not follow a
/// relinked pin. Repeated visits to the same place have distinct event IDs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SessionVisit {
    pub id: String,
    pub location_id: String,
    #[serde(default)]
    pub pin: Option<SessionPinRef>,
    #[serde(default)]
    pub note: String,
}

impl SessionVisit {
    /// The caller allocates a stable event ID and checks expected revision.
    /// This helper merely resolves and builds data without any mutation.
    pub(super) fn record(
        campaign: &Campaign,
        id: String,
        place: &SessionPlaceRef,
        note: String,
    ) -> Result<Self, PlaceError> {
        let visit = Self {
            id,
            location_id: place.ensure_existing(campaign)?,
            pin: place.as_pin(),
            note,
        };
        visit.validate().map_err(PlaceError::Validation)?;
        Ok(visit)
    }

    /// Update a note without re-resolving historical provenance. Supplying a
    /// target explicitly is a correction: it resolves against current records
    /// and may intentionally replace the recorded location or remove pin
    /// provenance. Nothing else (map, knowledge, plan, presenter) is edited.
    pub(super) fn updated(
        &self,
        campaign: &Campaign,
        place: Option<&SessionPlaceRef>,
        note: Option<String>,
    ) -> Result<Self, PlaceError> {
        let mut updated = self.clone();
        if let Some(place) = place {
            updated.location_id = place.ensure_existing(campaign)?;
            updated.pin = place.as_pin();
        }
        if let Some(note) = note {
            updated.note = note;
        }
        updated.validate().map_err(PlaceError::Validation)?;
        Ok(updated)
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        if !valid_id(&self.id) || !valid_id(&self.location_id) {
            return Err("Session visits need nonempty, bounded visit and location IDs.".into());
        }
        if self.note.len() > MAX_NOTE_BYTES {
            return Err(format!(
                "Session visit notes may contain at most {MAX_NOTE_BYTES} bytes."
            ));
        }
        if let Some(pin) = &self.pin {
            pin.validate()?;
        }
        Ok(())
    }

    /// Unlike planned pin queries, visits always match the location actually
    /// recorded, even if the original pin is missing or now links elsewhere.
    pub(super) fn matches_query(&self, query: &SessionPlaceRef) -> bool {
        match query {
            SessionPlaceRef::Location { location_id } => &self.location_id == location_id,
            SessionPlaceRef::Pin { map_id, pin_id } => self
                .pin
                .as_ref()
                .is_some_and(|pin| &pin.map_id == map_id && &pin.pin_id == pin_id),
        }
    }

    pub(super) fn describe(&self, campaign: &Campaign) -> VisitResolution {
        let location = find_location(campaign, &self.location_id);
        let pin = self.pin.as_ref().map(|pin| {
            let place = SessionPlaceRef::Pin {
                map_id: pin.map_id.clone(),
                pin_id: pin.pin_id.clone(),
            }
            .describe(campaign);
            VisitPinResolution {
                matches_recorded_location: place
                    .location_id
                    .as_ref()
                    .is_some_and(|id| id == &self.location_id),
                place,
            }
        });
        VisitResolution {
            visit: self.clone(),
            location_available: location.is_some(),
            location_name: location.map(|location| location.name.clone()),
            pin,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct VisitPinResolution {
    /// The provenance's current target, shown independently from the visit's
    /// recorded location. `false` includes both removed and relinked pins.
    pub matches_recorded_location: bool,
    pub place: PlaceResolution,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct VisitResolution {
    pub visit: SessionVisit,
    pub location_available: bool,
    pub location_name: Option<String>,
    pub pin: Option<VisitPinResolution>,
}

/// Validate the complete ordered visit vector without requiring that historic
/// references still exist. Vector position is the authoritative order, and
/// unlike general session links repeated visits to a place are allowed.
pub(super) fn validate_visits(visits: &[SessionVisit]) -> Result<(), String> {
    if visits.len() > MAX_VISITS {
        return Err(format!(
            "A session may contain at most {MAX_VISITS} recorded visits."
        ));
    }
    let mut ids = HashSet::new();
    for visit in visits {
        visit.validate()?;
        if !ids.insert(visit.id.as_str()) {
            return Err("Session visit IDs must be unique within the session.".into());
        }
    }
    Ok(())
}

fn find_location<'a>(campaign: &'a Campaign, id: &str) -> Option<&'a Location> {
    campaign.locations.iter().find(|location| location.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn campaign() -> Campaign {
        serde_json::from_value(json!({
            "format": "ttrpg-campaign", "schemaVersion": 1,
            "id": "places-test", "name": "Places",
            "createdAt": "2026-01-01", "updatedAt": "2026-01-01",
            "section": null, "sidebar": {"width": 256, "open": true}, "workspace": null,
            "npcs": [],
            "locations": [
                {"id": "harbor", "name": "Harbor", "image": null, "publicDescription": "", "gmNotes": "private"},
                {"id": "market", "name": "Market", "image": null, "publicDescription": "", "gmNotes": "private"}
            ],
            "maps": [
                {"id": "city", "name": "City", "kind": "City", "image": {"type": "img", "url": "data:image/png;base64,AA=="}, "width": 10, "height": 10,
                 "locationIds": [], "pins": [{"id": " pin ", "locationId": "harbor", "label": "Dock", "x": 0.2, "y": 0.5, "destinationMapId": null}], "party": null},
                {"id": "region", "name": "Region", "kind": "Region", "image": {"type": "img", "url": "data:image/png;base64,AA=="}, "width": 10, "height": 10,
                 "locationIds": [], "pins": [{"id": " pin ", "locationId": "market", "label": "Stalls", "x": 0.6, "y": 0.5, "destinationMapId": null}], "party": null}
            ]
        })).unwrap()
    }

    fn location(id: &str) -> SessionPlaceRef {
        SessionPlaceRef::Location {
            location_id: id.into(),
        }
    }

    fn pin(map: &str, id: &str) -> SessionPlaceRef {
        SessionPlaceRef::Pin {
            map_id: map.into(),
            pin_id: id.into(),
        }
    }

    #[test]
    fn exact_composite_pin_references_and_strict_wire_format() {
        let campaign = campaign();
        let city = pin("city", " pin ");
        assert_eq!(city.ensure_existing(&campaign).unwrap(), "harbor");
        assert_eq!(
            pin("region", " pin ").ensure_existing(&campaign).unwrap(),
            "market"
        );
        assert_eq!(city.describe(&campaign).pin_label.as_deref(), Some("Dock"));
        assert!(city.matches_query(&campaign, &location("harbor")));
        assert!(!city.matches_query(&campaign, &pin("region", " pin ")));
        assert!(!location("harbor").matches_query(&campaign, &city));
        assert!(matches!(
            pin("city", "pin").ensure_existing(&campaign),
            Err(PlaceError::NotFound(_))
        ));
        assert!(matches!(
            pin("city", "  ").ensure_existing(&campaign),
            Err(PlaceError::Validation(_))
        ));
        assert!(matches!(
            pin("missing", " pin ").ensure_existing(&campaign),
            Err(PlaceError::NotFound(_))
        ));
        assert!(matches!(
            location("missing").ensure_existing(&campaign),
            Err(PlaceError::NotFound(_))
        ));
        assert!(serde_json::from_value::<SessionPlaceRef>(
            json!({"kind":"pin", "mapId":"city", "pinId":" pin ", "locationId":"harbor"})
        )
        .is_err());
        assert!(serde_json::from_value::<SessionPlaceRef>(
            json!({"kind":"location", "locationId":"harbor", "pinId":"x"})
        )
        .is_err());
        assert_eq!(
            serde_json::to_value(&city).unwrap(),
            json!({"kind":"pin", "mapId":"city", "pinId":" pin "})
        );
    }

    #[test]
    fn planned_pin_follows_relinks_but_visit_retains_original_location() {
        let mut campaign = campaign();
        let plan = pin("city", " pin ");
        let visit = SessionVisit::record(
            &campaign,
            "visit-1".into(),
            &plan,
            "Went to the dock".into(),
        )
        .unwrap();
        assert_eq!(visit.location_id, "harbor");
        assert!(
            visit
                .describe(&campaign)
                .pin
                .unwrap()
                .matches_recorded_location
        );
        campaign.locations[0].name = "New Harbor".into();
        campaign.maps[0].pins[0].location_id = "market".into();
        campaign.maps[0].pins[0].label = "Relinked stalls".into();
        assert!(!plan.matches_query(&campaign, &location("harbor")));
        assert!(plan.matches_query(&campaign, &location("market")));
        assert!(visit.matches_query(&location("harbor")));
        assert!(!visit.matches_query(&location("market")));
        assert!(visit.matches_query(&plan));
        let descriptor = visit.describe(&campaign);
        assert_eq!(descriptor.location_name.as_deref(), Some("New Harbor"));
        let current_pin = descriptor.pin.unwrap();
        assert!(!current_pin.matches_recorded_location);
        assert_eq!(current_pin.place.location_id.as_deref(), Some("market"));
        assert_eq!(
            current_pin.place.pin_label.as_deref(),
            Some("Relinked stalls")
        );
        let note_only = visit
            .updated(&campaign, None, Some("Corrected note".into()))
            .unwrap();
        assert_eq!(note_only.location_id, "harbor");
        assert_eq!(note_only.pin, visit.pin);
        let correction = visit.updated(&campaign, Some(&plan), None).unwrap();
        assert_eq!(correction.id, visit.id);
        assert_eq!(correction.location_id, "market");
        assert_eq!(correction.note, visit.note);
        let direct = correction
            .updated(&campaign, Some(&location("market")), None)
            .unwrap();
        assert_eq!(direct.location_id, "market");
        assert_eq!(direct.pin, None);
    }

    #[test]
    fn unavailable_history_survives_without_copying_dossiers_or_inventing_locations() {
        let mut campaign = campaign();
        let plan = pin("city", " pin ");
        let visit = SessionVisit::record(
            &campaign,
            "visit-1".into(),
            &plan,
            "Private visit note".into(),
        )
        .unwrap();
        campaign.maps.remove(0);
        campaign.locations.remove(0);
        assert!(plan.validate().is_ok());
        assert!(validate_visits(std::slice::from_ref(&visit)).is_ok());
        let descriptor = visit.describe(&campaign);
        assert!(!descriptor.location_available);
        assert_eq!(descriptor.location_name, None);
        let source = descriptor.pin.unwrap();
        assert!(!source.matches_recorded_location);
        assert!(!source.place.available);
        assert_eq!(source.place.location_id, None);
        assert!(visit.matches_query(&plan));
        assert!(visit.matches_query(&location("harbor")));
        assert!(!plan.matches_query(&campaign, &location("harbor")));
        assert!(plan.matches_query(&campaign, &plan));
        assert!(location("harbor").matches_query(&campaign, &location("harbor")));
        let encoded = serde_json::to_value(&visit).unwrap();
        assert_eq!(
            serde_json::from_value::<SessionVisit>(encoded).unwrap(),
            visit
        );
        assert!(visit
            .updated(&campaign, None, Some("Updated historical note".into()))
            .is_ok());
        assert!(matches!(
            visit.updated(&campaign, Some(&plan), None),
            Err(PlaceError::NotFound(_))
        ));
    }

    #[test]
    fn repeated_visits_stay_ordered_and_bounds_reject_invalid_events() {
        let campaign = campaign();
        let place = location("harbor");
        let first =
            SessionVisit::record(&campaign, "first".into(), &place, "arrived".into()).unwrap();
        let second =
            SessionVisit::record(&campaign, "second".into(), &place, "returned".into()).unwrap();
        let visits = vec![first.clone(), second];
        validate_visits(&visits).unwrap();
        assert_eq!(
            visits
                .iter()
                .map(|visit| visit.id.as_str())
                .collect::<Vec<_>>(),
            vec!["first", "second"]
        );
        assert!(validate_visits(&[first.clone(), first.clone()]).is_err());
        assert!(validate_visits(&vec![first.clone(); MAX_VISITS + 1]).is_err());
        assert!(matches!(
            first.updated(&campaign, None, Some("x".repeat(MAX_NOTE_BYTES + 1))),
            Err(PlaceError::Validation(_))
        ));
        assert_eq!(first.updated(&campaign, None, None).unwrap(), first);
        assert!(matches!(
            SessionVisit::record(&campaign, " ".into(), &place, String::new()),
            Err(PlaceError::Validation(_))
        ));
    }
}
