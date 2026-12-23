//! Where the amplitude HUD goes: inside the waveform lane, below the time ruler and the fade
//! handles, following the editor until the user drags or pins it, and then only clamped to the waveform.

use egui::{Pos2, Rect, pos2};
use wavcraft_core::fade_handles::HANDLE_HIT_PX;
use wavcraft_core::settings::Face;

use crate::theme;

/// The editor's rectangle without the time ruler above and the vertical rulers on the right.
fn waveform_lane(editor: Rect) -> Rect {
    let m = theme::metrics();
    let top = (editor.top() + m.ruler_height).min(editor.bottom());
    let right = (editor.right() - m.amp_ruler_width).max(editor.left());
    Rect::from_min_max(pos2(editor.left(), top), pos2(right, editor.bottom()))
}

/// Place a fresh amplitude HUD at the top middle of the waveform lane, under the fade handles and
/// the channel names, kept inside the editor and clear of the toolbar where the layout permits.
pub(super) fn amplitude_hud_default_rect(editor: Rect, toolbar: Option<Rect>, size: egui::Vec2) -> Rect {
    let margin = theme::metrics().amplitude_hud_inset;
    let lane = waveform_lane(editor);
    let x_max = (lane.right() - size.x - margin).max(editor.left());
    let y_max = (lane.bottom() - size.y - margin).max(editor.top());
    let left = (lane.center().x - size.x * 0.5).clamp(editor.left(), x_max);
    let top = (lane.top() + HANDLE_HIT_PX + margin).clamp(editor.top(), y_max);
    let min = [pos2(left, top), pos2(left, y_max)]
        .into_iter()
        .find(|min| toolbar.is_none_or(|toolbar| !Rect::from_min_size(*min, size).intersects(toolbar)))
        .unwrap_or(pos2(left, top));
    Rect::from_min_size(min, size)
}

/// A HUD at `hud` moved as little as needed to lie inside the editor's waveform lane.
fn clamped(hud: Rect, editor: Rect) -> Pos2 {
    let lane = waveform_lane(editor);
    let x_max = (lane.right() - hud.width()).max(lane.left());
    let y_max = (lane.bottom() - hud.height()).max(lane.top());
    pos2(hud.left().clamp(lane.left(), x_max), hud.top().clamp(lane.top(), y_max))
}

/// Whether the HUD still follows the editor.
#[derive(Default)]
pub(super) struct HudPlacement {
    /// The face and editor rectangle the HUD was last placed against.
    seen: Option<(Face, Rect)>,
    /// The user dragged the HUD, so it stays where they left it.
    moved: bool,
}

impl HudPlacement {
    /// The position to force this frame, when the face or the editor's rectangle changed: `fresh`,
    /// or for a dragged or pinned HUD its own place (`drawn`) clamped into the waveform.
    pub(super) fn follow(&mut self, seen: (Face, Rect), pinned: bool, fresh: Pos2, drawn: Option<Rect>) -> Option<Pos2> {
        if self.seen.replace(seen) == Some(seen) {
            return None;
        }
        if self.moved || pinned { drawn.map(|hud| clamped(hud, seen.1)) } else { Some(fresh) }
    }

    /// The user dragged the HUD.
    pub(super) fn user_moved(&mut self) {
        self.moved = true;
    }
}
