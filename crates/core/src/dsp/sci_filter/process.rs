use std::f64::consts::PI;

use super::types::BiquadSection;

pub(super) fn magnitude_linear(sections: &[BiquadSection], frequency_hz: f64, sample_rate: f64) -> f64 {
    let angle = 2.0 * PI * frequency_hz / sample_rate;
    let (sin, cos) = angle.sin_cos();
    let mut magnitude = 1.0;
    for section in sections {
        let num_re = section.b0 + section.b1 * cos + section.b2 * (2.0 * cos * cos - 1.0);
        let num_im = -section.b1 * sin - section.b2 * 2.0 * sin * cos;
        let den_re = 1.0 + section.a1 * cos + section.a2 * (2.0 * cos * cos - 1.0);
        let den_im = -section.a1 * sin - section.a2 * 2.0 * sin * cos;
        magnitude *= (num_re * num_re + num_im * num_im).sqrt() / (den_re * den_re + den_im * den_im).sqrt();
    }
    magnitude
}

/// Processes samples through the sections using f64 state and returns f32 samples.
pub fn process_filter(input: &[f32], sections: &[BiquadSection]) -> Vec<f32> {
    if sections.is_empty() {
        return input.to_vec();
    }
    let mut states = vec![[0.0_f64; 2]; sections.len()];
    input
        .iter()
        .map(|&sample| {
            let mut value = if sample.is_finite() { sample as f64 } else { 0.0 };
            for (section, state) in sections.iter().zip(states.iter_mut()) {
                let output = section.b0 * value + state[0];
                state[0] = section.b1 * value - section.a1 * output + state[1];
                state[1] = section.b2 * value - section.a2 * output;
                value = if output.is_finite() { output } else { 0.0 };
            }
            if value.is_finite() { value as f32 } else { 0.0 }
        })
        .collect()
}

/// Returns the cascade magnitude in dB at `frequency_hz`.
pub fn magnitude_response_db(sections: &[BiquadSection], frequency_hz: f64, sample_rate: f64) -> f64 {
    if !sample_rate.is_finite() || sample_rate <= 0.0 || !frequency_hz.is_finite() {
        return f64::NEG_INFINITY;
    }
    let magnitude = magnitude_linear(sections, frequency_hz.clamp(0.0, sample_rate / 2.0), sample_rate);
    if magnitude > 0.0 && magnitude.is_finite() { 20.0 * magnitude.log10() } else { f64::NEG_INFINITY }
}
