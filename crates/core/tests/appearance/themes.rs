//! Tests for Charcoal/Classic themes, layout style, accent, startup view, and legacy `studio` aliases.

use super::*;

#[test]
fn charcoal_and_classic_themes_round_trip_and_adjust_default_waveform() {
    use wavcraft_core::settings::{Theme, WaveColour};

    let mut s = Settings::default();
    let base_green = s.waveform_rgb();

    s.set("theme", "charcoal").unwrap();
    assert_eq!(s.theme, Theme::Charcoal);
    assert_eq!(s.get("theme").unwrap(), "charcoal");
    assert_ne!(s.waveform_rgb(), base_green);
    let parsed_charcoal = Settings::parse(&s.to_text());
    assert_eq!(parsed_charcoal.theme, Theme::Charcoal);

    s.set("theme", "classic").unwrap();
    assert_eq!(s.theme, Theme::Classic);
    assert_eq!(s.get("theme").unwrap(), "classic");
    assert_eq!(s.waveform_rgb(), [0, 240, 72], "classic theme uses phosphor green by default");
    let parsed_classic = Settings::parse(&s.to_text());
    assert_eq!(parsed_classic.theme, Theme::Classic);

    // An explicit non-green waveform pick always wins over the theme default.
    s.set("waveform_colour", "amber").unwrap();
    assert_eq!(s.waveform_rgb(), WaveColour::Amber.rgb());

    s.set("layout_style", "workbench").unwrap();
    assert_eq!(s.get("layout_style").unwrap(), "workbench");
    assert_eq!(Settings::parse(&s.to_text()).layout_style, wavcraft_core::settings::LayoutStyle::Workbench);
    assert!(s.set("layout_style", "unknown").is_err());

    s.set("ui_accent", "green").unwrap();
    assert_eq!(s.get("ui_accent").unwrap(), "green");
    assert_eq!(Settings::parse(&s.to_text()).ui_accent, wavcraft_core::settings::UiAccent::Green);
    assert!(s.set("ui_accent", "purple").is_err());

    s.set("startup_view", "multitrack").unwrap();
    assert_eq!(s.get("startup_view").unwrap(), "multitrack");
    assert_eq!(Settings::parse(&s.to_text()).startup_view, wavcraft_core::settings::StartupView::Multitrack);
    assert!(s.set("startup_view", "other").is_err());
}

#[test]
fn a_saved_studio_theme_and_layout_read_as_charcoal_and_workbench() {
    use wavcraft_core::settings::{LayoutStyle, Theme};

    // Before 2026-12-09 the Charcoal theme and the Workbench layout were both saved as "studio";
    // a settings file from then keeps its look, and saving writes the new names.
    let s = Settings::parse(
        "theme = studio
layout_style = studio
",
    );
    assert_eq!(s.theme, Theme::Charcoal);
    assert_eq!(s.layout_style, LayoutStyle::Workbench);
    let text = s.to_text();
    assert!(text.contains("theme = charcoal"), "saving writes the new theme name");
    assert!(text.contains("layout_style = workbench"), "saving writes the new layout name");
    // "studio" is the face's word now, so PREF takes it as neither a theme nor a layout.
    let mut t = Settings::default();
    assert!(t.set("theme", "studio").is_err());
    assert!(t.set("layout_style", "studio").is_err());
}
