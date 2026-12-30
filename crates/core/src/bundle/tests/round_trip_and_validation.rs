//! Export/import round-trip, backup, and invalid-bundle rejection tests.

use super::*;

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
