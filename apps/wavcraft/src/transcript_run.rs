//! Background transcription worker (L1.11): runs `wavcraft_core::transcript::transcribe` on a
//! worker thread with progress and Cancel, streamed from the document (statspanel.rs pattern).
//! `WAVCRAFT_FAKE_SPEECH=1` selects the fake speech engine.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use wavcraft_core::DocState;
use wavcraft_core::doc::history::StepId;
use wavcraft_core::transcript::{FakeEngine, Transcript, transcribe};

/// The user-facing status a scan shows when it cannot start. `feature_compiled` says whether the
/// `whisper` feature was built in.
pub fn unavailable_status(feature_compiled: bool) -> &'static str {
    if feature_compiled {
        "Transcription needs its speech model; download the whisper base model to enable it."
    } else {
        "Transcription is not available in this build; rebuild with the whisper feature to enable it."
    }
}

/// Progress is kept in thousandths.
const STEPS: u32 = 1000;

struct Job {
    result: Receiver<Result<Option<Transcript>, String>>,
    progress: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
    doc_id: u64,
    start_step: StepId,
}

/// Whether starting real transcription requires downloading missing Whisper model files first.
/// Always `false` when `WAVCRAFT_FAKE_SPEECH=1` or when built without the `whisper` feature.
pub fn needs_model_download() -> bool {
    let fake = std::env::var("WAVCRAFT_FAKE_SPEECH").as_deref() == Ok("1");
    #[cfg(feature = "whisper")]
    {
        needs_model_download_in(&model_folder(), fake)
    }
    #[cfg(not(feature = "whisper"))]
    {
        needs_model_download_in(Path::new(""), fake)
    }
}

/// Pure helper for `needs_model_download` against an explicit `folder` and `fake` flag.
pub(crate) fn needs_model_download_in(folder: &Path, fake: bool) -> bool {
    if fake {
        return false;
    }
    #[cfg(feature = "whisper")]
    {
        !wavcraft_core::transcript::models::missing_files(folder, &wavcraft_core::transcript::models::WHISPER_BASE).is_empty()
    }
    #[cfg(not(feature = "whisper"))]
    {
        let _ = folder;
        false
    }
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

/// Resolves the Whisper model directory from `WAVCRAFT_MODELS_DIR` (direct or root layout) or the default models path.
#[cfg(feature = "whisper")]
fn model_folder() -> std::path::PathBuf {
    use wavcraft_core::transcript::models::{WHISPER_BASE, default_models_dir, model_dir};
    if let Some(dir) = std::env::var_os("WAVCRAFT_MODELS_DIR").filter(|d| !d.is_empty()) {
        let root = std::path::PathBuf::from(dir);
        if root.join("config.json").is_file() {
            return root;
        }
        return model_dir(&root, &WHISPER_BASE);
    }
    model_dir(&default_models_dir(), &WHISPER_BASE)
}

/// Runs real Whisper transcription using the resolved model folder.
#[cfg(feature = "whisper")]
fn run_real(state: &DocState, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> Result<Option<Transcript>, String> {
    run_real_from(&model_folder(), state, cancel, progress)
}

/// Fallback when built without the `whisper` feature; delegates to `run_real_from` to return the unavailable status.
#[cfg(not(feature = "whisper"))]
fn run_real(state: &DocState, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> Result<Option<Transcript>, String> {
    run_real_from(Path::new(""), state, cancel, progress)
}

/// Loads `WhisperEngine` from `folder` and transcribes `state`, mapping missing models or disabled builds to `unavailable_status`.
fn run_real_from(folder: &Path, state: &DocState, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> Result<Option<Transcript>, String> {
    #[cfg(feature = "whisper")]
    {
        let mut engine = match wavcraft_core::transcript::WhisperEngine::load(folder) {
            Ok(engine) => engine,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(unavailable_status(true).to_string());
            }
            Err(e) => return Err(e.to_string()),
        };
        transcribe(state, &mut engine, cancel, progress).map_err(|e| e.to_string())
    }
    #[cfg(not(feature = "whisper"))]
    {
        let _ = (folder, state, cancel, progress);
        Err(unavailable_status(false).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};
    use wavcraft_core::doc::history::History;
    use wavcraft_core::doc::{Channel, Piece, SourceFormat};
    use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

    const RATE: u32 = 48_000;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> TempDir {
            let path = std::env::temp_dir().join(format!("wavcraft-transcript-run-test-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            TempDir(path)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn test_doc(dir: &TempDir, seconds: usize) -> (Arc<DocState>, StepId) {
        let n = seconds * RATE as usize;
        let tone: Vec<f32> = (0..n).map(|i| (0.25 * (2.0 * std::f64::consts::PI * 220.0 * i as f64 / f64::from(RATE)).sin()) as f32).collect();
        let store = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
        let channels = [tone.clone(), tone]
            .iter()
            .map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(store.append(b).unwrap()).unwrap())))
            .collect();
        let history = History::new(DocState::new(store, channels, RATE, SourceFormat::synthetic(RATE, 2)).unwrap(), 0);
        (history.current().clone(), history.current_id())
    }

    #[test]
    fn a_run_with_fake_engine_ends_with_transcript() {
        let dir = TempDir::new("fake");
        let (state, start_step) = test_doc(&dir, 65);
        let mut run = TranscriptRun::default();
        run.start_with(state, 7, start_step, &egui::Context::default(), true);
        assert!(run.running());
        let until = Instant::now() + Duration::from_secs(60);
        let mut result = None;
        while result.is_none() {
            assert!(Instant::now() < until, "the transcription did not finish");
            result = run.poll();
            if result.is_none() {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        assert!(!run.running());
        assert_eq!(run.error(), None);
        let (done_doc, done_step, transcript) = result.unwrap();
        assert_eq!(done_doc, 7);
        assert_eq!(done_step, start_step);
        assert_eq!(transcript.words.len(), 3);
        assert_eq!(transcript.words[0].start, 48_000);
        assert_eq!(transcript.words[0].end, 72_000);
    }

    #[test]
    fn a_cancelled_run_returns_none() {
        let dir = TempDir::new("cancel");
        let (state, start_step) = test_doc(&dir, 65);
        let mut run = TranscriptRun::default();
        run.start_with(state, 7, start_step, &egui::Context::default(), true);
        run.cancel();
        assert!(!run.running());
        assert_eq!(run.progress(), 0.0);
        std::thread::sleep(Duration::from_millis(100));
        assert!(run.poll().is_none());
        assert_eq!(run.error(), None);
    }

    #[test]
    fn a_run_without_model_files_returns_a_plain_error() {
        let dir = TempDir::new("missing-model");
        let empty = dir.0.join("empty-models");
        std::fs::create_dir_all(&empty).unwrap();
        let (state, _) = test_doc(&dir, 2);
        let err = run_real_from(&empty, &state, &AtomicBool::new(false), &mut |_| {}).unwrap_err();
        assert_eq!(err, unavailable_status(cfg!(feature = "whisper")));
    }

    #[test]
    fn needs_model_download_reflects_feature_fake_flag_and_folder_contents() {
        let dir = TempDir::new("needs-download");
        let empty = dir.0.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert!(!needs_model_download_in(&empty, true));
        assert_eq!(needs_model_download_in(&empty, false), cfg!(feature = "whisper"));
    }
}
