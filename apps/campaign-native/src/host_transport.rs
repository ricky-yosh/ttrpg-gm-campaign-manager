//! Owned, serial JSON-RPC child transport for use off the UI thread.
//!
//! Bounds apply to serialized bytes including the NDJSON newline, not total
//! deserialized memory. Deadlines cover pipe write and response receive, not
//! synchronous serialization/deserialization CPU time. No process-tree
//! management or automatic retry: only the child we spawned is terminated.
//! An unacknowledged request may already have applied; preserve draft and
//! reconcile explicitly. A rejected RPC carries authoritative error data.

#[path = "request_deadlines.rs"]
mod request_deadlines;
use base64::{Engine, engine::general_purpose::STANDARD};
use request_deadlines::Policy;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    pub request_bytes: usize,
    pub response_bytes: usize,
    deadlines: Policy,
    pub shutdown_grace: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            // Match the host input limit, conservatively including newline.
            request_bytes: 16 * 1024 * 1024,
            // Each frame remains bounded. Opt-in aggregate responses use
            // ordered continuations within the original request deadline.
            response_bytes: 128 * 1024 * 1024,
            deadlines: Policy::default(),
            shutdown_grace: Duration::from_secs(2),
        }
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum TransportError {
    BeforeSend(String),
    Rejected(RpcError),
    Uncertain(String),
}

#[derive(Serialize)]
struct Request<'a, P> {
    jsonrpc: &'static str,
    id: u64,
    method: &'a str,
    params: P,
    #[serde(
        rename = "acceptResponseChunks",
        skip_serializing_if = "std::ops::Not::not"
    )]
    accept_response_chunks: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Response {
    jsonrpc: String,
    id: u64,
    #[serde(default, deserialize_with = "present_field")]
    result: Option<Value>,
    #[serde(default, deserialize_with = "present_field")]
    error: Option<Value>,
    #[serde(default, deserialize_with = "present_chunk_header")]
    chunked: Option<ChunkHeader>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ChunkHeader {
    total_bytes: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChunkFrame {
    jsonrpc: String,
    id: u64,
    chunk: Chunk,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chunk {
    offset: u64,
    data: String,
}

fn present_chunk_header<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<ChunkHeader>, D::Error> {
    ChunkHeader::deserialize(deserializer).map(Some)
}

const CHUNK_BYTES: usize = 1024 * 1024;

fn accepts_response_chunks(method: &str) -> bool {
    matches!(
        method,
        "campaign.inspect"
            | "campaign.new"
            | "campaign.open"
            | "campaign.save"
            | "recovery.restore"
            | "npc.list"
            | "location.list"
            | "faction.list"
            | "thread.list"
            | "session.list"
            | "item.list"
            | "map.list"
            | "creature.definition.list"
            | "creature.instance.list"
    )
}

// The JSON reader consumes one independently bounded chunk at a time. Never
// preallocate based on the claimed aggregate length, and never replay a
// request. The existing absolute request deadline applies to every chunk.
struct ChunkReader<'a> {
    frames: &'a Receiver<PipeResult<Vec<u8>>>,
    deadline: Instant,
    id: u64,
    total: u64,
    offset: u64,
    buffered: io::Cursor<Vec<u8>>,
}

impl Read for ChunkReader<'_> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }
        let count = self.buffered.read(output)?;
        if count != 0 || self.offset == self.total {
            return Ok(count);
        }
        let line = receive(self.frames, self.deadline)
            .map_err(|error| io::Error::other(format!("{error:?}")))?;
        let frame: ChunkFrame = serde_json::from_slice(&line).map_err(io::Error::other)?;
        let expected = usize::try_from((self.total - self.offset).min(CHUNK_BYTES as u64))
            .expect("bounded chunk length");
        if frame.jsonrpc != "2.0"
            || frame.id != self.id
            || frame.chunk.offset != self.offset
            || frame.chunk.data.len() != expected.div_ceil(3) * 4
        {
            return Err(io::Error::other("Unexpected aggregate response chunk."));
        }
        let bytes = STANDARD
            .decode(frame.chunk.data)
            .map_err(io::Error::other)?;
        if bytes.len() != expected {
            return Err(io::Error::other("Invalid aggregate response chunk length."));
        }
        self.offset += expected as u64;
        self.buffered = io::Cursor::new(bytes);
        self.buffered.read(output)
    }
}

// Distinguish a missing result/error from a legitimate JSON null result.
fn present_field<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

struct BoundedBytes {
    bytes: Vec<u8>,
    limit: usize,
}

