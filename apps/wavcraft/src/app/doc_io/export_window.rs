//! The Save As / Export dialog window.

use crate::app::*;

impl WaveApp {
    /// Draw the Save As / Export dialog window when open.
    pub(in crate::app) fn export_window(&mut self, ctx: &egui::Context) {
        if !self.export_open {
            return;
        }
        let est = self.export_estimate();
        let mut open = true;
        let (mut go, mut choice) = (false, self.export_choice);
        let (mut dithering, mut dither_type, mut shaping) = (self.export_dithering, self.export_dither_type, self.export_dither.shaping);
        let (mut mp3_bitrate, mut mp3_mono) = (self.mp3_bitrate, self.mp3_mono);
        let mono_file = self.editor.as_ref().is_some_and(|e| e.history.current().channel_count() < 2);
        let mut save_preset = false;
        let mut delete = None;
        let mut load = None;
        let cancelled = Dialog::new("Save As / Export").cancelable(ctx, |ui| {
            Self::export_format_controls(ui, &mut choice, &mut dithering, &mut dither_type, &mut shaping, &mut mp3_bitrate, &mut mp3_mono, mono_file);
            match &est {
                Some(Ok(e)) => ui.label(format_size_label(e, self.export_choice.format)),
                Some(Err(why)) => ui.colored_label(theme::pal().alert, why),
                None => ui.label(""),
            };
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Preset:");
                egui::ComboBox::from_id_salt("export_preset").selected_text("Choose…").show_ui(ui, |ui| {
                    for p in &self.export_presets.presets {
                        if ui.selectable_label(false, &p.name).clicked() {
                            load = Some(p.name.clone());
                        }
                    }
                });
                ui.add(
                    egui::TextEdit::singleline(&mut self.export_preset_name)
                        .hint_text("name")
                        .desired_width(theme::metrics().text_field_standard_width),
                );
                if ui.button("Save preset").clicked() {
                    save_preset = true;
                }
                if ui.button("Delete").clicked() {
                    delete = Some(self.export_preset_name.clone());
                }
            });
            ui.separator();
            match Buttons::default().confirm(tr("button.save_as")).cancel(tr("button.cancel")).show(ui) {
                Some(Press::Confirm) => go = true,
                Some(_) => open = false,
                None => {}
            }
        });
        open &= !cancelled;
        self.export_choice = choice.fitted();
        self.export_dithering = dithering;
        self.mp3_bitrate = mp3_bitrate;
        self.mp3_mono = mp3_mono;
        self.export_dither_type = dither_type;
        self.export_dither = DitherSettings { dither: if dithering { dither_type } else { DitherType::None }, shaping, seed: DEFAULT_SEED };
        self.apply_export_preset_actions(load, save_preset, delete);
        if go || !open {
            self.export_open = false;
        }
        if go && let Err(e) = self.export_go(ctx) {
            self.error = Some(e);
        }
    }
}
