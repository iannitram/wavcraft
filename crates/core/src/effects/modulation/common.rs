//! Shared modulation DSP primitives: cosine-interpolated random walk and fractional delay line.

use std::f64::consts::PI;

/// A cosine-interpolated random walk in -1..1 that moves to a new random point `rate` times a
/// second.
#[derive(Clone)]
pub(super) struct Wander {
    seed: u64,
    phase: f64,
    from: f64,
    to: f64,
}

impl Wander {
    /// Creates a deterministic random-walk generator from `seed`, drawing its initial `from`/`to` endpoints.
    ///
    /// Mixes `seed` with the 64-bit golden-ratio constant and forces the LSB to 1 so the xorshift64*
    /// state can never be zero.
    pub(super) fn new(seed: u64) -> Wander {
        let mut w = Wander { seed: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, phase: 0.0, from: 0.0, to: 0.0 };
        w.from = w.next_random();
        w.to = w.next_random();
        w
    }
    /// Advances the xorshift64* PRNG and returns a uniform sample in `-1.0..1.0` using 53 mantissa bits.
    fn next_random(&mut self) -> f64 {
        // xorshift64*
        self.seed ^= self.seed >> 12;
        self.seed ^= self.seed << 25;
        self.seed ^= self.seed >> 27;
        let r = self.seed.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        r as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
    /// Advances phase by `inc` (segments per sample, `rate_hz / sample_rate`) and returns the
    /// raised-cosine-interpolated value in `-1.0..=1.0`.
    pub(super) fn step(&mut self, inc: f64) -> f64 {
        self.phase += inc;
        while self.phase >= 1.0 {
            self.phase -= 1.0;
            self.from = self.to;
            self.to = self.next_random();
        }
        // Raised-cosine easing guarantees zero slope at segment boundaries to avoid pitch clicks.
        self.from + (self.to - self.from) * (1.0 - (PI * self.phase).cos()) * 0.5
    }
}

/// A delay line read at a fractional delay.
#[derive(Clone)]
pub(super) struct Line {
    buf: Vec<f32>,
    at: usize,
}

impl Line {
    /// Allocates a zeroed circular delay buffer of at least 4 samples (required for 4-point cubic reads).
    pub(super) fn new(frames: usize) -> Line {
        Line { buf: vec![0.0; frames.max(4)], at: 0 }
    }
    /// Writes sample `x` at the current write cursor and advances the cursor modulo buffer length.
    pub(super) fn push(&mut self, x: f32) {
        self.buf[self.at] = x;
        self.at = (self.at + 1) % self.buf.len();
    }
    /// Zeroes the delay buffer and resets the write cursor to 0 without reallocating.
    pub(super) fn clear(&mut self) {
        self.buf.iter_mut().for_each(|s| *s = 0.0);
        self.at = 0;
    }
    /// The sample `d` frames before the last one pushed (`d` at least 1 for a delay; 0 is the
    /// last sample).
    ///
    /// Clamps `d` to `0.0..=(len - 3)` samples so 4-point Catmull-Rom cubic interpolation (`cubic = true`
    /// and `whole >= 1`) never reads out of bounds; falls back to linear interpolation otherwise.
    pub(super) fn read(&self, d: f64, cubic: bool) -> f32 {
        let n = self.buf.len();
        let d = d.clamp(0.0, (n - 3) as f64);
        let whole = d.floor() as usize;
        let frac = (d - whole as f64) as f32;
        let at = |k: usize| self.buf[(self.at + 2 * n - 1 - k) % n];
        if cubic && whole >= 1 {
            // 4-point Catmull-Rom cubic polynomial evaluated via Horner's method.
            let (y0, y1, y2, y3) = (at(whole - 1), at(whole), at(whole + 1), at(whole + 2));
            let c1 = 0.5 * (y2 - y0);
            let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
            let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
            ((c3 * frac + c2) * frac + c1) * frac + y1
        } else {
            at(whole) + (at(whole + 1) - at(whole)) * frac
        }
    }
}
