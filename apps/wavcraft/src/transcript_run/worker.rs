//! Background worker thread lifecycle, progress reporting, cancellation, and result polling.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use wavcraft_core::DocState;
use wavcraft_core::doc::history::StepId;
use wavcraft_core::transcript::{FakeEngine, Transcript, transcribe};

use super::engine::run_real;
#[cfg(feature = "whisper")]
use super::engine::{model_folder, run_real_from};

/// Progress is kept in thousandths.
const STEPS: u32 = 1000;

struct Job {
    result: Receiver<Result<Option<Transcript>, String>>,
    progress: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
    doc_id: u64,
    start_step: StepId,
}

/// The transcription run: at most one scan at a time.
#[derive(Default)]
pub struct TranscriptRun {
    job: Option<Job>,
    error: Option<String>,
}

impl TranscriptRun {
    /// Start transcribing `state` (from `doc_id` at `start_step`) on a worker thread. A running scan is cancelled.
    pub fn start(&mut self, state: Arc<DocState>, doc_id: u64, start_step: StepId, ctx: &egui::Context) {
        let fake = std::env::var("WAVCRAFT_FAKE_SPEECH").as_deref() == Ok("1");
        self.start_with(state, doc_id, start_step, ctx, fake);
    }

    /// Download any missing Whisper model files (with progress and cancel) and then transcribe.
    pub fn start_with_download(&mut self, state: Arc<DocState>, doc_id: u64, start_step: StepId, ctx: &egui::Context) {
        #[cfg(feature = "whisper")]
        {
            self.cancel();
            let (tx, rx) = channel();
            let progress = Arc::new(AtomicU32::new(0));
            let cancel = Arc::new(AtomicBool::new(false));
            let (p, c, ctx) = (progress.clone(), cancel.clone(), ctx.clone());
            let spawned = std::thread::Builder::new().name("transcribe-download".into()).spawn(move || {
                let folder = model_folder();
                let mut dl_err: Option<String> = None;
                let total_files = wavcraft_core::transcript::models::WHISPER_BASE.files.len().max(1) as f64;
                for (idx, file) in wavcraft_core::transcript::models::WHISPER_BASE.files.iter().enumerate() {
                    if folder.join(file.name).is_file() {
                        continue;
                    }
                    let entry = wavcraft_core::transcript::models::WHISPER_BASE.entry(file);
                    let mut dl_progress = |frac: f64| {
                        // Partition progress evenly: 0.0..0.5 covers model downloads and 0.5..1.0 covers transcription.
                        let overall = ((idx as f64 + frac.clamp(0.0, 1.0)) / total_files) * 0.5;
                        let step = (overall * f64::from(STEPS)) as u32;
                        if p.swap(step, Ordering::Relaxed) != step {
                            ctx.request_repaint();
                        }
                    };
                    if let Err(err) = wavcraft_core::transcript::models::download(&entry, &folder, &c, &mut dl_progress) {
                        dl_err = Some(err.to_string());
                        break;
                    }
                }
                let out = match dl_err {
                    Some(err) => Err(err),
                    None => {
                        let mut report = |f: f64| {
                            let step = ((0.5 + f.clamp(0.0, 1.0) * 0.5) * f64::from(STEPS)) as u32;
                            if p.swap(step, Ordering::Relaxed) != step {
                                ctx.request_repaint();
                            }
                        };
                        run_real_from(&folder, &state, &c, &mut report)
                    }
                };
                let _ = tx.send(out);
                ctx.request_repaint();
            });
            match spawned {
                Ok(_) => {
                    self.error = None;
                    self.job = Some(Job { result: rx, progress, cancel, doc_id, start_step });
                }
                Err(e) => self.error = Some(format!("could not start model download: {e}")),
            }
        }
        #[cfg(not(feature = "whisper"))]
        {
            self.start_with(state, doc_id, start_step, ctx, false);
        }
    }

    /// [`TranscriptRun::start`] with the engine chosen by the caller (`fake` selects the fake engine).
    pub fn start_with(&mut self, state: Arc<DocState>, doc_id: u64, start_step: StepId, ctx: &egui::Context, fake: bool) {
        self.cancel();
        let (tx, rx) = channel();
        let progress = Arc::new(AtomicU32::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let (p, c, ctx) = (progress.clone(), cancel.clone(), ctx.clone());
        let spawned = std::thread::Builder::new().name("transcribe".into()).spawn(move || {
            let mut report = |f: f64| {
                let step = (f.clamp(0.0, 1.0) * f64::from(STEPS)) as u32;
                if p.swap(step, Ordering::Relaxed) != step {
                    ctx.request_repaint();
                }
            };
            let out = if fake {
                let mut engine = FakeEngine;
                transcribe(&state, &mut engine, &c, &mut report).map_err(|e| e.to_string())
            } else {
                run_real(&state, &c, &mut report)
            };
            let _ = tx.send(out);
            ctx.request_repaint();
        });
        match spawned {
            Ok(_) => {
                self.error = None;
                self.job = Some(Job { result: rx, progress, cancel, doc_id, start_step });
            }
            Err(e) => self.error = Some(format!("could not start transcription: {e}")),
        }
    }

    /// Stop the running transcription, if any.
    pub fn cancel(&mut self) {
        if let Some(j) = self.job.take() {
            j.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Returns `true` while a transcription or model-download worker job is in flight.
    pub fn running(&self) -> bool {
        self.job.is_some()
    }

    /// How far the running scan is, 0 to 1.
    pub fn progress(&self) -> f32 {
        self.job.as_ref().map_or(0.0, |j| j.progress.load(Ordering::Relaxed).min(STEPS) as f32 / STEPS as f32)
    }

    /// Returns the last transcription or worker startup error message, if any.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Take a finished scan's result. Returns `Some((doc_id, start_step, transcript))` when a run ended successfully with a transcript.
    pub fn poll(&mut self) -> Option<(u64, StepId, Transcript)> {
        let job = self.job.as_ref()?;
        match job.result.try_recv() {
            Ok(Ok(Some(transcript))) => {
                if let Some(j) = self.job.take() {
                    log::info!(target: "wavcraft", "transcription finished: {} words", transcript.words.len());
                    return Some((j.doc_id, j.start_step, transcript));
                }
                None
            }
            // `Ok(None)` signals cooperative cancellation; clear the job silently without surfacing an error.
            Ok(Ok(None)) => {
                self.job = None;
                None
            }
            Ok(Err(e)) => {
                self.job = None;
                self.error = Some(format!("Transcription: {e}"));
                None
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                self.error = Some("Transcription: the worker stopped unexpectedly".to_string());
                None
            }
        }
    }
}
