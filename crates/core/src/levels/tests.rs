use super::*;

fn db(x: f32) -> f32 {
    20.0 * x.log10()
}

#[test]
fn the_tap_keeps_the_largest_and_take_starts_over() {
    let tap = LevelTap::default();
    tap.record(0, 0.25);
    tap.record(0, 0.5);
    tap.record(0, 0.1);
    tap.record(1, 0.125);
    tap.record(2, 9.0);
    tap.record(1, f32::NAN);
    tap.record(1, -0.5);
    assert_eq!(tap.take(), [0.5, 0.125]);
    assert_eq!(tap.take(), [0.0, 0.0]);
}

#[test]
fn a_peak_shows_at_once_holds_then_falls_at_twenty_db_a_second() {
    let mut l = Levels::new();
    l.update([0.5, 0.0], 0.05);
    let r = l.reading(0);
    assert!((r.level_db - db(0.5)).abs() < 0.01, "{r:?}");
    assert!((r.hold_db - db(0.5)).abs() < 0.01);
    assert!(l.reading(1).level_db < -100.0, "the other channel is quiet");
    // Within the hold time the tick stays while the bar falls.
    for _ in 0..20 {
        l.update([0.0, 0.0], 0.05);
    }
    let r = l.reading(0);
    assert!((r.hold_db - db(0.5)).abs() < 0.01, "held for 1 s: {r:?}");
    assert!((r.level_db - (db(0.5) - 20.0)).abs() < 0.5, "fell about 20 dB in 1 s: {r:?}");
    // After the hold time the tick falls too, and nothing stays lit forever.
    for _ in 0..400 {
        l.update([0.0, 0.0], 0.05);
    }
    assert!(!l.active());
}

#[test]
fn the_clip_light_latches_until_reset() {
    let mut l = Levels::new();
    l.update([0.99, 1.0], 0.02);
    assert_eq!((l.reading(0).clipped, l.reading(1).clipped), (false, true));
    for _ in 0..500 {
        l.update([0.0, 0.0], 0.05);
    }
    assert!(l.reading(1).clipped, "still lit long after the signal fell");
    l.reset_clip();
    assert!(!l.reading(1).clipped);
}
