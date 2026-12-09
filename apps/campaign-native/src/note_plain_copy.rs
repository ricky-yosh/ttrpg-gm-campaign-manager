//! Bounded, read-only canonical root/recognized-column paragraph projection. Raw Plate JSON
//! remains authoritative. A barrier is never flattened through or skipped
//! inside a selectable run.

use crate::rich_note_structure::canonical_paragraph_leaves;
use crate::rich_notes::RichNoteDocument;
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

const MAX_ROOTS: usize = 4096;
const MAX_COPY_NODES: usize = 8192;
const MAX_PARAGRAPH_BYTES: usize = 16 * 1024;
const MAX_RUN_BYTES: usize = 64 * 1024;
const MAX_RUN_PARAGRAPHS: usize = 128;
const MAX_COPY_BYTES: usize = 256 * 1024;
const MAX_COPY_PARAGRAPHS: usize = 512;
const MAX_SECTIONS: usize = 512;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub parent: Vec<usize>,
    pub start: usize,
    pub paragraphs: Vec<String>,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Section {
    Run(Rc<Run>),
    Barrier {
        parent: Vec<usize>,
        start: usize,
        count: usize,
    },
}

fn paragraph(value: &serde_json::Value) -> Option<String> {
    let leaves = canonical_paragraph_leaves(value)?;
    let mut result = String::new();
    for leaf in leaves {
        let s = leaf.get("text")?.as_str()?;
        if s.len() > MAX_PARAGRAPH_BYTES.saturating_sub(result.len())
            || s.chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
        {
            return None;
        }
        result.push_str(s);
    }
    // Empty/whitespace-only nodes have ambiguous caret/selection endpoints
    // in the native selectable text backend. Never silently collapse them.
    (!result.trim().is_empty()).then_some(result)
}

fn barrier(sections: &mut Vec<Section>, parent: &[usize], start: usize, count: usize) {
    if let Some(Section::Barrier {
        parent: previous_parent,
        start: previous,
        count: previous_count,
    }) = sections.last_mut()
        && previous_parent.as_slice() == parent
        && *previous + *previous_count == start
    {
        *previous_count += count;
    } else {
        sections.push(Section::Barrier {
            parent: parent.to_vec(),
            start,
            count,
        });
    }
}

fn project_siblings(
    roots: &[serde_json::Value],
    parent: &[usize],
    sections: &mut Vec<Section>,
    totals: &mut (usize, usize),
) -> Result<(), String> {
    let mut run = Vec::new();
    let mut run_start = 0;
    let mut run_count = 0;
    let mut run_bytes = 0usize;
    let mut oversized = false;
    let finish = |sections: &mut Vec<Section>,
                  run: &mut Vec<String>,
                  start: usize,
                  count: usize,
                  bytes: usize,
                  oversized: bool,
                  totals: &mut (usize, usize),
                  parent: &[usize]| {
        if count == 0 {
            return;
        }
        if oversized {
            barrier(sections, parent, start, count);
            run.clear();
        } else {
            totals.0 += bytes;
            totals.1 += count;
            sections.push(Section::Run(Rc::new(Run {
                parent: parent.to_vec(),
                start,
                paragraphs: std::mem::take(run),
            })));
        }
    };
    for (index, raw) in roots.iter().enumerate() {
        if let Some(value) = paragraph(raw) {
            if run_count == 0 {
                run_start = index;
            }
            run_count += 1;
            run_bytes = run_bytes.saturating_add(value.len()).saturating_add(1);
            oversized |= run_count > MAX_RUN_PARAGRAPHS || run_bytes > MAX_RUN_BYTES;
            if oversized {
                run.clear();
            } else {
                run.push(value);
            }
        } else {
            finish(
                sections, &mut run, run_start, run_count, run_bytes, oversized, totals, parent,
            );
            run_count = 0;
            run_bytes = 0;
            oversized = false;
            barrier(sections, parent, index, 1);
        }
        if sections.len() > MAX_SECTIONS
            || totals.0 > MAX_COPY_BYTES
            || totals.1 > MAX_COPY_PARAGRAPHS
        {
            return Err("Note exceeds the bounded copy view. Use individual text fields.".into());
        }
    }
    finish(
        sections, &mut run, run_start, run_count, run_bytes, oversized, totals, parent,
    );
    if sections.len() > MAX_SECTIONS || totals.0 > MAX_COPY_BYTES || totals.1 > MAX_COPY_PARAGRAPHS
    {
        return Err("Note exceeds the bounded copy view. Use individual text fields.".into());
    }
    Ok(())
}

