//! Background worker thread lifecycle for the Sample Statistics scan.

use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use wavcraft_core::DocState;
use wavcraft_core::stats::{self, DEFAULT_RMS_WINDOW_MS, Stats};

use super::{Measured, StatsPanel};

pub(super) struct Job {
    result: Receiver<Result<Option<Stats>, String>>,
    progress: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
    state: Arc<DocState>,
    whole: bool,
}

impl Job {
    pub(super) fn progress(&self) -> u32 {
        self.progress.load(Ordering::Relaxed)
    }
}

impl StatsPanel {
    /// Start a scan of `range` of `state` on a worker thread (a running scan is cancelled).
    pub fn start(&mut self, state: Arc<DocState>, range: Range<u64>, whole: bool, ctx: &egui::Context) {
        self.cancel();
        let (tx, rx) = channel();
        let progress = Arc::new(AtomicU32::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let (s, p, c, ctx) = (state.clone(), progress.clone(), cancel.clone(), ctx.clone());
        let spawned = std::thread::Builder::new().name("amplitude statistics".into()).spawn(move || {
            let mut report = |f: f64| {
                p.store((f.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
                ctx.request_repaint();
            };
            let out = stats::scan(&s, range, DEFAULT_RMS_WINDOW_MS, &mut report, &c).map_err(|e| e.to_string());
            let _ = tx.send(out);
            ctx.request_repaint();
        });
        match spawned {
            Ok(_) => {
                self.error = None;
                self.job = Some(Job { result: rx, progress, cancel, state, whole });
            }
            Err(e) => self.error = Some(format!("could not start the scan: {e}")),
        }
    }

    pub fn cancel(&mut self) {
        if let Some(j) = self.job.take() {
            j.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn running(&self) -> bool {
        self.job.is_some()
    }

    /// The running scan's stop flag, which also tells one scan from another.
    pub fn scan_flag(&self) -> Option<Arc<AtomicBool>> {
        self.job.as_ref().map(|j| j.cancel.clone())
    }

    /// Take a finished scan's result (call every frame).
    pub fn poll(&mut self) {
        let Some(job) = &self.job else { return };
        match job.result.try_recv() {
            Ok(Ok(Some(stats))) => {
                if let Some(j) = self.job.take() {
                    log::info!(target: "wavcraft", "amplitude statistics: {}", stats.summary());
                    self.measured = Some(Measured { state: j.state, stats, whole: j.whole });
                }
            }
            Ok(Ok(None)) => self.job = None,
            Ok(Err(e)) => {
                self.job = None;
                self.error = Some(format!("Sample Statistics: {e}"));
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                self.error = Some("Sample Statistics: the scan stopped unexpectedly".to_string());
            }
        }
    }

    /// Drop results that belong to another document.
    pub fn forget(&mut self) {
        self.cancel();
        self.measured = None;
    }
}
