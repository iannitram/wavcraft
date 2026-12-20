//! Multitrack take recording coordinator, synthetic input helpers, and stop reports.

mod fake;
mod writer;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use soundcraft_model::TrackId;
use soundcraft_model::time::{Range, Samples};

use crate::multitrack::MtError;

use super::err;
use super::takes::TakePlan;

pub(super) use self::fake::run_fake;
pub use self::writer::{TakeWriter, readable_frames};

/// Seconds of audio between header patches (and syncs) of a take file being written.
pub const PATCH_EVERY: f64 = 0.25;
/// Frames the fake input delivers at a time.
pub const FAKE_BLOCK: usize = 480;
/// How many input channels the fake input has.
pub const FAKE_CHANNELS: usize = 8;

/// Whether `WAVCRAFT_FAKE_INPUT=1` is set.
pub fn fake_input() -> bool {
    std::env::var_os("WAVCRAFT_FAKE_INPUT").is_some_and(|v| v == "1")
}

/// Frames `[at, at + n)` of fake input channel `ch` (0-based).
pub fn fake_samples(ch: usize, at: u64, n: usize, rate: u32) -> Vec<f32> {
    let hz = 220.0 * (ch as f64 + 1.0);
    (0..n).map(|i| (0.25 * (2.0 * std::f64::consts::PI * hz * (at + i as u64) as f64 / f64::from(rate)).sin()) as f32).collect()
}

/// What a stopped recording left: the takes whose files hold audio (placeable) and one message
/// per track that had a problem. A track can be in both: a disk-full mid-take still leaves
/// the audio written before it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StopReport {
    pub written: Vec<Written>,
    pub failures: Vec<String>,
}

/// A take file that was written: where, and how many frames.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub track: TrackId,
    pub path: PathBuf,
    pub frames: u64,
}

/// A recording under way: a thread feeding every plan's take file from the input, paced by the
/// clock like a device would be.
pub struct Recorder {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<StopReport>>,
    /// The session frame the takes start at.
    pub start: Samples,
    pub plans: Vec<TakePlan>,
    /// The punch range the takes are cut to when placed (f126), fixed when recording starts.
    pub punch: Option<Range>,
}

impl Recorder {
    /// Start recording `plans` at session frame `start`. Without `WAVCRAFT_FAKE_INPUT=1` this
    /// is refused: capture from a real device is not built yet.
    pub fn start(plans: Vec<TakePlan>, rate: u32, start: Samples) -> Result<Recorder, MtError> {
        if plans.is_empty() {
            return err("no track is armed: TRACK arm <track> input=<ch>");
        }
        if !fake_input() {
            return err("recording from a real input device is not built yet; set WAVCRAFT_FAKE_INPUT=1 for the synthetic input");
        }
        Self::start_fake(plans, rate, start)
    }

    /// Start recording the synthetic input without looking at the environment (tests; `start`
    /// calls it once it has checked `WAVCRAFT_FAKE_INPUT`). Never opens a device.
    pub fn start_fake(plans: Vec<TakePlan>, rate: u32, start: Samples) -> Result<Recorder, MtError> {
        let mut writers = Vec::new();
        for p in &plans {
            let w = TakeWriter::create(&p.path, p.inputs.len(), rate)
                .map_err(|e| MtError(format!("cannot create the take file {}: {e}", p.path.display())))?;
            writers.push((p.clone(), w));
        }
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("wavcraft-fake-input".into())
            .spawn(move || run_fake(writers, rate, &flag))
            .map_err(|e| MtError(format!("cannot start the input thread: {e}")))?;
        Ok(Recorder { stop, thread: Some(thread), start, plans, punch: None })
    }

    /// Stop, finish the files, and say what was written.
    pub fn stop(mut self) -> Result<StopReport, MtError> {
        self.stop.store(true, Ordering::SeqCst);
        match self.thread.take().map(std::thread::JoinHandle::join) {
            Some(Ok(r)) => Ok(r),
            _ => err("the input thread failed"),
        }
    }
}

impl Drop for Recorder {
    /// Signal the input thread to stop and wait for it to finish cleanly.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
