//! Display payloads for the player presentation surface.

use super::assets;
use serde::Serialize;
use std::{borrow::Cow, path::Path};

// Explicit singleton discriminants are fields of the real serializer,
// rather than Serde's struct-level tag (which schema derivation omits).
macro_rules! card_kind {
    ($name:ident, $variant:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
        #[serde(rename_all = "camelCase")]
        pub(super) enum $name {
            $variant,
        }
    };
}
card_kind!(NpcCardKind, Npc);
card_kind!(LocationCardKind, Location);
card_kind!(FactionCardKind, Faction);
card_kind!(InventoryViewKind, Inventory);

/// Player-facing card for one NPC explicitly selected by the GM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct NpcCard<'campaign> {
    pub(super) kind: NpcCardKind,
    /// Display name from the selected NPC.
    pub name: &'campaign str,
    /// Prose authored in the Description for Players field.
    pub description: &'campaign str,
    /// Embedded image URL for display, when a supported portrait is available.
    pub portrait_url: Option<Cow<'campaign, str>>,
}

/// Public description and scene image for a GM-selected location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct LocationCard<'campaign> {
    pub(super) kind: LocationCardKind,
    pub name: &'campaign str,
    pub description: &'campaign str,
    pub image_url: Option<Cow<'campaign, str>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schemars(schema_with = "super::player_links::location_summary_schema")]
    pub(super) links: Vec<super::player_links::Summary>,
}

/// Public description and image for a GM-selected faction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct FactionCard<'campaign> {
    pub(super) kind: FactionCardKind,
    pub name: &'campaign str,
    pub description: &'campaign str,
    pub image_url: Option<Cow<'campaign, str>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schemars(schema_with = "super::player_links::faction_summary_schema")]
    pub(super) links: Vec<super::player_links::Summary>,
}

/// Player-facing party inventory, independent of the private item catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct InventoryView<'campaign> {
    pub(super) kind: InventoryViewKind,
    pub inventory: PublicInventory<'campaign>,
}

/// Explicit allowlist of the party inventory's public fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct PublicInventory<'campaign> {
    pub gold: u64,
    pub entries: Vec<PublicInventoryEntry<'campaign>>,
}

/// One public item or material entry, without any private catalog data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct PublicInventoryEntry<'campaign> {
    pub id: &'campaign str,
    pub name: &'campaign str,
    pub kind: &'campaign str,
    pub quantity: u64,
    pub note: &'campaign str,
}

pub(super) fn image_url<'image>(
    url: &'image str,
    package: Option<&Path>,
) -> Option<Cow<'image, str>> {
    if url.starts_with("data:") {
        assets::decode_image_data_url(url).ok()?;
        return Some(Cow::Borrowed(url));
    }
    assets::read_image_data_url(url, package?)
        .ok()
        .map(Cow::Owned)
}
