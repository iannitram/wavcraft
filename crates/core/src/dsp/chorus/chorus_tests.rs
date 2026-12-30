//! Unit tests for the multi-voice chorus DSP effect.

use super::delay::voice_rate_factor;
use super::{MAX_DELAY_MS, MIN_DELAY_MS, chorus};

#[path = "chorus_tests/bounds_and_inputs.rs"]
mod bounds_and_inputs;
#[path = "chorus_tests/lfo_and_voices.rs"]
mod lfo_and_voices;

/// Return the index of the maximum sample using total ordering.
fn peak_index(samples: &[f32]) -> Option<usize> {
    samples.iter().enumerate().max_by(|(_, left), (_, right)| left.total_cmp(right)).map(|(index, _)| index)
}

/// Straightforward reference implementation of the chorus DSP for verification.
fn reference_chorus(input: &[f32], sample_rate: f32, voices: usize, rate_hz: f32, depth: f32, mix: f32) -> Vec<f32> {
    let base_delay = 20.0_f32 * sample_rate / 1000.0;
    let modulation = 10.0_f32 * sample_rate / 1000.0 * depth;
    (0..input.len())
        .map(|index| {
            let mut wet = 0.0_f32;
            for voice in 0..voices {
                let factor = voice_rate_factor(voice, voices);
                let phase = voice as f32 / voices as f32 * std::f32::consts::TAU;
                let lfo = (index as f32 * rate_hz * factor / sample_rate * std::f32::consts::TAU + phase).sin();
                let delay = (base_delay + modulation * lfo).clamp(MIN_DELAY_MS * sample_rate / 1000.0, MAX_DELAY_MS * sample_rate / 1000.0);
                let position = index as f32 - delay;
                let lower = position.floor() as i64;
                let fraction = position - lower as f32;
                let first = if lower >= 0 { input.get(lower as usize).copied().unwrap_or(0.0) } else { 0.0 };
                let upper = lower.saturating_add(1);
                let second = if upper >= 0 { input.get(upper as usize).copied().unwrap_or(0.0) } else { 0.0 };
                wet += first + fraction * (second - first);
            }
            (1.0 - mix) * input[index] + mix * (wet / voices as f32)
        })
        .collect()
}
