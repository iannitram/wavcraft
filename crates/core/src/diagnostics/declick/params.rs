use std::io;
use std::ops::Range;

use crate::doc::edit::EditError;

/// The most regions one scan holds.
pub const MAX_REGIONS: usize = 100_000;
/// Centres per noise-scale window.
pub const WINDOW: usize = 2048;
/// Frames of gap allowed inside one click.
pub const GAP: u64 = 2;
/// Order of the autoregressive predictor.
pub const ORDER: usize = 16;
/// The widest click [`declick`](super::declick) redraws, in frames, whatever the sample rate (the
/// repair solves a dense system as large as the click). Wider regions are reported but skipped.
pub const MAX_REPAIR_WIDTH: u64 = 256;
/// Smallest noise scale of a residual window (stops a silent window from having a zero scale).
pub const SCALE_FLOOR: f64 = 1e-5;
/// A residual must exceed this to be a seed (about -80 dBFS), whatever the noise scale.
pub const HIGH_FLOOR: f64 = 1e-4;
/// A residual must exceed this to extend a click.
pub const LOW_FLOOR: f64 = 5e-5;
/// Samples of context either side used to fit the predictor.
pub const CONTEXT: usize = 256;
/// A repaired sample never exceeds this size.
pub const PEAK_LIMIT: f64 = 4.0;
/// Undo-step label of the DeClicker.
pub const LABEL: &str = "DeClicker";
/// Undo-step label of the Automatic Click Remover.
pub const AUTO_LABEL: &str = "Automatic Click Remover";

/// DeClicker settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    /// How readily impulses are called clicks, percent (1 finds only the loudest, 100 the faintest).
    pub sensitivity: f64,
    /// The widest click, in milliseconds.
    pub max_width_ms: f64,
}

impl Params {
    pub const SENSITIVITY: Range<f64> = 1.0..100.0;
    pub const MAX_WIDTH_MS: Range<f64> = 0.1..5.0;

    /// Whether the settings are finite and inside their ranges.
    pub fn validate(&self) -> Result<(), String> {
        let ok = |v: f64, r: &Range<f64>| v.is_finite() && v >= r.start && v <= r.end;
        if !ok(self.sensitivity, &Self::SENSITIVITY) {
            return Err(format!("sensitivity = {} is not 1 to 100", self.sensitivity));
        }
        if !ok(self.max_width_ms, &Self::MAX_WIDTH_MS) {
            return Err(format!("max_width_ms = {} is not 0.1 to 5", self.max_width_ms));
        }
        Ok(())
    }

    /// Settings from `sensitivity=50 max_width_ms=1` (space-separated `key=value`; a key left
    /// out keeps its default; a trailing `%` or `ms` is allowed), as `[sensitivity, max_width_ms]`.
    pub fn parse(args: &str) -> Result<Vec<f64>, String> {
        let d = Params::default();
        let mut v = vec![d.sensitivity, d.max_width_ms];
        parse_into(args, "DeClicker", &["sensitivity", "max_width_ms"], &mut v)?;
        Params { sensitivity: v[0], max_width_ms: v[1] }.validate()?;
        Ok(v)
    }

    /// Settings from the `[sensitivity, max_width_ms]` list.
    pub fn from_list(v: &[f64]) -> Params {
        let d = Params::default();
        Params { sensitivity: v.first().copied().unwrap_or(d.sensitivity), max_width_ms: v.get(1).copied().unwrap_or(d.max_width_ms) }
    }

    /// The multiple of the noise scale a centre must exceed to seed a click.
    pub(super) fn k_high(&self) -> f64 {
        8.0 - 0.06 * (self.sensitivity - 1.0)
    }
}

impl Default for Params {
    fn default() -> Self {
        Params { sensitivity: 50.0, max_width_ms: 1.0 }
    }
}

/// Automatic Click Remover settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoParams {
    /// The same percent as [`Params::sensitivity`].
    pub threshold: f64,
    /// 2 to 100; the widest click is `complexity / 20` ms.
    pub complexity: f64,
}

impl AutoParams {
    pub const COMPLEXITY: Range<f64> = 2.0..100.0;

    /// The DeClicker settings these map onto.
    pub fn to_params(&self) -> Params {
        Params { sensitivity: self.threshold, max_width_ms: self.complexity / 20.0 }
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.complexity.is_finite() || self.complexity < Self::COMPLEXITY.start || self.complexity > Self::COMPLEXITY.end {
            return Err(format!("complexity = {} is not 2 to 100", self.complexity));
        }
        if !self.threshold.is_finite() || self.threshold < Params::SENSITIVITY.start || self.threshold > Params::SENSITIVITY.end {
            return Err(format!("threshold = {} is not 1 to 100", self.threshold));
        }
        Ok(())
    }

    /// Settings from `threshold=50 complexity=20`, as `[threshold, complexity]`.
    pub fn parse(args: &str) -> Result<Vec<f64>, String> {
        let d = AutoParams::default();
        let mut v = vec![d.threshold, d.complexity];
        parse_into(args, "Automatic Click Remover", &["threshold", "complexity"], &mut v)?;
        AutoParams { threshold: v[0], complexity: v[1] }.validate()?;
        Ok(v)
    }

    pub fn from_list(v: &[f64]) -> AutoParams {
        let d = AutoParams::default();
        AutoParams { threshold: v.first().copied().unwrap_or(d.threshold), complexity: v.get(1).copied().unwrap_or(d.complexity) }
    }
}

impl Default for AutoParams {
    fn default() -> Self {
        AutoParams { threshold: 50.0, complexity: 20.0 }
    }
}

fn parse_into(args: &str, who: &str, keys: &[&str], v: &mut [f64]) -> Result<(), String> {
    for word in args.split_whitespace() {
        let Some((key, text)) = word.split_once('=') else { return Err(format!("{word:?}: write key=value")) };
        let key = key.to_ascii_lowercase();
        let Some(i) = keys.iter().position(|k| *k == key) else {
            return Err(format!("{who} has no setting {key:?} (it has: {})", keys.join(", ")));
        };
        let number = text.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
        v[i] = number.parse::<f64>().map_err(|_| format!("{key}: {text:?} is not a number"))?;
    }
    Ok(())
}

pub(super) fn invalid(why: String) -> EditError {
    EditError::Io(io::Error::new(io::ErrorKind::InvalidInput, why))
}
