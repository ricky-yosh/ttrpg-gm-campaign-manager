//! Bounded GM-only summary for the exact active Location pin selected on a map.
//! This reads accepted overview metadata only; it does not fetch, publish, or
//! change any campaign or Presenter state.

use std::collections::HashSet;

use crate::{
    client::CampaignOverview,
    map_authoring::{EditIdentity, Pin},
};

const MAX_REGISTRY: usize = 4096;
const MAX_CHILDREN: usize = 8;
const MAX_LABEL_BYTES: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Preview {
    pub(crate) location_name: String,
    pub(crate) parent_name: Option<String>,
    pub(crate) child_names: Vec<String>,
    pub(crate) more_children: usize,
}

fn bounded_label(value: &str) -> String {
    let mut bounded = String::with_capacity(MAX_LABEL_BYTES);
    let mut truncated = false;
    for character in value.chars() {
        let character = if character.is_control() {
            ' '
        } else {
            character
        };
        if bounded.len() + character.len_utf8() > MAX_LABEL_BYTES {
            truncated = true;
            break;
        }
        bounded.push(character);
    }
    if truncated {
        while bounded.len() + '…'.len_utf8() > MAX_LABEL_BYTES {
            bounded.pop();
        }
        bounded.push('…');
    }
    bounded
}

