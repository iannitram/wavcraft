//! Task 04b acceptance tests 3, 4 and 6: 16- and 24-bit integer blocks beside f32 ones in the
//! same packs, their edge values, cold and warm reads, byte counts and pack deletion.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{
    BlockHandle, Encoding, I24_MAX, I24_MIN, Store, StoreOptions, f32_to_i16_exact, f32_to_i24_exact, i16_to_f32, i24_to_f32,
};

#[path = "encodings/packs.rs"]
mod packs;

/// A folder in the system's temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a clean temporary folder scoped to `name` and this process.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-enc-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary folder when the guard goes out of scope.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Opens a test store rooted at `dir` with the requested pack and cache sizes.
fn store(dir: &Path, pack_bytes: u64, cache_bytes: u64) -> Store {
    Store::create_with(dir, StoreOptions { pack_bytes, cache_bytes, keep: false, max_bytes: None, ..StoreOptions::default() }).unwrap()
}

/// Converts a slice of floats into their raw IEEE-754 bit patterns for exact checks.
fn bits(x: &[f32]) -> Vec<u32> {
    x.iter().map(|v| v.to_bits()).collect()
}

/// Reads all frames of `h` from `store` into a newly allocated buffer.
fn read_all(store: &Store, h: &BlockHandle) -> Vec<f32> {
    let mut out = vec![f32::NAN; h.frames() as usize];
    store.read(h.block(), 0, &mut out).unwrap();
    out
}

/// Test 3: the 24-bit edge values (and the 16-bit ones) are written and read back exactly, the
/// negative ones sign-extended; cold (from disk) and warm (from the cache).
#[test]
fn integer_edge_values_read_back_exactly() {
    let dir = TempDir::new("edges");
    let s = store(&dir.0.join("s"), 1 << 20, 64 << 20);
    let i24 = [-8_388_608, -1, 0, 1, 8_388_607, -4_194_304, 65_535, -65_536];
    let i16 = [i16::MIN, -1, 0, 1, i16::MAX];
    let h24 = s.append_i24(&i24).unwrap();
    let h16 = s.append_i16(&i16).unwrap();
    assert_eq!((h24.encoding(), h16.encoding()), (Encoding::I24, Encoding::I16));
    assert_eq!((h24.block().disk_bytes(), h16.block().disk_bytes()), (24, 10));
    let want24: Vec<f32> = i24.iter().map(|&v| v as f32 / 8_388_608.0).collect();
    let want16: Vec<f32> = i16.iter().map(|&v| f32::from(v) / 32_768.0).collect();
    assert_eq!(want24[0], -1.0);
    assert_eq!(want24[1], -1.0 / 8_388_608.0, "sign-extended, not 0x00FF_FFFF");
    for _ in 0..2 {
        s.clear_cache();
        assert_eq!(bits(&read_all(&s, &h24)), bits(&want24), "cold");
        assert_eq!(bits(&read_all(&s, &h16)), bits(&want16), "cold");
        assert_eq!(bits(&read_all(&s, &h24)), bits(&want24), "warm");
        assert_eq!(bits(&read_all(&s, &h16)), bits(&want16), "warm");
        assert!(s.cache_stats().hits >= 2);
    }
    // On disk: 3 bytes little-endian each, then 2 each.
    s.flush().unwrap();
    let pack = std::fs::read(s.pack_path(1)).unwrap();
    assert_eq!(pack.len(), 34);
    assert_eq!(&pack[..6], &[0x00, 0x00, 0x80, 0xFF, 0xFF, 0xFF]);
    assert_eq!(&pack[24..28], &[0x00, 0x80, 0xFF, 0xFF]);
    // The exact conversions back are the inverse, and refuse what has no exact integer.
    for &v in &i24 {
        assert_eq!(f32_to_i24_exact(i24_to_f32(v)), Some(v));
    }
    for &v in &i16 {
        assert_eq!(f32_to_i16_exact(i16_to_f32(v)), Some(v));
    }
    for x in [1.0f32, 1.5, -1.0 - 1.0 / 8_388_608.0, 0.1, f32::NAN, f32::INFINITY, -0.0] {
        assert_eq!(f32_to_i24_exact(x), None, "{x}: no 24-bit integer reads back as it");
    }
    assert_eq!(f32_to_i16_exact(-1.0), Some(i16::MIN));
    assert_eq!(f32_to_i16_exact(1.0 / 65_536.0), None, "between 16-bit steps");
    assert_eq!(f32_to_i24_exact(1.0 / 65_536.0), Some(128));
    assert_eq!((I24_MIN, I24_MAX), (-8_388_608, 8_388_607));
}

/// Block `k`'s samples in `encoding` (as the f32 a read must return), `frames` long.
fn content(k: usize, encoding: Encoding, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|i| {
            let n = (k * 7_919 + i * 31) as i64;
            match encoding {
                Encoding::I16 => i16_to_f32((n % 65_536 - 32_768) as i16),
                Encoding::I24 => i24_to_f32((n * 257 % 16_777_216 - 8_388_608) as i32),
                Encoding::F32 => (n % 1_000_003) as f32 * 1.3e-6 - 0.65,
            }
        })
        .collect()
}

/// Appends `samples` to `s` using the given `encoding`.
fn append(s: &Store, encoding: Encoding, samples: &[f32]) -> Arc<BlockHandle> {
    match encoding {
        Encoding::F32 => s.append(samples),
        Encoding::I16 => s.append_i16(&samples.iter().map(|&x| f32_to_i16_exact(x).unwrap()).collect::<Vec<_>>()),
        Encoding::I24 => s.append_i24(&samples.iter().map(|&x| f32_to_i24_exact(x).unwrap()).collect::<Vec<_>>()),
    }
    .unwrap()
}

const ENCODINGS: [Encoding; 3] = [Encoding::F32, Encoding::I16, Encoding::I24];
