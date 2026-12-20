//! Optional Whisper model download and transcription startup helper for [`TranscriptRun`].

use std::sync::Arc;
#[cfg(feature = "whisper")]
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
#[cfg(feature = "whisper")]
use std::sync::mpsc::channel;

use wavcraft_core::DocState;
use wavcraft_core::doc::history::StepId;

#[cfg(feature = "whisper")]
use super::super::engine::{model_folder, run_real_from};
use super::TranscriptRun;
#[cfg(feature = "whisper")]
use super::{Job, STEPS};

impl TranscriptRun {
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
}
