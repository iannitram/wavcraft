//! Block identity, on-disk location, and reference-counted live handles.

use std::sync::{Arc, LazyLock};

use super::{Encoding, Store};

/// A block's identity: unique within one store, never reused. `BlockId(0)` is the zero block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub u64);

/// Where a block's samples are: which pack, at which byte, how many frames, in which encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockRef {
    pub id: BlockId,
    pub pack: u32,
    pub byte_offset: u64,
    pub frames: u32,
    /// How the samples are stored. Meaningless for the zero block, which is never on disk (it
    /// says `F32`).
    pub encoding: Encoding,
}

impl BlockRef {
    /// The virtual block of silence: never on disk, as long as any piece of it needs to be.
    pub const ZERO: BlockRef = BlockRef { id: BlockId(0), pack: 0, byte_offset: 0, frames: u32::MAX, encoding: Encoding::F32 };

    pub fn is_zero(&self) -> bool {
        self.id == BlockId(0)
    }

    /// Bytes this block takes on disk (0 for the zero block).
    pub fn disk_bytes(&self) -> u64 {
        if self.is_zero() { 0 } else { u64::from(self.frames) * self.encoding.width() }
    }
}

/// A live block. Its pack counts it as live until the last `Arc` of it drops.
pub struct BlockHandle {
    block: BlockRef,
    /// `None` for the zero block, which belongs to no store.
    store: Option<Store>,
}

impl BlockHandle {
    pub(super) fn new(block: BlockRef, store: Store) -> Arc<BlockHandle> {
        Arc::new(BlockHandle { block, store: Some(store) })
    }

    pub fn block(&self) -> &BlockRef {
        &self.block
    }

    pub fn id(&self) -> BlockId {
        self.block.id
    }

    pub fn frames(&self) -> u32 {
        self.block.frames
    }

    pub fn encoding(&self) -> Encoding {
        self.block.encoding
    }

    pub fn is_zero(&self) -> bool {
        self.block.is_zero()
    }

    /// Whether this block lives in `store` (the zero block belongs to every store).
    pub fn belongs_to(&self, store: &Store) -> bool {
        self.store.as_ref().is_none_or(|s| s.same_store(store))
    }
}

impl std::fmt::Debug for BlockHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("BlockHandle").field(&self.block).finish()
    }
}

impl Drop for BlockHandle {
    fn drop(&mut self) {
        if let Some(store) = &self.store {
            store.release(&self.block);
        }
    }
}

static ZERO_HANDLE: LazyLock<Arc<BlockHandle>> = LazyLock::new(|| Arc::new(BlockHandle { block: BlockRef::ZERO, store: None }));

pub(super) fn zero_handle() -> Arc<BlockHandle> {
    ZERO_HANDLE.clone()
}
