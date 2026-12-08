//! Local, GM-private browsing of accepted Session and Story Thread summaries.
//! No host work or workspace mutation occurs when filtering/grouping.
use crate::{
    client::CampaignOverview,
    workspace::{DirectoryKind, Id, RecordKind},
};
use rune::{InputBudget, TextEdit};
use std::{collections::HashSet, path::PathBuf};

const MAX_RECORDS: usize = 4096;
const MAX_REGISTRY_BYTES: usize = 8 * 1024 * 1024;
const MAX_ID_BYTES: usize = 4096;
const MAX_LABEL: usize = 256;
const MAX_QUERY: usize = 128;
pub(crate) const MAX_VISIBLE: usize = 240;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Sessions,
    Threads,
}
impl Kind {
    pub fn directory(self) -> DirectoryKind {
        match self {
            Self::Sessions => DirectoryKind::Sessions,
            Self::Threads => DirectoryKind::Threads,
        }
    }
    pub fn record(self) -> RecordKind {
        match self {
            Self::Sessions => RecordKind::Session,
            Self::Threads => RecordKind::Thread,
        }
    }
    fn archive(self) -> &'static str {
        match self {
            Self::Sessions => "session",
            Self::Threads => "thread",
        }
    }
    fn index(self) -> usize {
        match self {
            Self::Sessions => 0,
            Self::Threads => 1,
        }
    }
    pub fn search_label(self) -> &'static str {
        match self {
            Self::Sessions => "Search by title or session number",
            Self::Threads => "Search by title or written origin",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    Upcoming,
    Previous,
    Active,
    Ideas,
    OnHold,
    Resolved,
}
impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Self::Upcoming => "Upcoming",
            Self::Previous => "Previous",
            Self::Active => "Active",
            Self::Ideas => "Ideas",
            Self::OnHold => "On hold",
            Self::Resolved => "Resolved",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Upcoming => "upcoming",
            Self::Previous => "previous",
            Self::Active => "active",
            Self::Ideas => "idea",
            Self::OnHold => "on-hold",
            Self::Resolved => "resolved",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Mount {
    pub epoch: u64,
    pub layout: Id,
    pub tab: Id,
    pub focused: bool,
    pub kind: Kind,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub mode_generation: u64,
    pub pane_epoch: u64,
    pub campaign_id: String,
    pub path: Option<PathBuf>,
    pub revision: u64,
    pub workspace_revision: u64,
    pub layout_id: Id,
    pub pane_id: Id,
    pub tab_id: Id,
    pub focused: bool,
    pub kind: Kind,
    pub epoch: u64,
    pub query: String,
    pub resolved_open: bool,
}
pub(crate) struct Browser {
    pub search: TextEdit,
    pub resolved_open: bool,
    pub epoch: u64,
}
impl Default for Browser {
    fn default() -> Self {
        Self {
            search: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_QUERY)),
            resolved_open: false,
            epoch: 0,
        }
    }
}
impl Browser {
    pub fn toggle_resolved(&mut self) {
        self.resolved_open = !self.resolved_open;
        self.epoch = self.epoch.wrapping_add(1);
    }
}
pub(crate) struct Memory {
    owner: Option<(u64, String, Option<PathBuf>)>,
    browsers: [Browser; 2],
    pub scratch: TextEdit,
}
impl Default for Memory {
    fn default() -> Self {
        Self {
            owner: None,
            browsers: std::array::from_fn(|_| Browser::default()),
            scratch: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_QUERY)),
        }
    }
}
impl Memory {
    pub fn sync(&mut self, generation: u64, c: Option<&CampaignOverview>, path: Option<PathBuf>) {
        let next = c.map(|c| (generation, c.id.clone(), path));
        if self.owner != next {
            *self = Self::default();
            self.owner = next;
        }
    }
    pub fn matches(&self, scope: &Scope) -> bool {
        self.owner.as_ref().is_some_and(|(g, c, p)| {
            *g == scope.host_generation && c == &scope.campaign_id && p == &scope.path
        })
    }
    pub fn browser(&self, kind: Kind) -> &Browser {
        &self.browsers[kind.index()]
    }
    pub fn browser_mut(&mut self, kind: Kind) -> &mut Browser {
        &mut self.browsers[kind.index()]
    }
}

