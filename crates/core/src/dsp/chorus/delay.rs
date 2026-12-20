//! Delay bounds, per-voice LFO detuning, and linear fractional-delay sampling.

/// The lower and upper delay limits, in milliseconds.
pub const MIN_DELAY_MS: f32 = 10.0;
pub const MAX_DELAY_MS: f32 = 30.0;

pub(super) const BASE_DELAY_MS: f32 = 20.0;
/// Relative LFO-rate spread between neighbouring voices, from the B065 "detuned" intent.
const VOICE_DETUNE: f32 = 0.04;

pub(super) fn voice_rate_factor(voice: usize, voices: usize) -> f32 {
    1.0 + VOICE_DETUNE * (voice as f32 - (voices as f32 - 1.0) / 2.0)
}

pub(super) fn sample_at(input: &[f32], position: f32) -> f32 {
    if !position.is_finite() {
        return 0.0;
    }
    let lower = position.floor() as i64;
    let fraction = position - lower as f32;
    let first = if lower >= 0 {
        match input.get(lower as usize) {
            Some(&sample) => sample,
            None => 0.0,
        }
    } else {
        0.0
    };
    let upper = lower.saturating_add(1);
    let second = if upper >= 0 {
        match input.get(upper as usize) {
            Some(&sample) => sample,
            None => 0.0,
        }
    } else {
        0.0
    };
    first + fraction * (second - first)
}
