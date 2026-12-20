//! Delete Silence: trimming quiet stretches down to `keep_ms` in one history step.

use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::doc::DocState;
use crate::doc::edit::{self, Change, ChannelMask, Crossfades, Edit, EditError};
use crate::markers::Shift;

use super::scan::scan_silence;
use super::types::{LABEL, SilenceError, SilenceParams, Stretch, ms_to_frames};

/// What Delete Silence did.
#[derive(Debug, Clone)]
pub struct Deleted {
    pub edit: Edit,
    /// Stretches that were shortened.
    pub stretches: usize,
    /// Frames removed in all.
    pub removed_frames: u64,
}

/// The frames to delete from each stretch: all but `keep` of it, half of `keep` at each end.
pub fn excess(stretches: &[Stretch], keep: u64) -> Vec<Range<u64>> {
    stretches
        .iter()
        .filter(|s| s.len > keep)
        .map(|s| {
            let head = keep / 2;
            let tail = keep - head;
            s.start + head..s.start + s.len - tail
        })
        .collect()
}

/// Shorten every silent stretch of `range` (the whole file when empty) to `keep_ms`, on all
/// channels. The scan reads the channels in `scan_channels`. Nothing to remove gives a no-op edit.
pub fn delete_silence(
    doc: &DocState,
    range: Range<u64>,
    scan_channels: ChannelMask,
    p: &SilenceParams,
    xf: Crossfades,
    cancel: &AtomicBool,
) -> Result<Deleted, SilenceError> {
    let len = doc.len_frames();
    let stretches = scan_silence(doc, range.clone(), scan_channels, p, cancel)?;
    // One stretch that is the whole file: nothing but silence, so nothing to keep.
    if len > 0 && stretches.iter().any(|s| s.start == 0 && s.len == len) {
        return Err(SilenceError::AllSilent);
    }
    let cuts = excess(&stretches, ms_to_frames(p.keep_ms, doc.sample_rate()));
    let mut state = doc.clone();
    let mut shifts: Vec<Shift> = Vec::new();
    let mut removed = 0;
    // Last to first, so the frame numbers of the cuts still to come stay true.
    for r in cuts.iter().rev() {
        if cancel.load(Ordering::Relaxed) {
            return Err(EditError::Cancelled.into());
        }
        removed += r.end - r.start;
        let e = edit::delete(&state, r.clone(), ChannelMask::ALL, xf)?;
        shifts.extend(e.shifts);
        state = e.state;
    }
    let change = cuts.first().map_or(Change::None, |r| Change::LengthFrom { frame: r.start });
    Ok(Deleted { edit: Edit { state, label: LABEL.to_string(), change, shifts }, stretches: cuts.len(), removed_frames: removed })
}
