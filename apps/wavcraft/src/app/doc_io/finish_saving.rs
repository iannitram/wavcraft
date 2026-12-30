//! Completing a background save task and updating document state.

use crate::app::*;

impl WaveApp {
    /// Update open or parked document state after a background primary-document save succeeds.
    pub(in crate::app) fn finish_saving_ok(&mut self, ctx: &egui::Context, saving: Saving, label: &str) {
        let Saving { path, state, ty, dither, format, then_close, doc_id, .. } = saving;
        if let Some(t) = state.transcript()
            && let Err(e) = wavcraft_core::transcript::save_beside(&path, t)
        {
            log::warn!(target: "wavcraft", "the transcript beside {} was not written: {e}", path.display());
        }
        // An MP3 or Ogg Vorbis file has no sample type to keep.
        let kept = format.has_sample_type().then(|| KeptType::new(ty, state.source(), dither));
        if doc_id != self.doc_id {
            // Another file was opened while this one was being saved: the file on disk is
            // written, but the open document is not the one saved, so its path, saved mark and
            // close request stay as they are.
            if let Some(slot) = self.docs.parked_mut().iter_mut().find(|s| s.doc_id == doc_id) {
                let tempo = slot.tempo;
                let closes = closes_after_save(slot.editor.as_ref().map(|e| e.history.current()), &state);
                slot.saved = Some(state);
                slot.doc_path = path.clone();
                slot.kept_type = kept;
                if let Some(e) = &slot.editor {
                    self.recovery.refile(&e.history, &path, kept);
                }
                if let Some(doc) = slot.doc.as_mut() {
                    doc.path = path.clone();
                }
                self.notice = Some(format!("Saved {} ({} {})", path.display(), ty.describe(), label));
                if tempo != Tempo::default() {
                    self.keep_tempo(&path, tempo);
                }
                // The close's Save of a document that was asked about where it is.
                if then_close && closes && self.quit_saved_beside(doc_id) {
                    self.close_again(ctx);
                }
            } else {
                log::info!(target: "wavcraft", "a save of a closed file finished: {}", path.display());
                self.notice = Some(format!("Saved {} ({} {}), a file closed meanwhile", path.display(), ty.describe(), label));
            }
        } else {
            // An edit confirmed while the save ran (say, in the Insert Silence dialog) is not in
            // the file: the document stays open and unsaved rather than closing and losing it.
            let closes = closes_after_save(self.editor.as_ref().map(|e| e.history.current()), &state);
            self.saved = Some(state);
            self.doc_path = path.clone();
            self.kept_type = kept;
            // The tempo follows the document to its new path; it is written only when there is one to keep.
            if self.tempo != Tempo::default() || self.settings.tempos.contains_key(path.to_string_lossy().as_ref()) {
                self.set_tempo(self.tempo);
            }
            if let Some(doc) = self.doc.as_mut() {
                doc.path = path.clone();
            }
            self.error = None;
            self.notice = Some(format!("Saved {} ({} {})", path.display(), ty.describe(), label));
            if then_close && !closes {
                self.closing_doc = false;
                self.close_all = false;
                self.notice = Some(format!(
                    "Saved {} ({} {}), but a change made while saving is not in the file: the document stays open and unsaved",
                    path.display(),
                    ty.describe(),
                    label
                ));
            } else if then_close
                && self.closing_doc
                && let Some(why) = self.close_blocked()
            {
                self.closing_doc = false;
                self.close_all = false;
                self.error = Some(why);
            } else if then_close && std::mem::take(&mut self.closing_doc) {
                self.remove_current();
            } else if then_close {
                // Not allow_close: another document may still have unsaved changes.
                self.close_again(ctx);
            }
        }
    }
}
