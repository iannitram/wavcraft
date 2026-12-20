use crate::spectrogram::SpectrogramParams;

use super::scale::{DEFAULT_LOG_MIN_HZ, MIN_LINEAR_SPAN_HZ, MIN_LOG_HZ, MIN_LOG_RATIO, PARTIAL_KNEE_HZ, Scale};

/// The band shown and the scale it is drawn on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreqAxis {
    pub min_hz: f32,
    pub max_hz: f32,
    /// Logarithmic scale (equal ratios are equal heights) instead of linear.
    pub log: bool,
    /// With `log`: only above [`PARTIAL_KNEE_HZ`]; below it the scale stays linear.
    pub partial: bool,
}

impl FreqAxis {
    pub fn from_params(p: &SpectrogramParams) -> FreqAxis {
        FreqAxis { min_hz: p.min_hz, max_hz: p.max_hz, log: p.log_freq, partial: p.log_freq && p.partial_log }
    }

    /// Put this band and scale into `p`.
    pub fn apply_to(&self, p: &mut SpectrogramParams) {
        p.min_hz = self.min_hz;
        p.max_hz = self.max_hz;
        p.log_freq = self.log;
        p.partial_log = self.log && self.partial;
    }

    pub fn scale(&self) -> Scale {
        match (self.log, self.partial) {
            (false, _) => Scale::Linear,
            (true, true) => Scale::LogPartial,
            (true, false) => Scale::LogFull,
        }
    }

    pub fn with_scale_kind(self, scale: Scale, sample_rate: u32) -> FreqAxis {
        FreqAxis { log: scale != Scale::Linear, partial: scale == Scale::LogPartial, ..self }.clamped(sample_rate)
    }

    /// Logarithmic all the way down (so it has a floor above 0 Hz).
    pub(super) fn pure_log(&self) -> bool {
        self.log && !self.partial
    }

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

    /// The whole file's range for `sample_rate`: from the default low end (0 Hz when linear) to
    /// half the sample rate.
    pub fn full(log: bool, sample_rate: u32) -> FreqAxis {
        Self::full_scale(if log { Scale::LogFull } else { Scale::Linear }, sample_rate)
    }

    /// The whole range on `scale`. The partly logarithmic scale starts at 0 Hz, like the linear one.
    pub fn full_scale(scale: Scale, sample_rate: u32) -> FreqAxis {
        let log = scale != Scale::Linear;
        let min_hz = if scale == Scale::LogFull { DEFAULT_LOG_MIN_HZ } else { 0.0 };
        FreqAxis { min_hz, max_hz: nyquist(sample_rate), log, partial: scale == Scale::LogPartial }.clamped(sample_rate)
    }

    fn floor_hz(&self) -> f32 {
        if self.pure_log() { MIN_LOG_HZ } else { 0.0 }
    }

    /// This axis made usable for `sample_rate`: finite, inside `floor..Nyquist`, and not
    /// narrower than the smallest band. This is the range the picture is drawn for.
    pub fn clamped(self, sample_rate: u32) -> FreqAxis {
        let nyq = nyquist(sample_rate);
        let floor = self.floor_hz();
        let narrowest_hi = if self.pure_log() { MIN_LOG_HZ * MIN_LOG_RATIO } else { MIN_LINEAR_SPAN_HZ };
        let hi = if self.max_hz.is_finite() { self.max_hz.clamp(narrowest_hi.min(nyq), nyq) } else { nyq };
        let highest_lo = if self.pure_log() { hi / MIN_LOG_RATIO } else { hi - MIN_LINEAR_SPAN_HZ };
        let lo = if self.min_hz.is_finite() { self.min_hz.clamp(floor, highest_lo.max(floor)) } else { floor };
        FreqAxis { min_hz: lo, max_hz: hi, ..self }
    }

    /// The same band on the other scale (or this one), made usable for `sample_rate`.
    pub fn with_scale(self, log: bool, sample_rate: u32) -> FreqAxis {
        FreqAxis { log, partial: false, ..self }.clamped(sample_rate)
    }

    /// Position on the scale: ln(Hz) when logarithmic, Hz when linear. The partly logarithmic
    /// scale is Hz up to the knee K and `K * (1 + ln(Hz / K))` above it.
    pub(super) fn u(&self, hz: f64) -> f64 {
        let knee = f64::from(PARTIAL_KNEE_HZ);
        if self.pure_log() {
            hz.max(1e-9).ln()
        } else if self.log && hz > knee {
            knee * (1.0 + (hz / knee).ln())
        } else {
            hz
        }
    }

    fn hz_of_u(&self, u: f64) -> f64 {
        let knee = f64::from(PARTIAL_KNEE_HZ);
        if self.pure_log() {
            u.exp()
        } else if self.log && u > knee {
            knee * (u / knee - 1.0).exp()
        } else {
            u
        }
    }

    /// Where `hz` sits in the band: 0 at `min_hz`, 1 at `max_hz`; outside the band it is below 0
    /// or above 1. Assumes a usable axis (see [`clamped`](Self::clamped)).
    pub fn fraction_of_hz(&self, hz: f32) -> f32 {
        let (lo, hi) = (self.u(f64::from(self.min_hz)), self.u(f64::from(self.max_hz)));
        ((self.u(f64::from(hz)) - lo) / (hi - lo)) as f32
    }

    /// The frequency at `t` in the band (0 bottom, 1 top): the inverse of
    /// [`fraction_of_hz`](Self::fraction_of_hz).
    pub fn hz_at_fraction(&self, t: f32) -> f32 {
        let (lo, hi) = (self.u(f64::from(self.min_hz)), self.u(f64::from(self.max_hz)));
        self.hz_of_u(lo + (hi - lo) * f64::from(t)) as f32
    }

    /// The row of a `rows`-tall picture that shows `hz` (row 0 is the top, the highest
    /// frequency), or `None` when `hz` is outside the band. Agrees with
    /// [`SpectrogramParams::row_edge_hz`]: row `r` shows `row_edge_hz(r + 1) <= hz < row_edge_hz(r)`.
    pub fn row_of_hz(&self, hz: f32, rows: usize) -> Option<usize> {
        if rows == 0 || !hz.is_finite() {
            return None;
        }
        let t = self.fraction_of_hz(hz);
        if !(0.0..=1.0).contains(&t) {
            return None;
        }
        Some((((1.0 - f64::from(t)) * rows as f64).floor() as usize).min(rows - 1))
    }

    /// The scale position of the whole range this axis can move in, `(low, high)`.
    fn limits_u(&self, sample_rate: u32) -> (f64, f64) {
        (self.u(f64::from(self.floor_hz())), self.u(f64::from(nyquist(sample_rate))))
    }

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

fn nyquist(sample_rate: u32) -> f32 {
    (sample_rate as f32 / 2.0).max(2.0)
}
