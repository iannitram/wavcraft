//! Delay constants and linear fractional-sample interpolation for the mono flanger.

/// The minimum and maximum modulated delay limits, in milliseconds.
pub const MIN_DELAY_MS: f32 = 0.1;
pub const MAX_DELAY_MS: f32 = 10.0;

/// Center delay around which the LFO modulates, in milliseconds.
pub(super) const BASE_DELAY_MS: f32 = 5.0;
/// Maximum allowed wet-line feedback gain.
pub(super) const MAX_FEEDBACK: f32 = 0.95;

/// Linearly interpolates `input` at fractional frame `position`; non-finite or out-of-range taps return `0.0`.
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
