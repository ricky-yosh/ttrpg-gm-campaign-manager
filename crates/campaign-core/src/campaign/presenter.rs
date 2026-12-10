//! Player output and its checkpoint are independent of campaign authoring history.
//! Never deserialize or project arbitrary GM records into a player frame.

use super::party_knowledge::DirectoryKind;
use super::{assets, map_visibility, Campaign, CampaignMap};
use schemars::JsonSchema;
use serde::{ser::SerializeSeq, Deserialize, Serialize, Serializer};
#[cfg(test)]
use serde_json::json;
use serde_json::Value;
use std::{
    borrow::Cow,
    collections::HashSet,
    io::{self, Write},
    path::Path,
    time::Instant,
};

#[path = "presenter_layers.rs"]
mod layers;
pub(super) use layers::LayerAction;
use layers::{AvailableView, LayerOutput, Layers};
#[path = "presenter_tabs.rs"]
mod tabs;
pub(super) use tabs::{NavigationView, TabsAction};
use tabs::{Tabs, Viewport};

/// A GM-only instruction; IDs and selections are not part of player output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum Selection {
    Blank {},
    Npc {
        #[serde(rename = "npcId")]
        npc_id: String,
    },
    Location {
        #[serde(rename = "locationId")]
        location_id: String,
    },
    Faction {
        #[serde(rename = "factionId")]
        faction_id: String,
    },
    Item {
        #[serde(rename = "itemId")]
        item_id: String,
    },
    Thread {
        #[serde(rename = "threadId")]
        thread_id: String,
    },
    Inventory {},
    Directory {
        #[serde(rename = "directoryKind")]
        directory_kind: DirectoryKind,
    },
    Map {
        #[serde(rename = "mapId")]
        map_id: String,
    },
    Scene {
        #[serde(rename = "sceneId")]
        scene_id: String,
    },
}

impl Default for Selection {
    fn default() -> Self {
        Self::Blank {}
    }
}

const MAX_PLAYER_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_PLAYER_IMAGE_URL_BYTES: usize = 4 * MAX_PLAYER_IMAGE_BYTES.div_ceil(3) + 32;

const MAX_BASE_JSON_BYTES: usize = 32 * 1024 * 1024;
const MAX_SELECTOR_JSON_BYTES: usize = 1024 * 1024;
const MAX_STATUS_JSON_BYTES: usize = 127 * 1024 * 1024;
const MAX_CHECKPOINT_JSON_BYTES: usize = 128 * 1024 * 1024;
const COLLECTION_RESERVE: usize = 512;
const BASE_BUDGET_ERROR: &str = "Player base frame exceeds the 32 MiB serialized byte limit.";

struct JsonBudget {
    remaining: usize,
    message: &'static str,
}
impl JsonBudget {
    fn new(remaining: usize, message: &'static str) -> Self {
        Self { remaining, message }
    }
    fn charge(&mut self, value: &impl Serialize) -> Result<(), String> {
        serde_json::to_writer(self, value).map_err(|error| error.to_string())
    }
    fn consume(&mut self, bytes: usize) -> Result<(), String> {
        self.remaining = self.remaining.checked_sub(bytes).ok_or(self.message)?;
        Ok(())
    }
}
impl Write for JsonBudget {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.consume(bytes.len()).map_err(io::Error::other)?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Selection {
    fn validate_budget(&self) -> Result<(), String> {
        JsonBudget::new(
            MAX_SELECTOR_JSON_BYTES,
            "Presenter selection exceeds the 1 MiB serialized byte limit.",
        )
        .charge(self)
    }
}

/// Restrict persisted images to the asset pipeline's typed image shape; no
/// generic URLs, original filenames or campaign paths are player-facing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameImage {
    #[serde(rename = "type")]
    kind: ImageKind,
    url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum ImageKind {
    Img,
}

impl FrameImage {
    fn from_url(url: &str, folder: &Path) -> Result<Self, String> {
        let url = if url.starts_with("data:") {
            if url.len() > MAX_PLAYER_IMAGE_URL_BYTES {
                return Err("Invalid player image length.".into());
            }
            url.to_owned()
        } else {
            assets::read_player_image_data_url(url, folder, MAX_PLAYER_IMAGE_URL_BYTES)?
        };
        let image = Self {
            kind: ImageKind::Img,
            url,
        };
        image.validate()?;
        Ok(image)
    }

    fn validate(&self) -> Result<(), String> {
        if self.url.len() > MAX_PLAYER_IMAGE_URL_BYTES {
            return Err("Invalid player image length.".into());
        }
        let (bytes, extension) = assets::decode_image_data_url(&self.url)?;
        if bytes.is_empty() || bytes.len() > MAX_PLAYER_IMAGE_BYTES {
            return Err("Invalid player image length.".into());
        }
        // Do not allow an active content format disguised by a raster MIME
        // declaration. Full decoding/size limits belong to the image converter
        // and native renderer, not the checkpoint state machine.
        let raster_signature = match extension {
            "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            "jpg" => bytes.starts_with(b"\xff\xd8\xff"),
            "webp" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
            _ => false,
        };
        if !raster_signature {
            return Err("Player images must use PNG, JPEG or WebP raster bytes.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct InventoryEntry {
    id: String,
    name: String,
    kind: String,
    quantity: u64,
    note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DirectoryEntry {
    name: String,
    description: String,
    image: Option<FrameImage>,
    // Older checkpoints omit this field. It is public only for faction
    // directories and is regenerated from saved authorization on exposure.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    links: Vec<super::player_links::Summary>,
}

// Borrowed storage entry shapes let us count escaped bytes before cloning
// a name/description/note from an already-loaded campaign into a frame.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DirectoryEntryBudget<'a> {
    name: &'a str,
    description: &'a str,
    image: Option<&'a FrameImage>,
    #[serde(skip_serializing_if = "<[super::player_links::Summary]>::is_empty")]
    links: &'a [super::player_links::Summary],
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InventoryEntryBudget<'a> {
    id: &'a str,
    name: &'a str,
    kind: &'a str,
    quantity: u64,
    note: &'a str,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PublicDirectoryEntry<'a> {
    name: &'a str,
    description: &'a str,
    image_url: Option<&'a str>,
    #[serde(skip_serializing_if = "<[super::player_links::Summary]>::is_empty")]
    #[schemars(schema_with = "super::player_links::directory_summary_schema")]
    links: &'a [super::player_links::Summary],
}
struct PublicDirectoryEntries<'a>(&'a [DirectoryEntry]);
impl Serialize for PublicDirectoryEntries<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for entry in self.0 {
            seq.serialize_element(&PublicDirectoryEntry {
                name: &entry.name,
                description: &entry.description,
                image_url: entry.image.as_ref().map(|image| image.url.as_str()),
                links: &entry.links,
            })?;
        }
        seq.end()
    }
}
#[derive(Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct PublicInventory<'a> {
    gold: u64,
    entries: &'a [InventoryEntry],
}

/// Borrowed allowlisted public wire representation. This also lets status
/// count actual serialized response bytes without materializing large Values.
#[derive(Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum PublicFrame<'a> {
    Blank {},
    Npc {
        name: &'a str,
        description: &'a str,
        portrait_url: Option<&'a str>,
    },
    Location {
        name: &'a str,
        description: &'a str,
        image_url: Option<&'a str>,
        #[serde(skip_serializing_if = "<[super::player_links::Summary]>::is_empty")]
        #[schemars(schema_with = "super::player_links::location_summary_schema")]
        links: &'a [super::player_links::Summary],
    },
    Faction {
        name: &'a str,
        description: &'a str,
        image_url: Option<&'a str>,
        #[serde(skip_serializing_if = "<[super::player_links::Summary]>::is_empty")]
        #[schemars(schema_with = "super::player_links::directory_summary_schema")]
        links: &'a [super::player_links::Summary],
    },
    Item {
        title: &'a str,
        description: &'a str,
    },
    Thread {
        title: &'a str,
        description: &'a str,
    },
    Directory {
        directory_kind: DirectoryKind,
        #[schemars(with = "Vec<PublicDirectoryEntry<'static>>")]
        entries: PublicDirectoryEntries<'a>,
    },
    Inventory {
        inventory: PublicInventory<'a>,
    },
    Map {
        title: &'a str,
        width: u32,
        height: u32,
        image_url: &'a str,
        markers: &'a [map_visibility::PublicMarker],
    },
    Scene {
        title: Option<&'a str>,
        width: u32,
        height: u32,
        image_url: &'a str,
    },
}

/// The player-facing RPC result is null when stopped, otherwise the exact
/// allowlisted frame (possibly composed). The transparent schema is generated
/// from the same borrowed DTO used to serialize the successful result.
#[derive(Serialize, JsonSchema)]
#[serde(transparent)]
pub(super) struct LiveResult<'a>(Option<LayerOutput<'a>>);

fn check_card_text(name: &str, description: &str) -> Result<(), String> {
    JsonBudget::new(MAX_BASE_JSON_BYTES - COLLECTION_RESERVE, BASE_BUDGET_ERROR).charge(
        &DirectoryEntryBudget {
            name,
            description,
            image: None,
            links: &[],
        },
    )
}

/// The allowlisted owned frame is frozen at publication time. It cannot contain
/// private notes, references, statblocks, banners or unselected records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum Frame {
    Blank {},
    Npc {
        name: String,
        description: String,
        portrait: Option<FrameImage>,
    },
    Location {
        name: String,
        description: String,
        image: Option<FrameImage>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        links: Vec<super::player_links::Summary>,
    },
    Faction {
        name: String,
        description: String,
        image: Option<FrameImage>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        links: Vec<super::player_links::Summary>,
    },
    Item {
        title: String,
        description: String,
    },
    Thread {
        title: String,
        description: String,
    },
    Directory {
        #[serde(rename = "directoryKind")]
        directory_kind: DirectoryKind,
        entries: Vec<DirectoryEntry>,
    },
    Inventory {
        gold: u64,
        entries: Vec<InventoryEntry>,
    },
    Map {
        title: String,
        width: u32,
        height: u32,
        image: FrameImage,
        markers: Vec<map_visibility::PublicMarker>,
    },
    Scene {
        title: Option<String>,
        width: u32,
        height: u32,
        image: FrameImage,
    },
}

impl Default for Frame {
    fn default() -> Self {
        Self::Blank {}
    }
}

