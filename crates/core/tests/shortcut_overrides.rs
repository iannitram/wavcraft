//! The user's shortcut overrides (roadmap A291): assign, conflicts, clear, restore defaults, the
//! key file's round trip, and a broken key file being ignored.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use wavcraft_core::actions::ActionId;
use wavcraft_core::shortcuts::{Command, Keymap, Shortcut};

#[path = "shortcut_overrides/persistence.rs"]
mod persistence;

/// Parses a shortcut chord string for tests.
fn chord(text: &str) -> Shortcut {
    Shortcut::parse(text).expect("a chord")
}

const SELECT_ALL: Command = Command::Action(ActionId::SelectAll);
const UNDO: Command = Command::Action(ActionId::Undo);
const REDO: Command = Command::Action(ActionId::Redo);

/// Creates a fresh temporary directory for a shortcut override file test.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-shortcuts-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    dir
}

#[test]
fn assign_replaces_the_commands_chords_and_resolves() {
    let mut map = Keymap::new();
    assert_eq!(map.assign(SELECT_ALL, chord("Ctrl+K")), Ok(()));
    assert_eq!(map.resolve(chord("Ctrl+K")), Some(SELECT_ALL));
    assert_eq!(map.resolve(chord("Ctrl+A")), None, "the old chord no longer runs it");
    assert_eq!(map.chords(SELECT_ALL).collect::<Vec<_>>(), vec![chord("Ctrl+K")]);
    assert!(map.check().is_ok());
}

#[test]
fn a_chord_in_use_is_a_conflict_naming_its_command() {
    let mut map = Keymap::new();
    let before = map.clone();
    let err = map.assign(SELECT_ALL, chord("Ctrl+Z")).expect_err("Ctrl+Z is Undo");
    assert_eq!(err.holder, UNDO);
    assert_eq!(err.chord, chord("Ctrl+Z"));
    assert!(map == before, "a refused assign changes nothing");
}

#[test]
fn reassign_takes_the_chord_from_its_holder() {
    let mut map = Keymap::new();
    assert_eq!(map.assign_reassign(SELECT_ALL, chord("Ctrl+Z")), Some(UNDO));
    assert_eq!(map.resolve(chord("Ctrl+Z")), Some(SELECT_ALL));
    assert_eq!(map.chords(UNDO).count(), 0, "Undo had only that chord");
    assert!(map.check().is_ok());
    // A holder with a second chord keeps it.
    let mut map = Keymap::new();
    assert_eq!(map.assign_reassign(SELECT_ALL, chord("Ctrl+Y")), Some(REDO));
    assert_eq!(map.chords(REDO).collect::<Vec<_>>(), vec![chord("Ctrl+Shift+Z")]);
}

#[test]
fn assigning_a_commands_own_chord_is_no_conflict() {
    let mut map = Keymap::new();
    assert_eq!(map.assign(SELECT_ALL, chord("Ctrl+A")), Ok(()));
    assert!(map.is_default());
}

#[test]
fn clear_removes_every_chord_and_reset_restores_the_defaults() {
    let mut map = Keymap::new();
    map.clear(REDO);
    assert_eq!(map.chords(REDO).count(), 0);
    assert_eq!(map.resolve(chord("Ctrl+Y")), None);
    map.assign_reassign(SELECT_ALL, chord("Ctrl+Z"));
    assert!(!map.is_default());
    map.reset();
    assert!(map.is_default());
    assert!(map == Keymap::new());
    assert_eq!(map.resolve(chord("Ctrl+Z")), Some(UNDO));
    assert_eq!(map.resolve(chord("Ctrl+Y")), Some(REDO));
}
