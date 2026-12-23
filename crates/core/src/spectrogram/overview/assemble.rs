//! Putting a carried overview's chunks together from the blocks of the one before it.

use std::ops::Range;
use std::sync::Arc;

use super::{CHUNK_BLOCKS, Overview, chunk_blocks};

/// Where a block of a carried overview comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Source {
    /// Nowhere: it has to be analysed.
    Stale,
    /// The old block with this index, which is exactly this one (fresh or provisional, as it was).
    Copy(usize),
    /// The loudest of these old blocks, per bin: provisional until refined.
    Loudest(Range<usize>),
}

impl Overview {
    /// Replace the levels with `blocks` blocks of audio `frames` long, each taken from where
    /// `source` says. No samples are read.
    pub(super) fn assemble(&mut self, blocks: usize, frames: usize, source: impl Fn(usize) -> Source) {
        let mut fresh = vec![false; blocks];
        let mut near = vec![false; blocks];
        let mut levels = Vec::with_capacity(blocks.div_ceil(CHUNK_BLOCKS));
        for chunk in 0..blocks.div_ceil(CHUNK_BLOCKS) {
            let first = chunk * CHUNK_BLOCKS;
            let n = chunk_blocks(blocks, chunk);
            // A chunk whose blocks are all copied, in order, from one whole chunk of the old overview
            // is that chunk: shared, not copied.
            let shared = match source(first) {
                Source::Copy(old0) if old0 % CHUNK_BLOCKS == 0 => self.levels.get(old0 / CHUNK_BLOCKS).and_then(|old| {
                    let same = (0..n).all(|i| source(first + i) == Source::Copy(old0 + i));
                    (same && old.len() == n * self.bins).then(|| (old0, Arc::clone(old)))
                }),
                _ => None,
            };
            if let Some((old0, old)) = shared {
                for i in 0..n {
                    fresh[first + i] = self.fresh.get(old0 + i).copied().unwrap_or(false);
                    near[first + i] = self.near.get(old0 + i).copied().unwrap_or(false);
                }
                levels.push(old);
                continue;
            }
            let mut out = vec![0u8; n * self.bins];
            for (i, dst) in out.chunks_mut(self.bins).enumerate() {
                let b = first + i;
                match source(b) {
                    Source::Stale => {}
                    Source::Copy(old) => {
                        if let Some(src) = self.block(old) {
                            dst.copy_from_slice(src);
                            fresh[b] = self.fresh.get(old).copied().unwrap_or(false);
                            near[b] = self.near.get(old).copied().unwrap_or(false);
                        }
                    }
                    Source::Loudest(olds) => {
                        for src in olds.filter_map(|old| self.block(old)) {
                            for (level, held) in dst.iter_mut().zip(src) {
                                *level = (*level).max(*held);
                            }
                            near[b] = true;
                        }
                    }
                }
            }
            levels.push(Arc::new(out));
        }
        self.levels = levels;
        self.fresh = fresh;
        self.near = near;
        self.frames = frames;
    }
}
