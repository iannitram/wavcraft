//! Impulse, phase, and notch-gain unit tests for the mono phaser effect.

use super::phaser;

#[test]
fn impulse_single_stage_static_chain() {
    let mut input = vec![0.0; 10];
    input[0] = 1.0;
    let got = phaser(&input, 44100.0, 1, 0.0, 0.0, 0.0, 1.0);
    let expected = [-0.913719, 0.165117, 0.150871, 0.137853, 0.125959, 0.115091];
    for (a, e) in got.iter().zip(expected) {
        assert!((*a - e).abs() <= 1e-4);
    }
}

#[test]
fn impulse_two_stage_static_chain() {
    let mut input = vec![0.0; 10];
    input[0] = 1.0;
    let got = phaser(&input, 44100.0, 2, 0.0, 0.0, 0.0, 1.0);
    let expected = [0.834883, -0.301741, -0.248443, -0.202096, -0.161897, -0.12713];
    for (a, e) in got.iter().zip(expected) {
        assert!((*a - e).abs() <= 1e-4);
    }
}

#[test]
fn impulse_single_stage_feedback_half() {
    let mut input = vec![0.0; 10];
    input[0] = 1.0;
    let got = phaser(&input, 44100.0, 1, 0.0, 0.0, 0.5, 1.0);
    let expected = [-0.913719, 0.582558, -0.190712, 0.204151, -0.00208794, 0.101121, 0.0451543, 0.0711899];
    for (a, e) in got.iter().zip(expected) {
        assert!((*a - e).abs() <= 1e-4);
    }
}

/// Generates a 44.1 kHz sine wave of the given length and frequency.
fn sine_signal(length: usize, frequency: f64) -> Vec<f32> {
    (0..length).map(|n| (2.0 * std::f64::consts::PI * frequency * n as f64 / 44100.0).sin() as f32).collect()
}

#[test]
fn phase_minus_ninety_per_stage_at_centre_one_stage() {
    let input = sine_signal(5000, 632.455532);
    let got = phaser(&input, 44100.0, 1, 0.0, 0.0, 0.0, 1.0);
    for (n, value) in got.iter().enumerate().take(4000).skip(3000) {
        let expected = -(2.0 * std::f64::consts::PI * 632.455532 * n as f64 / 44100.0).cos() as f32;
        assert!((*value - expected).abs() <= 2e-3);
    }
}

#[test]
fn phase_minus_one_eighty_per_two_stages_at_centre() {
    let input = sine_signal(5000, 632.455532);
    let got = phaser(&input, 44100.0, 2, 0.0, 0.0, 0.0, 1.0);
    for (n, value) in got.iter().enumerate().take(4000).skip(3000) {
        let expected = -(2.0 * std::f64::consts::PI * 632.455532 * n as f64 / 44100.0).sin() as f32;
        assert!((*value - expected).abs() <= 2e-3);
    }
}

/// Measures steady-state RMS gain of the phaser at a single sine frequency.
fn gain(frequency: f64, stages: usize, mix: f32) -> f32 {
    let input = sine_signal(20000, frequency);
    let output = phaser(&input, 44100.0, stages, 0.0, 0.0, 0.0, mix);
    let (mut in_sum, mut out_sum) = (0.0_f64, 0.0_f64);
    for n in 10000..20000 {
        in_sum += f64::from(input[n]).powi(2);
        out_sum += f64::from(output[n]).powi(2);
    }
    (out_sum / in_sum).sqrt() as f32
}

#[test]
fn mix_half_single_stage_gain_at_centre() {
    assert!((gain(632.455532, 1, 0.5) - std::f32::consts::FRAC_1_SQRT_2).abs() <= 1e-3);
}
#[test]
fn notch_two_stages_at_centre() {
    assert!(gain(632.455532, 2, 0.5) < 1e-3);
}
#[test]
fn notch_four_stages_at_262_hz() {
    assert!(gain(262.118596, 4, 0.5) < 2e-3);
}
#[test]
fn notch_four_stages_at_1521_hz() {
    assert!(gain(1521.925322, 4, 0.5) < 2e-3);
}
#[test]
fn four_stages_pass_centre_unchanged() {
    assert!((gain(632.455532, 4, 0.5) - 1.0).abs() <= 2e-3);
}
