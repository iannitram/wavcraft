//! Workbench toolbar orchestration and right-aligned look/layout toggles.

use crate::app::*;

impl WaveApp {
    /// Render the compact single-row workbench toolbar.
    pub(in crate::app) fn workbench_toolbar(&mut self, ui: &mut egui::Ui) {
        let labels = tool_labels(&self.keymap, cfg!(target_os = "macos"));
        let mut chosen_action: Option<ActionId> = None;
        let mut run_save = false;
        let mut toggle_spectral = false;
        ui.horizontal(|ui| {
            self.workbench_toolbar_left(ui, labels, &mut chosen_action, &mut run_save, &mut toggle_spectral);
            self.workbench_toolbar_right(ui);
        });
        if toggle_spectral {
            let next = !self.panels.is_shown("spectral");
            self.set_panel("spectral", next);
        }
        if let Some(id) = chosen_action {
            let _ = self.run_action(id, ui.ctx());
        }
        if run_save {
            if self.mtv.show && self.mtv.mt.is_some() {
                self.mtv.save_session_dialog(false);
            } else {
                let r = self.save(ui.ctx(), false, None, false);
                self.report(r);
            }
        }
    }

    /// Render the right-aligned theme, accent, and standard-layout toggles on the workbench toolbar.
    pub(in crate::app) fn workbench_toolbar_right(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Standard Layout").on_hover_text("Switch back to 3-zone dock layout").clicked() {
                self.settings.layout_style = settings::LayoutStyle::Standard;
                let _ = self.save_settings();
            }
            ui.separator();
            let is_blue = self.settings.ui_accent == settings::UiAccent::Blue;
            if workbench_toggle(ui, is_blue, "Blue", "Use blue UI accents").clicked() {
                self.settings.ui_accent = settings::UiAccent::Blue;
                let _ = self.save_settings();
            }
            let is_green = self.settings.ui_accent == settings::UiAccent::Green;
            if workbench_toggle(ui, is_green, "Green", "Use green UI accents").clicked() {
                self.settings.ui_accent = settings::UiAccent::Green;
                let _ = self.save_settings();
            }
            ui.separator();
            let is_classic = self.settings.theme == settings::Theme::Classic;
            if workbench_toggle(ui, is_classic, "Classic", "Retro gray chrome + black canvas + green waveform").clicked() {
                self.settings.theme = settings::Theme::Classic;
                let _ = self.save_settings();
            }
            let is_charcoal = self.settings.theme == settings::Theme::Charcoal;
            if workbench_toggle(ui, is_charcoal, "Charcoal", "Modern dark charcoal look").clicked() {
                self.settings.theme = settings::Theme::Charcoal;
                let _ = self.save_settings();
            }
        });
    }
}
