//! Unit tests for panel registration, visibility sets, docking layout, dividers, floating windows, and panel menus.

mod codec;
mod dividers;
mod floating;
mod layout;
mod monitors_menu;

use super::*;

/// Returns the default panel set with every registered panel shown.
pub(super) fn all() -> PanelSet {
    PanelSet::default()
}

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
