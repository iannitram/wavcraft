//! Double-precision transposed Direct Form II RBJ biquad filter for DeHummer.

use std::f64::consts::TAU;

/// Double-precision transposed Direct Form II biquad.
#[derive(Clone, Copy)]
pub(super) struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    /// Unity pass-through biquad constant.
    pub(super) const IDENTITY: Biquad = Biquad { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 };

    /// RBJ peaking filter: `gain_db` at `freq`, unity far away, width set by `q`.
    pub(super) fn peaking(freq: f64, q: f64, gain_db: f64, rate: f64) -> Biquad {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = TAU * freq / rate;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        if !a0.is_finite() || a0.abs() < 1e-18 {
            return Self::IDENTITY;
        }
        Biquad {
            b0: (1.0 + alpha * a) / a0,
            b1: -2.0 * cw / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: -2.0 * cw / a0,
            a2: (1.0 - alpha / a) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// RBJ constant-0dB-peak bandpass filter for Output Hum Only audition.
    pub(super) fn bandpass(freq: f64, q: f64, rate: f64) -> Biquad {
        let w0 = TAU * freq / rate;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q);
        let a0 = 1.0 + alpha;
        if !a0.is_finite() || a0.abs() < 1e-18 {
            return Self::IDENTITY;
        }
        Biquad { b0: alpha / a0, b1: 0.0, b2: -alpha / a0, a1: -2.0 * cw / a0, a2: (1.0 - alpha) / a0, z1: 0.0, z2: 0.0 }
    }

    /// Clear filter delay state.
    pub(super) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Process a single sample through the biquad.
    #[inline]
    pub(super) fn tick(&mut self, x: f64) -> f64 {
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

    /// Squared magnitude response `|H(e^{j w})|^2` at `hz`.
    pub(super) fn mag_sq(&self, hz: f64, rate: f64) -> f64 {
        let w = TAU * hz / rate;
        let (s1, c1) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        let den = dr * dr + di * di;
        if den <= 1e-30 { 1.0 } else { (nr * nr + ni * ni) / den }
    }
}
