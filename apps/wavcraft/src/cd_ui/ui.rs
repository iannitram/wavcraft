//! The CD Layout egui view: toolbar, track table, disc-limit readout, and WAV+CUE export bar.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use wavcraft_core::DocState;
use wavcraft_core::cd::{DiscLimit, format_msf, isrc_valid};

use crate::theme;

use super::CdView;

impl CdView {
    /// The view: toolbar, the track table, the total.
    pub fn ui(&mut self, ui: &mut egui::Ui, current: Option<Arc<DocState>>, doc_name: &str, sessions: &Path) {
        ui.horizontal(|ui| {
            ui.strong("CD Layout");
            ui.separator();
            if ui.button("Add File…").clicked()
                && let Some(p) = rfd::FileDialog::new().pick_file()
            {
                self.message = self.add_file(&p, sessions).err().map(|e| e.to_string());
            }
            if ui.add_enabled(current.is_some(), egui::Button::new("Add Open Document")).clicked()
                && let Some(d) = current
            {
                self.layout.add(d, doc_name);
            }
            ui.separator();
            ui.label("Disc");
            ui.selectable_value(&mut self.layout.limit, DiscLimit::Min74, "74 min");
            ui.selectable_value(&mut self.layout.limit, DiscLimit::Min80, "80 min");
        });
        if let Some(m) = &self.message {
            ui.colored_label(theme::pal().alert, m);
        }
        ui.separator();
        let mut action: Option<(usize, i8)> = None; // (track, -1 up, 1 down, 0 remove)
        let places = self.layout.timeline();
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("cd-tracks").striped(true).num_columns(8).show(ui, |ui| {
                for h in ["#", "Source", "Pause (s)", "Title", "Performer", "ISRC", "Start", ""] {
                    ui.strong(h);
                }
                ui.end_row();
                for (i, (t, p)) in self.layout.tracks.iter_mut().zip(&places).enumerate() {
                    ui.label((i + 1).to_string());
                    let src = ui.label(&t.name);
                    if let Some(c) = t.conversion() {
                        src.on_hover_text(format!("Converted on export: {c}"));
                        ui.colored_label(theme::pal().caution, "converted");
                    }
                    ui.add(egui::DragValue::new(&mut t.pause_secs).range(0.0..=wavcraft_core::cd::MAX_PAUSE_SECS).speed(0.1).fixed_decimals(2));
                    ui.text_edit_singleline(&mut t.title);
                    ui.text_edit_singleline(&mut t.performer);
                    let bad = !t.isrc.is_empty() && !isrc_valid(&t.isrc);
                    let mut field = egui::TextEdit::singleline(&mut t.isrc)
                        .desired_width(theme::metrics().text_field_standard_width)
                        .hint_text("US-ABC-24-00001");
                    if bad {
                        field = field.text_color(theme::pal().alert);
                    }
                    ui.add(field).on_hover_text(if bad {
                        "Not an ISRC: 2 letters, 3 letters or digits, 2 digits, 5 digits"
                    } else {
                        "ISRC (optional)"
                    });
                    ui.label(format_msf(p.index01));
                    ui.horizontal(|ui| {
                        if ui.small_button("▲").clicked() {
                            action = Some((i, -1));
                        }
                        if ui.small_button("▼").clicked() {
                            action = Some((i, 1));
                        }
                        if ui.small_button("✕").clicked() {
                            action = Some((i, 0));
                        }
                    });
                    ui.end_row();
                }
            });
            if self.layout.tracks.is_empty() {
                ui.label("No tracks yet: Add File… or Add Open Document.");
            }
            ui.separator();
            let total = self.layout.total_frames();
            let text = format!("Total {} of {} minutes", format_msf(total), self.layout.limit.minutes());
            if self.layout.over_limit() {
                ui.colored_label(theme::pal().alert, format!("{text}: over the limit"));
            } else {
                ui.label(text);
            }
            for w in self.layout.warnings() {
                ui.colored_label(theme::pal().caution, w);
            }
            ui.horizontal(|ui| {
                ui.label("Export to folder");
                ui.text_edit_singleline(&mut self.export_dir);
                if ui.button("Browse…").clicked()
                    && let Some(p) = rfd::FileDialog::new().pick_folder()
                {
                    self.export_dir = p.display().to_string();
                }
                if ui.add_enabled(!self.export_dir.is_empty() && !self.layout.tracks.is_empty(), egui::Button::new("Export WAV + CUE")).clicked() {
                    let dir = PathBuf::from(&self.export_dir);
                    self.message = Some(self.export(&dir).unwrap_or_else(|e| format!("Export failed: {e}")));
                }
            });
            ui.label("Burning the disc is not part of WavCraft yet: a burning program takes the WAV and the CUE sheet.");
        });
        if let Some((i, a)) = action {
            let _ = match a {
                0 => self.layout.remove(i),
                -1 if i > 0 => self.layout.move_track(i, i - 1),
                1 if i + 1 < self.layout.tracks.len() => self.layout.move_track(i, i + 1),
                _ => Ok(()),
            };
        }
    }
}
