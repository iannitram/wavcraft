//! Horizontal scroll and `clamp` repair tests for `TimelineView`.

use wavcraft_core::multitrack::timeline::{MIN_SECONDS_PER_PX, TimelineView};

use super::{END, W, zoomed2};

#[test]
fn scroll_moves_by_pixels() {
    let mut v = zoomed2();
    v.scroll_by(100.0, W, END);
    assert_eq!(v.start_s, 19.125);
    v.scroll_by(-100.0, W, END);
    assert_eq!(v.start_s, 16.0);
    v.scroll_by(-512.0, W, END);
    assert_eq!(v.start_s, 0.0);
}

#[test]
fn scroll_stops_at_zero() {
    let mut v = zoomed2();
    v.scroll_by(-1000.0, W, END);
    assert_eq!(v.start_s, 0.0);
}

#[test]
fn scroll_stops_a_little_past_the_end() {
    let mut v = zoomed2();
    v.scroll_by(1e6, W, END);
    assert_eq!(v.start_s, 33.25);
    assert_eq!(v.time_at(W), 65.25);
    let mut deeper = zoomed2();
    deeper.zoom_at(2.0, 0.0, W, END);
    deeper.scroll_by(1e6, W, END);
    assert_eq!(deeper.start_s, 48.625);
}

#[test]
fn scroll_ignores_a_bad_amount() {
    for dx in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut v = zoomed2();
        v.scroll_by(dx, W, END);
        assert_eq!(v, zoomed2(), "dx {dx}");
    }
}

#[test]
fn nothing_scrolls_while_the_whole_session_fits() {
    let mut v = TimelineView::fit(END, W);
    v.scroll_by(500.0, W, END);
    assert_eq!(v.start_s, 0.0);
    v.scroll_by(-500.0, W, END);
    assert_eq!(v.start_s, 0.0);
    let mut short = TimelineView { start_s: 0.0, seconds_per_px: 0.0625, track_height_px: 80.0 };
    short.scroll_by(100.0, W, 10.0);
    assert_eq!(short.start_s, 0.0);
}

#[test]
fn clamp_repairs_a_bad_view() {
    let fit = 0.0625;
    let cases = [
        (f64::NAN, 5.0, fit, 0.0),
        (0.0, 5.0, fit, 0.0),
        (-1.0, 5.0, fit, 0.0),
        (f64::INFINITY, 5.0, fit, 0.0),
        (10.0, 0.0, fit, 0.0),
        (0.0001, 0.0, MIN_SECONDS_PER_PX, 0.0),
        (0.03125, f64::NAN, 0.03125, 0.0),
        (0.03125, f64::INFINITY, 0.03125, 0.0),
        (0.03125, -5.0, 0.03125, 0.0),
        (0.03125, 1000.0, 0.03125, 33.25),
        (0.03125, 16.0, 0.03125, 16.0),
    ];
    for (n, (spp, start, want_spp, want_start)) in cases.into_iter().enumerate() {
        let mut v = TimelineView { start_s: start, seconds_per_px: spp, track_height_px: 300.0 };
        v.clamp(W, END);
        assert_eq!(v.seconds_per_px, want_spp, "case {n}");
        assert_eq!(v.start_s, want_start, "case {n}");
        assert_eq!(v.track_height_px, 300.0, "case {n}");
    }
}
