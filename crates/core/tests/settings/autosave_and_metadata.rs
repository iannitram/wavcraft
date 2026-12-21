//! Auto Save, cache budget, save-metadata migration (A262), and marker-column preferences.

use std::path::PathBuf;

use wavcraft_core::settings::Settings;

use super::TempDir;

#[test]
fn the_preferences_default_to_the_old_behaviour() {
    let s = Settings::default();
    assert!(s.autosave_enabled, "Auto Save is on by default");
    assert_eq!((s.autosave_interval_secs, s.autosave_keep_days, s.cache_mb), (2, 30, None));
    assert_eq!(s.cache_bytes(), wavcraft_core::store::default_cache_bytes(), "the cache budget is unchanged until set");
}

#[test]
fn the_preferences_round_trip_through_the_file() {
    let dir = TempDir::new("prefs");
    let file = dir.0.join("settings.txt");
    let mut s = Settings::default();
    s.set("autosave_enabled", "off").unwrap();
    s.set("autosave_interval_secs", "15").unwrap();
    s.set("autosave_keep_days", "7").unwrap();
    s.set("cache_mb", "512").unwrap();
    s.save(&file).unwrap();
    let back = Settings::load(&file);
    assert_eq!(back, s);
    assert_eq!((back.autosave_enabled, back.autosave_interval_secs, back.autosave_keep_days, back.cache_mb), (false, 15, 7, Some(512)));
    assert_eq!(back.cache_bytes(), 512 << 20);
    s.set("cache_mb", "default").unwrap();
    s.save(&file).unwrap();
    assert_eq!(Settings::load(&file).cache_mb, None, "an unset cache size stays unset");
}

#[test]
fn a_file_from_before_the_preferences_still_loads_with_the_defaults() {
    let s = Settings::parse("# old file\nsession_folder = /Volumes/Big/ws\n");
    assert_eq!(s, Settings { session_folder: Some(PathBuf::from("/Volumes/Big/ws")), ..Settings::default() });
}

#[test]
fn bad_preference_values_are_refused_and_change_nothing() {
    let mut s = Settings::default();
    for (k, v) in [
        ("autosave_enabled", "maybe"),
        ("autosave_interval_secs", "0"),
        ("autosave_interval_secs", "x"),
        ("autosave_keep_days", "0"),
        ("cache_mb", "1"),
        ("cache_mb", "-5"),
        ("nope", "1"),
    ] {
        assert!(s.set(k, v).is_err(), "{k}={v}");
    }
    assert_eq!(s, Settings::default());
    // The same values in a hand-edited file are ignored, the rest still read.
    let p = Settings::parse("autosave_interval_secs = 99999\nautosave_keep_days = 10\ncache_mb = abc\n");
    assert_eq!((p.autosave_interval_secs, p.autosave_keep_days, p.cache_mb), (2, 10, None));
    assert_eq!(s.get("autosave_enabled").unwrap(), "on");
    assert_eq!(s.get("cache_mb").unwrap(), "default");
    assert!(s.get("zzz").is_err());
}

#[test]
fn a262_include_metadata_defaults_on_and_round_trips() {
    assert!(Settings::parse("").save_include_metadata);
    let off = Settings { save_include_metadata: false, ..Settings::default() };
    assert!(!Settings::parse(&off.to_text()).save_include_metadata);
    assert!(Settings::parse(&Settings::default().to_text()).save_include_metadata);
}

#[test]
fn old_save_markers_and_metadata_keys_map_onto_save_include_metadata() {
    // Both old keys false means off.
    let s = Settings::parse("save_markers = false\nsave_metadata = false\n");
    assert!(!s.save_include_metadata, "both false -> off");

    // Only one old key false means on.
    let s = Settings::parse("save_markers = false\n");
    assert!(s.save_include_metadata, "only markers false -> on");

    let s = Settings::parse("save_metadata = false\n");
    assert!(s.save_include_metadata, "only metadata false -> on");

    // One false and one true means on.
    let s = Settings::parse("save_markers = false\nsave_metadata = true\n");
    assert!(s.save_include_metadata, "markers false, metadata true -> on");

    let s = Settings::parse("save_markers = true\nsave_metadata = false\n");
    assert!(s.save_include_metadata, "markers true, metadata false -> on");

    // Both true means on.
    let s = Settings::parse("save_markers = true\nsave_metadata = true\n");
    assert!(s.save_include_metadata, "both true -> on");

    // When the new key is present, it wins regardless of old keys.
    let s = Settings::parse("save_markers = false\nsave_metadata = false\nsave_include_metadata = 1\n");
    assert!(s.save_include_metadata, "new key wins (1)");

    let s = Settings::parse("save_markers = true\nsave_metadata = true\nsave_include_metadata = 0\n");
    assert!(!s.save_include_metadata, "new key wins (0)");
}

#[test]
fn marker_columns_are_saved_and_unknown_names_ignored() {
    use wavcraft_core::settings::MarkerColumns;
    let dir = TempDir::new("marker-columns");
    let file = dir.0.join("settings.txt");
    assert!(Settings::load(&file).marker_columns.duration, "shown by default");
    let mut s = Settings::default();
    s.marker_columns.duration = false;
    s.marker_columns.description = true;
    s.save(&file).unwrap();
    let back = Settings::load(&file);
    assert_eq!(back.marker_columns, s.marker_columns);
    assert_eq!(back.marker_columns.to_list(), "start,end,type,description");
    assert_eq!(MarkerColumns::from_list("end, bogus ,type").to_list(), "end,type");
    assert_eq!(
        Settings::parse(
            "marker_columns =
"
        )
        .marker_columns
        .to_list(),
        "",
        "an empty list hides them all"
    );
}
