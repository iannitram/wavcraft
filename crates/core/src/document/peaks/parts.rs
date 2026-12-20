//! Pyramid construction, cache serialization parts, layout validation, and sizing.

use std::sync::Arc;

use super::{PEAK_BLOCK, WavePeaks};
use crate::document::level::{EMPTY, Level, LevelBuilder, coarser, finish, merge};

impl WavePeaks {
    /// Build from samples already in memory (tests).
    pub fn from_samples(samples: &[f32]) -> WavePeaks {
        let mut level0 = LevelBuilder::new(None);
        for c in samples.chunks(PEAK_BLOCK) {
            level0.push(finish(c.iter().fold(EMPTY, |acc, &s| merge(acc, (s, s)))));
        }
        WavePeaks::from_level0(samples.len(), level0.finish(), None)
    }

    /// The levels above level 0, each built from the level below. `old` is the previous overview
    /// of the same channel: a chunk whose source chunks are the very same `Arc`s as before, and
    /// whose old counterpart exists, is shared rather than merged again.
    pub(super) fn from_level0(len: usize, level0: Level, old: Option<&WavePeaks>) -> WavePeaks {
        if level0.len == 0 {
            return WavePeaks { len: 0, levels: Arc::default(), runs: Arc::default() };
        }
        let runs = vec![(len, level0.len, len.min(PEAK_BLOCK))];
        let mut levels = vec![level0];
        while let Some(last) = levels.last() {
            if last.len <= 1 {
                break;
            }
            let at = levels.len();
            let old_pair = old.and_then(|o| Some((o.levels.get(at.checked_sub(1)?)?, o.levels.get(at)?)));
            let next = coarser(last, old_pair);
            levels.push(next);
        }
        WavePeaks { len, levels: Arc::new(levels), runs: Arc::new(runs) }
    }

    /// Samples the overview was built from.
    pub fn len_samples(&self) -> usize {
        self.len
    }

    /// The overview as plain data (samples, then each level's (min, max)), for the peak cache.
    /// The levels are copied out flat; the cache file's bytes do not depend on the chunking.
    pub fn to_parts(&self) -> (usize, Vec<Vec<(f32, f32)>>) {
        (self.len, self.levels.iter().map(Level::to_flat).collect())
    }

    /// Rebuild from [`to_parts`](Self::to_parts). `None` when the levels cannot be for `len`
    /// samples (a corrupt cache file).
    pub fn from_parts(len: usize, levels: Vec<Vec<(f32, f32)>>) -> Option<WavePeaks> {
        let runs = if len == 0 { Vec::new() } else { vec![(len, len.div_ceil(PEAK_BLOCK), len.min(PEAK_BLOCK))] };
        Self::from_layout_parts(len, levels, runs)
    }

    pub(crate) fn layout(&self) -> &[(usize, usize, usize)] {
        &self.runs
    }

    pub(crate) fn from_layout_parts(len: usize, levels: Vec<Vec<(f32, f32)>>, runs: Vec<(usize, usize, usize)>) -> Option<Self> {
        let (mut frame, mut block) = (0, 0);
        for &(end, count, head) in &runs {
            if end <= frame || head == 0 || head > PEAK_BLOCK || head > end - frame || count != block + 1 + (end - frame - head).div_ceil(PEAK_BLOCK)
            {
                return None;
            }
            (frame, block) = (end, count);
        }
        let levels: Vec<Level> = levels.iter().map(|l| Level::from_flat(l)).collect();
        if frame != len || levels.first().map_or(0, |l| l.len) != block {
            return None;
        }
        Some(Self { len, levels: Arc::new(levels), runs: Arc::new(runs) })
    }

    /// Bytes held.
    pub fn bytes(&self) -> usize {
        self.levels.iter().map(Level::bytes).sum::<usize>() + self.runs.len() * std::mem::size_of::<(usize, usize, usize)>()
    }
}
