//! Transport request planning, stop behaviour, pre/post-roll, and viewport follow tests.

use super::{looped, *};
use crate::view::Viewport;

/// Builds a baseline playback `Request` for testing `plan_for`.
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
