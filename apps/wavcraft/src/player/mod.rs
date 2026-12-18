//! Playback of the open document through the chosen output device (the system default unless the
//! preferences name one).
//!
//! The audio callback never blocks or allocates. It reads the play state with `try_lock` only
//! (silence if another thread holds it), then plays from a **read-ahead ring** of about 2.7
//! seconds of the file's frames that a separate thread keeps filled from the document store
//! ([`DocState::read`], chunk by chunk). If the ring runs dry the callback plays silence for that
//! buffer and counts an underrun, instead of waiting for the disk. The file's rate is converted to
//! the device's by windowed-sinc interpolation (f74, `wavcraft_core::resample`, `fast` or `high`
//! per the `playback_quality` setting) read straight out of the ring; the kernel table is built
//! off the audio thread and handed over under a `try_lock` (until it is there, and for a ratio
//! too wide for the ring's margin, the callback interpolates linearly). The playhead stays in
//! file frames. At most [`RING_CHANNELS`] channels of the file are buffered and played.
//!
//! The ring holds the file **in play order**, not file order (f23, f36): the read-ahead thread walks
//! the play's [`Plan`] (loop, skipped part, forward or backward) and writes the frames it plays one
//! after the other, so the callback only ever reads ahead of one counter and a loop wrap, a skip
//! or a backward play costs it nothing. The play speed is the callback's step through that
//! counter (linear interpolation; the sinc kernel is for normal speed). A change of direction, of
//! the plan or of the place (a seek) starts a new play under a new generation, so the guard that
//! keeps a stale callback from overwriting a restart (#376) covers them too.
//!
//! `WAVCRAFT_NO_AUDIO=1` swaps the sound card for a silent real-time sink (stereo, 48 kHz unless
//! `WAVCRAFT_NO_AUDIO_RATE`), so the whole path can be driven without a device.
//!
//! Edit while playing (f48): [`Player::replace_audio`] hands over an edited document and moves the
//! play's position, end and skipped part across the edit (an [`EditSpan`]), under a new generation,
//! so the play goes on from the same place in the music. A watcher thread looks at the system's
//! default output device once a second; when the output follows the default (none was named, or the
//! one named is not there), [`Player::maintain`] reopens it on the device now in use and the play
//! carries on from the same frame. The same goes for a stream that reported an error while playing.

mod callback;
mod devices;
mod read_ahead;
mod state;
mod transport;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

#[cfg(test)]
use wavcraft_core::DocState;
use wavcraft_core::chanmap::ChannelMap;
#[cfg(test)]
use wavcraft_core::doc::span::EditSpan;
use wavcraft_core::metronome::click_sound;
use wavcraft_core::rack::RackConfig;
use wavcraft_core::record::MonitorRing;
use wavcraft_core::resample::Quality;
use wavcraft_core::tempo::Tempo;
use wavcraft_core::transport::Plan;

use callback::park_rack;
use devices::{SINK_CHANNELS, Sink, no_audio, open_stream, test_sink_name, watch_default_device};
use read_ahead::read_ahead;
use state::{ClickSounds, Command, Downmix, Shared, quality_code};

pub use devices::{Devices, OutputChoice, host_names, list_device_names_in_background, list_devices, list_devices_in_background};
pub(crate) use devices::{device_name, pick};
pub use state::Metronome;

/// The output stream, the read-ahead thread and the play state shared with the callback.
pub struct Player {
    shared: Arc<Shared>,
    commands: Sender<Command>,
    stream: Option<cpal::Stream>,
    /// The silent test sink standing in for a device (`WAVCRAFT_NO_AUDIO=1`).
    sink: Option<Sink>,
    /// Why there is no sound, if the device could not be opened.
    pub error: Option<String>,
    /// The output device's name, for the status bar.
    pub device: String,
    /// The audio host in use (CoreAudio, WASAPI, ALSA...).
    pub host: String,
    /// The buffer size in use in frames (`None`: the device's default).
    pub buffer: Option<u32>,
    /// The buffer sizes the device supports, when it says.
    pub buffer_range: Option<(u32, u32)>,
    /// The output stream's channel count and sample rate (what a rack is built for).
    pub out_channels: usize,
    out_rate: u32,
    /// The last Effects Rack configuration, rebuilt whenever the output is reopened.
    rack_config: Mutex<Option<RackConfig>>,
    /// What the preferences asked for.
    wanted: OutputChoice,
    /// The play Pause stopped, to carry on from with Resume (f23).
    held: Mutex<Option<Held>>,
    /// Loop passes of the plays this one replaced (a seek or a speed change starts a new play).
    wraps_base: AtomicU32,
    /// Output reopens that followed a change of the default device (`maintain`), for the control
    /// channel's `STATE`.
    reopens: AtomicU32,
    /// The metronome's settings (C201); the callback reads the copies in [`Shared`].
    metronome: Mutex<Metronome>,
}

