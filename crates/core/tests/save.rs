//! Task 06, first part: WAV save. Numbers refer to task 06's acceptance tests.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::io::{OpenOptions, open};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[cfg(target_os = "linux")]
#[path = "save/access_lists.rs"]
mod access_lists;
#[path = "save/aiff_and_flac.rs"]
mod aiff_and_flac;
#[path = "save/atomic_and_temps.rs"]
mod atomic_and_temps;
#[cfg(unix)]
#[path = "save/links_and_modes.rs"]
mod links_and_modes;
#[path = "save/markers.rs"]
mod markers;
#[path = "save/rf64_and_options.rs"]
mod rf64_and_options;
#[path = "save/tags.rs"]
mod tags;
#[path = "save/wav_roundtrip.rs"]
mod wav_roundtrip;

pub(crate) const RATE: u32 = 48_000;

/// A folder in the system's temp directory, removed when dropped.
pub(crate) struct TempDir(pub(crate) PathBuf);

impl TempDir {
    /// Create a clean scratch folder for `name`.
    pub(crate) fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-save-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Remove the scratch folder when dropped.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Build a synthetic `DocState` in a fresh store at `dir` holding `data`.
pub(crate) fn doc_from(dir: &Path, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Read every channel of `doc` into sample vectors.
pub(crate) fn content(doc: &DocState) -> Vec<Vec<f32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Convert sample vectors to raw IEEE-754 bit patterns.
pub(crate) fn bits(v: &[Vec<f32>]) -> Vec<Vec<u32>> {
    v.iter().map(|c| c.iter().map(|x| x.to_bits()).collect()).collect()
}

/// Reopen `path` into a session store under `sessions`.
pub(crate) fn reopen(path: &Path, sessions: &Path) -> DocState {
    let opts = OpenOptions { sessions_root: Some(sessions.to_path_buf()), ..OpenOptions::default() };
    open(path, &opts, &mut |_| {}, &AtomicBool::new(false)).unwrap()
}

/// Values exactly representable at `bits` (full scale ±1), across the whole range, stereo,
/// longer than two blocks so the writer crosses block edges.
pub(crate) fn exact(bits: u32, frames: usize) -> Vec<Vec<f32>> {
    let scale = (1u64 << (bits - 1)) as f64;
    (0..2)
        .map(|c| (0..frames).map(|k| (((k * 7_919 + c * 104_729) as u64 % (2 * scale as u64)) as f64 - scale) as f32 / scale as f32).collect())
        .collect()
}

/// Stereo floating-point test data with over-unity and sub-micro peaks.
pub(crate) fn float_data(frames: usize) -> Vec<Vec<f32>> {
    vec![(0..frames).map(|k| (k as f32 * 0.37).sin() * 1.7).collect(), (0..frames).map(|k| -(k as f32) * 1e-6).collect()]
}
