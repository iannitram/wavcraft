use super::super::registry::{DockSide, PanelSet};
use super::floating::clean_rect;
use super::{FLOAT_POS_LIMIT, FLOAT_SIZE_RANGE, Layout, ZONE_SIZE_RANGE, is_movable, zone_index};

#[test]
fn zone_index_maps_dock_sides() {
    assert_eq!(zone_index(DockSide::Left), Some(0));
    assert_eq!(zone_index(DockSide::Right), Some(1));
    assert_eq!(zone_index(DockSide::Bottom), Some(2));
    assert_eq!(zone_index(DockSide::Center), None);
}

#[test]
fn clean_rect_clamps_and_rejects_non_finite() {
    assert_eq!(clean_rect([f32::NAN, 0.0], [200.0, 200.0]), None);
    assert_eq!(clean_rect([0.0, 0.0], [f32::INFINITY, 200.0]), None);
    let cleaned = clean_rect([-99999.4, 12.6], [10.0, 9999.0]);
    assert_eq!(cleaned, Some(([-FLOAT_POS_LIMIT, 13.0], [FLOAT_SIZE_RANGE.0, FLOAT_SIZE_RANGE.1])));
}

#[test]
fn movable_and_encode_decode_round_trip() {
    assert!(!is_movable("waveform"));
    assert!(is_movable("history"));
    let mut layout = Layout::default();
    assert!(layout.move_to("history", DockSide::Left, Some(0)).is_ok());
    assert!(layout.set_size(DockSide::Left, ZONE_SIZE_RANGE.0 + 40.0));
    let (tabs, sizes) = layout.encode();
    let decoded = Layout::decode(&tabs, &sizes);
    assert_eq!(decoded, layout);
}

#[test]
fn panel_and_divider_commands_validate_inputs() {
    let mut layout = Layout::default();
    let mut set = PanelSet::default();
    assert!(layout.apply_command(&mut set, "float history 100 120 300 250").is_ok());
    assert!(layout.is_floating("history"));
    assert!(layout.apply_command(&mut set, "dock history left").is_ok());
    assert_eq!(layout.zone_of("history"), Some(DockSide::Left));
    assert!(layout.divider_command(&set, (1200.0, 800.0), "reset left").is_ok());
    assert!(layout.divider_command(&set, (1200.0, 800.0), "bogus").is_err());
}

#[test]
fn the_left_dock_opens_on_files() {
    let layout = Layout::default();
    let set = PanelSet::for_build(true);
    assert_eq!(layout.active_in(DockSide::Left, &set), Some("files"));
    assert_eq!(layout.visible(DockSide::Left, &set).first(), Some(&"tools"), "the tab order is unchanged");
    // Nothing saved yet opens the same way; a saved choice is kept.
    assert_eq!(Layout::decode("", "").active_in(DockSide::Left, &set), Some("files"));
    assert_eq!(Layout::decode("left:tools,files,markers", "").active_in(DockSide::Left, &set), Some("files"));
    let saved = Layout::decode("left:tools*,files,markers", "");
    assert_eq!(saved.active_in(DockSide::Left, &set), Some("tools"));
}