impl Frame {
    fn project(selection: &Selection, campaign: &Campaign, folder: &Path) -> Result<Self, String> {
        // An unsupported image can be omitted from a card; its URL is never
        // returned as a fallback. Explicit import still supports previous files.
        let public_image = |image: Option<&super::NpcImage>| {
            image.and_then(|image| FrameImage::from_url(&image.url, folder).ok())
        };
        selection.validate_budget()?;
        require_active_selection(selection, campaign)?;
        let frame = match selection {
            Selection::Blank {} => Self::Blank {},
            Selection::Scene { scene_id } => {
                let scene = campaign
                    .scenes
                    .iter()
                    .find(|scene| &scene.id == scene_id)
                    .ok_or("Scene not found in saved campaign.")?;
                let url = scene.public_image(folder)?;
                Self::Scene {
                    title: scene.public_title.clone(),
                    width: scene.width,
                    height: scene.height,
                    image: FrameImage::from_url(&url, folder)?,
                }
            }
            Selection::Npc { npc_id } => {
                let npc = campaign
                    .npcs
                    .iter()
                    .find(|npc| &npc.id == npc_id)
                    .ok_or("NPC not found in saved campaign.")?;
                check_card_text(&npc.name, &npc.presentation.player_description)?;
                Self::Npc {
                    name: npc.name.clone(),
                    description: npc.presentation.player_description.clone(),
                    portrait: public_image(npc.presentation.portrait.as_ref()),
                }
            }
            Selection::Location { location_id } => {
                let location = campaign
                    .locations
                    .iter()
                    .find(|location| &location.id == location_id)
                    .ok_or("Location not found in saved campaign.")?;
                check_card_text(&location.name, &location.public_description)?;
                Self::Location {
                    name: location.name.clone(),
                    description: location.public_description.clone(),
                    image: public_image(location.image.as_ref()),
                    links: campaign.player_link_reveals.summaries(
                        campaign,
                        super::party_knowledge::KnowledgeKind::Location,
                        location_id,
                    )?,
                }
            }
            Selection::Faction { faction_id } => {
                let faction = campaign
                    .factions
                    .iter()
                    .find(|faction| &faction.id == faction_id)
                    .ok_or("Faction not found in saved campaign.")?;
                check_card_text(&faction.name, &faction.description)?;
                Self::Faction {
                    name: faction.name.clone(),
                    description: faction.description.clone(),
                    image: public_image(faction.image.as_ref()),
                    links: campaign.player_link_reveals.summaries(
                        campaign,
                        super::party_knowledge::KnowledgeKind::Faction,
                        faction_id,
                    )?,
                }
            }
            Selection::Item { item_id } => {
                let card = explicit_saved_card(campaign, super::public_card::Kind::Item, item_id)?;
                Self::Item {
                    title: card.title.clone(),
                    description: card.description.clone(),
                }
            }
            Selection::Thread { thread_id } => {
                let card =
                    explicit_saved_card(campaign, super::public_card::Kind::Thread, thread_id)?;
                Self::Thread {
                    title: card.title.clone(),
                    description: card.description.clone(),
                }
            }
            Selection::Map { map_id } => {
                let map = campaign
                    .maps
                    .iter()
                    .find(|map| &map.id == map_id)
                    .ok_or("Map not found in saved campaign.")?;
                Self::project_map(map, campaign, folder)?
            }
            Selection::Directory { directory_kind } => {
                let mut budget =
                    JsonBudget::new(MAX_BASE_JSON_BYTES - COLLECTION_RESERVE, BASE_BUDGET_ERROR);
                let mut public_budget =
                    JsonBudget::new(MAX_BASE_JSON_BYTES - COLLECTION_RESERVE, BASE_BUDGET_ERROR);
                let mut entries = Vec::new();
                let mut total_summaries = 0usize;
                for source in campaign
                    .party_knowledge
                    .known_entries(campaign, *directory_kind)
                    .map_err(|e| e.to_string())?
                {
                    // known_entries already filters membership and archive
                    // status; do not rescan the full record collection per hit.
                    if source.record_id.is_empty() {
                        return Err("Invalid directory source identity.".into());
                    }
                    let links = match directory_kind {
                        DirectoryKind::Factions => {
                            Some(super::party_knowledge::KnowledgeKind::Faction)
                        }
                        DirectoryKind::Locations => {
                            Some(super::party_knowledge::KnowledgeKind::Location)
                        }
                        DirectoryKind::Characters => None,
                    }
                    .map(|kind| {
                        // `summaries` scans only the saved reveal set, bounded
                        // globally to MAX_LINKS; it never searches all records.
                        campaign
                            .player_link_reveals
                            .summaries(campaign, kind, source.record_id)
                    })
                    .transpose()?
                    .unwrap_or_default();
                    total_summaries = total_summaries
                        .checked_add(links.len())
                        .filter(|count| *count <= 2 * super::player_links::MAX_LINKS)
                        .ok_or("Directory relationship summary limit exceeded.")?;
                    // Check non-image text first without cloning.
                    let mut text_budget = JsonBudget::new(budget.remaining, BASE_BUDGET_ERROR);
                    text_budget.charge(&DirectoryEntryBudget {
                        name: source.name,
                        description: source.description,
                        image: None,
                        links: &links,
                    })?;
                    let mut wire_text_budget =
                        JsonBudget::new(public_budget.remaining, BASE_BUDGET_ERROR);
                    wire_text_budget.charge(&PublicDirectoryEntry {
                        name: source.name,
                        description: source.description,
                        image_url: None,
                        links: &links,
                    })?;
                    let image = public_image(source.image);
                    budget.charge(&DirectoryEntryBudget {
                        name: source.name,
                        description: source.description,
                        image: image.as_ref(),
                        links: &links,
                    })?;
                    budget.consume(1)?;
                    public_budget.charge(&PublicDirectoryEntry {
                        name: source.name,
                        description: source.description,
                        image_url: image.as_ref().map(|image| image.url.as_str()),
                        links: &links,
                    })?;
                    public_budget.consume(1)?;
                    entries.push(DirectoryEntry {
                        name: source.name.into(),
                        description: source.description.into(),
                        image,
                        links,
                    });
                }
                Self::Directory {
                    directory_kind: *directory_kind,
                    entries,
                }
            }
            Selection::Inventory {} => {
                let mut budget =
                    JsonBudget::new(MAX_BASE_JSON_BYTES - COLLECTION_RESERVE, BASE_BUDGET_ERROR);
                let mut entries = Vec::new();
                for entry in &campaign.inventory.entries {
                    budget.charge(&InventoryEntryBudget {
                        id: &entry.id,
                        name: &entry.name,
                        kind: &entry.kind,
                        quantity: entry.quantity,
                        note: &entry.note,
                    })?;
                    budget.consume(1)?;
                    entries.push(InventoryEntry {
                        id: entry.id.clone(),
                        name: entry.name.clone(),
                        kind: entry.kind.clone(),
                        quantity: entry.quantity,
                        note: entry.note.clone(),
                    });
                }
                Self::Inventory {
                    gold: campaign.inventory.gold,
                    entries,
                }
            }
        };
        frame.validate_budget()?;
        Ok(frame)
    }

    fn project_map(map: &CampaignMap, campaign: &Campaign, folder: &Path) -> Result<Self, String> {
        let url = if map.image.url.starts_with("data:") {
            Cow::Borrowed(map.image.url.as_str())
        } else {
            Cow::Owned(assets::read_player_image_data_url(
                &map.image.url,
                folder,
                MAX_PLAYER_IMAGE_URL_BYTES,
            )?)
        };
        let (_, encoded) = url.split_once(',').ok_or("Invalid map artwork data.")?;
        let tiles = map.visibility.fog.tiles()?;
        let public = campaign_media::redact_map_image_base64(
            encoded,
            map.width,
            map.height,
            map_visibility::FOG_RESOLUTION,
            tiles.as_bytes(),
        )?;
        let mut frame = Self::Map {
            title: map.visibility.title().to_owned(),
            width: public.width,
            height: public.height,
            image: FrameImage::from_url(&public.data_url, folder)?,
            markers: Vec::new(),
        };
        let markers = map_markers(map, campaign, &tiles, frame.remaining_budget()?)?;
        if let Self::Map {
            markers: stored, ..
        } = &mut frame
        {
            *stored = markers;
        }
        frame.validate_budget()?;
        Ok(frame)
    }

    fn matches(&self, selection: &Selection) -> bool {
        if let (
            Self::Directory {
                directory_kind: a, ..
            },
            Selection::Directory { directory_kind: b },
        ) = (self, selection)
        {
            return a == b;
        }
        matches!(
            (self, selection),
            (Self::Blank {}, Selection::Blank {})
                | (Self::Npc { .. }, Selection::Npc { .. })
                | (Self::Location { .. }, Selection::Location { .. })
                | (Self::Faction { .. }, Selection::Faction { .. })
                | (Self::Item { .. }, Selection::Item { .. })
                | (Self::Thread { .. }, Selection::Thread { .. })
                | (Self::Inventory { .. }, Selection::Inventory {})
                | (Self::Map { .. }, Selection::Map { .. })
                | (Self::Scene { .. }, Selection::Scene { .. })
        )
    }

    fn remaining_budget_with_limit(&self, limit: usize) -> Result<usize, String> {
        let mut stored = JsonBudget::new(limit, BASE_BUDGET_ERROR);
        stored.charge(self)?;
        let mut wire = JsonBudget::new(limit, BASE_BUDGET_ERROR);
        wire.charge(&self.public())?;
        Ok(stored.remaining.min(wire.remaining))
    }

    fn remaining_budget(&self) -> Result<usize, String> {
        self.remaining_budget_with_limit(MAX_BASE_JSON_BYTES)
    }

    fn validate_budget(&self) -> Result<(), String> {
        self.remaining_budget().map(|_| ())
    }

    fn validate_metadata(&self) -> Result<(), String> {
        self.validate_budget()?;
        match self {
            Self::Directory {
                directory_kind,
                entries,
            } => {
                let mut summary_count = 0usize;
                for entry in entries {
                    if entry.links.is_empty() {
                        continue;
                    }
                    let kind = match directory_kind {
                        DirectoryKind::Factions => super::party_knowledge::KnowledgeKind::Faction,
                        DirectoryKind::Locations => super::party_knowledge::KnowledgeKind::Location,
                        DirectoryKind::Characters => {
                            return Err(
                                "Character directories may not contain public relationships."
                                    .into(),
                            );
                        }
                    };
                    super::player_links::validate_summaries(&entry.links, kind)?;
                    summary_count = summary_count
                        .checked_add(entry.links.len())
                        .filter(|count| *count <= 2 * super::player_links::MAX_LINKS)
                        .ok_or("Directory relationship summary limit exceeded.")?;
                }
            }
            Self::Location { links, .. } => super::player_links::validate_summaries(
                links,
                super::party_knowledge::KnowledgeKind::Location,
            )?,
            Self::Faction { links, .. } => super::player_links::validate_summaries(
                links,
                super::party_knowledge::KnowledgeKind::Faction,
            )?,
            _ => {}
        }
        if let Self::Item { title, description } | Self::Thread { title, description } = self {
            super::public_card::validate_text(title, description)?;
        }
        if let Self::Map {
            title,
            width,
            height,
            markers,
            ..
        } = self
        {
            map_visibility::validate_public_title(title)?;
            if *width == 0
                || *height == 0
                || *width > 16_383
                || *height > 16_383
                || u64::from(*width) * u64::from(*height) > 40_000_000
            {
                return Err("Invalid player map dimensions.".into());
            }
            for marker in markers {
                marker.validate()?;
            }
        }
        if let Self::Scene {
            title,
            width,
            height,
            ..
        } = self
        {
            super::scene::validate_dimensions(*width, *height)?;
            if title
                .as_ref()
                .is_some_and(|title| title.trim().is_empty() || title.len() > 512)
            {
                return Err("Invalid public scene title.".into());
            }
        }
        Ok(())
    }

    fn validate(&self) -> Result<(), String> {
        self.validate_metadata()?;
        match self {
            Self::Directory { entries, .. } => {
                for entry in entries {
                    if let Some(image) = &entry.image {
                        image.validate()?;
                    }
                }
            }
            Self::Npc {
                portrait: Some(image),
                ..
            }
            | Self::Location {
                image: Some(image), ..
            }
            | Self::Faction {
                image: Some(image), ..
            } => image.validate()?,
            Self::Scene { image, .. } => {
                if !image.url.starts_with("data:image/webp;base64,") {
                    return Err(
                        "Player scene checkpoint needs a prepared still WebP raster.".into(),
                    );
                }
                image.validate()?;
            }
            Self::Map { image, .. } => {
                if !image.url.starts_with("data:image/webp;base64,") {
                    return Err("Player map checkpoint needs a redacted WebP raster.".into());
                }
                image.validate()?;
            }
            _ => {}
        }
        Ok(())
    }

    fn validate_stored_images(&self) -> Result<(), String> {
        let image_ref =
            |image: &FrameImage| assets::validate_player_asset_reference(&image.url).map(|_| ());
        match self {
            Self::Directory { entries, .. } => {
                for entry in entries {
                    if let Some(image) = &entry.image {
                        image_ref(image)?;
                    }
                }
            }
            Self::Npc {
                portrait: Some(image),
                ..
            }
            | Self::Location {
                image: Some(image), ..
            }
            | Self::Faction {
                image: Some(image), ..
            } => image_ref(image)?,
            Self::Scene { image, .. }
                if assets::validate_player_asset_reference(&image.url)? != "image/webp" =>
            {
                return Err("Player scene checkpoint needs a prepared still WebP raster.".into());
            }
            Self::Map { image, .. }
                if assets::validate_player_asset_reference(&image.url)? != "image/webp" =>
            {
                return Err("Player map checkpoint needs a redacted WebP raster.".into());
            }
            _ => {}
        }
        Ok(())
    }

    /// Only typed image fields may hydrate, under a cumulative encoded budget.
    fn hydrate(&mut self, folder: &Path) -> Result<(), String> {
        self.validate_metadata()?;
        self.validate_stored_images()?;
        let mut remaining = self.remaining_budget()?;
        let mut hydrate = |image: &mut FrameImage| -> Result<(), String> {
            let max_url_bytes = remaining
                .checked_add(image.url.len())
                .ok_or(BASE_BUDGET_ERROR)?;
            let url = assets::read_player_image_data_url(&image.url, folder, max_url_bytes)?;
            remaining = max_url_bytes
                .checked_sub(url.len())
                .ok_or(BASE_BUDGET_ERROR)?;
            image.url = url;
            Ok(())
        };
        match self {
            Self::Directory { entries, .. } => {
                for entry in entries {
                    if let Some(image) = &mut entry.image {
                        hydrate(image)?;
                    }
                }
            }
            Self::Npc {
                portrait: Some(image),
                ..
            }
            | Self::Location {
                image: Some(image), ..
            }
            | Self::Faction {
                image: Some(image), ..
            } => hydrate(image)?,
            Self::Map { image, .. } | Self::Scene { image, .. } => hydrate(image)?,
            _ => {}
        }
        self.validate()
    }

