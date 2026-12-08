//! Conservative translation of Dockview JSON into renderer-independent views.
//!
//! This never modifies the source document. Window geometry, tab decorations,
//! transient prototypes, and unknown parameters remain in the original legacy
//! workspace rather than becoming native state.

use super::*;
use serde_json::Value;
use std::collections::HashMap;

// Avoid unbounded work on legacy documents containing stale or unknown panels.
const MAX_SCAN: usize = MAX_TABS * 4;

struct LegacyGroup {
    id: Option<String>,
    views: Vec<String>,
    active_view: Option<String>,
}

fn safe_id(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= 256)
        .map(str::to_owned)
}

fn bounded_text(text: &str, max_bytes: usize) -> String {
    let mut end = text.len().min(max_bytes);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

fn group(node: &Value) -> LegacyGroup {
    group_data(&node["data"])
}

fn group_data(data: &Value) -> LegacyGroup {
    LegacyGroup {
        id: safe_id(&data["id"]),
        views: data["views"]
            .as_array()
            .into_iter()
            .flatten()
            .take(MAX_SCAN)
            .filter_map(safe_id)
            .collect(),
        active_view: safe_id(&data["activeView"]),
    }
}

fn collect_detached_groups(legacy: &Value, budget: &mut usize, groups: &mut Vec<LegacyGroup>) {
    for key in ["floatingGroups", "popoutGroups"] {
        for window in legacy[key].as_array().into_iter().flatten().take(MAX_SCAN) {
            if *budget == 0 {
                return;
            }
            if window["data"].is_object() {
                groups.push(group(window));
                *budget -= 1;
            } else {
                collect_groups(&window["grid"]["root"], 1, budget, groups);
            }
        }
    }
    for edge in ["top", "bottom", "left", "right"] {
        if *budget == 0 {
            return;
        }
        let state = &legacy["edgeGroups"][edge]["group"];
        if state["views"].is_array() || state["data"]["views"].is_array() {
            groups.push(if state["views"].is_array() {
                group_data(state)
            } else {
                group(state)
            });
            *budget -= 1;
        }
    }
}

fn collect_groups(node: &Value, depth: usize, budget: &mut usize, groups: &mut Vec<LegacyGroup>) {
    if depth > MAX_DEPTH || *budget == 0 {
        return;
    }
    *budget -= 1;
    match node["type"].as_str() {
        Some("leaf") => groups.push(group(node)),
        Some("branch") => {
            for child in node["data"].as_array().into_iter().flatten().take(MAX_SCAN) {
                collect_groups(child, depth + 1, budget, groups);
                if *budget == 0 {
                    break;
                }
            }
        }
        _ => {}
    }
}

fn record(kind: RecordKind, id: Option<String>) -> Option<Destination> {
    Some(Destination::Record {
        record_kind: kind,
        record_id: id?,
    })
}

fn directory(kind: DirectoryKind) -> Option<Destination> {
    Some(Destination::Directory { directory: kind })
}

fn sample_destination(section: Option<&str>) -> Option<Destination> {
    match section? {
        "Sessions" => directory(DirectoryKind::Sessions),
        "Items" => directory(DirectoryKind::Items),
        "Story Threads" => directory(DirectoryKind::Threads),
        section => {
            let id = section.strip_prefix("Sessions:")?;
            record(
                RecordKind::Session,
                (!id.is_empty() && id.len() <= 256).then(|| id.to_owned()),
            )
        }
    }
}

fn panel_destination(panel: &Value) -> Option<Destination> {
    let component = panel["contentComponent"].as_str()?;
    let params = &panel["params"];
    match component {
        // The legacy character panel's "name" parameter stores the stable NPC
        // ID, not the label. Do not match on human-readable record names.
        "character" => record(RecordKind::Npc, safe_id(&params["name"])),
        "map" => record(RecordKind::Map, safe_id(&params["mapId"])),
        "location" => record(RecordKind::Location, safe_id(&params["locationId"])),
        "faction" => record(RecordKind::Faction, safe_id(&params["factionId"])),
        "thread" => record(RecordKind::Thread, safe_id(&params["threadId"])),
        "item" => record(RecordKind::Item, safe_id(&params["itemId"])),
        "threads" => directory(DirectoryKind::Threads),
        "items" => directory(DirectoryKind::Items),
        "inventory" => Some(Destination::Inventory {}),
        "sessions" if params["sessionId"].is_null() => directory(DirectoryKind::Sessions),
        "sessions" => record(RecordKind::Session, safe_id(&params["sessionId"])),
        "sample" => sample_destination(params["sampleSection"].as_str()),
        // mapLibrary and map:prototype were removed by the old frontend.
        // Do not resurrect prototype placeholders or infer unknown components.
        _ => None,
    }
}

fn history_destination(value: &Value) -> Option<Destination> {
    match value["kind"].as_str() {
        Some("character") => record(RecordKind::Npc, safe_id(&value["characterId"])),
        Some("map") => record(RecordKind::Map, safe_id(&value["mapId"])),
        Some("location") => record(RecordKind::Location, safe_id(&value["locationId"])),
        Some("faction") => record(RecordKind::Faction, safe_id(&value["factionId"])),
        Some("thread") => record(RecordKind::Thread, safe_id(&value["threadId"])),
        Some("item") => record(RecordKind::Item, safe_id(&value["itemId"])),
        Some("items") => directory(DirectoryKind::Items),
        Some("threads") => directory(DirectoryKind::Threads),
        Some("inventory") => Some(Destination::Inventory {}),
        Some("settings") => Some(Destination::Settings {}),
        Some("sample") => sample_destination(value["sampleSection"].as_str()),
        // Support still-older untyped destinations defensively; the legacy core
        // normally normalizes these before providing the JSON to the importer.
        None if value["workspaceId"].is_string() => {
            record(RecordKind::Npc, safe_id(&value["name"]))
        }
        // Sidebar-only section/workspace visits never identified a record.
        _ => None,
    }
}

fn number(value: &Value, minimum: f64, maximum: f64) -> Option<f64> {
    value
        .as_f64()
        .filter(|value| (minimum..=maximum).contains(value))
}

fn panel_position(panel: &Value, destination: &Destination) -> ViewPosition {
    let params = &panel["params"];
    let mut position = ViewPosition {
        scroll_x: number(&params["scrollLeft"], 0.0, 1e9).unwrap_or_default(),
        scroll_y: number(&params["scrollTop"], 0.0, 1e9).unwrap_or_default(),
        filter: bounded_text(params["query"].as_str().unwrap_or_default(), 1024),
        ..ViewPosition::default()
    };
    if matches!(
        destination,
        Destination::Record {
            record_kind: RecordKind::Map,
            ..
        }
    ) {
        let camera = &params["camera"];
        position.camera = match (
            number(&camera["x"], -1e6, 1e6),
            number(&camera["y"], -1e6, 1e6),
            number(&camera["zoom"], 0.001, 1000.0),
        ) {
            (Some(x), Some(y), Some(zoom)) => Some(Camera { x, y, zoom }),
            _ => None,
        };
        position.selected_pin_id = safe_id(&params["selectedPinId"]);
        position.selected_record_id = safe_id(&params["previewLocationId"]);
        if params["inspectorWidth"].is_number() || params["collapsed"].is_boolean() {
            position.inspector = Some(Inspector {
                width: number(&params["inspectorWidth"], 160.0, 1000.0).unwrap_or(360.0),
                open: !params["collapsed"].as_bool().unwrap_or_default(),
            });
        }
    }
    if matches!(
        destination,
        Destination::Directory {
            directory: DirectoryKind::Items
        }
    ) {
        position.selected_record_id = safe_id(&params["selectedItemId"]);
        if params["columnIds"].is_array()
            || params["sortKey"].is_string()
            || params["descending"].is_boolean()
        {
            let mut seen = HashSet::new();
            position.catalog = Some(CatalogPosition {
                column_ids: params["columnIds"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .take(MAX_SCAN)
                    .filter_map(safe_id)
                    .filter(|id| seen.insert(id.clone()))
                    .take(64)
                    .collect(),
                sort_key: safe_id(&params["sortKey"]),
                descending: params["descending"].as_bool().unwrap_or_default(),
            });
        }
    }
    position
}

fn axis(value: &Value) -> Axis {
    if value.as_str() == Some("VERTICAL") {
        Axis::Vertical
    } else {
        Axis::Horizontal
    }
}

fn other_axis(axis: Axis) -> Axis {
    match axis {
        Axis::Horizontal => Axis::Vertical,
        Axis::Vertical => Axis::Horizontal,
    }
}

fn size(node: &Value) -> f64 {
    number(&node["size"], 1e-9, 1e15).unwrap_or(1.0)
}

struct Builder<'a, F> {
    next_id: Id,
    available: &'a F,
}

struct GridImport<'a> {
    panels: &'a Value,
    budget: usize,
    seen: HashSet<Destination>,
    group_ids: HashMap<String, Id>,
}

