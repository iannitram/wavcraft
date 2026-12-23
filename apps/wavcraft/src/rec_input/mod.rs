//! The real input device for recording: the input device the preferences name (`input_device`),
//! else the system default, opened for a take.
//!
//! The callback converts to `f32` in small stack chunks and calls `Ring::push`; it never blocks,
//! locks or allocates. The stream is built here but not started: the caller starts the writer
//! first, then calls `play()`.

mod format;
mod stream;
#[cfg(test)]
mod unit_tests;

use std::sync::{Arc, OnceLock};

use wavcraft_core::record::{MonitorRing, RecFormat, Ring};

pub(crate) use format::input_config;
pub use format::{default_channels, first_format, monitor_frames};

/// Why the input stopped delivering audio. The stream's error callback only stores it here
/// (once), so it never waits; the take checks it once a frame.
pub type Lost = OnceLock<&'static str>;

pub struct Opened {
    pub stream: cpal::Stream,
    pub ring: Arc<Ring>,
    /// What the device actually gives: the request when the device can do it, else its default.
    pub fmt: RecFormat,
    pub device: String,
    /// The software monitoring queue, when asked for (C025).
    pub monitor: Option<Arc<MonitorRing>>,
    /// Set when the device is unplugged or the stream is invalidated.
    pub lost: Arc<Lost>,
}

/// Open the input named `wanted` (else the system default) for `want`. When the device can't do
/// that rate and channel count, its own default is used instead (the dialog's choice is a request,
/// not a promise). A choice of particular inputs (C034, f77) is not bent: the device must have
/// them, or it is refused.
pub fn open(want: RecFormat, monitor: bool, wanted: Option<&str>) -> Result<Opened, String> {
    let device = crate::input_monitor::find_input(&cpal::default_host(), wanted).ok_or("no audio input device")?;
    let name = crate::player::device_name(&device).unwrap_or_else(|| "input".to_string());
    let (supported, fmt) = format::resolve(&device, &name, want)?;
    let sample_format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let monitor = monitor.then(|| MonitorRing::new(monitor_frames(fmt.rate), fmt.channels));
    let ring = Ring::with_monitor(fmt.rate as usize * 4, fmt.channels, monitor.clone());
    let pick = fmt.pick();
    let lost = Arc::new(Lost::new());
    let stream = stream::build_for_format(&device, sample_format, &config, &ring, pick, &lost)?;
    Ok(Opened { stream, ring, fmt, device: name, monitor, lost })
}
