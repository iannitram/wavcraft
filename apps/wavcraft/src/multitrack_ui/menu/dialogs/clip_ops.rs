//! Clip operation modal dialogs: Match Loudness, Insert Silence, and Stretch Properties.

use crate::multitrack_ui::MtView;

impl MtView {
    /// Render and apply the Match Clip Loudness modal dialog while open.
    pub(super) fn match_loudness_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.match_loudness.take() else { return };
        let (mut keep, mut ok, mut cancel) = (true, false, false);
        egui::Window::new("Match Clip Loudness").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
            ui.label(format!("Adjust clip gain of {} selected clip(s) to target integrated loudness:", f.clips.len()));
            ui.horizontal(|ui| {
                ui.label("Target Loudness:");
                ui.add(egui::DragValue::new(&mut f.target_lufs).range(-40.0..=-6.0).speed(0.1).fixed_decimals(1).suffix(" LUFS"));
            });
            ui.horizontal(|ui| {
                ok = ui.button("OK").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if ok {
            self.checkpoint();
            let r = self.mt.as_mut().map(|m| m.match_clips_loudness(&f.clips, f.target_lufs));
            self.drop_checkpoint_if_unchanged();
            match r {
                Some(Err(e)) => self.message = Some(e.to_string()),
                _ => self.message = None,
            }
        } else if keep && !cancel && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.match_loudness = Some(f);
        }
    }

    /// Render and apply the Insert Silence modal dialog while open.
    pub(super) fn silence_insert_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.silence_insert.take() else { return };
        let (mut keep, mut ok, mut cancel) = (true, false, false);
        egui::Window::new("Insert Silence").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Duration:");
                ui.add(egui::DragValue::new(&mut f.duration_secs).range(0.01..=3600.0).speed(0.1).fixed_decimals(2).suffix(" s"));
            });
            ui.horizontal(|ui| {
                ok = ui.button("OK").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if ok {
            self.checkpoint();
            let r = self.mt.as_mut().map(|m| m.add_silence_clip(f.track, f.at_secs, f.duration_secs));
            self.drop_checkpoint_if_unchanged();
            match r {
                Some(Ok(cid)) => {
                    self.select_clips(vec![cid]);
                    self.message = None;
                }
                Some(Err(e)) => self.message = Some(e.to_string()),
                None => {}
            }
        } else if keep && !cancel && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.silence_insert = Some(f);
        }
    }

    /// Render and apply the Stretch Properties modal dialog while open.
    pub(super) fn stretch_props_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.stretch_props.take() else { return };
        let (mut keep, mut ok, mut cancel) = (true, false, false);
        egui::Window::new("Stretch Properties").collapsible(false).resizable(false).open(&mut keep).show(ctx, |ui| {
            egui::Grid::new("stretch-props").num_columns(2).show(ui, |ui| {
                ui.label("Stretch Ratio:");
                ui.add(egui::DragValue::new(&mut f.ratio_pct).range(25.0..=400.0).speed(0.5).fixed_decimals(1).suffix(" %"));
                ui.end_row();
                ui.label("New Duration:");
                let mut dur = (f.base_secs * (f.ratio_pct / 100.0)).max(0.01);
                if ui.add(egui::DragValue::new(&mut dur).range(0.01..=36000.0).speed(0.05).fixed_decimals(3).suffix(" s")).changed()
                    && f.base_secs > 0.001
                {
                    f.ratio_pct = ((dur / f.base_secs) * 100.0).clamp(25.0, 400.0);
                }
                ui.end_row();
            });
            ui.horizontal(|ui| {
                ok = ui.button("OK").clicked();
                if ui.button("Reset (100%)").clicked() {
                    f.ratio_pct = 100.0;
                }
                cancel = ui.button("Cancel").clicked();
            });
        });
        if ok {
            self.checkpoint();
            let r = self.mt.as_mut().map(|m| m.set_clip_stretch(f.clip, f.ratio_pct / 100.0));
            self.drop_checkpoint_if_unchanged();
            match r {
                Some(Err(e)) => self.message = Some(e.to_string()),
                _ => self.message = None,
            }
        } else if keep && !cancel && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.stretch_props = Some(f);
        }
    }
}
