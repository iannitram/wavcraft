use super::*;
use crate::view::Viewport;

fn looped(start: f64, end: f64) -> Plan {
    Plan { looping: true, ..Plan::new(start, end) }
}

fn skipping(start: f64, end: f64, a: f64, b: f64) -> Plan {
    Plan { skip_start: a, skip_end: b, ..Plan::new(start, end) }
}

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

fn req() -> Request {
    Request {
        selection: 0..0,
        cursor: 0,
        frames: 1_000_000,
        view: 0.0..1000.0,
        rate: 48_000,
        looping: false,
        skip_selection: false,
        preroll: 0,
        postroll: 0,
    }
}

#[test]
fn play_starts_at_the_cursor_and_runs_to_the_end() {
    let r = Request { cursor: 5000, ..req() };
    assert_eq!(plan_for(&r), Some((Plan::new(5000.0, 1_000_000.0), 5000.0)));
    assert_eq!(plan_for(&Request { cursor: 1_000_000, ..req() }), None, "at the end: nothing to play");
}

#[test]
fn a_selection_is_played_and_looped_on_request() {
    let r = Request { selection: 100..900, cursor: 100, ..req() };
    assert_eq!(plan_for(&r), Some((Plan::new(100.0, 900.0), 100.0)));
    let l = Request { looping: true, ..r };
    assert_eq!(plan_for(&l), Some((looped(100.0, 900.0), 100.0)));
}

#[test]
fn loop_without_a_selection_loops_the_view_from_the_cursor_if_it_is_in_view() {
    let r = Request { looping: true, view: 2000.0..6000.0, cursor: 3000, ..req() };
    assert_eq!(plan_for(&r), Some((looped(2000.0, 6000.0), 3000.0)));
    let outside = Request { cursor: 10, ..r.clone() };
    assert_eq!(plan_for(&outside), Some((looped(2000.0, 6000.0), 2000.0)));
    // A view hanging over the end of the file is cut to the file.
    let over = Request { view: 900_000.0..2_000_000.0, cursor: 0, ..r };
    assert_eq!(plan_for(&over), Some((looped(900_000.0, 1_000_000.0), 900_000.0)));
}

#[test]
fn skip_selection_plays_from_before_to_after_the_selection() {
    let rate = 48_000;
    let r = Request { selection: 200_000..300_000, cursor: 200_000, skip_selection: true, rate, ..req() };
    let (plan, from) = plan_for(&r).unwrap_or((Plan::new(0.0, 0.0), -1.0));
    assert_eq!((plan.start, plan.end), (200_000.0 - 96_000.0, 300_000.0 + 96_000.0));
    assert_eq!((plan.skip_start, plan.skip_end), (200_000.0, 300_000.0));
    assert_eq!(from, plan.start);
    // Near the file's edges the lead-in and tail are cut to the file.
    let edge = Request { selection: 1000..2000, ..r.clone() };
    assert_eq!(plan_for(&edge).map(|(p, _)| p.start), Some(0.0));
    let tail = Request { selection: 999_000..1_000_000, ..r };
    assert_eq!(plan_for(&tail).map(|(p, _)| p.end), Some(1_000_000.0));
    // With no selection the option changes nothing.
    let none = Request { skip_selection: true, cursor: 7, ..req() };
    assert_eq!(plan_for(&none), Some((Plan::new(7.0, 1_000_000.0), 7.0)));
}

#[test]
fn stop_returns_the_cursor_to_the_start_unless_turned_off() {
    let mut t = Transport { play_start: 1234, ..Transport::default() };
    assert_eq!(t.cursor_after_stop(99_999), 1234, "Audition's default");
    t.return_on_stop = false;
    assert_eq!(t.cursor_after_stop(99_999), 99_999);
}

