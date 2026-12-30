//! Favorites menu, recent files menu, language switching, and dynamic action labels.

use crate::app::*;

impl WaveApp {
    /// The Favorites menu: the favorite effects (`menus::FAVORITES`), each drawn with "…". A click
    /// opens the effect dialog for any `ActionId::Effect`, starting from the settings it last ran
    /// with; any other action runs at once.
    pub(in crate::app) fn favorites_menu(&mut self, ui: &mut egui::Ui) {
        let sel = self.selection_range();
        let mut chosen = None;
        for f in menus::FAVORITES {
            let Some(a) = menus::favorite_action(f) else { continue };
            let enabled = self.editor.as_ref().is_some_and(|e| e.enabled(a.id, &sel)) && self.saving.is_none() && self.running.is_none();
            if ui.add_enabled(enabled, egui::Button::new(format!("{}…", f.label))).clicked() {
                chosen = Some(a.id);
            }
        }
        if let Some(id) = chosen {
            if let ActionId::Effect(i) = id {
                self.open_effect_dialog(i);
                ui.close();
            } else {
                let _ = self.run_action(id, ui.ctx());
            }
        }
    }

    /// File › Open Recent: the last files opened, a missing one greyed (clicking it takes it
    /// off the list and says so), and Clear Recent.
    pub(in crate::app) fn recent_menu(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        if self.recent.paths().is_empty() {
            ui.add_enabled(false, egui::Button::new(menus::bar::RECENT_NONE.label()));
        }
        for (i, p) in self.recent.paths().iter().enumerate() {
            let text = egui::RichText::new(path_name(p));
            let missing = !p.is_file();
            let hover = if missing { format!("{} (missing)", p.display()) } else { p.display().to_string() };
            if ui.button(if missing { text.weak() } else { text }).on_hover_text(hover).clicked() {
                chosen = Some(i);
                ui.close();
            }
        }
        ui.separator();
        if ui.add_enabled(!self.recent.paths().is_empty(), egui::Button::new(menus::bar::CLEAR_RECENT.label())).clicked() {
            self.recent.clear();
            self.save_recent();
            ui.close();
        }
        if let Some(i) = chosen
            && let Err(e) = self.open_recent(i)
        {
            self.error = Some(e);
        }
    }

    /// Switch the interface language and keep it in the settings file.
    pub(in crate::app) fn set_language(&mut self, code: &str) {
        if !i18n::set_language(code) {
            return;
        }
        self.settings.language = (code != i18n::ENGLISH).then(|| code.to_string());
        match &self.settings_path {
            Some(file) => {
                if let Err(e) = self.settings.save(file) {
                    log::warn!(target: "wavcraft", "could not save the language to {}: {e}", file.display());
                }
            }
            None => log::warn!(target: "wavcraft", "this system has no settings folder, so the language lasts until WavCraft closes"),
        }
    }

    /// An Edit-menu item's text in the current language: the table's text, or the step-naming
    /// forms ("Undo Cut", "Repeat Paste", "Both Channels") built from translated parts. The
    /// history step's own name stays as the history gives it.
    pub(in crate::app) fn action_text(e: &actions::Editor, a: &actions::Action) -> String {
        let plain = tr(&format!("action.{}", a.name));
        let label = e.label(a.id);
        if label == a.menu {
            return plain;
        }
        if label == "Both Channels" {
            return tr("action.both_channels");
        }
        if label == "Repeat Insert Silence" {
            return tr("action.repeat_insert_silence");
        }
        if let Some(step) = label.strip_prefix("Undo ") {
            return tr_args("action.undo_step", &[step]);
        }
        if let Some(step) = label.strip_prefix("Redo ") {
            return tr_args("action.redo_step", &[step]);
        }
        if let Some(menu) = label.strip_prefix("Repeat ")
            && let Some(done) = TABLE.iter().find(|t| t.menu == menu)
        {
            return tr_args("action.repeat_step", &[&tr(&format!("action.{}", done.name))]);
        }
        label
    }
}
