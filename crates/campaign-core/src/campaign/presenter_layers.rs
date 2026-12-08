//! Independent presentation composition layers.
//!
//! Mount as a private child of `presenter` so it can reuse the same typed,
//! allowlisted base card/image projection without allowing GM records into
//! player output. All mutating helpers are pure candidate-state changes; the
//! caller is responsible for Live/Next selection, revision guards and durable
//! checkpoint publication.

use super::{Campaign, Frame, FrameImage, PublicFrame, Selection, Viewport};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
#[cfg(test)]
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    io::{self, Write},
    path::Path,
};

const MAX_PRESENCE: usize = 16;
const MAX_ID_BYTES: usize = 1024;
// Count the actual JSON bytes (including escaped text and hydrated URLs).
// The combined base frame has a separate, preexisting transport budget.
const MAX_LAYER_JSON_BYTES: usize = 24 * 1024 * 1024;

struct LayerBudget(usize);

impl Write for LayerBudget {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self.0.checked_sub(bytes.len()).ok_or_else(|| {
            io::Error::other("Presenter layers exceed the serialized byte limit.")
        })?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
pub(super) const HINT_DURATION_MS: u64 = 4_000;

fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= MAX_ID_BYTES
}

/// Only a deliberate public card, not an arbitrary GM record or another
/// composed/base frame, can be selected as a spotlight in this slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum SpotlightSelection {
    Npc { npc_id: String },
    Location { location_id: String },
    Faction { faction_id: String },
    Item { item_id: String },
    Thread { thread_id: String },
}

impl SpotlightSelection {
    fn validate(&self) -> Result<(), String> {
        let id = match self {
            Self::Npc { npc_id } => npc_id,
            Self::Location { location_id } => location_id,
            Self::Faction { faction_id } => faction_id,
            Self::Item { item_id } => item_id,
            Self::Thread { thread_id } => thread_id,
        };
        if !valid_id(id) {
            return Err("Spotlight needs a nonempty, bounded record ID.".into());
        }
        Ok(())
    }

    fn base_selection(&self) -> Selection {
        match self {
            Self::Npc { npc_id } => Selection::Npc {
                npc_id: npc_id.clone(),
            },
            Self::Location { location_id } => Selection::Location {
                location_id: location_id.clone(),
            },
            Self::Faction { faction_id } => Selection::Faction {
                faction_id: faction_id.clone(),
            },
            Self::Item { item_id } => Selection::Item {
                item_id: item_id.clone(),
            },
            Self::Thread { thread_id } => Selection::Thread {
                thread_id: thread_id.clone(),
            },
        }
    }
}

/// A persistent spotlight separates the GM selector from the owned, frozen
/// public snapshot. A malformed selection/frame pairing must fail load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Spotlight {
    selection: SpotlightSelection,
    frame: Frame,
    // Revocation of a previously revealed explicit card cannot be undone
    // by re-reveal followed by Discard/Play of a held historical snapshot.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    revoked: bool,
}

impl Spotlight {
    fn project(
        selection: SpotlightSelection,
        campaign: &Campaign,
        folder: &Path,
    ) -> Result<Self, String> {
        selection.validate()?;
        let frame = Frame::project(&selection.base_selection(), campaign, folder)?;
        Ok(Self {
            selection,
            frame,
            revoked: false,
        })
    }

    fn validate_metadata(&self) -> Result<(), String> {
        self.selection.validate()?;
        if !self.frame.matches(&self.selection.base_selection()) {
            return Err("Spotlight selection and card kind do not agree.".into());
        }
        if self.revoked && !super::is_explicit_public_card(&self.selection.base_selection()) {
            return Err("Only an explicit public card can have revoked spotlight metadata.".into());
        }
        self.frame.validate_metadata()
    }

    fn validate(&self) -> Result<(), String> {
        self.validate_metadata()?;
        self.frame.validate()
    }

    /// Refresh only if the actual saved public projection changed. In
    /// particular, an unrelated save must not undo a previously discarded
    /// staged edit by re-projecting all frozen cards indiscriminately.
    fn refreshed(
        &self,
        previous: &Campaign,
        campaign: &Campaign,
        folder: &Path,
    ) -> Result<Option<Self>, String> {
        let selection = self.selection.base_selection();
        if self.revoked || !super::selection_available(&selection, campaign) {
            return Ok(None);
        }
        let before = Frame::project(&selection, previous, folder).ok();
        let after = Frame::project(&selection, campaign, folder)?;
        if before.as_ref() == Some(&after) {
            return Ok(Some(self.clone()));
        }
        Ok(Some(Self {
            selection: self.selection.clone(),
            frame: after,
            revoked: false,
        }))
    }
}

/// Revealing a presence entry is an explicit temporary choice. It does NOT
/// mutate the campaign's persistent party-knowledge records. Omitting the
/// identity on an authored entry is private by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PresenceIdentity {
    #[default]
    Unknown,
    Public,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PresencePlacement {
    #[default]
    Bottom,
    Left,
    Right,
}

/// GM-only choice. Speaking and identity are independent, including when
/// several people speak; the player does not receive this selector or ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PresenceSelector {
    pub npc_id: String,
    #[serde(default)]
    pub identity: PresenceIdentity,
    #[serde(default)]
    pub speaking: bool,
}

/// Whole ordered strip update. Visibility is separately authored so a GM can
/// hide the strip without losing the prepared cast, placement or speaking state.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PresenceSettings {
    #[serde(default)]
    pub visible: bool,
    #[serde(default)]
    pub placement: PresencePlacement,
    #[serde(default)]
    pub entries: Vec<PresenceSelector>,
}

