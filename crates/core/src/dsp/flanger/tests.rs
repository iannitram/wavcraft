//! Unit tests for the mono flanger delay, feedback, clamping, and edge-case invariants.

use std::f32::consts::PI;

use super::flanger;

#[test]
fn fixed_delay_feedback_impulse() {
    let mut input = vec![0.0; 30];
    input[0] = 1.0;
    let output = flanger(&input, 1000.0, 1.0, 0.0, 0.5, 0.5);
    assert_eq!(output[0], 0.5);
    assert_eq!(output[5], 0.5);
    assert_eq!(output[10], 0.25);
    assert_eq!(output[15], 0.125);
    assert_eq!(output[20], 0.0625);
    assert_eq!(output[25], 0.03125);
    assert!(output.iter().enumerate().all(|(index, &sample)| { matches!(index, 0 | 5 | 10 | 15 | 20 | 25) || sample == 0.0 }));
}

#[test]
fn mix_zero_and_invalid_sample_rate_are_identity() {
    let input = [0.3, -0.2, 0.9];
    assert_eq!(flanger(&input, 1000.0, 1.0, 1.0, 0.5, 0.0), input);
    assert_eq!(flanger(&input, 0.0, 1.0, 1.0, 0.5, 1.0), input);
    assert_eq!(flanger(&[], 1000.0, 1.0, 1.0, 0.5, 1.0), Vec::<f32>::new());
}

#[test]
fn comb_notch_at_100_hz() {
    let input: Vec<f32> = (0..41).map(|index| (2.0 * PI * index as f32 / 10.0).cos()).collect();
    let output = flanger(&input, 1000.0, 1.0, 0.0, 0.0, 0.5);
    for sample in output.iter().skip(5) {
        assert!(sample.abs() <= 1e-6);
    }
}

#[test]
fn feedback_clamps_to_0_95() {
    let mut input = vec![0.0; 60];
    input[0] = 1.0;
    let output = flanger(&input, 1000.0, 1.0, 0.0, 2.0, 1.0);
    assert!((output[5] - 1.0).abs() <= 1e-6);
    assert!((output[10] - 0.95).abs() <= 1e-6);
    assert!((output[15] - 0.9025).abs() <= 1e-6);
    assert!((output[20] - 0.857375).abs() <= 1e-6);
    assert!((output[25] - 0.814506).abs() <= 1e-6);
    let output = flanger(&input, 1000.0, 1.0, 0.0, -1.0, 1.0);
    assert_eq!(output[5], 1.0);
    assert!(output.iter().enumerate().all(|(index, &sample)| index == 5 || sample == 0.0));
}

#[test]
fn fractional_delay_reads_out_of_range_as_zero() {
    let mut input = vec![0.0; 30];
    input[0] = 1.0;
    let output = flanger(&input, 1500.0, 1.0, 0.0, 0.0, 1.0);
    assert_eq!(output[7], 0.5);
    assert_eq!(output[8], 0.5);
    assert!(output.iter().enumerate().all(|(index, &sample)| (index == 7 || index == 8) || sample == 0.0));
}

#[test]
fn bounded_feedback_output() {
    let input: Vec<f32> = (0..20000).map(|index| (index as f32 * 0.01).sin()).collect();
    let output = flanger(&input, 48000.0, 0.5, 1.0, 0.95, 1.0);
    assert!(output.iter().all(|sample| sample.is_finite() && sample.abs() <= 20.0));
}

#[test]
fn invalid_rate_and_nan_depth_use_fixed_delay() {
    let input: Vec<f32> = (0..30).map(|index| index as f32 * 0.1).collect();
    let fixed = flanger(&input, 1000.0, 1.0, 0.0, 0.25, 1.0);
    assert_eq!(flanger(&input, 1000.0, 0.0, 1.0, 0.25, 1.0), fixed);
    assert_eq!(flanger(&input, 1000.0, -2.0, 1.0, 0.25, 1.0), fixed);
    assert_eq!(flanger(&input, 1000.0, f32::NAN, 1.0, 0.25, 1.0), fixed);
    assert_eq!(flanger(&input, 1000.0, 1.0, f32::NAN, 0.25, 1.0), fixed);
    assert_eq!(flanger(&input, 1000.0, 1.0, 0.0, 0.25, f32::NAN), input);
}

#[test]
fn invalid_sample_rate_returns_input() {
    let input = [0.3, -0.2, 0.9];
    assert_eq!(flanger(&input, 0.0, 1.0, 1.0, 0.5, 1.0), input);
    assert_eq!(flanger(&input, -1.0, 1.0, 1.0, 0.5, 1.0), input);
    assert_eq!(flanger(&input, f32::NAN, 1.0, 1.0, 0.5, 1.0), input);
    assert_eq!(flanger(&input, f32::INFINITY, 1.0, 1.0, 0.5, 1.0), input);
}

#[test]
fn huge_values_do_not_panic() {
    let output = flanger(&[1.0, -1.0, 0.5], f32::MAX, f32::MAX, 1.0, 0.95, 1.0);
    assert!(output.iter().all(|sample| sample.is_finite()));
}

#[test]
fn mix_zero_returns_input_exactly() {
    let input = [0.5, 0.25, -0.75];
    assert_eq!(flanger(&input, 1000.0, 1.0, 1.0, 0.5, 0.0), input);
    assert_eq!(flanger(&input, 1000.0, 1.0, 1.0, 0.5, f32::NAN), input);
    assert_eq!(flanger(&[], 1000.0, 1.0, 1.0, 0.5, 0.0), Vec::<f32>::new());
}

#[test]
fn delay_240_samples_at_48khz_with_feedback() {
    let mut input = vec![0.0; 700];
    input[0] = 1.0;
    let output = flanger(&input, 48000.0, 1.0, 0.0, 0.5, 0.5);
    assert_eq!(output[0], 0.5);
    assert_eq!(output[240], 0.5);
    assert_eq!(output[480], 0.25);
    assert!(output.iter().enumerate().all(|(index, &sample)| matches!(index, 0 | 240 | 480) || sample == 0.0));
}

#[test]
fn minimum_delay_clamp_at_48khz_lfo_trough() {
    let mut input = vec![0.0; 36100];
    input[36000] = 1.0;
    let output = flanger(&input, 48000.0, 1.0, 1.0, 0.0, 1.0);
    assert!((output[36004] - 0.19921875).abs() <= 1e-6);
    assert!((output[36005] - 0.80078125).abs() <= 1e-6);
    assert!(output.iter().enumerate().all(|(index, &sample)| matches!(index, 36004 | 36005) || sample == 0.0));
}

#[test]
fn one_sample_floor_at_1khz_lfo_trough() {
    let mut input = vec![0.0; 1000];
    input[750] = 1.0;
    let output = flanger(&input, 1000.0, 1.0, 1.0, 0.0, 1.0);
    assert!((output[751] - 1.0).abs() <= 1e-6);
    assert!(output.iter().enumerate().all(|(index, &sample)| index == 751 || sample == 0.0));
}
