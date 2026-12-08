//! Bounded GM-only global record search over existing authored identities.
//!
//! The caller supplies archive membership from the campaign's lifecycle sidecar
//! (or an all-active predicate for older fixtures). Search reads names/titles
//! and location ancestry only, never notes, art, relationship labels or player
//! data. It does not alter records, navigation, knowledge, or Presenter state.
use super::{record_connections::RecordKind, Campaign, Location};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const DEFAULT_LIMIT: usize = 100;
const MAX_LIMIT: usize = 256;
const MAX_PAGE_BYTES: usize = 1024 * 1024;
const PAGE_RESERVE: usize = 512;
const MAX_DISPLAY_BYTES: usize = 512;
const MAX_QUERY_BYTES: usize = 512;
const MAX_TERMS: usize = 32;
const MAX_PATH_SEGMENTS: usize = 32;

fn default_limit() -> usize {
    DEFAULT_LIMIT
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum SearchScope {
    #[default]
    Active,
    Archived,
    All,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SearchQuery {
    query: String,
    #[serde(default)]
    kind: Option<RecordKind>,
    #[serde(default)]
    scope: SearchScope,
    #[serde(default)]
    offset: usize,
    #[serde(default = "default_limit")]
    limit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Target {
    kind: RecordKind,
    id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
enum Status {
    Active,
    Archived,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Hit {
    target: Target,
    name: String,
    name_truncated: bool,
    status: Status,
    // Display-only ancestor path. Exact top-level record identity is target.
    // Empty string means a root location; null means not a location.
    location_path: Option<String>,
    location_path_truncated: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SearchPage {
    revision: u64,
    offset: usize,
    limit: usize,
    total: usize,
    next_offset: Option<usize>,
    records: Vec<Hit>,
}

fn prefix(text: &str, max_bytes: usize) -> (&str, bool) {
    let mut end = text.len().min(max_bytes);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (&text[..end], end != text.len())
}

/// Query tokens are case-insensitive Unicode lowercase substrings. All terms
/// must match; location ancestors participate separately, so "coast market"
/// can match a Market under Coast. Empty query is a filtered directory.
struct Terms {
    values: Vec<String>,
    all: u32,
}

impl Terms {
    fn parse(query: &str) -> Result<Self, String> {
        if query.len() > MAX_QUERY_BYTES {
            return Err(format!(
                "Search query must not exceed {MAX_QUERY_BYTES} bytes."
            ));
        }
        let mut values = Vec::new();
        for word in query.split_whitespace() {
            if values.len() == MAX_TERMS {
                return Err(format!("Search query must not exceed {MAX_TERMS} terms."));
            }
            values.push(word.to_lowercase());
        }
        let all = if values.len() == 32 {
            u32::MAX
        } else {
            (1 << values.len()) - 1
        };
        Ok(Self { values, all })
    }

    fn in_name(&self, name: &str) -> u32 {
        if self.values.is_empty() {
            return 0;
        }
        let lower = name.to_lowercase();
        self.values.iter().enumerate().fold(0, |bits, (i, term)| {
            if lower.contains(term) {
                bits | (1 << i)
            } else {
                bits
            }
        })
    }

    fn matches(&self, mask: u32) -> bool {
        mask == self.all
    }
}

/// Compute full ancestry term masks once per location. This avoids repeatedly
/// traversing a deeply nested tree for each candidate. Output path summaries
/// are assembled only for accepted page records, not the entire campaign.
struct Locations<'a> {
    by_id: HashMap<&'a str, &'a Location>,
    masks: HashMap<&'a str, u32>,
}

impl<'a> Locations<'a> {
    fn new(campaign: &'a Campaign) -> Self {
        Self {
            by_id: campaign
                .locations
                .iter()
                .map(|location| (location.id.as_str(), location))
                .collect(),
            masks: HashMap::new(),
        }
    }

    fn mask(&mut self, id: &'a str, terms: &Terms) -> Result<u32, String> {
        if terms.values.is_empty() {
            return Ok(0);
        }
        let mut chain = Vec::new();
        let mut seen = HashSet::new();
        let mut current = Some(id);
        let mut mask = 0;
        while let Some(next) = current {
            if let Some(cached) = self.masks.get(next) {
                mask = *cached;
                break;
            }
            if !seen.insert(next) {
                return Err("Location ancestry contains a cycle.".into());
            }
            let location = self
                .by_id
                .get(next)
                .ok_or("Location ancestry is unavailable.")?;
            chain.push((next, terms.in_name(&location.name)));
            current = location.parent_id.as_deref();
        }
        for (id, own_mask) in chain.into_iter().rev() {
            mask |= own_mask;
            self.masks.insert(id, mask);
        }
        Ok(mask)
    }

    fn path(&self, id: &str) -> Result<(String, bool), String> {
        let mut chain = Vec::with_capacity(MAX_PATH_SEGMENTS);
        let mut seen = HashSet::from([id]);
        let mut current = self
            .by_id
            .get(id)
            .ok_or("Location is unavailable.")?
            .parent_id
            .as_deref();
        let mut truncated = false;
        while let Some(next) = current {
            if chain.len() == MAX_PATH_SEGMENTS {
                truncated = true;
                break;
            }
            if !seen.insert(next) {
                return Err("Location ancestry contains a cycle.".into());
            }
            let parent = self
                .by_id
                .get(next)
                .ok_or("Location ancestry is unavailable.")?;
            chain.push(parent.name.as_str());
            current = parent.parent_id.as_deref();
        }
        let mut path = if truncated {
            "…".to_owned()
        } else {
            String::new()
        };
        for name in chain.into_iter().rev() {
            if !path.is_empty() {
                const SEPARATOR: &str = " › ";
                if path.len() + SEPARATOR.len() >= MAX_DISPLAY_BYTES {
                    truncated = true;
                    break;
                }
                path.push_str(SEPARATOR);
            }
            let (part, cut) = prefix(name, MAX_DISPLAY_BYTES - path.len());
            path.push_str(part);
            if cut {
                truncated = true;
                break;
            }
        }
        Ok((path, truncated))
    }
}

struct Collector<'a, F> {
    query: SearchQuery,
    terms: Terms,
    archived: F,
    locations: Locations<'a>,
    records: Vec<Hit>,
    total: usize,
    remaining_bytes: usize,
    page_full: bool,
}

impl<'a, F: Fn(RecordKind, &str) -> bool> Collector<'a, F> {
    fn add(&mut self, kind: RecordKind, id: &'a str, name: &str) -> Result<(), String> {
        if self.query.kind.is_some_and(|selected| selected != kind) {
            return Ok(());
        }
        let archived = (self.archived)(kind, id);
        if (self.query.scope == SearchScope::Active && archived)
            || (self.query.scope == SearchScope::Archived && !archived)
        {
            return Ok(());
        }
        let mask = if kind == RecordKind::Location {
            self.locations.mask(id, &self.terms)?
        } else {
            self.terms.in_name(name)
        };
        if !self.terms.matches(mask) {
            return Ok(());
        }
        let index = self.total;
        self.total += 1;
        if index < self.query.offset || self.records.len() == self.query.limit || self.page_full {
            return Ok(());
        }
        let (name, name_truncated) = prefix(name, MAX_DISPLAY_BYTES);
        let (location_path, location_path_truncated) = if kind == RecordKind::Location {
            let (path, truncated) = self.locations.path(id)?;
            (Some(path), truncated)
        } else {
            (None, false)
        };
        let hit = Hit {
            target: Target {
                kind,
                id: id.into(),
            },
            name: name.into(),
            name_truncated,
            status: if archived {
                Status::Archived
            } else {
                Status::Active
            },
            location_path,
            location_path_truncated,
        };
        let size = serde_json::to_vec(&hit)
            .map_err(|error| error.to_string())?
            .len()
            .saturating_add(1);
        if size > self.remaining_bytes {
            if self.records.is_empty() {
                return Err("Exact search identity exceeds the response byte budget.".into());
            }
            self.page_full = true;
            // Continue counting matches, but don't skip the unreturned hit.
            return Ok(());
        }
        self.remaining_bytes -= size;
        self.records.push(hit);
        Ok(())
    }
}

/// Kind order and authored collection order are stable; display name changes
/// never reorder unrelated results. The revision is a pagination consistency
/// marker, not a snapshot lock. Caller restarts if it changes between pages.
pub(super) fn search(
    campaign: &Campaign,
    revision: u64,
    query: SearchQuery,
    is_archived: impl Fn(RecordKind, &str) -> bool,
) -> Result<SearchPage, String> {
    if !(1..=MAX_LIMIT).contains(&query.limit) {
        return Err(format!("Search page limit must be 1–{MAX_LIMIT}."));
    }
    let terms = Terms::parse(&query.query)?;
    let mut collector = Collector {
        records: Vec::with_capacity(query.limit),
        query,
        terms,
        archived: is_archived,
        locations: Locations::new(campaign),
        total: 0,
        remaining_bytes: MAX_PAGE_BYTES - PAGE_RESERVE,
        page_full: false,
    };
    macro_rules! scan {
        ($collection:ident, $kind:ident, $name:ident) => {
            for record in &campaign.$collection {
                collector.add(RecordKind::$kind, &record.id, &record.$name)?;
            }
        };
    }
    scan!(npcs, Npc, name);
    scan!(locations, Location, name);
    scan!(factions, Faction, name);
    scan!(threads, Thread, title);
    scan!(items, Item, name);
    scan!(sessions, Session, title);
    scan!(maps, Map, name);
    scan!(creature_definitions, CreatureDefinition, name);
    scan!(creature_instances, CreatureInstance, name);
    scan!(scenes, Scene, name);
    let next = collector
        .query
        .offset
        .saturating_add(collector.records.len());
    Ok(SearchPage {
        revision,
        offset: collector.query.offset,
        limit: collector.query.limit,
        total: collector.total,
        next_offset: (next < collector.total).then_some(next),
        records: collector.records,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    fn fixture() -> Campaign {
        serde_json::from_value(json!({
            "format":"ttrpg-campaign","schemaVersion":1,"id":"search-fixture","name":"Search",
            "createdAt":"2026-01-01","updatedAt":"2026-01-01","workspace":null,"section":null,
            "sidebar":{"width":256,"open":true},
            "npcs":[
                {"id":"same","name":"Élodie Market","notes":[{"type":"p","children":[{"text":"PRIVATE_NPC_NOTE"}]}]},
                {"id":" spaced ","name":"Market Guide","notes":[]}
            ],
            "locations":[
                {"id":"coast","name":"Northern Coast","image":null,"publicDescription":"","gmNotes":"PRIVATE_LOCATION_NOTE"},
                {"id":"harbour","name":"Harbour","parentId":"coast","image":null,"publicDescription":"","gmNotes":""},
                {"id":"same","name":"Market","parentId":"harbour","image":null,"publicDescription":"","gmNotes":""}
            ],
            "factions":[{"id":"f","name":"Market Guild","image":null,"description":"PRIVATE_FACTION_BODY","gmNotes":""}],
            "threads":[{"id":"t","title":"Market Festival","status":"idea","playerReminder":"","origin":"PRIVATE_ORIGIN","sourceLabel":"","currentSituation":[],"gmPossibilities":[],"people":[],"locations":[],"factions":[]}],
            "items": [{"id":"i","name":"Market Token","image":null,"description":"","gmNotes":"","values":{}}],
            "sessions":[{"id":"s","title":"Market Meeting","number":1,"previous":false,"beats":[],"links":[]}],
            "maps":[{"id":"m","name":"Market Map","kind":"City","image":{"type":"img","url":"data:image/png;base64,bWFw"},"width":10,"height":10,"locationIds":[],"pins":[],"party":null}]
        })).unwrap()
    }
    fn run(campaign: &Campaign, value: Value) -> Result<SearchPage, String> {
        search(
            campaign,
            42,
            serde_json::from_value(value).unwrap(),
            |kind, id| kind == RecordKind::Npc && id == "same",
        )
    }

    #[test]
    fn exact_kind_identity_and_archived_scope_without_name_reordering() {
        let campaign = fixture();
        let page = run(&campaign, json!({"query":"market"})).unwrap();
        assert_eq!(page.revision, 42);
        assert_eq!(page.total, 7);
        assert_eq!(
            page.records
                .iter()
                .map(|hit| (hit.target.kind, hit.target.id.as_str()))
                .collect::<Vec<_>>(),
            [
                (RecordKind::Npc, " spaced "),
                (RecordKind::Location, "same"),
                (RecordKind::Faction, "f"),
                (RecordKind::Thread, "t"),
                (RecordKind::Item, "i"),
                (RecordKind::Session, "s"),
                (RecordKind::Map, "m")
            ]
        );
        let archived = run(&campaign, json!({"query":"ÉLODIE","scope":"archived"})).unwrap();
        assert_eq!(archived.records[0].target.id, "same");
        assert_eq!(archived.records[0].status, Status::Archived);
        assert_eq!(
            run(&campaign, json!({"query":"market","scope":"all"}))
                .unwrap()
                .total,
            8
        );
        assert_eq!(
            run(&campaign, json!({"query":"market","kind":"location"}))
                .unwrap()
                .total,
            1
        );
    }

    #[test]
    fn location_terms_match_full_ancestry_and_summary_is_display_only() {
        let campaign = fixture();
        let page = run(&campaign, json!({"query":"Coast MARKET"})).unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.records[0].target.kind, RecordKind::Location);
        assert_eq!(
            page.records[0].location_path.as_deref(),
            Some("Northern Coast › Harbour")
        );
        assert!(!page.records[0].location_path_truncated);
        let all = run(&campaign, json!({"query":"coast","kind":"location"})).unwrap();
        assert_eq!(all.total, 3);
        assert_eq!(all.records[0].location_path.as_deref(), Some(""));
    }

    #[test]
    fn pages_are_stable_and_no_private_body_is_searched_or_serialized() {
        let campaign = fixture();
        let full = run(&campaign, json!({"query":"market","scope":"all"})).unwrap();
        let first = run(&campaign, json!({"query":"market","scope":"all","limit":3})).unwrap();
        let second = run(
            &campaign,
            json!({"query":"market","scope":"all","offset":3,"limit":5}),
        )
        .unwrap();
        assert_eq!(first.next_offset, Some(3));
        assert_eq!(second.next_offset, None);
        assert_eq!([first.records, second.records].concat(), full.records);
        assert_eq!(
            run(&campaign, json!({"query":"market","offset":999}))
                .unwrap()
                .next_offset,
            None
        );
        for needle in [
            "PRIVATE_NPC_NOTE",
            "PRIVATE_LOCATION_NOTE",
            "PRIVATE_FACTION_BODY",
            "PRIVATE_ORIGIN",
        ] {
            assert_eq!(
                run(&campaign, json!({"query":needle,"scope":"all"}))
                    .unwrap()
                    .total,
                0
            );
            assert!(!serde_json::to_string(&full).unwrap().contains(needle));
        }
    }

    #[test]
    fn long_ids_are_exact_and_page_budget_never_skips_a_match() {
        let mut campaign = fixture();
        campaign.npcs[0].id = "x".repeat(600_000);
        campaign.npcs[0].name = "é".repeat(600);
        campaign.npcs[1].id = "y".repeat(600_000);
        let first = run(&campaign, json!({"query":"","kind":"npc","scope":"all"})).unwrap();
        assert_eq!(first.total, 2);
        assert_eq!(first.records.len(), 1);
        assert_eq!(first.next_offset, Some(1));
        assert_eq!(first.records[0].target.id, campaign.npcs[0].id);
        assert_eq!(first.records[0].name.len(), 512);
        assert!(first.records[0].name_truncated);
        assert!(serde_json::to_vec(&first).unwrap().len() <= MAX_PAGE_BYTES);
        let second = run(
            &campaign,
            json!({"query":"","kind":"npc","scope":"all","offset":1}),
        )
        .unwrap();
        assert_eq!(second.records[0].target.id, campaign.npcs[1].id);
        assert_eq!(second.next_offset, None);
        campaign.npcs[0].id = "z".repeat(MAX_PAGE_BYTES);
        assert!(run(&campaign, json!({"query":"","kind":"npc","scope":"all"})).is_err());
    }

    #[test]
    fn deep_paths_match_all_ancestors_but_display_is_bounded() {
        let mut campaign = fixture();
        let mut parent = "coast".to_owned();
        for i in 0..100 {
            let id = format!("deep-{i}");
            let mut location = campaign.locations[1].clone();
            location.id = id.clone();
            location.name = format!("Deep node {i}");
            location.parent_id = Some(parent);
            campaign.locations.push(location);
            parent = id;
        }
        let page = run(&campaign, json!({"query":"Northern 99","kind":"location"})).unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.records[0].target.id, "deep-99");
        let hit = &page.records[0];
        assert!(hit.location_path_truncated);
        assert!(hit.location_path.as_ref().unwrap().len() <= MAX_DISPLAY_BYTES);
    }

    #[test]
    fn strict_wire_and_bounds() {
        let campaign = fixture();
        for invalid in [
            json!({"query":"","kind":"pin"}),
            json!({"query":"","scope":"known"}),
            json!({"query":"","includeNotes":true}),
            json!({"kind":"npc"}),
        ] {
            assert!(serde_json::from_value::<SearchQuery>(invalid).is_err());
        }
        for invalid in [
            json!({"query":"","limit":0}),
            json!({"query":"","limit":257}),
            json!({"query":"é".repeat(257)}),
            json!({"query":"x ".repeat(33)}),
        ] {
            assert!(run(&campaign, invalid).is_err());
        }
    }
}
