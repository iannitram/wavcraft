//! Fit-level and `max_start_s` bounds tests for `TimelineView`.

use wavcraft_core::multitrack::timeline::{DEFAULT_TRACK_HEIGHT_PX, MIN_SECONDS_PER_PX, TimelineView, fit_seconds_per_px, max_start_s};

use super::{END, W};

#[test]
fn fit_puts_the_whole_session_in_the_width() {
    let v = TimelineView::fit(END, W);
    assert_eq!(v.start_s, 0.0);
    assert_eq!(v.seconds_per_px, 0.0625);
    assert_eq!(v.track_height_px, DEFAULT_TRACK_HEIGHT_PX);
    assert_eq!(v.time_at(W), END);
    assert_eq!(v.time_at(512.0), 32.0);
    assert_eq!(v.x_of(32.0), 512.0);
}

#[test]
fn fit_of_an_empty_or_bad_session_uses_the_closest_zoom() {
    for end in [0.0, -5.0, f64::NAN, f64::INFINITY, 0.1] {
        let v = TimelineView::fit(end, 1000.0);
        assert_eq!(v.seconds_per_px, MIN_SECONDS_PER_PX, "end {end}");
        assert_eq!(v.start_s, 0.0, "end {end}");
    }
}

#[test]
fn fit_of_a_zero_or_bad_width_counts_one_pixel() {
    for width in [0.0, -10.0, f64::NAN, f64::INFINITY] {
        let v = TimelineView::fit(END, width);
        assert_eq!(v.seconds_per_px, 64.0, "width {width}");
        assert_eq!(v.start_s, 0.0, "width {width}");
    }
}

#[test]
fn the_fit_level_values() {
    assert_eq!(fit_seconds_per_px(64.0, 1024.0), 0.0625);
    assert_eq!(fit_seconds_per_px(100.0, 2.0), 50.0);
    assert_eq!(fit_seconds_per_px(0.0, 1024.0), MIN_SECONDS_PER_PX);
    assert_eq!(fit_seconds_per_px(-5.0, 1024.0), MIN_SECONDS_PER_PX);
    assert_eq!(fit_seconds_per_px(f64::NAN, 1024.0), MIN_SECONDS_PER_PX);
    assert_eq!(fit_seconds_per_px(0.1, 1000.0), MIN_SECONDS_PER_PX);
    assert_eq!(fit_seconds_per_px(64.0, 0.0), 64.0);
    assert_eq!(fit_seconds_per_px(64.0, f64::NAN), 64.0);
}

#[test]
fn the_furthest_start_values() {
    // Whole session fits (visible 64 s, session 64 s): no scrolling.
    assert_eq!(max_start_s(0.0625, 1024.0, 64.0), 0.0);
    assert_eq!(max_start_s(0.0625, 1024.0, 10.0), 0.0);
    // Visible exactly the session: still none; a little longer: end - visible + 40 px.
    assert_eq!(max_start_s(0.5, 100.0, 50.0), 0.0);
    assert_eq!(max_start_s(0.5, 100.0, 50.5), 20.5);
    // Zoomed in: 64 - 32 + 40 * 0.03125.
    assert_eq!(max_start_s(0.03125, 1024.0, 64.0), 33.25);
    assert_eq!(max_start_s(0.5, 100.0, 1000.0), 970.0);
    // A zero width counts one pixel: 1000 - 0.5 + 40 * 0.5.
    assert_eq!(max_start_s(0.5, 0.0, 1000.0), 1019.5);
    assert_eq!(max_start_s(0.5, 100.0, f64::NAN), 0.0);
    assert_eq!(max_start_s(0.5, 100.0, -5.0), 0.0);
}

#[test]
fn the_furthest_start_repairs_bad_inputs() {
    assert_eq!(max_start_s(0.5, 100.0, f64::INFINITY), 0.0);
    assert_eq!(max_start_s(0.5, f64::INFINITY, 1000.0), 1019.5);
    assert_eq!(max_start_s(0.5, f64::NAN, 1000.0), 1019.5);
    // A bad zoom counts as the closest zoom: 1000 - 100 * 0.0005 + 40 * 0.0005.
    for spp in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!((max_start_s(spp, 100.0, 1000.0) - 999.97).abs() < 1e-9, "spp {spp}");
    }
}

#[test]
fn a_fit_view_never_scrolls_even_when_the_float_product_is_a_hair_short() {
    // For these sizes `(end / width) * width` comes out just below `end`.
    for (end, width) in [(123.0, 1920.0), (123.0, 777.0), (61.0, 7.0)] {
        let mut v = TimelineView::fit(end, width);
        assert_eq!(max_start_s(v.seconds_per_px, width, end), 0.0, "end {end} width {width}");
        v.scroll_by(100.0, width, end);
        assert_eq!(v.start_s, 0.0, "end {end} width {width}");
    }
}
