//! Isolated native A5 admission and read-only state cursor validation.
//!
//! The adapter must obtain termination evidence only from its owned child
//! supervisor and join completion only from the old worker JoinHandle. This
//! module never starts, attaches to, replays, opens, or mutates a host. An
//! event is a scalar change hint, NOT a mutation receipt or a public frame.
use serde::{Deserialize, Serialize};

const PAGE_MAX: usize = 128;
const JOURNAL_CAPACITY: u64 = 256;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Vector {
    pub campaign_revision: u64,
    pub workspace_revision: u64,
    pub presentation_revision: u64,
    pub active: bool,
    pub dirty: bool,
    pub saved: bool,
}
impl Vector {
    fn valid(self) -> bool {
        self.active || (!self.dirty && !self.saved)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Cursor {
    pub host_epoch: String,
    pub sequence: u64,
}
impl Cursor {
    fn valid(&self) -> bool {
        let bytes = self.host_epoch.as_bytes();
        bytes.len() == 36
            && bytes.iter().enumerate().all(|(i, ch)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    *ch == b'-'
                } else {
                    ch.is_ascii_digit() || (b'a'..=b'f').contains(ch)
                }
            })
    }
}
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Baseline {
    pub cursor: Cursor,
    pub state: Vector,
}
impl Baseline {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if !self.cursor.valid() || !self.state.valid() {
            return Err("Malformed host state baseline.".into());
        }
        Ok(())
    }
    /// Also apply against the last accepted same-generation observation
    /// before beginning a reconciliation bracket. An epoch change remains
    /// a resnapshot boundary, not permission to reuse prior event history.
    pub(crate) fn validate_successor(&self, next: &Self) -> Result<(), String> {
        self.validate()?;
        next.validate()?;
        if self.cursor.host_epoch == next.cursor.host_epoch {
            if next.cursor.sequence < self.cursor.sequence {
                return Err("Host state journal sequence rolled back in the same epoch.".into());
            }
            if self.cursor.sequence == next.cursor.sequence && self.state != next.state {
                return Err("Equal cursor returned a different semantic vector.".into());
            }
        }
        Ok(())
    }
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Pull<'a> {
    host_epoch: &'a str,
    after_sequence: u64,
    limit: usize,
}
impl<'a> Pull<'a> {
    pub(crate) fn new(cursor: &'a Baseline, limit: usize) -> Result<Self, String> {
        cursor.validate()?;
        if !(1..=PAGE_MAX).contains(&limit) {
            return Err("State event page limit is out of range.".into());
        }
        Ok(Self {
            host_epoch: &cursor.cursor.host_epoch,
            after_sequence: cursor.cursor.sequence,
            limit,
        })
    }
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Event {
    sequence: u64,
    state: Vector,
}
fn present_nullable<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
fn bounded_events<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Event>, D::Error> {
    use serde::de::{Error, SeqAccess, Visitor};
    struct Bounded;
    impl<'de> Visitor<'de> for Bounded {
        type Value = Vec<Event>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "at most {PAGE_MAX} state events")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut events = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(PAGE_MAX));
            while let Some(event) = seq.next_element()? {
                if events.len() == PAGE_MAX {
                    return Err(A::Error::custom("Too many state events."));
                }
                events.push(event);
            }
            Ok(events)
        }
    }
    d.deserialize_seq(Bounded)
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Page {
    baseline: Baseline,
    #[serde(deserialize_with = "present_nullable")]
    oldest_sequence: Option<u64>,
    #[serde(deserialize_with = "present_nullable")]
    next_cursor: Option<Cursor>,
    resnapshot_required: bool,
    #[serde(deserialize_with = "bounded_events")]
    events: Vec<Event>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PageResult {
    /// Advance the local observation cursor only. Never adopt domain records
    /// or infer a successful mutation from this metadata.
    CaughtUp(Baseline),
    Continue(Baseline),
    /// Do not adopt the page's baseline as an authoritative snapshot. Pause
    /// mutation admission and run a fresh bracketed read-only snapshot.
    ResnapshotRequired,
}
impl Page {
    pub(crate) fn baseline(&self) -> &Baseline {
        &self.baseline
    }

    pub(crate) fn validate(&self, prior: &Baseline, limit: usize) -> Result<PageResult, String> {
        Pull::new(prior, limit)?;
        self.baseline.validate()?;
        let latest = self.baseline.cursor.sequence;
        let expected_oldest =
            (latest != 0).then(|| latest.saturating_sub(JOURNAL_CAPACITY - 1).max(1));
        if self.oldest_sequence != expected_oldest {
            return Err("Invalid host state journal retention boundary.".into());
        }
        let gap = prior.cursor.host_epoch != self.baseline.cursor.host_epoch
            || prior.cursor.sequence > latest
            || expected_oldest.is_some_and(|oldest| prior.cursor.sequence < oldest - 1);
        if self.resnapshot_required != gap {
            return Err("Inconsistent state journal gap response.".into());
        }
        if gap {
            return if self.events.is_empty() && self.next_cursor.is_none() {
                Ok(PageResult::ResnapshotRequired)
            } else {
                Err("State journal gap must contain no replay or continuation.".into())
            };
        }
        let count = (latest - prior.cursor.sequence).min(limit as u64) as usize;
        if self.events.len() != count {
            return Err("State event page has missing or excessive changes.".into());
        }
        let mut observed = prior.clone();
        for event in &self.events {
            if observed.cursor.sequence.checked_add(1) != Some(event.sequence)
                || !event.state.valid()
                || event.state == observed.state
            {
                return Err("State event sequence or semantic transition is invalid.".into());
            }
            observed.cursor.sequence = event.sequence;
            // Individual revision values can reset on campaign switches;
            // only the journal sequence is required to increase.
            observed.state = event.state;
        }
        if self.next_cursor.as_ref() != Some(&observed.cursor) {
            return Err("State event continuation cursor differs from the last event.".into());
        }
        if observed.cursor.sequence == latest {
            if observed != self.baseline {
                return Err("State event final vector differs from the baseline.".into());
            }
            Ok(PageResult::CaughtUp(observed))
        } else {
            Ok(PageResult::Continue(observed))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ScopedRevision {
    pub campaign_id: String,
    pub revision: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Playback {
    Stopped,
    LiveOrPaused,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PublicEndpoint {
    Null,
    /// The independently queried strict player frame is byte/value-equal
    /// to the strictly validated public Live DTO, never a source fallback.
    ExactLive,
    Invalid,
}
/// Metadata of authoritative typed queries inside the two read-only baseline
/// calls. The adapter retains the full validated snapshots separately; this
/// guard cannot authorize a player window or prove private data validity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SnapshotMeta {
    pub campaign: Option<ScopedRevision>,
    pub campaign_revision: u64,
    pub dirty: bool,
    pub saved: bool,
    pub workspace: Option<ScopedRevision>,
    pub history_revision: Option<u64>,
    pub presenter: Option<(ScopedRevision, Playback)>,
    pub public_endpoint: PublicEndpoint,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BracketResult {
    Exact,
    ChangedRetryReadOnly,
}
pub(crate) fn validate_bracket(
    generation: u64,
    current_generation: u64,
    before: &Baseline,
    snapshot: &SnapshotMeta,
    after: &Baseline,
) -> Result<BracketResult, String> {
    if generation == 0 || generation != current_generation {
        return Err("Stale host generation during state snapshot.".into());
    }
    before.validate_successor(after)?;
    if before != after {
        // Epoch change or semantic transition: discard all queried bodies.
        return Ok(BracketResult::ChangedRetryReadOnly);
    }
    let vector = before.state;
    if snapshot.campaign_revision != vector.campaign_revision
        || snapshot.dirty != vector.dirty
        || snapshot.saved != vector.saved
        || snapshot.campaign.is_some() != vector.active
    {
        return Err("Campaign inspection differs from bracketed state.".into());
    }
    if let Some(campaign) = &snapshot.campaign {
        let scope_matches = |scope: &ScopedRevision, revision: u64| {
            scope.campaign_id == campaign.campaign_id && scope.revision == revision
        };
        if campaign.campaign_id.is_empty()
            || campaign.revision != vector.campaign_revision
            || !snapshot
                .workspace
                .as_ref()
                .is_some_and(|s| scope_matches(s, vector.workspace_revision))
            || snapshot.history_revision != Some(vector.campaign_revision)
            || !snapshot.presenter.as_ref().is_some_and(|(s, mode)| {
                scope_matches(s, vector.presentation_revision)
                    && match mode {
                        Playback::Stopped => snapshot.public_endpoint == PublicEndpoint::Null,
                        Playback::LiveOrPaused => {
                            snapshot.public_endpoint == PublicEndpoint::ExactLive
                        }
                    }
            })
        {
            return Err(
                "Workspace, history, Presenter or endpoint differs from exact campaign/revisions."
                    .into(),
            );
        }
    } else if snapshot.workspace.is_some()
        || snapshot.history_revision.is_some()
        || snapshot.presenter.is_some()
        || snapshot.public_endpoint != PublicEndpoint::Null
    {
        return Err(
            "Inactive host snapshot unexpectedly exposes campaign state or player output.".into(),
        );
    }
    Ok(BracketResult::Exact)
}

/// The adapter constructs a receipt only when its exact owned process wait
/// succeeds (including nonzero exit), or spawn is proven never to have made
/// a child. `Transport::is_closed`, a timeout, kill request or PID absence
/// are not receipts. A detached reaper may deliver this asynchronously.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChildExit {
    NeverSpawned,
    Reaped { pid: u32 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChildReceipt {
    pub generation: u64,
    pub exit: ChildExit,
}
/// UI-private restart gate for one failed generation. Preserve old draft
/// bodies separately, invalidate all old callbacks/output immediately, and
/// do not create a replacement until both exit and worker join are proven.
pub(crate) struct FailedHost {
    generation: u64,
    previous_epoch: Option<String>,
    joined: bool,
    receipt: Option<ChildReceipt>,
}
impl FailedHost {
    pub(crate) fn new(generation: u64, previous_epoch: Option<String>) -> Result<Self, String> {
        if generation == 0
            || previous_epoch.as_ref().is_some_and(|epoch| {
                !Cursor {
                    host_epoch: epoch.clone(),
                    sequence: 0,
                }
                .valid()
            })
        {
            return Err("Invalid failed host identity.".into());
        }
        Ok(Self {
            generation,
            previous_epoch,
            joined: false,
            receipt: None,
        })
    }
    pub(crate) fn worker_joined(&mut self, generation: u64) -> Result<(), String> {
        if generation != self.generation {
            return Err("Stale old-worker join receipt.".into());
        }
        self.joined = true;
        Ok(())
    }
    pub(crate) fn child_exited(&mut self, receipt: ChildReceipt) -> Result<(), String> {
        if receipt.generation != self.generation
            || matches!(receipt.exit, ChildExit::Reaped { pid: 0 })
            || self.receipt.is_some_and(|prior| prior != receipt)
        {
            return Err("Stale or inconsistent owned-child termination receipt.".into());
        }
        self.receipt = Some(receipt);
        Ok(())
    }
    pub(crate) fn ready(&self) -> bool {
        self.joined && self.receipt.is_some() && self.generation.checked_add(1).is_some()
    }
    /// Consume the gate only on an explicit user Restart action. No path or
    /// pending task is returned; the fresh host always begins empty.
    pub(crate) fn explicit_restart(self) -> Result<FreshHost, Self> {
        if !self.ready() {
            return Err(self);
        }
        Ok(FreshHost {
            generation: self.generation + 1,
            previous_epoch: self.previous_epoch,
        })
    }
}
#[derive(Clone)]
pub(crate) struct FreshHost {
    pub generation: u64,
    previous_epoch: Option<String>,
}
impl FreshHost {
    pub(crate) fn initial(generation: u64) -> Self {
        Self {
            generation,
            previous_epoch: None,
        }
    }

    pub(crate) fn validate_startup(
        &self,
        current_generation: u64,
        before: &Baseline,
        snapshot: &SnapshotMeta,
        after: &Baseline,
    ) -> Result<(), String> {
        if before.cursor.sequence != 0
            || before.state != Vector::default()
            || self.previous_epoch.as_deref() == Some(before.cursor.host_epoch.as_str())
            || validate_bracket(self.generation, current_generation, before, snapshot, after)?
                != BracketResult::Exact
        {
            return Err(
                "Replacement host is not a fresh empty epoch; no attach or auto-open.".into(),
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    const EPOCH: &str = "12345678-1234-abcd-1234-123456789abc";
    const NEW: &str = "00000000-abcd-1111-0000-123456789abc";

    fn vector(revision: u64) -> Vector {
        Vector {
            campaign_revision: revision,
            workspace_revision: 2,
            presentation_revision: 1,
            active: true,
            dirty: true,
            saved: false,
        }
    }
    fn baseline(epoch: &str, sequence: u64, state: Vector) -> Baseline {
        Baseline {
            cursor: Cursor {
                host_epoch: epoch.into(),
                sequence,
            },
            state,
        }
    }
    fn wire_vector(v: Vector) -> Value {
        json!({"campaignRevision":v.campaign_revision,"workspaceRevision":v.workspace_revision,
            "presentationRevision":v.presentation_revision,"active":v.active,"dirty":v.dirty,"saved":v.saved})
    }
    fn wire_page(latest: u64, next: Option<u64>, events: Vec<(u64, Vector)>) -> Value {
        json!({"baseline":{"cursor":{"hostEpoch":EPOCH,"sequence":latest},"state":wire_vector(vector(latest))},
            "oldestSequence":(latest!=0).then(||latest.saturating_sub(255).max(1)),
            "nextCursor":next.map(|n|json!({"hostEpoch":EPOCH,"sequence":n})),"resnapshotRequired":next.is_none(),
            "events":events.into_iter().map(|(sequence,state)|json!({"sequence":sequence,"state":wire_vector(state)})).collect::<Vec<_>>()})
    }
    fn decode_page(value: Value) -> Page {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn exact_contiguous_partial_pages_and_empty_caught_up() {
        let first = baseline(EPOCH, 0, Vector::default());
        let pull = Pull::new(&first, 2).unwrap();
        assert_eq!(
            serde_json::to_value(pull).unwrap(),
            json!({"hostEpoch":EPOCH,"afterSequence":0,"limit":2})
        );
        let page = decode_page(wire_page(3, Some(2), vec![(1, vector(1)), (2, vector(2))]));
        let second = baseline(EPOCH, 2, vector(2));
        assert_eq!(
            page.validate(&first, 2).unwrap(),
            PageResult::Continue(second.clone())
        );
        let final_page = decode_page(wire_page(3, Some(3), vec![(3, vector(3))]));
        let caught = baseline(EPOCH, 3, vector(3));
        assert_eq!(
            final_page.validate(&second, 2).unwrap(),
            PageResult::CaughtUp(caught.clone())
        );
        assert_eq!(
            decode_page(wire_page(3, Some(3), vec![]))
                .validate(&caught, 2)
                .unwrap(),
            PageResult::CaughtUp(caught)
        );
    }
    #[test]
    fn strict_gap_and_malformed_wire_never_accept() {
        let prior = baseline(EPOCH, 0, Vector::default());
        let expired = wire_page(257, None, vec![]);
        assert_eq!(
            decode_page(expired.clone()).validate(&prior, 128).unwrap(),
            PageResult::ResnapshotRequired
        );
        let future = baseline(EPOCH, 7, vector(7));
        assert_eq!(
            decode_page(wire_page(3, None, vec![]))
                .validate(&future, 2)
                .unwrap(),
            PageResult::ResnapshotRequired
        );
        let previous_epoch = baseline(NEW, 0, Vector::default());
        assert_eq!(
            decode_page(wire_page(3, None, vec![]))
                .validate(&previous_epoch, 2)
                .unwrap(),
            PageResult::ResnapshotRequired
        );
        for key in ["nextCursor", "oldestSequence"] {
            let mut malformed = expired.clone();
            malformed.as_object_mut().unwrap().remove(key);
            assert!(serde_json::from_value::<Page>(malformed).is_err());
        }
        let mut invalid = expired.clone();
        invalid["nextCursor"] = json!({"hostEpoch":EPOCH,"sequence":257});
        assert!(decode_page(invalid).validate(&prior, 128).is_err());
        let mut unknown = expired.clone();
        unknown["events"] =
            json!([{"sequence":1,"state":wire_vector(vector(1)),"privateName":"bad"}]);
        assert!(serde_json::from_value::<Page>(unknown).is_err());
        let mut too_many = expired;
        too_many["events"] = json!(vec![
            json!({"sequence":1,"state":wire_vector(vector(1))});
            129
        ]);
        assert!(serde_json::from_value::<Page>(too_many).is_err());
        let malformed = [
            wire_page(3, Some(1), vec![(1, vector(1))]),
            wire_page(3, Some(2), vec![(1, vector(1)), (3, vector(3))]),
            wire_page(3, Some(2), vec![(1, vector(1)), (2, vector(1))]),
        ];
        for page in malformed {
            assert!(decode_page(page).validate(&prior, 2).is_err());
        }
        let mut forged = wire_page(1, Some(1), vec![(1, vector(2))]);
        assert!(decode_page(forged.clone()).validate(&prior, 2).is_err());
        forged["baseline"]["cursor"]["hostEpoch"] = json!("BAD-UUID");
        assert!(decode_page(forged).validate(&prior, 2).is_err());
    }
    fn inactive() -> SnapshotMeta {
        SnapshotMeta {
            campaign: None,
            campaign_revision: 0,
            dirty: false,
            saved: false,
            workspace: None,
            history_revision: None,
            presenter: None,
            public_endpoint: PublicEndpoint::Null,
        }
    }
    fn active(v: Vector) -> SnapshotMeta {
        let rev = |revision| ScopedRevision {
            campaign_id: "exact-id".into(),
            revision,
        };
        SnapshotMeta {
            campaign: Some(rev(v.campaign_revision)),
            campaign_revision: v.campaign_revision,
            dirty: v.dirty,
            saved: v.saved,
            workspace: Some(rev(v.workspace_revision)),
            history_revision: Some(v.campaign_revision),
            presenter: Some((rev(v.presentation_revision), Playback::Stopped)),
            public_endpoint: PublicEndpoint::Null,
        }
    }
    #[test]
    fn read_only_bracket_requires_equal_cursor_exact_scope_and_public_endpoint() {
        let b = baseline(EPOCH, 5, vector(5));
        let mut s = active(b.state);
        assert_eq!(
            validate_bracket(1, 1, &b, &s, &b).unwrap(),
            BracketResult::Exact
        );
        let changed = baseline(EPOCH, 6, vector(6));
        assert_eq!(
            validate_bracket(1, 1, &b, &s, &changed).unwrap(),
            BracketResult::ChangedRetryReadOnly
        );
        let rolled_back = baseline(EPOCH, 4, vector(4));
        assert!(validate_bracket(1, 1, &b, &s, &rolled_back).is_err());
        assert!(b.validate_successor(&rolled_back).is_err());
        assert!(
            b.validate_successor(&baseline(NEW, 0, Vector::default()))
                .is_ok()
        );
        let forged = baseline(EPOCH, 5, vector(6));
        assert!(validate_bracket(1, 1, &b, &s, &forged).is_err());
        assert!(b.validate_successor(&forged).is_err());
        assert!(validate_bracket(1, 2, &b, &s, &b).is_err());
        s.workspace.as_mut().unwrap().campaign_id = "other".into();
        assert!(validate_bracket(1, 1, &b, &s, &b).is_err());
        s = active(b.state);
        s.history_revision = Some(4);
        assert!(validate_bracket(1, 1, &b, &s, &b).is_err());
        s = active(b.state);
        s.presenter.as_mut().unwrap().1 = Playback::LiveOrPaused;
        assert!(validate_bracket(1, 1, &b, &s, &b).is_err());
        s.public_endpoint = PublicEndpoint::ExactLive;
        assert_eq!(
            validate_bracket(1, 1, &b, &s, &b).unwrap(),
            BracketResult::Exact
        );
        s.public_endpoint = PublicEndpoint::Invalid;
        assert!(validate_bracket(1, 1, &b, &s, &b).is_err());
    }
    #[test]
    fn restart_consumes_only_both_exact_receipts_and_fresh_empty_epoch() {
        let mut dead = FailedHost::new(5, Some(EPOCH.into())).unwrap();
        assert!(!dead.ready());
        assert!(dead.worker_joined(4).is_err());
        dead.worker_joined(5).unwrap();
        assert!(!dead.ready());
        assert!(
            dead.child_exited(ChildReceipt {
                generation: 4,
                exit: ChildExit::Reaped { pid: 123 }
            })
            .is_err()
        );
        assert!(
            dead.child_exited(ChildReceipt {
                generation: 5,
                exit: ChildExit::Reaped { pid: 0 }
            })
            .is_err()
        );
        dead.child_exited(ChildReceipt {
            generation: 5,
            exit: ChildExit::Reaped { pid: 123 },
        })
        .unwrap();
        assert!(
            dead.child_exited(ChildReceipt {
                generation: 5,
                exit: ChildExit::NeverSpawned
            })
            .is_err()
        );
        assert!(dead.ready());
        let fresh = dead.explicit_restart().ok().unwrap();
        assert_eq!(fresh.generation, 6);
        let original = baseline(EPOCH, 0, Vector::default());
        let next = baseline(NEW, 0, Vector::default());
        assert!(
            fresh
                .validate_startup(6, &original, &inactive(), &original)
                .is_err()
        );
        assert!(
            fresh
                .validate_startup(5, &next, &inactive(), &next)
                .is_err()
        );
        fresh
            .validate_startup(6, &next, &inactive(), &next)
            .unwrap();
        let mut invalid = inactive();
        invalid.public_endpoint = PublicEndpoint::ExactLive;
        assert!(fresh.validate_startup(6, &next, &invalid, &next).is_err());
        let mut exhausted = FailedHost::new(u64::MAX, None).unwrap();
        exhausted.worker_joined(u64::MAX).unwrap();
        exhausted
            .child_exited(ChildReceipt {
                generation: u64::MAX,
                exit: ChildExit::NeverSpawned,
            })
            .unwrap();
        assert!(exhausted.explicit_restart().is_err());
    }
    #[test]
    fn real_host_read_only_events_and_fresh_replacement() {
        let Ok(host) = std::env::var("CAMPAIGN_RECONCILIATION_TEST_HOST") else {
            return;
        };
        use std::{
            io::{BufRead, BufReader, Write},
            process::{Child, ChildStdin, ChildStdout, Command, Stdio},
        };
        struct Host {
            child: Child,
            input: ChildStdin,
            output: BufReader<ChildStdout>,
            serial: u64,
        }
        impl Host {
            fn new(path: &str) -> Self {
                let mut child = Command::new(path)
                    .arg("serve")
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .spawn()
                    .unwrap();
                let input = child.stdin.take().unwrap();
                let output = BufReader::new(child.stdout.take().unwrap());
                Self {
                    child,
                    input,
                    output,
                    serial: 0,
                }
            }
            fn call(&mut self, method: &str, params: Value) -> Value {
                self.serial += 1;
                writeln!(
                    self.input,
                    "{}",
                    json!({"jsonrpc":"2.0","id":self.serial,"method":method,"params":params})
                )
                .unwrap();
                self.input.flush().unwrap();
                let mut line = String::new();
                self.output.read_line(&mut line).unwrap();
                let raw: Value = serde_json::from_str(&line).unwrap();
                assert_eq!(raw["id"], self.serial);
                assert!(raw.get("result").is_some(), "{raw:?}");
                raw["result"].clone()
            }
            fn baseline(&mut self) -> Baseline {
                serde_json::from_value(self.call("state.subscribe", json!({}))).unwrap()
            }
            fn close(mut self) -> u32 {
                let pid = self.child.id();
                drop(self.input);
                assert!(self.child.wait().unwrap().success());
                pid
            }
        }
        let mut h = Host::new(&host);
        let b = h.baseline();
        b.validate().unwrap();
        assert_eq!(b.state, Vector::default());
        let v = h.call(
            "campaign.new",
            json!({"name":"Synthetic cursor fixture","expectedRevision":0}),
        );
        let id = v["campaign"]["id"].as_str().unwrap().to_owned();
        let page: Page = serde_json::from_value(h.call(
            "state.events",
            serde_json::to_value(Pull::new(&b, 128).unwrap()).unwrap(),
        ))
        .unwrap();
        let PageResult::CaughtUp(c) = page.validate(&b, 128).unwrap() else {
            panic!("Expected one accepted event")
        };
        assert!(c.state.active);
        assert_eq!(c.cursor.sequence, 1);
        let a = h.baseline();
        let inspect = h.call("campaign.inspect", json!({}));
        let workspace = h.call("workspace.status", json!({}));
        let history = h.call("history.status", json!({}));
        let presenter = h.call("presentation.status", json!({}));
        let live = h.call("presentation.live", json!({}));
        let after = h.baseline();
        let scoped = |raw: &Value, key: &str| ScopedRevision {
            campaign_id: raw["campaignId"].as_str().unwrap().into(),
            revision: raw[key].as_u64().unwrap(),
        };
        let s = SnapshotMeta {
            campaign: Some(ScopedRevision {
                campaign_id: id,
                revision: inspect["revision"].as_u64().unwrap(),
            }),
            campaign_revision: inspect["revision"].as_u64().unwrap(),
            dirty: inspect["dirty"].as_bool().unwrap(),
            saved: !inspect["path"].is_null(),
            workspace: Some(scoped(&workspace, "workspaceRevision")),
            history_revision: history["revision"].as_u64(),
            presenter: Some((
                scoped(&presenter, "presentationRevision"),
                Playback::Stopped,
            )),
            public_endpoint: if live.is_null() {
                PublicEndpoint::Null
            } else {
                PublicEndpoint::Invalid
            },
        };
        assert_eq!(
            validate_bracket(1, 1, &a, &s, &after).unwrap(),
            BracketResult::Exact
        );
        let pid = h.close();
        let mut failed = FailedHost::new(1, Some(b.cursor.host_epoch)).unwrap();
        failed.worker_joined(1).unwrap();
        failed
            .child_exited(ChildReceipt {
                generation: 1,
                exit: ChildExit::Reaped { pid },
            })
            .unwrap();
        let fresh = failed.explicit_restart().ok().unwrap();
        let mut next = Host::new(&host);
        let a = next.baseline();
        let inspect = next.call("campaign.inspect", json!({}));
        assert!(
            inspect["campaign"].is_null()
                && inspect["path"].is_null()
                && !inspect["dirty"].as_bool().unwrap()
        );
        assert!(next.call("presentation.live", json!({})).is_null());
        let b = next.baseline();
        fresh.validate_startup(2, &a, &inactive(), &b).unwrap();
        next.close();
    }
}