fn validate_presence_selectors<'a>(
    selectors: impl IntoIterator<Item = &'a PresenceSelector>,
) -> Result<(), String> {
    let mut ids = HashSet::new();
    for selector in selectors {
        if !valid_id(&selector.npc_id) || !ids.insert(selector.npc_id.as_str()) {
            return Err("Presence entries need unique, nonempty, bounded NPC IDs.".into());
        }
        if ids.len() > MAX_PRESENCE {
            return Err(format!("Presence may contain at most {MAX_PRESENCE} NPCs."));
        }
    }
    Ok(())
}

/// The unknown identity snapshot contains no field capable of storing a name,
/// portrait or other identifying information. Even a malformed checkpoint
/// cannot place such a field in this variant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "identity", rename_all = "camelCase", deny_unknown_fields)]
enum PresenceSnapshot {
    Unknown {},
    Public {
        name: String,
        portrait: Option<FrameImage>,
    },
}

impl PresenceSnapshot {
    fn project(
        selector: &PresenceSelector,
        campaign: &Campaign,
        folder: &Path,
    ) -> Result<Self, String> {
        campaign.record_lifecycle.require_active(
            super::super::record_connections::RecordKind::Npc,
            &selector.npc_id,
        )?;
        let npc = campaign
            .npcs
            .iter()
            .find(|npc| npc.id == selector.npc_id)
            .ok_or("Presence NPC not found in saved campaign.")?;
        match selector.identity {
            // Deliberately do not even read the private record's name or
            // portrait when producing an anonymous silhouette.
            PresenceIdentity::Unknown => Ok(Self::Unknown {}),
            PresenceIdentity::Public => Ok(Self::Public {
                name: npc.name.clone(),
                portrait: npc
                    .presentation
                    .portrait
                    .as_ref()
                    .and_then(|image| FrameImage::from_url(&image.url, folder).ok()),
            }),
        }
    }

    fn validate_metadata(&self, identity: PresenceIdentity) -> Result<(), String> {
        match (self, identity) {
            (Self::Unknown {}, PresenceIdentity::Unknown) => Ok(()),
            (Self::Public { name, .. }, PresenceIdentity::Public) => {
                if name.trim().is_empty() {
                    return Err("Public presence requires a nonempty display name.".into());
                }
                Ok(())
            }
            _ => Err("Presence identity and public snapshot do not agree.".into()),
        }
    }

    fn validate(&self, identity: PresenceIdentity) -> Result<(), String> {
        self.validate_metadata(identity)?;
        if let Self::Public {
            portrait: Some(portrait),
            ..
        } = self
        {
            portrait.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PresenceEntry {
    selector: PresenceSelector,
    snapshot: PresenceSnapshot,
}

/// Closed, output-only DTO. No GM identity, description, asset path, or
/// raw record may be added through a generic serialized value.
#[derive(Serialize, JsonSchema)]
#[serde(
    tag = "identity",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum PublicPresenceEntry<'a> {
    Unknown {
        label: UnknownLabel,
        speaking: bool,
    },
    Public {
        name: &'a str,
        portrait_url: Option<&'a str>,
        speaking: bool,
    },
}

#[derive(Serialize, JsonSchema)]
enum UnknownLabel {
    Unknown,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PublicPresence<'a> {
    placement: PresencePlacement,
    entries: Vec<PublicPresenceEntry<'a>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PresenceLayer {
    visible: bool,
    placement: PresencePlacement,
    entries: Vec<PresenceEntry>,
}

impl PresenceLayer {
    fn project(
        settings: PresenceSettings,
        campaign: &Campaign,
        folder: &Path,
    ) -> Result<Self, String> {
        validate_presence_selectors(&settings.entries)?;
        let entries = settings
            .entries
            .into_iter()
            .map(|selector| {
                let snapshot = PresenceSnapshot::project(&selector, campaign, folder)?;
                Ok(PresenceEntry { selector, snapshot })
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            visible: settings.visible,
            placement: settings.placement,
            entries,
        })
    }

    fn settings(&self) -> PresenceSettings {
        PresenceSettings {
            visible: self.visible,
            placement: self.placement,
            entries: self
                .entries
                .iter()
                .map(|entry| entry.selector.clone())
                .collect(),
        }
    }

    fn validate(&self) -> Result<(), String> {
        validate_presence_selectors(self.entries.iter().map(|entry| &entry.selector))?;
        for entry in &self.entries {
            entry.snapshot.validate(entry.selector.identity)?;
        }
        Ok(())
    }

    fn output(&self) -> Option<PublicPresence<'_>> {
        if !self.visible || self.entries.is_empty() {
            return None;
        }
        Some(PublicPresence {
            placement: self.placement,
            entries: self
                .entries
                .iter()
                .map(|entry| match &entry.snapshot {
                    PresenceSnapshot::Unknown {} => PublicPresenceEntry::Unknown {
                        label: UnknownLabel::Unknown,
                        speaking: entry.selector.speaking,
                    },
                    PresenceSnapshot::Public { name, portrait } => PublicPresenceEntry::Public {
                        name,
                        portrait_url: portrait.as_ref().map(|image| image.url.as_str()),
                        speaking: entry.selector.speaking,
                    },
                })
                .collect(),
        })
    }

    fn refresh(&mut self, previous: &Campaign, campaign: &Campaign, folder: &Path) {
        self.entries.retain_mut(|entry| {
            let before = PresenceSnapshot::project(&entry.selector, previous, folder).ok();
            let after = PresenceSnapshot::project(&entry.selector, campaign, folder).ok();
            if before == after && after.is_some() {
                return true;
            }
            if let Some(snapshot) = after {
                entry.snapshot = snapshot;
                true
            } else {
                // A removed source cannot fall back to a private record or
                // another identity. It is simply absent from the new frame.
                false
            }
        });
    }
}

/// Only implemented public view categories may appear in a hint. Labels are
/// fixed by the renderer; never accept arbitrary GM tab/workspace names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AvailableView {
    Inventory,
    Maps,
    Characters,
    Factions,
    Locations,
    Scenes,
}

