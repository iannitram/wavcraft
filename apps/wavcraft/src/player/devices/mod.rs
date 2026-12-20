//! Output device enumeration, selection, default-device watcher, cpal stream opening and silent test sink.

mod enumeration;
mod sink;
mod stream;
mod watch;

pub use enumeration::{Devices, OutputChoice, host_names, list_device_names_in_background, list_devices, list_devices_in_background};
pub(crate) use enumeration::{device_name, pick};
#[cfg(test)]
pub(super) use sink::SINK_BUFFER;
pub(super) use sink::{SINK_CHANNELS, Sink, no_audio, test_sink_name};
pub(super) use stream::open_stream;
pub(super) use watch::watch_default_device;
