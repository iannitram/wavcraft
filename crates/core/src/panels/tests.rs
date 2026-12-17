use super::layout::DEFAULT_FLOAT_SIZE;
use super::*;
use crate::monitors::{self, Monitor};

#[test]
fn ids_are_unique_and_plain() {
    for (i, p) in REGISTRY.iter().enumerate() {
        assert!(!p.id.is_empty() && p.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()), "{}", p.id);
        assert!(!p.title.is_empty());
        assert!(REGISTRY[i + 1..].iter().all(|q| q.id != p.id), "duplicate id {}", p.id);
    }
    assert_eq!(by_id("history").map(|p| p.default_dock), Some(DockSide::Right));
    assert!(by_id("nope").is_none());
}

#[test]
fn the_rack_is_a_registered_dockable_panel() {
    let rack = by_id("rack").expect("the rack is in the registry");
    assert_eq!(rack.title, "Effects Rack");
    assert_eq!(rack.default_dock, DockSide::Right);
    assert!(is_closable("rack"));
    let mut s = PanelSet::default();
    assert!(s.is_shown("rack"));
    assert_eq!(s.apply_action("window.toggle.rack"), Some(Ok(false)));
    assert!(!s.is_shown("rack"));
    assert_eq!(s.apply_action("window.toggle.rack"), Some(Ok(true)));
    assert!(s.is_shown("rack"));
    assert_eq!(Layout::default().zone_of("rack"), Some(DockSide::Right));
    assert_eq!(Layout::default().position("rack"), Some((DockSide::Right, 0)));
}

#[test]
fn all_start_shown_and_toggle_flips() {
    let mut s = PanelSet::default();
    assert!(REGISTRY.iter().all(|p| s.is_shown(p.id)));
    assert_eq!(s.toggle("history"), Some(false));
    assert!(!s.is_shown("history"));
    assert_eq!(s.toggle("history"), Some(true));
    assert_eq!(s.toggle("nope"), None);
    assert!(!s.is_shown("nope"));
}

#[test]
fn the_transcript_panel_is_registered_on_the_right() {
    assert_eq!(by_id("transcript").map(|p| (p.title, p.default_dock)), Some(("Transcript", DockSide::Right)));
    assert!(is_closable("transcript"));
    assert!(PanelSet::for_build(true).report().contains("transcript=1"));
    let mut s = PanelSet::for_build(true);
    assert_eq!(s.apply_action("window.hide.transcript"), Some(Ok(false)));
    assert!(s.report().contains("transcript=0"));
    assert_eq!(s.apply_action("window.show.transcript"), Some(Ok(true)));
}

#[test]
fn a_release_build_lists_no_out_of_v1_panel() {
    let mut release = PanelSet::for_build(true);
    let listed: Vec<&str> = REGISTRY.iter().filter(|p| release.is_shown(p.id)).map(|p| p.id).collect();
    assert!(OUT_OF_V1.iter().all(|id| !listed.contains(id)), "{listed:?}");
    assert!(!release.is_shown("freq") && !release.set("freq", true));
    assert_eq!(release.toggle("freq"), None);
    assert_eq!(release.apply_action("window.show.freq"), Some(Err("no panel with the id \"freq\"".into())));
    assert!(release.report().contains("freq=0") && release.is_shown("history"));
    assert!(PanelSet::for_build(true).report().ends_with("match=1 findings=1 transcript=1"));
    assert!(release.hidden_ids().is_empty(), "the settings file keeps no release-only state");
    assert!(PanelSet::for_build(false).is_shown("freq"), "a debug build offers every panel");
}

#[test]
fn hidden_ids_round_trip_and_unknown_ids_are_ignored() {
    let s = PanelSet::from_hidden(&["history", "gone", " waveform "]);
    assert_eq!(s.hidden_ids(), vec!["waveform", "history"]);
    assert_eq!(PanelSet::from_hidden(&s.hidden_ids()), s);
    assert_eq!(PanelSet::from_hidden::<&str>(&[]), PanelSet::default());
}

