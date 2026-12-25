use std::f64::consts::PI;

use rustfft::FftPlanner;
use rustfft::num_complex::Complex64;

use super::super::graphic_phase_shifter::{bspline, interp};
use super::params::{COUNT, FFT_SIZE, FFT_SIZES, MAX_POINTS, MIN_DB, POINTS, SPLINE, WINDOW};

/// The gain axis's warp, in dB.
const WARP: f64 = 85.0;

/// Where `db` sits on the gain axis: 0 is minus infinity, 1 is 0 dB.
pub fn axis(db: f64) -> f64 {
    if db <= MIN_DB {
        0.0
    } else if db <= 0.0 {
        10f64.powf(db / WARP)
    } else {
        2.0 - 10f64.powf(-db / WARP)
    }
}

/// The level in dB at `y` on the gain axis.
pub fn from_axis(y: f64) -> f64 {
    let db = if y <= 1.0 { WARP * y.max(0.0).log10() } else { -WARP * (2.0 - y).max(1e-3).log10() };
    db.max(MIN_DB)
}

/// The points as (Hz, dB), left to right.
pub fn points(p: &[f64]) -> Vec<(f64, f64)> {
    let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
    let n = (get(COUNT, 2.0).round() as usize).clamp(2, MAX_POINTS);
    let mut out: Vec<(f64, f64)> = (0..n).map(|k| (get(POINTS + 2 * k, 0.0).max(0.0), get(POINTS + 2 * k + 1, 0.0))).collect();
    // A stable sort: points above each other keep their order, which is a vertical step.
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// The drawn curve, ready to be read at any frequency.
pub struct GainCurve {
    line: Vec<(f64, f64)>,
}

impl GainCurve {
    pub fn from_params(p: &[f64]) -> GainCurve {
        let pts: Vec<(f64, f64)> = points(p).into_iter().map(|(hz, db)| (hz, axis(db))).collect();
        let spline = p.get(SPLINE).is_some_and(|v| *v >= 0.5);
        let mut line = if spline { bspline(&pts, 2) } else { pts };
        line.sort_by(|a, b| a.0.total_cmp(&b.0));
        GainCurve { line }
    }

    /// The curve's height on the gain axis at `hz`.
    pub fn height(&self, hz: f64) -> f64 {
        interp(&self.line, hz)
    }

    /// The linear gain at `hz`.
    pub fn gain(&self, hz: f64) -> f64 {
        let db = from_axis(self.height(hz));
        if db <= MIN_DB { 0.0 } else { 10f64.powf(db / 20.0) }
    }
}

/// The zeroth-order modified Bessel function of the first kind.
fn bessel_i0(x: f64) -> f64 {
    let q = x * x / 4.0;
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > sum * 1e-17 && k < 200.0 {
        term *= q / (k * k);
        sum += term;
        k += 1.0;
    }
    sum
}

/// Window number `kind` at `x`, -1 to 1 across the filter.
fn window(kind: usize, x: f64) -> f64 {
    let cos = |k: f64| (k * PI * x).cos();
    // Kaiser's shape for a given sidelobe level.
    let kaiser = |db: f64| {
        let beta = 0.1102 * (db - 8.7);
        bessel_i0(beta * (1.0 - x * x).max(0.0).sqrt()) / bessel_i0(beta)
    };
    match kind {
        0 => 1.0 - x.abs(),
        1 => 0.5 + 0.5 * cos(1.0),
        2 => 0.54 + 0.46 * cos(1.0),
        // Audition's Gaussian is a parabola.
        4 => 1.0 - x * x,
        5 => 0.35875 + 0.48829 * cos(1.0) + 0.14128 * cos(2.0) + 0.01168 * cos(3.0),
        6 => kaiser(140.0),
        7 => kaiser(180.0),
        _ => 0.42 + 0.5 * cos(1.0) + 0.08 * cos(2.0),
    }
}

/// The filter's taps (FFT Size of them, centre at the middle, the first always 0) at `rate`.
pub fn taps(p: &[f64], rate: f64) -> Vec<f64> {
    let choice = |i: usize, d: usize| p.get(i).filter(|v| v.is_finite()).map_or(d, |v| v.round().max(0.0) as usize);
    let m = 32usize << choice(FFT_SIZE, 6).min(FFT_SIZES.len() - 1);
    let kind = choice(WINDOW, 3);
    let curve = GainCurve::from_params(p);
    let mut spec: Vec<Complex64> = (0..m)
        .map(|k| {
            let j = if k <= m / 2 { k } else { m - k };
            Complex64::new(curve.gain(j as f64 * rate / m as f64), 0.0)
        })
        .collect();
    // The doubled ends (see the module's notes). A flat 0 dB curve is left alone.
    if spec.iter().any(|s| s.re != 1.0) {
        spec[0] *= 2.0;
        spec[m / 2] *= 2.0;
    }
    FftPlanner::<f64>::new().plan_fft_inverse(m).process(&mut spec);
    (0..m)
        .map(|i| {
            if i == 0 {
                return 0.0;
            }
            let n = i as f64 - (m / 2) as f64;
            spec[(i + m / 2) % m].re / m as f64 * window(kind, n / (m as f64 / 2.0))
        })
        .collect()
}