    /// A persisted map frame was loaded from disk, not generated by this
    /// runtime. Verify its actual redacted raster at that trust boundary.
    fn validate_loaded_raster(&self) -> Result<(), String> {
        if let Self::Map {
            width,
            height,
            image,
            ..
        } = self
        {
            let encoded = image
                .url
                .strip_prefix("data:image/webp;base64,")
                .ok_or("Player map checkpoint needs a redacted WebP raster.")?;
            campaign_media::validate_player_map_raster_base64(encoded, *width, *height)?;
        }
        if let Self::Scene {
            width,
            height,
            image,
            ..
        } = self
        {
            super::scene::validate_loaded_raster(&image.url, *width, *height)?;
        }
        Ok(())
    }

    /// Shape matches the stateless public card endpoints, not storage's image
    /// node representation. The player never receives the checkpoint itself.
    fn public(&self) -> PublicFrame<'_> {
        match self {
            Self::Blank {} => PublicFrame::Blank {},
            Self::Scene {
                title,
                width,
                height,
                image,
            } => PublicFrame::Scene {
                title: title.as_deref(),
                width: *width,
                height: *height,
                image_url: &image.url,
            },
            Self::Npc {
                name,
                description,
                portrait,
            } => PublicFrame::Npc {
                name,
                description,
                portrait_url: portrait.as_ref().map(|i| i.url.as_str()),
            },
            Self::Location {
                name,
                description,
                image,
                links,
            } => PublicFrame::Location {
                name,
                description,
                image_url: image.as_ref().map(|i| i.url.as_str()),
                links,
            },
            Self::Faction {
                name,
                description,
                image,
                links,
            } => PublicFrame::Faction {
                name,
                description,
                image_url: image.as_ref().map(|i| i.url.as_str()),
                links,
            },
            Self::Item { title, description } => PublicFrame::Item { title, description },
            Self::Thread { title, description } => PublicFrame::Thread { title, description },
            Self::Directory {
                directory_kind,
                entries,
            } => PublicFrame::Directory {
                directory_kind: *directory_kind,
                entries: PublicDirectoryEntries(entries),
            },
            Self::Inventory { gold, entries } => PublicFrame::Inventory {
                inventory: PublicInventory {
                    gold: *gold,
                    entries,
                },
            },
            Self::Map {
                title,
                width,
                height,
                image,
                markers,
            } => PublicFrame::Map {
                title,
                width: *width,
                height: *height,
                image_url: &image.url,
                markers,
            },
        }
    }

    #[cfg(test)]
    fn output(&self) -> Value {
        serde_json::to_value(self.public()).expect("public frame serializes")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LinkEvidence {
    link: super::player_links::Link,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    revoked: bool,
}

fn selected_link_owner(
    selection: &Selection,
) -> Option<(super::party_knowledge::KnowledgeKind, &str)> {
    use super::party_knowledge::KnowledgeKind;
    match selection {
        Selection::Faction { faction_id } => Some((KnowledgeKind::Faction, faction_id)),
        Selection::Location { location_id } => Some((KnowledgeKind::Location, location_id)),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SelectedFrame {
    selection: Selection,
    frame: Frame,
    // GM checkpoint metadata only. A held map can predate archive/delete;
    // a held explicit card can predate saved reveal revocation. Preserve
    // its Live bytes while paused, but never expose the stale frame again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    lifecycle_invalidated: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    link_evidence: Vec<LinkEvidence>,
    #[serde(default, skip_serializing_if = "Layers::is_default")]
    layers: Layers,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    viewport: Option<Viewport>,
}

impl SelectedFrame {
    fn project(selection: Selection, campaign: &Campaign, folder: &Path) -> Result<Self, String> {
        let frame = Frame::project(&selection, campaign, folder)?;
        let link_evidence = if let Some((kind, id)) = selected_link_owner(&selection) {
            campaign
                .player_link_reveals
                .pairs(campaign, kind, id)?
                .into_iter()
                .map(|(link, _)| LinkEvidence {
                    link,
                    revoked: false,
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok(Self {
            selection,
            frame,
            lifecycle_invalidated: false,
            link_evidence,
            layers: Layers::default(),
            viewport: None,
        })
    }

    fn replace_base(&mut self, mut base: Self) {
        if base.selection == self.selection {
            base.viewport = self.viewport;
        }
        std::mem::swap(&mut base.layers, &mut self.layers);
        *self = base;
        self.layers.retarget_hint(current_view(&self.selection));
    }

    fn invalidate_revoked_cards(&mut self, previous: &Campaign, campaign: &Campaign) -> bool {
        let revoked = public_card_revoked(&self.selection, previous, campaign);
        if revoked {
            self.lifecycle_invalidated = true;
        }
        self.layers.invalidate_revoked_card(previous, campaign) || revoked
    }

    fn link_summaries(&self) -> &[super::player_links::Summary] {
        match &self.frame {
            Frame::Location { links, .. } | Frame::Faction { links, .. } => links,
            _ => &[],
        }
    }

    fn filter_link_metadata(&mut self, campaign: &Campaign) -> Result<(), String> {
        self.validate_link_evidence()?;
        self.invalidate_changed_links(campaign)?;
        let links = match &mut self.frame {
            Frame::Location { links, .. } | Frame::Faction { links, .. } => links,
            _ => return Ok(()),
        };
        let mut kept = Vec::new();
        let mut evidence = Vec::new();
        for (summary, item) in std::mem::take(links)
            .into_iter()
            .zip(std::mem::take(&mut self.link_evidence))
        {
            if !item.revoked {
                kept.push(summary);
                evidence.push(item);
            }
        }
        *links = kept;
        self.link_evidence = evidence;
        self.frame.validate_metadata()
    }

    fn invalidate_changed_links(&mut self, campaign: &Campaign) -> Result<bool, String> {
        self.validate_link_evidence()?;
        if self.link_evidence.is_empty() {
            return Ok(false);
        }
        let (kind, id) = selected_link_owner(&self.selection).expect("validated link owner");
        let fresh = campaign.player_link_reveals.pairs(campaign, kind, id)?;
        let links = match &self.frame {
            Frame::Location { links, .. } | Frame::Faction { links, .. } => links,
            _ => unreachable!("validated link frame"),
        };
        let mut changed = false;
        for (summary, item) in links.iter().zip(&mut self.link_evidence) {
            if !item.revoked
                && !fresh
                    .iter()
                    .any(|(link, projected)| *link == item.link && projected == summary)
            {
                item.revoked = true;
                changed = true;
            }
        }
        Ok(changed)
    }

    fn validate_link_evidence(&self) -> Result<(), String> {
        let links = self.link_summaries();
        if links.len() != self.link_evidence.len() {
            return Err("Checkpoint public link evidence does not match frame.".into());
        }
        if links.is_empty() {
            return Ok(());
        }
        let (kind, id) =
            selected_link_owner(&self.selection).ok_or("Checkpoint links need matching owner.")?;
        let mut seen = std::collections::BTreeSet::new();
        for (summary, item) in links.iter().zip(&self.link_evidence) {
            item.link.validate_identity()?;
            if !seen.insert(&item.link)
                || !item
                    .link
                    .target_for(kind, id)
                    .is_some_and(|(relation, _, _)| relation == summary.kind)
            {
                return Err("Invalid exact player link evidence.".into());
            }
        }
        Ok(())
    }

    fn validate_metadata(&self) -> Result<(), String> {
        self.selection.validate_budget()?;
        Viewport::validate_stored(self.viewport, &self.selection)?;
        if !self.frame.matches(&self.selection) {
            return Err("Checkpoint selection and public frame kinds do not agree.".into());
        }
        self.validate_link_evidence()?;
        if self.lifecycle_invalidated
            && !matches!(self.selection, Selection::Map { .. })
            && !is_explicit_public_card(&self.selection)
        {
            return Err(
                "Only a held map or explicit public card can have invalidated lifecycle metadata."
                    .into(),
            );
        }
        self.frame.validate_metadata()?;
        self.layers.validate_metadata()
    }

    fn validate(&self) -> Result<(), String> {
        self.validate_metadata()?;
        self.frame.validate()?;
        self.layers.validate()
    }
}

/// Durable state contains frozen owned frames as well as GM-only selectors.
/// The active output handle and monotonic timer start never persist.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Checkpoint {
    paused: bool,
    live: SelectedFrame,
    next: SelectedFrame,
    elapsed_ms: u64,
    #[serde(default, skip_serializing_if = "Tabs::is_default")]
    tabs: Tabs,
}

impl Checkpoint {
    /// A legacy snapshot write may remove records while no presenter is
    /// running. Keep its historical asset references intact, but require
    /// re-projection before a later Play/Resume/Discard can expose those maps.
    #[cfg(feature = "legacy-sqlite")]
    pub(super) fn invalidate_legacy_map_frames(&mut self) -> bool {
        let mut changed = false;
        for selected in [&mut self.live, &mut self.next] {
            if matches!(selected.selection, Selection::Map { .. })
                && !selected.lifecycle_invalidated
            {
                selected.lifecycle_invalidated = true;
                changed = true;
            }
        }
        changed
    }

    #[cfg(feature = "legacy-sqlite")]
    pub(super) fn invalidate_legacy_links(&mut self, campaign: &Campaign) -> Result<bool, String> {
        let mut changed = false;
        for selected in [&mut self.live, &mut self.next] {
            changed |= selected.invalidate_changed_links(campaign)?;
        }
        Ok(changed)
    }

    pub(super) fn validate_version(version: i64, document: &str) -> Result<(), String> {
        if document.len() > MAX_CHECKPOINT_JSON_BYTES {
            return Err("Presenter checkpoint exceeds its serialized byte limit.".into());
        }
        if version < 30 {
            let raw: serde_json::Value =
                serde_json::from_str(document).map_err(|e| e.to_string())?;
            if ["live", "next"]
                .into_iter()
                .any(|side| raw[side]["layers"].get("temporaryImageSpotlight").is_some())
            {
                return Err(
                    "Temporary note image spotlight requires campaign database version 30.".into(),
                );
            }
        }
        Ok(())
    }
    /// Bound raw checkpoint bytes before deserializing nested frame metadata.
    pub(super) fn decode(document: &str) -> Result<Self, String> {
        if document.len() > MAX_CHECKPOINT_JSON_BYTES {
            return Err("Presenter checkpoint exceeds the serialized byte limit.".into());
        }
        serde_json::from_str(document).map_err(|error| error.to_string())
    }

    fn validate_metadata(&self) -> Result<(), String> {
        self.live.validate_metadata()?;
        self.next.validate_metadata()?;
        self.tabs
            .validate(&self.next.selection, self.next.viewport)?;
        if !self.paused && self.live != self.next {
            return Err("Non-paused checkpoint must have identical Live and Next.".into());
        }
        Ok(())
    }

    pub(super) fn hydrate(&mut self, folder: &Path) -> Result<(), String> {
        // Both sides must pass complete metadata checks before any asset read.
        self.validate_metadata()?;
        for side in [&self.live, &self.next] {
            side.frame.validate_stored_images()?;
            side.layers.validate_stored_images()?;
        }
        self.live.frame.hydrate(folder)?;
        self.live.layers.hydrate(folder)?;
        self.next.frame.hydrate(folder)?;
        self.next.layers.hydrate(folder)?;
        Ok(())
    }

    pub(super) fn validate_status_budget(&self, campaign_id: &str) -> Result<(), String> {
        // Bound the campaign ID separately, then count the actual borrowed
        // public and GM status shape with worst-case numeric field lengths.
        JsonBudget::new(
            MAX_SELECTOR_JSON_BYTES,
            "Presenter campaign ID exceeds the 1 MiB serialized byte limit.",
        )
        .charge(&campaign_id)?;
        let status = PresenterStatus::new(
            self,
            campaign_id,
            u64::MAX,
            PlaybackStatus::Stopped,
            u64::MAX,
            0,
        );
        JsonBudget::new(
            MAX_STATUS_JSON_BYTES,
            "Presenter status exceeds the 127 MiB serialized response limit.",
        )
        .charge(&status)
    }

    pub(super) fn validate_loaded(&self) -> Result<(), String> {
        self.validate()?;
        self.live.frame.validate_loaded_raster()?;
        if self.next.frame != self.live.frame {
            self.next.frame.validate_loaded_raster()?;
        }
        Ok(())
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        self.live.validate()?;
        self.next.validate()?;
        self.tabs
            .validate(&self.next.selection, self.next.viewport)?;
        if !self.paused && self.live != self.next {
            return Err("Non-paused checkpoint must have identical Live and Next.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub(super) enum Action {
    Play,
    Pause,
    Resume,
    Stop,
    Discard,
    New,
    Stage,
    Layer(LayerAction),
    Tabs(TabsAction),
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
enum PlaybackStatus {
    Stopped,
    Paused,
    Live,
}

/// Successful GM-only status and mutation result. Public Live/Next frames
/// retain the independent public renderer contract; selectors and controls
/// are available only in the GM envelope.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PresenterStatus<'a> {
    campaign_id: &'a str,
    presentation_revision: u64,
    status: PlaybackStatus,
    checkpoint_paused: bool,
    elapsed_ms: u64,
    live_selection: &'a Selection,
    next_selection: &'a Selection,
    live: LayerOutput<'a>,
    next: LayerOutput<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "tabs::TabsView<'static>")]
    tabs: Option<tabs::TabsView<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "layers::LayerControls<'static>")]
    live_layers: Option<layers::LayerControls<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "layers::LayerControls<'static>")]
    next_layers: Option<layers::LayerControls<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    live_hint_remaining_ms: Option<Option<u64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_hint_remaining_ms: Option<Option<u64>>,
}
impl<'a> PresenterStatus<'a> {
    fn new(
        checkpoint: &'a Checkpoint,
        campaign_id: &'a str,
        revision: u64,
        status: PlaybackStatus,
        elapsed_ms: u64,
        hint_elapsed: u64,
    ) -> Self {
        let configured =
            !checkpoint.live.layers.is_default() || !checkpoint.next.layers.is_default();
        Self {
            campaign_id,
            presentation_revision: revision,
            status,
            checkpoint_paused: checkpoint.paused,
            elapsed_ms,
            live_selection: &checkpoint.live.selection,
            next_selection: &checkpoint.next.selection,
            live: checkpoint
                .live
                .layers
                .public(&checkpoint.live.frame, checkpoint.live.viewport),
            next: checkpoint
                .next
                .layers
                .public(&checkpoint.next.frame, checkpoint.next.viewport),
            tabs: (!checkpoint.tabs.is_default()).then(|| checkpoint.tabs.view()),
            live_layers: configured.then(|| checkpoint.live.layers.controls()),
            next_layers: configured.then(|| checkpoint.next.layers.controls()),
            live_hint_remaining_ms: configured
                .then(|| checkpoint.live.layers.hint_remaining_ms(hint_elapsed)),
            next_hint_remaining_ms: configured.then(|| {
                checkpoint
                    .next
                    .layers
                    .hint_remaining_ms(if checkpoint.paused { 0 } else { hint_elapsed })
            }),
        }
    }
}

/// One runtime per campaign host. Candidate transitions are persisted before
/// replacing this value; a rejected or failed action never alters the output.
#[derive(Debug, Clone, Default)]
pub(super) struct Presenter {
    pub(super) revision: u64,
    checkpoint: Checkpoint,
    started: Option<Instant>,
    hint_started: Option<Instant>,
}

impl Presenter {
    pub(super) fn restore(&mut self, checkpoint: Checkpoint) {
        self.revision += 1;
        self.checkpoint = checkpoint;
        self.started = None;
        self.hint_started = None;
    }

    pub(super) fn active(&self) -> bool {
        self.started.is_some()
    }

    pub(super) fn elapsed_ms(&self, now: Instant) -> u64 {
        let current_ms = self
            .started
            .map_or(0, |start| now.saturating_duration_since(start).as_millis());
        self.checkpoint
            .elapsed_ms
            .saturating_add(u64::try_from(current_ms).unwrap_or(u64::MAX))
    }

    fn fold_timer(&mut self, now: Instant) {
        self.checkpoint.elapsed_ms = self.elapsed_ms(now);
        if self.active() {
            self.started = Some(now);
        }
    }

    /// Persist accumulated playback time at a bounded cadence without a
    /// semantic transition. Paused output still accrues presentation time,
    /// but its independently held hint clock never advances. The caller must
    /// commit the candidate checkpoint before adopting its clock anchors.
    pub(super) fn heartbeat(
        &self,
        campaign_id: &str,
        now: Instant,
    ) -> Result<Option<Self>, String> {
        const CADENCE: std::time::Duration = std::time::Duration::from_secs(5);
        let Some(started) = self.started else {
            return Ok(None);
        };
        if now.saturating_duration_since(started) < CADENCE {
            return Ok(None);
        }
        let mut candidate = self.clone();
        candidate.checkpoint.elapsed_ms = self.elapsed_ms(now);
        // Keep the sub-millisecond remainder in the running clock rather
        // than discarding it on each periodic fold.
        let elapsed = now.saturating_duration_since(started);
        let whole_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        candidate.started = started.checked_add(std::time::Duration::from_millis(whole_ms));
        if candidate.started.is_none() {
            candidate.started = Some(now);
        }
        if !self.checkpoint.paused {
            let hint_elapsed = self.hint_elapsed_ms(now);
            if let Some(hint_started) = self.hint_started {
                let due = self.checkpoint.live.layers.hint_remaining_ms(hint_elapsed) == Some(0);
                candidate.fold_hint(hint_elapsed);
                // Durable visible cues keep a positive duration (existing
                // checkpoint format). A due cue still reports zero in the
                // running host, so the next explicit expiry tick is not
                // postponed by the heartbeat. This never removes a public
                // layer or changes semantic revision.
                candidate.hint_started = if due {
                    now.checked_sub(std::time::Duration::from_millis(1))
                } else {
                    hint_started.checked_add(std::time::Duration::from_millis(hint_elapsed))
                };
                if candidate.hint_started.is_none() {
                    candidate.hint_started = Some(now);
                }
            }
        }
        candidate.checkpoint.validate_metadata()?;
        candidate.checkpoint.validate_status_budget(campaign_id)?;
        Ok(Some(candidate))
    }

    fn hint_elapsed_ms(&self, now: Instant) -> u64 {
        self.hint_started.map_or(0, |start| {
            u64::try_from(now.saturating_duration_since(start).as_millis()).unwrap_or(u64::MAX)
        })
    }

    // Fold only when a meaningful candidate checkpoint is being committed.
    // This leaves queries and early ticks entirely read-only.
    fn fold_hint(&mut self, elapsed: u64) {
        self.checkpoint.live.layers.fold_hint(elapsed);
        if !self.checkpoint.paused {
            self.checkpoint.next = self.checkpoint.live.clone();
        } else {
            // The caller only folds a newly paused frame. While already
            // paused the elapsed hint time is zero and Next is independent.
            self.checkpoint.next.layers.fold_hint(elapsed);
        }
    }

    fn restart_hint_clock(&mut self, now: Instant) {
        self.hint_started = (self.active()
            && !self.checkpoint.paused
            && self.checkpoint.live.layers.hint_remaining_ms(0).is_some())
        .then_some(now);
    }

    pub(super) fn checkpoint(&self) -> &Checkpoint {
        &self.checkpoint
    }

    fn status_view<'a>(&'a self, campaign_id: &'a str, now: Instant) -> PresenterStatus<'a> {
        PresenterStatus::new(
            &self.checkpoint,
            campaign_id,
            self.revision,
            if !self.active() {
                PlaybackStatus::Stopped
            } else if self.checkpoint.paused {
                PlaybackStatus::Paused
            } else {
                PlaybackStatus::Live
            },
            self.elapsed_ms(now),
            self.hint_elapsed_ms(now),
        )
    }

    #[cfg(test)]
    pub(super) fn status(&self, now: Instant) -> Value {
        serde_json::to_value(self.status_view("test-campaign", now))
            .expect("Presenter status serializes")
    }

    pub(super) fn status_for_campaign(
        &self,
        campaign_id: &str,
        now: Instant,
    ) -> Result<Value, String> {
        let status = self.status_view(campaign_id, now);
        JsonBudget::new(
            MAX_STATUS_JSON_BYTES,
            "Presenter status exceeds the 127 MiB serialized response limit.",
        )
        .charge(&status)?;
        serde_json::to_value(status).map_err(|error| error.to_string())
    }

    pub(super) fn navigation_view<'a>(
        &'a self,
        campaign_id: &'a str,
        saved: Option<&Campaign>,
    ) -> Result<NavigationView<'a>, String> {
        let view = self
            .checkpoint
            .tabs
            .navigation_view(campaign_id, self.revision, |selection| {
                saved.is_some_and(|campaign| selection_available(selection, campaign))
            });
        JsonBudget::new(
            2 * 1024 * 1024,
            "Presenter navigation response exceeds 2 MiB.",
        )
        .charge(&view)?;
        Ok(view)
    }

    pub(super) fn live(&self) -> Value {
        let selected = &self.checkpoint.live;
        serde_json::to_value(LiveResult(
            self.active()
                .then(|| selected.layers.public(&selected.frame, selected.viewport)),
        ))
        .expect("player frame serializes")
    }

    fn stage_base(
        &mut self,
        selection: Selection,
        tab_viewport: Option<Option<Viewport>>,
        campaign: &Campaign,
        folder: &Path,
    ) -> Result<bool, String> {
        let changed_base = selection != self.checkpoint.next.selection;
        let base = SelectedFrame::project(selection, campaign, folder)?;
        self.checkpoint.next.replace_base(base);
        if let Some(viewport) = tab_viewport {
            self.checkpoint.next.viewport = viewport;
        }
        let mut fresh_hint = false;
        if !self.checkpoint.paused {
            if changed_base {
                self.checkpoint
                    .next
                    .layers
                    .show_hint(current_view(&self.checkpoint.next.selection));
                fresh_hint = self.checkpoint.next.layers.hint_remaining_ms(0).is_some();
            }
            self.checkpoint.live = self.checkpoint.next.clone();
        }
        Ok(fresh_hint)
    }

    /// Semantic update against saved records, never uncommitted authoring edits.
    pub(super) fn transition(
        &self,
        action: Action,
        selection: Option<Selection>,
        campaign: &Campaign,
        folder: &Path,
        now: Instant,
    ) -> Result<Self, String> {
        let mut next = self.clone();
        let reset = matches!(&action, Action::New);
        let elapsed_hint = self.hint_elapsed_ms(now);
        let mut fresh_hint = false;
        match action {
            Action::Play if !next.active() => {
                // Restart is a new exposure, unlike the active paused Live.
                for selected in [&mut next.checkpoint.live, &mut next.checkpoint.next] {
                    revalidate_for_exposure(selected, campaign, folder)?;
                }
                next.started = Some(now);
            }
            Action::Pause if next.active() && !next.checkpoint.paused => {
                next.checkpoint.paused = true;
                next.checkpoint.next = next.checkpoint.live.clone();
            }
            Action::Resume if next.active() && next.checkpoint.paused => {
                // Validate before new exposure. An ordinary deliberately
                // discarded frozen frame remains exact; lifecycle-invalidated
                // maps instead reproject to remove historical stale markers.
                let refreshed =
                    revalidate_for_exposure(&mut next.checkpoint.next, campaign, folder)?;
                if !refreshed {
                    // Preserve the prior Resume validation for ordinary held
                    // frames without replacing their exact historical bytes.
                    Frame::project(&next.checkpoint.next.selection, campaign, folder)?;
                }
                next.checkpoint
                    .next
                    .layers
                    .show_hint(current_view(&next.checkpoint.next.selection));
                fresh_hint = next.checkpoint.next.layers.hint_remaining_ms(0).is_some();
                next.checkpoint.live = next.checkpoint.next.clone();
                next.checkpoint.paused = false;
            }
            Action::Discard if next.checkpoint.paused => {
                next.checkpoint.next = next.checkpoint.live.clone();
                if next.checkpoint.next.lifecycle_invalidated
                    || !selection_available(&next.checkpoint.next.selection, campaign)
                {
                    revalidate_for_exposure(&mut next.checkpoint.next, campaign, folder)?;
                }
                next.checkpoint.next.filter_link_metadata(campaign)?;
                next.checkpoint
                    .next
                    .layers
                    .revalidate_for_exposure(campaign);
                if next.checkpoint.next.selection == next.checkpoint.live.selection {
                    next.checkpoint.tabs.select(&next.checkpoint.next.selection);
                    next.checkpoint
                        .tabs
                        .set_active_viewport(next.checkpoint.next.viewport);
                } else {
                    // Redaction is a safety fallback, never a deliberate
                    // navigation to another open tab (including Blank).
                    next.checkpoint.tabs.clear_active();
                }
            }
            Action::Stop if next.active() => {
                next.fold_timer(now);
                next.started = None;
            }
            Action::New => {
                let mut tabs = std::mem::take(&mut next.checkpoint.tabs);
                tabs.clear_active();
                next.checkpoint = Checkpoint {
                    tabs,
                    ..Checkpoint::default()
                };
                if next.active() {
                    next.started = Some(now);
                }
            }
            Action::Stage => {
                let selection = selection.ok_or("A stage selection is required.")?;
                let viewport = next.checkpoint.tabs.select_deliberate(&selection);
                fresh_hint = next.stage_base(selection, viewport, campaign, folder)?;
            }
            Action::Tabs(action) => match action {
                TabsAction::Open { selection } => {
                    let viewport = next.checkpoint.tabs.open(selection.clone())?;
                    fresh_hint = next.stage_base(selection, Some(viewport), campaign, folder)?;
                }
                TabsAction::Activate { tab_id } => {
                    let (selection, viewport) = next.checkpoint.tabs.activate(tab_id)?;
                    fresh_hint = next.stage_base(selection, Some(viewport), campaign, folder)?;
                }
                TabsAction::Navigate { direction } => {
                    if let Some((selection, viewport)) =
                        next.checkpoint.tabs.navigate(direction, |selection| {
                            selection_available(selection, campaign)
                        })?
                    {
                        fresh_hint =
                            next.stage_base(selection, Some(viewport), campaign, folder)?;
                    }
                }
                TabsAction::Reopen { tab_id } => {
                    if let Some((selection, viewport)) = next
                        .checkpoint
                        .tabs
                        .reopen(tab_id, |selection| selection_available(selection, campaign))?
                    {
                        fresh_hint =
                            next.stage_base(selection, Some(viewport), campaign, folder)?;
                    }
                }
                TabsAction::Close { tab_id } => next.checkpoint.tabs.close(tab_id)?,
                TabsAction::Reorder { tab_ids } => next.checkpoint.tabs.reorder(tab_ids)?,
                TabsAction::SetViewport { viewport } => {
                    let viewport = Viewport::normalize(
                        viewport.into_option(),
                        &next.checkpoint.next.selection,
                    )?;
                    next.checkpoint.next.viewport = viewport;
                    next.checkpoint.tabs.set_active_viewport(viewport);
                    if !next.checkpoint.paused {
                        next.checkpoint.live = next.checkpoint.next.clone();
                    }
                }
            },
            Action::Layer(action) => {
                let current = current_view(&next.checkpoint.next.selection);
                let layers = &mut next.checkpoint.next.layers;
                match action {
                    LayerAction::SetSpotlight { selection } => {
                        layers.set_spotlight(selection, campaign, folder)?
                    }
                    LayerAction::SetNoteImageSpotlight {
                        source,
                        expected_sha256,
                        confirmed,
                        ..
                    } => {
                        if !confirmed {
                            return Err("Confirm the exact preview before presenting.".into());
                        }
                        layers.set_note_image_spotlight(
                            &source,
                            &expected_sha256,
                            campaign,
                            folder,
                        )?
                    }
                    LayerAction::DismissSpotlight {} => layers.dismiss_spotlight(),
                    LayerAction::SetPresence { settings } => {
                        layers.set_presence(settings, campaign, folder)?
                    }
                    LayerAction::ConfigureHint { enabled_views } => {
                        layers.configure_hint(enabled_views, current)?
                    }
                    LayerAction::ShowHint {} => {
                        layers.show_hint(current);
                        fresh_hint = layers.hint_remaining_ms(0).is_some();
                    }
                    LayerAction::DismissHint {} => layers.dismiss_hint(),
                    LayerAction::TickHint {} => {
                        if !next.active() || next.checkpoint.paused {
                            return Ok(next);
                        }
                        next.checkpoint.next.layers.tick_hint(elapsed_hint);
                    }
                }
                if !next.checkpoint.paused {
                    next.checkpoint.live = next.checkpoint.next.clone();
                }
            }
            // These operations are idempotent when already in their desired state.
            Action::Play | Action::Stop => return Ok(next),
            _ => return Err("Action is not available in this presentation state.".into()),
        }
        next.checkpoint.tabs.reconcile(
            &next.checkpoint.next.selection,
            next.checkpoint.next.viewport,
        );
        let changed = self.active() != next.active()
            || self.checkpoint != next.checkpoint
            || reset
            || (fresh_hint && elapsed_hint > 0);
        if changed {
            if !fresh_hint && elapsed_hint > 0 {
                next.fold_hint(elapsed_hint);
            }
            next.checkpoint.validate_metadata()?;
            next.checkpoint.validate_status_budget(&campaign.id)?;
            next.restart_hint_clock(now);
            next.fold_timer(now);
            next.revision += 1;
        }
        Ok(next)
    }

    /// Called only as part of a successful campaign save; no change from
    /// private/unsaved edits or unrelated records.
    pub(super) fn refresh(
        &self,
        previous: &Campaign,
        campaign: &Campaign,
        folder: &Path,
        now: Instant,
    ) -> Result<Self, String> {
        let mut next = self.clone();
        let lifecycle_destructive = super::record_lifecycle::destructive_change(previous, campaign);
        let revoked_live = next
            .checkpoint
            .live
            .invalidate_revoked_cards(previous, campaign);
        let revoked_next = next
            .checkpoint
            .next
            .invalidate_revoked_cards(previous, campaign);
        let invalid_live = next.checkpoint.live.invalidate_changed_links(campaign)?;
        let invalid_next = next.checkpoint.next.invalidate_changed_links(campaign)?;
        let destructive = lifecycle_destructive || revoked_live || revoked_next;
        if !self.active() && !destructive {
            if invalid_live || invalid_next {
                next.checkpoint.validate_metadata()?;
                next.checkpoint.validate_status_budget(&campaign.id)?;
                next.revision += 1;
            }
            return Ok(next);
        }
        // A held historical map may contain markers no longer present in the
        // immediately preceding saved campaign. Any saved archive or delete
        // invalidates this snapshot for future exposure, without changing
        // the active paused output. Ordinary saves keep exact frozen frames.
        if lifecycle_destructive {
            if matches!(next.checkpoint.live.selection, Selection::Map { .. }) {
                next.checkpoint.live.lifecycle_invalidated = true;
            }
            if matches!(next.checkpoint.next.selection, Selection::Map { .. }) {
                next.checkpoint.next.lifecycle_invalidated = true;
            }
        }
        if !self.active() && selected_link_owner(&next.checkpoint.next.selection).is_some() {
            revalidate_for_exposure(&mut next.checkpoint.next, campaign, folder)?;
        } else {
            refresh_selected(&mut next.checkpoint.next, previous, campaign, folder)?;
        }
        next.checkpoint
            .next
            .layers
            .refresh(previous, campaign, folder)?;
        if !next.checkpoint.paused {
            next.checkpoint.live = next.checkpoint.next.clone();
        } else if destructive && !next.active() {
            // Stopped means no active audience hold. Both checkpoints must
            // be safe for the next Play, even if the checkpoint is paused.
            revalidate_for_exposure(&mut next.checkpoint.live, campaign, folder)?;
        }
        next.checkpoint.tabs.reconcile(
            &next.checkpoint.next.selection,
            next.checkpoint.next.viewport,
        );
        if self.checkpoint != next.checkpoint {
            next.fold_hint(self.hint_elapsed_ms(now));
            next.checkpoint.validate_metadata()?;
            next.checkpoint.validate_status_budget(&campaign.id)?;
            next.restart_hint_clock(now);
            next.fold_timer(now);
            next.revision += 1;
        }
        Ok(next)
    }
}

