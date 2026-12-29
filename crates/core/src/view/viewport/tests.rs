//! Unit tests for viewport coordinate mapping, zooming, panning, and ranges.

use super::*;

mod navigator;

const HOUR: usize = 48_000 * 3600;

#[test]
fn typed_view_values_move_and_zoom_the_view() {
    let mut v = Viewport::fit(HOUR, 1000.0);
    v.set_duration(48_000 * 60, 1000.0, HOUR);
    assert!((v.end(1000.0) - v.start - 48_000.0 * 60.0).abs() < 1.0);
    v.set_start(48_000 * 600, 1000.0, HOUR);
    assert_eq!(v.start, 48_000.0 * 600.0);
    v.set_end(48_000 * 1200, 1000.0, HOUR);
    assert!((v.end(1000.0) - 48_000.0 * 1200.0).abs() < 1.0);
    v.set_end(HOUR * 2, 1000.0, HOUR);
    assert!(v.end(1000.0) <= HOUR as f64 + 1.0, "kept inside the file");
}

#[test]
fn fit_shows_the_whole_file() {
    let v = Viewport::fit(HOUR, 1200.0);
    assert_eq!(v.start, 0.0);
    assert!((v.end(1200.0) - HOUR as f64).abs() < 1e-3);
    assert!((v.frame_at(600.0) - HOUR as f64 / 2.0).abs() < 1e-3);
    assert!((v.x_of(HOUR as f64 / 4.0) - 300.0).abs() < 1e-3);
}

#[test]
fn zoom_keeps_the_frame_under_the_cursor() {
    let mut v = Viewport::fit(HOUR, 1200.0);
    let under = v.frame_at(900.0);
    for _ in 0..10 {
        v.zoom_at(1.5, 900.0, 1200.0, HOUR);
        assert!((v.frame_at(900.0) - under).abs() < 1.0, "{} vs {under}", v.frame_at(900.0));
    }
    assert!(v.frames_per_px < Viewport::fit(HOUR, 1200.0).frames_per_px / 50.0);
    // All the way out again: back to the whole file, never past it.
    for _ in 0..40 {
        v.zoom_at(0.5, 900.0, 1200.0, HOUR);
    }
    assert_eq!(v, Viewport::fit(HOUR, 1200.0));
}

#[test]
fn zoom_and_scroll_stop_at_the_limits() {
    let mut v = Viewport::fit(HOUR, 1200.0);
    for _ in 0..200 {
        v.zoom_at(2.0, 0.0, 1200.0, HOUR);
    }
    assert_eq!(v.frames_per_px, 1.0 / 16.0, "closest zoom is 16 px per frame");
    v.scroll_by(-1e9, 1200.0, HOUR);
    assert_eq!(v.start, 0.0);
    v.scroll_by(1e12, 1200.0, HOUR);
    assert!((v.end(1200.0) - HOUR as f64).abs() < 1e-6, "{}", v.end(1200.0));
    // Bad numbers leave a usable view behind.
    v.zoom_at(f64::NAN, 10.0, 1200.0, HOUR);
    v.zoom_at(0.0, 10.0, 1200.0, HOUR);
    v.scroll_by(f32::NAN, 1200.0, HOUR);
    let mut broken = Viewport { start: f64::NAN, frames_per_px: -3.0 };
    broken.clamp(1200.0, HOUR);
    assert_eq!(broken, Viewport::fit(HOUR, 1200.0));
    // A file shorter than the window still fits and cannot scroll.
    let mut tiny = Viewport::fit(10, 1200.0);
    tiny.scroll_by(500.0, 1200.0, 10);
    assert_eq!(tiny.start, 0.0);
}

