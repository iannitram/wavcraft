//! Vertical row-height zoom, time/pixel conversions, and default `TimelineView` tests.

use wavcraft_core::multitrack::timeline::{MAX_TRACK_HEIGHT_PX, MIN_TRACK_HEIGHT_PX, TimelineView};

#[test]
fn vertical_zoom_steps_by_sixteen_pixels() {
    let mut v = TimelineView::default();
    assert_eq!(v.track_height_px, 80.0);
    v.zoom_vertical(1);
    assert_eq!(v.track_height_px, 96.0);
    v.zoom_vertical(2);
    assert_eq!(v.track_height_px, 128.0);
    v.zoom_vertical(-3);
    assert_eq!(v.track_height_px, 80.0);
    v.zoom_vertical(0);
    assert_eq!(v.track_height_px, 80.0);
    v.zoom_vertical(19);
    assert_eq!(v.track_height_px, 384.0);
}

#[test]
fn vertical_zoom_stops_at_the_limits() {
    let mut v = TimelineView::default();
    v.zoom_vertical(-4);
    assert_eq!(v.track_height_px, MIN_TRACK_HEIGHT_PX);
    v.zoom_vertical(-1);
    assert_eq!(v.track_height_px, 24.0);
    v.zoom_vertical(20);
    assert_eq!(v.track_height_px, 344.0);
    v.zoom_vertical(21);
    assert_eq!(v.track_height_px, MAX_TRACK_HEIGHT_PX);
    v.zoom_vertical(1);
    assert_eq!(v.track_height_px, 400.0);
    v.zoom_vertical(i32::MIN);
    assert_eq!(v.track_height_px, 24.0);
    v.zoom_vertical(i32::MAX);
    assert_eq!(v.track_height_px, 400.0);
}

#[test]
fn vertical_zoom_repairs_a_bad_height() {
    for (height, steps, want) in
        [(f64::NAN, 1, 96.0), (f64::INFINITY, 1, 96.0), (f64::NEG_INFINITY, -1, 64.0), (1000.0, 0, 400.0), (5.0, 0, 24.0), (100.0, 0, 100.0)]
    {
        let mut v = TimelineView { start_s: 0.0, seconds_per_px: 0.01, track_height_px: height };
        v.zoom_vertical(steps);
        assert_eq!(v.track_height_px, want, "height {height} steps {steps}");
    }
}

#[test]
fn time_and_pixel_convert_both_ways() {
    let v = TimelineView { start_s: 10.0, seconds_per_px: 0.5, track_height_px: 80.0 };
    assert_eq!(v.time_at(0.0), 10.0);
    assert_eq!(v.time_at(40.0), 30.0);
    assert_eq!(v.time_at(-4.0), 8.0);
    assert_eq!(v.x_of(10.0), 0.0);
    assert_eq!(v.x_of(30.0), 40.0);
    assert_eq!(v.x_of(5.0), -10.0);
    for x in [0.0, 17.0, 512.0, -30.0] {
        assert_eq!(v.x_of(v.time_at(x)), x);
    }
}

#[test]
fn a_zero_zoom_converts_with_the_closest_zoom() {
    let v = TimelineView { start_s: 0.0, seconds_per_px: 0.0, track_height_px: 80.0 };
    assert!((v.time_at(1000.0) - 0.5).abs() < 1e-9);
    assert!((v.x_of(1.0) - 2000.0).abs() < 1e-6);
    let nan = TimelineView { start_s: 0.0, seconds_per_px: f64::NAN, track_height_px: 80.0 };
    assert!((nan.time_at(1000.0) - 0.5).abs() < 1e-9);
}

#[test]
fn a_new_view_has_the_defaults() {
    let v = TimelineView::default();
    assert_eq!(v.start_s, 0.0);
    assert_eq!(v.seconds_per_px, 0.01);
    assert_eq!(v.track_height_px, 80.0);
}
