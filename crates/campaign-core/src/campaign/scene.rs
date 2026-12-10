//! Explicit prepared public scene cues. No existing record artwork is a source.
use super::{assets, NpcImage};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path};

pub(super) const MAX_SCENES: usize = 256;
const MAX_TEXT_BYTES: usize = 512;
pub(super) const MAX_STORED_RECORD_BYTES: usize = 16 * 1024;
// Bound persisted row count and individual text before transferring SQL
// result values into Rust. The same query is used by both storage adapters.
pub(super) const STORED_RECORD_QUERY: &str =
    "SELECT CASE WHEN length(CAST(id AS BLOB))<=512 THEN id END, CASE WHEN length(CAST(record_json AS BLOB))<=16384 THEN record_json END FROM scene_record WHERE campaign_id=?1 ORDER BY sort_order LIMIT 257";

const MAX_SCENE_URL_BYTES: usize = 4 * (10 * 1024 * 1024_usize).div_ceil(3) + 64;
const MAX_LIBRARY_BYTES: usize = 64 * 1024 * 1024;
const HEADER: &str = "data:image/webp;base64,";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SceneCue {
    pub(super) id: String,
    #[serde(rename = "gmName")]
    pub(super) name: String,
    pub(super) public_title: Option<String>,
    pub(super) image: NpcImage,
    pub(super) width: u32,
    pub(super) height: u32,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SceneSummary<'a> {
    id: &'a str,
    #[serde(rename = "gmName")]
    name: &'a str,
    public_title: &'a Option<String>,
    width: u32,
    height: u32,
}

impl SceneCue {
    pub(super) fn summary(&self) -> SceneSummary<'_> {
        SceneSummary {
            id: &self.id,
            name: &self.name,
            public_title: &self.public_title,
            width: self.width,
            height: self.height,
        }
    }

    pub(super) fn prepare(
        id: String,
        name: String,
        public_title: Option<String>,
        url: &str,
        folder: Option<&Path>,
    ) -> Result<Self, String> {
        let name = name.trim().to_owned();
        let public_title = public_title
            .map(|title| title.trim().to_owned())
            .filter(|title| !title.is_empty());
        validate_identity(&id, &name, &public_title)?;
        if !url.starts_with(HEADER) && folder.is_none() {
            return Err(
                "Scene authoring requires an explicitly prepared inline still WebP image.".into(),
            );
        }
        let prepared = prepare_url(url, folder, MAX_SCENE_URL_BYTES)?;
        Ok(Self {
            id,
            name,
            public_title,
            image: NpcImage {
                kind: "img".into(),
                url: prepared.data_url.into(),
            },
            width: prepared.width,
            height: prepared.height,
        })
    }

    fn validate_metadata(&self) -> Result<(), String> {
        validate_identity(&self.id, &self.name, &self.public_title)?;
        validate_dimensions(self.width, self.height)?;
        if self.image.kind != "img" {
            return Err("Scene image must use type img.".into());
        }
        validate_url(&self.image.url, MAX_SCENE_URL_BYTES)
    }

    /// Only the explicit scene image is projected; malformed data fails.
    pub(super) fn public_image(&self, folder: &Path) -> Result<String, String> {
        self.validate_metadata()?;
        let prepared = prepare_url(&self.image.url, Some(folder), MAX_SCENE_URL_BYTES)?;
        if (prepared.width, prepared.height) != (self.width, self.height) {
            return Err("Scene image dimensions do not match its verified raster.".into());
        }
        Ok(prepared.data_url)
    }
}

fn validate_identity(id: &str, name: &str, title: &Option<String>) -> Result<(), String> {
    if id.is_empty()
        || id.len() > MAX_TEXT_BYTES
        || name.trim().is_empty()
        || name.len() > MAX_TEXT_BYTES
        || title
            .as_ref()
            .is_some_and(|title| title.trim().is_empty() || title.len() > MAX_TEXT_BYTES)
    {
        return Err(
            "Scene ID, GM name and optional public title must be valid bounded text.".into(),
        );
    }
    Ok(())
}

pub(super) fn validate_dimensions(width: u32, height: u32) -> Result<(), String> {
    if width == 0
        || height == 0
        || width > 16_383
        || height > 16_383
        || u64::from(width) * u64::from(height) > 40_000_000
    {
        return Err("Invalid scene raster dimensions.".into());
    }
    Ok(())
}

fn validate_url(url: &str, max_bytes: usize) -> Result<(), String> {
    if url.len() > MAX_SCENE_URL_BYTES || url.len() > max_bytes {
        return Err("Scene image exceeds its individual or remaining library byte limit.".into());
    }
    if url.starts_with(HEADER) {
        if url.len() == HEADER.len() {
            return Err("Scene image is empty.".into());
        }
    } else if assets::validate_player_asset_reference(url)? != "image/webp" {
        return Err("Scene images must be explicitly prepared still WebP.".into());
    }
    Ok(())
}

fn prepare_url(
    url: &str,
    folder: Option<&Path>,
    max_bytes: usize,
) -> Result<campaign_media::PreparedImage, String> {
    validate_url(url, max_bytes)?;
    let inline = if url.starts_with(HEADER) {
        url.to_owned()
    } else {
        assets::read_player_image_data_url(
            url,
            folder.ok_or(
                "Save or open the source campaign before selecting a managed scene asset.",
            )?,
            max_bytes,
        )?
    };
    let encoded = inline
        .strip_prefix(HEADER)
        .ok_or("Scene image must be prepared still WebP.")?;
    let prepared = campaign_media::validate_prepared_scene_base64(encoded)?;
    if prepared.data_url != inline {
        return Err("Scene image must be a prepared still WebP without conversion.".into());
    }
    validate_dimensions(prepared.width, prepared.height)?;
    Ok(prepared)
}

