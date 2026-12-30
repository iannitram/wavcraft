//! View menu snapping, time display, metadata panel, sync toggles, and language selector.

use crate::app::*;

impl WaveApp {
    /// Renders the lower half of the View menu (Snapping through Language).
    pub(in crate::app) fn top_menu_view_lower(&mut self, ui: &mut egui::Ui) {
        // Snapping (f09, f49): one switch per target, shared with the ruler's menu.
        let mut snap_chosen = None;
        ui.menu_button(menus::bar::SNAPPING.label(), |ui| snap_chosen = snap_items(ui, &self.settings.snap, &self.keymap));
        if let Some(id) = snap_chosen {
            self.toggle_snap_menu(id);
        }
        ui.separator();
        let mut picked = None;
        let mut open_custom = false;
        ui.menu_button(menus::bar::TIME_DISPLAY.label(), |ui| {
            for f in TimeFormat::ALL {
                let shown = if matches!(f, TimeFormat::Custom(_)) { TimeFormat::Custom(self.settings.custom_fps) } else { f };
                if ui.menu_radio(self.time_format.name() == f.name(), shown.menu_with_rate()).clicked() {
                    if matches!(f, TimeFormat::Custom(_)) {
                        open_custom = true;
                    } else {
                        picked = Some(f);
                    }
                    ui.close();
                }
            }
        });
        if let Some(f) = picked {
            self.set_time_format(f);
        }
        if open_custom {
            let _ = self.run_action(ActionId::TimeCustom, ui.ctx());
        }
        ui.menu_checkbox(&mut self.show_metadata, menus::bar::METADATA_PANEL.label());
        ui.separator();
        for (id, label) in [
            (ActionId::ViewSyncSelection, menus::bar::SYNC_SELECTION.label()),
            (ActionId::ViewSyncZoom, menus::bar::SYNC_ZOOM.label()),
            (ActionId::ViewSyncPlayhead, menus::bar::SYNC_PLAYHEAD.label()),
        ] {
            let s = self.settings.sync;
            let mut on = match id {
                ActionId::ViewSyncSelection => s.selection,
                ActionId::ViewSyncZoom => s.zoom,
                _ => s.playhead,
            };
            if ui.menu_checkbox(&mut on, label).changed() {
                self.toggle_sync(id);
            }
        }
        ui.separator();
        let mut chosen_language = None;
        let languages = offered::languages(v1::RELEASE);
        if languages.len() > 1 {
            ui.menu_button(menus::bar::LANGUAGE.label(), |ui| {
                for code in languages {
                    if ui.selectable_label(i18n::language() == code, tr(&format!("language.{code}"))).clicked() {
                        chosen_language = Some(code);
                        ui.close();
                    }
                }
            });
        }
        if let Some(code) = chosen_language {
            self.set_language(code);
        }
    }
}
