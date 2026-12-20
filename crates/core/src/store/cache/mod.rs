//! Shared LRU block cache and memory budget helpers.

mod budget;
mod handle;
mod lru;
#[cfg(test)]
mod tests;

pub use budget::{default_cache_bytes, physical_memory};
pub use handle::BlockCache;
pub use lru::CacheStats;
pub(super) use lru::{Cache, CacheKey, SPARE_BUFFERS, Samples};
