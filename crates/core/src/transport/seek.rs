use std::ops::Range;

use super::Plan;

/// Where the playhead lands when a marker jump (or any seek) asks for `target` during playback:
/// the same place the player would be at after reaching it (a skipped part moves to its end, a
/// target before the plan starts at its start). `None` when the target is past the end of a
/// plan that does not loop, so the caller leaves playback as it is.
pub fn seek_target(plan: &Plan, target: f64) -> Option<f64> {
    plan.normalize(target)
}

/// The marker a jump from `playhead` goes to: the first after it forward, the last before it
/// backward (see [`crate::Markers`]).
pub fn marker_jump(markers: &crate::Markers, playhead: u64, forward: bool) -> Option<u64> {
    if forward { markers.next_after(playhead) } else { markers.prev_before(playhead) }
}

/// The next stop for the playhead after `playhead` (forward) or the last one before it (backward):
/// the nearest marker or selection edge in that direction, strictly past the playhead. `None`
/// when there is no stop left that way.
pub fn playhead_stop(markers: &crate::Markers, selection: &Range<u64>, playhead: u64, forward: bool) -> Option<u64> {
    let edges = [selection.start, selection.end];
    let stops = markers.iter().map(|m| m.start).chain(edges);
    if forward { stops.filter(|&s| s > playhead).min() } else { stops.filter(|&s| s < playhead).max() }
}

/// How far back (seconds) a marker must be for "previous marker" during play to count it as
/// the previous one; a marker the playhead has only just passed is the one being left.
pub const PREV_MARKER_GRACE_SECS: f64 = 0.5;

/// The playhead position "previous marker" searches back from during play: a little before the
/// playhead, so pressing it just after a marker goes to the marker before that one.
pub fn prev_search_from(playhead: u64, rate: u32) -> u64 {
    playhead.saturating_sub((f64::from(rate) * PREV_MARKER_GRACE_SECS) as u64)
}
