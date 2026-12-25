//! What every dialog shares: where it opens, what Esc and the close box do, and its button row
//! (design audit dialogs-17 and dialogs-18).

mod buttons;
mod enter;
mod escape;
mod path;
mod place;

pub(crate) use buttons::{Buttons, Press, has_keyboard};
pub(crate) use enter::{enter_is_elsewhere, enter_is_free, keeps_enter, withhold_enter};
pub(crate) use escape::{begin_escape, claim_escape, end_escape, escape};
pub(crate) use path::path_label;

use egui::{Align2, Context, Id, LayerId, Order, Ui};

/// One dialog window: its title, its id and the layer it is drawn on.
pub(crate) struct Dialog {
    title: String,
    id: Id,
    order: Order,
}

impl Dialog {
    /// A dialog whose id comes from its title.
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        // The id `egui::Window::new` would give it.
        Self { id: Id::new(Some(title.as_str())), title, order: Order::Middle }
    }

    /// Use `id` instead: for two dialogs with one title, or a title that changes.
    pub fn id(mut self, id: Id) -> Self {
        self.id = id;
        self
    }

    /// Draw above the other windows.
    pub fn above(mut self) -> Self {
        self.order = Order::Foreground;
        self
    }

    /// The layer the window is on.
    pub fn layer(&self) -> LayerId {
        LayerId::new(self.order, self.id)
    }

    /// The window: in the middle until the user drags it, and in the middle again at each opening.
    pub fn window<'a>(&self, ctx: &Context) -> egui::Window<'a> {
        let window = egui::Window::new(self.title.clone())
            .id(self.id)
            .order(self.order)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center());
        place::in_middle(ctx, self.id, self.layer(), window)
    }

    /// Draw the window with a close box, which Esc presses too. `true` when either was used:
    /// the caller then does what its Cancel button does.
    pub fn cancelable(self, ctx: &Context, add: impl FnOnce(&mut Ui)) -> bool {
        let mut open = true;
        self.window(ctx).open(&mut open).show(ctx, add);
        let escaped = escape(ctx, self.layer());
        !open || escaped
    }
}
