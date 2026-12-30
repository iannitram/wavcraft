//! Damped feedback comb and Schroeder allpass diffusion stages for [`super::ReverbTank`].

use std::f64::consts::TAU;

/// Parallel damped feedback comb filter implementing late reverberation decay.
pub(super) struct DampedComb {
    buf: Vec<f64>,
    pos: usize,
    feedback: f64,
    damp_a: f64,
    lp: f64,
}

impl DampedComb {
    /// Allocate a comb of length `len` tuned for `decay_s` seconds and `damping_frac` (`0..=1`).
    pub(super) fn new(len: usize, decay_s: f64, damping_frac: f64, sr: f64) -> Self {
        let n = len.max(1);
        let delay_s = n as f64 / sr.max(1.0);
        // Damping gently absorbs high frequencies inside the loop and slightly shortens HF decay,
        // matching the measured -50 to -60 dB/s transition across Damping 0..100 %.
        let effective_rt60 = decay_s * (1.0 - 0.16 * damping_frac);
        let feedback = 10f64.powf((-3.0 * delay_s) / effective_rt60.max(0.05)).clamp(0.0, 0.996);
        let damp_a = if damping_frac <= 1e-6 {
            0.0
        } else {
            let cut_hz = 18_000.0 * (2500.0 / 18_000.0_f64).powf(damping_frac);
            (-TAU * cut_hz / sr.max(1.0)).exp().clamp(0.0, 0.98)
        };
        Self { buf: vec![0.0; n], pos: 0, feedback, damp_a, lp: 0.0 }
    }

    /// Clear delay memory and damping low-pass state.
    pub(super) fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
        self.lp = 0.0;
    }

    /// Process one sample through the damped comb filter.
    #[inline]
    pub(super) fn process(&mut self, x: f64) -> f64 {
        let y = self.buf[self.pos];
        let lp = (1.0 - self.damp_a) * y + self.damp_a * self.lp;
        self.lp = if lp.abs() < 1e-18 { 0.0 } else { lp };
        let next = x + self.feedback * self.lp;
        self.buf[self.pos] = if next.is_finite() && next.abs() >= 1e-18 { next } else { 0.0 };
        self.pos += 1;
        if self.pos >= self.buf.len() {
            self.pos = 0;
        }
        y
    }
}

/// Variable-diffusion Schroeder allpass filter stage.
pub(super) struct Allpass {
    buf: Vec<f64>,
    pos: usize,
    gain: f64,
}

impl Allpass {
    /// Allocate an allpass diffuser with delay `len` and feedback coefficient `gain`.
    pub(super) fn new(len: usize, gain: f64) -> Self {
        Self { buf: vec![0.0; len.max(1)], pos: 0, gain }
    }

    /// Clear delay memory and reset the write head.
    pub(super) fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    /// Process one sample through the allpass stage.
    #[inline]
    pub(super) fn process(&mut self, x: f64) -> f64 {
        if self.gain <= 1e-6 {
            return x;
        }
        let d = self.buf[self.pos];
        let v = x + self.gain * d;
        let y = d - self.gain * v;
        self.buf[self.pos] = if v.is_finite() && v.abs() >= 1e-18 { v } else { 0.0 };
        self.pos += 1;
        if self.pos >= self.buf.len() {
            self.pos = 0;
        }
        y
    }
}
