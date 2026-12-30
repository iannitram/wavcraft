//! Status bar background-job progress, error, and notice branches.

use crate::app::*;

impl WaveApp {
    /// Renders remaining status-bar job, error, notice, or document field sections.
    pub(in crate::app) fn frame_status_rest(
        &mut self,
        ui: &mut egui::Ui,
        free: Option<Option<u64>>,
        fields: wavcraft_core::statusbar::StatusFields,
        convert: &mut bool,
    ) {
        if self.transcript_run.running() {
            ui.spinner();
            let progress = self.transcript_run.progress();
            ui.label(format!("Transcribe… {:.0}%", progress * 100.0));
            ui.add(egui::ProgressBar::new(progress).desired_width(theme::metrics().progress_width));
            if ui.button("Cancel").clicked() {
                self.transcript_run.cancel();
            }
        } else if self.check_run.running() {
            ui.spinner();
            let progress = self.check_run.progress();
            ui.label(format!("Run Episode Check… {:.0}%", progress * 100.0));
            ui.add(egui::ProgressBar::new(progress).desired_width(theme::metrics().progress_width));
            if ui.button("Cancel").clicked() {
                self.check_run.cancel();
            }
        } else if self.check_run.stale_for(self.doc_id, self.editor.as_ref().map(|e| e.history.current())) {
            ui.label("Episode Check report is stale; run it again");
        } else if let Some(e) = self.transcript_run.error().or_else(|| self.check_run.error()) {
            ui.colored_label(theme::pal().cursor, e);
        } else if let Some(i) = &self.inserting {
            ui.spinner();
            ui.label(format!("Inserting {}… {}%", i.path.display(), i.progress.load(Ordering::Relaxed) / 10));
            status_bits::job_progress(ui, u64::from(i.progress.load(Ordering::Relaxed)));
        } else if let Some(s) = &self.saving {
            ui.spinner();
            ui.label(tr_args("status.saving", &[&s.path.display().to_string(), &(s.progress.load(Ordering::Relaxed) / 10).to_string()]));
            status_bits::job_progress(ui, u64::from(s.progress.load(Ordering::Relaxed)));
            if let Some(cancel) = &s.cancel
                && ui.button("Cancel").on_hover_text("Stop saving: the file on disk stays as it was").clicked()
            {
                cancel.store(true, Ordering::Relaxed);
            }
        } else if let Some(b) = &self.batch_write {
            ui.spinner();
            ui.label(format!("{}… {}%", b.what, b.progress.load(Ordering::Relaxed) / 10));
            status_bits::job_progress(ui, u64::from(b.progress.load(Ordering::Relaxed)));
        } else if let Some(a) = &self.appending {
            ui.spinner();
            ui.label(format!("Open Append: {} file(s)… {}%", a.paths, a.progress.load(Ordering::Relaxed) / 10));
            status_bits::job_progress(ui, u64::from(a.progress.load(Ordering::Relaxed)));
            if ui.button("Cancel").clicked() {
                a.cancel.store(true, Ordering::Relaxed);
            }
        } else if let Some(m) = &self.making {
            ui.spinner();
            ui.label(format!("{}… {}%", m.what, m.progress.load(Ordering::Relaxed) / 10));
            status_bits::job_progress(ui, u64::from(m.progress.load(Ordering::Relaxed)));
        } else if self.rebuilding.is_some() {
            ui.spinner();
            ui.label(tr("status.updating"));
        } else if let Some(e) = &self.error {
            status_bits::error_line(ui, e, self.error_short.as_ref());
        } else if let Some(n) = &self.notice {
            ui.label(n);
        } else {
            self.frame_status_doc(ui, free, fields, convert);
        }
    }
}
