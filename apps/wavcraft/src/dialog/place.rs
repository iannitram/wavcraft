//! Where a dialog stands: in the middle, also after the window changes size, until the user drags
//! it (design audit dialogs-17).

use egui::{Context, Id, LayerId, Pos2};

/// What is kept of one dialog between frames.
#[derive(Clone, Copy)]
struct Place {
    /// The middle it was last put at.
    centre: Pos2,
    /// The user has dragged it since it opened.
    dragged: bool,
}

/// Open `window` in the middle, and keep it there while the user has not dragged it.
pub(super) fn in_middle<'a>(ctx: &Context, id: Id, layer: LayerId, window: egui::Window<'a>) -> egui::Window<'a> {
    let centre = ctx.content_rect().center();
    let key = id.with("dialog-place");
    // egui remembers where a closed window was: a new opening starts in the middle again.
    let kept = ctx.data(|d| d.get_temp::<Place>(key)).filter(|_| ctx.memory(|m| m.areas().visible_last_frame(&layer)));
    // The title bar, or the whole window where egui lets that be dragged.
    let dragging = ["__title_click", "move"].iter().any(|part| ctx.read_response(id.with(part)).is_some_and(|r| r.dragged()));
    let dragged = kept.is_some_and(|p| p.dragged || dragging);
    ctx.data_mut(|d| d.insert_temp(key, Place { centre, dragged }));
    if dragged || kept.is_some_and(|p| p.centre == centre) {
        return window;
    }
    // With title bar dragging egui puts the old place back over `current_pos`, so this one frame
    // drags the other way.
    window.current_pos(centre).drag_area(egui::WindowDrag::Anywhere)
}
