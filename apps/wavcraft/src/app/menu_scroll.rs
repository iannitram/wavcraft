//! Tall menus scroll instead of running off the window, and an open menu keeps the keys.

use crate::theme;

/// Draw a menu's body in a vertical scroll area that ends above the window's bottom edge.
pub(super) fn scrolling<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let m = theme::metrics();
    let room = (ui.ctx().content_rect().bottom() - ui.cursor().top() - m.space_l).max(m.control_height);
    // A solid bar, drawn whenever rows are cut off; egui's floating one shows only under the pointer.
    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
    // A popup offers only egui's default area height, so ask for the room under the menu.
    let shown = egui::ScrollArea::vertical().max_height(room).min_scrolled_height(room).show(ui, |ui| {
        let inner = body(ui);
        crate::menu_keys::reveal(ui);
        inner
    });
    shown.inner
}

/// Whether a menu (or other popup) is open: keys must not reach the file behind it.
pub(super) fn holds_keys(ctx: &egui::Context) -> bool {
    egui::Popup::is_any_open(ctx)
}
