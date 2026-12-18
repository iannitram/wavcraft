use super::selection::Selection;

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

/// 1 at `dist <= 0`, falling along a raised cosine to 0 at `dist >= width`; 0.5 half way.
fn raised_cosine(dist: f64, width: f64) -> f64 {
    if dist <= 0.0 {
        1.0
    } else if width <= 0.0 || dist >= width {
        0.0
    } else {
        0.5 * (1.0 + (std::f64::consts::PI * dist / width).cos())
    }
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

/// A closed outline drawn on the spectral display (C4.5): `points` are (frame, Hz) corners, the
/// last joined back to the first, with the same feathers as `Band`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LassoSelection {
    /// The corners in order, each (frame, Hz). The outline is closed.
    pub points: Vec<(usize, f32)>,
    /// Width of the soft edge outside the outline, in Hz (0 is a hard edge).
    pub feather_hz: f32,
    /// Width of the soft edge outside the outline in time, in milliseconds.
    pub feather_ms: f32,
    /// Sample rate, which turns the time feather from milliseconds into frames.
    pub rate: u32,
}

impl LassoSelection {
    /// The outline through `points`, each Hz held to `0..=nyquist` as `Band::new` does (a value
    /// that is not a number counts as 0), and each feather held to 0 or more (not a number counts
    /// as 0).
    pub fn new(points: &[(usize, f32)], nyquist: f32, feather_hz: f32, feather_ms: f32, rate: u32) -> LassoSelection {
        let nyquist = if nyquist.is_finite() { nyquist.max(0.0) } else { 0.0 };
        let clean_hz = |x: f32| if x.is_finite() { x.clamp(0.0, nyquist) } else { 0.0 };
        let clean_feather = |x: f32| if x.is_finite() { x.max(0.0) } else { 0.0 };
        LassoSelection {
            points: points.iter().map(|&(frame, hz)| (frame, clean_hz(hz))).collect(),
            feather_hz: clean_feather(feather_hz),
            feather_ms: clean_feather(feather_ms),
            rate,
        }
    }

    /// Time extent `(min_frame..max_frame)` of the outline, or `None` when fewer than 3 points.
    pub fn time_range(&self) -> Option<Selection> {
        if self.points.len() < 3 {
            return None;
        }
        let mut lo = usize::MAX;
        let mut hi = 0usize;
        for &(frame, _) in &self.points {
            lo = lo.min(frame);
            hi = hi.max(frame);
        }
        Some(Selection { anchor: lo, head: hi })
    }

    /// Frequency extent `(min_hz, max_hz)` of the outline, or `None` when fewer than 3 points.
    pub fn freq_bounds(&self) -> Option<(f32, f32)> {
        if self.points.len() < 3 {
            return None;
        }
        let mut lo = f32::INFINITY;
        let mut hi = 0.0f32;
        for &(_, hz) in &self.points {
            lo = lo.min(hz);
            hi = hi.max(hz);
        }
        Some((lo, hi))
    }

    /// How much of the audio at `frame` and `hz` the outline takes, 0 to 1: 1 inside it or on it,
    /// and outside it a raised cosine of the distance to the nearest edge, measured in feather
    /// widths (so the middle of a feather is exactly 0.5). Fewer than 3 points select nothing.
    pub fn mask(&self, frame: usize, hz: f32) -> f32 {
        let n = self.points.len();
        if n < 3 || !hz.is_finite() {
            return 0.0;
        }
        let t_width = f64::from(self.feather_ms) * f64::from(self.rate) / 1000.0;
        let t_width = if t_width > 0.0 { t_width } else { 1e-9 };
        let f_width = if self.feather_hz > 0.0 { f64::from(self.feather_hz) } else { 1e-9 };
        let (px, py) = (frame as f64, f64::from(hz));
        let corner = |i: usize| {
            let (f, h) = self.points[i % n];
            (f as f64, f64::from(h))
        };
        let (mut on_outline, mut inside, mut best) = (false, false, f64::INFINITY);
        for i in 0..n {
            let (ax, ay) = corner(i);
            let (bx, by) = corner(i + 1);
            if on_segment((px, py), (ax, ay), (bx, by)) {
                on_outline = true;
            }
            // Even-odd rule: a ray along +frame crosses an edge that straddles `py`.
            if (ay > py) != (by > py) {
                let x_cross = ax + (py - ay) * (bx - ax) / (by - ay);
                if px < x_cross {
                    inside = !inside;
                }
            }
            let scale = |(x, y): (f64, f64)| (x / t_width, y / f_width);
            best = best.min(segment_distance(scale((px, py)), scale((ax, ay)), scale((bx, by))));
        }
        if on_outline || inside { 1.0 } else { raised_cosine(best, 1.0) as f32 }
    }
}

/// Whether `p` lies on the segment `a`-`b` (inclusive of its ends).
fn on_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> bool {
    let cross = (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    cross == 0.0 && p.0 >= a.0.min(b.0) && p.0 <= a.0.max(b.0) && p.1 >= a.1.min(b.1) && p.1 <= a.1.max(b.1)
}

/// The distance from `p` to the segment `a`-`b`, in the same units as its inputs.
fn segment_distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (cx, cy) = (a.0 + t * dx, a.1 + t * dy);
    ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt()
}

/// Where `hz` sits on the spectral display's frequency axis `lo..hi`, 0 at `lo` (the bottom) to 1
/// at `hi` (the top), on the log axis when `log`. Held to 0..=1.
pub fn fraction_of_hz(lo: f32, hi: f32, log: bool, hz: f32) -> f32 {
    let t = if log { (hz / lo).ln() / (hi / lo).ln() } else { (hz - lo) / (hi - lo) };
    if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 }
}

/// The inverse of [`fraction_of_hz`]: the frequency at `t` (0 bottom, 1 top) of the axis.
/// Returns `0.0` if `lo` or `hi` is non-finite or non-positive, and treats non-finite `t` as `0.0`.
pub fn hz_at_fraction(lo: f32, hi: f32, log: bool, t: f32) -> f32 {
    if !lo.is_finite() || !hi.is_finite() || lo <= 0.0 || hi <= 0.0 {
        return 0.0;
    }
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
    let hz = if log { lo * (hi / lo).powf(t) } else { lo + (hi - lo) * t };
    if hz.is_finite() { hz } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hz_at_fraction_guards_non_positive_and_non_finite_inputs() {
        for log in [false, true] {
            assert_eq!(hz_at_fraction(0.0, 20_000.0, log, 0.5), 0.0);
            assert_eq!(hz_at_fraction(-10.0, 20_000.0, log, 0.5), 0.0);
            assert_eq!(hz_at_fraction(20.0, 0.0, log, 0.5), 0.0);
            assert_eq!(hz_at_fraction(f32::NAN, 20_000.0, log, 0.5), 0.0);
            assert_eq!(hz_at_fraction(20.0, f32::INFINITY, log, 0.5), 0.0);
            assert_eq!(hz_at_fraction(20.0, 20_000.0, log, f32::NAN), 20.0);
            assert_eq!(hz_at_fraction(20.0, 20_000.0, log, f32::INFINITY), 20.0);
            assert_eq!(hz_at_fraction(20.0, 20_000.0, log, f32::NEG_INFINITY), 20.0);
        }
    }
}
