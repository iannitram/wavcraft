//! Finishing background append operations.

use crate::app::*;

impl WaveApp {
    /// Helper `finish_appending`.
    pub(in crate::app) fn finish_appending(&mut self, ctx: &egui::Context) {
        if self.open_blocked().is_some() || self.quit_holds_switch() {
            return;
        }
        let Some(a) = &self.appending else { return };
        let result = match a.result.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
        };
        let Some(Appending { to, paths, .. }) = self.appending.take() else { return };
        let Some(result) = result else {
            self.error = Some("Open Append: the worker stopped unexpectedly".to_string());
            return;
        };
        let refused = |list: &[(PathBuf, String)]| list.iter().map(|(p, why)| format!("{}: {why}", path_name(p))).collect::<Vec<_>>().join("; ");
        let mut problems = String::new();
        let mut done = None;
        match (to, result) {
            (AppendTo::Current { doc_id, base }, Appended::Current(r)) => {
                if !r.refused.is_empty() {
                    problems = format!("not added: {}", refused(&r.refused));
                }
                if r.cancelled {
                    problems = "Open Append was cancelled".to_string();
                } else if let Some(edit) = r.edit {
                    let found = (0..self.docs.len(self.editor.is_some())).find(|&i| self.doc_id_at(i).is_some_and(|(id, _)| id == doc_id));
                    let moved = match found {
                        None => Err("the document was closed meanwhile".to_string()),
                        Some(i) => self.switch_doc(i),
                    };
                    let still = self.editor.as_ref().is_some_and(|e| Arc::ptr_eq(e.history.current(), &base));
                    match moved {
                        Err(why) => problems = format!("{problems} Nothing was added: {why}.").trim().to_string(),
                        Ok(()) if !still => {
                            problems =
                                format!("{problems} Nothing was added: the document changed while the files were being added.").trim().to_string();
                        }
                        Ok(()) => {
                            let frames: u64 = r.added.iter().map(|(_, f)| f).sum();
                            if let Some(e) = self.editor.as_mut() {
                                e.history.push_edit(edit);
                            }
                            done = Some(format!("Appended {} file(s), {frames} frames", r.added.len()));
                            self.rebuild(ctx);
                        }
                    }
                }
            }
            (AppendTo::New, Appended::New(r)) => {
                if !r.refused.is_empty() {
                    problems = format!("not added: {}", refused(&r.refused));
                }
                if r.cancelled {
                    problems = "Open Append was cancelled".to_string();
                } else if let Some(state) = r.state {
                    let frames = state.len_frames();
                    self.add_document(state, ctx);
                    done = Some(format!("New file from {} of {paths} file(s), {frames} frames", r.added.len()));
                } else if problems.is_empty() {
                    problems = "nothing could be added".to_string();
                }
            }
            _ => problems = "the worker answered the wrong question".to_string(),
        }
        if !problems.is_empty() {
            let why = format!("Open Append: {problems}");
            log::warn!(target: "wavcraft", "{why}");
            self.error = Some(why);
        }
        self.notice = done;
    }
}
