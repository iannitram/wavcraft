//! File › New Recording… dialog UI.

mod format;
mod target;

use wavcraft_core::i18n::{tr, tr_args};
use wavcraft_core::record::RecFormat;

use super::Recording;
use super::args::record_dir;
use crate::dialog::{Buttons, Dialog, elide_middle};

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
        let cancelled = Dialog::new("New Recording").cancelable(ctx, |ui| {
            egui::Grid::new("rec-format").num_columns(2).show(ui, |ui| {
                format::format_rows(ui, fmt);
                if doc_open {
                    target::target_rows(ui, mode, target);
                }
            });
            if mode.is_some() {
                ui.label("The sample rate and channels follow the file; the take is saved first, then brought in as one undo step.");
            }
            match record_dir(folder.as_deref()) {
                Ok(d) => {
                    let whole = d.display().to_string();
                    let short = elide_middle(ui, egui::TextStyle::Body, &whole);
                    ui.label(tr_args("recording.saved_in", &[&short])).on_hover_text(whole);
                }
                Err(e) => {
                    ui.label(e);
                }
            }
            choice = Buttons::default().confirm(tr("button.record")).cancel(tr("button.cancel")).answer(ui);
        });
        if cancelled {
            choice = Some(false);
        }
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
