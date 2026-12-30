//! General preferences page.

use crate::app::*;

impl WaveApp {
    /// Draw the General preferences page.
    pub(in crate::app) fn pref_page_general(&mut self, ui: &mut egui::Ui, m: &theme::Metrics, action: &mut Option<PrefAction>) {
        // Zoom Factor (Time): how much one wheel notch zooms, as a percentage (Audition's 33 %
        // is WavCraft's default Zoom In / Out factor of 2).
        ui.horizontal(|ui| {
            ui.label("Zoom Factor (Time):");
            let notch = |f: f32| ((crate::wheel::notch_zoom(f) - 1.0) * 100.0).round() as f32;
            let mut pct = notch(self.settings.zoom_factor);
            let lo = notch(settings::MIN_ZOOM_FACTOR);
            let hi = notch(settings::MAX_ZOOM_FACTOR);
            if ui.add(egui::DragValue::new(&mut pct).range(lo..=hi).speed(1.0).max_decimals(0)).changed() {
                let factor = (1.0 + f64::from(pct) / 100.0).powf(1.0 / crate::wheel::NOTCH_SHARE) as f32;
                let factor = factor.clamp(settings::MIN_ZOOM_FACTOR, settings::MAX_ZOOM_FACTOR);
                *action = Some(PrefAction::Set("zoom_factor", factor.to_string()));
            }
            ui.label("%");
        });
        pref_check(ui, "Allow context-sensitive channel editing", "context_channel_editing", self.settings.context_channel_editing, action);
        let s = self.settings.sync;
        let mut sync = s.selection && s.zoom && s.playhead;
        if ui.checkbox(&mut sync, "Synchronize selection, zoom level, and playhead across files in the Waveform Editor").changed() {
            *action = Some(PrefAction::SyncAll(sync));
        }
        ui.add_space(m.space_s);
        pref_group(ui, "Editor Panel Context Clicking", |ui| {
            let menu = self.settings.right_click_menu;
            if ui.radio(menu, "Context Menu (use Shift+Click to extend selection)").clicked() && !menu {
                *action = Some(PrefAction::Set("right_click", "menu".to_string()));
            }
            if ui.radio(!menu, "Extend Selection (hold Ctrl for context menu)").clicked() && menu {
                *action = Some(PrefAction::Set("right_click", "extend".to_string()));
            }
        });
        pref_group(ui, "Mouse Wheel Zoom", |ui| {
            let at_playhead = self.settings.wheel_zoom_playhead;
            if ui.radio(!at_playhead, "Zoom at mouse position (hold Ctrl over timeline ruler to zoom at playhead)").clicked() && at_playhead {
                *action = Some(PrefAction::Set("wheel_zoom", "pointer".to_string()));
            }
            if ui.radio(at_playhead, "Zoom at playhead (hold Ctrl over timeline ruler to zoom at mouse position)").clicked() && !at_playhead {
                *action = Some(PrefAction::Set("wheel_zoom", "playhead".to_string()));
            }
        });
        pref_choice(
            ui,
            "Shift+Click extends the selection from",
            "extend_selection",
            self.settings.extend_selection.name(),
            settings::ExtendSelection::ALL.iter().map(|c| c.name()),
            action,
        );
        ui.add_space(m.space_m);
        if ui.button("Reset All Preferences").on_hover_text("The settings file is kept aside, not deleted").clicked() {
            *action = Some(PrefAction::ResetAll);
        }
    }
}