impl Write for BoundedBytes {
    fn write(&mut self, input: &[u8]) -> io::Result<usize> {
        if input.len() > self.limit.saturating_sub(self.bytes.len()) {
            return Err(io::Error::other("Request exceeds configured byte limit."));
        }
        self.bytes.extend_from_slice(input);
        Ok(input.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Reject an overlong or unfinished frame before unbounded allocation.
fn read_frame(input: &mut impl BufRead, limit: usize) -> io::Result<Vec<u8>> {
    let mut line = Vec::new();
    loop {
        let buffer = input.fill_buf()?;
        if buffer.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Host output ended before a complete response.",
            ));
        }
        let end = buffer.iter().position(|byte| *byte == b'\n');
        let count = end.map_or(buffer.len(), |index| index + 1);
        if count > limit.saturating_sub(line.len()) {
            return Err(io::Error::other("Response exceeds configured byte limit."));
        }
        line.extend_from_slice(&buffer[..count]);
        input.consume(count);
        if end.is_some() {
            return Ok(line);
        }
    }
}

type PipeResult<T> = Result<T, String>;

/// Read-only status for the one owned child associated with a worker
/// generation. A closed pipe/transport, kill request, or elapsed timeout
/// does NOT imply a waited exit. Only the owning Child can publish that.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TerminationStatus {
    AwaitingSpawn,
    /// Another thread is publishing a tiny monitor transition; poll again.
    ObservationPending,
    Spawning,
    Owned {
        pid: u32,
    },
    Waiting {
        pid: u32,
    },
    ReaperPending {
        pid: u32,
    },
    ReaperFailed {
        pid: u32,
    },
    /// Spawn was not attempted or Command::spawn returned no owned Child.
    /// No live child handle was transferred to this transport.
    NeverSpawned,
    Waited {
        pid: u32,
        status: ExitStatus,
    },
    /// Unexpected unwind/monitor failure: no receipt, no restart authority.
    Unconfirmed,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ExitEvidence {
    NeverSpawned,
    Waited { pid: u32, status: ExitStatus },
}
/// Future restart adapter consumes only this evidence, plus the exact old
/// worker join. It must never infer termination from Transport::is_closed().
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TerminationReceipt {
    pub generation: u64,
    pub exit: ExitEvidence,
}

