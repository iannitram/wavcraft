//! Workspace menu and workspace deletion prompt.

use crate::app::*;

impl WaveApp {
    /// Window › Workspace: switch, save as new, reset to the saved layout, delete.
    pub(in crate::app) fn workspace_menu(&mut self, ui: &mut egui::Ui) {
        let current = self.workspaces.current().to_string();
        let modified = self.workspaces.is_modified(&self.snapshot());
        let mut result: Result<(), String> = Ok(());
        let mut done = false;
        for (i, name) in self.workspaces.names().into_iter().enumerate() {
            let label = if name == current && modified { tr_args("menu.workspace_changed", &[&name]) } else { name.clone() };
            // f96: the first nine show their Alt+Shift+n key, in the column the other rows use.
            let keys = u8::try_from(i + 1).ok().filter(|n| *n <= 9).map(|n| self.keymap.menu_text(Command::Workspace(n), cfg!(target_os = "macos")));
            let atoms = (label, egui::Atom::grow(), egui::RichText::new(keys.unwrap_or_default()).weak());
            if ui.menu_radio(name == current, atoms).clicked() && name != current {
                result = self.workspace_command(&format!("switch {name}"));
                done = true;
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.workspace_name)
                    .hint_text(menus::bar::WORKSPACE_NAME.label())
                    .desired_width(theme::metrics().text_field_standard_width),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button(menus::bar::SAVE_WORKSPACE.label()).clicked() || enter) && !self.workspace_name.trim().is_empty() {
                result = self.workspace_command(&format!("save {}", self.workspace_name));
                if result.is_ok() {
                    self.workspace_name.clear();
                }
                done = true;
            }
        });
        if ui.add_enabled(modified, egui::Button::new(menus::bar::RESET_WORKSPACE.label())).clicked() {
            result = self.workspace_command(&format!("reset {current}"));
            done = true;
        }
        menu_scroll::submenu(ui, menus::bar::DELETE_WORKSPACE.label(), |ui| {
            let others: Vec<String> = self.workspaces.names().into_iter().filter(|n| *n != current && !workspaces::is_builtin(n)).collect();
            if others.is_empty() {
                ui.add_enabled(false, egui::Label::new(menus::bar::NO_WORKSPACES.label()));
            }
            for name in others {
                if ui.button(&name).clicked() {
                    self.pending_delete = Some(Doomed::Workspace(name));
                    done = true;
                    ui.close();
                }
            }
        });
        if let Err(e) = result {
            self.error = Some(e);
        }
        if done {
            ui.close();
        }
    }

    /// Escape answers a delete question before anything else sees it: it does not also drop a
    /// spectral selection or close a menu.
    pub(in crate::app) fn delete_escape(&mut self, ctx: &egui::Context) {
        if self.pending_delete.is_some() && !ctx.text_edit_focused() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            self.pending_delete = None;
        }
    }

    /// Ask before the saved rack or workspace last named by a Delete command goes. It is drawn
    /// from the window, so the question stays in sight whichever panel is shown.
    pub(in crate::app) fn delete_prompt(&mut self, ctx: &egui::Context) {
        if let Some(name) = self.rack.delete_asked.take() {
            self.pending_delete = Some(Doomed::Rack(name));
        }
        let (body, name) = match &self.pending_delete {
            Some(Doomed::Rack(name)) => ("dialog.delete_rack.body", name),
            Some(Doomed::Workspace(name)) => ("dialog.delete_workspace.body", name),
            None => return,
        };
        let Some(delete) = confirm_delete(ctx, body, name) else { return };
        match self.pending_delete.take().filter(|_| delete) {
            Some(Doomed::Rack(name)) => self.rack.delete_rack(&name),
            Some(Doomed::Workspace(name)) => {
                if let Err(e) = self.workspace_command(&format!("delete {name}")) {
                    self.error = Some(e);
                }
            }
            None => {}
        }
    }
}
