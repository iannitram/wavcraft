//! Theme palette role contrast and live theme-set switching tests.

use super::*;

/// The roles that must change between the dark and the light set. `white`, `black` and the
/// fixed `CHANNEL` colours are not in this list: they are the same in both on purpose.
fn themed(p: &Palette) -> Vec<(&'static str, Color32)> {
    vec![
        ("background", p.background),
        ("well", p.well),
        ("ruler", p.ruler),
        ("button_off", p.button_off),
        ("meter_track", p.meter_track),
        ("track_header", p.track_header),
        ("track_header_selected", p.track_header_selected),
        ("track_header_idle", p.track_header_idle),
        ("track_lane", p.track_lane),
        ("grid", p.grid),
        ("hairline", p.hairline),
        ("divider", p.divider),
        ("control_edge", p.control_edge),
        ("selected_fill", p.selected_fill),
        ("selected_text", p.selected_text),
        ("text", p.text),
        ("text_strong", p.text_strong),
        ("text_dim", p.text_dim),
        ("text_faint", p.text_faint),
        ("canvas_text", p.canvas_text),
        ("alert", p.alert),
        ("cursor", p.cursor),
        ("caution", p.caution),
        ("ok", p.ok),
        ("ok_dim", p.ok_dim),
        ("accent", p.accent),
        ("accent_fill", p.accent_fill),
        ("range_fill", p.range_fill),
        ("selection", p.selection),
        ("playhead", p.playhead),
        ("timecode", p.timecode),
        ("band_fill", p.band_fill),
        ("band_outline", p.band_outline),
        ("marker", p.marker),
        ("map_silence", p.map_silence),
        ("map_speech", p.map_speech),
        ("map_loud", p.map_loud),
    ]
}

#[test]
fn every_themed_role_differs_between_dark_and_light() {
    for ((name, dark), (_, light)) in themed(&DARK).into_iter().zip(themed(&LIGHT)) {
        assert_ne!(dark, light, "role {name} is the same in both sets");
    }
}

#[test]
fn switching_the_set_changes_what_panels_read() {
    let _guard = SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_dark(true);
    assert_eq!(pal(), &DARK);
    assert_ne!(pal().background, LIGHT.background);
    set_dark(false);
    assert_eq!(pal(), &LIGHT);
    assert_ne!(pal().text, DARK.text);
    set_theme(ThemeSet::Charcoal);
    assert_eq!(pal(), &CHARCOAL);
    assert!(active_set().is_dark_chrome());
    assert_ne!(CHARCOAL.background, DARK.background);
    set_theme(ThemeSet::Classic);
    assert_eq!(pal(), &CLASSIC);
    assert!(!active_set().is_dark_chrome());
    assert_eq!(CLASSIC.background, Color32::BLACK);
    assert_ne!(CLASSIC.ruler, DARK.ruler);
    assert_ne!(CLASSIC.canvas_text, CLASSIC.background);
    let classic_v = visuals_for(ThemeSet::Classic);
    assert_eq!(classic_v.window_corner_radius, CornerRadius::ZERO);
    let charcoal_v = visuals_for(ThemeSet::Charcoal);
    assert_ne!(charcoal_v.panel_fill, egui::Visuals::dark().panel_fill);
    set_green_accent(true);
    set_theme(ThemeSet::Charcoal);
    assert_eq!(pal(), &CHARCOAL_GREEN);
    let green_v = visuals_for(ThemeSet::Charcoal);
    assert!(green_v.selection.bg_fill.g() > green_v.selection.bg_fill.b(), "green accent uses green selection fill");
    set_green_accent(false);
    set_dark(true);
}
