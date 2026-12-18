//! Shared level-0 block summary cache for waveform overviews across history steps.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Weak};

use super::peaks::PEAK_BLOCK;
use crate::store::{BlockHandle, BlockId};

/// Bytes the shared level-0 cache may hold. A 3 h stereo file needs about 32 MB for its open
/// overview, so this leaves room for the blocks of a few edits in history.
pub const BLOCK_CACHE_BYTES: usize = 64 << 20;
/// Marks a level-0 summary not yet computed (NaN never survives `merge`, so it cannot be a value).
const UNKNOWN: (f32, f32) = (f32::NAN, f32::NAN);
const SUMMARY_BYTES: usize = std::mem::size_of::<(f32, f32)>();

/// Level-0 summaries of store blocks, shared by the documents of one history (see
/// [`super::Document::after_step`]). Keyed by block identity: a block's samples never change, so a
/// 256-frame summary of a block is valid in every piece table that uses it. An undo, redo or
/// history jump back to an earlier step finds its blocks here and reads no samples.
///
/// Each entry holds a [`Weak`] to its block, so the cache never keeps audio alive. An entry goes
/// once no step in history holds its block ([`trim`](Self::trim)). If that still leaves more than
/// [`BLOCK_CACHE_BYTES`], entries outside the current document go too.
#[derive(Debug, Default)]
pub struct PeakBlockCache {
    blocks: HashMap<BlockId, CachedBlock>,
    bytes: usize,
}

#[derive(Debug)]
struct CachedBlock {
    owner: Weak<BlockHandle>,
    /// One summary per whole 256-frame sub-block of the block (the tail of a block is never cached).
    summaries: Arc<Vec<(f32, f32)>>,
}

impl PeakBlockCache {
    /// The summaries of `block` if any are cached (index `k` covers frames `k * PEAK_BLOCK..`).
    pub(super) fn summaries(&self, block: &BlockHandle) -> Option<Arc<Vec<(f32, f32)>>> {
        if block.is_zero() {
            return None;
        }
        self.blocks.get(&block.id()).map(|c| Arc::clone(&c.summaries))
    }

    /// Remember the summary of whole sub-block `k` of `block`.
    pub(super) fn record(&mut self, block: &Arc<BlockHandle>, k: usize, value: (f32, f32)) {
        if block.is_zero() {
            return;
        }
        let whole = block.frames() as usize / PEAK_BLOCK;
        if k >= whole {
            return;
        }
        let bytes = &mut self.bytes;
        let entry = self.blocks.entry(block.id()).or_insert_with(|| {
            *bytes += whole * SUMMARY_BYTES;
            CachedBlock { owner: Arc::downgrade(block), summaries: Arc::new(vec![UNKNOWN; whole]) }
        });
        if let Some(slot) = Arc::make_mut(&mut entry.summaries).get_mut(k) {
            *slot = value;
        }
    }

    /// Drop entries no document in history holds any more, then, if still over the budget,
    /// every entry whose block is not in `current` (the blocks of the document being shown).
    pub(super) fn trim(&mut self, current: &HashSet<BlockId>) {
        self.blocks.retain(|_, c| c.owner.strong_count() > 0);
        if self.bytes_now() > BLOCK_CACHE_BYTES {
            self.blocks.retain(|id, _| current.contains(id));
        }
        self.bytes = self.bytes_now();
    }

    fn bytes_now(&self) -> usize {
        self.blocks.values().map(|c| c.summaries.len() * SUMMARY_BYTES).sum()
    }

    /// Bytes of summaries held (for tests and diagnostics).
    pub fn bytes(&self) -> usize {
        self.bytes
    }
}
