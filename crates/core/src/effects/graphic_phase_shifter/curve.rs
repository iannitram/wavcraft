use std::f64::consts::PI;

use rustfft::FftPlanner;
use rustfft::num_complex::Complex64;

use super::params::{COUNT, FFT_SIZE, FFT_SIZES, MAX_POINTS, POINTS, SCALE, SPLINE};

/// The points as (Hz, degrees), in order.
pub fn points(p: &[f64]) -> Vec<(f64, f64)> {
    let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
    let n = (get(COUNT, 2.0).round() as usize).clamp(2, MAX_POINTS);
    (0..n).map(|k| (get(POINTS + 2 * k, 0.0).max(0.0), get(POINTS + 2 * k + 1, 0.0).clamp(-360.0, 360.0))).collect()
}

/// Precomputed phase curve for fast repeated evaluation (such as drawing the dialog graph).
pub struct PhaseCurve {
    log: bool,
    sorted: Vec<(f64, f64)>,
}

impl PhaseCurve {
    pub fn from_params(p: &[f64]) -> PhaseCurve {
        let log = p.get(SCALE).copied().unwrap_or(1.0) >= 0.5;
        let spline = p.get(SPLINE).copied().unwrap_or(0.0) >= 0.5;
        let x = |f: f64| if log { f.max(1e-3).log10() } else { f };
        let pts: Vec<(f64, f64)> = points(p).into_iter().map(|(f, d)| (x(f), d)).collect();
        let mut sorted = if spline { bspline(&pts, 1) } else { pts };
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
        PhaseCurve { log, sorted }
    }

    pub fn at(&self, hz: f64) -> f64 {
        let x = if self.log { hz.max(1e-3).log10() } else { hz };
        interp(&self.sorted, x)
    }
}

/// The curve's phase in degrees at each of `freqs` (Hz).
pub fn phase_at(p: &[f64], freqs: &[f64]) -> Vec<f64> {
    let curve = PhaseCurve::from_params(p);
    freqs.iter().map(|&f| curve.at(f)).collect()
}

/// Linear interpolation along `pts` (sorted by x), flat past both ends.
pub(in crate::effects) fn interp(pts: &[(f64, f64)], x: f64) -> f64 {
    let (Some(first), Some(last)) = (pts.first(), pts.last()) else { return 0.0 };
    if x <= first.0 {
        return first.1;
    }
    if x >= last.0 {
        return last.1;
    }
    let i = pts.partition_point(|p| p.0 <= x).max(1);
    let (a, b) = (pts[i - 1], pts[i]);
    if b.0 - a.0 <= 0.0 { b.1 } else { a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0) }
}

/// Samples per B-spline segment.
const SPLINE_STEPS: usize = 64;

/// A uniform cubic B-spline over control points `pts`, sampled densely. Each end point is used
/// `extra` more times.
pub(in crate::effects) fn bspline(pts: &[(f64, f64)], extra: usize) -> Vec<(f64, f64)> {
    let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else { return Vec::new() };
    let mut c = Vec::with_capacity(pts.len() + 2 * extra);
    c.extend(std::iter::repeat_n(first, extra));
    c.extend_from_slice(pts);
    c.extend(std::iter::repeat_n(last, extra));
    let mut out = Vec::with_capacity(c.len() * SPLINE_STEPS);
    for w in c.windows(4) {
        for s in 0..SPLINE_STEPS {
            let t = s as f64 / SPLINE_STEPS as f64;
            let b = [
                (1.0 - t).powi(3) / 6.0,
                (3.0 * t.powi(3) - 6.0 * t * t + 4.0) / 6.0,
                (-3.0 * t.powi(3) + 3.0 * t * t + 3.0 * t + 1.0) / 6.0,
                t.powi(3) / 6.0,
            ];
            let x = (0..4).map(|k| b[k] * w[k].0).sum();
            let y = (0..4).map(|k| b[k] * w[k].1).sum();
            out.push((x, y));
        }
    }
    out.push(last);
    out
}

/// The FIR taps (FFT Size / 4 of them, centre at the middle) for these settings at `rate`.
pub fn taps(p: &[f64], rate: f64) -> Vec<f64> {
    let size = FFT_SIZES[(p.get(FFT_SIZE).copied().unwrap_or(0.0).round() as usize).min(3)] as usize;
    let m = size / 4;
    let freqs: Vec<f64> = (0..=m / 2).map(|k| k as f64 * rate / m as f64).collect();
    let phase = phase_at(p, &freqs);
    let mut spec: Vec<Complex64> = (0..m)
        .map(|k| {
            let j = if k <= m / 2 { k } else { m - k };
            if j == 0 || j == m / 2 {
                return Complex64::new(1.0, 0.0);
            }
            let ph = phase[j].to_radians();
            Complex64::new(ph.cos(), if k <= m / 2 { ph.sin() } else { -ph.sin() })
        })
        .collect();
    FftPlanner::<f64>::new().plan_fft_inverse(m).process(&mut spec);
    (0..m)
        .map(|i| {
            let n = i as f64 - (m / 2) as f64;
            let w = 0.5 + 0.5 * (PI * n / (m as f64 / 2.0)).cos();
            spec[(i + m - m / 2) % m].re / m as f64 * w
        })
        .collect()
}
