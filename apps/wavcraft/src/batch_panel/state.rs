//! Shared state and worker-channel types for the Batch Process panel.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;

use wavcraft_core::batch::{Event, Job, Outcome};

/// Extensions picked up when a folder is added.
pub(super) const AUDIO_EXTENSIONS: &[&str] = &["wav", "wave", "aif", "aiff", "flac", "mp3", "ogg", "oga", "m4a", "aac"];

pub(super) enum Msg {
    Event(Event),
    Done,
}

pub(super) struct Running {
    pub(super) rx: Receiver<Msg>,
    pub(super) cancel: Arc<AtomicBool>,
}

pub struct BatchPanel {
    pub open: bool,
    pub(super) job: Job,
    /// The peak target typed for a new Normalize step.
    pub(super) peak_text: String,
    pub(super) gain_text: String,
    /// One per input once a run has started (`None` until that file finishes).
    pub(super) results: Vec<Option<Outcome>>,
    pub(super) current: Option<usize>,
    pub(super) file_progress: f64,
    pub(super) overall: f64,
    pub(super) run: Option<Running>,
    pub(super) message: Option<String>,
}

impl Default for BatchPanel {
    /// Initializes the Batch Process panel closed with the default `WavCraft batch` output folder and idle worker state.
    fn default() -> Self {
        let out = dirs::audio_dir().or_else(dirs::home_dir).unwrap_or_default().join("WavCraft batch");
        BatchPanel {
            open: false,
            job: Job::new(out),
            peak_text: "-1".to_string(),
            gain_text: "0".to_string(),
            results: Vec::new(),
            current: None,
            file_progress: 0.0,
            overall: 0.0,
            run: None,
            message: None,
        }
    }
}
