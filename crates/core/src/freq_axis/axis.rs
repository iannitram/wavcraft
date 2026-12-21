//! Frequency axis band and scale mapping for the spectrogram view.

mod nav;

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
    /// Build a [`FreqAxis`] from spectrogram parameters.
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

    /// Return the active [`Scale`] kind for this axis.
    pub fn scale(&self) -> Scale {
        match (self.log, self.partial) {
            (false, _) => Scale::Linear,
            (true, true) => Scale::LogPartial,
            (true, false) => Scale::LogFull,
        }
    }

    /// Return this band mapped onto `scale` and clamped for `sample_rate`.
    pub fn with_scale_kind(self, scale: Scale, sample_rate: u32) -> FreqAxis {
        FreqAxis { log: scale != Scale::Linear, partial: scale == Scale::LogPartial, ..self }.clamped(sample_rate)
    }

    /// Logarithmic all the way down (so it has a floor above 0 Hz).
    pub(super) fn pure_log(&self) -> bool {
        self.log && !self.partial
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

    /// Lowest frequency permitted on this scale.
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

    /// Inverse of [`u`](Self::u): convert a scale coordinate back to Hz.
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
}

/// Nyquist frequency for `sample_rate`, floored at 2 Hz.
fn nyquist(sample_rate: u32) -> f32 {
    (sample_rate as f32 / 2.0).max(2.0)
}
