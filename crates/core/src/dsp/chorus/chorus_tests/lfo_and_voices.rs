//! LFO modulation, voice detuning, and impulse peak position tests for chorus.

use super::*;

#[test]
fn voice_rate_factors_are_detuned() {
    assert!((voice_rate_factor(0, 2) - 0.98).abs() <= 1e-6);
    assert!((voice_rate_factor(1, 2) - 1.02).abs() <= 1e-6);
    assert!((voice_rate_factor(0, 3) - 0.96).abs() <= 1e-6);
    assert!((voice_rate_factor(1, 3) - 1.0).abs() <= 1e-6);
    assert!((voice_rate_factor(2, 3) - 1.04).abs() <= 1e-6);
}

#[test]
fn mix_zero_is_identity() {
    let input = [0.3, -0.2, 0.9];
    assert_eq!(chorus(&input, 1000.0, 2, 2.0, 1.0, 0.0), input);
}

#[test]
fn depth_zero_has_fixed_base_delay() {
    let mut input = vec![0.0; 30];
    input[0] = 1.0;
    let output = chorus(&input, 1000.0, 2, 2.0, 0.0, 1.0);
    assert_eq!(output[20], 1.0);
    assert_eq!(output[19], 0.0);
    assert_eq!(output[21], 0.0);
}

#[test]
fn lfo_period_and_peak_delay_are_predictable() {
    let mut input = vec![0.0; 80];
    input[0] = 1.0;
    let sample_rate = 1000.0_f32;
    let voices = 2;
    let rate_hz = 50.0_f32;
    let depth = 1.0_f32;
    let mix = 1.0_f32;
    let output = chorus(&input, sample_rate, voices, rate_hz, depth, mix);
    let period_samples = sample_rate / rate_hz;
    assert_eq!(period_samples, 20.0);
    let expected = reference_chorus(&input, sample_rate, voices, rate_hz, depth, mix);
    assert_eq!(peak_index(&output), peak_index(&expected));
    for (actual, expected) in output.iter().zip(expected.iter()) {
        assert!((actual - expected).abs() <= 1e-6);
    }
}

#[test]
fn voices_have_expected_impulse_positions() {
    let mut input = vec![0.0; 40];
    input[0] = 1.0;
    let sample_rate = 1000.0_f32;
    let rate_hz = 25.0_f32;
    let depth = 0.5_f32;
    let mix = 1.0_f32;
    for voices in [2, 3] {
        let output = chorus(&input, sample_rate, voices, rate_hz, depth, mix);
        let expected = reference_chorus(&input, sample_rate, voices, rate_hz, depth, mix);
        assert_eq!(peak_index(&output), peak_index(&expected));
        for (actual, expected) in output.iter().zip(expected.iter()) {
            assert!((actual - expected).abs() <= 1e-6);
        }
    }
}

#[test]
fn independent_peak_two_voices_50hz_full_depth() {
    let mut input = vec![0.0_f32; 80];
    input[0] = 1.0;
    let output = chorus(&input, 1000.0, 2, 50.0, 1.0, 1.0);
    assert_eq!(peak_index(&output), Some(13));
    assert!((output[13] - 0.20819).abs() <= 1e-4);
}

#[test]
fn independent_peak_two_voices_25hz_half_depth() {
    let mut input = vec![0.0_f32; 40];
    input[0] = 1.0;
    let output = chorus(&input, 1000.0, 2, 25.0, 0.5, 1.0);
    assert_eq!(peak_index(&output), Some(20));
    assert!((output[20] - 0.686047).abs() <= 1e-4);
}

#[test]
fn independent_peak_three_voices_25hz_half_depth() {
    let mut input = vec![0.0_f32; 40];
    input[0] = 1.0;
    let output = chorus(&input, 1000.0, 3, 25.0, 0.5, 1.0);
    assert_eq!(peak_index(&output), Some(15));
    assert!((output[15] - 0.276543).abs() <= 1e-4);
}

#[test]
fn detuned_voices_have_different_late_impulse_positions() {
    let sample_rate = 1000.0;
    let rate_hz = 3.0;
    let impulse_index = 1000;
    let mut input = vec![0.0; 1060];
    input[impulse_index] = 1.0;
    let output = chorus(&input, sample_rate, 2, rate_hz, 1.0, 1.0);

    let expected_positions: Vec<usize> = (0..2)
        .map(|voice| {
            let factor = voice_rate_factor(voice, 2);
            let phase = voice as f32 / 2.0 * std::f32::consts::TAU;
            let mut position = impulse_index as f32 + 20.0;
            for _ in 0..8 {
                let delay = 20.0 + 10.0 * (phase + std::f32::consts::TAU * position * rate_hz * factor / sample_rate).sin();
                position = impulse_index as f32 + delay;
            }
            position.round() as usize
        })
        .collect();

    assert!(expected_positions[0].abs_diff(expected_positions[1]) >= 5);
    assert!(output[expected_positions[0]] > 0.35);
    assert!(output[expected_positions[1]] > 0.35);
}
