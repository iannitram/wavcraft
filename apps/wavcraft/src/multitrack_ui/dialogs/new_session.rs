//! New Multitrack Session dialog on `MtView`.

use std::path::PathBuf;

use wavcraft_core::multitrack::bit_depth_from_bits;
use wavcraft_core::multitrack::soundcraft_model::ChannelFormat;
use wavcraft_core::session_file;

use crate::theme;

use super::super::state::{DIALOG_RATES, MtView};

impl MtView {
    /// The New Multitrack Session dialog, when it is up: laid out as Audition's (Session Name,
    /// Folder Location with Browse, Template, Sample Rate, Bit Depth, Mix; OK and Cancel). OK makes the
    /// session with six tracks, saves it into the folder when one is given, and shows the Multitrack
    /// Editor; Cancel (or Escape) leaves everything as it was.
    pub fn dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(d) = &mut self.dialog else { return };
        let (mut create, mut cancel) = (false, false);
        let field_w = 230.0;
        let label = |ui: &mut egui::Ui, text: &str| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(text));
        };
        egui::Window::new("New Multitrack Session").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(
            ctx,
            |ui| {
                egui::Grid::new("new-session").num_columns(3).spacing([8.0, 8.0]).show(ui, |ui| {
                    label(ui, "Session Name:");
                    let name = ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(field_w));
                    if d.focus_name {
                        name.request_focus();
                        d.focus_name = false;
                    }
                    if name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !d.name.trim().is_empty() {
                        create = true;
                    }
                    ui.end_row();
                    label(ui, "Folder Location:");
                    ui.add(egui::TextEdit::singleline(&mut d.folder).desired_width(field_w));
                    if ui.button("Browse...").clicked() {
                        let mut pick = rfd::FileDialog::new().set_title("Folder Location");
                        if !d.folder.is_empty() {
                            pick = pick.set_directory(&d.folder);
                        }
                        if let Some(dir) = pick.pick_folder() {
                            d.folder = dir.to_string_lossy().into_owned();
                        }
                    }
                    ui.end_row();
                    label(ui, "Template:");
                    egui::ComboBox::from_id_salt("new-template").width(field_w).selected_text("None").show_ui(ui, |ui| {
                        let _ = ui.selectable_label(true, "None");
                    });
                    ui.end_row();
                    label(ui, "Sample Rate:");
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("new-rate").width(field_w * 0.5).selected_text(d.rate.to_string()).show_ui(ui, |ui| {
                            for r in DIALOG_RATES {
                                ui.selectable_value(&mut d.rate, r, r.to_string());
                            }
                        });
                        ui.label("Hz");
                    });
                    ui.end_row();
                    label(ui, "Bit Depth:");
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("new-bits")
                            .width(field_w * 0.5)
                            .selected_text(if d.bits == 32 { "32 (float)".to_string() } else { d.bits.to_string() })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut d.bits, 32, "32 (float)");
                                ui.selectable_value(&mut d.bits, 24, "24");
                                ui.selectable_value(&mut d.bits, 16, "16");
                            });
                        ui.label("bits");
                    });
                    ui.end_row();
                    label(ui, "Mix:");
                    egui::ComboBox::from_id_salt("new-master").width(field_w * 0.5).selected_text(if d.five_one { "5.1" } else { "Stereo" }).show_ui(
                        ui,
                        |ui| {
                            ui.selectable_value(&mut d.five_one, false, "Stereo");
                            ui.selectable_value(&mut d.five_one, true, "5.1");
                        },
                    );
                    ui.end_row();
                });
                if let Some(m) = &self.message {
                    ui.colored_label(theme::pal().alert, m);
                }
                ui.add_space(theme::metrics().space_s);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    cancel = ui.button("Cancel").clicked();
                    let named = !d.name.trim().is_empty();
                    create |=
                        ui.add_enabled(named, egui::Button::new("OK").min_size(egui::vec2(theme::metrics().preferences_ok_width, 0.0))).clicked();
                });
            },
        );
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            cancel = true;
        }
        if create {
            self.confirm_new_session();
        } else if cancel {
            self.dialog = None;
            self.message = None;
        }
    }

    /// The dialog's OK: make the session it describes.
    pub(in crate::multitrack_ui) fn confirm_new_session(&mut self) {
        if self.defer_create() {
            return;
        }
        let Some(d) = &self.dialog else { return };
        let (name, rate, bits, five_one) = (d.name.trim().to_string(), d.rate, d.bits, d.five_one);
        let folder = PathBuf::from(d.folder.trim());
        let master = if five_one { ChannelFormat::Surround51 } else { ChannelFormat::Stereo };
        let depth = bit_depth_from_bits(bits).unwrap_or_default();
        // Audition makes the session file in the folder on OK; one already there is not overwritten.
        let target = (!folder.as_os_str().is_empty()).then(|| folder.join(format!("{name}.{}", session_file::EXTENSION)));
        if let Some(t) = target.as_ref().filter(|t| t.exists()) {
            self.message = Some(format!("{} already exists; choose another name or folder", t.display()));
            return;
        }
        self.message = match self.create_with_master(&name, rate, depth, master) {
            Ok(()) => {
                self.dialog = None;
                self.last_new_format = (rate, bits, five_one);
                if let Some(mt) = &mut self.mt {
                    for i in 1..=6 {
                        let _ = mt.add_track(Some(&format!("Track {i}")), 2);
                    }
                    self.selected = mt.track_ids().first().copied();
                }
                // The default tracks are nothing to lose.
                self.mark_saved();
                match target {
                    Some(t) => {
                        self.last_new_folder = Some(folder.clone());
                        let saved = std::fs::create_dir_all(&folder)
                            .map_err(|e| format!("cannot make {}: {e}", folder.display()))
                            .and_then(|()| self.mt.as_mut().map_or(Ok(()), |mt| mt.save_to(&t).map(|_| ()).map_err(|e| e.0)));
                        if saved.is_ok() {
                            self.mark_saved();
                        }
                        saved.err().map(|e| format!("the session is open but not saved: {e}"))
                    }
                    None => None,
                }
            }
            Err(e) => Some(e.to_string()),
        };
    }
}
