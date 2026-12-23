//! A3.3, A3.4 and A3.10: `SaveFormat::Mp3` is known by its path and its name; `save_mp3` writes it
//! through the craft-mp3 encoder, atomically, refusing what MP3 cannot hold before any file is made;
//! and its size is estimated at constant bit rate (`estimate_mp3_size`; `estimate_size` uses 192 kbps).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::io::{OpenOptions, open};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "save_mp3/encode_roundtrip.rs"]
mod encode_roundtrip;
#[path = "save_mp3/estimate.rs"]
mod estimate;
#[path = "save_mp3/resample_and_mono.rs"]
mod resample_and_mono;

struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temporary directory for a test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-save-mp3-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Remove the temporary directory when the guard is dropped.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A document at `rate` Hz with one channel per entry of `data`, its store in `dir/store`.
fn doc_at(dir: &Path, rate: u32, data: &[Vec<f32>]) -> DocState {
    let store = Store::create_with(&dir.join("store"), StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let channels =
        data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(store.append(b).unwrap()).unwrap()))).collect();
    DocState::new(store.clone(), channels, rate, SourceFormat::synthetic(rate, data.len() as u16)).unwrap()
}

/// A sine at `freq` Hz and `amp` peak, `frames` long, the same on every channel of `channels`.
fn tone(rate: u32, freq: f32, amp: f32, frames: usize, channels: usize) -> Vec<Vec<f32>> {
    let one: Vec<f32> = (0..frames).map(|n| amp * (2.0 * std::f32::consts::PI * freq * n as f32 / rate as f32).sin()).collect();
    vec![one; channels]
}

/// Reopen a saved MP3 file from `path` using `sessions` as the session store root.
fn reopen(path: &Path, sessions: &Path) -> DocState {
    let opts = OpenOptions { sessions_root: Some(sessions.to_path_buf()), ..OpenOptions::default() };
    open(path, &opts, &mut |_| {}, &AtomicBool::new(false)).unwrap()
}

/// A document of `frames` frames of 0.1 at `rate` Hz with `channels` channels, its store in a
/// folder under `dir` (made by the caller and removed by it).
fn silent_doc(dir: &Path, frames: u64, rate: u32, channels: usize) -> DocState {
    let folder = dir.join(format!("store-{rate}-{frames}-{channels}"));
    let store = Store::create_with(&folder, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let mut chans = Vec::with_capacity(channels);
    for _ in 0..channels {
        let mut pieces = Vec::new();
        let mut left = frames;
        while left > 0 {
            let n = left.min(BLOCK_FRAMES as u64);
            let samples = vec![0.1_f32; n as usize];
            pieces.push(Piece::whole(store.append(&samples).unwrap()).unwrap());
            left -= n;
        }
        chans.push(Channel::from_pieces(pieces));
    }
    DocState::new(store, chans, rate, SourceFormat::synthetic(rate, channels as u16)).unwrap()
}
