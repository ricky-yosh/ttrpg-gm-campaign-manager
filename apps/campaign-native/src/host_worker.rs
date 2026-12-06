//! Serial, bounded host work independent of Rune and the transport itself.
//!
//! At most one accepted task is outstanding, including its undelivered
//! completion. The UI owns guards, deadlines and recovery decisions; the
//! worker owns the stateful host. This module deliberately cannot interrupt
//! an arbitrary blocking transport. A real transport must supply an external
//! child-process supervisor before advertising timeout/forced-stop recovery.

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    thread::{self, JoinHandle},
};

/// Captured on the UI thread before submitting work. Generation changes on
/// switching host/campaign or replacing a local draft. Revisions remain
/// independent because workspace and Presenter may change without authoring.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Guard {
    pub host_generation: u64,
    pub campaign_id: Option<String>,
    pub campaign_revision: u64,
    pub workspace_revision: Option<u64>,
    pub presentation_revision: Option<u64>,
    pub draft_generation: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ticket {
    pub id: u64,
    pub guard: Guard,
}

impl Ticket {
    pub(crate) fn matches(&self, current: &Guard) -> bool {
        &self.guard == current
    }
}

/// A structured rejection is an authoritative host error, which can include
/// documented partial effects (for example a published-but-not-adopted save).
/// Uncertain means a request could have executed; never retry automatically.
/// If a compound task already received a mutation acknowledgement, return
/// that acknowledgement as success with a separate refresh outcome instead.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TaskError<E> {
    #[allow(dead_code)] // Used by adapters without compound acknowledged snapshots.
    BeforeSend(String),
    #[allow(dead_code)] // Used by adapters without compound acknowledged snapshots.
    Rejected(E),
    Uncertain(String),
}

#[derive(Debug)]
pub(crate) struct Completion<R, E> {
    pub ticket: Ticket,
    pub result: Result<R, TaskError<E>>,
}

#[derive(Debug)]
pub(crate) enum Event<R, E> {
    Ready,
    StartupFailed(String),
    Completed(Completion<R, E>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SubmitError {
    Starting,
    Busy,
    Closed,
    IdExhausted,
}

struct Envelope<Q> {
    ticket: Ticket,
    task: Q,
}

/// UI-side handle. No blocking receives, sends or joins occur in its normal
/// methods or Drop. A wake callback is called after each delivered event.
/// Startup and execution both happen on the worker thread.
pub(crate) struct Worker<Q, R, E> {
    input: Option<SyncSender<Envelope<Q>>>,
    events: Receiver<Event<R, E>>,
    thread: Option<JoinHandle<()>>,
    ready: bool,
    next_id: u64,
    outstanding: Option<Ticket>,
}

impl<Q: Send + 'static, R: Send + 'static, E: Send + 'static> Worker<Q, R, E> {
    pub(crate) fn start<H, Init, Execute, Wake>(
        initialize: Init,
        mut execute: Execute,
        wake: Wake,
    ) -> std::io::Result<Self>
    where
        H: 'static,
        Init: FnOnce() -> Result<H, String> + Send + 'static,
        Execute: FnMut(&mut H, Q) -> Result<R, TaskError<E>> + Send + 'static,
        Wake: Fn() + Send + 'static,
    {
        let (input, tasks) = mpsc::sync_channel::<Envelope<Q>>(1);
        let (emit, events) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("campaign-host-worker".into())
            .spawn(move || {
                let send = |event| {
                    if emit.send(event).is_err() {
                        return false;
                    }
                    wake();
                    true
                };
                let mut host = match catch_unwind(AssertUnwindSafe(initialize)) {
                    Ok(Ok(host)) => host,
                    Ok(Err(error)) => {
                        send(Event::StartupFailed(error));
                        return;
                    }
                    Err(_) => {
                        send(Event::StartupFailed(
                            "Host worker initialization failed.".into(),
                        ));
                        return;
                    }
                };
                if !send(Event::Ready) {
                    return;
                }
                while let Ok(Envelope { ticket, task }) = tasks.recv() {
                    let result = catch_unwind(AssertUnwindSafe(|| execute(&mut host, task)))
                        .unwrap_or_else(|_| {
                            Err(TaskError::Uncertain(
                                "Host worker task failed unexpectedly.".into(),
                            ))
                        });
                    let terminal = matches!(&result, Err(TaskError::Uncertain(_)));
                    if !send(Event::Completed(Completion { ticket, result })) || terminal {
                        break;
                    }
                }
            })?;
        Ok(Self {
            input: Some(input),
            events,
            thread: Some(thread),
            ready: false,
            next_id: 1,
            outstanding: None,
        })
    }

    pub(crate) fn outstanding(&self) -> Option<&Ticket> {
        self.outstanding.as_ref()
    }

    /// Submit a single task without blocking. Busy includes a completed
    /// worker task whose result is still waiting for UI adoption.
    pub(crate) fn submit(&mut self, guard: Guard, task: Q) -> Result<Ticket, SubmitError> {
        let input = self.input.as_ref().ok_or(SubmitError::Closed)?;
        if !self.ready {
            return Err(SubmitError::Starting);
        }
        if self.outstanding.is_some() {
            return Err(SubmitError::Busy);
        }
        let next = self
            .next_id
            .checked_add(1)
            .ok_or(SubmitError::IdExhausted)?;
        let ticket = Ticket {
            id: self.next_id,
            guard,
        };
        match input.try_send(Envelope {
            ticket: ticket.clone(),
            task,
        }) {
            Ok(()) => {
                self.next_id = next;
                self.outstanding = Some(ticket.clone());
                Ok(ticket)
            }
            Err(TrySendError::Full(_)) => Err(SubmitError::Busy),
            Err(TrySendError::Disconnected(_)) => {
                self.shutdown();
                Err(SubmitError::Closed)
            }
        }
    }

    /// Called from Rune's poll callback (a worker event wakes it). A
    /// disconnected channel is distinct from an empty channel; if a ticket
    /// remains outstanding on disconnect, its outcome is uncertain.
    pub(crate) fn poll(&mut self) -> Result<Option<Event<R, E>>, TryRecvError> {
        match self.events.try_recv() {
            Ok(event) => {
                match &event {
                    Event::Ready => self.ready = true,
                    Event::StartupFailed(_) => self.shutdown(),
                    Event::Completed(completion) => {
                        debug_assert_eq!(self.outstanding.as_ref(), Some(&completion.ticket));
                        self.outstanding = None;
                        if matches!(&completion.result, Err(TaskError::Uncertain(_))) {
                            self.shutdown();
                        }
                    }
                }
                Ok(Some(event))
            }
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                self.shutdown();
                Err(TryRecvError::Disconnected)
            }
        }
    }

