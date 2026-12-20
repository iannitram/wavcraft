//! Sine-modulated short-delay feedback flanger processing entry point.

use super::delay::{BASE_DELAY_MS, MAX_DELAY_MS, MAX_FEEDBACK, MIN_DELAY_MS, sample_at};

/// Applies a mono sine-modulated short-delay flanger.
///
/// `sample_rate` is the sample rate in Hz; an invalid or non-positive value returns the input unchanged.
/// `rate_hz` is the LFO rate, with non-finite or non-positive values disabling modulation.
/// `depth` is clamped to 0..=1 (NaN becomes zero), from the fixed 5 ms base delay toward the delay limits.
/// `feedback` is clamped to 0..=0.95 (NaN becomes zero) and is taken from the wet line.
/// `mix` is clamped to 0..=1 (NaN becomes zero), blending dry and wet output; zero returns the input exactly.
///
/// Delay is clamped to 0.1..10 ms and also to at least 1 sample, because the wet line is written after it is read:
/// a sub-sample delay would interpolate into the current slot, still its initial zero, and so scale the feedback
/// down instead of delaying it. The 1-sample floor only matters below 10 kHz, so the stated millisecond range
/// holds at audio rates.
pub fn flanger(input: &[f32], sample_rate: f32, rate_hz: f32, depth: f32, feedback: f32, mix: f32) -> Vec<f32> {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return input.to_vec();
    }
    let mix = if mix.is_nan() { 0.0 } else { mix.clamp(0.0, 1.0) };
    if input.is_empty() || mix == 0.0 {
        return input.to_vec();
    }
    let rate_hz = if rate_hz.is_finite() && rate_hz > 0.0 { rate_hz } else { 0.0 };
    let depth = if depth.is_nan() { 0.0 } else { depth.clamp(0.0, 1.0) };
    let feedback = if feedback.is_nan() { 0.0 } else { feedback.clamp(0.0, MAX_FEEDBACK) };
    let base_delay = BASE_DELAY_MS * sample_rate / 1000.0;
    let modulation = (MAX_DELAY_MS - BASE_DELAY_MS) * sample_rate / 1000.0 * depth;
    let minimum_delay = (MIN_DELAY_MS * sample_rate / 1000.0).max(1.0);
    let maximum_delay = (MAX_DELAY_MS * sample_rate / 1000.0).max(1.0);
    let mut wet_line = vec![0.0; input.len()];
    let mut output = vec![0.0; input.len()];

    for (index, &dry) in input.iter().enumerate() {
        let lfo = if rate_hz > 0.0 { (std::f32::consts::TAU * index as f32 * rate_hz / sample_rate).sin() } else { 0.0 };
        let unclamped_delay = base_delay + modulation * lfo;
        let delay = if unclamped_delay.is_finite() { unclamped_delay.clamp(minimum_delay, maximum_delay).max(1.0) } else { maximum_delay.max(1.0) };
        let position = index as f32 - delay;
        let wet = sample_at(input, position) + feedback * sample_at(&wet_line, position);
        if let Some(slot) = wet_line.get_mut(index) {
            *slot = wet;
        }
        if let Some(slot) = output.get_mut(index) {
            *slot = (1.0 - mix) * dry + mix * wet;
        }
    }
    output
}
