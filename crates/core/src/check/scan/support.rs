//! Shared scan helpers: progress ticker, finding sink, carry state, finding constructors, and padded reads.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::spectrogram::Samples;

use super::super::{Finding, Kind, MAX_FINDINGS, Severity};

/// Progress through the passes after the main loop: 0.5 to 1.0 by frames read, with the cancel
/// flag checked at each step.
pub(in super::super) struct Ticker<'a> {
    cancel: &'a AtomicBool,
    progress: &'a mut dyn FnMut(f64),
    done: u64,
    total: u64,
}

impl<'a> Ticker<'a> {
    /// Creates a ticker covering `total` frames across the secondary passes.
    pub(super) fn new(cancel: &'a AtomicBool, progress: &'a mut dyn FnMut(f64), total: u64) -> Self {
        Self { cancel, progress, done: 0, total }
    }

    /// `frames` more of the passes' work is done. `None` when the scan is cancelled (and then
    /// nothing is reported).
    pub(in super::super) fn step(&mut self, frames: u64) -> Option<()> {
        if self.cancel.load(Ordering::Relaxed) {
            return None;
        }
        self.done = self.done.saturating_add(frames).min(self.total);
        let part = if self.total == 0 { 1.0 } else { self.done as f64 / self.total as f64 };
        (self.progress)(0.5 + 0.5 * part);
        Some(())
    }

    /// Reports completion (`1.0`) to the progress callback.
    pub(super) fn finish(&mut self) {
        (self.progress)(1.0);
    }
}

/// Findings kept so far, and whether any were dropped past [`MAX_FINDINGS`].
#[derive(Default)]
pub(in super::super) struct Sink {
    pub(super) findings: Vec<Finding>,
    pub(super) truncated: bool,
}

impl Sink {
    /// Appends `finding` if under [`MAX_FINDINGS`], otherwise marks the sink truncated.
    pub(in super::super) fn push(&mut self, finding: Finding) {
        if self.findings.len() >= MAX_FINDINGS {
            self.truncated = true;
        } else {
            self.findings.push(finding);
        }
    }
}

/// One channel's open runs, carried from chunk to chunk: clipped (first frame, length, largest
/// magnitude) and over-ceiling (first and last over frame, highest peak).
#[derive(Default)]
pub(super) struct Carry {
    pub(super) clip: Option<(u64, u64, f32)>,
    pub(super) tp: Option<(u64, u64, f32)>,
}

/// Builds a [`Kind::Clipping`] finding for `channel` covering `start..end` with peak `top`.
pub(super) fn clip_finding(channel: usize, start: u64, end: u64, top: f32) -> Finding {
    Finding { kind: Kind::Clipping, severity: Severity::Error, channel: Some(channel), start, end, value: f64::from(top), excess_db: 0.0 }
}

/// Builds a [`Kind::TruePeak`] finding for `channel` covering `start..end` with peak `top`.
pub(super) fn true_peak_finding(channel: usize, start: u64, end: u64, top: f32) -> Finding {
    Finding { kind: Kind::TruePeak, severity: Severity::Error, channel: Some(channel), start, end, value: db(f64::from(top)), excess_db: 0.0 }
}

/// Builds a [`Kind::DeadAir`] finding covering `start..end` with maximum level `top`.
pub(super) fn dead_air_finding(start: u64, end: u64, top: f32) -> Finding {
    Finding { kind: Kind::DeadAir, severity: Severity::Warning, channel: None, start, end, value: db(f64::from(top)), excess_db: 0.0 }
}

/// Converts linear amplitude `x` to dBFS (`-inf` for `x <= 0.0`).
pub(in super::super) fn db(x: f64) -> f64 {
    if x <= 0.0 { f64::NEG_INFINITY } else { 20.0 * x.log10() }
}

/// Fill `out` with `src` from `start`, which may be negative or run past the end. Outside the
/// source the samples are silence.
pub(in super::super) fn read_padded(src: &dyn Samples, start: i64, out: &mut [f32]) {
    out.fill(0.0);
    let lo = start.max(0);
    let hi = (start + out.len() as i64).min(src.len() as i64);
    if hi > lo {
        let at = (lo - start) as usize;
        src.read(lo as usize, &mut out[at..at + (hi - lo) as usize]);
    }
}
