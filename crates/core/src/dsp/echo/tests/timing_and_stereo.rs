//! Tests for millisecond-to-sample conversion and interleaved stereo echo.

use super::*;

#[test]
fn ms_to_samples_exact() {
    assert_eq!(ms_to_samples(5.0, 1000.0), 5);
}

#[test]
fn ms_to_samples_rounds_down_below_half() {
    assert_eq!(ms_to_samples(0.4, 1000.0), 0);
}

#[test]
fn ms_to_samples_rounds_half_up() {
    assert_eq!(ms_to_samples(0.5, 1000.0), 1);
}

#[test]
fn ms_to_samples_negative_is_zero() {
    assert_eq!(ms_to_samples(-1.0, 48000.0), 0);
}

#[test]
fn ms_to_samples_nan_is_zero() {
    assert_eq!(ms_to_samples(f32::NAN, 48000.0), 0);
    assert_eq!(ms_to_samples(5.0, 0.0), 0);
}

#[test]
fn ms_delay_impulse_pattern() {
    let mut input = vec![0.0; 16];
    input[0] = 1.0;
    let output = echo(&input, ms_to_samples(5.0, 1000.0), 0.5, 0.5);
    let mut expected = vec![0.0; 16];
    expected[0] = 1.0;
    expected[5] = 0.25;
    expected[10] = 0.125;
    expected[15] = 0.0625;
    assert_close(&output, &expected, 1e-6);
}

#[test]
fn stereo_locked_matches_mono_per_channel() {
    let input = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let channel = EchoChannel { delay_samples: 2, feedback: 0.5 };
    let ignored = EchoChannel { delay_samples: 1, feedback: 0.9 };
    let output = echo_stereo_interleaved(&input, channel, ignored, 1.0, true);
    assert_close(&output, &[1.0, 0.0, 0.0, 1.0, 0.5, 0.0, 0.0, 0.5, 0.25, 0.0], 1e-6);
}

#[test]
fn stereo_unlocked_is_independent() {
    let input = [1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let left = EchoChannel { delay_samples: 1, feedback: 0.5 };
    let right = EchoChannel { delay_samples: 2, feedback: 0.25 };
    let output = echo_stereo_interleaved(&input, left, right, 1.0, false);
    assert_close(&output, &[1.0, 1.0, 0.5, 0.0, 0.25, 0.25, 0.125, 0.0], 1e-6);
}

#[test]
fn stereo_odd_length_last_sample_is_left() {
    let input = [1.0, 2.0, 0.0, 4.0, 0.5];
    let channel = EchoChannel { delay_samples: 1, feedback: 0.5 };
    let output = echo_stereo_interleaved(&input, channel, channel, 1.0, true);
    assert_close(&output, &[1.0, 2.0, 0.5, 5.0, 0.75], 1e-6);
}

#[test]
fn stereo_empty_is_empty() {
    let channel = EchoChannel { delay_samples: 1, feedback: 0.5 };
    assert!(echo_stereo_interleaved(&[], channel, channel, 1.0, false).is_empty());
}
