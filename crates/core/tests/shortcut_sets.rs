//! Shortcut sets (A293) and the visual keyboard's logic (A292).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use wavcraft_core::actions::ActionId;
use wavcraft_core::shortcut_sets::{SetStore, valid_name};
use wavcraft_core::shortcuts::{Command, Keymap, Shortcut};

#[path = "shortcut_sets/keyboard.rs"]
mod keyboard;

const SELECT_ALL: Command = Command::Action(ActionId::SelectAll);
const UNDO: Command = Command::Action(ActionId::Undo);

/// Parses a shortcut chord string for tests.
fn chord(text: &str) -> Shortcut {
    Shortcut::parse(text).expect("a chord")
}

/// Creates a fresh temporary `SetStore` directory for a test case.
fn store(name: &str) -> SetStore {
    let dir = std::env::temp_dir().join(format!("wavcraft-sets-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    SetStore::new(dir)
}

/// Returns a default `Keymap` with `SelectAll` assigned to `key`.
fn with_select_all(key: &str) -> Keymap {
    let mut m = Keymap::new();
    m.assign(SELECT_ALL, chord(key)).expect("free chord");
    m
}

#[test]
fn a_saved_set_loads_back_the_same_keymap() {
    let s = store("roundtrip");
    let map = with_select_all("Ctrl+K");
    assert_eq!(s.save("Mine", &map).as_deref(), Ok("Mine"));
    assert!(s.load("Mine").expect("loads") == map);
    assert_eq!(s.list(), vec!["Mine".to_string()]);
}

#[test]
fn sets_are_listed_sorted_and_the_default_is_not_stored() {
    let s = store("list");
    s.save("beta", &with_select_all("Ctrl+K")).expect("saves");
    s.save("Alpha", &with_select_all("Ctrl+L")).expect("saves");
    assert_eq!(s.list(), vec!["Alpha".to_string(), "beta".to_string()]);
    assert!(s.load("default").expect("built in") == Keymap::new());
}

#[test]
fn the_default_set_cannot_be_saved_over_or_deleted() {
    let s = store("default");
    assert!(s.save("default", &Keymap::new()).is_err());
    assert!(s.save("Default", &Keymap::new()).is_err());
    assert!(s.delete("default").is_err());
    assert!(s.list().is_empty());
}

#[test]
fn names_are_checked() {
    assert!(valid_name("  ").is_err());
    assert!(valid_name("a/b").is_err());
    assert!(valid_name("..").is_err());
    assert!(valid_name(&"x".repeat(41)).is_err());
    assert_eq!(valid_name("  My set_2 ").as_deref(), Ok("My set_2"));
}

#[test]
fn delete_removes_a_set_and_an_unknown_one_is_an_error() {
    let s = store("delete");
    s.save("Mine", &with_select_all("Ctrl+K")).expect("saves");
    assert_eq!(s.delete("Mine"), Ok(()));
    assert!(s.list().is_empty());
    assert!(s.delete("Mine").is_err());
    assert!(s.load("Mine").is_err());
}

#[test]
fn saving_again_replaces_the_set() {
    let s = store("replace");
    s.save("Mine", &with_select_all("Ctrl+K")).expect("saves");
    s.save("Mine", &with_select_all("Ctrl+L")).expect("saves");
    let m = s.load("Mine").expect("loads");
    assert_eq!(m.resolve(chord("Ctrl+L")), Some(SELECT_ALL));
    assert_eq!(m.resolve(chord("Ctrl+K")), None);
}

#[test]
fn the_active_set_is_remembered_and_applies_at_start() {
    let s = store("active");
    assert_eq!(s.active(), None);
    s.save("Mine", &with_select_all("Ctrl+K")).expect("saves");
    s.set_active(Some("Mine")).expect("writes");
    assert_eq!(s.active().as_deref(), Some("Mine"));
    let (map, why) = s.startup(Keymap::new());
    assert!(why.is_none());
    assert_eq!(map.resolve(chord("Ctrl+K")), Some(SELECT_ALL));
    s.set_active(None).expect("clears");
    assert_eq!(s.active(), None);
    assert!(s.startup(Keymap::new()).0 == Keymap::new());
}

#[test]
fn an_active_set_that_was_deleted_or_is_broken_falls_back() {
    let s = store("fallback");
    s.save("Mine", &with_select_all("Ctrl+K")).expect("saves");
    s.set_active(Some("Mine")).expect("writes");
    s.delete("Mine").expect("deletes");
    assert_eq!(s.active(), None, "a set that is gone is the default");
    s.save("Bad", &Keymap::new()).expect("saves");
    s.set_active(Some("Bad")).expect("writes");
    std::fs::write(s.dir().join("shortcut-sets").join("Bad.txt"), "this is not a key file\n").expect("writes");
    let (map, why) = s.startup(with_select_all("Ctrl+Q"));
    assert!(why.is_some_and(|w| w.contains("Bad")));
    assert_eq!(map.resolve(chord("Ctrl+Q")), Some(SELECT_ALL), "the fallback is used");
}
