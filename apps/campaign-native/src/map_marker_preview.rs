//! Read-only private metadata for the exact selected fictional map marker.
//! No artwork bytes, new host calls, geometry authoring, source-link actions
//! or public projection. The canvas keeps its existing generic position view.

use crate::{
    client::CampaignOverview, creature_catalog_view::MarkerIdentity, map_authoring::EditIdentity,
    map_canvas::AnchorKind, maps::ActiveMap,
};

const MAX_REGISTRY: usize = 16_384;
const MAX_ID_BYTES: usize = 1024;
const MAX_LABEL_BYTES: usize = 256;
const UNAVAILABLE: &str = "Selected marker inspection is unavailable.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Active,
    Archived,
    Unavailable,
}

impl Status {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Active => "Active source",
            Self::Archived => "Archived source · historical link retained",
            Self::Unavailable => "Unavailable source · historical link retained",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Definition {
    pub(crate) id: String,
    pub(crate) name: Option<String>,
    pub(crate) status: Status,
    pub(crate) source_version: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Preview {
    pub(crate) placement_id: String,
    pub(crate) source_kind: &'static str,
    pub(crate) source_id: String,
    pub(crate) source_name: Option<String>,
    pub(crate) source_status: Status,
    pub(crate) has_artwork: Option<bool>,
    pub(crate) definition: Option<Definition>,
}

fn valid_id(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= MAX_ID_BYTES
}

fn bounded_label(value: &str) -> String {
    let mut out = String::with_capacity(MAX_LABEL_BYTES);
    for ch in value.chars() {
        let ch = if ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}') {
            ' '
        } else {
            ch
        };
        if out.len() + ch.len_utf8() > MAX_LABEL_BYTES {
            while out.len() + '…'.len_utf8() > MAX_LABEL_BYTES {
                out.pop();
            }
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn unique<'a, T: 'a>(mut records: impl Iterator<Item = &'a T>) -> Result<Option<&'a T>, String> {
    let first = records.next();
    if records.next().is_some() {
        return Err(UNAVAILABLE.into());
    }
    Ok(first)
}

fn no_definition(marker: &MarkerIdentity) -> bool {
    marker.definition_id.is_none()
        && marker.definition_name.is_none()
        && marker.definition_available.is_none()
        && marker.source_version.is_none()
}

fn checked_name(
    available: bool,
    advertised: Option<&str>,
    accepted: Option<&str>,
) -> Result<Option<String>, String> {
    if available != accepted.is_some()
        || advertised != accepted
        || accepted.is_some_and(|name| name.trim().is_empty())
    {
        return Err(UNAVAILABLE.into());
    }
    Ok(accepted.map(bounded_label))
}

fn record_status(name: &Option<String>, archived: bool) -> Status {
    if name.is_none() {
        Status::Unavailable
    } else if archived {
        Status::Archived
    } else {
        Status::Active
    }
}

pub(crate) fn resolve(
    campaign: &CampaignOverview,
    revision: u64,
    identity: &EditIdentity,
    active: &ActiveMap,
) -> Result<Preview, String> {
    if campaign.id != identity.campaign_id
        || revision != identity.expected_revision
        || active.record.id != identity.map_id
        || active.canvas.scene().revision() != revision
        || active.canvas.scene().map_id() != identity.map_id
        || active.raw_record["id"].as_str() != Some(identity.map_id.as_str())
        || [
            campaign.maps.len(),
            campaign.npcs.len(),
            campaign.creature_instances.len(),
            campaign.creature_definitions.len(),
            active.tokens.len(),
        ]
        .into_iter()
        .any(|count| count > MAX_REGISTRY)
    {
        return Err(UNAVAILABLE.into());
    }
    let archive = campaign.archived_ids(MAX_REGISTRY).ok_or(UNAVAILABLE)?;
    if archive.contains(&("map", identity.map_id.as_str())) {
        return Err(UNAVAILABLE.into());
    }
    let map =
        unique(campaign.maps.iter().filter(|m| m.id == identity.map_id))?.ok_or(UNAVAILABLE)?;
    if map.name != active.record.name {
        return Err(UNAVAILABLE.into());
    }

    let key = active
        .selected_key()
        .filter(|key| key.kind == AnchorKind::Token && valid_id(&key.id))
        .ok_or(UNAVAILABLE)?;
    let token =
        unique(active.tokens.iter().filter(|token| token.id == key.id))?.ok_or(UNAVAILABLE)?;
    let marker = token.inspection.as_ref().ok_or(UNAVAILABLE)?;
    let raw = active.raw_record["tokens"].as_array().ok_or(UNAVAILABLE)?;
    if raw.len() != active.tokens.len() || raw.len() > MAX_REGISTRY {
        return Err(UNAVAILABLE.into());
    }
    let placement = unique(
        raw.iter()
            .filter(|raw| raw["id"].as_str() == Some(key.id.as_str())),
    )?
    .ok_or(UNAVAILABLE)?;
    if marker.id != key.id
        || marker.map_id != identity.map_id
        || !valid_id(&marker.source_id)
        || !marker.matches_raw_placement(placement)
        || active
            .canvas
            .scene()
            .anchors()
            .iter()
            .find(|anchor| &anchor.key == key)
            .is_none_or(|anchor| anchor.point.x != marker.x || anchor.point.y != marker.y)
    {
        return Err(UNAVAILABLE.into());
    }

    // Exact identity joins, never names-as-keys, and no implicit link action.
    let (source_kind, source_name, source_status, definition) = match marker.source_kind.as_str() {
        "npc" => {
            if !no_definition(marker) {
                return Err(UNAVAILABLE.into());
            }
            let npc = unique(campaign.npcs.iter().filter(|r| r.id == marker.source_id))?;
            let name = checked_name(
                marker.available,
                marker.name.as_deref(),
                npc.map(|npc| npc.name.as_str()),
            )?;
            // The accepted NPC overview already has this field. Check
            // presence only; never read, decode or return its artwork bytes.
            let artwork = match npc {
                Some(npc) => !npc
                    .presentation
                    .get("statblock")
                    .and_then(|statblock| statblock.get("tokenImage"))
                    .ok_or(UNAVAILABLE)?
                    .is_null(),
                None => false,
            };
            if artwork != marker.has_artwork {
                return Err(UNAVAILABLE.into());
            }
            let status =
                record_status(&name, archive.contains(&("npc", marker.source_id.as_str())));
            ("NPC", name, status, None)
        }
        "creature" => {
            let instance = unique(
                campaign
                    .creature_instances
                    .iter()
                    .filter(|r| r.id == marker.source_id),
            )?;
            let name = checked_name(
                marker.available,
                marker.name.as_deref(),
                instance.map(|r| r.name.as_str()),
            )?;
            let status = record_status(
                &name,
                archive.contains(&("creatureInstance", marker.source_id.as_str())),
            );
            let definition = if instance.is_some() {
                // The compact instance registry has identity/name only.
                // Provenance is from its exact same-revision token receipt;
                // cross-check the referenced definition in the registry.
                let id = marker
                    .definition_id
                    .as_deref()
                    .filter(|id| valid_id(id))
                    .ok_or(UNAVAILABLE)?;
                let source_version = marker
                    .source_version
                    .as_deref()
                    .filter(|value| valid_id(value))
                    .ok_or(UNAVAILABLE)?;
                let accepted = unique(campaign.creature_definitions.iter().filter(|r| r.id == id))?;
                let name = checked_name(
                    marker.definition_available.ok_or(UNAVAILABLE)?,
                    marker.definition_name.as_deref(),
                    accepted.map(|r| r.name.as_str()),
                )?;
                let status = record_status(&name, archive.contains(&("creatureDefinition", id)));
                Some(Definition {
                    id: bounded_label(id),
                    name,
                    status,
                    source_version: bounded_label(source_version),
                })
            } else {
                if !no_definition(marker) || marker.has_artwork {
                    return Err(UNAVAILABLE.into());
                }
                None
            };
            ("Creature", name, status, definition)
        }
        _ => return Err(UNAVAILABLE.into()),
    };
    Ok(Preview {
        placement_id: bounded_label(&marker.id),
        source_kind,
        source_id: bounded_label(&marker.source_id),
        source_name,
        source_status,
        has_artwork: (source_status == Status::Active).then_some(marker.has_artwork),
        definition,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        map_canvas::{Point, PointerMode, Viewport},
        maps::{MapResponse, TokenList},
    };
    use serde_json::{Value, json};

    fn campaign() -> CampaignOverview {
        serde_json::from_value(json!({
            "id":"campaign", "name":"Synthetic artwork",
            "npcs":[
                {"id":"guide-a","name":"Same guide","notes":[],"presentation":{"statblock":{"tokenImage":{"type":"img","url":"PRIVATE_ART_BYTES_NOT_INSPECTED"}}}},
                {"id":"guide-b","name":"Same guide","notes":[],"presentation":{"statblock":{"tokenImage":null}}}
            ],
            "maps":[{"id":"map","name":"Paper artwork"}],
            "creatureInstances":[{"id":"paper-owl","name":"Paper owl"}],
            "creatureDefinitions":[{"id":"paper-source","name":"Paper source"}],
            "recordLifecycle":{"archived":[
                {"kind":"npc","id":"guide-b"},
                {"kind":"creatureDefinition","id":"paper-source"}
            ]}
        }))
        .unwrap()
    }

    fn identity() -> EditIdentity {
        EditIdentity {
            campaign_id: "campaign".into(),
            map_id: "map".into(),
            expected_revision: 7,
            draft_epoch: 1,
        }
    }

    fn placement(id: &str, kind: &str, source: &str, x: f64) -> Value {
        json!({"id":id,"sourceKind":kind,"sourceId":source,"x":x,"y":0.5,"anchor":"center","footprint":1})
    }

    fn receipt(raw: &Value, name: Option<&str>, artwork: bool) -> Value {
        let mut result = raw.clone();
        let fields = result.as_object_mut().unwrap();
        fields.extend(
            json!({"mapId":"map","name":name,"available":name.is_some(),"hasArtwork":artwork,
                "definitionId":null,"definitionName":null,"definitionAvailable":null,"sourceVersion":null})
                .as_object()
                .unwrap()
                .clone(),
        );
        result
    }

    fn map_raw(placements: &[Value]) -> Value {
        json!({"id":"map","name":"Paper artwork","kind":"Region","image":{"type":"img","url":"invalid-test-image"},"width":400,"height":300,
            "pins":[],"party":null,"tokens":placements})
    }

    fn map(placements: Vec<Value>, tokens: Vec<Value>) -> ActiveMap {
        let response: MapResponse =
            serde_json::from_value(json!({"revision":7,"map":map_raw(&placements)})).unwrap();
        let tokens: TokenList =
            serde_json::from_value(json!({"revision":7,"mapId":"map","tokens":tokens})).unwrap();
        let mut map = ActiveMap::new(2, 1, response, tokens, None, None).unwrap();
        map.canvas.set_viewport(Viewport::new(400., 300.));
        map
    }

    fn select(map: &mut ActiveMap, x: f64) {
        let point = map
            .canvas
            .geometry()
            .unwrap()
            .map_to_screen(Point::new(x, 0.5));
        map.canvas.begin_drag(point, PointerMode::SelectOrDrag);
        let _ = map.canvas.finish_drag(point, false);
        assert!(
            map.selected_key()
                .is_some_and(|key| key.kind == AnchorKind::Token)
        );
    }

    #[test]
    fn selected_marker_preview_uses_exact_same_name_and_historical_sources() {
        let a = placement("placement-a", "npc", "guide-a", 0.25);
        let b = placement("placement-b", "npc", "guide-b", 0.5);
        let missing = placement("placement-missing", "npc", "lost-guide", 0.75);
        let mut map = map(
            vec![a.clone(), b.clone(), missing.clone()],
            vec![
                receipt(&a, Some("Same guide"), true),
                receipt(&b, Some("Same guide"), false),
                receipt(&missing, None, false),
            ],
        );
        let campaign = campaign();
        for (x, placement_id, source_id, status, artwork) in [
            (0.25, "placement-a", "guide-a", Status::Active, Some(true)),
            (0.5, "placement-b", "guide-b", Status::Archived, None),
            (
                0.75,
                "placement-missing",
                "lost-guide",
                Status::Unavailable,
                None,
            ),
        ] {
            select(&mut map, x);
            let preview = resolve(&campaign, 7, &identity(), &map).unwrap();
            assert_eq!(preview.placement_id, placement_id);
            assert_eq!(preview.source_id, source_id);
            assert_eq!(preview.source_status, status);
            assert_eq!(
                preview.source_name.as_deref(),
                (status != Status::Unavailable).then_some("Same guide")
            );
            assert_eq!(preview.has_artwork, artwork);
            assert!(preview.definition.is_none());
            assert!(!format!("{preview:?}").contains("PRIVATE_ART_BYTES"));
        }
        // The two same-name records also resolve independently when both
        // exact source identities remain active.
        let mut both_active = campaign.clone();
        both_active.record_lifecycle = Default::default();
        select(&mut map, 0.5);
        let second = resolve(&both_active, 7, &identity(), &map).unwrap();
        assert_eq!(second.source_id, "guide-b");
        assert_eq!(second.source_status, Status::Active);
        assert_eq!(second.has_artwork, Some(false));
    }

    #[test]
    fn selected_creature_preview_validates_exact_provenance_and_retains_archived_definition() {
        let raw = placement("owl-marker", "creature", "paper-owl", 0.5);
        let mut token = receipt(&raw, Some("Paper owl"), true);
        token["definitionId"] = json!("paper-source");
        token["definitionName"] = json!("Paper source");
        token["definitionAvailable"] = json!(true);
        token["sourceVersion"] = json!("paper-v1");
        let mut map = map(vec![raw.clone()], vec![token]);
        select(&mut map, 0.5);
        let preview = resolve(&campaign(), 7, &identity(), &map).unwrap();
        assert_eq!(preview.source_kind, "Creature");
        assert_eq!(preview.source_status, Status::Active);
        assert_eq!(
            preview.definition,
            Some(Definition {
                id: "paper-source".into(),
                name: Some("Paper source".into()),
                status: Status::Archived,
                source_version: "paper-v1".into()
            })
        );
        map.tokens[0].inspection.as_mut().unwrap().definition_name = Some("Wrong source".into());
        assert!(resolve(&campaign(), 7, &identity(), &map).is_err());
        map.tokens[0].inspection.as_mut().unwrap().definition_name = None;
        map.tokens[0]
            .inspection
            .as_mut()
            .unwrap()
            .definition_available = Some(false);
        let mut campaign = campaign();
        campaign.creature_definitions.clear();
        let preview = resolve(&campaign, 7, &identity(), &map).unwrap();
        assert_eq!(preview.definition.unwrap().status, Status::Unavailable);
    }

    #[test]
    fn selected_marker_preview_fails_closed_for_stale_ambiguous_and_mismatched_data() {
        let raw = placement("marker", "npc", "guide-a", 0.5);
        let mut map = map(
            vec![raw.clone()],
            vec![receipt(&raw, Some("Same guide"), true)],
        );
        select(&mut map, 0.5);
        let mut wrong = identity();
        wrong.expected_revision = 8;
        assert!(resolve(&campaign(), 7, &wrong, &map).is_err());
        wrong = identity();
        wrong.map_id = "other-map".into();
        assert!(resolve(&campaign(), 7, &wrong, &map).is_err());
        let mut campaign = campaign();
        campaign.npcs.push(campaign.npcs[0].clone());
        assert!(resolve(&campaign, 7, &identity(), &map).is_err());
        let _ = campaign.npcs.pop();
        map.tokens[0].inspection.as_mut().unwrap().has_artwork = false;
        assert!(resolve(&campaign, 7, &identity(), &map).is_err());
        map.tokens[0].inspection.as_mut().unwrap().has_artwork = true;
        map.raw_record["tokens"][0]["sourceId"] = json!("guide-b");
        assert!(resolve(&campaign, 7, &identity(), &map).is_err());
        map.raw_record["tokens"][0] = raw.clone();
        // Old/incompatible token-list records retain generic rendering only,
        // including when replacing a previously inspectable selection.
        let old = json!({"id":"marker","x":0.5,"y":0.5,"name":"Same guide"});
        let response = serde_json::from_value(json!({"revision":7,"map":map_raw(&[raw])})).unwrap();
        let list =
            serde_json::from_value(json!({"revision":7,"mapId":"map","tokens":[old]})).unwrap();
        map.replace(response, list, None).unwrap();
        select(&mut map, 0.5);
        assert!(resolve(&campaign, 7, &identity(), &map).is_err());
        assert_eq!(map.selected_label(), Some("Same guide"));
    }

    #[test]
    fn selected_marker_preview_bounds_labels_without_splitting_utf8() {
        let label = "🐉".repeat(400);
        let bounded = bounded_label(&label);
        assert!(bounded.ends_with('…'));
        assert!(bounded.len() <= MAX_LABEL_BYTES);
        assert_eq!(bounded_label("a\nb"), "a b");
    }
}
