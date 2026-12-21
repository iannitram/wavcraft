//! Scrolling, zooming, and panning operations for [`FreqAxis`].

use super::super::scale::{MIN_LINEAR_SPAN_HZ, MIN_LOG_RATIO};
use super::{FreqAxis, nyquist};

impl FreqAxis {
    /// Move the band so its low edge is at `lo_hz`, keeping its height on the screen (its span on
    /// the scale); the band stops at the ends of the range. What dragging the ruler does.
    pub fn scroll_to(self, lo_hz: f32, sample_rate: u32) -> FreqAxis {
        let a = self.clamped(sample_rate);
        if !lo_hz.is_finite() {
            return a;
        }
        let (lo, hi) = (a.u(f64::from(a.min_hz)), a.u(f64::from(a.max_hz)));
        a.placed(a.u(f64::from(lo_hz.max(0.0))), hi - lo, sample_rate)
    }

    /// The scale position of the whole range this axis can move in, `(low, high)`.
    fn limits_u(&self, sample_rate: u32) -> (f64, f64) {
        (self.u(f64::from(self.floor_hz())), self.u(f64::from(nyquist(sample_rate))))
    }

    /// Minimum allowed span in scale units.
    fn min_span_u(&self) -> f64 {
        if self.pure_log() { f64::from(MIN_LOG_RATIO).ln() } else { f64::from(MIN_LINEAR_SPAN_HZ) }
    }

    /// A band of `span` (scale units) starting at `lo`, moved to lie inside the limits.
    fn placed(&self, lo: f64, span: f64, sample_rate: u32) -> FreqAxis {
        let (floor, ceil) = self.limits_u(sample_rate);
        let lo = lo.min(ceil - span).max(floor);
        FreqAxis { min_hz: self.hz_of_u(lo) as f32, max_hz: self.hz_of_u(lo + span) as f32, ..*self }.clamped(sample_rate)
    }

    /// Zoom by `factor` (below 1 zooms in, above 1 out) keeping the frequency at `anchor_t`
    /// (0 bottom, 1 top) where it is on screen. The band stays inside `floor..Nyquist` and above
    /// the narrowest band.
    pub fn zoom_at(self, factor: f32, anchor_t: f32, sample_rate: u32) -> FreqAxis {
        let a = self.clamped(sample_rate);
        if !factor.is_finite() || factor <= 0.0 {
            return a;
        }
        let t = f64::from(anchor_t.clamp(0.0, 1.0));
        let (lo, hi) = (a.u(f64::from(a.min_hz)), a.u(f64::from(a.max_hz)));
        let span = hi - lo;
        let (floor, ceil) = a.limits_u(sample_rate);
        let new_span = (span * f64::from(factor)).clamp(a.min_span_u(), (ceil - floor).max(a.min_span_u()));
        let anchor = lo + t * span;
        a.placed(anchor - t * new_span, new_span, sample_rate)
    }

    /// Scroll the band by `fraction` of its own height (positive: towards higher frequencies).
    pub fn pan_by(self, fraction: f32, sample_rate: u32) -> FreqAxis {
        let a = self.clamped(sample_rate);
        if !fraction.is_finite() {
            return a;
        }
        let (lo, hi) = (a.u(f64::from(a.min_hz)), a.u(f64::from(a.max_hz)));
        a.placed(lo + (hi - lo) * f64::from(fraction), hi - lo, sample_rate)
    }
}
