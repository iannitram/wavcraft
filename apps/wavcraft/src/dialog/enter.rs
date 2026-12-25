//! Whether a widget with the keyboard takes Enter for itself, which decides if a dialog's own
//! Enter still presses its button (design audit dialogs-18).

use egui::{Context, Id, Response};

/// The text field of several lines that last had the keyboard.
fn lines() -> Id {
    Id::new("dialog-enter-lines")
}

/// Called for a text field of several lines: Enter is a new line there and presses no button.
pub(crate) fn keeps_enter(field: &Response) {
    if field.has_focus() {
        field.ctx.data_mut(|d| d.insert_temp(lines(), field.id));
    }
}

/// Whether Enter is left to the dialog: nothing has the keyboard, or a one-line text or value
/// field has it, which lets go on Enter. A button, checkbox, slider and the like keeps it.
pub(crate) fn enter_is_free(ctx: &Context) -> bool {
    match ctx.memory(|m| m.focused()) {
        None => true,
        Some(id) => ctx.text_edit_focused() && ctx.data(|d| d.get_temp::<Id>(lines())) != Some(id),
    }
}
