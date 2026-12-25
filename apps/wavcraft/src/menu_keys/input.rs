//! What the keys of an open menu read from and put into egui's input.

use egui::accesskit::{Action, ActionRequest, TreeId};
use egui::{Context, Event, FocusDirection, Id, Key, PointerState};

use super::levels::Level;

/// Take the menu's keys out of this frame's input; the presses, in order. A text field in a menu
/// keeps Left, Right, Enter and Space.
pub(super) fn take(ctx: &Context) -> Vec<Key> {
    let typing = ctx.text_edit_focused();
    if !typing {
        // Enter is the menu's, so a dialog behind an open list fills no button for it.
        crate::dialog::enter_is_elsewhere(ctx);
    }
    let mine = |key: Key| match key {
        Key::ArrowUp | Key::ArrowDown | Key::Escape => true,
        Key::ArrowLeft | Key::ArrowRight | Key::Enter | Key::Space => !typing,
        _ => false,
    };
    let mut pressed = Vec::new();
    ctx.input_mut(|i| {
        i.events.retain(|e| match e {
            Event::Key { key, pressed: down, .. } if mine(*key) => {
                if *down {
                    pressed.push(*key);
                }
                false
            }
            _ => true,
        });
    });
    // egui also moves the focus with the arrows, by where things are: the rows' order rules here.
    if !pressed.is_empty() {
        ctx.memory_mut(|m| m.move_focus(FocusDirection::None));
    }
    pressed
}

/// A pointer resting on a menu would open and close submenus under the keyboard: forget it until it
/// moves again.
pub(super) fn hide_pointer(ctx: &Context, levels: &[Level]) {
    let Some(pos) = ctx.pointer_hover_pos() else { return };
    if ctx.layer_id_at(pos).is_some_and(|at| levels.iter().any(|l| l.layer == at)) {
        ctx.input_mut(|i| i.pointer = PointerState::default());
    }
}

/// Ask egui to click the widget `id` when it is drawn in this frame.
pub(super) fn click(ctx: &Context, id: Id) {
    ask(ctx, id, Action::Click);
}

/// Ask the scroll area around the row `id` to bring it into view, when it is cut off. Any list
/// that scrolls obeys this, so combo box lists need no code of their own.
pub(super) fn reveal(ctx: &Context, id: Id) {
    let cut = ctx.read_response(id).is_some_and(|r| r.interact_rect.height() < r.rect.height() - 0.5);
    if cut {
        ask(ctx, id, Action::ScrollIntoView);
    }
}

/// Send the widget `id` the request a screen reader would make.
fn ask(ctx: &Context, id: Id, action: Action) {
    let request = ActionRequest { action, target_node: id.accesskit_id(), target_tree: TreeId::ROOT, data: None };
    ctx.input_mut(|i| i.events.push(Event::AccessKitActionRequest(request)));
}
