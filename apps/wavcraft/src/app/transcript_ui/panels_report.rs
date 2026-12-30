//! Markers, playlist, and properties panels, history clear prompt, and report formatting.

use crate::app::*;

impl WaveApp {
    /// Helper method `markers_panel` on `WaveApp`.
    pub(in crate::app) fn markers_panel(&mut self, ui: &mut egui::Ui) {
        let Some(editor) = self.editor.as_mut() else {
            ui.heading("Markers");
            ui.label("No file open.");
            return;
        };
        self.markers_ui.add_keys = self.keymap.menu_text(Command::Action(ActionId::MarkerAdd), cfg!(target_os = "macos"));
        let out = self.markers_ui.panel(ui, editor, &mut self.settings);
        if out.add {
            let r = self.run_action(ActionId::MarkerAdd, ui.ctx()).map(|_| ());
            self.report(r);
        }
        if let Some(span) = out.select {
            self.go_to_marker_span(span);
        }
        if out.columns_changed
            && let Some(path) = &self.settings_path
            && let Err(e) = self.settings.save(path)
        {
            log::warn!(target: "wavcraft", "could not save the settings: {e}");
        }
    }

    /// Helper method `playlist_panel` on `WaveApp`.
    pub(in crate::app) fn playlist_panel(&mut self, ui: &mut egui::Ui) {
        let Some(editor) = self.editor.as_ref() else { return };
        let doc = editor.history.current();
        let (markers, rate) = (doc.markers().clone(), doc.sample_rate());
        let out = self.playlist_ui.panel(ui, &markers, rate);
        if out.stop {
            self.playlist_ui.cancel();
            self.halt_play();
        }
        if out.play
            && let Err(e) = self.play_playlist()
        {
            self.notice = Some(e);
        }
    }

    /// Window › Properties (a registry panel: docked on the right by default, floats, hides from
    /// the Window menu like the others): the open file's path, format, rate, channels, depth,
    /// duration, size.
    pub(in crate::app) fn properties_panel(&mut self, ui: &mut egui::Ui) {
        let rows = self.doc.as_ref().map(Document::properties);
        match &rows {
            Some(rows) => {
                // The rows scroll, so a long path never pushes the dock's tabs out of the window.
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    egui::Grid::new("properties").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                        for (label, value) in rows {
                            ui.label(*label);
                            ui.add(egui::Label::new(value).wrap().selectable(true));
                            ui.end_row();
                        }
                    });
                });
            }
            None => {
                ui.label("No file is open.");
            }
        }
    }

    /// Helper method `clear_history_prompt` on `WaveApp`.
    pub(in crate::app) fn clear_history_prompt(&mut self, ctx: &egui::Context) {
        if !self.confirm_clear_history {
            return;
        }
        let mut choice = None;
        let cancelled = Dialog::new(tr("dialog.clear_history")).cancelable(ctx, |ui| {
            ui.label(tr("dialog.clear_history.body"));
            choice = Buttons::default().confirm(tr("button.clear")).cancel(tr("button.cancel")).answer(ui);
        });
        if cancelled {
            choice = Some(false);
        }
        match choice {
            Some(true) => {
                let idle = self.running.is_none();
                if let Some(e) = self.editor.as_mut().filter(|_| idle) {
                    e.history.clear();
                }
                self.confirm_clear_history = false;
            }
            Some(false) => self.confirm_clear_history = false,
            None => {}
        }
    }

    /// Show a failure from a menu or click (a control request gets it as its answer instead).
    pub(in crate::app) fn report(&mut self, r: Result<(), String>) {
        if let Err(e) = r {
            self.error = Some(e);
        }
    }
}
