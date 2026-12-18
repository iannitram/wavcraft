//! Background read-ahead thread that feeds the lock-free ring buffer in play order.

use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use wavcraft_core::DocState;
use wavcraft_core::transport::Plan;

use super::state::{Command, FILL_CHUNK, PRIME_FRAMES, RING_CHANNELS, RING_FRAMES, RING_MARGIN, Shared, rebuild_resampler};

/// What the read-ahead thread is feeding.
pub(super) struct Feed {
    state: DocState,
    /// Channels buffered (the document's, at most [`RING_CHANNELS`]).
    channels: usize,
    /// The play: its plan (the end clamped to the document), the file frame it began at (also
    /// the ring's first slot) and whether it runs backward.
    plan: Plan,
    from: f64,
    rev: bool,
    /// One past the last slot of the ring this play needs (`u64::MAX` in a loop).
    last: u64,
}

/// Start feeding the play `generation` of `state`: reset the ring, clamp the end of the plan to the
/// document, and fill enough to start. Marks the ring ready for `generation` unless a newer play
/// has begun since.
pub(super) fn begin(shared: &Shared, state: &DocState, generation: u64) -> Feed {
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

/// Read the next chunk into the ring if there is room ahead of the play position. Returns whether
/// it wrote anything.
fn top_up(shared: &Shared, feed: &Feed) -> bool {
    let filled = shared.filled_to.load(Ordering::Relaxed);
    let pos = shared.snapshot().pos.max(0.0) as u64;
    let room_to = (pos + RING_FRAMES as u64).saturating_sub(RING_MARGIN);
    let target = feed.last.min(room_to);
    if filled >= target {
        return false;
    }
    let n = (target - filled).min(FILL_CHUNK as u64) as usize;
    let mut buf = vec![0.0f32; n];
    let mut wraps = 0;
    for c in 0..feed.channels {
        // The chunk is `n` frames of play order: copy each run of consecutive file frames in one read.
        let mut done = 0;
        while done < n {
            let at = feed.plan.position_after(feed.from, (filled + done as u64 - feed.from as u64) as f64, feed.rev, &mut wraps);
            let Some(at) = at else {
                buf[done..].fill(0.0);
                break;
            };
            let run = (feed.plan.run_len(at, feed.rev) as usize).min(n - done);
            let first = if feed.rev { (at.floor() as u64 + 1).saturating_sub(run as u64) } else { at.floor() as u64 };
            let Some(dst) = buf.get_mut(done..done + run) else { break };
            let got = match feed.state.read(c, first, dst) {
                Ok(got) => got,
                Err(e) => {
                    log::warn!(target: "wavcraft", "playback read from the store failed: {e}");
                    0
                }
            };
            // A short or failed read plays as silence for the rest of the run.
            if let Some(rest) = dst.get_mut(got..) {
                rest.fill(0.0);
            }
            if feed.rev {
                dst.reverse();
            }
            done += run;
        }
        for (k, v) in buf.iter().enumerate() {
            if let Some(slot) = shared.ring.get(Shared::slot(filled + k as u64, c)) {
                slot.store(v.to_bits(), Ordering::Relaxed);
            }
        }
    }
    shared.filled_to.store(filled + n as u64, Ordering::Release);
    true
}

/// Fill the ring as far as there is room.
pub(super) fn fill_all(shared: &Shared, feed: &Feed) {
    while top_up(shared, feed) {}
}

/// The read-ahead thread: owns the document, primes the ring on a play and keeps it topped up
/// while playing. Ends when the player is dropped.
pub(super) fn read_ahead(shared: &Shared, inbox: &Receiver<Command>) {
    let mut state: Option<DocState> = None;
    let mut feed: Option<Feed> = None;
    loop {
        let wait = if feed.is_some() && shared.snapshot().playing { Duration::from_millis(3) } else { Duration::from_secs(3600) };
        match inbox.recv_timeout(wait) {
            Ok(Command::Document(doc)) => {
                feed = None;
                shared.rate.store(doc.as_ref().map_or(0, DocState::sample_rate), Ordering::Release);
                shared.channels.store(doc.as_ref().map_or(0, |d| d.channel_count().min(RING_CHANNELS) as u32), Ordering::Release);
                state = doc;
                rebuild_resampler(shared);
            }
            Ok(Command::Rebuild) => rebuild_resampler(shared),
            Ok(Command::Play { generation }) => {
                feed = state.as_ref().map(|s| begin(shared, s, generation));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if shared.snapshot().playing
            && let Some(f) = &feed
        {
            fill_all(shared, f);
        }
    }
}
