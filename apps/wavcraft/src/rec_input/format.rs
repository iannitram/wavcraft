//! Recording input format negotiation, default channel queries, and monitoring queue sizing.

use cpal::traits::DeviceTrait;
use wavcraft_core::record::RecFormat;

/// Pick a supported stream configuration on `device` for `want` and return the resulting
/// validated [`RecFormat`]. When specific inputs are chosen (`want.inputs != 0`), the device must
/// support them at `want.rate`; otherwise the device's default config is used as a fallback.
pub(super) fn resolve(device: &cpal::Device, name: &str, want: RecFormat) -> Result<(cpal::SupportedStreamConfig, RecFormat), String> {
    let chosen = want.inputs != 0;
    let need = want.pick().needs_device_channels() as u16;
    let wanted = device.supported_input_configs().ok().and_then(|mut it| {
        it.find(|c| {
            (if chosen { c.channels() >= need } else { c.channels() == want.channels })
                && (c.min_sample_rate()..=c.max_sample_rate()).contains(&want.rate)
        })
        .map(|c| c.with_sample_rate(want.rate))
    });
    let supported = match wanted {
        Some(c) => c,
        None if chosen => return Err(format!("{name} has no {} Hz format with inputs up to {need}", want.rate)),
        None => device.default_input_config().map_err(|e| format!("the input device has no usable format: {e}"))?,
    };
    let fmt = if chosen {
        RecFormat { rate: supported.sample_rate(), ..want }.validate()?
    } else {
        RecFormat { rate: supported.sample_rate(), channels: supported.channels(), bits: want.bits, inputs: 0 }.validate()?
    };
    Ok((supported, fmt))
}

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
