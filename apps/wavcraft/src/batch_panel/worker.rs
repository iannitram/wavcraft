//! Input discovery and background worker lifecycle for the Batch Process panel.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;

use wavcraft_core::batch::{self, Event, Outcome};
use wavcraft_core::io::OpenOptions;

use super::state::{AUDIO_EXTENSIONS, BatchPanel, Msg, Running};

/// Returns `true` if `p` has a case-insensitive extension listed in `AUDIO_EXTENSIONS`.
fn ext_ok(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| AUDIO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

impl BatchPanel {
    /// Returns `true` while a background batch worker thread is active.
    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    /// Add a file, or the audio files directly inside a folder (sorted by name). Returns how many were added.
    pub fn add_path(&mut self, path: &Path) -> Result<usize, String> {
        if self.running() {
            return Err("a batch is running".to_string());
        }
        let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut found = Vec::new();
        if meta.is_dir() {
            let entries = std::fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
            found.extend(entries.flatten().map(|e| e.path()).filter(|p| p.is_file() && ext_ok(p)));
            found.sort();
        } else {
            found.push(path.to_path_buf());
        }
        let mut added = 0;
        for p in found {
            if !self.job.inputs.contains(&p) {
                self.job.inputs.push(p);
                added += 1;
            }
        }
        self.results.clear();
        Ok(added)
    }

    /// Start the run on a worker thread.
    pub fn start(&mut self, sessions_root: &Path, ctx: &egui::Context) -> Result<(), String> {
        if self.running() {
            return Err("a batch is already running".to_string());
        }
        if self.job.inputs.is_empty() {
            return Err("no files to process".to_string());
        }
        if self.job.out_dir.as_os_str().is_empty() {
            return Err("no output folder".to_string());
        }
        self.results = vec![None; self.job.inputs.len()];
        (self.current, self.file_progress, self.overall, self.message) = (None, 0.0, 0.0, None);
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (job, flag, ctx) = (self.job.clone(), cancel.clone(), ctx.clone());
        let opts = OpenOptions { sessions_root: Some(sessions_root.to_path_buf()), ..OpenOptions::default() };
        std::thread::Builder::new()
            .name("batch".into())
            .spawn(move || {
                batch::run(&job, &opts, &flag, &mut |e| {
                    let _ = tx.send(Msg::Event(e));
                    ctx.request_repaint();
                });
                let _ = tx.send(Msg::Done);
                ctx.request_repaint();
            })
            .map_err(|e| format!("could not start the worker: {e}"))?;
        self.run = Some(Running { rx, cancel });
        log::info!(target: "wavcraft", "batch started: {} files, {} steps, output {}", self.job.inputs.len(), self.job.ops.len(), self.job.out_dir.display());
        Ok(())
    }

    /// Signals the active batch worker to stop after its current step via the shared cancellation flag.
    pub fn cancel(&self) {
        if let Some(r) = &self.run {
            r.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Take what the worker has sent (called every frame, window shown or not).
    pub fn poll(&mut self) {
        let Some(run) = &self.run else { return };
        let mut done = false;
        while let Ok(m) = run.rx.try_recv() {
            match m {
                Msg::Event(Event::Started { index, .. }) => (self.current, self.file_progress) = (Some(index), 0.0),
                Msg::Event(Event::Progress { file, overall, .. }) => (self.file_progress, self.overall) = (file, overall),
                Msg::Event(Event::Finished { index, outcome }) => {
                    if let Some(slot) = self.results.get_mut(index) {
                        *slot = Some(outcome);
                    }
                }
                Msg::Done => done = true,
            }
        }
        // Treat channel disconnect like Msg::Done so a panicked worker still clears `self.run` and unlocks the UI.
        if done || run.rx.try_recv().is_err_and(|e| matches!(e, std::sync::mpsc::TryRecvError::Disconnected)) {
            self.run = None;
            self.current = None;
            let (ok, failed, _) = self.counts();
            // Files never reached after a cancel have no result yet.
            for r in self.results.iter_mut().filter(|r| r.is_none()) {
                *r = Some(Outcome::Cancelled);
            }
            if self.results.contains(&Some(Outcome::Cancelled)) {
                self.message = Some("Cancelled.".to_string());
            } else {
                self.overall = 1.0;
                self.message = Some(format!("Done: {ok} ok, {failed} failed."));
            }
            log::info!(target: "wavcraft", "batch finished: {}", self.status_line());
        }
    }

    /// Tallies completed per-file outcomes as `(ok, failed, cancelled)`.
    pub(super) fn counts(&self) -> (usize, usize, usize) {
        let n = |f: fn(&Outcome) -> bool| self.results.iter().flatten().filter(|o| f(o)).count();
        (n(|o| matches!(o, Outcome::Ok { .. })), n(|o| matches!(o, Outcome::Failed { .. })), n(|o| matches!(o, Outcome::Cancelled)))
    }
}