fn current_view(selection: &Selection) -> Option<AvailableView> {
    Some(match selection {
        Selection::Blank {} | Selection::Item { .. } | Selection::Thread { .. } => return None,
        Selection::Npc { .. } => AvailableView::Characters,
        Selection::Location { .. } => AvailableView::Locations,
        Selection::Faction { .. } => AvailableView::Factions,
        Selection::Inventory {} => AvailableView::Inventory,
        Selection::Directory { directory_kind } => match directory_kind {
            DirectoryKind::Characters => AvailableView::Characters,
            DirectoryKind::Locations => AvailableView::Locations,
            DirectoryKind::Factions => AvailableView::Factions,
        },
        Selection::Map { .. } => AvailableView::Maps,
        Selection::Scene { .. } => AvailableView::Scenes,
    })
}

fn require_active_selection(selection: &Selection, campaign: &Campaign) -> Result<(), String> {
    use super::record_connections::RecordKind as Kind;
    let (kind, id) = match selection {
        Selection::Npc { npc_id } => (Kind::Npc, npc_id),
        Selection::Location { location_id } => (Kind::Location, location_id),
        Selection::Faction { faction_id } => (Kind::Faction, faction_id),
        Selection::Item { item_id } => (Kind::Item, item_id),
        Selection::Thread { thread_id } => (Kind::Thread, thread_id),
        Selection::Map { map_id } => (Kind::Map, map_id),
        Selection::Scene { scene_id } => (Kind::Scene, scene_id),
        _ => return Ok(()),
    };
    campaign.record_lifecycle.require_active(kind, id)
}

