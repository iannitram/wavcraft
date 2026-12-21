//! Unit tests for floating panel windows, float serialization, and float/dock commands.

use super::super::layout::DEFAULT_FLOAT_SIZE;
use super::super::*;
use super::all;

#[test]
fn a_panel_floats_with_a_rect_and_docks_back() {
    let set = all();
    let mut l = Layout::default();
    assert!(l.float("history", None).is_ok());
    assert!(l.is_floating("history") && l.zone_of("history").is_none());
    assert!(!l.visible(DockSide::Left, &set).contains(&"history"));
    assert_eq!(l.floats(&set).len(), 1);
    assert!(l.set_float_rect("history", [300.4, 80.0], [400.0, 250.0]));
    assert!(!l.set_float_rect("history", [300.0, 80.0], [400.0, 250.0]), "a sub-point change is no change");
    assert_eq!(l.floats(&set)[0].pos, [300.0, 80.0]);
    l.dock("history", None).unwrap();
    assert_eq!(l.zone_of("history"), Some(DockSide::Right));
    assert!(!l.is_floating("history"));
    l.float("history", None).unwrap();
    l.dock("history", Some(DockSide::Bottom)).unwrap();
    assert_eq!(l.zone_of("history"), Some(DockSide::Bottom));
}

#[test]
fn editor_panels_and_unknown_ids_cannot_float() {
    let mut l = Layout::default();
    assert!(l.float("waveform", None).is_err());
    assert!(l.float("nope", None).is_err());
    assert!(l.float("history", Some(([f32::NAN, 0.0], [10.0, 10.0]))).is_ok(), "a bad rect falls back to the default");
    assert_eq!(l.floating[0].size, DEFAULT_FLOAT_SIZE);
}

#[test]
fn floating_state_round_trips_and_moving_a_floating_panel_docks_it() {
    let mut l = Layout::default();
    l.float("selection", Some(([-40.0, 90.0], [333.0, 222.0]))).unwrap();
    l.move_to("history", DockSide::Bottom, None).unwrap();
    let (tabs, sizes) = l.encode();
    assert!(tabs.contains("float:selection@-40_90_333_222_"), "{tabs}");
    let back = Layout::decode(&tabs, &sizes);
    assert_eq!(back, l);
    assert_eq!(back.encode(), (tabs, sizes));
    l.move_to("selection", DockSide::Left, None).unwrap();
    assert!(!l.is_floating("selection") && !l.encode().0.contains("float:"));
}

#[test]
fn decoding_ignores_bad_float_parts() {
    let l =
        Layout::decode("bottom:history;float:waveform@1_2_300_300_left,ghost@1_2_3_4_left,selection@x_2_300_300_left,history@1_2_300_300_left", "");
    assert!(l.floating.is_empty(), "{:?}", l.floating);
    assert_eq!(l.zone_of("selection"), Some(DockSide::Bottom));
    assert_eq!(l.zone_of("history"), Some(DockSide::Bottom));
    let l = Layout::decode("float:selection@5_6_7_8_moon", "");
    assert_eq!(l.floating[0].size, [FLOAT_SIZE_RANGE.0, FLOAT_SIZE_RANGE.0]);
    assert_eq!(l.floating[0].from, DockSide::Right);
    assert_eq!(l.zone_of("history"), Some(DockSide::Right));
}

#[test]
fn float_and_dock_commands_and_the_report() {
    let (mut set, mut l) = (all(), Layout::default());
    l.move_to("selection", DockSide::Right, Some(1)).unwrap();
    l.apply_command(&mut set, "float history").unwrap();
    let r = l.report(&set);
    assert!(r.contains("floating=history") && r.contains("float.history=120,120,320,260"), "{r}");
    assert!(r.contains("zone.right=rack,selection"), "{r}");
    assert!(l.apply_command(&mut set, "maximize history").is_err());
    assert!(l.apply_command(&mut set, "float waveform").is_err());
    assert!(l.apply_command(&mut set, "dock history moon").is_err());
    l.apply_command(&mut set, "dock history bottom").unwrap();
    let r = l.report(&set);
    assert!(r.contains("floating=- ") || r.ends_with("floating=-"), "{r}");
    assert!(r.contains("zone.bottom=freq,properties,transport,time,zoom,history"), "{r}");
    l.apply_command(&mut set, "float selection").unwrap();
    l.apply_command(&mut set, "dock selection").unwrap();
    assert_eq!(l.zone_of("selection"), Some(DockSide::Right));
    assert_eq!(l.float_group(DockSide::Bottom, &set), 6, "freq, properties, transport, time, zoom and history are all in the bottom zone");
}
