//! Bounded GM-only record comparisons. A background pane never mounts an
//! editable owner, exposes a mutation callback, or contributes public frames.
use crate::{
    client::{CampaignOverview, CampaignState, Client},
    heading, muted,
    rich_notes::RichNoteDocument,
    rich_notes_view::accepted_document_view,
    workspace::{Destination, Id, RecordKind, WorkspaceStatus},
};
use rune::{El, Pixels, col, el, text};
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc};

const MAX_PANES: usize = 8;
const MAX_NOTE_BYTES: usize = 512 * 1024;
const MAX_MAP_PIXELS: u64 = 1_000_000;
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    generation: u64,
    path: Option<PathBuf>,
    campaign: String,
    revision: u64,
    layout: Id,
    pub(crate) pane: Id,
    pub(crate) tab: Id,
    pub(crate) destination: Destination,
    archived: bool,
}

fn kind(kind: RecordKind) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    match kind {
        RecordKind::Npc => Some(("npc.get", "npcId", "npc", "npcs")),
        RecordKind::Session => Some(("session.get", "sessionId", "session", "sessions")),
        RecordKind::Map => Some(("map.get", "mapId", "map", "maps")),
        _ => None,
    }
}

pub(crate) fn supported(destination: &Destination) -> bool {
    matches!(destination, Destination::Record {record_kind,..} if kind(*record_kind).is_some())
}

pub(crate) fn scopes(
    generation: u64,
    path: &Option<PathBuf>,
    campaign: Option<&CampaignOverview>,
    revision: u64,
    workspace: Option<&WorkspaceStatus>,
) -> Vec<Scope> {
    let (Some(c), Some(w)) = (campaign, workspace) else {
        return vec![];
    };
    if w.campaign_id != c.id {
        return vec![];
    }
    let mut panes = vec![];
    w.state.working.tree.collect_panes(&mut panes);
    panes
        .into_iter()
        .filter(|p| *p != w.state.working.focused_pane)
        .filter_map(|pane| {
            let tab = w.state.working.tree.active_tab(pane)?;
            let Destination::Record {
                record_kind,
                record_id,
            } = &tab.destination
            else {
                return None;
            };
            let (_, _, wire, _) = kind(*record_kind)?;
            if !c.contains_record(&tab.destination.record_target()?) {
                return None;
            }
            Some(Scope {
                generation,
                path: path.clone(),
                campaign: c.id.clone(),
                revision,
                layout: w.state.active_layout,
                pane,
                tab: tab.id,
                destination: tab.destination.clone(),
                archived: c.is_archived(wire, record_id),
            })
        })
        .take(MAX_PANES)
        .collect()
}

