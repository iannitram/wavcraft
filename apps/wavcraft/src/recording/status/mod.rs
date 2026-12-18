//! Status bar text, control-channel STATE fields, and take clock/clip helpers.

mod bar;
mod state;

use wavcraft_core::take_readout::{TakeStats, take_readout};

/// `1:02:03` or `4:05` for a number of seconds.
pub(super) fn clock(secs: u64) -> String {
    if secs >= 3600 { format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60) } else { format!("{}:{:02}", secs / 60, secs % 60) }
}

/// The status bar's take numbers, as text: `warn` is the dropped-frames warning with its
/// separator (empty when nothing was dropped), the others are `take_readout`'s texts.
pub(super) struct StatusNumbers {
    pub(super) warn: String,
    pub(super) elapsed: String,
    pub(super) size: String,
    pub(super) left: String,
}

/// The status bar's take numbers, from `take_readout`.
pub(super) fn status_numbers(stats: &TakeStats) -> StatusNumbers {
    let readout = take_readout(stats);
    let lost_ms = stats.dropped_frames.saturating_mul(1000) / u64::from(stats.rate.max(1));
    let warn = if stats.dropped_frames > 0 { format!("⚠ DROPPED {} frames ({lost_ms} ms) · ", readout.dropped) } else { String::new() };
    StatusNumbers { warn, elapsed: readout.elapsed, size: readout.size, left: readout.left }
}

/// Whether a peak magnitude counts as clipped (unified with `wavcraft_core::stats::CLIP_LEVEL`).
pub(super) fn sample_clips(peak: f32) -> bool {
    peak.is_finite() && peak >= wavcraft_core::stats::CLIP_LEVEL
}
