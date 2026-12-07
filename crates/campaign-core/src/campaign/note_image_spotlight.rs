//! A deliberate temporary publication of exactly one saved private note image.
//! The source identity is a GM request only; neither the frozen checkpoint
//! image nor the public result retains note IDs, paths, captions or other text.
use super::{assets, record_connections::RecordKind, record_lifecycle::record_name, Campaign};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;

const MAX_URL: usize = 4 * (10usize * 1024 * 1024).div_ceil(3) + 24;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum SessionField {
    WhereLeftOff,
    Prep,
    Happened,
    Summary,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum ThreadField {
    CurrentSituation,
    GmPossibilities,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum Owner {
    Npc {
        record_id: String,
    },
    Session {
        record_id: String,
        field: SessionField,
    },
    SessionBeat {
        record_id: String,
        beat_id: String,
    },
    Thread {
        record_id: String,
        field: ThreadField,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Source {
    owner: Owner,
    path: Vec<usize>,
}
#[derive(Clone, Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Preview {
    pub image_url: String,
    pub width: u32,
    pub height: u32,
    pub sha256: String,
}
fn document<'a>(campaign: &'a Campaign, owner: &Owner) -> Result<&'a [Value], String> {
    let (kind, id) = match owner {
        Owner::Npc { record_id } => (RecordKind::Npc, record_id),
        Owner::Session { record_id, .. } | Owner::SessionBeat { record_id, .. } => {
            (RecordKind::Session, record_id)
        }
        Owner::Thread { record_id, .. } => (RecordKind::Thread, record_id),
    };
    if record_name(campaign, kind, id).is_none() || campaign.record_lifecycle.is_archived(kind, id)
    {
        return Err("Select an active saved note owner.".into());
    }
    match owner {
        Owner::Npc { record_id } => Ok(&campaign
            .npcs
            .iter()
            .find(|r| &r.id == record_id)
            .ok_or("NPC not found.")?
            .notes),
        Owner::Session { record_id, field } => {
            let s = campaign
                .sessions
                .iter()
                .find(|s| &s.id == record_id)
                .ok_or("Session not found.")?;
            Ok(match field {
                SessionField::WhereLeftOff => &s.where_left_off,
                SessionField::Prep => &s.prep,
                SessionField::Happened => &s.happened,
                SessionField::Summary => &s.summary,
            })
        }
        Owner::SessionBeat { record_id, beat_id } => {
            let s = campaign
                .sessions
                .iter()
                .find(|s| &s.id == record_id)
                .ok_or("Session not found.")?;
            Ok(&s
                .beats
                .iter()
                .find(|b| &b.id == beat_id)
                .ok_or("Saved beat not found.")?
                .notes)
        }
        Owner::Thread { record_id, field } => {
            let t = campaign
                .threads
                .iter()
                .find(|t| &t.id == record_id)
                .ok_or("Thread not found.")?;
            Ok(match field {
                ThreadField::CurrentSituation => &t.current_situation,
                ThreadField::GmPossibilities => &t.gm_possibilities,
            })
        }
    }
}
pub(super) fn validate_dimensions(width: u32, height: u32) -> Result<(), String> {
    if width == 0
        || height == 0
        || width > 4096
        || height > 4096
        || u64::from(width) * u64::from(height) > 4_000_000
    {
        return Err("Temporary note spotlight exceeds the native raster pixel budget.".into());
    }
    Ok(())
}
pub(super) fn preview(
    campaign: &Campaign,
    folder: &Path,
    source: &Source,
) -> Result<Preview, String> {
    let doc = document(campaign, &source.owner)?;
    let (root, steps) = source
        .path
        .split_first()
        .filter(|(_, steps)| steps.len() < 64)
        .ok_or("Select an exact bounded note image path.")?;
    let mut node = doc.get(*root).ok_or("Saved note image path unavailable.")?;
    for step in steps {
        if !matches!(
            node["type"].as_str(),
            Some(
                "p" | "h1"
                    | "h2"
                    | "h3"
                    | "h4"
                    | "h5"
                    | "h6"
                    | "blockquote"
                    | "ul"
                    | "ol"
                    | "li"
                    | "lic"
                    | "column_group"
                    | "columnGroup"
                    | "column"
            )
        ) {
            return Err("Opaque note content cannot be projected.".into());
        }
        node = node["children"]
            .as_array()
            .and_then(|a| a.get(*step))
            .ok_or("Saved note image path unavailable.")?;
    }
    if node["type"].as_str() != Some("img") {
        return Err("Selected note path is not an image.".into());
    }
    let url = node["url"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= MAX_URL)
        .ok_or("Saved note image unavailable or too large.")?;
    let inline = if url.starts_with("data:") {
        url.to_owned()
    } else {
        assets::read_player_image_data_url(url, folder, MAX_URL)?
    };
    let (header, encoded) = inline.split_once(',').ok_or("Invalid note image.")?;
    if !matches!(
        header,
        "data:image/png;base64" | "data:image/jpeg;base64" | "data:image/webp;base64"
    ) {
        return Err("Only supported still raster note images can be projected.".into());
    }
    let prepared = campaign_media::prepare_image_base64(encoded)?;
    let cleaned = prepared
        .data_url
        .strip_prefix("data:image/webp;base64,")
        .ok_or("Expected prepared WebP.")?;
    let verified = campaign_media::validate_prepared_scene_base64(cleaned)?;
    let mut digest = Sha256::new();
    digest.update(serde_json::to_vec(source).map_err(|e| e.to_string())?);
    digest.update([0]);
    digest.update(verified.data_url.as_bytes());
    validate_dimensions(verified.width, verified.height)?;
    let sha256 = format!("{:x}", digest.finalize());
    Ok(Preview {
        image_url: verified.data_url,
        width: verified.width,
        height: verified.height,
        sha256,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_native_display_budget() {
        assert!(validate_dimensions(2000, 2000).is_ok());
        assert!(validate_dimensions(4096, 1).is_ok());
        for (w, h) in [(2001, 2000), (4097, 1), (0, 1), (1, 0)] {
            assert!(validate_dimensions(w, h).is_err());
        }
    }
}
