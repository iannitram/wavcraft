//! Per-store and shared block-cache budget enforcement and default cache sizing tests.

use std::sync::Arc;

use wavcraft_core::store::{BLOCK_FRAMES, BlockCache, BlockHandle, Store, StoreOptions};

use super::{BLOCK_BYTES, TempDir, bits, block_samples, read_all, store};

/// Test 2: a budget of 4 blocks never holds more than 4, and reads stay right.
#[test]
fn the_cache_keeps_to_its_budget() {
    let dir = TempDir::new("t2");
    let s = store(&dir.0.join("s"), 1 << 30, 4 * BLOCK_BYTES);
    let blocks: Vec<Arc<BlockHandle>> = (0..100).map(|k| s.append(&block_samples(k, BLOCK_FRAMES)).unwrap()).collect();
    s.clear_cache();
    for _ in 0..3 {
        for (k, h) in blocks.iter().enumerate() {
            let mut out = vec![0.0; 100];
            s.read(h.block(), 1_000, &mut out).unwrap();
            assert_eq!(bits(&out), bits(&block_samples(k, 1_100)[1_000..]), "block {k}");
            let st = s.cache_stats();
            assert!(st.blocks <= 4 && st.bytes <= 4 * BLOCK_BYTES, "{st:?}");
        }
    }
    let st = s.cache_stats();
    assert!(st.peak_blocks <= 4 && st.peak_bytes <= 4 * BLOCK_BYTES, "{st:?}");
    assert_eq!(st.peak_blocks, 4);
    // The last four read are the ones held: reading them again hits.
    let before = s.cache_stats().hits;
    for h in &blocks[96..] {
        read_all(&s, h);
    }
    assert_eq!(s.cache_stats().hits, before + 4);
}

/// The default cache budget: 1/16 of physical memory, 256 MB to 1 GB.
#[test]
fn the_default_cache_budget_is_clamped() {
    let b = wavcraft_core::store::default_cache_bytes();
    assert!((256 << 20..=1 << 30).contains(&b), "{b}");
    assert!(wavcraft_core::store::physical_memory().is_some());
}

#[test]
fn shared_block_cache_evicts_across_stores_and_respects_one_budget() {
    let t1 = TempDir::new("shared-1");
    let t2 = TempDir::new("shared-2");
    let t3 = TempDir::new("shared-3");
    // 4 blocks of 1000 samples = 16000 bytes budget. Each store writes 3 blocks (12000 bytes),
    // so 3 stores together would need 36000 bytes if they didn't share one budget.
    let block_len = 1_000usize;
    let block_bytes = (block_len * 4) as u64;
    let budget = block_bytes * 4;
    let cache = BlockCache::new(budget);
    let opts = || StoreOptions { pack_bytes: 1 << 20, cache: Some(cache.clone()), ..StoreOptions::default() };

    let s1 = Store::create_with(&t1.0, opts()).unwrap();
    let s2 = Store::create_with(&t2.0, opts()).unwrap();
    let s3 = Store::create_with(&t3.0, opts()).unwrap();

    let append_three = |s: &Store, seed: usize| -> Vec<Arc<BlockHandle>> {
        (0..3)
            .map(|i| {
                let data = block_samples(seed * 10 + i, block_len);
                s.append(&data).unwrap()
            })
            .collect()
    };
    let h1 = append_three(&s1, 1);
    let h2 = append_three(&s2, 2);
    let h3 = append_three(&s3, 3);

    let mut buf = vec![0.0f32; block_len];
    for (seed, (s, hs)) in [(1usize, (&s1, &h1)), (2, (&s2, &h2)), (3, (&s3, &h3))] {
        for (i, h) in hs.iter().enumerate() {
            s.read(h.block(), 0, &mut buf).unwrap();
            assert_eq!(bits(&buf), bits(&block_samples(seed * 10 + i, block_len)), "store {seed} block {i} data mismatch");
            let st = cache.stats();
            assert!(st.bytes <= budget, "cached bytes {} exceeded budget {}", st.bytes, budget);
            assert!(st.peak_bytes <= budget, "peak cached bytes {} exceeded budget {}", st.peak_bytes, budget);
        }
    }
    assert_eq!(cache.stats().bytes, budget);

    // Dropping the most recently read store removes its blocks from the shared cache.
    drop(h3);
    drop(s3);
    let bytes_after_s3 = cache.stats().bytes;
    assert!(bytes_after_s3 <= block_bytes, "expected s3's 3 blocks removed, got {bytes_after_s3}");

    // Shrinking the budget evicts down to the new budget.
    cache.set_budget(block_bytes / 2);
    assert!(cache.stats().bytes <= block_bytes / 2);
    drop((h1, h2, s1, s2));
    assert_eq!(cache.stats().bytes, 0);
}
