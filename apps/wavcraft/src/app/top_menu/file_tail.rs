//! File menu import, export, session, script, recording, settings, and quit items.

use crate::app::*;

impl WaveApp {
    /// Renders the lower half of the File menu (Import through Quit).
    pub(in crate::app) fn top_menu_file_tail(&mut self, ui: &mut egui::Ui, has_doc: bool, busy: bool) {
        ui.separator();
        ui.menu_button(menus::bar::IMPORT.label(), |ui| {
            if ui.button(menus::bar::IMPORT_FILE.label()).on_hover_text("Add files to the Files panel without opening them").clicked() {
                self.pick_import();
                ui.close();
            }
            if ui.button(menus::bar::RAW_DATA.label()).on_hover_text("Open a file with no header: say its rate, channels and sample format").clicked()
            {
                if let Some(path) = rfd::FileDialog::new().pick_file() {
                    self.raw_import = Some(RawDialog::new(path));
                }
                ui.close();
            }
        });
        ui.menu_button(menus::bar::EXPORT.label(), |ui| {
            if ui.add_enabled(has_doc, egui::Button::new(menus::bar::IMPORT_FILE.label())).clicked()
                && let Err(e) = self.save_copy(ui.ctx(), false, None)
            {
                self.error = Some(e);
            }
        });
        if menus::bar::NEW_SESSION.offered_in(v1::RELEASE) {
            ui.separator();
            let has_session = self.mtv.mt.is_some();
            if ui.add_enabled(has_session, egui::Button::new(menus::bar::SAVE_SESSION.label())).clicked() {
                self.mtv.save_session_dialog(false);
                ui.close();
            }
            if ui.add_enabled(has_session, egui::Button::new(menus::bar::SAVE_SESSION_AS.label())).clicked() {
                self.mtv.save_session_dialog(true);
                ui.close();
            }
            if ui.button(menus::bar::OPEN_SESSION.label()).clicked() {
                if let Some(p) = MtView::pick_session_file() {
                    self.open_multitrack_session(&p);
                }
                ui.close();
            }
        }
        ui.separator();
        if ui.add_enabled(self.editor.is_some() && !busy, egui::Button::new(menus::bar::RUN_SCRIPT.label())).clicked() {
            ui.close();
            self.pick_run_script(ui.ctx());
        }
        if menus::bar::BATCH.offered_in(v1::RELEASE) && ui.button(menus::bar::BATCH.label()).clicked() {
            self.batch.open = true;
        }
        ui.separator();
        let idle = !self.rec.is_active() && self.opening.is_none() && self.saving.is_none();
        if ui.add_enabled(idle, egui::Button::new(menus::bar::NEW_RECORDING.label())).clicked() {
            self.rec.dialog = Some(self.rec.start_format(self.rec.device_channels()));
        }
        if ui.add_enabled(idle, egui::Button::new(menus::bar::RECORD_NOW.label()).shortcut_text("Shift+Space")).clicked() {
            let _ = self.quick_record();
        }
        ui.separator();
        let now = tr_args("file.session_folder_tip", &[&self.sessions.path.display().to_string()]);
        if ui.button(menus::bar::SESSION_FOLDER.label()).on_hover_text(&now).clicked() {
            self.pick_session_folder();
        }
        if ui.button(menus::bar::DEFAULT_SESSION_FOLDER.label()).on_hover_text(default_sessions_root().display().to_string()).clicked() {
            self.set_session_folder(None);
        }
        ui.separator();
        if ui.button(menus::bar::EXPORT_SETTINGS.label()).on_hover_text("Settings, shortcut changes and workspaces in one file").clicked()
            && let Some(path) = rfd::FileDialog::new().set_file_name("wavcraft-settings.wavset").save_file()
            && let Err(e) = self.export_settings(&path)
        {
            self.error = Some(e);
        }
        if ui.button(menus::bar::IMPORT_SETTINGS.label()).on_hover_text("The file is checked whole before anything is replaced").clicked()
            && let Some(path) = rfd::FileDialog::new().add_filter("WavCraft settings", &["wavset"]).pick_file()
        {
            let _ = self.import_settings(&path);
        }
        if ui.button(menus::bar::RESTORE_DEFAULTS.label()).clicked() {
            self.confirm_reset_prefs = true;
        }
        ui.separator();
        if ui.button(menus::bar::QUIT.label()).clicked() {
            ui.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
