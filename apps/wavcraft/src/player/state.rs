//! Shared playback state, ring constants, metronome settings and read-ahead commands.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use wavcraft_core::DocState;
use wavcraft_core::chanmap::ChannelMap;
use wavcraft_core::levels::LevelTap;
use wavcraft_core::rack::RackProcessor;
use wavcraft_core::record::MonitorRing;
use wavcraft_core::resample::{Quality, Resampler};
use wavcraft_core::transport::Plan;

/// Frames the read-ahead ring holds (a power of two).
pub(super) const RING_FRAMES: usize = 1 << 17;
/// Channels the ring buffers.
pub(super) const RING_CHANNELS: usize = 8;
/// Frames read from the store at a time.
pub(super) const FILL_CHUNK: usize = 8192;
/// Frames that must be in the ring before a play starts sounding.
pub(super) const PRIME_FRAMES: u64 = 16_384;
/// Frames of the ring kept clear behind the play position, so a write never touches one the
/// callback is still reading (the sinc kernel looks that far back; a resampler wider than this
/// is not used, see [`rebuild_resampler`]).
pub(super) const RING_MARGIN: u64 = 1024;

/// The metronome's settings as the app keeps them (roadmap C201).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metronome {
    pub on: bool,
    /// 0 to 1.
    pub volume: f32,
    /// Bars of clicks before playback starts.
    pub count_in_bars: u32,
}

impl Default for Metronome {
    fn default() -> Metronome {
        Metronome { on: false, volume: 0.5, count_in_bars: 0 }
    }
}

/// The click sounds at the output's rate, made when the stream opens so the callback allocates nothing.
pub(super) struct ClickSounds {
    pub(super) accent: Vec<f32>,
    pub(super) normal: Vec<f32>,
}

/// The stereo fold-down of the playing file (A134), a fixed table so the callback never
/// allocates. `gains[c]` is file channel `c`'s `[left, right]` gain; see `core::channels`.
#[derive(Clone, Copy)]
pub(super) struct Downmix {
    pub(super) gains: [[f32; 2]; wavcraft_core::channels::MAX_CHANNELS],
}

impl Downmix {
    pub(super) fn for_file(mask: Option<u32>, channels: usize) -> Downmix {
        let mut gains = [[0.0; 2]; wavcraft_core::channels::MAX_CHANNELS];
        for (slot, g) in gains.iter_mut().zip(wavcraft_core::channels::stereo_downmix(mask, channels)) {
            *slot = g;
        }
        Downmix { gains }
    }
}

#[derive(Copy, Clone)]
pub(super) struct Playback {
    /// Bumped by every play/stop; a render pass started under an older value must not write back.
    pub(super) generation: u64,
    /// Play position, counted in frames of play order from `from` (equal to the file frame while
    /// nothing loops, skips or runs backward; see [`Playback::file_position`]).
    pub(super) pos: f64,
    /// Where playback finishes in the same count (clamped to the document by the read-ahead
    /// thread; infinite in a loop).
    pub(super) end: f64,
    pub(super) playing: bool,
    /// The part of the file being played and the file frame the play began at.
    pub(super) plan: Plan,
    pub(super) from: f64,
    /// Playing backward.
    pub(super) rev: bool,
    /// The speed (> 0; the direction is `rev`).
    pub(super) speed: f64,
    /// A scrub grain: its ends are faded.
    pub(super) grain: bool,
    /// Count-in frames (file frames) still to play before the audio starts (C201); the playhead
    /// waits at `from` meanwhile.
    pub(super) lead: f64,
    /// The click grid's beat 0, in play-order frames: `from - lead` with a count-in, else 0.
    pub(super) origin: f64,
}

impl Default for Playback {
    fn default() -> Playback {
        Playback {
            generation: 0,
            pos: 0.0,
            end: 0.0,
            playing: false,
            plan: Plan::new(0.0, 0.0),
            from: 0.0,
            rev: false,
            speed: 1.0,
            grain: false,
            lead: 0.0,
            origin: 0.0,
        }
    }
}

