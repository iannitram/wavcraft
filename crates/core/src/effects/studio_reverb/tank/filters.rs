//! Biquad band-limiting and multi-tap early-reflection delay line for [`super::ReverbTank`].

use std::f64::consts::{SQRT_2, TAU};

/// Six early-reflection tap offsets (ms) relative to the Room Size onset.
const ER_TAPS_MS: [f64; 6] = [0.0, 4.7, 11.3, 18.1, 25.9, 34.3];
/// Per-tap polarity-alternating gains for the early-reflection cluster.
const ER_GAINS: [f64; 6] = [0.52, -0.44, 0.37, -0.31, 0.25, -0.20];

/// Double-precision transposed Direct Form II biquad used for reverb input band-limiting.
#[derive(Clone, Copy)]
pub(super) struct Biquad64 {
    active: bool,
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad64 {
    /// Unity bypass biquad constant.
    pub(super) const BYPASS: Self = Self { active: false, b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 };

    /// Construct a 2nd-order Butterworth high-pass (`high == true`) or low-pass filter.
    pub(super) fn butterworth(high: bool, freq_hz: f64, sr: f64) -> Self {
        if !sr.is_finite() || !freq_hz.is_finite() || sr * 0.49 <= 20.0 {
            return Self::BYPASS;
        }
        let fc = freq_hz.clamp(20.0, sr * 0.49);
        let w0 = TAU * fc / sr;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / SQRT_2;
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = if high { ((1.0 + cw) * 0.5, -(1.0 + cw), (1.0 + cw) * 0.5) } else { ((1.0 - cw) * 0.5, 1.0 - cw, (1.0 - cw) * 0.5) };
        let inv = 1.0 / a0;
        Self { active: true, b0: b0 * inv, b1: b1 * inv, b2: b2 * inv, a1: -2.0 * cw * inv, a2: (1.0 - alpha) * inv, z1: 0.0, z2: 0.0 }
    }

    /// Clear filter delay state.
    pub(super) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Process one sample through the biquad.
    #[inline]
    pub(super) fn process(&mut self, x: f64) -> f64 {
        if !self.active {
            return x;
        }
        let y = self.b0 * x + self.z1;
        let z1 = self.b1 * x - self.a1 * y + self.z2;
        let z2 = self.b2 * x - self.a2 * y;
        self.z1 = if z1.abs() < 1e-18 { 0.0 } else { z1 };
        self.z2 = if z2.abs() < 1e-18 { 0.0 } else { z2 };
        if y.is_finite() {
            y
        } else {
            self.reset();
            0.0
        }
    }
}

/// Six-tap early-reflection delay line anchored at the Room Size onset.
pub(super) struct DelayTapLine {
    buf: Vec<f64>,
    pos: usize,
    taps: [usize; 6],
}

impl DelayTapLine {
    /// Allocate and compute tap offsets from `onset_samples`, `room_scale`, and sample rate `sr`.
    pub(super) fn new(onset_samples: usize, room_scale: f64, sr: f64) -> Self {
        let mut taps = [0usize; 6];
        let mut max_tap = onset_samples.max(1);
        for (i, &ms) in ER_TAPS_MS.iter().enumerate() {
            let offset = (ms * room_scale * 0.001 * sr).round() as usize;
            let d = onset_samples.saturating_add(offset).max(1);
            taps[i] = d;
            max_tap = max_tap.max(d);
        }
        Self { buf: vec![0.0; max_tap + 2], pos: 0, taps }
    }

    /// Zero the delay buffer and reset the write head.
    pub(super) fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    /// Write `x` and return the weighted sum of all six early-reflection taps.
    #[inline]
    pub(super) fn push_and_read(&mut self, x: f64) -> f64 {
        let len = self.buf.len();
        self.buf[self.pos] = x;
        let mut er = 0.0;
        for (i, &g) in ER_GAINS.iter().enumerate() {
            let idx = (self.pos + len - self.taps[i]) % len;
            er += g * self.buf[idx];
        }
        self.pos += 1;
        if self.pos >= len {
            self.pos = 0;
        }
        er
    }
}
