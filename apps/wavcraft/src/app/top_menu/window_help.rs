//! Window, Video, and Help top-level menus.

use crate::app::*;

impl WaveApp {
    /// Renders panel checkboxes and Maximize/Restore Editor in the Window menu.
    pub(in crate::app) fn top_menu_window_upper(&mut self, ui: &mut egui::Ui) {
        let offered: Vec<&panels::PanelInfo> = panels::REGISTRY.iter().filter(|p| self.panels.offers(p.id)).collect();
        for p in offered {
            let mut shown = self.panels.is_shown(p.id);
            // The Editor is always shown (A029): its entry is a fixed tick, and below it maximises.
            if ui.add_enabled(panels::is_closable(p.id), Edged(egui::Checkbox::new(&mut shown, p.title))).changed() && self.choose_panel(p.id, shown)
            {
                ui.close();
            }
        }
        let editor_max = self.layout.maximized(&self.panels) == Some(panels::EDITOR);
        if ui.button(if editor_max { menus::bar::RESTORE_EDITOR.label() } else { menus::bar::MAXIMIZE_EDITOR.label() }).clicked() {
            self.layout.toggle_maximize(panels::EDITOR);
            ui.close();
        }
    }

    /// Renders Levels, Meter Input, Mic Check, stats, Workspace, and Reset Panels.
    pub(in crate::app) fn top_menu_window_lower(&mut self, ui: &mut egui::Ui) {
        let mut levels = self.meters.show_levels;
        if ui.menu_checkbox(&mut levels, menus::bar::LEVELS.label()).changed() {
            self.set_show_levels(levels);
        }
        let mut on = self.meter_input;
        if ui
            .menu_checkbox(&mut on, menus::bar::METER_INPUT.label())
            .on_hover_text("Show the input device's level in the Levels panel while nothing plays. Nothing is recorded.")
            .changed()
        {
            self.set_meter_input(on);
        }
        if ui.button(menus::bar::MIC_CHECK.label()).clicked() {
            self.mic_dialog.get_or_insert(MicDialog { secs: 5.0, result: None });
            ui.close();
        }
        ui.menu_checkbox(&mut self.meters.show_stats, menus::bar::AMPLITUDE_STATS.label());
        ui.add_enabled_ui(self.editor.is_some(), |ui| ui.menu_checkbox(&mut self.stats.show, menus::bar::SAMPLE_STATS.label()));
        ui.separator();
        menu_scroll::submenu(ui, menus::bar::WORKSPACE.label(), |ui| self.workspace_menu(ui));
        if ui.button(menus::bar::RESET_PANELS.label()).clicked() {
            self.layout = Layout::default();
            self.save_panels();
            ui.close();
        }
    }

    /// Renders the Video top-level menu when offered by the build.
    pub(in crate::app) fn top_menu_video(&mut self, ui: &mut egui::Ui) {
        if menus::bar::VIDEO.offered_in(v1::RELEASE) {
            crate::menu_keys::bar_menu(ui, menus::bar::VIDEO.label(), |ui| {
                if ui.add_enabled(self.editor.is_some(), egui::Button::new(menus::bar::ATTACH_VIDEO.label())).clicked() {
                    self.pick_video(ui.ctx());
                }
                if ui.add_enabled(self.video.is_some(), egui::Button::new(menus::bar::DETACH_VIDEO.label())).clicked() {
                    self.drop_video();
                }
                ui.menu_checkbox(&mut self.show_video, menus::bar::VIDEO_PANEL.label());
            });
        }
    }

    /// Renders the Help top-level menu.
    pub(in crate::app) fn top_menu_help(&mut self, ui: &mut egui::Ui) {
        crate::menu_keys::bar_menu(ui, menus::bar::HELP.label(), |ui| {
            if ui.button(menus::bar::KEYBOARD_SHORTCUTS.label()).clicked() {
                self.show_shortcuts = true;
                ui.close();
            }
            if ui.button(menus::bar::ABOUT.label()).clicked() {
                self.show_about = true;
            }
        });
    }
}
