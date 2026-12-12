//! Bounded GM-only Location map artwork thumbnails. Narrow response,
//! exact accepted identity/scope, and page-local immutable Pixels only.
//! Never contributes to public frames or authoring state.
use crate::{
    client::{CampaignOverview, Client},
    hierarchy_directory::{self, Status},
    location_faction::PageScope,
    maps::MapSummary,
};
use rune::{El, Pixels, col, el};
use serde::Deserialize;
use serde_json::json;
use std::collections::{HashMap, HashSet};

const PAGE_SIZE: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub owner: PageScope,
    pub pane_epoch: u64,
    pub directory_generation: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    map_id: String,
    width: u32,
    height: u32,
}

/// Retain only exact active maps represented by the two already bounded
/// Location cards. Same-name maps remain distinct; repeated appearances of
/// the exact same map (even distinct pin IDs) share one thumbnail.
pub(crate) fn targets(
    campaign: &CampaignOverview,
    directory: &[MapSummary],
    owner: &str,
) -> Result<Vec<Target>, String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for placements in [false, true] {
        let card = hierarchy_directory::map_card(campaign, owner, placements)?;
        for row in card.rows {
            if row.status != Status::Active || !seen.insert(row.target.map_id.clone()) {
                continue;
            }
            let mut matches = directory.iter().filter(|m| m.id == row.target.map_id);
            let summary = matches.next().ok_or("Accepted map summary missing.")?;
            if matches.next().is_some()
                || campaign
                    .maps
                    .iter()
                    .find(|m| m.id == summary.id)
                    .is_none_or(|m| m.name != summary.name)
            {
                return Err("Accepted map summary identity/name mismatch.".into());
            }
            // Unsupported source dimensions fail only that thumbnail read;
            // they must not suppress other linked valid maps.
            out.push(Target {
                map_id: summary.id.clone(),
                width: summary.width,
                height: summary.height,
            });
        }
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Request {
    scope: Scope,
    epoch: u64,
    target: Target,
}

impl Request {
    pub(crate) fn scope(&self) -> &Scope {
        &self.scope
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    GmMapThumbnail,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Reply {
    #[serde(rename = "kind")]
    _kind: Kind,
    campaign_id: String,
    revision: u64,
    map_id: String,
    source_width: u32,
    source_height: u32,
    source_sha256: String,
    image: Image,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Image {
    data_url: String,
    width: u32,
    height: u32,
}

pub(crate) struct Thumbnail {
    map_id: String,
    pixels: Pixels,
}
impl Reply {
    fn decode(self, request: &Request) -> Result<Thumbnail, String> {
        if self.campaign_id != request.scope.owner.campaign_id
            || self.revision != request.scope.owner.revision
            || self.map_id != request.target.map_id
            || (self.source_width, self.source_height)
                != (request.target.width, request.target.height)
            || self.source_sha256.len() != 64
            || !self
                .source_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(
                "Private map thumbnail acknowledgement did not match the exact scope.".into(),
            );
        }
        let [w, h] = campaign_media::gm_map_thumbnail_size(self.source_width, self.source_height)?;
        if (self.image.width, self.image.height) != (w, h) {
            return Err("Private map thumbnail fitted dimensions differ.".into());
        }
        let rgba = campaign_media::decode_gm_map_thumbnail(&self.image.data_url, w, h)?;
        Ok(Thumbnail {
            map_id: self.map_id,
            pixels: Pixels::from_rgba(w, h, rgba.into_raw()),
        })
    }
}

pub(crate) fn fetch(client: &mut Client, request: &Request) -> Result<Thumbnail, String> {
    let reply: Reply = client.call(
        "map.thumbnail",
        json!({
            "campaignId":request.scope.owner.campaign_id,
            "expectedRevision":request.scope.owner.revision,
            "mapId":request.target.map_id,
        }),
    )?;
    reply.decode(request)
}

enum Entry {
    Pending,
    Unavailable,
    Ready(Thumbnail),
}

#[derive(Default)]
pub(crate) struct Page {
    scope: Option<Scope>,
    targets: Vec<Target>,
    offset: usize,
    epoch: u64,
    // At most PAGE_SIZE entries; previous pages and departed scopes drop.
    entries: HashMap<String, Entry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PageInfo {
    pub offset: usize,
    pub end: usize,
    pub total: usize,
    pub epoch: u64,
}

impl Page {
    /// Derive expensive registry targets only on an accepted identity change.
    pub(crate) fn synchronize_scope(
        &mut self,
        scope: Option<Scope>,
        derive: impl FnOnce(&Scope) -> Vec<Target>,
    ) -> bool {
        if self.scope == scope {
            return false;
        }
        let targets = scope.as_ref().map(derive).unwrap_or_default();
        self.synchronize(scope, targets)
    }

    pub(crate) fn synchronize(&mut self, scope: Option<Scope>, targets: Vec<Target>) -> bool {
        if self.scope == scope && self.targets == targets {
            return false;
        }
        self.scope = scope;
        self.targets = targets;
        self.offset = 0;
        self.epoch = self.epoch.wrapping_add(1);
        self.entries.clear();
        true
    }

    pub(crate) fn info(&self, scope: &Scope) -> Option<PageInfo> {
        (self.scope.as_ref() == Some(scope) && !self.targets.is_empty()).then(|| PageInfo {
            offset: self.offset,
            end: (self.offset + PAGE_SIZE).min(self.targets.len()),
            total: self.targets.len(),
            epoch: self.epoch,
        })
    }

    fn page_targets(&self) -> &[Target] {
        &self.targets[self.offset..(self.offset + PAGE_SIZE).min(self.targets.len())]
    }

    pub(crate) fn request(&self) -> Option<Request> {
        let scope = self.scope.as_ref()?;
        let target = self
            .page_targets()
            .iter()
            .find(|target| !self.entries.contains_key(&target.map_id))?;
        Some(Request {
            scope: scope.clone(),
            epoch: self.epoch,
            target: target.clone(),
        })
    }

    fn matches(&self, request: &Request) -> bool {
        self.scope.as_ref() == Some(&request.scope)
            && self.epoch == request.epoch
            && self.page_targets().contains(&request.target)
    }

    pub(crate) fn begin(&mut self, request: &Request) -> bool {
        if !self.matches(request) || self.entries.contains_key(&request.target.map_id) {
            return false;
        }
        self.entries
            .insert(request.target.map_id.clone(), Entry::Pending);
        true
    }

    pub(crate) fn finish(&mut self, request: &Request, result: Result<Thumbnail, String>) -> bool {
        if !self.matches(request)
            || !matches!(
                self.entries.get(&request.target.map_id),
                Some(Entry::Pending)
            )
        {
            return false;
        }
        let entry = match result {
            Ok(thumbnail) if thumbnail.map_id == request.target.map_id => Entry::Ready(thumbnail),
            _ => Entry::Unavailable,
        };
        self.entries.insert(request.target.map_id.clone(), entry);
        true
    }

    pub(crate) fn navigate(&mut self, scope: &Scope, expected: PageInfo, next: bool) -> bool {
        if self.info(scope) != Some(expected) {
            return false;
        }
        let offset = if next {
            if expected.end >= expected.total {
                return false;
            }
            expected.end
        } else {
            if expected.offset == 0 {
                return false;
            }
            expected.offset.saturating_sub(PAGE_SIZE)
        };
        self.offset = offset;
        self.epoch = self.epoch.wrapping_add(1);
        self.entries.clear();
        true
    }

    /// A row outside the current page has no extra artwork region. In-page
    /// placeholders and fitted 80×56 artwork share a stable footprint.
    pub(crate) fn view(&self, scope: &Scope, map_id: &str, key: &str) -> Option<El> {
        if self.scope.as_ref() != Some(scope)
            || !self
                .page_targets()
                .iter()
                .any(|target| target.map_id == map_id)
        {
            return None;
        }
        let tile = el()
            .key(key)
            .size(80., 56.)
            .min_w(80.)
            .fill(crate::tint("#18242b"));
        Some(match self.entries.get(map_id) {
            Some(Entry::Ready(thumbnail)) => tile
                .pixels_fit(&thumbnail.pixels, rune::SurfaceFit::Fit)
                .role("image")
                .label("Private GM map artwork preview"),
            status => tile.child(col().gap(2.).padding(3.).child(crate::muted(
                if matches!(status, Some(Entry::Unavailable)) {
                    "Preview unavailable"
                } else {
                    "Preview pending"
                },
            ))),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::location_faction::DossierKind;
    use serde_json::Value;

    fn owner() -> PageScope {
        PageScope {
            host_generation: 1,
            mode_generation: 2,
            path: None,
            campaign_id: "c".into(),
            revision: 3,
            kind: DossierKind::Location,
            id: "owner".into(),
            mount: (1, 2, 3),
            editor_epoch: 4,
        }
    }
    fn target(id: &str) -> Target {
        Target {
            map_id: id.into(),
            width: 400,
            height: 300,
        }
    }

    #[test]
    fn exact_linked_maps_dedupe_repeat_appearances_not_names_and_omit_archive() {
        let c:CampaignOverview=serde_json::from_value(json!({"id":"c","name":"Synthetic","npcs":[],
            "locations":[{"id":"owner","name":"Owner"}],
            "maps":[{"id":"m1","name":"Twin","locationIds":["owner"],"pins":[{"id":"p1","label":"A","locationId":"owner"},{"id":"p2","label":"B","locationId":"owner"}]},
                    {"id":"m2","name":"Twin","locationIds":[],"pins":[{"id":"p1","label":"C","locationId":"owner"}]},
                    {"id":"m3","name":"Archived","locationIds":["owner"],"pins":[]}],
            "recordLifecycle":{"archived":[{"kind":"map","id":"m3"}]}})).unwrap();
        let mut list: Vec<MapSummary> = serde_json::from_value(json!([
            {"id":"m1","name":"Twin","kind":"City","width":400,"height":300},
            {"id":"m2","name":"Twin","kind":"City","width":400,"height":300}]))
        .unwrap();
        assert_eq!(
            targets(&c, &list, "owner").unwrap(),
            vec![target("m1"), target("m2")]
        );
        list.push(list[0].clone());
        assert!(targets(&c, &list, "owner").is_err());
    }

    #[test]
    fn unchanged_scope_skips_registry_derivation_and_directory_replacement_invalidates() {
        let mut page = Page::default();
        let mut scope = Scope {
            owner: owner(),
            pane_epoch: 5,
            directory_generation: 1,
        };
        assert!(page.synchronize_scope(Some(scope.clone()), |_| vec![target("m1")]));
        let request = page.request().unwrap();
        assert!(page.begin(&request));
        assert!(!page.synchronize_scope(Some(scope.clone()), |_| panic!(
            "stable poll scanned registry"
        )));
        scope.directory_generation += 1;
        assert!(page.synchronize_scope(Some(scope.clone()), |_| Vec::new()));
        assert!(!page.finish(&request, Err("stale".into())));
        assert!(!page.synchronize_scope(Some(scope), |_| panic!("empty page retried derivation")));
        assert!(page.synchronize_scope(None, |_| panic!("departed scope scanned registry")));
    }

    #[test]
    fn page_is_bounded_rejects_stale_receipts_and_never_retries_failed_entry() {
        let scope = Scope {
            owner: owner(),
            pane_epoch: 5,
            directory_generation: 1,
        };
        let mut page = Page::default();
        let targets = (0..11)
            .map(|i| target(&format!("m{i}")))
            .collect::<Vec<_>>();
        assert!(page.synchronize(Some(scope.clone()), targets.clone()));
        let first = page.info(&scope).unwrap();
        assert_eq!((first.offset, first.end, first.total), (0, 8, 11));
        let request = page.request().unwrap();
        assert!(page.begin(&request));
        assert!(page.finish(&request, Err("synthetic unavailable".into())));
        assert_eq!(page.request().unwrap().target.map_id, "m1");
        assert!(page.navigate(&scope, first, true));
        assert!(!page.finish(&request, Err("stale".into())));
        assert_eq!(page.entries.len(), 0);
        let second = page.info(&scope).unwrap();
        assert_eq!((second.offset, second.end), (8, 11));
        assert!(page.navigate(&scope, second, false));
        assert!(!page.begin(&request)); // same target, different page epoch
        let mut changed = scope.clone();
        changed.owner.revision += 1;
        assert!(page.synchronize(Some(changed.clone()), targets));
        assert!(page.info(&scope).is_none());
        assert!(!page.finish(&request, Err("stale".into())));
    }

    fn receipt() -> Value {
        json!({"kind":"gmMapThumbnail","campaignId":"c","revision":3,"mapId":"m1",
            "sourceWidth":400,"sourceHeight":300,"sourceSha256":"a".repeat(64),
            "image":{"dataUrl":"data:image/webp;base64,invalid","width":149,"height":112}})
    }
    #[test]
    fn malformed_receipts_are_not_renderable() {
        let request = Request {
            scope: Scope {
                owner: owner(),
                pane_epoch: 5,
                directory_generation: 1,
            },
            epoch: 1,
            target: target("m1"),
        };
        for (field, value) in [
            ("kind", json!("map")),
            ("campaignId", json!("other")),
            ("revision", json!(4)),
            ("mapId", json!("m2")),
            ("sourceWidth", json!(401)),
            ("sourceSha256", json!("INVALID")),
            ("map", json!({"private":true})),
        ] {
            let mut bad = receipt();
            bad[field] = value;
            assert!(
                serde_json::from_value::<Reply>(bad).map_or(true, |r| r.decode(&request).is_err())
            );
        }
        let mut bad = receipt();
        bad["image"]["width"] = json!(160);
        assert!(
            serde_json::from_value::<Reply>(bad)
                .unwrap()
                .decode(&request)
                .is_err()
        );
        assert!(
            serde_json::from_value::<Reply>(receipt())
                .unwrap()
                .decode(&request)
                .is_err()
        );
    }
}
