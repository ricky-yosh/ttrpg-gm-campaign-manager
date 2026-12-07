//! Native-only scheduling for the compact guarded Presenter heartbeat.
//!
//! The UI owns this scheduler; the existing serial host worker owns RPC.
//! Heartbeat updates only GM elapsed metadata, never player frames, caches,
//! hints, selection, drafts, or playback. A lost/malformed acknowledgment is
//! uncertain and must follow the application's normal fail-closed policy.

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

const CADENCE: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Guard {
    pub host_generation: u64,
    pub campaign_id: String,
    pub presentation_revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Request {
    pub campaign_id: String,
    pub expected_presentation_revision: u64,
}

impl Request {
    pub(crate) const METHOD: &'static str = "presentation.heartbeat";
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Ack {
    pub campaign_id: String,
    pub presentation_revision: u64,
    pub checkpointed: bool,
    pub elapsed_ms: u64,
}

/// Local ticket, independent of the worker's own serialized-operation ticket.
/// The caller retains both guards and must reject stale worker completions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Attempt {
    id: u64,
    guard: Guard,
    elapsed_floor: u64,
}

impl Attempt {
    pub(crate) fn request(&self) -> Request {
        Request {
            campaign_id: self.guard.campaign_id.clone(),
            expected_presentation_revision: self.guard.presentation_revision,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Accepted {
    Stale,
    Elapsed { elapsed_ms: u64, checkpointed: bool },
    InvalidAck,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Scheduler {
    guard: Option<Guard>,
    elapsed_floor: u64,
    deadline: Option<Instant>,
    pending: Option<Attempt>,
    next_id: u64,
}

impl Scheduler {
    /// Synchronize authoritative metadata. Pass Some for active Live *or*
    /// Paused, None on Stop intent, closed or invalid output, host failure,
    /// or campaign switch. Never pass a merely staged/unacknowledged guard.
    /// Unrelated same-revision refreshes do not postpone a scheduled attempt
    /// or clear a rejected-attempt suppression.
    pub(crate) fn sync(&mut self, active: Option<(Guard, u64)>, now: Instant) {
        let Some((guard, elapsed_ms)) = active else {
            self.guard = None;
            self.pending = None;
            self.deadline = None;
            self.elapsed_floor = 0;
            return;
        };
        if self.guard.as_ref() == Some(&guard) {
            self.elapsed_floor = self.elapsed_floor.max(elapsed_ms);
            return;
        }
        self.guard = Some(guard);
        self.elapsed_floor = elapsed_ms;
        self.pending = None;
        self.deadline = now.checked_add(CADENCE);
    }

    /// Used with Tx::wake_after when the worker is idle and higher-priority
    /// hint expiry, Stop, exit, and explicit operations are not waiting.
    pub(crate) fn remaining(&self, now: Instant) -> Option<Duration> {
        self.deadline.map(|at| at.saturating_duration_since(now))
    }

    /// Take at most one due attempt. Caller must immediately submit it to
    /// the worker or finish with rejected(); never retry automatically.
    pub(crate) fn take_due(&mut self, now: Instant) -> Option<Attempt> {
        if self.pending.is_some() || self.remaining(now)? != Duration::ZERO {
            return None;
        }
        let id = self.next_id.checked_add(1)?;
        self.next_id = id;
        let attempt = Attempt {
            id,
            guard: self.guard.clone()?,
            elapsed_floor: self.elapsed_floor,
        };
        self.deadline = None;
        self.pending = Some(attempt.clone());
        Some(attempt)
    }

    /// The local shell may remain available during precisely this elapsed
    /// checkpoint, not during another serial worker operation.
    pub(crate) fn is_pending(&self, attempt: &Attempt) -> bool {
        self.pending.as_ref() == Some(attempt) && self.guard.as_ref() == Some(&attempt.guard)
    }

    /// Only a current, well-formed ack can update elapsed metadata or
    /// schedule another attempt. Invalid ack suppresses the scheduler and
    /// is an uncertain transport result, not an authoritative rejection.
    pub(crate) fn accept(&mut self, attempt: &Attempt, ack: Ack, now: Instant) -> Accepted {
        if !self.is_pending(attempt) {
            return Accepted::Stale;
        }
        self.pending = None;
        if ack.campaign_id != attempt.guard.campaign_id
            || ack.presentation_revision != attempt.guard.presentation_revision
            || ack.elapsed_ms < attempt.elapsed_floor.max(self.elapsed_floor)
        {
            return Accepted::InvalidAck;
        }
        self.elapsed_floor = ack.elapsed_ms;
        // Delay from completion, avoiding another write immediately after
        // an already slow worker operation (including a legitimate early
        // checkpointed:false result).
        self.deadline = now.checked_add(CADENCE);
        Accepted::Elapsed {
            elapsed_ms: ack.elapsed_ms,
            checkpointed: ack.checkpointed,
        }
    }

    /// Definite before-send/rejection: leave playback intact, report a GM
    /// warning, suppress automatic retries for this semantic guard. Uncertain
    /// transport additionally requires caller to fail closed.
    pub(crate) fn rejected(&mut self, attempt: &Attempt) {
        if self.pending.as_ref() == Some(attempt) {
            self.pending = None;
            self.deadline = None;
        }
    }

    /// Deliberate operator recovery after a definite failure. This is not
    /// appropriate for uncertain host state; reconcile/reopen that host first.
    pub(crate) fn suppressed(&self) -> bool {
        self.guard.is_some() && self.pending.is_none() && self.deadline.is_none()
    }

    pub(crate) fn rearm(&mut self, now: Instant) {
        if self.suppressed() {
            self.deadline = now.checked_add(CADENCE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard(revision: u64) -> Guard {
        Guard {
            host_generation: 1,
            campaign_id: "campaign".into(),
            presentation_revision: revision,
        }
    }

    fn ack(revision: u64, elapsed_ms: u64, checkpointed: bool) -> Ack {
        Ack {
            campaign_id: "campaign".into(),
            presentation_revision: revision,
            elapsed_ms,
            checkpointed,
        }
    }

    #[test]
    fn active_live_and_pause_wait_five_seconds_without_same_guard_postponement() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut scheduler = Scheduler::default();
        scheduler.sync(None, start);
        assert_eq!(scheduler.remaining(start), None);
        // Live.
        scheduler.sync(Some((guard(1), 0)), start);
        scheduler.sync(Some((guard(1), 3_000)), at(3_000));
        assert_eq!(
            scheduler.remaining(at(4_999)),
            Some(Duration::from_millis(1))
        );
        assert!(scheduler.take_due(at(4_999)).is_none());
        let attempt = scheduler.take_due(at(5_000)).unwrap();
        assert_eq!(attempt.request().expected_presentation_revision, 1);
        assert!(scheduler.take_due(at(7_000)).is_none());
        assert_eq!(
            scheduler.accept(&attempt, ack(1, 5_000, true), at(7_000)),
            Accepted::Elapsed {
                elapsed_ms: 5_000,
                checkpointed: true
            }
        );
        assert_eq!(scheduler.remaining(at(7_000)), Some(CADENCE));
        // Pause uses the same active contract (new semantic revision).
        scheduler.sync(Some((guard(2), 7_000)), at(7_000));
        assert!(scheduler.take_due(at(11_999)).is_none());
        let paused = scheduler.take_due(at(12_000)).unwrap();
        assert_eq!(
            scheduler.accept(&paused, ack(2, 12_000, false), at(12_000)),
            Accepted::Elapsed {
                elapsed_ms: 12_000,
                checkpointed: false
            }
        );
    }

    #[test]
    fn failure_suppresses_same_guard_until_explicit_recovery_or_new_revision() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut scheduler = Scheduler::default();
        scheduler.sync(Some((guard(1), 0)), start);
        let attempt = scheduler.take_due(at(5)).unwrap();
        scheduler.rejected(&attempt);
        scheduler.sync(Some((guard(1), 9_000)), at(9));
        assert!(scheduler.take_due(at(99)).is_none());
        scheduler.rearm(at(99));
        let attempt = scheduler.take_due(at(104)).unwrap();
        scheduler.rejected(&attempt);
        scheduler.sync(Some((guard(2), 104_000)), at(104));
        assert!(scheduler.take_due(at(109)).is_some());
    }

    #[test]
    fn stop_or_host_switch_revokes_pending_and_late_ack_cannot_rearm() {
        let start = Instant::now();
        let due = start + CADENCE;
        let mut scheduler = Scheduler::default();
        scheduler.sync(Some((guard(1), 0)), start);
        let attempt = scheduler.take_due(due).unwrap();
        scheduler.sync(None, due);
        assert_eq!(
            scheduler.accept(&attempt, ack(1, 5_000, true), due),
            Accepted::Stale
        );
        assert_eq!(scheduler.remaining(due), None);
        let mut next_guard = guard(1);
        next_guard.host_generation = 2;
        scheduler.sync(Some((next_guard, 0)), due);
        let next_attempt = scheduler.take_due(due + CADENCE).unwrap();
        scheduler.rejected(&attempt);
        assert_eq!(
            scheduler.accept(&attempt, ack(1, 9_000, true), due),
            Accepted::Stale
        );
        assert_eq!(
            scheduler.accept(&next_attempt, ack(1, 5_000, true), due + CADENCE),
            Accepted::Elapsed {
                elapsed_ms: 5_000,
                checkpointed: true
            }
        );
    }

    #[test]
    fn invalid_ack_identity_revision_or_backwards_time_is_uncertain() {
        let start = Instant::now();
        for invalid in [
            Ack {
                campaign_id: "other".into(),
                ..ack(1, 8_000, true)
            },
            ack(2, 8_000, true),
            ack(1, 999, false),
        ] {
            let mut scheduler = Scheduler::default();
            scheduler.sync(Some((guard(1), 1_000)), start);
            let attempt = scheduler.take_due(start + CADENCE).unwrap();
            assert_eq!(
                scheduler.accept(&attempt, invalid, start + CADENCE),
                Accepted::InvalidAck
            );
            assert!(scheduler.remaining(start + CADENCE).is_none());
        }
    }

    #[test]
    fn strict_compact_wire_and_no_frame_fields() {
        assert_eq!(Request::METHOD, "presentation.heartbeat");
        let request = Request {
            campaign_id: "c".into(),
            expected_presentation_revision: 7,
        };
        assert_eq!(
            serde_json::to_value(request).unwrap(),
            serde_json::json!({"campaignId":"c","expectedPresentationRevision":7})
        );
        let valid =
            r#"{"campaignId":"c","presentationRevision":7,"checkpointed":false,"elapsedMs":0}"#;
        assert!(serde_json::from_str::<Ack>(valid).is_ok());
        for malformed in [
            r#"{"campaignId":"c","presentationRevision":7,"elapsedMs":0}"#,
            r#"{"campaignId":"c","presentationRevision":7,"checkpointed":false,"elapsedMs":-1}"#,
            r#"{"campaignId":"c","presentationRevision":7,"checkpointed":false,"elapsedMs":0,"live":null}"#,
            r#"{"campaignId":"c","presentationRevision":7,"checkpointed":false,"elapsedMs":0,"elapsedMs":1}"#,
        ] {
            assert!(serde_json::from_str::<Ack>(malformed).is_err());
        }
    }
}
