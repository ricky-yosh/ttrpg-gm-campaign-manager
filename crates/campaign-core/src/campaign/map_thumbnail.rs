//! Read-only GM artwork thumbnail for an exact accepted map identity.
//! Never a player frame, authoring candidate, or persistent asset.
use super::{assets, CampaignMap};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ThumbnailInput {
    #[schemars(length(min = 1, max = 4096))]
    pub(super) campaign_id: String,
    pub(super) expected_revision: u64,
    #[schemars(length(min = 1, max = 4096))]
    pub(super) map_id: String,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
enum Kind {
    GmMapThumbnail,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ThumbnailResult<'a> {
    kind: Kind,
    campaign_id: &'a str,
    revision: u64,
    map_id: &'a str,
    #[schemars(range(min = 1, max = 16383))]
    source_width: u32,
    #[schemars(range(min = 1, max = 16383))]
    source_height: u32,
    #[schemars(regex(pattern = "^[0-9a-f]{64}$"))]
    source_sha256: String,
    image: ThumbnailImage,
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ThumbnailImage {
    // 96 KiB encoded bytes plus exact data URL prefix.
    #[schemars(
        length(min = 1, max = 131095),
        regex(pattern = "^data:image/webp;base64,")
    )]
    data_url: String,
    #[schemars(range(min = 1, max = 160))]
    width: u32,
    #[schemars(range(min = 1, max = 112))]
    height: u32,
}

pub(super) fn render<'a>(
    campaign_id: &'a str,
    revision: u64,
    map: &'a CampaignMap,
    folder: Option<&Path>,
) -> Result<ThumbnailResult<'a>, String> {
    if map.image.kind != "img" {
        return Err("Invalid accepted map artwork node.".into());
    }
    // Reject malformed declared dimensions before decoding or allocating.
    campaign_media::gm_map_thumbnail_size(map.width, map.height)?;
    let (bytes, mime) = assets::read_gm_thumbnail_source(&map.image.url, folder)?;
    let source_sha256 = format!("{:x}", Sha256::digest(&bytes));
    let image = campaign_media::prepare_gm_map_thumbnail(&bytes, mime, map.width, map.height)?;
    Ok(ThumbnailResult {
        kind: Kind::GmMapThumbnail,
        campaign_id,
        revision,
        map_id: &map.id,
        source_width: map.width,
        source_height: map.height,
        source_sha256,
        image: ThumbnailImage {
            data_url: image.data_url,
            width: image.width,
            height: image.height,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::super::Session;
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine};
    use serde_json::json;

    const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";

    #[tokio::test]
    async fn private_thumbnail_is_exact_scoped_read_only_and_rejects_archive_or_stale_scope() {
        let mut host = Session::default();
        let created = host
            .execute(
                "campaign.new",
                json!({"name":"Synthetic private map","expectedRevision":0}),
            )
            .await
            .unwrap();
        let campaign_id = &created["campaign"]["id"];
        let created = host
            .execute(
                "map.create",
                json!({"name":"Synthetic paper artwork","kind":"City",
            "width":3,"height":2,"image":{"type":"img","url":PNG},"expectedRevision":1}),
            )
            .await
            .unwrap();
        let map_id = &created["map"]["id"];
        let params = json!({"campaignId":campaign_id,"expectedRevision":2,"mapId":map_id});
        let before = host.inspect();
        let history = host.execute("history.status", json!({})).await.unwrap();
        let thumb = host.execute("map.thumbnail", params.clone()).await.unwrap();
        assert_eq!(thumb["kind"], "gmMapThumbnail");
        assert_eq!(&thumb["mapId"], map_id);
        assert_eq!(&thumb["campaignId"], campaign_id);
        assert_eq!(thumb["revision"], 2);
        assert_eq!(thumb["sourceWidth"], 3);
        assert_eq!(thumb["sourceHeight"], 2);
        let bytes = STANDARD.decode(PNG.split_once(',').unwrap().1).unwrap();
        assert_eq!(
            thumb["sourceSha256"],
            format!("{:x}", Sha256::digest(&bytes))
        );
        let image = &thumb["image"];
        assert_eq!(image["width"], 3);
        assert_eq!(image["height"], 2);
        let rgba =
            campaign_media::decode_gm_map_thumbnail(image["dataUrl"].as_str().unwrap(), 3, 2)
                .unwrap();
        assert_eq!(rgba.dimensions(), (3, 2));
        assert!(!thumb.to_string().contains(PNG));
        for (field, value) in [
            ("expectedRevision", json!(1)),
            ("campaignId", json!("other campaign")),
            ("mapId", json!("missing map")),
        ] {
            let mut stale = params.clone();
            stale[field] = value;
            assert!(host.execute("map.thumbnail", stale).await.is_err());
        }
        let mut unsupported = params.clone();
        unsupported["url"] = json!(PNG);
        assert!(host.execute("map.thumbnail", unsupported).await.is_err());
        assert_eq!(host.inspect(), before);
        assert_eq!(
            host.execute("history.status", json!({})).await.unwrap(),
            history
        );
        assert_eq!(
            host.execute("presentation.live", json!({})).await.unwrap(),
            serde_json::Value::Null
        );
        let archived = host
            .execute(
                "record.archive",
                json!({"expectedRevision":2,"target":{"kind":"map","id":map_id}}),
            )
            .await
            .unwrap();
        let mut archived_query = params.clone();
        archived_query["expectedRevision"] = archived["revision"].clone();
        assert!(host.execute("map.thumbnail", archived_query).await.is_err());
    }

    #[test]
    fn managed_thumbnail_source_is_bounded_verified_and_package_local() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("synthetic.campaign");
        std::fs::create_dir(&folder).unwrap();
        let mut image = json!({"type":"img","url":PNG});
        assets::transform_images(&mut image, &folder, true).unwrap();
        let url = image["url"].as_str().unwrap();
        let (bytes, mime) = assets::read_gm_thumbnail_source(url, Some(&folder)).unwrap();
        assert_eq!(mime, "image/png");
        assert_eq!(
            bytes,
            STANDARD.decode(PNG.split_once(',').unwrap().1).unwrap()
        );
        assert!(assets::read_gm_thumbnail_source(url, None).is_err());
        let asset = folder.join(url);
        std::fs::write(&asset, b"corrupted synthetic artwork").unwrap();
        assert!(assets::read_gm_thumbnail_source(url, Some(&folder)).is_err());
        #[cfg(unix)]
        {
            let outside = temp.path().join("outside.png");
            std::fs::write(&outside, &bytes).unwrap();
            std::fs::remove_file(&asset).unwrap();
            std::os::unix::fs::symlink(&outside, &asset).unwrap();
            assert!(assets::read_gm_thumbnail_source(url, Some(&folder)).is_err());
        }
    }
}