#[test]
fn actions_toggle_show_hide_and_report() {
    let mut s = PanelSet::default();
    assert_eq!(
        s.report(),
        "editor=1 waveform=1 spectral=1 rack=1 history=1 selection=1 freq=1 playlist=1 properties=1 transport=1 time=1 zoom=1 tools=1 files=1 markers=1 match=1 findings=1 transcript=1"
    );
    assert_eq!(s.apply_action("window.toggle.history"), Some(Ok(false)));
    assert_eq!(
        s.report(),
        "editor=1 waveform=1 spectral=1 rack=1 history=0 selection=1 freq=1 playlist=1 properties=1 transport=1 time=1 zoom=1 tools=1 files=1 markers=1 match=1 findings=1 transcript=1"
    );
    assert_eq!(s.apply_action("window.show.history"), Some(Ok(true)));
    assert_eq!(s.apply_action("window.hide.spectral"), Some(Ok(false)));
    assert!(matches!(s.apply_action("window.toggle.nope"), Some(Err(_))));
    assert_eq!(s.apply_action("edit.delete"), None);
    assert_eq!(s.apply_action("window.bogus.history"), None);
}

fn all() -> PanelSet {
    PanelSet::default()
}

#[test]
fn the_default_layout_follows_the_registry() {
    let (l, set) = (Layout::default(), all());
    assert_eq!(l.visible(DockSide::Right, &set), vec!["rack", "history", "playlist", "match", "findings", "transcript"]);
    assert_eq!(l.visible(DockSide::Left, &set), vec!["tools", "files", "markers"]);
    assert_eq!(l.visible(DockSide::Center, &set), vec!["editor", "waveform", "spectral"]);
    assert_eq!(l.visible(DockSide::Bottom, &set), vec!["selection", "freq", "properties", "transport", "time", "zoom"]);
    assert_eq!(l.zone_of("selection"), Some(DockSide::Bottom));
    assert_eq!(l.active_in(DockSide::Bottom, &set), Some("selection"));
    assert_eq!(l.zone_of("history"), Some(DockSide::Right));
    assert_eq!(l.zone_of("waveform"), Some(DockSide::Center));
    assert_eq!(l.zone_of("nope"), None);
    assert_eq!(l.active_in(DockSide::Right, &set), Some("rack"), "the rack is the first tab on the right");
}

#[test]
fn the_editor_is_a_panel_that_cannot_be_closed_but_can_be_maximised() {
    let (mut l, mut set) = (Layout::default(), all());
    assert_eq!(by_id(EDITOR).map(|p| (p.title, p.default_dock)), Some(("Editor", DockSide::Center)));
    assert!(!is_closable(EDITOR) && is_closable("history") && !is_closable("nope"));
    assert!(by_id("findings").is_some() && is_closable("findings"));
    assert!(by_id("transcript").is_some() && is_closable("transcript"));
    assert!(!set.set(EDITOR, false) && set.is_shown(EDITOR));
    assert_eq!(set.toggle(EDITOR), None);
    assert!(matches!(set.apply_action("window.hide.editor"), Some(Err(_))));
    assert!(matches!(set.apply_action("window.toggle.editor"), Some(Err(_))));
    assert_eq!(set.apply_action("window.show.editor"), Some(Ok(true)));
    assert!(PanelSet::from_hidden(&["editor"]).is_shown(EDITOR), "a settings file can't hide it");
    assert!(l.apply_command(&mut set, "close editor").unwrap_err().contains("can't be closed"));
    assert!(l.apply_command(&mut set, "move editor left").is_err());
    l.apply_command(&mut set, "maximize editor").unwrap();
    assert_eq!(l.maximized(&set), Some("editor"));
    l.apply_command(&mut set, "maximize editor").unwrap();
    assert_eq!(l.maximized(&set), None);
}

#[test]
fn a_panel_moves_between_zones_and_into_a_tab_position() {
    let (mut l, set) = (Layout::default(), all());
    l.move_to("selection", DockSide::Right, Some(1)).unwrap();
    l.move_to("history", DockSide::Left, None).unwrap();
    assert_eq!(l.visible(DockSide::Left, &set), vec!["tools", "files", "markers", "history"]);
    assert_eq!(l.visible(DockSide::Right, &set), vec!["rack", "selection", "playlist", "match", "findings", "transcript"]);
    l.move_to("selection", DockSide::Left, Some(0)).unwrap();
    assert_eq!(l.visible(DockSide::Left, &set), vec!["selection", "tools", "files", "markers", "history"]);
    assert_eq!(l.active_in(DockSide::Left, &set), Some("selection"));
    l.move_to("history", DockSide::Left, Some(0)).unwrap();
    assert_eq!(l.visible(DockSide::Left, &set), vec!["history", "selection", "tools", "files", "markers"]);
    assert!(l.move_to("waveform", DockSide::Left, None).is_err(), "the editor stays");
    assert!(l.move_to("history", DockSide::Center, None).is_err());
    assert!(l.move_to("nope", DockSide::Left, None).is_err());
}