fn default_views() -> Vec<AvailableView> {
    // Historical and fresh checkpoints retain the base-only wire until the
    // GM explicitly enables categories; configured hints are automatic.
    Vec::new()
}

fn validate_views(views: &[AvailableView]) -> Result<(), String> {
    if views.len() > 6 || views.iter().collect::<HashSet<_>>().len() != views.len() {
        return Err("Available view categories must be unique and supported.".into());
    }
    Ok(())
}

/// Explicit, guarded composition changes; no arbitrary public payloads.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum LayerAction {
    SetSpotlight {
        selection: SpotlightSelection,
    },
    SetNoteImageSpotlight {
        source: super::super::note_image_spotlight::Source,
        expected_sha256: String,
        expected_revision: u64,
        confirmed: bool,
    },
    DismissSpotlight {},
    SetPresence {
        settings: PresenceSettings,
    },
    ConfigureHint {
        enabled_views: Vec<AvailableView>,
    },
    ShowHint {},
    DismissHint {},
    TickHint {},
}

/// A persisted visual hint and its remaining visible duration. Runtime
/// monotonic time is managed by the Presenter, not serialized here. Timers
/// never go to the player, so a paused Live wire payload remains exact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ViewHint {
    views: Vec<AvailableView>,
    current: Option<AvailableView>,
    remaining_ms: u64,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PublicViewHint<'a> {
    views: &'a [AvailableView],
    current: Option<AvailableView>,
}

impl ViewHint {
    fn new(views: &[AvailableView], current: Option<AvailableView>) -> Option<Self> {
        (!views.is_empty()).then(|| Self {
            views: views.to_vec(),
            current: current.filter(|view| views.contains(view)),
            remaining_ms: HINT_DURATION_MS,
        })
    }

    fn validate(&self) -> Result<(), String> {
        validate_views(&self.views)?;
        if self.views.is_empty()
            || self.current.is_some_and(|view| !self.views.contains(&view))
            || !(1..=HINT_DURATION_MS).contains(&self.remaining_ms)
        {
            return Err("Invalid available-views hint checkpoint.".into());
        }
        Ok(())
    }

    fn output(&self) -> PublicViewHint<'_> {
        PublicViewHint {
            views: &self.views,
            current: self.current,
        }
    }

    fn remaining_after(&self, elapsed_ms: u64) -> u64 {
        self.remaining_ms.saturating_sub(elapsed_ms)
    }

    /// Persist the time remaining on a meaningful checkpoint write without
    /// changing the published visible payload. If the deadline came due but
    /// an expiry action has not yet committed, retain the visible hint (and
    /// at least one millisecond) so pausing at that instant freezes exactly
    /// the last published frame. Resume always auto-shows a fresh hint.
    fn fold_visible(&mut self, elapsed_ms: u64) {
        self.remaining_ms = self.remaining_after(elapsed_ms).max(1);
    }
}

/// Owned, explicitly confirmed raster; no private note identity or metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TemporaryImageSpotlight {
    image: FrameImage,
    width: u32,
    height: u32,
}
impl TemporaryImageSpotlight {
    fn validate_metadata(&self) -> Result<(), String> {
        super::super::note_image_spotlight::validate_dimensions(self.width, self.height)
    }
    fn validate(&self) -> Result<(), String> {
        self.validate_metadata()?;
        super::super::scene::validate_loaded_raster(&self.image.url, self.width, self.height)
    }
}
/// Private composition state persisted separately in both Live and Next.
/// Defaults allow historical checkpoints without layers to decode unchanged.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Layers {
    #[serde(default)]
    spotlight: Option<Spotlight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    temporary_image_spotlight: Option<TemporaryImageSpotlight>,
    #[serde(default)]
    presence: PresenceLayer,
    #[serde(default = "default_views")]
    enabled_views: Vec<AvailableView>,
    #[serde(default)]
    hint: Option<ViewHint>,
}

impl Default for Layers {
    fn default() -> Self {
        Self {
            spotlight: None,
            temporary_image_spotlight: None,
            presence: PresenceLayer::default(),
            enabled_views: default_views(),
            hint: None,
        }
    }
}

#[derive(Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum PublicSpotlight<'a> {
    Image {
        image_url: &'a str,
        width: u32,
        height: u32,
    },
    Npc {
        name: &'a str,
        description: &'a str,
        portrait_url: Option<&'a str>,
    },
    Location {
        name: &'a str,
        description: &'a str,
        image_url: Option<&'a str>,
    },
    Faction {
        name: &'a str,
        description: &'a str,
        image_url: Option<&'a str>,
    },
    Item {
        title: &'a str,
        description: &'a str,
    },
    Thread {
        title: &'a str,
        description: &'a str,
    },
}
impl<'a> PublicSpotlight<'a> {
    fn from_frame(frame: &'a Frame) -> Option<Self> {
        match frame.public() {
            PublicFrame::Npc {
                name,
                description,
                portrait_url,
            } => Some(Self::Npc {
                name,
                description,
                portrait_url,
            }),
            PublicFrame::Location {
                name,
                description,
                image_url,
                ..
            } => Some(Self::Location {
                name,
                description,
                image_url,
            }),
            PublicFrame::Faction {
                name,
                description,
                image_url,
                ..
            } => Some(Self::Faction {
                name,
                description,
                image_url,
            }),
            PublicFrame::Item { title, description } => Some(Self::Item { title, description }),
            PublicFrame::Thread { title, description } => Some(Self::Thread { title, description }),
            _ => None, // Invalid checkpoint spotlight variants are rejected before exposure.
        }
    }
}
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum CompositionKind {
    Composition,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PublicComposition<'a> {
    kind: CompositionKind,
    base: PublicFrame<'a>,
    spotlight: Option<PublicSpotlight<'a>>,
    presence: Option<PublicPresence<'a>>,
    hint: Option<PublicViewHint<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Viewport")]
    viewport: Option<Viewport>,
}

