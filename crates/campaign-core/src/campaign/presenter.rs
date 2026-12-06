//! Player output and its checkpoint are independent of campaign authoring history.
//! Never deserialize or project arbitrary GM records into a player frame.

use super::{assets, Campaign};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{path::Path, time::Instant};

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
}

impl Default for Selection {
    fn default() -> Self {
        Self::Blank {}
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
            url.to_owned()
        } else {
            assets::read_image_data_url(url, folder)?
        };
        let image = Self {
            kind: ImageKind::Img,
            url,
        };
        image.validate()?;
        Ok(image)
    }

    fn validate(&self) -> Result<(), String> {
        let (bytes, extension) = assets::decode_image_data_url(&self.url)?;
        if bytes.is_empty() || bytes.len() > 10 * 1024 * 1024 {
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

/// The allowlisted owned frame is frozen at publication time. It cannot contain
/// private notes, references, statblocks, banners or unselected records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    Inventory {
        gold: u64,
        entries: Vec<InventoryEntry>,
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

    fn matches(&self, selection: &Selection) -> bool {
        matches!(
            (self, selection),
            (Self::Blank {}, Selection::Blank {})
                | (Self::Npc { .. }, Selection::Npc { .. })
                | (Self::Location { .. }, Selection::Location { .. })
                | (Self::Faction { .. }, Selection::Faction { .. })
                | (Self::Inventory { .. }, Selection::Inventory {})
        )
    }

    fn validate(&self) -> Result<(), String> {
        let image = match self {
            Self::Npc { portrait, .. } => portrait,
            Self::Location { image, .. } | Self::Faction { image, .. } => image,
            _ => return Ok(()),
        };
        if let Some(image) = image {
            image.validate()?;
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
            Self::Inventory { gold, entries } => {
                json!({"kind":"inventory","inventory":{"gold":gold,"entries":entries}})
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SelectedFrame {
    selection: Selection,
    frame: Frame,
}

impl SelectedFrame {
    fn project(selection: Selection, campaign: &Campaign, folder: &Path) -> Result<Self, String> {
        let frame = Frame::project(&selection, campaign, folder)?;
        Ok(Self { selection, frame })
    }

    fn validate(&self) -> Result<(), String> {
        if !self.frame.matches(&self.selection) {
            return Err("Checkpoint selection and public frame kinds do not agree.".into());
        }
        self.frame.validate()
    }

    fn refresh(&mut self, campaign: &Campaign, folder: &Path) {
        // A removed record cannot fall back to a private representation.
        *self = Self::project(self.selection.clone(), campaign, folder).unwrap_or_default();
    }
}

/// Durable state contains frozen owned frames as well as GM-only selectors.
/// The active output handle and monotonic timer start never persist.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Checkpoint {
    paused: bool,
    live: SelectedFrame,
    next: SelectedFrame,
    elapsed_ms: u64,
}

impl Checkpoint {
    pub(super) fn validate(&self) -> Result<(), String> {
        self.live.validate()?;
        self.next.validate()?;
        if !self.paused && self.live != self.next {
            return Err("Non-paused checkpoint must have identical Live and Next.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Action {
    Play,
    Pause,
    Resume,
    Stop,
    Discard,
    New,
    Stage,
}

/// One runtime per campaign host. Candidate transitions are persisted before
/// replacing this value; a rejected or failed action never alters the output.
#[derive(Debug, Clone, Default)]
pub(super) struct Presenter {
    pub(super) revision: u64,
    checkpoint: Checkpoint,
    started: Option<Instant>,
}

impl Presenter {
    pub(super) fn restore(&mut self, checkpoint: Checkpoint) {
        self.revision += 1;
        self.checkpoint = checkpoint;
        self.started = None;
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

    pub(super) fn checkpoint(&self) -> &Checkpoint {
        &self.checkpoint
    }

    pub(super) fn status(&self, now: Instant) -> Value {
        json!({
            "presentationRevision":self.revision,
            "status":if !self.active() {"stopped"} else if self.checkpoint.paused {"paused"} else {"live"},
            "checkpointPaused":self.checkpoint.paused,
            "elapsedMs":self.elapsed_ms(now),
            "liveSelection":self.checkpoint.live.selection,
            "nextSelection":self.checkpoint.next.selection,
            "live":self.checkpoint.live.frame.output(),
            "next":self.checkpoint.next.frame.output()
        })
    }

    pub(super) fn live(&self) -> Value {
        if self.active() {
            self.checkpoint.live.frame.output()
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
        match action {
            Action::Play if !next.active() => {
                next.started = Some(now);
            }
            Action::Pause if next.active() && !next.checkpoint.paused => {
                next.checkpoint.paused = true;
                next.checkpoint.next = next.checkpoint.live.clone();
            }
            Action::Resume if next.active() && next.checkpoint.paused => {
                // Validate that the chosen record still belongs to the latest
                // saved campaign, but do not silently replace an unchanged
                // held frame. Next is already refreshed when records save.
                Frame::project(&next.checkpoint.next.selection, campaign, folder)?;
                next.checkpoint.live = next.checkpoint.next.clone();
                next.checkpoint.paused = false;
            }
            Action::Discard if next.checkpoint.paused => {
                next.checkpoint.next = next.checkpoint.live.clone();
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
                next.checkpoint.next = SelectedFrame::project(selection, campaign, folder)?;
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
            || matches!(action, Action::New);
        if changed {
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
    ) -> Self {
        let mut next = self.clone();
        if !self.active() {
            return next;
        }
        let selection = &self.checkpoint.next.selection;
        let before = Frame::project(selection, previous, folder).ok();
        let after = Frame::project(selection, campaign, folder).ok();
        if before == after {
            return next;
        }
        next.checkpoint.next.refresh(campaign, folder);
        if !next.checkpoint.paused {
            next.checkpoint.live = next.checkpoint.next.clone();
        }
        if self.checkpoint != next.checkpoint {
            next.fold_timer(now);
            next.revision += 1;
        }
        next
    }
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
