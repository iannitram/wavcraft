//! Worker thread spawning for full Episode Check scans and loudness measurement.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};

use wavcraft_core::DocState;
use wavcraft_core::check::{self, Report};
use wavcraft_core::loudness::{self, Loudness};

/// Progress is kept in thousandths.
pub(super) const STEPS: u32 = 1000;

/// Handle to an active background Episode Check worker thread.
pub(super) struct Job {
    pub(super) result: Receiver<Result<Option<(Report, Loudness)>, String>>,
    pub(super) progress: Arc<AtomicU32>,
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) state: Arc<DocState>,
}

/// Spawns the background thread that runs `check::scan_doc` followed by `loudness::measure`.
pub(super) fn spawn_scan(state: Arc<DocState>, ctx: &egui::Context) -> Result<Job, String> {
    let (tx, rx) = channel();
    let progress = Arc::new(AtomicU32::new(0));
    let cancel = Arc::new(AtomicBool::new(false));
    let (s, p, c, ctx) = (state.clone(), progress.clone(), cancel.clone(), ctx.clone());
    std::thread::Builder::new()
        .name("episode check".into())
        .spawn(move || {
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
        })
        .map(|_| Job { result: rx, progress, cancel, state })
        .map_err(|e| format!("could not start Episode Check: {e}"))
}