fn explicit_card_identity(selection: &Selection) -> Option<(super::public_card::Kind, &str)> {
    use super::public_card::Kind;
    match selection {
        Selection::Item { item_id } => Some((Kind::Item, item_id)),
        Selection::Thread { thread_id } => Some((Kind::Thread, thread_id)),
        _ => None,
    }
}

fn is_explicit_public_card(selection: &Selection) -> bool {
    explicit_card_identity(selection).is_some()
}

fn explicit_saved_card<'a>(
    campaign: &'a Campaign,
    kind: super::public_card::Kind,
    id: &str,
) -> Result<&'a super::public_card::PublicCard, String> {
    let card = super::public_card::get(campaign, kind, id).ok_or(match kind {
        super::public_card::Kind::Item => "Item not found in saved campaign.",
        super::public_card::Kind::Thread => "Story thread not found in saved campaign.",
    })?;
    card.as_ref().filter(|card| card.revealed).ok_or_else(|| {
        "The saved public card must be explicitly configured and revealed before staging.".into()
    })
}

fn public_card_revoked(selection: &Selection, previous: &Campaign, campaign: &Campaign) -> bool {
    explicit_card_identity(selection).is_some_and(|(kind, id)| {
        super::public_card::revealed(previous, kind, id).is_some()
            && super::public_card::revealed(campaign, kind, id).is_none()
    })
}

fn selection_available(selection: &Selection, campaign: &Campaign) -> bool {
    if let Some((kind, id)) = explicit_card_identity(selection) {
        return super::public_card::revealed(campaign, kind, id).is_some();
    }
    use super::record_connections::RecordKind as Kind;
    let (kind, id) = match selection {
        Selection::Npc { npc_id } => (Kind::Npc, npc_id),
        Selection::Location { location_id } => (Kind::Location, location_id),
        Selection::Faction { faction_id } => (Kind::Faction, faction_id),
        Selection::Map { map_id } => (Kind::Map, map_id),
        Selection::Scene { scene_id } => (Kind::Scene, scene_id),
        _ => return true,
    };
    !campaign.record_lifecycle.is_archived(kind, id)
        && super::record_lifecycle::record_name(campaign, kind, id).is_some()
}

fn revalidate_for_exposure(
    selected: &mut SelectedFrame,
    campaign: &Campaign,
    folder: &Path,
) -> Result<bool, String> {
    selected.layers.revalidate_for_exposure(campaign);
    if !selection_available(&selected.selection, campaign)
        || (selected.lifecycle_invalidated && is_explicit_public_card(&selected.selection))
    {
        selected.replace_base(SelectedFrame::default());
        return Ok(true);
    }
    let refresh_map = if let Selection::Map { map_id } = &selected.selection {
        selected.lifecycle_invalidated
            || campaign
                .maps
                .iter()
                .find(|map| map.id == *map_id)
                .is_some_and(|map| map_has_unavailable_source(map, campaign))
    } else {
        false
    };
    if refresh_map || matches!(selected.selection, Selection::Directory { .. }) {
        selected.replace_base(SelectedFrame::project(
            selected.selection.clone(),
            campaign,
            folder,
        )?);
        return Ok(true);
    }
    selected.filter_link_metadata(campaign)?;
    Ok(false)
}

