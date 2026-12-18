//! Output device enumeration, selection, default-device watcher, cpal stream opening and silent test sink.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use wavcraft_core::chanmap::choose_buffer;
use wavcraft_core::rack::RackProcessor;

use super::callback::device_callback;
use super::state::Shared;

/// What the preferences ask of the output: the device, the audio host and the buffer size.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct OutputChoice {
    /// The device's name (`None`: the host's default).
    pub device: Option<String>,
    /// The audio host's name (`None`: the system's default).
    pub host: Option<String>,
    /// The buffer size in frames (`None`: the device's default).
    pub buffer: Option<u32>,
}

/// The name a device is listed and saved under. cpal 0.18 dropped `Device::name()`; its
/// `description().name()` is the same human-readable name, so a saved choice still matches.
pub(crate) fn device_name(device: &cpal::Device) -> Option<String> {
    device.description().ok().map(|d| d.name().to_string())
}

/// The audio hosts this build offers (more than one on Windows with ASIO compiled in, or Linux
/// with JACK; one elsewhere).
pub fn host_names() -> Vec<String> {
    cpal::available_hosts().iter().map(|h| h.name().to_string()).collect()
}

/// The host named `wanted`, or the system default (with a warning when the name is not there).
fn host_for(wanted: Option<&str>) -> cpal::Host {
    if let Some(w) = wanted {
        match cpal::available_hosts().into_iter().find(|h| h.name() == w).map(cpal::host_from_id) {
            Some(Ok(host)) => return host,
            _ => log::warn!("audio host {w:?} is not available; using the system default"),
        }
    }
    cpal::default_host()
}

/// The name of the system's default output device, if there is one.
fn default_device_name() -> Option<String> {
    cpal::default_host().default_output_device().and_then(|d| device_name(&d))
}

/// Look at the system's default output device once a second and flag a change to the player (which
/// reopens the output when it follows the default). Ends when the player is dropped.
pub(super) fn watch_default_device(shared: &Arc<Shared>) {
    let weak: Weak<Shared> = Arc::downgrade(shared);
    let spawned = std::thread::Builder::new().name("wavcraft-device-watch".to_string()).spawn(move || {
        let mut last = default_device_name();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let Some(shared) = weak.upgrade() else { break };
            let now = default_device_name();
            if now != last {
                last = now;
                if shared.follow_default.load(Ordering::Relaxed) {
                    shared.device_changed.store(true, Ordering::Release);
                }
            }
        }
    });
    if let Err(e) = spawned {
        log::warn!(target: "wavcraft", "could not start the default-device watcher: {e}");
    }
}

/// True under `WAVCRAFT_NO_AUDIO=1`: no sound card, a silent real-time sink instead.
pub(super) fn no_audio() -> bool {
    std::env::var("WAVCRAFT_NO_AUDIO").is_ok_and(|v| !matches!(v.trim(), "" | "0" | "false"))
}

/// The name of the silent test sink after `changes` simulated device changes: the first open is
/// "test sink (no audio)", and each change after it adds its count (f48, #997).
pub(super) fn test_sink_name(changes: u32) -> String {
    match changes {
        0 => "test sink (no audio)".to_string(),
        n => format!("test sink (no audio) {n}"),
    }
}

pub(super) const SINK_CHANNELS: usize = 2;
/// Frames the sink asks the callback for at a time (10 ms at 48 kHz).
pub(super) const SINK_BUFFER: usize = 480;

/// A thread that plays the part of the audio device: it runs the same callback at real-time speed
/// into nowhere. The rate is 48 kHz unless `WAVCRAFT_NO_AUDIO_RATE` says otherwise.
pub(super) struct Sink {
    pub(super) rate: u32,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Sink {
    pub(super) fn start(shared: &Arc<Shared>) -> Sink {
        let rate = std::env::var("WAVCRAFT_NO_AUDIO_RATE")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .filter(|r| (8_000..=768_000).contains(r))
            .unwrap_or(48_000);
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, shared) = (Arc::clone(&stop), Arc::clone(shared));
        let thread = std::thread::Builder::new()
            .name("wavcraft-test-sink".to_string())
            .spawn(move || {
                let mut rack: Option<Box<RackProcessor>> = None;
                let mut out = vec![0.0f32; SINK_BUFFER * SINK_CHANNELS];
                let period = Duration::from_secs_f64(SINK_BUFFER as f64 / f64::from(rate));
                let mut next = Instant::now();
                while !flag.load(Ordering::Relaxed) {
                    device_callback(&shared, &mut out, SINK_CHANNELS, f64::from(rate), &mut rack);
                    next += period;
                    let now = Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    } else {
                        next = now;
                    }
                }
            })
            .ok();
        Sink { rate, stop, thread }
    }
}

