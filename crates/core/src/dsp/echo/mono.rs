/// Maximum feedback gain (roadmap row B043: feedback 0..0.95).
pub const MAX_FEEDBACK: f32 = 0.95;

/// Maximum tail length for `echo_with_tail`: 60 seconds at 48 kHz.
pub const MAX_TAIL_SAMPLES: usize = 2_880_000;

/// Applies a feedback delay to mono samples.
pub fn echo(input: &[f32], delay_samples: usize, feedback: f32, mix: f32) -> Vec<f32> {
    if delay_samples == 0 {
        return input.to_vec();
    }

    let feedback = if feedback.is_nan() { 0.0 } else { feedback.clamp(0.0, MAX_FEEDBACK) };
    let mix = if mix.is_nan() { 0.0 } else { mix.clamp(0.0, 1.0) };
    let mut wet = vec![0.0; input.len()];
    input
        .iter()
        .enumerate()
        .map(|(index, &sample)| {
            let delayed = index.checked_sub(delay_samples).and_then(|previous| wet.get(previous).copied()).unwrap_or(0.0);
            let wet_sample = sample + feedback * delayed;
            if let Some(slot) = wet.get_mut(index) {
                *slot = wet_sample;
            }
            (1.0 - mix) * sample + mix * wet_sample
        })
        .collect()
}

/// Converts a delay in milliseconds to a whole number of samples.
///
/// Rounds to the nearest sample (halves round up), computing in f64. Returns 0 when `ms` or
/// `sample_rate` is non-finite, `ms` is negative, or `sample_rate` is not positive; a result
/// above `usize::MAX` saturates to `usize::MAX`.
pub fn ms_to_samples(ms: f32, sample_rate: f32) -> usize {
    if !ms.is_finite() || !sample_rate.is_finite() || ms < 0.0 || sample_rate <= 0.0 {
        return 0;
    }
    let samples = (f64::from(ms) * f64::from(sample_rate) / 1000.0).round();
    samples as usize
}

/// Applies the echo and appends `tail_samples` of silence first, so the last
/// repeats are not cut. Output length is `input.len() + min(tail_samples, MAX_TAIL_SAMPLES)`.
pub fn echo_with_tail(input: &[f32], delay_samples: usize, feedback: f32, mix: f32, tail_samples: usize) -> Vec<f32> {
    let clamped_tail = tail_samples.min(MAX_TAIL_SAMPLES);
    let mut padded = Vec::with_capacity(input.len().saturating_add(clamped_tail));
    padded.extend_from_slice(input);
    padded.resize(input.len().saturating_add(clamped_tail), 0.0);
    echo(&padded, delay_samples, feedback, mix)
}