pub(crate) fn project(doc: &RichNoteDocument) -> Result<Vec<Section>, String> {
    let roots = doc
        .as_value()
        .as_array()
        .ok_or("Private note unavailable.")?;
    if roots.len() > MAX_ROOTS {
        return Err("Note exceeds the bounded copy view. Use individual text fields.".into());
    }
    let mut sections = Vec::new();
    let mut totals = (0usize, 0usize);
    project_siblings(roots, &[], &mut sections, &mut totals)?;
    // One direct and one nested recognized column level are admitted. A
    // selected run always belongs to one exact sibling container.
    let mut visited = roots.len();
    for (group_index, group) in roots.iter().enumerate() {
        if group.get("text").is_some()
            || !matches!(
                group.get("type").and_then(serde_json::Value::as_str),
                Some("column_group" | "columnGroup")
            )
        {
            continue;
        }
        let Some(columns) = group.get("children").and_then(serde_json::Value::as_array) else {
            continue;
        };
        visited = visited
            .checked_add(columns.len())
            .ok_or("Note exceeds the bounded copy view.")?;
        if visited > MAX_COPY_NODES {
            return Err("Note exceeds the bounded copy view. Use individual text fields.".into());
        }
        for (column_index, column) in columns.iter().enumerate() {
            if column.get("type").and_then(serde_json::Value::as_str) != Some("column")
                || column.get("text").is_some()
                || column
                    .get("children")
                    .and_then(serde_json::Value::as_array)
                    .is_none_or(Vec::is_empty)
            {
                continue;
            }
            let parent = [group_index, column_index];
            let siblings = crate::rich_note_structure::continuous_block_siblings(doc, &parent)?;
            visited = visited
                .checked_add(siblings.len())
                .ok_or("Note exceeds the bounded copy view.")?;
            if visited > MAX_COPY_NODES {
                return Err(
                    "Note exceeds the bounded copy view. Use individual text fields.".into(),
                );
            }
            project_siblings(siblings, &parent, &mut sections, &mut totals)?;

            // Admit exactly one additional recognized column group inside a
            // direct column. Deeper groups remain opaque barriers in this
            // view; every run retains its full path and independent boundary.
            for (nested_index, nested_group) in siblings.iter().enumerate() {
                if nested_group.get("text").is_some()
                    || !matches!(
                        nested_group.get("type").and_then(serde_json::Value::as_str),
                        Some("column_group" | "columnGroup")
                    )
                {
                    continue;
                }
                let Some(nested_columns) = nested_group
                    .get("children")
                    .and_then(serde_json::Value::as_array)
                else {
                    continue;
                };
                visited = visited
                    .checked_add(nested_columns.len())
                    .ok_or("Note exceeds the bounded copy view.")?;
                if visited > MAX_COPY_NODES {
                    return Err(
                        "Note exceeds the bounded copy view. Use individual text fields.".into(),
                    );
                }
                for (inner_column_index, inner_column) in nested_columns.iter().enumerate() {
                    if inner_column.get("type").and_then(serde_json::Value::as_str)
                        != Some("column")
                        || inner_column.get("text").is_some()
                        || inner_column
                            .get("children")
                            .and_then(serde_json::Value::as_array)
                            .is_none_or(Vec::is_empty)
                    {
                        continue;
                    }
                    let nested_parent =
                        [group_index, column_index, nested_index, inner_column_index];
                    let nested_siblings =
                        crate::rich_note_structure::continuous_block_siblings(doc, &nested_parent)?;
                    visited = visited
                        .checked_add(nested_siblings.len())
                        .ok_or("Note exceeds the bounded copy view.")?;
                    if visited > MAX_COPY_NODES {
                        return Err(
                            "Note exceeds the bounded copy view. Use individual text fields."
                                .into(),
                        );
                    }
                    project_siblings(nested_siblings, &nested_parent, &mut sections, &mut totals)?;
                }
            }
        }
    }
    // Split root barriers around groups with projected descendants, including
    // groups whose only projected content is one nested level down. Split
    // direct-column barriers around nested groups for the same reason: merged
    // opaque intervals must retain their exact position around nested runs.
    let groups: BTreeSet<_> = sections
        .iter()
        .filter_map(|section| {
            let parent = match section {
                Section::Run(run) => &run.parent,
                Section::Barrier { parent, .. } => parent,
            };
            matches!(parent.len(), 2 | 4).then(|| parent[0])
        })
        .collect();
    let nested_groups: BTreeMap<_, BTreeSet<_>> = sections
        .iter()
        .filter_map(|section| {
            let parent = match section {
                Section::Run(run) => &run.parent,
                Section::Barrier { parent, .. } => parent,
            };
            (parent.len() == 4).then(|| ((parent[0], parent[1]), parent[2]))
        })
        .fold(BTreeMap::new(), |mut map, (container, group)| {
            map.entry(container).or_default().insert(group);
            map
        });
    let mut ordered = Vec::with_capacity(sections.len());
    for section in sections {
        match section {
            Section::Barrier {
                parent,
                start,
                count,
            } if parent.is_empty() => {
                let end = start + count;
                let mut cursor = start;
                for &group in groups.range(start..end) {
                    if cursor < group {
                        ordered.push(Section::Barrier {
                            parent: vec![],
                            start: cursor,
                            count: group - cursor,
                        });
                    }
                    ordered.push(Section::Barrier {
                        parent: vec![],
                        start: group,
                        count: 1,
                    });
                    cursor = group + 1;
                }
                if cursor < end {
                    ordered.push(Section::Barrier {
                        parent: vec![],
                        start: cursor,
                        count: end - cursor,
                    });
                }
            }
            Section::Barrier {
                parent,
                start,
                count,
            } if parent.len() == 2 => {
                let end = start + count;
                let mut cursor = start;
                if let Some(groups) = nested_groups.get(&(parent[0], parent[1])) {
                    for &group in groups.range(start..end) {
                        if cursor < group {
                            ordered.push(Section::Barrier {
                                parent: parent.clone(),
                                start: cursor,
                                count: group - cursor,
                            });
                        }
                        ordered.push(Section::Barrier {
                            parent: parent.clone(),
                            start: group,
                            count: 1,
                        });
                        cursor = group + 1;
                    }
                }
                if cursor < end {
                    ordered.push(Section::Barrier {
                        parent,
                        start: cursor,
                        count: end - cursor,
                    });
                }
            }
            other => ordered.push(other),
        }
    }
    let mut sections = ordered;
    if sections.len() > MAX_SECTIONS {
        return Err("Note exceeds the bounded copy view. Use individual text fields.".into());
    }
    // The root shell occupies the group's actual document position. Place its
    // independent child-column runs immediately after that barrier and before
    // later root blocks; never flatten or reorder runs across containers.
    sections.sort_by_key(|section| match section {
        Section::Run(run) if run.parent.len() == 4 => (
            run.parent[0],
            1usize,
            run.parent[1],
            run.parent[2],
            1usize,
            run.parent[3],
            run.start,
        ),
        Section::Barrier { parent, start, .. } if parent.len() == 4 => (
            parent[0], 1usize, parent[1], parent[2], 1usize, parent[3], *start,
        ),
        Section::Run(run) if run.parent.len() == 2 => (
            run.parent[0],
            1usize,
            run.parent[1],
            run.start,
            0usize,
            0usize,
            0usize,
        ),
        Section::Barrier { parent, start, .. } if parent.len() == 2 => {
            (parent[0], 1usize, parent[1], *start, 0usize, 0usize, 0usize)
        }
        Section::Run(run) => (run.start, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize),
        Section::Barrier { start, .. } => (*start, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize),
    });
    if !sections.iter().any(|s| matches!(s, Section::Run(_))) {
        return Err(
            "No bounded canonical paragraphs available for copy. Original note retained.".into(),
        );
    }
    Ok(sections)
}