impl<'a, F: Fn(&Destination) -> bool> Builder<'a, F> {
    fn allocate(&mut self) -> Id {
        // At most 16 layouts with 128 tabs plus bounded history; the u32
        // counter cannot approach exhaustion during import.
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn destination_available(&self, destination: &Destination) -> bool {
        destination.validate().is_ok() && (self.available)(destination)
    }

    fn tab(&mut self, panel: &Value, seen: &mut HashSet<Destination>) -> Option<Tab> {
        let destination = panel_destination(panel)?;
        if seen.len() >= MAX_TABS
            || !self.destination_available(&destination)
            || !seen.insert(destination.clone())
        {
            return None;
        }
        let position = panel_position(panel, &destination);
        Some(Tab {
            id: self.allocate(),
            destination,
            position,
        })
    }

    fn grid_node(
        &mut self,
        node: &Value,
        split_axis: Axis,
        depth: usize,
        import: &mut GridImport<'_>,
    ) -> Option<Node> {
        if depth > MAX_DEPTH || import.budget == 0 || import.seen.len() >= MAX_TABS {
            return None;
        }
        import.budget -= 1;
        match node["type"].as_str() {
            Some("leaf") => {
                let group = group(node);
                let mut tabs = Vec::new();
                let mut active_tab = None;
                for view in group.views {
                    let Some(tab) = self.tab(&import.panels[&view], &mut import.seen) else {
                        continue;
                    };
                    if group.active_view.as_deref() == Some(&view) {
                        active_tab = Some(tab.id);
                    }
                    tabs.push(tab);
                }
                if tabs.is_empty() {
                    return None;
                }
                let id = self.allocate();
                if let Some(old_id) = group.id {
                    import.group_ids.entry(old_id).or_insert(id);
                }
                Some(Node::Pane {
                    id,
                    active_tab: active_tab.or_else(|| tabs.first().map(|tab| tab.id)),
                    tabs,
                })
            }
            Some("branch") => {
                let mut children = Vec::new();
                for child in node["data"].as_array().into_iter().flatten().take(MAX_SCAN) {
                    if let Some(imported) =
                        self.grid_node(child, other_axis(split_axis), depth + 1, import)
                    {
                        children.push((imported, size(child)));
                    }
                    if import.budget == 0 || import.seen.len() >= MAX_TABS {
                        break;
                    }
                }
                self.fold_children(&mut children, split_axis)
            }
            _ => None,
        }
    }

    // Dockview permits more than two children per branch. Split each half
    // recursively to preserve order, size proportions and a shallow tree.
    fn fold_children(&mut self, children: &mut Vec<(Node, f64)>, axis: Axis) -> Option<Node> {
        match children.len() {
            0 => None,
            1 => children.pop().map(|(node, _)| node),
            count => {
                let mut second = children.split_off(count / 2);
                let first_size: f64 = children.iter().map(|(_, size)| *size).sum();
                let second_size: f64 = second.iter().map(|(_, size)| *size).sum();
                let ratio = (first_size / (first_size + second_size)).clamp(0.05, 0.95);
                let first = self.fold_children(children, axis)?;
                let second = self.fold_children(&mut second, axis)?;
                Some(Node::Split {
                    id: self.allocate(),
                    axis,
                    ratio,
                    first: Box::new(first),
                    second: Box::new(second),
                })
            }
        }
    }

    fn append_detached(
        &mut self,
        tree: &mut Node,
        legacy: &Value,
        import: &mut GridImport<'_>,
    ) -> Option<(Id, Id)> {
        let mut groups = Vec::new();
        let mut budget = MAX_SCAN;
        collect_detached_groups(legacy, &mut budget, &mut groups);
        let active_group = legacy["activeGroup"].as_str();
        let mut selected = None;
        for group in groups {
            let active = active_group.is_some() && group.id.as_deref() == active_group;
            let mut first_available = None;
            for view in group.views {
                let panel = &import.panels[&view];
                let Some(destination) = panel_destination(panel) else {
                    continue;
                };
                let location = if let Some((pane, tab)) = tree.find_destination(&destination) {
                    (pane, tab.id)
                } else {
                    let Some(tab) = self.tab(panel, &mut import.seen) else {
                        continue;
                    };
                    let pane = tree.first_pane();
                    let tab_id = tab.id;
                    if let Some(Node::Pane {
                        tabs, active_tab, ..
                    }) = tree.pane_mut(pane)
                    {
                        if active_tab.is_none() {
                            *active_tab = Some(tab_id);
                        }
                        tabs.push(tab);
                    }
                    (pane, tab_id)
                };
                first_available = first_available.or(Some(location));
                if active && group.active_view.as_deref() == Some(&view) {
                    selected = Some(location);
                }
            }
            if active {
                selected = selected.or(first_available);
            }
        }
        selected
    }

    fn arrangement(&mut self, legacy: &Value, sidebar: Sidebar) -> Arrangement {
        let mut import = GridImport {
            panels: &legacy["panels"],
            budget: MAX_SCAN,
            seen: HashSet::new(),
            group_ids: HashMap::new(),
        };
        let mut tree = self
            .grid_node(
                &legacy["grid"]["root"],
                axis(&legacy["grid"]["orientation"]),
                1,
                &mut import,
            )
            .unwrap_or_else(|| Node::empty_pane(self.allocate()));
        let mut focused_pane = legacy["activeGroup"]
            .as_str()
            .and_then(|id| import.group_ids.get(id))
            .copied()
            .unwrap_or_else(|| tree.first_pane());

        // Detached/floating/edge or unreferenced panels cannot restore their
        // old window geometry in this single-window model, but supported
        // views can still be retained as regular tabs.
        if let Some((pane, tab)) = self.append_detached(&mut tree, legacy, &mut import) {
            tree.focus(pane, tab);
            focused_pane = pane;
        }
        if let Some(panels) = import.panels.as_object() {
            for panel in panels.values().take(MAX_SCAN) {
                let Some(tab) = self.tab(panel, &mut import.seen) else {
                    continue;
                };
                let first_pane = tree.first_pane();
                if let Some(Node::Pane {
                    tabs, active_tab, ..
                }) = tree.pane_mut(first_pane)
                {
                    if active_tab.is_none() {
                        *active_tab = Some(tab.id);
                    }
                    tabs.push(tab);
                }
                if import.seen.len() >= MAX_TABS {
                    break;
                }
            }
        }
        let mut arrangement = Arrangement {
            tree,
            focused_pane,
            sidebar,
        };
        // Deep Dockview branches can expand beyond the native binary depth
        // limit. Keep their recognized tabs and selection in a single pane
        // rather than losing the whole layout on import.
        if arrangement.validate(self.next_id, &HashSet::new()).is_err() {
            let active_tab = arrangement.active_tab().map(|tab| tab.id);
            let mut all_tabs = Vec::new();
            arrangement.tree.tabs(&mut all_tabs);
            let tabs: Vec<_> = all_tabs.into_iter().map(|(_, tab)| tab).collect();
            arrangement.tree = Node::Pane {
                id: focused_pane,
                active_tab: active_tab.or_else(|| tabs.first().map(|tab| tab.id)),
                tabs,
            };
        }
        arrangement
    }
}

fn workspace_name(title: &Value, index: usize, used: &mut HashSet<String>) -> String {
    let fallback = format!("Workspace {}", index + 1);
    let title = title
        .as_str()
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .unwrap_or(&fallback);
    let base = bounded_text(title, 120).trim_end().to_owned();
    if used.insert(base.to_lowercase()) {
        return base;
    }
    for duplicate in 2..=MAX_LAYOUTS + 1 {
        let suffix = format!(" ({duplicate})");
        let candidate = format!(
            "{}{}",
            bounded_text(&base, 120 - suffix.len()).trim_end(),
            suffix
        );
        if used.insert(candidate.to_lowercase()) {
            return candidate;
        }
    }
    unreachable!("fewer than MAX_LAYOUTS names are already used")
}

pub(super) fn import(
    workspace: &Value,
    sidebar_open: bool,
    sidebar_width: f64,
    available: &impl Fn(&Destination) -> bool,
) -> State {
    let sidebar = Sidebar {
        open: sidebar_open,
        width: if (200.0..=400.0).contains(&sidebar_width) {
            sidebar_width
        } else {
            256.0
        },
    };
    let default_state = || {
        let mut state = State::default();
        state.working.sidebar = sidebar.clone();
        state.save_layout();
        state
    };

    let outer = &workspace["layout"];
    let Some(outer_panels) = outer["panels"].as_object() else {
        return default_state();
    };
    let inner = &workspace["panels"];
    let mut groups = Vec::new();
    let mut budget = MAX_SCAN;
    collect_groups(&outer["grid"]["root"], 1, &mut budget, &mut groups);
    collect_detached_groups(outer, &mut budget, &mut groups);
    let active_group = outer["activeGroup"].as_str();
    let preferred = active_group
        .and_then(|id| groups.iter().find(|group| group.id.as_deref() == Some(id)))
        .or_else(|| groups.first())
        .and_then(|group| group.active_view.as_ref().or_else(|| group.views.first()))
        .cloned();

    let mut ordered = Vec::new();
    let mut seen = HashSet::new();
    for id in groups
        .iter()
        .flat_map(|group| group.views.iter())
        .chain(outer_panels.keys().take(MAX_SCAN))
    {
        if seen.insert(id.clone())
            && outer_panels
                .get(id)
                .is_some_and(|panel| panel["contentComponent"] == "workspace")
        {
            ordered.push(id.clone());
            if ordered.len() == MAX_LAYOUTS {
                break;
            }
        }
    }
    if ordered.is_empty() {
        return default_state();
    }
    // Keep the selected workspace even when an old document exceeds the new
    // layout cap; all non-imported state is still retained by the old document.
    if let Some(preferred) = &preferred {
        if !ordered.contains(preferred)
            && outer_panels
                .get(preferred)
                .is_some_and(|panel| panel["contentComponent"] == "workspace")
        {
            if ordered.len() == MAX_LAYOUTS {
                ordered.pop();
            }
            ordered.push(preferred.clone());
        }
    }

    let mut builder = Builder {
        next_id: 1,
        available,
    };
    let mut layouts = Vec::new();
    let mut old_to_new = HashMap::new();
    let mut names = HashSet::new();
    for (index, old_id) in ordered.into_iter().take(MAX_LAYOUTS).enumerate() {
        let id = builder.allocate();
        let name = workspace_name(&outer_panels[&old_id]["title"], index, &mut names);
        let saved = builder.arrangement(&inner[&old_id], sidebar.clone());
        old_to_new.insert(old_id, id);
        layouts.push(NamedLayout { id, name, saved });
    }
    let active_layout = preferred
        .as_ref()
        .and_then(|id| old_to_new.get(id))
        .copied()
        .unwrap_or(layouts[0].id);
    let working = layouts
        .iter()
        .find(|layout| layout.id == active_layout)
        .expect("imported layout")
        .saved
        .clone();

    // History may contain destinations whose tab has since closed. Reuse its
    // imported identity/position on repeat visits; closed legacy positions
    // were not persisted separately, so use the default when unavailable.
    let mut history = Vec::new();
    let mut history_index = None;
    let mut remembered = HashMap::<(Id, Destination), (Id, Tab)>::new();
    let cursor = workspace["history"]["index"].as_i64().unwrap_or(-1);
    if let Some(entries) = workspace["history"]["entries"].as_array() {
        let start = entries.len().saturating_sub(MAX_HISTORY);
        for (index, entry) in entries.iter().enumerate().skip(start) {
            let Some(destination) = history_destination(entry) else {
                continue;
            };
            if !builder.destination_available(&destination) {
                continue;
            }
            let layout_id = if let Some(id) = entry["workspaceId"].as_str() {
                let Some(id) = old_to_new.get(id) else {
                    continue;
                };
                *id
            } else if destination == (Destination::Settings {}) {
                active_layout
            } else {
                continue;
            };
            let layout = layouts
                .iter()
                .find(|layout| layout.id == layout_id)
                .expect("imported layout");
            let (pane_id, tab) =
                if let Some((pane, tab)) = layout.saved.tree.find_destination(&destination) {
                    (pane, tab.clone())
                } else {
                    remembered
                        .entry((layout_id, destination.clone()))
                        .or_insert_with(|| {
                            (
                                layout.saved.focused_pane,
                                Tab {
                                    id: builder.allocate(),
                                    destination: destination.clone(),
                                    position: ViewPosition::default(),
                                },
                            )
                        })
                        .clone()
                };
            // Old sidebar history could accumulate duplicate adjacent entries.
            if !history.last().is_some_and(|visit: &Visit| {
                visit.layout_id == layout_id && visit.tab.destination == destination
            }) {
                history.push(Visit {
                    layout_id,
                    pane_id,
                    tab,
                });
            }
            if (index as i64) <= cursor {
                history_index = Some(history.len() - 1);
            }
        }
    }
    if history_index.is_none() && !history.is_empty() {
        history_index = Some(0);
    }
    // A very old workspace may have no history. Seed only the actual active
    // semantic destination; don't invent visits for all open tabs.
    let mut state = State {
        next_id: builder.next_id,
        active_layout,
        layouts,
        working,
        history,
        history_index,
        recently_closed: Vec::new(),
        presenter_sidebar: None,
    };
    if state.history.is_empty() {
        state.record_visit();
    }
    if state.validate().is_ok() {
        state
    } else {
        default_state()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn imports_named_nested_layouts_focus_positions_and_history_without_touching_source() {
        let legacy = json!({
            "layout": {
                "activeGroup": "outer",
                "grid": {"orientation": "HORIZONTAL", "root": {
                    "type":"leaf", "data":{"id":"outer","views":["work-a","work-b"],"activeView":"work-b"}
                }},
                "panels": {
                    "work-a":{"id":"work-a","contentComponent":"workspace","title":"Prep"},
                    "work-b":{"id":"work-b","contentComponent":"workspace","title":"Atlas"}
                }
            },
            "panels": {
                "work-a": {
                    "grid":{"orientation":"HORIZONTAL","root":{"type":"leaf","data":{
                        "id":"prep","views":["inventory","obsolete"] ,"activeView":"inventory"
                    }}},
                    "panels":{
                        "inventory":{"id":"inventory","contentComponent":"inventory","params":{"scrollTop":22}},
                        "obsolete":{"id":"obsolete","contentComponent":"sample","params":{"sampleSection":"Overview"}}
                    }
                },
                "work-b":{
                    "activeGroup":"map-group",
                    "grid":{"orientation":"HORIZONTAL","root":{"type":"branch","data":[
                        {"type":"leaf","size":300,"data":{"id":"npc-group","views":["npc","missing"],"activeView":"npc"}},
                        {"type":"branch","size":700,"data":[
                            {"type":"leaf","size":400,"data":{"id":"map-group","views":["map"],"activeView":"map"}},
                            {"type":"leaf","size":300,"data":{"id":"catalog-group","views":["items","prototype"],"activeView":"items"}}
                        ]}
                    ]}},
                    "panels":{
                        "npc":{"id":"npc","contentComponent":"character","title":"GM label","params":{"name":"npc-id","scrollTop":137}},
                        "missing":{"id":"missing","contentComponent":"character","params":{"name":"missing"}},
                        "map":{"id":"map","contentComponent":"map","params":{
                            "mapId":"map-id","camera":{"x":-0.2,"y":0.8,"zoom":2.5},
                            "previewLocationId":"loc-id","selectedPinId":"pin-id",
                            "collapsed":true,"inspectorWidth":410,"transientDrag":{"x":9}
                        }},
                        "items":{"id":"items","contentComponent":"items","params":{
                            "query":"compass","columnIds":["tier","weight","tier"],"sortKey":"tier",
                            "descending":true,"selectedItemId":"item-id","scrollTop":42
                        }},
                        "prototype":{"id":"prototype","contentComponent":"mapLibrary","params":{}},
                        "float":{"id":"float","contentComponent":"faction","params":{"factionId":"faction-id"}},
                        "unknown":{"id":"unknown","contentComponent":"future-widget","params":{"private":"keep in source"}}
                    },
                    "floatingGroups":[{"data":{"views":["float"]}}]
                }
            },
            "history":{"entries":[
                {"kind":"inventory","workspaceId":"work-a"},
                {"kind":"character","workspaceId":"work-b","characterId":"missing"},
                {"workspaceId":"work-b","name":"npc-id"},
                {"kind":"map","workspaceId":"work-b","mapId":"map-id"},
                {"kind":"items","workspaceId":"work-b"}
            ],"index":3},
            "nextId":30,
            "sidebarWidth":192,
            "collapsed":false
        });
        let before = legacy.clone();
        let available = |destination: &Destination| !matches!(destination, Destination::Record { record_id, .. } if record_id == "missing");
        let state = State::import_legacy(&legacy, false, 310.0, available);
        assert_eq!(legacy, before);
        state.validate().unwrap();
        assert_eq!(state.layouts.len(), 2);
        assert_eq!(state.layouts[0].name, "Prep");
        assert_eq!(state.layouts[1].name, "Atlas");
        assert_eq!(state.active_layout, state.layouts[1].id);
        assert!(!state.layout_dirty());
        assert_eq!(
            state.working.sidebar,
            Sidebar {
                open: false,
                width: 310.0
            }
        );
        let Node::Split {
            axis: Axis::Horizontal,
            ratio,
            first,
            second,
            ..
        } = &state.working.tree
        else {
            panic!("expected horizontal split");
        };
        assert!((ratio - 0.3).abs() < 1e-9);
        let Node::Pane { tabs, .. } = first.as_ref() else {
            panic!("expected NPC pane");
        };
        // The recognized floating record is retained as a normal tab.
        assert_eq!(tabs.len(), 2);
        assert_eq!(
            tabs[0].destination,
            record(RecordKind::Npc, Some("npc-id".into())).unwrap()
        );
        assert_eq!(tabs[0].position.scroll_y, 137.0);
        assert_eq!(
            tabs[1].destination,
            record(RecordKind::Faction, Some("faction-id".into())).unwrap()
        );
        let Node::Split {
            axis: Axis::Vertical,
            ratio,
            first,
            second,
            ..
        } = second.as_ref()
        else {
            panic!("expected nested vertical split");
        };
        assert!((ratio - 4.0 / 7.0).abs() < 1e-9);
        let Node::Pane { id, tabs, .. } = first.as_ref() else {
            panic!("expected map pane");
        };
        assert_eq!(state.working.focused_pane, *id);
        assert_eq!(
            tabs[0].position.camera,
            Some(Camera {
                x: -0.2,
                y: 0.8,
                zoom: 2.5
            })
        );
        assert_eq!(
            tabs[0].position.selected_record_id.as_deref(),
            Some("loc-id")
        );
        assert_eq!(tabs[0].position.selected_pin_id.as_deref(), Some("pin-id"));
        assert_eq!(
            tabs[0].position.inspector,
            Some(Inspector {
                open: false,
                width: 410.0
            })
        );
        let Node::Pane { tabs, .. } = second.as_ref() else {
            panic!("expected catalog pane");
        };
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].position.filter, "compass");
        assert_eq!(
            tabs[0].position.selected_record_id.as_deref(),
            Some("item-id")
        );
        assert_eq!(
            tabs[0].position.catalog,
            Some(CatalogPosition {
                column_ids: vec!["tier".into(), "weight".into()],
                sort_key: Some("tier".into()),
                descending: true
            })
        );
        assert_eq!(state.history.len(), 4);
        assert_eq!(state.history_index, Some(2));
        assert!(state.can_navigate(Direction::Back, &available));
        assert!(state.can_navigate(Direction::Forward, &available));
        assert!(state.recently_closed.is_empty());
        let serialized = serde_json::to_value(&state).unwrap();
        assert!(!serialized.to_string().contains("transientDrag"));
        assert!(!serialized.to_string().contains("keep in source"));
        let restored: State = serde_json::from_value(serialized).unwrap();
        assert_eq!(restored, state);
    }