/// A paused play: what Resume starts again.
#[derive(Debug, Clone, Copy)]
struct Held {
    plan: Plan,
    pos: f64,
    rev: bool,
    speed: f64,
    grain: bool,
}

impl Player {
    /// Open the output device named `wanted` (the system default for `None`, or when that name is
    /// not there). Without a device the player still works, silently.
    pub fn new(wanted: OutputChoice, map: ChannelMap, quality: Quality) -> Player {
        let shared = Arc::new(Shared::new());
        shared.quality.store(quality_code(quality), Ordering::Relaxed);
        *shared.map.lock().unwrap_or_else(|e| e.into_inner()) = map;
        let (commands, inbox) = channel();
        let fill_shared = Arc::clone(&shared);
        if let Err(e) = std::thread::Builder::new().name("wavcraft-readahead".to_string()).spawn(move || read_ahead(&fill_shared, &inbox)) {
            log::warn!(target: "wavcraft", "could not start the playback read-ahead thread: {e}");
        }
        let mut player = Player {
            shared,
            commands,
            stream: None,
            sink: None,
            error: None,
            device: String::new(),
            host: String::new(),
            buffer: None,
            buffer_range: None,
            wanted,
            out_channels: 2,
            out_rate: 48_000,
            rack_config: Mutex::new(None),
            held: Mutex::new(None),
            wraps_base: AtomicU32::new(0),
            reopens: AtomicU32::new(0),
            metronome: Mutex::new(Metronome::default()),
        };
        player.reopen();
        if !no_audio() {
            watch_default_device(&player.shared);
        }
        player
    }

    /// Play through the device named `wanted` from now on (`None`: the system default): stops
    /// playback and reopens the output. While muted (a take is being recorded) the choice is kept
    /// and the output reopens on it after the take, as a device change does (see `maintain`).
    pub fn set_output(&mut self, wanted: OutputChoice) {
        self.stop();
        self.wanted = wanted;
        if self.is_muted() {
            self.shared.device_changed.store(true, Ordering::Release);
        } else {
            self.reopen();
        }
    }

    /// Route the document's channels to the device's from now on (takes effect at once).
    pub fn set_map(&self, map: ChannelMap) {
        if let Ok(mut slot) = self.shared.map.lock() {
            *slot = map;
        }
    }

    /// Say how the audio handed over by [`set_audio`](Self::set_audio) folds down to the device:
    /// its speaker mask (`None` when unlabelled). Files of one or two channels need no layout.
    pub fn set_layout(&self, mask: Option<u32>, channels: usize) {
        if let Ok(mut slot) = self.shared.downmix.lock() {
            *slot = Downmix::for_file(mask, channels);
        }
    }

    /// (Re)open the wanted output device, replacing any stream there was.
    fn reopen(&mut self) {
        self.stream = None;
        self.sink = None;
        self.shared.failed.store(false, Ordering::Relaxed);
        self.shared.device_changed.store(false, Ordering::Relaxed);
        self.shared.follow_default.store(self.wanted.device.is_none(), Ordering::Relaxed);
        if no_audio() {
            let sink = Sink::start(&self.shared);
            self.device = test_sink_name(self.shared.sim_changes.load(Ordering::Relaxed));
            self.host = String::new();
            self.buffer = None;
            self.buffer_range = None;
            self.out_channels = SINK_CHANNELS;
            self.out_rate = sink.rate;
            self.sink = Some(sink);
            self.error = None;
        } else {
            match open_stream(&self.shared, &self.wanted) {
                Ok(o) => {
                    self.shared.follow_default.store(o.follows_default, Ordering::Relaxed);
                    self.stream = Some(o.stream);
                    self.device = o.device;
                    self.host = o.host;
                    self.buffer = o.buffer;
                    self.buffer_range = o.range;
                    self.out_channels = o.channels;
                    self.out_rate = o.rate;
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
        }
        if self.has_output() {
            let rack_config = self.rack_config.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(config) = rack_config
                && let Err(e) = park_rack(&self.shared, &config, self.out_channels, self.out_rate)
            {
                log::warn!(target: "wavcraft", "Effects Rack: {e}");
                self.error = Some(format!("Effects Rack: {e}"));
            }
            self.shared.device_rate.store(self.out_rate, Ordering::Release);
            let sounds = ClickSounds { accent: click_sound(self.out_rate, true), normal: click_sound(self.out_rate, false) };
            let old = self.shared.clicks.lock().unwrap_or_else(|e| e.into_inner()).replace(sounds);
            drop(old);
            let _ = self.commands.send(Command::Rebuild);
        }
    }

    /// Mute or unmute: while muted nothing starts, and a running play stops (a take is being recorded).
    pub fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Relaxed);
        if muted {
            self.stop();
        }
    }

