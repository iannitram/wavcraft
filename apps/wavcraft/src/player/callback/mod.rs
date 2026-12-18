//! Real-time audio callback rendering, Effects Rack mailbox/processing, monitoring mix and level metering.

mod frame;
mod monitor;
mod rack;
mod render;

use wavcraft_core::rack::RackProcessor;

use super::state::Shared;

#[cfg(test)]
pub(super) use monitor::monitor_sample;
pub(super) use monitor::record_output_levels;
pub(super) use rack::{park_rack, run_rack, take_rack, take_rack_reset};
pub(super) use render::render;
#[cfg(test)]
pub(super) use render::render_with;

/// One device buffer: render what plays, then run the Effects Rack over it. Runs on the audio thread
/// (the cpal callback, or the test sink's stand-in for it).
pub(super) fn device_callback<T>(shared: &Shared, out: &mut [T], channels: usize, device_rate: f64, rack: &mut Option<Box<RackProcessor>>)
where
    T: cpal::Sample + cpal::FromSample<f32>,
    f32: cpal::FromSample<T>,
{
    let was_playing = render(shared, out, channels, device_rate);
    take_rack(shared, rack);
    take_rack_reset(shared, rack);
    if let (true, Some(r)) = (was_playing, rack.as_mut()) {
        run_rack(r, out, channels);
    }
    // Levels follows the Effects Rack output: what you hear, like Audition.
    record_output_levels(shared, out, channels);
}
