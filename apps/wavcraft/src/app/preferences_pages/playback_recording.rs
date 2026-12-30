//! Playback and Recording preferences page helpers (outside the pinned Record offset row).

use crate::app::*;

impl WaveApp {
    /// Draw the Auto-Scroll and JKL Shuttle Speeds controls on Playback and Recording.
    pub(in crate::app) fn pref_page_playback_top(&mut self, ui: &mut egui::Ui, m: &theme::Metrics, action: &mut Option<PrefAction>) {
        pref_group(ui, "Auto-Scroll", |ui| {
            let now = self.settings.autoscroll;
            let on = now != settings::AutoScroll::Off;
            ui.horizontal(|ui| {
                ui.label("Scroll type in Waveform Editor:");
                for (choice, label) in [(settings::AutoScroll::Pagewise, "Pagewise"), (settings::AutoScroll::Centred, "Centered")] {
                    if ui.add_enabled(on, egui::RadioButton::new(now == choice, label)).clicked() {
                        *action = Some(PrefAction::Set("autoscroll", choice.name().to_string()));
                    }
                }
            });
            let mut enabled = on;
            if ui.checkbox(&mut enabled, "Enable auto-scroll when starting playback or recording").changed() {
                let next = if enabled { settings::AutoScroll::Pagewise } else { settings::AutoScroll::Off };
                *action = Some(PrefAction::Set("autoscroll", next.name().to_string()));
            }
        });
        ui.horizontal(|ui| {
            ui.label("JKL Shuttle Speeds:");
            let id = ui.id().with("jkl_steps");
            let mut text = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| self.settings.get("jkl_speed_steps").unwrap_or_default());
            let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(m.text_field_wide_width));
            if r.lost_focus() {
                *action = Some(PrefAction::Set("jkl_speed_steps", text.clone()));
                ui.data_mut(|d| d.remove::<String>(id));
            } else {
                ui.data_mut(|d| d.insert_temp(id, text));
            }
            ui.weak("(slowest first, e.g. 0.5,1,2,4)");
        });
        ui.add_space(m.space_s);
        ui.label(egui::RichText::new("Recording").strong());
        ui.separator();
    }

    /// Draw the Pre-roll and Post-roll duration rows inside Punch and Roll.
    pub(in crate::app) fn pref_page_roll_durations(&mut self, ui: &mut egui::Ui, action: &mut Option<PrefAction>) {
        for (label, key, value) in [
            ("Pre-roll duration:", "preroll_s", self.settings.preroll().as_secs_f32()),
            ("Post-roll duration:", "postroll_s", self.settings.postroll().as_secs_f32()),
        ] {
            ui.horizontal(|ui| {
                ui.label(label);
                let mut v = value;
                if ui.add(egui::DragValue::new(&mut v).range(0.0..=settings::MAX_ROLL_S).speed(0.1).max_decimals(1)).changed() {
                    *action = Some(PrefAction::Set(key, v.to_string()));
                }
                ui.label("s");
            });
        }
    }

    /// Draw the Recordings Folder group on Playback and Recording.
    pub(in crate::app) fn pref_page_recordings_folder(&mut self, ui: &mut egui::Ui, action: &mut Option<PrefAction>) {
        pref_group(ui, "Recordings Folder", |ui| {
            match crate::recording::record_dir(self.settings.recordings_folder.as_deref()) {
                Ok(dir) => path_label(ui, &dir),
                Err(why) => ui.monospace(why),
            };
            ui.horizontal(|ui| {
                if ui.button("Browse...").clicked() {
                    *action = Some(PrefAction::ChooseRecordingsFolder);
                }
                if ui.button("Default").clicked() {
                    *action = Some(PrefAction::Set("recordings_folder", String::new()));
                }
            });
            if std::env::var_os("WAVCRAFT_RECORD_DIR").is_some_and(|d| !d.is_empty()) {
                ui.weak("WAVCRAFT_RECORD_DIR is set and takes the place of this folder.");
            }
        });
    }
}
