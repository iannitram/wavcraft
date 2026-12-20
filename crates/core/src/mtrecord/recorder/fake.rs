//! Synthetic clock-paced multitrack input loop for `WAVCRAFT_FAKE_INPUT=1`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::super::takes::TakePlan;
use super::{FAKE_BLOCK, StopReport, TakeWriter, Written, fake_samples};

/// Drive the synthetic input loop until `stop` is set or every writer has failed.
pub(in crate::mtrecord) fn run_fake(writers: Vec<(TakePlan, TakeWriter)>, rate: u32, stop: &AtomicBool) -> StopReport {
    let mut writers: Vec<(TakePlan, TakeWriter, bool)> = writers.into_iter().map(|(p, w)| (p, w, true)).collect();
    let mut report = StopReport::default();
    let t0 = Instant::now();
    let mut at = 0u64;
    while !stop.load(Ordering::SeqCst) && writers.iter().any(|w| w.2) {
        let due = t0 + Duration::from_secs_f64((at + FAKE_BLOCK as u64) as f64 / f64::from(rate));
        let now = Instant::now();
        if due > now {
            std::thread::sleep((due - now).min(Duration::from_millis(20)));
            if Instant::now() < due {
                continue;
            }
        }
        // One track failing (disk full, file gone) stops that track only: the others go on.
        for (plan, w, live) in writers.iter_mut().filter(|w| w.2) {
            let planar: Vec<Vec<f32>> = plan.inputs.iter().map(|c| fake_samples(*c, at, FAKE_BLOCK, rate)).collect();
            if let Err(e) = w.write(&planar) {
                report.failures.push(format!("writing {}: {e}", plan.path.display()));
                *live = false;
            }
        }
        at += FAKE_BLOCK as u64;
    }
    // Finish every writer, whatever the others did: each result is kept on its own.
    for (plan, w, _) in writers {
        match w.finish() {
            Ok(f) => report.written.push(Written { track: plan.track, path: plan.path, frames: f }),
            Err(e) => report.failures.push(format!("finishing {}: {e}", plan.path.display())),
        }
    }
    report
}
