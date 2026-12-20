use std::f64::consts::PI;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use soundcraft_dsp::meter::LoudnessMeter;

use crate::spectrogram::Samples;

use super::CHUNK_FRAMES;
use super::scan::{db, read_padded};

/// Taps of the true peak interpolator on each side of a sample.
pub(crate) const HALF_TAPS: usize = 8;
/// Positions per sample: 4x oversampling. Phase 0 is the sample itself, so 3 are interpolated.
const PHASES: usize = 4;

/// Windowed-sinc filters (Hann window, unit DC gain) for the interpolated positions 1/4, 2/4 and
/// 3/4 between two samples. Row `p` holds the taps for position `(p + 1) / PHASES`, applied to
/// the samples `-(HALF_TAPS - 1)..=HALF_TAPS` around the frame.
pub(super) fn kernel() -> [[f32; 2 * HALF_TAPS]; PHASES - 1] {
    let mut out = [[0f32; 2 * HALF_TAPS]; PHASES - 1];
    let h = HALF_TAPS as f64;
    for (p, row) in out.iter_mut().enumerate() {
        let frac = (p + 1) as f64 / PHASES as f64;
        let mut taps = [0f64; 2 * HALF_TAPS];
        for (j, t) in taps.iter_mut().enumerate() {
            let u = (j as f64 - (h - 1.0)) - frac;
            *t = if u.abs() < h { sinc(u) * 0.5 * (1.0 + (PI * u / h).cos()) } else { 0.0 };
        }
        let sum: f64 = taps.iter().sum();
        for (r, t) in row.iter_mut().zip(taps) {
            *r = (t / sum) as f32;
        }
    }
    out
}

fn sinc(u: f64) -> f64 {
    if u == 0.0 {
        1.0
    } else {
        let x = PI * u;
        x.sin() / x
    }
}

/// The largest magnitude among the sample at `at` (an index into `buf`) and its interpolated
/// positions. `at` must be at least `HALF_TAPS` and `HALF_TAPS` short of the end of `buf`.
pub(super) fn true_peak_at(buf: &[f32], at: usize, kernel: &[[f32; 2 * HALF_TAPS]; PHASES - 1]) -> f32 {
    let mut best = buf[at].abs();
    for row in kernel {
        let y: f32 = row.iter().enumerate().map(|(j, &t)| buf[at + j + 1 - HALF_TAPS] * t).sum();
        best = best.max(y.abs());
    }
    best
}

/// The highest true peak (dBTP) in `range` of `src`, through the soundcraft meter [`measure`]
/// reads. The frames are read [`CHUNK_FRAMES`] at a time, so the range never sits in memory.
///
/// [`measure`]: crate::loudness::measure
pub(super) fn true_peak_db_range(src: &dyn Samples, range: Range<u64>, sample_rate: u32, cancel: &AtomicBool) -> Option<f64> {
    let mut meter = LoudnessMeter::new(sample_rate.max(1) as f32, 1);
    let mut planar = vec![vec![0f32; CHUNK_FRAMES]];
    let mut at = range.start;
    while at < range.end {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let n = (range.end - at).min(CHUNK_FRAMES as u64) as usize;
        let Some(buf) = planar.first_mut() else { break };
        src.read(at as usize, &mut buf[..n]);
        meter.process(&planar, n);
        at += n as u64;
    }
    Some(f64::from(meter.true_peak_db()))
}

/// The largest local intersample excess (dB) in `range` of `src`: over every frame, the true peak
/// at it ([`true_peak_at`], the detector's own measure) minus the largest `|sample|` in its
/// interpolation window (`HALF_TAPS - 1` before to `HALF_TAPS` after), in dB. Frames whose window
/// is silent are skipped; 0.0 when none count. Read [`CHUNK_FRAMES`] at a time. `None` when
/// cancelled.
pub(super) fn local_excess_db(src: &dyn Samples, range: Range<u64>, cancel: &AtomicBool) -> Option<f64> {
    let kernel = kernel();
    let mut buf = vec![0f32; CHUNK_FRAMES + 2 * HALF_TAPS];
    let mut best = f64::NEG_INFINITY;
    let mut at = range.start;
    while at < range.end {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let n = (range.end - at).min(CHUNK_FRAMES as u64) as usize;
        read_padded(src, at as i64 - HALF_TAPS as i64, &mut buf[..n + 2 * HALF_TAPS]);
        for i in 0..n {
            let centre = i + HALF_TAPS;
            let window_top = buf[centre + 1 - HALF_TAPS..=centre + HALF_TAPS].iter().fold(0f32, |m, x| m.max(x.abs()));
            if window_top > 0.0 {
                let excess = db(f64::from(true_peak_at(&buf, centre, &kernel))) - db(f64::from(window_top));
                best = best.max(excess);
            }
        }
        at += n as u64;
    }
    Some(if best.is_finite() { best } else { 0.0 })
}
