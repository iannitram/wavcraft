//! Output stream lifecycle: opening, reopening, muting, input monitoring, and default-device
//! maintenance.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use wavcraft_core::chanmap::ChannelMap;
use wavcraft_core::metronome::click_sound;
use wavcraft_core::record::MonitorRing;
use wavcraft_core::resample::Quality;

use super::Player;
use super::callback::park_rack;
use super::devices::{OutputChoice, SINK_CHANNELS, Sink, no_audio, open_stream, test_sink_name, watch_default_device};
use super::read_ahead::read_ahead;
use super::state::{ClickSounds, Command, Metronome, Shared, quality_code};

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

    /// (Re)open the wanted output device, replacing any stream there was.
    pub(super) fn reopen(&mut self) {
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

    /// Whether a monitor ring (a recording's input or an effect preview) is set (tests).
    #[cfg(test)]
    pub fn has_monitor(&self) -> bool {
        self.shared.monitor.lock().is_ok_and(|slot| slot.is_some())
    }

    /// The output device's sample rate in Hz (0 when no output is open).
    pub fn device_rate(&self) -> u32 {
        self.out_rate
    }

    /// Whether the output stream has reported an error since it was opened.
    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }

    /// How many errors the audio output stream's error callback has reported since start-up.
    pub fn stream_errors(&self) -> u64 {
        self.shared.stream_errors.load(Ordering::Relaxed)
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
