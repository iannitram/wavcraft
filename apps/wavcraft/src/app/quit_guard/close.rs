//! A close under way, from the first request to the window going: when the consented work is
//! stopped, what waits meanwhile.

use egui::Context;
use wavcraft_core::record::RecFormat;

use super::super::WaveApp;
use super::Token;
use crate::multitrack_ui::Replace;

impl WaveApp {
    /// The question, then the unsaved prompts. Run every frame.
    pub(in crate::app) fn quit_prompts(&mut self, ctx: &Context) {
        let closing = ctx.input(|i| i.viewport().close_requested()) && !self.allow_close;
        self.quit_settle();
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
        } else {
            self.quit_settle();
        }
    }

    /// A close that is no longer under way was called off: the consent goes with it.
    fn quit_settle(&mut self) {
        if self.allow_close || self.quit.asking || self.quit.resent || self.quit_prompt_up() {
            return;
        }
        self.quit.consent.clear();
        self.quit.keeps_take = false;
    }

    /// An unsaved prompt of a close is up, or its save is being written.
    pub(in crate::app) fn quit_prompt_up(&self) -> bool {
        (self.confirm_close && !self.closing_doc) || self.mtv.replacing == Some(Replace::Quit) || self.quit_saving()
    }

    fn quit_saving(&self) -> bool {
        !self.closing_doc && self.saving.as_ref().is_some_and(|s| s.then_close)
    }

    /// Consented work that ends while the close saves waits, or its edit would keep the window
    /// from closing.
    pub(in crate::app) fn quit_holds_edits(&self) -> bool {
        !self.quit.consent.is_empty() && self.quit_saving()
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
