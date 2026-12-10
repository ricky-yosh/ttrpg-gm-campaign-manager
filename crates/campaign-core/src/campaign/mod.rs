use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashMap, ops::Deref, sync::Arc};

mod assets;
mod backup;
mod faction_relationships;
pub mod history;
mod image_operations;
mod items;
mod map_geometry;
mod map_templates;
mod map_thumbnail;
mod map_visibility;
mod native_workspace;
mod party_knowledge;
mod player_links;
mod public_card;
use items::{CampaignItem, ItemFieldDefinition};
#[cfg(feature = "legacy-sqlite")]
mod migrations;
mod note_image_spotlight;
mod note_mentions;
mod overview;
pub mod presentation;
mod presenter;
mod record_connections;
mod record_lifecycle;
mod record_search;
mod recovery;
#[cfg(feature = "legacy-sqlite")]
mod repository;
mod scene;
pub mod service;
mod session;
mod session_places;
mod state_events;
mod storage;
mod thread_origin;
mod validation;

use assets::transform_images;
#[cfg(feature = "legacy-sqlite")]
use assets::{
    transform_faction_image, transform_location_image, transform_presentation_images,
    transform_statblock_image,
};
pub use history::CampaignHistory;
#[cfg(feature = "legacy-sqlite")]
use migrations::ensure_schema;
#[cfg(all(test, feature = "legacy-sqlite"))]
use repository::table_exists;
#[cfg(feature = "legacy-sqlite")]
pub use repository::CampaignRepository;
#[cfg(all(test, feature = "legacy-sqlite"))]
use repository::{read_campaign, write_campaign};
pub use session::{Clock, CoreError, IdSource, Session};

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Campaign {
    format: String,
    schema_version: u32,
    id: String,
    name: String,
    created_at: String,
    updated_at: String,
    #[serde(default)]
    statblock_field_set: StatblockFieldSet,
    #[serde(default)]
    party_knowledge: party_knowledge::PartyKnowledge,
    #[serde(default)]
    record_lifecycle: record_lifecycle::RecordLifecycle,
    #[serde(default, skip_serializing_if = "player_links::Reveals::is_empty")]
    #[schemars(schema_with = "omittable_vec_schema::<player_links::Link>")]
    player_link_reveals: player_links::Reveals,
    npcs: Vec<Npc>,
    #[serde(default)]
    locations: Vec<Location>,
    #[serde(default)]
    maps: Vec<CampaignMap>,
    #[serde(default)]
    factions: Vec<Faction>,
    #[serde(default)]
    threads: Vec<StoryThread>,
    #[serde(default)]
    sessions: Vec<CampaignSession>,
    #[serde(default)]
    creature_definitions: Vec<CreatureDefinition>,
    #[serde(default)]
    creature_instances: Vec<CreatureInstance>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(schema_with = "omittable_vec_schema::<scene::SceneCue>")]
    scenes: Vec<scene::SceneCue>,
    #[serde(default)]
    inventory: PartyInventory,
    #[serde(default)]
    items: Vec<CampaignItem>,
    #[serde(default)]
    item_fields: Vec<ItemFieldDefinition>,
    workspace: Option<Workspace>,
    section: Option<String>,
    sidebar: Sidebar,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Npc {
    id: String,
    name: String,
    notes: Vec<Value>,
    #[serde(default)]
    presentation: NpcPresentation,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StatblockFieldSet {
    id: String,
    version: u32,
}

impl Default for StatblockFieldSet {
    fn default() -> Self {
        Self {
            id: "dnd-5.5e".into(),
            version: 1,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NpcPresentation {
    #[serde(default)]
    relationships: Vec<NpcRelationship>,
    #[serde(default)]
    locations: Vec<NpcRelationship>,
    #[serde(default)]
    factions: Vec<faction_relationships::Affiliation>,
    #[serde(default, skip_serializing_if = "is_false")]
    #[schemars(schema_with = "native_marker_schema")]
    native_faction_affiliations: bool,
    banner: Option<NpcImage>,
    portrait: Option<NpcImage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(schema_with = "omittable_option_schema::<ArtworkFocal>")]
    gm_banner_focal: Option<ArtworkFocal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(schema_with = "omittable_option_schema::<ArtworkFocal>")]
    gm_portrait_focal: Option<ArtworkFocal>,
    player_description: String,
    #[serde(alias = "reference")]
    gm_reference: NpcGmReference,
    statblock: NpcStatblock,
}

/// Non-destructive GM-only crop anchor in normalized source coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct ArtworkFocal {
    x: f64,
    y: f64,
}
impl ArtworkFocal {
    fn valid(self) -> bool {
        (0.0..=1.0).contains(&self.x) && (0.0..=1.0).contains(&self.y)
    }
}
#[cfg(feature = "legacy-sqlite")]
impl NpcPresentation {
    fn has_gm_focal(&self) -> bool {
        self.gm_banner_focal.is_some() || self.gm_portrait_focal.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NpcRelationship {
    target_id: String,
    label: String,
}

/// Immutable image URLs are shared when a campaign is cloned for its
/// independent saved snapshot. The serialized/API representation remains a
/// plain JSON string; replacing an image replaces this value without mutating
/// either campaign snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SharedImageUrl(Arc<String>);

impl SharedImageUrl {
    fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl Deref for SharedImageUrl {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.0.as_str()
    }
}

impl From<String> for SharedImageUrl {
    fn from(value: String) -> Self {
        Self(Arc::new(value))
    }
}

impl From<&str> for SharedImageUrl {
    fn from(value: &str) -> Self {
        Self(Arc::new(value.to_owned()))
    }
}

impl serde::Serialize for SharedImageUrl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> serde::Deserialize<'de> for SharedImageUrl {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        String::deserialize(deserializer).map(Self::from)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct NpcImage {
    #[serde(rename = "type")]
    kind: String,
    #[schemars(with = "String")]
    url: SharedImageUrl,
}

#[cfg(test)]
mod shared_image_url_tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> Campaign {
        serde_json::from_value(json!({
            "format":"ttrpg-campaign","schemaVersion":1,"id":"shared-image",
            "name":"Fixture","createdAt":"2026-01-01","updatedAt":"2026-01-01",
            "npcs":[],"workspace":null,"section":null,"sidebar":{"width":256,"open":true},
            "maps":[{"id":"map-1","name":"Atlas","kind":"Region",
                "image":{"type":"img","url":"data:image/webp;base64,QUJD"},
                "width":3,"height":2,"locationIds":[],"pins":[],"party":null}]
        }))
        .unwrap()
    }

    #[test]
    fn campaign_clone_shares_image_url_and_replacement_is_independent() {
        let original = fixture();
        let mut copy = original.clone();
        assert!(Arc::ptr_eq(
            &original.maps[0].image.url.0,
            &copy.maps[0].image.url.0
        ));
        copy.maps[0].image.url = "assets/replacement.webp".into();
        assert_eq!(
            original.maps[0].image.url.as_str(),
            "data:image/webp;base64,QUJD"
        );
        assert_eq!(copy.maps[0].image.url.as_str(), "assets/replacement.webp");
    }

    #[test]
    fn image_url_from_string_moves_the_existing_buffer_into_arc() {
        let source = String::from("data:image/webp;base64,large-private-payload");
        let source_ptr = source.as_ptr();
        let shared = SharedImageUrl::from(source);
        assert_eq!(shared.as_str().as_ptr(), source_ptr);
    }

    #[test]
    fn image_url_serde_and_schema_remain_string_shaped() {
        let image = NpcImage {
            kind: "img".into(),
            url: "data:image/webp;base64,QUJD".into(),
        };
        let json = serde_json::to_value(&image).unwrap();
        assert_eq!(
            json,
            json!({"type":"img","url":"data:image/webp;base64,QUJD"})
        );
        assert_eq!(
            serde_json::from_value::<NpcImage>(json.clone()).unwrap(),
            image
        );

        #[allow(dead_code)]
        #[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
        #[serde(deny_unknown_fields)]
        struct StringImage {
            #[serde(rename = "type")]
            kind: String,
            url: String,
        }
        let actual = serde_json::to_value(schemars::schema_for!(NpcImage)).unwrap();
        let expected = serde_json::to_value(schemars::schema_for!(StringImage)).unwrap();
        assert_eq!(actual["properties"]["type"], expected["properties"]["type"]);
        assert_eq!(actual["properties"]["url"], expected["properties"]["url"]);
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NpcGmReference {
    background: String,
    wants: String,
    ideals: String,
    bond: String,
    flaw: String,
    secrets: String,
    reaction: String,
    personality: String,
    mannerisms: String,
    notable_actions: String,
    voice: String,
    allies: String,
    enemies: String,
    other: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NpcStatblock {
    field_set_id: String,
    field_set_version: u32,
    token_image: Option<NpcImage>,
    data: Value,
}

impl Default for NpcStatblock {
    fn default() -> Self {
        Self {
            field_set_id: "dnd-5.5e".into(),
            field_set_version: 1,
            token_image: None,
            data: Value::Object(Default::default()),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Location {
    #[serde(default)]
    associated_npcs: Vec<NpcRelationship>,
    #[serde(default)]
    associated_factions: Vec<NpcRelationship>,
    #[serde(default)]
    parent_id: Option<String>,
    #[serde(default)]
    location_type: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default = "unknown_party_knowledge")]
    party_knowledge: String,
    #[serde(default)]
    banner: Option<NpcImage>,
    #[serde(default)]
    gm_reference: LocationReference,
    id: String,
    name: String,
    image: Option<NpcImage>,
    public_description: String,
    gm_notes: String,
}

const MAP_UNITS: [&str; 3] = ["feet", "metres", "miles"];
const MAP_GRID_MODES: [&str; 3] = ["none", "square", "hex"];
const HEX_ORIENTATIONS: [&str; 2] = ["pointy", "flat"];
const TOKEN_SOURCE_KINDS: [&str; 2] = ["npc", "creature"];

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CampaignMap {
    id: String,
    name: String,
    kind: String,
    image: NpcImage,
    width: u32,
    height: u32,
    location_ids: Vec<String>,
    pins: Vec<MapPin>,
    party: Option<MapPoint>,
    #[serde(default)]
    calibration: Option<MapCalibration>,
    #[serde(default)]
    grid: MapGrid,
    #[serde(default)]
    snap: bool,
    #[serde(default)]
    tokens: Vec<MapToken>,
    #[serde(default)]
    visibility: map_visibility::MapVisibility,
    #[serde(default)]
    templates: Vec<map_templates::MapTemplate>,
}
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct MapPoint {
    x: f64,
    y: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapCalibration {
    units: String,
    pixels_per_unit: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapGrid {
    #[serde(default = "no_grid_mode")]
    mode: String,
    #[serde(default)]
    visible: bool,
    #[serde(default = "default_grid_size")]
    size: f64,
    #[serde(default)]
    offset_x: f64,
    #[serde(default)]
    offset_y: f64,
    #[serde(default = "default_hex_orientation")]
    orientation: String,
}

impl Default for MapGrid {
    fn default() -> Self {
        Self {
            mode: no_grid_mode(),
            visible: false,
            size: default_grid_size(),
            offset_x: 0.0,
            offset_y: 0.0,
            orientation: default_hex_orientation(),
        }
    }
}

fn no_grid_mode() -> String {
    "none".into()
}

fn default_grid_size() -> f64 {
    64.0
}

fn default_hex_orientation() -> String {
    "pointy".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapToken {
    id: String,
    source_kind: String,
    source_id: String,
    x: f64,
    y: f64,
    #[serde(default = "center_anchor")]
    anchor: String,
    #[serde(default = "single_cell_footprint")]
    footprint: u32,
}

fn center_anchor() -> String {
    "center".into()
}

fn single_cell_footprint() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreatureDefinition {
    id: String,
    source_id: String,
    source_version: String,
    name: String,
    statblock: NpcStatblock,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreatureInstance {
    id: String,
    definition_id: String,
    source_id: String,
    source_version: String,
    name: String,
    #[serde(default)]
    notes: String,
    statblock: NpcStatblock,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapPin {
    id: String,
    x: f64,
    y: f64,
    location_id: String,
    label: String,
    destination_map_id: Option<String>,
}

fn unknown_party_knowledge() -> String {
    "unknown".into()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocationReference {
    #[serde(default)]
    atmosphere: String,
    #[serde(default)]
    background: String,
    #[serde(default)]
    current_situation: String,
    #[serde(default)]
    secrets: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Faction {
    id: String,
    name: String,
    image: Option<NpcImage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(schema_with = "omittable_option_schema::<NpcImage>")]
    gm_banner: Option<NpcImage>,
    description: String,
    gm_notes: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(schema_with = "omittable_option_schema::<faction_relationships::Structure>")]
    structure: Option<faction_relationships::Structure>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoryThread {
    id: String,
    title: String,
    status: String,
    player_reminder: String,
    origin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(schema_with = "omittable_option_schema::<thread_origin::ThreadOriginRef>")]
    origin_ref: Option<thread_origin::ThreadOriginRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(schema_with = "omittable_option_schema::<public_card::PublicCard>")]
    public_card: Option<public_card::PublicCard>,
    source_label: String,
    current_situation: Vec<Value>,
    gm_possibilities: Vec<Value>,
    people: Vec<NpcRelationship>,
    locations: Vec<NpcRelationship>,
    factions: Vec<NpcRelationship>,
}

const SESSION_LINK_KINDS: [&str; 5] = ["npc", "location", "faction", "thread", "item"];

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CampaignSession {
    id: String,
    title: String,
    number: u32,
    #[serde(default)]
    date: String,
    #[serde(default)]
    previous: bool,
    #[serde(default, alias = "whereWeLeftOff")]
    where_left_off: Vec<Value>,
    #[serde(default, alias = "prepNotes")]
    prep: Vec<Value>,
    #[serde(default, alias = "runningNotes")]
    happened: Vec<Value>,
    #[serde(default, alias = "recap", alias = "playerSummary")]
    summary: Vec<Value>,
    #[serde(default)]
    beats: Vec<SessionBeat>,
    #[serde(default)]
    links: Vec<SessionLink>,
    #[serde(default)]
    visits: Vec<session_places::SessionVisit>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionBeat {
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    notes: Vec<Value>,
    status: String,
    #[serde(default)]
    place: Option<session_places::SessionPlaceRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionLink {
    kind: String,
    target_id: String,
    #[serde(default)]
    label: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PartyInventory {
    gold: u64,
    entries: Vec<InventoryEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct InventoryEntry {
    id: String,
    name: String,
    kind: String,
    quantity: u64,
    note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Sidebar {
    width: f64,
    open: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Workspace {
    layout: Value,
    panels: HashMap<String, Value>,
    next_id: u32,
    sidebar_width: f64,
    collapsed: bool,
    history: NavigationHistory,
}
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct NavigationHistory {
    #[serde(deserialize_with = "deserialize_destinations")]
    entries: Vec<Destination>,
    index: i32,
}
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[schemars(deny_unknown_fields)]
enum Destination {
    Character {
        workspace_id: String,
        character_id: String,
        section: Option<String>,
    },
    Item {
        workspace_id: String,
        item_id: String,
        section: Option<String>,
    },
    Items {
        workspace_id: String,
        section: Option<String>,
    },
    Thread {
        workspace_id: String,
        thread_id: String,
        section: Option<String>,
    },
    Threads {
        workspace_id: String,
        section: Option<String>,
    },
    Faction {
        workspace_id: String,
        faction_id: String,
        section: Option<String>,
    },
    Location {
        workspace_id: String,
        location_id: String,
        section: Option<String>,
    },
    Inventory {
        workspace_id: String,
        section: Option<String>,
    },
    Map {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(schema_with = "omittable_option_schema::<String>")]
        map_id: Option<String>,
        workspace_id: String,
        section: Option<String>,
    },
    Workspace {
        workspace_id: String,
        section: Option<String>,
    },
    Settings,
    Section {
        section: Option<String>,
    },
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn native_marker_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
    let mut schema = generator.subschema_for::<bool>();
    if generator.contract().is_serialize() {
        schema.insert("const".into(), true.into());
    }
    schema
}

/// Serde accepts an explicit null on these existing input fields, but the
/// serializer never emits null: it omits absent options. Keep both contracts.
fn omittable_option_schema<T: schemars::JsonSchema>(
    generator: &mut schemars::SchemaGenerator,
) -> schemars::Schema {
    if generator.contract().is_serialize() {
        generator.subschema_for::<T>()
    } else {
        generator.subschema_for::<Option<T>>()
    }
}

/// Empty collections with this storage convention are omitted on output.
fn omittable_vec_schema<T: schemars::JsonSchema>(
    generator: &mut schemars::SchemaGenerator,
) -> schemars::Schema {
    let mut schema = generator.subschema_for::<Vec<T>>();
    if generator.contract().is_serialize() {
        schema.insert("minItems".into(), 1.into());
    }
    schema
}

// Existing campaign packages used untyped NPC destinations. Normalize on read so
// the next save writes the current format without changing database versions.
fn deserialize_destinations<'de, D>(deserializer: D) -> Result<Vec<Destination>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StoredDestination {
        Current(Destination),
        Legacy {
            #[serde(rename = "workspaceId")]
            workspace_id: String,
            name: String,
        },
    }
    Ok(Vec::<StoredDestination>::deserialize(deserializer)?
        .into_iter()
        .map(|entry| match entry {
            StoredDestination::Current(destination) => destination,
            StoredDestination::Legacy { workspace_id, name } => Destination::Character {
                workspace_id,
                character_id: name,
                section: None,
            },
        })
        .collect())
}

#[cfg(all(test, feature = "legacy-sqlite"))]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use serde_json::json;
    use std::fs;

    fn example() -> Campaign {
        serde_json::from_value(json!({
            "format": "ttrpg-campaign", "schemaVersion": 1, "id": "campaign-1", "name": "The forest",
            "createdAt": "2026-10-01", "updatedAt": "2026-10-01", "section": "Characters",
            "sidebar": {"width": 256, "open": true},
            "workspace": {
                "layout": {"grid": {"root": {"type": "branch", "data": []}, "height": 600, "width": 800, "orientation": "HORIZONTAL"}, "panels": {}},
                "panels": {}, "nextId": 3, "sidebarWidth": 192, "collapsed": false, "history": {"entries": [], "index": -1}
            },
            "npcs": [{"id": "npc-1", "name": "Scout", "notes": [
                {"type": "p", "children": [{"text": "Keep this private", "bold": true}]},
                {"type": "img", "url": "data:image/png;base64,aW1hZ2U=", "width": 245,
                    "caption": [{"text": "Forest trail"}], "children": [{"text": ""}]}
            ]}]
        })).unwrap()
    }

    fn item_example() -> Value {
        json!({"id":"item-1","name":"Compass","image":{"type":"img","url":"data:image/png;base64,aGVsbG8="},
            "description":"Points north","gmNotes":"A secret", "values":{"tier":"c","weight":0,"attune":false}})
    }

    fn item_fields_example() -> Value {
        json!([
            {"id":"tier","label":"Tier","kind":"choice","options":[{"id":"c","label":"C"},{"id":"b","label":"B"}]},
            {"id":"weight","label":"Weight","kind":"number","options":[]},
            {"id":"attune","label":"Attunement","kind":"checkbox","options":[]}
        ])
    }

    #[test]
    fn item_catalog_fields_assets_and_navigation_survive_moving_package() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("items.campaign");
        let mut value = serde_json::to_value(example()).unwrap();
        value["items"] = json!([item_example()]);
        value["itemFields"] = item_fields_example();
        value["workspace"]["panels"]["workspace:1"]["panels"] = json!({
            "item:item-1":{"id":"item:item-1","contentComponent":"item","params":{"itemId":"item-1"}},
            "items:catalog":{"id":"items:catalog","contentComponent":"items","params":{"columnIds":["tier"],"query":"compass","sortKey":"tier"}}
        });
        value["workspace"]["history"] = json!({"entries":[
            {"kind":"items","workspaceId":"workspace:1","section":"Items"},
            {"kind":"item","itemId":"item-1","workspaceId":"workspace:1","section":"Items"}
        ],"index":1});
        write_campaign(&path, serde_json::from_value(value.clone()).unwrap()).unwrap();
        let db = Connection::open(path.join("campaign.sqlite")).unwrap();
        let stored: String = db
            .query_row("SELECT items_json FROM item_catalog", [], |row| row.get(0))
            .unwrap();
        assert!(stored.contains("assets/"));
        assert!(!stored.contains("data:image"));
        drop(db);
        let moved = folder.path().join("moved.campaign");
        fs::rename(&path, &moved).unwrap();
        let loaded = serde_json::to_value(read_campaign(&moved).unwrap()).unwrap();
        assert_eq!(loaded["items"], value["items"]);
        assert_eq!(loaded["itemFields"], value["itemFields"]);
        assert_eq!(loaded["workspace"], value["workspace"]);
    }

    #[test]
    fn invalid_item_fields_and_values_preserve_existing_campaign() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("items.campaign");
        let mut value = serde_json::to_value(example()).unwrap();
        value["items"] = json!([item_example()]);
        value["itemFields"] = item_fields_example();
        write_campaign(&path, serde_json::from_value(value.clone()).unwrap()).unwrap();
        let original = fs::read(path.join("campaign.sqlite")).unwrap();
        for (key, invalid_value) in [
            ("tier", json!("unknown")),
            ("weight", json!("heavy")),
            ("attune", json!(1)),
            ("unknown", json!(true)),
        ] {
            let mut invalid = value.clone();
            invalid["items"][0]["values"][key] = invalid_value;
            assert!(write_campaign(&path, serde_json::from_value(invalid).unwrap()).is_err());
            assert_eq!(fs::read(path.join("campaign.sqlite")).unwrap(), original);
        }
        let mut invalid = value.clone();
        invalid["items"][0]["name"] = json!(" ");
        assert!(write_campaign(&path, serde_json::from_value(invalid).unwrap()).is_err());
        let mut invalid = value.clone();
        invalid["itemFields"]
            .as_array_mut()
            .unwrap()
            .push(item_fields_example()[0].clone());
        assert!(write_campaign(&path, serde_json::from_value(invalid).unwrap()).is_err());
        let mut invalid = value.clone();
        invalid["items"]
            .as_array_mut()
            .unwrap()
            .push(item_example());
        assert!(write_campaign(&path, serde_json::from_value(invalid).unwrap()).is_err());
        let mut invalid = value.clone();
        invalid["itemFields"][0]["options"][1]["label"] = json!("c");
        assert!(write_campaign(&path, serde_json::from_value(invalid).unwrap()).is_err());
        assert_eq!(fs::read(path.join("campaign.sqlite")).unwrap(), original);
    }

    #[test]
    fn version_six_defaults_items_and_upgrades_on_save() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("legacy-items.campaign");
        write_campaign(&path, example()).unwrap();
        let db = Connection::open(path.join("campaign.sqlite")).unwrap();
        db.execute_batch("DROP TABLE item_catalog; PRAGMA user_version=6;")
            .unwrap();
        drop(db);
        let loaded = read_campaign(&path).unwrap();
        assert!(loaded.items.is_empty() && loaded.item_fields.is_empty());
        write_campaign(&path, loaded).unwrap();
        let db = Connection::open(path.join("campaign.sqlite")).unwrap();
        assert_eq!(
            db.pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            30
        );
        assert!(table_exists(&db, "item_catalog").unwrap());
    }

    fn thread_example() -> Value {
        json!({"id":"thread-1","title":"Missing cargo","status":"active",
            "playerReminder":"You accepted a job.","origin":"A rumor at the inn.","sourceLabel":"Rumor",
            "currentSituation":[{"type":"p","children":[{"text":"The crew is missing."}]},
                {"type":"img","url":"data:image/png;base64,aW1hZ2U=","caption":[{"text":"A clue"}],"children":[{"text":""}]}],
            "gmPossibilities":[{"type":"p","children":[{"text":"The guild sends a negotiator."}]}],
            "people":[{"targetId":"npc-1","label":"Witness"}],
            "locations":[{"targetId":"missing-place","label":"Keep context even if removed"}],
            "factions":[]})
    }

    #[test]
    fn threads_notes_assets_tabs_and_history_survive_moving_package() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("threads.campaign");
        let mut value = serde_json::to_value(example()).unwrap();
        value["threads"] = json!([thread_example()]);
        value["workspace"]["panels"]["workspace:1"]["panels"] = json!({
            "thread:thread-1":{"id":"thread:thread-1","contentComponent":"thread","params":{"threadId":"thread-1","scrollTop":220}},
            "threads:directory":{"id":"threads:directory","contentComponent":"threads"}
        });
        value["workspace"]["history"] = json!({"entries":[
            {"kind":"threads","workspaceId":"workspace:1","section":"Story Threads"},
            {"kind":"thread","workspaceId":"workspace:1","threadId":"thread-1","section":"Story Threads"}
        ],"index":1});
        write_campaign(&path, serde_json::from_value(value.clone()).unwrap()).unwrap();
        let database = Connection::open(path.join("campaign.sqlite")).unwrap();
        let stored: String = database
            .query_row("SELECT record_json FROM story_thread", [], |row| row.get(0))
            .unwrap();
        assert!(stored.contains("assets/"));
        assert!(!stored.contains("data:image"));
        drop(database);
        let moved = folder.path().join("moved.campaign");
        std::fs::rename(path, &moved).unwrap();
        assert_eq!(
            serde_json::to_value(read_campaign(&moved).unwrap()).unwrap(),
            value
        );
    }

    #[test]
    fn invalid_threads_preserve_saved_campaign_and_missing_targets_are_allowed() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("threads.campaign");
        let mut value = serde_json::to_value(example()).unwrap();
        value["threads"] = json!([thread_example()]);
        write_campaign(&path, serde_json::from_value(value.clone()).unwrap()).unwrap();
        for patch in [
            json!({"id":" "}),
            json!({"title":" "}),
            json!({"status":"unknown"}),
            json!({"currentSituation":[]}),
            json!({"gmPossibilities":[{"invalid":true}]}),
            json!({"people":[{"targetId":"npc-1","label":"A"},{"targetId":"npc-1","label":"B"}]}),
            json!({"factions":[{"targetId":" ","label":"Missing ID"}]}),
        ] {
            let mut invalid = value.clone();
            for (key, replacement) in patch.as_object().unwrap() {
                invalid["threads"][0][key] = replacement.clone();
            }
            assert!(write_campaign(&path, serde_json::from_value(invalid).unwrap()).is_err());
            assert_eq!(
                serde_json::to_value(read_campaign(&path).unwrap()).unwrap(),
                value
            );
        }
        let mut duplicate = value.clone();
        duplicate["threads"]
            .as_array_mut()
            .unwrap()
            .push(thread_example());
        assert!(write_campaign(&path, serde_json::from_value(duplicate).unwrap()).is_err());
    }

    #[test]
    fn version_five_defaults_threads_and_upgrades_on_save() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("legacy.campaign");
        write_campaign(&path, example()).unwrap();
        let database = Connection::open(path.join("campaign.sqlite")).unwrap();
        database
            .execute_batch("DROP TABLE story_thread; PRAGMA user_version=5;")
            .unwrap();
        drop(database);
        let campaign = read_campaign(&path).unwrap();
        assert!(campaign.threads.is_empty());
        write_campaign(&path, campaign).unwrap();
        let database = Connection::open(path.join("campaign.sqlite")).unwrap();
        assert!(table_exists(&database, "story_thread").unwrap());
        assert_eq!(
            database
                .pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            30
        );
    }

    #[test]
    fn legacy_navigation_history_is_normalized_on_read() {
        let history: NavigationHistory = serde_json::from_value(json!({
            "entries": [{"workspaceId": "workspace:1", "name": "npc-1"}], "index": 0
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_value(history).unwrap(),
            json!({
                "entries": [{"kind": "character", "workspaceId": "workspace:1", "characterId": "npc-1", "section": null}], "index": 0
            })
        );
    }

    #[test]
    fn map_tabs_and_typed_history_round_trip() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("map.campaign");
        let mut value = serde_json::to_value(example()).unwrap();
        value["workspace"]["layout"]["panels"] = json!({
            "workspace:1": {"id": "workspace:1", "contentComponent": "workspace"}
        });
        value["workspace"]["panels"] = json!({
            "workspace:1": {
                "grid": {"root": {"type": "branch", "data": []}, "height": 600, "width": 800, "orientation": "HORIZONTAL"},
                "panels": {"map:prototype": {"id": "map:prototype", "contentComponent": "map"}}
            }
        });
        value["workspace"]["history"] = json!({"entries": [
            {"kind": "character", "workspaceId": "workspace:1", "characterId": "npc-1", "section": "Characters"},
            {"kind": "map", "workspaceId": "workspace:1", "section": "Locations & Maps"},
            {"kind": "settings"},
            {"kind": "section", "section": null},
            {"kind": "workspace", "workspaceId": "workspace:1", "section": null}
        ], "index": 4});
        let expected = value.clone();
        write_campaign(&path, serde_json::from_value(value.clone()).unwrap()).unwrap();
        assert_eq!(
            serde_json::to_value(read_campaign(&path).unwrap()).unwrap(),
            expected
        );
        value["workspace"]["panels"]["workspace:1"]["panels"]["map:prototype"]
            ["contentComponent"] = json!("unknown");
        assert!(serde_json::from_value::<Campaign>(value)
            .unwrap()
            .validate()
            .is_err());
    }

    #[test]
    fn inventory_round_trip_legacy_upgrade_and_invalid_save() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("inventory.campaign");
        let mut value = serde_json::to_value(example()).unwrap();
        value["inventory"] = json!({"gold": 250, "entries": [
            {"id":"rope","name":"Rope","kind":"item","quantity":2,"note":"50 feet"},
            {"id":"ore","name":"Iron ore","kind":"material","quantity":8,"note":""}
        ]});
        value["workspace"]["history"] = json!({"entries":[
            {"kind":"inventory","workspaceId":"workspace:1","section":"Inventory"}
        ],"index":0});
        write_campaign(&path, serde_json::from_value(value.clone()).unwrap()).unwrap();
        assert_eq!(
            serde_json::to_value(read_campaign(&path).unwrap()).unwrap(),
            value
        );
        for patch in [
            json!({"quantity":0}),
            json!({"name":" "}),
            json!({"kind":"unknown"}),
        ] {
            let mut invalid = value.clone();
            for (key, replacement) in patch.as_object().unwrap() {
                invalid["inventory"]["entries"][0][key] = replacement.clone();
            }
            assert!(write_campaign(&path, serde_json::from_value(invalid).unwrap()).is_err());
            assert_eq!(
                serde_json::to_value(read_campaign(&path).unwrap()).unwrap(),
                value
            );
        }
        let db = Connection::open(path.join("campaign.sqlite")).unwrap();
        db.execute_batch("DROP TABLE party_inventory; PRAGMA user_version=3;")
            .unwrap();
        drop(db);
        let legacy = read_campaign(&path).unwrap();
        assert_eq!(legacy.inventory.gold, 0);
        assert!(legacy.inventory.entries.is_empty());
        write_campaign(&path, legacy).unwrap();
        let db = Connection::open(path.join("campaign.sqlite")).unwrap();
        assert_eq!(
            db.pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            30
        );
    }

    #[test]
    fn campaign_and_image_round_trip_after_moving_folder() {
        let parent = tempfile::tempdir().unwrap();
        let old = parent.path().join("old.campaign");
        let expected = serde_json::to_value(example()).unwrap();
        write_campaign(&old, example()).unwrap();
        let db = Connection::open(old.join("campaign.sqlite")).unwrap();
        let stored_asset: String = db
            .query_row(
                "SELECT document_json FROM npc_notes WHERE npc_id='npc-1'",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap();
        assert!(stored_asset.contains("assets/"));
        assert_eq!(fs::read_dir(old.join("assets")).unwrap().count(), 1);
        let moved = parent.path().join("moved.campaign");
        fs::rename(old, &moved).unwrap();
        let reopened = read_campaign(&moved).unwrap();
        assert_eq!(serde_json::to_value(&reopened).unwrap(), expected);
        write_campaign(&moved, reopened).unwrap();
        assert_eq!(fs::read_dir(moved.join("assets")).unwrap().count(), 1);
    }

    #[test]
    fn legacy_package_without_npc_presentation_storage_opens_with_defaults() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("legacy.campaign");
        write_campaign(&path, example()).unwrap();
        let connection = Connection::open(path.join("campaign.sqlite")).unwrap();
        connection
            .execute_batch("DROP TABLE npc_presentation; DROP TABLE campaign_settings;")
            .unwrap();
        let opened = read_campaign(&path).unwrap();
        let value = serde_json::to_value(opened).unwrap();
        assert_eq!(
            value["statblockFieldSet"],
            json!({"id":"dnd-5.5e","version":1})
        );
        assert_eq!(value["npcs"][0]["presentation"]["playerDescription"], "");
        assert_eq!(
            value["npcs"][0]["presentation"]["statblock"]["data"],
            json!({})
        );
    }

    #[test]
    fn npc_presentation_and_all_images_round_trip_through_assets() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("presentation.campaign");
        let mut value = serde_json::to_value(example()).unwrap();
        value["statblockFieldSet"] = json!({"id":"dnd-5.5e","version":1});
        value["npcs"][0]["presentation"] = json!({
            "banner":{"type":"img","url":"data:image/png;base64,YmFubmVy"},
            "portrait":{"type":"img","url":"data:image/jpeg;base64,cG9ydHJhaXQ="},
            "playerDescription":"A cautious scout.",
            "relationships":[],
            "locations":[],
            "factions":[],
            "gmReference":{
                "background":"A traveler.","wants":"Safety","ideals":"Truth","bond":"The village",
                "flaw":"Distrustful","secrets":"Knows the pass","reaction":"Withdraws",
                "personality":"Patient","mannerisms":"Studies tracks","notableActions":"Leaves markers",
                "voice":"Soft","allies":"Rangers","enemies":"Bandits","other":""
            },
            "statblock":{
                "fieldSetId":"dnd-5.5e","fieldSetVersion":1,
                "tokenImage":{"type":"img","url":"data:image/webp;base64,dG9rZW4="},
                "data":{"armorClass":15,"actions":[{"name":"Track","description":"Follow a trail."}]}
            }
        });
        let map: CampaignMap =
            serde_json::from_value(json!({"id":"map-1","name":"Atlas","kind":"Region",
            "image":{"type":"img","url":"data:image/png;base64,bWFw"},
            "width":4,"height":4,"locationIds":[],"pins":[],"party":null}))
            .unwrap();
        value["maps"] = serde_json::to_value([map]).unwrap();
        let expected = value.clone();
        write_campaign(&path, serde_json::from_value(value).unwrap()).unwrap();
        let db = Connection::open(path.join("campaign.sqlite")).unwrap();
        let stored: String = db
            .query_row(
                "SELECT presentation_json FROM npc_presentation WHERE npc_id='npc-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(stored.contains("assets/"));
        assert_eq!(fs::read_dir(path.join("assets")).unwrap().count(), 5);
        assert_eq!(
            serde_json::to_value(read_campaign(&path).unwrap()).unwrap(),
            expected
        );
    }

    #[test]
    fn relationships_round_trip_including_missing_targets() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("relationships.campaign");
        let mut campaign = example();
        campaign.npcs[0].presentation.relationships = vec![NpcRelationship {
            target_id: "deleted-npc".into(),
            label: "Close friend".into(),
        }];
        write_campaign(&path, campaign).unwrap();
        let loaded = read_campaign(&path).unwrap();
        assert_eq!(
            loaded.npcs[0].presentation.relationships[0].target_id,
            "deleted-npc"
        );
        assert_eq!(
            loaded.npcs[0].presentation.relationships[0].label,
            "Close friend"
        );
    }

    #[test]
    fn legacy_presentation_defaults_to_no_relationships() {
        let mut value = serde_json::to_value(NpcPresentation::default()).unwrap();
        value.as_object_mut().unwrap().remove("relationships");
        let loaded: NpcPresentation = serde_json::from_value(value).unwrap();
        assert!(loaded.relationships.is_empty());
    }

    #[test]
    fn invalid_relationship_targets_are_rejected() {
        let mut campaign = example();
        for target in ["", "npc-1"] {
            campaign.npcs[0].presentation.relationships = vec![NpcRelationship {
                target_id: target.into(),
                label: String::new(),
            }];
            assert!(campaign.validate().is_err());
        }
        campaign.npcs[0].presentation.relationships = vec![
            NpcRelationship {
                target_id: "npc-2".into(),
                label: "Friend".into(),
            },
            NpcRelationship {
                target_id: "npc-2".into(),
                label: "Ally".into(),
            },
        ];
        assert!(campaign.validate().is_err());
    }

    #[test]
    fn locations_images_links_and_navigation_round_trip() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("locations.campaign");
        let mut campaign = example();
        campaign.locations.push(Location {
            id: "loc-1".into(),
            name: "Harrow Glen".into(),
            image: Some(NpcImage {
                kind: "img".into(),
                url: "data:image/webp;base64,dG9rZW4=".into(),
            }),
            public_description: "A woodland village.".into(),
            gm_notes: "A hidden passage.".into(),
            party_knowledge: unknown_party_knowledge(),
            ..Default::default()
        });
        campaign.locations.push(
            serde_json::from_value(serde_json::json!({
                "id": "region-1", "name": "Northern Reach", "image": null,
                "publicDescription": "A rugged region.", "gmNotes": "Old prep."
            }))
            .unwrap(),
        );
        let location = &mut campaign.locations[0];
        location.parent_id = Some("region-1".into());
        location.location_type = "Village".into();
        location.tags = vec!["Forest".into(), "Social".into()];
        location.party_knowledge = "visited".into();
        location.gm_reference.atmosphere = "Wood smoke and birdsong.".into();
        location.gm_reference.background = "An old refuge.".into();
        location.gm_reference.current_situation = "Preparing a festival.".into();
        location.gm_reference.secrets = "A hidden cellar.".into();
        location.banner = Some(NpcImage {
            kind: "img".into(),
            url: "data:image/webp;base64,YmFubmVy".into(),
        });
        campaign.npcs[0]
            .presentation
            .locations
            .push(NpcRelationship {
                target_id: "loc-1".into(),
                label: "Childhood home".into(),
            });
        campaign
            .workspace
            .as_mut()
            .unwrap()
            .history
            .entries
            .push(Destination::Location {
                workspace_id: "workspace:1".into(),
                location_id: "loc-1".into(),
                section: Some("Locations & Maps".into()),
            });
        let expected = serde_json::to_value(&campaign).unwrap();
        write_campaign(&path, campaign).unwrap();
        let stored: String = Connection::open(path.join("campaign.sqlite"))
            .unwrap()
            .query_row(
                "SELECT record_json FROM location WHERE id='loc-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(stored.contains("assets/"));
        let moved = folder.path().join("moved.campaign");
        fs::rename(&path, &moved).unwrap();
        assert_eq!(
            serde_json::to_value(read_campaign(&moved).unwrap()).unwrap(),
            expected
        );
    }

    #[test]
    fn version_one_campaigns_load_and_upgrade_locations_on_save() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("legacy.campaign");
        write_campaign(&path, example()).unwrap();
        let db = Connection::open(path.join("campaign.sqlite")).unwrap();
        db.execute_batch("DROP TABLE location; PRAGMA user_version=1;")
            .unwrap();
        drop(db);
        let campaign = read_campaign(&path).unwrap();
        assert!(campaign.locations.is_empty());
        write_campaign(&path, campaign).unwrap();
        let db = Connection::open(path.join("campaign.sqlite")).unwrap();
        assert_eq!(
            db.pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            30
        );
        assert!(table_exists(&db, "location").unwrap());
    }

    #[test]
    fn location_dossier_defaults_and_hierarchy_validation() {
        let legacy = serde_json::json!({
            "id": "loc-1", "name": "Village", "image": null,
            "publicDescription": "Existing description", "gmNotes": "Existing notes"
        });
        let mut campaign = example();
        campaign
            .locations
            .push(serde_json::from_value(legacy.clone()).unwrap());
        assert!(campaign.validate().is_ok());
        assert_eq!(campaign.locations[0].party_knowledge, "unknown");
        assert!(campaign.locations[0].tags.is_empty());
        assert!(campaign.locations[0].gm_reference.background.is_empty());
        assert_eq!(
            campaign.locations[0].public_description,
            "Existing description"
        );
        campaign.locations[0].parent_id = Some("loc-1".into());
        assert!(campaign.validate().is_err());
        campaign.locations[0].parent_id = Some("missing".into());
        assert!(campaign.validate().is_err());
        campaign.locations[0].parent_id = None;
        let mut child: Location = serde_json::from_value(legacy).unwrap();
        child.id = "loc-2".into();
        child.parent_id = Some("loc-1".into());
        campaign.locations.push(child);
        assert!(campaign.validate().is_ok());
        campaign.locations[0].parent_id = Some("loc-2".into());
        assert!(campaign.validate().is_err());
        campaign.locations[0].parent_id = None;
        campaign.locations[0].party_knowledge = "published".into();
        assert!(campaign.validate().is_err());
        campaign.locations[0].party_knowledge = "known".into();
        campaign.locations[0].banner = Some(NpcImage {
            kind: "invalid".into(),
            url: "unused".into(),
        });
        assert!(campaign.validate().is_err());
    }

    #[test]
    fn invalid_locations_and_duplicate_location_links_are_rejected() {
        let mut campaign = example();
        campaign.locations.push(Location {
            id: "loc-1".into(),
            name: " ".into(),
            image: None,
            public_description: String::new(),
            gm_notes: String::new(),
            party_knowledge: unknown_party_knowledge(),
            ..Default::default()
        });
        assert!(campaign.validate().is_err());
        campaign.locations[0].name = "Village".into();
        campaign.npcs[0].presentation.locations = vec![
            NpcRelationship {
                target_id: "loc-1".into(),
                label: String::new(),
            },
            NpcRelationship {
                target_id: "loc-1".into(),
                label: String::new(),
            },
        ];
        assert!(campaign.validate().is_err());
    }

    #[test]
    fn factions_images_links_and_navigation_round_trip() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("factions.campaign");
        let mut campaign = example();
        campaign.factions.push(Faction {
            gm_banner: None,
            id: "faction-1".into(),
            name: "Harrow Glen Wardens".into(),
            image: Some(NpcImage {
                kind: "img".into(),
                url: "data:image/webp;base64,dG9rZW4=".into(),
            }),
            description: "Protectors of the village.".into(),
            gm_notes: "A hidden passage.".into(),
            structure: None,
        });
        campaign.npcs[0]
            .presentation
            .factions
            .push(faction_relationships::Affiliation {
                target_id: "faction-1".into(),
                label: "Member".into(),
                classification: None,
            });
        campaign
            .workspace
            .as_mut()
            .unwrap()
            .history
            .entries
            .push(Destination::Faction {
                workspace_id: "workspace:1".into(),
                faction_id: "faction-1".into(),
                section: Some("Factions".into()),
            });
        let expected = serde_json::to_value(&campaign).unwrap();
        write_campaign(&path, campaign).unwrap();
        let stored: String = Connection::open(path.join("campaign.sqlite"))
            .unwrap()
            .query_row(
                "SELECT record_json FROM faction WHERE id='faction-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(stored.contains("assets/"));
        let moved = folder.path().join("moved.campaign");
        fs::rename(&path, &moved).unwrap();
        assert_eq!(
            serde_json::to_value(read_campaign(&moved).unwrap()).unwrap(),
            expected
        );
    }

    #[test]
    fn invalid_factions_and_duplicate_faction_links_are_rejected() {
        let mut campaign = example();
        campaign.factions.push(Faction {
            gm_banner: None,
            id: "loc-1".into(),
            name: " ".into(),
            image: None,
            description: String::new(),
            gm_notes: String::new(),
            structure: None,
        });
        assert!(campaign.validate().is_err());
        campaign.factions[0].name = "Village".into();
        campaign.npcs[0].presentation.factions = vec![
            faction_relationships::Affiliation {
                target_id: "loc-1".into(),
                label: String::new(),
                classification: None,
            },
            faction_relationships::Affiliation {
                target_id: "loc-1".into(),
                label: String::new(),
                classification: None,
            },
        ];
        assert!(campaign.validate().is_err());
    }

    #[test]
    fn version_two_campaigns_default_factions_and_upgrade_on_save() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("legacy-factions.campaign");
        let mut campaign = example();
        campaign.locations.push(Location {
            id: "loc-1".into(),
            name: "Village".into(),
            image: None,
            public_description: "An old village.".into(),
            gm_notes: "Private.".into(),
            party_knowledge: unknown_party_knowledge(),
            ..Default::default()
        });
        write_campaign(&path, campaign).unwrap();
        let db = Connection::open(path.join("campaign.sqlite")).unwrap();
        db.execute_batch("DROP TABLE faction; UPDATE npc_presentation SET presentation_json=json_remove(presentation_json,'$.factions'); PRAGMA user_version=2;").unwrap();
        drop(db);
        let campaign = read_campaign(&path).unwrap();
        assert!(campaign.factions.is_empty());
        assert!(campaign.npcs[0].presentation.factions.is_empty());
        assert_eq!(campaign.locations[0].name, "Village");
        write_campaign(&path, campaign).unwrap();
        let db = Connection::open(path.join("campaign.sqlite")).unwrap();
        assert_eq!(
            db.pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            30
        );
        assert!(table_exists(&db, "faction").unwrap());
    }

    #[test]
    fn failed_save_preserves_previous_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test.campaign");
        write_campaign(&path, example()).unwrap();
        let previous = read_campaign(&path).unwrap();
        let mut invalid = example();
        invalid.npcs[0].notes[1]["url"] = json!("assets/../../secret.png");
        assert!(write_campaign(&path, invalid).is_err());
        assert_eq!(
            serde_json::to_value(read_campaign(&path).unwrap()).unwrap(),
            serde_json::to_value(&previous).unwrap()
        );
        let mut invalid = example();
        invalid.schema_version = 2;
        assert!(write_campaign(&path, invalid).is_err());
        assert_eq!(
            serde_json::to_value(read_campaign(&path).unwrap()).unwrap(),
            serde_json::to_value(&previous).unwrap()
        );
        let mut other = example();
        other.id = "other-campaign".into();
        assert!(write_campaign(&path, other).is_err());
        assert_eq!(
            serde_json::to_value(read_campaign(&path).unwrap()).unwrap(),
            serde_json::to_value(&previous).unwrap()
        );
    }

    #[test]
    fn missing_or_corrupt_images_are_reported() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test.campaign");
        write_campaign(&path, example()).unwrap();
        let asset = fs::read_dir(path.join("assets"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        fs::write(&asset, "corrupted").unwrap();
        assert!(read_campaign(&path).unwrap_err().contains("hash mismatch"));
        fs::remove_file(asset).unwrap();
        assert!(read_campaign(&path)
            .unwrap_err()
            .contains("Missing or unreadable image"));
    }
    fn atlas_example() -> Campaign {
        let mut campaign = example();
        campaign.locations.push(serde_json::from_value(json!({
            "id": "city", "name": "Greyhaven", "image": null, "publicDescription": "A harbor city", "gmNotes": "Private",
            "associatedNpcs": [{"targetId": "npc-1", "label": "Home"}], "associatedFactions": []
        })).unwrap());
        campaign.maps.push(serde_json::from_value(json!({
            "id": "city-map", "name": "City map", "kind": "City", "image": {"type": "img", "url": "data:image/png;base64,bWFw"},
            "width": 1400, "height": 900, "locationIds": ["city"], "party": {"x": 0.2, "y": 0.8},
            "pins": [{"id": "city-pin", "x": 0.5, "y": 0.6, "locationId": "city", "label": "Harbor", "destinationMapId": null}]
        })).unwrap());
        campaign
            .workspace
            .as_mut()
            .unwrap()
            .history
            .entries
            .push(Destination::Map {
                map_id: Some("city-map".into()),
                workspace_id: "workspace:1".into(),
                section: Some("Maps".into()),
            });
        campaign
    }

    #[test]
    fn saved_maps_assets_links_and_navigation_survive_moving_package() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("atlas.campaign");
        let campaign = atlas_example();
        let expected = serde_json::to_value(&campaign).unwrap();
        write_campaign(&path, campaign).unwrap();
        let moved = folder.path().join("moved.campaign");
        fs::rename(&path, &moved).unwrap();
        let loaded = read_campaign(&moved).unwrap();
        assert_eq!(serde_json::to_value(loaded).unwrap(), expected);
        let db = Connection::open(moved.join("campaign.sqlite")).unwrap();
        let stored: String = db
            .query_row("SELECT record_json FROM map_record", [], |row| row.get(0))
            .unwrap();
        assert!(stored.contains("assets/"));
        assert!(!stored.contains("data:image"));
    }

    #[test]
    fn maps_validate_links_and_positions_before_changing_saved_campaign() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("atlas.campaign");
        let expected = serde_json::to_value(atlas_example()).unwrap();
        write_campaign(&path, atlas_example()).unwrap();
        for invalid in 0..9 {
            let mut campaign = atlas_example();
            match invalid {
                0 => campaign.maps[0].pins[0].x = 1.5,
                1 => campaign.maps[0].pins[0].destination_map_id = Some("missing".into()),
                2 => campaign.maps[0].location_ids.push("missing".into()),
                3 => campaign.maps[0].width = 0,
                4 => {
                    campaign.maps[0].party = Some(MapPoint {
                        x: f64::NAN,
                        y: 0.5,
                    })
                }
                5 => {
                    campaign.maps[0].calibration = Some(MapCalibration {
                        units: "yards".into(),
                        pixels_per_unit: 10.0,
                    })
                }
                6 => {
                    campaign.maps[0].calibration = Some(MapCalibration {
                        units: "feet".into(),
                        pixels_per_unit: 0.0,
                    })
                }
                7 => campaign.maps[0].grid.mode = "triangle".into(),
                _ => campaign.maps[0].grid.size = 0.0,
            }
            assert!(write_campaign(&path, campaign).is_err());
            assert_eq!(
                serde_json::to_value(read_campaign(&path).unwrap()).unwrap(),
                expected
            );
        }
    }

    #[test]
    fn version_four_packages_load_without_maps_and_upgrade_on_save() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("legacy.campaign");
        write_campaign(&path, example()).unwrap();
        let db = Connection::open(path.join("campaign.sqlite")).unwrap();
        db.execute_batch("DROP TABLE map_record; PRAGMA user_version=4;")
            .unwrap();
        drop(db);
        let campaign = read_campaign(&path).unwrap();
        assert!(campaign.maps.is_empty());
        write_campaign(&path, campaign).unwrap();
        let db = Connection::open(path.join("campaign.sqlite")).unwrap();
        assert!(table_exists(&db, "map_record").unwrap());
        assert_eq!(
            db.pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            30
        );
    }
}

#[cfg(all(test, feature = "legacy-sqlite"))]
mod workspace_compatibility_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unknown_workspace_fields_are_rejected_instead_of_silently_dropped() {
        let mut value = json!({
            "format": "ttrpg-campaign", "schemaVersion": 1, "id": "workspace-test",
            "name": "Workspace", "createdAt": "2026-01-01", "updatedAt": "2026-01-01",
            "section": null, "sidebar": {"width": 256, "open": true}, "npcs": [],
            "workspace": {
                "layout": {"grid": {"root": {"type": "branch", "data": []},
                    "height": 600, "width": 800, "orientation": "HORIZONTAL"}, "panels": {}},
                "panels": {}, "nextId": 1, "sidebarWidth": 192, "collapsed": false,
                "history": {"entries": [], "index": -1},
                "futureField": true
            }
        });
        assert!(serde_json::from_value::<Campaign>(value.clone()).is_err());
        value["workspace"]
            .as_object_mut()
            .unwrap()
            .remove("futureField");
        assert!(serde_json::from_value::<Campaign>(value).is_ok());
    }
}
