//! Bounded GM hierarchy browsing of the accepted registry; no local reparenting,
//! history writes, or mutation when searching/collapsing. Exact IDs are retained.
use crate::{
    client::CampaignOverview,
    location_faction::PageScope,
    record_lifecycle_view::{LifecycleKind, RecordTarget},
    workspace::{DirectoryKind, Id},
};
use rune::{InputBudget, TextEdit};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

const MAX_NODES: usize = 4096;
const MAX_DEPTH: usize = 64;
const MAX_TRACE_STEPS: usize = 65_536;
const MAX_REGISTRY_BYTES: usize = 8 * 1024 * 1024;
const MAX_TRACE_BYTES: usize = 32 * 1024 * 1024;
const MAX_ID_BYTES: usize = 4096;
const MAX_LABEL_BYTES: usize = 256;
pub(crate) const MAX_VISIBLE: usize = 240;
const MAX_QUERY: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Location,
    Faction,
}
impl Kind {
    pub fn directory(self) -> DirectoryKind {
        match self {
            Self::Location => DirectoryKind::Locations,
            Self::Faction => DirectoryKind::Factions,
        }
    }
    pub fn lifecycle(self) -> LifecycleKind {
        match self {
            Self::Location => LifecycleKind::Location,
            Self::Faction => LifecycleKind::Faction,
        }
    }
    fn index(self) -> usize {
        match self {
            Self::Location => 0,
            Self::Faction => 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub mode_generation: u64,
    pub pane_epoch: u64,
    pub campaign_id: String,
    pub path: Option<PathBuf>,
    pub revision: u64,
    pub layout_id: Id,
    pub pane_id: Id,
    pub tab_id: Id,
    pub focused: bool,
    pub kind: Kind,
    pub browse_epoch: u64,
    pub query: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Mount {
    pub epoch: u64,
    pub layout: Id,
    pub tab: Id,
    pub focused: bool,
    pub kind: Kind,
}

pub(crate) struct Browser {
    pub search: TextEdit,
    collapsed: HashSet<String>,
    pub epoch: u64,
}
impl Default for Browser {
    fn default() -> Self {
        Self {
            search: TextEdit::new("").with_input_budget(InputBudget::chars(MAX_QUERY)),
            collapsed: HashSet::new(),
            epoch: 0,
        }
    }
}
impl Browser {
    pub fn toggle(&mut self, id: &str, expanded: bool) {
        let changed = if expanded && self.collapsed.len() < MAX_NODES * 2 {
            self.collapsed.insert(id.to_owned())
        } else if !expanded {
            self.collapsed.remove(id)
        } else {
            false
        };
        if changed {
            self.epoch = self.epoch.wrapping_add(1);
        }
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
    pub fn sync(
        &mut self,
        generation: u64,
        campaign: Option<&CampaignOverview>,
        path: Option<PathBuf>,
    ) {
        let next = campaign.map(|c| (generation, c.id.clone(), path));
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Active,
    Archived,
    Missing,
}
impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Archived => "Archived · historical record retained",
            Self::Missing => "Unavailable · historical record retained",
        }
    }
}
#[derive(Debug)]
struct Node {
    id: String,
    name: String,
    parent: Option<String>,
    status: Status,
    active_index: Option<usize>,
}
#[derive(Debug)]
pub(crate) struct Row {
    pub id: String,
    pub caption: String,
    pub path: String,
    pub depth: usize,
    pub status: Status,
    pub active_index: Option<usize>,
    pub has_children: bool,
    pub expanded: bool,
}
pub(crate) struct Tree {
    pub rows: Vec<Row>,
    pub truncated: bool,
}
fn bounded(value: &str) -> String {
    let mut end = value.len().min(MAX_LABEL_BYTES);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    if end == value.len() {
        value.into()
    } else {
        format!("{}…", &value[..end])
    }
}
fn identity(id: &str) -> Result<String, String> {
    if id.is_empty() || id.len() > MAX_ID_BYTES {
        Err("Hierarchy identity is empty or exceeds the browse limit.".into())
    } else {
        Ok(id.to_owned())
    }
}
fn faction_parent(structure: Option<&serde_json::Value>) -> Result<Option<&str>, String> {
    match structure {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(value) if value.is_object() => match value.get("parentId") {
            None | Some(serde_json::Value::Null) => Ok(None),
            Some(serde_json::Value::String(id)) => Ok(Some(id)),
            _ => Err("Accepted faction hierarchy contains an invalid parent identity.".into()),
        },
        _ => Err("Accepted faction hierarchy is malformed.".into()),
    }
}

struct Registry {
    nodes: Vec<Node>,
    by_id: HashMap<String, usize>,
    // One exact root-to-active-node path for every active record.
    paths: Vec<Vec<usize>>,
}
impl Registry {
    fn new(campaign: &CampaignOverview, kind: Kind) -> Result<Self, String> {
        let total = match kind {
            Kind::Location => campaign.locations.len(),
            Kind::Faction => campaign.factions.len(),
        };
        if total > MAX_NODES {
            return Err(
                "Hierarchy exceeds the bounded native directory; use record Search.".into(),
            );
        }
        let mut nodes = Vec::with_capacity(total);
        let mut by_id = HashMap::with_capacity(total);
        let mut active_count = 0;
        let mut registry_bytes = 0usize;
        let mut add = |id: &str, name: &str, parent: Option<&str>| -> Result<(), String> {
            let id = identity(id)?;
            let parent = parent.map(identity).transpose()?;
            registry_bytes = registry_bytes
                .checked_add(id.len())
                .and_then(|n| n.checked_add(name.len()))
                .and_then(|n| n.checked_add(parent.as_ref().map_or(0, String::len)))
                .filter(|n| *n <= MAX_REGISTRY_BYTES)
                .ok_or("Accepted hierarchy exceeds the registry byte budget; use record Search.")?;
            if by_id.insert(id.clone(), nodes.len()).is_some() || name.trim().is_empty() {
                return Err("Accepted hierarchy contains duplicate or invalid identities.".into());
            }
            let status = if campaign.is_archived(kind.lifecycle().wire(), &id) {
                Status::Archived
            } else {
                Status::Active
            };
            let active_index = (status == Status::Active).then(|| {
                let i = active_count;
                active_count += 1;
                i
            });
            nodes.push(Node {
                id,
                name: name.to_owned(),
                parent,
                status,
                active_index,
            });
            Ok(())
        };
        match kind {
            Kind::Location => {
                for r in &campaign.locations {
                    add(&r.id, &r.name, r.parent_id.as_deref())?;
                }
            }
            Kind::Faction => {
                for r in &campaign.factions {
                    add(&r.id, &r.name, faction_parent(r.structure.as_ref())?)?;
                }
            }
        }
        let mut paths = Vec::with_capacity(active_count);
        let mut total_steps = 0usize;
        let mut total_trace_bytes = 0usize;
        for start in 0..total {
            if nodes[start].status != Status::Active {
                continue;
            }
            let mut current = start;
            let mut seen = HashSet::new();
            let mut path = Vec::new();
            loop {
                if !seen.insert(current) || path.len() >= MAX_DEPTH {
                    return Err("Accepted hierarchy has a cycle or exceeds the ancestry depth limit; use record Search.".into());
                }
                path.push(current);
                total_steps += 1;
                total_trace_bytes = total_trace_bytes
                    .checked_add(nodes[current].name.len())
                    .and_then(|n| n.checked_add(nodes[current].id.len()))
                    .filter(|n| *n <= MAX_TRACE_BYTES)
                    .ok_or(
                        "Accepted hierarchy exceeds the ancestry byte budget; use record Search.",
                    )?;
                if total_steps > MAX_TRACE_STEPS {
                    return Err(
                        "Hierarchy exceeds the ancestry browse budget; use record Search.".into(),
                    );
                }
                let Some(parent) = nodes[current].parent.clone() else {
                    break;
                };
                current = if let Some(index) = by_id.get(&parent) {
                    *index
                } else {
                    if nodes.len() >= MAX_NODES * 2 {
                        return Err("Missing ancestor browse limit exceeded.".into());
                    }
                    let index = nodes.len();
                    by_id.insert(parent.clone(), index);
                    nodes.push(Node {
                        id: parent,
                        name: "Unavailable ancestor".into(),
                        parent: None,
                        status: Status::Missing,
                        active_index: None,
                    });
                    index
                };
            }
            path.reverse();
            paths.push(path);
        }
        // Deterministic depth-first order; exact identity disambiguates equal names.
        paths.sort_by(|a, b| {
            a.iter()
                .map(|i| (&nodes[*i].name, &nodes[*i].id))
                .cmp(b.iter().map(|i| (&nodes[*i].name, &nodes[*i].id)))
        });
        Ok(Self {
            nodes,
            by_id,
            paths,
        })
    }
    fn path_text(&self, path: &[usize]) -> String {
        path.iter()
            .map(|i| self.nodes[*i].name.as_str())
            .collect::<Vec<_>>()
            .join(" / ")
    }
    fn path_for(&self, id: &str) -> Option<&[usize]> {
        let index = *self.by_id.get(id)?;
        self.paths
            .iter()
            .find(|p| p.last() == Some(&index))
            .map(Vec::as_slice)
    }
}
pub(crate) fn tree(
    campaign: &CampaignOverview,
    kind: Kind,
    browser: &Browser,
) -> Result<Tree, String> {
    let reg = Registry::new(campaign, kind)?;
    let query = browser.search.text.trim().to_lowercase();
    let mut selected = Vec::new();
    let mut branches = HashSet::new();
    let mut names: HashMap<&str, usize> = HashMap::new();
    for path in &reg.paths {
        let leaf = &reg.nodes[*path.last().expect("nonempty path")];
        *names.entry(leaf.name.as_str()).or_default() += 1;
        if !query.is_empty()
            && !reg.path_text(path).to_lowercase().contains(&query)
            && !path
                .iter()
                .any(|i| reg.nodes[*i].id.to_lowercase().contains(&query))
        {
            continue;
        }
        selected.push(path);
        branches.extend(path.iter().take(path.len().saturating_sub(1)).copied());
    }
    let mut rows = Vec::new();
    let mut emitted = HashSet::new();
    for path in selected {
        for (depth, index) in path.iter().copied().enumerate() {
            let n = &reg.nodes[index];
            let expanded = !browser.collapsed.contains(&n.id) || !query.is_empty();
            if emitted.insert(index) {
                if rows.len() == MAX_VISIBLE {
                    return Ok(Tree {
                        rows,
                        truncated: true,
                    });
                }
                let path_text = bounded(&reg.path_text(&path[..=depth]));
                let caption = if n.status != Status::Active
                    || n.name.len() > MAX_LABEL_BYTES
                    || names.get(n.name.as_str()).copied().unwrap_or(0) > 1
                {
                    format!("{} · ID {}", bounded(&n.name), bounded(&n.id))
                } else {
                    bounded(&n.name)
                };
                rows.push(Row {
                    id: n.id.clone(),
                    caption,
                    path: path_text,
                    depth,
                    status: n.status,
                    active_index: n.active_index,
                    has_children: branches.contains(&index),
                    expanded,
                });
            }
            if !expanded {
                break;
            }
        }
    }
    Ok(Tree {
        rows,
        truncated: false,
    })
}
pub(crate) fn may_open(campaign: &CampaignOverview, kind: Kind, id: &str) -> bool {
    Registry::new(campaign, kind).is_ok_and(|r| r.path_for(id).is_some())
}

pub(crate) const NAV_LIMIT: usize = 32;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Section {
    Breadcrumbs,
    Children,
    AssociatedNpcs,
    AssociatedFactions,
}
impl Section {
    pub(crate) const ALL: [Self; 4] = [
        Self::Breadcrumbs,
        Self::Children,
        Self::AssociatedNpcs,
        Self::AssociatedFactions,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::Breadcrumbs => "breadcrumbs",
            Self::Children => "children",
            Self::AssociatedNpcs => "associated-npcs",
            Self::AssociatedFactions => "associated-factions",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Breadcrumbs => "Accepted location path",
            Self::Children => "Places within",
            Self::AssociatedNpcs => "Associated NPCs",
            Self::AssociatedFactions => "Associated factions",
        }
    }
}
#[derive(Debug)]
pub(crate) struct NavRow {
    pub target: RecordTarget,
    pub caption: String,
    pub status: Status,
    pub label: String,
}
pub(crate) struct NavCard {
    pub rows: Vec<NavRow>,
    pub total: usize,
}
#[derive(Clone, Debug)]
pub(crate) struct OpenLink {
    pub owner: PageScope,
    pub pane_epoch: u64,
    pub section: Section,
    pub target: RecordTarget,
}
fn exact_name<'a>(c: &'a CampaignOverview, target: &RecordTarget) -> Option<&'a str> {
    fn unique<'a>(mut it: impl Iterator<Item = &'a str>) -> Option<&'a str> {
        let name = it.next()?;
        (it.next().is_none() && !name.trim().is_empty()).then_some(name)
    }
    match target.kind {
        LifecycleKind::Npc => unique(
            c.npcs
                .iter()
                .filter(|r| r.id == target.id)
                .map(|r| r.name.as_str()),
        ),
        LifecycleKind::Faction => unique(
            c.factions
                .iter()
                .filter(|r| r.id == target.id)
                .map(|r| r.name.as_str()),
        ),
        LifecycleKind::Location => unique(
            c.locations
                .iter()
                .filter(|r| r.id == target.id)
                .map(|r| r.name.as_str()),
        ),
        _ => None,
    }
}
fn link_row(c: &CampaignOverview, target: RecordTarget, label: &str) -> NavRow {
    let name = exact_name(c, &target);
    let status = match name {
        None => Status::Missing,
        Some(_) if c.is_archived(target.kind.wire(), &target.id) => Status::Archived,
        Some(_) => Status::Active,
    };
    let caption = format!(
        "{} · ID {}",
        name.map(bounded)
            .unwrap_or_else(|| "Unavailable linked record".into()),
        bounded(&target.id)
    );
    NavRow {
        target,
        caption,
        status,
        label: bounded(label),
    }
}
pub(crate) fn nav_card(
    c: &CampaignOverview,
    raw: &serde_json::Value,
    owner: &str,
    section: Section,
) -> Result<NavCard, String> {
    if raw["id"].as_str() != Some(owner) || c.is_archived("location", owner) {
        return Err("Location navigation owner is unavailable.".into());
    }
    let reg = Registry::new(c, Kind::Location)?;
    let path = reg
        .path_for(owner)
        .ok_or("Accepted location owner is unavailable.")?;
    let source = &reg.nodes[*path.last().ok_or("Missing owner.")?];
    let raw_parent = match raw.get("parentId") {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(id)) => Some(id.as_str()),
        _ => return Err("Malformed accepted location parent.".into()),
    };
    if source.parent.as_deref() != raw_parent {
        return Err("Location hierarchy differs from the accepted owner.".into());
    }
    let mut rows = Vec::new();
    let mut total = 0usize;
    match section {
        Section::Breadcrumbs => {
            for &i in path.iter().take(path.len().saturating_sub(1)) {
                let n = &reg.nodes[i];
                let target = RecordTarget::new(LifecycleKind::Location, n.id.clone())?;
                let caption = format!("{} · ID {}", bounded(&n.name), bounded(&n.id));
                rows.push(NavRow {
                    target,
                    caption,
                    status: n.status,
                    label: String::new(),
                });
                total += 1;
            }
        }
        Section::Children => {
            for n in reg
                .nodes
                .iter()
                .filter(|n| n.parent.as_deref() == Some(owner))
            {
                total += 1;
                if rows.len() < NAV_LIMIT {
                    rows.push(link_row(
                        c,
                        RecordTarget::new(LifecycleKind::Location, n.id.clone())?,
                        "",
                    ));
                }
            }
        }
        Section::AssociatedNpcs | Section::AssociatedFactions => {
            let (key, kind) = match section {
                Section::AssociatedNpcs => ("associatedNpcs", LifecycleKind::Npc),
                _ => ("associatedFactions", LifecycleKind::Faction),
            };
            let values = match raw.get(key) {
                None => &[][..],
                Some(v) => v
                    .as_array()
                    .map(Vec::as_slice)
                    .ok_or("Malformed accepted association rows.")?,
            };
            if values.len() > MAX_NODES {
                return Err(
                    "Accepted association browse budget exceeded; use record Search.".into(),
                );
            }
            let mut seen = HashSet::new();
            for value in values {
                let id = identity(
                    value["targetId"]
                        .as_str()
                        .ok_or("Invalid accepted association identity.")?,
                )?;
                let label = value["label"]
                    .as_str()
                    .ok_or("Invalid accepted association label.")?;
                if !seen.insert(id.clone()) {
                    return Err("Duplicate accepted association identity.".into());
                }
                total += 1;
                if rows.len() < NAV_LIMIT {
                    rows.push(link_row(c, RecordTarget::new(kind, id)?, label));
                }
            }
        }
    }
    Ok(NavCard { rows, total })
}
pub(crate) fn may_open_link(
    c: &CampaignOverview,
    raw: &serde_json::Value,
    owner: &str,
    section: Section,
    target: &RecordTarget,
) -> bool {
    nav_card(c, raw, owner, section).is_ok_and(|card| {
        card.rows
            .iter()
            .any(|r| r.status == Status::Active && r.target == *target)
    })
}

