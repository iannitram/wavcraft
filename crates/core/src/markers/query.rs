//! Read-only position and selection queries over [`Markers`].

use std::ops::Range;

use super::Markers;

impl Markers {
    /// The start of the first marker strictly after `frame`.
    pub fn next_after(&self, frame: u64) -> Option<u64> {
        self.list.iter().map(|m| m.start).find(|&s| s > frame)
    }

    /// The start of the last marker strictly before `frame`.
    pub fn prev_before(&self, frame: u64) -> Option<u64> {
        self.list.iter().map(|m| m.start).rev().find(|&s| s < frame)
    }

    /// Ids of the markers the selection touches: a point at a frame in `sel` (both ends count, so
    /// a cursor finds a marker exactly there), or a range that overlaps `sel`.
    pub fn touched(&self, sel: &Range<u64>) -> Vec<u64> {
        self.list.iter().filter(|m| m.start <= sel.end && m.end.max(m.start) >= sel.start).map(|m| m.id).collect()
    }

    /// [`Markers::touched`], only the point markers (`points`) or only the range markers.
    pub fn touched_kind(&self, sel: &Range<u64>, points: bool) -> Vec<u64> {
        let ids = self.touched(sel);
        self.list.iter().filter(|m| ids.contains(&m.id) && m.is_point() == points).map(|m| m.id).collect()
    }

    /// The id of the marker at position `index` in list order.
    pub fn id_at(&self, index: usize) -> Option<u64> {
        self.list.get(index).map(|m| m.id)
    }

    /// The position of marker `id` in list order.
    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.list.iter().position(|m| m.id == id)
    }
}
