use std::sync::Arc;

use egui::Align2;
use wavcraft_core::DocState;
use wavcraft_core::diagnostics::{declick, declip};

use crate::theme;

use super::state::{Ask, DiagPanel};

impl DiagPanel {
    /// Draw the window. `current` is the open document (`None`: no file), `rate` its sample rate.
    pub fn ui(&mut self, ctx: &egui::Context, current: Option<&Arc<DocState>>, busy: bool) -> Option<Ask> {
        if !self.open {
            return None;
        }
        let mut ask = None;
        let mut open = true;
        let m = theme::metrics();
        egui::Window::new("Diagnostics")
            .open(&mut open)
            .default_width(m.diagnostics_dialog_width)
            .anchor(Align2::RIGHT_TOP, egui::vec2(-m.space_m, m.diagnostics_anchor_offset_y))
            .show(ctx, |ui| {
                let scanning = self.running.is_some();
                ui.add_enabled_ui(!scanning, |ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.kind, 0, "DeClipper");
                        ui.selectable_value(&mut self.kind, 1, "DeClicker");
                    });
                    if self.kind == 0 {
                        ui.add(
                            egui::Slider::new(&mut self.declip[0], declip::Params::THRESHOLD_DB.start..=declip::Params::THRESHOLD_DB.end)
                                .text("Threshold dB"),
                        );
                        let mut run = self.declip[1] as u32;
                        ui.add(egui::Slider::new(&mut run, declip::Params::MIN_RUN.start..=declip::Params::MIN_RUN.end - 1).text("Minimum run"));
                        self.declip[1] = f64::from(run);
                    } else {
                        ui.add(
                            egui::Slider::new(&mut self.declick[0], declick::Params::SENSITIVITY.start..=declick::Params::SENSITIVITY.end)
                                .text("Sensitivity %"),
                        );
                        ui.add(
                            egui::Slider::new(&mut self.declick[1], declick::Params::MAX_WIDTH_MS.start..=declick::Params::MAX_WIDTH_MS.end)
                                .text("Max width ms"),
                        );
                    }
                });
                ui.horizontal(|ui| {
                    if scanning {
                        ui.spinner();
                        ui.label("Scanning...");
                        if ui.button("Cancel").clicked() {
                            ask = Some(Ask::Cancel);
                        }
                    } else if ui.add_enabled(current.is_some() && !busy, egui::Button::new("Scan")).clicked() {
                        ask = Some(Ask::Scan);
                    }
                });
                if !self.message.is_empty() {
                    ui.label(&self.message);
                }
                let Some(found) = &self.found else { return };
                let stale = current.is_none_or(|c| !Arc::ptr_eq(&found.doc, c));
                let skipped = found.skipped.iter().filter(|&&x| x).count();
                ui.separator();
                ui.label(format!("{} regions found, {skipped} would be skipped (too long, or at a file edge)", found.regions.len()));
                if found.truncated {
                    ui.colored_label(theme::pal().caution, "The scan stopped at its limit: repair, then scan again for the rest.");
                }
                if stale {
                    ui.colored_label(theme::pal().alert, "Stale: the file changed since this scan. Scan again.");
                }
                let rate = f64::from(found.doc.sample_rate());
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    egui::Grid::new("diag_rows").striped(true).show(ui, |ui| {
                        ui.strong("Time");
                        ui.strong("Ch");
                        ui.strong("Length");
                        ui.strong("Peak");
                        ui.strong("");
                        ui.end_row();
                        for (i, r) in found.regions.iter().enumerate() {
                            // Clicking a row toggles its repair selection and emits Ask::Goto so the main view jumps to it.
                            let mut on = self.selected.contains(&i);
                            let time = format!("{:.4} s", r.start as f64 / rate);
                            let resp = ui.selectable_label(on, time);
                            if resp.clicked() {
                                on = !on;
                                ask = Some(Ask::Goto(*r));
                            }
                            if on {
                                self.selected.insert(i);
                            } else {
                                self.selected.remove(&i);
                            }
                            ui.label(r.channel.to_string());
                            ui.label(format!("{} fr", r.len));
                            ui.label(format!("{:.1} dB", 20.0 * f64::from(r.peak.max(1e-9)).log10()));
                            ui.label(if found.skipped[i] { "skipped" } else { "" });
                            ui.end_row();
                        }
                    });
                });
                ui.horizontal(|ui| {
                    let can = !stale && !busy && !scanning && !found.regions.is_empty();
                    if ui.add_enabled(can && !self.selected.is_empty(), egui::Button::new("Repair selected")).clicked() {
                        ask = Some(Ask::Repair(self.selected.iter().copied().collect()));
                    }
                    if ui.add_enabled(can, egui::Button::new("Repair All")).clicked() {
                        ask = Some(Ask::Repair((0..found.regions.len()).collect()));
                    }
                });
            });
        self.open = open;
        ask
    }
}
