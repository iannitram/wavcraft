//! The unsaved prompt of the documents, for File › Close and for closing the window. While
//! consented work runs, another document is asked about where it is: bringing it up would stop
//! that work.

use egui::{Context, vec2};
use wavcraft_core::i18n::{tr, tr_args};

use super::super::{WaveApp, is_unsaved, path_name};

impl WaveApp {
    fn parked_index(&self, doc: u64) -> Option<usize> {
        self.docs.parked().iter().position(|s| s.doc_id == doc)
    }

    /// The "save changes?" prompt when the window is closed with unsaved changes. True when it
    /// held a close request back.
    pub(in crate::app) fn close_prompt(&mut self, ctx: &Context) -> bool {
        let closing = ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && self.any_unsaved();
        if closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            (self.confirm_close, self.closing_doc, self.quit.about) = (true, false, None);
            // Ask about the current document first; else the first unsaved one.
            if !self.unsaved()
                && let Some(p) = self.docs.parked().iter().position(|s| is_unsaved(&s.editor, &s.saved))
            {
                if self.quit_has_work() {
                    self.quit.about = self.docs.parked().get(p).map(|s| s.doc_id);
                // Refused: the close is off, rather than asking about the wrong document.
                } else if let Err(e) = self.switch_doc(if p < self.docs.current() { p } else { p + 1 }) {
                    (self.error, self.confirm_close) = (Some(e), false);
                }
            }
        }
        if !self.confirm_close {
            self.quit.about = None;
            return closing;
        }
        let about = self.quit.about.filter(|_| !self.closing_doc);
        let parked = about.and_then(|d| self.parked_index(d)).and_then(|p| self.docs.parked().get(p));
        let name = path_name(parked.map_or(&self.doc_path, |s| &s.doc_path));
        let mut choice = None;
        egui::Window::new(tr("dialog.unsaved")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(
            ctx,
            |ui| {
                ui.label(tr_args("dialog.unsaved.body", &[&name]));
                ui.horizontal(|ui| {
                    for (i, key) in ["button.save", "button.dont_save", "button.cancel"].into_iter().enumerate() {
                        if ui.button(tr(key)).clicked() {
                            choice = Some(i);
                        }
                    }
                });
            },
        );
        let Some(choice) = choice else { return closing };
        self.confirm_close = false;
        let only_doc = self.closing_doc;
        // Work may have started while the question was up. When quitting, the work question
        // comes back for it and nothing is saved or removed yet.
        if choice < 2 && !only_doc && self.quit_unasked() {
            self.close_again(ctx);
            return closing;
        }
        match choice {
            0 => {
                let saved = match about {
                    Some(doc) => self.on_parked(doc, |app| app.save(ctx, false, None, true)),
                    None => self.save(ctx, false, None, true),
                };
                if let Err(e) = saved {
                    self.error = Some(e);
                    (self.closing_doc, self.close_all) = (false, false);
                }
            }
            // Drop this document's changes; closing the window goes on to the next unsaved one.
            1 => {
                self.closing_doc = false;
                let blocked = if only_doc { self.close_blocked() } else { self.quit_discard_blocked() };
                if let Some(why) = blocked.filter(|_| about.is_none()) {
                    self.error = Some(why);
                    self.close_all = false;
                } else {
                    match about {
                        Some(doc) => self.remove_parked(doc),
                        None => self.remove_current(),
                    }
                    if !only_doc {
                        self.close_again(ctx);
                    }
                }
            }
            _ => (self.closing_doc, self.close_all) = (false, false),
        }
        closing
    }

    /// Why the close's Don't Save cannot remove the current document. Work the user agreed to
    /// stop does not stand in the way: removing the document stops it.
    fn quit_discard_blocked(&self) -> Option<String> {
        if self.quit.consent.is_empty() {
            return self.close_blocked();
        }
        let dialog = self.effect_dialog.is_some().then(|| "Close the effect dialog first".to_string());
        self.rec.going_into_doc().and(self.edit_lock()).map(str::to_string).or(dialog)
    }

    /// Run `f` with the parked document `doc` in the current one's fields, then put both back.
    /// Nothing else of the window changes, so work on the current document goes on.
    fn on_parked(&mut self, doc: u64, f: impl FnOnce(&mut Self) -> Result<(), String>) -> Result<(), String> {
        let Some(p) = self.parked_index(doc) else { return Ok(()) };
        self.swap_parked(p);
        let out = f(self);
        self.swap_parked(p);
        out
    }

    fn swap_parked(&mut self, p: usize) {
        use std::mem::swap;
        let Some(s) = self.docs.parked_mut().get_mut(p) else { return };
        swap(&mut self.doc, &mut s.doc);
        swap(&mut self.editor, &mut s.editor);
        swap(&mut self.doc_path, &mut s.doc_path);
        swap(&mut self.kept_type, &mut s.kept_type);
        swap(&mut self.doc_id, &mut s.doc_id);
        swap(&mut self.saved, &mut s.saved);
        swap(&mut self.view, &mut s.view);
        swap(&mut self.selection, &mut s.selection);
        swap(&mut self.rebuilding, &mut s.rebuilding);
        swap(&mut self.tempo, &mut s.tempo);
        swap(&mut self.include_meta, &mut s.include_meta);
    }

    /// Close a parked document without asking, stopping the work on it.
    fn remove_parked(&mut self, doc: u64) {
        let Some(p) = self.parked_index(doc) else { return };
        if self.transcript_run.running_on() == Some(doc) {
            self.transcript_run.cancel();
            self.drop_transcript("transcript.dropped_closed");
        }
        if self.check_run.doc == doc {
            self.check_run.forget();
        }
        if let Some(a) = self.appending.take_if(|a| matches!(a.to, super::super::AppendTo::Current { doc_id, .. } if doc_id == doc)) {
            a.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.integrating.take_if(|i| i.doc_id == doc);
        if let Some(e) = self.docs.remove_parked(p).and_then(|s| s.editor) {
            let dir = e.history.current().store().dir().to_path_buf();
            drop(e);
            self.recovery.close(&dir);
        }
    }
}
