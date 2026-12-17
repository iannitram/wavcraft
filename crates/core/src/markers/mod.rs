//! Markers (A170): point markers and range markers with a name and a position in frames. A
//! [`Markers`] list is part of the document state ([`crate::DocState`]), so undo and redo bring
//! it back with the audio. Edits move them (A182: [`Markers::moved_by`]); a WAV file stores them
//! as `cue ` and `LIST`/`adtl` chunks (A183: [`Markers::to_wav_chunks`], [`Markers::from_wav_chunks`]).

mod codec;
mod pick;
mod shift;
#[cfg(test)]
mod tests;

use std::ops::Range;

pub use pick::MarkerPick;
pub use shift::Shift;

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
    pub fn is_point(&self) -> bool {
        self.end <= self.start
    }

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
    pub fn new() -> Markers {
        Markers::default()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Marker> {
        self.list.iter()
    }

    /// The id the next added marker gets (the store never reuses one).
    pub fn next_id(&self) -> u64 {
        self.next_id
    }

    pub fn as_slice(&self) -> &[Marker] {
        &self.list
    }

    /// The default name of the next marker: "Marker 01", "Marker 02", … (the first not taken).
    pub fn default_name(&self) -> String {
        (1u64..).map(|n| format!("Marker {n:02}")).find(|name| self.list.iter().all(|m| &m.name != name)).unwrap_or_default()
    }

    /// A copy with a marker added over `range` (a point when empty), named `name` or by default.
    /// None when a marker with exactly this position and extent exists already.
    pub fn with_added(&self, range: Range<u64>, name: Option<&str>) -> Option<Markers> {
        let (start, end) = (range.start, range.end.max(range.start));
        if self.list.iter().any(|m| m.start == start && m.end.max(m.start) == end) {
            return None;
        }
        let mut out = self.clone();
        let name = name.map_or_else(|| self.default_name(), str::to_string);
        out.list.push(Marker { id: out.next_id, name, start, end, description: String::new(), color: 0 });
        out.next_id += 1;
        out.list.sort_by_key(|m| (m.start, m.id));
        Some(out)
    }

    /// The start of the first marker strictly after `frame`.
    pub fn next_after(&self, frame: u64) -> Option<u64> {
        self.list.iter().map(|m| m.start).find(|&s| s > frame)
    }

    /// The start of the last marker strictly before `frame`.
    pub fn prev_before(&self, frame: u64) -> Option<u64> {
        self.list.iter().map(|m| m.start).rev().find(|&s| s < frame)
    }

    /// A copy with every position held to `len` frames (after an edit shortened the document).
    /// None when nothing needs it.
    pub fn clamped(&self, len: u64) -> Option<Markers> {
        if self.list.iter().all(|m| m.start <= len && m.end <= len) {
            return None;
        }
        let mut out = self.clone();
        for m in &mut out.list {
            m.start = m.start.min(len);
            m.end = m.end.min(len);
        }
        out.list.sort_by_key(|m| (m.start, m.id));
        Some(out)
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

    /// A copy with every start and end passed through `f` (ids and names kept): a change of
    /// sample rate re-expresses the positions with the same ids.
    pub fn map_positions(&self, f: impl Fn(u64) -> u64) -> Markers {
        let mut out = self.clone();
        for m in &mut out.list {
            m.start = f(m.start);
            m.end = f(m.end).max(m.start);
        }
        out.list.sort_by_key(|m| (m.start, m.id));
        out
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

    /// A copy without the markers `ids`; None when none of them exists.
    pub fn without(&self, ids: &[u64]) -> Option<Markers> {
        if !self.list.iter().any(|m| ids.contains(&m.id)) {
            return None;
        }
        let mut out = self.clone();
        out.list.retain(|m| !ids.contains(&m.id));
        Some(out)
    }

    /// A copy where marker `id` covers `range` (a point when empty). None when it is unknown, is
    /// already exactly that, or another marker has exactly that extent.
    pub fn with_extent(&self, id: u64, range: Range<u64>) -> Option<Markers> {
        let (start, end) = (range.start, range.end.max(range.start));
        let at = self.list.iter().position(|m| m.id == id)?;
        let same = |m: &Marker| m.start == start && m.end.max(m.start) == end;
        if same(&self.list[at]) || self.list.iter().any(|m| m.id != id && same(m)) {
            return None;
        }
        let mut out = self.clone();
        out.list[at].start = start;
        out.list[at].end = end;
        out.list.sort_by_key(|m| (m.start, m.id));
        Some(out)
    }

    /// This list with marker `id` named `name` (an empty name is refused; `None`: no change).
    pub fn with_renamed(&self, id: u64, name: &str) -> Option<Markers> {
        let name = name.trim();
        let at = self.list.iter().position(|m| m.id == id)?;
        if name.is_empty() || self.list[at].name == name {
            return None;
        }
        let mut out = self.clone();
        out.list[at].name = name.to_string();
        Some(out)
    }

    /// Marker `id` moved so its start is `start`, keeping its length, held inside `0..=len`
    /// (`None`: no marker, no change, or another marker is exactly there).
    pub fn with_moved(&self, id: u64, start: u64, len: u64) -> Option<Markers> {
        let m = self.list.iter().find(|m| m.id == id)?;
        let span = m.end.max(m.start) - m.start;
        let start = start.min(len.saturating_sub(span));
        self.with_extent(id, start..start + span)
    }

    /// The id of the marker at position `index` in list order.
    pub fn id_at(&self, index: usize) -> Option<u64> {
        self.list.get(index).map(|m| m.id)
    }

    /// The position of marker `id` in list order.
    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.list.iter().position(|m| m.id == id)
    }

    /// Merge markers `ids` (two or more that exist) into one range from the earliest start to the
    /// latest end. It keeps the first one's id and colour, joins the names with " + " and the
    /// descriptions (those that are not empty) with " / ". The result is a point only if every
    /// merged marker sat at one frame. None when fewer than two exist, or when another marker
    /// already has exactly the merged extent.
    pub fn merged(&self, ids: &[u64]) -> Option<Markers> {
        let picked: Vec<&Marker> = self.list.iter().filter(|m| ids.contains(&m.id)).collect();
        if picked.len() < 2 {
            return None;
        }
        let start = picked.iter().map(|m| m.start).min()?;
        let end = picked.iter().map(|m| m.end.max(m.start)).max()?;
        if self.list.iter().any(|m| !ids.contains(&m.id) && m.start == start && m.end.max(m.start) == end) {
            return None;
        }
        let names: Vec<&str> = picked.iter().map(|m| m.name.as_str()).collect();
        let descs: Vec<&str> = picked.iter().map(|m| m.description.as_str()).filter(|d| !d.is_empty()).collect();
        let first = picked[0].clone();
        let keep = Marker { id: first.id, name: names.join(" + "), start, end, description: descs.join(" / "), color: first.color };
        let mut out = self.clone();
        out.list.retain(|m| !ids.contains(&m.id));
        out.list.push(keep);
        out.list.sort_by_key(|m| (m.start, m.id));
        Some(out)
    }

    /// This list with marker `id` set to colour `color` (0 clears; above the palette is refused).
    pub fn with_color(&self, id: u64, color: u8) -> Option<Markers> {
        let at = self.list.iter().position(|m| m.id == id)?;
        if usize::from(color) > PALETTE.len() || self.list[at].color == color {
            return None;
        }
        let mut out = self.clone();
        out.list[at].color = color;
        Some(out)
    }

    /// This list with marker `id` given `description` (`None`: unknown marker or no change).
    pub fn with_description(&self, id: u64, description: &str) -> Option<Markers> {
        let at = self.list.iter().position(|m| m.id == id)?;
        if self.list[at].description == description {
            return None;
        }
        let mut out = self.clone();
        out.list[at].description = description.to_string();
        Some(out)
    }
}