impl Playback {
    /// The file frame the play is at (where it finished, once it has).
    pub(super) fn file_position(&self) -> f64 {
        let mut wraps = 0;
        self.plan.position_after(self.from, (self.pos - self.from).max(0.0), self.rev, &mut wraps).unwrap_or(if self.rev {
            self.plan.start
        } else {
            self.plan.end
        })
    }

    /// How many times a loop has gone round since the play began.
    pub(super) fn wraps(&self) -> u32 {
        let mut wraps = 0;
        let _ = self.plan.position_after(self.from, (self.pos - self.from).max(0.0), self.rev, &mut wraps);
        wraps
    }
}

pub(super) struct Shared {
    /// The ring: frame `f` of channel `c` lives at `(f % RING_FRAMES) * RING_CHANNELS + c`, as
    /// `f32` bits.
    pub(super) ring: Vec<AtomicU32>,
    /// File frames `[.., filled_to)` have been written to the ring (the newest `RING_FRAMES` of
    /// them are still there).
    pub(super) filled_to: AtomicU64,
    /// The document's sample rate and channel count (0: no document).
    pub(super) rate: AtomicU32,
    pub(super) channels: AtomicU32,
    /// The play generation the ring was primed for: the callback sounds only when it equals the
    /// current generation (a play sounds once its ring is primed, never before).
    pub(super) ready_generation: AtomicU64,
    /// Callbacks that found the ring dry (for the log and the tests).
    pub(super) underruns: AtomicU64,
    /// The first file frame of the current play: the ring holds an older play's audio before it,
    /// which the resampler's kernel must read as silence.
    pub(super) origin: AtomicU64,
    /// The output stream's sample rate (0: none yet) and the conversion quality (0 fast, 1 high).
    pub(super) device_rate: AtomicU32,
    pub(super) quality: AtomicU8,
    /// The sinc resampler for (document rate -> device rate), built by the read-ahead thread; the
    /// callback `try_lock`s it for the length of a buffer, and the builder swaps it under the lock
    /// and drops the old one outside it, so the callback never frees it.
    pub(super) resampler: Mutex<Option<Arc<Resampler>>>,
    /// The play state (lock held only briefly; the callback uses `try_lock`).
    pub(super) state: Mutex<Playback>,
    /// Set by the stream's error callback (the device went away, for example).
    pub(super) failed: AtomicBool,
    /// Stream errors reported by the audio backend's error callback (incremented lock-free so the
    /// callback never logs or allocates).
    pub(super) stream_errors: AtomicU64,
    /// The peaks of what is sent, for the Levels panel (lock-free; see `wavcraft_core::levels`).
    pub(super) levels: LevelTap,
    /// A new Effects Rack for the callback to pick up (f31): the UI builds it (all memory
    /// allocated) and parks it here; the callback swaps it with the one it runs, using
    /// `try_lock` only, so it never waits, allocates or frees. The old one is left here for the
    /// UI to drop.
    pub(super) rack_mailbox: Mutex<Option<Box<RackProcessor>>>,
    pub(super) rack_new: AtomicBool,
    /// A play began (seek, restart, resume): the callback clears the running rack's state before
    /// it processes anything, so no tail from the old position rings into the new one (#931).
    pub(super) rack_reset: AtomicBool,
    /// Document channel -> device output channel (empty: the automatic layout). Changing it needs
    /// no new stream; the callback `try_lock`s it like the rest.
    pub(super) map: Mutex<ChannelMap>,
    /// How files of more than two channels fold to a stereo (or mono) device (A134).
    pub(super) downmix: Mutex<Downmix>,
    /// The system's default output device changed (set by the watcher thread, or by the control
    /// channel's `DEVICE_CHANGED`): the next `maintain` reopens the output.
    pub(super) device_changed: AtomicBool,
    /// The output follows the system's default device (none was named, or the one named is not
    /// there): only then does the watcher flag a change.
    pub(super) follow_default: AtomicBool,
    /// Simulated device changes so far under `WAVCRAFT_NO_AUDIO=1`: each one names the silent sink anew.
    pub(super) sim_changes: AtomicU32,
    /// Nothing plays while this is set (a take is being recorded; roadmap C024).
    pub(super) muted: AtomicBool,
    /// The input heard through the output while recording (C025). The callback only `try_lock`s
    /// it; the UI thread swaps it in and out.
    pub(super) monitor: Mutex<Option<Arc<MonitorRing>>>,
    /// The metronome (C201), read by the callback: on, volume (`f32` bits), the beat's length in
    /// seconds (`f64` bits) and the beats per bar.
    pub(super) metro_on: AtomicBool,
    pub(super) metro_volume: AtomicU32,
    pub(super) metro_beat_secs: AtomicU64,
    pub(super) metro_numerator: AtomicU32,
    /// The click sounds for the output's rate (none without an output).
    pub(super) clicks: Mutex<Option<ClickSounds>>,
}

