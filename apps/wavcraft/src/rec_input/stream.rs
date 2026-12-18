//! Real-time `cpal` input stream construction and non-blocking audio/error callbacks.

use std::sync::Arc;

use cpal::traits::DeviceTrait;
use wavcraft_core::record::{ChannelPick, Ring};

use super::Lost;

/// Build an input stream for `sample_format`, converting samples to `f32` in stack chunks.
pub(super) fn build_for_format(
    device: &cpal::Device,
    sample_format: cpal::SampleFormat,
    config: &cpal::StreamConfig,
    ring: &Arc<Ring>,
    pick: ChannelPick,
    lost: &Arc<Lost>,
) -> Result<cpal::Stream, String> {
    match sample_format {
        cpal::SampleFormat::F32 => build::<f32>(device, config, ring, pick, lost),
        cpal::SampleFormat::I16 => build::<i16>(device, config, ring, pick, lost),
        cpal::SampleFormat::U16 => build::<u16>(device, config, ring, pick, lost),
        cpal::SampleFormat::I32 => build::<i32>(device, config, ring, pick, lost),
        other => Err(format!("unsupported input sample format {other:?}")),
    }
}

fn build<T>(device: &cpal::Device, config: &cpal::StreamConfig, ring: &Arc<Ring>, pick: ChannelPick, lost: &Arc<Lost>) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    let ring = Arc::clone(ring);
    let lost = Arc::clone(lost);
    let dev = usize::from(config.channels.max(1));
    // Whole device frames per pass, so a pass fits the stack buffers (which hold 2048 samples).
    let step = (2048 / dev).max(1) * dev;
    device
        .build_input_stream(
            *config,
            move |data: &[T], info: &cpal::InputCallbackInfo| {
                // Capture to callback is the delay the driver reports for this buffer (C010).
                let ts = info.timestamp();
                if let Some(d) = ts.callback.checked_duration_since(ts.capture) {
                    ring.set_reported_latency_us(d.as_micros().min(u128::from(u64::MAX)) as u64);
                }
                let mut conv = [0.0f32; 2048];
                let mut out = [0.0f32; 2048];
                for part in data.chunks(step) {
                    for (c, s) in conv.iter_mut().zip(part) {
                        *c = cpal::Sample::to_sample::<f32>(*s);
                    }
                    // Only the chosen inputs (f77), in take order.
                    let frames = pick.gather(&conv[..part.len()], dev, &mut out);
                    ring.push(&out[..frames * pick.indices().len()]);
                }
            },
            move |err: cpal::Error| {
                log::warn!(target: "wavcraft", "audio input: {err}");
                // A stream on a named device reports DeviceNotAvailable when it is unplugged; a
                // glitch (Xrun) does not end the take.
                let why = match err.kind() {
                    cpal::ErrorKind::DeviceNotAvailable => "input device unplugged",
                    cpal::ErrorKind::StreamInvalidated => "input device stopped",
                    _ => return,
                };
                let _ = lost.set(why);
            },
            None,
        )
        .map_err(|e| e.to_string())
}
