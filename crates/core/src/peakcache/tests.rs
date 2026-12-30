//! Unit tests for the on-disk peak cache key, round-trip persistence, and staleness checks.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use crate::document::WavePeaks;

use super::codec::MAGIC;
use super::*;

#[path = "tests/eviction.rs"]
mod eviction;

/// Creates and returns a fresh temporary directory scoped to this test name.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-peakcache-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Builds a two-channel peak pyramid from opposite-polarity sine waves.
fn sample_peaks(frames: usize) -> Vec<WavePeaks> {
    let a: Vec<f32> = (0..frames).map(|i| (i as f32 * 0.01).sin()).collect();
    let b: Vec<f32> = a.iter().map(|v| -v).collect();
    vec![WavePeaks::from_samples(&a), WavePeaks::from_samples(&b)]
}

/// Writes `bytes` to `dir/name` and computes its cache key.
fn key_for(dir: &Path, name: &str, bytes: &[u8]) -> Key {
    let p = dir.join(name);
    fs::write(&p, bytes).unwrap();
    Key::of_file(&p).unwrap()
}

#[test]
fn the_key_follows_size_time_and_header() {
    let dir = scratch("key");
    let k1 = key_for(&dir, "a.wav", b"RIFF-one");
    assert_eq!(Key::of_file(&dir.join("a.wav")).unwrap(), k1, "same file, same key");
    let k2 = key_for(&dir, "a.wav", b"RIFF-two!");
    assert_ne!(k1.size, k2.size);
    assert_ne!(k1.header_hash, k2.header_hash);
    assert_eq!(k1.file_name(), k2.file_name(), "the cache file is named by the path");
    let other = key_for(&dir, "b.wav", b"RIFF-one");
    assert_ne!(k1.file_name(), other.file_name());
    assert!(k1.file_name().ends_with(".peaks"));
    // A changed time alone changes the key.
    let f = File::options().write(true).open(dir.join("a.wav")).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000)).unwrap();
    drop(f);
    assert_ne!(Key::of_file(&dir.join("a.wav")).unwrap().mtime_ns, k2.mtime_ns);
    assert!(Key::of_file(&dir.join("missing.wav")).is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn peaks_round_trip_exactly() {
    let dir = scratch("round");
    let cache = dir.join("cache");
    let key = key_for(&dir, "a.wav", b"RIFF-x");
    let peaks = sample_peaks(10_000);
    assert_eq!(load(&cache, &key, 2, 10_000).unwrap_err(), Miss::Absent);
    store(&cache, &key, 10_000, &peaks, DEFAULT_CAP_BYTES).unwrap();
    assert_eq!(load(&cache, &key, 2, 10_000).unwrap(), peaks);
    assert!(cache.read_dir().unwrap().flatten().all(|e| e.path().extension().is_some_and(|x| x == EXT)), "no temporary files left");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_changed_source_is_stale_and_is_replaced() {
    let dir = scratch("stale");
    let cache = dir.join("cache");
    let key = key_for(&dir, "a.wav", b"RIFF-x");
    let peaks = sample_peaks(5_000);
    store(&cache, &key, 5_000, &peaks, DEFAULT_CAP_BYTES).unwrap();
    // Size, header, time, channel count and length each make the entry stale.
    let mut k = key.clone();
    k.size += 1;
    assert_eq!(load(&cache, &k, 2, 5_000).unwrap_err(), Miss::Stale);
    let mut k = key.clone();
    k.header_hash ^= 1;
    assert_eq!(load(&cache, &k, 2, 5_000).unwrap_err(), Miss::Stale);
    let mut k = key.clone();
    k.mtime_ns += 1;
    assert_eq!(load(&cache, &k, 2, 5_000).unwrap_err(), Miss::Stale);
    assert_eq!(load(&cache, &key, 1, 5_000).unwrap_err(), Miss::Stale);
    assert_eq!(load(&cache, &key, 2, 5_001).unwrap_err(), Miss::Stale);
    // Storing for the new version replaces the old entry: one file, and the old key now misses.
    let mut newer = key.clone();
    newer.mtime_ns += 1;
    let peaks2 = sample_peaks(6_000);
    store(&cache, &newer, 6_000, &peaks2, DEFAULT_CAP_BYTES).unwrap();
    assert_eq!(info(&cache).0, 1);
    assert_eq!(load(&cache, &newer, 2, 6_000).unwrap(), peaks2);
    assert_eq!(load(&cache, &key, 2, 5_000).unwrap_err(), Miss::Stale);
    let _ = fs::remove_dir_all(&dir);
}