impl Shared {
    /// Create an idle shared playback state with an empty read-ahead ring.
    pub(super) fn new() -> Shared {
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

    pub(super) fn quality(&self) -> Quality {
        if self.quality.load(Ordering::Relaxed) == 0 { Quality::Fast } else { Quality::High }
    }

    pub(super) fn slot(frame: u64, ch: usize) -> usize {
        (frame as usize % RING_FRAMES) * RING_CHANNELS + ch
    }

    /// The play state, copied out.
    pub(super) fn snapshot(&self) -> Playback {
        *self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[cfg(test)]
    pub(super) fn start(&self, from: f64, to: f64) -> u64 {
        self.start_with(from, to, || {})
    }

    #[cfg(test)]
    pub(super) fn start_with<F: FnOnce()>(&self, from: f64, to: f64, between: F) -> u64 {
        self.start_plan_with(Plan::new(from, to), from, false, 1.0, false, between)
    }

    /// Start a play of `plan` from file frame `from` (backward when `rev`, at `speed` times normal,
    /// `grain` fading its ends) and return its generation. The ring must be primed for it before
    /// it sounds.
    pub(super) fn start_plan(&self, plan: Plan, from: f64, rev: bool, speed: f64, grain: bool) -> u64 {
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
    pub(super) fn set_count_in(&self, generation: u64, lead: f64) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.generation == generation {
            state.lead = lead;
            state.origin = state.from - lead;
        }
    }

    /// Change the speed (and the direction it is shown with) without starting a new play.
    pub(super) fn set_speed(&self, speed: f64, rev: bool) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.speed = speed;
        if !state.playing {
            state.rev = rev;
        }
    }

    pub(super) fn halt(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.generation += 1;
        state.playing = false;
    }
}

pub(super) fn quality_code(q: Quality) -> u8 {
    u8::from(q == Quality::High)
}

/// Build the resampler for the current document rate, device rate and quality, and park it for the
/// callback. None when no conversion is needed or the kernel is wider than the ring's margin.
pub(super) fn rebuild_resampler(shared: &Shared) {
    let (doc, device) = (shared.rate.load(Ordering::Acquire), shared.device_rate.load(Ordering::Acquire));
    let new = (doc != 0 && device != 0 && doc != device)
        .then(|| Resampler::new(doc, device, shared.quality()))
        .filter(|r| r.half_width() + 1.0 < RING_MARGIN as f64)
        .map(Arc::new);
    let old = std::mem::replace(&mut *shared.resampler.lock().unwrap_or_else(|e| e.into_inner()), new);
    drop(old);
}

/// What the read-ahead thread is sent.
pub(super) enum Command {
    /// The device rate or the conversion quality changed: rebuild the resampler.
    Rebuild,
    /// The document to play (`None`: nothing).
    Document(Option<DocState>),
    /// Prime the ring for the play begun as `generation` (its plan is in the play state).
    Play { generation: u64 },
}
