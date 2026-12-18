use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use crate::document::WavePeaks;

use super::codec::MAGIC;
use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-peakcache-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_peaks(frames: usize) -> Vec<WavePeaks> {
    let a: Vec<f32> = (0..frames).map(|i| (i as f32 * 0.01).sin()).collect();
    let b: Vec<f32> = a.iter().map(|v| -v).collect();
    vec![WavePeaks::from_samples(&a), WavePeaks::from_samples(&b)]
}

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

#[test]
fn a_damaged_cache_file_is_ignored_and_replaced() {
    let dir = scratch("corrupt");
    let cache = dir.join("cache");
    let key = key_for(&dir, "a.wav", b"RIFF-x");
    let peaks = sample_peaks(5_000);
    store(&cache, &key, 5_000, &peaks, DEFAULT_CAP_BYTES).unwrap();
    let file = cache.join(key.file_name());
    let good = fs::read(&file).unwrap();
    // Garbage, a truncation, a flipped payload byte, an empty file, a wrong magic.
    let mut flipped = good.clone();
    let last = flipped.len() - 5;
    flipped[last] ^= 0xff;
    let mut wrong_magic = good.clone();
    wrong_magic[0] = b'X';
    for bad in [b"not a cache file at all".to_vec(), good[..good.len() / 2].to_vec(), flipped, Vec::new(), wrong_magic, good[..20].to_vec()] {
        fs::write(&file, &bad).unwrap();
        assert_eq!(load(&cache, &key, 2, 5_000).unwrap_err(), Miss::Corrupt, "{} bytes", bad.len());
    }
    // A directory where the file should be is also not a crash.
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    assert!(load(&cache, &key, 2, 5_000).is_err());
    assert!(store(&cache, &key, 5_000, &peaks, DEFAULT_CAP_BYTES).is_err(), "cannot replace a folder; the error is returned, not a panic");
    fs::remove_dir(&file).unwrap();
    store(&cache, &key, 5_000, &peaks, DEFAULT_CAP_BYTES).unwrap();
    assert_eq!(load(&cache, &key, 2, 5_000).unwrap(), peaks);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_oldest_entries_go_first_when_over_the_cap() {
    let dir = scratch("evict");
    let cache = dir.join("cache");
    let peaks = sample_peaks(20_000);
    let mut keys = Vec::new();
    for i in 0..4u64 {
        let key = key_for(&dir, &format!("f{i}.wav"), format!("RIFF-{i}").as_bytes());
        store(&cache, &key, 20_000, &peaks, u64::MAX).unwrap();
        let f = File::options().write(true).open(cache.join(key.file_name())).unwrap();
        f.set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000 + i * 100)).unwrap();
        keys.push(key);
    }
    let (n, bytes) = info(&cache);
    assert_eq!(n, 4);
    let one = bytes / 4;
    // A hit makes entry 0 the newest, so entries 1 and 2 are the oldest.
    load(&cache, &keys[0], 2, 20_000).unwrap();
    let gone = evict(&cache, one * 2 + one / 2);
    assert_eq!(gone, 2);
    assert!(load(&cache, &keys[0], 2, 20_000).is_ok());
    assert!(load(&cache, &keys[3], 2, 20_000).is_ok());
    assert_eq!(load(&cache, &keys[1], 2, 20_000).unwrap_err(), Miss::Absent);
    assert_eq!(load(&cache, &keys[2], 2, 20_000).unwrap_err(), Miss::Absent);
    // The cap applies on every store, too.
    let key = key_for(&dir, "f9.wav", b"RIFF-9");
    store(&cache, &key, 20_000, &peaks, one).unwrap();
    assert!(info(&cache).1 <= one, "{:?}", info(&cache));
    let n = info(&cache).0;
    assert_eq!(clear(&cache), n);
    let _ = fs::remove_dir_all(&dir);
}

/// A file in an older version's format (its own magic, otherwise intact) is a stale miss, not
/// damage, and the next store replaces it.
#[test]
fn an_old_version_file_is_a_miss_and_is_rebuilt() {
    let dir = scratch("old-version");
    let cache = dir.join("cache");
    let key = key_for(&dir, "a.wav", b"RIFF-x");
    let peaks = sample_peaks(5_000);
    store(&cache, &key, 5_000, &peaks, DEFAULT_CAP_BYTES).unwrap();
    let file = cache.join(key.file_name());
    let current = fs::read(&file).unwrap();
    for old in [b"WCPEAK03", b"WCPEAK02", b"WCPEAK01"] {
        let mut bytes = current.clone();
        bytes[..MAGIC.len()].copy_from_slice(old);
        fs::write(&file, &bytes).unwrap();
        assert_eq!(load(&cache, &key, 2, 5_000).unwrap_err(), Miss::Stale, "{}", String::from_utf8_lossy(old));
        store(&cache, &key, 5_000, &peaks, DEFAULT_CAP_BYTES).unwrap();
        assert_eq!(load(&cache, &key, 2, 5_000).unwrap(), peaks);
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn clear_removes_only_cache_files() {
    let dir = scratch("clear");
    let cache = dir.join("cache");
    let key = key_for(&dir, "a.wav", b"RIFF-x");
    store(&cache, &key, 100, &[WavePeaks::from_samples(&[0.5; 100])], DEFAULT_CAP_BYTES).unwrap();
    fs::write(cache.join("notes.txt"), "keep").unwrap();
    assert_eq!(clear(&cache), 1);
    assert_eq!(info(&cache), (0, 0));
    assert!(cache.join("notes.txt").exists());
    assert_eq!(clear(&dir.join("nowhere")), 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn oversized_peak_file_is_rejected_as_corrupt() -> std::io::Result<()> {
    let dir = scratch("oversized");
    let cache = dir.join("cache");
    fs::create_dir_all(&cache)?;
    let key = key_for(&dir, "big.wav", b"RIFF-big");
    let path = cache.join(key.file_name());
    let f = File::create(&path)?;
    f.set_len(MAX_PEAK_FILE_BYTES + 1)?;
    drop(f);
    let res = load(&cache, &key, 2, 5_000);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(res, Err(Miss::Corrupt));
    Ok(())
}