#[derive(Serialize, JsonSchema)]
#[serde(untagged)]
pub(super) enum LayerOutput<'a> {
    Base(PublicFrame<'a>),
    Composition(PublicComposition<'a>),
}

/// Typed GM-only controls serialized by the Presenter status result.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct LayerControls<'a> {
    spotlight_selection: Option<&'a SpotlightSelection>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    temporary_image_spotlight: bool,
    presence: PresenceSettings,
    enabled_views: &'a [AvailableView],
}

impl Layers {
    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    fn remaining_budget(&self) -> Result<usize, String> {
        let mut budget = LayerBudget(MAX_LAYER_JSON_BYTES);
        serde_json::to_writer(&mut budget, self).map_err(|error| error.to_string())?;
        Ok(budget.0)
    }

    pub(super) fn validate_metadata(&self) -> Result<(), String> {
        // Validate all selectors, cardinality and variant pairing before any
        // persisted asset reference is read, including duplicate identities.
        if let Some(spotlight) = &self.spotlight {
            spotlight.validate_metadata()?;
        }
        if let Some(image) = &self.temporary_image_spotlight {
            if self.spotlight.is_some() {
                return Err("Only one spotlight can be active.".into());
            }
            image.validate_metadata()?;
        }
        validate_presence_selectors(self.presence.entries.iter().map(|entry| &entry.selector))?;
        for entry in &self.presence.entries {
            entry.snapshot.validate_metadata(entry.selector.identity)?;
        }
        validate_views(&self.enabled_views)?;
        if let Some(hint) = &self.hint {
            hint.validate()?;
            if hint.views != self.enabled_views {
                return Err(
                    "Available-views hint disagrees with its configured categories.".into(),
                );
            }
        }
        self.remaining_budget()?;
        Ok(())
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        self.validate_metadata()?;
        if let Some(spotlight) = &self.spotlight {
            spotlight.validate()?;
        }
        if let Some(image) = &self.temporary_image_spotlight {
            image.validate()?;
        }
        self.presence.validate()
    }

    pub(super) fn validate_stored_images(&self) -> Result<(), String> {
        if let Some(spotlight) = &self.spotlight {
            spotlight.frame.validate_stored_images()?;
        }
        if let Some(image) = &self.temporary_image_spotlight {
            if super::super::assets::validate_player_asset_reference(&image.image.url)?
                != "image/webp"
            {
                return Err("Temporary note spotlight requires managed WebP.".into());
            }
        }
        for entry in &self.presence.entries {
            if let PresenceSnapshot::Public {
                portrait: Some(portrait),
                ..
            } = &entry.snapshot
            {
                super::super::assets::validate_player_asset_reference(&portrait.url)?;
            }
        }
        Ok(())
    }

    /// Hydrate only the typed image fields. File length is checked before
    /// reading and the read is capped by the remaining aggregate encoded
    /// budget, so repeated references cannot amplify a small raw checkpoint.
    pub(super) fn hydrate(&mut self, folder: &Path) -> Result<(), String> {
        self.validate_metadata()?;
        self.validate_stored_images()?;
        let mut remaining = self.remaining_budget()?;
        let mut hydrate = |image: &mut FrameImage| -> Result<(), String> {
            // Stored asset paths and resulting base64 URLs are ASCII and
            // require no JSON escaping (the asset helper validates paths).
            let max_url_bytes = remaining
                .checked_add(image.url.len())
                .ok_or("Presenter layers exceed the serialized byte limit.")?;
            let url = super::super::assets::read_player_image_data_url(
                &image.url,
                folder,
                max_url_bytes,
            )?;
            remaining = max_url_bytes
                .checked_sub(url.len())
                .ok_or("Presenter layers exceed the serialized byte limit.")?;
            image.url = url;
            Ok(())
        };
        if let Some(spotlight) = &mut self.spotlight {
            let image = match &mut spotlight.frame {
                Frame::Npc { portrait, .. } => portrait.as_mut(),
                Frame::Location { image, .. } | Frame::Faction { image, .. } => image.as_mut(),
                Frame::Item { .. } | Frame::Thread { .. } => None,
                _ => return Err("Spotlight selection and card kind do not agree.".into()),
            };
            if let Some(image) = image {
                hydrate(image)?;
            }
        }
        if let Some(image) = &mut self.temporary_image_spotlight {
            hydrate(&mut image.image)?;
        }
        for entry in &mut self.presence.entries {
            if let PresenceSnapshot::Public {
                portrait: Some(portrait),
                ..
            } = &mut entry.snapshot
            {
                hydrate(portrait)?;
            }
        }
        self.validate()
    }

    pub(super) fn invalidate_revoked_card(
        &mut self,
        previous: &Campaign,
        campaign: &Campaign,
    ) -> bool {
        if let Some(spotlight) = &mut self.spotlight {
            if super::public_card_revoked(&spotlight.selection.base_selection(), previous, campaign)
            {
                spotlight.revoked = true;
                return true;
            }
        }
        false
    }

    /// A new exposure cannot publish an archived/deleted source, even
    /// when the frozen frame predates that lifecycle change. Preserve the
    /// exact snapshots of other available sources.
    pub(super) fn revalidate_for_exposure(&mut self, campaign: &Campaign) {
        use super::super::record_connections::RecordKind;
        if self.spotlight.as_ref().is_some_and(|spotlight| {
            spotlight.revoked
                || !super::selection_available(&spotlight.selection.base_selection(), campaign)
        }) {
            self.spotlight = None;
        }
        self.presence.entries.retain(|entry| {
            campaign
                .record_lifecycle
                .require_active(RecordKind::Npc, &entry.selector.npc_id)
                .is_ok()
                && campaign
                    .npcs
                    .iter()
                    .any(|npc| npc.id == entry.selector.npc_id)
        });
    }

