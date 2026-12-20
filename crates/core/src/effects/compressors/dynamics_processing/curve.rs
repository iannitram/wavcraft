//! Piecewise and spline transfer-curve evaluation for Dynamics Processing.

use super::super::common::{FLOOR_DB, get};
use super::params::dynproc;

/// The transfer curve of Dynamics Processing, from the segment table as Audition lists it.
pub struct Curve {
    thresholds: Vec<f64>,
    /// Slopes (output dB per input dB) of segment 0 (above T1) down to the last.
    slopes: Vec<f64>,
    spline: bool,
}

/// Map a segment type (Neutral, Compressor, Expander) and ratio to its transfer-curve slope (dB out per dB in).
fn slope(kind: f64, ratio: f64, gate_over_50: bool) -> f64 {
    let r = ratio.max(1.0);
    match kind.round() as i64 {
        1 => 1.0 / r,
        2 => {
            if r >= dynproc::INFINITE || (gate_over_50 && r > 50.0) {
                f64::INFINITY
            } else {
                r
            }
        }
        _ => 1.0,
    }
}

impl Curve {
    /// Parse sorted thresholds, segment slopes, noise-gating flag, and spline smoothing from `p`.
    pub fn from_params(p: &[f64]) -> Curve {
        let n = get(p, dynproc::POINTS, 1.0).round().clamp(1.0, 4.0) as usize;
        let gate = get(p, dynproc::NOISE_GATING, 0.0) >= 0.5;
        let mut thresholds: Vec<f64> = (0..n).map(|k| get(p, dynproc::THRESHOLD + k, -20.0)).collect();
        for k in 1..thresholds.len() {
            thresholds[k] = thresholds[k].min(thresholds[k - 1]);
        }
        let slopes = (0..=n).map(|s| slope(get(p, dynproc::SEGMENT + 2 * s, 0.0), get(p, dynproc::SEGMENT + 2 * s + 1, 1.0), gate)).collect();
        Curve { thresholds, slopes, spline: get(p, dynproc::SPLINE, 0.0) >= 0.5 }
    }

    /// Output level (dB) for input level `x` (dB) on the straight-line curve: the first
    /// threshold sits on the unity line and each segment runs from its threshold at its slope.
    /// `inf_out` is the output returned when an infinite-slope gate segment is reached.
    fn linear_with(&self, x: f64, inf_out: f64) -> f64 {
        let Some(&t1) = self.thresholds.first() else { return x };
        if x >= t1 {
            return t1 + (x - t1) * self.slopes[0];
        }
        let mut y = t1;
        for (k, &t) in self.thresholds.iter().enumerate() {
            let s = self.slopes[k + 1];
            let lower = self.thresholds.get(k + 1).copied().unwrap_or(f64::NEG_INFINITY);
            if x >= lower {
                return if s.is_infinite() { inf_out } else { y + (x - t) * s };
            }
            if s.is_infinite() {
                return inf_out;
            }
            y += (lower - t) * s;
        }
        y
    }

    /// The curve, smoothed over +-3 dB when Spline Curves is on.
    pub fn out_db(&self, x: f64) -> f64 {
        if !self.spline {
            return self.linear_with(x, FLOOR_DB).max(FLOOR_DB);
        }
        let n = 7;
        // 7-point uniform boxcar average over [x - 3 dB, x + 3 dB] rounds sharp threshold knees.
        let sum: f64 = (0..n).map(|i| self.linear_with(x - 3.0 + i as f64, FLOOR_DB)).sum();
        (sum / n as f64).max(FLOOR_DB)
    }

    /// Target gain change (dB) at input level `lvl` (dB). Keeps infinite/steep expanders closed at
    /// `FLOOR_DB` down to silence rather than cancelling `FLOOR_DB - FLOOR_DB` back to 0 dB.
    pub(super) fn gain_db(&self, lvl: f64) -> f64 {
        let eval = |x: f64| (self.linear_with(x, x + FLOOR_DB) - x).clamp(FLOOR_DB, 100.0);
        if !self.spline {
            return eval(lvl);
        }
        let n = 7;
        let sum: f64 = (0..n).map(|i| eval(lvl - 3.0 + i as f64)).sum();
        (sum / n as f64).clamp(FLOOR_DB, 100.0)
    }
}
