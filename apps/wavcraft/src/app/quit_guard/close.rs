//! A close under way, from the first request to the window going: when the consented work is
//! stopped, what waits meanwhile, and what happens when the user stays after all.

use egui::Context;
use wavcraft_core::i18n::tr_args;
use wavcraft_core::record::RecFormat;

use super::super::WaveApp;
use super::Token;
use crate::multitrack_ui::Replace;

impl WaveApp {
    /// The question, then the unsaved prompts. Run every frame.
    pub(in crate::app) fn quit_prompts(&mut self, ctx: &Context) {
        let closing = ctx.input(|i| i.viewport().close_requested()) && !self.allow_close;
        self.quit_settle(ctx, closing);
        if closing {
            self.quit.resent = false;
        }
        let mut held = self.quit_gate(ctx);
        if !held {
            held = self.close_prompt(ctx);
            held |= self.session_prompt(ctx);
        }
        if closing && !held {
            // The window goes: now the work has to stop.
            if self.rec.is_active() {
                self.finish_recording(false, ctx);
            }
            self.drop_work();
            self.quit.takes.clear();
        } else {
            self.quit_settle(ctx, false);
        }
    }

    /// A close that is no longer under way was called off: the consent goes with it, and a take
    /// it ended opens as after Stop.
    fn quit_settle(&mut self, ctx: &Context, closing: bool) {
        if self.allow_close || self.quit.asking || self.quit_prompt_up() {
            return;
        }
        self.quit.consent.clear();
        self.quit.keeps_take = false;
        self.quit.beside = None;
        // Not under another prompt: it keeps to the file it asks about. Not during a save: one that
        // fails drops the files queued to open.
        if closing || self.open_prompt || self.confirm_close || self.saving.is_some() {
            return;
        }
        for (path, clean) in std::mem::take(&mut self.quit.takes) {
            let shown = path.display().to_string();
            // An open under way would be cancelled by this one, and files already queued go first.
            if self.opening.is_some() || !self.open_queue.is_empty() {
                self.open_queue.push_back(path);
            } else {
                self.open_when_free(path, ctx);
            }
            if clean {
                self.notice = Some(tr_args("record.recorded", &[&shown]));
            }
        }
    }

    /// An unsaved prompt of a close is up, its save is being written, or the close it sent is
    /// still on its way: nothing may come in front of what the next prompt asks about.
    pub(in crate::app) fn quit_prompt_up(&self) -> bool {
        self.quit.resent || (self.confirm_close && !self.closing_doc) || self.mtv.replacing == Some(Replace::Quit) || self.quit_saving()
    }

    /// The Save of a close's prompt is being written.
    fn quit_saving(&self) -> bool {
        !self.closing_doc && self.saving.as_ref().is_some_and(|s| s.then_close)
    }

    /// Consented work that ends while the close saves waits, up to the frame the close arrives
    /// again: its edit would have the saved document asked about a second time.
    pub(in crate::app) fn quit_holds_edits(&self) -> bool {
        !self.quit.consent.is_empty() && (self.quit.resent || self.quit_saving())
    }

    /// Whether the save of `doc`, written while it was parked, was one the close made where the
    /// document is, with the same document still in front: only then does the close go on.
    pub(in crate::app) fn quit_saved_beside(&mut self, doc: u64) -> bool {
        self.quit.beside.take() == Some((doc, self.doc_id))
    }

    /// Consented work that ends under a prompt must not put a new document in front of it.
    pub(in crate::app) fn quit_holds_switch(&self) -> bool {
        !self.quit.consent.is_empty() && self.quit_prompt_up()
    }

    /// The job on this document was named: the close's save runs beside it, on the step shown.
    pub(in crate::app) fn quit_saves_beside_job(&self) -> bool {
        let job = self.running.as_ref().map(|r| Token::Flag(r.job.cancel_flag()));
        !self.closing_doc && job.is_some_and(|t| self.quit.consent.contains(&t))
    }

    /// A close request leaves this take running.
    pub(in crate::app) fn quit_keeps_take(&self) -> bool {
        self.quit.keeps_take
    }

    /// The timed recording whose time has come, remembering whether it was one the user agreed
    /// to stop.
    pub(in crate::app) fn quit_due(&mut self) -> Option<(RecFormat, Option<u64>)> {
        let at = self.rec.armed_at();
        let due = self.rec.due()?;
        self.quit.keeps_take = at.is_some_and(|t| self.quit.consent.contains(&Token::At(t)));
        Some(due)
    }
}
