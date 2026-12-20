//! Lock-free and briefly-locked playback state shared with the audio callback and read-ahead thread.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use wavcraft_core::chanmap::ChannelMap;
use wavcraft_core::levels::LevelTap;
use wavcraft_core::rack::RackProcessor;
use wavcraft_core::record::MonitorRing;
use wavcraft_core::resample::{Quality, Resampler};
use wavcraft_core::transport::Plan;

use super::audio::{ClickSounds, Downmix};
use super::playback::Playback;
use super::resampler::quality_code;
use super::ring::{RING_CHANNELS, RING_FRAMES};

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

impl Shared {
    /// Create an idle shared playback state with an empty read-ahead ring.
    pub(in crate::player) fn new() -> Shared {
        Shared {
            ring: (0..RING_FRAMES * RING_CHANNELS).map(|_| AtomicU32::new(0)).collect(),
            filled_to: AtomicU64::new(0),
            rate: AtomicU32::new(0),
            channels: AtomicU32::new(0),
            ready_generation: AtomicU64::new(0),
            underruns: AtomicU64::new(0),
            origin: AtomicU64::new(0),
            device_rate: AtomicU32::new(0),
            quality: AtomicU8::new(quality_code(Quality::default())),
            resampler: Mutex::new(None),
            state: Mutex::new(Playback::default()),
            failed: AtomicBool::new(false),
            stream_errors: AtomicU64::new(0),
            levels: LevelTap::default(),
            rack_mailbox: Mutex::new(None),
            rack_new: AtomicBool::new(false),
            rack_reset: AtomicBool::new(false),
            map: Mutex::new(ChannelMap::default()),
            downmix: Mutex::new(Downmix::for_file(None, 2)),
            device_changed: AtomicBool::new(false),
            follow_default: AtomicBool::new(false),
            sim_changes: AtomicU32::new(0),
            muted: AtomicBool::new(false),
            monitor: Mutex::new(None),
            metro_on: AtomicBool::new(false),
            metro_volume: AtomicU32::new(0.5f32.to_bits()),
            metro_beat_secs: AtomicU64::new(0.5f64.to_bits()),
            metro_numerator: AtomicU32::new(4),
            clicks: Mutex::new(None),
        }
    }

    pub(in crate::player) fn quality(&self) -> Quality {
        if self.quality.load(Ordering::Relaxed) == 0 { Quality::Fast } else { Quality::High }
    }

    pub(in crate::player) fn slot(frame: u64, ch: usize) -> usize {
        (frame as usize % RING_FRAMES) * RING_CHANNELS + ch
    }

    /// The play state, copied out.
    pub(in crate::player) fn snapshot(&self) -> Playback {
        *self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[cfg(test)]
    pub(in crate::player) fn start(&self, from: f64, to: f64) -> u64 {
        self.start_with(from, to, || {})
    }

    #[cfg(test)]
    pub(in crate::player) fn start_with<F: FnOnce()>(&self, from: f64, to: f64, between: F) -> u64 {
        self.start_plan_with(Plan::new(from, to), from, false, 1.0, false, between)
    }

    /// Start a play of `plan` from file frame `from` (backward when `rev`, at `speed` times normal,
    /// `grain` fading its ends) and return its generation. The ring must be primed for it before
    /// it sounds.
    pub(in crate::player) fn start_plan(&self, plan: Plan, from: f64, rev: bool, speed: f64, grain: bool) -> u64 {
        self.start_plan_with(plan, from, rev, speed, grain, || {})
    }

    fn start_plan_with<F: FnOnce()>(&self, plan: Plan, from: f64, rev: bool, speed: f64, grain: bool, between: F) -> u64 {
        let from = from.floor().max(0.0);
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.generation += 1;
        // Test seam: keep the state lock held so a callback cannot see a half-applied start.
        between();
        let frames = plan.frames_from(from, rev);
        state.plan = plan;
        state.from = from;
        state.rev = rev;
        state.speed = speed;
        state.grain = grain;
        state.pos = from;
        state.end = from + frames;
        state.lead = 0.0;
        state.origin = 0.0;
        state.playing = frames > 0.0;
        // Halt needs no reset: the next start begins from clean effects state (#931).
        self.rack_reset.store(true, Ordering::Release);
        state.generation
    }

    /// Give the play `generation` a count-in of `lead` file frames (C201): the click grid starts that
    /// far before its first frame and the audio waits for it. Ignored if a newer play has begun.
    pub(in crate::player) fn set_count_in(&self, generation: u64, lead: f64) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.generation == generation {
            state.lead = lead;
            state.origin = state.from - lead;
        }
    }

    /// Change the speed (and the direction it is shown with) without starting a new play.
    pub(in crate::player) fn set_speed(&self, speed: f64, rev: bool) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.speed = speed;
        if !state.playing {
            state.rev = rev;
        }
    }

    pub(in crate::player) fn halt(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.generation += 1;
        state.playing = false;
    }
}
