//! f79: Extract Channels to Mono Files and Export Audio of Range Markers.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use wavcraft_core::Markers;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::export::{DEFAULT_CHANNEL_PATTERN, DEFAULT_RANGE_PATTERN, ExportError, ExportOptions, export_ranges, extract_channels};
use wavcraft_core::io::{OpenOptions, open};
use wavcraft_core::save::{SampleType, temp_files};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "export/ranges.rs"]
mod ranges;

const RATE: u32 = 48_000;

struct TempDir(PathBuf);

impl TempDir {
    /// Creates a fresh temporary directory scoped to this process and `name`.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-export-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary directory on drop.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Distinct samples per channel, longer than two blocks.
fn data(channels: usize) -> Vec<Vec<f32>> {
    let n = 2 * BLOCK_FRAMES + 12_345;
    (0..channels).map(|c| (0..n).map(|i| (((i * (c + 3)) % 2000) as f32 - 1000.0) / 1024.0 + c as f32 / 4096.0).collect()).collect()
}

/// Builds a document in `dir` from `data` and adds the named range markers.
fn doc_from(dir: &Path, data: &[Vec<f32>], ranges: &[(&str, u64, u64)]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    let doc = DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap();
    let mut m = Markers::new();
    for (name, a, b) in ranges {
        m = m.with_added(*a..*b, Some(name)).unwrap();
    }
    doc.with_markers(Arc::new(m))
}

/// Reopens `path` using `sessions` as the session storage root.
fn reopen(path: &Path, sessions: &Path) -> DocState {
    let opts = OpenOptions { sessions_root: Some(sessions.to_path_buf()), ..OpenOptions::default() };
    open(path, &opts, &mut |_| {}, &AtomicBool::new(false)).unwrap()
}

/// Reads all samples from channel `ch` of `doc`.
fn channel_of(doc: &DocState, ch: usize) -> Vec<f32> {
    let mut v = vec![f32::NAN; doc.len_frames() as usize];
    assert_eq!(doc.read(ch, 0, &mut v).unwrap(), v.len());
    v
}

/// Converts samples to raw IEEE 754 bit patterns for exact comparison.
fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

/// Creates `Float32` export options with the given filename `pattern`.
fn opts(pattern: &str) -> ExportOptions {
    ExportOptions::new(SampleType::Float32, pattern)
}

/// Lists sorted entry filenames inside `dir`.
fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

#[test]
fn extracted_channels_are_sample_identical_to_the_source_channels() {
    let t = TempDir::new("extract");
    let src = data(2);
    let doc = doc_from(&t.0.join("s"), &src, &[]);
    let out = t.0.join("out");
    let files = extract_channels(&doc, &out, "song", &opts(DEFAULT_CHANNEL_PATTERN), &mut |_| {}).unwrap();
    assert_eq!(names(&out), ["song_L.wav", "song_R.wav"]);
    assert_eq!(files.len(), 2);
    for (ch, f) in files.iter().enumerate() {
        let d = reopen(f, &t.0.join("r"));
        assert_eq!(d.channel_count(), 1, "mono");
        assert_eq!(d.sample_rate(), RATE);
        assert_eq!(bits(&channel_of(&d, 0)), bits(&src[ch]), "channel {ch}");
    }
    // The original is untouched.
    assert_eq!(bits(&channel_of(&doc, 0)), bits(&src[0]));
    assert_eq!(doc.channel_count(), 2);
}

#[test]
fn six_channels_get_numbered_names_and_a_mono_file_is_refused() {
    let t = TempDir::new("six");
    let doc = doc_from(&t.0.join("s"), &data(6), &[]);
    let out = t.0.join("out");
    extract_channels(&doc, &out, "surround", &opts("{base}-{channel}"), &mut |_| {}).unwrap();
    assert_eq!(names(&out), ["surround-C1.wav", "surround-C2.wav", "surround-C3.wav", "surround-C4.wav", "surround-C5.wav", "surround-C6.wav"]);
    let mono = doc_from(&t.0.join("m"), &data(1), &[]);
    assert!(matches!(extract_channels(&mono, &t.0.join("o2"), "m", &opts("{name}_{channel}"), &mut |_| {}), Err(ExportError::Nothing(_))));
}
