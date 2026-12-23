//! Where the amplitude HUD goes: inside the waveform lane, below the time ruler and the fade
//! handles, following the editor until the user drags or pins it.

use egui::{Pos2, Rect, pos2};
use wavcraft_core::fade_handles::HANDLE_HIT_PX;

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

/// Whether the HUD still follows the editor.
#[derive(Default)]
pub(super) struct HudPlacement {
    /// The editor rectangle the HUD was last placed against.
    editor: Option<Rect>,
    /// The user dragged the HUD, so it stays where they left it.
    moved: bool,
}

impl HudPlacement {
    /// The position to force this frame: `pos` when the editor's rectangle changed and the HUD is
    /// neither dragged nor pinned.
    pub(super) fn follow(&mut self, editor: Rect, pinned: bool, pos: Pos2) -> Option<Pos2> {
        let changed = self.editor != Some(editor);
        self.editor = Some(editor);
        (changed && !self.moved && !pinned).then_some(pos)
    }

    /// The user dragged the HUD.
    pub(super) fn user_moved(&mut self) {
        self.moved = true;
    }
}