    /// Gracefully close admission. Any already accepted task is drained;
    /// the caller should continue polling for its completion. This is not
    /// cancellation, does not imply persistence, and never waits on the UI.
    pub(crate) fn shutdown(&mut self) {
        self.input.take();
    }

    /// Reap the thread only once it has exited. The transport supervisor is
    /// responsible for making an indefinitely blocked transport exit.
    pub(crate) fn try_join(&mut self) -> Option<thread::Result<()>> {
        if !self.thread.as_ref()?.is_finished() {
            return None;
        }
        self.thread.take().map(JoinHandle::join)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn guard(revision: u64) -> Guard {
        Guard {
            host_generation: 1,
            campaign_id: Some("fixture".into()),
            campaign_revision: revision,
            workspace_revision: Some(4),
            presentation_revision: Some(2),
            draft_generation: 7,
        }
    }

    fn next<Q: Send + 'static, R: Send + 'static, E: Send + 'static>(
        worker: &mut Worker<Q, R, E>,
        wake: &Receiver<()>,
    ) -> Event<R, E> {
        wake.recv_timeout(Duration::from_secs(5)).unwrap();
        worker.poll().unwrap().expect("wake follows event delivery")
    }

    #[test]
    fn delayed_work_keeps_ui_responsive_and_bounds_outstanding_tasks() {
        let (release, wait) = mpsc::channel();
        let (started, running) = mpsc::channel();
        let (wake, events) = mpsc::channel();
        let mut worker = Worker::<u32, u32, ()>::start(
            || Ok(10),
            move |host, task| {
                started.send(()).unwrap();
                wait.recv_timeout(Duration::from_secs(5)).unwrap();
                *host += task;
                Ok(*host)
            },
            move || {
                let _ = wake.send(());
            },
        )
        .unwrap();
        assert!(matches!(next(&mut worker, &events), Event::Ready));
        let ticket = worker.submit(guard(1), 2).unwrap();
        running.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(worker.poll().unwrap().is_none());
        assert_eq!(worker.submit(guard(1), 99), Err(SubmitError::Busy));
        assert_eq!(worker.outstanding(), Some(&ticket));
        release.send(()).unwrap();
        events.recv_timeout(Duration::from_secs(5)).unwrap();
        // Even a result waiting in the channel is still outstanding.
        assert_eq!(worker.submit(guard(1), 99), Err(SubmitError::Busy));
        let Some(Event::Completed(completion)) = worker.poll().unwrap() else {
            panic!("expected completion");
        };
        assert_eq!(completion.ticket, ticket);
        assert_eq!(completion.result, Ok(12));
        assert!(!completion.ticket.matches(&guard(2)));
        assert!(worker.outstanding().is_none());
        let second = worker.submit(guard(2), 3).unwrap();
        assert!(second.id > ticket.id);
        running.recv_timeout(Duration::from_secs(5)).unwrap();
        worker.shutdown();
        assert_eq!(worker.submit(guard(2), 1), Err(SubmitError::Closed));
        release.send(()).unwrap();
        let Event::Completed(completion) = next(&mut worker, &events) else {
            panic!("expected drained completion");
        };
        assert_eq!(completion.result, Ok(15));
        assert_eq!(completion.ticket, second);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(joined) = worker.try_join() {
                joined.unwrap();
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "worker failed to shut down"
            );
            thread::yield_now();
        }
    }

    #[test]
    fn rejection_allows_next_task_but_uncertain_outcome_closes_admission() {
        let (wake, events) = mpsc::channel();
        let mut worker = Worker::<u8, (), &str>::start(
            || Ok(()),
            |_, task| match task {
                0 => Err(TaskError::BeforeSend("validation".into())),
                1 => Err(TaskError::Rejected("conflict")),
                _ => Err(TaskError::Uncertain("response lost".into())),
            },
            move || {
                let _ = wake.send(());
            },
        )
        .unwrap();
        assert!(matches!(next(&mut worker, &events), Event::Ready));
        for (task, expected) in [
            (0, TaskError::BeforeSend("validation".into())),
            (1, TaskError::Rejected("conflict")),
            (2, TaskError::Uncertain("response lost".into())),
        ] {
            worker.submit(guard(1), task).unwrap();
            let Event::Completed(completion) = next(&mut worker, &events) else {
                panic!("expected completion");
            };
            assert_eq!(completion.result, Err(expected));
        }
        assert_eq!(worker.submit(guard(1), 0), Err(SubmitError::Closed));
    }

    #[test]
    fn task_panic_is_terminal_and_wakes_ui_with_uncertain_outcome() {
        let (wake, events) = mpsc::channel();
        let mut worker = Worker::<(), (), ()>::start(
            || Ok(()),
            |_, ()| panic!("synthetic task failure"),
            move || {
                let _ = wake.send(());
            },
        )
        .unwrap();
        assert!(matches!(next(&mut worker, &events), Event::Ready));
        let ticket = worker.submit(guard(1), ()).unwrap();
        let Event::Completed(completion) = next(&mut worker, &events) else {
            panic!("expected completion");
        };
        assert_eq!(completion.ticket, ticket);
        assert!(matches!(completion.result, Err(TaskError::Uncertain(_))));
        assert_eq!(worker.submit(guard(1), ()), Err(SubmitError::Closed));
    }

    #[test]
    fn startup_error_and_generation_guards() {
        let (wake, events) = mpsc::channel();
        let mut worker = Worker::<(), (), ()>::start(
            || Err::<(), _>("missing host".into()),
            |_, ()| Ok(()),
            move || {
                let _ = wake.send(());
            },
        )
        .unwrap();
        assert_eq!(worker.submit(guard(1), ()), Err(SubmitError::Starting));
        let Event::StartupFailed(error) = next(&mut worker, &events) else {
            panic!("expected startup failure");
        };
        assert_eq!(error, "missing host");
        assert_eq!(worker.submit(guard(1), ()), Err(SubmitError::Closed));
        let ticket = Ticket {
            id: 1,
            guard: guard(1),
        };
        let mut changed = ticket.guard.clone();
        changed.draft_generation += 1;
        assert!(!ticket.matches(&changed));
        changed = ticket.guard.clone();
        changed.host_generation += 1;
        assert!(!ticket.matches(&changed));
        changed = ticket.guard.clone();
        changed.presentation_revision = Some(3);
        assert!(!ticket.matches(&changed));
        assert!(ticket.matches(&ticket.guard));
    }
}
