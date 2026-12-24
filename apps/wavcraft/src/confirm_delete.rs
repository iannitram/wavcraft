//! The question before a saved rack or workspace is deleted: neither has an undo. The window holds
//! one [`Doomed`], so only one such question is ever pending.

use wavcraft_core::i18n::{tr, tr_args};

use crate::dialog::{Buttons, Dialog};

/// What the pending question would delete. A later Delete command replaces it, deleting nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Doomed {
    Rack(String),
    Workspace(String),
}

/// Draw "Delete <name>?" with Delete and Cancel, `body` being the key of the question. Returns
/// `Some(true)` for Delete, `Some(false)` for Cancel or Escape and `None` while it is unanswered.
pub(crate) fn confirm_delete(ctx: &egui::Context, body: &str, name: &str) -> Option<bool> {
    let mut choice = None;
    let cancelled = Dialog::new(tr("dialog.delete")).cancelable(ctx, |ui| {
        ui.label(tr_args(body, &[name]));
        choice = Buttons::default().confirm(tr("button.delete")).cancel(tr("button.cancel")).answer(ui);
    });
    if cancelled { Some(false) } else { choice }
}
