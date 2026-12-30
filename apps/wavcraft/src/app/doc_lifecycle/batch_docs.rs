//! Document indexing, unsaved counts, and Close All / Save All queues.

use crate::app::*;

impl WaveApp {
    /// The `doc_id` and unsaved mark of open document `i`.
    pub(in crate::app) fn doc_id_at(&self, i: usize) -> Option<(u64, bool)> {
        match self.docs.locate(i) {
            Where::Current => self.editor.as_ref().map(|_| (self.doc_id, self.unsaved())),
            Where::Parked(p) => self.docs.parked().get(p).map(|s| (s.doc_id, is_unsaved(&s.editor, &s.saved))),
        }
    }

    /// Count how many open documents have unsaved changes.
    pub(in crate::app) fn unsaved_count(&self) -> usize {
        (0..self.docs.len(self.editor.is_some())).filter(|&i| self.doc_id_at(i).is_some_and(|(_, u)| u)).count()
    }

    /// File › Close All. In the window it goes through the documents in order, asking about each
    /// unsaved one (Cancel stops). From a script (`interactive` false) it refuses while any
    /// document is unsaved, as `CLOSE` does.
    pub(in crate::app) fn close_all_docs(&mut self, interactive: bool) -> Result<(), String> {
        if self.editor.is_none() {
            return Err("no file is open".to_string());
        }
        if self.saving.is_some() || self.making.is_some() || self.save_all.is_some() {
            return Err("wait for the save to finish".to_string());
        }
        if let Some(why) = self.edit_lock() {
            return Err(why.to_string());
        }
        if interactive {
            // Refused as Close is, not left pending to close everything when the work ends.
            if let Some(why) = self.close_blocked().or_else(|| self.background_wait()) {
                return Err(why);
            }
            self.close_all = true;
            return Ok(());
        }
        let n = self.unsaved_count();
        if n > 0 {
            return Err(format!("{n} document(s) have unsaved changes: SAVE them first, or CLOSE discard each"));
        }
        if let Some(why) = self.background_wait() {
            return Err(why);
        }
        while self.editor.is_some() {
            self.remove_current();
        }
        Ok(())
    }

    /// Carries Close All on: closes documents from the first on, and stops at an unsaved one to
    /// ask. Called every frame; it waits for a prompt or a save in progress.
    pub(in crate::app) fn pump_close_all(&mut self) {
        // Close All waits for work on any document: every one of them is to be closed.
        if !self.close_all || self.confirm_close || self.close_blocked().is_some() || self.background_work(None).is_some() {
            return;
        }
        loop {
            if self.editor.is_none() {
                self.close_all = false;
                return;
            }
            if self.docs.current() != 0 && self.switch_doc(0).is_err() {
                self.close_all = false;
                return;
            }
            if self.unsaved() {
                self.closing_doc = true;
                self.confirm_close = true;
                return;
            }
            self.remove_current();
        }
    }

    /// File › Save All: every unsaved document, one after another. A document with a WAV file
    /// saves to it; one without asks for a file name (the window) or is skipped (a script).
    pub(in crate::app) fn save_all_docs(&mut self, interactive: bool) -> Result<(), String> {
        if self.editor.is_none() {
            return Err("no file is open".to_string());
        }
        if self.saving.is_some() || self.making.is_some() || self.save_all.is_some() {
            return Err("wait for the save to finish".to_string());
        }
        let queue: Vec<u64> = (0..self.docs.len(true)).filter_map(|i| self.doc_id_at(i)).filter(|(_, u)| *u).map(|(id, _)| id).collect();
        if queue.is_empty() {
            self.notice = Some("Save All: nothing to save".to_string());
            return Ok(());
        }
        self.save_all = Some(SaveAllRun { queue, interactive, back_to: self.doc_id, skipped: 0 });
        Ok(())
    }

    /// Advance the save-all queue one document at a time.
    pub(in crate::app) fn pump_save_all(&mut self, ctx: &egui::Context) {
        if self.saving.is_some() || self.confirm_close || self.switch_blocked().is_some() {
            return;
        }
        let Some(mut run) = self.save_all.take() else { return };
        while !run.queue.is_empty() {
            let id = run.queue.remove(0);
            let n = self.docs.len(self.editor.is_some());
            let Some(i) = (0..n).find(|&i| self.doc_id_at(i).is_some_and(|(d, u)| d == id && u)) else { continue };
            if self.switch_doc(i).is_err() {
                break;
            }
            let own =
                !self.doc_path.as_os_str().is_empty() && self.editor.as_ref().is_some_and(|e| e.history.current().source().format == FileFormat::Wav);
            if !own && !run.interactive {
                run.skipped += 1;
                continue;
            }
            match self.save(ctx, false, None, false) {
                Ok(()) if self.saving.is_some() => {
                    self.save_all = Some(run);
                    return;
                }
                // The file dialog was cancelled: stop here.
                Ok(()) => {
                    run.queue.clear();
                    break;
                }
                Err(e) => {
                    self.error = Some(format!("Save All: {e}"));
                    run.queue.clear();
                    break;
                }
            }
        }
        let n = self.docs.len(self.editor.is_some());
        if let Some(i) = (0..n).find(|&i| self.doc_id_at(i).is_some_and(|(d, _)| d == run.back_to)) {
            let _ = self.switch_doc(i);
        }
        if run.skipped > 0 {
            self.error = Some(format!("Save All: {} document(s) have no file yet: use Save As", run.skipped));
        }
    }
}
