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

/// The stream configuration for `want` among a device's `ranges`, else its `default` one. When
/// specific inputs are chosen (`want.inputs != 0`), the device must support them at `want.rate`.
pub(super) fn select(
    ranges: &[SupportedStreamConfigRange],
    default: impl FnOnce() -> Result<SupportedStreamConfig, String>,
    name: &str,
    want: RecFormat,
) -> Result<SupportedStreamConfig, String> {
    let chosen = want.inputs != 0;
    let need = want.pick().needs_device_channels() as u16;
    let ranges = || ranges.iter().copied();
    match choose(ranges(), |c| if chosen { c >= need } else { c == want.channels }, want.rate) {
        Some(c) => Ok(c),
        None if chosen => Err(format!("{name} has no {} Hz format with inputs up to {need}", want.rate)),
        None => {
            let default = default()?;
            Ok(if USABLE.contains(&default.sample_format()) {
                default
            } else {
                choose(ranges(), |c| c == default.channels(), default.sample_rate()).unwrap_or(default)
            })
        }
    }
}

/// [`select`] on `device`'s own listing.
fn select_on(device: &cpal::Device, name: &str, want: RecFormat) -> Result<SupportedStreamConfig, String> {
    let ranges: Vec<_> = device.supported_input_configs().into_iter().flatten().collect();
    let default = || device.default_input_config().map_err(|e| format!("the input device has no usable format: {e}"));
    select(&ranges, default, name, want)
}

/// The configuration the input monitor opens: the device's own default while it is usable, since
/// asking for another rate can change the hardware's (macOS). Else the default rate in a usable
/// format, else what a first take would use.
pub(super) fn monitor_select(
    ranges: &[SupportedStreamConfigRange],
    default: Result<SupportedStreamConfig, String>,
    name: &str,
) -> Result<SupportedStreamConfig, String> {
    if let Ok(d) = &default {
        if USABLE.contains(&d.sample_format()) {
            return Ok(*d);
        }
        if let Some(c) = choose(ranges.iter().copied(), |c| c == d.channels(), d.sample_rate()) {
            return Ok(c);
        }
    }
    let channels = default.as_ref().ok().map(SupportedStreamConfig::channels);
    select(ranges, || default, name, first_format(channels))
}

/// [`monitor_select`] on `device`'s own listing.
pub(crate) fn input_config(device: &cpal::Device, name: &str) -> Result<SupportedStreamConfig, String> {
    let ranges: Vec<_> = device.supported_input_configs().into_iter().flatten().collect();
    let default = device.default_input_config().map_err(|e| format!("the input device has no usable format: {e}"));
    monitor_select(&ranges, default, name)
}

/// Pick a supported stream configuration on `device` for `want` (see [`select`]) and return the
/// resulting validated [`RecFormat`].
pub(super) fn resolve(device: &cpal::Device, name: &str, want: RecFormat) -> Result<(cpal::SupportedStreamConfig, RecFormat), String> {
    let supported = select_on(device, name, want)?;
    let fmt = if want.inputs != 0 {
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
