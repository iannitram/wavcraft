//! Dialog window layout, command list, shortcut set selector, and conflict resolution actions.

use super::{Change, ShortcutDialog, listed};
use crate::theme;
use wavcraft_core::shortcut_sets::DEFAULT_SET;
use wavcraft_core::shortcuts::Keymap;

impl ShortcutDialog {
    /// Draw the dialog. Returns whether it stays open, and what the user chose this frame.
    pub fn show(&mut self, ctx: &egui::Context, keymap: &Keymap, mac: bool, sets: &[String], active: Option<&str>) -> (bool, Option<Change>) {
        let mut open = true;
        let mut change = None;
        if self.capturing {
            change = self.capture(ctx, keymap);
        }
        egui::Window::new("Keyboard Shortcuts").open(&mut open).collapsible(false).default_width(theme::metrics().shortcut_editor_width).show(
            ctx,
            |ui| {
                if change.is_none() {
                    change = self.set_row(ui, sets, active);
                }
                ui.separator();
                self.keyboard(ui, keymap, mac);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Search:");
                    ui.text_edit_singleline(&mut self.filter);
                });
                let needle = self.filter.trim().to_lowercase();
                let on_key = self.key_filter.map(|k| keymap.commands_on_key(k));
                egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("shortcut_list").striped(true).num_columns(2).min_col_width(200.0).show(ui, |ui| {
                        for command in listed(crate::v1::RELEASE) {
                            let chords: Vec<String> = keymap.chords(command).map(|c| c.text(mac)).collect();
                            let shown = if chords.is_empty() { "—".to_string() } else { chords.join(", ") };
                            let hay = format!("{} {} {}", command.label(), command.name(), shown).to_lowercase();
                            if !needle.is_empty() && !hay.contains(&needle) {
                                continue;
                            }
                            if on_key.as_ref().is_some_and(|list| !list.contains(&command)) {
                                continue;
                            }
                            if ui.selectable_label(self.selected == Some(command), command.label()).clicked() {
                                self.selected = Some(command);
                                self.capturing = false;
                                self.pending = None;
                                self.message = None;
                            }
                            ui.label(shown);
                            ui.end_row();
                        }
                    });
                });
                ui.separator();
                if let Some((p_command, p_chord, p_holder)) = self.pending.as_ref().map(|p| (p.command, p.chord, p.holder)) {
                    ui.colored_label(theme::pal().caution, format!("{} is already assigned to {}.", p_chord.text(mac), p_holder.label()));
                    ui.horizontal(|ui| {
                        if ui.button(format!("Reassign to {}", p_command.label())).clicked() {
                            change = Some(Change::Assign { command: p_command, chord: p_chord, reassign: true });
                        }
                        if ui.button("Cancel").clicked() {
                            self.pending = None;
                        }
                    });
                } else if self.capturing {
                    ui.label("Press the new key combination (Esc cancels)…");
                } else {
                    ui.horizontal(|ui| {
                        let selected = self.selected;
                        if ui
                            .add_enabled(selected.is_some(), egui::Button::new("Assign…"))
                            .on_hover_text("Then press the new key combination")
                            .clicked()
                        {
                            self.capturing = true;
                            self.message = None;
                        }
                        if ui.add_enabled(selected.is_some(), egui::Button::new("Clear")).clicked()
                            && let Some(c) = selected
                        {
                            change = Some(Change::Clear(c));
                        }
                        if ui.button("Restore Defaults").clicked() {
                            change = Some(Change::Reset);
                        }
                    });
                }
                if let Some(m) = &self.message {
                    ui.label(m);
                }
            },
        );
        match change {
            Some(Change::Assign { .. }) => {
                self.pending = None;
                self.capturing = false;
            }
            Some(_) => {
                self.pending = None;
                self.message = None;
            }
            None => {}
        }
        (open, change)
    }

    /// The shortcut sets: pick one, save the current keys under a name, delete the one in use.
    fn set_row(&mut self, ui: &mut egui::Ui, sets: &[String], active: Option<&str>) -> Option<Change> {
        let mut change = None;
        ui.horizontal(|ui| {
            ui.label("Set:");
            egui::ComboBox::from_id_salt("shortcut_set").selected_text(active.unwrap_or(DEFAULT_SET)).show_ui(ui, |ui| {
                if ui.selectable_label(active.is_none(), DEFAULT_SET).clicked() {
                    change = Some(Change::SwitchSet(DEFAULT_SET.to_string()));
                }
                for name in sets {
                    if ui.selectable_label(active == Some(name.as_str()), name).clicked() {
                        change = Some(Change::SwitchSet(name.clone()));
                    }
                }
            });
            if ui.add_enabled(active.is_some(), egui::Button::new("Delete")).on_hover_text("Delete this set (the default can't be deleted)").clicked()
                && let Some(name) = active
            {
                change = Some(Change::DeleteSet(name.to_string()));
            }
        });
        ui.horizontal(|ui| {
            ui.label("Save current keys as:");
            ui.add(egui::TextEdit::singleline(&mut self.set_name).desired_width(theme::metrics().text_field_medium_width));
            if ui.add_enabled(!self.set_name.trim().is_empty(), egui::Button::new("Save As")).clicked() {
                change = Some(Change::SaveSet(self.set_name.trim().to_string()));
            }
        });
        change
    }
}
