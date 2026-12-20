//! Read-only metadata, path, cache, and usage accessors for [`Store`].

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::{BlockHandle, CacheStats, Store, block, lock};

impl Store {
    /// The id the next block will get (the journal records it).
    pub fn next_block_id(&self) -> u64 {
        self.inner.next_id.load(Ordering::Relaxed)
    }

    /// Whether `other` is a handle to this same store.
    pub fn same_store(&self, other: &Store) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    /// The session folder.
    pub fn dir(&self) -> &Path {
        &self.inner.dir
    }

    /// Keep the session folder (and its lock file, as a crash would leave it) when the store is
    /// dropped, or not.
    pub fn set_keep(&self, keep: bool) {
        self.inner.keep.store(keep, Ordering::Relaxed);
    }

    /// The zero block's handle (shared; it counts against no pack).
    pub fn zero() -> Arc<BlockHandle> {
        block::zero_handle()
    }

    /// The file a pack lives in.
    pub fn pack_path(&self, pack: u32) -> PathBuf {
        self.inner.dir.join(format!("pack-{pack:04}.f32"))
    }

    /// Bytes in pack files on disk now (live and dead blocks, buffered writes included).
    pub fn bytes_on_disk(&self) -> u64 {
        lock(&self.inner.packs).values().map(|p| p.len).sum()
    }

    /// Bytes of the blocks that are live (some handle holds them).
    pub fn bytes_live(&self) -> u64 {
        self.inner.live_bytes.load(Ordering::Relaxed)
    }

    /// The packs that exist now, in order.
    pub fn packs(&self) -> Vec<u32> {
        let mut p: Vec<u32> = lock(&self.inner.packs).keys().copied().collect();
        p.sort_unstable();
        p
    }

    /// Current block cache statistics.
    pub fn cache_stats(&self) -> CacheStats {
        lock(&self.inner.cache).stats()
    }

    /// Empty the block cache and reset its counters (for cold-read tests and measurements).
    pub fn clear_cache(&self) {
        lock(&self.inner.cache).clear();
    }
}
