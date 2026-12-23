//! Quitting while work runs: the close is held and asked about once. Work can be dropped by
//! choice; files being written are waited for. The unsaved prompts come after this one.

use std::sync::atomic::Ordering;

use egui::{Context, Event, Key, ViewportCommand, vec2};
use wavcraft_core::i18n::{tr, tr_args};

use super::WaveApp;
use crate::multitrack_ui::Replace;

/// The names of the work a quit would cut off.
#[derive(Default)]
pub(super) struct Work {
    /// Work whose result is lost if it is stopped.
    pub(super) droppable: Vec<String>,
    /// Files being written: never stopped by quitting.
    pub(super) writing: Vec<String>,
}

impl WaveApp {
    /// What is running now.
    pub(super) fn quit_work(&self) -> Work {
        let mut work = Work::default();
        let fresh = self.opening.as_ref().is_some_and(|o| o.fresh);
        for (on, key) in [
            (self.transcript_run.running(), "work.transcribe"),
            (self.check_run.running(), "work.episode_check"),
            (self.appending.is_some(), "work.open_append"),
            (self.matcher.holds_work(), "work.match_loudness"),
            (self.inserting.is_some(), "work.insert_audio"),
            (fresh, "work.mixdown"),
            (self.integrating.is_some(), "work.take"),
            (self.rec.is_armed(), "work.timed_record"),
        ] {
            if on {
                work.droppable.push(tr(key));
            }
        }
        work.droppable.extend(self.running.as_ref().map(|r| r.job.label().to_string()));
        work.droppable.extend(self.making.as_ref().map(|m| m.what.to_string()));
        for (on, key) in [(self.saving.is_some(), "work.save"), (self.save_all.is_some(), "work.save_all"), (self.batch.running(), "work.batch")] {
            if on {
                work.writing.push(tr(key));
            }
        }
        work.writing.extend(self.batch_write.as_ref().map(|b| b.what.to_string()));
        work
    }

    /// Whether anything [`WaveApp::quit_work`] names is running.
    pub(super) fn quit_has_work(&self) -> bool {
        let work = self.quit_work();
        !work.droppable.is_empty() || !work.writing.is_empty()
    }

    /// Stop everything droppable, as the owner chose.
    fn drop_work(&mut self) {
        self.transcript_run.cancel();
        self.check_run.cancel();
        if let Some(a) = self.appending.take() {
            a.cancel.store(true, Ordering::Relaxed);
        }
        if let Some(r) = self.running.take() {
            r.job.cancel();
        }
        if self.matcher.holds_work() {
            self.matcher.new_file();
        }
        if let Some(i) = self.inserting.take() {
            i.cancel.store(true, Ordering::Relaxed);
        }
        if let Some(o) = self.opening.take_if(|o| o.fresh) {
            o.cancel.store(true, Ordering::Relaxed);
            (self.wave_after_open, self.export_after_open) = (false, false);
        }
        // The take's own file stays in the recordings folder.
        self.integrating = None;
        self.making = None;
        self.rec.disarm();
    }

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
        if !closing && !self.quit_asking {
            return false;
        }
        let work = self.quit_work();
        if self.allow_close || (work.droppable.is_empty() && work.writing.is_empty()) {
            self.quit_asking = false;
            return false;
        }
        if closing {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.quit_asking = true;
            self.call_off_close();
        }
        // Neither key may press a button here; Escape keeps working.
        let escape = ctx.input_mut(|i| {
            i.events.retain(|e| !matches!(e, Event::Key { key: Key::Enter, .. }));
            i.consume_key(egui::Modifiers::NONE, Key::Escape)
        });
        let (mut quit, mut keep) = (false, escape);
        let names = work.droppable.iter().chain(&work.writing).map(String::as_str).collect::<Vec<_>>().join(", ");
        egui::Window::new(tr("quit.title"))
            .id(egui::Id::new("quit-while-working"))
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(tr_args("quit.running", &[&names]));
                ui.label(tr(if work.writing.is_empty() { "quit.drop" } else { "quit.writing" }));
                ui.horizontal(|ui| {
                    quit = work.writing.is_empty() && ui.button(tr("button.quit_drop")).clicked();
                    keep |= ui.button(tr("button.keep_working")).clicked();
                });
            });
        if keep {
            self.quit_asking = false;
        } else if quit {
            self.quit_asking = false;
            self.drop_work();
            self.close_again(ctx);
        }
        true
    }
}

#[cfg(test)]
#[path = "quit_guard_call_off_tests.rs"]
mod call_off_tests;
#[cfg(test)]
#[path = "quit_guard_names_tests.rs"]
mod names_tests;
#[cfg(test)]
#[path = "quit_guard_tests.rs"]
mod tests;
