use std::ops::Range;
use std::sync::Arc;

use rayon::prelude::*;

use crate::settings::SpecWindow;

use super::analysis::{Analysis, Samples};
use super::params::{Columns, SpectrogramParams};

/// How many FFTs of the grid one block of an [`Overview`] holds.
///
/// A block costs one byte per frequency bin, which comes to one byte per 16 frames at any FFT
/// length: 10.8 MB for an hour of one channel at 48 kHz, 1.6 % of what its samples take. A
/// column still runs the FFTs at its two ends that fill no whole block, 15 on average, and they
/// are nearly all a far view costs. So blocks twice as long would halve the memory and double the
/// time of every far view (measured: 6 to 20 ms for three hours against 4 to 10 ms).
pub const BLOCK_HOPS: usize = 16;
/// Blocks per chunk of an [`Overview`]'s levels. Chunks are fixed-size and shared by `Arc`, so an
/// edit allocates the chunks it changes and not the whole file's levels again.
const CHUNK_BLOCKS: usize = 64;

/// One channel's spectrogram at a coarse time step, for drawing views far zoomed out without
/// analysing all the audio on screen again.
///
/// It holds, for each block of [`BLOCK_HOPS`] FFTs of the zoomed-out grid, the level of the
/// loudest of them in every frequency bin. It depends on the FFT length, the window and the dB scale it was
/// built for, not on the frequency axis or the picture's size.
#[derive(Debug, Clone, PartialEq)]
pub struct Overview {
    fft_len: usize,
    floor_db: f32,
    ceil_db: f32,
    window: SpecWindow,
    /// Length of the audio it was built from, in frames.
    frames: usize,
    /// Frequency bins per block: 0 Hz to Nyquist.
    bins: usize,
    /// One level per bin, block after block, in chunks of [`CHUNK_BLOCKS`] blocks (the last may be
    /// shorter). Only whole blocks are kept. A step shares the chunks it does not change.
    levels: Vec<Arc<Vec<u8>>>,
    /// False blocks must be refreshed before contributing to a new picture.
    fresh: Vec<bool>,
}

impl Overview {
    /// Analyse all of `samples` with `p`'s FFT length and dB scale. This runs every FFT a view of
    /// the whole file would, once.
    pub fn build(samples: &[f32], p: &SpectrogramParams) -> Overview {
        Overview::build_from(samples, p)
    }

    /// [`build`](Self::build) over any [`Samples`]: the same overview, reading the audio in
    /// windows as it goes.
    pub fn build_from<S: Samples + ?Sized>(samples: &S, p: &SpectrogramParams) -> Overview {
        let analysis = Analysis::new(p);
        let hop = analysis.hop() as i64;
        let bins = analysis.window.len() / 2 + 1;
        let blocks = analysis.grid_end(samples.len()) as usize / BLOCK_HOPS;
        let levels: Vec<Arc<Vec<u8>>> = (0..blocks.div_ceil(CHUNK_BLOCKS))
            .into_par_iter()
            .map_init(
                || analysis.analyser(),
                |analyser, chunk| {
                    let first_block = chunk * CHUNK_BLOCKS;
                    let mut levels = vec![0u8; chunk_blocks(blocks, chunk) * bins];
                    for (i, levels) in levels.chunks_mut(bins).enumerate() {
                        analyser.peaks.fill(0.0);
                        let first = ((first_block + i) * BLOCK_HOPS) as i64;
                        for g in first..first + BLOCK_HOPS as i64 {
                            analyser.add(samples, g * hop - hop / 2);
                        }
                        for (level, peak) in levels.iter_mut().zip(&analyser.peaks) {
                            *level = analysis.level(*peak);
                        }
                    }
                    Arc::new(levels)
                },
            )
            .collect();
        Overview {
            fft_len: p.fft_len(),
            floor_db: p.floor_db,
            ceil_db: p.ceil_db,
            window: p.window,
            frames: samples.len(),
            bins,
            levels,
            fresh: vec![true; blocks],
        }
    }