    pub fn is_muted(&self) -> bool {
        self.shared.muted.load(Ordering::Relaxed)
    }

    /// Hear `ring` (input at `rate` Hz) through the output (C025), or stop hearing it with `None`.
    /// Refused, with the reason, when there is no working output or its rate differs from the
    /// input's (no resampling here); the recording itself is not affected.
    pub fn set_monitor(&mut self, ring: Option<(Arc<MonitorRing>, u32)>) -> Result<(), String> {
        let Some((ring, rate)) = ring else {
            if let Ok(mut slot) = self.shared.monitor.lock() {
                *slot = None;
            }
            return Ok(());
        };
        if !self.has_output() || self.failed() {
            self.reopen();
        }
        if !self.has_output() {
            return Err(format!("input monitoring needs an output device: {}", self.error.as_deref().unwrap_or("none")));
        }
        let out = self.shared.device_rate.load(Ordering::Relaxed);
        if out != rate {
            return Err(format!("input monitoring needs the input and output at the same rate (input {rate} Hz, output {out} Hz)"));
        }
        if let Ok(mut slot) = self.shared.monitor.lock() {
            *slot = Some(ring);
        }
        Ok(())
    }

    /// Whether an output (a device or the silent test sink) is moving the position.
    pub fn has_output(&self) -> bool {
        self.stream.is_some() || self.sink.is_some()
    }

    /// Use conversion quality `quality` from now on (the resampler is rebuilt off the audio thread).
    pub fn set_quality(&self, quality: Quality) {
        self.shared.quality.store(quality_code(quality), Ordering::Relaxed);
        let _ = self.commands.send(Command::Rebuild);
    }

    /// Whether a monitor ring (a recording's input or an effect preview) is set (tests).
    #[cfg(test)]
    pub fn has_monitor(&self) -> bool {
        self.shared.monitor.lock().is_ok_and(|slot| slot.is_some())
    }

    /// The output device's sample rate in Hz (0 when no output is open).
    pub fn device_rate(&self) -> u32 {
        self.out_rate
    }

    /// The conversion state, for the status bar and the control channel's `PLAYBACK`.
    pub fn info(&self) -> PlaybackInfo {
        let doc_rate = self.shared.rate.load(Ordering::Acquire);
        PlaybackInfo {
            device_rate: self.out_rate,
            doc_rate,
            resampling: self.has_output() && doc_rate != 0 && doc_rate != self.out_rate,
            quality: self.shared.quality(),
            playing: self.is_playing(),
            position: self.position(),
            underruns: self.underruns(),
            test_sink: self.sink.is_some(),
        }
    }

    /// Set the Effects Rack the player runs on what it plays (f31). An inactive rack (power off,
    /// nothing switched on) is removed. The swap into the audio callback is lock-free; calling
    /// this while playing is fine. Takes effect for the next audio buffer.
    /// The settings are kept for the next device reopen only once the rack built from them is
    /// parked, so a rejected configuration is not retried (and re-errors) on every reopen.
    pub fn set_rack(&self, config: &RackConfig) -> Result<(), String> {
        park_rack(&self.shared, config, self.out_channels, self.out_rate)?;
        *self.rack_config.lock().map_err(|e| format!("could not store Effects Rack settings: {e}"))? = Some(config.clone());
        Ok(())
    }

