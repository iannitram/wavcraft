//! A214: static/dynamic peak mode, settable hold time and valley tracking on `Levels`.

use wavcraft_core::levels::{FLOOR_DB, HOLD_SECS, Levels, MAX_HOLD_SECS, PeakMode, SILENT_DB};

#[path = "peak_modes/valleys.rs"]
mod valleys;

/// Converts a linear amplitude ratio to decibels.
fn db(x: f32) -> f32 {
    20.0 * x.log10()
}

/// Returns whether two dB readings are within `0.01` dB of each other.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// Feeds `updates` silent 50 ms frames into `l`.
fn quiet(l: &mut Levels, updates: usize) {
    for _ in 0..updates {
        l.update([0.0, 0.0], 0.05);
    }
}

#[test]
fn defaults_leave_the_old_behaviour() {
    let mut l = Levels::new();
    assert_eq!(l.peak_mode(), PeakMode::Dynamic);
    assert_eq!(l.hold_secs(), HOLD_SECS);
    assert_eq!(l.valley_db(0), None);
    assert_eq!(l.valley_db(1), None);
    l.update([0.5, 0.25], 0.05);
    quiet(&mut l, 50);
    for ch in 0..2 {
        assert_eq!(l.shown_hold_db(ch), l.reading(ch).hold_db);
    }
}

#[test]
fn dynamic_mode_lets_the_tick_fall() {
    let mut l = Levels::new();
    l.update([0.5, 0.0], 0.05);
    assert!(near(l.shown_hold_db(0), db(0.5)));
    quiet(&mut l, 400);
    assert!(l.shown_hold_db(0) < -50.0, "{}", l.shown_hold_db(0));
}

#[test]
fn static_mode_keeps_the_highest_peak_per_channel() {
    let mut l = Levels::new();
    l.set_peak_mode(PeakMode::Static);
    assert_eq!(l.peak_mode(), PeakMode::Static);
    l.update([0.2, 0.25], 0.05);
    l.update([0.5, 0.1], 0.05);
    l.update([0.1, 0.05], 0.05);
    quiet(&mut l, 400);
    assert!(near(l.shown_hold_db(0), db(0.5)), "{}", l.shown_hold_db(0));
    assert!(near(l.shown_hold_db(1), db(0.25)), "{}", l.shown_hold_db(1));
    // The meter's own tick still fell: only the shown tick is static.
    assert!(l.reading(0).hold_db < -50.0);
}

#[test]
fn static_peaks_are_tracked_while_dynamic_and_shown_on_switching() {
    let mut l = Levels::new();
    l.update([0.5, 0.0], 0.05);
    quiet(&mut l, 400);
    assert!(l.shown_hold_db(0) < -50.0);
    l.set_peak_mode(PeakMode::Static);
    assert!(near(l.shown_hold_db(0), db(0.5)), "{}", l.shown_hold_db(0));
    l.set_peak_mode(PeakMode::Dynamic);
    assert!(l.shown_hold_db(0) < -50.0);
}

#[test]
fn a_static_peak_starts_silent_and_resets() {
    let mut l = Levels::new();
    l.set_peak_mode(PeakMode::Static);
    assert_eq!(l.shown_hold_db(0), SILENT_DB);
    l.update([0.5, 0.5], 0.05);
    l.reset_static_peaks();
    assert_eq!(l.shown_hold_db(0), SILENT_DB);
    assert_eq!(l.shown_hold_db(1), SILENT_DB);
    l.update([0.25, 0.0], 0.05);
    assert!(near(l.shown_hold_db(0), db(0.25)));
    l.reset();
    assert_eq!(l.shown_hold_db(0), SILENT_DB);
}

#[test]
fn resetting_static_peaks_leaves_valleys_and_resetting_valleys_leaves_peaks() {
    let mut l = Levels::new();
    l.set_peak_mode(PeakMode::Static);
    l.update([0.5, 0.5], 0.05);
    l.update([0.1, 0.1], 0.05);
    l.reset_static_peaks();
    assert!(near(l.valley_db(0).unwrap_or(0.0), db(0.1)));
    l.update([0.5, 0.5], 0.05);
    l.reset_valleys();
    assert_eq!(l.valley_db(0), None);
    assert!(near(l.shown_hold_db(0), db(0.5)));
}
