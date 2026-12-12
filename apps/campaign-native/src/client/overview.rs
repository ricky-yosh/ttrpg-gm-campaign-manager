//! Strict wire DTOs for opt-in GM overview and map-summary responses. The raw
//! compatibility deserializers remain tolerant of full aggregate fields;
//! compact replies must not conflate a missing required collection or record
//! field with an authoritative empty/default value.
use super::*;
use crate::{
    maps::MapSummary,
    public_card_editor::Card,
    record_lifecycle_view::LifecycleKind,
    thread_origin_view::{BeatChoice, OriginRef},
};
use serde_json::Map;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct OverviewState {
    #[serde(rename = "view")]
    _view: OverviewView,
    revision: u64,
    dirty: bool,
    #[serde(deserialize_with = "required_nullable")]
    path: Option<PathBuf>,
    #[serde(deserialize_with = "required_nullable")]
    campaign: Option<RequiredOverview>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RequiredOverview {
    id: String,
    name: String,
    statblock_field_set: FieldSet,
    npcs: Vec<NpcWire>,
    locations: Vec<LocationWire>,
    factions: Vec<FactionWire>,
    record_lifecycle: LifecycleWire,
    sessions: Vec<SessionWire>,
    threads: Vec<ThreadWire>,
    items: Vec<ItemWire>,
    maps: Vec<MapWire>,
    creature_definitions: Vec<NamedWire>,
    creature_instances: Vec<NamedWire>,
    scenes: Vec<SceneWire>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldSet {
    id: String,
    version: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NpcWire {
    id: String,
    name: String,
    notes: Vec<Value>,
    presentation: Map<String, Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocationWire {
    id: String,
    name: String,
    #[serde(deserialize_with = "required_nullable")]
    parent_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FactionWire {
    id: String,
    name: String,
    #[serde(deserialize_with = "required_nullable")]
    structure: Option<Map<String, Value>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LifecycleWire {
    archived: Vec<ArchivedWire>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchivedWire {
    kind: LifecycleKind,
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionWire {
    id: String,
    title: String,
    number: u32,
    date: String,
    previous: bool,
    beats: Vec<BeatWire>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BeatWire {
    id: String,
    title: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ThreadWire {
    id: String,
    title: String,
    status: String,
    origin: String,
    #[serde(deserialize_with = "required_nullable")]
    origin_ref: Option<OriginRef>,
    #[serde(deserialize_with = "required_nullable")]
    public_card: Option<Card>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ItemWire {
    id: String,
    name: String,
    #[serde(deserialize_with = "required_nullable")]
    public_card: Option<Card>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapWire {
    id: String,
    name: String,
    location_ids: Vec<String>,
    pins: Vec<PinWire>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PinWire {
    id: String,
    label: String,
    location_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NamedWire {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SceneWire {
    id: String,
    gm_name: String,
    #[serde(deserialize_with = "required_nullable")]
    public_title: Option<String>,
    width: u32,
    height: u32,
}

impl From<NamedWire> for NamedSummary {
    fn from(record: NamedWire) -> Self {
        Self {
            id: record.id,
            name: record.name,
        }
    }
}

impl From<SessionWire> for StorySummary {
    fn from(record: SessionWire) -> Self {
        Self {
            number: Some(record.number),
            date: Some(record.date),
            previous: Some(record.previous),
            id: record.id,
            title: record.title,
            status: None,
            origin: None,
            origin_ref: None,
            public_card: None,
            beats: record
                .beats
                .into_iter()
                .map(|beat| BeatChoice {
                    id: beat.id,
                    title: beat.title,
                })
                .collect(),
        }
    }
}

impl From<ThreadWire> for StorySummary {
    fn from(record: ThreadWire) -> Self {
        Self {
            number: None,
            date: None,
            previous: None,
            id: record.id,
            title: record.title,
            status: Some(record.status),
            origin: Some(record.origin),
            origin_ref: record.origin_ref,
            public_card: record.public_card,
            beats: Vec::new(),
        }
    }
}

impl From<RequiredOverview> for CampaignOverview {
    fn from(c: RequiredOverview) -> Self {
        Self {
            id: c.id,
            name: c.name,
            statblock_field_set: Some(CampaignFieldSet {
                id: c.statblock_field_set.id,
                version: c.statblock_field_set.version,
            }),
            npcs: c
                .npcs
                .into_iter()
                .map(|r| NpcRecord {
                    id: r.id,
                    name: r.name,
                    notes: Value::Array(r.notes),
                    presentation: Value::Object(r.presentation),
                })
                .collect(),
            locations: c
                .locations
                .into_iter()
                .map(|r| LocationSummary {
                    id: r.id,
                    name: r.name,
                    parent_id: r.parent_id,
                })
                .collect(),
            factions: c
                .factions
                .into_iter()
                .map(|r| FactionRegistryEntry {
                    id: r.id,
                    name: r.name,
                    structure: r.structure.map(Value::Object),
                })
                .collect(),
            record_lifecycle: LifecycleOverview {
                archived: c
                    .record_lifecycle
                    .archived
                    .into_iter()
                    .map(|r| ArchivedIdentity {
                        kind: r.kind.wire().into(),
                        id: r.id,
                    })
                    .collect(),
            },
            sessions: c.sessions.into_iter().map(Into::into).collect(),
            threads: c.threads.into_iter().map(Into::into).collect(),
            items: c
                .items
                .into_iter()
                .map(|r| ItemRegistryEntry {
                    id: r.id,
                    name: r.name,
                    public_card: r.public_card,
                })
                .collect(),
            maps: c
                .maps
                .into_iter()
                .map(|r| MapRegistryEntry {
                    id: r.id,
                    name: r.name,
                    location_ids: r.location_ids,
                    pins: r
                        .pins
                        .into_iter()
                        .map(|p| SessionPlacePinRegistryEntry {
                            id: p.id,
                            label: p.label,
                            location_id: p.location_id,
                        })
                        .collect(),
                })
                .collect(),
            creature_definitions: c.creature_definitions.into_iter().map(Into::into).collect(),
            creature_instances: c.creature_instances.into_iter().map(Into::into).collect(),
            scenes: c
                .scenes
                .into_iter()
                .map(|r| SceneRegistryEntry {
                    id: r.id,
                    gm_name: r.gm_name,
                    public_title: r.public_title,
                    width: r.width,
                    height: r.height,
                })
                .collect(),
        }
    }
}

impl From<OverviewState> for CampaignState {
    fn from(state: OverviewState) -> Self {
        Self {
            revision: state.revision,
            dirty: state.dirty,
            path: state.path,
            campaign: state.campaign.map(Into::into),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SummaryMapList {
    #[serde(rename = "view")]
    _view: SummaryView,
    revision: u64,
    maps: Vec<MapSummaryWire>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapSummaryWire {
    id: String,
    name: String,
    kind: String,
    width: u32,
    height: u32,
}

impl From<SummaryMapList> for MapList {
    fn from(summary: SummaryMapList) -> Self {
        Self {
            revision: summary.revision,
            maps: summary
                .maps
                .into_iter()
                .map(|r| MapSummary {
                    id: r.id,
                    name: r.name,
                    kind: r.kind,
                    width: r.width,
                    height: r.height,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_fixture() -> Value {
        json!({"view":"overview","revision":2,"dirty":true,"path":null,"campaign":{
            "id":"campaign","name":"Synthetic","statblockFieldSet":{"id":"dnd-5.5e","version":1},
            "npcs":[{"id":"npc","name":"Guide","notes":[{"type":"unknown","future":{"private":true}}],"presentation":{"privateExtra":true}}],
            "locations":[{"id":"location","name":"Harbor","parentId":null}],
            "factions":[{"id":"faction","name":"Council","structure":null}],
            "recordLifecycle":{"archived":[{"kind":"map","id":"archived"}]},
            "sessions":[{"id":"session","title":"Session","number":1,"date":"","previous":false,"beats":[{"id":"beat","title":"Beat"}]}],
            "threads":[{"id":"thread","title":"Thread","status":"active","origin":"","originRef":null,"publicCard":null}],
            "items":[{"id":"item","name":"Relic","publicCard":null}],
            "maps":[{"id":"map","name":"Chart","locationIds":["location"],"pins":[{"id":"pin","label":"Gate","locationId":"location"}]}],
            "creatureDefinitions":[{"id":"definition","name":"Reference"}],"creatureInstances":[{"id":"instance","name":"Creature"}],
            "scenes":[{"id":"scene","gmName":"Private cue","publicTitle":null,"width":1,"height":1}]
        }})
    }

    #[test]
    fn full_compact_fixture_retains_needed_data_and_unknown_npc_content() {
        let fixture = valid_fixture();
        let got: CampaignState = serde_json::from_value::<OverviewState>(fixture.clone())
            .unwrap()
            .into();
        let overview = got.campaign.unwrap();
        assert_eq!(
            overview.npcs[0].notes,
            fixture["campaign"]["npcs"][0]["notes"]
        );
        assert_eq!(
            overview.npcs[0].presentation,
            fixture["campaign"]["npcs"][0]["presentation"]
        );
        assert_eq!(overview.sessions[0].number, Some(1));
        assert_eq!(overview.sessions[0].beats[0].id, "beat");
        assert_eq!(overview.threads[0].status.as_deref(), Some("active"));
        assert_eq!(overview.maps[0].pins[0].location_id, "location");
        assert!(overview.is_archived("map", "archived"));
    }

    #[test]
    fn compact_nested_fields_are_required_and_unknowns_rejected() {
        let fixture = valid_fixture();
        for (path, fields) in [
            ("/campaign/statblockFieldSet", &["id", "version"][..]),
            (
                "/campaign/npcs/0",
                &["id", "name", "notes", "presentation"][..],
            ),
            ("/campaign/locations/0", &["id", "name", "parentId"][..]),
            ("/campaign/factions/0", &["id", "name", "structure"][..]),
            ("/campaign/recordLifecycle", &["archived"][..]),
            ("/campaign/recordLifecycle/archived/0", &["kind", "id"][..]),
            (
                "/campaign/sessions/0",
                &["id", "title", "number", "date", "previous", "beats"][..],
            ),
            ("/campaign/sessions/0/beats/0", &["id", "title"][..]),
            (
                "/campaign/threads/0",
                &["id", "title", "status", "origin", "originRef", "publicCard"][..],
            ),
            ("/campaign/items/0", &["id", "name", "publicCard"][..]),
            (
                "/campaign/maps/0",
                &["id", "name", "locationIds", "pins"][..],
            ),
            (
                "/campaign/maps/0/pins/0",
                &["id", "label", "locationId"][..],
            ),
            ("/campaign/creatureDefinitions/0", &["id", "name"][..]),
            ("/campaign/creatureInstances/0", &["id", "name"][..]),
            (
                "/campaign/scenes/0",
                &["id", "gmName", "publicTitle", "width", "height"][..],
            ),
        ] {
            for field in fields {
                let mut malformed = fixture.clone();
                malformed
                    .pointer_mut(path)
                    .unwrap()
                    .as_object_mut()
                    .unwrap()
                    .remove(*field);
                assert!(
                    serde_json::from_value::<OverviewState>(malformed).is_err(),
                    "{path}/{field}"
                );
            }
            let mut extra = fixture.clone();
            extra
                .pointer_mut(path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .insert("unexpected".into(), json!(true));
            assert!(
                serde_json::from_value::<OverviewState>(extra).is_err(),
                "{path}/unexpected"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn malformed_nested_save_receipt_requires_reconciliation_without_replay() {
        let mut malformed = valid_fixture();
        malformed["campaign"]["maps"][0]
            .as_object_mut()
            .unwrap()
            .remove("pins");
        let script = format!(
            "IFS= read -r line; case \"$line\" in *'\"method\":\"campaign.save\"'*'\"responseView\":\"overview\"'*) ;; *) exit 91;; esac\nprintf '%s\\n' '{}'\n",
            json!({"jsonrpc":"2.0","id":1,"result":malformed})
        );
        let mut client = Client::scripted_test_host(&script);
        assert!(client.save_campaign(None, 1).is_err());
        assert_eq!(
            client.take_unrecognized_ack().as_deref(),
            Some("campaign.save")
        );
    }

    #[test]
    fn map_summary_rejects_unexpected_image_and_missing_dimension() {
        let valid = json!({"view":"summary","revision":1,"maps":[{"id":"map","name":"Map","kind":"City","width":1,"height":1}]});
        let accepted: MapList = serde_json::from_value::<SummaryMapList>(valid.clone())
            .unwrap()
            .into();
        assert_eq!(accepted.maps[0].width, 1);
        let mut with_image = valid.clone();
        with_image["maps"][0]["image"] =
            json!({"type":"img","url":"data:image/png;base64,private"});
        assert!(serde_json::from_value::<SummaryMapList>(with_image).is_err());
        let mut missing_dimension = valid;
        missing_dimension["maps"][0]
            .as_object_mut()
            .unwrap()
            .remove("height");
        assert!(serde_json::from_value::<SummaryMapList>(missing_dimension).is_err());
    }
}