    /// Whether the output stream has reported an error since it was opened.
    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }

    /// How many errors the audio output stream's error callback has reported since start-up.
    pub fn stream_errors(&self) -> u64 {
        self.shared.stream_errors.load(Ordering::Relaxed)
    }

    /// Set the metronome and the document's tempo it follows. Takes effect at once, also while playing.
    pub fn set_metronome(&self, metronome: Metronome, tempo: Tempo) {
        *self.metronome.lock().unwrap_or_else(|e| e.into_inner()) = metronome;
        let s = &self.shared;
        s.metro_on.store(metronome.on, Ordering::Relaxed);
        s.metro_volume.store(metronome.volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        s.metro_numerator.store(tempo.numerator, Ordering::Relaxed);
        s.metro_beat_secs.store(tempo.beat_seconds().to_bits(), Ordering::Relaxed);
    }

    pub fn metronome(&self) -> Metronome {
        *self.metronome.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Count-in frames (file frames) before a Play: 0 unless the metronome is on with bars of count-in.
    fn count_in_frames(&self) -> f64 {
        let m = self.metronome();
        let rate = self.shared.rate.load(Ordering::Acquire);
        if !m.on || m.count_in_bars == 0 || rate == 0 {
            return 0.0;
        }
        let beat = f64::from_bits(self.shared.metro_beat_secs.load(Ordering::Relaxed)) * f64::from(rate);
        let numerator = f64::from(self.shared.metro_numerator.load(Ordering::Relaxed).max(1));
        f64::from(m.count_in_bars) * numerator * beat
    }

    /// The frames (file frames, from `from`) where the metronome's clicks start, on the grid the mixer
    /// uses (at most two minutes). The control channel's check, which needs no sound device.
    pub fn render_clicks(&self, from: usize, to: usize) -> Vec<usize> {
        let rate = self.shared.rate.load(Ordering::Acquire);
        let beat = f64::from_bits(self.shared.metro_beat_secs.load(Ordering::Relaxed)) * f64::from(rate);
        let to = to.min(from + 120 * rate as usize);
        if !self.shared.metro_on.load(Ordering::Relaxed) || rate == 0 || beat <= 0.0 || to <= from {
            return Vec::new();
        }
        let mut n = (from as f64 / beat).ceil() as u64;
        let mut onsets = Vec::new();
        loop {
            let at = (n as f64 * beat).round();
            if at >= to as f64 {
                break;
            }
            onsets.push(at as usize);
            n += 1;
        }
        onsets
    }

    /// Follow the system: reopen the output when the default device changed (while the output
    /// follows the default) or when the stream failed during a play, keeping the place. Called
    /// every frame by the app. Returns whether it reopened. While muted (a take is being recorded)
    /// it does nothing: the change is kept, and the output reopens after the take.
    pub fn maintain(&mut self) -> bool {
        if self.is_muted() {
            return false;
        }
        let changed = self.shared.device_changed.load(Ordering::Acquire);
        let failed_while_playing = self.failed() && self.is_playing();
        if !changed && !failed_while_playing {
            return false;
        }
        if failed_while_playing {
            let errors = self.stream_errors();
            log::warn!(target: "wavcraft", "audio output stream reported {errors} error(s); reopening");
        }
        self.reopen();
        self.reopens.fetch_add(1, Ordering::Relaxed);
        if self.has_output() {
            log::info!(target: "wavcraft", "audio output reopened on {:?}", self.device);
        } else {
            log::warn!(target: "wavcraft", "audio output lost; playback stops");
            self.shared.halt();
        }
        true
    }

    /// How many times `maintain` has reopened the output since start-up.
    pub fn reopens(&self) -> u32 {
        self.reopens.load(Ordering::Relaxed)
    }

    /// Simulate the system's default output device changing (the control channel's
    /// `DEVICE_CHANGED`): the next `maintain` reopens the output.
    pub fn simulate_device_change(&self) {
        if no_audio() {
            // Counted before the flag is set, so the reopen that follows reads the new count.
            self.shared.sim_changes.fetch_add(1, Ordering::Relaxed);
        }
        self.shared.device_changed.store(true, Ordering::Release);
    }
}

/// What [`Player::info`] reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaybackInfo {
    pub device_rate: u32,
    pub doc_rate: u32,
    /// The document's rate is not the device's, so the sinc resampler is converting.
    pub resampling: bool,
    pub quality: Quality,
    pub playing: bool,
    pub position: usize,
    pub underruns: u64,
    pub test_sink: bool,
}

#[cfg(test)]
mod callback_tests;

#[cfg(test)]
mod render_tests;

#[cfg(test)]
mod transport_tests;

#[cfg(test)]
#[path = "../f48_device_change_tests.rs"]
mod f48_device_change_tests;

#[cfg(test)]
#[path = "../j2_no_output_tests.rs"]
mod j2_no_output_tests;
