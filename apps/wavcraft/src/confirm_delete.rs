//! The question before a saved rack or workspace is deleted: neither has an undo. The window holds
//! one [`Doomed`], so only one such question is ever pending.

use wavcraft_core::i18n::{tr, tr_args};

/// What the pending question would delete. A later Delete command replaces it, deleting nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Doomed {
    Rack(String),
    Workspace(String),
}

/// Draw "Delete <name>?" with Delete and Cancel, `body` being the key of the question. Returns
/// `Some(true)` for Delete, `Some(false)` for Cancel or Escape and `None` while it is unanswered.
pub(crate) fn confirm_delete(ctx: &egui::Context, body: &str, name: &str) -> Option<bool> {
    let mut choice = (!ctx.text_edit_focused() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))).then_some(false);
    egui::Window::new(tr("dialog.delete")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).show(
        ctx,
        |ui| {
            ui.label(tr_args(body, &[name]));
            ui.horizontal(|ui| {
                if ui.button(tr("button.delete")).clicked() {
                    choice = Some(true);
                }
                if ui.button(tr("button.cancel")).clicked() {
                    choice = Some(false);
                }
            });
        },
    );
    choice
}
