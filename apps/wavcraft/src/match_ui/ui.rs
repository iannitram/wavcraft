use std::sync::Arc;
use std::sync::atomic::Ordering;

use wavcraft_core::DocState;
use wavcraft_core::match_loudness::{MATCH_TO, MatchTo, PRESETS};

use crate::theme;

use super::model::{MatchUi, match_to_choices, match_to_name, result_rows};

impl MatchUi {
    /// The panel's body. `file` is the open document's name and state.
    pub fn panel(&mut self, ui: &mut egui::Ui, file: Option<(String, Arc<DocState>)>) {
        self.poll();
        {
            ui.label("Files");
            match &file {
                Some((name, _)) => {
                    let line = match self.scan.as_ref().filter(|(n, m)| n == name && m.frames > 0) {
                        Some((_, m)) => format!("{name}   {:.1} LUFS   {:.1} LU range   {:.1} dBTP", m.integrated_lufs, m.range_lu, m.true_peak_dbtp),
                        None => format!("{name}   (not scanned)"),
                    };
                    ui.monospace(line);
                }
                None => {
                    ui.label("No file is open.");
                }
            }
            ui.separator();
            egui::Grid::new("match-target").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                let mut changed = false;
                ui.label("Match to");
                let names = match_to_choices();
                let selected = match_to_name(self.target.match_to);
                egui::ComboBox::from_id_salt("match-to").selected_text(selected).show_ui(ui, |ui| {
                    for (name, (_, m)) in names.iter().zip(MATCH_TO.iter()) {
                        if ui.selectable_label(self.target.match_to == *m, *name).clicked() {
                            self.target.match_to = *m;
                            changed = true;
                        }
                    }
                });
                ui.end_row();
                ui.label("Preset");
                let current = self.preset.map_or("Custom", |i| PRESETS[i].0);
                egui::ComboBox::from_id_salt("match-preset").selected_text(current).show_ui(ui, |ui| {
                    for (i, (name, t)) in PRESETS.iter().enumerate() {
                        if ui.selectable_label(self.preset == Some(i), *name).clicked() {
                            self.target = *t;
                            self.preset = Some(i);
                        }
                    }
                });
                ui.end_row();
                // True Peak Amplitude aims at the peak only: neither loudness row does anything there.
                let loudness = self.target.match_to != MatchTo::TruePeak;
                ui.label("Target loudness");
                let lufs = egui::DragValue::new(&mut self.target.lufs).range(-70.0..=0.0).speed(0.1).suffix(" LUFS");
                changed |= ui.add_enabled(loudness, lufs).changed();
                ui.end_row();
                ui.label("Tolerance");
                let tolerance = egui::DragValue::new(&mut self.target.tolerance_lu).range(0.0..=5.0).speed(0.05).suffix(" LU");
                changed |= ui.add_enabled(loudness, tolerance).changed();
                ui.end_row();
                ui.label("Maximum true peak");
                changed |= ui.add(egui::DragValue::new(&mut self.target.max_true_peak_dbtp).range(-30.0..=0.0).speed(0.1).suffix(" dBTP")).changed();
                ui.end_row();
                ui.label("Use true peak limiting");
                changed |= ui.checkbox(&mut self.target.limit, "").changed();
                ui.end_row();
                if self.target.limit {
                    ui.label("Look-ahead");
                    changed |= ui.add(egui::DragValue::new(&mut self.target.look_ahead_ms).range(1.0..=50.0).speed(0.5).suffix(" ms")).changed();
                    ui.end_row();
                    ui.label("Release");
                    changed |= ui.add(egui::DragValue::new(&mut self.target.release_ms).range(10.0..=2000.0).speed(5.0).suffix(" ms")).changed();
                    ui.end_row();
                }
                // Snap the preset selector back to a matching preset, or clear it to "Custom" when any parameter diverges.
                if changed {
                    self.preset = PRESETS.iter().position(|(_, t)| *t == self.target);
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                let can = file.is_some() && self.job.is_none();
                if ui.add_enabled(can, egui::Button::new("Scan")).clicked()
                    && let Some((name, state)) = file.clone()
                {
                    self.start_scan(state, name);
                }
                if ui.add_enabled(can, egui::Button::new("Run")).on_hover_text("One undoable step").clicked()
                    && let Some((_, state)) = file.clone()
                {
                    self.start_run(state);
                }
            });
            if let Some(j) = &self.job {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("{}… {}%", j.what, j.progress.load(Ordering::Relaxed) / 10));
                    if ui.button("Cancel").clicked() {
                        j.cancel.store(true, Ordering::Relaxed);
                    }
                });
            } else if let Some((before, after)) = &self.result {
                egui::Grid::new("match-result").num_columns(3).spacing([12.0, 4.0]).show(ui, |ui| {
                    ui.label("");
                    ui.label("Before");
                    ui.label("After");
                    ui.end_row();
                    for row in result_rows(before, after) {
                        ui.label(row.label);
                        ui.monospace(row.before);
                        ui.monospace(row.after);
                        ui.end_row();
                    }
                });
            } else if let Some((ok, text)) = &self.status {
                if *ok {
                    ui.label(text);
                } else {
                    ui.colored_label(theme::pal().alert, text);
                }
            }
        }
    }
}
