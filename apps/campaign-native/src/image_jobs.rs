//! Isolated GM-only client/admission machine for the host's pure image jobs.
//!
//! No campaign mutation, publication, file picker, host launch or Rune state
//! lives here. The adapter reads a user-selected file on the serial worker,
//! sends one typed request, and returns the decoded reply. Between requests
//! other local input and sticky Stop stay admissible. Cancellation invalidates
//! local consumption immediately; the host's codec may continue running.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    ffi::OsString,
    time::{Duration, Instant},
};

const HEADER: &str = "data:image/webp;base64,";
const MAX_BYTES: usize = 10 * 1024 * 1024;
const MAX_ENCODED: usize = MAX_BYTES.div_ceil(3) * 4;
const MAX_DIMENSION: u32 = 16_383;
const MAX_PIXELS: u64 = 40_000_000;
const MAX_PATH: usize = 32_768;
const MAX_ID: usize = 4_096;
const MAX_ERROR: usize = 512;
pub(crate) const POLL_INTERVAL: Duration = Duration::from_millis(200);

fn valid_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                byte.is_ascii_digit() || (b'a'..=b'f').contains(byte)
            }
        })
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_ID && !id.contains('\0')
}

fn valid_path(path: &OsString) -> bool {
    let bytes = path.as_encoded_bytes();
    !bytes.is_empty()
        && bytes.len() <= MAX_PATH
        && !bytes.contains(&0)
        && !path.to_str().is_some_and(|value| value.trim().is_empty())
}

