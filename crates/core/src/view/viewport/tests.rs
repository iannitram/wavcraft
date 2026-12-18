use super::*;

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

#[test]
fn the_navigator_handle_is_the_visible_part_of_the_bar() {
    let mut v = Viewport::fit(HOUR, 1000.0);
    assert_eq!(v.nav_handle(1000.0, 500.0, HOUR), (0.0, 500.0));
    v.set_range(HOUR as f64 / 4.0, HOUR as f64 / 2.0, 1000.0, HOUR);
    let (l, r) = v.nav_handle(1000.0, 400.0, HOUR);
    assert!((l - 100.0).abs() < 1e-3 && (r - 200.0).abs() < 1e-3, "{l} {r}");
}

#[test]
fn navigator_clicks_and_drags_scroll_and_zoom() {
    let (view_px, nav_px) = (1000.0_f32, 400.0_f32);
    let mut v = Viewport::fit(HOUR, view_px);
    v.set_range(HOUR as f64 * 0.25, HOUR as f64 * 0.5, view_px, HOUR);
    let span = v.end(view_px) - v.start;
    // A click outside the handle centres the view there, same zoom.
    v.nav_jump(300.0, view_px, nav_px, HOUR);
    assert!((v.start + span / 2.0 - HOUR as f64 * 0.75).abs() < 1.0);
    assert!((v.end(view_px) - v.start - span).abs() < 1e-3);
    // Jumping to the far end stops at the end of the file.
    v.nav_jump(400.0, view_px, nav_px, HOUR);
    assert!((v.end(view_px) - HOUR as f64).abs() < 1e-3);
    // Dragging the body by 40 bar pixels moves the view by a tenth of the file.
    v.set_range(HOUR as f64 * 0.25, HOUR as f64 * 0.5, view_px, HOUR);
    let handle = v.nav_handle(view_px, nav_px, HOUR);
    let grab = (150.0 / f64::from(nav_px)) * HOUR as f64 - v.start;
    assert_eq!(nav_hit(handle, 150.0, 5.0), Some(NavPart::Body));
    v.nav_drag(NavPart::Body, 190.0, grab, view_px, nav_px, HOUR);
    assert!((v.start - HOUR as f64 * 0.35).abs() < 1.0, "{}", v.start);
    assert!((v.end(view_px) - v.start - span).abs() < 1e-3, "scrolling keeps the zoom");
    // The left edge zooms and the right end stays.
    let end = v.end(view_px);
    v.nav_drag(NavPart::Left, 100.0, 0.0, view_px, nav_px, HOUR);
    assert!((v.start - HOUR as f64 * 0.25).abs() < 1.0);
    assert!((v.end(view_px) - end).abs() < 1.0);
    // The right edge zooms and the left end stays; crossing over keeps a minimum width.
    let start = v.start;
    v.nav_drag(NavPart::Right, 399.0, 0.0, view_px, nav_px, HOUR);
    assert_eq!(v.start, start);
    assert!(v.end(view_px) > HOUR as f64 * 0.99);
    v.nav_drag(NavPart::Right, 0.0, 0.0, view_px, nav_px, HOUR);
    assert!(v.end(view_px) > v.start && v.frames_per_px >= 1.0 / 16.0);
    v.nav_drag(NavPart::Body, f32::NAN, 0.0, view_px, nav_px, HOUR);
    assert!(v.start.is_finite());
}

#[test]
fn navigator_hit_testing_finds_edges_body_and_outside() {
    let handle = (100.0, 200.0);
    assert_eq!(nav_hit(handle, 101.0, 6.0), Some(NavPart::Left));
    assert_eq!(nav_hit(handle, 199.0, 6.0), Some(NavPart::Right));
    assert_eq!(nav_hit(handle, 150.0, 6.0), Some(NavPart::Body));
    assert_eq!(nav_hit(handle, 50.0, 6.0), None);
    assert_eq!(nav_hit(handle, 260.0, 6.0), None);
    // A sliver of a handle can still be grabbed and still has a middle.
    assert_eq!(nav_hit((100.0, 103.0), 101.5, 6.0), Some(NavPart::Body));
}

