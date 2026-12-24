//! Quitting while work runs: the close is held and asked about once. "Quit and Stop It" is kept
//! as consent; the work runs on until every later prompt is passed. Files being written are
//! waited for.

use std::path::PathBuf;

use egui::{Context, Event, Key, ViewportCommand};
use wavcraft_core::i18n::{tr, tr_args};

use super::WaveApp;
use crate::dialog::{Buttons, Dialog, Press};
use crate::multitrack_ui::Replace;

mod close;
mod documents;
mod parked;
mod work;

use work::Token;

/// What a close under way remembers.
#[derive(Default)]
pub(super) struct QuitState {
    /// The question is up.
    pub(super) asking: bool,
    /// The work the user agreed to stop. It is forgotten when the close is called off.
    consent: Vec<Token>,
    /// A close a prompt sent has not arrived yet.
    pub(super) resent: bool,
    /// Takes for a new file that a close ended: each path, and whether it ended without error.
    pub(super) takes: Vec<(PathBuf, bool)>,
    /// The parked document the unsaved prompt asks about without bringing it up.
    about: Option<u64>,
    /// The document whose save the prompt started that way, and the one then in front.
    beside: Option<(u64, u64)>,
    /// The take under way is a timed one the user agreed to stop: it runs on as other work does.
    pub(super) keeps_take: bool,
}

impl WaveApp {
    /// A held close leaves nothing under way behind it, so however the question ends no close
    /// follows by itself and the unsaved prompts ask again.
    fn call_off_close(&mut self) {
        (self.confirm_close, self.closing_doc, self.close_all) = (false, false, false);
        if let Some(s) = self.saving.as_mut() {
            s.then_close = false;
        }
        self.mtv.replacing.take_if(|r| *r == Replace::Quit);
        // A close the user just made starts the session's answer over. One a prompt sent keeps
        // it, so the same session is not asked about twice.
        if !std::mem::take(&mut self.mtv.close_answered) {
            self.mtv.forget_close_answer();
        }
    }

    /// Runs every frame before the unsaved prompts. True while it holds the close: the prompts
    /// must not act then. When the work ends by itself the question just goes away.
    pub(super) fn quit_gate(&mut self, ctx: &Context) -> bool {
        let closing = ctx.input(|i| i.viewport().close_requested()) && !self.allow_close;
        if !closing && !self.quit.asking {
            return false;
        }
        let work = self.quit_work();
        let new = work.unnamed_in(&self.quit.consent);
        if self.allow_close || (new.is_empty() && work.writing.is_empty()) {
            self.quit.asking = false;
            return false;
        }
        if closing {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.quit.asking = true;
            self.call_off_close();
        }
        // Neither key may press a button here; Escape keeps working.
        let escape = ctx.input_mut(|i| {
            i.events.retain(|e| !matches!(e, Event::Key { key: Key::Enter, .. }));
            i.consume_key(egui::Modifiers::NONE, Key::Escape)
        });
        let (mut quit, mut keep) = (false, escape);
        let names = new.into_iter().chain(work.writing.iter().map(String::as_str)).collect::<Vec<_>>().join(", ");
        let cancelled = Dialog::new(tr("quit.title")).id(egui::Id::new("quit-while-working")).above().cancelable(ctx, |ui| {
            ui.label(tr_args("quit.running", &[&names]));
            ui.label(tr(if work.writing.is_empty() { "quit.drop" } else { "quit.writing" }));
            // Enter presses neither button, so neither is marked.
            let mut row = Buttons::default().cancel(tr("button.keep_working"));
            if work.writing.is_empty() {
                row = row.confirm(tr("button.quit_drop"));
            }
            match row.show(ui) {
                Some(Press::Confirm) => quit = true,
                Some(_) => keep = true,
                None => {}
            }
        });
        keep |= cancelled;
        if keep {
            self.quit.asking = false;
        } else if quit {
            self.quit.asking = false;
            self.quit.consent.extend(work.tokens);
            self.close_again(ctx);
        }
        true
    }
}

#[cfg(test)]
#[path = "quit_guard_call_off_tests.rs"]
mod call_off_tests;
#[cfg(test)]
#[path = "quit_guard_consent_docs_tests.rs"]
mod consent_docs_tests;
#[cfg(test)]
#[path = "quit_guard_consent_tests.rs"]
mod consent_tests;
#[cfg(test)]
#[path = "quit_guard_discard_tests.rs"]
mod discard_tests;
#[cfg(test)]
#[path = "quit_guard_hold_tests.rs"]
mod hold_tests;
#[cfg(test)]
#[path = "quit_guard_names_tests.rs"]
mod names_tests;
#[cfg(test)]
#[path = "quit_guard_open_prompt_tests.rs"]
mod open_prompt_tests;
#[cfg(test)]
#[path = "quit_guard_scan_tests.rs"]
mod scan_tests;
#[cfg(test)]
#[path = "quit_guard_switched_tests.rs"]
mod switched_tests;
#[cfg(test)]
#[path = "quit_guard_take_edge_tests.rs"]
mod take_edge_tests;
#[cfg(test)]
#[path = "quit_guard_take_tests.rs"]
mod take_tests;
#[cfg(test)]
#[path = "quit_guard_tests.rs"]
mod tests;
