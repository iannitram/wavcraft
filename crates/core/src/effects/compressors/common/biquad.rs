//! RBJ Audio EQ Cookbook 2nd-order biquad filters and 4th-order Linkwitz-Riley crossover splits
//! shared by the multiband crossovers and the Dynamics Processing side chain.

use std::f64::consts::PI;

#[derive(Clone, Copy, Default)]
pub(in crate::effects::compressors) struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    /// Design an RBJ Audio EQ Cookbook 2nd-order low-pass biquad at `fc` Hz with quality factor `q`.
    pub(in crate::effects::compressors) fn lowpass(fc: f64, q: f64, rate: f64) -> Biquad {
        let w = 2.0 * PI * (fc / rate).clamp(1e-5, 0.49);
        let (s, c) = w.sin_cos();
        let a = s / (2.0 * q);
        let a0 = 1.0 + a;
        Biquad { b0: (1.0 - c) / 2.0 / a0, b1: (1.0 - c) / a0, b2: (1.0 - c) / 2.0 / a0, a1: -2.0 * c / a0, a2: (1.0 - a) / a0, z1: 0.0, z2: 0.0 }
    }
    /// Design an RBJ Audio EQ Cookbook 2nd-order high-pass biquad at `fc` Hz with quality factor `q`.
    pub(in crate::effects::compressors) fn highpass(fc: f64, q: f64, rate: f64) -> Biquad {
        let w = 2.0 * PI * (fc / rate).clamp(1e-5, 0.49);
        let (s, c) = w.sin_cos();
        let a = s / (2.0 * q);
        let a0 = 1.0 + a;
        Biquad { b0: (1.0 + c) / 2.0 / a0, b1: -(1.0 + c) / a0, b2: (1.0 + c) / 2.0 / a0, a1: -2.0 * c / a0, a2: (1.0 - a) / a0, z1: 0.0, z2: 0.0 }
    }
    /// Advance one sample through this transposed Direct Form II biquad section.
    pub(in crate::effects::compressors) fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
    /// Zero the biquad's transposed Direct Form II delay registers `z1` and `z2`.
    pub(in crate::effects::compressors) fn clear(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

pub(in crate::effects::compressors) const BUTTER_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// A Linkwitz-Riley 4th-order split: two Butterworth sections each way. `lp + hp` is an allpass.
#[derive(Clone, Copy)]
pub(in crate::effects::compressors) struct Split {
    lp: [Biquad; 2],
    hp: [Biquad; 2],
}

impl Split {
    /// Build a 4th-order Linkwitz-Riley crossover at `fc` Hz from paired Butterworth low-pass and high-pass sections.
    pub(in crate::effects::compressors) fn new(fc: f64, rate: f64) -> Split {
        Split { lp: [Biquad::lowpass(fc, BUTTER_Q, rate); 2], hp: [Biquad::highpass(fc, BUTTER_Q, rate); 2] }
    }
    /// Split one sample into phase-aligned `(low, high)` outputs whose sum is an allpass.
    pub(in crate::effects::compressors) fn tick(&mut self, x: f64) -> (f64, f64) {
        let l = self.lp[0].tick(x);
        let l = self.lp[1].tick(l);
        let h = self.hp[0].tick(x);
        let h = self.hp[1].tick(h);
        (l, h)
    }
    /// Reset delay states in all four Butterworth biquad sections of this crossover.
    pub(in crate::effects::compressors) fn clear(&mut self) {
        self.lp.iter_mut().chain(self.hp.iter_mut()).for_each(Biquad::clear);
    }
}
