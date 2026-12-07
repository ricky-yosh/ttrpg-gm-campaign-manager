//! A single host-local, side-effect-free image preparation worker.
//! The worker receives only bounded input bytes; it never owns Session or storage.
use campaign_media::PreparedImage;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::thread::{self, JoinHandle};

// Match the existing 10 MiB encoded-image input budget. No queue.
const MAX_BASE64_BYTES: usize = (10 * 1024 * 1024_usize).div_ceil(3) * 4;
const MAX_ERROR_BYTES: usize = 512;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum StartInput {
    PrepareImage {
        #[schemars(length(min = 1, max = 13981016))]
        base64: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Identity {
    #[schemars(
        length(min = 36, max = 36),
        regex(pattern = r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")
    )]
    host_epoch: String,
    #[schemars(
        length(min = 36, max = 36),
        regex(pattern = r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")
    )]
    operation_id: String,
}

impl Identity {
    fn valid(&self) -> bool {
        [&self.host_epoch, &self.operation_id].iter().all(|id| {
            uuid::Uuid::parse_str(id)
                .ok()
                .is_some_and(|parsed| parsed.to_string() == **id)
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "status", rename_all = "camelCase", deny_unknown_fields)]
enum State {
    Running {},
    CancelRequested {},
    Canceled {},
    Succeeded {},
    Failed {
        #[schemars(length(max = 512))]
        message: String,
    },
    Taken {},
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Snapshot {
    operation: Identity,
    state: State,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PreparedImageResult {
    pub data_url: String,
    pub width: u32,
    pub height: u32,
}

impl From<PreparedImage> for PreparedImageResult {
    fn from(image: PreparedImage) -> Self {
        Self {
            data_url: image.data_url,
            width: image.width,
            height: image.height,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct TakenResult {
    operation: Identity,
    image: PreparedImageResult,
}

#[derive(Debug)]
pub(super) enum Error {
    Invalid,
    Busy,
    Unknown,
    NotReady,
    Unavailable,
}

type Worker = JoinHandle<Result<PreparedImage, String>>;

enum Phase {
    Working { worker: Worker, discard: bool },
    Succeeded(PreparedImage),
    Failed(String),
    Canceled,
    Taken,
}

struct Job {
    identity: Identity,
    phase: Phase,
}

impl Job {
    fn refresh(&mut self) {
        if !matches!(&self.phase, Phase::Working { worker, .. } if worker.is_finished()) {
            return;
        }
        let Phase::Working { worker, discard } =
            std::mem::replace(&mut self.phase, Phase::Canceled)
        else {
            unreachable!("finished worker expected");
        };
        // is_finished above ensures this isn't a blocking join of active work.
        let result = worker.join();
        self.phase = if discard {
            Phase::Canceled
        } else {
            match result {
                Ok(Ok(image)) => Phase::Succeeded(image),
                Ok(Err(mut message)) => {
                    if message.len() > MAX_ERROR_BYTES {
                        let end = message.floor_char_boundary(MAX_ERROR_BYTES);
                        message.truncate(end);
                    }
                    Phase::Failed(message)
                }
                Err(_) => Phase::Failed("Image preparation worker failed.".into()),
            }
        };
    }

    fn snapshot(&self) -> Snapshot {
        let state = match &self.phase {
            Phase::Working { discard: false, .. } => State::Running {},
            Phase::Working { discard: true, .. } => State::CancelRequested {},
            Phase::Succeeded(_) => State::Succeeded {},
            Phase::Failed(message) => State::Failed {
                message: message.clone(),
            },
            Phase::Canceled => State::Canceled {},
            Phase::Taken => State::Taken {},
        };
        Snapshot {
            operation: self.identity.clone(),
            state,
        }
    }
}

#[derive(Default)]
pub(super) struct Operations {
    slot: Option<Job>,
}

impl Operations {
    fn refresh(&mut self) {
        if let Some(job) = &mut self.slot {
            job.refresh();
        }
    }

    pub fn start(&mut self, epoch: &str, input: StartInput) -> Result<Snapshot, Error> {
        let StartInput::PrepareImage { base64 } = input;
        if base64.is_empty() || base64.len() > MAX_BASE64_BYTES {
            return Err(Error::Invalid);
        }
        self.start_worker(epoch, move || campaign_media::prepare_image_base64(&base64))
    }

    fn start_worker(
        &mut self,
        epoch: &str,
        work: impl FnOnce() -> Result<PreparedImage, String> + Send + 'static,
    ) -> Result<Snapshot, Error> {
        self.refresh();
        if self
            .slot
            .as_ref()
            .is_some_and(|job| matches!(job.phase, Phase::Working { .. } | Phase::Succeeded(_)))
        {
            return Err(Error::Busy);
        }
        let worker = thread::Builder::new()
            .name("campaign-image-prepare".into())
            .spawn(work)
            .map_err(|_| Error::Unavailable)?;
        let job = Job {
            identity: Identity {
                host_epoch: epoch.to_owned(),
                operation_id: uuid::Uuid::new_v4().to_string(),
            },
            phase: Phase::Working {
                worker,
                discard: false,
            },
        };
        let snapshot = job.snapshot();
        self.slot = Some(job);
        Ok(snapshot)
    }

    fn job(&mut self, id: Identity) -> Result<&mut Job, Error> {
        if !id.valid() {
            return Err(Error::Invalid);
        }
        let job = self
            .slot
            .as_mut()
            .filter(|job| job.identity == id)
            .ok_or(Error::Unknown)?;
        job.refresh();
        Ok(job)
    }

    pub fn status(&mut self, id: Identity) -> Result<Snapshot, Error> {
        Ok(self.job(id)?.snapshot())
    }

    pub fn cancel(&mut self, id: Identity) -> Result<Snapshot, Error> {
        let job = self.job(id)?;
        match &mut job.phase {
            Phase::Working { discard, .. } => *discard = true,
            Phase::Succeeded(_) => job.phase = Phase::Canceled,
            Phase::Failed(_) | Phase::Canceled | Phase::Taken => {}
        }
        Ok(job.snapshot())
    }

    pub fn take(&mut self, id: Identity) -> Result<TakenResult, Error> {
        let job = self.job(id)?;
        if !matches!(job.phase, Phase::Succeeded(_)) {
            return Err(Error::NotReady);
        }
        let Phase::Succeeded(image) = std::mem::replace(&mut job.phase, Phase::Taken) else {
            unreachable!("successful image expected");
        };
        Ok(TakenResult {
            operation: job.identity.clone(),
            image: image.into(),
        })
    }

    // Synchronous preparation is unchanged unless a client explicitly starts
    // a worker; don't block this host on the shared media lock in that case.
    pub fn worker_running(&mut self) -> bool {
        self.refresh();
        self.slot
            .as_ref()
            .is_some_and(|job| matches!(job.phase, Phase::Working { .. }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    fn epoch() -> String {
        uuid::Uuid::new_v4().to_string()
    }

    fn image() -> PreparedImage {
        PreparedImage {
            data_url: "data:image/webp;base64,test".into(),
            width: 3,
            height: 2,
        }
    }

    fn wait_for_terminal(operations: &mut Operations, id: &Identity) -> State {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let state = operations.status(id.clone()).unwrap().state;
            if !matches!(state, State::Running {} | State::CancelRequested {}) {
                return state;
            }
            assert!(Instant::now() < deadline, "worker did not exit");
            thread::yield_now();
        }
    }

    #[test]
    fn invalid_input_size_and_identity_do_not_allocate_worker_slot() {
        let mut operations = Operations::default();
        let epoch = epoch();
        for base64 in [String::new(), "A".repeat(MAX_BASE64_BYTES + 1)] {
            assert!(matches!(
                operations.start(&epoch, StartInput::PrepareImage { base64 }),
                Err(Error::Invalid)
            ));
            assert!(operations.slot.is_none());
        }
        let malformed = Identity {
            host_epoch: "invalid".into(),
            operation_id: "invalid".into(),
        };
        assert!(matches!(operations.status(malformed), Err(Error::Invalid)));
        assert!(operations.slot.is_none());
    }

    #[test]
    fn cancellation_while_worker_is_running_never_releases_slot_or_take_result_early() {
        for failing in [false, true] {
            let mut operations = Operations::default();
            let epoch = epoch();
            let (release, blocked) = mpsc::channel();
            let started = operations
                .start_worker(&epoch, move || {
                    blocked.recv().unwrap();
                    if failing {
                        Err("late codec failure".into())
                    } else {
                        Ok(image())
                    }
                })
                .unwrap();
            let id = started.operation;
            assert_eq!(started.state, State::Running {});
            assert!(operations.worker_running());
            assert!(matches!(operations.take(id.clone()), Err(Error::NotReady)));
            assert_eq!(
                operations.cancel(id.clone()).unwrap().state,
                State::CancelRequested {}
            );
            assert_eq!(
                operations.cancel(id.clone()).unwrap().state,
                State::CancelRequested {}
            );
            assert!(matches!(
                operations.start_worker(&epoch, || Ok(image())),
                Err(Error::Busy)
            ));
            assert!(matches!(operations.take(id.clone()), Err(Error::NotReady)));
            release.send(()).unwrap();
            assert_eq!(wait_for_terminal(&mut operations, &id), State::Canceled {});
            assert!(!operations.worker_running());
            assert!(matches!(operations.take(id.clone()), Err(Error::NotReady)));
            assert_eq!(
                operations.cancel(id.clone()).unwrap().state,
                State::Canceled {}
            );
            let replacement = operations.start_worker(&epoch, || Ok(image())).unwrap();
            assert_ne!(replacement.operation, id);
            assert!(matches!(operations.status(id), Err(Error::Unknown)));
        }
    }

    #[test]
    fn terminal_success_retained_until_taken_or_canceled_and_failure_is_bounded() {
        let mut operations = Operations::default();
        let epoch = epoch();
        let first = operations
            .start_worker(&epoch, || Ok(image()))
            .unwrap()
            .operation;
        assert_eq!(
            wait_for_terminal(&mut operations, &first),
            State::Succeeded {}
        );
        assert!(matches!(
            operations.start_worker(&epoch, || Ok(image())),
            Err(Error::Busy)
        ));
        assert_eq!(
            operations.cancel(first.clone()).unwrap().state,
            State::Canceled {}
        );
        assert!(matches!(operations.take(first), Err(Error::NotReady)));
        let second = operations
            .start_worker(&epoch, || Ok(image()))
            .unwrap()
            .operation;
        assert_eq!(
            wait_for_terminal(&mut operations, &second),
            State::Succeeded {}
        );
        let result = operations.take(second.clone()).unwrap();
        assert_eq!(result.image.data_url, image().data_url);
        assert_eq!(result.operation, second);
        assert!(matches!(
            operations.take(second.clone()),
            Err(Error::NotReady)
        ));
        assert_eq!(
            operations.cancel(second.clone()).unwrap().state,
            State::Taken {}
        );
        let third = operations
            .start_worker(&epoch, || Err("漢".repeat(300)))
            .unwrap()
            .operation;
        let State::Failed { message } = wait_for_terminal(&mut operations, &third) else {
            panic!("failure expected")
        };
        assert_eq!(message.len(), 510);
        assert_eq!(
            operations.cancel(third.clone()).unwrap().state,
            State::Failed { message }
        );
        assert!(matches!(operations.take(third), Err(Error::NotReady)));
    }
}
