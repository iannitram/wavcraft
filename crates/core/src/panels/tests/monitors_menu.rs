//! Unit tests for multi-monitor floating window tracking, panel context menus, and metadata display fields.

use super::super::*;
use crate::monitors::{self, Monitor};

/// Parses a semicolon-separated monitor specification string for layout tests.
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
