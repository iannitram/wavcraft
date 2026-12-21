//! Horizontal anchor-preserving zoom tests for `TimelineView`.

use wavcraft_core::multitrack::timeline::{MIN_SECONDS_PER_PX, TimelineView};

use super::{END, W, zoomed2};

#[test]
fn a_bad_width_counts_one_pixel_in_zoom() {
    for width in [0.0, f64::NAN, f64::INFINITY, -3.0] {
        let mut v = TimelineView::fit(END, width);
        v.zoom_at(2.0, 50.0, width, END);
        assert_eq!(v.seconds_per_px, 32.0, "width {width}");
        assert_eq!(v.start_s, 32.0, "width {width}");
    }
}

#[test]
fn zoom_in_around_the_middle_keeps_the_time_under_the_anchor() {
    let v = zoomed2();
    assert_eq!(v.seconds_per_px, 0.03125);
    assert_eq!(v.start_s, 16.0);
    assert_eq!(v.time_at(512.0), 32.0);
}

#[test]
fn zoom_in_at_the_edges_keeps_the_time_under_the_anchor() {
    let mut left = zoomed2();
    left.zoom_at(2.0, 0.0, W, END);
    assert_eq!(left.seconds_per_px, 0.015625);
    assert_eq!(left.start_s, 16.0);
    assert_eq!(left.time_at(0.0), 16.0);

    let mut right = TimelineView::fit(END, W);
    right.zoom_at(2.0, W, W, END);
    assert_eq!(right.seconds_per_px, 0.03125);
    assert_eq!(right.start_s, 32.0);
    assert_eq!(right.time_at(W), END);
}

#[test]
fn three_zoom_ins_hold_the_anchor() {
    let mut v = TimelineView::fit(END, W);
    for (n, start) in [8.0, 12.0, 14.0].into_iter().enumerate() {
        v.zoom_at(2.0, 256.0, W, END);
        assert_eq!(v.start_s, start, "step {n}");
        assert_eq!(v.time_at(256.0), 16.0, "step {n}");
    }
    assert_eq!(v.seconds_per_px, 0.0078125);
}

#[test]
fn zooming_out_undoes_zooming_in() {
    let mut v = zoomed2();
    v.zoom_at(0.5, 512.0, W, END);
    assert_eq!(v, TimelineView::fit(END, W));
}

#[test]
fn zoom_in_stops_at_the_closest_zoom() {
    let mut v = TimelineView::fit(END, W);
    v.zoom_at(1e6, 512.0, W, END);
    assert_eq!(v.seconds_per_px, MIN_SECONDS_PER_PX);
    assert!((v.time_at(512.0) - 32.0).abs() < 1e-9);
}

#[test]
fn zoom_out_stops_at_the_fit_level_and_scrolls_back_to_the_start() {
    let mut v = zoomed2();
    v.zoom_at(0.001, 256.0, W, END);
    assert_eq!(v.seconds_per_px, 0.0625);
    assert_eq!(v.start_s, 0.0);
}

#[test]
fn zoom_keeps_the_row_height() {
    let mut v = TimelineView::fit(END, W);
    v.track_height_px = 200.0;
    v.zoom_at(2.0, 100.0, W, END);
    v.scroll_by(10.0, W, END);
    assert_eq!(v.track_height_px, 200.0);
}

#[test]
fn a_bad_factor_changes_nothing() {
    for factor in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut v = zoomed2();
        v.zoom_at(factor, 300.0, W, END);
        assert_eq!(v, zoomed2(), "factor {factor}");
    }
}

#[test]
fn an_anchor_outside_the_width_is_pulled_in() {
    let mut before = zoomed2();
    before.zoom_at(2.0, -100.0, W, END);
    assert_eq!(before.start_s, 16.0);
    let mut after = zoomed2();
    after.zoom_at(2.0, 5000.0, W, END);
    assert_eq!(after.start_s, 32.0);
    for anchor in [f64::NAN, f64::INFINITY] {
        let mut v = zoomed2();
        v.zoom_at(2.0, anchor, W, END);
        assert_eq!(v.start_s, 16.0, "anchor {anchor}");
    }
}

#[test]
fn an_empty_session_stays_at_the_closest_zoom() {
    let mut v = TimelineView::fit(0.0, W);
    v.zoom_at(2.0, 100.0, W, 0.0);
    assert_eq!(v.seconds_per_px, MIN_SECONDS_PER_PX);
    assert_eq!(v.start_s, 0.0);
    v.scroll_by(500.0, W, 0.0);
    assert_eq!(v.start_s, 0.0);
}

#[test]
fn a_zero_width_does_not_break_zoom() {
    let mut v = TimelineView::fit(END, 0.0);
    v.zoom_at(2.0, 0.0, 0.0, END);
    assert_eq!(v.seconds_per_px, 32.0);
    assert_eq!(v.start_s, 0.0);
    let mut w = TimelineView::fit(END, 0.0);
    w.zoom_at(2.0, 50.0, 0.0, END);
    assert_eq!(w.start_s, 32.0);
    let mut s = TimelineView::fit(END, 0.0);
    s.scroll_by(10.0, 0.0, END);
    assert_eq!(s.start_s, 0.0);
}