    pub(super) fn set_spotlight(
        &mut self,
        selection: SpotlightSelection,
        campaign: &Campaign,
        folder: &Path,
    ) -> Result<(), String> {
        self.spotlight = Some(Spotlight::project(selection, campaign, folder)?);
        self.temporary_image_spotlight = None;
        Ok(())
    }

    pub(super) fn set_note_image_spotlight(
        &mut self,
        source: &super::super::note_image_spotlight::Source,
        expected_sha256: &str,
        campaign: &Campaign,
        folder: &Path,
    ) -> Result<(), String> {
        let prepared = super::super::note_image_spotlight::preview(campaign, folder, source)?;
        if prepared.sha256 != expected_sha256 {
            return Err("Reviewed note image changed; preview again.".into());
        }
        let image = TemporaryImageSpotlight {
            image: FrameImage::from_url(&prepared.image_url, folder)?,
            width: prepared.width,
            height: prepared.height,
        };
        image.validate()?;
        self.spotlight = None;
        self.temporary_image_spotlight = Some(image);
        Ok(())
    }
    pub(super) fn dismiss_spotlight(&mut self) {
        self.spotlight = None;
        self.temporary_image_spotlight = None;
    }

    pub(super) fn set_presence(
        &mut self,
        settings: PresenceSettings,
        campaign: &Campaign,
        folder: &Path,
    ) -> Result<(), String> {
        self.presence = PresenceLayer::project(settings, campaign, folder)?;
        Ok(())
    }

    /// A configuration change is explicit GM control, not a view change.
    /// Keep the previous remaining duration if a hint was already visible;
    /// an empty enabled list immediately hides the staged/active hint.
    pub(super) fn configure_hint(
        &mut self,
        enabled_views: Vec<AvailableView>,
        current: Option<AvailableView>,
    ) -> Result<(), String> {
        validate_views(&enabled_views)?;
        if let Some(old_hint) = &self.hint {
            self.hint = ViewHint::new(&enabled_views, current).map(|mut new_hint| {
                new_hint.remaining_ms = old_hint.remaining_ms;
                new_hint
            });
        }
        self.enabled_views = enabled_views;
        Ok(())
    }

    /// If the base changes without starting a cue (e.g. staging while
    /// paused or a lifecycle-invalidated base), update only its emphasis.
    pub(super) fn retarget_hint(&mut self, current: Option<AvailableView>) {
        if let Some(hint) = &mut self.hint {
            hint.current = current.filter(|view| hint.views.contains(view));
        }
    }

    /// Fresh automatic/manual cue; the caller decides when the selected base
    /// changes or Resume publishes, and starts/restarts the runtime timer.
    /// No-op output when all available categories have been disabled.
    pub(super) fn show_hint(&mut self, current: Option<AvailableView>) {
        self.hint = ViewHint::new(&self.enabled_views, current);
    }

    pub(super) fn dismiss_hint(&mut self) {
        self.hint = None;
    }

    /// GM-only countdown. A query may report zero when the next expiry tick
    /// is due; it does not mutate a frozen/public frame.
    pub(super) fn hint_remaining_ms(&self, elapsed_ms: u64) -> Option<u64> {
        self.hint
            .as_ref()
            .map(|hint| hint.remaining_after(elapsed_ms))
    }

    pub(super) fn fold_hint(&mut self, elapsed_ms: u64) {
        if let Some(hint) = &mut self.hint {
            hint.fold_visible(elapsed_ms);
        }
    }

    /// Explicit candidate expiry. Before the deadline this is a true no-op.
    /// The Presenter must not call it for paused/stopped output.
    pub(super) fn tick_hint(&mut self, elapsed_ms: u64) -> bool {
        if self.hint_remaining_ms(elapsed_ms) == Some(0) {
            self.dismiss_hint();
            return true;
        }
        false
    }

    /// Update only relevant changed saved card/presence snapshots; hint
    /// configuration and timing are independent of domain updates.
    pub(super) fn refresh(
        &mut self,
        previous: &Campaign,
        campaign: &Campaign,
        folder: &Path,
    ) -> Result<(), String> {
        self.revalidate_for_exposure(campaign);
        if let Some(spotlight) = &self.spotlight {
            self.spotlight = spotlight.refreshed(previous, campaign, folder)?;
        }
        self.presence.refresh(previous, campaign, folder);
        Ok(())
    }

