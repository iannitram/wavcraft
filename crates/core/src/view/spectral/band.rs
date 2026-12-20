use super::raised_cosine;
use crate::view::selection::Selection;

/// The Marquee tool's default frequency feather, Hz.
pub const DEFAULT_FEATHER_HZ: f32 = 50.0;
/// The Marquee tool's default time feather, milliseconds.
pub const DEFAULT_FEATHER_MS: f32 = 20.0;

/// A band of frequencies for a spectral selection (B135, B141): `lo_hz..hi_hz`, with an optional
/// feather that falls off outside it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Band {
    pub lo_hz: f32,
    pub hi_hz: f32,
    /// Width of the soft edge above and below the band, in Hz (0 is a hard edge).
    pub feather_hz: f32,
    /// Width of the soft edge before and after the time range, in milliseconds.
    pub feather_ms: f32,
}

impl Band {
    /// The band between `a` and `b` Hz in either order, held to `0..=nyquist` (a value that is
    /// not a number counts as 0), with hard edges.
    pub fn new(a: f32, b: f32, nyquist: f32) -> Band {
        let nyquist = if nyquist.is_finite() { nyquist.max(0.0) } else { 0.0 };
        let clean = |x: f32| if x.is_finite() { x.clamp(0.0, nyquist) } else { 0.0 };
        let (a, b) = (clean(a), clean(b));
        Band { lo_hz: a.min(b), hi_hz: a.max(b), feather_hz: 0.0, feather_ms: 0.0 }
    }
}

/// `lo-hi` in Hz, as STATE and the control channel report it.
impl std::fmt::Display for Band {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}-{}", self.lo_hz, self.hi_hz)
    }
}

/// A time range and a frequency band together: a rectangle on the spectral display.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralSelection {
    pub time: Selection,
    pub band: Band,
    /// Sample rate, which turns the time feather from milliseconds into frames.
    pub rate: u32,
}

impl SpectralSelection {
    /// How much of the audio at `frame` and `hz` the selection takes, 0 to 1: 1 inside the
    /// rectangle, 0 outside, and across each feather (which lies outside the edge) a raised
    /// cosine, so the middle of a feather is exactly 0.5. The time and frequency parts multiply.
    pub fn mask(&self, frame: usize, hz: f32) -> f32 {
        let (start, end) = (self.time.start(), self.time.end());
        // Frames before the start are `start - frame` away; frame `end` is 1 away from the last one inside.
        let t_dist = if frame < start {
            (start - frame) as f64
        } else if frame >= end {
            (frame - end + 1) as f64
        } else {
            0.0
        };
        let t_width = f64::from(self.band.feather_ms.max(0.0)) * f64::from(self.rate) / 1000.0;
        let hz = f64::from(hz);
        let f_dist = (f64::from(self.band.lo_hz) - hz).max(hz - f64::from(self.band.hi_hz)).max(0.0);
        let f_width = f64::from(self.band.feather_hz.max(0.0));
        (raised_cosine(t_dist, t_width) * raised_cosine(f_dist, f_width)) as f32
    }

    /// The selection moved by `dframes` and `dhz`, stopping at the file (`0..total` frames) and
    /// at `0..=nyquist` Hz with its length and width unchanged. A backwards drag stays backwards.
    pub fn moved(&self, dframes: i64, dhz: f32, total: usize, nyquist: f32) -> SpectralSelection {
        let (start, len) = (self.time.start() as i64, self.time.len() as i64);
        let total = total as i64;
        let new_start = (start.saturating_add(dframes)).clamp(0, (total - len).max(0));
        let shift = new_start - start;
        let shift_frame = |x: usize| (x as i64 + shift).max(0) as usize;
        let time = Selection { anchor: shift_frame(self.time.anchor), head: shift_frame(self.time.head) };
        let nyquist = if nyquist.is_finite() { nyquist.max(0.0) } else { 0.0 };
        let width = self.band.hi_hz - self.band.lo_hz;
        let dhz = if dhz.is_finite() { dhz } else { 0.0 };
        let lo = (self.band.lo_hz + dhz).clamp(0.0, (nyquist - width).max(0.0));
        SpectralSelection { time, band: Band { lo_hz: lo, hi_hz: lo + width, ..self.band }, rate: self.rate }
    }
}
