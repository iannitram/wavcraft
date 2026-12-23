//! The Save / Don't Save / Cancel prompt for unsaved Multitrack session changes: before the window
//! closes, and before New or Open puts another session in its place.

use std::path::PathBuf;

use egui::{Context, ViewportCommand, vec2};

use super::WaveApp;
use crate::multitrack_ui::Replace;
use wavcraft_core::i18n::{tr, tr_args};

/// The prompt's buttons.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Answer {
    Save,
    Discard,
    Cancel,
}

impl WaveApp {
    /// `OPEN` from the control channel, which cannot answer a dialog: a session opens at once, as
    /// `SESSION open` does.
    pub(super) fn scripted_open(&mut self, path: PathBuf, ctx: &Context) {
        let busy = self.rec.is_active() || self.integrating.is_some();
        if !busy && wavcraft_core::sesx::is_session_path(&path) && crate::v1::offered(crate::v1::Feature::Multitrack) {
            self.load_multitrack_session(&path);
        } else {
            self.open(path, ctx);
        }
    }

    /// Runs every frame, after the documents' close prompt: documents are asked about first.
    pub(super) fn session_prompt(&mut self, ctx: &Context) {
        let closing = ctx.input(|i| i.viewport().close_requested());
        if closing && !self.allow_close && !self.any_unsaved() && self.mtv.has_unsaved_changes() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.mtv.replacing = Some(Replace::Quit);
        }
        if self.mtv.replacing.is_none() || self.confirm_close {
            return;
        }
        let name = self.mtv.session_name();
        let mut answer = None;
        egui::Window::new(tr("dialog.unsaved"))
            .id(egui::Id::new("unsaved-session"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(tr_args("dialog.unsaved.body", &[&name]));
                ui.horizontal(|ui| {
                    for (key, a) in [("button.save", Answer::Save), ("button.dont_save", Answer::Discard), ("button.cancel", Answer::Cancel)] {
                        if ui.button(tr(key)).clicked() {
                            answer = Some(a);
                        }
                    }
                });
            });
        if let Some(a) = answer {
            self.answer_session_prompt(a, ctx);
        }
    }

    /// Carry out a button of the session prompt.
    pub(super) fn answer_session_prompt(&mut self, answer: Answer, ctx: &Context) {
        let Some(next) = self.mtv.replacing.take() else { return };
        match answer {
            Answer::Cancel => return,
            Answer::Save if !self.mtv.save_before_replace() => {
                self.error.clone_from(&self.mtv.message);
                return;
            }
            Answer::Save | Answer::Discard => {}
        }
        match next {
            Replace::Quit => {
                self.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Replace::NewSession => self.mtv.open_dialog(),
            Replace::Open(path) => self.load_multitrack_session(&path),
        }
    }
}

#[cfg(test)]
mod tests;
