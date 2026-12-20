//! Visual ANSI keyboard widget showing bound keys for the active modifier combination.

use super::ShortcutDialog;
use crate::theme;
use wavcraft_core::keyboard::ANSI_ROWS;
use wavcraft_core::shortcuts::{Command, Keymap};

impl ShortcutDialog {
    /// The drawn keyboard: keys with a binding for the chosen modifiers are coloured, hovering
    /// shows the command, clicking filters the list below to the commands on that key.
    pub(super) fn keyboard(&mut self, ui: &mut egui::Ui, keymap: &Keymap, mac: bool) {
        let m = theme::metrics();
        let unit = m.shortcut_key_unit;
        ui.horizontal(|ui| {
            ui.label("Modifiers:");
            ui.checkbox(&mut self.mods.cmd, if mac { "Cmd" } else { "Ctrl" });
            ui.checkbox(&mut self.mods.shift, "Shift");
            ui.checkbox(&mut self.mods.alt, if mac { "Option" } else { "Alt" });
            if let Some(k) = self.key_filter
                && ui.button(format!("Showing key {k}  ✕")).clicked()
            {
                self.key_filter = None;
            }
        });
        let bound = keymap.keys_with(self.mods);
        let (fill, other, outline) = (theme::pal().accent, theme::pal().button_off, theme::pal().caution);
        let width = ANSI_ROWS.iter().map(|r| r.iter().map(|k| k.width).sum::<f32>()).fold(0.0, f32::max) * unit;
        let (area, _) = ui.allocate_exact_size(egui::vec2(width, ANSI_ROWS.len() as f32 * unit), egui::Sense::hover());
        for (row, caps) in ANSI_ROWS.iter().enumerate() {
            let mut x = area.left();
            for cap in caps.iter() {
                let rect = egui::Rect::from_min_size(egui::pos2(x, area.top() + row as f32 * unit), egui::vec2(cap.width * unit, unit)).shrink(1.5);
                x += cap.width * unit;
                let Some(name) = cap.name else {
                    if !cap.label.is_empty() {
                        ui.painter().rect_stroke(rect, 3.0, egui::Stroke::new(1.0, theme::pal().hairline), egui::StrokeKind::Inside);
                    }
                    continue;
                };
                let commands: Vec<Command> = bound.iter().filter(|(k, _)| *k == name).map(|(_, c)| *c).collect();
                let anywhere = !keymap.commands_on_key(name).is_empty();
                let id = ui.id().with(("key", name));
                let response = ui.interact(rect, id, egui::Sense::click());
                let colour = if !commands.is_empty() {
                    fill
                } else if anywhere {
                    other
                } else {
                    theme::pal().button_off
                };
                let stroke =
                    if self.key_filter == Some(name) { egui::Stroke::new(2.0, outline) } else { egui::Stroke::new(1.0, theme::pal().divider) };
                ui.painter().rect(rect, 3.0, colour, stroke, egui::StrokeKind::Inside);
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    cap.label,
                    egui::FontId::proportional(m.text_small),
                    theme::pal().white,
                );
                if response.clicked() {
                    self.key_filter = if self.key_filter == Some(name) { None } else { Some(name) };
                }
                let tip = if commands.is_empty() {
                    format!("{name}: nothing is bound with these modifiers")
                } else {
                    format!("{name}: {}", commands.iter().map(|c| c.label()).collect::<Vec<_>>().join(", "))
                };
                response.on_hover_text(tip);
            }
        }
    }
}
