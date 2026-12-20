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
mod config;
mod devices;
mod metronome;
mod output;
mod read_ahead;
mod state;
mod transport;

use std::sync::atomic::AtomicU32;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

#[cfg(test)]
use wavcraft_core::DocState;
#[cfg(test)]
use wavcraft_core::chanmap::ChannelMap;
#[cfg(test)]
use wavcraft_core::doc::span::EditSpan;
use wavcraft_core::rack::RackConfig;
use wavcraft_core::resample::Quality;
use wavcraft_core::transport::Plan;

use devices::Sink;
#[cfg(test)]
use devices::test_sink_name;
use state::{Command, Shared};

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
