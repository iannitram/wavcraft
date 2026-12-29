//! Mastering Loudness Maximizer: linked brickwall peak limiter.
//!
//! Follows the law measured from Audition 2025 across 0..100 %: pre-gain `+18.5 * a dB` into a
//! zero-latency brickwall ceiling at `-1.5 * a dBFS` (`a = amount / 100`).

const HOLD_MS: f64 = 5.0;
const RELEASE_MS: f64 = 60.0;

pub(super) struct MaximizerStage {
    makeup: f64,
    ceiling: f64,
    hold_samples: usize,
    release_coeff: f64,
    env: f64,
    hold_left: usize,
}

impl MaximizerStage {
    pub(super) fn new(amount_pct: f64, sample_rate: f64) -> Self {
        let a = (amount_pct / 100.0).clamp(0.0, 1.0);
        let makeup = if a > 0.0 { 10f64.powf((18.5 * a) / 20.0) } else { 1.0 };
        let ceiling = if a > 0.0 { 10f64.powf((-1.5 * a) / 20.0) } else { 1.0 };
        let sr = sample_rate.max(1.0);
        let hold_samples = ((HOLD_MS * 0.001 * sr).round() as usize).max(1);
        let release_coeff = (-1.0 / (RELEASE_MS * 0.001 * sr)).exp();
        Self { makeup, ceiling, hold_samples, release_coeff, env: 0.0, hold_left: 0 }
    }

    pub(super) fn reset(&mut self) {
        self.env = 0.0;
        self.hold_left = 0;
    }

    /// Process one multi-channel frame in place without allocating.
    #[inline]
    pub(super) fn process_frame(&mut self, frame: &mut [f64]) {
        let mut peak = 0.0f64;
        for s in frame.iter_mut() {
            *s *= self.makeup;
            peak = peak.max(s.abs());
        }
        if peak >= self.env {
            self.env = peak;
            self.hold_left = self.hold_samples;
        } else if self.hold_left > 0 {
            self.hold_left -= 1;
        } else {
            self.env = peak + self.release_coeff * (self.env - peak);
        }
        let gain = if self.env > self.ceiling { self.ceiling / self.env } else { 1.0 };
        if gain < 1.0 {
            for s in frame.iter_mut() {
                *s *= gain;
            }
        }
    }
}