#[test]
fn large_grab_widens_the_navigator_edges() {
    let handle = (100.0, 200.0);
    // Inside the handle: a 22 px grab takes 15 px in as the edge; the default 6 px does not.
    assert_eq!(nav_hit(handle, 115.0, 22.0), Some(NavPart::Left));
    assert_eq!(nav_hit(handle, 115.0, 6.0), Some(NavPart::Body));
    // Outside it: the reach grows with the grab, so 20 px out still takes the edge.
    assert_eq!(nav_hit(handle, 80.0, 22.0), Some(NavPart::Left));
    assert_eq!(nav_hit(handle, 80.0, 6.0), None);
    assert_eq!(nav_hit(handle, 220.0, 22.0), Some(NavPart::Right));
    // A 22 px grab is a 44 px target across the edge, no wider.
    assert_eq!(nav_hit(handle, 77.0, 22.0), None);
}

#[test]
fn f69_zoom_around_a_frame_keeps_it_on_screen_and_off_screen_frames_come_to_the_middle() {
    let mut v = Viewport::fit(HOUR, 1200.0);
    v.set_range(1_000_000.0, 1_000_000.0 + 120_000.0, 1200.0, HOUR);
    let frame = v.frame_at(200.0);
    v.zoom_around_frame(2.0, frame, 1200.0, HOUR);
    assert!((v.x_of(frame) - 200.0).abs() < 0.01, "{}", v.x_of(frame));
    assert!((v.span_frames(1200.0) - 60_000.0).abs() < 1.0);
    // A frame far off screen is centred, then zoomed around.
    v.zoom_around_frame(2.0, 5_000_000.0, 1200.0, HOUR);
    assert!((v.x_of(5_000_000.0) - 600.0).abs() < 0.01);
    assert!((v.span_frames(1200.0) - 30_000.0).abs() < 1.0);
    // A factor of 1.5 changes the span by exactly that.
    let before = v.span_frames(1200.0);
    v.zoom_around_frame(1.5, 5_000_000.0, 1200.0, HOUR);
    assert!((before / v.span_frames(1200.0) - 1.5).abs() < 1e-9);
    // Bad numbers change nothing.
    let kept = v;
    v.zoom_around_frame(2.0, f64::NAN, 1200.0, HOUR);
    v.zoom_around_frame(f64::NAN, 100.0, 1200.0, HOUR);
    assert_eq!(v, kept);
    // Zooming right in near the start keeps the frame where it was and the view inside the file.
    let mut edge = Viewport::fit(HOUR, 1200.0);
    edge.zoom_around_frame(1e6, 10.0, 1200.0, HOUR);
    let x = Viewport::fit(HOUR, 1200.0).x_of(10.0);
    assert!((edge.x_of(10.0) - x).abs() < 0.01 && edge.start >= 0.0);
}

#[test]
fn f69_zoom_to_span_keeps_the_middle_and_stays_inside_the_file() {
    let mut v = Viewport::fit(HOUR, 1200.0);
    v.set_range(2_000_000.0, 2_240_000.0, 1200.0, HOUR);
    v.zoom_to_span(48_000.0, 1200.0, HOUR);
    assert!((v.start - (2_120_000.0 - 24_000.0)).abs() < 1.0);
    assert!((v.span_frames(1200.0) - 48_000.0).abs() < 1.0);
    // Longer than the file: the whole file. Zero or NaN: nothing.
    v.zoom_to_span(1e12, 1200.0, HOUR);
    assert_eq!(v, Viewport::fit(HOUR, 1200.0));
    let kept = v;
    v.zoom_to_span(0.0, 1200.0, HOUR);
    v.zoom_to_span(f64::NAN, 1200.0, HOUR);
    assert_eq!(v, kept);
    // Next to the start the span is kept and the view slides right.
    v.zoom_to_span(96_000.0, 1200.0, HOUR);
    v.start = 0.0;
    v.zoom_to_span(48_000.0, 1200.0, HOUR);
    assert!(v.start >= 0.0 && (v.span_frames(1200.0) - 48_000.0).abs() < 1.0);
}

#[test]
fn f69_presets_hold_five_times_round_trip_and_refuse_bad_ones() {
    let mut p = ZoomPresets::default();
    assert!(p.set(2, 7.5));
    assert!(!p.set(5, 1.0) && !p.set(0, f64::NAN) && !p.set(0, 0.0) && !p.set(0, -3.0));
    assert_eq!(p.0[2], 7.5);
    assert_eq!(ZoomPresets::parse(&p.to_text()), p);
    // Missing, junk and too-short values keep the default for that slot.
    let d = ZoomPresets::default();
    assert_eq!(ZoomPresets::parse("2, x, 0"), ZoomPresets([2.0, d.0[1], d.0[2], d.0[3], d.0[4]]));
    assert_eq!(ZoomPresets::parse(""), d);
}
