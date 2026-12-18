//! Transport logic without a window or a sound device (task f23): where playback starts and
//! stops, how it wraps in a loop, which part it skips, and how the view follows the playhead.
//! The player's audio callback and a silent test clock both call [`Plan::normalize`] and
//! [`Plan::advance`], and the app keeps the mode and options in [`Transport`]. Everything here is
//! plain arithmetic on frame positions: it never blocks and never allocates.

mod plan;
mod scrub;
mod seek;
mod shuttle;
mod state;

#[cfg(test)]
mod tests;

pub use plan::{Plan, Request, SKIP_POSTROLL_SECS, SKIP_PREROLL_SECS, plan_for};
pub use scrub::{GRAIN_FADE_SECS, GRAIN_SECS, SCRUB_MAX_SPEED, SCRUB_MIN_SPEED, Scrub, grain_gain, grain_plan};
pub use seek::{PREV_MARKER_GRACE_SECS, marker_jump, playhead_stop, prev_search_from, seek_target};
pub use shuttle::{HOLD_LEVEL, HOLD_SECS, NUDGE_SPEED, SHUTTLE_SPEEDS, STEP_SECS, Shuttle, shuttle_ladder, shuttle_plan, speed_label};
pub use state::{Follow, Mode, Transport, follow_view};
