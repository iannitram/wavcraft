//! File › New Recording… dialog UI.

use egui::vec2;
use wavcraft_core::doc::rec_edit::{RecMode, RecTarget};
use wavcraft_core::record::RecFormat;

use super::Recording;
use super::args::record_dir;

impl Recording {
    /// The new-recording dialog. Returns the format when Start is clicked.
    pub fn dialog(&mut self, ctx: &egui::Context, doc_open: bool) -> Option<RecFormat> {
        let folder = self.recordings_folder.clone();
        let fmt = self.dialog.as_mut()?;
        let (mode, target) = (&mut self.dialog_mode, &mut self.dialog_target);
        if !doc_open {
            *mode = None;
        }
        let mut choice = None;
        egui::Window::new("New Recording").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            egui::Grid::new("rec-format").num_columns(2).show(ui, |ui| {
                ui.label("Sample rate:");
                egui::ComboBox::from_id_salt("rec-rate").selected_text(format!("{} Hz", fmt.rate)).show_ui(ui, |ui| {
                    for r in RecFormat::RATES {
                        ui.selectable_value(&mut fmt.rate, r, format!("{r} Hz"));
                    }
                });
                ui.end_row();
                ui.label("Channels:");
                egui::ComboBox::from_id_salt("rec-ch")
                    .selected_text(match fmt.channels {
                        1 => "Mono".to_string(),
                        2 => "Stereo".to_string(),
                        n => format!("{n} channels"),
                    })
                    .show_ui(ui, |ui| {
                        for n in 1..=8u16 {
                            let label = match n {
                                1 => "Mono".to_string(),
                                2 => "Stereo".to_string(),
                                n => format!("{n} channels"),
                            };
                            if ui.selectable_value(&mut fmt.channels, n, label).clicked() {
                                fmt.inputs = 0;
                            }
                        }
                    });
                ui.end_row();
                ui.label("Inputs:");
                ui.horizontal_wrapped(|ui| {
                    let mut picked: Vec<u32> = fmt.pick().indices().iter().map(|i| u32::from(*i) + 1).collect();
                    let mut changed = false;
                    for n in 1..=8u32 {
                        let mut on = picked.contains(&n);
                        if ui.checkbox(&mut on, n.to_string()).changed() {
                            if on {
                                picked.push(n);
                            } else if picked.len() > 1 {
                                picked.retain(|p| *p != n);
                            }
                            changed = true;
                        }
                    }
                    if changed && let Ok(f) = fmt.with_inputs(&picked) {
                        *fmt = f;
                    }
                });
                ui.end_row();
                ui.label("Bit depth:");
                egui::ComboBox::from_id_salt("rec-bits")
                    .selected_text(if fmt.bits == 32 { "32-bit float".to_string() } else { format!("{}-bit", fmt.bits) })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut fmt.bits, 16, "16-bit");
                        ui.selectable_value(&mut fmt.bits, 24, "24-bit");
                        ui.selectable_value(&mut fmt.bits, 32, "32-bit float");
                    });
                ui.end_row();
                if doc_open {
                    ui.label("Record to:");
                    let name = |m: Option<RecMode>| match m {
                        None => "A new file",
                        Some(RecMode::Insert) => "Insert at the cursor",
                        Some(RecMode::Replace) => "Replace the selection (or from the cursor)",
                        Some(RecMode::Punch) => "Punch in over the selection",
                    };
                    egui::ComboBox::from_id_salt("rec-into").selected_text(name(*mode)).show_ui(ui, |ui| {
                        for m in [None, Some(RecMode::Insert), Some(RecMode::Replace), Some(RecMode::Punch)] {
                            ui.selectable_value(mode, m, name(m));
                        }
                    });
                    ui.end_row();
                    if mode.is_some() {
                        ui.label("Channels:");
                        egui::ComboBox::from_id_salt("rec-target")
                            .selected_text(match target {
                                RecTarget::Both => "Both",
                                RecTarget::Left => "Left only",
                                RecTarget::Right => "Right only",
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(target, RecTarget::Both, "Both");
                                ui.selectable_value(target, RecTarget::Left, "Left only");
                                ui.selectable_value(target, RecTarget::Right, "Right only");
                            });
                        ui.end_row();
                    }
                }
            });
            if mode.is_some() {
                ui.label("The sample rate and channels follow the file; the take is saved first, then brought in as one undo step.");
            }
            ui.label(match record_dir(folder.as_deref()) {
                Ok(d) => format!("The take is saved in {}", d.display()),
                Err(e) => e,
            });
            ui.horizontal(|ui| {
                if ui.button("Record").clicked() {
                    choice = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    choice = Some(false);
                }
            });
        });
        match choice {
            Some(true) => self.dialog.take(),
            Some(false) => {
                self.dialog = None;
                None
            }
            None => None,
        }
    }
}
