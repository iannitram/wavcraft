//! Immutable contiguous slice ([`Piece`]) of a single block in the document sample store.

use std::sync::Arc;

use crate::store::{BlockHandle, Store};

/// Part of one block.
#[derive(Debug, Clone)]
pub struct Piece {
    pub(super) block: Arc<BlockHandle>,
    pub(super) offset: u32,
    pub(super) len: u32,
}

impl Piece {
    /// `len` frames of `block` from `offset`. `None` if that is empty or runs past the block.
    pub fn new(block: Arc<BlockHandle>, offset: u32, len: u32) -> Option<Piece> {
        let end = u64::from(offset) + u64::from(len);
        (len > 0 && end <= u64::from(block.frames())).then_some(Piece { block, offset, len })
    }

    /// The whole of `block`.
    pub fn whole(block: Arc<BlockHandle>) -> Option<Piece> {
        let len = block.frames();
        Piece::new(block, 0, len)
    }

    /// `len` frames of silence (the zero block). `None` for 0.
    pub fn zeros(len: u32) -> Option<Piece> {
        Piece::new(Store::zero(), 0, len)
    }

    /// Backing store block handle for this piece.
    pub fn block(&self) -> &Arc<BlockHandle> {
        &self.block
    }

    /// Starting frame offset inside the backing block.
    pub fn offset(&self) -> u32 {
        self.offset
    }

    /// Frame count spanned by this piece (always at least 1).
    pub fn len(&self) -> u32 {
        self.len
    }

    /// Never true: a piece holds at least one frame.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The frames `[from, to)` of this piece (relative to its start), as a piece of the same
    /// block. `None` if empty or out of range.
    pub fn sub(&self, from: u32, to: u32) -> Option<Piece> {
        if from >= to || to > self.len {
            return None;
        }
        Piece::new(self.block.clone(), self.offset + from, to - from)
    }
}
