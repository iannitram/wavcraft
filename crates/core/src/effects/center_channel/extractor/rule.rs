//! Per-bin center-share classification rule for [`super::Extractor`].

use std::f64::consts::PI;

use rustfft::num_complex::Complex64;

use super::super::params::*;

/// How a bin's center share is worked out.
pub(super) struct Rule {
    /// What the left and right bins are multiplied by before they are compared.
    left: Vec<Complex64>,
    right: Vec<Complex64>,
    /// The bins inside the frequency range.
    range: std::ops::RangeInclusive<usize>,
    amp_disc: f64,
    amp_width: f64,
    /// The phase difference (radians) at which nothing is center, and the curve's exponent.
    phase_reach: f64,
    phase_power: f64,
}

impl Rule {
    /// Build a center-extraction rule from effect parameters `p`, FFT `size`, and sample `rate`.
    pub(super) fn new(p: &[f64], size: usize, rate: f64) -> Rule {
        let get = |i: usize| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
        let (phase, pan, delay) = match get(EXTRACT).round().max(0.0) as usize {
            0 => (0.0, 0.0, 0.0),
            1 => (0.0, -1.0, 0.0),
            2 => (0.0, 1.0, 0.0),
            3 => (PI, 0.0, 0.0),
            _ => (get(PHASE).to_radians(), get(PAN) / 100.0, get(DELAY) * 0.001),
        };
        // A source panned to `pan` with constant power: undo its level in each channel.
        let angle = (pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
        let bins = size / 2 + 1;
        let hz = |k: usize| k as f64 * rate / size as f64;
        let (start, end) = range_hz(p);
        let bleed = get(BLEED).clamp(0.0, 100.0);
        // Fitted to independent noise at Crossover Bleed 50 to 100 (see the module's notes).
        let reach = get(PHASE_DISCRIMINATION) / 5.0 * (25.0 + 1.45 * (100.0 - bleed.max(50.0)));
        Rule {
            left: vec![Complex64::new(angle.sin(), 0.0); bins],
            right: (0..bins).map(|k| Complex64::from_polar(angle.cos(), phase + 2.0 * PI * hz(k) * delay)).collect(),
            range: (start * size as f64 / rate).ceil().max(0.0) as usize..=(end * size as f64 / rate).floor().max(0.0) as usize,
            amp_disc: get(AMP_DISCRIMINATION).max(0.0),
            amp_width: get(AMP_BANDWIDTH).max(1e-3),
            phase_reach: reach.clamp(1.0, 180.0).to_radians(),
            phase_power: (bleed / 50.0).min(1.0),
        }
    }

    /// Bin `k`'s center share, 0 to 1.
    pub(super) fn share(&self, k: usize, l: Complex64, r: Complex64) -> f64 {
        if !self.range.contains(&k) {
            return 0.0;
        }
        let (l, r) = (l * self.left[k], r * self.right[k]);
        let apart = (10.0 * ((l.norm_sqr() + 1e-30) / (r.norm_sqr() + 1e-30)).log10()).abs();
        let by_level = (1.0 - (apart - self.amp_disc) / self.amp_width).clamp(0.0, 1.0);
        if by_level <= 0.0 || self.phase_power <= 0.0 {
            return by_level;
        }
        let turn = (l * r.conj()).arg().abs() / self.phase_reach;
        by_level * (0.5 + 0.5 * (PI * turn.min(1.0)).cos()).powf(self.phase_power)
    }
}
