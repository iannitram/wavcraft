//! Background runner state for Effects › Run Episode Check.

mod refresh;
mod worker;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::TryRecvError;

use wavcraft_core::DocState;
use wavcraft_core::check::Report;
use wavcraft_core::loudness::Loudness;

use self::refresh::Refresh;
use self::worker::{Job, STEPS};

/// A finished check, with the document step it scanned and its measured loudness.
pub struct Checked {
    pub state: Arc<DocState>,
    pub report: Report,
    pub loudness: Loudness,
}

/// The Episode Check run: at most one scan at a time, and the last report.
#[derive(Default)]
pub struct CheckRun {
    /// The document ([`WaveApp::doc_id`](crate::WaveApp)) the last scan was started on.
    pub doc: u64,
    job: Option<Job>,
    checked: Option<Checked>,
    error: Option<String>,
    refresh: Option<Refresh>,
    /// The step the report's rows match after `CHECK fix` (K4.8); `None` means the scanned step.
    adopted: Option<Arc<DocState>>,
}

impl CheckRun {
    /// Start a scan of the whole of `state` on a worker thread. A running scan is cancelled and
    /// the last report is dropped: the new run replaces it.
    pub fn start(&mut self, state: Arc<DocState>, ctx: &egui::Context) {
        self.cancel();
        self.checked = None;
        self.adopted = None;
        match worker::spawn_scan(state, ctx) {
            Ok(job) => {
                self.error = None;
                self.job = Some(job);
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// Stop the running scan, if any. Its result is never taken: the run keeps no report.
    pub fn cancel(&mut self) {
        if let Some(j) = self.job.take() {
            j.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Drop any running scan and any finished report (when a document closes).
    pub fn forget(&mut self) {
        self.cancel();
        refresh::cancel_refresh(&mut self.refresh);
        self.checked = None;
        self.adopted = None;
        self.error = None;
    }

    /// The last finished check, only when it scanned document `doc`: another document's findings
    /// are never shown against this one, and are there again on going back.
    pub fn checked_for(&self, doc: u64) -> Option<&Checked> {
        self.checked().filter(|_| self.doc == doc)
    }

    /// [`CheckRun::checked_for`]'s report.
    pub fn report_for(&self, doc: u64) -> Option<&Report> {
        self.checked_for(doc).map(|c| &c.report)
    }

    /// [`CheckRun::is_stale`], for document `doc`'s own report.
    pub fn stale_for(&self, doc: u64, current: Option<&Arc<DocState>>) -> bool {
        self.doc == doc && self.is_stale(current)
    }

    /// True when a report exists whose rows no longer match `current` (history moved by anything
    /// but a fix from the list).
    pub fn is_stale(&self, current: Option<&Arc<DocState>>) -> bool {
        self.checked.as_ref().is_some_and(|c| current.is_none_or(|cur| !Arc::ptr_eq(cur, self.adopted.as_ref().unwrap_or(&c.state))))
    }

    /// After a fix: the list is `report` and its rows match `state`.
    pub fn adopt(&mut self, state: Arc<DocState>, report: Report) {
        if let Some(c) = self.checked.as_mut() {
            c.report = report;
            self.adopted = Some(state);
        }
    }

    /// True while a background scan is active.
    pub fn running(&self) -> bool {
        self.job.is_some()
    }

    /// The running scan's stop flag, which also tells one run from another.
    pub fn cancel_flag(&self) -> Option<Arc<std::sync::atomic::AtomicBool>> {
        self.job.as_ref().map(|j| j.cancel.clone())
    }

    /// How far the running scan is, 0 to 1 (0 when none runs).
    pub fn progress(&self) -> f32 {
        self.job
            .as_ref()
            .map_or_else(|| if self.checked.is_some() { 1.0 } else { 0.0 }, |j| j.progress.load(Ordering::Relaxed).min(STEPS) as f32 / STEPS as f32)
    }

    /// Take a finished scan's result (call every frame). True when a run ended this call.
    pub fn poll(&mut self) -> bool {
        let Some(job) = &self.job else { return false };
        match job.result.try_recv() {
            Ok(Ok(Some((report, loudness)))) => {
                if let Some(j) = self.job.take() {
                    log::info!(target: "wavcraft", "episode check: {} findings{}", report.findings.len(), if report.truncated { " (truncated)" } else { "" });
                    self.checked = Some(Checked { state: j.state, report, loudness });
                }
            }
            Ok(Ok(None)) => self.job = None,
            Ok(Err(e)) => {
                self.job = None;
                self.error = Some(format!("Episode Check: {e}"));
            }
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                self.error = Some("Episode Check: the scan stopped unexpectedly".to_string());
            }
        }
        true
    }

    /// The last finished check.
    pub fn checked(&self) -> Option<&Checked> {
        self.checked.as_ref()
    }

    /// The last finished check's report.
    #[cfg(test)]
    pub fn report(&self) -> Option<&Report> {
        self.checked.as_ref().map(|c| &c.report)
    }

    /// Why the last run failed, if it did.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
}

impl Drop for CheckRun {
    /// A run dropped with the window or the document stops its worker instead of scanning on.
    fn drop(&mut self) {
        self.cancel();
    }
}
