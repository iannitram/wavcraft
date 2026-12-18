//! File › New Recording… dialog UI.

mod format;
mod target;

use egui::vec2;
use wavcraft_core::record::RecFormat;

use super::Recording;
use super::args::record_dir;

impl Recording {
    /// The new-recording dialog. Returns the format when Start is clicked.
    pub fn dialog(&mut self, ctx: &egui::Context, doc_open: bool) -> Option<RecFormat> {
        let folder = self.recordings_folder.clone();
        let fmt = self.dialog.as_mut()?;
        let (mode, target) = (&mut self.dialog_mode, &mut self.dialog_target);
        if !doc_open {
            *mode = None;
        }
        let mut choice = None;
        egui::Window::new("New Recording").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            egui::Grid::new("rec-format").num_columns(2).show(ui, |ui| {
                format::format_rows(ui, fmt);
                if doc_open {
                    target::target_rows(ui, mode, target);
                }
            });
            if mode.is_some() {
                ui.label("The sample rate and channels follow the file; the take is saved first, then brought in as one undo step.");
            }
            ui.label(match record_dir(folder.as_deref()) {
                Ok(d) => format!("The take is saved in {}", d.display()),
                Err(e) => e,
            });
            ui.horizontal(|ui| {
                if ui.button("Record").clicked() {
                    choice = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    choice = Some(false);
                }
            });
        });
        match choice {
            Some(true) => self.dialog.take(),
            Some(false) => {
                self.dialog = None;
                None
            }
            None => None,
        }
    }
}
