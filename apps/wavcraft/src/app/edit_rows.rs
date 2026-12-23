//! The rows of one Edit submenu (clipboards, zero crossings, markers), from the action table.

use wavcraft_core::actions::{ActionId, TABLE};
use wavcraft_core::i18n::tr;
use wavcraft_core::shortcuts::Command;

use super::WaveApp;

impl WaveApp {
    /// One row per action whose name starts with `prefix`, with its key.
    pub(super) fn edit_group_rows(&self, ui: &mut egui::Ui, prefix: &str, chosen: &mut Option<ActionId>) {
        let (sel, mac) = (self.selection_range(), cfg!(target_os = "macos"));
        // Markers can be added while a job runs; the other groups wait for it.
        let busy = self.saving.is_some() || (self.running.is_some() && prefix != "marker.");
        for a in TABLE.iter().filter(|a| a.name.starts_with(prefix)) {
            let editor = self.editor.as_ref();
            let enabled = !busy && editor.is_some_and(|e| e.enabled(a.id, &sel));
            let label = editor.map_or_else(|| tr(&format!("action.{}", a.name)), |e| Self::action_text(e, a));
            let keys = self.keymap.menu_text(Command::Action(a.id), mac);
            if ui.add_enabled(enabled, egui::Button::new(label).shortcut_text(keys)).clicked() {
                *chosen = Some(a.id);
                ui.close();
            }
        }
    }
}
