//! Custom frame rate, playback quality, input monitoring, mouse wheel/click, snap, and zoom presets.

use wavcraft_core::settings::Settings;

use super::TempDir;

#[test]
fn the_custom_frame_rate_is_saved_and_read_back() {
    use wavcraft_core::TimeFormat;
    let t = TempDir::new("custom-fps");
    let file = t.0.join("settings.txt");
    assert_eq!(Settings::load(&file).custom_fps, 48, "the default");
    for n in [2u16, 7, 48, 999, 1000] {
        Settings { time_display: TimeFormat::Custom(n), custom_fps: n, ..Settings::default() }.save(&file).unwrap();
        let back = Settings::load(&file);
        assert_eq!((back.custom_fps, back.time_display), (n, TimeFormat::Custom(n)));
    }
    // Out of range or unreadable: the earlier value stays.
    for bad in ["1", "0", "1001", "-5", "abc", "", "24.5", "99999999999"] {
        assert_eq!(Settings::parse(&format!("custom_fps = {bad}\n")).custom_fps, 48, "{bad:?}");
    }
    assert_eq!(Settings::parse("custom_fps = 120\ntime_display = custom\n").time_display, TimeFormat::Custom(120), "either line order");
    assert_eq!(Settings::parse("time_display = custom\ncustom_fps = 120\n").time_display, TimeFormat::Custom(120));
    assert_eq!(Settings::parse("time_display = cd75\n").time_display, TimeFormat::Cd75);
}

#[test]
fn the_playback_quality_is_stored_and_a_bad_word_is_the_default() {
    use wavcraft_core::resample::Quality;
    let dir = TempDir::new("quality");
    let file = dir.0.join("settings.txt");
    assert_eq!(Settings::default().playback_quality, Quality::High);
    let s = Settings { playback_quality: Quality::Fast, ..Default::default() };
    s.save(&file).unwrap();
    assert!(std::fs::read_to_string(&file).unwrap().contains("playback_quality = fast"));
    assert_eq!(Settings::load(&file).playback_quality, Quality::Fast);
    assert_eq!(Settings::parse("playback_quality = best\n").playback_quality, Quality::High);
    assert!(Settings::default().set("playback_quality", "best").is_err());
}

#[test]
fn the_monitor_preference_round_trips_and_defaults_off() {
    assert!(!Settings::parse("").monitor_input, "off by default");
    let s = Settings { monitor_input: true, ..Settings::default() };
    assert!(Settings::parse(&s.to_text()).monitor_input);
}

#[test]
fn wheel_zoom_setting_round_trips_and_defaults_to_the_pointer() {
    assert!(!Settings::default().wheel_zoom_playhead);
    let at_playhead = Settings { wheel_zoom_playhead: true, ..Settings::default() };
    assert!(at_playhead.to_text().contains("wheel_zoom = playhead"));
    assert!(Settings::parse(&at_playhead.to_text()).wheel_zoom_playhead);
    assert!(!Settings::default().to_text().contains("wheel_zoom"));
    let mut s = Settings::default();
    assert!(s.set("wheel_zoom", "playhead").is_ok() && s.wheel_zoom_playhead);
    assert!(s.set("wheel_zoom", "pointer").is_ok() && !s.wheel_zoom_playhead);
}

#[test]
fn right_click_setting_round_trips_and_defaults_to_the_menu() {
    // As in Audition, a right-click opens the context menu unless the file says `extend`.
    assert!(Settings::default().right_click_menu);
    assert!(Settings::parse("").right_click_menu);
    let extend = Settings { right_click_menu: false, ..Settings::default() };
    assert!(extend.to_text().contains("right_click = extend"));
    assert!(!Settings::parse(&extend.to_text()).right_click_menu);
    // The default is not written, so a file without the key opens the menu.
    let menu = Settings::default();
    assert!(!menu.to_text().contains("right_click"));
    assert!(Settings::parse(&menu.to_text()).right_click_menu);
    // An older file's `menu` still means the menu, and unknown values mean the default.
    assert!(Settings::parse("right_click = menu").right_click_menu);
    assert!(Settings::parse("right_click = banana").right_click_menu);
}

#[test]
fn snapping_choices_last_from_run_to_run() {
    use wavcraft_core::snap::SnapSettings;
    let dir = TempDir::new("snap");
    let file = dir.0.join("settings.txt");
    assert_eq!(Settings::load(&file).snap, SnapSettings::default());
    let snap = SnapSettings { enabled: false, zero_crossings: true, ruler_coarse: false, ruler_fine: true, edges: false, markers: false };
    Settings { snap, ..Settings::default() }.save(&file).unwrap();
    assert_eq!(Settings::load(&file).snap, snap);
    // A value that is not a switch leaves the default; a file without the keys is the defaults.
    let s = Settings::parse("snap_ruler_fine = maybe\nsnap_edges = off\n");
    assert_eq!((s.snap.ruler_fine, s.snap.edges), (false, false));
    assert_eq!(Settings::parse("session_folder = /x\n").snap, SnapSettings::default());
    // A default file keeps the old format: no snap lines are written.
    assert!(!Settings::default().to_text().contains("snap_"));
}

#[test]
fn f68_the_channel_layout_is_kept_in_the_settings_file() {
    use wavcraft_core::ChannelLayout;
    assert_eq!(Settings::default().channel_layout, ChannelLayout::Stacked);
    let dir = TempDir::new("f68-layout");
    let file = dir.0.join("settings.txt");
    let s = Settings { channel_layout: ChannelLayout::Layered, ..Settings::default() };
    s.save(&file).unwrap();
    assert_eq!(Settings::load(&file).channel_layout, ChannelLayout::Layered);
    assert_eq!(Settings::parse("channel_layout = nonsense").channel_layout, ChannelLayout::Stacked);
}

#[test]
fn f69_zoom_presets_are_saved_and_bad_values_fall_back() {
    let dir = TempDir::new("zoom-presets");
    let file = dir.0.join("settings.txt");
    let mut s = Settings::default();
    s.zoom_presets.set(3, 42.0);
    s.save(&file).unwrap();
    assert_eq!(Settings::load(&file), s);
    assert_eq!(Settings::default().zoom_presets, wavcraft_core::view::ZoomPresets::default());
    assert_eq!(Settings::parse("zoom_presets = 3,4\n").zoom_presets.0[..2], [3.0, 4.0]);
    assert_eq!(Settings::parse("zoom_presets = banana\n").zoom_presets, wavcraft_core::view::ZoomPresets::default());
}
