//! Esc belongs to the dialog on top: nothing behind it acts on the same press.

use egui::{Context, Id, Key, LayerId, Modifiers, Popup};

/// The layers that have asked for Esc, kept between frames.
fn known() -> Id {
    Id::new("dialog-layers")
}

/// The pass in which Esc was taken for a dialog not yet drawn.
fn claimed() -> Id {
    Id::new("dialog-escape")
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
    // An open menu or list closes on Esc first.
    if up && !Popup::is_any_open(ctx) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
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
    if Popup::is_any_open(ctx) || !on_top(ctx, layer) {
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
