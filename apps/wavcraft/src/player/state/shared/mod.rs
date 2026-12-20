//! Lock-free and briefly-locked playback state shared with the audio callback and read-ahead thread.

mod ops;

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64};

use wavcraft_core::chanmap::ChannelMap;
use wavcraft_core::levels::LevelTap;
use wavcraft_core::rack::RackProcessor;
use wavcraft_core::record::MonitorRing;
use wavcraft_core::resample::Resampler;

use super::audio::{ClickSounds, Downmix};
use super::playback::Playback;

/// Playback state shared between the UI thread, the read-ahead worker, and the audio callback.
pub(in crate::player) struct Shared {
    /// The ring: frame `f` of channel `c` lives at `(f % RING_FRAMES) * RING_CHANNELS + c`, as
    /// `f32` bits.
    pub(in crate::player) ring: Vec<AtomicU32>,
    /// File frames `[.., filled_to)` have been written to the ring (the newest `RING_FRAMES` of
    /// them are still there).
    pub(in crate::player) filled_to: AtomicU64,
    /// The document's sample rate and channel count (0: no document).
    pub(in crate::player) rate: AtomicU32,
    pub(in crate::player) channels: AtomicU32,
    /// The play generation the ring was primed for: the callback sounds only when it equals the
    /// current generation (a play sounds once its ring is primed, never before).
    pub(in crate::player) ready_generation: AtomicU64,
    /// Callbacks that found the ring dry (for the log and the tests).
    pub(in crate::player) underruns: AtomicU64,
    /// The first file frame of the current play: the ring holds an older play's audio before it,
    /// which the resampler's kernel must read as silence.
    pub(in crate::player) origin: AtomicU64,
    /// The output stream's sample rate (0: none yet) and the conversion quality (0 fast, 1 high).
    pub(in crate::player) device_rate: AtomicU32,
    pub(in crate::player) quality: AtomicU8,
    /// The sinc resampler for (document rate -> device rate), built by the read-ahead thread; the
    /// callback `try_lock`s it for the length of a buffer, and the builder swaps it under the lock
    /// and drops the old one outside it, so the callback never frees it.
    pub(in crate::player) resampler: Mutex<Option<Arc<Resampler>>>,
    /// The play state (lock held only briefly; the callback uses `try_lock`).
    pub(in crate::player) state: Mutex<Playback>,
    /// Set by the stream's error callback (the device went away, for example).
    pub(in crate::player) failed: AtomicBool,
    /// Stream errors reported by the audio backend's error callback (incremented lock-free so the
    /// callback never logs or allocates).
    pub(in crate::player) stream_errors: AtomicU64,
    /// The peaks of what is sent, for the Levels panel (lock-free; see `wavcraft_core::levels`).
    pub(in crate::player) levels: LevelTap,
    /// A new Effects Rack for the callback to pick up (f31): the UI builds it (all memory
    /// allocated) and parks it here; the callback swaps it with the one it runs, using
    /// `try_lock` only, so it never waits, allocates or frees. The old one is left here for the
    /// UI to drop.
    pub(in crate::player) rack_mailbox: Mutex<Option<Box<RackProcessor>>>,
    pub(in crate::player) rack_new: AtomicBool,
    /// A play began (seek, restart, resume): the callback clears the running rack's state before
    /// it processes anything, so no tail from the old position rings into the new one (#931).
    pub(in crate::player) rack_reset: AtomicBool,
    /// Document channel -> device output channel (empty: the automatic layout). Changing it needs
    /// no new stream; the callback `try_lock`s it like the rest.
    pub(in crate::player) map: Mutex<ChannelMap>,
    /// How files of more than two channels fold to a stereo (or mono) device (A134).
    pub(in crate::player) downmix: Mutex<Downmix>,
    /// The system's default output device changed (set by the watcher thread, or by the control
    /// channel's `DEVICE_CHANGED`): the next `maintain` reopens the output.
    pub(in crate::player) device_changed: AtomicBool,
    /// The output follows the system's default device (none was named, or the one named is not
    /// there): only then does the watcher flag a change.
    pub(in crate::player) follow_default: AtomicBool,
    /// Simulated device changes so far under `WAVCRAFT_NO_AUDIO=1`: each one names the silent sink anew.
    pub(in crate::player) sim_changes: AtomicU32,
    /// Nothing plays while this is set (a take is being recorded; roadmap C024).
    pub(in crate::player) muted: AtomicBool,
    /// The input heard through the output while recording (C025). The callback only `try_lock`s
    /// it; the UI thread swaps it in and out.
    pub(in crate::player) monitor: Mutex<Option<Arc<MonitorRing>>>,
    /// The metronome (C201), read by the callback: on, volume (`f32` bits), the beat's length in
    /// seconds (`f64` bits) and the beats per bar.
    pub(in crate::player) metro_on: AtomicBool,
    pub(in crate::player) metro_volume: AtomicU32,
    pub(in crate::player) metro_beat_secs: AtomicU64,
    pub(in crate::player) metro_numerator: AtomicU32,
    /// The click sounds for the output's rate (none without an output).
    pub(in crate::player) clicks: Mutex<Option<ClickSounds>>,
}
