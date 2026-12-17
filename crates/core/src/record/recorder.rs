use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::format::RecFormat;
use super::ring::Ring;
use super::writer::TakeWriter;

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

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn format(&self) -> RecFormat {
        self.fmt
    }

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
    fn drop(&mut self) {
        if self.handle.is_some() {
            self.finish();
        }
    }
}

fn write_loop(mut w: TakeWriter, shared: &Shared, stall: Duration) -> TakeWriter {
    let mut buf: Vec<f32> = Vec::new();
    let max_frames = 8_192;
    let mut last_header = Instant::now();
    let fail = |why: String| {
        if let Ok(mut e) = shared.error.lock() {
            e.get_or_insert(why);
        }
    };
    let began = Instant::now();
    while began.elapsed() < stall && !shared.stop.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(2));
    }
    loop {
        // Read the stop flag first: whatever is queued before it was set is still drained.
        let stopping = shared.stop.load(Ordering::Acquire);
        buf.clear();
        let n = shared.ring.pop(&mut buf, max_frames);
        if n > 0 {
            let result = w.write_frames(&buf);
            shared.frames.store(w.frames(), Ordering::Relaxed);
            shared.file_bytes.store(w.file_bytes(), Ordering::Relaxed);
            if let Err(e) = result {
                fail(format!("writing the take stopped: {e}"));
                break;
            }
        }
        if last_header.elapsed() >= HEADER_INTERVAL {
            if let Err(e) = w.update_header() {
                fail(format!("updating the take's header failed: {e}"));
                break;
            }
            last_header = Instant::now();
        }
        if n == 0 {
            if stopping {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    match w.update_header() {
        Ok(()) => w.finish_clean(),
        Err(e) => fail(format!("finishing the take's header failed: {e}")),
    }
    w
}
