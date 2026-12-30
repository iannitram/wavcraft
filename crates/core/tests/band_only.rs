//! A319 core: the band filter for "play only the selected frequencies".
//!
//! Expected gains come from first principles. The band 1000..4000 Hz at 48000 Hz, order 4, is a
//! Butterworth highpass at 1000 Hz followed by a Butterworth lowpass at 4000 Hz. A Butterworth gain is
//! 1/sqrt(1+(f/fc)^(2n)) for the lowpass and 1/sqrt(1+(fc/f)^(2n)) for the highpass.
//! - 2000 Hz: highpass 1/sqrt(1+(1/2)^8) = 0.998, lowpass 0.998, together 0.996 (tests accept 0.97..1.02).
//! - 250 Hz: highpass 1/sqrt(1+4^8) = 0.0039 (tests accept below 0.02).
//! - 12000 Hz: the lowpass is at most 0.0123 (the bilinear transform lowers it further; tests accept below 0.03).
//!
//! Gains are measured as the RMS ratio over the last half of one second of a sine, after the start-up transient.

use wavcraft_core::dsp::band_only::{BandError, BandOnly, band_filter, design_band, validate_band};

#[path = "band_only/filtering.rs"]
mod filtering;
#[path = "band_only/validation_and_toggle.rs"]
mod validation_and_toggle;

const SR: f64 = 48000.0;
const N: usize = 48000;

/// Generates one second of a sine wave at `freq` Hz with amplitude `amp`.
fn sine(freq: f64, amp: f64) -> Vec<f32> {
    (0..N).map(|i| (amp * (2.0 * std::f64::consts::PI * freq * i as f64 / SR).sin()) as f32).collect()
}

/// Computes the RMS of the second half of `x`.
fn tail_rms(x: &[f32]) -> f64 {
    let tail = &x[x.len() / 2..];
    (tail.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / tail.len() as f64).sqrt()
}

/// RMS of the filtered tail divided by the RMS of the input tail.
fn gain(freq: f64, low: f64, high: f64) -> f64 {
    let input = sine(freq, 0.5);
    let out = band_filter(&input, low, high, SR, 4).unwrap_or_default();
    assert_eq!(out.len(), input.len());
    tail_rms(&out) / tail_rms(&input)
}
