//! Tests for waveform selection channel masks and typed selection updates.

use crate::doc::edit::ChannelMask;

use super::super::viewport::Viewport;
use super::*;

#[path = "selection_tests/interactions.rs"]
mod interactions;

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
