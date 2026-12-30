//! File menu open, append, new, close, save, sample type, and metadata items.

use crate::app::*;

impl WaveApp {
    /// Renders the upper half of the File menu (Open through Include Metadata).
    pub(in crate::app) fn top_menu_file_core(&mut self, ui: &mut egui::Ui) -> (bool, bool) {
        let mac = cfg!(target_os = "macos");
        let has_doc = self.editor.is_some() && self.saving.is_none();
        let busy = self.saving.is_some() || self.making.is_some() || self.save_all.is_some();
        let open = egui::Button::new(menus::bar::OPEN.label()).shortcut_text(self.keymap.menu_text(Command::Open, mac));
        if ui.add(open).clicked() {
            self.pick_file(ui.ctx());
        }
        ui.menu_button(menus::bar::OPEN_RECENT.label(), |ui| self.recent_menu(ui));
        ui.menu_button(menus::bar::OPEN_APPEND.label(), |ui| {
            let free = self.appending.is_none() && self.making.is_none() && self.saving.is_none();
            if ui.add_enabled(self.editor.is_some() && free, egui::Button::new(menus::bar::TO_CURRENT.label())).clicked() {
                ui.close();
                self.pick_append(false, ui.ctx());
            }
            if ui.add_enabled(free, egui::Button::new(menus::bar::TO_NEW.label())).clicked() {
                ui.close();
                self.pick_append(true, ui.ctx());
            }
        });
        ui.menu_button(menus::bar::NEW.label(), |ui| {
            if ui.button(menus::bar::AUDIO_FILE.label()).clicked() {
                self.new_audio = Some(NewAudio::default());
                ui.close();
            }
            if menus::bar::NEW_SESSION.offered_in(v1::RELEASE) && ui.button(menus::bar::NEW_SESSION.label()).clicked() {
                self.mtv.request_new_session();
                ui.close();
            }
        });
        ui.separator();
        if ui.add_enabled(has_doc, egui::Button::new(menus::bar::CLOSE.label()).shortcut_text(self.keymap.menu_text(Command::Close, mac))).clicked() {
            ui.close();
            if let Err(e) = self.close_doc() {
                self.error = Some(e);
            }
        }
        if ui.add_enabled(self.editor.is_some() && !busy, egui::Button::new(menus::bar::CLOSE_ALL.label())).clicked()
            && let Err(e) = self.close_all_docs(true)
        {
            self.error = Some(e);
        }
        ui.separator();
        let (save, save_as) = (self.keymap.menu_text(Command::Save, mac), self.keymap.menu_text(Command::SaveAs, mac));
        if ui.add_enabled(has_doc, egui::Button::new(menus::bar::SAVE.label()).shortcut_text(save)).clicked()
            && let Err(e) = self.save(ui.ctx(), false, None, false)
        {
            self.error = Some(e);
        }
        if ui.add_enabled(has_doc, egui::Button::new(menus::bar::SAVE_AS.label()).shortcut_text(save_as)).clicked() {
            self.open_export_dialog();
            ui.close();
        }
        let has_sel = has_doc && self.selection.start() < self.selection.end();
        if ui.add_enabled(has_sel, egui::Button::new(menus::bar::SAVE_SELECTION.label())).clicked()
            && let Err(e) = self.save_copy(ui.ctx(), true, None)
        {
            self.error = Some(e);
        }
        if ui.add_enabled(self.editor.is_some() && !busy, egui::Button::new(menus::bar::SAVE_ALL.label())).clicked()
            && let Err(e) = self.save_all_docs(true)
        {
            self.error = Some(e);
        }
        ui.menu_button(menus::bar::SAMPLE_TYPE.label(), |ui| {
            ui.menu_radio_value(&mut self.save_type, None, menus::bar::KEEP_SAMPLE_TYPE.label());
            for ty in [SampleType::Int16, SampleType::Int24, SampleType::Int32, SampleType::Float32] {
                ui.menu_radio_value(&mut self.save_type, Some(ty), ty.describe());
            }
            ui.label(menus::bar::FLAC_NOTE.label());
        });
        let mut meta = self.include_meta;
        if ui
            .add_enabled(has_doc, Edged(egui::Checkbox::new(&mut meta, menus::bar::INCLUDE_METADATA.label())))
            .on_hover_text("Applies to Save and Save As for this file (WAV); off writes only the audio")
            .changed()
        {
            self.set_include_meta(meta);
        }
        (has_doc, busy)
    }
}
