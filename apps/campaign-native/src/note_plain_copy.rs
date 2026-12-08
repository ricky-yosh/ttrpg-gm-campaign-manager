//! Bounded, read-only canonical root paragraph copy projection. Raw Plate JSON
//! remains authoritative. A barrier is never flattened through or skipped
//! inside a selectable run.

use crate::rich_note_structure::canonical_paragraph_leaves;
use crate::rich_notes::RichNoteDocument;
use std::{cell::Cell, rc::Rc};

const MAX_ROOTS: usize = 4096;
const MAX_PARAGRAPH_BYTES: usize = 16 * 1024;
const MAX_RUN_BYTES: usize = 64 * 1024;
const MAX_RUN_PARAGRAPHS: usize = 128;
const MAX_COPY_BYTES: usize = 256 * 1024;
const MAX_COPY_PARAGRAPHS: usize = 512;
const MAX_SECTIONS: usize = 512;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub start: usize,
    pub paragraphs: Vec<String>,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Section {
    Run(Rc<Run>),
    Barrier { start: usize, count: usize },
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

fn barrier(sections: &mut Vec<Section>, start: usize, count: usize) {
    if let Some(Section::Barrier {
        start: previous,
        count: previous_count,
    }) = sections.last_mut()
        && *previous + *previous_count == start
    {
        *previous_count += count;
    } else {
        sections.push(Section::Barrier { start, count });
    }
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
    let mut run = Vec::new();
    let mut run_start = 0;
    let mut run_count = 0;
    let mut run_bytes = 0usize;
    let mut oversized = false;
    let (mut total_bytes, mut total_paragraphs) = (0usize, 0usize);
    let finish = |sections: &mut Vec<Section>,
                  run: &mut Vec<String>,
                  start: usize,
                  count: usize,
                  bytes: usize,
                  oversized: bool,
                  total_bytes: &mut usize,
                  total_paragraphs: &mut usize| {
        if count == 0 {
            return;
        }
        if oversized {
            barrier(sections, start, count);
            run.clear();
        } else {
            *total_bytes += bytes;
            *total_paragraphs += count;
            sections.push(Section::Run(Rc::new(Run {
                start,
                paragraphs: std::mem::take(run),
            })));
        }
    };
    for (index, raw) in roots.iter().enumerate() {
        if let Some(paragraph) = paragraph(raw) {
            if run_count == 0 {
                run_start = index;
            }
            run_count += 1;
            run_bytes = run_bytes.saturating_add(paragraph.len()).saturating_add(1);
            oversized |= run_count > MAX_RUN_PARAGRAPHS || run_bytes > MAX_RUN_BYTES;
            if oversized {
                run.clear();
            } else {
                run.push(paragraph);
            }
        } else {
            finish(
                &mut sections,
                &mut run,
                run_start,
                run_count,
                run_bytes,
                oversized,
                &mut total_bytes,
                &mut total_paragraphs,
            );
            run_count = 0;
            run_bytes = 0;
            oversized = false;
            barrier(&mut sections, index, 1);
        }
        if sections.len() > MAX_SECTIONS
            || total_bytes > MAX_COPY_BYTES
            || total_paragraphs > MAX_COPY_PARAGRAPHS
        {
            return Err("Note exceeds the bounded copy view. Use individual text fields.".into());
        }
    }
    finish(
        &mut sections,
        &mut run,
        run_start,
        run_count,
        run_bytes,
        oversized,
        &mut total_bytes,
        &mut total_paragraphs,
    );
    if sections.len() > MAX_SECTIONS
        || total_bytes > MAX_COPY_BYTES
        || total_paragraphs > MAX_COPY_PARAGRAPHS
    {
        return Err("Note exceeds the bounded copy view. Use individual text fields.".into());
    }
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
                    start: 0,
                    paragraphs: vec!["α beta".into(), "line\ninside\ttext".into()]
                })),
                Section::Barrier { start: 2, count: 1 },
                Section::Run(Rc::new(Run {
                    start: 3,
                    paragraphs: vec!["second run".into()]
                })),
                Section::Barrier { start: 4, count: 4 },
                Section::Run(Rc::new(Run {
                    start: 8,
                    paragraphs: vec!["final paragraph".into()]
                }))
            ]
        );
        assert_eq!(document.as_value(), &original);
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
                    start: 0,
                    count: MAX_RUN_PARAGRAPHS + 2
                },
                Section::Run(Rc::new(Run {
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
}
