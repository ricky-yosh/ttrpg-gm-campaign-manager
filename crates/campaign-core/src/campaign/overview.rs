//! Explicit GM-only compact registry projections. These DTOs borrow only the
//! metadata consumed by the native workspace. Never use them as a persistence
//! source, full record receipt, or player-facing projection.
use super::{
    faction_relationships, public_card, record_lifecycle, scene, thread_origin, Campaign,
    CampaignMap, MapPin, Npc, StatblockFieldSet,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum CampaignResponseView {
    #[default]
    Full,
    Overview,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum MapListView {
    #[default]
    Full,
    Summary,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CampaignViewInput {
    #[serde(default)]
    pub(super) response_view: CampaignResponseView,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct MapViewInput {
    #[serde(default)]
    pub(super) response_view: MapListView,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
enum OverviewMarker {
    Overview,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
enum SummaryMarker {
    Summary,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct OverviewInspection<'a> {
    view: OverviewMarker,
    revision: u64,
    dirty: bool,
    path: Option<&'a PathBuf>,
    campaign: Option<CampaignOverview<'a>>,
}

impl<'a> OverviewInspection<'a> {
    pub(super) fn new(
        revision: u64,
        dirty: bool,
        path: Option<&'a PathBuf>,
        campaign: Option<&'a Campaign>,
    ) -> Self {
        Self {
            view: OverviewMarker::Overview,
            revision,
            dirty,
            path,
            campaign: campaign.map(CampaignOverview::from),
        }
    }
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CampaignOverview<'a> {
    id: &'a str,
    name: &'a str,
    statblock_field_set: &'a StatblockFieldSet,
    // The native NPC editor currently consumes the complete NPC from its
    // accepted registry; keep these raw fields intact. Other record editors
    // fetch exact per-record receipts as needed.
    npcs: &'a [Npc],
    locations: Vec<LocationOverview<'a>>,
    factions: Vec<FactionOverview<'a>>,
    record_lifecycle: &'a record_lifecycle::RecordLifecycle,
    sessions: Vec<SessionOverview<'a>>,
    threads: Vec<ThreadOverview<'a>>,
    items: Vec<ItemOverview<'a>>,
    maps: Vec<MapOverview<'a>>,
    creature_definitions: Vec<NamedOverview<'a>>,
    creature_instances: Vec<NamedOverview<'a>>,
    scenes: Vec<scene::SceneSummary<'a>>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocationOverview<'a> {
    id: &'a str,
    name: &'a str,
    parent_id: &'a Option<String>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FactionOverview<'a> {
    id: &'a str,
    name: &'a str,
    structure: &'a Option<faction_relationships::Structure>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionOverview<'a> {
    id: &'a str,
    title: &'a str,
    number: u32,
    date: &'a str,
    previous: bool,
    beats: Vec<BeatOverview<'a>>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BeatOverview<'a> {
    id: &'a str,
    title: &'a str,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ThreadOverview<'a> {
    id: &'a str,
    title: &'a str,
    status: &'a str,
    origin: &'a str,
    origin_ref: &'a Option<thread_origin::ThreadOriginRef>,
    public_card: &'a Option<public_card::PublicCard>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ItemOverview<'a> {
    id: &'a str,
    name: &'a str,
    public_card: &'a Option<public_card::PublicCard>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapOverview<'a> {
    id: &'a str,
    name: &'a str,
    location_ids: &'a [String],
    pins: Vec<PinOverview<'a>>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PinOverview<'a> {
    id: &'a str,
    label: &'a str,
    location_id: &'a str,
}

impl<'a> From<&'a MapPin> for PinOverview<'a> {
    fn from(pin: &'a MapPin) -> Self {
        Self {
            id: &pin.id,
            label: &pin.label,
            location_id: &pin.location_id,
        }
    }
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NamedOverview<'a> {
    id: &'a str,
    name: &'a str,
}

impl<'a> From<&'a Campaign> for CampaignOverview<'a> {
    fn from(campaign: &'a Campaign) -> Self {
        Self {
            id: &campaign.id,
            name: &campaign.name,
            statblock_field_set: &campaign.statblock_field_set,
            npcs: &campaign.npcs,
            locations: campaign
                .locations
                .iter()
                .map(|r| LocationOverview {
                    id: &r.id,
                    name: &r.name,
                    parent_id: &r.parent_id,
                })
                .collect(),
            factions: campaign
                .factions
                .iter()
                .map(|r| FactionOverview {
                    id: &r.id,
                    name: &r.name,
                    structure: &r.structure,
                })
                .collect(),
            record_lifecycle: &campaign.record_lifecycle,
            sessions: campaign
                .sessions
                .iter()
                .map(|r| SessionOverview {
                    id: &r.id,
                    title: &r.title,
                    number: r.number,
                    date: &r.date,
                    previous: r.previous,
                    beats: r
                        .beats
                        .iter()
                        .map(|b| BeatOverview {
                            id: &b.id,
                            title: &b.title,
                        })
                        .collect(),
                })
                .collect(),
            threads: campaign
                .threads
                .iter()
                .map(|r| ThreadOverview {
                    id: &r.id,
                    title: &r.title,
                    status: &r.status,
                    origin: &r.origin,
                    origin_ref: &r.origin_ref,
                    public_card: &r.public_card,
                })
                .collect(),
            items: campaign
                .items
                .iter()
                .map(|r| ItemOverview {
                    id: &r.id,
                    name: &r.name,
                    public_card: &r.public_card,
                })
                .collect(),
            maps: campaign
                .maps
                .iter()
                .map(|r| MapOverview {
                    id: &r.id,
                    name: &r.name,
                    location_ids: &r.location_ids,
                    pins: r.pins.iter().map(PinOverview::from).collect(),
                })
                .collect(),
            creature_definitions: campaign
                .creature_definitions
                .iter()
                .map(|r| NamedOverview {
                    id: &r.id,
                    name: &r.name,
                })
                .collect(),
            creature_instances: campaign
                .creature_instances
                .iter()
                .map(|r| NamedOverview {
                    id: &r.id,
                    name: &r.name,
                })
                .collect(),
            scenes: campaign
                .scenes
                .iter()
                .map(scene::SceneCue::summary)
                .collect(),
        }
    }
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct MapSummaryList<'a> {
    view: SummaryMarker,
    revision: u64,
    maps: Vec<MapSummary<'a>>,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapSummary<'a> {
    id: &'a str,
    name: &'a str,
    kind: &'a str,
    width: u32,
    height: u32,
}

impl<'a> MapSummaryList<'a> {
    pub(super) fn new(revision: u64, maps: impl Iterator<Item = &'a CampaignMap>) -> Self {
        Self {
            view: SummaryMarker::Summary,
            revision,
            maps: maps
                .map(|r| MapSummary {
                    id: &r.id,
                    name: &r.name,
                    kind: &r.kind,
                    width: r.width,
                    height: r.height,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Session;
    use serde_json::json;

    #[tokio::test]
    async fn compact_views_are_opt_in_scoped_and_preserve_raw_media() {
        let mut host = Session::default();
        let empty = host.execute("campaign.inspect", json!({})).await.unwrap();
        for method in ["campaign.inspect", "map.list"] {
            let wrong = if method == "campaign.inspect" {
                "summary"
            } else {
                "overview"
            };
            for params in [json!({"responseView":wrong}), json!({"responseView":null})] {
                let error = host.execute(method, params).await.unwrap_err();
                assert_eq!(error.code, "invalid_params");
            }
        }
        let bad_new = host
            .execute(
                "campaign.new",
                json!({
                    "name":"Synthetic invalid view","expectedRevision":0,"responseView":"summary"
                }),
            )
            .await
            .unwrap_err();
        assert_eq!(bad_new.code, "invalid_params");
        assert_eq!(host.inspect(), empty);
        let created = host
            .execute(
                "campaign.new",
                json!({
                    "name":"Synthetic overview","expectedRevision":0,"responseView":"overview"
                }),
            )
            .await
            .unwrap();
        assert_eq!(created["view"], "overview");
        let image = json!({"type":"img","url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII="});
        let map = host
            .execute(
                "map.create",
                json!({
                    "name":"Synthetic raster", "kind":"City", "image":image, "width":3,"height":2,
                    "expectedRevision":created["revision"]
                }),
            )
            .await
            .unwrap();
        let active = host
            .execute("map.list", json!({"responseView":"summary"}))
            .await
            .unwrap();
        assert_eq!(
            active,
            json!({"view":"summary", "revision":map["revision"], "maps":[{
                "id":map["map"]["id"],"name":"Synthetic raster","kind":"City","width":3,"height":2
            }]})
        );
        let archive = host
            .execute(
                "record.archive",
                json!({
                    "target":{"kind":"map","id":map["map"]["id"]},"expectedRevision":map["revision"]
                }),
            )
            .await
            .unwrap();
        let full = host.inspect();
        let compact = host
            .execute("campaign.inspect", json!({"responseView":"overview"}))
            .await
            .unwrap();
        assert_eq!(compact["revision"], archive["revision"]);
        for field in ["revision", "dirty", "path"] {
            assert_eq!(compact[field], full[field]);
        }
        assert_eq!(
            compact["campaign"]["recordLifecycle"],
            full["campaign"]["recordLifecycle"]
        );
        assert_eq!(
            compact["campaign"]["maps"],
            json!([{
                "id":map["map"]["id"],"name":"Synthetic raster","locationIds":[],"pins":[]
            }])
        );
        assert_eq!(full["campaign"]["maps"][0]["image"], image);
        assert_eq!(
            host.execute("campaign.inspect", json!({"responseView":"full"}))
                .await
                .unwrap(),
            full
        );
        for params in [json!({}), json!({"responseView":"full"})] {
            assert_eq!(
                host.execute("map.list", params).await.unwrap()["maps"],
                json!([])
            );
        }
        assert_eq!(
            host.execute("map.list", json!({"responseView":"summary"}))
                .await
                .unwrap()["maps"],
            json!([])
        );
        assert_eq!(host.inspect(), full);
        assert_eq!(
            host.execute("presentation.live", json!({})).await.unwrap(),
            serde_json::Value::Null
        );
    }
}
