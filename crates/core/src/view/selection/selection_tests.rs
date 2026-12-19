use crate::doc::edit::ChannelMask;

use super::super::viewport::Viewport;
use super::*;

#[test]
fn ruler_origin_drag_keeps_the_channel_mask() {
    assert_eq!(mask_after_drag(-0.1, 2, true, ChannelMask::ALL), ChannelMask::ALL);
    assert_eq!(mask_after_drag(-0.1, 2, true, ChannelMask::only(1)), ChannelMask::only(1));
    assert_eq!(mask_after_drag(0.05, 2, true, ChannelMask::ALL), ChannelMask::only(0));
    assert_eq!(mask_after_drag(0.0, 2, true, ChannelMask::ALL), ChannelMask::only(0), "the lane top is in the lane");
}

#[test]
fn stereo_drags_pick_a_channel_by_height() {
    assert_eq!(channels_for_drag(0.05, 2, true), ChannelMask::only(0));
    assert_eq!(channels_for_drag(0.95, 2, true), ChannelMask::only(1));
    assert_eq!(channels_for_drag(0.5, 2, true), ChannelMask::ALL);
    assert_eq!(channels_for_drag(0.25, 2, true), ChannelMask::only(0), "the strip's edge counts");
    assert_eq!(channels_for_drag(0.26, 2, true), ChannelMask::ALL);
    // Off, mono, surround and bad numbers always take every channel.
    assert_eq!(channels_for_drag(0.05, 2, false), ChannelMask::ALL);
    assert_eq!(channels_for_drag(0.05, 1, true), ChannelMask::ALL);
    assert_eq!(channels_for_drag(0.95, 6, true), ChannelMask::ALL);
    assert_eq!(channels_for_drag(f32::NAN, 2, true), ChannelMask::ALL);
}

#[test]
fn channel_masks_read_as_text() {
    assert_eq!(channels_text(ChannelMask::only(0), 2), "L");
    assert_eq!(channels_text(ChannelMask::only(1), 2), "R");
    assert_eq!(channels_text(ChannelMask::ALL, 2), "LR");
    assert_eq!(channels_text(ChannelMask::ALL, 1), "1");
    assert_eq!(channels_text(ChannelMask::only(2).with(0), 4), "1,3");
    assert_eq!(channels_text(ChannelMask::NONE, 2), "-");
    assert_eq!(channels_text(ChannelMask::only(1), 1), "-", "a channel the file lacks");
}

#[test]
fn select_variants_follow_the_view_and_the_cursor() {
    assert_eq!(select_to_start(&(400..900), 1000), 0..400);
    assert_eq!(select_to_start(&(0..0), 1000), 0..0);
    assert_eq!(select_to_end(&(400..900), 1000), 900..1000);
    assert_eq!(select_to_end(&(5000..6000), 1000), 1000..1000);
}

#[test]
fn typed_selection_values_move_the_selection() {
    let s = Selection { anchor: 100, head: 400 };
    assert_eq!(s.with_start(150, 1000), Selection { anchor: 150, head: 400 });
    assert_eq!(s.with_start(900, 1000).start(), 400, "passing the end swaps");
    assert_eq!(s.with_end(2000, 1000), Selection { anchor: 100, head: 1000 });
    assert_eq!(s.with_len(50, 1000), Selection { anchor: 100, head: 150 });
    assert_eq!(s.with_len(5000, 1000).end(), 1000);
    let c = Selection::at(300);
    assert_eq!(c.with_start(10, 1000), Selection::at(10));
    assert_eq!(c.with_end(500, 1000), Selection { anchor: 300, head: 500 });
}

#[test]
fn selections_are_ordered_whichever_way_they_were_dragged() {
    let s = Selection { anchor: 900, head: 100 };
    assert_eq!((s.start(), s.end(), s.len(), s.is_empty()), (100, 900, 800, false));
    assert!(Selection::at(42).is_empty());
}

#[test]
fn edges_are_grabbed_within_a_few_pixels_and_cross_cleanly() {
    let v = Viewport { start: 0.0, frames_per_px: 10.0 };
    let mut s = Selection { anchor: 1000, head: 500 }; // 500..1000 = px 50..100
    assert_eq!(s.edge_near(&v, 52.0, GRAB_PX), Some(Edge::Start));
    assert_eq!(s.edge_near(&v, 97.0, GRAB_PX), Some(Edge::End));
    assert_eq!(s.edge_near(&v, 75.0, GRAB_PX), None);
    assert_eq!(Selection::at(500).edge_near(&v, 50.0, GRAB_PX), None, "a cursor has no edges");
    // Both edges in reach: the nearer wins.
    let thin = Selection { anchor: 500, head: 540 };
    assert_eq!(thin.edge_near(&v, 51.0, GRAB_PX), Some(Edge::Start));
    assert_eq!(thin.edge_near(&v, 52.0, GRAB_PX), Some(Edge::Start));
    assert_eq!(thin.edge_near(&v, 53.0, GRAB_PX), Some(Edge::End));
    // Drag the start edge right past the end: the selection flips, the other edge stays.
    s.grab(Edge::Start);
    s.head = 1500;
    assert_eq!((s.start(), s.end()), (1000, 1500));
    s.grab(Edge::End);
    s.head = 200;
    assert_eq!((s.start(), s.end()), (200, 1000));
}

