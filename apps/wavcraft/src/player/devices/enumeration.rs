//! Audio host and device enumeration, naming, and selection.

use cpal::traits::{DeviceTrait, HostTrait};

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

/// The names of the output and input devices the system offers, for the Audio Hardware page.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Devices {
    pub output: Vec<String>,
    pub input: Vec<String>,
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
pub(super) fn host_for(wanted: Option<&str>) -> cpal::Host {
    if let Some(w) = wanted {
        match cpal::available_hosts().into_iter().find(|h| h.name() == w).map(cpal::host_from_id) {
            Some(Ok(host)) => return host,
            _ => log::warn!("audio host {w:?} is not available; using the system default"),
        }
    }
    cpal::default_host()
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
