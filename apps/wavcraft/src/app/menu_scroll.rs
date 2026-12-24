//! Tall menus scroll instead of running off the window, and an open menu keeps the keys.

use crate::theme;

/// Draw a menu's body in a vertical scroll area that ends above the window's bottom edge.
pub(crate) fn scrolling<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let m = theme::metrics();
    let room = (ui.ctx().content_rect().bottom() - ui.cursor().top() - m.space_l).max(m.control_height);
    scroll(ui, room, body)
}

/// Draw `body` in a vertical scroll area no taller than `room`.
fn scroll<R>(ui: &mut egui::Ui, room: f32, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    // A solid bar, drawn whenever rows are cut off; egui's floating one shows only under the pointer.
    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
    // A popup offers only egui's default area height, so ask for the room under the menu.
    egui::ScrollArea::vertical().max_height(room).min_scrolled_height(room).show(ui, body).inner
}

/// The body of a submenu: egui moves it up to fit, so it gets the whole height of the window and
/// scrolls only when it is taller than that.
fn within<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let m = theme::metrics();
    let room = (ui.ctx().content_rect().height() - 2.0 * m.space_l).max(m.control_height);
    scroll(ui, room, body)
}

/// A submenu that scrolls when it is taller than the window.
pub(crate) fn submenu<R>(ui: &mut egui::Ui, label: impl Into<egui::WidgetText>, body: impl FnOnce(&mut egui::Ui) -> R) {
    ui.menu_button(label.into(), |ui| within(ui, body));
}

/// Whether a menu (or other popup) is open: keys must not reach the file behind it.
pub(super) fn holds_keys(ctx: &egui::Context) -> bool {
    egui::Popup::is_any_open(ctx)
}
