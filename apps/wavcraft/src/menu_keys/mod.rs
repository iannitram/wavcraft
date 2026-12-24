//! An open menu is walked with the keyboard: Up and Down move through its rows, Right opens a
//! submenu and Left closes it, Left and Right also go to the next menu on the bar, Enter runs the
//! row and Esc closes one level. The keys are taken out of the frame before anything else reads them.

mod input;
mod keys;
mod levels;

use egui::{Id, Response, Ui};

pub use keys::before_draw;
pub use levels::after_draw;

/// What is remembered between frames.
#[derive(Clone, Default)]
struct State {
    /// The open menus as last drawn, the root first.
    levels: Vec<levels::Level>,
    /// The menu bar's buttons, left to right.
    bar: Vec<Id>,
    /// A menu (by its layer) that gets the highlight on its first row once drawn, and the frames left to wait.
    enter: Option<(Id, u8)>,
    /// The highlighted row.
    row: Option<Id>,
    /// A row to scroll into view.
    reveal: Option<Id>,
    /// A row was run: close the menus once it has been drawn.
    ran: bool,
    /// A menu that stays open when one of its rows is clicked.
    stays: Option<Id>,
}

/// The stored state's id.
fn state_id() -> Id {
    Id::new("menu-keys")
}

/// Change the stored state.
fn with<R>(ctx: &egui::Context, change: impl FnOnce(&mut State) -> R) -> R {
    ctx.data_mut(|d| change(d.get_temp_mut_or_default::<State>(state_id())))
}

/// Forget the menu bar's buttons before it is drawn again.
pub fn start_bar(ctx: &egui::Context) {
    with(ctx, |s| s.bar.clear());
}

/// A menu of the menu bar: Left and Right step between these.
pub fn bar_menu<R>(ui: &mut Ui, label: impl Into<egui::WidgetText>, body: impl FnOnce(&mut Ui) -> R) -> Response {
    let response = ui.menu_button(label.into(), body).response;
    with(ui.ctx(), |s| s.bar.push(response.id));
    response
}

/// Say that the popup `menu` stays open after a click on one of its rows, so Enter leaves it open too.
pub fn stays_open(ctx: &egui::Context, menu: Id) {
    with(ctx, |s| s.stays = Some(menu));
}

/// Inside a menu's scroll area, after its rows: bring the row the keyboard moved to into view.
pub fn reveal(ui: &Ui) {
    let Some(row) = with(ui.ctx(), |s| s.reveal) else { return };
    if let Some(r) = ui.ctx().read_response(row).filter(|r| r.layer_id == ui.layer_id()) {
        ui.scroll_to_rect_animation(r.rect, None, egui::style::ScrollAnimation::none());
        with(ui.ctx(), |s| s.reveal = None);
    }
}
