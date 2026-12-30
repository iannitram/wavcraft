//! Auto Save and Data preferences pages.

use crate::app::*;

impl WaveApp {
    /// Draw the Auto Save and Backup preferences page.
    pub(in crate::app) fn pref_page_autosave(&mut self, ui: &mut egui::Ui, action: &mut Option<PrefAction>) {
        ui.horizontal(|ui| {
            let mut on = self.settings.autosave_enabled;
            if ui.checkbox(&mut on, "Auto save recovery data every").changed() {
                *action = Some(PrefAction::Set("autosave_enabled", on.to_string()));
            }
            let mut seconds = self.settings.autosave_interval_secs;
            if ui.add_enabled(on, egui::DragValue::new(&mut seconds).range(settings::INTERVAL_RANGE)).changed() {
                *action = Some(PrefAction::Set("autosave_interval_secs", seconds.to_string()));
            }
            ui.label("seconds");
        });
        pref_group(ui, "Recovery Sessions", |ui| {
            let mut days = self.settings.autosave_keep_days;
            ui.horizontal(|ui| {
                ui.label("Keep old sessions for");
                if ui.add(egui::DragValue::new(&mut days).range(settings::KEEP_DAYS_RANGE)).changed() {
                    *action = Some(PrefAction::Set("autosave_keep_days", days.to_string()));
                }
                ui.label("days");
            });
            ui.weak("After a crash, the next start offers to recover unsaved work. Media & Disk Cache cleans up sessions older than this.");
        });
    }

    /// Draw the Data (crossfade and SRC quality) preferences page.
    pub(in crate::app) fn pref_page_data(&mut self, ui: &mut egui::Ui, action: &mut Option<PrefAction>) {
        for (label, key, value, default) in [
            ("Smooth delete/cut boundaries with crossfades of", "crossfade_cut_join_ms", self.settings.cut_join_ms, settings::DEFAULT_CUT_JOIN_MS),
            ("Smooth all edit boundaries by crossfading", "crossfade_edge_ms", self.settings.edge_ms, settings::DEFAULT_EDGE_MS),
        ] {
            ui.horizontal(|ui| {
                let mut on = value > 0;
                if ui.checkbox(&mut on, label).changed() {
                    *action = Some(PrefAction::Set(key, if on { default.max(1).to_string() } else { "0".to_string() }));
                }
                let mut v = value;
                if ui.add_enabled(on, egui::DragValue::new(&mut v).range(1..=settings::MAX_CROSSFADE_MS)).changed() {
                    *action = Some(PrefAction::Set(key, v.to_string()));
                }
                ui.label("ms");
            });
        }
        pref_group(ui, "Sample Rate Conversion", |ui| {
            pref_choice(ui, "Quality:", "src_quality", self.settings.src_quality.name(), settings::SrcQuality::ALL.iter().map(|q| q.name()), action);
        });
    }
}
