//! Reusable Preferences panel row widgets, brightness scaling, and snap menu items.

use crate::app::*;

/// A row with a combo box for a named choice (`current` is shown; a pick asks to set `key`).
pub(in crate::app) fn pref_choice<'a>(
    ui: &mut egui::Ui,
    label: &str,
    key: &'static str,
    current: &str,
    all: impl Iterator<Item = &'a str>,
    action: &mut Option<PrefAction>,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(key).selected_text(current).show_ui(ui, |ui| {
            for name in all {
                if ui.selectable_label(current == name, name).clicked() {
                    *action = Some(PrefAction::Set(key, name.to_string()));
                }
            }
        });
    });
}

/// A row with a number box (dragging or typing asks to set `key`).
pub(in crate::app) fn pref_number(
    ui: &mut egui::Ui,
    label: &str,
    key: &'static str,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    unit: &str,
    action: &mut Option<PrefAction>,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        let mut v = value;
        let speed = (range.end() - range.start()) / 400.0;
        if ui.add(egui::DragValue::new(&mut v).range(range).speed(speed).max_decimals(2).suffix(format!(" {unit}"))).changed() {
            *action = Some(PrefAction::Set(key, v.to_string()));
        }
    });
}

/// A framed group with a title, as Audition's preference pages use.
pub(in crate::app) fn pref_group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(theme::metrics().space_s);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(egui::RichText::new(title).strong());
        add(ui);
    });
}

/// A check box for a true/false preference.
pub(in crate::app) fn pref_check(ui: &mut egui::Ui, label: &str, key: &'static str, on: bool, action: &mut Option<PrefAction>) {
    let mut v = on;
    if ui.checkbox(&mut v, label).changed() {
        *action = Some(PrefAction::Set(key, v.to_string()));
    }
}

/// `c` with each colour channel multiplied by `b` (1: unchanged), kept in range.
pub(in crate::app) fn brighten(c: Color32, b: f32) -> Color32 {
    let m = |v: u8| (f32::from(v) * b).round().clamp(0.0, 255.0) as u8;
    theme::rgba(m(c.r()), m(c.g()), m(c.b()), c.a())
}

/// The check items for every snap target, shared by Edit › Snapping and View › Snapping: the action
/// whose item was clicked.
pub(in crate::app) fn snap_items(ui: &mut egui::Ui, snap: &SnapSettings, keymap: &Keymap) -> Option<ActionId> {
    let mut chosen = None;
    for a in TABLE.iter().filter(|a| a.name.starts_with("view.snap.")) {
        let mut on = actions::snap_flag_value(snap, a.id).unwrap_or(false);
        let keys = keymap.menu_text(Command::Action(a.id), cfg!(target_os = "macos"));
        let mut text = egui::Atoms::new(a.menu);
        if !keys.is_empty() {
            text.push_right(egui::Atom::grow());
            text.push_right(egui::RichText::new(keys).weak());
        }
        if ui.menu_checkbox(&mut on, text).changed() {
            chosen = Some(a.id);
        }
    }
    chosen
}
