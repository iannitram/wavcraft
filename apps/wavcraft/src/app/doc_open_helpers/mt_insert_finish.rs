//! Finishing background inserts and queueing multiple files to open.

use crate::app::*;

impl WaveApp {
    /// Apply a completed background file insert task.
    pub(in crate::app) fn finish_inserting(&mut self, ctx: &egui::Context) {
        if self.quit_holds_edits() {
            return;
        }
        let Some(Inserting { path, result: rx, doc_id, .. }) = &self.inserting else { return };
        let (path, doc_id) = (path.clone(), *doc_id);
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the decoder stopped unexpectedly".to_string()),
        };
        self.inserting = None;
        if doc_id != self.doc_id {
            return;
        }
        let sel = self.selection_range();
        let outcome = match (result, self.editor.as_mut()) {
            (Ok(file), Some(editor)) => editor.insert_file(&file, sel),
            (Err(e), _) => Err(e),
            (_, None) => Err("no file is open".to_string()),
        };
        match outcome {
            Ok(out) => {
                self.selection = Selection { anchor: out.selection.start as usize, head: out.selection.end as usize };
                self.notice = out.message;
                self.error = None;
                if out.doc_changed {
                    self.rebuild(ctx);
                }
            }
            Err(e) => {
                let why = format!("Insert Audio from File: {}: {e}", path.display());
                log::warn!(target: "wavcraft", "{why}");
                self.error = Some(why);
            }
        }
    }

    /// Open the files chosen together one at a time (one decoder and one store being written at
    /// once, for the 8 GB budget). A failure on one is kept and does not stop the others; they
    /// are all reported when the last is done.
    pub(in crate::app) fn open_many(&mut self, paths: Vec<PathBuf>) {
        self.open_queue.extend(paths);
    }
}