#[test]
fn the_view_follows_pagewise_or_centred() {
    let (width, total) = (1000.0f32, 1_000_000usize);
    let mut v = Viewport { start: 0.0, frames_per_px: 10.0 };
    follow_view(Follow::Page, &mut v, 5000.0, width, total);
    assert_eq!(v.start, 0.0, "in view: no move");
    follow_view(Follow::Page, &mut v, 10_000.0, width, total);
    assert_eq!(v.start, 10_000.0 - 500.0, "off the right edge: a new page with the playhead near its left");
    follow_view(Follow::Page, &mut v, 3000.0, width, total);
    assert_eq!(v.start, 3000.0 - 500.0, "back behind the view: a page back");
    follow_view(Follow::Center, &mut v, 400_000.0, width, total);
    assert_eq!(v.start, 400_000.0 - 5000.0);
    follow_view(Follow::Center, &mut v, 100.0, width, total);
    assert_eq!(v.start, 0.0, "centred at the start: clamped to the file");
}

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

#[test]
fn pre_and_post_roll_widen_a_selection_but_not_past_the_file() {
    let r = Request { selection: 5000..9000, cursor: 5000, preroll: 2000, postroll: 1000, ..req() };
    assert_eq!(plan_for(&r), Some((Plan::new(3000.0, 10_000.0), 3000.0)));
    let edge = Request { selection: 500..999_500, cursor: 500, preroll: 2000, postroll: 1000, ..req() };
    assert_eq!(plan_for(&edge), Some((Plan::new(0.0, 1_000_000.0), 0.0)));
    let off = Request { selection: 5000..9000, cursor: 5000, ..req() };
    assert_eq!(plan_for(&off), Some((Plan::new(5000.0, 9000.0), 5000.0)), "off: just the selection");
    // No selection: roll changes nothing.
    let cur = Request { cursor: 7, preroll: 2000, postroll: 1000, ..req() };
    assert_eq!(plan_for(&cur), Some((Plan::new(7.0, 1_000_000.0), 7.0)));
}

mod play_order_tests {
    use super::*;

    /// The file frames played, in order, by walking `position_after` one frame at a time.
    fn walk(plan: &Plan, from: f64, rev: bool, limit: usize) -> Vec<u64> {
        let mut out = Vec::new();
        let mut w = 0;
        while out.len() < limit {
            let Some(p) = plan.position_after(from, out.len() as f64, rev, &mut w) else { break };
            out.push(p.floor() as u64);
        }
        out
    }

    fn plans() -> Vec<Plan> {
        let mut skip = Plan::new(0.0, 100.0);
        skip.skip_start = 40.0;
        skip.skip_end = 60.0;
        vec![Plan::new(10.0, 50.0), skip, Plan { looping: true, ..Plan::new(10.0, 14.0) }]
    }

    #[test]
    fn frames_from_counts_exactly_what_the_walk_plays() {
        for plan in plans() {
            for rev in [false, true] {
                let from = if rev { plan.end - 1.0 } else { plan.start };
                let n = plan.frames_from(from, rev);
                let walked = walk(&plan, from, rev, 1000).len();
                if plan.looping {
                    assert!(n.is_infinite());
                    assert_eq!(walked, 1000);
                } else {
                    assert_eq!(n as usize, walked, "{plan:?} rev={rev}");
                }
            }
        }
        assert_eq!(Plan::new(5.0, 5.0).frames_from(5.0, false), 0.0);
    }

    #[test]
    fn run_len_never_crosses_a_jump() {
        for plan in plans() {
            for rev in [false, true] {
                let from = if rev { plan.end - 1.0 } else { plan.start };
                let order = walk(&plan, from, rev, 300);
                let mut q = 0;
                while q < order.len() {
                    let run = plan.run_len(order[q] as f64, rev) as usize;
                    for k in 1..run.min(order.len() - q) {
                        let want = if rev { order[q] - k as u64 } else { order[q] + k as u64 };
                        assert_eq!(order[q + k], want, "{plan:?} rev={rev} q={q} k={k}");
                    }
                    q += run;
                }
            }
        }
    }
}