/// Resolve a preview only when the selected pin still matches the exact
/// accepted map entry and its active Location target in the current revision.
pub(crate) fn resolve(
    campaign: &CampaignOverview,
    current_revision: u64,
    identity: &EditIdentity,
    selected_pin: &Pin,
) -> Result<Preview, String> {
    if campaign.id != identity.campaign_id
        || identity.expected_revision != current_revision
        || identity.map_id.trim().is_empty()
        || selected_pin.id.trim().is_empty()
        || selected_pin.location_id.trim().is_empty()
        || campaign.maps.len() > MAX_REGISTRY
        || campaign.locations.len() > MAX_REGISTRY
    {
        return Err("Selected map location is stale or unavailable.".into());
    }
    let archived_ids = campaign
        .archived_ids(MAX_REGISTRY)
        .ok_or("Selected map location is stale or unavailable.")?;
    if archived_ids.contains(&("map", identity.map_id.as_str())) {
        return Err("Selected map location is stale or unavailable.".into());
    }
    let mut maps = campaign.maps.iter().filter(|map| map.id == identity.map_id);
    let map = maps
        .next()
        .ok_or("Selected map location is stale or unavailable.")?;
    if maps.next().is_some() {
        return Err("Selected map location is ambiguous.".into());
    }
    if map.pins.len() > MAX_REGISTRY {
        return Err("Selected map location is stale or unavailable.".into());
    }
    let mut pins = map.pins.iter().filter(|pin| pin.id == selected_pin.id);
    let pin = pins
        .next()
        .ok_or("Selected map location is stale or unavailable.")?;
    if pins.next().is_some() || pin.location_id != selected_pin.location_id {
        return Err("Selected map location is stale or unavailable.".into());
    }
    if archived_ids.contains(&("location", pin.location_id.as_str())) {
        return Err("Selected map location is archived or unavailable.".into());
    }
    let mut locations = campaign
        .locations
        .iter()
        .filter(|item| item.id == pin.location_id);
    let location = locations
        .next()
        .ok_or("Selected map location is archived or unavailable.")?;
    if locations.next().is_some() || location.name.trim().is_empty() {
        return Err("Selected map location is ambiguous or unavailable.".into());
    }

    let parent_name = match location.parent_id.as_deref() {
        None => None,
        Some(parent_id) => {
            if parent_id == pin.location_id {
                return Err("Selected map location has a self-referencing parent.".into());
            }
            if archived_ids.contains(&("location", parent_id)) {
                return Err("Selected map location has an unavailable parent.".into());
            }
            let mut parents = campaign
                .locations
                .iter()
                .filter(|item| item.id == parent_id);
            let parent = parents
                .next()
                .ok_or("Selected map location has an unavailable parent.")?;
            if parents.next().is_some() {
                return Err("Selected map location has an ambiguous parent.".into());
            }
            Some(bounded_label(&parent.name))
        }
    };

    let mut child_names = Vec::with_capacity(MAX_CHILDREN);
    let mut child_ids = HashSet::with_capacity(MAX_REGISTRY.min(campaign.locations.len()));
    let mut more_children = 0;
    for child in campaign
        .locations
        .iter()
        .filter(|item| item.parent_id.as_deref() == Some(pin.location_id.as_str()))
    {
        if archived_ids.contains(&("location", child.id.as_str())) {
            continue;
        }
        if child.id == pin.location_id {
            return Err("Selected map location has a self-referencing child.".into());
        }
        if child.id.trim().is_empty() || !child_ids.insert(child.id.as_str()) {
            return Err("Selected map location has ambiguous children.".into());
        }
        if child_names.len() < MAX_CHILDREN {
            child_names.push(bounded_label(&child.name));
        } else {
            more_children += 1;
        }
    }
    Ok(Preview {
        location_name: bounded_label(&location.name),
        parent_name,
        child_names,
        more_children,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::CampaignOverview;
    use serde_json::json;

    fn fixture_with_archive_extras(extra_archives: usize) -> CampaignOverview {
        let mut value = json!({
            "id":"campaign-a","name":"Synthetic",
            "npcs":[],
            "locations":[
                {"id":"parent","name":"Old Quay","parentId":null},
                {"id":"selected","name":"Harbor","parentId":"parent"},
                {"id":"same-name-other-id","name":"Harbor","parentId":null},
                {"id":"child","name":"Pier","parentId":"selected"},
                {"id":"archived-child","name":"Ruined pier","parentId":"selected"},
                {"id":"archived-target","name":"Buried harbor","parentId":null}
            ],
            "recordLifecycle":{"archived":[
                {"kind":"location","id":"archived-child"},
                {"kind":"location","id":"archived-target"}
            ]},
            "maps":[{"id":"map-a","name":"Map A","locationIds":[],"pins":[
                {"id":"pin-a","label":"private label","locationId":"selected"},
                {"id":"pin-b","label":"private label","locationId":"same-name-other-id"},
                {"id":"pin-archived","label":"private archived pin label","locationId":"archived-target"}
            ]}]
        });
        let archived = value["recordLifecycle"]["archived"].as_array_mut().unwrap();
        for index in 0..extra_archives {
            archived.push(json!({"kind":"npc","id":format!("archived-{index}")}));
        }
        serde_json::from_value(value).unwrap()
    }
    fn fixture() -> CampaignOverview {
        fixture_with_archive_extras(0)
    }
    fn pin(id: &str, location_id: &str) -> Pin {
        Pin {
            id: id.into(),
            x: 0.5,
            y: 0.5,
            location_id: location_id.into(),
            label: "private label must not be returned".into(),
            destination_map_id: None,
        }
    }
    fn identity(revision: u64) -> EditIdentity {
        EditIdentity {
            campaign_id: "campaign-a".into(),
            map_id: "map-a".into(),
            expected_revision: revision,
            draft_epoch: 1,
        }
    }

    #[test]
    fn selected_pin_resolves_exact_duplicate_named_active_location_and_bounded_children() {
        let result = resolve(&fixture(), 5, &identity(5), &pin("pin-a", "selected")).unwrap();
        assert_eq!(result.location_name, "Harbor");
        assert_eq!(result.parent_name.as_deref(), Some("Old Quay"));
        assert_eq!(result.child_names, vec!["Pier".to_owned()]);
        assert_eq!(result.more_children, 0);
        assert!(!format!("{result:?}").contains("private label"));

        let other = resolve(
            &fixture(),
            5,
            &identity(5),
            &pin("pin-b", "same-name-other-id"),
        )
        .unwrap();
        assert_eq!(other.location_name, "Harbor");
        assert_eq!(other.parent_name, None);
        assert!(other.child_names.is_empty());
    }

    #[test]
    fn selected_pin_preview_fails_closed_for_stale_archived_or_mismatched_scope() {
        let campaign = fixture();
        let valid_identity = identity(5);
        assert!(resolve(&campaign, 6, &valid_identity, &pin("pin-a", "selected")).is_err());
        assert!(resolve(&campaign, 5, &valid_identity, &pin("missing", "selected")).is_err());
        assert!(
            resolve(
                &campaign,
                5,
                &valid_identity,
                &pin("pin-a", "same-name-other-id")
            )
            .is_err()
        );
        assert!(
            resolve(
                &campaign,
                5,
                &valid_identity,
                &pin("pin-archived", "archived-target")
            )
            .is_err()
        );
        let mut other_campaign = valid_identity.clone();
        other_campaign.campaign_id = "campaign-b".into();
        assert!(resolve(&campaign, 5, &other_campaign, &pin("pin-a", "selected")).is_err());
        let mut other_map = valid_identity;
        other_map.map_id = "map-b".into();
        assert!(resolve(&campaign, 5, &other_map, &pin("pin-a", "selected")).is_err());
        assert!(
            resolve(
                &fixture_with_archive_extras(MAX_REGISTRY),
                5,
                &identity(5),
                &pin("pin-a", "selected")
            )
            .is_err()
        );
    }

    #[test]
    fn selected_pin_preview_rejects_missing_target_or_parent() {
        let mut campaign = fixture();
        campaign
            .locations
            .retain(|location| location.id != "selected");
        assert!(resolve(&campaign, 5, &identity(5), &pin("pin-a", "selected")).is_err());

        let mut campaign = fixture();
        campaign
            .locations
            .retain(|location| location.id != "parent");
        assert!(resolve(&campaign, 5, &identity(5), &pin("pin-a", "selected")).is_err());
    }

    #[test]
    fn selected_pin_preview_rejects_ambiguous_duplicate_map_pin_and_target_ids() {
        let mut campaign = fixture();
        let duplicate_map = campaign.maps[0].clone();
        campaign.maps.push(duplicate_map);
        assert!(resolve(&campaign, 5, &identity(5), &pin("pin-a", "selected")).is_err());
        let mut campaign = fixture();
        let duplicate_pin = campaign.maps[0].pins[0].clone();
        campaign.maps[0].pins.push(duplicate_pin);
        assert!(resolve(&campaign, 5, &identity(5), &pin("pin-a", "selected")).is_err());
        let mut campaign = fixture();
        let duplicate_location = campaign.locations[1].clone();
        campaign.locations.push(duplicate_location);
        assert!(resolve(&campaign, 5, &identity(5), &pin("pin-a", "selected")).is_err());
    }

    #[test]
    fn selected_location_preview_bounds_utf8_labels_including_ellipsis() {
        let label = bounded_label(&format!("{}é", "x".repeat(300)));
        assert!(label.len() <= MAX_LABEL_BYTES);
        assert!(label.ends_with('…'));
        assert!(bounded_label(&"x".repeat(256)).len() <= 256);
        assert_eq!(bounded_label(&"x".repeat(254)).len(), 254);
    }

    #[test]
    fn selected_location_preview_rejects_self_parent_relationship() {
        let mut campaign = fixture();
        campaign.locations[1].parent_id = Some("selected".into());
        assert!(resolve(&campaign, 5, &identity(5), &pin("pin-a", "selected")).is_err());
    }

    #[test]
    fn selected_location_preview_rejects_duplicate_child_ids() {
        let mut campaign = fixture();
        let duplicate_child = campaign.locations[3].clone();
        campaign.locations.push(duplicate_child);
        assert!(resolve(&campaign, 5, &identity(5), &pin("pin-a", "selected")).is_err());
    }

    #[test]
    fn selected_location_preview_limits_child_labels_and_count() {
        let mut campaign = fixture();
        for i in 0..10 {
            campaign.locations.push(
                serde_json::from_value(json!({
                    "id":format!("child-{i}"),"name":format!("Child {i}"),"parentId":"selected"
                }))
                .unwrap(),
            );
        }
        let result = resolve(&campaign, 5, &identity(5), &pin("pin-a", "selected")).unwrap();
        assert_eq!(result.child_names.len(), MAX_CHILDREN);
        assert_eq!(result.more_children, 3); // 11 active child links total.
    }
}
