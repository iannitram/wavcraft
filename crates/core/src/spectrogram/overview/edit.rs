use std::sync::Arc;

use super::{BLOCK_HOPS, CHUNK_BLOCKS, Overview, chunk_blocks};

impl Overview {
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
}
