//! Recording a take in the window (roadmap C020-C024): the dialog, the live input (a real device
//! or the fake one chosen by `WAVCRAFT_FAKE_INPUT`), and the status readout. The audio path
//! itself is `wavcraft_core::record`.

mod args;
mod control;
mod dialog;
mod meter;
mod monitor;
mod session;
mod status;
#[cfg(test)]
mod tests;

pub use args::{DEFAULT_PREROLL_MS, Max, parse_start_args, record_dir};
#[cfg(test)]
pub use args::{StartOpts, record_dir_from};
use args::{mic_blocked_hint, open_error_text};

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use wavcraft_core::DocState;
use wavcraft_core::doc::rec_edit::{RecMode, RecPlan, RecTarget};
use wavcraft_core::record::{FakeInput, RecFormat, Recorder, Ring};

use crate::rec_input::Lost;
use monitor::{Mon, MonStats};

/// Where the audio comes from while a take runs.
enum Source {
    Fake(FakeInput),
    Device(cpal::Stream),
}

struct Active {
    monitor: Option<Mon>,
    recorder: Recorder,
    source: Source,
    ring: Arc<Ring>,
    /// Set when the input device goes away; the take then stops and keeps its frames.
    lost: Arc<Lost>,
    dir: PathBuf,
    device: String,
    free: Option<u64>,
    free_at: Instant,
    /// The newest peak, decaying; and whether any sample reached full scale.
    peak: f32,
    clipped: bool,
    /// The loudest sample of the whole take, and whether its silence hint has been handed out.
    top_peak: f32,
    hint_shown: bool,
    /// Stop by itself after this many recorded frames (C028); paused time does not count.
    max_frames: Option<u64>,
    /// Where in the file (frames) each resume after a pause begins (C029).
    resumes: Vec<u64>,
    /// Dropped frames already reported in the log (C035).
    logged_dropped: u64,
    warn_at: Instant,
}

/// A take waiting for its start time (C028).
struct Armed {
    at: Instant,
    fmt: RecFormat,
    max_secs: Option<u64>,
}

/// A recording that goes into the open document (C026, C027, C030) instead of a new file.
pub struct IntoDoc {
    pub plan: RecPlan,
    /// The document state the recording started from; the take is only brought in if the
    /// document is still exactly this when it ends.
    pub base: Arc<DocState>,
    pub doc_id: u64,
    punch: Option<Punch>,
}

/// A punch-in waiting for the playhead to reach the selection.
struct Punch {
    /// Where playback began (frames), for the clock used when nothing is playing.
    from: u64,
    began: Instant,
    rate: u32,
    open: bool,
}

#[derive(Default)]
pub struct Recording {
    active: Option<Active>,
    armed: Option<Armed>,
    /// How the last timed start went: (milliseconds after its due time, an open or save was running).
    pub last_timed: Option<(u64, bool)>,
    /// The format of the last take started; Quick Record (C031) and the dialog begin from it.
    last_fmt: Option<RecFormat>,
    /// File › New Recording…: the format being chosen while the dialog is up.
    pub dialog: Option<RecFormat>,
    /// The dialog's "Record to": `None` is a new file.
    pub dialog_mode: Option<RecMode>,
    pub dialog_target: RecTarget,
    /// Set while a take is being recorded into the open document.
    into: Option<IntoDoc>,
    /// The preference: hear the input while recording (C025). Off unless the owner turns it on.
    pub monitor_default: bool,
    /// The preference `input_device`: the input a take records from; `None` is the system default.
    pub input_device: Option<String>,
    /// The preference `recordings_folder`; `None` is the default folder.
    pub recordings_folder: Option<PathBuf>,
    /// `RECORD start monitor=`: this take only; taken by the next start.
    pub monitor_override: Option<bool>,
    /// What monitoring did during the last take, and the input latency the device reported for it.
    last_monitor: MonStats,
    last_latency_us: Option<u64>,
    /// The record offset applied to the last take put into a document: (ms, frames).
    pub last_offset: Option<(u32, u64)>,
}