    #[test]
    fn unavailable_and_malformed_panels_are_safe_and_closed_history_can_reopen() {
        let legacy = json!({
            "layout":{
                "grid":{"orientation":"VERTICAL","root":{"type":"leaf","data":{
                    "id":"outer","views":["a","b"],"activeView":"a"
                }}},
                "panels":{"a":{"title":" Same ","contentComponent":"workspace"},"b":{"title":"same","contentComponent":"workspace"}}
            },
            "panels":{
                "a":{
                    "grid":{"root":{"type":"leaf","data":{"id":"g","views":["map","invalid","duplicate"],"activeView":"invalid"}}},
                    "panels":{
                        "map":{"contentComponent":"map","params":{"mapId":"map-id","camera":{"x":0.5,"y":0.0,"zoom":-1},"scrollTop":-4}},
                        "invalid":{"contentComponent":"character","params":{"name":"gone"}},
                        "duplicate":{"contentComponent":"map","params":{"mapId":"map-id"}}
                    }
                },
                "b":{"grid":{"root":{"type":"branch","data":[]}},"panels":{}}
            },
            "history":{"entries":[
                {"kind":"map","workspaceId":"a","mapId":"map-id"},
                {"kind":"character","workspaceId":"a","characterId":"closed-valid"},
                {"kind":"character","workspaceId":"a","characterId":"gone"},
                {"kind":"section","section":"Items"}
            ],"index":3}
        });
        let available = |destination: &Destination| !matches!(destination, Destination::Record { record_id, .. } if record_id == "gone");
        let mut state = State::import_legacy(&legacy, true, 256.0, available);
        state.validate().unwrap();
        assert_eq!(state.layouts[0].name, "Same");
        assert_eq!(state.layouts[1].name, "same (2)");
        let tab = state.working.active_tab().unwrap();
        assert_eq!(
            tab.destination,
            record(RecordKind::Map, Some("map-id".into())).unwrap()
        );
        assert_eq!(tab.position, ViewPosition::default());
        assert_eq!(state.working.tree.tab_count(), 1);
        assert_eq!(state.history_index, Some(1));
        assert!(state
            .apply(
                Action::Navigate {
                    direction: Direction::Back,
                    disposition: None
                },
                available
            )
            .unwrap());
        assert_eq!(
            state.working.active_tab().unwrap().destination,
            record(RecordKind::Npc, Some("closed-valid".into())).unwrap()
        );
        assert_eq!(
            state.working.active_tab().unwrap().position,
            ViewPosition::default()
        );
        let fallback = State::import_legacy(&json!({"layout": null}), false, f64::NAN, available);
        fallback.validate().unwrap();
        assert_eq!(
            fallback.working.sidebar,
            Sidebar {
                open: false,
                width: 256.0
            }
        );
    }

