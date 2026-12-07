//! Exact, private, versioned rich-note references. Unknown Plate nodes and
//! generic URLs are not interpreted or traversed as authored mentions.
use super::{record_connections::RecordKind, record_lifecycle::record_name, Campaign};
use serde_json::Value;

pub(super) const TYPE: &str = "campaign-record-mention-v1";
const MAX_ID_BYTES: usize = 4096;
const MAX_LABEL_BYTES: usize = 512;

#[derive(Clone, Copy)]
pub(super) struct Mention<'a> {
    pub kind: RecordKind,
    pub id: &'a str,
    pub label: &'a str,
}
fn read(node: &Value) -> Result<Mention<'_>, String> {
    let o = node.as_object().ok_or("Invalid private mention.")?;
    let target = o
        .get("target")
        .and_then(Value::as_object)
        .ok_or("Private mention needs exact target.")?;
    let id = target
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty() && s.len() <= MAX_ID_BYTES)
        .ok_or("Invalid private mention ID.")?;
    let kind = serde_json::from_value::<RecordKind>(
        target
            .get("kind")
            .cloned()
            .ok_or("Private mention needs target kind.")?,
    )
    .map_err(|_| "Invalid private mention kind.")?;
    let children = node["children"]
        .as_array()
        .filter(|a| a.len() == 1)
        .ok_or("Private mention needs one label.")?;
    let leaf = children[0]
        .as_object()
        .filter(|o| o.len() == 1)
        .ok_or("Invalid private mention label.")?;
    let label = leaf
        .get("text")
        .and_then(Value::as_str)
        .filter(|t| !t.trim().is_empty() && t.len() <= MAX_LABEL_BYTES)
        .ok_or("Invalid private mention label.")?;
    if o.len() != 3 || target.len() != 2 || o.contains_key("text") {
        return Err("Invalid private mention fields.".into());
    }
    Ok(Mention { kind, id, label })
}
pub(super) fn walk<'a>(
    nodes: &'a [Value],
    mut visit: impl FnMut(Mention<'a>),
) -> Result<(), String> {
    fn descend<'a>(nodes: &'a [Value], visit: &mut impl FnMut(Mention<'a>)) -> Result<(), String> {
        for node in nodes {
            match node.get("type").and_then(Value::as_str) {
                Some(TYPE) => visit(read(node)?),
                Some(
                    "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "ul" | "ol"
                    | "li" | "lic" | "column_group" | "columnGroup" | "column",
                ) => {
                    if let Some(children) = node.get("children").and_then(Value::as_array) {
                        descend(children, visit)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    descend(nodes, &mut visit)
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Owner<'a> {
    pub kind: RecordKind,
    pub id: &'a str,
    pub field: &'static str,
    pub beat: Option<&'a str>,
}
pub(super) fn documents<'a>(
    campaign: &'a Campaign,
    mut visit: impl FnMut(Owner<'a>, &'a [Value]) -> Result<(), String>,
) -> Result<(), String> {
    use RecordKind::*;
    for npc in &campaign.npcs {
        visit(
            Owner {
                kind: Npc,
                id: &npc.id,
                field: "notes",
                beat: None,
            },
            &npc.notes,
        )?;
    }
    for thread in &campaign.threads {
        for (field, notes) in [
            ("currentSituation", &thread.current_situation),
            ("gmPossibilities", &thread.gm_possibilities),
        ] {
            visit(
                Owner {
                    kind: Thread,
                    id: &thread.id,
                    field,
                    beat: None,
                },
                notes,
            )?;
        }
    }
    for session in &campaign.sessions {
        for (field, notes) in [
            ("whereLeftOff", &session.where_left_off),
            ("prep", &session.prep),
            ("happened", &session.happened),
            ("summary", &session.summary),
        ] {
            visit(
                Owner {
                    kind: Session,
                    id: &session.id,
                    field,
                    beat: None,
                },
                notes,
            )?;
        }
        for beat in &session.beats {
            visit(
                Owner {
                    kind: Session,
                    id: &session.id,
                    field: "beatNotes",
                    beat: Some(&beat.id),
                },
                &beat.notes,
            )?;
        }
    }
    Ok(())
}
pub(super) fn validate(campaign: &Campaign) -> Result<(), String> {
    documents(campaign, |_, nodes| walk(nodes, |_| {}))
}
pub(super) fn validate_new_document(
    campaign: &Campaign,
    before: &[Value],
    after: &[Value],
) -> Result<(), String> {
    if before == after {
        return Ok(());
    }
    let mut old = std::collections::HashMap::new();
    walk(before, |m| {
        *old.entry((m.kind, m.id, m.label)).or_insert(0usize) += 1;
    })?;
    let mut rejected = false;
    walk(after, |m| {
        if let Some(count) = old
            .get_mut(&(m.kind, m.id, m.label))
            .filter(|count| **count > 0)
        {
            *count -= 1;
        } else if record_name(campaign, m.kind, m.id).is_none()
            || campaign.record_lifecycle.is_archived(m.kind, m.id)
        {
            rejected = true;
        }
    })?;
    if rejected {
        Err("New private mentions require an exact active record.".into())
    } else {
        Ok(())
    }
}
pub(super) fn validate_new(before: &Campaign, after: &Campaign) -> Result<(), String> {
    let mut old = std::collections::HashMap::new();
    documents(before, |owner, nodes| {
        old.insert(owner, nodes);
        Ok(())
    })?;
    documents(after, |owner, nodes| {
        validate_new_document(before, old.get(&owner).copied().unwrap_or(&[]), nodes)
    })
}

pub(super) fn validate_version(version: i64, campaign: &Campaign) -> Result<(), String> {
    if version < 29 && has_mentions(campaign)? {
        return Err("Private record mentions require campaign database version 29.".into());
    }
    Ok(())
}
pub(super) fn has_mentions(campaign: &Campaign) -> Result<bool, String> {
    let mut found = false;
    documents(campaign, |_, nodes| walk(nodes, |_| found = true))?;
    Ok(found)
}
#[cfg(feature = "legacy-sqlite")]
pub(super) fn legacy_record_mentions(table: &str, value: Value) -> Result<bool, String> {
    fn document_has(nodes: &[Value]) -> Result<bool, String> {
        let mut found = false;
        walk(nodes, |_| found = true)?;
        Ok(found)
    }
    match table {
        "npc_notes" => document_has(value.as_array().ok_or("Invalid NPC note document.")?),
        "story_thread" => {
            let record: super::StoryThread =
                serde_json::from_value(value).map_err(|e| e.to_string())?;
            Ok(document_has(&record.current_situation)? || document_has(&record.gm_possibilities)?)
        }
        "session_record" => {
            let record: super::CampaignSession =
                serde_json::from_value(value).map_err(|e| e.to_string())?;
            for notes in [
                &record.where_left_off,
                &record.prep,
                &record.happened,
                &record.summary,
            ] {
                if document_has(notes)? {
                    return Ok(true);
                }
            }
            for beat in record.beats {
                if document_has(&beat.notes)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        _ => Err("Unexpected private note table.".into()),
    }
}
