use std::sync::Arc;

use crate::store::{BlockId, MAX_CACHE_BYTES, MIN_CACHE_BYTES};

use super::{BlockCache, Cache, CacheKey, CacheStats, SPARE_BUFFERS, default_cache_bytes};

fn key(store: u64, block: u64) -> CacheKey {
    CacheKey { store, block: BlockId(block) }
}

fn samples(len: usize, val: f32) -> Arc<Vec<f32>> {
    Arc::new(vec![val; len])
}

#[test]
fn insert_and_get_tracks_hits_misses_and_peaks() {
    let mut cache = Cache::new(64);
    let k1 = key(1, 1);
    let k2 = key(1, 2);

    cache.insert(k1, samples(4, 0.5));
    let hit = cache.get(k1);
    assert_eq!(hit.as_deref().map(Vec::as_slice), Some([0.5; 4].as_slice()));
    assert!(cache.get(k2).is_none());

    assert_eq!(cache.stats(), CacheStats { budget_bytes: 64, blocks: 1, bytes: 16, peak_blocks: 1, peak_bytes: 16, hits: 1, misses: 1 });
}

#[test]
fn lru_evicts_least_recently_used_entry() {
    let mut cache = Cache::new(32);
    let k1 = key(1, 1);
    let k2 = key(1, 2);
    let k3 = key(1, 3);

    cache.insert(k1, samples(4, 1.0));
    cache.insert(k2, samples(4, 2.0));
    // Touch k1 so k2 becomes the oldest entry.
    assert!(cache.get(k1).is_some());

    cache.insert(k3, samples(4, 3.0));
    assert!(cache.get(k2).is_none());
    assert!(cache.get(k1).is_some());
    assert!(cache.get(k3).is_some());
    assert_eq!(cache.stats().blocks, 2);
    assert_eq!(cache.stats().bytes, 32);
}

#[test]
fn oversized_and_duplicate_inserts_are_ignored() {
    let mut cache = Cache::new(16);
    let k1 = key(1, 1);

    // 8 f32 samples = 32 bytes > 16-byte budget.
    cache.insert(k1, samples(8, 9.0));
    assert_eq!(cache.stats().blocks, 0);

    cache.insert(k1, samples(4, 1.0));
    cache.insert(k1, samples(4, 2.0));
    assert_eq!(cache.get(k1).as_deref().map(Vec::as_slice), Some([1.0; 4].as_slice()));
    assert_eq!(cache.stats().blocks, 1);
}

#[test]
fn set_budget_evicts_oldest_until_within_limit() {
    let mut cache = Cache::new(48);
    let k1 = key(1, 1);
    let k2 = key(1, 2);
    let k3 = key(1, 3);

    cache.insert(k1, samples(4, 1.0));
    cache.insert(k2, samples(4, 2.0));
    cache.insert(k3, samples(4, 3.0));

    cache.set_budget(16);
    assert_eq!(cache.stats().budget_bytes, 16);
    assert_eq!(cache.stats().blocks, 1);
    assert_eq!(cache.stats().bytes, 16);
    assert!(cache.get(k1).is_none());
    assert!(cache.get(k2).is_none());
    assert!(cache.get(k3).is_some());
}

#[test]
fn remove_and_remove_store_drop_matching_entries() {
    let mut cache = Cache::new(64);
    let s1 = cache.register_store();
    let s2 = cache.register_store();
    assert_ne!(s1, s2);

    cache.insert(key(s1, 1), samples(4, 1.0));
    cache.insert(key(s1, 2), samples(4, 2.0));
    cache.insert(key(s2, 1), samples(4, 3.0));

    cache.remove(key(s1, 1));
    assert!(cache.get(key(s1, 1)).is_none());
    assert_eq!(cache.stats().blocks, 2);

    cache.remove_store(s1);
    assert!(cache.get(key(s1, 2)).is_none());
    assert!(cache.get(key(s2, 1)).is_some());
    assert_eq!(cache.stats().blocks, 1);
}

#[test]
fn clear_resets_stats_and_preserves_store_counter() {
    let mut cache = Cache::new(64);
    let s1 = cache.register_store();
    cache.insert(key(s1, 1), samples(4, 1.0));
    assert!(cache.get(key(s1, 1)).is_some());

    cache.clear();
    assert_eq!(cache.stats(), CacheStats { budget_bytes: 64, ..CacheStats::default() });
    assert_eq!(cache.register_store(), s1 + 1);
}

#[test]
fn spare_buffers_reclaim_unshared_evictions_up_to_cap() {
    let mut cache = Cache::new(16);
    let held = samples(4, 0.0);
    cache.insert(key(1, 1), held.clone());
    // Evicting a shared Arc must not push it into spare.
    cache.insert(key(1, 2), samples(4, 1.0));
    assert!(cache.spare.is_empty());
    drop(held);

    // Evicting unshared buffers fills spare up to SPARE_BUFFERS.
    for i in 3..=(SPARE_BUFFERS as u64 + 5) {
        cache.insert(key(1, i), samples(4, i as f32));
    }
    assert_eq!(cache.spare.len(), SPARE_BUFFERS);
}

#[test]
fn block_cache_handle_equality_clone_and_budget() {
    let a = BlockCache::new(64);
    let b = a.clone();
    let c = BlockCache::new(64);

    assert_eq!(a, b);
    assert_ne!(a, c);
    assert!(format!("{a:?}").contains("BlockCache"));

    a.set_budget(128);
    assert_eq!(b.stats().budget_bytes, 128);
    b.clear();
    assert_eq!(a.stats(), CacheStats { budget_bytes: 128, ..CacheStats::default() });
}

#[test]
fn default_cache_bytes_is_within_bounds() {
    let bytes = default_cache_bytes();
    assert!((MIN_CACHE_BYTES..=MAX_CACHE_BYTES).contains(&bytes));
}
