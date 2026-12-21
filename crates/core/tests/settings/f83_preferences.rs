//! Feature f83 preferences: defaults, round-trip persistence, backward compatibility, and validation.

use wavcraft_core::settings::Settings;

use super::TempDir;

/// Every key f83 added, with a value that is not its default.
const F83_CHANGED: [(&str, &str); 13] = [
    ("spec_window", "blackman-harris"),
    ("spec_resolution", "4096"),
    ("spec_db_range", "120"),
    ("spec_play_selected_freqs", "true"),
    ("time_display", "smpte_2997df"),
    ("loudness_target_lufs", "-23"),
    ("true_peak_ceiling_dbtp", "-2.5"),
    ("zoom_factor", "3"),
    ("extend_selection", "anchor"),
    ("context_channel_editing", "true"),
    ("theme", "light"),
    ("waveform_colour", "amber"),
    ("ui_brightness", "0.8"),
];

const F83_DEFAULTS: [(&str, &str); 13] = [
    ("spec_window", "hann"),
    ("spec_resolution", "2048"),
    ("spec_db_range", "100"),
    ("spec_play_selected_freqs", "false"),
    ("time_display", "decimal"),
    ("loudness_target_lufs", "-16"),
    ("true_peak_ceiling_dbtp", "-1"),
    ("zoom_factor", "2"),
    ("extend_selection", "nearest"),
    ("context_channel_editing", "false"),
    ("theme", "dark"),
    ("waveform_colour", "green"),
    ("ui_brightness", "1"),
];

#[test]
fn context_channel_editing_is_off_by_default() {
    assert!(!Settings::default().context_channel_editing);
}

#[test]
fn the_new_preferences_start_at_their_defaults_and_every_key_is_listed() {
    let s = Settings::default();
    for (k, v) in F83_DEFAULTS {
        assert_eq!(s.get(k).unwrap(), v, "{k}");
        assert!(wavcraft_core::settings::KEYS.contains(&k), "{k} is in KEYS");
    }
    assert_eq!((s.loudness_target(), s.true_peak_ceiling()), (-16.0, -1.0), "the owner's defaults");
}

#[test]
fn every_new_preference_round_trips_through_the_file() {
    let dir = TempDir::new("f83");
    let file = dir.0.join("settings.txt");
    let mut s = Settings::default();
    for (k, v) in F83_CHANGED {
        s.set(k, v).unwrap_or_else(|e| panic!("{k}: {e}"));
        assert_eq!(s.get(k).unwrap(), v, "{k}");
    }
    s.save(&file).unwrap();
    let back = Settings::load(&file);
    assert_eq!(back, s);
    for (k, v) in F83_CHANGED {
        assert_eq!(back.get(k).unwrap(), v, "{k} after reload");
    }
    assert_eq!(back.waveform_rgb(), wavcraft_core::settings::WaveColour::Amber.rgb());
}

#[test]
fn a_settings_file_from_before_the_new_keys_loads_with_their_defaults() {
    let s = Settings::parse("session_folder =\ncrossfade_edge_ms = 7\nautoscroll = off\n");
    assert_eq!(s.edge_ms, 7);
    for (k, v) in F83_DEFAULTS {
        assert_eq!(s.get(k).unwrap(), v, "{k}");
    }
}

#[test]
fn bad_values_for_the_new_preferences_are_refused_and_change_nothing() {
    let bad = [
        ("spec_window", "triangle"),
        ("spec_resolution", "1000"),
        ("spec_resolution", "x"),
        ("spec_db_range", "39"),
        ("spec_db_range", "161"),
        ("spec_play_selected_freqs", "yes"),
        ("time_display", "hex"),
        ("loudness_target_lufs", "1"),
        ("loudness_target_lufs", "-71"),
        ("true_peak_ceiling_dbtp", "0.5"),
        ("true_peak_ceiling_dbtp", "-21"),
        ("zoom_factor", "1"),
        ("zoom_factor", "9"),
        ("extend_selection", "left"),
        ("context_channel_editing", "1"),
        ("theme", "sepia"),
        ("waveform_colour", "#ff0000"),
        ("ui_brightness", "0.1"),
        ("ui_brightness", "inf"),
    ];
    let mut s = Settings::default();
    for (k, v) in bad {
        assert!(s.set(k, v).is_err(), "{k} = {v} should be refused");
    }
    assert_eq!(s, Settings::default());
    // And a bad value in a file leaves the default, as an unknown key is ignored.
    assert_eq!(Settings::parse("theme = sepia\nzoom_factor = 99\n"), Settings::default());
}

#[test]
fn the_spectral_preferences_set_the_displays_fft_length_and_floor() {
    let mut s = Settings::default();
    s.set("spec_resolution", "512").unwrap();
    s.set("spec_db_range", "80").unwrap();
    let mut p = wavcraft_core::SpectrogramParams::default();
    s.apply_to_spectrogram(&mut p);
    assert_eq!((p.fft_size, p.floor_db, p.ceil_db), (512, -80.0, 0.0));
}
