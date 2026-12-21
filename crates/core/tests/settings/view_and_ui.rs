//! Spectral divider/band, status bar fields, large controls, face mode, and Levels strip settings.

use wavcraft_core::settings::Settings;

use super::TempDir;

#[test]
fn spectral_divider_share_survives_a_save_and_a_load() {
    use wavcraft_core::settings::{DEFAULT_SPEC_SPLIT_PCT, MAX_SPEC_SPLIT_PCT, MIN_SPEC_SPLIT_PCT};
    let dir = TempDir::new("spectral-split");
    let file = dir.0.join("settings.txt");
    assert_eq!(Settings::default().spec_split_pct, DEFAULT_SPEC_SPLIT_PCT);
    assert!(!Settings::default().to_text().contains("spec_split_pct"), "the default is not written");
    let s = Settings { spec_split_pct: 35, ..Settings::default() };
    s.save(&file).unwrap();
    assert_eq!(Settings::load(&file), s);
    // Out of the divider's limits, or not a number: the default stays, the rest of the file reads.
    for bad in [MIN_SPEC_SPLIT_PCT - 1, MAX_SPEC_SPLIT_PCT + 1] {
        assert_eq!(
            Settings::parse(&format!(
                "spec_split_pct = {bad}
"
            ))
            .spec_split_pct,
            DEFAULT_SPEC_SPLIT_PCT
        );
    }
    assert_eq!(
        Settings::parse(
            "spec_split_pct = lots
spec_db_range = 120
"
        )
        .spec_db_range,
        120
    );
    assert!(Settings::default().set("spec_split_pct", "95").is_err());
}

#[test]
fn the_status_bar_fields_and_the_spectral_band_are_kept_in_the_file() {
    use wavcraft_core::freq_axis::FreqAxis;
    use wavcraft_core::statusbar::{StatusField, StatusFields};
    let dir = TempDir::new("view");
    let file = dir.0.join("settings.txt");
    let mut fields = StatusFields::default();
    fields.set(StatusField::FileSize, true);
    fields.set(StatusField::Channels, false);
    let axis = FreqAxis { min_hz: 250.5, max_hz: 8_000.0, log: false, partial: false };
    let s = Settings { status_fields: fields, spectral_view: Some(axis), ..Settings::default() };
    s.save(&file).unwrap();
    assert_eq!(Settings::load(&file), s);
    // No key: the defaults. An empty list: nothing shown. A band that makes no sense: ignored.
    assert_eq!(Settings::parse("session_folder =\n").status_fields, StatusFields::default());
    assert!(Settings::parse("status_fields =\n").status_fields.shown().is_empty());
    for bad in ["spectral_view = 500 100 log", "spectral_view = x y", "spectral_view = 1 2 sideways", "spectral_view = -5 10"] {
        assert_eq!(Settings::parse(bad).spectral_view, None, "{bad}");
    }
    let partly = Settings::parse("spectral_view = 0 8000 log_partial").spectral_view.unwrap();
    assert!(partly.log && partly.partial);
    assert!(Settings::parse(&Settings { spectral_view: Some(partly), ..Settings::default() }.to_text()).spectral_view == Some(partly));
    assert_eq!(
        Settings::parse("spectral_view = 100 2000").spectral_view,
        Some(FreqAxis { min_hz: 100.0, max_hz: 2000.0, log: true, partial: false })
    );
}

#[test]
fn large_controls_is_saved_and_defaults_to_off() {
    let mut s = Settings::default();
    assert_eq!(s.get("large_controls").unwrap(), "false", "off by default");
    assert!(wavcraft_core::settings::KEYS.contains(&"large_controls"), "large_controls is in KEYS");
    let dir = TempDir::new("large-controls");
    let file = dir.0.join("settings.txt");
    s.set("large_controls", "true").unwrap();
    s.save(&file).unwrap();
    let back = Settings::load(&file);
    assert_eq!(back.get("large_controls").unwrap(), "true", "survives save and load");
    assert!(back.large_controls);
    let mut fresh = Settings::default();
    assert!(fresh.set("large_controls", "banana").is_err(), "banana is refused");
    assert_eq!(fresh.get("large_controls").unwrap(), "false", "the value stays false");
}

#[test]
fn the_face_is_saved_and_a_bad_value_is_the_default() {
    let mut s = Settings::default();
    assert_eq!(s.get("face").unwrap(), "studio", "studio by default");
    assert!(wavcraft_core::settings::KEYS.contains(&"face"), "face is in KEYS");
    let dir = TempDir::new("face");
    let file = dir.0.join("settings.txt");
    s.set("face", "podcast").unwrap();
    s.save(&file).unwrap();
    let back = Settings::load(&file);
    assert_eq!(back.get("face").unwrap(), "podcast", "survives save and load");
    assert_eq!(back.face, wavcraft_core::settings::Face::Podcast);
    let mut fresh = Settings::default();
    assert!(fresh.set("face", "banana").is_err(), "banana is refused");
    assert_eq!(fresh.get("face").unwrap(), "studio", "the value stays studio");
}

#[test]
fn hiding_the_levels_strip_survives_a_settings_save_and_load() {
    // I2.1: show_levels is on by default; off is saved, and every other key comes back unchanged.
    let default = Settings::default();
    assert!(default.show_levels, "the Levels strip is shown by default");
    assert_eq!(default.get("show_levels").unwrap(), "on");
    assert!(wavcraft_core::settings::KEYS.contains(&"show_levels"), "show_levels is in KEYS");
    assert!(!default.to_text().contains("show_levels"), "a default file does not write show_levels");

    let dir = TempDir::new("show-levels");
    let file = dir.0.join("settings.txt");
    let mut s = Settings { show_levels: false, ..Settings::default() };
    s.save(&file).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.lines().any(|l| l == "show_levels = off"), "off is written: {text}");
    let back = Settings::load(&file);
    assert!(!back.show_levels, "hidden survives save and load");
    assert_eq!(back.get("show_levels").unwrap(), "off");
    assert_eq!(back, s, "every other key is unchanged");

    let mut fresh = Settings::default();
    assert!(fresh.set("show_levels", "banana").is_err(), "banana is refused");
    assert!(fresh.show_levels, "the value stays true");

    s.set("show_levels", "on").unwrap();
    assert!(s.show_levels, "set on shows the strip again");
    s.save(&file).unwrap();
    assert!(Settings::load(&file).show_levels, "shown again survives save and load");
}
