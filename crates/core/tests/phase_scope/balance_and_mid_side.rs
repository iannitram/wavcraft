//! Tests for `balance` and `mid_side_rms_db` calculations.

use super::*;

// ---- balance ----

#[test]
fn left_only_is_minus_one_and_right_only_is_plus_one() {
    assert_eq!(balance(&[0.5, -0.5], &[0.0, 0.0]), -1.0);
    assert_eq!(balance(&[0.0, 0.0], &[0.5, -0.5]), 1.0);
}

#[test]
fn equal_levels_are_centred_whatever_the_phase() {
    assert_eq!(balance(&[0.3, -0.2], &[0.3, -0.2]), 0.0);
    assert_eq!(balance(&[1.0, -1.0], &[-1.0, 1.0]), 0.0);
}

#[test]
fn balance_follows_the_rms_ratio() {
    // rms 1 and 3: (3 - 1) / (3 + 1) = 0.5.
    assert_eq!(balance(&[1.0, -1.0], &[3.0, -3.0]), 0.5);
    assert_eq!(balance(&[3.0, -3.0], &[1.0, -1.0]), -0.5);
}

#[test]
fn balance_uses_rms_not_peak() {
    // Left peaks at 2 but its rms is sqrt(2); right rms is 1: (1 - sqrt2) / (1 + sqrt2).
    let got = balance(&[2.0, 0.0], &[1.0, -1.0]);
    close(got, (1.0 - 2.0_f32.sqrt()) / (1.0 + 2.0_f32.sqrt()), 1e-6);
}

#[test]
fn silence_and_empty_input_are_centred() {
    assert_eq!(balance(&[0.0; 4], &[0.0; 4]), 0.0);
    assert_eq!(balance(&[], &[]), 0.0);
    assert_eq!(balance(&[1.0], &[]), 0.0);
    assert_eq!(balance(&[], &[1.0]), 0.0);
}

#[test]
fn balance_uses_the_common_prefix() {
    assert_eq!(balance(&[1.0, -1.0, 100.0], &[3.0, -3.0]), 0.5);
    assert_eq!(balance(&[1.0, -1.0], &[3.0, -3.0, 100.0]), 0.5);
}

#[test]
fn balance_ignores_samples_that_are_not_finite() {
    // Counted as 0, the channels are [0, 3] and [3, 0]: equal rms.
    assert_eq!(balance(&[f32::INFINITY, 3.0], &[3.0, f32::NAN]), 0.0);
    // A lone bad sample in an otherwise silent pair is silence, not a level.
    assert_eq!(balance(&[f32::NAN, 0.0], &[0.0, 0.0]), 0.0);
    assert_eq!(balance(&[0.0, 0.0], &[f32::NEG_INFINITY, 0.0]), 0.0);
}

// ---- mid_side_rms_db ----

#[test]
fn identical_channels_are_all_mid() {
    // mid = [1, -1] (rms 1 = 0 dB), side = 0 (floor).
    assert_eq!(mid_side_rms_db(&[1.0, -1.0], &[1.0, -1.0]), (0.0, -120.0));
}

#[test]
fn inverted_channels_are_all_side() {
    assert_eq!(mid_side_rms_db(&[1.0, -1.0], &[-1.0, 1.0]), (-120.0, 0.0));
}

#[test]
fn one_channel_only_splits_half_and_half() {
    // mid = side = [0.5, -0.5]: 20 log10(0.5) = -6.0206 dB each.
    for (left, right) in [([1.0_f32, -1.0], [0.0_f32, 0.0]), ([0.0, 0.0], [1.0, -1.0])] {
        let (mid, side) = mid_side_rms_db(&left, &right);
        close(mid, -6.0206, 1e-4);
        close(side, -6.0206, 1e-4);
    }
}

#[test]
fn mid_and_side_levels_are_told_apart() {
    // l = [3, 1], r = [1, -1]: mid = [2, 0] (rms sqrt2 = +3.0103 dB), side = [1, 1] (rms 1 = 0 dB).
    let (mid, side) = mid_side_rms_db(&[3.0, 1.0], &[1.0, -1.0]);
    close(mid, 3.0103, 1e-4);
    close(side, 0.0, 1e-4);
}

#[test]
fn the_level_follows_the_amplitude() {
    let (mid, side) = mid_side_rms_db(&[0.1, -0.1], &[0.1, -0.1]);
    close(mid, -20.0, 1e-4);
    assert_eq!(side, -120.0);
}

#[test]
fn levels_never_go_below_the_floor() {
    assert_eq!(FLOOR_DB, -120.0);
    // 1e-9 would be -180 dB; 1e-5 is -100 dB, above the floor.
    assert_eq!(mid_side_rms_db(&[1e-9, -1e-9], &[1e-9, -1e-9]), (-120.0, -120.0));
    let (mid, side) = mid_side_rms_db(&[1e-5, -1e-5], &[1e-5, -1e-5]);
    close(mid, -100.0, 1e-3);
    assert_eq!(side, -120.0);
}

#[test]
fn silence_and_empty_input_sit_on_the_floor() {
    assert_eq!(mid_side_rms_db(&[0.0; 4], &[0.0; 4]), (-120.0, -120.0));
    assert_eq!(mid_side_rms_db(&[], &[]), (-120.0, -120.0));
    assert_eq!(mid_side_rms_db(&[1.0], &[]), (-120.0, -120.0));
}

#[test]
fn mid_side_uses_the_common_prefix() {
    assert_eq!(mid_side_rms_db(&[1.0, -1.0, 100.0], &[1.0, -1.0]), (0.0, -120.0));
    assert_eq!(mid_side_rms_db(&[1.0, -1.0], &[1.0, -1.0, 100.0]), (0.0, -120.0));
}

#[test]
fn mid_side_ignores_samples_that_are_not_finite() {
    // Counted as 0: left = right = [0, 1]: mid = [0, 1] (rms sqrt(0.5) = -3.0103 dB), side = 0.
    let (mid, side) = mid_side_rms_db(&[f32::INFINITY, 1.0], &[f32::INFINITY, 1.0]);
    close(mid, -3.0103, 1e-4);
    assert_eq!(side, -120.0);
}