#[derive(Clone)]
struct Record {
    scope: Scope,
    title: String,
    metadata: Vec<(String, String)>,
    notes: Vec<(&'static str, Option<Arc<RichNoteDocument>>)>,
    image: Option<(Pixels, f32)>,
}
#[derive(Clone, Default)]
pub(crate) struct Cache {
    attempted: Vec<Scope>,
    records: Vec<Record>,
}

fn excerpt(v: &Value) -> String {
    let s = v.as_str().unwrap_or("");
    let mut end = s.len().min(4096);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    if end < s.len() {
        format!("{}…", &s[..end])
    } else {
        s.into()
    }
}
fn note(v: &Value) -> Option<Arc<RichNoteDocument>> {
    if serde_json::to_vec(v).ok()?.len() > MAX_NOTE_BYTES {
        return None;
    }
    // Empty accepted arrays render as a blank note, not a draft.
    let v = if v.as_array().is_some_and(Vec::is_empty) {
        json!([{"type":"p","children":[{"text":""}]}])
    } else {
        v.clone()
    };
    Some(Arc::new(RichNoteDocument::from_value(v).ok()?))
}

impl Record {
    fn new(scope: Scope, value: &Value) -> Result<Self, String> {
        let Destination::Record { record_kind, .. } = scope.destination else {
            return Err("Not a record.".into());
        };
        let mut metadata = vec![];
        let mut notes = vec![];
        let mut image = None;
        let title = excerpt(
            &value[if record_kind == RecordKind::Session {
                "title"
            } else {
                "name"
            }],
        );
        match record_kind {
            RecordKind::Npc => {
                let reference = &value["presentation"]["gmReference"];
                for (key, label) in [
                    ("background", "Background"),
                    ("wants", "Wants"),
                    ("ideals", "Ideals"),
                    ("bond", "Bond"),
                    ("flaw", "Flaw"),
                    ("secrets", "Secrets"),
                    ("reaction", "Reaction"),
                    ("personality", "Personality"),
                    ("mannerisms", "Mannerisms"),
                    ("notableActions", "Notable actions"),
                    ("voice", "Voice"),
                    ("allies", "Allies"),
                    ("enemies", "Enemies"),
                    ("other", "Other"),
                ] {
                    let content = excerpt(&reference[key]);
                    if !content.is_empty() {
                        metadata.push((label.into(), content));
                    }
                }
                metadata.push((
                    "Public description (GM reference only)".into(),
                    excerpt(&value["presentation"]["playerDescription"]),
                ));
                notes.push(("Private notes", note(&value["notes"])));
            }
            RecordKind::Session => {
                metadata.push((
                    "Session".into(),
                    format!(
                        "{} · {} · {}",
                        value["number"].as_u64().unwrap_or(0),
                        excerpt(&value["date"]),
                        if value["previous"].as_bool() == Some(true) {
                            "Previous"
                        } else {
                            "Upcoming/current"
                        }
                    ),
                ));
                for (key, label) in [
                    ("whereLeftOff", "Where we left off"),
                    ("prep", "Preparation"),
                    ("happened", "What happened"),
                    ("summary", "Player summary (GM draft)"),
                ] {
                    notes.push((label, note(&value[key])));
                }
                if let Some(beats) = value["beats"].as_array() {
                    metadata.push(("Planned beats".into(), format!("{} total", beats.len())));
                    for beat in beats.iter().take(20) {
                        metadata.push((
                            "Beat".into(),
                            format!("{} · {}", excerpt(&beat["title"]), excerpt(&beat["status"])),
                        ));
                    }
                }
            }
            RecordKind::Map => {
                let map: crate::maps::MapRecord =
                    serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
                metadata.push((
                    "Map".into(),
                    format!(
                        "{} · {} × {} · {} pins",
                        map.kind,
                        map.width,
                        map.height,
                        map.pins.len()
                    ),
                ));
                if u64::from(map.width) * u64::from(map.height) <= MAX_MAP_PIXELS
                    && map.height > 0
                    && let Ok(pixels) = crate::maps::decode_gm_image(&map, scope.path.as_deref())
                {
                    image = Some((pixels, map.width as f32 / map.height as f32));
                }
                for pin in map.pins.iter().take(20) {
                    metadata.push(("Pin".into(), pin.label.chars().take(256).collect()));
                }
            }
            _ => return Err("Unsupported comparison record.".into()),
        }
        Ok(Self {
            scope,
            title,
            metadata,
            notes,
            image,
        })
    }

