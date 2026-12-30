//! Core tests for text-field key suppression, float focus, and playback shortcuts.

use super::input_and_drop::commands_for_key;
use crate::app::*;

#[test]
fn backspace_in_a_focused_text_field_runs_no_action() {
    let got = commands_for_key(true, Key::Backspace, egui::Modifiers::NONE);
    assert_eq!(got, Vec::<Command>::new());
}

#[test]
fn cmd_z_in_a_focused_text_field_runs_no_action() {
    let got = commands_for_key(true, Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(got, Vec::<Command>::new());
}

#[test]
fn delete_key_in_a_focused_text_field_runs_no_action() {
    let got = commands_for_key(true, Key::Delete, egui::Modifiers::NONE);
    assert_eq!(got, Vec::<Command>::new());
}

#[test]
fn backspace_without_a_focused_text_field_runs_delete() {
    let got = commands_for_key(false, Key::Backspace, egui::Modifiers::NONE);
    assert_eq!(got, vec![Command::Action(ActionId::Delete)]);
}

#[test]
fn cmd_z_without_a_focused_text_field_runs_undo() {
    let got = commands_for_key(false, Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(got, vec![Command::Action(ActionId::Undo)]);
}

#[test]
fn cmd_shift_z_without_a_focused_text_field_runs_redo_only() {
    let got = commands_for_key(false, Key::Z, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT);
    assert_eq!(got, vec![Command::Action(ActionId::Redo)]);
}

#[test]
fn space_in_a_focused_text_field_does_not_toggle_playback() {
    // commands_for_key draws a real text_edit_singleline and gives it focus before the press.
    let got = commands_for_key(true, Key::Space, egui::Modifiers::NONE);
    assert_eq!(got, Vec::<Command>::new());
}

#[test]
fn space_with_a_float_text_field_focused_does_not_toggle_playback() {
    // The root window has no focused widget: the text field lives in a floated viewport, so
    // only `in_float` (set from that viewport) tells the gate that the keyboard is taken.
    let press = egui::Event::Key { key: Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    assert_eq!(press_with_float_flag(true, press), Vec::<Command>::new());
}

#[test]
fn cmd_s_with_a_float_text_field_focused_still_saves() {
    let press = egui::Event::Key { key: Key::S, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
    assert_eq!(press_with_float_flag(true, press), vec![Command::Save]);
}

/// One frame with `press` and no focused widget in the root window; `in_float` is passed as is.
fn press_with_float_flag(in_float: bool, press: egui::Event) -> Vec<Command> {
    let ctx = egui::Context::default();
    let keymap = Keymap::new();
    let mut got = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput { events: vec![press], ..Default::default() }, |ui| {
        got = pressed_commands(ui.ctx(), &keymap, in_float);
    });
    output.textures_delta.clear();
    got
}

#[test]
fn space_without_a_focused_text_field_toggles_playback() {
    let got = commands_for_key(false, Key::Space, egui::Modifiers::NONE);
    assert_eq!(got, vec![Command::PlayStop]);
}

#[test]
fn cmd_s_in_a_focused_text_field_saves() {
    let got = commands_for_key(true, Key::S, egui::Modifiers::COMMAND);
    assert_eq!(got, vec![Command::Save]);
}

#[test]
fn cmd_o_in_a_focused_text_field_opens() {
    let got = commands_for_key(true, Key::O, egui::Modifiers::COMMAND);
    assert_eq!(got, vec![Command::Open]);
}
