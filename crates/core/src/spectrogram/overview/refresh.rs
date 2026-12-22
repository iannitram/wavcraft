use std::ops::Range;
use std::sync::Arc;

use rayon::prelude::*;

use super::super::analysis::{Analysis, Samples};
use super::super::params::{Columns, SpectrogramParams};
use super::{BLOCK_HOPS, CHUNK_BLOCKS, Overview};

impl Overview {
    /// Refresh stale blocks intersecting the view, on the spectral rendering worker. A
    /// whole-file view can require a background suffix refresh after an unaligned shift;
    /// applying the edit and handing audio to the player never waits for it.
    pub fn refresh_visible<S: Samples + ?Sized>(&mut self, samples: &S, p: &SpectrogramParams, columns: Columns) {
        if !self.serves(samples.len(), p) || (columns.end - columns.start) / columns.cols.max(1) as f64 <= self.fft_len as f64 {
            return;
        }
        let stride = (BLOCK_HOPS * (self.fft_len / 2).max(1)) as f64;
        let first = (columns.start / stride).floor().max(0.0) as usize;
        let last = (columns.end / stride).ceil().max(0.0) as usize;
        // Provisional blocks are good enough to draw; `refine` analyses them later.
        self.analyse(samples, p, first..last, false);
    }

    /// Refresh a requested range of blocks, provisional ones too; work and reads are proportional
    /// to the blocks that are not fresh.
    pub fn refresh_blocks<S: Samples + ?Sized>(&mut self, samples: &S, p: &SpectrogramParams, range: Range<usize>) {
        self.analyse(samples, p, range, true);
    }

    /// Analyse the stale blocks in `range`, and with `provisional` the provisional ones.
    fn analyse<S: Samples + ?Sized>(&mut self, samples: &S, p: &SpectrogramParams, range: Range<usize>, provisional: bool) {
        if !self.serves(samples.len(), p) {
            return;
        }
        let first = range.start.min(self.fresh.len());
        let last = range.end.min(self.fresh.len()).max(first);
        let analysis = Analysis::new(p);
        let hop = analysis.hop() as i64;
        let bins = self.bins;
        let done: Vec<bool> = self.fresh.iter().zip(&self.near).map(|(fresh, near)| *fresh || (*near && !provisional)).collect();
        for (chunk, levels) in self.levels.iter_mut().enumerate() {
            let (lo, hi) = (chunk * CHUNK_BLOCKS, chunk * CHUNK_BLOCKS + CHUNK_BLOCKS);
            if lo >= last || hi <= first || (lo..hi.min(last)).all(|b| b < first || done.get(b).copied().unwrap_or(true)) {
                continue;
            }
            // Copy-on-write: a chunk still shared with an earlier step is copied here, once.
            let levels = Arc::make_mut(levels);
            levels.par_chunks_mut(bins).enumerate().for_each_init(
                || analysis.analyser(),
                |analyser, (i, levels)| {
                    let block = lo + i;
                    if block < first || block >= last || done.get(block).copied().unwrap_or(false) {
                        return;
                    }
                    analyser.peaks.fill(0.0);
                    let first = (block * BLOCK_HOPS) as i64;
                    for g in first..first + BLOCK_HOPS as i64 {
                        analyser.add(samples, g * hop - hop / 2);
                    }
                    for (level, peak) in levels.iter_mut().zip(&analyser.peaks) {
                        *level = analysis.level(*peak);
                    }
                },
            );
        }
        for (b, done) in done.iter().enumerate().take(last).skip(first) {
            if !done {
                self.fresh[b] = true;
                self.near[b] = false;
            }
        }
    }
}
