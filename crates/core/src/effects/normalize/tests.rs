//! Unit tests for Normalize target peak and gain computation.

use super::{normalize_gains, target_peak};

/// Returns whether two `f64` values agree within `1e-12`.
fn close(got: f64, want: f64) -> bool {
    (got - want).abs() <= 1e-12
}

/// Asserts that two slices match element-wise within `1e-12`.
fn all_close(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "got {got:?}, want {want:?}");
    assert!(got.iter().zip(want).all(|(g, w)| close(*g, *w)), "got {got:?}, want {want:?}");
}

#[test]
fn target_peak_percent() {
    assert!(close(target_peak(100.0, false), 1.0));
    assert!(close(target_peak(50.0, false), 0.5));
    assert!(close(target_peak(0.1, false), 0.001));
}

#[test]
fn target_peak_db() {
    assert!(close(target_peak(0.0, true), 1.0));
    assert!(close(target_peak(-6.0, true), 0.501_187_233_627_272_2));
    assert!(close(target_peak(-20.0, true), 0.1));
    assert!(close(target_peak(-60.0, true), 0.001));
}

#[test]
fn gains_equally_use_the_loudest_channel() {
    all_close(&normalize_gains(&[0.5, 0.25], 1.0, true), &[2.0, 2.0]);
    all_close(&normalize_gains(&[0.25, 0.5, 0.125], 0.5, true), &[1.0, 1.0, 1.0]);
}

#[test]
fn gains_separately_per_channel() {
    all_close(&normalize_gains(&[0.5, 0.25], 1.0, false), &[2.0, 4.0]);
    all_close(&normalize_gains(&[0.8], 0.4, false), &[0.5]);
    all_close(&normalize_gains(&[2.0], 1.0, false), &[0.5]);
}

#[test]
fn silent_channels_keep_gain_one() {
    all_close(&normalize_gains(&[0.0, 0.5], 1.0, false), &[1.0, 2.0]);
    all_close(&normalize_gains(&[0.0, 0.0], 1.0, true), &[1.0, 1.0]);
    all_close(&normalize_gains(&[0.0, 0.25], 1.0, true), &[4.0, 4.0]);
    all_close(&normalize_gains(&[], 1.0, true), &[]);
}