#[test]
fn hidden_tabs_are_skipped_but_keep_their_place() {
    let (mut l, mut set) = (Layout::default(), all());
    l.move_to("selection", DockSide::Right, None).unwrap();
    l.activate("selection");
    set.set("selection", false);
    assert_eq!(l.visible(DockSide::Right, &set), vec!["rack", "history", "playlist", "match", "findings", "transcript"]);
    assert_eq!(l.active_in(DockSide::Right, &set), Some("rack"), "a hidden front tab gives way");
    set.set("selection", true);
    assert_eq!(l.active_in(DockSide::Right, &set), Some("selection"));
    assert_eq!(l.visible(DockSide::Right, &set), vec!["rack", "history", "playlist", "match", "findings", "transcript", "selection"]);
}

#[test]
fn cycling_wraps_over_the_shown_tabs() {
    let (mut l, set) = (Layout::default(), all());
    l.move_to("selection", DockSide::Right, None).unwrap();
    l.activate("history");
    // `move_to` with no position puts selection last: rack, history, playlist, match, findings, transcript, selection.
    l.cycle(DockSide::Right, &set, 1);
    assert_eq!(l.active_in(DockSide::Right, &set), Some("playlist"));
    l.cycle(DockSide::Right, &set, 1);
    assert_eq!(l.active_in(DockSide::Right, &set), Some("match"));
    l.cycle(DockSide::Right, &set, 1);
    assert_eq!(l.active_in(DockSide::Right, &set), Some("findings"));
    l.cycle(DockSide::Right, &set, 1);
    assert_eq!(l.active_in(DockSide::Right, &set), Some("transcript"));
    l.cycle(DockSide::Right, &set, 1);
    assert_eq!(l.active_in(DockSide::Right, &set), Some("selection"));
    l.cycle(DockSide::Right, &set, 1);
    assert_eq!(l.active_in(DockSide::Right, &set), Some("rack"));
    l.cycle(DockSide::Right, &set, 1);
    assert_eq!(l.active_in(DockSide::Right, &set), Some("history"));
    l.cycle(DockSide::Right, &set, -1);
    assert_eq!(l.active_in(DockSide::Right, &set), Some("rack"));
    l.cycle(DockSide::Right, &set, -1);
    assert_eq!(l.active_in(DockSide::Right, &set), Some("selection"));
    l.cycle(DockSide::Left, &set, 1);
}

#[test]
fn maximise_toggles_and_a_closed_panel_is_no_longer_maximised() {
    let (mut l, mut set) = (Layout::default(), all());
    assert_eq!(l.toggle_maximize("spectral"), Some(true));
    assert_eq!(l.maximized(&set), Some("spectral"));
    assert_eq!(l.toggle_maximize("spectral"), Some(false));
    assert_eq!(l.maximized(&set), None);
    l.toggle_maximize("history");
    set.set("history", false);
    assert_eq!(l.maximized(&set), None);
    assert_eq!(l.toggle_maximize("nope"), None);
}

#[test]
fn the_layout_round_trips_through_the_settings_text() {
    let mut l = Layout::default();
    l.move_to("history", DockSide::Bottom, None).unwrap();
    l.move_to("selection", DockSide::Left, None).unwrap();
    assert!(l.set_size(DockSide::Bottom, 300.0));
    assert!(!l.set_size(DockSide::Bottom, 300.4));
    l.toggle_maximize("history");
    let (tabs, sizes) = l.encode();
    assert_eq!(
        tabs,
        "left:tools,files,markers,selection*;right:rack,playlist,match,findings,transcript;bottom:freq,properties,transport,time,zoom,history*"
    );
    assert_eq!(sizes, "left:220,right:240,bottom:300");
    let back = Layout::decode(&tabs, &sizes);
    l.restore();
    assert_eq!(back, l, "the maximised panel is not kept");
}

