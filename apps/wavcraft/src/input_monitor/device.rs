//! Audio input device selection and `cpal` stream setup for the input monitor.

use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use wavcraft_core::input_meter::InputTap;

/// The input named `wanted` when it is there (the preferences' `input_device`), else the system
/// default. A name that is not there (the device was unplugged) falls back to the default with a
/// warning.
pub(crate) fn find_input(host: &cpal::Host, wanted: Option<&str>) -> Option<cpal::Device> {
    if let Some(w) = wanted {
        let devices: Vec<cpal::Device> = host.input_devices().map(Iterator::collect).unwrap_or_default();
        let names: Vec<String> = devices.iter().map(|d| crate::player::device_name(d).unwrap_or_default()).collect();
        if let Some(d) = crate::player::pick(Some(w), &names).and_then(|i| devices.into_iter().nth(i)) {
            return Some(d);
        }
        log::warn!(target: "wavcraft", "audio input {w:?} is not available; using the system default");
    }
    host.default_input_device()
}

pub(super) fn open_device(tap: &Arc<InputTap>, wanted: Option<&str>) -> Result<(cpal::Stream, String), String> {
    let host = cpal::default_host();
    let device = find_input(&host, wanted).ok_or("no audio input device")?;
    let name = crate::player::device_name(&device).unwrap_or_else(|| "input".to_string());
    // The same choice as recording: the default format may be one no stream here can open.
    let supported = crate::rec_input::input_config(&device, &name)?;
    let config: cpal::StreamConfig = supported.into();
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config, tap),
        cpal::SampleFormat::I16 => build::<i16>(&device, &config, tap),
        cpal::SampleFormat::U16 => build::<u16>(&device, &config, tap),
        cpal::SampleFormat::I32 => build::<i32>(&device, &config, tap),
        other => Err(format!("unsupported input sample format {other:?}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, name))
}

fn build<T>(device: &cpal::Device, config: &cpal::StreamConfig, tap: &Arc<InputTap>) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    let tap = Arc::clone(tap);
    let channels = usize::from(config.channels).max(1);
    device
        .build_input_stream(
            *config,
            move |data: &[T], _: &cpal::InputCallbackInfo| tap.feed(data.iter().map(|s| cpal::Sample::to_sample::<f32>(*s)), channels),
            |err| log::warn!(target: "wavcraft", "audio input: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}