#[derive(Clone)]
pub(crate) struct TerminationMonitor {
    generation: u64,
    status: Arc<Mutex<TerminationStatus>>,
}
impl TerminationMonitor {
    /// Create a read-only UI-side monitor and a single-use, noncloneable
    /// worker-side spawn permit. Dropping an unattempted permit (including
    /// worker initialization never running) proves no child was acquired.
    pub(crate) fn new(generation: u64) -> Result<(Self, SpawnPermit), String> {
        if generation == 0 {
            return Err("Invalid owned-host generation.".into());
        }
        let monitor = Self {
            generation,
            status: Arc::new(Mutex::new(TerminationStatus::AwaitingSpawn)),
        };
        Ok((
            monitor.clone(),
            SpawnPermit {
                monitor,
                stage: PermitStage::Unused,
            },
        ))
    }
    #[allow(dead_code)] // Future restart UI observes this without blocking or owning the Child.
    pub(crate) fn status(&self) -> TerminationStatus {
        match self.status.try_lock() {
            Ok(status) => status.clone(),
            Err(std::sync::TryLockError::WouldBlock) => TerminationStatus::ObservationPending,
            Err(std::sync::TryLockError::Poisoned(_)) => TerminationStatus::Unconfirmed,
        }
    }
    #[allow(dead_code)] // Future restart UI also requires the exact old-worker join receipt.
    pub(crate) fn receipt(&self) -> Option<TerminationReceipt> {
        let exit = match self.status() {
            TerminationStatus::NeverSpawned => ExitEvidence::NeverSpawned,
            TerminationStatus::Waited { pid, status } => ExitEvidence::Waited { pid, status },
            _ => return None,
        };
        Some(TerminationReceipt {
            generation: self.generation,
            exit,
        })
    }
    fn set(&self, status: TerminationStatus) {
        // A poisoned monitor never authorizes a restart. Terminal evidence
        // cannot be overwritten, and Waited is only produced by waited().
        use TerminationStatus::*;
        if let Ok(mut current) = self.status.lock() {
            if matches!(
                *current,
                NeverSpawned | Waited { .. } | ReaperFailed { .. } | Unconfirmed
            ) {
                return;
            }
            let allowed = match (&*current, &status) {
                (AwaitingSpawn, Spawning | NeverSpawned | Unconfirmed) => true,
                (Spawning, NeverSpawned | Unconfirmed) => true,
                (Spawning, Owned { pid }) => *pid != 0,
                (
                    Owned { pid: a } | Waiting { pid: a },
                    Waiting { pid: b } | ReaperPending { pid: b },
                ) => a == b,
                (ReaperPending { pid: a }, ReaperFailed { pid: b }) => a == b,
                _ => false,
            };
            *current = if allowed { status } else { Unconfirmed };
        }
    }
    fn waited(&self, pid: u32, status: ExitStatus) {
        if let Ok(mut current) = self.status.lock()
            && matches!(*current,TerminationStatus::Owned{pid:p}|TerminationStatus::Waiting{pid:p}|TerminationStatus::ReaperPending{pid:p} if p==pid)
        {
            *current = TerminationStatus::Waited { pid, status };
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum PermitStage {
    Unused,
    Attempted,
    Completed,
}
/// The monitor cannot spawn or create an exit receipt. Only this unique
/// permit, passed into the worker's actual owned spawn, acquires a Child.
pub(crate) struct SpawnPermit {
    monitor: TerminationMonitor,
    stage: PermitStage,
}
impl SpawnPermit {
    fn spawn(mut self, command: &mut Command) -> io::Result<(Child, TerminationMonitor)> {
        self.stage = PermitStage::Attempted;
        self.monitor.set(TerminationStatus::Spawning);
        match command.spawn() {
            Ok(child) => {
                self.monitor
                    .set(TerminationStatus::Owned { pid: child.id() });
                self.stage = PermitStage::Completed;
                Ok((child, self.monitor.clone()))
            }
            Err(error) => {
                // std returned no owned Child. No later transport can be
                // attached to or infer anything from a PID.
                self.monitor.set(TerminationStatus::NeverSpawned);
                self.stage = PermitStage::Completed;
                Err(error)
            }
        }
    }
}
impl Drop for SpawnPermit {
    fn drop(&mut self) {
        match self.stage {
            PermitStage::Unused => self.monitor.set(TerminationStatus::NeverSpawned),
            PermitStage::Attempted => self.monitor.set(TerminationStatus::Unconfirmed),
            PermitStage::Completed => {}
        }
    }
}

pub(crate) struct Transport {
    child: Option<Child>,
    termination: TerminationMonitor,
    writer: Option<SyncSender<Vec<u8>>>,
    written: Option<Receiver<PipeResult<()>>>,
    frames: Option<Receiver<PipeResult<Vec<u8>>>>,
    next_id: u64,
    limits: Limits,
}

impl Transport {
    pub(crate) fn spawn(command: &mut Command, limits: Limits) -> Result<Self, TransportError> {
        // Existing callers keep their semantics. A future restart adapter
        // creates the per-generation monitor/permit before worker startup.
        let (_, permit) = TerminationMonitor::new(1).expect("static host generation");
        Self::spawn_monitored(command, limits, permit)
    }
    pub(crate) fn spawn_monitored(
        command: &mut Command,
        limits: Limits,
        permit: SpawnPermit,
    ) -> Result<Self, TransportError> {
        if limits.request_bytes == 0
            || limits.response_bytes == 0
            || limits.shutdown_grace.is_zero()
        {
            return Err(TransportError::BeforeSend(
                "Invalid transport limits.".into(),
            ));
        }
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        let (mut child, termination) = permit
            .spawn(command)
            .map_err(|error| TransportError::BeforeSend(error.to_string()))?;
        let mut stdin = child.stdin.take().expect("configured piped stdin");
        let stdout = child.stdout.take().expect("configured piped stdout");
        let (writer, writes) = mpsc::sync_channel::<Vec<u8>>(1);
        let (ack, written) = mpsc::sync_channel(1);
        let (responses, frames) = mpsc::sync_channel(1);

        let spawn_writer = thread::Builder::new()
            .name("campaign-host-stdin".into())
            .spawn(move || {
                while let Ok(request) = writes.recv() {
                    let result = stdin
                        .write_all(&request)
                        .and_then(|()| stdin.flush())
                        .map_err(|error| error.to_string());
                    let failed = result.is_err();
                    if ack.send(result).is_err() || failed {
                        break;
                    }
                }
            });
        if let Err(error) = spawn_writer {
            let _ = terminate(child, limits.shutdown_grace, &termination);
            return Err(TransportError::BeforeSend(error.to_string()));
        }
        let spawn_reader = thread::Builder::new()
            .name("campaign-host-stdout".into())
            .spawn(move || {
                let mut input = BufReader::new(stdout);
                loop {
                    let result = read_frame(&mut input, limits.response_bytes)
                        .map_err(|error| error.to_string());
                    let failed = result.is_err();
                    if responses.send(result).is_err() || failed {
                        break;
                    }
                }
            });
        if let Err(error) = spawn_reader {
            drop(writer);
            drop(written);
            let _ = terminate(child, limits.shutdown_grace, &termination);
            return Err(TransportError::BeforeSend(error.to_string()));
        }

        Ok(Self {
            child: Some(child),
            termination,
            writer: Some(writer),
            written: Some(written),
            frames: Some(frames),
            next_id: 1,
            limits,
        })
    }

    /// Serial operation. Once the write has been queued, any transport or
    /// protocol failure is uncertain, poisons the transport, and kills/reaps
    /// the owned host. Callers must not automatically retry.
    pub(crate) fn call<P: Serialize, T: DeserializeOwned>(
        &mut self,
        method: &str,
        params: P,
    ) -> Result<T, TransportError> {
        let writer = self
            .writer
            .as_ref()
            .ok_or_else(|| TransportError::BeforeSend("Host is closed.".into()))?;
        let id = self.next_id;
        let next_id = id
            .checked_add(1)
            .ok_or_else(|| TransportError::BeforeSend("Request identifier exhausted.".into()))?;
        let mut buffer = BoundedBytes {
            bytes: Vec::new(),
            limit: self.limits.request_bytes,
        };
        serde_json::to_writer(
            &mut buffer,
            &Request {
                jsonrpc: "2.0",
                id,
                method,
                params,
                accept_response_chunks: accepts_response_chunks(method),
            },
        )
        .map_err(|error| TransportError::BeforeSend(error.to_string()))?;
        buffer
            .write_all(b"\n")
            .map_err(|error| TransportError::BeforeSend(error.to_string()))?;
        let deadline = Instant::now()
            .checked_add(self.limits.deadlines.timeout(method))
            .ok_or_else(|| TransportError::BeforeSend("Invalid request deadline.".into()))?;
        if writer.try_send(buffer.bytes).is_err() {
            let _ = self.abort();
            return Err(TransportError::BeforeSend(
                "Host writer is unavailable.".into(),
            ));
        }
        self.next_id = next_id;
        let result = (|| {
            receive(self.written.as_ref().expect("active writer"), deadline)?;
            let line = receive(self.frames.as_ref().expect("active reader"), deadline)?;
            let mut response: Response = serde_json::from_slice(&line).map_err(|error| {
                TransportError::Uncertain(format!("Malformed response: {error}"))
            })?;
            if response.jsonrpc != "2.0" || response.id != id {
                return Err(TransportError::Uncertain(
                    "Unexpected response envelope.".into(),
                ));
            }
            if let Some(header) = response.chunked.take() {
                if !accepts_response_chunks(method)
                    || header.total_bytes == 0
                    || response.result.is_some()
                    || response.error.is_some()
                {
                    return Err(TransportError::Uncertain(
                        "Unexpected aggregate response header.".into(),
                    ));
                }
                let reader = ChunkReader {
                    frames: self.frames.as_ref().expect("active reader"),
                    deadline,
                    id,
                    total: header.total_bytes,
                    offset: 0,
                    buffered: io::Cursor::new(Vec::new()),
                };
                response = serde_json::from_reader(BufReader::new(reader)).map_err(|error| {
                    TransportError::Uncertain(format!("Malformed aggregate response: {error}"))
                })?;
                if response.jsonrpc != "2.0"
                    || response.id != id
                    || response.chunked.is_some()
                    || response.result.is_none()
                    || response.error.is_some()
                {
                    return Err(TransportError::Uncertain(
                        "Unexpected completed aggregate response.".into(),
                    ));
                }
            }
            match (response.result, response.error) {
                (Some(result), None) => serde_json::from_value(result).map_err(|error| {
                    TransportError::Uncertain(format!("Unsupported response: {error}"))
                }),
                (None, Some(error)) => {
                    let error = serde_json::from_value(error).map_err(|error| {
                        TransportError::Uncertain(format!("Malformed RPC error: {error}"))
                    })?;
                    Err(TransportError::Rejected(error))
                }
                _ => Err(TransportError::Uncertain(
                    "Invalid response result/error.".into(),
                )),
            }
        })();
        match result {
            Err(TransportError::Uncertain(reason)) => {
                let reason = match self.abort() {
                    Ok(()) => reason,
                    Err(error) => format!("{reason}; owned host termination failed: {error}"),
                };
                Err(TransportError::Uncertain(reason))
            }
            other => other,
        }
    }

    /// Graceful EOF and bounded wait, followed by termination if necessary.
    /// A kill/reap failure is surfaced: the process is handed to a reaper
    /// thread rather than allowing an indefinite synchronous wait.
    pub(crate) fn shutdown(&mut self) -> io::Result<Option<ExitStatus>> {
        self.close_pipes();
        let Some(mut child) = self.child.take() else {
            return Ok(None);
        };
        let pid = child.id();
        self.termination.set(TerminationStatus::Waiting { pid });
        match wait_until(&mut child, self.limits.shutdown_grace) {
            Ok(Some(status)) => {
                self.termination.waited(pid, status);
                Ok(Some(status))
            }
            Ok(None) => terminate(child, self.limits.shutdown_grace, &self.termination).map(Some),
            Err(error) => {
                let _ = terminate(child, self.limits.shutdown_grace, &self.termination);
                Err(error)
            }
        }
    }

    fn close_pipes(&mut self) {
        self.writer.take();
        self.written.take();
        self.frames.take();
    }

    fn abort(&mut self) -> io::Result<()> {
        self.close_pipes();
        if let Some(child) = self.child.take() {
            terminate(child, self.limits.shutdown_grace, &self.termination)?;
        }
        Ok(())
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.child.is_none() && self.writer.is_none()
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        let _ = self.abort();
    }
}

fn receive<T>(channel: &Receiver<PipeResult<T>>, deadline: Instant) -> Result<T, TransportError> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(TransportError::Uncertain("Host request timed out.".into()));
    }
    channel
        .recv_timeout(remaining)
        .map_err(|error| {
            TransportError::Uncertain(match error {
                RecvTimeoutError::Timeout => "Host request timed out.".into(),
                RecvTimeoutError::Disconnected => "Host pipe closed unexpectedly.".into(),
            })
        })?
        .map_err(TransportError::Uncertain)
}

fn wait_until(child: &mut Child, timeout: Duration) -> io::Result<Option<ExitStatus>> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        let remaining = timeout.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            return Ok(None);
        }
        thread::sleep(remaining.min(Duration::from_millis(10)));
    }
}

