//! Default format selection and monitor buffer sizing for recording inputs.

use cpal::traits::DeviceTrait;
use wavcraft_core::record::RecFormat;

/// The format of a take with no format chosen yet: the default rate and bits, with the channel
/// count of the microphone (kept within 1 to 8; no device means mono).
pub fn first_format(device_channels: Option<u16>) -> RecFormat {
    RecFormat { channels: device_channels.unwrap_or(1).clamp(1, 8), ..RecFormat::default() }
}

/// The channel count of the input device `wanted` names (else the system default), from its
/// default config. `None` when there is no input device or it has no usable config.
pub fn default_channels(wanted: Option<&str>) -> Option<u16> {
    let device = crate::input_monitor::find_input(&cpal::default_host(), wanted)?;
    device.default_input_config().ok().map(|c| c.channels())
}

/// The monitoring queue holds a quarter of a second: the most delay it can add.
pub fn monitor_frames(rate: u32) -> usize {
    rate as usize / 4
}
