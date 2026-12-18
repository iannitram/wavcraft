//! New Multitrack Session dialog and Clip Properties window on `MtView`.

use std::path::PathBuf;

use wavcraft_core::multitrack::soundcraft_model::{ChannelFormat, Fade};
use wavcraft_core::multitrack::{ClipProps, MtError, bit_depth_from_bits};
use wavcraft_core::session_file;

use crate::theme;

use super::menu;
use super::state::{DIALOG_RATES, MtView, note};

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
                    match target {
                        Some(t) => {
                            self.last_new_folder = Some(folder.clone());
                            let saved = std::fs::create_dir_all(&folder)
                                .map_err(|e| format!("cannot make {}: {e}", folder.display()))
                                .and_then(|()| self.mt.as_mut().map_or(Ok(()), |mt| mt.save_to(&t).map(|_| ()).map_err(|e| e.0)));
                            saved.err().map(|e| format!("the session is open but not saved: {e}"))
                        }
                        None => None,
                    }
                }
                Err(e) => Some(e.to_string()),
            };
        } else if cancel {
            self.dialog = None;
            self.message = None;
        }
    }

    /// The Clip Properties panel (f119): name, gain, tempo in BPM, beats and key. "Apply" writes
    /// them to the clip in the model. "Detect" (read the tempo from the audio) is not built yet.
    pub fn props_ui(&mut self, ctx: &egui::Context) {
        let (Some(mt), Some(f)) = (&mut self.mt, &mut self.props) else { return };
        let (mut open, mut apply, mut close) = (true, false, false);
        egui::Window::new("Clip Properties").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("clip-props").num_columns(2).show(ui, |ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut f.name);
                ui.end_row();
                ui.label("Gain");
                ui.add(egui::Slider::new(&mut f.gain, -60.0..=24.0).suffix(" dB").fixed_decimals(1));
                ui.end_row();
                ui.label("Fade In");
                ui.add(egui::DragValue::new(&mut f.fade_in_ms).speed(10.0).range(0.0..=60_000.0).suffix(" ms"));
                ui.end_row();
                ui.label("Fade Out");
                ui.add(egui::DragValue::new(&mut f.fade_out_ms).speed(10.0).range(0.0..=60_000.0).suffix(" ms"));
                ui.end_row();
                ui.label("State");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut f.muted, "Muted");
                    ui.checkbox(&mut f.locked, "Lock in Time");
                });
                ui.end_row();
                ui.label("Original tempo");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut f.bpm).desired_width(theme::metrics().text_field_small_width).hint_text("BPM"));
                    ui.add_enabled(false, egui::Button::new("Detect")).on_disabled_hover_text("Detecting the tempo from the audio comes later");
                });
                ui.end_row();
                ui.label("Beats");
                ui.add(egui::TextEdit::singleline(&mut f.beats).desired_width(theme::metrics().text_field_small_width));
                ui.end_row();
                ui.label("Key");
                ui.add(
                    egui::TextEdit::singleline(&mut f.key).desired_width(theme::metrics().text_field_mid_width).hint_text("optional, e.g. A minor"),
                );
                ui.end_row();
            });
            ui.horizontal(|ui| {
                apply = ui.button("Apply").clicked();
                close = ui.button("Close").clicked();
            });
        });
        let mut failure = None;
        if apply {
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            let num = |s: &str| -> Result<Option<f64>, MtError> {
                let s = s.trim();
                if s.is_empty() { Ok(None) } else { s.parse().map(Some).map_err(|_| MtError(format!("{s:?} is not a number"))) }
            };
            let r = num(&f.bpm).and_then(|bpm| {
                let beats = num(&f.beats)?;
                mt.set_clip_props(
                    f.track,
                    f.clip,
                    &ClipProps {
                        name: Some(f.name.clone()),
                        gain_db: Some(f.gain),
                        bpm: Some(bpm),
                        beats: Some(beats),
                        key: Some(Some(f.key.clone())),
                    },
                )
            });
            if r.is_ok() {
                let sr = f64::from(mt.rate().max(1));
                let fi = ((f64::from(f.fade_in_ms.max(0.0)) / 1000.0) * sr).round() as i64;
                let fo = ((f64::from(f.fade_out_ms.max(0.0)) / 1000.0) * sr).round() as i64;
                if let Some(clip) = mt.session.track_mut(f.track).and_then(|t| t.playlist_mut()).and_then(|p| p.clip_mut(f.clip)) {
                    clip.muted = f.muted;
                    clip.time_locked = f.locked;
                    clip.set_fade_in(Fade { len: fi, ..clip.fade_in });
                    clip.set_fade_out(Fade { len: fo, ..clip.fade_out });
                }
            }
            if self.undo.last().is_some_and(|s| s.matches(mt)) {
                self.undo.pop();
            }
            note(&mut failure, r);
        }
        self.message = failure;
        if !open || close {
            self.props = None;
        }
        if apply {
            self.sync_live_playback();
        }
    }
}
