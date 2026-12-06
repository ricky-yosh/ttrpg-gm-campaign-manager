//! Display payloads for the player presentation surface.

use super::assets;
use serde::Serialize;
use std::{borrow::Cow, path::Path};

/// Player-facing card for one NPC explicitly selected by the GM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename = "npc", rename_all = "camelCase")]
#[non_exhaustive]
pub struct NpcCard<'campaign> {
    /// Display name from the selected NPC.
    pub name: &'campaign str,
    /// Prose authored in the Description for Players field.
    pub description: &'campaign str,
    /// Embedded image URL for display, when a supported portrait is available.
    pub portrait_url: Option<Cow<'campaign, str>>,
}

pub(super) fn portrait_url<'portrait>(
    url: &'portrait str,
    package: Option<&Path>,
) -> Option<Cow<'portrait, str>> {
    if url.starts_with("data:") {
        assets::decode_image_data_url(url).ok()?;
        return Some(Cow::Borrowed(url));
    }
    assets::read_image_data_url(url, package?)
        .ok()
        .map(Cow::Owned)
}
