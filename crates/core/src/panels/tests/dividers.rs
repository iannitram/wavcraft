//! Unit tests for zone divider dragging, corner resizing, size limits, resets, and persistence.

use super::super::*;
use super::all;

/// History on the left, selection at the bottom, the right zone empty.
fn docked() -> Layout {
    let mut l = Layout::default();
    l.move_to("history", DockSide::Left, None).unwrap();
    for id in ["rack", "selection", "markers", "playlist", "match", "findings", "transcript"] {
        l.move_to(id, DockSide::Bottom, None).unwrap();
    }
    l
}

/// Standard test window dimensions in points.
fn win() -> (f32, f32) {
    (1200.0, 800.0)
}

#[test]
fn a_divider_drag_moves_one_zone_the_right_way() {
    let (mut l, set) = (Layout::default(), all());
    assert!(l.drag_divider(DockSide::Left, 30.0, 99.0, &set, win()));
    assert_eq!(l.size(DockSide::Left), Some(250.0));
    assert!(l.drag_divider(DockSide::Right, 40.0, 0.0, &set, win()), "dragging the right divider right shrinks it");
    assert_eq!(l.size(DockSide::Right), Some(200.0));
    assert!(l.drag_divider(DockSide::Bottom, 99.0, -50.0, &set, win()), "dragging up grows the bottom zone");
    assert_eq!(l.size(DockSide::Bottom), Some(230.0));
    assert!(!l.drag_divider(DockSide::Center, 5.0, 5.0, &set, win()));
    assert!(!l.drag_divider(DockSide::Left, f32::NAN, 0.0, &set, win()));
}

#[test]
fn a_drag_stops_at_the_minimum_and_at_the_window() {
    let (mut l, set) = (Layout::default(), all());
    l.drag_divider(DockSide::Left, -1000.0, 0.0, &set, win());
    assert_eq!(l.size(DockSide::Left), Some(ZONE_SIZE_RANGE.0));
    // 1200 wide: the editor keeps 240 and the right zone 240, so the left may reach 720.
    l.drag_divider(DockSide::Left, 5000.0, 0.0, &set, win());
    assert_eq!(l.size(DockSide::Left), Some(720.0));
    // 800 high: the bottom zone may reach 600.
    l.drag_divider(DockSide::Bottom, 0.0, -5000.0, &set, win());
    assert_eq!(l.size(DockSide::Bottom), Some(600.0));
    // A tiny window never takes a zone below its minimum.
    assert_eq!(l.max_size(DockSide::Left, &set, (100.0, 100.0)), ZONE_SIZE_RANGE.0);
    // The stored size survives a small window; only the drawn size shrinks.
    assert_eq!(l.effective_size(DockSide::Left, &set, (800.0, 800.0)), 320.0);
    assert_eq!(l.size(DockSide::Left), Some(720.0));
}

#[test]
fn a_hidden_zone_gives_its_room_to_the_other() {
    let (mut l, mut set) = (Layout::default(), all());
    for id in ["rack", "history", "selection", "markers", "playlist", "match", "findings", "transcript"] {
        set.set(id, false);
    }
    l.drag_divider(DockSide::Left, 5000.0, 0.0, &set, win());
    assert_eq!(l.size(DockSide::Left), Some(960.0), "no right zone: only the editor minimum is kept");
    assert!(l.divider_command(&set, win(), "drag right 1 0").is_err(), "a zone with no panel has no divider");
}

#[test]
fn a_corner_drag_resizes_both_zones() {
    let (mut l, set) = (Layout::default(), all());
    assert!(l.drag_corner(DockSide::Left, 20.0, -60.0, &set, win()));
    assert_eq!((l.size(DockSide::Left), l.size(DockSide::Bottom)), (Some(240.0), Some(240.0)));
    assert!(l.drag_corner(DockSide::Right, 40.0, 30.0, &set, win()));
    assert_eq!((l.size(DockSide::Right), l.size(DockSide::Bottom)), (Some(200.0), Some(210.0)));
    // One axis at its limit still moves the other.
    l.drag_corner(DockSide::Left, 5000.0, 10.0, &set, win());
    assert_eq!(l.size(DockSide::Left), Some(760.0), "1200 - 240 editor - 200 right");
    assert_eq!(l.size(DockSide::Bottom), Some(200.0));
    assert!(!l.drag_corner(DockSide::Bottom, 5.0, 5.0, &set, win()));
}

#[test]
fn a_reset_restores_the_default_and_the_commands_check_their_words() {
    let (mut l, set) = (docked(), all());
    l.divider_command(&set, win(), "drag left 100 0").unwrap();
    assert_eq!(l.size(DockSide::Left), Some(320.0));
    l.divider_command(&set, win(), "reset left").unwrap();
    assert_eq!(l.size(DockSide::Left), Some(220.0));
    assert!(!l.reset_divider(DockSide::Left), "already the default");
    l.divider_command(&set, win(), "corner -10 -20").unwrap();
    assert_eq!((l.size(DockSide::Left), l.size(DockSide::Bottom)), (Some(210.0), Some(200.0)));
    l.divider_command(&set, win(), "corner 5 5 left").unwrap();
    assert_eq!((l.size(DockSide::Left), l.size(DockSide::Bottom)), (Some(215.0), Some(195.0)));
    for bad in [
        "",
        "drag",
        "drag moon 1 1",
        "drag left x 1",
        "drag center 1 1",
        "drag right 1 1",
        "corner 1 1 right",
        "corner 1 1 bottom",
        "corner 1",
        "reset",
        "reset center",
        "spin left",
    ] {
        assert!(l.divider_command(&set, win(), bad).is_err(), "{bad:?}");
    }
    assert!(l.report(&set).contains("size.left=215 size.right=240 size.bottom=195"));
}

#[test]
fn sizes_dragged_come_back_from_the_settings_text() {
    let (mut l, set) = (docked(), all());
    l.divider_command(&set, win(), "drag left 55 0").unwrap();
    l.divider_command(&set, win(), "drag bottom 0 -70").unwrap();
    let (t, s) = l.encode();
    let back = Layout::decode(&t, &s);
    assert_eq!((back.size(DockSide::Left), back.size(DockSide::Bottom)), (Some(275.0), Some(250.0)));
}
