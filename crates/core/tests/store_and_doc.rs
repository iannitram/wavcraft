//! Task 03 acceptance tests 1-7 and 12: the store, its cache and live counts, and the piece table.
//! (Tests 8-11, streamed open of the kit files, are in `crates/testkit/tests/open.rs`.)

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "store_and_doc/blocks_and_concurrency.rs"]
mod blocks_and_concurrency;
#[path = "store_and_doc/cache.rs"]
mod cache;
#[path = "store_and_doc/packs_and_sessions.rs"]
mod packs_and_sessions;
#[path = "store_and_doc/piece_table.rs"]
mod piece_table;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use proptest::prelude::*;
use wavcraft_core::doc::{Channel, Piece};
use wavcraft_core::store::{BLOCK_FRAMES, BlockHandle, Store, StoreOptions};

/// A folder in the system's temp directory, removed when dropped.
pub(crate) struct TempDir(pub(crate) PathBuf);

impl TempDir {
    /// Creates a fresh temporary directory for a test case.
    pub(crate) fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-core-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary directory when dropped.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Creates a test [`Store`] at `dir` with the given pack and cache byte budgets.
pub(crate) fn store(dir: &Path, pack_bytes: u64, cache_bytes: u64) -> Store {
    Store::create_with(dir, StoreOptions { pack_bytes, cache_bytes, keep: false, max_bytes: None, ..StoreOptions::default() }).unwrap()
}

/// Sample `i` of test block `k`: exact in f32, different for every (k, i) that matters here.
pub(crate) fn sample_at(k: usize, i: usize) -> f32 {
    ((k * 7_919 + i * 31) % 1_000_003) as f32 - 500_000.0
}

/// Generates `frames` deterministic samples for test block `k`.
pub(crate) fn block_samples(k: usize, frames: usize) -> Vec<f32> {
    (0..frames).map(|i| sample_at(k, i)).collect()
}

/// Converts each `f32` in `x` to its raw IEEE-754 bit pattern.
pub(crate) fn bits(x: &[f32]) -> Vec<u32> {
    x.iter().map(|v| v.to_bits()).collect()
}

/// Reads all frames of `h` from `store`.
pub(crate) fn read_all(store: &Store, h: &BlockHandle) -> Vec<f32> {
    let mut out = vec![f32::NAN; h.frames() as usize];
    store.read(h.block(), 0, &mut out).unwrap();
    out
}

/// Block sizes; picks of (block, offset, len); reads of (start, frames).
type Layout = (Vec<usize>, Vec<(usize, u32, u32)>, Vec<(u64, usize)>);

pub(crate) const BLOCK_BYTES: u64 = BLOCK_FRAMES as u64 * 4;

/// Random pieces of random blocks, for the property test.
fn arb_layout() -> impl Strategy<Value = Layout> {
    (
        prop::collection::vec(1usize..=3_000, 1..6),
        prop::collection::vec((0usize..6, 0u32..3_000, 1u32..3_000), 1..40),
        prop::collection::vec((0u64..200_000, 0usize..9_000), 1..20),
    )
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// Test 5: a channel built from random pieces of random blocks (and the zero block) reads
    /// any range exactly as a plain `Vec<f32>` built the same way.
    #[test]
    fn a_channel_of_random_pieces_reads_like_the_reference((sizes, picks, reads) in arb_layout()) {
        let dir = TempDir::new("t5");
        let s = store(&dir.0.join("s"), 3 * BLOCK_BYTES, 4 * 3_000 * 4);
        let blocks: Vec<(Arc<BlockHandle>, Vec<f32>)> = sizes.iter().enumerate().map(|(k, &n)| {
            let samples = block_samples(k + 1, n);
            (s.append(&samples).unwrap(), samples)
        }).collect();
        let mut ch = Channel::new();
        let mut model: Vec<f32> = Vec::new();
        for (b, off, len) in picks {
            if b == 5 {
                ch.push(Piece::zeros(len).unwrap());
                model.extend(std::iter::repeat_n(0.0, len as usize));
                continue;
            }
            let (h, samples) = &blocks[b % blocks.len()];
            let off = off % h.frames();
            let len = len.min(h.frames() - off);
            ch.push(Piece::new(h.clone(), off, len).unwrap());
            model.extend_from_slice(&samples[off as usize..(off + len) as usize]);
        }
        prop_assert_eq!(ch.len(), model.len() as u64);
        s.clear_cache();
        for (start, n) in reads {
            let start = start % (model.len() as u64 + 5);
            let mut out = vec![f32::NAN; n];
            let got = ch.read(&s, start, &mut out).unwrap();
            let from = (start as usize).min(model.len());
            let want = &model[from..(from + n).min(model.len())];
            prop_assert_eq!(got, want.len());
            prop_assert_eq!(bits(&out[..got]), bits(want));
        }
    }
}
