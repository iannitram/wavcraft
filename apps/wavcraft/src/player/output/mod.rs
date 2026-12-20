//! Output stream lifecycle: opening, reopening, muting, input monitoring, and default-device
//! maintenance.

mod lifecycle;
mod monitor;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use wavcraft_core::chanmap::ChannelMap;
use wavcraft_core::resample::Quality;

use super::Player;
use super::devices::{OutputChoice, no_audio, watch_default_device};
use super::read_ahead::read_ahead;
use super::state::{Metronome, Shared, quality_code};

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

    /// How many times `maintain` has reopened the output since start-up.
    pub fn reopens(&self) -> u32 {
        self.reopens.load(Ordering::Relaxed)
    }
}
