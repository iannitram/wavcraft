//! Frame-to-block lookup and multi-resolution min/max waveform queries.

use super::{PEAK_BLOCK, WavePeaks};
use crate::document::level::{EMPTY, FANOUT, finish, merge};

impl WavePeaks {
    /// The level-0 block containing a frame, with its exact bounds.
    pub(super) fn block_at(&self, frame: usize) -> Option<(usize, usize, usize)> {
        let r = self.runs.partition_point(|run| run.0 <= frame);
        let &(end, _, head) = self.runs.get(r)?;
        let (start, first) = if r == 0 {
            (0, 0)
        } else {
            let prev = self.runs.get(r - 1)?;
            (prev.0, prev.1)
        };
        let offset = frame - start;
        if offset < head {
            Some((first, start, start + head))
        } else {
            let b = (offset - head) / PEAK_BLOCK;
            let at = start + head + b * PEAK_BLOCK;
            Some((first + 1 + b, at, (at + PEAK_BLOCK).min(end)))
        }
    }

    /// (min, max) over `[start, end)`, clamped to the data; blocks at the edges contribute whole,
    /// so the result always contains the true range. `(0, 0)` for an empty range.
    pub fn minmax(&self, start: usize, end: usize) -> (f32, f32) {
        let end = end.min(self.len);
        if start >= end {
            return (0.0, 0.0);
        }
        let mut lo = self.block_at(start).map_or(0, |b| b.0);
        let mut hi = self.block_at(end - 1).map_or(0, |b| b.0 + 1);
        let mut acc = EMPTY;
        let mut lvl = 0usize;
        while lo < hi {
            let Some(level) = self.levels.get(lvl) else { break };
            let has_parent = lvl + 1 < self.levels.len();
            if !has_parent || hi - lo < 2 * FANOUT {
                for i in lo..hi.min(level.len) {
                    acc = merge(acc, level.get(i).unwrap_or(EMPTY));
                }
                break;
            }
            while !lo.is_multiple_of(FANOUT) && lo < hi {
                acc = merge(acc, level.get(lo).unwrap_or(EMPTY));
                lo += 1;
            }
            while !hi.is_multiple_of(FANOUT) && hi > lo {
                hi -= 1;
                acc = merge(acc, level.get(hi).unwrap_or(EMPTY));
            }
            lo /= FANOUT;
            hi /= FANOUT;
            lvl += 1;
        }
        finish(acc)
    }

    /// Per-column (min, max) for `cols` columns over `[start, end)`; columns outside the data are
    /// `(0, 0)`. Each column covers at least one sample.
    pub fn columns(&self, start: f64, end: f64, cols: usize) -> Vec<(f32, f32)> {
        let cols = cols.min(1 << 20);
        let mut out = vec![(0.0, 0.0); cols];
        if cols == 0 || !start.is_finite() || !end.is_finite() || end <= start || self.len == 0 {
            return out;
        }
        let span = (end - start) / cols as f64;
        let len = self.len as f64;
        for (c, slot) in out.iter_mut().enumerate() {
            let s = start + span * c as f64;
            let e = start + span * (c + 1) as f64;
            if e <= 0.0 || s >= len {
                continue;
            }
            let si = s.max(0.0).floor();
            let ei = e.min(len).ceil().max(si + 1.0);
            *slot = self.minmax(si as usize, ei as usize);
        }
        out
    }
}