fn refresh_selected(
    selected: &mut SelectedFrame,
    previous: &Campaign,
    campaign: &Campaign,
    folder: &Path,
) -> Result<(), String> {
    if !selection_available(&selected.selection, campaign) {
        selected.replace_base(SelectedFrame::default());
        return Ok(());
    }
    if let Selection::Scene { scene_id } = &selected.selection {
        let before = previous.scenes.iter().find(|cue| &cue.id == scene_id);
        let after = campaign
            .scenes
            .iter()
            .find(|cue| &cue.id == scene_id)
            .expect("available selected scene");
        if before.is_some_and(|before| {
            before.public_title == after.public_title
                && before.image == after.image
                && before.width == after.width
                && before.height == after.height
        }) {
            return Ok(());
        }
        selected.replace_base(SelectedFrame::project(selected.selection.clone(),campaign,folder)
            .map_err(|error|format!("Could not refresh the selected player scene: {error} Stage blank output before saving if necessary."))?);
    } else if let Selection::Map { map_id } = &selected.selection {
        let before = previous
            .maps
            .iter()
            .find(|map| &map.id == map_id)
            .filter(|map| {
                !previous
                    .record_lifecycle
                    .is_archived(super::record_connections::RecordKind::Map, &map.id)
            });
        let after = campaign
            .maps
            .iter()
            .find(|map| &map.id == map_id)
            .expect("available selected map");
        if !selected.lifecycle_invalidated {
            if let Some(before) = before {
                if same_map_projection(before, previous, after, campaign, folder)? {
                    return Ok(());
                }
            }
        }
        selected.replace_base(SelectedFrame::project(selected.selection.clone(), campaign, folder)
            .map_err(|error| format!("Could not refresh the selected player map: {error} Stage blank output before saving if necessary."))?);
    } else {
        let before = SelectedFrame::project(selected.selection.clone(), previous, folder).ok();
        let after=SelectedFrame::project(selected.selection.clone(),campaign,folder)
            .map_err(|error|format!("Could not refresh the selected player frame: {error} Stage blank output before saving if necessary."))?;
        if before.as_ref().is_none_or(|before| {
            before.frame != after.frame || before.link_evidence != after.link_evidence
        }) {
            selected.replace_base(after);
        }
    }
    Ok(())
}

/// Pre-index active token identities once. A legacy snapshot may retain a
/// dangling native placement after deleting its source; that placement can
/// be read by the GM but cannot become a newly published player marker.
struct MapMarkerScope<'a> {
    campaign: &'a Campaign,
    npcs: HashSet<&'a str>,
    creatures: HashSet<&'a str>,
}

impl<'a> MapMarkerScope<'a> {
    fn new(map: &CampaignMap, campaign: &'a Campaign) -> Self {
        use super::record_connections::RecordKind as Kind;
        let npcs = if map.tokens.iter().any(|token| token.source_kind == "npc") {
            campaign
                .npcs
                .iter()
                .filter(|npc| !campaign.record_lifecycle.is_archived(Kind::Npc, &npc.id))
                .map(|npc| npc.id.as_str())
                .collect()
        } else {
            HashSet::new()
        };
        let creatures = if map
            .tokens
            .iter()
            .any(|token| token.source_kind == "creature")
        {
            campaign
                .creature_instances
                .iter()
                .filter(|instance| {
                    !campaign
                        .record_lifecycle
                        .is_archived(Kind::CreatureInstance, &instance.id)
                })
                .map(|instance| instance.id.as_str())
                .collect()
        } else {
            HashSet::new()
        };
        Self {
            campaign,
            npcs,
            creatures,
        }
    }

    fn include_pin(&self, pin: &super::MapPin) -> bool {
        use super::record_connections::RecordKind as Kind;
        !self
            .campaign
            .record_lifecycle
            .is_archived(Kind::Location, &pin.location_id)
            && !pin
                .destination_map_id
                .as_ref()
                .is_some_and(|id| self.campaign.record_lifecycle.is_archived(Kind::Map, id))
    }

    fn include_token(&self, token: &super::MapToken) -> bool {
        match token.source_kind.as_str() {
            "npc" => self.npcs.contains(token.source_id.as_str()),
            "creature" => self.creatures.contains(token.source_id.as_str()),
            _ => false,
        }
    }
}

fn map_has_unavailable_source(map: &CampaignMap, campaign: &Campaign) -> bool {
    let scope = MapMarkerScope::new(map, campaign);
    map.pins.iter().any(|pin| !scope.include_pin(pin))
        || map.tokens.iter().any(|token| !scope.include_token(token))
}

fn map_markers(
    map: &CampaignMap,
    campaign: &Campaign,
    tiles: &map_visibility::FogTiles,
    remaining: usize,
) -> Result<Vec<map_visibility::PublicMarker>, String> {
    let scope = MapMarkerScope::new(map, campaign);
    let mut budget = JsonBudget::new(remaining, BASE_BUDGET_ERROR);
    let mut markers = Vec::new();
    map.visibility.visit_public_markers(
        tiles,
        &map.pins,
        &map.tokens,
        map.party.as_ref(),
        (
            |pin| scope.include_pin(pin),
            |token| scope.include_token(token),
        ),
        |marker| {
            budget.charge(&marker)?;
            budget.consume(1)?;
            markers.push(marker);
            Ok(())
        },
    )?;
    Ok(markers)
}

