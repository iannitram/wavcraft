//! Phase correlation for stereo signals is implemented here; a running meter
//! struct and other streaming APIs are deferred.

/// Returns the normalized cross-correlation over the common prefix of `left`
/// and `right`. Empty input or zero energy on either channel returns `0.0`.
/// The result is clamped into `[-1.0, 1.0]`.
pub fn phase_correlation(left: &[f32], right: &[f32]) -> f32 {
    let (cross, left_energy, right_energy) =
        left.iter().zip(right.iter()).fold((0.0_f64, 0.0_f64, 0.0_f64), |(cross, left_energy, right_energy), (&l, &r)| {
            let left_value = f64::from(l);
            let right_value = f64::from(r);
            (cross + left_value * right_value, left_energy + left_value * left_value, right_energy + right_value * right_value)
        });

    let denominator = (left_energy * right_energy).sqrt();
    if denominator == 0.0 { 0.0 } else { clamp_correlation(cross / denominator) }
}

/// Clamps a raw correlation into `[-1.0, 1.0]` before the `f32` cast, so rounding cannot overshoot.
fn clamp_correlation(value: f64) -> f32 {
    value.clamp(-1.0, 1.0) as f32
}

/// Returns one correlation for each full `window` in the common prefix,
/// advancing by `hop` samples. Partial windows are omitted. A zero `window`
/// returns an empty vector; a zero `hop` is treated as a hop of one sample.
pub fn phase_correlation_windowed(left: &[f32], right: &[f32], window: usize, hop: usize) -> Vec<f32> {
    if window == 0 {
        return Vec::new();
    }

    let common_len = left.len().min(right.len());
    if window > common_len {
        return Vec::new();
    }
    let step = hop.max(1);
    let mut correlations = Vec::new();
    let mut start = 0;
    while start <= common_len.saturating_sub(window) {
        let left_window = left.get(start..start + window);
        let right_window = right.get(start..start + window);
        if let (Some(left_window), Some(right_window)) = (left_window, right_window) {
            correlations.push(phase_correlation(left_window, right_window));
        }
        start = start.saturating_add(step);
    }
    correlations
}

#[cfg(test)]
mod tests;
