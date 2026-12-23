//! Carrying an overview across an edit by reusing what the edit only moved.
//!
//! A block whose audio moved by a whole number of blocks is copied: it equals a full build. Audio
//! moved by any other amount no longer lines up with the grid fixed to the file, so the block is
//! the per-bin loudest of the one or two old blocks that hold its audio, and is marked
//! provisional. For a shift of whole hops that is never below a full build's block and never above
//! the loudest of a full build's block and its two neighbours: the picture smears by less than one
//! block (16 hops, a third of a second at 48 kHz and FFT 2048). For any other shift the FFTs sit
//! up to half a hop from the old ones. [`Overview::refine`] then analyses provisional blocks
//! again, after which the overview equals a full build. Blocks at a seam, and new audio, are
//! stale and analysed before they are drawn. A further edit before refining has finished can add
//! another block of smear; refining still ends at a full build.

use super::super::analysis::Samples;
use super::super::params::SpectrogramParams;
use super::assemble::Source;
use super::runs::{Run, runs};
use super::{BLOCK_HOPS, CHUNK_BLOCKS, Overview};
use crate::doc::Channel;

impl Overview {
    /// Carry this overview from the channel `old` it describes to the channel `new`, without
    /// reading samples.
    pub fn follow(&mut self, old: &Channel, new: &Channel) {
        let (Ok(frames), Ok(old_frames)) = (usize::try_from(new.len()), usize::try_from(old.len())) else { return };
        let hop = (self.fft_len / 2).max(1);
        let blocks = (frames / hop + 2) / BLOCK_HOPS;
        let runs = runs(old, new);
        let grid = Grid { hop: hop as i128, frames: frames as i128, old_frames: old_frames as i128 };
        let sources: Vec<Source> = (0..blocks).map(|b| self.source(b, &runs, &grid)).collect();
        self.assemble(blocks, frames, |b| sources.get(b).cloned().unwrap_or(Source::Stale));
    }

    /// Where new block `b` can come from.
    fn source(&self, b: usize, runs: &[Run], grid: &Grid) -> Source {
        let Grid { hop, frames, old_frames } = *grid;
        let stride = BLOCK_HOPS as i128 * hop;
        let first = b as i128 * stride;
        // The frames the block's FFT windows reach, and the part of them inside the file.
        let (w0, w1) = (first - hop / 2, first + stride + hop / 2);
        let (a, z) = (w0.max(0), w1.min(frames));
        let after = runs.partition_point(|r| i128::from(r.start) <= a);
        let Some(run) = after.checked_sub(1).and_then(|i| runs.get(i)) else { return Source::Stale };
        let (delta, end) = (run.delta(), i128::from(run.start) + i128::from(run.len));
        // The silence a window reads outside the file must have been there before too.
        if a >= z || end < z || (w0 < 0 && delta != 0) || (w1 > frames && z - delta != old_frames) {
            return Source::Stale;
        }
        let usable = |old: usize| self.fresh.get(old) == Some(&true) || self.near.get(old) == Some(&true);
        if delta % stride == 0 {
            return usize::try_from(b as i128 - delta / stride).ok().filter(|old| usable(*old)).map_or(Source::Stale, Source::Copy);
        }
        let lo = (first - delta).div_euclid(stride);
        let hi = (first + stride - hop - delta + hop - 1).div_euclid(stride) + 1;
        // Only old blocks made wholly of audio that is still here: nothing cut away may show.
        let inside = lo * stride - hop / 2 >= i128::from(run.old_start) && hi * stride + hop / 2 <= end - delta;
        match (usize::try_from(lo), usize::try_from(hi)) {
            (Ok(lo), Ok(hi)) if inside && (lo..hi).all(usable) => Source::Loudest(lo..hi),
            _ => Source::Stale,
        }
    }

    /// Whether any block is still provisional.
    pub fn is_provisional(&self) -> bool {
        self.near.contains(&true)
    }

    /// Analyse the next provisional blocks (a chunk of them at most) and say whether to call
    /// again: some are left and this call reduced them. A call that analyses nothing answers
    /// `false`, so a caller's loop ends.
    pub fn refine<S: Samples + ?Sized>(&mut self, samples: &S, p: &SpectrogramParams) -> bool {
        if !self.serves(samples.len(), p) {
            return false;
        }
        let count = |near: &[bool]| near.iter().filter(|near| **near).count();
        let before = count(&self.near);
        if let Some(first) = self.near.iter().position(|near| *near) {
            self.refresh_blocks(samples, p, first..first + CHUNK_BLOCKS);
        }
        let left = count(&self.near);
        left > 0 && left < before
    }
}

/// The sizes a block's source is worked out from, in frames.
struct Grid {
    hop: i128,
    frames: i128,
    old_frames: i128,
}
