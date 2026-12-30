//! Edit menu Select, Channels, Snapping, Marker, Mix Paste, Shortcuts, and Preferences.

use crate::app::*;

impl WaveApp {
    /// Renders Edit menu submenus, Mix Paste, Transcribe, Shortcuts, and Preferences.
    pub(in crate::app) fn edit_menu_tail(&mut self, ui: &mut egui::Ui, sel: &Range<u64>, mac: bool, mut chosen: Option<ActionId>) {
        ui.separator();
        let enabled_for = |s: &Self, id: ActionId| s.saving.is_none() && s.running.is_none() && s.editor.as_ref().is_some_and(|e| e.enabled(id, sel));
        let item = |s: &Self, ui: &mut egui::Ui, id: ActionId, chosen: &mut Option<ActionId>| {
            let a = actions::action(id);
            let label = s.editor.as_ref().map_or_else(|| a.menu.to_string(), |e| e.label(id));
            let keys = s.keymap.menu_text(Command::Action(id), mac);
            let tip = s.keymap.tooltip(Command::Action(id), &label, mac);
            if ui.add_enabled(enabled_for(s, id), egui::Button::new(label).shortcut_text(keys)).on_hover_text(tip).clicked() {
                *chosen = Some(id);
                ui.close();
            }
        };
        ui.menu_button(menus::bar::SELECT.label(), |ui| {
            for id in [
                ActionId::SelectAll,
                ActionId::SelectCurrentView,
                ActionId::DeselectAll,
                ActionId::ClearTimeSelection,
                ActionId::SelectToStart,
                ActionId::SelectToEnd,
            ] {
                item(self, ui, id, &mut chosen);
            }
        });
        ui.menu_button(menus::bar::ENABLE_CHANNELS.label(), |ui| {
            for id in [ActionId::LeftChannel, ActionId::RightChannel, ActionId::BothChannels] {
                item(self, ui, id, &mut chosen);
            }
            ui.separator();
            let mut on = self.settings.context_channel_editing;
            if ui.menu_checkbox(&mut on, menus::bar::SELECT_CHANNEL.label()).changed() {
                self.settings.context_channel_editing = on;
                if let Err(e) = self.save_settings() {
                    log::warn!(target: "wavcraft", "{e}");
                }
            }
        });
        // Snapping (f09, f49): the same switches as View › Snapping and the ruler's menu.
        let mut snap_chosen = None;
        ui.menu_button(menus::bar::SNAPPING.label(), |ui| snap_chosen = snap_items(ui, &self.settings.snap, &self.keymap));
        if let Some(id) = snap_chosen {
            self.toggle_snap_menu(id);
        }
        ui.separator();
        ui.menu_button(menus::bar::MARKER.label(), |ui| self.edit_group_rows(ui, "marker.", &mut chosen));
        ui.separator();
        if menus::bar::MIX_PASTE.offered_in(v1::RELEASE)
            && ui.add_enabled(self.editor.is_some() && self.saving.is_none(), egui::Button::new(menus::bar::MIX_PASTE.label())).clicked()
        {
            self.mix_paste = Some(mixpaste::Dialog::new());
            ui.close();
        }
        if menus::bar::TRANSCRIBE.offered_in(v1::RELEASE) {
            let enabled = self.editor.as_ref().is_some_and(|e| e.enabled(ActionId::TranscriptRun, sel)) && self.saving.is_none();
            let keys = self.keymap.menu_text(Command::Action(ActionId::TranscriptRun), mac);
            if ui.add_enabled(enabled, egui::Button::new(menus::bar::TRANSCRIBE.label()).shortcut_text(keys)).clicked() {
                chosen = Some(ActionId::TranscriptRun);
            }
        }
        if chosen == Some(ActionId::ExportRanges) {
            let mut dialog = rfd::FileDialog::new().set_title("Export range markers to folder");
            if let Some(dir) = self.doc_path.parent().filter(|d| !d.as_os_str().is_empty()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(folder) = dialog.pick_folder()
                && let Err(e) = self.start_export_ranges(ui.ctx(), folder, DEFAULT_RANGE_PATTERN.to_string(), true)
            {
                self.error = Some(e);
            }
        } else if let Some(id) = chosen {
            let _ = self.run_action(id, ui.ctx());
        }
        ui.separator();
        if ui.button(menus::bar::EDIT_SHORTCUTS.label()).clicked() {
            self.shortcut_dialog = Some(ShortcutDialog::default());
        }
        // Edit › Preferences: a submenu of the pages, as in Audition; each opens the dialog there.
        let mut chosen = None;
        menu_scroll::submenu(ui, menus::bar::PREFERENCES.label().trim_end_matches('…'), |ui| {
            for (i, p) in offered::pref_pages(&PrefPage::MENU, v1::RELEASE).into_iter().enumerate() {
                let mut item = egui::Button::new(format!("{}…", p.title()));
                if p == PrefPage::General {
                    item = item.shortcut_text(if mac { "⌘," } else { "Ctrl+," });
                }
                if ui.add(item).clicked() {
                    chosen = Some(p);
                    ui.close();
                }
                if i == 0 {
                    ui.separator();
                }
            }
        });
        if let Some(p) = chosen {
            self.open_preferences_at(p);
        }
    }
}
