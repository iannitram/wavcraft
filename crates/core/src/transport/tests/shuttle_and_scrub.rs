//! Backward playback, shuttle, scrub, and grain playback tests.

use super::{looped, skipping, *};

#[test]
fn backward_play_walks_down_wraps_and_finishes() {
    let p = Plan::new(100.0, 200.0);
    let mut w = 0;
    assert_eq!(p.advance_signed(150.0, -20.0, &mut w), Some(130.0));
    assert_eq!(p.advance_signed(150.0, -50.0, &mut w), Some(100.0), "the start itself is still played");
    assert_eq!(p.advance_signed(150.0, -51.0, &mut w), None, "going past it finishes");
    assert_eq!(p.normalize_rev(200.0), Some(200.0 - 1e-6), "the end itself is just inside");
    let l = looped(100.0, 200.0);
    assert!(l.advance_signed(110.0, -25.0, &mut w).is_some_and(|v| (v - 185.0).abs() < 1e-3));
    assert_eq!(w, 1);
    let mut w = 0;
    assert_eq!(l.advance_signed(150.0, -1020.0, &mut w).map(|v| v.round()), Some(130.0));
    assert_eq!(w, 10);
    assert_eq!(p.advance_signed(120.0, 5.0, &mut w), Some(125.0), "a positive delta is forward");
}

#[test]
fn backward_play_jumps_the_skipped_part() {
    let p = skipping(0.0, 100.0, 40.0, 60.0);
    let mut w = 0;
    assert_eq!(p.advance_signed(70.0, -5.0, &mut w), Some(65.0));
    let at = p.advance_signed(70.0, -15.0, &mut w).unwrap_or(-1.0);
    assert!((at - 35.0).abs() < 1e-3, "10 down to the skip's end, 5 more below its start: {at}");
    assert!(p.normalize_rev(50.0).is_some_and(|v| v < 40.0), "starting inside the skip");
    for pos in 0..100 {
        let n = p.normalize_rev(f64::from(pos));
        assert!(n.is_some_and(|n| !(40.0..60.0).contains(&n)), "{pos} -> {n:?}");
    }
}

#[test]
fn l_steps_the_speed_up_j_the_same_backwards_k_stops() {
    let mut s = Shuttle::default();
    assert_eq!(s.speed(), 0.0);
    let mut seen = Vec::new();
    for _ in 0..6 {
        s.forward();
        seen.push(s.speed());
    }
    assert_eq!(seen, [1.0, 2.0, 4.0, 8.0, 8.0, 8.0], "the top speed stays");
    s.backward();
    assert_eq!(s.speed(), -1.0, "from forward, J starts backward at 1x");
    s.backward();
    s.backward();
    assert_eq!(s.speed(), -4.0);
    s.stop();
    assert!(!s.active() && s.speed() == 0.0);
    s.nudge_held(1);
    assert_eq!(s.speed(), NUDGE_SPEED);
    s.nudge_held(-1);
    assert_eq!(s.speed(), -NUDGE_SPEED);
    s.forward();
    assert_eq!((s.speed(), s.nudge), (1.0, 0), "a plain L ends the nudge");
}

#[test]
fn the_speed_readout() {
    assert_eq!(speed_label(1.0), "1x");
    assert_eq!(speed_label(-2.0), "-2x");
    assert_eq!(speed_label(0.25), "0.25x");
    assert_eq!(speed_label(0.0), "0x");
    assert_eq!(speed_label(8.0), "8x");
}

#[test]
fn a_shuttle_starts_from_the_selection_or_the_whole_file() {
    let none = 500..500;
    let (p, from) = shuttle_plan(&none, 500, 1000, false, false).expect("plan");
    assert_eq!((p.start, p.end, from), (0.0, 1000.0, 500.0));
    let (p, from) = shuttle_plan(&none, 500, 1000, false, true).expect("plan");
    assert_eq!((p.start, p.end, from), (0.0, 1000.0, 499.0), "backward runs down to the file's start");
    let (p, from) = shuttle_plan(&(200..300), 0, 1000, true, true).expect("plan");
    assert_eq!((p.start, p.end, from, p.looping), (200.0, 300.0, 299.0, true));
    assert!(shuttle_plan(&(0..0), 0, 1000, false, true).is_none(), "nothing before the start");
    assert!(shuttle_plan(&(1000..1000), 1000, 1000, false, false).is_none(), "nothing after the end");
}

#[test]
fn scrub_speed_follows_the_drag() {
    let mut s = Scrub::default();
    assert_eq!(s.touch(1000.0, 0.0, 1000), 1.0, "the first touch plays at 1x");
    assert!((s.touch(1100.0, 0.1, 1000) - 1.0).abs() < 1e-9, "100 frames in 0.1 s at 1 kHz");
    assert_eq!(s.touch(1500.0, 0.2, 1000), SCRUB_MAX_SPEED.min(4.0), "4x, clamped");
    assert!((s.touch(1400.0, 0.3, 1000) + 1.0).abs() < 1e-9, "backward");
    assert_eq!(s.touch(1399.0, 0.4, 1000), -SCRUB_MIN_SPEED, "a crawl is still heard");
    assert_eq!(s.touch(1399.0, 0.5, 1000), SCRUB_MIN_SPEED, "held still");
    s.end();
    assert_eq!(s.touch(0.0, 9.0, 1000), 1.0);
}

#[test]
fn grains_run_forward_or_down_from_the_playhead() {
    let (p, from) = grain_plan(1000.0, 1.0, 48_000, 100_000).expect("grain");
    assert_eq!((p.start, from), (1000.0, 1000.0));
    assert!((p.end - p.start - 3840.0).abs() < 1.0, "80 ms at 48 kHz");
    let (p, from) = grain_plan(10_000.0, -2.0, 48_000, 100_000).expect("grain");
    assert_eq!(p.end, 10_000.0);
    assert_eq!(from, 9999.0);
    assert!((p.end - p.start - 7680.0).abs() < 1.0, "twice as much file");
    assert!(grain_plan(0.0, -1.0, 48_000, 100_000).is_none(), "nothing behind the start");
    assert!(grain_plan(100_000.0, 1.0, 48_000, 100_000).is_none(), "nothing after the end");
    assert_eq!(grain_gain(0.0, 0.0, 1000.0, 100.0), 0.0);
    assert_eq!(grain_gain(50.0, 0.0, 1000.0, 100.0), 0.5);
    assert_eq!(grain_gain(500.0, 0.0, 1000.0, 100.0), 1.0);
    assert_eq!(grain_gain(975.0, 0.0, 1000.0, 100.0), 0.25);
}
