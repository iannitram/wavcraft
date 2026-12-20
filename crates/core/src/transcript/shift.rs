//! Edit-shift projection and pixel lane box calculation for [`Transcript`].

use std::ops::Range;

use super::types::{Transcript, Word};
use crate::markers::Shift;

/// The frames of `w` once `range` is replaced by `len` frames; None when the word lies wholly
/// inside a non-empty `range`. An empty `range` is an insert at its start: a word starting there
/// moves, and a word spanning it grows.
fn after_edit(w: &Word, range: &Range<u64>, len: u64) -> Option<(u64, u64)> {
    let n = range.end - range.start;
    if n == 0 {
        let start = if w.start < range.start { w.start } else { w.start + len };
        let end = if w.end <= range.start { w.end } else { w.end + len };
        return Some((start, end));
    }
    if w.start >= range.start && w.end <= range.end {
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
    Some((map(w.start, true), map(w.end, false)))
}

impl Transcript {
    /// A copy with the words an edit leaves at the frames it moves them to, in the same rules as
    /// [`crate::markers::Markers::moved_by`]: a word wholly inside a removed range goes, one that
    /// straddles an edge is cut to what is left, a later word moves with the audio. An insert at a
    /// word's start moves that word, and a word spanning the insert grows. A crop keeps only the
    /// words inside its range, cut to it.
    pub fn moved_by(&self, shift: &Shift) -> Transcript {
        let words = self
            .words
            .iter()
            .filter_map(|w| {
                let (start, end) = match shift {
                    Shift::None => (w.start, w.end),
                    Shift::Delete(r) => after_edit(w, r, 0)?,
                    Shift::Insert { at, len } => after_edit(w, &(*at..*at), *len)?,
                    Shift::Replace { range, len } => after_edit(w, range, *len)?,
                    Shift::Crop(r) => {
                        if w.end <= r.start || w.start >= r.end {
                            return None;
                        }
                        (w.start.max(r.start) - r.start, w.end.min(r.end) - r.start)
                    }
                };
                Some(Word { text: w.text.clone(), start, end })
            })
            .collect();
        Transcript { version: self.version, sample_rate: self.sample_rate, words }
    }
}

/// `t` with every shift in `shifts` folded in, in order. A [`Shift::None`] leaves the
/// transcript exactly as it was; an empty list returns `t` unchanged. This is the same
/// result as calling [`Transcript::moved_by`] once per shift.
pub fn fold_shifts(t: &Transcript, shifts: &[Shift]) -> Transcript {
    let mut out = t.clone();
    for shift in shifts {
        if matches!(shift, Shift::None) {
            continue;
        }
        out = out.moved_by(shift);
    }
    out
}

/// The pixel boxes of the words a transcript lane `width_px` wide shows for the frames
/// `view_start..view_end`: one `(x0, x1, index)` per word that overlaps the view, in word
/// order, with the clipped edge at the lane edge. A word wholly outside the view, an empty
/// view and a zero width give no box.
pub fn lane_boxes(words: &[Word], view_start: u64, view_end: u64, width_px: u32) -> Vec<(u32, u32, usize)> {
    if view_end <= view_start || width_px == 0 {
        return Vec::new();
    }
    let span = u128::from(view_end - view_start);
    let width = u128::from(width_px);
    let x = |frame: u64| ((u128::from(frame - view_start) * width) / span) as u32;
    words
        .iter()
        .enumerate()
        .filter(|(_, w)| w.end > view_start && w.start < view_end)
        .map(|(index, w)| (x(w.start.max(view_start)), x(w.end.min(view_end)), index))
        .collect()
}