#[test]
fn reveal_scrolls_only_when_the_frame_is_off_screen() {
    let mut v = Viewport { start: 100_000.0, frames_per_px: 100.0 };
    let before = v;
    v.reveal(150_000.0, 1000.0, HOUR);
    assert_eq!(v, before, "already visible");
    v.reveal(50_000.0, 1000.0, HOUR);
    assert!(v.start < 50_000.0 && v.end(1000.0) > 50_000.0);
    v.reveal(900_000.0, 1000.0, HOUR);
    assert!(v.start < 900_000.0 && v.end(1000.0) > 900_000.0);
}

#[test]
fn hand_drag_moves_the_picture_with_the_pointer() {
    let mut v = Viewport { start: 100_000.0, frames_per_px: 100.0 };
    v.drag_by(50.0, 1000.0, HOUR);
    assert_eq!(v.start, 95_000.0, "drag right: earlier audio");
    v.drag_by(-50.0, 1000.0, HOUR);
    assert_eq!(v.start, 100_000.0);
    v.drag_by(1e9, 1000.0, HOUR);
    assert_eq!(v.start, 0.0, "stops at the start");
    v.drag_by(-1e12, 1000.0, HOUR);
    assert!((v.end(1000.0) - HOUR as f64).abs() < 1e-6, "stops at the end");
}

#[test]
fn zoom_click_keeps_the_clicked_frame_under_the_pointer() {
    let mut v = Viewport::fit(HOUR, 1200.0);
    let frame = 1_000_000.0;
    let x = v.x_of(frame);
    v.zoom_click(frame, false, 1200.0, HOUR);
    assert!((v.x_of(frame) - x).abs() < 1e-3);
    assert!((v.frames_per_px - Viewport::fit(HOUR, 1200.0).frames_per_px / 2.0).abs() < 1e-9);
    v.zoom_click(frame, true, 1200.0, HOUR);
    assert_eq!(v, Viewport::fit(HOUR, 1200.0), "out again is the whole file");
}

#[test]
fn zoom_to_range_fills_the_view() {
    let mut v = Viewport::fit(HOUR, 1200.0);
    v.zoom_to_range(480_000.0, 240_000.0, 1200.0, HOUR);
    assert!((v.start - 240_000.0).abs() < 1e-6 && (v.end(1200.0) - 480_000.0).abs() < 1e-6);
    // Past the file's ends it is clipped to the file.
    v.zoom_to_range(-5_000.0, 96_000.0, 1200.0, HOUR);
    assert_eq!(v.start, 0.0);
    assert!((v.end(1200.0) - 96_000.0).abs() < 1e-6);
    // Empty or bad ranges change nothing.
    let before = v;
    v.zoom_to_range(500.0, 500.0, 1200.0, HOUR);
    v.zoom_to_range(f64::NAN, 10.0, 1200.0, HOUR);
    assert_eq!(v, before);
    // Tiny ranges stop at the closest zoom, centred on the range.
    v.zoom_to_range(100_000.0, 100_002.0, 1200.0, HOUR);
    assert_eq!(v.frames_per_px, 1.0 / 16.0);
    assert!((v.frame_at(600.0) - 100_001.0).abs() < 1e-6);
}

#[test]
fn set_range_shows_exactly_the_range_asked_for() {
    let mut v = Viewport::fit(HOUR, 1200.0);
    v.set_range(1_000_000.0, 2_200_000.0, 1200.0, HOUR);
    assert_eq!(v.start, 1_000_000.0);
    assert!((v.end(1200.0) - 2_200_000.0).abs() < 1e-6);
    let before = v;
    v.set_range(5.0, 5.0, 1200.0, HOUR);
    v.set_range(f64::NAN, 9.0, 1200.0, HOUR);
    assert_eq!(v, before, "bad ranges change nothing");
    // Past the end or too tight: clamped like any other zoom.
    v.set_range(HOUR as f64 - 10.0, HOUR as f64 + 1e6, 1200.0, HOUR);
    assert!(v.end(1200.0) <= HOUR as f64 + 1e-6);
    v.set_range(100.0, 100.5, 1200.0, HOUR);
    assert_eq!(v.frames_per_px, 1.0 / 16.0);
}