/// Private atlas navigation is independent of player-link permissions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MapTarget {
    pub map_id: String,
    pub pin_id: Option<String>,
}
#[derive(Clone, Debug)]
pub(crate) struct OpenMapLink {
    pub owner: PageScope,
    pub pane_epoch: u64,
    pub target: MapTarget,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PrepareAtlas {
    Import,
    Attach(String),
    Place(String),
}
#[derive(Clone, Debug)]
pub(crate) struct PrepareAtlasRequest {
    pub owner: PageScope,
    pub pane_epoch: u64,
    pub chooser_epoch: u64,
    pub action: PrepareAtlas,
}
pub(crate) struct PrepareAtlasChoice {
    pub id: String,
    pub caption: String,
    pub status: Status,
    pub attached: bool,
}
pub(crate) fn prepare_atlas_choices(
    c: &CampaignOverview,
    owner: &str,
) -> Result<(Vec<PrepareAtlasChoice>, usize), String> {
    // Share the complete bounded accepted registry validation; identity is
    // never recovered from display text or a duplicate name.
    map_card(c, owner, false)?;
    let rows = c
        .maps
        .iter()
        .take(NAV_LIMIT)
        .map(|m| PrepareAtlasChoice {
            id: m.id.clone(),
            caption: format!("{} · Map ID {}", bounded(&m.name), bounded(&m.id)),
            status: if c.is_archived("map", &m.id) {
                Status::Archived
            } else {
                Status::Active
            },
            attached: m.location_ids.iter().any(|id| id == owner),
        })
        .collect();
    Ok((rows, c.maps.len()))
}
pub(crate) fn may_prepare_atlas(c: &CampaignOverview, owner: &str, action: &PrepareAtlas) -> bool {
    prepare_atlas_choices(c, owner).is_ok_and(|(rows, _)| match action {
        PrepareAtlas::Import => true,
        PrepareAtlas::Attach(id) => rows
            .iter()
            .any(|r| r.id == *id && r.status == Status::Active && !r.attached),
        PrepareAtlas::Place(id) => rows
            .iter()
            .any(|r| r.id == *id && r.status == Status::Active),
    })
}

pub(crate) struct MapRow {
    pub target: MapTarget,
    pub caption: String,
    pub status: Status,
}
pub(crate) struct MapCard {
    pub rows: Vec<MapRow>,
    pub total: usize,
}
pub(crate) fn map_card(
    c: &CampaignOverview,
    owner: &str,
    placements: bool,
) -> Result<MapCard, String> {
    if !may_open(c, Kind::Location, owner) || c.maps.len() > MAX_NODES {
        return Err("Accepted Location atlas unavailable or browse budget exceeded.".into());
    }
    let mut ids = HashSet::new();
    let mut rows = Vec::new();
    let mut total = 0;
    let mut count = 0usize;
    let mut bytes = 0usize;
    for map in &c.maps {
        identity(&map.id)?;
        if !ids.insert(&map.id) || map.name.trim().is_empty() {
            return Err("Invalid or duplicate accepted map identity.".into());
        }
        bytes = bytes
            .saturating_add(map.id.len())
            .saturating_add(map.name.len());
        count = count
            .saturating_add(map.location_ids.len())
            .saturating_add(map.pins.len());
        if count > MAX_TRACE_STEPS {
            return Err("Accepted atlas browse budget exceeded.".into());
        }
        let mut attachments = HashSet::new();
        for id in &map.location_ids {
            identity(id)?;
            bytes = bytes.saturating_add(id.len());
            if !attachments.insert(id) {
                return Err("Duplicate accepted map attachment.".into());
            }
        }
        let status = if c.is_archived("map", &map.id) {
            Status::Archived
        } else {
            Status::Active
        };
        let caption = format!("{} · Map ID {}", bounded(&map.name), bounded(&map.id));
        if !placements && map.location_ids.iter().any(|id| id == owner) {
            total += 1;
            if rows.len() < NAV_LIMIT {
                rows.push(MapRow {
                    target: MapTarget {
                        map_id: map.id.clone(),
                        pin_id: None,
                    },
                    caption: format!("Open · {caption}"),
                    status,
                });
            }
        }
        let mut pins = HashSet::new();
        for pin in &map.pins {
            identity(&pin.id)?;
            identity(&pin.location_id)?;
            bytes = bytes
                .saturating_add(pin.id.len())
                .saturating_add(pin.location_id.len())
                .saturating_add(pin.label.len());
            if !pins.insert(&pin.id) {
                return Err("Duplicate accepted map pin identity.".into());
            }
            if placements && pin.location_id == owner {
                total += 1;
                if rows.len() < NAV_LIMIT {
                    rows.push(MapRow {
                        target: MapTarget {
                            map_id: map.id.clone(),
                            pin_id: Some(pin.id.clone()),
                        },
                        caption: format!(
                            "Locate · {} · {} · Pin ID {}",
                            caption,
                            bounded(&pin.label),
                            bounded(&pin.id)
                        ),
                        status: if pin.id.len() > 256 {
                            Status::Missing
                        } else {
                            status
                        },
                    });
                }
            }
        }
        if bytes > MAX_REGISTRY_BYTES {
            return Err("Accepted atlas browse budget exceeded.".into());
        }
    }
    Ok(MapCard { rows, total })
}
pub(crate) fn may_open_map(c: &CampaignOverview, owner: &str, target: &MapTarget) -> bool {
    map_card(c, owner, target.pin_id.is_some()).is_ok_and(|card| {
        card.rows
            .iter()
            .any(|r| r.status == Status::Active && r.target == *target)
    })
}
/// Coordinates are read only from an exact accepted map response, not a stale caption or pin label.
pub(crate) fn pin_point(
    raw: &serde_json::Value,
    owner: &str,
    target: &MapTarget,
) -> Result<crate::map_canvas::Point, String> {
    let id = target.pin_id.as_deref().ok_or("No pin identity.")?;
    if raw["id"].as_str() != Some(target.map_id.as_str()) {
        return Err("Accepted map identity changed.".into());
    }
    let mut pins = raw["pins"]
        .as_array()
        .ok_or("Accepted map pins unavailable.")?
        .iter()
        .filter(|p| p["id"].as_str() == Some(id));
    let pin = pins.next().ok_or("Accepted pin no longer exists.")?;
    if pins.next().is_some() || pin["locationId"].as_str() != Some(owner) {
        return Err("Accepted pin owner changed.".into());
    }
    let x = pin["x"]
        .as_f64()
        .filter(|n| (0.0..=1.0).contains(n))
        .ok_or("Invalid accepted pin x.")?;
    let y = pin["y"]
        .as_f64()
        .filter(|n| (0.0..=1.0).contains(n))
        .ok_or("Invalid accepted pin y.")?;
    Ok(crate::map_canvas::Point::new(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn location_atlas_exact_relations_duplicate_labels_archives_and_pin_validation() {
        let c:CampaignOverview=serde_json::from_value(json!({"id":"c","name":"c","npcs":[],"locations":[{"id":"owner","name":"Place"},{"id":"other","name":"Place"}],"maps":[
            {"id":"a","name":"Twin","locationIds":["owner"],"pins":[{"id":"p1","label":"Gate","locationId":"owner"},{"id":"p2","label":"Gate","locationId":"owner"},{"id":"p3","label":"Gate","locationId":"other"}]},
            {"id":"b","name":"Twin","locationIds":[],"pins":[{"id":"p1","label":"Gate","locationId":"owner"}]},
            {"id":"old","name":"Twin","locationIds":["owner"],"pins":[{"id":"p1","label":"Gate","locationId":"owner"}]}],
            "recordLifecycle":{"archived":[{"kind":"map","id":"old"}]}})).unwrap();
        let (choices, total) = prepare_atlas_choices(&c, "owner").unwrap();
        assert_eq!(total, 3);
        assert!(choices[0].attached && !choices[1].attached);
        assert!(choices[0].caption.contains("Map ID a") && choices[1].caption.contains("Map ID b"));
        assert_eq!(choices[2].status, Status::Archived);
        assert!(may_prepare_atlas(&c, "owner", &PrepareAtlas::Import));
        assert!(may_prepare_atlas(
            &c,
            "owner",
            &PrepareAtlas::Attach("b".into())
        ));
        assert!(!may_prepare_atlas(
            &c,
            "owner",
            &PrepareAtlas::Attach("a".into())
        ));
        assert!(!may_prepare_atlas(
            &c,
            "owner",
            &PrepareAtlas::Attach("old".into())
        ));
        assert!(may_prepare_atlas(
            &c,
            "owner",
            &PrepareAtlas::Place("a".into())
        ));
        assert!(!may_prepare_atlas(
            &c,
            "owner",
            &PrepareAtlas::Place("old".into())
        ));
        let maps = map_card(&c, "owner", false).unwrap();
        assert_eq!(maps.total, 2);
        assert_eq!(
            maps.rows[0].target,
            MapTarget {
                map_id: "a".into(),
                pin_id: None
            }
        );
        assert_eq!(maps.rows[1].status, Status::Archived);
        let pins = map_card(&c, "owner", true).unwrap();
        assert_eq!(pins.total, 4);
        assert_eq!(
            pins.rows[1].target,
            MapTarget {
                map_id: "a".into(),
                pin_id: Some("p2".into())
            }
        );
        assert!(may_open_map(&c, "owner", &pins.rows[2].target));
        assert!(!may_open_map(&c, "owner", &pins.rows[3].target));
        assert!(!may_open_map(
            &c,
            "owner",
            &MapTarget {
                map_id: "b".into(),
                pin_id: None
            }
        ));
        assert!(!may_open_map(
            &c,
            "owner",
            &MapTarget {
                map_id: "a".into(),
                pin_id: Some("missing".into())
            }
        ));
        let target = &pins.rows[1].target;
        let mut raw = json!({"id":"a","pins":[{"id":"p2","locationId":"owner","x":0.7,"y":0.2}]});
        assert_eq!(
            pin_point(&raw, "owner", target).unwrap(),
            crate::map_canvas::Point::new(0.7, 0.2)
        );
        raw["pins"][0]["locationId"] = json!("other");
        assert!(pin_point(&raw, "owner", target).is_err());
        raw["pins"][0]["locationId"] = json!("owner");
        raw["pins"][0]["x"] = json!(1.1);
        assert!(pin_point(&raw, "owner", target).is_err());
        raw["pins"] = json!([]);
        assert!(pin_point(&raw, "owner", target).is_err());
    }

    #[test]
    fn exact_paths_missing_ancestor_duplicate_labels_local_collapse_and_search() {
        let campaign: CampaignOverview =
            serde_json::from_value(json!({"id":"c","name":"c","npcs":[],"locations":[
            {"id":"a","name":"North","parentId":null},
            {"id":"b","name":"South","parentId":null},
            {"id":"x","name":"Twin","parentId":"a"},
            {"id":"y","name":"Twin","parentId":"b"},
            {"id":"z","name":"Lost","parentId":"missing"}]}))
            .unwrap();
        let mut b = Browser::default();
        let t = tree(&campaign, Kind::Location, &b).unwrap();
        assert!(
            t.rows
                .iter()
                .any(|r| r.id == "missing" && r.status == Status::Missing && r.has_children)
        );
        assert!(
            t.rows
                .iter()
                .any(|r| r.id == "z" && r.depth == 1 && r.path == "Unavailable ancestor / Lost")
        );
        assert!(
            t.rows
                .iter()
                .any(|r| r.id == "x" && r.path == "North / Twin" && r.caption.contains("ID x"))
        );
        b.toggle("a", true);
        assert!(
            !tree(&campaign, Kind::Location, &b)
                .unwrap()
                .rows
                .iter()
                .any(|r| r.id == "x")
        );
        b.search.replace_text("North / Twin");
        let t = tree(&campaign, Kind::Location, &b).unwrap();
        assert_eq!(
            t.rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            ["a", "x"]
        );
        assert!(may_open(&campaign, Kind::Location, "z"));
        assert!(!may_open(&campaign, Kind::Location, "missing"));
    }
    #[test]
    fn archived_ancestors_and_exact_accepted_location_links_never_reparent() {
        let campaign:CampaignOverview=serde_json::from_value(json!({"id":"c","name":"c","npcs":[{"id":"npc","name":"Guide","notes":[],"presentation":{}}],"locations":[
            {"id":"parent","name":"Old region","parentId":null},
            {"id":"owner","name":"Town","parentId":"parent"},
            {"id":"child","name":"Inn","parentId":"owner"},
            {"id":"old-child","name":"Ruins","parentId":"owner"}],
            "factions":[{"id":"f","name":"Guild","structure":null}],
            "recordLifecycle":{"archived":[{"kind":"location","id":"parent"},{"kind":"location","id":"old-child"},{"kind":"faction","id":"f"}]}})).unwrap();
        let t = tree(&campaign, Kind::Location, &Browser::default()).unwrap();
        assert!(
            t.rows
                .iter()
                .any(|r| r.id == "parent" && r.status == Status::Archived && r.depth == 0)
        );
        assert!(t.rows.iter().any(|r| r.id == "owner" && r.depth == 1));
        assert!(!may_open(&campaign, Kind::Location, "parent"));
        assert!(may_open(&campaign, Kind::Location, "owner"));
        let raw = json!({"id":"owner","parentId":"parent","associatedNpcs":[{"targetId":"npc","label":"Exact guide"}],"associatedFactions":[{"targetId":"f","label":"Historical affiliation"},{"targetId":"missing","label":"Missing retained"}]});
        let ancestors = nav_card(&campaign, &raw, "owner", Section::Breadcrumbs).unwrap();
        assert_eq!(ancestors.rows[0].status, Status::Archived);
        let children = nav_card(&campaign, &raw, "owner", Section::Children).unwrap();
        assert_eq!(children.total, 2);
        let child = RecordTarget::new(LifecycleKind::Location, "child").unwrap();
        let archived = RecordTarget::new(LifecycleKind::Location, "old-child").unwrap();
        assert!(may_open_link(
            &campaign,
            &raw,
            "owner",
            Section::Children,
            &child
        ));
        assert!(!may_open_link(
            &campaign,
            &raw,
            "owner",
            Section::Children,
            &archived
        ));
        assert!(!may_open_link(
            &campaign,
            &raw,
            "owner",
            Section::Breadcrumbs,
            &child
        ));
        let npcs = nav_card(&campaign, &raw, "owner", Section::AssociatedNpcs).unwrap();
        assert_eq!(npcs.rows[0].label, "Exact guide");
        assert!(may_open_link(
            &campaign,
            &raw,
            "owner",
            Section::AssociatedNpcs,
            &npcs.rows[0].target
        ));
        let factions = nav_card(&campaign, &raw, "owner", Section::AssociatedFactions).unwrap();
        assert_eq!(factions.rows[0].status, Status::Archived);
        assert_eq!(factions.rows[1].status, Status::Missing);
        let mut wrong = raw.clone();
        wrong["parentId"] = json!(null);
        assert!(nav_card(&campaign, &wrong, "owner", Section::Children).is_err());
    }

    #[test]
    fn full_accepted_name_suffix_is_searchable_without_unbounded_display() {
        let long = format!("{} unique suffix", "X".repeat(300));
        let campaign:CampaignOverview=serde_json::from_value(json!({"id":"c","name":"c","npcs":[],"locations":[{"id":"a","name":long,"parentId":null}]})).unwrap();
        let mut b = Browser::default();
        b.search.replace_text("unique suffix");
        let t = tree(&campaign, Kind::Location, &b).unwrap();
        assert_eq!(t.rows.len(), 1);
        assert_eq!(t.rows[0].id, "a");
        assert!(t.rows[0].caption.contains("ID a"));
        assert!(t.rows[0].caption.len() < 300);
    }

    #[test]
    fn faction_parent_uses_canonical_structure_and_bad_cycle_fails_closed() {
        let campaign: CampaignOverview =
            serde_json::from_value(json!({"id":"c","name":"c","npcs":[],"factions":[
            {"id":"a","name":"Guild","structure":{"parentId":null}},
            {"id":"b","name":"Branch","structure":{"parentId":"a"}}]}))
            .unwrap();
        let t = tree(&campaign, Kind::Faction, &Browser::default()).unwrap();
        assert_eq!(t.rows[1].path, "Guild / Branch");
        let mut bad = campaign.clone();
        bad.factions[0].structure = Some(json!({"parentId":"b"}));
        assert!(tree(&bad, Kind::Faction, &Browser::default()).is_err());
    }
}
