//! Band-pass, low-pass, high-pass, DC rejection, and empty-input filtering tests.

use super::*;

#[test]
fn in_band_tone_passes_with_gain_near_one() {
    let g = gain(2000.0, 1000.0, 4000.0);
    assert!((0.97..=1.02).contains(&g), "gain {g}");
}

#[test]
fn tone_below_the_band_is_attenuated() {
    let g = gain(250.0, 1000.0, 4000.0);
    assert!(g < 0.02, "gain {g}");
}

#[test]
fn tone_above_the_band_is_attenuated() {
    let g = gain(12000.0, 1000.0, 4000.0);
    assert!(g < 0.03, "gain {g}");
}

#[test]
fn mixed_tones_keep_only_the_in_band_one() {
    let a = sine(250.0, 0.3);
    let b = sine(2000.0, 0.3);
    let c = sine(12000.0, 0.3);
    let mix: Vec<f32> = (0..N).map(|i| a[i] + b[i] + c[i]).collect();
    let out = band_filter(&mix, 1000.0, 4000.0, SR, 4).unwrap_or_default();
    // A 0.3 amplitude sine has RMS 0.2121; times the in-band gain 0.996 is 0.211.
    let rms = tail_rms(&out);
    assert!((0.20..=0.22).contains(&rms), "rms {rms}");
}

#[test]
fn dc_is_removed_when_the_band_starts_above_zero() {
    let input = vec![0.5_f32; N];
    let out = band_filter(&input, 1000.0, 4000.0, SR, 4).unwrap_or_default();
    let worst = out[N / 2..].iter().fold(0.0_f32, |m, &v| m.max(v.abs()));
    assert!(worst < 0.005, "worst {worst}");
}

#[test]
fn zero_low_edge_is_lowpass_only() {
    let low = gain(100.0, 0.0, 4000.0);
    assert!((0.97..=1.02).contains(&low), "gain {low}");
    let high = gain(12000.0, 0.0, 4000.0);
    assert!(high < 0.03, "gain {high}");
}

#[test]
fn nyquist_high_edge_is_highpass_only() {
    let high = gain(12000.0, 1000.0, 24000.0);
    assert!((0.97..=1.02).contains(&high), "gain {high}");
    let low = gain(250.0, 1000.0, 24000.0);
    assert!(low < 0.02, "gain {low}");
}

#[test]
fn full_band_passes_the_input_unchanged() {
    let input = sine(3000.0, 0.5);
    let out = band_filter(&input, 0.0, 24000.0, SR, 4).unwrap_or_default();
    assert_eq!(out, input);
}

#[test]
fn empty_input_gives_empty_output() {
    assert_eq!(band_filter(&[], 1000.0, 4000.0, SR, 4), Ok(Vec::new()));
}

#[test]
fn lowpass_edge_above_half_nyquist_is_applied() {
    // Lowpass order 4 at 15000 Hz: a 22000 Hz tone is far above it (analogue gain 1/sqrt(1+(tan ratio)^8) < 0.002).
    let above = gain(22000.0, 1000.0, 15000.0);
    assert!(above < 0.02, "gain {above}");
    let inside = gain(5000.0, 1000.0, 15000.0);
    assert!((0.97..=1.02).contains(&inside), "gain {inside}");
}
