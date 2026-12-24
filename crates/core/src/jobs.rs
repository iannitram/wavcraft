//! The background job runner (roadmap B003): a long `replace_range`-style operation on a worker
//! thread, with progress, cancel and a result for the window's thread.
//!
//! The worker only reads the state the job started from (an `Arc<DocState>`) and writes new
//! blocks; it never touches the [`History`](crate::doc::history::History). The window's thread
//! polls [`Job::poll`] each frame and, on `Done(Ok(edit))`, pushes the undo step itself. If the
//! history has moved since the job started ([`Job::base`] is no longer its current state) the
//! window should drop the result: the app does not allow edits while a job runs, so this is a
//! guard, not a path.
//!
//! Float headroom (B012) needs nothing here: the store holds `f32`, and no edit clamps, so
//! samples above 0 dBFS stay as they are until Save converts them (`save::quantize` clamps for
//! integer formats; 32-bit float keeps them).

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::doc::DocState;
use crate::doc::edit::{Edit, EditError};

mod spawn;

/// Progress is kept in thousandths.
pub(super) const FULL: u32 = 1000;

/// What [`Job::poll`] found.
pub enum JobPoll {
    Running,
    /// The job ended. This is the only delivery: keep it (a later poll reports an error).
    Done(Result<Edit, EditError>),
}

/// One running (or just finished) background edit.
pub struct Job {
    pub(super) label: String,
    pub(super) base: Arc<DocState>,
    pub(super) progress: Arc<AtomicU32>,
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) result: Receiver<Result<Edit, EditError>>,
}

impl Job {
    /// The History label the edit will have.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The state the job started from.
    pub fn base(&self) -> &Arc<DocState> {
        &self.base
    }

    /// The flag that stops this job, which also tells it from any other.
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    /// 0.0 to 1.0.
    pub fn progress(&self) -> f64 {
        f64::from(self.progress.load(Ordering::Relaxed)) / f64::from(FULL)
    }

    /// Progress in thousandths (0 to 1000).
    pub fn permille(&self) -> u32 {
        self.progress.load(Ordering::Relaxed)
    }

    /// Ask the worker to stop at its next chunk; the result is then `Err(EditError::Cancelled)`.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Whether cancellation has been requested for this job.
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Whether the worker has an answer yet; take it when it does.
    pub fn poll(&mut self) -> JobPoll {
        match self.result.try_recv() {
            Ok(r) => JobPoll::Done(r),
            Err(TryRecvError::Empty) => JobPoll::Running,
            Err(TryRecvError::Disconnected) => JobPoll::Done(Err(EditError::Io(io::Error::other("the job stopped unexpectedly")))),
        }
    }
}
