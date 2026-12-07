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
use request_deadlines::Policy;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Write},
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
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
            // Full saved campaign or two redacted map frames can be larger
            // than a request; still reject unbounded response streams.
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

pub(crate) struct Transport {
    child: Option<Child>,
    writer: Option<SyncSender<Vec<u8>>>,
    written: Option<Receiver<PipeResult<()>>>,
    frames: Option<Receiver<PipeResult<Vec<u8>>>>,
    next_id: u64,
    limits: Limits,
}

impl Transport {
    pub(crate) fn spawn(command: &mut Command, limits: Limits) -> Result<Self, TransportError> {
        if limits.request_bytes == 0
            || limits.response_bytes == 0
            || limits.shutdown_grace.is_zero()
        {
            return Err(TransportError::BeforeSend(
                "Invalid transport limits.".into(),
            ));
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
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
            let _ = terminate(child, limits.shutdown_grace);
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
            let _ = terminate(child, limits.shutdown_grace);
            return Err(TransportError::BeforeSend(error.to_string()));
        }

        Ok(Self {
            child: Some(child),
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
            let response: Response = serde_json::from_slice(&line).map_err(|error| {
                TransportError::Uncertain(format!("Malformed response: {error}"))
            })?;
            if response.jsonrpc != "2.0" || response.id != id {
                return Err(TransportError::Uncertain(
                    "Unexpected response envelope.".into(),
                ));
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
        match wait_until(&mut child, self.limits.shutdown_grace) {
            Ok(Some(status)) => Ok(Some(status)),
            Ok(None) => terminate(child, self.limits.shutdown_grace).map(Some),
            Err(error) => {
                let _ = terminate(child, self.limits.shutdown_grace);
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
            terminate(child, self.limits.shutdown_grace)?;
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

fn terminate(mut child: Child, timeout: Duration) -> io::Result<ExitStatus> {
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
    if result.is_err() {
        // Never wait indefinitely on the caller. Even if the first kill
        // raced an exit, wait in the detached reaper to collect the status.
        thread::spawn(move || {
            let _ = child.kill();
            let _ = child.wait();
        });
    }
    result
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
