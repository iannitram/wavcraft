use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::settings::Settings;

use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-bundle-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn write(dir: &Path, name: &str, text: &str) {
    let p = dir.join(name);
    std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
    std::fs::write(p, text).expect("write");
}

#[test]
fn export_then_import_round_trips_every_file() {
    let (a, b) = (scratch("rt-a"), scratch("rt-b"));
    write(&a, "settings.txt", "session_folder = /some/where\n");
    write(&a, "shortcuts.txt", "edit.undo = Ctrl+U\nnaïve = ünï\n");
    write(&a, "workspaces/Mixing 1.txt", "panel = left\n\nlast line without newline");
    let file = a.join("out").join("bundle.wavset");
    export(&a, &file).expect("export");
    let names = import(&b, &file).expect("import");
    assert_eq!(names, ["settings.txt", "shortcuts.txt", "workspaces/Mixing 1.txt"]);
    assert_eq!(Bundle::collect(&a).expect("a"), Bundle::collect(&b).expect("b"));
    assert_eq!(std::fs::read_to_string(b.join("workspaces/Mixing 1.txt")).expect("read"), "panel = left\n\nlast line without newline");
}

#[test]
fn a_missing_settings_file_exports_the_defaults() {
    let a = scratch("defaults");
    let b = Bundle::collect(&a).expect("collect");
    assert_eq!(b.files.len(), 1);
    assert_eq!(Settings::parse(&b.files["settings.txt"]), Settings::default());
}

#[test]
fn import_keeps_the_old_files_aside() {
    let (a, b) = (scratch("aside-a"), scratch("aside-b"));
    write(&a, "settings.txt", "session_folder = /new\n");
    let file = a.join("s.wavset");
    export(&a, &file).expect("export");
    write(&b, "settings.txt", "session_folder = /old\n");
    import(&b, &file).expect("import");
    assert_eq!(std::fs::read_to_string(b.join("settings.txt")).expect("r"), "session_folder = /new\n");
    assert_eq!(std::fs::read_to_string(b.join("settings.txt.old")).expect("r"), "session_folder = /old\n");
}

#[test]
fn a_bad_bundle_changes_nothing() {
    let a = scratch("bad");
    write(&a, "settings.txt", "session_folder = /keep\n");
    let good = Bundle { files: BTreeMap::from([("settings.txt".to_string(), "session_folder = /x\n".to_string())]) }.to_text();
    let cases: Vec<(&str, String)> = vec![
        ("empty", String::new()),
        ("wrong header", "hello\nend\n".into()),
        ("no end", good.replace("end\n", "")),
        ("cut short", good[..good.len() - 12].to_string()),
        ("wrong length", good.replace("file settings.txt 20", "file settings.txt 19")),
        ("no settings.txt", format!("{MAGIC}\nfile shortcuts.txt 1\nx\nend\n")),
        ("traversal", format!("{MAGIC}\nfile ../settings.txt 1\nx\nend\n")),
        ("absolute", format!("{MAGIC}\nfile /etc/passwd 1\nx\nend\n")),
        ("nested", format!("{MAGIC}\nfile workspaces/a/b.txt 1\nx\nend\n")),
        ("dot-dot workspace", format!("{MAGIC}\nfile workspaces/..txt 1\nx\nend\n")),
        ("unknown file", format!("{MAGIC}\nfile other.bin 1\nx\nend\n")),
        ("unknown key", format!("{MAGIC}\nfile settings.txt 9\nbogus = 1\nend\n")),
        ("line without =", format!("{MAGIC}\nfile settings.txt 4\nabcd\nend\n")),
        ("twice", format!("{MAGIC}\nfile settings.txt 0\n\nfile settings.txt 0\n\nend\n")),
    ];
    for (what, text) in cases {
        let file = a.join("in.wavset");
        std::fs::write(&file, &text).expect("write");
        assert!(import(&a, &file).is_err(), "{what} must be refused");
        assert_eq!(std::fs::read_to_string(a.join("settings.txt")).expect("r"), "session_folder = /keep\n", "{what} changed the file");
        assert!(!a.join("settings.txt.old").exists(), "{what} left a .old");
        assert!(!a.join("settings.txt.new").exists(), "{what} left a .new");
    }
}

#[test]
fn a_file_that_is_not_text_or_is_huge_is_refused() {
    let a = scratch("binary");
    let file = a.join("b.wavset");
    std::fs::write(&file, [0xff, 0xfe, 0x00, 0x01]).expect("write");
    assert!(read_checked(&file).is_err());
    assert!(Bundle::parse(&"x".repeat(MAX_BUNDLE_BYTES + 1)).is_err());
    assert!(read_checked(&a.join("missing")).is_err());
}

/// A device reports a size of 0 and never ends: only a capped read stops.
#[cfg(unix)]
#[test]
fn a_path_that_hides_its_size_is_read_no_further_than_the_limit() {
    let refused = read_checked(std::path::Path::new("/dev/zero")).map(|_| ());
    assert!(refused.as_ref().is_err_and(|e| e.contains("larger than")), "{refused:?}");
}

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
