//! Worker-thread spawners ([`Job::spawn_replace`] and [`Job::spawn_with`]) for background document edits.

use std::io;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::channel;

use super::{FULL, Job};
use crate::doc::DocState;
use crate::doc::edit::{self, ChannelMask, Crossfades, Edit, EditError};

impl Job {
    /// Start `replace_range(base, range, channels, label, xf, …, producer)` on a worker thread.
    /// `wake` is called when progress moves by a percent and when the job ends (the window's
    /// `request_repaint`).
    pub fn spawn_replace<F>(
        base: Arc<DocState>,
        range: Range<u64>,
        channels: ChannelMask,
        label: &str,
        xf: Crossfades,
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
        mut producer: F,
    ) -> Job
    where
        F: FnMut(u64, &[&[f32]], &mut [&mut [f32]]) -> io::Result<()> + Send + 'static,
    {
        let (tx, rx) = channel();
        let progress = Arc::new(AtomicU32::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let (w_base, w_progress, w_cancel, w_label) = (base.clone(), progress.clone(), cancel.clone(), label.to_string());
        let spawned = std::thread::Builder::new().name("job".into()).spawn(move || {
            let (start, total) = (range.start, range.end.saturating_sub(range.start).max(1));
            let mut last = 0;
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                edit::replace_range(&w_base, range.clone(), channels, &w_label, xf, &w_cancel, |at, input, output| {
                    producer(at, input, output)?;
                    let done = at + input.first().map_or(0, |c| c.len() as u64) - start;
                    let permille = (((done as f64 / total as f64) * f64::from(FULL)) as u32).min(FULL);
                    // A finished producer is not a finished job: the last 0.1 % is the join.
                    w_progress.fetch_max(permille.min(FULL - 1), Ordering::Relaxed);
                    if permille >= last + 10 {
                        last = permille;
                        if let Some(w) = &wake {
                            w();
                        }
                    }
                    Ok(())
                })
            }));
            let result = outcome.unwrap_or_else(|_| Err(EditError::Io(io::Error::other("the job stopped unexpectedly"))));
            if result.is_ok() {
                w_progress.store(FULL, Ordering::Relaxed);
            }
            let _ = tx.send(result);
            if let Some(w) = &wake {
                w();
            }
        });
        if let Err(e) = spawned {
            // No thread: the first poll reports it.
            let (tx, rx) = channel();
            let _ = tx.send(Err(EditError::Io(e)));
            return Job { label: label.to_string(), base, progress, cancel, result: rx };
        }
        Job { label: label.to_string(), base, progress, cancel, result: rx }
    }

    /// Start any edit that makes its own result from `base` on a worker thread (A161: Convert
    /// Sample Type, which changes the length and the rate, so it is no `replace_range`). `work`
    /// gets the state, the cancel flag and a progress callback (0.0 to 1.0); `wake` as
    /// [`Job::spawn_replace`].
    pub fn spawn_with<F>(base: Arc<DocState>, label: &str, wake: Option<Arc<dyn Fn() + Send + Sync>>, work: F) -> Job
    where
        F: FnOnce(&DocState, &AtomicBool, &mut dyn FnMut(f64)) -> Result<Edit, EditError> + Send + 'static,
    {
        let (tx, rx) = channel();
        let progress = Arc::new(AtomicU32::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let (w_base, w_progress, w_cancel) = (base.clone(), progress.clone(), cancel.clone());
        let spawned = std::thread::Builder::new().name("job".into()).spawn(move || {
            let mut last = 0;
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                let mut report = |p: f64| {
                    let permille = ((p.clamp(0.0, 1.0) * f64::from(FULL)) as u32).min(FULL - 1);
                    w_progress.fetch_max(permille, Ordering::Relaxed);
                    if permille >= last + 10 {
                        last = permille;
                        if let Some(w) = &wake {
                            w();
                        }
                    }
                };
                work(&w_base, &w_cancel, &mut report)
            }));
            let result = outcome.unwrap_or_else(|_| Err(EditError::Io(io::Error::other("the job stopped unexpectedly"))));
            if result.is_ok() {
                w_progress.store(FULL, Ordering::Relaxed);
            }
            let _ = tx.send(result);
            if let Some(w) = &wake {
                w();
            }
        });
        if let Err(e) = spawned {
            let (tx, rx) = channel();
            let _ = tx.send(Err(EditError::Io(e)));
            return Job { label: label.to_string(), base, progress, cancel, result: rx };
        }
        Job { label: label.to_string(), base, progress, cancel, result: rx }
    }
}
