//! Transcript-driven range and filler deletion edits.

use std::ops::Range;

use crate::cut_edges::{Reach, quiet_ranges};
use crate::doc::DocState;
use crate::doc::edit::{self, Change, ChannelMask, Crossfades, Edit, EditError};
use crate::markers::Shift;

/// Delete the words from `first` through `last`, inclusive, as one ordinary edit. The indices
/// may be dragged in either direction; an invalid index gives the empty range and a no-op edit.
/// Keeps exact `range_of` bounds (no quiet-edge snapping).
pub fn delete_words(doc: &DocState, first: usize, last: usize, crossfades: Crossfades) -> Result<Edit, EditError> {
    let range = doc.transcript().map_or(0..0, |transcript| transcript.range_of(first, last));
    delete_ranges(doc, &[range], crossfades, edit::DELETE)
}

/// Delete the words from `first` through `last`, inclusive, snapping each cut edge to the
/// quietest nearby zero crossing via [`cut_edges::quiet_ranges`](crate::cut_edges::quiet_ranges)
/// at `Reach::at_rate(doc.sample_rate())` so cuts avoid mid-phoneme clicks.
pub fn delete_words_quiet(doc: &DocState, first: usize, last: usize, crossfades: Crossfades) -> Result<Edit, EditError> {
    let range = doc.transcript().map_or(0..0, |transcript| transcript.range_of(first, last));
    delete_ranges_quiet(doc, &[range], &Reach::at_rate(doc.sample_rate()), crossfades, edit::DELETE)
}

/// Filter empty ranges, sort by start, and reject overlapping ranges.
fn validate_non_overlapping(ranges: &[Range<u64>]) -> Result<Vec<Range<u64>>, EditError> {
    let mut cuts: Vec<Range<u64>> = ranges.iter().filter(|r| r.start < r.end).cloned().collect();
    cuts.sort_by_key(|r| r.start);
    for (a, b) in cuts.iter().zip(cuts.iter().skip(1)) {
        if b.start < a.end {
            return Err(EditError::Unsupported(format!("ranges {}..{} and {}..{} overlap", a.start, a.end, b.start, b.end)));
        }
    }
    Ok(cuts)
}

/// Reads only the short `frames` window across all channels summed to mono (never loads the
/// whole document into RAM).
fn read_mono_window(doc: &DocState, frames: Range<u64>) -> Option<Vec<f32>> {
    let len = usize::try_from(frames.end.checked_sub(frames.start)?).ok()?;
    let channels = doc.channel_count();
    if len == 0 || channels == 0 {
        return None;
    }
    let mut mono = vec![0.0f32; len];
    let mut scratch = vec![0.0f32; len];
    for ch in 0..channels {
        let got = doc.read(ch, frames.start, &mut scratch).ok()?;
        if got != len {
            return None;
        }
        for (dst, src) in mono.iter_mut().zip(scratch.iter()) {
            *dst += *src;
        }
    }
    Some(mono)
}

/// Cut several ranges from every channel as one [`Edit`], the way Delete Silence does, so
/// removing every filler is one History step (L4.3, #1060). The ranges may come in any order and
/// empty ranges are ignored: the rest are sorted by start, refused with
/// [`EditError::Unsupported`] when two overlap (touching edges do not overlap), and cut last to
/// first through [`edit::delete`] so the frame numbers of the cuts still to come stay true. The
/// result is a no-op edit when no non-empty range is left.
pub fn delete_ranges(doc: &DocState, ranges: &[Range<u64>], crossfades: Crossfades, label: &str) -> Result<Edit, EditError> {
    let cuts = validate_non_overlapping(ranges)?;
    let mut state = doc.clone();
    let mut shifts: Vec<Shift> = Vec::new();
    for r in cuts.iter().rev() {
        let e = edit::delete(&state, r.clone(), ChannelMask::ALL, crossfades)?;
        shifts.extend(e.shifts);
        state = e.state;
    }
    let change = cuts.first().map_or(Change::None, |r| Change::LengthFrom { frame: r.start });
    Ok(Edit { state, label: label.to_string(), change, shifts })
}

/// Variant of [`delete_ranges`] that snaps each cut edge through
/// [`cut_edges::quiet_ranges`](crate::cut_edges::quiet_ranges) using `reach` before cutting
/// last to first (L3.6). Passing `Reach::zero()` preserves exact un-snapped bounds.
pub fn delete_ranges_quiet(doc: &DocState, ranges: &[Range<u64>], reach: &Reach, crossfades: Crossfades, label: &str) -> Result<Edit, EditError> {
    let cuts = validate_non_overlapping(ranges)?;
    if cuts.is_empty() {
        return Ok(Edit::noop(doc, label));
    }
    let snapped = quiet_ranges(&cuts, doc.len_frames(), reach, |frames| read_mono_window(doc, frames));
    delete_ranges(doc, &snapped, crossfades, label)
}

/// Remove the transcript words at `indices` (for example from [`filler::fillers`] or
/// [`filler::repeats`]) in one undoable edit with quiet-edge splice snapping (L3.6). Adjacent
/// selected words are merged before snapping so consecutive fillers do not snap an internal edge.
pub fn delete_fillers(doc: &DocState, indices: &[usize], crossfades: Crossfades, label: &str) -> Result<Edit, EditError> {
    delete_fillers_and_ranges(doc, indices, &[], crossfades, label)
}

/// [`delete_fillers`] with extra frame `ranges` cut in the same one edit (the finder's pause rows,
/// L4.5): words and ranges that touch or overlap are merged before the quiet-edge snapping.
pub fn delete_fillers_and_ranges(
    doc: &DocState,
    indices: &[usize],
    ranges: &[Range<u64>],
    crossfades: Crossfades,
    label: &str,
) -> Result<Edit, EditError> {
    let Some(transcript) = doc.transcript() else {
        return Ok(Edit::noop(doc, label));
    };
    let mut all: Vec<Range<u64>> = indices
        .iter()
        .filter_map(|&i| transcript.words.get(i))
        .map(|w| w.start..w.end)
        .chain(ranges.iter().cloned())
        .filter(|r| r.start < r.end)
        .collect();
    all.sort_unstable_by_key(|r| (r.start, r.end));
    let mut merged: Vec<Range<u64>> = Vec::with_capacity(all.len());
    for r in all {
        if let Some(prev) = merged.last_mut()
            && r.start <= prev.end
        {
            prev.end = prev.end.max(r.end);
        } else {
            merged.push(r);
        }
    }
    delete_ranges_quiet(doc, &merged, &Reach::at_rate(doc.sample_rate()), crossfades, label)
}