#[test]
fn shift_click_moves_the_nearer_edge() {
    let mut s = Selection { anchor: 500, head: 1000 };
    s.extend_to(1400);
    assert_eq!((s.start(), s.end()), (500, 1400));
    s.extend_to(100);
    assert_eq!((s.start(), s.end()), (100, 1400));
    s.extend_to(120);
    assert_eq!((s.start(), s.end()), (120, 1400));
    let mut c = Selection::at(700);
    c.extend_to(300);
    assert_eq!((c.start(), c.end()), (300, 700));
    let mut c = Selection::at(700);
    c.extend_to(900);
    assert_eq!((c.start(), c.end()), (700, 900));
}

#[test]
fn double_click_is_the_visible_range_and_triple_is_everything() {
    let v = Viewport { start: 1000.0, frames_per_px: 10.0 };
    let s = Selection::visible(&v, 200.0, 100_000);
    assert_eq!((s.start(), s.end()), (1000, 3000));
    let past = Selection::visible(&Viewport { start: 99_000.0, frames_per_px: 10.0 }, 500.0, 100_000);
    assert_eq!((past.start(), past.end()), (99_000, 100_000), "clamped to the file");
    let a = Selection::all(100_000);
    assert_eq!((a.start(), a.end()), (0, 100_000));
}

#[test]
fn shift_arrows_move_the_head_within_the_file() {
    let mut s = Selection::at(100);
    s.extend_by(50, 1000);
    assert_eq!((s.start(), s.end()), (100, 150));
    s.extend_by(-80, 1000);
    assert_eq!((s.start(), s.end()), (70, 100), "crosses the anchor and flips");
    s.extend_by(-1_000_000, 1000);
    assert_eq!((s.start(), s.end()), (0, 100));
    s.extend_by(i64::MAX, 1000);
    assert_eq!((s.start(), s.end()), (100, 1000));
    s.extend_edge_to(0, 1000);
    assert_eq!((s.start(), s.end()), (0, 100));
    s.extend_edge_to(5000, 1000);
    assert_eq!((s.start(), s.end()), (100, 1000));
}

#[test]
fn right_click_moves_the_nearest_edge() {
    let s = Selection { anchor: 100, head: 200 };
    // Outside on the right: the end grows. Outside on the left: the start grows.
    assert_eq!(s.extend_nearest_to(300, 1000), Selection { anchor: 100, head: 300 });
    assert_eq!(s.extend_nearest_to(40, 1000), Selection { anchor: 200, head: 40 });
    // Inside: the nearer edge shortens the selection.
    assert_eq!(s.extend_nearest_to(130, 1000), Selection { anchor: 200, head: 130 });
    assert_eq!(s.extend_nearest_to(170, 1000), Selection { anchor: 100, head: 170 });
    // Equally near: the end moves.
    assert_eq!(s.extend_nearest_to(150, 1000), Selection { anchor: 100, head: 150 });
}

#[test]
fn right_click_works_whichever_way_the_selection_was_dragged() {
    let s = Selection { anchor: 200, head: 100 };
    let e = s.extend_nearest_to(300, 1000);
    assert_eq!((e.start(), e.end()), (100, 300));
    let e = s.extend_nearest_to(20, 1000);
    assert_eq!((e.start(), e.end()), (20, 200));
}

#[test]
fn right_click_on_a_cursor_selects_from_it_and_is_clamped() {
    assert_eq!(Selection::at(500).extend_nearest_to(800, 1000), Selection { anchor: 500, head: 800 });
    let e = Selection::at(500).extend_nearest_to(100, 1000);
    assert_eq!((e.start(), e.end()), (100, 500));
    assert_eq!(Selection::at(500).extend_nearest_to(5000, 1000).end(), 1000);
    assert_eq!(Selection::at(0).extend_nearest_to(0, 0), Selection::at(0));
    // A selection past the end (the file got shorter) is clamped too.
    assert_eq!(Selection { anchor: 50, head: 900 }.extend_nearest_to(10, 100).end(), 100);
}
