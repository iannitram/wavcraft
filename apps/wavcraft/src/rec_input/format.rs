//! Recording input format negotiation, default channel queries, and monitoring queue sizing.

use cpal::traits::DeviceTrait;
use cpal::{SampleFormat, SupportedStreamConfig, SupportedStreamConfigRange};
use wavcraft_core::record::RecFormat;

/// The sample formats `stream::build_for_format` can open, best depth first.
const USABLE: [SampleFormat; 4] = [SampleFormat::F32, SampleFormat::I32, SampleFormat::I16, SampleFormat::U16];

/// The best-depth usable format at `rate` among `ranges` whose channel count `fits`; of equal
/// depths, the first listed. `None` when no listed format is usable.
pub(super) fn choose(
    ranges: impl Iterator<Item = SupportedStreamConfigRange>,
    fits: impl Fn(u16) -> bool,
    rate: u32,
) -> Option<SupportedStreamConfig> {
    ranges
        .filter(|c| fits(c.channels()) && (c.min_sample_rate()..=c.max_sample_rate()).contains(&rate))
        .filter_map(|c| USABLE.iter().position(|f| *f == c.sample_format()).map(|rank| (rank, c)))
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, c)| c.with_sample_rate(rate))
}

/// Pick a supported stream configuration on `device` for `want` and return the resulting
/// validated [`RecFormat`]. When specific inputs are chosen (`want.inputs != 0`), the device must
/// support them at `want.rate`; otherwise the device's default config is used as a fallback.
pub(super) fn resolve(device: &cpal::Device, name: &str, want: RecFormat) -> Result<(cpal::SupportedStreamConfig, RecFormat), String> {
    let chosen = want.inputs != 0;
    let need = want.pick().needs_device_channels() as u16;
    let ranges = || device.supported_input_configs().into_iter().flatten();
    let wanted = choose(ranges(), |c| if chosen { c >= need } else { c == want.channels }, want.rate);
    let supported = match wanted {
        Some(c) => c,
        None if chosen => return Err(format!("{name} has no {} Hz format with inputs up to {need}", want.rate)),
        None => {
            let default = device.default_input_config().map_err(|e| format!("the input device has no usable format: {e}"))?;
            if USABLE.contains(&default.sample_format()) {
                default
            } else {
                choose(ranges(), |c| c == default.channels(), default.sample_rate()).unwrap_or(default)
            }
        }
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