    #[test]
    fn active_workspace_is_kept_when_legacy_layout_count_exceeds_cap() {
        let mut panels = serde_json::Map::new();
        let mut views = Vec::new();
        for index in 0..MAX_LAYOUTS + 5 {
            let id = format!("layout-{index}");
            views.push(id.clone());
            panels.insert(
                id,
                json!({"title": format!("Title {index}"), "contentComponent":"workspace"}),
            );
        }
        let legacy = json!({
            "layout": {
                "grid": {"root": {"type":"leaf","data":{"id":"outer","views":views,"activeView":format!("layout-{}", MAX_LAYOUTS + 4)}}},
                "panels":panels
            },
            "panels":{}
        });
        let state = State::import_legacy(&legacy, true, 256.0, |_| true);
        state.validate().unwrap();
        assert_eq!(state.layouts.len(), MAX_LAYOUTS);
        assert_eq!(
            state.layout(state.active_layout).unwrap().name,
            format!("Title {}", MAX_LAYOUTS + 4)
        );
    }

    #[test]
    fn detached_active_group_keeps_its_active_view_when_flattened() {
        for placement in ["floatingGroups", "popoutGroups", "edgeGroups"] {
            let mut inner = json!({
                "activeGroup":"detached",
                "grid":{"root":{"type":"leaf","data":{"id":"docked","views":["map"],"activeView":"map"}}},
                "panels":{
                    "map":{"contentComponent":"map","params":{"mapId":"map-id"}},
                    "npc":{"contentComponent":"character","params":{"name":"npc-id","scrollTop":67}},
                    "item":{"contentComponent":"item","params":{"itemId":"item-id"}}
                }
            });
            let group = json!({"id":"detached","views":["item","npc"],"activeView":"npc"});
            match placement {
                "floatingGroups" => inner[placement] = json!([{"data":group}]),
                "popoutGroups" => {
                    inner[placement] = json!([{"grid":{"root":{
                        "type":"branch","data":[{"type":"leaf","data":group}]
                    }}}])
                }
                _ => inner[placement] = json!({"right":{"group":group,"size":300}}),
            }
            let legacy = json!({
                "layout":{"grid":{"root":{"type":"leaf","data":{"id":"outer","views":["a"]}}},
                    "panels":{"a":{"contentComponent":"workspace","title":"Main"}}},
                "panels":{"a":inner}
            });
            let state = State::import_legacy(&legacy, true, 256.0, |_| true);
            state.validate().unwrap();
            let active = state.working.active_tab().unwrap();
            assert_eq!(
                active.destination,
                record(RecordKind::Npc, Some("npc-id".into())).unwrap()
            );
            assert_eq!(active.position.scroll_y, 67.0);
            assert_eq!(state.working.tree.tab_count(), 3);
        }
    }
}
