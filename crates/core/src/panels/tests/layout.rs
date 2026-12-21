//! Unit tests for default zone assignments, editor panel rules, tab ordering, cycling, and maximize state.

use super::super::*;
use super::all;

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