fn bounded_error(mut message: String) -> String {
    if message.len() > MAX_ERROR {
        message.truncate(message.floor_char_boundary(MAX_ERROR));
    }
    message
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // artwork stays on its existing preparation path in this milestone
pub(crate) enum ArtworkSlot {
    NpcBanner,
    NpcPortrait,
    NpcToken,
    LocationBanner,
    LocationImage,
    FactionImage,
    ItemImage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // private-note preparation remains synchronous
pub(crate) enum NoteField {
    NpcNotes,
    SessionWhereLeftOff,
    SessionPrep,
    SessionHappened,
    SessionSummary,
    ThreadCurrentSituation,
    ThreadGmPossibilities,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    MapDraft,
    SceneDraft {
        scene_id: Option<String>,
    },
    #[allow(dead_code)]
    Artwork {
        record_id: String,
        slot: ArtworkSlot,
    },
    #[allow(dead_code)]
    Note {
        record_id: String,
        field: NoteField,
        /// Owning editor's exact selection/document candidate fingerprint.
        selection_digest: [u8; 32],
    },
}

impl Target {
    fn valid(&self) -> bool {
        match self {
            Self::MapDraft => true,
            Self::SceneDraft { scene_id } => scene_id.as_deref().is_none_or(valid_id),
            Self::Artwork { record_id, .. } | Self::Note { record_id, .. } => valid_id(record_id),
        }
    }

    fn clean_public(&self) -> bool {
        matches!(
            self,
            Self::SceneDraft { .. }
                | Self::Artwork {
                    slot: ArtworkSlot::NpcPortrait
                        | ArtworkSlot::LocationImage
                        | ArtworkSlot::FactionImage,
                    ..
                }
        )
    }
}

/// OsString, rather than PathBuf equality, preserves exact literal selection
/// identity (including repeated separators and whitespace).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub host_generation: u64,
    pub host_epoch: String,
    pub campaign_id: String,
    pub campaign_revision: u64,
    pub package_path: Option<OsString>,
    pub target: Target,
    pub editor_generation: u64,
    pub draft_generation: u64,
    pub source_path: OsString,
}

impl Scope {
    fn validate(&self) -> Result<(), String> {
        if !valid_uuid(&self.host_epoch)
            || !valid_id(&self.campaign_id)
            || !self.target.valid()
            || !valid_path(&self.source_path)
            || self
                .package_path
                .as_ref()
                .is_some_and(|path| !valid_path(path))
        {
            return Err("Invalid or oversized image preparation scope.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Identity {
    host_epoch: String,
    operation_id: String,
}

impl Identity {
    fn valid(&self) -> bool {
        valid_uuid(&self.host_epoch) && valid_uuid(&self.operation_id)
    }
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase", deny_unknown_fields)]
enum RemoteState {
    Running {},
    CancelRequested {},
    Canceled {},
    Succeeded {},
    Failed { message: String },
    Taken {},
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Snapshot {
    operation: Identity,
    state: RemoteState,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ImageWire {
    data_url: String,
    width: u32,
    height: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Taken {
    operation: Identity,
    image: ImageWire,
}

/// No public fields/constructor: only an independently verified host result
/// can become a candidate. Verification must run on the worker, not Rune UI.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Prepared {
    data_url: String,
    width: u32,
    height: u32,
    scene_hash: Option<String>,
}

impl Prepared {
    pub(crate) fn into_parts(self) -> (String, u32, u32) {
        (self.data_url, self.width, self.height)
    }

    pub(crate) fn into_scene_parts(self) -> Result<(String, u32, u32, String), String> {
        Ok((
            self.data_url,
            self.width,
            self.height,
            self.scene_hash.ok_or("Missing clean Scene proof.")?,
        ))
    }

    fn verify(raw: ImageWire, clean_public: bool) -> Result<Self, String> {
        let encoded = raw
            .data_url
            .strip_prefix(HEADER)
            .ok_or("Expected a prepared still WebP image.")?;
        if encoded.is_empty()
            || encoded.len() > MAX_ENCODED
            || raw.width == 0
            || raw.height == 0
            || raw.width > MAX_DIMENSION
            || raw.height > MAX_DIMENSION
            || u64::from(raw.width) * u64::from(raw.height) > MAX_PIXELS
        {
            return Err("Prepared image format or dimensions exceed bounds.".into());
        }
        // Same exact-media rule as the dedicated artwork/Scene editors.
        let checked = if clean_public {
            campaign_media::validate_prepared_scene_base64(encoded)
        } else {
            campaign_media::prepare_image_base64(encoded)
        }?;
        if checked.data_url != raw.data_url
            || checked.width != raw.width
            || checked.height != raw.height
        {
            return Err("Prepared image bytes or actual dimensions differ.".into());
        }
        let scene_hash = if clean_public {
            use sha2::Digest;
            Some(format!(
                "{:x}",
                sha2::Sha256::digest(STANDARD.decode(encoded).map_err(|e| e.to_string())?)
            ))
        } else {
            None
        };
        Ok(Self {
            scene_hash,
            data_url: raw.data_url,
            width: raw.width,
            height: raw.height,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ticket {
    scope: Scope,
    nonce: u64,
}

impl Ticket {
    pub(crate) fn scope(&self) -> &Scope {
        &self.scope
    }
    // The adapter must also compare this ticket (including nonce) to its
    // current pending editor preparation before consuming any Outcome.
    pub(crate) fn matches(&self, current: &Scope) -> bool {
        &self.scope == current
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Start,
    Status,
    Cancel,
    Take,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Request {
    ticket: Ticket,
    serial: u64,
    kind: Kind,
    identity: Option<Identity>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StartParams {
    kind: StartKind,
    base64: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum StartKind {
    PrepareImage,
}

impl Request {
    pub(crate) fn ticket(&self) -> &Ticket {
        &self.ticket
    }

    pub(crate) fn method(&self) -> &'static str {
        match self.kind {
            Kind::Start => "operation.start",
            Kind::Status => "operation.status",
            Kind::Cancel => "operation.cancel",
            Kind::Take => "operation.takeResult",
        }
    }

    /// Use the existing bounded worker file reader on ticket.scope.source_path.
    /// This method admits only nonempty <=10 MiB input and sends no local paths.
    pub(crate) fn start_params(&self, bytes: &[u8]) -> Result<StartParams, String> {
        if self.kind != Kind::Start || bytes.is_empty() || bytes.len() > MAX_BYTES {
            return Err("Invalid or oversized image start request.".into());
        }
        Ok(StartParams {
            kind: StartKind::PrepareImage,
            base64: STANDARD.encode(bytes),
        })
    }

    pub(crate) fn identity_params(&self) -> Option<&Identity> {
        self.identity.as_ref()
    }

    /// Run on worker for Take (actual raster validation may take CPU time).
    /// Input is the successful result field, not a full JSON-RPC envelope.
    pub(crate) fn decode(&self, value: Value) -> Result<Reply, String> {
        if self.kind == Kind::Take {
            let take: Taken =
                serde_json::from_value(value).map_err(|_| "Malformed image result.".to_owned())?;
            if !take.operation.valid() || self.identity.as_ref() != Some(&take.operation) {
                return Err("Prepared result identifies another operation.".into());
            }
            return Prepared::verify(take.image, self.ticket.scope.target.clean_public()).map(
                |image| Reply {
                    request: self.clone(),
                    inner: ReplyKind::Prepared(image),
                },
            );
        }
        let snapshot: Snapshot =
            serde_json::from_value(value).map_err(|_| "Malformed image job receipt.".to_owned())?;
        if !snapshot.operation.valid()
            || snapshot.operation.host_epoch != self.ticket.scope.host_epoch
            || (self.kind != Kind::Start && self.identity.as_ref() != Some(&snapshot.operation))
            || (self.kind == Kind::Start && snapshot.state != (RemoteState::Running {}))
            || matches!(&snapshot.state, RemoteState::Failed { message } if message.len() > MAX_ERROR)
        {
            return Err("Image job receipt identity/state is inconsistent.".into());
        }
        Ok(Reply {
            request: self.clone(),
            inner: ReplyKind::Snapshot(snapshot),
        })
    }
}

/// Private validated payloads; only Request::decode may construct receipts.
#[derive(Debug)]
pub(crate) struct Reply {
    request: Request,
    inner: ReplyKind,
}

#[derive(Debug)]
enum ReplyKind {
    Snapshot(Snapshot),
    Prepared(Prepared),
}

#[derive(Debug)]
pub(crate) enum Failure {
    /// Proven not sent; only a Start can safely release the local slot.
    BeforeSend(String),
    /// Structured authoritative rejection, not an ambiguous response.
    Rejected {
        code: String,
        message: String,
    },
    Uncertain(String),
    Unsupported(String),
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Pending,
    Prepared {
        ticket: Box<Ticket>,
        image: Prepared,
    },
    Discarded,
    Failed(String),
    Blocked(String),
    Ignored,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Starting,
    Running,
    CancelRequested,
    Succeeded,
}

struct Job {
    ticket: Ticket,
    identity: Option<Identity>,
    phase: Phase,
    discard: bool,
    due: Instant,
    inflight: Option<Request>,
}

/// One slot, one inflight serial, no automatic mutation replay or guessed
/// recovery. Replace this controller only after the old owned host is confirmed
/// reaped and a new host epoch/generation is established.
pub(crate) struct Controller {
    host_generation: u64,
    host_epoch: String,
    next_serial: u64,
    next_nonce: u64,
    job: Option<Job>,
    blocked: Option<String>,
}

impl Controller {
    pub(crate) fn new(host_generation: u64, host_epoch: String) -> Result<Self, String> {
        if !valid_uuid(&host_epoch) {
            return Err("Invalid owned host epoch.".into());
        }
        Ok(Self {
            host_generation,
            host_epoch,
            next_serial: 1,
            next_nonce: 1,
            job: None,
            blocked: None,
        })
    }

    pub(crate) fn occupied(&self) -> bool {
        self.job.is_some() || self.blocked.is_some()
    }
    pub(crate) fn blocked(&self) -> Option<&str> {
        self.blocked.as_deref()
    }
    pub(crate) fn cancellation_pending(&self) -> bool {
        self.job.as_ref().is_some_and(|job| job.discard)
    }

    fn same_host(&self, scope: &Scope) -> bool {
        scope.host_generation == self.host_generation && scope.host_epoch == self.host_epoch
    }

    fn issue(&mut self, kind: Kind) -> Result<Request, String> {
        let serial = self.next_serial;
        self.next_serial = serial
            .checked_add(1)
            .ok_or("Image request serial exhausted.")?;
        let job = self.job.as_mut().ok_or("No image job.")?;
        let request = Request {
            ticket: job.ticket.clone(),
            serial,
            kind,
            identity: job.identity.clone(),
        };
        job.inflight = Some(request.clone());
        Ok(request)
    }

    pub(crate) fn begin(&mut self, scope: Scope, now: Instant) -> Result<Request, String> {
        scope.validate()?;
        if self.occupied() {
            return Err("Image job slot is occupied; wait or explicitly cancel.".into());
        }
        if !self.same_host(&scope) {
            return Err("Image job scope belongs to another host.".into());
        }
        let nonce = self.next_nonce;
        self.next_nonce = nonce
            .checked_add(1)
            .ok_or("Image preparation ticket exhausted.")?;
        self.job = Some(Job {
            ticket: Ticket { scope, nonce },
            identity: None,
            phase: Phase::Starting,
            discard: false,
            due: now,
            inflight: None,
        });
        match self.issue(Kind::Start) {
            Ok(request) => Ok(request),
            Err(error) => {
                self.job = None;
                Err(error)
            }
        }
    }

    /// Invalidate local consumption immediately; no codec-abort claim.
    pub(crate) fn cancel(&mut self, ticket: &Ticket) -> bool {
        if let Some(job) = &mut self.job
            && &job.ticket == ticket
        {
            job.discard = true;
            return true;
        }
        false
    }

    fn observe_scope(&mut self, current: Option<&Scope>) -> Result<(), String> {
        if current.is_some_and(|scope| !self.same_host(scope)) {
            return Err("Host generation changed while an image job was retained.".into());
        }
        if let Some(job) = &mut self.job
            && current.is_none_or(|scope| !job.ticket.matches(scope))
        {
            job.discard = true;
        }
        Ok(())
    }

    fn poison(&mut self, message: String) -> Outcome {
        let message = bounded_error(message);
        self.blocked = Some(message.clone());
        self.job = None;
        Outcome::Blocked(message)
    }

    /// The caller must prioritize Stop, local actions and already accepted
    /// tasks: pass worker_available=false while any of those await admission.
    /// Polls are rate limited; cancellation takes priority over a due poll.
    pub(crate) fn next(
        &mut self,
        now: Instant,
        worker_available: bool,
        current: Option<&Scope>,
    ) -> Result<Option<Request>, String> {
        if let Some(reason) = &self.blocked {
            return Err(reason.clone());
        }
        if self.job.is_none() {
            return Ok(None);
        }
        if let Err(reason) = self.observe_scope(current) {
            self.poison(reason.clone());
            return Err(reason);
        }
        let job = self.job.as_ref().expect("job exists");
        if !worker_available || job.inflight.is_some() {
            return Ok(None);
        }
        let kind = match job.phase {
            Phase::Starting => return Ok(None),
            Phase::Running | Phase::Succeeded if job.discard => Kind::Cancel,
            Phase::Succeeded => Kind::Take,
            Phase::Running | Phase::CancelRequested if now >= job.due => Kind::Status,
            _ => return Ok(None),
        };
        match self.issue(kind) {
            Ok(request) => Ok(Some(request)),
            Err(reason) => {
                self.poison(reason.clone());
                Err(reason)
            }
        }
    }

    fn matches(&self, request: &Request) -> bool {
        self.job.as_ref().and_then(|job| job.inflight.as_ref()) == Some(request)
    }

    pub(crate) fn complete(
        &mut self,
        request: &Request,
        reply: Reply,
        current: Option<&Scope>,
        now: Instant,
    ) -> Outcome {
        if !self.matches(request) {
            return Outcome::Ignored;
        }
        if &reply.request != request {
            return self.poison("Decoded image acknowledgement belongs to another request.".into());
        }
        if let Err(reason) = self.observe_scope(current) {
            return self.poison(reason);
        }
        let job = self.job.as_mut().expect("matched job");
        job.inflight = None;
        let terminal = |job: &Job| job.discard;
        match (request.kind, reply.inner) {
            (
                Kind::Start,
                ReplyKind::Snapshot(Snapshot {
                    operation,
                    state: RemoteState::Running {},
                }),
            ) => {
                job.identity = Some(operation);
                job.phase = Phase::Running;
                job.due = now + POLL_INTERVAL;
                Outcome::Pending
            }
            (Kind::Status, ReplyKind::Snapshot(snapshot)) => match (job.phase, snapshot.state) {
                (Phase::Running, RemoteState::Running {})
                | (Phase::CancelRequested, RemoteState::CancelRequested {}) => {
                    job.due = now + POLL_INTERVAL;
                    Outcome::Pending
                }
                (Phase::Running, RemoteState::Succeeded {}) => {
                    job.phase = Phase::Succeeded;
                    Outcome::Pending
                }
                (Phase::Running, RemoteState::Failed { message }) => {
                    let discarded = terminal(job);
                    self.job = None;
                    if discarded {
                        Outcome::Discarded
                    } else {
                        Outcome::Failed(message)
                    }
                }
                (Phase::CancelRequested, RemoteState::Canceled {}) => {
                    self.job = None;
                    Outcome::Discarded
                }
                _ => self.poison("Unexpected image status transition; no retry.".into()),
            },
            (Kind::Cancel, ReplyKind::Snapshot(snapshot)) => match (job.phase, snapshot.state) {
                (Phase::Running, RemoteState::CancelRequested {}) => {
                    job.phase = Phase::CancelRequested;
                    job.due = now + POLL_INTERVAL;
                    Outcome::Pending
                }
                (Phase::Running, RemoteState::Canceled {} | RemoteState::Failed { .. })
                | (Phase::Succeeded, RemoteState::Canceled {}) => {
                    self.job = None;
                    Outcome::Discarded
                }
                _ => self.poison("Unexpected image cancellation receipt; no retry.".into()),
            },
            (Kind::Take, ReplyKind::Prepared(image)) if job.phase == Phase::Succeeded => {
                let ticket = job.ticket.clone();
                let discarded = terminal(job);
                self.job = None;
                if discarded {
                    Outcome::Discarded
                } else {
                    Outcome::Prepared {
                        ticket: Box::new(ticket),
                        image,
                    }
                }
            }
            _ => self.poison("Image acknowledgement did not match command; no retry.".into()),
        }
    }

    /// A malformed/uncertain Start can have an unreachable remote identity.
    /// Do not guess ID, replay Start, or allow the same host to accept a fresh job.
    pub(crate) fn fail(
        &mut self,
        request: &Request,
        failure: Failure,
        current: Option<&Scope>,
    ) -> Outcome {
        if !self.matches(request) {
            return Outcome::Ignored;
        }
        if let Err(reason) = self.observe_scope(current) {
            return self.poison(reason);
        }
        let discarded = self.job.as_ref().is_some_and(|job| job.discard);
        match failure {
            Failure::BeforeSend(message) if request.kind == Kind::Start => {
                self.job = None;
                if discarded {
                    Outcome::Discarded
                } else {
                    Outcome::Failed(bounded_error(message))
                }
            }
            Failure::Rejected { code, message }
                if request.kind == Kind::Start
                    && matches!(code.as_str(), "validation" | "operation_unavailable") =>
            {
                self.job = None;
                if discarded {
                    Outcome::Discarded
                } else {
                    Outcome::Failed(bounded_error(message))
                }
            }
            Failure::BeforeSend(message)
            | Failure::Rejected { message, .. }
            | Failure::Uncertain(message)
            | Failure::Unsupported(message) => self.poison(message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const EPOCH: &str = "11111111-1111-4111-8111-111111111111";
    const OP: &str = "22222222-2222-4222-8222-222222222222";
    const OTHER: &str = "33333333-3333-4333-8333-333333333333";
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII=";

    fn scope(epoch: &str) -> Scope {
        Scope {
            host_generation: 7,
            host_epoch: epoch.into(),
            campaign_id: " exact campaign ".into(),
            campaign_revision: 12,
            package_path: Some(OsString::from("/tmp/exact//package.campaign")),
            target: Target::MapDraft,
            editor_generation: 4,
            draft_generation: 5,
            source_path: OsString::from(" /tmp/éxact//image.png "),
        }
    }

    fn snapshot(epoch: &str, op: &str, state: Value) -> Value {
        json!({"operation":{"hostEpoch":epoch,"operationId":op},"state":state})
    }
    fn ack(
        controller: &mut Controller,
        request: &Request,
        state: Value,
        scope: Option<&Scope>,
        now: Instant,
    ) -> Outcome {
        let reply = request.decode(snapshot(EPOCH, OP, state)).unwrap();
        controller.complete(request, reply, scope, now)
    }
    fn start(controller: &mut Controller, scope: &Scope, now: Instant) -> Request {
        let request = controller.begin(scope.clone(), now).unwrap();
        assert_eq!(
            ack(
                controller,
                &request,
                json!({"status":"running"}),
                Some(scope),
                now
            ),
            Outcome::Pending
        );
        request
    }
    fn successful_poll(controller: &mut Controller, scope: &Scope, now: Instant) -> Request {
        assert!(controller.next(now, true, Some(scope)).unwrap().is_none());
        let due = now + POLL_INTERVAL;
        let poll = controller.next(due, true, Some(scope)).unwrap().unwrap();
        assert_eq!(poll.method(), "operation.status");
        assert_eq!(
            ack(
                controller,
                &poll,
                json!({"status":"succeeded"}),
                Some(scope),
                due
            ),
            Outcome::Pending
        );
        poll
    }
    fn real_image() -> Value {
        let image = campaign_media::prepare_image_base64(PNG).unwrap();
        json!({"dataUrl":image.data_url,"width":image.width,"height":image.height})
    }
    fn taken(image: Value) -> Value {
        json!({"operation":{"hostEpoch":EPOCH,"operationId":OP},"image":image})
    }

    #[test]
    fn bounded_scope_exact_paths_and_wire_exclude_local_context() {
        let now = Instant::now();
        let scope = scope(EPOCH);
        let mut controller = Controller::new(7, EPOCH.into()).unwrap();
        let mut oversized = scope.clone();
        oversized.source_path = OsString::from("x".repeat(MAX_PATH + 1));
        assert!(controller.begin(oversized, now).is_err());
        let mut wrong = scope.clone();
        wrong.host_generation += 1;
        assert!(controller.begin(wrong, now).is_err());
        let request = controller.begin(scope.clone(), now).unwrap();
        assert_eq!(request.method(), "operation.start");
        assert_eq!(request.ticket().scope(), &scope);
        assert!(request.identity_params().is_none());
        let bytes = STANDARD.decode(PNG).unwrap();
        assert_eq!(
            serde_json::to_value(request.start_params(&bytes).unwrap()).unwrap(),
            json!({"kind":"prepareImage","base64":PNG})
        );
        assert!(request.start_params(&[]).is_err());
        assert!(request.start_params(&vec![0; MAX_BYTES + 1]).is_err());
        assert!(controller.begin(scope.clone(), now).is_err());
        let mut different = scope.clone();
        different.package_path = Some(OsString::from("/tmp/exact/package.campaign"));
        assert!(!request.ticket().matches(&different));
        assert_eq!(
            controller.fail(
                &request,
                Failure::BeforeSend("read failed".into()),
                Some(&scope)
            ),
            Outcome::Failed("read failed".into())
        );
        assert!(!controller.occupied());
    }

    #[test]
    fn cancel_before_start_ack_keeps_slot_until_worker_terminal_and_prioritizes_stop() {
        let now = Instant::now();
        let scope = scope(EPOCH);
        let mut controller = Controller::new(7, EPOCH.into()).unwrap();
        let request = controller.begin(scope.clone(), now).unwrap();
        assert!(controller.cancel(request.ticket()));
        assert!(controller.cancellation_pending());
        assert!(controller.next(now, true, Some(&scope)).unwrap().is_none());
        assert_eq!(
            ack(
                &mut controller,
                &request,
                json!({"status":"running"}),
                Some(&scope),
                now
            ),
            Outcome::Pending
        );
        assert!(
            controller.next(now, false, Some(&scope)).unwrap().is_none(),
            "Stop/local work takes priority"
        );
        let cancel = controller.next(now, true, Some(&scope)).unwrap().unwrap();
        assert_eq!(cancel.method(), "operation.cancel");
        assert_eq!(
            serde_json::to_value(cancel.identity_params().unwrap()).unwrap(),
            json!({"hostEpoch":EPOCH,"operationId":OP})
        );
        assert_eq!(
            ack(
                &mut controller,
                &cancel,
                json!({"status":"cancelRequested"}),
                Some(&scope),
                now
            ),
            Outcome::Pending
        );
        assert!(controller.occupied());
        assert!(controller.begin(scope.clone(), now).is_err());
        assert!(controller.next(now, true, Some(&scope)).unwrap().is_none());
        let due = now + POLL_INTERVAL;
        let poll = controller.next(due, true, Some(&scope)).unwrap().unwrap();
        assert_eq!(poll.method(), "operation.status");
        assert_eq!(
            ack(
                &mut controller,
                &poll,
                json!({"status":"cancelRequested"}),
                Some(&scope),
                due
            ),
            Outcome::Pending
        );
        assert!(controller.next(due, true, Some(&scope)).unwrap().is_none());
        let due = due + POLL_INTERVAL;
        let poll = controller.next(due, true, Some(&scope)).unwrap().unwrap();
        assert_eq!(
            ack(
                &mut controller,
                &poll,
                json!({"status":"canceled"}),
                Some(&scope),
                due
            ),
            Outcome::Discarded
        );
        assert!(!controller.occupied());
    }

    #[test]
    fn changed_scope_cancels_success_and_late_take_never_becomes_candidate() {
        let now = Instant::now();
        let scope = scope(EPOCH);
        let mut controller = Controller::new(7, EPOCH.into()).unwrap();
        let old = start(&mut controller, &scope, now);
        successful_poll(&mut controller, &scope, now);
        let due = now + POLL_INTERVAL;
        let mut different = scope.clone();
        different.source_path = OsString::from(" /tmp/éxact/image.png ");
        assert!(
            controller
                .next(due, false, Some(&different))
                .unwrap()
                .is_none()
        );
        assert!(controller.cancellation_pending());
        let cancel = controller
            .next(due, true, Some(&different))
            .unwrap()
            .unwrap();
        assert_eq!(cancel.method(), "operation.cancel");
        assert_eq!(
            ack(
                &mut controller,
                &cancel,
                json!({"status":"canceled"}),
                Some(&different),
                due
            ),
            Outcome::Discarded
        );

        let next = start(&mut controller, &scope, due);
        assert!(
            !controller.cancel(old.ticket()),
            "stale callback cannot cancel new job"
        );
        successful_poll(&mut controller, &scope, due);
        let take = controller
            .next(due + POLL_INTERVAL, true, Some(&scope))
            .unwrap()
            .unwrap();
        assert_eq!(take.method(), "operation.takeResult");
        let reply = take.decode(taken(real_image())).unwrap();
        assert!(controller.cancel(next.ticket()));
        assert_eq!(
            controller.complete(&take, reply, Some(&scope), due),
            Outcome::Discarded
        );
        assert!(!controller.occupied());
        assert_eq!(
            controller.fail(
                &take,
                Failure::Uncertain("late callback".into()),
                Some(&scope)
            ),
            Outcome::Ignored
        );
    }

    #[test]
    fn strict_receipts_wrong_identity_illegal_transition_or_ambiguous_effect_block() {
        let now = Instant::now();
        let scope = scope(EPOCH);
        let mut controller = Controller::new(7, EPOCH.into()).unwrap();
        let request = controller.begin(scope.clone(), now).unwrap();
        for malformed in [
            snapshot(OTHER, OP, json!({"status":"running"})),
            snapshot(EPOCH, "invalid", json!({"status":"running"})),
            snapshot(EPOCH, OP, json!({"status":"succeeded"})),
            snapshot(
                EPOCH,
                OP,
                json!({"status":"running","privateNotes":"secret"}),
            ),
            json!({"operation":{"hostEpoch":EPOCH,"operationId":OP},"state":{"status":"running"},"extra":true}),
        ] {
            assert!(request.decode(malformed).is_err());
        }
        assert!(matches!(
            controller.fail(
                &request,
                Failure::Unsupported("malformed start".into()),
                Some(&scope)
            ),
            Outcome::Blocked(_)
        ));
        assert!(controller.blocked().is_some());
        assert!(controller.begin(scope.clone(), now).is_err());
        assert!(controller.next(now, true, Some(&scope)).is_err());

        let mut controller = Controller::new(7, EPOCH.into()).unwrap();
        start(&mut controller, &scope, now);
        let poll = controller
            .next(now + POLL_INTERVAL, true, Some(&scope))
            .unwrap()
            .unwrap();
        assert!(
            poll.decode(snapshot(EPOCH, OTHER, json!({"status":"running"})))
                .is_err()
        );
        assert!(
            poll.decode(snapshot(
                EPOCH,
                OP,
                json!({"status":"failed","message":"x".repeat(MAX_ERROR+1)})
            ))
            .is_err()
        );
        assert!(matches!(
            ack(
                &mut controller,
                &poll,
                json!({"status":"taken"}),
                Some(&scope),
                now
            ),
            Outcome::Blocked(_)
        ));

        let mut controller = Controller::new(7, EPOCH.into()).unwrap();
        let request = controller.begin(scope.clone(), now).unwrap();
        assert!(matches!(
            controller.fail(
                &request,
                Failure::Rejected {
                    code: "operation_busy".into(),
                    message: "unknown occupied slot".into()
                },
                Some(&scope)
            ),
            Outcome::Blocked(_)
        ));
        assert!(controller.occupied());
        let mut replacement = Controller::new(8, OTHER.into()).unwrap();
        let mut replacement_scope = scope.clone();
        replacement_scope.host_generation = 8;
        replacement_scope.host_epoch = OTHER.into();
        let current = replacement.begin(replacement_scope.clone(), now).unwrap();
        assert_eq!(
            replacement.fail(
                &request,
                Failure::Uncertain("old host callback".into()),
                Some(&replacement_scope)
            ),
            Outcome::Ignored
        );
        assert_eq!(
            replacement.fail(
                &current,
                Failure::Rejected {
                    code: "validation".into(),
                    message: "bad input".into()
                },
                Some(&replacement_scope)
            ),
            Outcome::Failed("bad input".into())
        );
        assert!(!replacement.occupied());
    }

    #[test]
    fn only_exact_validated_webp_can_be_delivered_once_to_matching_editor() {
        let now = Instant::now();
        let mut scope = scope(EPOCH);
        scope.target = Target::Artwork {
            record_id: " npc ".into(),
            slot: ArtworkSlot::NpcPortrait,
        };
        let mut controller = Controller::new(7, EPOCH.into()).unwrap();
        start(&mut controller, &scope, now);
        let poll = successful_poll(&mut controller, &scope, now);
        let take = controller
            .next(now + POLL_INTERVAL, true, Some(&scope))
            .unwrap()
            .unwrap();
        let image = real_image();
        let mut bad = image.clone();
        bad["width"] = json!(4);
        assert!(take.decode(taken(bad)).is_err());
        let mut bad = image.clone();
        bad["path"] = json!("/private");
        assert!(take.decode(taken(bad)).is_err());
        let mut bad = image.clone();
        bad["dataUrl"] = json!("data:image/webp;base64,AAAA");
        assert!(take.decode(taken(bad)).is_err());
        let wrong = json!({"operation":{"hostEpoch":EPOCH,"operationId":OTHER},"image":image});
        assert!(take.decode(wrong).is_err());
        let reply = take.decode(taken(image.clone())).unwrap();
        let Outcome::Prepared {
            ticket,
            image: prepared,
        } = controller.complete(&take, reply, Some(&scope), now)
        else {
            panic!("expected candidate")
        };
        assert!(ticket.matches(&scope));
        let (url, width, height) = prepared.into_parts();
        assert_eq!(json!({"dataUrl":url,"width":width,"height":height}), image);
        assert!(!controller.occupied());
        assert_eq!(
            controller.complete(
                &poll,
                poll.decode(snapshot(EPOCH, OP, json!({"status":"succeeded"})))
                    .unwrap(),
                Some(&scope),
                now
            ),
            Outcome::Ignored
        );
    }

    #[test]
    fn decoded_reply_cannot_be_substituted_across_tickets() {
        let now = Instant::now();
        let scope = scope(EPOCH);
        let mut controller = Controller::new(7, EPOCH.into()).unwrap();
        let first = controller.begin(scope.clone(), now).unwrap();
        let reply = first
            .decode(snapshot(EPOCH, OP, json!({"status":"running"})))
            .unwrap();
        assert!(matches!(
            controller.fail(&first, Failure::BeforeSend("not sent".into()), Some(&scope)),
            Outcome::Failed(_)
        ));
        let second = controller.begin(scope.clone(), now).unwrap();
        assert!(matches!(
            controller.complete(&second, reply, Some(&scope), now),
            Outcome::Blocked(_)
        ));
    }

    #[test]
    fn exact_slot_policy_and_unknown_start_rejection_are_conservative() {
        for (slot, clean) in [
            (ArtworkSlot::NpcBanner, false),
            (ArtworkSlot::NpcPortrait, true),
            (ArtworkSlot::NpcToken, false),
            (ArtworkSlot::LocationBanner, false),
            (ArtworkSlot::LocationImage, true),
            (ArtworkSlot::FactionImage, true),
            (ArtworkSlot::ItemImage, false),
        ] {
            assert_eq!(
                Target::Artwork {
                    record_id: " exact ".into(),
                    slot
                }
                .clean_public(),
                clean
            );
        }
        assert!(Target::SceneDraft { scene_id: None }.clean_public());
        for field in [
            NoteField::NpcNotes,
            NoteField::SessionWhereLeftOff,
            NoteField::SessionPrep,
            NoteField::SessionHappened,
            NoteField::SessionSummary,
            NoteField::ThreadCurrentSituation,
            NoteField::ThreadGmPossibilities,
        ] {
            assert!(
                !Target::Note {
                    record_id: "notes".into(),
                    field,
                    selection_digest: [0; 32]
                }
                .clean_public()
            );
        }
        let now = Instant::now();
        let scope = scope(EPOCH);
        let mut controller = Controller::new(7, EPOCH.into()).unwrap();
        let request = controller.begin(scope.clone(), now).unwrap();
        assert!(matches!(
            controller.fail(
                &request,
                Failure::Rejected {
                    code: "future_error".into(),
                    message: "unknown effect".into()
                },
                Some(&scope)
            ),
            Outcome::Blocked(_)
        ));
        let mut controller = Controller::new(7, EPOCH.into()).unwrap();
        start(&mut controller, &scope, now);
        successful_poll(&mut controller, &scope, now);
        let ticket = controller.job.as_ref().unwrap().ticket.clone();
        assert!(controller.cancel(&ticket));
        let cancel = controller
            .next(now + POLL_INTERVAL, true, Some(&scope))
            .unwrap()
            .unwrap();
        // A retained successful result is discarded synchronously by core.
        // It cannot go back to an actively converting worker.
        assert!(matches!(
            ack(
                &mut controller,
                &cancel,
                json!({"status":"cancelRequested"}),
                Some(&scope),
                now
            ),
            Outcome::Blocked(_)
        ));
    }

    #[test]
    fn note_selection_and_host_generation_changes_are_stale_not_new_output() {
        let now = Instant::now();
        let mut scope = scope(EPOCH);
        scope.target = Target::Note {
            record_id: " exact note ".into(),
            field: NoteField::SessionPrep,
            selection_digest: [1; 32],
        };
        let mut controller = Controller::new(7, EPOCH.into()).unwrap();
        let start = start(&mut controller, &scope, now);
        let mut shifted = scope.clone();
        shifted.target = Target::Note {
            record_id: " exact note ".into(),
            field: NoteField::SessionPrep,
            selection_digest: [2; 32],
        };
        assert!(
            controller
                .next(now, false, Some(&shifted))
                .unwrap()
                .is_none()
        );
        assert!(controller.cancellation_pending());
        let cancel = controller.next(now, true, Some(&shifted)).unwrap().unwrap();
        assert_eq!(cancel.method(), "operation.cancel");
        assert_eq!(
            ack(
                &mut controller,
                &cancel,
                json!({"status":"canceled"}),
                Some(&shifted),
                now
            ),
            Outcome::Discarded
        );
        let request = controller.begin(scope.clone(), now).unwrap();
        assert!(!controller.cancel(start.ticket()));
        let mut switched = scope.clone();
        switched.host_generation = 8;
        switched.host_epoch = OTHER.into();
        assert!(controller.next(now, true, Some(&switched)).is_err());
        assert!(controller.blocked().is_some());
        assert_eq!(
            controller.fail(
                &request,
                Failure::Uncertain("old callback".into()),
                Some(&scope)
            ),
            Outcome::Ignored
        );
    }

    #[test]
    fn clean_public_candidate_rejects_ancillary_container_metadata() {
        let image = real_image();
        let url = image["dataUrl"].as_str().unwrap();
        let mut bytes = STANDARD.decode(url.strip_prefix(HEADER).unwrap()).unwrap();
        bytes.extend_from_slice(b"JUNK");
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        let size = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&size.to_le_bytes());
        let candidate = ImageWire {
            data_url: format!("{HEADER}{}", STANDARD.encode(bytes)),
            width: 3,
            height: 2,
        };
        assert!(Prepared::verify(candidate, true).is_err());
    }

    /// Explicit stable host path only. Synthetic in-memory campaign, never
    /// the user's package or a shared desktop process.
    #[test]
    #[ignore = "set CAMPAIGN_IMAGE_JOB_TEST_HOST to an explicitly selected stable general CLI"]
    fn actual_owned_host_prepare_take_cancel_and_semantic_state_isolation() {
        use std::io::{BufRead, BufReader, Write};
        use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
        struct Host {
            child: Child,
            input: Option<ChildStdin>,
            output: BufReader<ChildStdout>,
            id: u64,
        }
        impl Host {
            fn call(&mut self, method: &str, params: Value) -> Value {
                self.id += 1;
                writeln!(
                    self.input.as_mut().unwrap(),
                    "{}",
                    json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params})
                )
                .unwrap();
                self.input.as_mut().unwrap().flush().unwrap();
                let mut line = String::new();
                assert!(self.output.read_line(&mut line).unwrap() > 0);
                let response: Value = serde_json::from_str(&line).unwrap();
                assert_eq!(response["id"], self.id);
                assert!(response.get("error").is_none(), "{method}: {response}");
                response["result"].clone()
            }
            fn execute(&mut self, request: &Request, bytes: &[u8]) -> Reply {
                let params = if request.method() == "operation.start" {
                    serde_json::to_value(request.start_params(bytes).unwrap()).unwrap()
                } else {
                    serde_json::to_value(request.identity_params().unwrap()).unwrap()
                };
                request.decode(self.call(request.method(), params)).unwrap()
            }
        }
        impl Drop for Host {
            fn drop(&mut self) {
                self.input.take();
                // Normally EOF exits promptly; ensure a panic never leaks our child.
                let _ = self.child.kill();
                let _ = self.child.wait();
            }
        }
        let executable =
            std::env::var_os("CAMPAIGN_IMAGE_JOB_TEST_HOST").expect("explicit stable-host path");
        let mut child = Command::new(executable)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut host = Host {
            input: child.stdin.take(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
            id: 0,
        };
        let created = host.call(
            "campaign.new",
            json!({"name":"Synthetic pure image job","expectedRevision":0}),
        );
        let baseline = host.call("state.subscribe", json!({}));
        let epoch = baseline["cursor"]["hostEpoch"].as_str().unwrap();
        let mut scope = scope(epoch);
        scope.campaign_id = created["campaign"]["id"].as_str().unwrap().into();
        scope.campaign_revision = created["revision"].as_u64().unwrap();
        scope.package_path = None;
        let before = host.call("campaign.inspect", json!({}));
        let bytes = STANDARD.decode(PNG).unwrap();
        let mut controller = Controller::new(7, epoch.into()).unwrap();
        let mut run = |controller: &mut Controller, cancel: bool| {
            let start = controller.begin(scope.clone(), Instant::now()).unwrap();
            let reply = host.execute(&start, &bytes);
            assert_eq!(
                controller.complete(&start, reply, Some(&scope), Instant::now()),
                Outcome::Pending
            );
            if cancel {
                assert!(controller.cancel(start.ticket()));
            }
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                assert!(
                    Instant::now() < deadline,
                    "image operation terminal timeout"
                );
                let Some(request) = controller.next(Instant::now(), true, Some(&scope)).unwrap()
                else {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let reply = host.execute(&request, &bytes);
                let outcome = controller.complete(&request, reply, Some(&scope), Instant::now());
                if outcome != Outcome::Pending {
                    break outcome;
                }
            }
        };
        let Outcome::Prepared { image, .. } = run(&mut controller, false) else {
            panic!("expected verified candidate")
        };
        let (url, width, height) = image.into_parts();
        assert_eq!((width, height), (3, 2));
        assert_eq!(run(&mut controller, true), Outcome::Discarded);
        drop(run);
        assert_eq!(
            host.call("asset.prepareImage", json!({"base64":PNG})),
            json!({"dataUrl":url,"width":width,"height":height})
        );
        assert_eq!(host.call("campaign.inspect", json!({})), before);
        assert_eq!(host.call("state.subscribe", json!({})), baseline);
        assert_eq!(host.call("presentation.live", json!({})), Value::Null);
        assert!(!controller.occupied());
    }
}
