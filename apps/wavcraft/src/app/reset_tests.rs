//! Tests for preference reset preserving custom shortcuts.

use super::*;

/// Every reset path calls `reset_preference_files`; it moves settings.txt aside and leaves the
/// custom shortcuts and the active shortcut set as they were.
#[test]
fn a_reset_keeps_custom_shortcuts_and_the_active_set() {
    let dir = std::env::temp_dir().join(format!("wavcraft-app-reset-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    let shortcuts = "edit.undo = Ctrl+U\n";
    std::fs::write(dir.join("settings.txt"), "session_folder = /x\n").expect("settings");
    std::fs::write(dir.join("shortcuts.txt"), shortcuts).expect("shortcuts");
    let store = SetStore::new(&dir);
    let set = store.save("Mine", &Keymap::default()).expect("save set");
    store.set_active(Some(&set)).expect("activate set");

    reset_preference_files(&dir).expect("reset");

    assert!(!dir.join("settings.txt").exists(), "settings.txt was not moved aside");
    assert!(dir.join("settings.txt.reset-1").is_file());
    assert_eq!(std::fs::read_to_string(dir.join("shortcuts.txt")).expect("read"), shortcuts);
    assert!(!dir.join("shortcuts.txt.reset-1").exists());
    assert_eq!(store.active().as_deref(), Some(set.as_str()));
    let _ = std::fs::remove_dir_all(&dir);
}
