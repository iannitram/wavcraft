//! The playlist (A188-A190): marker ranges arranged to play in any order, each with a loop count.
//!
//! Items refer to markers by id, so a rename or a move follows through; [`Playlist::sequence`]
//! turns the list into the frame ranges to play, in order, each repeated for its loops. A marker
//! that is gone, or a point marker (no length), contributes nothing. The playlist belongs to the
//! open session of the window (it is not part of the undo history and is not yet stored in the WAV).

use std::ops::Range;

use crate::markers::Markers;

#[cfg(test)]
mod tests;

/// The most times one item may repeat.
pub const MAX_LOOPS: u32 = 999;

/// One entry: a marker (by id) and how many times to play its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub marker: u64,
    pub loops: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Playlist {
    items: Vec<Item>,
}

impl Playlist {
    /// Create an empty `Playlist`.
    pub fn new() -> Playlist {
        Playlist::default()
    }

    /// Return the ordered slice of playlist entries.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Return the number of entries in the playlist.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Return `true` if the playlist contains no entries.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Append `marker` with `loops` repeats (clamped to 1..=[`MAX_LOOPS`]).
    pub fn add(&mut self, marker: u64, loops: u32) {
        self.items.push(Item { marker, loops: loops.clamp(1, MAX_LOOPS) });
    }

    /// Remove item `index`. Whether there was one.
    pub fn remove(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            self.items.remove(index);
            true
        } else {
            false
        }
    }

    /// Move item `from` so that it ends up at position `to`. False if either is out of range.
    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        if from >= self.items.len() || to >= self.items.len() {
            return false;
        }
        let item = self.items.remove(from);
        self.items.insert(to, item);
        true
    }

    /// Set item `index`'s loop count (clamped to 1..=[`MAX_LOOPS`]). False if there is no such item.
    pub fn set_loops(&mut self, index: usize, loops: u32) -> bool {
        match self.items.get_mut(index) {
            Some(item) => {
                item.loops = loops.clamp(1, MAX_LOOPS);
                true
            }
            None => false,
        }
    }

    /// Remove all entries from the playlist.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// The frame ranges to play, in order: each item's range once per loop. Ranges are clipped
    /// to `frames`; those left empty are skipped.
    pub fn sequence(&self, markers: &Markers, frames: u64) -> Vec<Range<u64>> {
        let mut out = Vec::new();
        for item in &self.items {
            let Some(m) = markers.iter().find(|m| m.id == item.marker) else { continue };
            let range = m.start.min(frames)..m.end.min(frames);
            if range.start < range.end {
                out.extend(std::iter::repeat_n(range, item.loops as usize));
            }
        }
        out
    }
}