#[test]
fn decoding_ignores_nonsense_and_places_missing_panels() {
    let l = Layout::decode("left:waveform,history,history,gone;moon:selection;right:", "left:5,bottom:abc,right:nan,x:1");
    let set = all();
    assert_eq!(l.visible(DockSide::Left, &set), vec!["history", "tools", "files", "markers"]);
    assert_eq!(
        l.visible(DockSide::Right, &set),
        vec!["rack", "playlist", "match", "findings", "transcript"],
        "the missing panels return to their default zone"
    );
    assert_eq!(l.zone_of("selection"), Some(DockSide::Bottom), "the missing panel returns to its default zone");
    assert_eq!(l.active_in(DockSide::Bottom, &set), Some("selection"));
    assert_eq!(l.size(DockSide::Left), Some(220.0), "out of range: default");
    assert_eq!(Layout::decode("", ""), Layout::default());
    assert_eq!(Layout::decode("garbage", ",,"), Layout::default());
}

#[test]
fn commands_move_maximise_and_close() {
    let (mut l, mut set) = (Layout::default(), all());
    l.apply_command(&mut set, "move history bottom").unwrap();
    assert_eq!(l.zone_of("history"), Some(DockSide::Bottom));
    assert!(l.apply_command(&mut set, "move history moon").is_err());
    assert!(l.apply_command(&mut set, "move waveform left").is_err());
    assert!(l.apply_command(&mut set, "move history").is_err());
    l.apply_command(&mut set, "maximize history").unwrap();
    assert_eq!(l.maximized(&set), Some("history"));
    l.apply_command(&mut set, "close history").unwrap();
    assert!(!set.is_shown("history"));
    assert_eq!(l.maximized(&set), None);
    l.apply_command(&mut set, "move history left").unwrap();
    assert!(set.is_shown("history"), "moving a closed panel opens it there");
    assert!(l.apply_command(&mut set, "close nope").is_err());
    assert!(l.apply_command(&mut set, "dance").is_err());
}

#[test]
fn the_report_names_zones_tabs_and_the_maximised_panel() {
    let (mut l, mut set) = (Layout::default(), all());
    assert_eq!(
        l.report(&set),
        "zone.left=tools,files,markers zone.right=rack,history,playlist,match,findings,transcript zone.bottom=selection,freq,properties,transport,time,zoom zone.center=editor,waveform,spectral size.left=220 size.right=240 size.bottom=180 front.left=tools front.right=rack front.bottom=selection maximized=- floating=-"
    );
    l.apply_command(&mut set, "move selection left").unwrap();
    l.apply_command(&mut set, "maximize selection").unwrap();
    assert!(l.report(&set).starts_with("zone.left=tools,files,markers,selection zone.right=rack,history,playlist,match,findings,transcript "));
    assert!(l.report(&set).contains("maximized=selection"));
}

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
/// History on the left, selection at the bottom, the right zone empty.
fn docked() -> Layout {
    let mut l = Layout::default();
    l.move_to("history", DockSide::Left, None).unwrap();
    for id in ["rack", "selection", "markers", "playlist", "match", "findings", "transcript"] {
        l.move_to(id, DockSide::Bottom, None).unwrap();
    }
    l
}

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

fn mons(text: &str) -> Vec<Monitor> {
    monitors::parse(text).unwrap()
}

#[test]
fn a_floating_window_remembers_its_monitor_in_the_layout_text() {
    let both = mons("main:0,0,1920,1080;side:1920,0,1280,1024");
    let mut l = Layout::default();
    l.move_to("selection", DockSide::Right, None).unwrap();
    // Start without an explicit front tab, as in the default layout.
    l.active = Default::default();
    l.float("history", Some(([2000.0, 100.0], [320.0, 260.0]))).unwrap();
    l.float("selection", Some(([100.0, 100.0], [320.0, 260.0]))).unwrap();
    assert!(l.tag_monitors(&both));
    assert!(!l.tag_monitors(&both));
    let (tabs, sizes) = l.encode();
    assert!(tabs.contains("history@2000_100_320_260_right_side"), "{tabs}");
    assert!(tabs.contains("selection@100_100_320_260_right_main"), "{tabs}");
    let back = Layout::decode(&tabs, &sizes);
    assert_eq!(back, l);
    // Old text without a monitor still decodes (no monitor noted).
    let old = Layout::decode("left:;right:;bottom:;float:history@5_5_300_200_left", "");
    assert_eq!(old.floats(&PanelSet::default())[0].monitor, None);
}

