//! Chunked ring-buffer filling in play order.

use std::sync::atomic::Ordering;

use super::super::state::{FILL_CHUNK, RING_FRAMES, RING_MARGIN, Shared};
use super::feed::Feed;

/// Read the next chunk into the ring if there is room ahead of the play position. Returns whether
/// it wrote anything.
pub(super) fn top_up(shared: &Shared, feed: &Feed) -> bool {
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
pub(in crate::player) fn fill_all(shared: &Shared, feed: &Feed) {
    while top_up(shared, feed) {}
}
