//! Tests for configurable peak hold time, valley tracking, and repaint activity on `Levels`.

use super::*;

#[test]
fn a_longer_hold_time_keeps_the_dynamic_tick_up() {
    let mut l = Levels::new();
    l.set_hold_secs(3.0);
    assert_eq!(l.hold_secs(), 3.0);
    l.update([0.5, 0.0], 0.05);
    quiet(&mut l, 40);
    assert!(near(l.shown_hold_db(0), db(0.5)), "{}", l.shown_hold_db(0));
}

#[test]
fn a_shorter_hold_time_lets_it_fall_sooner() {
    let mut l = Levels::new();
    l.set_hold_secs(0.5);
    l.update([0.5, 0.0], 0.05);
    quiet(&mut l, 40);
    assert!(l.shown_hold_db(0) < -20.0, "{}", l.shown_hold_db(0));
}

#[test]
fn hold_time_is_clamped_and_bad_values_are_ignored() {
    let mut l = Levels::new();
    l.set_hold_secs(1000.0);
    assert_eq!(l.hold_secs(), MAX_HOLD_SECS);
    l.set_hold_secs(-2.0);
    assert_eq!(l.hold_secs(), 0.0);
    l.set_hold_secs(2.5);
    l.set_hold_secs(f32::NAN);
    assert_eq!(l.hold_secs(), 2.5);
    l.set_hold_secs(f32::INFINITY);
    assert_eq!(l.hold_secs(), 2.5);
}

#[test]
fn a_zero_hold_time_never_holds() {
    let mut l = Levels::new();
    l.set_hold_secs(0.0);
    l.update([0.5, 0.0], 0.05);
    quiet(&mut l, 40);
    assert!(l.shown_hold_db(0) < -20.0, "{}", l.shown_hold_db(0));
}

#[test]
fn valleys_are_the_lowest_level_seen_per_channel() {
    let mut l = Levels::new();
    assert_eq!(l.valley_db(0), None);
    l.update([0.5, 0.5], 0.05);
    assert!(near(l.valley_db(0).unwrap_or(0.0), db(0.5)));
    l.update([0.1, 0.4], 0.05);
    l.update([0.3, 0.2], 0.05);
    l.update([0.9, 0.9], 0.05);
    assert!(near(l.valley_db(0).unwrap_or(0.0), db(0.1)), "{:?}", l.valley_db(0));
    assert!(near(l.valley_db(1).unwrap_or(0.0), db(0.2)), "{:?}", l.valley_db(1));
}

#[test]
fn a_valley_never_goes_below_the_floor_and_silence_reads_the_floor() {
    let mut l = Levels::new();
    l.update([0.5, 0.001], 0.05);
    l.update([0.0, 0.5], 0.05);
    assert_eq!(l.valley_db(0), Some(FLOOR_DB));
    assert_eq!(l.valley_db(1), Some(FLOOR_DB));
}

#[test]
fn valleys_reset_by_themselves_and_with_reset() {
    let mut l = Levels::new();
    l.update([0.1, 0.1], 0.05);
    l.reset_valleys();
    assert_eq!(l.valley_db(0), None);
    assert_eq!(l.valley_db(1), None);
    l.update([0.3, 0.3], 0.05);
    assert!(near(l.valley_db(1).unwrap_or(0.0), db(0.3)));
    l.reset();
    assert_eq!(l.valley_db(0), None);
}

#[test]
fn bad_peaks_count_as_silence_and_channels_clamp() {
    let mut l = Levels::new();
    l.set_peak_mode(PeakMode::Static);
    l.update([f32::NAN, -1.0], 0.05);
    assert_eq!(l.shown_hold_db(0), SILENT_DB);
    assert_eq!(l.shown_hold_db(1), SILENT_DB);
    assert_eq!(l.valley_db(0), Some(FLOOR_DB));
    let mut l = Levels::new();
    l.set_peak_mode(PeakMode::Static);
    l.update([0.1, 0.5], 0.05);
    assert_eq!(l.shown_hold_db(9), l.shown_hold_db(1));
    assert_eq!(l.valley_db(9), l.valley_db(1));
}

#[test]
fn a_static_tick_does_not_keep_the_window_repainting() {
    let mut l = Levels::new();
    l.set_peak_mode(PeakMode::Static);
    l.update([0.5, 0.5], 0.05);
    assert!(l.active());
    quiet(&mut l, 400);
    assert!(!l.active());
}
