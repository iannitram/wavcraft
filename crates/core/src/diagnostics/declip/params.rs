use std::ops::Range;

use crate::diagnostics::Region;
use crate::doc::edit::Edit;

/// The most runs one scan holds.
pub const MAX_REGIONS: usize = 100_000;
/// The longest run [`declip`](super::declip) will redraw, in frames.
pub const MAX_REPAIR_RUN: u64 = 256;
/// Good samples used on each side of a run for the curve fit.
pub const FIT_SIDE: usize = 4;
/// A repaired sample never exceeds this size (full scale is 1.0).
pub const PEAK_LIMIT: f64 = 4.0;
/// The label of the undo step.
pub const LABEL: &str = "DeClipper";

/// Settings for a scan or repair.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    /// The clip level, in dB below full scale (a negative number; 0 is full scale).
    pub threshold_db: f64,
    /// The fewest consecutive samples that count as a clipped run.
    pub min_run: u32,
}

impl Params {
    pub const THRESHOLD_DB: Range<f64> = -30.0..0.0;
    pub const MIN_RUN: Range<u32> = 2..1001;

    /// Whether the settings are finite and inside their ranges.
    pub fn validate(&self) -> Result<(), String> {
        if !self.threshold_db.is_finite() || self.threshold_db < Self::THRESHOLD_DB.start || self.threshold_db > Self::THRESHOLD_DB.end {
            return Err(format!("threshold_db = {} is not -30 to 0 dB", self.threshold_db));
        }
        if !Self::MIN_RUN.contains(&self.min_run) {
            return Err(format!("min_run = {} is not 2 to 1000", self.min_run));
        }
        Ok(())
    }

    /// Settings from `threshold_db=-0.1 min_run=3` (space-separated `key=value`; a key left out
    /// keeps its default; a value may end in `dB`), as `[threshold_db, min_run]`.
    pub fn parse(args: &str) -> Result<Vec<f64>, String> {
        let d = Params::default();
        let mut v = vec![d.threshold_db, f64::from(d.min_run)];
        for word in args.split_whitespace() {
            let Some((key, text)) = word.split_once('=') else { return Err(format!("{word:?}: write key=value")) };
            let i = match key.to_ascii_lowercase().as_str() {
                "threshold_db" => 0,
                "min_run" => 1,
                _ => return Err(format!("DeClipper has no setting {key:?} (it has: threshold_db, min_run)")),
            };
            let number = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
            v[i] = number.parse::<f64>().map_err(|_| format!("{key}: {text:?} is not a number"))?;
        }
        if v[1].fract() != 0.0 || v[1] < 0.0 || v[1] > f64::from(u32::MAX) {
            return Err(format!("min_run = {} is not a whole number", v[1]));
        }
        Params { threshold_db: v[0], min_run: v[1] as u32 }.validate()?;
        Ok(v)
    }

    /// The linear clip level.
    pub(super) fn level(&self) -> f64 {
        10f64.powf(self.threshold_db / 20.0)
    }
}

impl Default for Params {
    fn default() -> Self {
        Params { threshold_db: -0.1, min_run: 3 }
    }
}

/// What a scan found.
#[derive(Debug, Clone, PartialEq)]
pub struct Scan {
    /// The runs, in frame order (channel order within a frame).
    pub regions: Vec<Region>,
    /// True when the scan stopped at [`MAX_REGIONS`] before reaching the end of the range.
    pub truncated: bool,
}

/// What a repair did.
pub struct Repair {
    /// The edit to push on the history (a no-op when nothing was repaired).
    pub edit: Edit,
    /// Runs found.
    pub found: usize,
    /// Runs redrawn.
    pub repaired: usize,
    /// Runs left alone (too long, or too close to a file edge).
    pub skipped: usize,
    /// The scan stopped at [`MAX_REGIONS`].
    pub truncated: bool,
}