    /// Carry this overview to another history state without reading samples. Unaligned
    /// shifts invalidate the suffix's frame-zero FFT grid. The app retains its previous
    /// picture while the rendering worker refreshes visible stale blocks.
    pub fn after_step(&mut self, span: crate::doc::span::EditSpan, frames: usize) {
        let hop = (self.fft_len / 2).max(1);
        let blocks = (frames / hop + 2) / BLOCK_HOPS;
        let dirty = crate::spectral_dirty::dirty_blocks(
            self.fft_len,
            usize::try_from(span.at).unwrap_or(usize::MAX),
            usize::try_from(span.removed).unwrap_or(usize::MAX),
            usize::try_from(span.inserted).unwrap_or(usize::MAX),
            frames,
        );
        let shift = span.inserted as i128 - span.removed as i128;
        let stride = (BLOCK_HOPS * hop) as i128;
        // The block of the old overview that new block `b` is copied from, if it is fresh there.
        // For unchanged-length edits this also keeps clean blocks beyond the edit.
        let source = |b: usize| -> Option<usize> {
            let first = b as i128 * stride - (hop / 2) as i128;
            let old = if !dirty.contains(&b) {
                Some(b)
            } else if first >= span.at as i128 + span.inserted as i128 && shift % stride == 0 {
                usize::try_from(b as i128 - shift / stride).ok()
            } else {
                None
            };
            old.filter(|old| self.fresh.get(*old).copied().unwrap_or(false))
        };
        let mut fresh = vec![false; blocks];
        let mut levels = Vec::with_capacity(blocks.div_ceil(CHUNK_BLOCKS));
        for chunk in 0..blocks.div_ceil(CHUNK_BLOCKS) {
            let first = chunk * CHUNK_BLOCKS;
            let n = chunk_blocks(blocks, chunk);
            // A chunk whose blocks are all copied, in order, from one whole chunk of the old overview
            // is that chunk: shared, not copied.
            let shared = source(first).filter(|old0| old0 % CHUNK_BLOCKS == 0).and_then(|old0| {
                let old = self.levels.get(old0 / CHUNK_BLOCKS)?;
                let same = (0..n).all(|i| source(first + i) == Some(old0 + i));
                (same && old.len() == n * self.bins).then(|| Arc::clone(old))
            });
            if let Some(old) = shared {
                fresh[first..first + n].fill(true);
                levels.push(old);
                continue;
            }
            let mut out = vec![0u8; n * self.bins];
            for (i, dst) in out.chunks_mut(self.bins).enumerate() {
                let b = first + i;
                if let Some(src) = source(b).and_then(|old| self.block(old)) {
                    dst.copy_from_slice(src);
                    fresh[b] = true;
                }
            }
            levels.push(Arc::new(out));
        }
        self.levels = levels;
        self.fresh = fresh;
        self.frames = frames;
    }

    /// Freshness and levels are exposed together; levels of stale blocks must not be
    /// used as analysis of the current samples.
    pub fn blocks(&self) -> impl Iterator<Item = (bool, &[u8])> {
        self.fresh.iter().enumerate().map(move |(b, &fresh)| (fresh, self.block(b).unwrap_or_default()))
    }

    /// The levels of block `b`, one per bin.
    fn block(&self, b: usize) -> Option<&[u8]> {
        let chunk = self.levels.get(b / CHUNK_BLOCKS)?;
        let at = (b % CHUNK_BLOCKS) * self.bins;
        chunk.get(at..at + self.bins)
    }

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
        self.refresh_blocks(samples, p, first..last);
    }

    /// Refresh a requested range of blocks; work and reads are proportional to stale blocks.
    pub fn refresh_blocks<S: Samples + ?Sized>(&mut self, samples: &S, p: &SpectrogramParams, range: Range<usize>) {
        if !self.serves(samples.len(), p) {
            return;
        }
        let first = range.start.min(self.fresh.len());
        let last = range.end.min(self.fresh.len()).max(first);
        let analysis = Analysis::new(p);
        let hop = analysis.hop() as i64;
        let bins = self.bins;
        let fresh = &self.fresh;
        for (chunk, levels) in self.levels.iter_mut().enumerate() {
            let (lo, hi) = (chunk * CHUNK_BLOCKS, chunk * CHUNK_BLOCKS + CHUNK_BLOCKS);
            if lo >= last || hi <= first || (lo..hi.min(last)).all(|b| b < first || fresh.get(b).copied().unwrap_or(true)) {
                continue;
            }
            // Copy-on-write: a chunk still shared with an earlier step is copied here, once.
            let levels = Arc::make_mut(levels);
            levels.par_chunks_mut(bins).enumerate().for_each_init(
                || analysis.analyser(),
                |analyser, (i, levels)| {
                    let block = lo + i;
                    if block < first || block >= last || fresh.get(block).copied().unwrap_or(false) {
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
        if let Some(fresh) = self.fresh.get_mut(first..last) {
            fresh.fill(true);
        }
    }

    /// Memory held, in bytes.
    pub fn bytes(&self) -> usize {
        self.levels.iter().map(|c| c.len()).sum()
    }

    /// Whether this overview can stand in for FFTs of `frames` frames of audio analysed with `p`.
    pub(super) fn serves(&self, frames: usize, p: &SpectrogramParams) -> bool {
        self.frames == frames && self.fft_len == p.fft_len() && self.floor_db == p.floor_db && self.ceil_db == p.ceil_db && self.window == p.window
    }

    /// Raise `into` (one level per bin) to the loudest of the whole blocks inside the grid range
    /// `[from, to)`, and return the part of the range those blocks cover: empty when there are none.
    pub(super) fn fold(&self, from: i64, to: i64, into: &mut [u8]) -> Range<i64> {
        let per = BLOCK_HOPS as i64;
        let first = from.saturating_add(per - 1).div_euclid(per).max(0);
        let last = to.div_euclid(per);
        let held = usize::try_from(first).ok().zip(usize::try_from(last).ok()).filter(|(first, last)| first < last);
        if held.is_some_and(|(first, last)| self.fresh.get(first..last).is_none_or(|blocks| blocks.iter().any(|fresh| !fresh))) {
            return from..from;
        }
        let Some((held_first, held_last)) = held else { return from..from };
        for b in held_first..held_last {
            let Some(block) = self.block(b) else { return from..from };
            for (level, held) in into.iter_mut().zip(block) {
                *level = (*level).max(*held);
            }
        }
        first * per..last * per
    }
}

/// Blocks in chunk `chunk` of an overview of `blocks` blocks (every chunk but the last is full).
fn chunk_blocks(blocks: usize, chunk: usize) -> usize {
    blocks.saturating_sub(chunk * CHUNK_BLOCKS).min(CHUNK_BLOCKS)
}
