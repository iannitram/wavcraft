//! Loudness-match completion, match panel, test job helper, and job finalization.

use crate::app::*;

impl WaveApp {
    /// A Match Loudness run from the panel finished (f33): one step on the history, unless the
    /// audio changed while it ran.
    pub(in crate::app) fn finish_match(&mut self, ctx: &egui::Context) {
        if self.quit_holds_edits() {
            return;
        }
        self.matcher.tick();
        let Some(done) = self.matcher.take_finished() else { return };
        let Some(editor) = self.editor.as_mut() else { return };
        if !Arc::ptr_eq(&done.base, editor.history.current()) {
            self.matcher.say(false, "The audio changed while matching; nothing was applied. Run it again.".to_string());
            return;
        }
        let changed = !done.result.edit.is_noop();
        let (before, after) = (done.result.before, done.result.after);
        editor.history.push_edit(done.result.edit);
        self.notice = Some(done.result.message);
        if changed {
            self.rebuild(ctx);
        }
        // After rebuild, which clears the result table (audio_changed).
        self.matcher.show_result(before, after);
    }

    /// The Match Loudness panel's body (f33).
    pub(in crate::app) fn match_panel(&mut self, ui: &mut egui::Ui) {
        let file = self.editor.as_ref().map(|e| {
            let name = self.doc_path.file_name().map_or_else(|| "Untitled".to_string(), |n| n.to_string_lossy().into_owned());
            (name, e.history.current().clone())
        });
        self.matcher.panel(ui, file);
    }

    /// Helper method `start_test_job` on `WaveApp`.
    pub(in crate::app) fn start_test_job(&mut self, ms: u64, ctx: &egui::Context) -> Result<(), String> {
        let len = self.editor.as_ref().map_or(0, |e| e.history.current().len_frames());
        let range = if self.selection.is_empty() { 0..len } else { self.selection_range() };
        self.start_job("Test Job", range, ctx, move |_, input, output| {
            std::thread::sleep(std::time::Duration::from_millis(ms));
            for (i, o) in input.iter().zip(output.iter_mut()) {
                o.copy_from_slice(i);
            }
            Ok(())
        })
    }

    /// Take a finished job's result: push its undo step, or say why there is none.
    pub(in crate::app) fn finish_job(&mut self, ctx: &egui::Context) {
        if self.quit_holds_edits() {
            return;
        }
        let Some(running) = &mut self.running else { return };
        let result = match running.job.poll() {
            JobPoll::Running => return,
            JobPoll::Done(r) => r,
        };
        let Some(Running { job, fix }) = self.running.take() else { return };
        match result {
            Ok(edit) => {
                let Some(editor) = self.editor.as_mut() else { return };
                if !Arc::ptr_eq(editor.history.current(), job.base()) {
                    log::warn!(target: "wavcraft", "{}: the document changed while the job ran; its result was dropped", job.label());
                    self.notice = Some(format!("{} was dropped: the document changed meanwhile", job.label()));
                    return;
                }
                let label = edit.label.clone();
                let changed = !edit.is_noop();
                // A conversion (A161) changes the rate: the selection keeps its place in time.
                let (old_rate, new_rate, new_len) = (job.base().sample_rate(), edit.state.sample_rate(), edit.state.len_frames() as usize);
                editor.history.push_edit(edit);
                // A fix that changed nothing (a held level DeClipper leaves alone) records no step
                // and keeps its row: the finding is still there.
                let unfixable = fix.is_some() && !changed;
                if let Some(fix) = fix.filter(|_| changed) {
                    self.finish_check_fix(fix);
                }
                self.notice = Some(if unfixable { format!("{label}: this finding cannot be fixed") } else { label });
                if changed && old_rate != new_rate {
                    let scale = |f: usize| (wavcraft_core::doc::rescale_frame(f as u64, old_rate, new_rate) as usize).min(new_len);
                    self.selection = Selection { anchor: scale(self.selection.anchor), head: scale(self.selection.head) };
                    self.fit_on_next_frame = true;
                }
                if changed {
                    self.rebuild(ctx);
                }
            }
            Err(wavcraft_core::EditError::Cancelled) => self.notice = Some(format!("{} cancelled", job.label())),
            Err(e) => {
                let why = format!("{}: {e}", job.label());
                log::warn!(target: "wavcraft", "{why}");
                self.error = Some(why);
            }
        }
    }
}
