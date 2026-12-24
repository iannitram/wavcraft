//! The unsaved prompt of the documents, for File › Close and for closing the window. While
//! consented work runs, another document is asked about where it is: bringing it up would stop
//! that work.

use egui::{Context, vec2};
use wavcraft_core::i18n::{tr, tr_args};

use super::super::{WaveApp, is_unsaved, path_name};

impl WaveApp {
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
        // The user may have switched to it meanwhile (it is then the current one), or closed it
        // (there is then nothing left to ask, and the close is off).
        let about = self.quit.about.filter(|d| !self.closing_doc && *d != self.doc_id);
        if about.is_some_and(|d| self.parked_index(d).is_none()) {
            (self.confirm_close, self.quit.about) = (false, None);
            return closing;
        }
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
                    Some(doc) => {
                        let saved = self.on_parked(doc, |app| app.save(ctx, false, None, true));
                        self.quit.beside = self.saving.is_some().then_some((doc, self.doc_id));
                        saved
                    }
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
    pub(super) fn quit_discard_blocked(&self) -> Option<String> {
        if self.quit.consent.is_empty() {
            return self.close_blocked();
        }
        let dialog = self.effect_dialog.is_some().then(|| tr("quit.close_dialog"));
        self.rec.going_into_doc().and(self.edit_lock()).map(str::to_string).or(dialog)
    }
}
