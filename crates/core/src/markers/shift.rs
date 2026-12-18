use std::ops::Range;

use super::Markers;

/// How an edit changed the frame positions of the audio (what markers follow).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shift {
    /// Nothing moved (same length, or only some channels).
    None,
    /// `range` was removed; later audio moved earlier.
    Delete(Range<u64>),
    /// `len` frames were inserted at `at`; later audio moved later.
    Insert { at: u64, len: u64 },
    /// `range` was replaced by `len` frames (a delete, then an insert at its start).
    Replace { range: Range<u64>, len: u64 },
    /// Only `range` was kept.
    Crop(Range<u64>),
}

impl Markers {
    /// A copy with the positions an edit leaves. A marker inside a removed range goes (a point) or
    /// is cut to what is left (a range that overlaps it; one wholly inside goes). A point exactly
    /// where audio is inserted stays; a range that spans it grows. None when nothing changes.
    pub fn moved_by(&self, shift: &Shift) -> Option<Markers> {
        if *shift == Shift::None || self.list.is_empty() {
            return None;
        }
        let mut out = self.clone();
        out.list.retain_mut(|m| {
            let was_point = m.is_point();
            let (s, e) = (m.start, m.end.max(m.start));
            let replace = |range: &Range<u64>, len: u64| -> Option<(u64, u64)> {
                let n = range.end - range.start;
                if n > 0 && ((was_point && s > range.start && s < range.end) || (!was_point && s >= range.start && e <= range.end)) {
                    return None;
                }
                let map = |p: u64, is_start: bool| {
                    if p <= range.start {
                        p
                    } else if p >= range.end {
                        p - n + len
                    } else if is_start {
                        range.start + len
                    } else {
                        range.start
                    }
                };
                Some((map(s, true), map(e, false)))
            };
            let moved = match shift {
                Shift::None => Some((s, e)),
                Shift::Delete(r) => replace(r, 0),
                Shift::Insert { at, len } => replace(&(*at..*at), *len),
                Shift::Replace { range, len } => replace(range, *len),
                Shift::Crop(r) => {
                    if (was_point && (s < r.start || s > r.end)) || (!was_point && (e <= r.start || s >= r.end)) {
                        None
                    } else {
                        Some((s.clamp(r.start, r.end) - r.start, e.clamp(r.start, r.end) - r.start))
                    }
                }
            };
            let Some((ns, ne)) = moved else { return false };
            m.start = ns;
            m.end = if was_point { ns } else { ne };
            true
        });
        out.list.sort_by_key(|m| (m.start, m.id));
        (out != *self).then_some(out)
    }
}
