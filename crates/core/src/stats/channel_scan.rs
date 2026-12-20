//! Streaming per-channel amplitude statistics accumulator.

use super::types::{CLIP_LEVEL, ChannelStats};

mod finish;

/// The streaming accumulator for one channel.
#[derive(Debug, Clone)]
pub struct ChannelScan {
    window: u64,
    first: u64,
    next: u64,
    peak: f32,
    peak_frame: u64,
    min: f32,
    min_frame: u64,
    max: f32,
    max_frame: u64,
    sum: f64,
    sum_sq: f64,
    win_sq: f64,
    win_sum: f64,
    win_n: u64,
    account_dc: bool,
    windows: u64,
    rms_min_quiet: f64,
    rms_min: f64,
    rms_max: f64,
    rms_sum: f64,
    run_start: u64,
    run_len: u64,
    run_negative: bool,
    runs: u64,
    clipped: u64,
    starts: Vec<u64>,
    bits_or: u64,
    fractional: bool,
}

impl ChannelScan {
    /// A scan whose first frame is `first_frame` of the document, with RMS windows of
    /// `window_frames` (at least 1).
    pub fn new(first_frame: u64, window_frames: u64) -> ChannelScan {
        ChannelScan {
            window: window_frames.max(1),
            first: first_frame,
            next: first_frame,
            peak: 0.0,
            peak_frame: first_frame,
            min: f32::INFINITY,
            min_frame: first_frame,
            max: f32::NEG_INFINITY,
            max_frame: first_frame,
            sum: 0.0,
            sum_sq: 0.0,
            win_sq: 0.0,
            win_sum: 0.0,
            win_n: 0,
            account_dc: false,
            windows: 0,
            rms_min_quiet: f64::INFINITY,
            rms_min: f64::INFINITY,
            rms_max: 0.0,
            rms_sum: 0.0,
            run_start: 0,
            run_len: 0,
            run_negative: false,
            runs: 0,
            clipped: 0,
            starts: Vec::new(),
            bits_or: 0,
            fractional: false,
        }
    }

    /// Take the mean out before the RMS (A315): window RMS uses each window's own mean, total RMS
    /// the mean of everything added. Off by default.
    pub fn with_account_for_dc(mut self, on: bool) -> ChannelScan {
        self.account_dc = on;
        self
    }

    /// Take the next samples, in order. Non-finite values count as 0.
    pub fn add(&mut self, chunk: &[f32]) {
        for &raw in chunk {
            let frame = self.next;
            self.next += 1;
            let x = if raw.is_finite() { raw } else { 0.0 };
            if x.abs() > self.peak {
                self.peak = x.abs();
                self.peak_frame = frame;
            }
            if x < self.min {
                self.min = x;
                self.min_frame = frame;
            }
            if x > self.max {
                self.max = x;
                self.max_frame = frame;
            }
            let v = f64::from(x);
            self.sum += v;
            self.sum_sq += v * v;
            self.win_sq += v * v;
            self.win_sum += v;
            self.win_n += 1;
            if self.win_n == self.window {
                finish::close_window(self);
            }
            if x.abs() >= CLIP_LEVEL {
                let negative = x < 0.0;
                if self.run_len > 0 && self.run_negative != negative {
                    finish::close_run(self);
                }
                if self.run_len == 0 {
                    self.run_start = frame;
                    self.run_negative = negative;
                }
                self.run_len += 1;
            } else if self.run_len > 0 {
                finish::close_run(self);
            }
            let scaled = f64::from(x) * 8_388_608.0;
            if scaled.fract() == 0.0 {
                self.bits_or |= (scaled as i64).unsigned_abs();
            } else {
                self.fractional = true;
            }
        }
    }

    /// Frames taken so far.
    pub fn frames(&self) -> u64 {
        self.next - self.first
    }

    /// The numbers for what was added.
    pub fn finish(self) -> ChannelStats {
        finish::finish_scan(self)
    }

    /// Dynamic range in dB between the loudest and quietest non-silent RMS window.
    pub(super) fn dynamic_range_db(&self) -> Option<f64> {
        finish::dynamic_range_db(self)
    }
}
