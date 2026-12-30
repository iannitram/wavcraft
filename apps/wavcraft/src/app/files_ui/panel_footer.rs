//! Files panel empty-list hint, footer action buttons, and post-frame action dispatch.

use crate::app::*;

impl WaveApp {
    /// Draw the empty-list hint and double-click area below the Files grid.
    pub(in crate::app) fn files_panel_empty_area(&self, ui: &mut egui::Ui, empty: bool, ev: &mut FilesPanelEvents) {
        if empty {
            ui.add_space(theme::metrics().space_m);
            ui.weak("Double-click here to import files…");
        }
        let fill_w = ui.available_width().max(theme::metrics().control_height);
        let fill_h = ui.available_height().max(theme::metrics().float_min_height);
        let empty_resp = ui.allocate_response(vec2(fill_w, fill_h), Sense::click()).on_hover_text("Double-click to import audio files");
        if empty_resp.double_clicked() {
            ev.import = true;
        }
    }

    /// Draw the Files panel footer buttons (Open, Import, Close, Reveal, Columns).
    pub(in crate::app) fn files_panel_footer(&mut self, ui: &mut egui::Ui, busy: bool, ev: &mut FilesPanelEvents) {
        ui.horizontal_wrapped(|ui| {
            ev.open |= ui.button("Open…").clicked();
            ev.import |= ui.button("Import…").on_hover_text("Add files to this list without opening them").clicked();
            ev.close |= ui.add_enabled(!busy && self.editor.is_some(), egui::Button::new("Close")).clicked();
            ev.reveal |= ui.add_enabled(self.editor.is_some(), egui::Button::new(reveal_label())).clicked();
            ui.menu_button("Columns", |ui| {
                let mut cols = self.files.columns.clone();
                for c in files::Col::ALL {
                    let mut on = cols.contains(&c);
                    if ui.add_enabled(!on || cols.len() > 1, Edged(egui::Checkbox::new(&mut on, c.menu_title()))).changed() {
                        if on {
                            cols.push(c);
                        } else {
                            cols.retain(|x| *x != c);
                        }
                    }
                }
                if cols != self.files.columns {
                    self.set_columns(cols);
                }
            });
        });
    }

    /// Apply queued Files panel interactions after drawing the table and footer.
    pub(in crate::app) fn files_panel_apply(&mut self, ctx: &egui::Context, ev: FilesPanelEvents) {
        if let Some(i) = ev.go
            && let Err(e) = self.activate_row(i)
        {
            self.error = Some(e);
        }
        if let Some(r) = ev.toggle {
            let on = !self.files.is_expanded(&r);
            let _ = self.files.set_expanded(&r, on);
        }
        if let Some((doc, ch)) = ev.pick_channel
            && let Err(e) = self.select_channel(doc, ch)
        {
            self.error = Some(e);
        }
        if let Some(i) = ev.unlist {
            let open = self.docs.len(self.editor.is_some());
            if i >= open && i - open < self.imports.len() {
                self.imports.remove(i - open);
            }
        }
        if ev.import {
            self.pick_import();
        }
        if ev.open {
            self.pick_file(ctx);
        }
        if ev.close
            && let Err(e) = self.close_doc()
        {
            self.error = Some(e);
        }
        if ev.reveal
            && let Err(e) = self.reveal_file(self.docs.current())
        {
            self.error = Some(e);
        }
        if let Some(path) = ev.insert_mt {
            self.mtv.show = true;
            self.workbench_center_tab = WorkbenchCenterTab::Editor;
            if let Err(e) = self.mtv.insert_files_on_tracks(&[path]) {
                self.error = Some(e);
            }
        }
    }
}
