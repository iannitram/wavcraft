//! Spectral Displays, Time Display, and Loudness preferences pages.

use crate::app::*;

impl WaveApp {
    /// Draw the Spectral Displays preferences page.
    pub(in crate::app) fn pref_page_spectral(&mut self, ui: &mut egui::Ui, action: &mut Option<PrefAction>) {
        pref_choice(
            ui,
            "Windowing Function:",
            "spec_window",
            self.settings.spec_window.name(),
            settings::SpecWindow::ALL.iter().map(|c| c.name()),
            action,
        );
        pref_group(ui, "Frequency Display", |ui| {
            let res: Vec<String> = settings::SPEC_RESOLUTIONS.iter().map(u32::to_string).collect();
            pref_choice(
                ui,
                "Spectral Resolution:",
                "spec_resolution",
                &self.settings.spec_resolution.to_string(),
                res.iter().map(String::as_str),
                action,
            );
            ui.horizontal(|ui| {
                ui.label("Decibel Range:");
                let mut v = self.settings.spec_db_range;
                if ui.add(egui::DragValue::new(&mut v).range(settings::MIN_SPEC_DB_RANGE..=settings::MAX_SPEC_DB_RANGE)).changed() {
                    *action = Some(PrefAction::Set("spec_db_range", v.to_string()));
                }
                ui.label("dB");
            });
            pref_check(
                ui,
                "Play only selected frequencies when a spectral frequency selection exists",
                "spec_play_selected_freqs",
                self.settings.spec_play_selected_freqs,
                action,
            );
        });
    }

    /// Draw the Time Display preferences page.
    pub(in crate::app) fn pref_page_time_display(&mut self, ui: &mut egui::Ui, action: &mut Option<PrefAction>) {
        pref_choice(ui, "Time Format:", "time_display", self.settings.time_display.name(), TimeFormat::ALL.iter().map(|c| c.name()), action);
        ui.horizontal(|ui| {
            ui.label("Custom Frame Rate:");
            let mut fps = self.settings.custom_fps;
            if ui.add(egui::DragValue::new(&mut fps).range(1..=1000)).changed() {
                *action = Some(PrefAction::Set("custom_fps", fps.to_string()));
            }
            ui.label("frames/second");
        });
    }

    /// Draw the Loudness preferences page.
    pub(in crate::app) fn pref_page_loudness(&mut self, ui: &mut egui::Ui, action: &mut Option<PrefAction>) {
        pref_number(
            ui,
            "Default loudness target:",
            "loudness_target_lufs",
            self.settings.loudness_target_lufs,
            settings::MIN_LOUDNESS_TARGET_LUFS..=settings::MAX_LOUDNESS_TARGET_LUFS,
            "LUFS",
            action,
        );
        pref_number(
            ui,
            "Default true-peak ceiling:",
            "true_peak_ceiling_dbtp",
            self.settings.true_peak_ceiling_dbtp,
            settings::MIN_TRUE_PEAK_DBTP..=settings::MAX_TRUE_PEAK_DBTP,
            "dBTP",
            action,
        );
    }
}
