//! Tests for echo tails, saturation, non-finite inputs, and odd stereo lengths.

use super::*;

#[test]
fn tail_keeps_last_echoes() {
    let mut input = vec![0.0; 4];
    input[0] = 1.0;
    let output = echo_with_tail(&input, 5, 0.5, 1.0, 15);
    assert_eq!(output.len(), 19);
    assert_eq!(output[0], 1.0);
    assert_eq!(output[5], 0.5);
    assert_eq!(output[10], 0.25);
    assert_eq!(output[15], 0.125);
}

#[test]
fn zero_tail_matches_echo() {
    let input = [0.3, -0.2, 0.9, 0.0, 0.5];
    assert_eq!(echo_with_tail(&input, 2, 0.7, 0.6, 0), echo(&input, 2, 0.7, 0.6));
}

#[test]
fn ms_to_samples_huge_product_saturates() {
    assert_eq!(ms_to_samples(1e30, 1e30), usize::MAX);
}

#[test]
fn ms_to_samples_f32_overflowing_product_saturates() {
    assert_eq!(ms_to_samples(2e19, 2e19), usize::MAX);
}

#[test]
fn ms_to_samples_max_ms_saturates() {
    assert_eq!(ms_to_samples(f32::MAX, 48000.0), usize::MAX);
}

#[test]
fn ms_to_samples_one_second_at_48k() {
    assert_eq!(ms_to_samples(1000.0, 48000.0), 48000);
}

#[test]
fn ms_to_samples_non_finite_inputs_are_zero() {
    assert_eq!(ms_to_samples(5.0, f32::INFINITY), 0);
    assert_eq!(ms_to_samples(5.0, f32::NEG_INFINITY), 0);
    assert_eq!(ms_to_samples(5.0, f32::NAN), 0);
    assert_eq!(ms_to_samples(f32::INFINITY, 48000.0), 0);
    assert_eq!(ms_to_samples(f32::NAN, 48000.0), 0);
}

#[test]
fn tail_above_cap_is_clamped_without_abort() {
    let output = echo_with_tail(&[0.5], 1, 0.5, 0.5, usize::MAX);
    assert_eq!(output.len(), 2_880_001);
    assert!(output.iter().all(|sample| sample.is_finite()));
}

#[test]
fn tail_at_cap_is_not_changed() {
    let output = echo_with_tail(&[0.5], 1, 0.5, 0.5, 2_880_000);
    assert_eq!(output.len(), 2_880_001);
}

#[test]
fn tail_below_cap_is_exact() {
    let output = echo_with_tail(&[0.5, 0.25], 1, 0.5, 0.5, 10);
    assert_eq!(output.len(), 12);
}

#[test]
fn mix_nan_is_dry_identity() {
    assert_eq!(echo(&[1.0, 0.0, 0.0], 1, 0.5, f32::NAN), vec![1.0, 0.0, 0.0]);
}

#[test]
fn stereo_odd_length_unlocked_keeps_independent_channels() {
    let input = [1.0, 1.0, 0.0, 0.0, 0.0];
    let left = EchoChannel { delay_samples: 1, feedback: 0.5 };
    let right = EchoChannel { delay_samples: 2, feedback: 0.25 };
    assert_close(&echo_stereo_interleaved(&input, left, right, 1.0, false), &[1.0, 1.0, 0.5, 0.0, 0.25], 1e-6);
}
