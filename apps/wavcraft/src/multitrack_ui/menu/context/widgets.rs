//! Shared button, checkmark, placeholder, and submenu helpers for Multitrack context menus.

use egui::Ui;

use crate::multitrack_ui::menu::types::MtCmd;

/// Add an enabled/disabled menu button that emits `cmd` and closes the menu when clicked.
pub(super) fn item(ui: &mut Ui, on: bool, label: &str, keys: &str, cmd: MtCmd, out: &mut Option<MtCmd>) {
    let mut b = egui::Button::new(label);
    if !keys.is_empty() {
        b = b.shortcut_text(keys);
    }
    if ui.add_enabled(on, b).clicked() {
        *out = Some(cmd);
        ui.close();
    }
}

/// Add a menu button prefixed with a checkmark when `checked` is true.
pub(super) fn check(ui: &mut Ui, on: bool, checked: bool, label: &str, keys: &str, cmd: MtCmd, out: &mut Option<MtCmd>) {
    let text = if checked { format!("\u{2714} {label}") } else { label.to_string() };
    item(ui, on, &text, keys, cmd, out);
}

/// Render a disabled menu item for features not yet implemented in WavCraft.
pub(super) fn later(ui: &mut Ui, label: &str, keys: &str) {
    let mut b = egui::Button::new(label);
    if !keys.is_empty() {
        b = b.shortcut_text(keys);
    }
    ui.add_enabled(false, b).on_disabled_hover_text("Not in WavCraft yet");
}

/// Render a submenu button whose enabled state matches `on`.
pub(super) fn sub(ui: &mut Ui, on: bool, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.add_enabled_ui(on, |ui| {
        ui.menu_button(label, add);
    });
}
