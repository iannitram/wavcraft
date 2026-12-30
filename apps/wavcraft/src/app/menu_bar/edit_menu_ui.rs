//! Top-level Edit menu action rows and delegation to submenu tail.

use crate::app::*;

impl WaveApp {
    /// The Edit menu, built from the action table: labels that name the step, Audition's keys.
    pub(in crate::app) fn edit_menu(&mut self, ui: &mut egui::Ui) {
        let sel = self.selection_range();
        let mac = cfg!(target_os = "macos");
        let mut chosen = None;
        // The Select, Enable Channels, clipboard, zero-crossing and marker groups are submenus.
        let grouped = |id: ActionId| {
            matches!(
                id,
                ActionId::SelectAll
                    | ActionId::DeselectAll
                    | ActionId::ClearTimeSelection
                    | ActionId::LeftChannel
                    | ActionId::RightChannel
                    | ActionId::BothChannels
            )
        };
        for a in TABLE.iter().filter(|a| a.name.starts_with("edit.") && !grouped(a.id)) {
            if matches!(a.id, ActionId::Cut | ActionId::Clipboard1 | ActionId::Delete | ActionId::Crop | ActionId::ZeroInward | ActionId::SetIn) {
                ui.separator();
            }
            if a.name.starts_with("edit.clipboard.") {
                if a.id == ActionId::Clipboard1 {
                    ui.menu_button(menus::bar::CLIPBOARD.label(), |ui| self.edit_group_rows(ui, "edit.clipboard.", &mut chosen));
                }
                continue;
            }
            if a.name.starts_with("edit.zeroCrossings.") {
                if a.id == ActionId::ZeroInward {
                    ui.menu_button(menus::bar::ZERO_CROSSINGS.label(), |ui| self.edit_group_rows(ui, "edit.zeroCrossings.", &mut chosen));
                }
                continue;
            }
            let (enabled, label) =
                self.editor.as_ref().map_or((false, tr(&format!("action.{}", a.name))), |e| (e.enabled(a.id, &sel), Self::action_text(e, a)));
            let enabled = enabled && self.saving.is_none() && self.running.is_none();
            let keys = self.keymap.menu_text(Command::Action(a.id), mac);
            let tip = self.keymap.tooltip(Command::Action(a.id), &label, mac);
            if ui.add_enabled(enabled, egui::Button::new(label).shortcut_text(keys)).on_hover_text(tip).clicked() {
                chosen = Some(a.id);
            }
        }
        self.edit_menu_tail(ui, &sel, mac, chosen);
    }
}
