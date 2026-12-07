//! Private GM review of one exact saved note raster. Public frames contain
//! only the confirmed still image, never this scope or its source identity.
use crate::note_image_authoring::{self as media, Owner as NoteOwner};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum Owner {
    Npc { record_id: String },
    Session { record_id: String, field: String },
    SessionBeat { record_id: String, beat_id: String },
    Thread { record_id: String, field: String },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Source {
    pub owner: Owner,
    pub path: Vec<usize>,
}
impl Source {
    pub(crate) fn digest(&self, url: &str) -> Result<String, String> {
        let mut digest = Sha256::new();
        digest.update(serde_json::to_vec(self).map_err(|e| e.to_string())?);
        digest.update([0]);
        digest.update(url.as_bytes());
        Ok(format!("{:x}", digest.finalize()))
    }
    pub(crate) fn new(owner: &NoteOwner, path: Vec<usize>) -> Self {
        let id = owner.id().to_owned();
        let owner = match owner {
            NoteOwner::Npc { .. } => Owner::Npc { record_id: id },
            NoteOwner::Session { .. } => Owner::Session {
                record_id: id,
                field: owner.field().into(),
            },
            NoteOwner::SessionBeat { beat_id, .. } => Owner::SessionBeat {
                record_id: id,
                beat_id: beat_id.clone(),
            },
            NoteOwner::Thread { .. } => Owner::Thread {
                record_id: id,
                field: owner.field().into(),
            },
        };
        Self { owner, path }
    }
}
pub(crate) fn image_paths(doc: &Value) -> Vec<Vec<usize>> {
    fn walk(nodes: &[Value], path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if path.len() >= 64 {
            return;
        }
        for (index, value) in nodes.iter().enumerate() {
            if out.len() >= 64 {
                return;
            }
            path.push(index);
            match value["type"].as_str() {
                Some("img")
                    if value["url"].as_str().is_some_and(|url| {
                        url.starts_with("data:") || url.starts_with("assets/")
                    }) =>
                {
                    out.push(path.clone())
                }
                Some(
                    "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "ul" | "ol"
                    | "li" | "lic" | "column_group" | "columnGroup" | "column",
                ) => {
                    if let Some(children) = value["children"].as_array() {
                        walk(children, path, out);
                    }
                }
                _ => {}
            }
            path.pop();
        }
    }
    let mut out = vec![];
    if let Some(nodes) = doc.as_array() {
        walk(nodes, &mut vec![], &mut out);
    }
    out
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub note: media::Scope,
    pub source: Source,
    pub presentation_revision: u64,
    pub panel_epoch: u64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PreviewWire {
    image_url: String,
    width: u32,
    height: u32,
    sha256: String,
}
#[derive(Clone)]
pub(crate) struct Preview {
    pub scope: Scope,
    pub sha256: String,
    pub pixels: rune::Pixels,
}
impl Preview {
    pub(crate) fn verify(scope: Scope, wire: PreviewWire) -> Result<Self, String> {
        if scope.source.digest(&wire.image_url)? != wire.sha256 {
            return Err("Note image preview integrity differs.".into());
        }
        let encoded = wire
            .image_url
            .strip_prefix("data:image/webp;base64,")
            .ok_or("Expected reviewed still WebP.")?;
        let prepared = campaign_media::validate_prepared_scene_base64(encoded)?;
        if (prepared.width, prepared.height) != (wire.width, wire.height)
            || prepared.data_url != wire.image_url
        {
            return Err("Note image preview dimensions differ.".into());
        }
        if wire.width > 4096
            || wire.height > 4096
            || u64::from(wire.width) * u64::from(wire.height) > 4_000_000
        {
            return Err("Note image exceeds the bounded player raster dimensions.".into());
        }
        let pixels = crate::public_card_images::decode_public_card(&wire.image_url, 4_000_000)?;
        if pixels.size() != (wire.width, wire.height) {
            return Err("Projected raster dimensions differ.".into());
        }
        Ok(Self {
            scope,
            sha256: wire.sha256,
            pixels,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn exact_saved_path_and_source_bound_review() {
        let doc = json!([{"type":"p","children":[{"text":"private"}]},
            {"type":"img","url":"data:image/png;base64,AA==","children":[{"text":""}]},
            {"type":"futureWidget","children":[{"type":"img","url":"data:image/png;base64,AA==","children":[{"text":""}]}]}]);
        assert_eq!(image_paths(&doc), vec![vec![1]]);
        let source = Source::new(
            &NoteOwner::Npc {
                record_id: "synthetic".into(),
            },
            vec![1],
        );
        let prepared=campaign_media::prepare_image_base64("iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=").unwrap();
        let scope = Scope {
            note: media::Scope {
                host_generation: 1,
                campaign_id: "synthetic-campaign".into(),
                path: Some("/tmp/test.campaign".into()),
                revision: 2,
                owner: NoteOwner::Npc {
                    record_id: "synthetic".into(),
                },
                editor_epoch: 3,
                structure_epoch: 4,
            },
            source: source.clone(),
            presentation_revision: 5,
            panel_epoch: 6,
        };
        let digest = source.digest(&prepared.data_url).unwrap();
        let wire = || PreviewWire {
            image_url: prepared.data_url.clone(),
            width: prepared.width,
            height: prepared.height,
            sha256: digest.clone(),
        };
        assert_eq!(
            Preview::verify(scope.clone(), wire())
                .unwrap()
                .pixels
                .size(),
            (prepared.width, prepared.height)
        );
        let mut stale = scope.clone();
        stale.source.path = vec![2];
        assert!(Preview::verify(stale, wire()).is_err());
        let mut malformed = wire();
        malformed.width += 1;
        assert!(Preview::verify(scope, malformed).is_err());
    }
}
