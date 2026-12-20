//! Locked I3 shortcut-help expectations split into cohesive test submodules.

pub(super) use super::{pressed_commands, shortcut_help_content, shortcut_help_rows};

use egui::Key;
use wavcraft_core::actions::ActionId;
use wavcraft_core::shortcuts::{Command, Keymap};

/// Return all action IDs triggered by pressing `key` with the given modifiers.
pub(super) fn key_action(key: Key, cmd: bool, shift: bool) -> Vec<ActionId> {
    let ctx = egui::Context::default();
    let mut modifiers = egui::Modifiers::NONE;
    if cmd {
        modifiers |= egui::Modifiers::COMMAND;
    }
    if shift {
        modifiers |= egui::Modifiers::SHIFT;
    }
    let events = vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }];
    let keymap = Keymap::new();
    let mut found = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
        found = pressed_commands(ui.ctx(), &keymap, false)
            .into_iter()
            .filter_map(|command| match command {
                Command::Action(id) => Some(id),
                _ => None,
            })
            .collect();
    });
    output.textures_delta.clear();
    found
}

macro_rules! shortcut_case {
    ($test:ident, $id:ident, $name:literal, $label:literal, $key:ident, $cmd:literal, $shift:literal, $win:literal, $mac:literal) => {
        #[test]
        fn $test() {
            assert!(shortcut_help_rows(false).contains(&($name, $label, $win.to_string())));
            assert!(shortcut_help_rows(true).contains(&($name, $label, $mac.to_string())));
            assert_eq!(actions::by_name($name).map(|row| row.id), Some(ActionId::$id));
            assert_eq!(key_action(Key::$key, $cmd, $shift), vec![ActionId::$id]);
        }
    };
}

#[path = "i3_shortcut_help_tests/edit_cases.rs"]
mod edit_cases;
#[path = "i3_shortcut_help_tests/menu_order.rs"]
mod menu_order;
#[path = "i3_shortcut_help_tests/render.rs"]
mod render;
#[path = "i3_shortcut_help_tests/selection_and_view_cases.rs"]
mod selection_and_view_cases;
