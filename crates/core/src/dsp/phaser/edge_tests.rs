//! Sweep-depth, clamping, stability, and extreme-rate tests for the mono phaser effect.

use super::phaser;

/// Generates a deterministic pseudo-random test signal.
fn deterministic_input() -> Vec<f32> {
    (0..500).map(|n| ((n * 37) % 101) as f32 / 100.0 - 0.5).collect()
}

#[test]
fn depth_zero_fixed_notch_positions() {
    let x = deterministic_input();
    assert_eq!(phaser(&x, 44100.0, 4, 0.5, 0.0, 0.3, 0.5), phaser(&x, 44100.0, 4, 7.0, 0.0, 0.3, 0.5));
}

#[test]
fn depth_one_changes_output() {
    let x = deterministic_input();
    let a = phaser(&x, 44100.0, 4, 1.0, 1.0, 0.3, 0.5);
    let b = phaser(&x, 44100.0, 4, 0.0, 0.0, 0.3, 0.5);
    assert!(a.iter().zip(b).any(|(l, r)| (*l - r).abs() > 1e-3));
}

#[test]
fn edge_cases_invalid_inputs_and_clamps() {
    let x = [0.2, -0.4, 0.8];
    assert!(phaser(&[], 44100.0, 1, 0.0, 0.0, 0.0, 1.0).is_empty());
    for bad_sample_rate in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(phaser(&x, bad_sample_rate, 1, 0.0, 0.0, 0.0, 1.0), x);
    }
    assert_eq!(phaser(&x, 44100.0, 0, 0.0, 0.0, 0.0, 1.0), phaser(&x, 44100.0, 1, 0.0, 0.0, 0.0, 1.0));
    assert_eq!(phaser(&x, 44100.0, 1, 0.0, 0.0, 2.0, 1.0), phaser(&x, 44100.0, 1, 0.0, 0.0, 0.95, 1.0));
    assert_eq!(phaser(&x, 44100.0, 1, 0.0, 0.0, f32::NAN, 1.0), phaser(&x, 44100.0, 1, 0.0, 0.0, 0.0, 1.0));
    assert_eq!(phaser(&x, 44100.0, 1, 0.0, 0.0, 0.0, 0.0), x);
}

#[test]
fn bounded_output_for_bounded_input() {
    let x: Vec<f32> = (0..44100).map(|n| (2.0 * std::f32::consts::PI * 440.0 * n as f32 / 44100.0).sin()).collect();
    let y = phaser(&x, 44100.0, 8, 0.5, 1.0, 0.95, 1.0);
    assert!(y.iter().all(|v| v.is_finite() && v.abs() <= 40.0));
}

#[test]
fn huge_rate_output_is_finite() {
    let x = deterministic_input();
    let y = phaser(&x, 44100.0, 2, 3.0e38, 1.0, 0.0, 1.0);
    assert!(y.iter().all(|v| v.is_finite()));
}

#[test]
fn max_rate_output_is_finite() {
    let x = deterministic_input();
    let y = phaser(&x, 44100.0, 2, f32::MAX, 1.0, 0.0, 1.0);
    assert!(y.iter().all(|v| v.is_finite()));
}

#[test]
fn huge_rate_equals_nyquist_rate() {
    let x = deterministic_input();
    assert_eq!(phaser(&x, 44100.0, 2, 3.0e38, 1.0, 0.0, 1.0), phaser(&x, 44100.0, 2, 22050.0, 1.0, 0.0, 1.0));
}

#[test]
fn huge_rate_impulse_matches_static_chain() {
    let mut input = vec![0.0; 10];
    input[0] = 1.0;
    let got = phaser(&input, 44100.0, 2, 3.0e38, 1.0, 0.0, 1.0);
    let expected = [0.834883, -0.301741, -0.248443, -0.202096, -0.161897, -0.12713];
    for (a, e) in got.iter().zip(expected) {
        assert!((*a - e).abs() <= 1e-4);
    }
}