    /// GM-only metadata for composing layers. Do not send this to a player;
    /// selectors include the underlying identity of anonymous silhouettes.
    pub(super) fn controls(&self) -> LayerControls<'_> {
        LayerControls {
            spotlight_selection: self
                .spotlight
                .as_ref()
                .map(|spotlight| &spotlight.selection),
            temporary_image_spotlight: self.temporary_image_spotlight.is_some(),
            presence: self.presence.settings(),
            enabled_views: &self.enabled_views,
        }
    }

    /// Only this value is appropriate for the independent player window. The
    /// base wire shape remains unchanged when there are no visible overlays.
    pub(super) fn public<'a>(
        &'a self,
        base: &'a Frame,
        viewport: Option<Viewport>,
    ) -> LayerOutput<'a> {
        let presence = self.presence.output();
        if self.spotlight.is_none()
            && self.temporary_image_spotlight.is_none()
            && presence.is_none()
            && self.hint.is_none()
            && viewport.is_none()
        {
            return LayerOutput::Base(base.public());
        }
        LayerOutput::Composition(PublicComposition {
            kind: CompositionKind::Composition,
            base: base.public(),
            spotlight: self
                .spotlight
                .as_ref()
                .and_then(|spotlight| PublicSpotlight::from_frame(&spotlight.frame))
                .or_else(|| {
                    self.temporary_image_spotlight
                        .as_ref()
                        .map(|image| PublicSpotlight::Image {
                            image_url: &image.image.url,
                            width: image.width,
                            height: image.height,
                        })
                }),
            presence,
            hint: self.hint.as_ref().map(ViewHint::output),
            viewport,
        })
    }

    #[cfg(test)]
    pub(super) fn output(&self, base: &Frame) -> Value {
        serde_json::to_value(self.public(base, None)).expect("player layers serialize")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRIVATE_NAME: &str = "PRIVATE_UNKNOWN_NAME";
    const PRIVATE_ID: &str = "PRIVATE_UNKNOWN_ID";
    const PUBLIC_ID: &str = "PRIVATE_PUBLIC_ID";
    const PORTRAIT_URL: &str = "data:image/png;base64,iVBORw0KGgo=";

    fn campaign() -> Campaign {
        serde_json::from_value(json!({
            "format":"ttrpg-campaign","schemaVersion":1,"id":"fixture",
            "name":"Fixture","createdAt":"2026-01-01","updatedAt":"2026-01-01",
            "workspace":null,"section":null,"sidebar":{"width":256,"open":true},
            "npcs":[
                {"id":PRIVATE_ID,"name":PRIVATE_NAME,"notes":[{"type":"p","children":[{"text":"PRIVATE_UNKNOWN_NOTE"}]}]},
                {"id":PUBLIC_ID,"name":"Guide","notes":[{"type":"p","children":[{"text":"PRIVATE_PUBLIC_NOTE"}]}]},
                {"id":"third","name":"Merchant","notes":[{"type":"p","children":[{"text":""}]}]}
            ]
        })).unwrap()
    }

    fn fixture() -> Campaign {
        let mut campaign = campaign();
        campaign.npcs[0].presentation.portrait = Some(super::super::super::NpcImage {
            kind: "img".into(),
            url: PORTRAIT_URL.into(),
        });
        campaign.npcs[1].presentation.portrait = Some(super::super::super::NpcImage {
            kind: "img".into(),
            url: PORTRAIT_URL.into(),
        });
        campaign.npcs[1].presentation.player_description = "Public guide description".into();
        campaign
    }

    fn presence() -> PresenceSettings {
        serde_json::from_value(json!({
            "visible":true,"placement":"left","entries":[
                {"npcId":PRIVATE_ID,"speaking":true},
                {"npcId":PUBLIC_ID,"identity":"public","speaking":true},
                {"npcId":"third","identity":"public"}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn multiple_presence_entries_are_allowlisted_and_unknown_is_private_by_default() {
        let campaign = fixture();
        let folder = Path::new(".");
        let mut layers = Layers::default();
        let base = Frame::Blank {};
        assert!(layers.is_default());
        assert_eq!(layers.output(&base), json!({"kind":"blank"}));
        layers.set_presence(presence(), &campaign, folder).unwrap();
        let output = layers.output(&base);
        assert_eq!(
            output,
            json!({"kind":"composition","base":{"kind":"blank"},"spotlight":null,"hint":null,"presence":{
                "placement":"left","entries":[
                    {"identity":"unknown","label":"Unknown","speaking":true},
                    {"identity":"public","name":"Guide","portraitUrl":PORTRAIT_URL,"speaking":true},
                    {"identity":"public","name":"Merchant","portraitUrl":null,"speaking":false}
                ]
            }})
        );
        let text = output.to_string();
        for private in [
            PRIVATE_ID,
            PRIVATE_NAME,
            PUBLIC_ID,
            "PRIVATE_UNKNOWN_NOTE",
            "PRIVATE_PUBLIC_NOTE",
            "Public guide description",
        ] {
            assert!(!text.contains(private));
        }
        assert_eq!(
            serde_json::to_value(layers.controls()).unwrap()["presence"]["entries"][0]["npcId"],
            PRIVATE_ID
        );
        let checkpoint = serde_json::to_value(&layers).unwrap();
        let restored: Layers = serde_json::from_value(checkpoint).unwrap();
        restored.validate().unwrap();
        assert_eq!(restored, layers);
        let mut hidden = presence();
        hidden.visible = false;
        layers.set_presence(hidden, &campaign, folder).unwrap();
        assert_eq!(layers.output(&base), base.output());
        assert_eq!(
            serde_json::to_value(layers.controls()).unwrap()["presence"]["entries"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        // Neither staging nor hiding used a mutating campaign reference.
        assert_eq!(campaign.npcs[0].name, PRIVATE_NAME);
    }

    #[test]
    fn spotlight_dismissal_preserves_base_presence_and_hint() {
        let campaign = fixture();
        let folder = Path::new(".");
        let mut layers = Layers::default();
        let base = Frame::Inventory {
            gold: 8,
            entries: Vec::new(),
        };
        layers.set_presence(presence(), &campaign, folder).unwrap();
        layers
            .configure_hint(vec![AvailableView::Inventory], None)
            .unwrap();
        layers.show_hint(Some(AvailableView::Inventory));
        let underlying = layers.output(&base);
        layers
            .set_spotlight(
                SpotlightSelection::Npc {
                    npc_id: PUBLIC_ID.into(),
                },
                &campaign,
                folder,
            )
            .unwrap();
        let composed = layers.output(&base);
        assert_eq!(composed["base"], underlying["base"]);
        assert_eq!(composed["presence"], underlying["presence"]);
        assert_eq!(composed["hint"], underlying["hint"]);
        assert_eq!(
            composed["spotlight"],
            json!({"kind":"npc","name":"Guide","description":"Public guide description","portraitUrl":PORTRAIT_URL})
        );
        layers.dismiss_spotlight();
        assert_eq!(layers.output(&base), underlying);
        layers.dismiss_spotlight();
        assert_eq!(layers.output(&base), underlying);
    }

    #[test]
    fn saved_refresh_is_per_snapshot_and_missing_sources_fail_closed() {
        let previous = fixture();
        let mut current = fixture();
        let folder = Path::new(".");
        let base = Frame::Blank {};
        let mut layers = Layers::default();
        layers.set_presence(presence(), &previous, folder).unwrap();
        layers
            .set_spotlight(
                SpotlightSelection::Npc {
                    npc_id: PUBLIC_ID.into(),
                },
                &previous,
                folder,
            )
            .unwrap();
        layers
            .configure_hint(vec![AvailableView::Characters], None)
            .unwrap();
        layers.show_hint(Some(AvailableView::Characters));
        layers.fold_hint(1_000);
        let original = layers.clone();
        current.npcs[0].name = "CHANGED_PRIVATE_NAME".into();
        current.npcs[0].presentation.portrait = None;
        current.npcs[1].notes =
            vec![json!({"type":"p","children":[{"text":"CHANGED_PRIVATE_NOTE"}]})];
        layers.refresh(&previous, &current, folder).unwrap();
        assert_eq!(layers, original);
        current.npcs[1].name = "Changed guide".into();
        current.npcs[1].presentation.player_description = "Updated public card".into();
        layers.refresh(&previous, &current, folder).unwrap();
        let output = layers.output(&base);
        assert_eq!(
            output["presence"]["entries"][0],
            original.output(&base)["presence"]["entries"][0]
        );
        assert_eq!(output["presence"]["entries"][1]["name"], "Changed guide");
        assert_eq!(output["spotlight"]["description"], "Updated public card");
        assert_eq!(layers.hint_remaining_ms(0), Some(3_000));
        let mut deleted = current.clone();
        deleted.npcs.remove(1);
        let mut safe = layers.clone();
        safe.revalidate_for_exposure(&deleted);
        assert!(safe.output(&base)["spotlight"].is_null());
        assert_eq!(
            safe.output(&base)["presence"]["entries"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        layers.refresh(&current, &deleted, folder).unwrap();
        let output = layers.output(&base);
        assert!(output["spotlight"].is_null());
        assert_eq!(output["presence"]["entries"].as_array().unwrap().len(), 2);
        let after_prune = layers.clone();
        layers.revalidate_for_exposure(&deleted);
        assert_eq!(layers, after_prune);
        // A deliberately discarded held snapshot survives an unrelated save
        // when the before/after saved public projection itself did not change.
        let mut held = original;
        let before_held = held.clone();
        held.refresh(&current, &current, folder).unwrap();
        assert_eq!(held, before_held);
    }

    #[test]
    fn strict_layer_inputs_and_checkpoint_pairings_reject_malformed_data_atomically() {
        let campaign = fixture();
        let folder = Path::new(".");
        assert!(serde_json::from_value::<SpotlightSelection>(json!({"kind":"inventory"})).is_err());
        assert!(serde_json::from_value::<SpotlightSelection>(
            json!({"kind":"npc","npcId":"x","notes":"private"})
        )
        .is_err());
        assert!(serde_json::from_value::<PresenceSettings>(
            json!({"entries":[{"npcId":"x","name":"not accepted"}]})
        )
        .is_err());
        assert!(serde_json::from_value::<PresenceIdentity>(json!("secret")).is_err());
        assert!(serde_json::from_value::<AvailableView>(json!("GM secret tab")).is_err());
        let mut layers = Layers::default();
        layers.set_presence(presence(), &campaign, folder).unwrap();
        layers
            .set_spotlight(
                SpotlightSelection::Npc {
                    npc_id: PUBLIC_ID.into(),
                },
                &campaign,
                folder,
            )
            .unwrap();
        let before = layers.clone();
        let mut duplicate = presence();
        duplicate.entries.push(duplicate.entries[0].clone());
        assert!(layers.set_presence(duplicate, &campaign, folder).is_err());
        let mut excessive = presence();
        excessive.entries = (0..=MAX_PRESENCE)
            .map(|index| PresenceSelector {
                npc_id: index.to_string(),
                identity: PresenceIdentity::Unknown,
                speaking: false,
            })
            .collect();
        assert!(layers.set_presence(excessive, &campaign, folder).is_err());
        let mut missing = presence();
        missing.entries[0].npc_id = "missing".into();
        assert!(layers.set_presence(missing, &campaign, folder).is_err());
        assert!(layers
            .set_spotlight(
                SpotlightSelection::Npc {
                    npc_id: "missing".into()
                },
                &campaign,
                folder
            )
            .is_err());
        assert_eq!(layers, before);
        let mut malformed = serde_json::to_value(&layers).unwrap();
        malformed["presence"]["entries"][0]["snapshot"]["name"] = json!(PRIVATE_NAME);
        assert!(serde_json::from_value::<Layers>(malformed).is_err());
        let mut mismatch = serde_json::to_value(&layers).unwrap();
        mismatch["presence"]["entries"][0]["selector"]["identity"] = json!("public");
        let mismatch: Layers = serde_json::from_value(mismatch).unwrap();
        assert!(mismatch.validate().is_err());
        let mut mismatch = serde_json::to_value(&layers).unwrap();
        mismatch["spotlight"]["frame"] = json!({"kind":"blank"});
        let mismatch: Layers = serde_json::from_value(mismatch).unwrap();
        assert!(mismatch.validate().is_err());
    }

    #[test]
    fn pre_hydration_budget_rejects_excessive_persisted_presence_count() {
        let mut layers = Layers::default();
        layers
            .set_presence(presence(), &fixture(), Path::new("."))
            .unwrap();
        let entry = layers.presence.entries[1].clone();
        for index in 0..MAX_PRESENCE {
            let mut entry = entry.clone();
            entry.selector.npc_id = format!("fixture-{index}");
            // Relative stored references are not hydrated at this stage.
            if let PresenceSnapshot::Public {
                portrait: Some(portrait),
                ..
            } = &mut entry.snapshot
            {
                portrait.url = "assets/fixture.png".into();
            }
            layers.presence.entries.push(entry);
        }
        assert!(layers.validate_metadata().unwrap_err().contains("at most"));
    }

    #[test]
    fn hydration_rejects_duplicate_selectors_before_lookup_and_bounds_repeated_assets() {
        use sha2::{Digest, Sha256};
        use std::fs;

        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path();
        let mut layers = Layers::default();
        layers.set_presence(presence(), &fixture(), folder).unwrap();
        let missing = format!("assets/{}.png", "0".repeat(64));
        let set_portrait = |entry: &mut PresenceEntry, url: &str| {
            if let PresenceSnapshot::Public { portrait, .. } = &mut entry.snapshot {
                *portrait = Some(FrameImage {
                    kind: super::super::ImageKind::Img,
                    url: url.into(),
                });
            }
        };
        set_portrait(&mut layers.presence.entries[1], &missing);
        let mut duplicate = layers.clone();
        duplicate
            .presence
            .entries
            .push(duplicate.presence.entries[1].clone());
        assert!(duplicate.hydrate(folder).unwrap_err().contains("unique"));
        // Missing asset is not looked up until after structural checks.
        assert!(layers
            .clone()
            .hydrate(folder)
            .unwrap_err()
            .contains("Missing"));

        fs::create_dir(folder.join("assets")).unwrap();
        let oversized = fs::File::create(folder.join(&missing)).unwrap();
        oversized.set_len(10 * 1024 * 1024 + 1).unwrap();
        drop(oversized);
        assert!(layers
            .clone()
            .hydrate(folder)
            .unwrap_err()
            .contains("serialized byte limit"));

        // One maximum-size content-addressed asset is valid under individual
        // bounds, but duplicating it in two distinct presence entries would
        // exceed the aggregate encoded budget. The second read is refused.
        let mut bytes = vec![0; 10 * 1024 * 1024];
        bytes[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
        let url = format!("assets/{:x}.png", Sha256::digest(&bytes));
        fs::write(folder.join(&url), bytes).unwrap();
        set_portrait(&mut layers.presence.entries[1], &url);
        set_portrait(&mut layers.presence.entries[2], &url);
        assert!(layers.validate_metadata().is_ok());
        assert!(layers
            .hydrate(folder)
            .unwrap_err()
            .contains("remaining serialized byte limit"));
    }

    #[test]
    fn aggregate_layer_budget_counts_escaped_text_and_rejects_without_truncation() {
        let campaign = fixture();
        let mut layers = Layers::default();
        layers
            .set_presence(presence(), &campaign, Path::new("."))
            .unwrap();
        let original = layers.clone();
        let mut oversized = original.clone();
        // A control character requires six serialized bytes, despite
        // occupying one UTF-8 byte. Count the wire representation, not chars.
        if let PresenceSnapshot::Public { name, .. } = &mut oversized.presence.entries[1].snapshot {
            *name = "\u{0001}".repeat(MAX_LAYER_JSON_BYTES / 6);
        }
        let error = oversized.validate_metadata().unwrap_err();
        assert!(error.contains("serialized byte limit"));
        assert!(oversized.validate().is_err());
        assert!(original.validate().is_ok());
    }

    #[test]
    fn hints_count_down_only_on_explicit_tick_and_keep_wire_payload_frozen() {
        let base = Frame::Blank {};
        let mut layers = Layers::default();
        layers
            .configure_hint(vec![AvailableView::Maps], None)
            .unwrap();
        layers.show_hint(Some(AvailableView::Maps));
        let original = layers.output(&base);
        assert_eq!(original["hint"]["current"], "maps");
        assert_eq!(layers.hint_remaining_ms(1_500), Some(2_500));
        assert_eq!(layers.output(&base), original);
        assert!(!layers.tick_hint(1_500));
        assert_eq!(layers.hint_remaining_ms(0), Some(HINT_DURATION_MS));
        layers.fold_hint(1_500);
        assert_eq!(layers.hint_remaining_ms(0), Some(2_500));
        assert_eq!(layers.output(&base), original);
        let restored: Layers =
            serde_json::from_value(serde_json::to_value(&layers).unwrap()).unwrap();
        assert_eq!(restored, layers);
        assert!(!layers.tick_hint(2_499));
        assert!(layers.tick_hint(2_500));
        assert_eq!(layers.output(&base), base.output());
        assert!(!layers.tick_hint(u64::MAX));
        layers.show_hint(Some(AvailableView::Maps));
        layers.fold_hint(u64::MAX); // freezing a still-published due hint retains its visual
        assert_eq!(layers.hint_remaining_ms(0), Some(1));
        assert_eq!(layers.output(&base), original);
        layers.show_hint(None); // fresh Resume/manual cue
        assert_eq!(layers.hint_remaining_ms(0), Some(HINT_DURATION_MS));
        assert_eq!(layers.output(&base)["hint"]["current"], Value::Null);
        layers
            .configure_hint(vec![AvailableView::Characters], Some(AvailableView::Maps))
            .unwrap();
        assert_eq!(
            layers.output(&base)["hint"],
            json!({"views":["characters"],"current":null})
        );
        assert_eq!(layers.hint_remaining_ms(0), Some(HINT_DURATION_MS));
        let before = layers.clone();
        assert!(layers
            .configure_hint(
                vec![AvailableView::Characters, AvailableView::Characters],
                None
            )
            .is_err());
        assert_eq!(layers, before);
        layers.configure_hint(Vec::new(), None).unwrap();
        assert_eq!(layers.output(&base), base.output());
        layers.show_hint(Some(AvailableView::Maps));
        assert_eq!(layers.hint_remaining_ms(0), None);
        let old: Layers = serde_json::from_value(json!({})).unwrap();
        assert!(old.is_default());
    }
}
