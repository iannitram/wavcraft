//! Input monitoring mix and output level metering for the audio callback.

use cpal::Sample as _;

use super::super::state::Shared;

/// Record peaks and energy from the first two device channels into `shared.levels` (a mono device
/// feeds both meters). Ignores incomplete trailing frames and returns early when `channels == 0`.
pub(in crate::player) fn record_output_levels<T: cpal::Sample + cpal::FromSample<f32>>(shared: &Shared, out: &[T], channels: usize)
where
    f32: cpal::FromSample<T>,
{
    if channels == 0 {
        return;
    }
    let mut peak = [0.0f32; 2];
    let mut sum = [0.0f64; 2];
    let mut frames = 0u32;
    for frame in out.chunks_exact(channels) {
        let left = f32::from_sample(frame[0]);
        let right = if channels > 1 { f32::from_sample(frame[1]) } else { left };
        peak[0] = peak[0].max(left.abs());
        peak[1] = peak[1].max(right.abs());
        sum[0] += f64::from(left) * f64::from(left);
        sum[1] += f64::from(right) * f64::from(right);
        frames = frames.saturating_add(1);
    }
    shared.levels.record(0, peak[0]);
    shared.levels.record(1, peak[1]);
    shared.levels.record_energy(0, sum[0] as f32, frames);
    shared.levels.record_energy(1, sum[1] as f32, frames);
}

/// What output channel `c` of `out_channels` hears of one input frame: a mono input on every
/// output channel, otherwise channel for channel (a one-channel output gets the average).
pub(in crate::player) fn monitor_sample(input: &[f32], c: usize, out_channels: usize) -> f32 {
    match input.len() {
        0 => 0.0,
        1 => input[0],
        n if out_channels == 1 => input.iter().sum::<f32>() / n as f32,
        _ => input.get(c).copied().unwrap_or(0.0),
    }
}

/// Add the monitored input (C025) to `out`, which already holds the file's playback. Takes the
/// frames the ring has; the rest of the buffer hears silence from it. Never blocks, stack space only.
pub(super) fn mix_monitor<T: cpal::Sample + cpal::FromSample<f32>>(shared: &Shared, out: &mut [T], channels: usize)
where
    f32: cpal::FromSample<T>,
{
    let Ok(guard) = shared.monitor.try_lock() else { return };
    let Some(ring) = guard.as_ref() else { return };
    let in_ch = ring.channels();
    let mut tmp = [0.0f32; 2048];
    if in_ch == 0 || in_ch > tmp.len() || channels == 0 {
        return;
    }
    let per_chunk = (tmp.len() / in_ch).max(1);
    for chunk in out.chunks_mut(per_chunk * channels) {
        let frames = chunk.len() / channels;
        let got = ring.pop_into(&mut tmp[..frames * in_ch]);
        for (f, frame) in chunk.chunks_mut(channels).take(got).enumerate() {
            let input = &tmp[f * in_ch..(f + 1) * in_ch];
            for (c, sample) in frame.iter_mut().enumerate() {
                let mixed = cpal::Sample::to_sample::<f32>(*sample) + monitor_sample(input, c, channels);
                *sample = T::from_sample(mixed.clamp(-1.0, 1.0));
            }
        }
    }
}