pub(super) fn validate_loaded_raster(url: &str, width: u32, height: u32) -> Result<(), String> {
    let prepared = prepare_url(url, None, MAX_SCENE_URL_BYTES)?;
    if (prepared.width, prepared.height) != (width, height) {
        return Err("Scene image dimensions do not match its verified raster.".into());
    }
    Ok(())
}

/// Limit scene count and aggregate encoded asset bytes independently of other
/// campaign records. Text/IDs are bounded per record before any asset read.
pub(super) fn validate_library(scenes: &[SceneCue]) -> Result<(), String> {
    if scenes.len() > MAX_SCENES {
        return Err("At most 256 scene cues are supported.".into());
    }
    let mut ids = HashSet::new();
    let mut remaining = MAX_LIBRARY_BYTES;
    for scene in scenes {
        scene.validate_metadata()?;
        if !ids.insert(&scene.id) {
            return Err("Scene IDs must be unique.".into());
        }
        remaining = remaining
            .checked_sub(scene.image.url.len())
            .ok_or("Scene image library exceeds the 64 MiB encoded byte limit.")?;
    }
    Ok(())
}

/// Raw stored metadata is checked before reads; bounded hash-verified
/// hydration charges each occurrence against the cumulative library budget.
pub(super) fn hydrate_library(scenes: &mut [SceneCue], folder: &Path) -> Result<(), String> {
    validate_library(scenes)?;
    // Reject any inline stored node before reading an earlier asset.
    for scene in scenes.iter() {
        if scene.image.url.starts_with(HEADER) {
            return Err("Stored scene image must be a managed asset reference.".into());
        }
    }
    let mut remaining = MAX_LIBRARY_BYTES;
    for scene in scenes.iter_mut() {
        let prepared = prepare_url(&scene.image.url, Some(folder), remaining)?;
        if (prepared.width, prepared.height) != (scene.width, scene.height) {
            return Err("Scene image dimensions do not match its verified raster.".into());
        }
        remaining = remaining
            .checked_sub(prepared.data_url.len())
            .ok_or("Scene image library exceeds the 64 MiB encoded byte limit.")?;
        scene.image.url = prepared.data_url.into();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const PNG:&str="iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";

    #[test]
    fn explicit_scene_preparation_verifies_actual_raster_and_managed_refs_cannot_originate() {
        let webp = campaign_media::prepare_image_base64(PNG).unwrap();
        let cue = SceneCue::prepare(
            "scene".into(),
            " GM only ".into(),
            Some(" Public ".into()),
            &webp.data_url,
            None,
        )
        .unwrap();
        assert_eq!((cue.width, cue.height), (3, 2));
        assert_eq!(cue.name, "GM only");
        assert_eq!(cue.public_title.as_deref(), Some("Public"));
        assert!(SceneCue::prepare(
            "other".into(),
            "Private".into(),
            None,
            &format!("assets/{}.webp", "0".repeat(64)),
            None
        )
        .is_err());
        assert!(SceneCue::prepare(
            "other".into(),
            "Private".into(),
            None,
            &format!("data:image/webp;base64,{PNG}"),
            None
        )
        .is_err());
        assert!(validate_loaded_raster(&cue.image.url, 4, 2).is_err());
        assert!(validate_loaded_raster(&cue.image.url, 3, 2).is_ok());
        use base64::{engine::general_purpose::STANDARD, Engine};
        let mut bytes = STANDARD
            .decode(cue.image.url.strip_prefix(HEADER).unwrap())
            .unwrap();
        bytes.extend_from_slice(b"XTRA");
        bytes.extend_from_slice(&4u32.to_le_bytes());
        bytes.extend_from_slice(b"GM!!");
        let size = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&size.to_le_bytes());
        let with_metadata = format!("{HEADER}{}", STANDARD.encode(bytes));
        assert!(
            SceneCue::prepare("meta".into(), "Scene".into(), None, &with_metadata, None)
                .unwrap_err()
                .contains("ancillary metadata")
        );

        let mut duplicate = cue.clone();
        assert!(validate_library(&[cue.clone(), duplicate.clone()]).is_err());
        duplicate.id = "other".into();
        duplicate.image.url = "https://example.invalid/private".into();
        assert!(validate_library(&[cue.clone(), duplicate]).is_err());
        let mut scenes = Vec::new();
        for index in 0..=MAX_SCENES {
            let mut item = cue.clone();
            item.id = index.to_string();
            scenes.push(item);
        }
        assert!(validate_library(&scenes).is_err());
    }

    #[test]
    fn stored_scene_preflight_and_encoded_budget_reject_before_hydration() {
        let valid = campaign_media::prepare_image_base64(PNG).unwrap();
        let cue =
            SceneCue::prepare("one".into(), "Scene".into(), None, &valid.data_url, None).unwrap();
        let mut missing = cue.clone();
        missing.image.url = format!("assets/{}.webp", "0".repeat(64)).into();
        let mut inline = cue.clone();
        inline.id = "two".into();
        let mut scenes = vec![missing, inline];
        assert!(hydrate_library(&mut scenes, Path::new("."))
            .unwrap_err()
            .contains("Stored scene"));
        // Metadata budget rejects aggregate before any raster decode.
        let mut oversized = cue.clone();
        oversized.image.url =
            format!("{HEADER}{}", "A".repeat(MAX_SCENE_URL_BYTES - HEADER.len())).into();
        let mut many = Vec::new();
        for index in 0..5 {
            let mut item = oversized.clone();
            item.id = index.to_string();
            many.push(item);
        }
        assert!(validate_library(&many).unwrap_err().contains("64 MiB"));
    }
}