    fn view(&self) -> El {
        let prefix = format!(
            "comparison-{}-{}-{}-{}-{}",
            self.scope.generation,
            self.scope.layout,
            self.scope.pane,
            self.scope.tab,
            self.scope.revision
        );
        let mut panel = col()
            .key(prefix.clone())
            .w_full()
            .min_w(0.)
            .gap(8.)
            .child(heading(&self.title))
            .child(muted(if self.scope.archived {
                "Archived · GM read-only comparison"
            } else {
                "GM read-only comparison · accepted working record"
            }));
        if let Some((pixels, aspect)) = &self.image {
            panel = panel.child(
                el().key(format!("{prefix}-artwork"))
                    .pixels(pixels)
                    .w_full()
                    .max_w(320. * aspect)
                    .max_h(320.)
                    .aspect_ratio(*aspect),
            );
        } else if self.scope.destination.map_id().is_some() {
            panel=panel.child(muted("Map artwork preview unavailable or above comparison size limit; focus map for full view."));
        }
        for (label, value) in &self.metadata {
            if !value.is_empty() {
                panel = panel
                    .child(muted(label))
                    .child(text(value).wrap().selectable(true));
            }
        }
        for (i, (label, doc)) in self.notes.iter().enumerate() {
            panel = panel.child(heading(label)).child(match doc {
                Some(doc) => accepted_document_view(doc, &format!("{prefix}-note-{i}")),
                None => muted("Accepted note unavailable or above comparison display limit."),
            });
        }
        panel
    }
}

impl Cache {
    /// Only called on the serial host worker after a successful accepted action.
    /// No request is triggered by a local edit, render, wheel, or keystroke.
    pub(crate) fn refresh(
        &mut self,
        client: &mut Client,
        wanted: Vec<Scope>,
        workspace_revision: u64,
    ) -> Result<(), String> {
        if self.attempted == wanted {
            return Ok(());
        }
        let mut next = Vec::new();
        self.attempted = wanted.clone();
        self.records.clear();
        if wanted.is_empty() {
            return Ok(());
        }
        let mut receipts = Vec::new();
        for scope in &wanted {
            let Destination::Record {
                record_kind,
                record_id,
            } = &scope.destination
            else {
                continue;
            };
            let (method, param, key, registry) =
                kind(*record_kind).ok_or("Unsupported comparison destination.")?;
            let result: Value = client.call(method, json!({(param):record_id}))?;
            if result["revision"].as_u64() != Some(scope.revision)
                || result[key]["id"].as_str() != Some(record_id)
            {
                return Err("Comparison record identity or revision mismatch.".into());
            }
            receipts.push((scope.clone(), registry, result[key].clone()));
        }
        // Independently verify the entire returned private record against the
        // same-revision canonical working campaign and reread the workspace.
        let raw: Value = client.call("campaign.inspect", json!({}))?;
        let accepted: CampaignState =
            serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
        let w = client.workspace_status()?;
        let first = &wanted[0];
        if w.workspace_revision != workspace_revision
            || scopes(
                first.generation,
                &accepted.path,
                accepted.campaign.as_ref(),
                accepted.revision,
                Some(&w),
            ) != wanted
        {
            return Err("Comparison scope changed during readback.".into());
        }
        for (scope, registry, record) in receipts {
            let accepted = raw["campaign"][registry]
                .as_array()
                .and_then(|records| records.iter().find(|r| r["id"] == record["id"]));
            if accepted != Some(&record) {
                return Err("Comparison record differs from independent campaign readback.".into());
            }
            next.push(Record::new(scope, &record)?);
        }
        self.records = next;
        Ok(())
    }
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
    pub(crate) fn view(&self, scope: &Scope) -> Option<El> {
        self.records
            .iter()
            .find(|r| &r.scope == scope)
            .map(Record::view)
    }
    pub(crate) fn needs_refresh(&self, wanted: &[Scope]) -> bool {
        self.attempted != wanted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_campaign() -> Value {
        json!({
            "id":"c","name":"Test","npcs":[
                {"id":"npc-1","name":"Same name","notes":[],"presentation":{}},
                {"id":"npc-2","name":"Same name","notes":[],"presentation":{}}
            ],
            "sessions":[{"id":"session-1","title":"Preparation"}]
        })
    }

    fn campaign() -> CampaignOverview {
        serde_json::from_value(raw_campaign()).unwrap()
    }
    fn raw_workspace(focus: Id, active: Id) -> Value {
        json!({
            "campaignId":"c","workspaceRevision":1,"persisted":true,"layoutDirty":true,
            "canGoBack":false,"canGoForward":false,
            "state":{"activeLayout":9,"layouts":[],"working":{"focusedPane":focus,
                "sidebar":{"open":true,"width":250},"tree":{"kind":"split","id":7,"axis":"horizontal","ratio":0.5,
                    "first":{"kind":"pane","id":10,"activeTab":11,"tabs":[
                       {"id":11,"destination":{"kind":"record","recordKind":"session","recordId":"session-1"}}]},
                    "second":{"kind":"pane","id":20,"activeTab":active,"tabs":[
                       {"id":21,"destination":{"kind":"record","recordKind":"npc","recordId":"npc-1"}},
                       {"id":22,"destination":{"kind":"record","recordKind":"npc","recordId":"npc-2"}}]}}}
            }
        })
    }
    fn workspace(focus: Id, active: Id) -> WorkspaceStatus {
        serde_json::from_value(raw_workspace(focus, active)).unwrap()
    }

    #[test]
    fn limits_scope_to_visible_nonfocused_active_identity() {
        let c = campaign();
        let w = workspace(10, 21);
        let path = Some(PathBuf::from("first.campaign"));
        let base = scopes(5, &path, Some(&c), 3, Some(&w));
        assert_eq!(base.len(), 1);
        assert_eq!(base[0].pane, 20);
        assert_eq!(base[0].tab, 21);
        assert_eq!(base[0].destination.npc_id(), Some("npc-1"));
        assert_ne!(base, scopes(6, &path, Some(&c), 3, Some(&w)));
        assert_ne!(base, scopes(5, &None, Some(&c), 3, Some(&w)));
        assert_ne!(base, scopes(5, &path, Some(&c), 4, Some(&w)));
        let next = scopes(5, &path, Some(&c), 3, Some(&workspace(10, 22)));
        assert_eq!(next[0].destination.npc_id(), Some("npc-2"));
        assert_ne!(base, next);
        let next = scopes(5, &path, Some(&c), 3, Some(&workspace(20, 22)));
        assert_eq!(next[0].pane, 10);
        assert_eq!(next[0].tab, 11);
        assert_ne!(base, next);
        let mut changed = w.clone();
        changed.state.active_layout = 99;
        assert_ne!(base, scopes(5, &path, Some(&c), 3, Some(&changed)));
        changed.campaign_id = "other".into();
        assert!(scopes(5, &path, Some(&c), 3, Some(&changed)).is_empty());
        let mut archived = raw_campaign();
        archived["recordLifecycle"] = json!({"archived":[{"kind":"npc","id":"npc-1"}]});
        let archived: CampaignOverview = serde_json::from_value(archived).unwrap();
        let archived = scopes(5, &path, Some(&archived), 3, Some(&w));
        assert!(archived[0].archived);
        assert_ne!(archived, base);
    }

    #[test]
    fn comparison_keeps_immutable_private_content_and_limited_notes() {
        let c = campaign();
        let w = workspace(10, 21);
        let scope = scopes(1, &None, Some(&c), 1, Some(&w)).pop().unwrap();
        let doc = json!([{"type":"p","children":[{"text":"PRIVATE NOTE","bold":true}]}]);
        let raw = json!({"id":"npc-1","name":"Same name","notes":doc,
            "presentation":{"gmReference":{"secrets":"PRIVATE SECRET"},"playerDescription":"Public description"}});
        let record = Record::new(scope.clone(), &raw).unwrap();
        assert!(
            record
                .metadata
                .iter()
                .any(|(label, value)| label == "Secrets" && value == "PRIVATE SECRET")
        );
        assert_eq!(
            record.notes[0].1.as_ref().unwrap().as_value(),
            &raw["notes"]
        );
        assert!(note(&json!([{"text":"a".repeat(MAX_NOTE_BYTES)}])).is_none());
        let stale = scopes(1, &None, Some(&c), 2, Some(&w)).pop().unwrap();
        let cache = Cache {
            attempted: vec![scope.clone()],
            records: vec![record],
        };
        assert!(!cache.needs_refresh(&[scope]));
        assert!(cache.needs_refresh(std::slice::from_ref(&stale)));
        assert!(cache.view(&stale).is_none());
    }
    #[cfg(unix)]
    #[test]
    fn exact_record_and_workspace_readback_fail_closed_without_automatic_retry() {
        let campaign = raw_campaign();
        let c: CampaignOverview = serde_json::from_value(campaign.clone()).unwrap();
        let w = workspace(10, 21);
        let wanted = scopes(1, &None, Some(&c), 3, Some(&w));
        for (record_changed, workspace_changed) in [(false, false), (true, false), (false, true)] {
            let mut receipt = campaign["npcs"][0].clone();
            if record_changed {
                receipt["notes"] = json!([{"type":"p","children":[{"text":"OTHER PRIVATE NOTE"}]}]);
            }
            let wr = raw_workspace(10, if workspace_changed { 22 } else { 21 });
            let replies = [
                ("npc.get", json!({"revision":3,"npc":receipt})),
                (
                    "campaign.inspect",
                    json!({"revision":3,"dirty":false,"path":null,"campaign":campaign}),
                ),
                ("workspace.status", wr),
            ];
            let script=replies.iter().enumerate().map(|(i,(method,value))|format!(
                "IFS= read -r line; case \"$line\" in *'\"method\":\"{method}\"'*) ;; *) exit 91;; esac; printf '%s\\n' '{}'\n",
                json!({"jsonrpc":"2.0","id":i+1,"result":value})
            )).collect::<String>();
            let mut client = Client::scripted_test_host(&script);
            let mut cache = Cache::default();
            assert_eq!(
                cache.refresh(&mut client, wanted.clone(), 1).is_ok(),
                !record_changed && !workspace_changed
            );
            assert_eq!(
                cache.records.len(),
                usize::from(!record_changed && !workspace_changed)
            );
            // Failed data does not become visible, and polling cannot retry
            // the same attempt on per-keystroke frames.
            assert!(!cache.needs_refresh(&wanted));
        }
    }
}
