//! Multitrack and Clip top-level menus.

use crate::app::*;

impl WaveApp {
    /// Renders the Multitrack top-level menu when offered by the build.
    pub(in crate::app) fn top_menu_multitrack(&mut self, ui: &mut egui::Ui) {
        if menus::bar::MULTITRACK.offered_in(v1::RELEASE) {
            crate::menu_keys::bar_menu(ui, menus::bar::MULTITRACK.label(), |ui| {
                let has = self.mtv.mt.as_ref().is_some_and(|m| m.clip_count() > 0);
                let norm = self.mtv.mix_normalize.then_some(-1.0);
                ui.menu_checkbox(&mut self.mtv.mix_normalize, menus::bar::NORMALIZE_MIXDOWN.label());
                if ui.add_enabled(has, egui::Button::new(menus::bar::MIXDOWN_SESSION.label())).clicked() {
                    if let Err(e) = self.start_mixdown(false, norm, ui.ctx()) {
                        self.error = Some(e);
                    }
                    ui.close();
                }
                let picked = has && !self.mtv.sel_clips.is_empty();
                if ui
                    .add_enabled(picked, egui::Button::new(menus::bar::MIXDOWN_CLIPS.label()))
                    .on_hover_text("Click clips in the Multitrack editor to pick them")
                    .clicked()
                {
                    if let Err(e) = self.start_mixdown(true, norm, ui.ctx()) {
                        self.error = Some(e);
                    }
                    ui.close();
                }
            });
        }
    }

    /// Renders the Clip top-level menu when Multitrack is active.
    pub(in crate::app) fn top_menu_clip(&mut self, ui: &mut egui::Ui) {
        if v1::offered(Feature::Multitrack) && self.mtv.show {
            let has_sel = self.mtv.has_selected_clips();
            crate::menu_keys::bar_menu(ui, "Clip", |ui| {
                if ui.add_enabled(has_sel, egui::Button::new("Nudge Left").shortcut_text("Alt+Left")).clicked() {
                    self.mtv.nudge_selected(false);
                    ui.close();
                }
                if ui.add_enabled(has_sel, egui::Button::new("Nudge Right").shortcut_text("Alt+Right")).clicked() {
                    self.mtv.nudge_selected(true);
                    ui.close();
                }
            });
        }
    }
}
