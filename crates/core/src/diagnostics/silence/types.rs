//! Types, constants, validation, and unit conversion for silence diagnostics.

use std::fmt;

use crate::doc::edit::EditError;

/// The history label.
pub const LABEL: &str = "Delete Silence";
/// Stretches held at most; a scan that finds more is refused.
pub const MAX_STRETCHES: usize = 10_000;

/// The settings. Defaults: -48 dB, 500 ms, keep 150 ms.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SilenceParams {
    pub threshold_db: f64,
    pub min_len_ms: u32,
    pub keep_ms: u32,
}

impl Default for SilenceParams {
    fn default() -> Self {
        SilenceParams { threshold_db: -48.0, min_len_ms: 500, keep_ms: 150 }
    }
}

/// A quiet stretch: `len` frames from `start`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stretch {
    pub start: u64,
    pub len: u64,
}

/// Why a scan or Delete Silence did not run. The document is unchanged.
#[derive(Debug)]
pub enum SilenceError {
    /// The settings are unusable (not a number, above 0 dB, a minimum of 0).
    BadParams(String),
    /// Everything scanned is quiet: nothing would be left.
    AllSilent,
    /// More than [`MAX_STRETCHES`] stretches.
    TooMany,
    Edit(EditError),
}

impl fmt::Display for SilenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SilenceError::BadParams(s) => write!(f, "{s}"),
            SilenceError::AllSilent => write!(f, "everything is below the threshold; nothing would be left (lower the threshold)"),
            SilenceError::TooMany => write!(f, "more than {MAX_STRETCHES} silent stretches; raise the minimum length or select a part"),
            SilenceError::Edit(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SilenceError {}

impl From<EditError> for SilenceError {
    fn from(e: EditError) -> Self {
        SilenceError::Edit(e)
    }
}

impl From<std::io::Error> for SilenceError {
    fn from(e: std::io::Error) -> Self {
        SilenceError::Edit(e.into())
    }
}

impl SilenceParams {
    pub(super) fn check(&self) -> Result<(), SilenceError> {
        if !self.threshold_db.is_finite() || self.threshold_db > 0.0 {
            return Err(SilenceError::BadParams("threshold_db must be a number, 0 or below".to_string()));
        }
        if self.min_len_ms == 0 {
            return Err(SilenceError::BadParams("min_len_ms must be above 0".to_string()));
        }
        Ok(())
    }
}

pub(super) fn ms_to_frames(ms: u32, rate: u32) -> u64 {
    (u64::from(ms) * u64::from(rate)).div_ceil(1000)
}