/// State-owned authority shared by old rendered providers. Invalidation
/// is synchronous even when a modal opens and closes before the next poll.
#[derive(Clone, Debug, Default)]
pub(crate) struct AuthorityEpoch(Rc<Cell<u64>>);
impl AuthorityEpoch {
    pub(crate) fn issue(&self) -> Authority {
        Authority {
            epoch: self.0.get(),
            source: self.0.clone(),
        }
    }
    pub(crate) fn revoke(&self) {
        self.0.set(self.0.get().wrapping_add(1));
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Authority {
    epoch: u64,
    source: Rc<Cell<u64>>,
}
impl Authority {
    pub(crate) fn current(&self) -> bool {
        self.source.get() == self.epoch
    }
}
impl PartialEq for Authority {
    fn eq(&self, other: &Self) -> bool {
        self.epoch == other.epoch && Rc::ptr_eq(&self.source, &other.source)
    }
}
impl Eq for Authority {}

/// Release old providers synchronously when their exact mode/mount goes away.
/// Returning Some(empty) for a stale or malformed callback prevents Rune's
/// implicit drawn-text/HTML fallback. The valid mode copies only literal text.
pub(crate) struct Projection {
    pub sections: Vec<Section>,
    live: Rc<Cell<bool>>,
}
impl Projection {
    pub(crate) fn new(doc: &RichNoteDocument) -> Result<Self, String> {
        Ok(Self {
            sections: project(doc)?,
            live: Rc::new(Cell::new(true)),
        })
    }
    pub(crate) fn lease(&self) -> Rc<Cell<bool>> {
        self.live.clone()
    }
}
impl Drop for Projection {
    fn drop(&mut self) {
        self.live.set(false);
    }
}

impl Run {
    pub(crate) fn copy(
        &self,
        live: &Cell<bool>,
        keys: &[String],
        selection: &rune::TextSelection,
    ) -> String {
        if !live.get()
            || selection.truncated()
            || keys.len() != self.paragraphs.len()
            || selection.texts().len() != self.paragraphs.len()
        {
            return String::new();
        }
        let mut selected = Vec::new();
        for (index, (piece, (key, paragraph))) in selection
            .texts()
            .iter()
            .zip(keys.iter().zip(&self.paragraphs))
            .enumerate()
        {
            if piece.key() != Some(key.as_str()) || piece.len() != paragraph.len() {
                return String::new();
            }
            let range = piece.range();
            let Some(exact) = paragraph.get(range.clone()) else {
                return String::new();
            };
            if exact != piece.text() {
                return String::new();
            }
            if !range.is_empty() {
                selected.push((index, range, exact));
            }
        }
        let mut out = String::new();
        for (at, (index, range, exact)) in selected.iter().enumerate() {
            if at > 0 {
                let (previous, previous_range, _) = &selected[at - 1];
                if *index != previous + 1
                    || previous_range.end != self.paragraphs[*previous].len()
                    || range.start != 0
                {
                    return String::new();
                }
                out.push('\n');
            }
            out.push_str(exact);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn doc(value: serde_json::Value) -> RichNoteDocument {
        RichNoteDocument::from_value(value).unwrap()
    }

    #[test]
    fn canonical_marks_join_leaves_and_opaque_or_empty_blocks_are_barriers() {
        let original = json!([
            {"type":"p","children":[{"text":"α","bold":true},{"text":" beta","italic":false}]},
            {"type":"p","children":[{"text":"line\ninside\ttext","code":true}]},
            {"type":"p","children":[{"text":"DO NOT COPY","futureMark":true}]},
            {"type":"p","children":[{"text":"second run"}]},
            {"type":"p","children":[{"text":""}]},
            {"type":"p","future":null,"children":[{"text":"UNKNOWN METADATA"}]},
            {"type":"p","children":[{"type":"a","url":"file:///private","children":[{"text":"LINK"}]}]},
            {"type":"img","children":[{"text":""}],"caption":[{"text":"CAPTION"}]},
            {"type":"p","children":[{"text":"final"},{"text":" paragraph","underline":true}]}
        ]);
        let document = doc(original.clone());
        assert_eq!(
            project(&document).unwrap(),
            vec![
                Section::Run(Rc::new(Run {
                    parent: vec![],
                    start: 0,
                    paragraphs: vec!["α beta".into(), "line\ninside\ttext".into()]
                })),
                Section::Barrier {
                    parent: vec![],
                    start: 2,
                    count: 1
                },
                Section::Run(Rc::new(Run {
                    parent: vec![],
                    start: 3,
                    paragraphs: vec!["second run".into()]
                })),
                Section::Barrier {
                    parent: vec![],
                    start: 4,
                    count: 4
                },
                Section::Run(Rc::new(Run {
                    parent: vec![],
                    start: 8,
                    paragraphs: vec!["final paragraph".into()]
                }))
            ]
        );
        assert_eq!(document.as_value(), &original);
    }

    #[test]
    fn one_nested_column_level_projects_exact_runs_and_preserves_barriers() {
        let raw = json!([
            {"type":"p","children":[{"text":"root before"}]},
            {"type":"column_group","outer":{"retain":true},"children":[
                {"type":"column","width":"42%","outerColumn":"left","children":[
                    {"type":"p","children":[{"text":"outer left before"}]},
                    {"type":"columnGroup","inner":{"retain":[null,1]},"children":[
                        {"type":"column","width":"35%","innerColumn":"left","children":[
                            {"type":"p","children":[{"text":"nested left one"}]},
                            {"type":"p","children":[{"text":"nested left two"}]},
                            {"type":"futureBlock","children":[{"text":"never expose barrier"}],"future":true},
                            {"type":"p","children":[{"text":"nested after barrier"}]},
                            {"type":"column_group","children":[{"type":"column","children":[{"type":"p","children":[{"text":"too deep"}]}]}]}
                        ]},
                        {"type":"column","width":"65%","innerColumn":"right","children":[
                            {"type":"p","children":[{"text":"nested right sentinel"}]}
                        ]}
                    ]},
                    {"type":"p","children":[{"text":"outer left after"}]}
                ]},
                {"type":"column","width":"58%","children":[
                    {"type":"p","children":[{"text":"outer right sentinel"}]}
                ]}
            ]},
            {"type":"p","children":[{"text":"root after"}]}
        ]);
        let document = doc(raw.clone());
        assert_eq!(
            project(&document).unwrap(),
            vec![
                Section::Run(Rc::new(Run {
                    parent: vec![],
                    start: 0,
                    paragraphs: vec!["root before".into()]
                })),
                Section::Barrier {
                    parent: vec![],
                    start: 1,
                    count: 1
                },
                Section::Run(Rc::new(Run {
                    parent: vec![1, 0],
                    start: 0,
                    paragraphs: vec!["outer left before".into()]
                })),
                Section::Barrier {
                    parent: vec![1, 0],
                    start: 1,
                    count: 1
                },
                Section::Run(Rc::new(Run {
                    parent: vec![1, 0, 1, 0],
                    start: 0,
                    paragraphs: vec!["nested left one".into(), "nested left two".into()]
                })),
                Section::Barrier {
                    parent: vec![1, 0, 1, 0],
                    start: 2,
                    count: 1
                },
                Section::Run(Rc::new(Run {
                    parent: vec![1, 0, 1, 0],
                    start: 3,
                    paragraphs: vec!["nested after barrier".into()]
                })),
                Section::Barrier {
                    parent: vec![1, 0, 1, 0],
                    start: 4,
                    count: 1
                },
                Section::Run(Rc::new(Run {
                    parent: vec![1, 0, 1, 1],
                    start: 0,
                    paragraphs: vec!["nested right sentinel".into()]
                })),
                Section::Run(Rc::new(Run {
                    parent: vec![1, 0],
                    start: 2,
                    paragraphs: vec!["outer left after".into()]
                })),
                Section::Run(Rc::new(Run {
                    parent: vec![1, 1],
                    start: 0,
                    paragraphs: vec!["outer right sentinel".into()]
                })),
                Section::Run(Rc::new(Run {
                    parent: vec![],
                    start: 2,
                    paragraphs: vec!["root after".into()]
                })),
            ]
        );
        assert_eq!(document.as_value(), &raw);
    }

    #[test]
    fn nested_only_descendants_split_adjacent_opaque_intervals_in_order() {
        let raw = json!([
            {"type":"column_group","children":[
                {"type":"column","children":[
                    {"type":"opaqueBefore","secret":"keep-before"},
                    {"type":"column_group","meta":{"keep":true},"children":[
                        {"type":"column","children":[
                            {"type":"p","children":[{"text":"nested only"}]}
                        ]}
                    ]},
                    {"type":"opaqueAfter","secret":"keep-after"}
                ]},
                {"type":"column","children":[{"type":"p","children":[{"text":"other column"}]}]}
            ]}
        ]);
        let document = doc(raw.clone());
        assert_eq!(
            project(&document).unwrap(),
            vec![
                Section::Barrier {
                    parent: vec![],
                    start: 0,
                    count: 1
                },
                Section::Barrier {
                    parent: vec![0, 0],
                    start: 0,
                    count: 1
                },
                Section::Barrier {
                    parent: vec![0, 0],
                    start: 1,
                    count: 1
                },
                Section::Run(Rc::new(Run {
                    parent: vec![0, 0, 1, 0],
                    start: 0,
                    paragraphs: vec!["nested only".into()],
                })),
                Section::Barrier {
                    parent: vec![0, 0],
                    start: 2,
                    count: 1
                },
                Section::Run(Rc::new(Run {
                    parent: vec![0, 1],
                    start: 0,
                    paragraphs: vec!["other column".into()],
                })),
            ]
        );
        assert_eq!(document.as_value(), &raw);
    }

    #[test]
    fn oversized_contiguous_run_refuses_without_truncating_or_crossing() {
        let mut roots =
            vec![json!({"type":"p","children":[{"text":"small"}]}); MAX_RUN_PARAGRAPHS + 1];
        roots.push(json!({"type":"opaque","children":[{"text":"secret"}]}));
        roots.push(json!({"type":"p","children":[{"text":"safe"}]}));
        let document = doc(json!(roots));
        assert_eq!(
            project(&document).unwrap(),
            vec![
                Section::Barrier {
                    parent: vec![],
                    start: 0,
                    count: MAX_RUN_PARAGRAPHS + 2
                },
                Section::Run(Rc::new(Run {
                    parent: vec![],
                    start: MAX_RUN_PARAGRAPHS + 2,
                    paragraphs: vec!["safe".into()]
                }))
            ]
        );
        let oversized =
            doc(json!([{"type":"p","children":[{"text":"x".repeat(MAX_PARAGRAPH_BYTES+1)}]}]));
        assert!(project(&oversized).is_err());
        let only_controls = doc(json!([{"type":"p","children":[{"text":"alpha\u{0}beta"}]}]));
        assert!(project(&only_controls).is_err());
    }

    #[test]
    fn recognized_columns_project_independent_runs_and_leave_unknown_nodes_as_barriers() {
        let raw = json!([
            {"type":"p","children":[{"text":"root"}]},
            {"type":"column_group","future":{"keep":true},"children":[
                {"type":"column","width":"40%","children":[
                    {"type":"p","children":[{"text":"left α"}]},
                    {"type":"p","children":[{"text":"left β"}]},
                    {"type":"futureBlock","children":[{"text":"opaque"}]},
                    {"type":"p","children":[{"text":"left after"}]}
                ]},
                {"type":"column","width":"60%","children":[
                    {"type":"p","children":[{"text":"right sentinel"}]}
                ]}
            ]},
            {"type":"futureGroup","children":[{"type":"column_group","children":[
                {"type":"column","children":[{"type":"p","children":[{"text":"never expose"}]}]}
            ]}]},
            {"type":"ul","children":[{"type":"li","children":[{"type":"lic","children":[{"text":"never expose list"}]}]}]},
            {"type":"p","children":[{"text":"root after columns"}]}
        ]);
        let document = doc(raw.clone());
        assert_eq!(
            project(&document).unwrap(),
            vec![
                Section::Run(Rc::new(Run {
                    parent: vec![],
                    start: 0,
                    paragraphs: vec!["root".into()]
                })),
                Section::Barrier {
                    parent: vec![],
                    start: 1,
                    count: 1
                },
                Section::Run(Rc::new(Run {
                    parent: vec![1, 0],
                    start: 0,
                    paragraphs: vec!["left α".into(), "left β".into()]
                })),
                Section::Barrier {
                    parent: vec![1, 0],
                    start: 2,
                    count: 1
                },
                Section::Run(Rc::new(Run {
                    parent: vec![1, 0],
                    start: 3,
                    paragraphs: vec!["left after".into()]
                })),
                Section::Run(Rc::new(Run {
                    parent: vec![1, 1],
                    start: 0,
                    paragraphs: vec!["right sentinel".into()]
                })),
                Section::Barrier {
                    parent: vec![],
                    start: 2,
                    count: 2
                },
                Section::Run(Rc::new(Run {
                    parent: vec![],
                    start: 4,
                    paragraphs: vec!["root after columns".into()]
                })),
            ]
        );
        assert!(document.as_value() == &raw);
        assert!(
            !project(&document)
                .unwrap()
                .iter()
                .any(|section| matches!(section,
            Section::Run(run) if run.paragraphs.iter().any(|p| p.contains("never expose"))))
        );
    }
}
