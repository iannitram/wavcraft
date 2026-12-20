//! Background loudness refresh for the Episode Check summary after fixes (K5.3).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};

use wavcraft_core::DocState;
use wavcraft_core::loudness::{self, Loudness};

use super::CheckRun;

/// The summary's loudness re-measured on a worker for a step after the checked one (K5.3).
pub(super) struct Refresh {
    state: Arc<DocState>,
    rx: Receiver<Loudness>,
    cancel: Arc<AtomicBool>,
    shown: Loudness,
}

/// Cancels and drops any in-flight summary loudness refresh worker.
pub(super) fn cancel_refresh(refresh: &mut Option<Refresh>) {
    if let Some(old) = refresh.take() {
        old.cancel.store(true, Ordering::Relaxed);
    }
}

impl CheckRun {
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
        cancel_refresh(&mut self.refresh);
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
}
