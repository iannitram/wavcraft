//! Seek, marker jump, playhead stop, and forward playback plan tests.

use super::{looped, skipping, *};

#[test]
fn a_seek_inside_the_plan_lands_there() {
    assert_eq!(seek_target(&Plan::new(10.0, 100.0), 40.0), Some(40.0));
}

#[test]
fn a_seek_before_the_plan_lands_at_its_start() {
    assert_eq!(seek_target(&Plan::new(10.0, 100.0), 3.0), Some(10.0));
}

#[test]
fn a_seek_past_the_end_is_refused_unless_looping() {
    assert_eq!(seek_target(&Plan::new(10.0, 100.0), 150.0), None);
    assert_eq!(seek_target(&looped(10.0, 100.0), 105.0), Some(15.0));
}

#[test]
fn a_seek_into_the_skipped_part_lands_after_it() {
    assert_eq!(seek_target(&skipping(0.0, 100.0, 40.0, 60.0), 50.0), Some(60.0));
}

#[test]
fn marker_jumps_find_the_neighbour_in_each_direction() {
    let m = crate::Markers::default().with_added(100..100, None).unwrap().with_added(300..300, None).unwrap();
    assert_eq!(marker_jump(&m, 0, true), Some(100));
    assert_eq!(marker_jump(&m, 100, true), Some(300));
    assert_eq!(marker_jump(&m, 300, true), None);
    assert_eq!(marker_jump(&m, 300, false), Some(100));
    assert_eq!(marker_jump(&m, 100, false), None);
}

#[test]
fn playhead_stops_at_markers_and_selection_edges() {
    let m = crate::Markers::new().with_added(1_000..1_000, None).unwrap().with_added(9_000..9_000, None).unwrap();
    let sel = 4_000..6_000;
    // Forward from 0: each stop in turn, then nothing.
    let mut p = 0;
    let mut forward = Vec::new();
    while let Some(s) = playhead_stop(&m, &sel, p, true) {
        forward.push(s);
        p = s;
    }
    assert_eq!(forward, vec![1_000, 4_000, 6_000, 9_000]);
    assert_eq!(playhead_stop(&m, &sel, 9_000, true), None);
    // Backward from 9_500: each stop in turn, then nothing.
    let mut p = 9_500;
    let mut backward = Vec::new();
    while let Some(s) = playhead_stop(&m, &sel, p, false) {
        backward.push(s);
        p = s;
    }
    assert_eq!(backward, vec![9_000, 6_000, 4_000, 1_000]);
    assert_eq!(playhead_stop(&m, &sel, 1_000, false), None);
}

#[test]
fn previous_marker_during_play_skips_the_marker_just_passed() {
    let m = crate::Markers::new().with_added(100..100, None).unwrap().with_added(48_100..48_100, None).unwrap();
    // 14 frames past the second marker: the grace puts the search before it, so the first is found.
    let from = prev_search_from(48_114, 48_000);
    assert_eq!(marker_jump(&m, from, false), Some(100));
    // Well past it: that marker is the previous one.
    assert_eq!(marker_jump(&m, prev_search_from(96_000, 48_000), false), Some(48_100));
    assert_eq!(prev_search_from(10, 48_000), 0);
}

#[test]
fn a_plain_range_plays_to_its_end_and_finishes() {
    let p = Plan::new(10.0, 20.0);
    let mut w = 0;
    assert_eq!(p.advance(10.0, 4.0, &mut w), Some(14.0));
    assert_eq!(p.advance(14.0, 5.9, &mut w), Some(19.9));
    assert_eq!(p.advance(14.0, 6.0, &mut w), None, "reaching the end finishes");
    assert_eq!(p.advance(14.0, 600.0, &mut w), None);
    assert_eq!(w, 0);
    assert_eq!(p.normalize(5.0), Some(10.0), "before the start plays from the start");
}

#[test]
fn a_loop_wraps_and_keeps_the_overshoot() {
    let p = looped(100.0, 200.0);
    let mut w = 0;
    assert_eq!(p.normalize(230.0), Some(130.0));
    assert_eq!(p.advance(190.0, 25.0, &mut w), Some(115.0));
    assert_eq!(w, 1);
    // Many passes at once (a long gap between ticks) land in the same place.
    let mut w = 0;
    assert_eq!(p.advance(150.0, 1000.0 + 20.0, &mut w), Some(170.0));
    assert_eq!(w, 10);
    // Exactly the end is the start of the next pass.
    let mut w = 0;
    assert_eq!(p.advance(150.0, 50.0, &mut w), Some(100.0));
    assert_eq!(w, 1);
}

#[test]
fn the_skipped_part_is_jumped_not_played() {
    let p = skipping(0.0, 100.0, 40.0, 60.0);
    let mut w = 0;
    assert_eq!(p.period(), 80.0);
    assert_eq!(p.advance(30.0, 5.0, &mut w), Some(35.0));
    assert_eq!(p.advance(30.0, 10.0, &mut w), Some(60.0), "arrives at the skip's start and jumps");
    assert_eq!(p.advance(30.0, 15.0, &mut w), Some(65.0), "5 frames of the 15 after the jump");
    assert_eq!(p.advance(30.0, 70.0, &mut w), None, "10 + 60 reaches the end");
    assert_eq!(p.normalize(50.0), Some(60.0), "starting inside the skip");
    for pos in 0..100 {
        let n = p.normalize(f64::from(pos));
        assert!(n.is_some_and(|n| !(40.0..60.0).contains(&n)), "{pos} -> {n:?}");
    }
}

#[test]
fn a_loop_with_a_skip_goes_round_without_the_skip() {
    let mut p = skipping(0.0, 100.0, 40.0, 60.0);
    p.looping = true;
    let mut w = 0;
    assert_eq!(p.advance(90.0, 20.0, &mut w), Some(10.0));
    assert_eq!(w, 1);
    assert_eq!(p.advance(90.0, 20.0 + 80.0, &mut w), Some(10.0), "a whole extra pass");
    assert_eq!(w, 3);
}

#[test]
fn nothing_to_play_never_loops_forever() {
    let whole = Plan { looping: true, ..skipping(0.0, 50.0, 0.0, 80.0) };
    let mut w = 0;
    assert_eq!(whole.period(), 0.0);
    assert_eq!(whole.normalize(10.0), None);
    assert_eq!(whole.advance(10.0, 5.0, &mut w), None);
    assert_eq!(looped(5.0, 5.0).normalize(5.0), None);
    assert_eq!(Plan::new(0.0, 10.0).normalize(f64::NAN), None);
}
