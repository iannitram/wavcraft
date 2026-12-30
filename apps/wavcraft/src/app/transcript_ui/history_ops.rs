//! History navigation, deletion, script execution, and arrow controls.

use crate::app::*;

impl WaveApp {
    /// Go to History step `i` (a click, an arrow key or the control channel). False if there is none.
    pub(in crate::app) fn history_go(&mut self, i: usize, ctx: &egui::Context) -> bool {
        let Some(editor) = self.editor.as_mut() else { return false };
        if editor.history.go_to(i).is_none() {
            return false;
        }
        self.history_changed(ctx);
        true
    }

    /// Delete History step `i` and the steps after it. The steps removed, or `None`.
    pub(in crate::app) fn history_delete(&mut self, i: usize, ctx: &egui::Context) -> Option<usize> {
        let editor = self.editor.as_mut()?;
        let before = editor.history.current().clone();
        let gone = editor.history.delete_step(i)?;
        if !Arc::ptr_eq(&before, editor.history.current()) {
            self.history_changed(ctx);
        }
        Some(gone)
    }

    /// Run the script file at `path` on the open document as one History step, "Run Script" (N4.5).
    /// The steps the squash replaced, or the reason (`line N: reason` for a bad line, after the
    /// document and selection are put back as they were).
    pub(in crate::app) fn run_script(&mut self, path: &Path, ctx: &egui::Context) -> Result<usize, String> {
        let Some(editor) = self.editor.as_ref() else { return Err("no file is open".to_string()) };
        if self.saving.is_some() {
            return Err("wait for the save to finish".to_string());
        }
        if self.running.is_some() {
            return Err("wait for the background job to finish, or cancel it".to_string());
        }
        let size = std::fs::metadata(path).map_err(|e| format!("cannot read the script: {e}"))?.len();
        if size > 1_048_576 {
            return Err("the script is larger than 1 MiB".to_string());
        }
        let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read the script: {e}"))?;
        let start = editor.history.cursor();
        let len = editor.history.steps().len();
        let last = editor.history.steps().last().map(|s| s.state().clone());
        let selection = self.selection;
        let result = wavcraft_automation::script::run(&mut ScriptBackend { app: self, ctx }, &text);
        match result {
            Err(why) => {
                // Put back only what the script itself changed: a step it made, or a cursor it moved. Redo
                // steps that were there before the run stay.
                let (moved, made) = match self.editor.as_ref() {
                    Some(e) => {
                        let same_last = match (e.history.steps().last(), last.as_ref()) {
                            (Some(now), Some(then)) => Arc::ptr_eq(now.state(), then),
                            _ => false,
                        };
                        (e.history.cursor() != start, e.history.steps().len() != len || !same_last)
                    }
                    None => (false, false),
                };
                if moved || made {
                    self.history_go(start, ctx);
                }
                if made {
                    let _ = self.history_delete(start + 1, ctx);
                }
                self.selection = selection;
                Err(why)
            }
            Ok(()) => {
                let Some(editor) = self.editor.as_mut() else { return Ok(0) };
                Ok(editor.history.squash_since(start, "Run Script").unwrap_or(0))
            }
        }
    }

    /// File › Run Script…: pick a text file, then [`run_script`](Self::run_script). A failure goes
    /// to the status line error.
    pub(in crate::app) fn pick_run_script(&mut self, ctx: &egui::Context) {
        self.error = None;
        if self.editor.is_none() {
            self.error = Some("no file is open".to_string());
            return;
        }
        let picked = match self.scripted_pick.take() {
            Some(answer) => answer,
            None => rfd::FileDialog::new().add_filter("Text", &["txt"]).pick_file(),
        };
        let Some(path) = picked else { return };
        if let Err(e) = self.run_script(&path, ctx) {
            self.error = Some(e);
        }
    }

    /// The current step changed: keep the selection inside it and redraw.
    pub(in crate::app) fn history_changed(&mut self, ctx: &egui::Context) {
        let Some(editor) = self.editor.as_ref() else { return };
        let len = editor.history.current().len_frames() as usize;
        self.selection = Selection { anchor: self.selection.start().min(len), head: self.selection.end().min(len) };
        self.rebuild(ctx);
    }

    /// Up or Down with the History panel focused: move one state. The cursor's new index.
    pub(in crate::app) fn history_arrow(&mut self, down: bool, ctx: &egui::Context) -> Option<usize> {
        let cursor = self.editor.as_ref()?.history.cursor();
        let to = history_arrow_target(cursor, self.editor.as_ref()?.history.steps().len(), down)?;
        self.history_go(to, ctx).then_some(to)
    }
}
