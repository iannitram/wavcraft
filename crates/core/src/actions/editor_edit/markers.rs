//! Marker editing methods on [`Editor`].

use std::ops::Range;
use std::sync::Arc;

use super::super::editor::Editor;

impl Editor {
    /// Rename marker `id` (one history step, "Rename Marker"). Returns whether anything changed.
    pub fn rename_marker(&mut self, id: u64, name: &str) -> bool {
        let Some(markers) = self.history.current().markers().with_renamed(id, name) else {
            return false;
        };
        self.history.push_markers("Rename Marker", Arc::new(markers));
        true
    }

    /// Merge markers `ids` into one range (one history step, "Merge Markers", f58). Returns
    /// whether anything changed.
    pub fn merge_markers(&mut self, ids: &[u64]) -> bool {
        let Some(markers) = self.history.current().markers().merged(ids) else {
            return false;
        };
        self.history.push_markers("Merge Markers", Arc::new(markers));
        true
    }

    /// Delete markers `ids` (one history step, "Delete Marker"). Returns whether anything changed.
    pub fn delete_markers(&mut self, ids: &[u64]) -> bool {
        let Some(markers) = self.history.current().markers().without(ids) else {
            return false;
        };
        self.history.push_markers("Delete Marker", Arc::new(markers));
        true
    }

    /// Give marker `id` colour `color` (0 clears; one history step, "Marker Colour", f58).
    pub fn set_marker_color(&mut self, id: u64, color: u8) -> bool {
        let Some(markers) = self.history.current().markers().with_color(id, color) else {
            return false;
        };
        self.history.push_markers("Marker Colour", Arc::new(markers));
        true
    }

    /// Set marker `id`'s description (one history step, "Marker Description", f58).
    pub fn set_marker_description(&mut self, id: u64, text: &str) -> bool {
        let Some(markers) = self.history.current().markers().with_description(id, text) else {
            return false;
        };
        self.history.push_markers("Marker Description", Arc::new(markers));
        true
    }

    /// Move marker `id` so it starts at `start`, keeping its length (one history step,
    /// "Move Marker"). Returns whether anything changed.
    pub fn move_marker(&mut self, id: u64, start: u64) -> bool {
        let Some(markers) = self.history.current().markers().with_moved(id, start, self.len()) else {
            return false;
        };
        self.history.push_markers("Move Marker", Arc::new(markers));
        true
    }

    /// Give marker `id` the extent `range` (an empty range is a point; one history step, "Move
    /// Marker"). A range past the end of the file is refused. Returns whether anything changed.
    pub fn set_marker_extent(&mut self, id: u64, range: Range<u64>) -> bool {
        if range.end.max(range.start) > self.len() {
            return false;
        }
        let Some(markers) = self.history.current().markers().with_extent(id, range) else {
            return false;
        };
        self.history.push_markers("Move Marker", Arc::new(markers));
        true
    }
}