/// Inputs that can affect the player view, excluding GM identity, private pin
/// labels, source records, camera, calibration, and hidden marker positions.
fn same_map_projection(
    before: &CampaignMap,
    previous: &Campaign,
    after: &CampaignMap,
    campaign: &Campaign,
    folder: &Path,
) -> Result<bool, String> {
    if before.visibility.title() != after.visibility.title()
        || before.visibility.fog != after.visibility.fog
        || !map_visibility::same_artwork(before, after, Some(folder))?
    {
        return Ok(false);
    }
    let tiles = before.visibility.fog.tiles()?;
    Ok(map_markers(before, previous, &tiles, MAX_BASE_JSON_BYTES)?
        == map_markers(after, campaign, &tiles, MAX_BASE_JSON_BYTES)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn campaign() -> Campaign {
        serde_json::from_value(json!({
            "format":"ttrpg-campaign","schemaVersion":1,"id":"fixture",
            "name":"Fixture","createdAt":"2026-01-01","updatedAt":"2026-01-01",
            "npcs":[],"workspace":null,"section":null,
            "sidebar":{"width":256,"open":true}
        }))
        .unwrap()
    }

    fn faction_directory_fixture() -> Campaign {
        use super::super::party_knowledge::{KnowledgeKind, KnowledgeState, KnowledgeTarget};
        use super::super::player_links::Link;

        let mut campaign: Campaign = serde_json::from_value(json!({
            "format":"ttrpg-campaign","schemaVersion":1,"id":"faction-directory-fixture",
            "name":"Fixture","createdAt":"2026-01-01","updatedAt":"2026-01-01",
            "npcs":[],"workspace":null,"section":null,"sidebar":{"width":256,"open":true},
            "factions":[
                {"id":"f-a","name":"A","description":"Public A","gmNotes":"PRIVATE-GM-NOTE",
                 "structure":{"parentId":null,"allies":[{"targetId":"f-b","label":"PRIVATE-ALLY-LABEL"},{"targetId":"f-c","label":"PRIVATE-UNAUTHORIZED-LABEL"}],"rivals":[]}},
                {"id":"f-b","name":"B","description":"Public B","gmNotes":""},
                {"id":"f-c","name":"C","description":"Public C","gmNotes":""}
            ]
        })).unwrap();
        let mut knowledge = campaign.party_knowledge.clone();
        for id in ["f-a", "f-b", "f-c"] {
            knowledge
                .set(
                    &mut campaign,
                    &KnowledgeTarget {
                        kind: KnowledgeKind::Faction,
                        id: id.into(),
                    },
                    KnowledgeState::Known,
                )
                .unwrap();
        }
        campaign.party_knowledge = knowledge;
        let mut reveals = campaign.player_link_reveals.clone();
        reveals
            .set(
                &campaign,
                Link::FactionAlly {
                    source_id: "f-a".into(),
                    target_id: "f-b".into(),
                },
                true,
            )
            .unwrap();
        campaign.player_link_reveals = reveals;
        campaign
    }

    fn location_directory_fixture() -> Campaign {
        use super::super::player_links::Link;

        let mut campaign: Campaign = serde_json::from_value(json!({
            "format":"ttrpg-campaign","schemaVersion":1,"id":"location-directory-fixture",
            "name":"Fixture","createdAt":"2026-01-01","updatedAt":"2026-01-01",
            "npcs":[],"workspace":null,"section":null,"sidebar":{"width":256,"open":true},
            "locations":[{"id":"loc-a","name":"Harbor","image":null,"publicDescription":"A known harbor.","gmNotes":"PRIVATE_LOCATION_NOTES","partyKnowledge":"visited"}],
            "maps":[{"id":"map-a","name":"PRIVATE_MAP_NAME","kind":"City",
                "image":{"type":"img","url":"data:image/png;base64,AA=="},"width":10,"height":10,
                "locationIds":["loc-a"],"pins":[{"id":"pin-a","x":0.25,"y":0.5,"locationId":"loc-a","label":"PRIVATE_PIN_LABEL","destinationMapId":null}],"party":null,
                "visibility":{"publicTitle":"Public Atlas","pins":{"pin-a":{"visible":true,"publicLabel":"PRIVATE_PUBLIC_PIN_LABEL"}}}}
            ]
        })).unwrap();
        campaign.maps[0]
            .visibility
            .fog
            .paint(
                super::super::map_visibility::FogMode::Reveal,
                &[
                    serde_json::from_value(
                        json!({"min":{"x":0.0,"y":0.0},"max":{"x":1.0,"y":1.0}}),
                    )
                    .unwrap(),
                ],
            )
            .unwrap();
        let mut reveals = campaign.player_link_reveals.clone();
        for link in [
            Link::MapOf {
                location_id: "loc-a".into(),
                map_id: "map-a".into(),
            },
            Link::AppearsOn {
                location_id: "loc-a".into(),
                map_id: "map-a".into(),
                pin_id: "pin-a".into(),
            },
        ] {
            reveals.set(&campaign, link, true).unwrap();
        }
        campaign.player_link_reveals = reveals;
        campaign
    }

    #[test]
    fn map_projection_reads_shared_typed_image_url_as_plain_image_data() {
        const SOURCE_URL: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";
        let mut campaign = campaign();
        campaign.maps.push(
            serde_json::from_value(json!({
                "id":"map-image","name":"Private map","kind":"Region",
                "image":{"type":"img","url":SOURCE_URL},
                "width":3,"height":2,"locationIds":[],"pins":[],"party":null
            }))
            .unwrap(),
        );
        let frame = Frame::project(
            &Selection::Map {
                map_id: "map-image".into(),
            },
            &campaign,
            Path::new("."),
        )
        .unwrap();
        let Frame::Map { image, .. } = frame else {
            panic!("expected projected map frame");
        };
        assert!(image.url.starts_with("data:image/webp;base64,"));
        image.validate().unwrap();
    }

    #[test]
    fn faction_directory_projects_only_explicit_eligible_relationship_summaries() {
        use super::super::player_links::{Link, Relation};

        let campaign = faction_directory_fixture();
        let frame = Frame::project(
            &Selection::Directory {
                directory_kind: DirectoryKind::Factions,
            },
            &campaign,
            Path::new("."),
        )
        .unwrap();
        let Frame::Directory {
            directory_kind: DirectoryKind::Factions,
            entries,
        } = &frame
        else {
            panic!("expected faction directory")
        };
        let a = entries.iter().find(|entry| entry.name == "A").unwrap();
        assert_eq!(a.links.len(), 1);
        assert_eq!(a.links[0].kind, Relation::Ally);
        assert_eq!(a.links[0].name, "B");
        let b = entries.iter().find(|entry| entry.name == "B").unwrap();
        assert_eq!(b.links.len(), 1);
        assert_eq!(b.links[0].kind, Relation::AlliedFrom);
        assert_eq!(b.links[0].name, "A");
        assert!(entries
            .iter()
            .find(|entry| entry.name == "C")
            .unwrap()
            .links
            .is_empty());
        assert!(!frame.output().to_string().contains("PRIVATE-ALLY-LABEL"));
        assert!(!frame.output().to_string().contains("PRIVATE-GM-NOTE"));
        assert!(!frame
            .output()
            .to_string()
            .contains("PRIVATE-UNAUTHORIZED-LABEL"));
        assert!(!frame.output().to_string().contains("f-a"));
        assert!(!frame.output().to_string().contains("f-b"));
        assert_eq!(
            frame.output()["entries"][1]["links"],
            json!([{"kind":"alliedFrom","name":"A"}])
        );

        let mut revoked = campaign.clone();
        let mut reveals = revoked.player_link_reveals.clone();
        reveals
            .set(
                &campaign,
                Link::FactionAlly {
                    source_id: "f-a".into(),
                    target_id: "f-b".into(),
                },
                false,
            )
            .unwrap();
        revoked.player_link_reveals = reveals;
        let after_revoke = Frame::project(
            &Selection::Directory {
                directory_kind: DirectoryKind::Factions,
            },
            &revoked,
            Path::new("."),
        )
        .unwrap();
        let Frame::Directory { entries, .. } = after_revoke else {
            panic!("expected faction directory")
        };
        assert!(entries
            .iter()
            .find(|entry| entry.name == "A")
            .unwrap()
            .links
            .is_empty());
    }

    #[test]
    fn location_directory_projects_only_authorized_public_map_and_visible_pin_summaries() {
        use super::super::player_links::{Link, Relation};

        let campaign = location_directory_fixture();
        let frame = Frame::project(
            &Selection::Directory {
                directory_kind: DirectoryKind::Locations,
            },
            &campaign,
            Path::new("."),
        )
        .unwrap();
        let Frame::Directory {
            directory_kind: DirectoryKind::Locations,
            entries,
        } = &frame
        else {
            panic!("expected location directory")
        };
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].links,
            vec![
                super::super::player_links::Summary {
                    kind: Relation::MapOf,
                    name: "Public Atlas".into(),
                },
                super::super::player_links::Summary {
                    kind: Relation::AppearsOn,
                    name: "Public Atlas".into(),
                }
            ]
        );
        let output = frame.output().to_string();
        for private in [
            "loc-a",
            "map-a",
            "pin-a",
            "PRIVATE_MAP_NAME",
            "PRIVATE_LOCATION_NOTES",
            "PRIVATE_PIN_LABEL",
            "PRIVATE_PUBLIC_PIN_LABEL",
            "0.25",
            "0.5",
        ] {
            assert!(!output.contains(private), "{private}");
        }

        let mut hidden_pin = campaign.clone();
        let mut data = serde_json::to_value(&hidden_pin).unwrap();
        data["maps"][0]["visibility"]["pins"]["pin-a"]["visible"] = json!(false);
        hidden_pin = serde_json::from_value(data).unwrap();
        let hidden = Frame::project(
            &Selection::Directory {
                directory_kind: DirectoryKind::Locations,
            },
            &hidden_pin,
            Path::new("."),
        )
        .unwrap();
        let Frame::Directory { entries, .. } = hidden else {
            panic!("expected location directory")
        };
        assert_eq!(entries[0].links.len(), 1);
        assert_eq!(entries[0].links[0].kind, Relation::MapOf);

        let mut revoked = campaign.clone();
        let mut reveals = revoked.player_link_reveals.clone();
        reveals
            .set(
                &campaign,
                Link::MapOf {
                    location_id: "loc-a".into(),
                    map_id: "map-a".into(),
                },
                false,
            )
            .unwrap();
        revoked.player_link_reveals = reveals;
        let fresh = Frame::project(
            &Selection::Directory {
                directory_kind: DirectoryKind::Locations,
            },
            &revoked,
            Path::new("."),
        )
        .unwrap();
        let Frame::Directory { entries, .. } = fresh else {
            panic!("expected location directory")
        };
        assert_eq!(entries[0].links.len(), 1);
        assert_eq!(entries[0].links[0].kind, Relation::AppearsOn);
    }

    #[test]
    fn faction_directory_relationship_is_hidden_when_target_unknown_or_archived() {
        use super::super::{
            party_knowledge::{KnowledgeKind, KnowledgeState, KnowledgeTarget},
            record_connections::RecordKind,
            record_lifecycle::{RecordIdentity, RecordStatus},
        };

        let campaign = faction_directory_fixture();
        let selection = Selection::Directory {
            directory_kind: DirectoryKind::Factions,
        };
        let mut unknown = campaign.clone();
        let mut knowledge = unknown.party_knowledge.clone();
        knowledge
            .set(
                &mut unknown,
                &KnowledgeTarget {
                    kind: KnowledgeKind::Faction,
                    id: "f-b".into(),
                },
                KnowledgeState::Unknown,
            )
            .unwrap();
        unknown.party_knowledge = knowledge;
        let projected = Frame::project(&selection, &unknown, Path::new(".")).unwrap();
        let Frame::Directory { entries, .. } = projected else {
            panic!("expected faction directory")
        };
        assert!(entries
            .iter()
            .find(|entry| entry.name == "A")
            .unwrap()
            .links
            .is_empty());

        let mut archived = campaign.clone();
        let target = RecordIdentity {
            kind: RecordKind::Faction,
            id: "f-b".into(),
        };
        let mut lifecycle = archived.record_lifecycle.clone();
        lifecycle
            .set(&archived, &target, RecordStatus::Archived)
            .unwrap();
        archived.record_lifecycle = lifecycle;
        let projected = Frame::project(&selection, &archived, Path::new(".")).unwrap();
        let Frame::Directory { entries, .. } = projected else {
            panic!("expected faction directory")
        };
        assert!(entries
            .iter()
            .find(|entry| entry.name == "A")
            .unwrap()
            .links
            .is_empty());
    }

    #[test]
    fn old_faction_directory_checkpoint_defaults_links_and_new_exposure_reprojects() {
        let old_frame: Frame = serde_json::from_value(json!({
            "kind":"directory","directoryKind":"factions","entries":[
                {"name":"A","description":"Public A","image":null}
            ]
        }))
        .unwrap();
        old_frame.validate().unwrap();
        let Frame::Directory { entries, .. } = old_frame else {
            panic!("expected old faction directory checkpoint")
        };
        assert!(entries[0].links.is_empty());

        let campaign = faction_directory_fixture();
        let selected = SelectedFrame {
            selection: Selection::Directory {
                directory_kind: DirectoryKind::Factions,
            },
            frame: Frame::Directory {
                directory_kind: DirectoryKind::Factions,
                entries,
            },
            ..SelectedFrame::default()
        };
        let mut next = selected;
        assert!(revalidate_for_exposure(&mut next, &campaign, Path::new(".")).unwrap());
        assert_eq!(
            next.frame.output()["entries"][0]["links"],
            json!([{"kind":"ally","name":"B"}])
        );

        let old_location: Frame = serde_json::from_value(json!({
            "kind":"directory","directoryKind":"locations","entries":[
                {"name":"Harbor","description":"A known harbor.","image":null}
            ]
        }))
        .unwrap();
        old_location.validate().unwrap();
        let Frame::Directory { entries, .. } = old_location else {
            panic!("expected old location directory checkpoint")
        };
        assert!(entries[0].links.is_empty());
        let mut selected = SelectedFrame {
            selection: Selection::Directory {
                directory_kind: DirectoryKind::Locations,
            },
            frame: Frame::Directory {
                directory_kind: DirectoryKind::Locations,
                entries,
            },
            ..SelectedFrame::default()
        };
        assert!(revalidate_for_exposure(
            &mut selected,
            &location_directory_fixture(),
            Path::new(".")
        )
        .unwrap());
        assert_eq!(
            selected.frame.output()["entries"][0]["links"],
            json!([{"kind":"mapOf","name":"Public Atlas"},{"kind":"appearsOn","name":"Public Atlas"}])
        );
    }

    #[test]
    fn faction_directory_rejects_per_entry_and_global_summary_overflow() {
        use super::super::player_links::{Relation, Summary};

        let summaries = |count| {
            (0..count)
                .map(|index| Summary {
                    kind: Relation::Ally,
                    name: format!("Counterpart {index}"),
                })
                .collect::<Vec<_>>()
        };
        let entry = |name: &str, links| DirectoryEntry {
            name: name.into(),
            description: String::new(),
            image: None,
            links,
        };
        let per_entry = Frame::Directory {
            directory_kind: DirectoryKind::Factions,
            entries: vec![entry("A", summaries(65))],
        };
        assert!(per_entry
            .validate_metadata()
            .unwrap_err()
            .contains("summary"));

        let wrong_kind = Frame::Directory {
            directory_kind: DirectoryKind::Characters,
            entries: vec![entry("A", summaries(1))],
        };
        assert!(wrong_kind
            .validate_metadata()
            .unwrap_err()
            .contains("Character directories may not contain public relationships"));

        let global = Frame::Directory {
            directory_kind: DirectoryKind::Factions,
            entries: (0..5)
                .map(|index| {
                    entry(
                        &format!("Faction {index}"),
                        summaries(if index == 4 { 1 } else { 64 }),
                    )
                })
                .collect(),
        };
        assert!(global
            .validate_metadata()
            .unwrap_err()
            .contains("summary limit"));
    }

    #[test]
    fn elapsed_time_is_monotonic_and_excludes_stopped_time() {
        let campaign = campaign();
        let folder = Path::new(".");
        let now = Instant::now();
        let play = Presenter::default()
            .transition(Action::Play, None, &campaign, folder, now)
            .unwrap();
        let pause = play
            .transition(
                Action::Pause,
                None,
                &campaign,
                folder,
                now + Duration::from_secs(5),
            )
            .unwrap();
        assert_eq!(pause.checkpoint.elapsed_ms, 5_000);
        let stop = pause
            .transition(
                Action::Stop,
                None,
                &campaign,
                folder,
                now + Duration::from_secs(8),
            )
            .unwrap();
        assert_eq!(stop.elapsed_ms(now + Duration::from_secs(60)), 8_000);
        let mut reopened = Presenter::default();
        reopened.restore(stop.checkpoint.clone());
        assert!(!reopened.active());
        assert!(reopened.checkpoint.paused);
        let play_again = reopened
            .transition(
                Action::Play,
                None,
                &campaign,
                folder,
                now + Duration::from_secs(90),
            )
            .unwrap();
        assert_eq!(play_again.elapsed_ms(now + Duration::from_secs(92)), 10_000);
        let resume = play_again
            .transition(
                Action::Resume,
                None,
                &campaign,
                folder,
                now + Duration::from_secs(92),
            )
            .unwrap();
        assert_eq!(resume.checkpoint.elapsed_ms, 10_000);
        let reset = resume
            .transition(
                Action::New,
                None,
                &campaign,
                folder,
                now + Duration::from_secs(95),
            )
            .unwrap();
        assert_eq!(reset.elapsed_ms(now + Duration::from_secs(95)), 0);
        assert!(reset.active());
    }

    #[test]
    fn heartbeat_folds_timer_and_due_hint_without_semantic_revision_or_frozen_frame_changes() {
        let campaign = campaign();
        let folder = Path::new(".");
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let run = |p: &Presenter, action, selection, ms| {
            p.transition(action, selection, &campaign, folder, at(ms))
                .unwrap()
        };
        let stopped = Presenter::default();
        assert!(stopped
            .heartbeat(&campaign.id, at(99_000))
            .unwrap()
            .is_none());
        let p = run(&stopped, Action::Play, None, 0);
        let p = run(
            &p,
            Action::Layer(LayerAction::ConfigureHint {
                enabled_views: vec![AvailableView::Inventory],
            }),
            None,
            0,
        );
        let p = run(&p, Action::Stage, Some(Selection::Inventory {}), 0);
        let public = p.live();
        assert!(p.heartbeat(&campaign.id, at(4_999)).unwrap().is_none());
        assert!(p.heartbeat(&campaign.id, start).unwrap().is_none());
        let folded = p
            .heartbeat(&campaign.id, at(5_000) + Duration::from_micros(750))
            .unwrap()
            .unwrap();
        assert_eq!(folded.revision, p.revision);
        assert_eq!(folded.checkpoint.elapsed_ms, 5_000);
        assert_eq!(folded.live(), public);
        assert_eq!(
            folded.status(at(5_000) + Duration::from_micros(750))["liveHintRemainingMs"],
            0
        );
        assert_eq!(p.checkpoint.elapsed_ms, 0);
        assert_eq!(folded.elapsed_ms(at(5_001)), 5_001);
        assert!(folded.heartbeat(&campaign.id, at(9_999)).unwrap().is_none());
        let again = folded.heartbeat(&campaign.id, at(10_001)).unwrap().unwrap();
        assert_eq!(again.checkpoint.elapsed_ms, 10_001);
        assert_eq!(again.live(), public);
        let expired = run(
            &again,
            Action::Layer(LayerAction::TickHint {}),
            None,
            10_001,
        );
        assert_eq!(expired.revision, p.revision + 1);
        assert!(expired.live()["hint"].is_null());

        let held = run(&p, Action::Pause, None, 2_000);
        let staged = run(&held, Action::Stage, Some(Selection::Blank {}), 3_000);
        let before = staged.status(at(3_000));
        let paused = staged.heartbeat(&campaign.id, at(8_000)).unwrap().unwrap();
        let after = paused.status(at(8_000));
        assert_eq!(paused.checkpoint.elapsed_ms, 8_000);
        for key in [
            "live",
            "next",
            "liveHintRemainingMs",
            "nextHintRemainingMs",
            "presentationRevision",
        ] {
            assert_eq!(after[key], before[key]);
        }
        let stopped = run(&paused, Action::Stop, None, 9_000);
        assert!(stopped
            .heartbeat(&campaign.id, at(90_000))
            .unwrap()
            .is_none());
        assert_eq!(stopped.elapsed_ms(at(99_000)), 9_000);
    }

    #[test]
    fn hint_clock_is_independent_frozen_and_only_expires_on_committed_tick() {
        let campaign = campaign();
        let folder = Path::new(".");
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let run = |p: &Presenter, action, selection, ms| {
            p.transition(action, selection, &campaign, folder, at(ms))
                .unwrap()
        };
        let layer = |p: &Presenter, action, ms| run(p, Action::Layer(action), None, ms);
        let mut p = run(&Presenter::default(), Action::Play, None, 0);
        assert_eq!(p.live(), json!({"kind":"blank"}));
        p = layer(
            &p,
            LayerAction::ConfigureHint {
                enabled_views: vec![AvailableView::Inventory, AvailableView::Characters],
            },
            0,
        );
        assert_eq!(p.live(), json!({"kind":"blank"}));
        p = run(&p, Action::Stage, Some(Selection::Inventory {}), 0);
        assert_eq!(
            p.live()["hint"],
            json!({"views":["inventory","characters"],"current":"inventory"})
        );
        let held = p.live();
        let revision = p.revision;
        assert_eq!(p.status(at(1_000))["liveHintRemainingMs"], 3_000);
        assert_eq!(
            layer(&p, LayerAction::TickHint {}, 1_000).revision,
            revision
        );
        assert_eq!(
            run(&p, Action::Stage, Some(Selection::Inventory {}), 1_000).revision,
            revision
        );
        p = run(&p, Action::Pause, None, 2_000);
        assert_eq!(p.live(), held);
        assert_eq!(p.status(at(25_000))["liveHintRemainingMs"], 2_000);
        assert_eq!(
            layer(&p, LayerAction::TickHint {}, 25_000).revision,
            p.revision
        );
        p = run(&p, Action::Stage, Some(Selection::Blank {}), 25_000);
        assert_eq!(p.live(), held);
        assert!(p.status(at(25_000))["next"]["hint"]["current"].is_null());
        p = run(&p, Action::Stage, Some(Selection::Inventory {}), 25_000);
        assert_eq!(p.status(at(25_000))["next"]["hint"]["current"], "inventory");
        p = layer(&p, LayerAction::DismissHint {}, 25_000);
        assert_eq!(p.live(), held);
        assert_eq!(p.status(at(25_000))["next"]["kind"], "inventory");
        p = run(&p, Action::Resume, None, 30_000);
        assert_eq!(p.status(at(30_000))["liveHintRemainingMs"], 4_000);
        assert_eq!(p.live(), held);
        assert_eq!(
            layer(&p, LayerAction::TickHint {}, 33_999).revision,
            p.revision
        );
        p = layer(&p, LayerAction::TickHint {}, 34_000);
        assert_eq!(p.live()["kind"], "inventory");
        assert!(p.status(at(34_000))["liveHintRemainingMs"].is_null());
        p = layer(&p, LayerAction::ShowHint {}, 40_000);
        p = run(&p, Action::Stop, None, 41_000);
        assert!(p.live().is_null());
        assert_eq!(p.status(at(100_000))["liveHintRemainingMs"], 3_000);
        let mut reopened = Presenter::default();
        reopened.restore(p.checkpoint.clone());
        p = run(&reopened, Action::Play, None, 200_000);
        assert_eq!(p.status(at(201_000))["liveHintRemainingMs"], 2_000);
        p = layer(&p, LayerAction::DismissHint {}, 201_000);
        assert_eq!(p.live()["kind"], "inventory");
        assert!(p.status(at(210_000))["liveHintRemainingMs"].is_null());
        p.checkpoint.validate().unwrap();
    }

    #[test]
    fn aggregate_layer_budget_failure_does_not_adopt_candidate() {
        let mut campaign = campaign();
        campaign.npcs.push(
            serde_json::from_value(json!({
                "id":"large","name":"\u{0001}".repeat(4 * 1024 * 1024),
                "notes":[{"type":"p","children":[{"text":""}]}],
            }))
            .unwrap(),
        );
        let p = Presenter::default();
        let before = p.checkpoint.clone();
        let action: LayerAction = serde_json::from_value(json!({
            "kind":"setPresence","settings":{"visible":true,"entries":[{"npcId":"large","identity":"public"}]}
        })).unwrap();
        let error = p
            .transition(
                Action::Layer(action),
                None,
                &campaign,
                Path::new("."),
                Instant::now(),
            )
            .unwrap_err();
        assert!(error.contains("serialized byte limit"));
        assert_eq!(p.checkpoint, before);
        assert_eq!(p.revision, 0);
        assert!(p.live().is_null());
    }

    #[test]
    fn base_budget_bounds_repeated_portraits_before_hydration_expands_them() {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let temp = tempfile::tempdir().unwrap();
        let mut bytes = vec![0u8; 8 * 1024 * 1024];
        bytes[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
        let data = format!("data:image/png;base64,{}", STANDARD.encode(&bytes));
        let mut node = json!({"type":"img","url":data});
        assets::transform_images(&mut node, temp.path(), true).unwrap();
        let url = node["url"].as_str().unwrap().to_owned();
        let mut frame = Frame::Directory {
            directory_kind: DirectoryKind::Characters,
            entries: (0..3)
                .map(|i| DirectoryEntry {
                    name: format!("Record {i}"),
                    description: String::new(),
                    image: Some(FrameImage {
                        kind: ImageKind::Img,
                        url: url.clone(),
                    }),
                    links: Vec::new(),
                })
                .collect(),
        };
        assert!(frame.validate_metadata().is_ok());
        let error = frame.hydrate(temp.path()).unwrap_err();
        assert!(error.contains("remaining serialized byte limit"));
        // The third reference was never hydrated beyond the cumulative cap.
        if let Frame::Directory { entries, .. } = &frame {
            assert!(entries[0].image.as_ref().unwrap().url.starts_with("data:"));
            assert_eq!(entries[2].image.as_ref().unwrap().url, url);
        }
    }

    #[test]
    fn directory_projection_rejects_aggregate_portraits_without_truncating() {
        use super::super::party_knowledge::{KnowledgeKind, KnowledgeState, KnowledgeTarget};
        use base64::{engine::general_purpose::STANDARD, Engine};
        let mut campaign = campaign();
        let mut bytes = vec![0u8; 8 * 1024 * 1024];
        bytes[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
        let data = format!("data:image/png;base64,{}", STANDARD.encode(&bytes));
        for i in 0..3 {
            let mut npc: super::super::Npc = serde_json::from_value(json!({
                "id":format!("npc-{i}"),"name":format!("Known {i}"),"notes":[{"type":"p","children":[{"text":""}]}]
            })).unwrap();
            npc.presentation.portrait = Some(super::super::NpcImage {
                kind: "img".into(),
                url: data.clone().into(),
            });
            campaign.npcs.push(npc);
        }
        let mut knowledge = campaign.party_knowledge.clone();
        for i in 0..3 {
            knowledge
                .set(
                    &mut campaign,
                    &KnowledgeTarget {
                        kind: KnowledgeKind::Npc,
                        id: format!("npc-{i}"),
                    },
                    KnowledgeState::Known,
                )
                .unwrap();
        }
        campaign.party_knowledge = knowledge;
        let p = Presenter::default();
        let error = p
            .transition(
                Action::Stage,
                Some(Selection::Directory {
                    directory_kind: DirectoryKind::Characters,
                }),
                &campaign,
                Path::new("."),
                Instant::now(),
            )
            .unwrap_err();
        assert!(error.contains("32 MiB"));
        assert_eq!(p.checkpoint, Checkpoint::default());
        assert_eq!(p.revision, 0);
    }

    #[test]
    fn null_image_directory_entries_budget_both_actual_wire_and_storage() {
        let frame = Frame::Directory {
            directory_kind: DirectoryKind::Characters,
            entries: (0..100)
                .map(|_| DirectoryEntry {
                    name: "N".into(),
                    description: String::new(),
                    image: None,
                    links: Vec::new(),
                })
                .collect(),
        };
        let stored = serde_json::to_vec(&frame).unwrap().len();
        let wire = serde_json::to_vec(&frame.public()).unwrap().len();
        assert!(wire > stored);
        assert!(frame.remaining_budget_with_limit(stored).is_err());
        assert_eq!(frame.remaining_budget_with_limit(wire).unwrap(), 0);
    }

    #[test]
    fn near_limit_composed_status_counts_borrowed_escaped_bytes() {
        let selected=SelectedFrame {
            selection:Selection::Npc{npc_id:"guide".into()},
            frame:Frame::Npc{name:"Guide".into(),description:"\u{0001}".repeat(5*1024*1024),portrait:None},
            lifecycle_invalidated:false,
            link_evidence:vec![],
            layers:serde_json::from_value(json!({"spotlight":{
                "selection":{"kind":"npc","npcId":"guide"},
                "frame":{"kind":"npc","name":"Guide","description":"\u{0001}".repeat(3_900_000),"portrait":null}
            }})).unwrap(),
            viewport: None,
        };
        let checkpoint = Checkpoint {
            paused: true,
            live: selected.clone(),
            next: selected,
            elapsed_ms: 0,
            tabs: Tabs::default(),
        };
        checkpoint.validate().unwrap();
        checkpoint.validate_status_budget("campaign").unwrap();
        let status = PresenterStatus::new(
            &checkpoint,
            "campaign",
            u64::MAX,
            PlaybackStatus::Stopped,
            u64::MAX,
            0,
        );
        let mut budget = JsonBudget::new(MAX_STATUS_JSON_BYTES, "too large");
        budget.charge(&status).unwrap();
        let bytes = MAX_STATUS_JSON_BYTES - budget.remaining;
        assert!(bytes > 100 * 1024 * 1024);
        assert!(JsonBudget::new(bytes - 1, "too large")
            .charge(&status)
            .is_err());
    }

    #[test]
    fn selector_budget_rejects_before_projection_and_marker_visitor_is_bounded() {
        let p = Presenter::default();
        let campaign = campaign();
        let error = p
            .transition(
                Action::Stage,
                Some(Selection::Npc {
                    npc_id: "\u{0001}".repeat(200_000),
                }),
                &campaign,
                Path::new("."),
                Instant::now(),
            )
            .unwrap_err();
        assert!(error.contains("1 MiB"));
        let mut fixture = campaign;
        fixture.maps.push(
            serde_json::from_value(json!({
                "id":"map","name":"Map","kind":"City","width":4,"height":4,
                "image":{"type":"img","url":"data:image/png;base64,bWFw"},
                "locationIds":[],"pins":[],"party":{"x":0.5,"y":0.5}
            }))
            .unwrap(),
        );
        let map = &mut fixture.maps[0];
        let rect = serde_json::from_value(json!({"min":{"x":0.0,"y":0.0},"max":{"x":1.0,"y":1.0}}))
            .unwrap();
        map.visibility
            .fog
            .paint(map_visibility::FogMode::Reveal, &[rect])
            .unwrap();
        let target = serde_json::from_value(json!({"kind":"party"})).unwrap();
        map.visibility
            .set_marker(
                &target,
                true,
                None,
                &map.pins,
                &map.tokens,
                map.party.as_ref(),
            )
            .unwrap();
        let map = &fixture.maps[0];
        let tiles = map.visibility.fog.tiles().unwrap();
        assert_eq!(map_markers(map, &fixture, &tiles, 1024).unwrap().len(), 1);
        assert!(map_markers(map, &fixture, &tiles, 1)
            .unwrap_err()
            .contains("32 MiB"));
    }

    #[test]
    fn checkpoint_rejects_unknown_fields_and_mismatched_frames() {
        let mut checkpoint = serde_json::to_value(Checkpoint::default()).unwrap();
        checkpoint["live"]["frame"]["gmNotes"] = json!("must not deserialize");
        assert!(serde_json::from_value::<Checkpoint>(checkpoint).is_err());
        assert!(
            serde_json::from_value::<Selection>(json!({"kind":"blank","secret":true})).is_err()
        );
        assert!(
            serde_json::from_value::<Selection>(json!({"kind":"inventory","secret":true})).is_err()
        );
        let mut checkpoint = Checkpoint::default();
        checkpoint.live.selection = Selection::Inventory {};
        assert!(checkpoint.validate().is_err());
    }
}
