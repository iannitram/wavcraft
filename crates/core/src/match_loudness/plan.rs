//! Gain planning, match results, and error types for Match Loudness.

use std::io;

use crate::doc::edit::{Edit, EditError};
use crate::loudness::Loudness;

use super::target::{MatchTo, Target};

/// What [`plan`] decides from a measurement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    /// Gain to apply, dB (before any limiting).
    pub gain_db: f64,
    /// The limiter is needed after the gain.
    pub limiter: bool,
    /// The target cannot be reached without limiting (limiting off and the peak in the way).
    pub capped: bool,
    /// Loudness expected from the gain alone, LUFS.
    pub expected_lufs: f64,
}

/// The gain for `m` to reach `t`. `None` when `m` has no loudness (silent, or under 400 ms).
pub fn plan(m: &Loudness, t: &Target) -> Option<Plan> {
    if t.match_to == MatchTo::TruePeak {
        if !m.true_peak_dbtp.is_finite() {
            return None;
        }
        let gain_db = t.max_true_peak_dbtp - m.true_peak_dbtp;
        return Some(Plan { gain_db, limiter: false, capped: false, expected_lufs: m.integrated_lufs + gain_db });
    }
    if !m.integrated_lufs.is_finite() {
        return None;
    }
    let goal = t.goal_lufs();
    let wanted = goal - m.integrated_lufs;
    let room = if m.true_peak_dbtp.is_finite() { t.max_true_peak_dbtp - m.true_peak_dbtp } else { f64::INFINITY };
    let over = wanted > room;
    Some(match (over, t.limit) {
        (false, _) => Plan { gain_db: wanted, limiter: false, capped: false, expected_lufs: goal },
        (true, true) => Plan { gain_db: wanted, limiter: true, capped: false, expected_lufs: goal },
        (true, false) => Plan { gain_db: room, limiter: false, capped: true, expected_lufs: m.integrated_lufs + room },
    })
}

#[derive(Debug)]
pub enum MatchError {
    /// Nothing to measure: silence, or less than 400 ms.
    NoLoudness,
    Edit(EditError),
}

impl std::fmt::Display for MatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MatchError::NoLoudness => write!(f, "nothing to match: the audio is silent or shorter than 400 ms"),
            MatchError::Edit(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for MatchError {}

impl From<EditError> for MatchError {
    fn from(e: EditError) -> Self {
        MatchError::Edit(e)
    }
}

impl From<io::Error> for MatchError {
    fn from(e: io::Error) -> Self {
        MatchError::Edit(e.into())
    }
}

/// What a run produced.
#[derive(Debug)]
pub struct MatchResult {
    /// The edit to push on the history (a no-op when the file was already within tolerance).
    pub edit: Edit,
    pub before: Loudness,
    /// Measured on the edited audio.
    pub after: Loudness,
    /// Gain applied, dB (0 when nothing was done).
    pub gain_db: f64,
    pub limited: bool,
    /// The loudness is within the tolerance of the target.
    pub on_target: bool,
    /// One sentence for the status line and the control channel.
    pub message: String,
}
