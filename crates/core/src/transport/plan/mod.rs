mod forward;
mod query;
mod request;
mod reverse;

pub use request::{Request, SKIP_POSTROLL_SECS, SKIP_PREROLL_SECS, plan_for};

/// The part of the file being played: `[start, end)` in file frames, whether it repeats, and a
/// part inside it that is jumped over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub start: f64,
    pub end: f64,
    pub looping: bool,
    /// `[skip_start, skip_end)`; empty (`skip_end <= skip_start`) means nothing is skipped.
    pub skip_start: f64,
    pub skip_end: f64,
}

impl Plan {
    pub fn new(start: f64, end: f64) -> Plan {
        Plan { start, end, looping: false, skip_start: 0.0, skip_end: 0.0 }
    }

    fn skip(&self) -> Option<(f64, f64)> {
        (self.skip_end > self.skip_start).then_some((self.skip_start, self.skip_end))
    }

    /// Frames played in one pass: the region less the skipped part inside it.
    pub fn period(&self) -> f64 {
        let region = (self.end - self.start).max(0.0);
        let skipped = self.skip().map_or(0.0, |(a, b)| (b.min(self.end) - a.max(self.start)).max(0.0));
        (region - skipped).max(0.0)
    }
}