#[test]
fn a_window_whose_monitor_is_gone_moves_onto_the_primary_and_stays_inside() {
    let both = mons("main:0,0,1920,1080;side:1920,0,1280,1024");
    let mut l = Layout::default();
    l.float("history", Some(([2800.0, 700.0], [320.0, 260.0]))).unwrap();
    l.float("selection", Some(([100.0, 100.0], [320.0, 260.0]))).unwrap();
    l.tag_monitors(&both);
    assert_eq!(l.reconcile_monitors(&both), 0, "nothing moves while both are there");
    let only_main = mons("main:0,0,1920,1080");
    assert_eq!(l.reconcile_monitors(&only_main), 1);
    let set = PanelSet::default();
    let f = l.floats(&set);
    assert_eq!((f[0].pos, f[0].monitor.as_deref()), ([1600.0, 700.0], Some("main")));
    assert_eq!((f[1].pos, f[1].monitor.as_deref()), ([100.0, 100.0], Some("main")));
    // The primary need not be the first one the window knew, nor the one at the origin.
    let mut l2 = Layout::default();
    l2.float("history", Some(([10.0, 10.0], [320.0, 260.0]))).unwrap();
    l2.tag_monitors(&both);
    let other = mons("tv:-1000,200,800,600");
    assert_eq!(l2.reconcile_monitors(&other), 1);
    assert_eq!(l2.floats(&set)[0].pos, [-520.0, 200.0]);
}

#[test]
fn an_untagged_window_is_tagged_by_where_it_is_and_float_takes_a_rect_in_the_command() {
    let mut l = Layout::default();
    let mut set = PanelSet::default();
    l.apply_command(&mut set, "float history 2000 100 300 200").unwrap();
    assert!(l.apply_command(&mut set, "float selection 1 2 3").is_err());
    assert!(l.apply_command(&mut set, "float selection 1 2 x 4").is_err());
    assert_eq!(l.floats(&set)[0].pos, [2000.0, 100.0]);
    let both = mons("main:0,0,1920,1080;side:1920,0,1280,1024");
    l.reconcile_monitors(&both);
    let f = l.floats(&set)[0];
    assert_eq!((f.pos, f.monitor.as_deref()), ([2000.0, 100.0], Some("side")));
    assert!(l.report(&set).contains("floatmon.history=side"));
}

#[test]
fn registered_items_are_valid() {
    for (i, p) in PANEL_ITEMS.iter().enumerate() {
        assert!(by_id(p.panel).is_some(), "item {} names an unregistered panel", p.item.id);
        assert!(p.item.id.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'), "{}", p.item.id);
        assert!(!STANDARD_ITEMS.iter().any(|s| s.id == p.item.id) && p.item.id != METADATA_ITEM.id);
        assert!(PANEL_ITEMS[i + 1..].iter().all(|q| !(q.panel == p.panel && q.item.id == p.item.id)));
    }
    assert!(FILE_LISTING_PANELS.iter().all(|id| by_id(id).is_some()));
}

#[test]
fn menu_is_standard_then_own_then_metadata() {
    let own = [
        PanelItem { panel: "history", item: MenuItem { id: "clear_history", label: "Clear History" } },
        PanelItem { panel: "waveform", item: MenuItem { id: "other", label: "Other" } },
    ];
    let ids = |v: Vec<MenuItem>| v.iter().map(|i| i.id).collect::<Vec<_>>();
    assert_eq!(ids(items_for("history", &own, &[])), vec!["close", "maximize", "clear_history"]);
    assert_eq!(ids(items_for("history", &own, &["history"])), vec!["close", "maximize", "clear_history", "metadata_display"]);
    assert_eq!(ids(items_for("spectral", &own, &[])), vec!["close", "maximize"]);
    assert!(items_for("nope", &own, &["nope"]).is_empty());
    assert_eq!(ids(menu("history", false)), vec!["close", "maximize", "clear_history"]);
    assert_eq!(menu("history", true)[1].label, "Restore");
    assert_eq!(menu("waveform", false)[1].label, "Maximize");
}

#[test]
fn metadata_display_defaults_toggle_and_round_trip() {
    let mut m = MetadataDisplay::default();
    assert_eq!(m.report(), "name,duration,rate,channels");
    m.set(MetadataField::Duration, false);
    m.set(MetadataField::Size, true);
    m.set(MetadataField::Format, true);
    assert_eq!(m.report(), "name,rate,channels,format,size");
    assert_eq!(MetadataDisplay::from_ids(Some(&m.ids())), m);
    assert_eq!(MetadataDisplay::from_ids::<&str>(None), MetadataDisplay::default());
    assert_eq!(MetadataDisplay::from_ids(Some(&["bogus", "size"])).report(), "size");
    assert_eq!(MetadataDisplay::from_ids::<&str>(Some(&[])).report(), "none");
}
