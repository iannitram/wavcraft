//! View menu face switch, editor modes, HUD toggle, spectral, resampling, and Zoom to Time.

use crate::app::*;

impl WaveApp {
    /// Renders the face radio switch at the top of the View menu.
    pub(in crate::app) fn top_menu_view_face(&mut self, ui: &mut egui::Ui) {
        // The interface's face (M1.4): Studio or Podcast, a radio choice like the toolbar's switch.
        let mut face_choice = None;
        for (face, label) in faces::FACE_SWITCH {
            if ui.menu_radio(self.face == face, label).clicked() {
                face_choice = Some(face);
            }
        }
        if let Some(face) = face_choice {
            let r = self.set_face(face);
            self.report(r);
        }
        ui.separator();
    }

    /// Renders View menu editor modes, HUD, scales, resampling, and Zoom to Time.
    pub(in crate::app) fn top_menu_view_mid(&mut self, ui: &mut egui::Ui, mut switched: bool) {
        if menus::bar::MULTITRACK_EDITOR.offered_in(v1::RELEASE) {
            switched |= ui.menu_radio_value(&mut self.mtv.show, true, menus::bar::MULTITRACK_EDITOR.label()).clicked();
        }
        if switched {
            self.cdv.show = false;
        }
        if menus::bar::CD_LAYOUT.offered_in(v1::RELEASE) {
            ui.menu_radio_value(&mut self.cdv.show, true, menus::bar::CD_LAYOUT.label());
        }
        if self.clip_edit.is_some() && ui.button(menus::bar::RETURN_TO_SESSION.label()).clicked() {
            let r = self.return_to_session(ui.ctx()).map(|_| ());
            self.report(r);
        }
        // Up here, so that the way back from the HUD's Hide is in sight in a small window.
        let mut hud = self.settings.show_hud;
        if ui.menu_checkbox(&mut hud, menus::bar::SHOW_HUD.label()).changed() {
            self.set_show_hud(hud);
        }
        ui.separator();
        self.frequency_scale_menu(ui);
        self.spectral_menu(ui);
        ui.separator();
        ui.menu_button(menus::bar::PLAYBACK_RESAMPLING.label(), |ui| {
            for q in [Quality::High, Quality::Fast] {
                let label = if q == Quality::High { menus::bar::HIGH_QUALITY.label() } else { menus::bar::FAST.label() };
                if ui
                    .menu_radio(self.settings.playback_quality == q, label)
                    .on_hover_text("Used when the file's sample rate differs from the output device's")
                    .clicked()
                {
                    let r = self.pref_set("playback_quality", q.as_str());
                    self.report(r);
                }
            }
        });
        ui.separator();
        let mut chosen = self.view_command_rows(ui);
        // Zoom to Time (f69): recall a slot, or store the view's time in one.
        let (open, mut set_slot) = (self.doc.is_some(), None);
        ui.menu_button(menus::bar::ZOOM_TO_TIME.label(), |ui| {
            for (slot, id) in actions::ZOOM_PRESET_ACTIONS.into_iter().enumerate() {
                let secs = self.settings.zoom_presets.0[slot];
                if ui.add_enabled(open, egui::Button::new(format!("Slot {}: {}", slot + 1, slot_text(secs)))).clicked() {
                    chosen = Some(id);
                }
            }
            ui.separator();
            for slot in 0..wavcraft_core::view::ZOOM_SLOTS {
                if ui.add_enabled(open, egui::Button::new(format!("Set Slot {} from View", slot + 1))).clicked() {
                    set_slot = Some(slot);
                }
            }
        });
        if let Some(slot) = set_slot {
            let _ = self.set_zoom_slot(slot);
        }
        if let Some(id) = chosen {
            let _ = self.run_action(id, ui.ctx());
        }
    }
}
