//! Background recording writer thread, take metadata, and live status readout.

mod writer_loop;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use super::format::RecFormat;
use super::ring::Ring;
use super::writer::TakeWriter;
use writer_loop::write_loop;

/// How often the header's sizes are rewritten and the file synced.
pub const HEADER_INTERVAL: Duration = Duration::from_secs(1);

/// A finished take.
#[derive(Clone, Debug)]
pub struct Take {
    pub path: PathBuf,
    pub fmt: RecFormat,
    pub frames: u64,
    pub dropped_frames: u64,
    /// Set when the writer stopped early (disk full, the size limit); the take up to there is kept.
    pub error: Option<String>,
}

/// What the status readout shows (C023).
#[derive(Clone, Debug, Default)]
pub struct RecStatus {
    pub frames: u64,
    pub file_bytes: u64,
    pub dropped_frames: u64,
    pub error: Option<String>,
}

struct Shared {
    ring: Arc<Ring>,
    stop: AtomicBool,
    frames: AtomicU64,
    file_bytes: AtomicU64,
    error: Mutex<Option<String>>,
}

/// The writer thread and its take. Dropping it stops and finishes the take.
pub struct Recorder {
    shared: Arc<Shared>,
    handle: Option<JoinHandle<TakeWriter>>,
    path: PathBuf,
    fmt: RecFormat,
}

impl Recorder {
    /// Start draining `ring` into `writer` on its own thread.
    pub fn start(writer: TakeWriter, ring: Arc<Ring>) -> io::Result<Recorder> {
        Recorder::start_stalled(writer, ring, Duration::ZERO)
    }

    /// As [`Recorder::start`], but the writer first waits `stall`: a slow disk, for tests of the
    /// dropped-sample warning (C035). The wait ends early when the take is stopped.
    pub fn start_stalled(writer: TakeWriter, ring: Arc<Ring>, stall: Duration) -> io::Result<Recorder> {
        let (path, fmt) = (writer.path().to_path_buf(), writer.format());
        let shared = Arc::new(Shared {
            ring,
            stop: AtomicBool::new(false),
            frames: AtomicU64::new(0),
            file_bytes: AtomicU64::new(writer.file_bytes()),
            error: Mutex::new(None),
        });
        let worker = shared.clone();
        let handle = std::thread::Builder::new().name("take writer".into()).spawn(move || write_loop(writer, &worker, stall))?;
        Ok(Recorder { shared, handle: Some(handle), path, fmt })
    }

    /// Returns the filesystem path of the take being recorded.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the audio recording format of this take.
    pub fn format(&self) -> RecFormat {
        self.fmt
    }

    /// Returns a snapshot of the current recording progress and any writer error.
    pub fn status(&self) -> RecStatus {
        RecStatus {
            frames: self.shared.frames.load(Ordering::Relaxed),
            file_bytes: self.shared.file_bytes.load(Ordering::Relaxed),
            dropped_frames: self.shared.ring.dropped_frames(),
            error: self.shared.error.lock().ok().and_then(|e| e.clone()),
        }
    }

    /// Stop the callback's source first (it must not push after this), then call this: the
    /// ring is drained, the header made final and the file synced.
    pub fn stop(mut self) -> Take {
        self.finish()
    }

    /// Signals the writer thread to stop, joins it, and returns the completed take metadata.
    fn finish(&mut self) -> Take {
        self.shared.stop.store(true, Ordering::Release);
        let mut error = None;
        if let Some(h) = self.handle.take()
            && h.join().is_err()
        {
            error = Some("the take writer stopped unexpectedly".to_string());
        }
        let status = self.status();
        Take { path: self.path.clone(), fmt: self.fmt, frames: status.frames, dropped_frames: status.dropped_frames, error: error.or(status.error) }
    }
}

impl Drop for Recorder {
    /// Ensures the writer thread is stopped and the take finalized on drop.
    fn drop(&mut self) {
        if self.handle.is_some() {
            self.finish();
        }
    }
}
