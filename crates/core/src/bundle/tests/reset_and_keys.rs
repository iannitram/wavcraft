//! Preference reset, bundle filename check, and merged settings key validation tests.

use super::*;

#[test]
fn reset_puts_preferences_aside_and_leaves_workspaces() {
    let a = scratch("reset");
    write(&a, "settings.txt", "session_folder = /x\n");
    write(&a, "shortcuts.txt", "a = b\n");
    write(&a, "workspaces/w.txt", "w\n");
    write(&a, "settings.txt.reset-1", "stale\n");
    let moved = reset_preferences(&a).expect("reset");
    assert_eq!(moved, ["settings.txt"]);
    assert!(!a.join("settings.txt").exists());
    assert_eq!(std::fs::read_to_string(a.join("settings.txt.reset-2")).expect("r"), "session_folder = /x\n");
    assert_eq!(std::fs::read_to_string(a.join("shortcuts.txt")).expect("r"), "a = b\n");
    assert!(!a.join("shortcuts.txt.reset-2").exists());
    assert_eq!(std::fs::read_to_string(a.join("settings.txt.reset-1")).expect("r"), "stale\n");
    assert!(a.join("workspaces/w.txt").is_file());
    assert!(reset_preferences(&a).expect("again").is_empty(), "nothing left to move");
}

#[test]
fn two_resets_in_a_row_keep_both_backups() {
    let a = scratch("two-resets");
    write(&a, "settings.txt", "session_folder = /first\n");
    write(&a, "shortcuts.txt", "a = b\n");
    reset_preferences(&a).expect("first reset");
    write(&a, "settings.txt", "session_folder = /second\n");
    write(&a, "shortcuts.txt", "c = d\n");
    reset_preferences(&a).expect("second reset");
    assert_eq!(std::fs::read_to_string(a.join("settings.txt.reset-1")).expect("r"), "session_folder = /first\n");
    assert_eq!(std::fs::read_to_string(a.join("settings.txt.reset-2")).expect("r"), "session_folder = /second\n");
    assert_eq!(std::fs::read_to_string(a.join("shortcuts.txt")).expect("r"), "c = d\n");
    assert!(!a.join("shortcuts.txt.reset-1").exists());
    assert!(!a.join("shortcuts.txt.reset-2").exists());
}

#[test]
fn a_reset_keeps_custom_shortcuts() {
    let a = scratch("keeps-shortcuts");
    let shortcuts = "edit.undo = Ctrl+U\nnaïve = ünï\n";
    write(&a, "settings.txt", "session_folder = /x\n");
    write(&a, "shortcuts.txt", shortcuts);
    reset_preferences(&a).expect("first reset");
    assert_eq!(std::fs::read(a.join("shortcuts.txt")).expect("r"), shortcuts.as_bytes());
    write(&a, "settings.txt", "session_folder = /y\n");
    reset_preferences(&a).expect("second reset");
    assert_eq!(std::fs::read(a.join("shortcuts.txt")).expect("r"), shortcuts.as_bytes());
    assert!(!a.join("shortcuts.txt.reset-1").exists());
    assert!(!a.join("shortcuts.txt.reset-2").exists());
}

#[test]
fn a_reset_never_overwrites_an_earlier_backup() {
    let a = scratch("no-overwrite");
    write(&a, "settings.txt.reset-1", "earlier backup\n");
    write(&a, "settings.txt", "session_folder = /now\n");
    reset_preferences(&a).expect("reset");
    assert_eq!(std::fs::read_to_string(a.join("settings.txt.reset-1")).expect("r"), "earlier backup\n");
    assert_eq!(std::fs::read_to_string(a.join("settings.txt.reset-2")).expect("r"), "session_folder = /now\n");
}

#[test]
fn a_reset_with_no_settings_file_does_not_fail() {
    let a = scratch("no-settings");
    assert!(reset_preferences(&a).expect("reset with nothing").is_empty());
    assert!(!a.join("settings.txt.reset-1").exists());
    write(&a, "workspaces/w.txt", "w\n");
    assert!(reset_preferences(&a).expect("reset with only a workspace").is_empty());
    assert!(a.join("workspaces/w.txt").is_file());
}

#[test]
fn names_are_checked() {
    for ok in ["settings.txt", "shortcuts.txt", "workspaces/Mix 1.txt", "workspaces/a-b_c.d.txt"] {
        assert!(is_bundle_name(ok), "{ok}");
    }
    for bad in [
        "",
        "workspaces/.txt",
        "workspaces/.hidden.txt",
        "workspaces/../x.txt",
        "workspaces/a/b.txt",
        "Settings.txt",
        "settings.txt/",
        "workspaces/a.bin",
        "workspaces/é.txt",
    ] {
        assert!(!is_bundle_name(bad), "{bad}");
    }
}

/// A settings file with the keys this build writes beyond session_folder (the merged
/// preferences: panels, crossfades, devices, time display, language and presets) is accepted
/// whole, so an export of a real setup imports back.
#[test]
fn a_settings_file_with_the_merged_keys_is_accepted() {
    let mut s = Settings { session_folder: Some(PathBuf::from("D:/sessions")), hidden_panels: vec!["levels".to_string()], ..Default::default() };
    s.set("crossfade_cut_join_ms", "20").expect("cut join");
    s.set("crossfade_edge_ms", "5").expect("edge");
    s.set("output_device", "Speakers").expect("output");
    s.set("time_display", "smpte_25").expect("time display");
    s.set("dither", "on").expect("dither");
    let text = s.to_text();
    assert!(Settings::validate(&text).is_ok(), "{:?}", Settings::validate(&text));
    assert_eq!(Settings::parse(&text).time_display, s.time_display);
    assert!(Settings::validate("crossfade_edge_ms = 99999").is_err());
    assert!(Settings::validate("no_such_key = 1").is_err());
    assert!(Settings::validate("color.nope = #ffffff").is_err());
}
