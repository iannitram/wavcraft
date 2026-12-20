//! A mono phaser with swept cascaded all-pass stages and feedback.
//!
//! Stereo processing, LFO waveforms other than sine, and any other unnamed
//! option are deferred.

#[cfg(test)]
mod edge_tests;
#[cfg(test)]
mod tests;

/// Applies a mono phaser with 1..=8 swept all-pass stages, sine-LFO rate and
/// depth, feedback, and dry/wet mix. Stereo processing, LFO waveforms other
/// than sine, and any other unnamed option are deferred.
/// `rate_hz` is clamped to half the sample rate.
pub fn phaser(input: &[f32], sample_rate: f32, stages: usize, rate_hz: f32, depth: f32, feedback: f32, mix: f32) -> Vec<f32> {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return input.to_vec();
    }
    let mix = if mix.is_nan() { 0.0 } else { mix.clamp(0.0, 1.0) };
    if mix == 0.0 || input.is_empty() {
        return input.to_vec();
    }
    let stage_count = stages.clamp(1, 8);
    let rate_hz = if rate_hz.is_finite() && rate_hz > 0.0 { rate_hz.min(0.5 * sample_rate) } else { 0.0 };
    let depth = if depth.is_nan() { 0.0 } else { depth.clamp(0.0, 1.0) };
    let feedback = if feedback.is_nan() { 0.0 } else { feedback.clamp(0.0, 0.95) };
    let mut previous_input = vec![0.0; stage_count];
    let mut previous_output = vec![0.0; stage_count];
    let mut previous_wet = 0.0;
    let mut output = Vec::with_capacity(input.len());

    for (index, &sample) in input.iter().enumerate() {
        let lfo = if rate_hz > 0.0 { (2.0 * std::f32::consts::PI * rate_hz * index as f32 / sample_rate).sin() } else { 0.0 };
        let centre = (200.0 * 10.0_f32.powf(0.5 * (1.0 + depth * lfo))).min(0.45 * sample_rate);
        let tangent = (std::f32::consts::PI * centre / sample_rate).tan();
        let coefficient = (1.0 - tangent) / (1.0 + tangent);
        let mut stage_input = sample + feedback * previous_wet;
        for stage in 0..stage_count {
            let stage_output = -coefficient * stage_input + previous_input[stage] + coefficient * previous_output[stage];
            previous_input[stage] = stage_input;
            previous_output[stage] = stage_output;
            stage_input = stage_output;
        }
        previous_wet = stage_input;
        output.push((1.0 - mix) * sample + mix * stage_input);
    }
    output
}
