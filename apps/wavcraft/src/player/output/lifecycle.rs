//! Output device selection, stream reopening, default-device maintenance, and change simulation.

use std::sync::atomic::Ordering;

use wavcraft_core::metronome::click_sound;

use crate::player::Player;
use crate::player::callback::park_rack;
use crate::player::devices::{OutputChoice, SINK_CHANNELS, Sink, no_audio, open_stream, test_sink_name};
use crate::player::state::{ClickSounds, Command};

impl Player {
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
    pub(in crate::player) fn reopen(&mut self) {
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