impl Drop for Sink {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The names of the output and input devices the system offers, for the Audio Hardware page.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Devices {
    pub output: Vec<String>,
    pub input: Vec<String>,
}

/// List the devices on a worker thread (the system can block for seconds while it asks each
/// device whether it does output; one stuck device must not freeze the window). The answer comes
/// through the receiver: the output and input devices, or, if that takes too long, every device
/// the system names under both headings.
pub fn list_devices_in_background(host: Option<String>) -> std::sync::mpsc::Receiver<Devices> {
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().name("audio devices".into()).spawn(move || {
        let (probe_tx, probe_rx) = std::sync::mpsc::channel();
        let probe_host = host.clone();
        let _ = std::thread::Builder::new().name("audio device probe".into()).spawn(move || {
            let host = host_for(probe_host.as_deref());
            let names = |devices: Vec<cpal::Device>| -> Vec<String> { devices.iter().filter_map(device_name).collect() };
            let _ = probe_tx.send(Devices {
                output: names(host.output_devices().map(Iterator::collect).unwrap_or_default()),
                input: names(host.input_devices().map(Iterator::collect).unwrap_or_default()),
            });
        });
        let devices = probe_rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap_or_else(|_| {
            log::warn!("the audio system is slow to list output and input devices; listing every device under both");
            let all: Vec<String> = host_for(host.as_deref()).devices().map(|d| d.filter_map(|d| device_name(&d)).collect()).unwrap_or_default();
            Devices { output: all.clone(), input: all }
        });
        let _ = tx.send(devices);
    });
    rx
}

/// [`list_devices_in_background`], waited for (the control channel's `DEVICES`).
pub fn list_devices(host: Option<String>) -> Devices {
    list_devices_in_background(host).recv_timeout(std::time::Duration::from_secs(10)).unwrap_or_default()
}

/// The names of every device the host knows (no device is asked whether it does output, which
/// can block; none is opened), on a worker thread. This keys the audio hardware profile.
pub fn list_device_names_in_background(host: Option<String>) -> std::sync::mpsc::Receiver<Vec<String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().name("audio device names".into()).spawn(move || {
        let host = host_for(host.as_deref());
        let names: Vec<String> = host.devices().map(|d| d.filter_map(|d| device_name(&d)).collect()).unwrap_or_default();
        let _ = tx.send(names);
    });
    rx
}

/// Which of `available` to open for the wanted name: its position, or `None` (take the system
/// default) when nothing was asked for or the name isn't there (the device was unplugged).
pub(crate) fn pick(wanted: Option<&str>, available: &[String]) -> Option<usize> {
    let wanted = wanted?;
    available.iter().position(|n| n == wanted)
}

/// An opened output stream and what it turned out to be.
pub(super) struct Opened {
    pub(super) stream: cpal::Stream,
    pub(super) device: String,
    pub(super) host: String,
    pub(super) buffer: Option<u32>,
    pub(super) range: Option<(u32, u32)>,
    pub(super) channels: usize,
    pub(super) rate: u32,
    /// No device was named, or the one named is not there: the system's default is in use.
    pub(super) follows_default: bool,
}

pub(super) fn open_stream(shared: &Arc<Shared>, wanted: &OutputChoice) -> Result<Opened, String> {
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
            move |_err| {
                // The play is kept: `maintain` reopens the output and it goes on (f48).
                // Never log or allocate on the audio error callback.
                on_error.stream_errors.fetch_add(1, Ordering::Relaxed);
                on_error.failed.store(true, Ordering::Relaxed);
            },
            None,
        )
        .map_err(|e| e.to_string())
}
