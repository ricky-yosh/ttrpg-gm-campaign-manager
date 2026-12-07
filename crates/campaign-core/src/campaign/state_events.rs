//! Bounded per-host semantic state journal. No payloads, disk writes or push.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const CAPACITY: usize = 256;
const MAX_PAGE: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RevisionVector {
    pub campaign_revision: u64,
    pub workspace_revision: u64,
    pub presentation_revision: u64,
    pub active: bool,
    pub dirty: bool,
    pub saved: bool,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Cursor {
    #[schemars(
        length(min = 36, max = 36),
        regex(pattern = r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")
    )]
    host_epoch: String,
    sequence: u64,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Baseline {
    cursor: Cursor,
    state: RevisionVector,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct EventsInput {
    #[schemars(
        length(min = 36, max = 36),
        regex(pattern = r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")
    )]
    host_epoch: String,
    after_sequence: u64,
    #[schemars(range(min = 1, max = 128))]
    limit: usize,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Event {
    sequence: u64,
    state: RevisionVector,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct EventPage {
    baseline: Baseline,
    oldest_sequence: Option<u64>,
    next_cursor: Option<Cursor>,
    resnapshot_required: bool,
    #[schemars(length(max = 128))]
    events: Vec<Event>,
}

pub(super) struct Journal {
    epoch: String,
    sequence: u64,
    retained: VecDeque<Event>,
}

impl Default for Journal {
    fn default() -> Self {
        Self {
            epoch: uuid::Uuid::new_v4().to_string(),
            sequence: 0,
            retained: VecDeque::with_capacity(CAPACITY),
        }
    }
}

impl Journal {
    pub fn observe(&mut self, before: RevisionVector, after: RevisionVector) {
        if before == after {
            return;
        }
        // Rolling the epoch is fail-closed for old cursors even at exhaustion.
        if self.sequence == u64::MAX {
            *self = Self::default();
        }
        self.sequence += 1;
        if self.retained.len() == CAPACITY {
            self.retained.pop_front();
        }
        self.retained.push_back(Event {
            sequence: self.sequence,
            state: after,
        });
    }

    pub fn epoch(&self) -> &str {
        &self.epoch
    }

    fn cursor(&self, sequence: u64) -> Cursor {
        Cursor {
            host_epoch: self.epoch.clone(),
            sequence,
        }
    }

    pub fn baseline(&self, state: RevisionVector) -> Baseline {
        Baseline {
            cursor: self.cursor(self.sequence),
            state,
        }
    }

    pub fn events(
        &self,
        input: EventsInput,
        state: RevisionVector,
    ) -> Result<EventPage, &'static str> {
        if input.limit == 0 || input.limit > MAX_PAGE {
            return Err("Event limit must be between 1 and 128.");
        }
        // Accept only canonical host epoch strings. An unknown valid epoch is
        // a gap, not a malformed request.
        if uuid::Uuid::parse_str(&input.host_epoch)
            .ok()
            .is_none_or(|id| id.to_string() != input.host_epoch)
        {
            return Err("Expected a canonical host epoch UUID.");
        }
        let oldest = self.retained.front().map(|event| event.sequence);
        let gap = input.host_epoch != self.epoch
            || input.after_sequence > self.sequence
            || oldest.is_some_and(|oldest| input.after_sequence < oldest - 1);
        let events: Vec<_> = if gap {
            Vec::new()
        } else {
            self.retained
                .iter()
                .filter(|event| event.sequence > input.after_sequence)
                .take(input.limit)
                .cloned()
                .collect()
        };
        let next = if gap {
            self.sequence
        } else {
            events.last().map_or(input.after_sequence, |e| e.sequence)
        };
        Ok(EventPage {
            baseline: self.baseline(state),
            oldest_sequence: oldest,
            next_cursor: (!gap).then(|| self.cursor(next)),
            resnapshot_required: gap,
            events,
        })
    }
}
