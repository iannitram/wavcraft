//! Feed state and play initialization for the read-ahead ring.

use std::sync::atomic::Ordering;

use wavcraft_core::DocState;
use wavcraft_core::transport::Plan;

use super::super::state::{PRIME_FRAMES, RING_CHANNELS, Shared};
use super::fill::top_up;

/// What the read-ahead thread is feeding.
pub(in crate::player) struct Feed {
    pub(super) state: DocState,
    /// Channels buffered (the document's, at most [`RING_CHANNELS`]).
    pub(super) channels: usize,
    /// The play: its plan (the end clamped to the document), the file frame it began at (also
    /// the ring's first slot) and whether it runs backward.
    pub(super) plan: Plan,
    pub(super) from: f64,
    pub(super) rev: bool,
    /// One past the last slot of the ring this play needs (`u64::MAX` in a loop).
    pub(super) last: u64,
}

/// Start feeding the play `generation` of `state`: reset the ring, clamp the end of the plan to the
/// document, and fill enough to start. Marks the ring ready for `generation` unless a newer play
/// has begun since.
pub(in crate::player) fn begin(shared: &Shared, state: &DocState, generation: u64) -> Feed {
    let play = {
        let mut play = shared.state.lock().unwrap_or_else(|e| e.into_inner());
        if play.generation == generation {
            play.plan.end = play.plan.end.min(state.len_frames() as f64);
            play.end = play.from + play.plan.frames_from(play.from, play.rev);
            play.playing &= play.end > play.from;
        }
        *play
    };
    let from = play.from as u64;
    let last = play.end.ceil() as u64;
    shared.origin.store(from, Ordering::Release);
    shared.filled_to.store(from, Ordering::Release);
    let feed =
        Feed { state: state.clone(), channels: state.channel_count().min(RING_CHANNELS), plan: play.plan, from: play.from, rev: play.rev, last };
    let want = (from + PRIME_FRAMES).min(last);
    while shared.filled_to.load(Ordering::Relaxed) < want {
        if !top_up(shared, &feed) {
            break;
        }
    }
    if shared.snapshot().generation == generation {
        shared.ready_generation.store(generation, Ordering::Release);
    }
    feed
}
