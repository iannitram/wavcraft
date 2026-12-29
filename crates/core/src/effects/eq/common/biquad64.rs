//! Double-precision transposed direct form II biquad and `f64` RBJ coefficients for Ultra-Quiet
//! and high-Q (`Q > 100`) Parametric EQ sections.

use std::f64::consts::PI;

use soundcraft_dsp::biquad::Coeffs;

/// Normalized double-precision biquad coefficients (`a0 == 1.0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::effects::eq) struct Coeffs64 {
    pub(in crate::effects::eq) b0: f64,
    pub(in crate::effects::eq) b1: f64,
    pub(in crate::effects::eq) b2: f64,
    pub(in crate::effects::eq) a1: f64,
    pub(in crate::effects::eq) a2: f64,
}

impl Coeffs64 {
    pub(in crate::effects::eq) const IDENTITY: Self = Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };

    pub(in crate::effects::eq) fn from_coeffs32(c: Coeffs) -> Self {
        Self { b0: f64::from(c.b0), b1: f64::from(c.b1), b2: f64::from(c.b2), a1: f64::from(c.a1), a2: f64::from(c.a2) }
    }

    /// Magnitude response in dB at `freq_hz` evaluated in full `f64` precision.
    pub(in crate::effects::eq) fn magnitude_db(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        let sr = if sample_rate.is_finite() { sample_rate.max(1.0) } else { 48_000.0 };
        let f = if freq_hz.is_finite() { freq_hz.clamp(0.0, sr * 0.5) } else { 0.0 };
        let w = 2.0 * PI * f / sr;
        let (s1, c1) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        let num = nr * nr + ni * ni;
        let den = (dr * dr + di * di).max(1e-30);
        (10.0 * (num / den).max(1e-30).log10()).max(-300.0)
    }
}

/// Double-precision transposed direct form II biquad for Ultra-Quiet and high-Q modes.
#[derive(Clone, Copy)]
pub(super) struct Biquad64 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad64 {
    /// Promote single-precision RBJ biquad coefficients to a zero-initialized `f64` section.
    pub(super) fn from_coeffs(c: Coeffs) -> Self {
        Self::from_coeffs64(Coeffs64::from_coeffs32(c))
    }

    /// Build a zero-initialized `f64` biquad directly from double-precision coefficients.
    pub(super) fn from_coeffs64(c: Coeffs64) -> Self {
        Self { b0: c.b0, b1: c.b1, b2: c.b2, a1: c.a1, a2: c.a2, z1: 0.0, z2: 0.0 }
    }

    /// Zero the transposed Direct Form II delay registers `z1` and `z2`.
    pub(super) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Filter `samples` in place using `f64` transposed Direct Form II arithmetic, resetting on non-finite output.
    pub(super) fn process_block(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            let x = if s.is_finite() { f64::from(*s) } else { 0.0 };
            let y = self.b0 * x + self.z1;
            self.z1 = self.b1 * x - self.a1 * y + self.z2;
            self.z2 = self.b2 * x - self.a2 * y;
            if y.is_finite() {
                *s = y as f32;
            } else {
                self.reset();
                *s = 0.0;
            }
        }
    }
}
