use super::*;

#[test]
fn two_taps_500ms_apart_is_120() {
    assert_eq!(bpm_from_taps(&[0.0, 500.0]), Some(120.0));
}

#[test]
fn fewer_than_two_taps_is_none() {
    assert_eq!(bpm_from_taps(&[]), None);
    assert_eq!(bpm_from_taps(&[100.0]), None);
}

#[test]
fn outlier_interval_does_not_move_median() {
    assert_eq!(bpm_from_taps(&[0.0, 500.0, 1000.0, 1500.0, 2500.0]), Some(120.0));
}

#[test]
fn even_count_uses_mean_of_middle_pair() {
    let result = bpm_from_taps(&[0.0, 400.0, 900.0, 1500.0, 2300.0]);
    assert!(result.is_some_and(|b| (b - 60000.0 / 550.0).abs() < 1e-9));
}

#[test]
fn unsorted_taps_are_sorted_first() {
    assert_eq!(bpm_from_taps(&[1500.0, 0.0, 1000.0, 500.0]), Some(120.0));
}

#[test]
fn non_finite_taps_are_dropped() {
    assert_eq!(bpm_from_taps(&[0.0, f64::NAN, 500.0, f64::INFINITY, 1000.0]), Some(120.0));
}

#[test]
fn zero_median_interval_is_none() {
    assert_eq!(bpm_from_taps(&[100.0, 100.0, 100.0]), None);
}

#[test]
fn unsorted_intervals_use_true_median() {
    assert_eq!(bpm_from_taps(&[0.0, 1000.0, 1100.0, 1600.0]), Some(120.0));
}

#[test]
fn tap_tempo_basic_functionality() {
    let mut tap_tempo = TapTempo::new();
    assert_eq!(tap_tempo.tap(0.0), None);
    assert_eq!(tap_tempo.tap(500.0), Some(120.0));
    assert_eq!(tap_tempo.tap(1000.0), Some(120.0));
    assert_eq!(tap_tempo.tap(1500.0), Some(120.0));
}

#[test]
fn tap_tempo_resets_after_gap() {
    let mut tap_tempo = TapTempo::new();
    tap_tempo.tap(0.0);
    tap_tempo.tap(500.0);
    // Gap of 2100ms > 2000ms reset gap should reset
    assert_eq!(tap_tempo.tap(2600.0), None);
    assert_eq!(tap_tempo.tap_count(), 1);
    assert_eq!(tap_tempo.tap(3100.0), Some(120.0));
}

#[test]
fn gap_of_exactly_window_does_not_reset() {
    let mut tap_tempo = TapTempo::new();
    tap_tempo.tap(0.0);
    assert_eq!(tap_tempo.tap(2000.0), Some(30.0));
}

#[test]
fn tap_tempo_custom_window() {
    let mut tap_tempo = TapTempo::with_params(3, 2000.0);
    tap_tempo.tap(0.0);
    tap_tempo.tap(1000.0);
    tap_tempo.tap(2000.0);
    tap_tempo.tap(3000.0);
    tap_tempo.tap(3500.0);
    tap_tempo.tap(4000.0);
    tap_tempo.tap(4500.0);
    assert_eq!(tap_tempo.tap(4500.0), Some(120.0));
    assert_eq!(tap_tempo.tap_count(), 4);
}

#[test]
fn tap_tempo_first_tap_returns_none() {
    let mut tap_tempo = TapTempo::new();
    assert_eq!(tap_tempo.tap(0.0), None);
    assert_eq!(tap_tempo.tap_count(), 1);
}

#[test]
fn nan_tap_leaves_count_unchanged() {
    let mut tap_tempo = TapTempo::new();
    tap_tempo.tap(0.0);
    let count_before = tap_tempo.tap_count();
    tap_tempo.tap(f64::NAN);
    assert_eq!(tap_tempo.tap_count(), count_before);
}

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
