//! Who gets Enter: whether a widget with the keyboard takes it for itself, and whether it is
//! withheld from everything, which decides the button a dialog fills (design audit dialogs-18).

use egui::{Context, Event, Id, Key, Response};

/// The text field of several lines that last had the keyboard.
fn lines() -> Id {
    Id::new("dialog-enter-lines")
}

/// The pass in which Enter is withheld.
fn withheld() -> Id {
    Id::new("dialog-enter-withheld")
}

/// Take every Enter press out of this pass, and note it: no button drawn after this is filled,
/// not even one with the keyboard.
pub(crate) fn withhold_enter(ctx: &Context) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(withheld(), pass));
    ctx.input_mut(|i| i.events.retain(|e| !matches!(e, Event::Key { key: Key::Enter, .. })));
}

/// Whether [`withhold_enter`] was called in this pass.
pub(super) fn enter_withheld(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<u64>(withheld())) == Some(ctx.cumulative_pass_nr())
}

/// Called for a text field of several lines: Enter is a new line there and presses no button.
pub(crate) fn keeps_enter(field: &Response) {
    if field.ctx.memory(|m| m.has_focus(field.id)) {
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
