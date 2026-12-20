//! Operations for constructing, inspecting, starting, and halting [`Shared`] playback state.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};

use wavcraft_core::chanmap::ChannelMap;
use wavcraft_core::levels::LevelTap;
use wavcraft_core::resample::Quality;
use wavcraft_core::transport::Plan;

use super::super::audio::Downmix;
use super::super::playback::Playback;
use super::super::resampler::quality_code;
use super::super::ring::{RING_CHANNELS, RING_FRAMES};
use super::Shared;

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

    /// Return the configured sample-rate conversion quality.
    pub(in crate::player) fn quality(&self) -> Quality {
        if self.quality.load(Ordering::Relaxed) == 0 { Quality::Fast } else { Quality::High }
    }

    /// Return the ring-buffer array index for `frame` and channel `ch`.
    pub(in crate::player) fn slot(frame: u64, ch: usize) -> usize {
        (frame as usize % RING_FRAMES) * RING_CHANNELS + ch
    }

    /// The play state, copied out.
    pub(in crate::player) fn snapshot(&self) -> Playback {
        *self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Start a forward play from `from` to `to` for tests.
    #[cfg(test)]
    pub(in crate::player) fn start(&self, from: f64, to: f64) -> u64 {
        self.start_with(from, to, || {})
    }

    /// Start a forward play from `from` to `to`, running `between` under the state lock for tests.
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

    /// Apply a new playback plan under the lock, invoking `between` after bumping the generation.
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

    /// Stop playback and advance the generation so in-flight audio is silenced.
    pub(in crate::player) fn halt(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.generation += 1;
        state.playing = false;
    }
}
