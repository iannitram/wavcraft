//! Match Loudness (f33, roadmap B126-B128, C247): bring a document to a target integrated
//! loudness as ONE undoable edit, keeping the true peak under a ceiling either by turning the
//! gain down or by a true-peak-aware look-ahead limiter.
//!
//! The measurement is [`crate::loudness::measure`] (BS.1770 gating, 4x true peak). The gain is
//! `target - measured` dB. If that gain would push the measured true peak over the ceiling:
//!
//! - with limiting **on**, the audio gets the gain and then the limiter below. A limiter lowers
//!   the loudness a little, so the result is measured again and the gain raised by the shortfall
//!   (up to [`MAX_PASSES`] times) until the loudness is within [`SETTLE_LU`] of the target;
//! - with limiting **off**, the gain is capped so the true peak just reaches the ceiling, and the
//!   loudness that results is reported (it is under the target).
//!
//! **The limiter** is linked across channels (one gain for all, so the stereo image holds). Its
//! peak detector looks at the samples and at three points between each pair (a cubic through the
//! four neighbours, a rough 4x oversampling), and the ceiling it aims for is
//! [`LIMITER_MARGIN_DB`] under the one asked for, because that interpolation is not the meter's.
//! The required gain at each sample is minimum-filtered over the look-ahead window, then
//! averaged over the same window (so the gain ramps down before the peak and never overshoots),
//! then allowed back up only at the release time constant. Each chunk reads the few hundred
//! frames it needs on either side straight from the document, so nothing is held but one chunk.
//! It is our own code (no dependence on the Hard Limiter effect).

mod limiter;
mod plan;
mod run;
mod target;
#[cfg(test)]
mod tests;

pub use plan::{MatchError, MatchResult, Plan, plan};
pub use run::{apply, run};
pub use target::{EBU_R128_LUFS, LIMITER_MARGIN_DB, MATCH_TO, MAX_PASSES, MatchTo, PRESETS, SETTLE_LU, Target};
