//! Which frames of an edited channel are the same samples as frames of the channel before it.
//! The piece tables tell: a new piece that shows part of a block an old piece showed holds the
//! same audio, wherever it now sits, so deletes, inserts, pastes, several cuts in one step, undo
//! and redo all come out as runs without the edit having to say what it did.

use std::collections::HashMap;
use std::sync::Arc;

use crate::doc::Channel;

/// New frames `[start, start + len)` are the old frames `[old_start, old_start + len)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Run {
    pub(super) start: u64,
    pub(super) old_start: u64,
    pub(super) len: u64,
}

impl Run {
    /// How far the audio moved: new position less old position.
    pub(super) fn delta(&self) -> i128 {
        i128::from(self.start) - i128::from(self.old_start)
    }
}

/// The runs of `new` found in `old`, in new order and not overlapping. Audio that is only in
/// `new` is in no run.
pub(super) fn runs(old: &Channel, new: &Channel) -> Vec<Run> {
    // For each block the old channel shows: (offset in the block, length, old position).
    let mut shown: HashMap<usize, Vec<(u64, u64, u64)>> = HashMap::new();
    let mut at = 0u64;
    for piece in old.pieces() {
        let len = u64::from(piece.len());
        shown.entry(Arc::as_ptr(piece.block()) as usize).or_default().push((u64::from(piece.offset()), len, at));
        at += len;
    }
    let mut out: Vec<Run> = Vec::new();
    let mut at = 0u64;
    for piece in new.pieces() {
        let (offset, end) = (u64::from(piece.offset()), u64::from(piece.offset()) + u64::from(piece.len()));
        let held = shown.get(&(Arc::as_ptr(piece.block()) as usize)).map_or(&[][..], Vec::as_slice);
        let mut p = offset;
        while p < end {
            let start = at + (p - offset);
            let delta = out.last().map(Run::delta);
            // Of the old pieces that hold `p`: the one that carries the last run on, else the longest.
            let best = held
                .iter()
                .filter(|(from, len, _)| *from <= p && p < from + len)
                .max_by_key(|(from, len, old_at)| (delta == Some(i128::from(start) - i128::from(old_at + (p - from))), from + len));
            let Some(&(from, len, old_at)) = best else {
                p = held.iter().map(|h| h.0).filter(|from| *from > p).min().unwrap_or(end).min(end);
                continue;
            };
            let n = (from + len).min(end) - p;
            let run = Run { start, old_start: old_at + (p - from), len: n };
            match out.last_mut() {
                Some(last) if last.delta() == run.delta() && last.start + last.len == run.start => last.len += n,
                _ => out.push(run),
            }
            p += n;
        }
        at += u64::from(piece.len());
    }
    out
}
