use super::assemble::Source;
use super::{BLOCK_HOPS, Overview};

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
        let sources: Vec<Source> = (0..blocks).map(|b| source(b).map_or(Source::Stale, Source::Copy)).collect();
        self.assemble(blocks, frames, |b| sources.get(b).cloned().unwrap_or(Source::Stale));
    }
}
