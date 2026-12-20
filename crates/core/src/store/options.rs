//! Store configuration options.

use super::{BlockCache, DEFAULT_PACK_BYTES, default_cache_bytes};

/// How a store is set up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreOptions {
    /// Roll over to a new pack before a pack passes this many bytes (tests set it small).
    pub pack_bytes: u64,
    /// The block cache's budget in bytes.
    pub cache_bytes: u64,
    /// Leave the session folder on disk when the store is dropped.
    pub keep: bool,
    /// Refuse an append that would take the bytes written past this, with the error a full
    /// disk gives (`StorageFull`). `None`: no limit but the disk. Tests use it to act out a disk
    /// filling up.
    pub max_bytes: Option<u64>,
    /// Shared block cache across multiple stores. `None` gives this store its own cache of
    /// `cache_bytes`.
    pub cache: Option<BlockCache>,
}

impl Default for StoreOptions {
    /// Default store options using the standard pack size and cache budget.
    fn default() -> Self {
        StoreOptions { pack_bytes: DEFAULT_PACK_BYTES, cache_bytes: default_cache_bytes(), keep: false, max_bytes: None, cache: None }
    }
}
