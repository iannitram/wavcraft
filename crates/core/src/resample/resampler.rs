//! Stateless windowed-sinc sample-rate converter.

use super::Quality;
use super::kernel::Kernel;

/// Converts between two sample rates by windowed-sinc interpolation.
#[derive(Debug, Clone)]
pub struct Resampler {
    in_rate: u32,
    out_rate: u32,
    quality: Quality,
    /// Input frames per output frame (`in_rate / out_rate`).
    ratio: f64,
    kernel: Kernel,
}

impl Resampler {
    /// A resampler from `in_rate` to `out_rate` (both above 0; a 0 is taken as 1).
    pub fn new(in_rate: u32, out_rate: u32, quality: Quality) -> Resampler {
        let (in_rate, out_rate) = (in_rate.max(1), out_rate.max(1));
        let ratio = f64::from(in_rate) / f64::from(out_rate);
        let kernel = Kernel::new(ratio, quality);
        Resampler { in_rate, out_rate, quality, ratio, kernel }
    }

    pub fn in_rate(&self) -> u32 {
        self.in_rate
    }

    pub fn out_rate(&self) -> u32 {
        self.out_rate
    }

    pub fn quality(&self) -> Quality {
        self.quality
    }

    /// True when the rates are equal and frames are copied unchanged.
    pub fn is_identity(&self) -> bool {
        self.in_rate == self.out_rate
    }

    /// Input frames per output frame.
    pub fn ratio(&self) -> f64 {
        self.ratio
    }

    /// The input (document) frame that output frame `n` of a run starting at `start` falls on.
    pub fn doc_position(&self, start: f64, n: u64) -> f64 {
        start + n as f64 * self.ratio
    }

    /// How many output frames cover the input frames `[start, end)`.
    pub fn out_frames(&self, start: f64, end: f64) -> u64 {
        if end <= start { 0 } else { ((end - start) / self.ratio).ceil() as u64 }
    }

    /// The signal in `src` at fractional frame `x`; frames outside `src` are silence.
    pub fn sample_at(&self, src: &[f32], x: f64) -> f32 {
        self.sample_with(x, |k| usize::try_from(k).ok().and_then(|i| src.get(i)).copied().unwrap_or(0.0))
    }

    /// Kernel half-width in input frames: the signal at `x` is built from frames
    /// `x - half_width ..= x + half_width` (a frame a caller cannot supply is read as silence).
    pub fn half_width(&self) -> f64 {
        if self.is_identity() { 0.5 } else { self.kernel.width() }
    }

    /// The signal at fractional frame `x`, reading input frame `k` through `frame` (a player
    /// reads its read-ahead ring this way, without ever holding the whole file as a slice).
    pub fn sample_with(&self, x: f64, frame: impl Fn(i64) -> f32) -> f32 {
        if self.is_identity() {
            return frame(x.round() as i64);
        }
        let width = self.kernel.width();
        let first = (x - width).ceil() as i64;
        let last = (x + width).floor() as i64;
        let (mut acc, mut weights) = (0.0f32, 0.0f32);
        for k in first..=last {
            let w = self.kernel.eval(x - k as f64);
            weights += w;
            acc += w * frame(k);
        }
        if weights.abs() > 1e-6 { acc / weights } else { 0.0 }
    }

    /// Fill `out` with output frames `first..first + out.len()` of the run that starts at input
    /// frame `start`. Calling it in pieces gives the same samples as one call.
    pub fn render(&self, src: &[f32], start: f64, first: u64, out: &mut [f32]) {
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = self.sample_at(src, self.doc_position(start, first + i as u64));
        }
    }
}
