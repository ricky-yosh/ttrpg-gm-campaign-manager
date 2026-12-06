//! Player output and its checkpoint are independent of campaign authoring history.
//! Never deserialize or project arbitrary GM records into a player frame.

use super::party_knowledge::{DirectoryKind, KnowledgeKind, KnowledgeTarget};
use super::{assets, map_visibility, Campaign, CampaignMap};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{borrow::Cow, collections::HashSet, path::Path, time::Instant};

#[path = "presenter_layers.rs"]
mod layers;
pub(super) use layers::LayerAction;
use layers::{AvailableView, Layers};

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
    Inventory {},
    Directory {
        #[serde(rename = "directoryKind")]
        directory_kind: DirectoryKind,
    },
    Map {
        #[serde(rename = "mapId")]
        map_id: String,
    },
}

impl Default for Selection {
    fn default() -> Self {
        Self::Blank {}
    }
}

const MAX_PLAYER_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_PLAYER_IMAGE_URL_BYTES: usize = 4 * MAX_PLAYER_IMAGE_BYTES.div_ceil(3) + 32;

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    },
    Faction {
        name: String,
        description: String,
        image: Option<FrameImage>,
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
        require_active_selection(selection, campaign)?;
        Ok(match selection {
            Selection::Blank {} => Self::Blank {},
            Selection::Npc { npc_id } => {
                let npc = campaign
                    .npcs
                    .iter()
                    .find(|npc| &npc.id == npc_id)
                    .ok_or("NPC not found in saved campaign.")?;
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
                Self::Location {
                    name: location.name.clone(),
                    description: location.public_description.clone(),
                    image: public_image(location.image.as_ref()),
                }
            }
            Selection::Faction { faction_id } => {
                let faction = campaign
                    .factions
                    .iter()
                    .find(|faction| &faction.id == faction_id)
                    .ok_or("Faction not found in saved campaign.")?;
                Self::Faction {
                    name: faction.name.clone(),
                    description: faction.description.clone(),
                    image: public_image(faction.image.as_ref()),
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
                let kind = match directory_kind {
                    DirectoryKind::Characters => KnowledgeKind::Npc,
                    DirectoryKind::Locations => KnowledgeKind::Location,
                    DirectoryKind::Factions => KnowledgeKind::Faction,
                };
                let entries = campaign
                    .party_knowledge
                    .known_entries(campaign, *directory_kind)
                    .map_err(|e| e.to_string())?
                    .into_iter()
                    .filter(|source| {
                        campaign.party_knowledge.is_known(
                            campaign,
                            &KnowledgeTarget {
                                kind,
                                id: source.record_id.into(),
                            },
                        )
                    })
                    .map(|source| DirectoryEntry {
                        name: source.name.into(),
                        description: source.description.into(),
                        image: public_image(source.image),
                    })
                    .collect();
                Self::Directory {
                    directory_kind: *directory_kind,
                    entries,
                }
            }
            Selection::Inventory {} => Self::Inventory {
                gold: campaign.inventory.gold,
                entries: campaign
                    .inventory
                    .entries
                    .iter()
                    .map(|entry| InventoryEntry {
                        id: entry.id.clone(),
                        name: entry.name.clone(),
                        kind: entry.kind.clone(),
                        quantity: entry.quantity,
                        note: entry.note.clone(),
                    })
                    .collect(),
            },
        })
    }

    fn project_map(map: &CampaignMap, campaign: &Campaign, folder: &Path) -> Result<Self, String> {
        let url = if map.image.url.starts_with("data:") {
            Cow::Borrowed(map.image.url.as_str())
        } else {
            Cow::Owned(assets::read_image_data_url(&map.image.url, folder)?)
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
        Ok(Self::Map {
            title: map.visibility.title().to_owned(),
            width: public.width,
            height: public.height,
            image: FrameImage::from_url(&public.data_url, folder)?,
            markers: map_markers(map, campaign, &tiles),
        })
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
                | (Self::Inventory { .. }, Selection::Inventory {})
                | (Self::Map { .. }, Selection::Map { .. })
        )
    }

    fn validate(&self) -> Result<(), String> {
        let image = match self {
            Self::Directory { entries, .. } => {
                for entry in entries {
                    if let Some(image) = &entry.image {
                        image.validate()?;
                    }
                }
                return Ok(());
            }
            Self::Npc { portrait, .. } => portrait,
            Self::Location { image, .. } | Self::Faction { image, .. } => image,
            Self::Map {
                title,
                width,
                height,
                image,
                markers,
            } => {
                map_visibility::validate_public_title(title)?;
                if *width == 0
                    || *height == 0
                    || *width > 16_383
                    || *height > 16_383
                    || u64::from(*width) * u64::from(*height) > 40_000_000
                {
                    return Err("Invalid player map dimensions.".into());
                }
                if !image.url.starts_with("data:image/webp;base64,") {
                    return Err("Player map checkpoint needs a redacted WebP raster.".into());
                }
                for marker in markers {
                    marker.validate()?;
                }
                return image.validate();
            }
            _ => return Ok(()),
        };
        if let Some(image) = image {
            image.validate()?;
        }
        Ok(())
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
        Ok(())
    }

    /// Shape matches the stateless public card endpoints, not storage's image
    /// node representation. The player never receives the checkpoint itself.
    fn output(&self) -> Value {
        match self {
            Self::Blank {} => json!({"kind":"blank"}),
            Self::Npc {
                name,
                description,
                portrait,
            } => json!({"kind":"npc","name":name,"description":description,
                "portraitUrl":portrait.as_ref().map(|image| &image.url)}),
            Self::Location {
                name,
                description,
                image,
            } => json!({"kind":"location","name":name,"description":description,
                "imageUrl":image.as_ref().map(|image| &image.url)}),
            Self::Faction {
                name,
                description,
                image,
            } => json!({"kind":"faction","name":name,"description":description,
                "imageUrl":image.as_ref().map(|image| &image.url)}),
            Self::Directory {
                directory_kind,
                entries,
            } => {
                let entries: Vec<_> = entries.iter().map(|e|json!({"name":e.name,"description":e.description,"imageUrl":e.image.as_ref().map(|i|&i.url)})).collect();
                json!({"kind":"directory","directoryKind":directory_kind,"entries":entries})
            }
            Self::Inventory { gold, entries } => {
                json!({"kind":"inventory","inventory":{"gold":gold,"entries":entries}})
            }
            Self::Map {
                title,
                width,
                height,
                image,
                markers,
            } => {
                json!({"kind":"map","title":title,"width":width,"height":height,"imageUrl":image.url,"markers":markers})
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SelectedFrame {
    selection: Selection,
    frame: Frame,
    // GM checkpoint metadata only. An actively held map may predate an
    // archive/delete operation (even after other saved placement changes).
    // Preserve its Live bytes while paused, but never publish it again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    lifecycle_invalidated: bool,
    #[serde(default, skip_serializing_if = "Layers::is_default")]
    layers: Layers,
}

impl SelectedFrame {
    fn project(selection: Selection, campaign: &Campaign, folder: &Path) -> Result<Self, String> {
        let frame = Frame::project(&selection, campaign, folder)?;
        Ok(Self {
            selection,
            frame,
            lifecycle_invalidated: false,
            layers: Layers::default(),
        })
    }

    fn replace_base(&mut self, mut base: Self) {
        std::mem::swap(&mut base.layers, &mut self.layers);
        *self = base;
        self.layers.retarget_hint(current_view(&self.selection));
    }

    fn output(&self) -> Value {
        self.layers.output(&self.frame)
    }

    fn validate(&self) -> Result<(), String> {
        if !self.frame.matches(&self.selection) {
            return Err("Checkpoint selection and public frame kinds do not agree.".into());
        }
        if self.lifecycle_invalidated && !matches!(self.selection, Selection::Map { .. }) {
            return Err(
                "Only an explicitly held map can have invalidated lifecycle metadata.".into(),
            );
        }
        self.frame.validate()?;
        self.layers.validate()
    }

    fn refresh(&mut self, campaign: &Campaign, folder: &Path) {
        // A removed record cannot fall back to a private representation.
        self.replace_base(
            Self::project(self.selection.clone(), campaign, folder).unwrap_or_default(),
        );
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

    pub(super) fn validate_layer_budget(&self) -> Result<(), String> {
        self.live.layers.validate_metadata()?;
        self.next.layers.validate_metadata()
    }

    pub(super) fn hydrate_layers(&mut self, folder: &Path) -> Result<(), String> {
        self.validate_layer_budget()?;
        self.live.layers.hydrate(folder)?;
        self.next.layers.hydrate(folder)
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

    fn elapsed_ms(&self, now: Instant) -> u64 {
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

    pub(super) fn status(&self, now: Instant) -> Value {
        let mut status = json!({
            "presentationRevision":self.revision,
            "status":if !self.active() {"stopped"} else if self.checkpoint.paused {"paused"} else {"live"},
            "checkpointPaused":self.checkpoint.paused,
            "elapsedMs":self.elapsed_ms(now),
            "liveSelection":self.checkpoint.live.selection,
            "nextSelection":self.checkpoint.next.selection,
            "live":self.checkpoint.live.output(),
            "next":self.checkpoint.next.output(),
        });
        // Preserve the pre-v17 base-only status wire for clients that have
        // never enabled composition. These optional fields are GM-only.
        if !self.checkpoint.live.layers.is_default() || !self.checkpoint.next.layers.is_default() {
            status["liveLayers"] = self.checkpoint.live.layers.controls();
            status["nextLayers"] = self.checkpoint.next.layers.controls();
            status["liveHintRemainingMs"] = json!(self
                .checkpoint
                .live
                .layers
                .hint_remaining_ms(self.hint_elapsed_ms(now)));
            status["nextHintRemainingMs"] =
                json!(self
                    .checkpoint
                    .next
                    .layers
                    .hint_remaining_ms(if self.checkpoint.paused {
                        0
                    } else {
                        self.hint_elapsed_ms(now)
                    }));
        }
        status
    }

    pub(super) fn live(&self) -> Value {
        if self.active() {
            self.checkpoint.live.output()
        } else {
            Value::Null
        }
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
                next.checkpoint
                    .next
                    .layers
                    .revalidate_for_exposure(campaign);
            }
            Action::Stop if next.active() => {
                next.fold_timer(now);
                next.started = None;
            }
            Action::New => {
                next.checkpoint = Checkpoint::default();
                if next.active() {
                    next.started = Some(now);
                }
            }
            Action::Stage => {
                let selection = selection.ok_or("A stage selection is required.")?;
                let changed_base = selection != next.checkpoint.next.selection;
                let base = SelectedFrame::project(selection, campaign, folder)?;
                next.checkpoint.next.replace_base(base);
                if !next.checkpoint.paused {
                    if changed_base {
                        next.checkpoint
                            .next
                            .layers
                            .show_hint(current_view(&next.checkpoint.next.selection));
                        fresh_hint = next.checkpoint.next.layers.hint_remaining_ms(0).is_some();
                    }
                    next.checkpoint.live = next.checkpoint.next.clone();
                }
            }
            Action::Layer(action) => {
                let current = current_view(&next.checkpoint.next.selection);
                let layers = &mut next.checkpoint.next.layers;
                match action {
                    LayerAction::SetSpotlight { selection } => {
                        layers.set_spotlight(selection, campaign, folder)?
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
        let changed = self.active() != next.active()
            || self.checkpoint != next.checkpoint
            || reset
            || (fresh_hint && elapsed_hint > 0);
        if changed {
            if !fresh_hint && elapsed_hint > 0 {
                next.fold_hint(elapsed_hint);
            }
            next.checkpoint.validate_layer_budget()?;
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
        let destructive = super::record_lifecycle::destructive_change(previous, campaign);
        if !self.active() && !destructive {
            return Ok(next);
        }
        // A held historical map may contain markers no longer present in the
        // immediately preceding saved campaign. Any saved archive or delete
        // invalidates this snapshot for future exposure, without changing
        // the active paused output. Ordinary saves keep exact frozen frames.
        if destructive {
            if matches!(next.checkpoint.live.selection, Selection::Map { .. }) {
                next.checkpoint.live.lifecycle_invalidated = true;
            }
            if matches!(next.checkpoint.next.selection, Selection::Map { .. }) {
                next.checkpoint.next.lifecycle_invalidated = true;
            }
        }
        refresh_selected(&mut next.checkpoint.next, previous, campaign, folder)?;
        next.checkpoint
            .next
            .layers
            .refresh(previous, campaign, folder);
        if !next.checkpoint.paused {
            next.checkpoint.live = next.checkpoint.next.clone();
        } else if destructive && !next.active() {
            // Stopped means no active audience hold. Both checkpoints must
            // be safe for the next Play, even if the checkpoint is paused.
            revalidate_for_exposure(&mut next.checkpoint.live, campaign, folder)?;
        }
        if self.checkpoint != next.checkpoint {
            next.fold_hint(self.hint_elapsed_ms(now));
            next.checkpoint.validate_layer_budget()?;
            next.restart_hint_clock(now);
            next.fold_timer(now);
            next.revision += 1;
        }
        Ok(next)
    }
}

fn current_view(selection: &Selection) -> Option<AvailableView> {
    Some(match selection {
        Selection::Blank {} => return None,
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
    })
}

fn require_active_selection(selection: &Selection, campaign: &Campaign) -> Result<(), String> {
    use super::record_connections::RecordKind as Kind;
    let (kind, id) = match selection {
        Selection::Npc { npc_id } => (Kind::Npc, npc_id),
        Selection::Location { location_id } => (Kind::Location, location_id),
        Selection::Faction { faction_id } => (Kind::Faction, faction_id),
        Selection::Map { map_id } => (Kind::Map, map_id),
        _ => return Ok(()),
    };
    campaign.record_lifecycle.require_active(kind, id)
}

fn selection_available(selection: &Selection, campaign: &Campaign) -> bool {
    use super::record_connections::RecordKind as Kind;
    let (kind, id) = match selection {
        Selection::Npc { npc_id } => (Kind::Npc, npc_id),
        Selection::Location { location_id } => (Kind::Location, location_id),
        Selection::Faction { faction_id } => (Kind::Faction, faction_id),
        Selection::Map { map_id } => (Kind::Map, map_id),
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
    if !selection_available(&selected.selection, campaign) {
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
    if let Selection::Map { map_id } = &selected.selection {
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
        let before = Frame::project(&selected.selection, previous, folder).ok();
        let after = Frame::project(&selected.selection, campaign, folder).ok();
        if before != after {
            selected.refresh(campaign, folder);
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
) -> Vec<map_visibility::PublicMarker> {
    let scope = MapMarkerScope::new(map, campaign);
    map.visibility.public_markers_filtered(
        tiles,
        &map.pins,
        &map.tokens,
        map.party.as_ref(),
        |pin| scope.include_pin(pin),
        |token| scope.include_token(token),
    )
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
    Ok(map_markers(before, previous, &tiles) == map_markers(after, campaign, &tiles))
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
