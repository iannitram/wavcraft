//! Document tempo and time signature model and duration helpers.

use soundcraft_time::TempoMap;

/// The slowest and fastest tempo accepted, in beats a minute.
pub const BPM_RANGE: std::ops::RangeInclusive<f64> = 20.0..=400.0;

/// The latest time `parse` accepts, in seconds (1000 hours); anything later is a refusal, not a search.
pub const MAX_PARSE_SECONDS: f64 = 3_600_000.0;

/// Tempo (beats a minute, a beat being the meter's denominator note) and time signature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tempo {
    pub bpm: f64,
    pub numerator: u32,
    pub denominator: u32,
}

impl Default for Tempo {
    fn default() -> Self {
        Tempo { bpm: 120.0, numerator: 4, denominator: 4 }
    }
}

impl Tempo {
    /// `Some` when the tempo is in [`BPM_RANGE`], the numerator 1 to 32 and the denominator 1, 2, 4, 8, 16 or 32.
    pub fn new(bpm: f64, numerator: u32, denominator: u32) -> Option<Tempo> {
        let ok = BPM_RANGE.contains(&bpm) && (1..=32).contains(&numerator) && [1, 2, 4, 8, 16, 32].contains(&denominator);
        ok.then_some(Tempo { bpm, numerator, denominator })
    }

    /// A time signature written `3/4`.
    pub fn parse_meter(text: &str) -> Option<(u32, u32)> {
        let (n, d) = text.trim().split_once('/')?;
        let (n, d) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
        Tempo::new(120.0, n, d).map(|t| (t.numerator, t.denominator))
    }

    /// The meter as `4/4`.
    pub fn meter_text(&self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }

    /// The tempo as `120` or `93.5`.
    pub fn bpm_text(&self) -> String {
        let t = format!("{:.3}", self.bpm);
        t.trim_end_matches('0').trim_end_matches('.').to_string()
    }

    pub(super) fn map(&self) -> Option<TempoMap> {
        TempoMap::new(self.bpm, self.numerator, self.denominator).ok()
    }

    /// Seconds in one beat.
    pub fn beat_seconds(&self) -> f64 {
        60.0 / self.bpm * 4.0 / f64::from(self.denominator)
    }

    /// Seconds in one bar.
    pub fn bar_seconds(&self) -> f64 {
        self.beat_seconds() * f64::from(self.numerator)
    }
}