fn terminate(
    mut child: Child,
    timeout: Duration,
    monitor: &TerminationMonitor,
) -> io::Result<ExitStatus> {
    let pid = child.id();
    monitor.set(TerminationStatus::Waiting { pid });
    let result = (|| {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        child.kill()?;
        wait_until(&mut child, timeout)?.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::TimedOut,
                "Host did not exit after termination.",
            )
        })
    })();
    match result {
        Ok(status) => {
            monitor.waited(pid, status);
            Ok(status)
        }
        Err(error) => {
            // Never wait indefinitely on the caller. The monitor survives
            // the transport and reports an actual waited exit only if the
            // detached owned-child reaper succeeds.
            defer_reap(child, monitor);
            Err(error)
        }
    }
}
fn defer_reap(mut child: Child, monitor: &TerminationMonitor) {
    let pid = child.id();
    monitor.set(TerminationStatus::ReaperPending { pid });
    let receipt = monitor.clone();
    if thread::Builder::new()
        .name("campaign-host-reaper".into())
        .spawn(move || {
            let _ = child.kill();
            match child.wait() {
                Ok(status) => receipt.waited(pid, status),
                Err(_) => receipt.set(TerminationStatus::ReaperFailed { pid }),
            }
        })
        .is_err()
    {
        // No wait evidence. A failed reaper launch must never authorize
        // another owned host or pretend the earlier process exited.
        monitor.set(TerminationStatus::ReaperFailed { pid });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn bounded_frame_preserves_next_line_and_rejects_partial_or_oversized() {
        let mut input = BufReader::with_capacity(2, &b"123\n456\n"[..]);
        assert_eq!(read_frame(&mut input, 4).unwrap(), b"123\n");
        assert_eq!(read_frame(&mut input, 4).unwrap(), b"456\n");
        assert!(read_frame(&mut &b"1234\n"[..], 4).is_err());
        assert!(read_frame(&mut &b"123"[..], 4).is_err());
    }

    #[cfg(unix)]
    fn fixture(script: &str, limits: Limits) -> Transport {
        Transport::spawn(Command::new("sh").arg("-c").arg(script), limits).unwrap()
    }

    #[cfg(unix)]
    fn limits() -> Limits {
        Limits {
            response_bytes: 1024,
            request_bytes: 1024,
            deadlines: Policy::bounded(
                Duration::from_millis(250),
                Duration::from_millis(250),
                Duration::from_millis(250),
            )
            .unwrap(),
            shutdown_grace: Duration::from_millis(250),
        }
    }

    #[cfg(unix)]
    #[test]
    fn opted_in_aggregate_can_exceed_one_frame_without_losing_exact_json() {
        // Use a scaled transport limit but real 1 MiB continuation frames.
        let result = json!({"notes": ["a".repeat(2 * CHUNK_BYTES), "Unicode 🗺️"]});
        let mut command = Command::new("python3");
        command.args(["-c", r#"
import base64,json,sys
r=json.loads(sys.stdin.readline())
assert r['acceptResponseChunks'] is True
payload=json.dumps({'jsonrpc':'2.0','id':r['id'],'result':{'notes':['a'*(2*1024*1024),'Unicode 🗺️']}},ensure_ascii=False).encode()
print(json.dumps({'jsonrpc':'2.0','id':r['id'],'chunked':{'totalBytes':len(payload)}}),flush=True)
for offset in range(0,len(payload),1024*1024):
    print(json.dumps({'jsonrpc':'2.0','id':r['id'],'chunk':{'offset':offset,'data':base64.b64encode(payload[offset:offset+1024*1024]).decode()}}),flush=True)
r=json.loads(sys.stdin.readline())
assert 'acceptResponseChunks' not in r
print(json.dumps({'jsonrpc':'2.0','id':r['id'],'result':42}),flush=True)
sys.stdin.read()
"#]);
        let config = Limits {
            response_bytes: 2 * CHUNK_BYTES,
            ..Limits::default()
        };
        let mut host = Transport::spawn(&mut command, config).unwrap();
        assert_eq!(
            host.call::<_, Value>("campaign.inspect", json!({}))
                .unwrap(),
            result
        );
        assert_eq!(
            host.call::<_, Value>("history.status", json!({})).unwrap(),
            42
        );
        assert!(host.shutdown().unwrap().unwrap().success());
    }

    #[cfg(unix)]
    #[test]
    fn malformed_continuations_are_uncertain_and_never_retried() {
        let good = STANDARD.encode(br#"{"jsonrpc":"2.0","id":1,"result":null}"#);
        let len = STANDARD.decode(&good).unwrap().len();
        for (method, header, chunk) in [
            (
                "campaign.open",
                json!({"totalBytes":len}),
                json!({"offset":1,"data":good}),
            ),
            (
                "campaign.save",
                json!({"totalBytes":len}),
                json!({"offset":0,"data":"AAAA"}),
            ),
            (
                "campaign.inspect",
                json!({"totalBytes":0}),
                json!({"offset":0,"data":good}),
            ),
            (
                "history.status",
                json!({"totalBytes":len}),
                json!({"offset":0,"data":good}),
            ),
        ] {
            let script = format!(
                "read -r line; printf '%s\\n' '{}' '{}'",
                json!({"jsonrpc":"2.0","id":1,"chunked":header}),
                json!({"jsonrpc":"2.0","id":1,"chunk":chunk})
            );
            let mut host = fixture(&script, limits());
            assert!(matches!(
                host.call::<_, Value>(method, json!({})),
                Err(TransportError::Uncertain(_))
            ));
            assert!(host.is_closed());
        }
    }

    #[cfg(unix)]
    #[test]
    fn typed_rejection_preserves_data_and_connection_preflight_does_not_consume_id() {
        let mut host = fixture(
            r#"read -r line
printf '%s\n' '{"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"Conflict","data":{"publishedPath":"fixture"}}}'
read -r line
printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"value":42}}'
read -r line; exit 0"#,
            limits(),
        );
        assert!(matches!(
            host.call::<_, Value>("fixture", json!("x".repeat(2048))),
            Err(TransportError::BeforeSend(_))
        ));
        assert_eq!(
            host.call::<_, Value>("fixture", json!({})),
            Err(TransportError::Rejected(RpcError {
                code: -32000,
                message: "Conflict".into(),
                data: Some(json!({"publishedPath":"fixture"}))
            }))
        );
        assert_eq!(
            host.call::<_, Value>("fixture", json!({})).unwrap(),
            json!({"value":42})
        );
        assert!(host.shutdown().unwrap().unwrap().success());
        assert!(host.is_closed());
    }

    #[cfg(unix)]
    #[test]
    fn malformed_wrong_id_partial_oversize_and_lost_responses_poison_host() {
        for script in [
            "read -r line; printf '%s\\n' invalid",
            r#"read -r line; printf '%s\n' '{"jsonrpc":"2.0","id":9,"result":null}'"#,
            r#"read -r line; printf '%s' '{"jsonrpc":"2.0","id":1,"result":null}'"#,
            "read -r line; printf '%02000d\\n' 0",
            "read -r line",
            r#"read -r line; printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":3}'"#,
            r#"read -r line; printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":"first","result":"second"}'"#,
            r#"read -r line; printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":"ok","extra":true}'"#,
        ] {
            let mut host = fixture(script, limits());
            assert!(matches!(
                host.call::<_, String>("fixture", json!({})),
                Err(TransportError::Uncertain(_))
            ));
            assert!(host.is_closed());
            assert!(matches!(
                host.call::<_, Value>("fixture", json!({})),
                Err(TransportError::BeforeSend(_))
            ));
        }
    }

    #[cfg(unix)]
    #[test]
    fn null_result_and_bounded_shutdown_of_unresponsive_owned_child() {
        let mut host = fixture(
            r#"read -r line; printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":null}'; while :; do :; done"#,
            limits(),
        );
        assert_eq!(
            host.call::<_, Value>("fixture", json!({})).unwrap(),
            Value::Null
        );
        let started = Instant::now();
        let status = host.shutdown().unwrap().unwrap();
        assert!(!status.success());
        assert!(started.elapsed() < Duration::from_secs(3));
        assert!(host.is_closed());
        assert!(host.shutdown().unwrap().is_none());
    }

    #[cfg(unix)]
    #[test]
    fn timeout_covers_response_and_blocked_write_and_reaps_owned_child() {
        for (script, payload) in [
            ("read -r line; while :; do :; done", json!({})),
            ("while :; do :; done", json!("x".repeat(2 * 1024 * 1024))),
        ] {
            let mut config = limits();
            config.request_bytes = 4 * 1024 * 1024;
            let mut host = fixture(script, config);
            let start = Instant::now();
            assert!(matches!(
                host.call::<_, Value>("fixture", payload),
                Err(TransportError::Uncertain(_))
            ));
            assert!(start.elapsed() < Duration::from_secs(3));
            assert!(host.is_closed());
        }
    }
}

#[cfg(all(test, unix))]
mod deadline_transport_tests {
    use super::*;
    use serde_json::json;

    fn delayed_host(delay: &str) -> Transport {
        // Launch the delay script directly as the owned child; no shell subprocess.
        let mut command = Command::new("python3");
        command.args(["-c", "import json,sys,time\nr=json.loads(sys.stdin.readline());time.sleep(float(sys.argv[1]));print(json.dumps(dict(jsonrpc='2.0',id=r['id'],result={'method':r['method']})),flush=True);sys.stdin.read()", delay]);
        let config = Limits {
            deadlines: Policy::bounded(
                Duration::from_millis(250),
                Duration::from_millis(1000),
                Duration::from_millis(1500),
            )
            .unwrap(),
            shutdown_grace: Duration::from_millis(250),
            ..Limits::default()
        };
        Transport::spawn(&mut command, config).unwrap()
    }

    #[test]
    fn heavy_response_beyond_normal_deadline_is_accepted() {
        let mut host = delayed_host("0.5");
        let start = Instant::now();
        assert_eq!(
            host.call::<_, Value>("presentation.stage", json!({}))
                .unwrap(),
            json!({"method":"presentation.stage"})
        );
        assert!(start.elapsed() > Duration::from_millis(250));
        assert!(host.shutdown().unwrap().unwrap().success());
    }

    #[test]
    fn unknown_and_control_methods_keep_normal_deadline_and_frame_cap_is_finite() {
        for (method, delay) in [
            ("presentation.unknown", "0.5"),
            ("presentation.stop", "0.5"),
            ("presentation.stage", "1.7"),
        ] {
            let mut host = delayed_host(delay);
            assert!(
                matches!(host.call::<_,Value>(method,json!({})),Err(TransportError::Uncertain(reason)) if reason == "Host request timed out.")
            );
            assert!(host.is_closed());
            assert!(host.shutdown().unwrap().is_none());
            assert!(matches!(
                host.call::<_, Value>(method, json!({})),
                Err(TransportError::BeforeSend(_))
            ));
        }
    }
}

#[cfg(test)]
mod owned_termination_tests {
    use super::*;

    #[test]
    fn unused_permit_and_unknown_attempt_never_confuse_exit_evidence() {
        assert!(TerminationMonitor::new(0).is_err());
        let (monitor, permit) = TerminationMonitor::new(9).unwrap();
        assert_eq!(monitor.status(), TerminationStatus::AwaitingSpawn);
        assert!(monitor.receipt().is_none());
        // A worker which never enters initialization drops this permit.
        drop(permit);
        assert_eq!(
            monitor.receipt(),
            Some(TerminationReceipt {
                generation: 9,
                exit: ExitEvidence::NeverSpawned,
            })
        );
        let (unknown, mut abandoned) = TerminationMonitor::new(10).unwrap();
        // Simulate unwind during the spawn call itself; no proof of either
        // successful acquisition or failure was obtained.
        abandoned.stage = PermitStage::Attempted;
        unknown.set(TerminationStatus::Spawning);
        assert!(unknown.receipt().is_none());
        drop(abandoned);
        assert_eq!(unknown.status(), TerminationStatus::Unconfirmed);
        assert!(unknown.receipt().is_none());
        let (failed, mut permit) = TerminationMonitor::new(11).unwrap();
        failed.set(TerminationStatus::Spawning);
        failed.set(TerminationStatus::Owned { pid: 42 });
        failed.set(TerminationStatus::ReaperPending { pid: 42 });
        failed.set(TerminationStatus::ReaperFailed { pid: 42 });
        assert_eq!(failed.status(), TerminationStatus::ReaperFailed { pid: 42 });
        assert!(failed.receipt().is_none());
        // Synthetic monitor state, not an owned child; no process action.
        permit.stage = PermitStage::Attempted;
        drop(permit);
        assert!(failed.receipt().is_none());
    }

    #[cfg(unix)]
    #[test]
    fn failed_spawn_and_invalid_preflight_prove_no_owned_child() {
        let (monitor, permit) = TerminationMonitor::new(3).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("not-an-executable");
        assert!(matches!(
            Transport::spawn_monitored(&mut Command::new(missing), Limits::default(), permit),
            Err(TransportError::BeforeSend(_))
        ));
        assert_eq!(monitor.receipt().unwrap().exit, ExitEvidence::NeverSpawned);
        let (invalid, permit) = TerminationMonitor::new(4).unwrap();
        let limits = Limits {
            request_bytes: 0,
            ..Limits::default()
        };
        assert!(matches!(
            Transport::spawn_monitored(&mut Command::new("sh"), limits, permit),
            Err(TransportError::BeforeSend(_))
        ));
        assert_eq!(
            invalid.receipt(),
            Some(TerminationReceipt {
                generation: 4,
                exit: ExitEvidence::NeverSpawned
            })
        );
    }

    #[cfg(unix)]
    fn receipt_after_wait(monitor: &TerminationMonitor) -> TerminationReceipt {
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            if let Some(receipt) = monitor.receipt() {
                return receipt;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("Owned child not confirmed waited: {:?}", monitor.status());
    }

    #[cfg(unix)]
    #[test]
    fn graceful_delayed_owned_exit_is_unconfirmed_until_actual_wait() {
        let temp = tempfile::tempdir().unwrap();
        let eof = temp.path().join("eof-observed");
        let release = temp.path().join("release");
        let mut command = Command::new("python3");
        command.arg("-c").arg("import sys,time,pathlib\nsys.stdin.read();pathlib.Path(sys.argv[1]).write_text('eof')\nwhile not pathlib.Path(sys.argv[2]).exists():time.sleep(.01)\nsys.exit(7)").arg(&eof).arg(&release);
        let (monitor, permit) = TerminationMonitor::new(21).unwrap();
        let config = Limits {
            shutdown_grace: Duration::from_secs(4),
            ..Limits::default()
        };
        let mut transport = Transport::spawn_monitored(&mut command, config, permit).unwrap();
        let TerminationStatus::Owned { pid } = monitor.status() else {
            panic!("Owned child not recorded")
        };
        assert!(monitor.receipt().is_none());
        let shutdown = thread::spawn(move || transport.shutdown());
        let deadline = Instant::now() + Duration::from_secs(3);
        while !eof.exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(eof.exists());
        // Pipes are closed and the child saw EOF, but it has not exited.
        assert!(matches!(monitor.status(),TerminationStatus::Waiting{pid:p} if p==pid));
        assert!(monitor.receipt().is_none());
        std::fs::write(release, b"release").unwrap();
        let status = shutdown.join().unwrap().unwrap().unwrap();
        assert_eq!(status.code(), Some(7));
        assert_eq!(
            monitor.receipt(),
            Some(TerminationReceipt {
                generation: 21,
                exit: ExitEvidence::Waited { pid, status }
            })
        );
    }

    #[cfg(unix)]
    #[test]
    fn timeout_and_detached_reaper_confirm_only_own_waited_child() {
        let (monitor, permit) = TerminationMonitor::new(31).unwrap();
        let mut command = Command::new("sh");
        command.args(["-c", "read -r line; while :; do :; done"]);
        let config = Limits {
            deadlines: Policy::bounded(
                Duration::from_millis(50),
                Duration::from_millis(50),
                Duration::from_millis(50),
            )
            .unwrap(),
            shutdown_grace: Duration::from_millis(100),
            ..Limits::default()
        };
        let mut transport = Transport::spawn_monitored(&mut command, config, permit).unwrap();
        let TerminationStatus::Owned { pid } = monitor.status() else {
            panic!("Missing owned child")
        };
        assert!(matches!(
            transport.call::<_, Value>("fixture", serde_json::json!({})),
            Err(TransportError::Uncertain(_))
        ));
        assert!(transport.is_closed());
        let receipt = receipt_after_wait(&monitor);
        assert_eq!(receipt.generation, 31);
        assert!(matches!(receipt.exit,ExitEvidence::Waited{pid:p,..} if p==pid));
        assert!(matches!(
            transport.call::<_, Value>("fixture", serde_json::json!({})),
            Err(TransportError::BeforeSend(_))
        ));

        // Exercise the actual detached fallback reaper independent of
        // scheduler races in the bounded terminate loop.
        let (detached, permit) = TerminationMonitor::new(32).unwrap();
        let (child, owned) = permit
            .spawn(Command::new("sh").args(["-c", "while :; do :; done"]))
            .unwrap();
        let pid = child.id();
        assert!(detached.receipt().is_none());
        defer_reap(child, &owned);
        assert!(
            matches!(receipt_after_wait(&detached),TerminationReceipt{generation:32,exit:ExitEvidence::Waited{pid:p,..}} if p==pid)
        );
    }
}
