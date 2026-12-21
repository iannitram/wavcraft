//! Two-channel RMS meter pair and reading types.

use super::super::METER_RATE;
use super::{RMS_WINDOW_MS, RmsMeter, window_samples};

/// What a channel's RMS reading shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RmsReading {
    /// The window's RMS, dBFS.
    pub rms_db: f32,
}

/// Two channel RMS meters, the pair of [`super::super::Levels`].
#[derive(Debug, Clone, PartialEq)]
pub struct RmsLevels {
    rate: f32,
    meters: [RmsMeter; 2],
}

impl Default for RmsLevels {
    /// Default stereo RMS meter pair at `METER_RATE` with [`RMS_WINDOW_MS`].
    fn default() -> Self {
        RmsLevels::new(METER_RATE, RMS_WINDOW_MS)
    }
}

impl RmsLevels {
    /// Two silent meters whose window is `window_ms` at `rate` Hz.
    pub fn new(rate: f32, window_ms: f32) -> RmsLevels {
        let w = window_samples(rate, window_ms);
        RmsLevels { rate, meters: [RmsMeter::new(w), RmsMeter::new(w)] }
    }

    /// The window length, samples (both channels share it).
    pub fn window(&self) -> usize {
        self.meters[0].window()
    }

    /// Feed channel `ch` (0 or 1; a larger number means 1) its next samples.
    pub fn feed(&mut self, ch: usize, samples: &[f32]) {
        self.meters[ch.min(1)].feed(samples);
    }

    /// Feed channel `ch` (a larger number means 1) a block by its sum of squares over `frames` frames (B4.4).
    pub fn feed_energy(&mut self, ch: usize, sum_of_squares: f64, frames: usize) {
        self.meters[ch.min(1)].feed_energy(sum_of_squares, frames);
    }

    /// Channel `ch`'s reading (a larger number means 1).
    pub fn reading(&self, ch: usize) -> RmsReading {
        RmsReading { rms_db: self.meters[ch.min(1)].rms_db() }
    }

    /// Set both windows to `window_ms` at the rate given to [`RmsLevels::new`]. Both start over.
    pub fn set_window_ms(&mut self, window_ms: f32) {
        let w = window_samples(self.rate, window_ms);
        for m in &mut self.meters {
            m.set_window(w);
        }
    }

    /// Both channels back to silence, same window.
    pub fn reset(&mut self) {
        for m in &mut self.meters {
            m.reset();
        }
    }
}
