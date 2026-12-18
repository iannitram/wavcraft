//! Thread-safe handle to a shared [`Cache`].

use std::sync::{Arc, Mutex};

use crate::store::lock;

use super::budget::default_cache_bytes;
use super::lru::{Cache, CacheStats};

/// A block cache that one or more stores can share so their cached blocks stay within one
/// byte budget. `Clone` is cheap and shares the cache.
#[derive(Clone)]
pub struct BlockCache {
    inner: Arc<Mutex<Cache>>,
}

impl std::fmt::Debug for BlockCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlockCache").finish_non_exhaustive()
    }
}

impl PartialEq for BlockCache {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for BlockCache {}

impl Default for BlockCache {
    fn default() -> Self {
        Self::new(default_cache_bytes())
    }
}

impl BlockCache {
    /// A block cache with `budget_bytes` of capacity.
    pub fn new(budget_bytes: u64) -> BlockCache {
        BlockCache { inner: Arc::new(Mutex::new(Cache::new(budget_bytes))) }
    }

    pub(in crate::store) fn into_inner(self) -> Arc<Mutex<Cache>> {
        self.inner
    }

    pub fn stats(&self) -> CacheStats {
        lock(&self.inner).stats()
    }

    pub fn clear(&self) {
        lock(&self.inner).clear();
    }

    /// Change the budget (evicting the oldest blocks if the cache now holds more than `budget_bytes`).
    pub fn set_budget(&self, budget_bytes: u64) {
        lock(&self.inner).set_budget(budget_bytes);
    }
}
