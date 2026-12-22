//! Markers (A170): point markers and range markers with a name and a position in frames. A
//! [`Markers`] list is part of the document state ([`crate::DocState`]), so undo and redo bring
//! it back with the audio. Edits move them (A182: [`Markers::moved_by`]); a WAV file stores them
//! as `cue ` and `LIST`/`adtl` chunks (A183: [`Markers::to_wav_chunks`], [`Markers::from_wav_chunks`]).

mod codec;
mod edit;
mod names;
mod pick;
mod query;
mod shift;
#[cfg(test)]
mod tests;

use std::ops::Range;

pub use pick::MarkerPick;
pub use shift::Shift;

/// The `n`th default marker name.
fn numbered(n: u64) -> String {
    format!("Marker {n:02}")
}

/// One marker. A point marker has `end == start`; a range marker has `end > start`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    /// Stable within one document: never reused, kept by undo and redo.
    pub id: u64,
    pub name: String,
    /// First frame (the position of a point marker).
    pub start: u64,
    /// Frame just past the range (equal to `start` for a point marker).
    pub end: u64,
    /// Free text shown in the Markers panel; a WAV keeps it in a `note` sub-chunk of `LIST`/`adtl`.
    pub description: String,
    /// 0 for none, else 1..=[`PALETTE`].len(): an entry of [`PALETTE`]. Kept in the document and
    /// its undo history only; no file format here has a place for it.
    pub color: u8,
}

/// The marker colours (a small fixed set): name and RGB. Colour `n` is `PALETTE[n - 1]`.
pub const PALETTE: [(&str, [u8; 3]); 6] = [
    ("Red", [230, 80, 80]),
    ("Orange", [240, 150, 50]),
    ("Green", [90, 190, 100]),
    ("Teal", [60, 180, 190]),
    ("Blue", [90, 130, 235]),
    ("Violet", [170, 110, 220]),
];

impl Marker {
    /// Whether this marker is a point marker (`end <= start`).
    pub fn is_point(&self) -> bool {
        self.end <= self.start
    }

    /// The frame range covered by this marker (empty for a point marker).
    pub fn range(&self) -> Range<u64> {
        self.start..self.end.max(self.start)
    }
}

/// The markers of one document state, ordered by start (then id).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Markers {
    pub(super) list: Vec<Marker>,
    pub(super) next_id: u64,
}

impl Markers {
    /// Create an empty marker list.
    pub fn new() -> Markers {
        Markers::default()
    }

    /// Whether the list contains no markers.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The number of markers in the list.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// An iterator over the markers in list order.
    pub fn iter(&self) -> std::slice::Iter<'_, Marker> {
        self.list.iter()
    }

    /// The id the next added marker gets (the store never reuses one).
    pub fn next_id(&self) -> u64 {
        self.next_id
    }

    /// The markers as a slice in list order.
    pub fn as_slice(&self) -> &[Marker] {
        &self.list
    }

    /// The default name of the next marker: "Marker 01", "Marker 02", … (the first not taken).
    pub fn default_name(&self) -> String {
        (1u64..).map(numbered).find(|name| self.list.iter().all(|m| &m.name != name)).unwrap_or_default()
    }

    /// Markers from `(name, start, end)` triples (ids are made here, in order).
    pub fn from_items(items: Vec<(String, u64, u64)>) -> Markers {
        let mut out = Markers::new();
        for (name, start, end) in items {
            out.list.push(Marker { id: out.next_id, name, start, end: end.max(start), description: String::new(), color: 0 });
            out.next_id += 1;
        }
        out.list.sort_by_key(|m| (m.start, m.id));
        out
    }

    /// Markers as they were stored: the ids are kept as given (they are stable across undo), the
    /// list is ordered by (start, id), and the next id is `next_id` or past the highest id given,
    /// whichever is larger.
    pub fn from_raw(mut list: Vec<Marker>, next_id: u64) -> Markers {
        list.sort_by_key(|m| (m.start, m.id));
        let next_id = list.iter().map(|m| m.id.saturating_add(1)).max().unwrap_or(0).max(next_id);
        Markers { list, next_id }
    }
}
