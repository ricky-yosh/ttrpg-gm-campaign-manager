//! GM-only typed rich-note record mentions. Generic URLs and unknown Plate
//! content are never treated as internal destinations.
use crate::{
    client::CampaignOverview,
    record_lifecycle_view::{LifecycleKind, RecordTarget},
};
use serde_json::{Value, json};

pub(crate) const TYPE: &str = "campaign-record-mention-v1";
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mention<'a> {
    pub kind: LifecycleKind,
    pub id: &'a str,
    pub label: &'a str,
}
impl Mention<'_> {
    pub(crate) fn target(&self) -> Result<RecordTarget, String> {
        RecordTarget::new(self.kind, self.id)
    }
}
pub(crate) fn parse(node: &Value) -> Option<Mention<'_>> {
    let o = node.as_object()?;
    if o.len() != 3 || node["type"].as_str() != Some(TYPE) {
        return None;
    }
    let target = node["target"].as_object()?;
    if target.len() != 2 {
        return None;
    }
    let id = target
        .get("id")?
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 4096)?;
    let kind = serde_json::from_value::<LifecycleKind>(target.get("kind")?.clone()).ok()?;
    let children = node["children"].as_array().filter(|v| v.len() == 1)?;
    let leaf = children[0].as_object().filter(|o| o.len() == 1)?;
    let label = leaf
        .get("text")?
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 512)?;
    Some(Mention { kind, id, label })
}
pub(crate) fn block(target: &RecordTarget, label: &str) -> Result<Value, String> {
    let mut end = label.len().min(512);
    while !label.is_char_boundary(end) {
        end -= 1;
    }
    let node = json!({"type":TYPE,"target":target,"children":[{"text":&label[..end]}]});
    parse(&node).ok_or("Invalid private mention target or label.")?;
    Ok(json!({"type":"p","children":[node]}))
}
pub(crate) fn collect(value: &Value) -> Vec<Mention<'_>> {
    fn walk<'a>(nodes: &'a [Value], out: &mut Vec<Mention<'a>>) {
        for node in nodes {
            if out.len() >= 256 {
                return;
            }
            if let Some(m) = parse(node) {
                if !out.iter().any(|x| x.kind == m.kind && x.id == m.id) {
                    out.push(m);
                }
            } else if matches!(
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
            ) && let Some(children) = node["children"].as_array()
            {
                walk(children, out);
            }
        }
    }
    let mut out = Vec::new();
    if let Some(nodes) = value.as_array() {
        walk(nodes, &mut out);
    }
    out
}
pub(crate) fn names(c: &CampaignOverview) -> Vec<(RecordTarget, &str)> {
    use LifecycleKind::*;
    let mut out = vec![];
    macro_rules! add {
        ($list:ident,$kind:ident,$name:ident) => {
            for row in &c.$list {
                if let Ok(target) = RecordTarget::new($kind, &row.id) {
                    out.push((target, row.$name.as_str()));
                }
            }
        };
    }
    add!(npcs, Npc, name);
    add!(locations, Location, name);
    add!(factions, Faction, name);
    add!(threads, Thread, title);
    add!(items, Item, name);
    add!(sessions, Session, title);
    add!(maps, Map, name);
    add!(creature_definitions, CreatureDefinition, name);
    add!(creature_instances, CreatureInstance, name);
    add!(scenes, Scene, gm_name);
    out
}
