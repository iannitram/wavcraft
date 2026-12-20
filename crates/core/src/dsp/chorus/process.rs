//! Multi-voice sine-LFO mono chorus processing.

use super::delay::{BASE_DELAY_MS, MAX_DELAY_MS, MIN_DELAY_MS, sample_at, voice_rate_factor};

/// Applies a 2- or 3-voice sine-LFO chorus to mono samples.
///
/// `depth` is a 0..1 amount of the 10..30 ms delay range: zero is the fixed
/// 20 ms base delay and one reaches the two range limits. `mix` is the dry/wet
/// blend, where zero is exactly the input and one is fully wet.
/// `voices` is clamped to 2..=3 (0 and 1 become 2; 4 and above become 3).
/// A non-finite or non-positive `rate_hz` gives a fixed 20 ms delay. Invalid
/// `depth` and `mix` values are clamped, with NaN treated as zero.
/// If `sample_rate` is non-finite or not positive, the dry input is returned
/// unchanged.
pub fn chorus(input: &[f32], sample_rate: f32, voices: usize, rate_hz: f32, depth: f32, mix: f32) -> Vec<f32> {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return input.to_vec();
    }
    let mix = if mix.is_nan() { 0.0 } else { mix.clamp(0.0, 1.0) };
    if mix == 0.0 || input.is_empty() {
        return input.to_vec();
    }
    let rate_hz = if rate_hz.is_finite() && rate_hz > 0.0 { rate_hz } else { 0.0 };
    let depth = if depth.is_nan() { 0.0 } else { depth.clamp(0.0, 1.0) };
    let voice_count = voices.clamp(2, 3);
    let base_delay = BASE_DELAY_MS * sample_rate / 1000.0;
    let modulation = (MAX_DELAY_MS - BASE_DELAY_MS) * sample_rate / 1000.0 * depth;
    let voice_count_f = voice_count as f32;

    input
        .iter()
        .enumerate()
        .map(|(index, &sample)| {
            let mut wet = 0.0;
            for voice in 0..voice_count {
                let phase = voice as f32 / voice_count_f * std::f32::consts::TAU;
                let period = if rate_hz > 0.0 { sample_rate / (rate_hz * voice_rate_factor(voice, voice_count)) } else { f32::INFINITY };
                let lfo = if period.is_finite() { ((index as f32 / period) * std::f32::consts::TAU + phase).sin() } else { 0.0 };
                let delay = (base_delay + modulation * lfo).clamp(MIN_DELAY_MS * sample_rate / 1000.0, MAX_DELAY_MS * sample_rate / 1000.0);
                wet += sample_at(input, index as f32 - delay);
            }
            let wet = wet / voice_count_f;
            (1.0 - mix) * sample + mix * wet
        })
        .collect()
}
