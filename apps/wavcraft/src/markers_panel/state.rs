use std::ops::Range;

use egui::{Pos2, Rect};
use wavcraft_core::{Marker, MarkerPick, Markers, Viewport};

use crate::theme;

use super::time_edit::Edge;

/// Which of the panel's buttons are enabled for the picked rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct PickButtons {
    pub(super) delete: bool,
    pub(super) merge: bool,
    pub(super) to_range: bool,
    pub(super) to_point: bool,
}

/// The buttons enabled for the picked markers: Delete for one or more, Merge for two or more,
/// To Range for one point, To Point for one range. Nothing picked enables none.
pub(super) fn buttons_for(markers: &Markers, pick: &MarkerPick) -> PickButtons {
    let picked: Vec<&Marker> = markers.iter().filter(|m| pick.ids.contains(&m.id)).collect();
    let one = match picked[..] {
        [m] => Some(m),
        _ => None,
    };
    PickButtons {
        delete: !picked.is_empty(),
        merge: picked.len() >= 2,
        to_range: one.is_some_and(Marker::is_point),
        to_point: one.is_some_and(|m| !m.is_point()),
    }
}

/// The one-second extent made by To Range. The range is clamped to the file's end.
pub(super) fn point_range(start: u64, rate: u32, len: u64) -> Range<u64> {
    let end = start.saturating_add(u64::from(rate)).min(len);
    start.min(end)..end
}

/// A marker being dragged in the ruler: the move is applied (one history step) on release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drag {
    pub id: u64,
    /// Frames from the marker's start to where it was grabbed.
    offset: i64,
    /// Where the marker would start now.
    pub start: u64,
}

/// What the panel changed that the window must act on.
#[derive(Default)]
pub struct PanelOut {
    /// A double-click went to markers: make this the time selection (a point is the cursor).
    pub select: Option<Range<u64>>,
    /// The columns changed: save the settings.
    pub columns_changed: bool,
    /// The Add button was clicked: the window runs Add Marker, at the playhead.
    pub add: bool,
}

#[derive(Default)]
pub struct MarkersUi {
    pub pick: MarkerPick,
    /// The marker whose name is being typed, and the text so far.
    pub(super) renaming: Option<(u64, String)>,
    pub(super) focus_rename: bool,
    /// When a click opened the rename (input time), so the second half of a double-click that
    /// lands in the new editor still goes to the row.
    pub(super) rename_opened: Option<f64>,
    /// The time being typed into a Start or End cell: (marker id, which edge, text so far). Empty
    /// text shows the cell's current time as a hint.
    pub(super) typing: Option<(u64, Edge, String)>,
    pub(super) focus_typing: bool,
    /// When a click opened the typed edit (input time), as `rename_opened` does for a rename.
    pub(super) typing_opened: Option<f64>,
    /// The description being typed for the one picked marker: (id, text so far).
    pub(super) desc_edit: Option<(u64, String)>,
    pub drag: Option<Drag>,
    /// Add Marker's key as the keymap writes it, for the Add button's hint; empty when it has none.
    pub add_keys: String,
    /// How tall the action bar under the table was last frame, so the table leaves room for it.
    pub(super) bar_height: f32,
}

impl MarkersUi {
    pub fn new() -> MarkersUi {
        MarkersUi::default()
    }

    /// Go to row `index` (the MARKER select control verb, and a double-click in the panel): picks,
    /// and returns the selection it makes.
    pub fn click(&mut self, markers: &Markers, index: usize, shift: bool, ctrl: bool) -> Option<Range<u64>> {
        self.pick.click(markers, index, shift, ctrl);
        self.pick.span(markers)
    }

    /// A click on a cell of row `index` in the panel (`name` says it was the Name cell). A
    /// double-click goes to the row: picks it and returns the selection it makes, and starts no
    /// rename. A single click only picks, and returns `None`. A plain single click on the Name of
    /// the row that is already the only picked one starts renaming it (a click on any other cell
    /// of that row only picks it).
    pub fn row_click(&mut self, markers: &Markers, index: usize, shift: bool, ctrl: bool, double: bool, name: bool) -> Option<Range<u64>> {
        let id = markers.id_at(index)?;
        if double {
            // The first click of a double-click on the picked row may have started a rename.
            if self.renaming.as_ref().is_some_and(|(r, _)| *r == id) {
                self.renaming = None;
            }
            return self.click(markers, index, shift, ctrl);
        }
        if name && !shift && !ctrl && self.pick.ids == [id] {
            let name = markers.iter().find(|m| m.id == id).map(|m| m.name.clone()).unwrap_or_default();
            self.renaming = Some((id, name));
            self.focus_rename = true;
            self.typing = None;
            return None;
        }
        self.renaming = None;
        self.pick.click(markers, index, shift, ctrl);
        None
    }

    /// The marker whose flag is under `pos` in the ruler, if any: within the theme's handle grab
    /// of it (6 px, or 22 px with Large controls on).
    pub fn handle_at(&self, markers: &Markers, view: &Viewport, ruler: Rect, pos: Pos2) -> Option<u64> {
        if !ruler.contains(pos) {
            return None;
        }
        let grab = theme::metrics().handle_grab;
        markers.iter().rev().find(|m| (ruler.left() + view.x_of(m.start as f64) - pos.x).abs() <= grab).map(|m| m.id)
    }

    /// Start dragging marker `id`, grabbed at `frame`.
    pub fn start_drag(&mut self, markers: &Markers, id: u64, frame: u64) {
        if let Some(m) = markers.iter().find(|m| m.id == id) {
            self.drag = Some(Drag { id, offset: frame as i64 - m.start as i64, start: m.start });
        }
    }

    /// The pointer is at `frame`.
    pub fn drag_to(&mut self, frame: u64) {
        if let Some(d) = self.drag.as_mut() {
            d.start = (frame as i64 - d.offset).max(0) as u64;
        }
    }

    /// The markers as drawn: with the dragged one where it would land.
    pub fn shown(&self, markers: &Markers, len: u64) -> Markers {
        match self.drag {
            Some(d) => markers.with_moved(d.id, d.start, len).unwrap_or_else(|| markers.clone()),
            None => markers.clone(),
        }
    }
}
