//! Menu and toolbar enablement, execution, menu row drawing, and toolbar rendering.

use crate::app::*;

impl WaveApp {
    /// Whether a menu or toolbar entry can be used now (the same test the Edit and View menus use).
    pub(in crate::app) fn item_enabled(&self, item: &Item) -> bool {
        let idle = self.saving.is_none() && self.running.is_none();
        match item.cmd {
            Cmd::Action(id) => {
                idle && (self.editor.as_ref().is_some_and(|e| e.enabled(id, &self.selection_range()))
                    || actions::snap_flag_value(&self.settings.snap, id).is_some())
            }
            Cmd::Open => idle,
            Cmd::Save | Cmd::PlayStop => idle && self.editor.is_some(),
            Cmd::Tool(_) => true,
        }
    }

    /// Run a menu or toolbar entry. `scripted`: from the control channel, where a file dialog
    /// can't be answered. Returns whether the document changed.
    pub(in crate::app) fn run_item(&mut self, item: Item, ctx: &egui::Context, scripted: bool) -> Result<bool, String> {
        if !self.item_enabled(&item) {
            return Err(format!("{} is not available now", item.label));
        }
        match item.cmd {
            Cmd::Action(id) => self.run_action(id, ctx),
            Cmd::Open if scripted => Err("Open asks for a file in a dialog: use OPEN <path>".to_string()),
            Cmd::Open => {
                self.pick_file(ctx);
                Ok(false)
            }
            Cmd::Save => self.save(ctx, false, None, false).map(|()| false),
            Cmd::PlayStop => {
                self.toggle_play();
                Ok(false)
            }
            Cmd::Tool(t) => {
                self.tool = t;
                Ok(false)
            }
        }
    }

    /// Draw entries as menu rows (enabled state and the keys from the keymap); returns the chosen one.
    pub(in crate::app) fn menu_rows(&self, ui: &mut egui::Ui, entries: &[Entry]) -> Option<Item> {
        let mac = cfg!(target_os = "macos");
        let mut chosen = None;
        for e in entries {
            // The ruler's snap block uses the same tick items as Edit and View.
            if let Entry::Item(Item { cmd: Cmd::Action(id), .. }) = e
                && actions::snap_flag_value(&self.settings.snap, *id).is_some()
            {
                if *id == ActionId::SnapToggle
                    && let Some(id) = snap_items(ui, &self.settings.snap, &self.keymap)
                {
                    chosen = entries.iter().find_map(|entry| match entry {
                        Entry::Item(item) if item.cmd == Cmd::Action(id) => Some(*item),
                        _ => None,
                    });
                    ui.close();
                }
                continue;
            }
            match e {
                Entry::Sep => {
                    ui.separator();
                }
                Entry::Item(item) => {
                    let label = match item.cmd {
                        Cmd::Action(id) => self.editor.as_ref().map_or_else(|| item.label.to_string(), |ed| ed.label(id)),
                        _ => item.label.to_string(),
                    };
                    let keys = match item.cmd {
                        Cmd::Action(id) => self.keymap.menu_text(Command::Action(id), mac),
                        _ => String::new(),
                    };
                    if ui.add_enabled(self.item_enabled(item), egui::Button::new(label).shortcut_text(keys)).clicked() {
                        chosen = Some(*item);
                        ui.close();
                    }
                }
            }
        }
        chosen
    }

    /// The toolbar under the menu bar: the common commands. Its tool entries are drawn by the
    /// tools bar below it (they stay in the table for `TOOLBAR run`).
    pub(in crate::app) fn toolbar(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        self.toolbar_rows(ui, |app, ui| {
            let shown = app.editor.is_some() && app.panels.is_shown("spectral");
            let mac = cfg!(target_os = "macos");
            for e in menus::toolbar_buttons(app.face == settings::Face::Podcast) {
                match e {
                    Entry::Sep => {
                        ui.separator();
                    }
                    Entry::Item(item) => {
                        let on = Self::toolbar_item_on(&item, app.player.is_playing(), app.settings.snap.enabled, shown);
                        let b = egui::Button::new(menus::glyph(&item)).selected(on);
                        // The hover text names the key too, as the menus do.
                        let tip = item.command().map_or_else(|| item.label.to_string(), |c| app.keymap.tooltip(c, item.label, mac));
                        if ui.add_enabled(app.item_enabled(&item), b).on_hover_text(tip).clicked() {
                            chosen = Some(item);
                        }
                    }
                }
            }
        });
        if let Some(item) = chosen
            && let Err(e) = self.run_item(item, ui.ctx(), false)
        {
            self.notice = Some(e);
        }
    }

    /// Whether a toolbar button represents a currently active state.
    pub(in crate::app) fn toolbar_item_on(item: &Item, playing: bool, snap_on: bool, spectral_shown: bool) -> bool {
        (item.cmd == Cmd::PlayStop && playing)
            || (item.name == "view.snap.toggle" && snap_on)
            || (item.name == "view.spectral.toggle" && spectral_shown)
    }
}
