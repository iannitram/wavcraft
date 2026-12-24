//! What every dialog shares: where it opens, what Esc and the close box do, and its button row
//! (design audit dialogs-17 and dialogs-18).

mod buttons;
mod escape;
mod path;

pub(crate) use buttons::{Buttons, Press};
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

    /// The window: in the middle each time it opens, and where the user drags it after that.
    pub fn window<'a>(&self, ctx: &Context) -> egui::Window<'a> {
        let centre = ctx.content_rect().center();
        let layer = self.layer();
        let window = egui::Window::new(self.title.clone())
            .id(self.id)
            .order(self.order)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(centre);
        // egui remembers where a closed window was: a new opening starts in the middle again.
        if ctx.memory(|m| m.areas().visible_last_frame(&layer)) {
            return window;
        }
        // With title bar dragging egui puts the old place back over `current_pos`, so the
        // opening frame drags the other way.
        window.current_pos(centre).drag_area(egui::WindowDrag::Anywhere)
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
