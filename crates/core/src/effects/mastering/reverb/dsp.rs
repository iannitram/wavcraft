//! Delay line, damped comb, and allpass primitives for [`super::ReverbStage`].

use std::f64::consts::TAU;

/// One-pole damping low-pass cutoff frequency inside each feedback comb.
const DAMPING_HZ: f64 = 7500.0;
/// Fixed Schroeder allpass feedback coefficient.
const ALLPASS_GAIN: f64 = 0.5;

/// Fixed-length FIFO delay line used for reverb pre-delay.
pub(super) struct DelayLine {
    buf: Vec<f64>,
    pos: usize,
}

impl DelayLine {
    /// Allocate a zero-initialized delay line of length `len.max(1)`.
    pub(super) fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(1)], pos: 0 }
    }

    /// Clear delay memory and reset the read/write head.
    pub(super) fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    /// Push `x` and return the oldest delayed sample.
    #[inline]
    pub(super) fn push_pop(&mut self, x: f64) -> f64 {
        let y = self.buf[self.pos];
        self.buf[self.pos] = x;
        self.pos += 1;
        if self.pos >= self.buf.len() {
            self.pos = 0;
        }
        y
    }
}

/// Parallel damped feedback comb filter tuned to an RT60 decay time.
pub(super) struct DampedComb {
    buf: Vec<f64>,
    pos: usize,
    feedback: f64,
    damp_a: f64,
    lp: f64,
}

impl DampedComb {
    /// Allocate a damped comb of length `len` tuned for `rt60_s` seconds at `sample_rate`.
    pub(super) fn new(len: usize, rt60_s: f64, sample_rate: f64) -> Self {
        let n = len.max(1);
        let delay_s = n as f64 / sample_rate.max(1.0);
        let feedback = 10f64.powf((-3.0 * delay_s) / rt60_s.max(0.05)).clamp(0.0, 0.995);
        let damp_a = (-TAU * DAMPING_HZ / sample_rate.max(1.0)).exp().clamp(0.0, 0.99);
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
        self.lp = (1.0 - self.damp_a) * y + self.damp_a * self.lp;
        let next = x + self.feedback * self.lp;
        self.buf[self.pos] = if next.is_finite() { next } else { 0.0 };
        self.pos += 1;
        if self.pos >= self.buf.len() {
            self.pos = 0;
        }
        y
    }
}

/// Schroeder allpass diffuser stage with fixed gain [`ALLPASS_GAIN`].
pub(super) struct Allpass {
    buf: Vec<f64>,
    pos: usize,
}

impl Allpass {
    /// Allocate a zero-initialized allpass stage of length `len.max(1)`.
    pub(super) fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(1)], pos: 0 }
    }

    /// Clear delay memory and reset the read/write head.
    pub(super) fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    /// Process one sample through the allpass stage.
    #[inline]
    pub(super) fn process(&mut self, x: f64) -> f64 {
        let d = self.buf[self.pos];
        let v = x + ALLPASS_GAIN * d;
        let y = d - ALLPASS_GAIN * v;
        self.buf[self.pos] = if v.is_finite() { v } else { 0.0 };
        self.pos += 1;
        if self.pos >= self.buf.len() {
            self.pos = 0;
        }
        y
    }
}
