use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use wavcraft_core::DocState;
use wavcraft_core::check::{self, Report};
use wavcraft_core::loudness::{self, Loudness};

/// Progress is kept in thousandths.
const STEPS: u32 = 1000;

struct Job {
    result: Receiver<Result<Option<(Report, Loudness)>, String>>,
    progress: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
    state: Arc<DocState>,
}

/// A finished check, with the document step it scanned and its measured loudness.
pub struct Checked {
    pub state: Arc<DocState>,
    pub report: Report,
    pub loudness: Loudness,
}

/// The Episode Check run: at most one scan at a time, and the last report.
#[derive(Default)]
pub struct CheckRun {
    job: Option<Job>,
    checked: Option<Checked>,
    error: Option<String>,
    refresh: Option<Refresh>,
    /// The step the report's rows match after `CHECK fix` (K4.8); `None` means the scanned step.
    adopted: Option<Arc<DocState>>,
}

/// The summary's loudness re-measured on a worker for a step after the checked one (K5.3).
struct Refresh {
    state: Arc<DocState>,
    rx: Receiver<Loudness>,
    cancel: Arc<AtomicBool>,
    shown: Loudness,
}

impl CheckRun {
    /// Start a scan of the whole of `state` on a worker thread. A running scan is cancelled and
    /// the last report is dropped: the new run replaces it.
    pub fn start(&mut self, state: Arc<DocState>, ctx: &egui::Context) {
        self.cancel();
        self.checked = None;
        self.adopted = None;
        let (tx, rx) = channel();
        let progress = Arc::new(AtomicU32::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let (s, p, c, ctx) = (state.clone(), progress.clone(), cancel.clone(), ctx.clone());
        let spawned = std::thread::Builder::new().name("episode check".into()).spawn(move || {
            let mut report = |f: f64| {
                let step = (f.clamp(0.0, 1.0) * f64::from(STEPS)) as u32;
                // The passes report once per short window: repaint only when the bar would move.
                if p.swap(step, Ordering::Relaxed) != step {
                    ctx.request_repaint();
                }
            };
            let out = check::scan_doc(&s, &c, &mut report).map_err(|e| e.to_string()).and_then(|opt| match opt {
                None => Ok(None),
                Some(rep) => match loudness::measure(&s, 0..s.len_frames(), &c, &mut |_| {}) {
                    Ok(loud) => Ok(Some((rep, loud))),
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted || c.load(Ordering::Relaxed) => Ok(None),
                    Err(e) => Err(e.to_string()),
                },
            });
            let _ = tx.send(out);
            ctx.request_repaint();
        });
        match spawned {
            Ok(_) => {
                self.error = None;
                self.job = Some(Job { result: rx, progress, cancel, state });
            }
            Err(e) => self.error = Some(format!("could not start Episode Check: {e}")),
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
        if let Some(r) = self.refresh.take() {
            r.cancel.store(true, Ordering::Relaxed);
        }
        self.checked = None;
        self.adopted = None;
        self.error = None;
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

    pub fn running(&self) -> bool {
        self.job.is_some()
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

    /// The summary's loudness for `current` (K5.3: it refreshes after each fix): the check's own
    /// measurement on the step it scanned, otherwise one re-measured on a worker, the last value
    /// shown until it lands.
    pub fn summary_loudness(&mut self, current: &Arc<DocState>, ctx: &egui::Context) -> Option<Loudness> {
        let checked = self.checked.as_ref()?;
        if Arc::ptr_eq(current, &checked.state) {
            return Some(checked.loudness);
        }
        let last = self.refresh.as_ref().map_or(checked.loudness, |r| r.shown);
        if let Some(r) = self.refresh.as_mut().filter(|r| Arc::ptr_eq(&r.state, current)) {
            if let Ok(l) = r.rx.try_recv() {
                r.shown = l;
            }
            return Some(r.shown);
        }
        if let Some(old) = self.refresh.take() {
            old.cancel.store(true, Ordering::Relaxed);
        }
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (s, c, ctx) = (current.clone(), cancel.clone(), ctx.clone());
        let _ = std::thread::Builder::new().name("check-summary".into()).spawn(move || {
            if let Ok(l) = loudness::measure(&s, 0..s.len_frames(), &c, &mut |_| {}) {
                let _ = tx.send(l);
                ctx.request_repaint();
            }
        });
        self.refresh = Some(Refresh { state: current.clone(), rx, cancel, shown: last });
        Some(last)
    }

    /// The last finished check's report.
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
