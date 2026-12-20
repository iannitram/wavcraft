//! Unit tests for player callback snapshotting, restart/stop races, and boundary guards.

use std::sync::atomic::Ordering;
use std::time::Duration;

use wavcraft_core::rack::RackConfig;
use wavcraft_core::{AudioBuffer, DocState, Document};

use super::read_ahead::{begin, fill_all};
use super::state::{Playback, RING_CHANNELS, Shared};

mod concurrency;
mod guards_and_bounds;
mod snapshot_and_restart;

/// How long a test thread waits for the render's hook before the test fails instead of hanging.
pub(super) const HANDSHAKE_WAIT: Duration = Duration::from_secs(10);

/// How long the render's hook, holding the state lock, gives a racing call the chance to finish.
/// With the lock held the call cannot finish, so this wait always runs out; if the render ever
/// drops the lock between check and commit, the call finishes well inside it and the test fails.
pub(super) const RACE_WINDOW: Duration = Duration::from_millis(200);

/// A document holding `audio` in the store, as the app opens it.
pub(super) fn doc_of(audio: AudioBuffer) -> DocState {
    Document::from_buffer(audio).unwrap().state
}

/// A shared player state with `state` loaded, as the read-ahead thread leaves it.
pub(super) fn shared_with(state: &DocState) -> Shared {
    let shared = Shared::new();
    shared.rate.store(state.sample_rate(), Ordering::Relaxed);
    shared.channels.store(state.channel_count().min(RING_CHANNELS) as u32, Ordering::Relaxed);
    shared
}

/// Start a play the way `Player::play` and the read-ahead thread do, without the threads: prime
/// the ring for it, then fill it.
pub(super) fn play(shared: &Shared, state: &DocState, from: f64, to: f64) {
    let generation = shared.start(from, to);
    let feed = begin(shared, state, generation);
    fill_all(shared, &feed);
}

/// Take a snapshot of the shared playback state.
pub(super) fn playback(shared: &Shared) -> Playback {
    shared.snapshot()
}

/// Build a `RackConfig` populated with the given `(id, params)` slots.
pub(super) fn rack_of(slots: &[(&str, Option<Vec<f64>>)]) -> RackConfig {
    let mut c = RackConfig::new();
    for (i, (id, p)) in slots.iter().enumerate() {
        c.set_slot(i, id, p.clone()).unwrap();
    }
    c
}
