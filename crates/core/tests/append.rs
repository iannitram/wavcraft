//! f57: Open Append (to the current document, to a new one) and the rate check of `open_into`.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::DocState;
use wavcraft_core::doc::append::{APPEND, append_files, new_from_files};
use wavcraft_core::doc::history::History;
use wavcraft_core::io::{self, OpenError, OpenOptions};
use wavcraft_core::markers::Shift;
use wavcraft_core::store::{Store, StoreOptions};

#[path = "append/cases.rs"]
mod cases;

const BLOCKS: u64 = 70_000; // more than one 65,536-frame block

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-core-append-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Remove the temporary test directory.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The 16-bit value of frame `i` of channel `c` of file number `seed`.
fn value(seed: i16, c: usize, i: u64) -> i16 {
    ((i as i64 * 37 + c as i64 * 1_001 + i64::from(seed) * 5_003) % 20_000) as i16 - 10_000
}

/// Write a deterministic 16-bit PCM WAV file for append tests.
fn write_wav(path: &Path, rate: u32, channels: u16, frames: u64, seed: i16) {
    let data_len = frames as u32 * u32::from(channels) * 2;
    let mut b = Vec::new();
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&channels.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * u32::from(channels) * 2).to_le_bytes());
    b.extend_from_slice(&(channels * 2).to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..frames {
        for c in 0..channels as usize {
            b.extend_from_slice(&value(seed, c, i).to_le_bytes());
        }
    }
    std::fs::write(path, b).unwrap();
}

/// Build [`OpenOptions`] pointing at `root` for session storage.
fn opts(root: &Path) -> OpenOptions {
    OpenOptions { sessions_root: Some(root.to_path_buf()), ..OpenOptions::default() }
}

/// Open `path` into a new [`DocState`] rooted at `root`.
fn open(root: &Path, path: &Path) -> DocState {
    io::open(path, &opts(root), &mut |_| {}, &AtomicBool::new(false)).unwrap()
}

/// Read all frames of channel `ch` from `doc`.
fn read_all(doc: &DocState, ch: usize) -> Vec<f32> {
    let mut out = vec![0.0; doc.len_frames() as usize];
    assert_eq!(doc.read(ch, 0, &mut out).unwrap(), out.len());
    out
}

/// Expected normalized `f32` value for frame `i` of channel `c`.
fn f(seed: i16, c: usize, i: u64) -> f32 {
    f32::from(value(seed, c, i)) / 32_768.0
}
