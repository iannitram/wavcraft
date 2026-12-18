//! Convolution reverb with optional unit-energy IR normalization and dry/wet mix.

use super::convolve;

/// Applies a convolution reverb using the impulse response `ir`.
///
/// The wet signal is `convolve(input, ir_used)`, where `ir_used` is `ir`
/// scaled to unit energy (sum of squares of 1) when `normalize_ir` is true,
/// else `ir` unchanged. A zero-energy IR is not divided, so it stays zero and
/// produces no NaN. The dry signal is zero-padded to
/// `input.len() + ir.len() - 1` so the reverb tail is kept. `mix` is clamped
/// to `0..=1` and a NaN `mix` is treated as 0. The output is
/// `(1 - mix) * dry + mix * wet`. An empty `input` or `ir` returns an empty
/// `Vec`.
pub fn convolution_reverb(input: &[f32], ir: &[f32], mix: f32, normalize_ir: bool) -> Vec<f32> {
    if input.is_empty() || ir.is_empty() {
        return Vec::new();
    }
    let mix = if mix.is_nan() { 0.0 } else { mix.clamp(0.0, 1.0) };

    let energy: f64 = ir.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    let ir_used: Vec<f32> = if normalize_ir && energy > 0.0 {
        let gain = 1.0 / energy.sqrt();
        ir.iter().map(|&s| (f64::from(s) * gain) as f32).collect()
    } else {
        ir.to_vec()
    };

    let wet = convolve(input, &ir_used);
    wet.iter()
        .enumerate()
        .map(|(index, &w)| {
            let dry = input.get(index).copied().unwrap_or(0.0);
            (1.0 - mix) * dry + mix * w
        })
        .collect()
}
