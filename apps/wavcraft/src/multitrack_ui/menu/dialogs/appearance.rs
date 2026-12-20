//! Clip appearance and inline popover dialogs: Color, Rename, and Clip Gain.

use crate::multitrack_ui::MtView;

impl MtView {
    /// Render and apply the Clip / Group Color picker dialog while open.
    pub(super) fn clip_color_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.clip_color.take() else { return };
        let (mut keep, mut ok, mut reset_track, mut cancel) = (true, false, false, false);
        egui::Window::new("Clip / Group Color").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
            let mut c32 = crate::theme::rgb(f.rgb[0], f.rgb[1], f.rgb[2]);
            egui::color_picker::color_picker_color32(ui, &mut c32, egui::color_picker::Alpha::Opaque);
            f.rgb = [c32.r(), c32.g(), c32.b()];
            ui.add_space(crate::theme::metrics().space_s);
            ui.horizontal_wrapped(|ui| {
                for (name, rgb) in wavcraft_core::multitrack::track_info::palette() {
                    let col = crate::theme::rgb(rgb[0], rgb[1], rgb[2]);
                    if ui.add_sized([20.0, 18.0], egui::Button::new("").fill(col)).on_hover_text(*name).clicked() {
                        f.rgb = *rgb;
                    }
                }
            });
            ui.add_space(crate::theme::metrics().space_s);
            ui.horizontal(|ui| {
                ok = ui.button("OK").clicked();
                reset_track = ui.button("Track Color").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if ok || reset_track {
            self.checkpoint();
            let next_col = if reset_track { None } else { Some(f.rgb) };
            if let Some(m) = self.mt.as_mut() {
                for c in &f.clips {
                    if let Some(cl) = m.session.find_clip_mut(*c) {
                        cl.color = next_col;
                    }
                }
            }
            self.drop_checkpoint_if_unchanged();
        } else if keep && !cancel && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.clip_color = Some(f);
        }
    }

    /// Render and apply the inline Rename Clip popover while open.
    pub(super) fn inline_rename_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.inline_rename.take() else { return };
        let (mut keep, mut commit, mut cancel) = (true, false, false);
        egui::Window::new("Rename Clip").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
            let ed = ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(crate::theme::metrics().marker_name_width));
            if f.focus {
                ed.request_focus();
                f.focus = false;
            }
            if ed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                commit = true;
            }
            ui.horizontal(|ui| {
                commit |= ui.button("OK").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if commit {
            let trimmed = f.name.trim().to_string();
            if !trimmed.is_empty() {
                self.checkpoint();
                if let Some(m) = self.mt.as_mut()
                    && let Some(cl) = m.session.find_clip_mut(f.clip)
                {
                    cl.name = trimmed;
                }
                self.drop_checkpoint_if_unchanged();
            }
        } else if keep && !cancel && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.inline_rename = Some(f);
        }
    }

    /// Render and apply the inline Clip Gain popover (`Shift+G`) while open.
    pub(super) fn inline_gain_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.inline_gain.take() else { return };
        let (mut keep, mut close) = (true, false);
        egui::Window::new("Clip Gain").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
            let prev = f.gain_db;
            ui.horizontal(|ui| {
                ui.add(egui::Slider::new(&mut f.gain_db, -60.0..=24.0).suffix(" dB").fixed_decimals(1));
                if ui.small_button("0 dB").clicked() {
                    f.gain_db = 0.0;
                }
            });
            if (f.gain_db - prev).abs() > 1e-4 {
                if !f.checkpointed {
                    self.checkpoint();
                    f.checkpointed = true;
                }
                if let Some(m) = self.mt.as_mut() {
                    for cid in &f.clips {
                        if let Some(cl) = m.session.find_clip_mut(*cid) {
                            cl.gain_db = f.gain_db;
                        }
                    }
                }
            }
            ui.horizontal(|ui| {
                close = ui.button("Done").clicked();
            });
        });
        if keep && !close && !ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter)) {
            self.inline_gain = Some(f);
        } else if f.checkpointed {
            self.drop_checkpoint_if_unchanged();
        }
    }
}
