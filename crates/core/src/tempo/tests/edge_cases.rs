//! Reset, window-clamping, non-finite, backwards-timestamp, and overflow tests for `TapTempo`.

use super::*;

#[test]
fn reset_then_tap() {
    let mut tap_tempo = TapTempo::new();
    tap_tempo.tap(0.0);
    tap_tempo.reset();
    assert_eq!(tap_tempo.tap_count(), 0);
    assert_eq!(tap_tempo.tap(0.0), None);
    assert_eq!(tap_tempo.tap_count(), 1);
}

#[test]
fn tap_tempo_gap_reset() {
    let mut tap_tempo = TapTempo::new();
    tap_tempo.tap(0.0);
    tap_tempo.tap(500.0);
    // Gap of 2100ms > 2000ms reset gap should reset
    assert_eq!(tap_tempo.tap(2600.0), None);
    assert_eq!(tap_tempo.tap_count(), 1);
    assert_eq!(tap_tempo.tap(3100.0), Some(120.0));
}

#[test]
fn tap_tempo_sequence_0_500_1000_1500() {
    let mut tap_tempo = TapTempo::new();
    assert_eq!(tap_tempo.tap(0.0), None);
    assert_eq!(tap_tempo.tap(500.0), Some(120.0));
    assert_eq!(tap_tempo.tap(1000.0), Some(120.0));
    assert_eq!(tap_tempo.tap(1500.0), Some(120.0));
}

#[test]
fn tap_tempo_extreme_values() {
    let result = bpm_from_taps(&[-f64::MAX, 0.0, f64::MAX]);
    assert!(result.is_some_and(|bpm| bpm.is_finite() && bpm > 0.0));
}

#[test]
fn with_params_zero_or_one_window() {
    let mut tap_tempo = TapTempo::with_params(0, 2000.0);
    assert_eq!(tap_tempo.tap(0.0), None);
    assert_eq!(tap_tempo.tap(500.0), Some(120.0));
    assert_eq!(tap_tempo.tap(1000.0), Some(120.0));
    assert_eq!(tap_tempo.tap(1500.0), Some(120.0));
    assert_eq!(tap_tempo.tap_count(), 3);
}

#[test]
fn with_params_one_window_clamps_to_two() {
    let mut tap_tempo = TapTempo::with_params(1, 2000.0);
    assert_eq!(tap_tempo.tap(0.0), None);
    assert_eq!(tap_tempo.tap(500.0), Some(120.0));
    assert_eq!(tap_tempo.tap(1000.0), Some(120.0));
    assert_eq!(tap_tempo.tap(1500.0), Some(120.0));
    assert_eq!(tap_tempo.tap_count(), 3);
}

#[test]
fn with_params_max_window() {
    let mut tap_tempo = TapTempo::with_params(usize::MAX, 2000.0);
    assert_eq!(tap_tempo.tap(0.0), None);
    assert_eq!(tap_tempo.tap(500.0), Some(120.0));
    assert_eq!(tap_tempo.tap(1000.0), Some(120.0));
    assert_eq!(tap_tempo.tap(1500.0), Some(120.0));
    assert_eq!(tap_tempo.tap(2000.0), Some(120.0));
    assert_eq!(tap_tempo.tap_count(), 5);
}

#[test]
fn tap_infinity_and_neginfinity() {
    let mut tap_tempo = TapTempo::new();
    tap_tempo.tap(0.0);
    let count_before = tap_tempo.tap_count();
    tap_tempo.tap(f64::INFINITY);
    assert_eq!(tap_tempo.tap_count(), count_before);
    tap_tempo.tap(f64::NEG_INFINITY);
    assert_eq!(tap_tempo.tap_count(), count_before);
}

#[test]
fn backwards_timestamps() {
    let mut tap_tempo = TapTempo::new();
    assert_eq!(tap_tempo.tap(0.0), None);
    assert_eq!(tap_tempo.tap_count(), 1);
    assert_eq!(tap_tempo.tap(1000.0), Some(60.0));
    assert_eq!(tap_tempo.tap_count(), 2);
    assert_eq!(tap_tempo.tap(500.0), Some(120.0));
    assert_eq!(tap_tempo.tap_count(), 3);
    assert_eq!(tap_tempo.tap(2601.0), None);
    assert_eq!(tap_tempo.tap_count(), 1);
}

#[test]
fn extreme_finite_taps_overflowing_interval_is_none() {
    assert_eq!(bpm_from_taps(&[-f64::MAX, f64::MAX]), None);
}

#[test]
fn overflowing_interval_with_zero_interval_is_none() {
    assert_eq!(bpm_from_taps(&[-f64::MAX, f64::MAX, f64::MAX]), None);
}

#[test]
fn ordinary_taps_still_give_their_bpm_after_overflow_guard() {
    assert_eq!(bpm_from_taps(&[0.0, 500.0, 1000.0]), Some(120.0));
}
