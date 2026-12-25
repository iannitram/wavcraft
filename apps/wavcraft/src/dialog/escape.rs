//! Esc belongs to the dialog on top: nothing behind it acts on the same press. An open drop-down
//! list, a text field outside the dialogs and a shortcut being recorded take theirs first.

use egui::{Context, Id, Key, LayerId, Modifiers, Popup};

/// The layers that have asked for Esc, kept between frames.
fn known() -> Id {
    Id::new("dialog-layers")
}

/// The pass in which Esc was taken for a dialog not yet drawn.
fn claimed() -> Id {
    Id::new("dialog-escape")
}

/// The pass in which Esc is not for a dialog.
fn held() -> Id {
    Id::new("dialog-escape-held")
}

/// Whether a text field outside the dialogs had the keyboard when the last pass ended.
fn field() -> Id {
    Id::new("dialog-escape-field")
}

fn is_held(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<u64>(held())) == Some(ctx.cumulative_pass_nr())
}

/// Called before anything is drawn: by the time the dialogs are, an open list has closed itself on
/// Esc and a field has lost the keyboard, so who the press belongs to is noted now. `recording`:
/// the shortcut editor is waiting for a chord.
pub(crate) fn begin_escape(ctx: &Context, recording: bool) {
    if recording || Popup::is_any_open(ctx) || ctx.data(|d| d.get_temp::<bool>(field())).unwrap_or_default() {
        let pass = ctx.cumulative_pass_nr();
        ctx.data_mut(|d| d.insert_temp(held(), pass));
    }
}

/// Called after everything is drawn: note whether a field outside the dialogs has the keyboard.
pub(crate) fn end_escape(ctx: &Context) {
    let dialogs: Vec<LayerId> = ctx.data(|d| d.get_temp(known())).unwrap_or_default();
    let outside =
        ctx.text_edit_focused() && ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)).is_some_and(|r| !dialogs.contains(&r.layer_id));
    ctx.data_mut(|d| d.insert_temp(field(), outside));
}

/// Whether no other dialog on screen is above `layer`.
pub(super) fn on_top(ctx: &Context, layer: LayerId) -> bool {
    let dialogs: Vec<LayerId> = ctx.data(|d| d.get_temp(known())).unwrap_or_default();
    ctx.memory(|m| {
        let order: Vec<LayerId> = m.layer_ids().collect();
        order.iter().rev().find(|l| dialogs.contains(l) && m.areas().visible_last_frame(l)).is_none_or(|top| *top == layer)
    })
}

/// Called before the panels and the shortcut keys: with a dialog up, Esc is kept for it.
pub(crate) fn claim_escape(ctx: &Context) {
    let dialogs: Vec<LayerId> = ctx.data(|d| d.get_temp(known())).unwrap_or_default();
    let up = ctx.memory(|m| dialogs.iter().any(|l| m.areas().visible_last_frame(l)));
    if up && !is_held(ctx) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        let pass = ctx.cumulative_pass_nr();
        ctx.data_mut(|d| d.insert_temp(claimed(), pass));
    }
}

/// Whether Esc was pressed for the dialog on `layer`. The press is used up.
pub(crate) fn escape(ctx: &Context, layer: LayerId) -> bool {
    ctx.data_mut(|d| {
        let dialogs = d.get_temp_mut_or_default::<Vec<LayerId>>(known());
        if !dialogs.contains(&layer) {
            dialogs.push(layer);
        }
    });
    if is_held(ctx) || !on_top(ctx, layer) {
        return false;
    }
    let pass = ctx.cumulative_pass_nr();
    let kept = ctx.data_mut(|d| {
        let kept = d.get_temp::<u64>(claimed()) == Some(pass);
        if kept {
            d.remove::<u64>(claimed());
        }
        kept
    });
    kept || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}