#[derive(Debug)]
pub(crate) struct Row {
    pub id: String,
    pub active_index: usize,
    pub caption: String,
    pub detail: String,
    number: Option<u32>,
}
pub(crate) struct Section {
    pub group: Group,
    pub count: usize,
    pub expanded: bool,
    pub rows: Vec<Row>,
}
pub(crate) struct Directory {
    pub sections: Vec<Section>,
    pub truncated: bool,
}
fn bounded(value: &str) -> String {
    if value.len() <= MAX_LABEL {
        return value.to_owned();
    }
    let mut end = MAX_LABEL;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &value[..end])
}
pub(crate) fn browse(
    c: &CampaignOverview,
    kind: Kind,
    query: &str,
    resolved_open: bool,
) -> Result<Directory, String> {
    if query.chars().count() > MAX_QUERY {
        return Err("Story directory query exceeds the browse limit.".into());
    }
    let q = query.trim().to_lowercase();
    let (records, groups): (&[_], &[_]) = match kind {
        Kind::Sessions => (&c.sessions, &[Group::Upcoming, Group::Previous]),
        Kind::Threads => (
            &c.threads,
            &[Group::Active, Group::Ideas, Group::OnHold, Group::Resolved],
        ),
    };
    if records.len() > MAX_RECORDS {
        return Err("Story directory browse limit exceeded; use global Search.".into());
    }
    let mut sections: Vec<_> = groups
        .iter()
        .map(|&group| Section {
            group,
            count: 0,
            expanded: group != Group::Resolved || resolved_open || !q.is_empty(),
            rows: vec![],
        })
        .collect();
    let mut ids = HashSet::new();
    let mut bytes = 0usize;
    let mut active_index = 0usize;
    for record in records {
        if record.id.trim().is_empty()
            || record.id.len() > MAX_ID_BYTES
            || !ids.insert(record.id.as_str())
            || record.title.trim().is_empty()
        {
            return Err("Accepted story identity or title is invalid.".into());
        }
        bytes = bytes
            .saturating_add(record.id.len())
            .saturating_add(record.title.len())
            .saturating_add(record.date.as_deref().map_or(0, str::len))
            .saturating_add(record.origin.as_deref().map_or(0, str::len));
        if bytes > MAX_REGISTRY_BYTES {
            return Err("Story directory browse byte budget exceeded; use global Search.".into());
        }
        if c.is_archived(kind.archive(), &record.id) {
            continue;
        }
        let index = active_index;
        active_index += 1;
        let (group, matched, caption, detail, number) = match kind {
            Kind::Sessions => {
                let number = record
                    .number
                    .ok_or("Accepted session number unavailable.")?;
                let previous = record
                    .previous
                    .ok_or("Accepted session group unavailable.")?;
                let date = record.date.as_deref().unwrap_or_default();
                (
                    if previous {
                        Group::Previous
                    } else {
                        Group::Upcoming
                    },
                    format!("{number} {}", record.title)
                        .to_lowercase()
                        .contains(&q),
                    format!(
                        "Session {number} — {} · ID {}",
                        bounded(&record.title),
                        bounded(&record.id)
                    ),
                    if date.is_empty() {
                        "No date set".into()
                    } else {
                        bounded(date)
                    },
                    Some(number),
                )
            }
            Kind::Threads => {
                let group = match record.status.as_deref() {
                    Some("active") => Group::Active,
                    Some("idea") => Group::Ideas,
                    Some("onHold") => Group::OnHold,
                    Some("resolved") => Group::Resolved,
                    _ => return Err("Accepted thread status unavailable.".into()),
                };
                let origin = record
                    .origin
                    .as_deref()
                    .ok_or("Accepted written origin unavailable.")?;
                (
                    group,
                    format!("{} {origin}", record.title)
                        .to_lowercase()
                        .contains(&q),
                    format!("{} · ID {}", bounded(&record.title), bounded(&record.id)),
                    if origin.is_empty() {
                        String::new()
                    } else {
                        format!("Written origin: {}", bounded(origin))
                    },
                    None,
                )
            }
        };
        if matched {
            let section = sections
                .iter_mut()
                .find(|s| s.group == group)
                .expect("known group");
            section.count += 1;
            if section.expanded {
                section.rows.push(Row {
                    id: record.id.clone(),
                    active_index: index,
                    caption,
                    detail,
                    number,
                });
            }
        }
    }
    let mut remaining = MAX_VISIBLE;
    let mut truncated = false;
    for section in &mut sections {
        match section.group {
            Group::Upcoming => section.rows.sort_by_key(|r| r.number),
            Group::Previous => section.rows.sort_by_key(|r| std::cmp::Reverse(r.number)),
            _ => {}
        }
        if section.rows.len() > remaining {
            section.rows.truncate(remaining);
            truncated = true;
        }
        remaining = remaining.saturating_sub(section.rows.len());
    }
    Ok(Directory {
        sections,
        truncated,
    })
}
pub(crate) fn may_open(c: &CampaignOverview, scope: &Scope, id: &str) -> bool {
    browse(c, scope.kind, &scope.query, scope.resolved_open)
        .is_ok_and(|d| d.sections.iter().any(|s| s.rows.iter().any(|r| r.id == id)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> CampaignOverview {
        serde_json::from_value(json!({"id":"campaign","name":"Synthetic","npcs":[],
            "sessions":[
                {"id":"up-20","title":"Twin","number":20,"date":"2026-12-08","previous":false},
                {"id":"old-1","title":"Twin","number":1,"date":"","previous":true},
                {"id":"up-3","title":"Twin","number":3,"date":"","previous":false},
                {"id":"old-17","title":"Twin","number":17,"date":"","previous":true},
                {"id":"archived","title":"Twin","number":3,"date":"","previous":false}
            ],
            "threads":[
                {"id":"idea","title":"Twin","status":"idea","origin":"Private blue hook"},
                {"id":"active","title":"Twin","status":"active","origin":"Private green hook"},
                {"id":"hold","title":"Different","status":"onHold","origin":""},
                {"id":"resolved","title":"Twin","status":"resolved","origin":format!("{} unique suffix","X".repeat(300))},
                {"id":"old","title":"Twin","status":"resolved","origin":"Private old"}],
            "recordLifecycle":{"archived":[{"kind":"session","id":"archived"},{"kind":"thread","id":"old"}]}
        })).unwrap()
    }
    fn scope(kind: Kind, query: &str, resolved_open: bool) -> Scope {
        Scope {
            host_generation: 1,
            mode_generation: 1,
            pane_epoch: 1,
            campaign_id: "campaign".into(),
            path: None,
            revision: 1,
            workspace_revision: 1,
            layout_id: 1,
            pane_id: 2,
            tab_id: 3,
            focused: true,
            kind,
            epoch: 0,
            query: query.into(),
            resolved_open,
        }
    }
    #[test]
    fn accepted_session_group_order_metadata_and_exact_filtered_navigation() {
        let c = fixture();
        let dir = browse(&c, Kind::Sessions, "", false).unwrap();
        assert_eq!(dir.sections[0].group, Group::Upcoming);
        assert_eq!(
            dir.sections[0]
                .rows
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            ["up-3", "up-20"]
        );
        assert_eq!(
            dir.sections[1]
                .rows
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            ["old-17", "old-1"]
        );
        assert_eq!(dir.sections[0].rows[0].detail, "No date set");
        assert_eq!(dir.sections[0].rows[1].detail, "2026-12-08");
        assert_eq!(dir.sections[0].rows[0].active_index, 2);
        let query = scope(Kind::Sessions, "3 tWiN", false);
        assert!(may_open(&c, &query, "up-3"));
        assert!(!may_open(&c, &query, "up-20"));
        assert!(!may_open(&c, &query, "archived"));
    }
    #[test]
    fn thread_status_group_resolved_local_collapse_and_full_origin_search() {
        let c = fixture();
        let dir = browse(&c, Kind::Threads, "", false).unwrap();
        assert_eq!(
            dir.sections.iter().map(|s| s.group).collect::<Vec<_>>(),
            [Group::Active, Group::Ideas, Group::OnHold, Group::Resolved]
        );
        assert!(!dir.sections[3].expanded);
        assert_eq!(dir.sections[3].count, 1);
        assert!(dir.sections[3].rows.is_empty());
        assert!(!may_open(&c, &scope(Kind::Threads, "", false), "resolved"));
        assert!(may_open(&c, &scope(Kind::Threads, "", true), "resolved"));
        let q = scope(Kind::Threads, "unique suffix", false);
        let d = browse(&c, q.kind, &q.query, false).unwrap();
        assert!(d.sections[3].expanded);
        assert_eq!(d.sections[3].rows[0].id, "resolved");
        assert!(d.sections[3].rows[0].detail.len() < 300);
        assert!(may_open(&c, &q, "resolved"));
        assert!(!may_open(&c, &q, "old"));
        assert!(may_open(
            &c,
            &scope(Kind::Threads, "blue hook", false),
            "idea"
        ));
        assert!(!may_open(
            &c,
            &scope(Kind::Threads, "blue hook", false),
            "active"
        ));
    }
    #[test]
    fn independent_memory_and_registry_budget_fail_closed() {
        let mut c = fixture();
        let mut memory = Memory::default();
        memory.sync(1, Some(&c), None);
        let s = scope(Kind::Sessions, "", false);
        assert!(memory.matches(&s));
        memory.browser_mut(Kind::Sessions).search.replace_text("3");
        memory.browser_mut(Kind::Threads).toggle_resolved();
        assert!(memory.browser(Kind::Threads).search.text.is_empty());
        assert!(!memory.browser(Kind::Sessions).resolved_open);
        memory.sync(1, Some(&c), Some(PathBuf::from("/tmp/other.campaign")));
        assert!(!memory.matches(&s));
        assert!(memory.browser(Kind::Sessions).search.text.is_empty());
        assert!(!memory.browser(Kind::Threads).resolved_open);
        c.sessions.push(c.sessions[0].clone());
        assert!(browse(&c, Kind::Sessions, "", false).is_err());
        c.sessions.pop();
        c.sessions[0].number = None;
        assert!(browse(&c, Kind::Sessions, "", false).is_err());
    }
}
