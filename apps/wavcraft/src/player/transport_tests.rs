//! Transport and playback tests covering rack mailbox handling, plan playback modes,
//! and live pause/resume and edit tracking.

pub(super) use std::sync::atomic::{AtomicU32, Ordering};
pub(super) use std::sync::mpsc::channel;
pub(super) use std::sync::{Arc, Mutex};
pub(super) use std::time::{Duration, Instant};

pub(super) use wavcraft_core::chanmap::ChannelMap;
pub(super) use wavcraft_core::doc::span::EditSpan;
pub(super) use wavcraft_core::rack::{RackConfig, RackProcessor};
pub(super) use wavcraft_core::resample::Quality;
pub(super) use wavcraft_core::transport::Plan;
pub(super) use wavcraft_core::{AudioBuffer, DocState, Document};

pub(super) use super::callback::{park_rack, render, run_rack, take_rack, take_rack_reset};
pub(super) use super::devices::{SINK_BUFFER, SINK_CHANNELS, Sink};
pub(super) use super::read_ahead::{begin, fill_all};
pub(super) use super::state::{Command, Playback, RING_CHANNELS, Shared};
pub(super) use super::{Metronome, OutputChoice, Player};

/// Poll `ready` until it holds, failing after `timeout`.
pub(super) fn wait_until(what: &str, timeout: Duration, mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < timeout, "timed out after {timeout:?} waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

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

/// Snapshot the current playback state of `shared`.
pub(super) fn playback(shared: &Shared) -> Playback {
    shared.snapshot()
}

/// Build a `RackConfig` populated with the given slot definitions.
pub(super) fn rack_of(slots: &[(&str, Option<Vec<f64>>)]) -> RackConfig {
    let mut c = RackConfig::new();
    for (i, (id, p)) in slots.iter().enumerate() {
        c.set_slot(i, id, p.clone()).unwrap();
    }
    c
}

/// Build a mono document whose samples equal their frame indices.
pub(super) fn ramp_state(rate: u32, n: usize) -> DocState {
    doc_of(AudioBuffer { sample_rate: rate, channels: vec![(0..n).map(|i| i as f32).collect()] })
}

mod live_transport;
mod plan_playback;
mod rack;
