//! Double-precision transposed Direct Form II biquad filter for the Mastering Equalizer.

use std::f64::consts::TAU;

/// Double-precision transposed Direct Form II biquad filter.
#[derive(Clone, Copy, Debug)]
pub(in crate::effects::mastering) struct Biquad64 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad64 {
    /// Unity pass-through biquad constant.
    pub(in crate::effects::mastering) const IDENTITY: Self = Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 };

    /// Normalize `(b0, b1, b2, a0, a1, a2)` into a stable biquad or return [`Self::IDENTITY`].
    pub(in crate::effects::mastering) fn new(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        if !a0.is_finite() || a0.abs() < 1e-18 {
            return Self::IDENTITY;
        }
        let inv = 1.0 / a0;
        let out = Self { b0: b0 * inv, b1: b1 * inv, b2: b2 * inv, a1: a1 * inv, a2: a2 * inv, z1: 0.0, z2: 0.0 };
        if out.b0.is_finite() && out.b1.is_finite() && out.b2.is_finite() && out.a1.is_finite() && out.a2.is_finite() { out } else { Self::IDENTITY }
    }

    /// Clear filter delay state.
    pub(in crate::effects::mastering) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Process a single sample through the biquad.
    #[inline]
    pub(in crate::effects::mastering) fn process_sample(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if y.is_finite() {
            y
        } else {
            self.reset();
            0.0
        }
    }

    /// Frequency response magnitude squared `|H(e^{j w})|^2` at `hz`.
    pub(in crate::effects::mastering) fn mag_sq(&self, hz: f64, sample_rate: f64) -> f64 {
        if !sample_rate.is_finite() || sample_rate <= 0.0 || !hz.is_finite() {
            return 1.0;
        }
        let w = TAU * hz / sample_rate;
        let c1 = w.cos();
        let s1 = w.sin();
        let c2 = (2.0 * w).cos();
        let s2 = (2.0 * w).sin();
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        let den = dr * dr + di * di;
        if den <= 1e-30 { 1.0 } else { (nr * nr + ni * ni) / den }
    }
}
