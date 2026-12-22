//! Opening and building a cpal output stream for the chosen host, device, and buffer size.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use wavcraft_core::chanmap::choose_buffer;
use wavcraft_core::rack::RackProcessor;

use super::super::callback::device_callback;
use super::super::state::Shared;
use super::enumeration::{OutputChoice, device_name, host_for, pick};

/// An opened output stream and what it turned out to be.
pub(in super::super) struct Opened {
    pub(in super::super) stream: cpal::Stream,
    pub(in super::super) device: String,
    pub(in super::super) host: String,
    pub(in super::super) buffer: Option<u32>,
    pub(in super::super) range: Option<(u32, u32)>,
    pub(in super::super) channels: usize,
    pub(in super::super) rate: u32,
    /// No device was named, or the one named is not there: the system's default is in use.
    pub(in super::super) follows_default: bool,
}

pub(in super::super) fn open_stream(shared: &Arc<Shared>, wanted: &OutputChoice) -> Result<Opened, String> {
    let host = host_for(wanted.host.as_deref());
    let host_name = host.id().name().to_string();
    let chosen = wanted.device.as_deref().and_then(|w| {
        // Not `output_devices()`: that asks every device about output, which can block.
        let devices: Vec<cpal::Device> = host.devices().ok()?.collect();
        let names: Vec<String> = devices.iter().map(|d| device_name(d).unwrap_or_default()).collect();
        let found = pick(Some(w), &names).and_then(|i| devices.into_iter().nth(i));
        if found.is_none() {
            log::warn!("audio output {w:?} is not available; using the system default");
        }
        found
    });
    let follows_default = chosen.is_none();
    let device = match chosen {
        Some(d) => d,
        None => host.default_output_device().ok_or("no audio output device")?,
    };
    let name = device_name(&device).unwrap_or_else(|| "output".to_string());
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let range = match supported.buffer_size() {
        // cpal 0.18 reports a software stack (WASAPI shared mode) as one size, its period (min ==
        // max). 0.16 said "anything" (0..=u32::MAX) there, and a larger Fixed size is still honoured
        // as a buffer duration, so keep the old range or a chosen buffer would be clamped to the period.
        cpal::SupportedBufferSize::Range { min, max } if min == max => Some((0, u32::MAX)),
        cpal::SupportedBufferSize::Range { min, max } => Some((*min, *max)),
        cpal::SupportedBufferSize::Unknown => None,
    };
    let format = supported.sample_format();
    let mut config: cpal::StreamConfig = supported.into();
    let channels = usize::from(config.channels).max(1);
    let rate = config.sample_rate.max(1);
    let build_with = |config: &cpal::StreamConfig| match format {
        cpal::SampleFormat::F32 => build::<f32>(&device, config, shared),
        cpal::SampleFormat::I16 => build::<i16>(&device, config, shared),
        cpal::SampleFormat::U16 => build::<u16>(&device, config, shared),
        cpal::SampleFormat::I32 => build::<i32>(&device, config, shared),
        other => Err(format!("unsupported output sample format {other:?}")),
    };
    let mut buffer = choose_buffer(wanted.buffer, range);
    if let (Some(asked), Some(got)) = (wanted.buffer, buffer)
        && asked != got
    {
        log::warn!("buffer size {asked} is outside what {name:?} supports; using {got}");
    }
    if let Some(n) = buffer {
        config.buffer_size = cpal::BufferSize::Fixed(n);
    }
    let stream = match build_with(&config) {
        Ok(s) => s,
        Err(e) if buffer.is_some() => {
            log::warn!("{name:?} refused a buffer of {buffer:?} frames ({e}); using its default");
            config.buffer_size = cpal::BufferSize::Default;
            buffer = None;
            build_with(&config)?
        }
        Err(e) => return Err(e),
    };
    stream.play().map_err(|e| e.to_string())?;
    log::info!("audio output: host {host_name}, device {name:?}, {channels} channels, buffer {buffer:?}");
    Ok(Opened { stream, device: name, host: host_name, buffer, range, channels, rate, follows_default })
}

/// Build a cpal output stream for `device` and `config` with non-blocking audio and error
/// callbacks (neither callback logs or allocates).
fn build<T>(device: &cpal::Device, config: &cpal::StreamConfig, shared: &Arc<Shared>) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
    f32: cpal::FromSample<T>,
{
    let on_error = Arc::clone(shared);
    let shared = Arc::clone(shared);
    let channels = usize::from(config.channels).max(1);
    let device_rate = f64::from(config.sample_rate.max(1));
    let mut rack: Option<Box<RackProcessor>> = None;
    device
        .build_output_stream(
            *config,
            move |out: &mut [T], _: &cpal::OutputCallbackInfo| device_callback(&shared, out, channels, device_rate, &mut rack),
            move |err: cpal::Error| note_error(&on_error, err.kind()),
            None,
        )
        .map_err(|e| e.to_string())
}

/// Count a stream error, and mark the output failed when the stream is gone: the play is kept,
/// `maintain` reopens the output and it goes on (f48). A glitch (xrun), a refused real-time
/// priority or a followed reroute leaves the stream running. Any other kind counts as gone, since
/// some backends end their stream thread after it.
/// Runs on the audio error callback: never logs or allocates.
fn note_error(shared: &Shared, kind: cpal::ErrorKind) {
    shared.stream_errors.fetch_add(1, Ordering::Relaxed);
    if !matches!(kind, cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied | cpal::ErrorKind::DeviceChanged) {
        shared.failed.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use cpal::ErrorKind;

    use super::*;

    #[test]
    fn only_a_lost_stream_marks_the_output_failed() {
        let shared = Shared::new();
        for kind in [ErrorKind::Xrun, ErrorKind::RealtimeDenied, ErrorKind::DeviceChanged] {
            note_error(&shared, kind);
            assert!(!shared.failed.load(Ordering::Relaxed), "{kind:?} keeps the stream");
        }
        assert_eq!(shared.stream_errors.load(Ordering::Relaxed), 3);
        for kind in [ErrorKind::DeviceNotAvailable, ErrorKind::StreamInvalidated, ErrorKind::BackendError] {
            let shared = Shared::new();
            note_error(&shared, kind);
            assert!(shared.failed.load(Ordering::Relaxed), "{kind:?} reopens");
        }
    }
}
