use super::*;

#[test]
fn dock_side_name_and_parse_round_trip() {
    for side in [DockSide::Left, DockSide::Right, DockSide::Bottom, DockSide::Center] {
        assert_eq!(DockSide::parse(side.name()), Some(side));
    }
    assert_eq!(DockSide::parse("  RIGHT "), Some(DockSide::Right));
    assert_eq!(DockSide::parse("Center"), Some(DockSide::Center));
    assert_eq!(DockSide::parse("top"), None);
    assert_eq!(ZONES, [DockSide::Left, DockSide::Right, DockSide::Bottom]);
}

#[test]
fn catalog_lookup_and_closable_rules() {
    assert_eq!(by_id(EDITOR), Some(&PanelInfo { id: EDITOR, title: "Editor", default_dock: DockSide::Center }));
    assert!(!is_closable(EDITOR));
    assert!(is_closable("history"));
    assert!(!is_closable("missing"));
    assert!(by_id("missing").is_none());
}

#[test]
fn items_for_includes_standard_own_and_file_listing_items() {
    let custom = MenuItem { id: "export", label: "Export…" };
    let own = [PanelItem { panel: "files", item: custom }, PanelItem { panel: "history", item: MenuItem { id: "other", label: "Other" } }];
    assert_eq!(items_for("files", &own, &["files"]), vec![STANDARD_ITEMS[0], STANDARD_ITEMS[1], custom, METADATA_ITEM]);
    assert_eq!(items_for("files", &own, &[]), vec![STANDARD_ITEMS[0], STANDARD_ITEMS[1], custom]);
    assert!(items_for("missing", &own, &["missing"]).is_empty());
}

#[test]
fn menu_swaps_maximize_label_when_maximized() {
    let normal = menu("history", false);
    assert_eq!(normal[1], MenuItem { id: "maximize", label: "Maximize" });
    assert_eq!(normal[2], PANEL_ITEMS[0].item);

    let max = menu("history", true);
    assert_eq!(max[1], MenuItem { id: "maximize", label: "Restore" });
    assert_eq!(max[2], PANEL_ITEMS[0].item);
    assert!(menu("missing", true).is_empty());
}

#[test]
fn panel_set_enforces_release_filtering_and_editor_protection() {
    let mut release = PanelSet::for_build(true);
    assert!(!release.offers("freq"));
    assert!(release.offers("history"));
    assert!(!release.is_shown("freq"));
    assert!(!release.set("freq", true));
    assert!(!release.set(EDITOR, false));
    assert!(release.set(EDITOR, true));
    assert_eq!(release.apply_action("window.hide.editor"), Some(Err("the Editor is always shown and can't be closed".into())));
    assert_eq!(release.apply_action("window.toggle.editor"), Some(Err("the Editor is always shown and can't be closed".into())));
    assert_eq!(release.apply_action("window.show.editor"), Some(Ok(true)));
    assert_eq!(release.apply_action("window.nope.history"), None);
    assert_eq!(release.apply_action("other.show.history"), None);
}

#[test]
fn panel_set_from_hidden_preserves_registry_order_and_ignores_editor() {
    let set = PanelSet::from_hidden(&["transcript", EDITOR, "missing", " rack "]);
    assert_eq!(set.hidden_ids(), vec!["rack", "transcript"]);
    assert!(set.is_shown(EDITOR));
    assert!(!set.is_shown("rack"));
    assert!(!set.is_shown("transcript"));
    assert!(set.report().contains("editor=1"));
    assert!(set.report().contains("rack=0"));
    assert!(set.report().contains("transcript=0"));
}
