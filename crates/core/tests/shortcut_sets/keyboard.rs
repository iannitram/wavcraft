//! Visual keyboard layout and modifier-matching tests (A292).

use wavcraft_core::actions::ActionId;
use wavcraft_core::keyboard::{ANSI_ROWS, Mods};
use wavcraft_core::shortcuts::{BINDINGS, Command, Keymap};

use super::{SELECT_ALL, UNDO, with_select_all};

#[test]
fn keys_with_lists_the_keys_bound_for_exactly_those_modifiers() {
    let map = Keymap::new();
    let ctrl = map.keys_with(Mods { cmd: true, ..Mods::default() });
    assert!(ctrl.contains(&("Z", UNDO)));
    assert!(ctrl.contains(&("A", SELECT_ALL)));
    assert!(!ctrl.iter().any(|(k, _)| *k == "Space"), "Space is bound with no modifier only");
    let none = map.keys_with(Mods::default());
    assert!(none.contains(&("Space", Command::PlayStop)));
    assert!(!none.contains(&("Z", UNDO)));
    let both = map.keys_with(Mods { cmd: true, shift: true, alt: false });
    assert!(both.iter().any(|(k, c)| *k == "Z" && *c == Command::Action(ActionId::Redo)));
}

#[test]
fn keys_with_follows_the_keymap() {
    let map = with_select_all("Ctrl+K");
    let ctrl = map.keys_with(Mods { cmd: true, ..Mods::default() });
    assert!(ctrl.contains(&("K", SELECT_ALL)));
    assert!(!ctrl.contains(&("A", SELECT_ALL)));
}

#[test]
fn commands_on_key_ignores_modifiers() {
    let map = Keymap::new();
    let on_z = map.commands_on_key("Z");
    // Undo and Redo (Ctrl+Z, Ctrl+Shift+Z) and the Zoom tool (Z).
    assert_eq!(on_z.len(), 3, "Undo, Redo and the Zoom tool: {on_z:?}");
    assert!(map.commands_on_key("Q").is_empty());
}

#[test]
fn modifiers_parse_in_any_order_and_case() {
    assert_eq!(Mods::parse("shift+CTRL"), Ok(Mods { cmd: true, shift: true, alt: false }));
    assert_eq!(Mods::parse("none"), Ok(Mods::default()));
    assert_eq!(Mods::parse(""), Ok(Mods::default()));
    assert!(Mods::parse("Ctrl+Hyper").is_err());
    assert_eq!(Mods { cmd: true, shift: true, alt: true }.text(), "Ctrl+Alt+Shift");
}

#[test]
fn every_default_bound_key_is_on_the_drawn_keyboard() {
    let drawn: Vec<&str> = ANSI_ROWS.iter().flat_map(|r| r.iter()).filter_map(|k| k.name).collect();
    for b in BINDINGS {
        assert!(drawn.contains(&b.chord.key), "{} is not drawn", b.chord.key);
    }
    let mut seen = drawn.clone();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), drawn.len(), "a key is drawn twice");
}
