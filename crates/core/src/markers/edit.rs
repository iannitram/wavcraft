//! Pure copy-on-edit transformations over [`Markers`].

use std::ops::Range;

use super::{Marker, Markers, PALETTE};

impl Markers {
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
