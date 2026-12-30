//! Mix Paste (f22): every mode, the volumes, invert, crossfade and loops, checked sample by sample
//! on small synthetic clips, plus the history step and the streaming path.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use wavcraft_core::doc::edit::{self, Change, ChannelMask, MixMode, MixOptions};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "mix_paste/modes.rs"]
mod modes;
#[path = "mix_paste/options_and_blocks.rs"]
mod options_and_blocks;

const RATE: u32 = 48_000;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-mix-test-{}-{name}", std::process::id()));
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

/// Create a backing [`Store`] in `dir`.
fn store(dir: &Path) -> Store {
    Store::create_with(dir, StoreOptions { pack_bytes: 1 << 30, cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap()
}

/// Build a [`DocState`] from per-channel sample slices.
fn doc_from(s: &Store, data: &[Vec<f32>]) -> DocState {
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Read all channels of `doc` into memory.
fn content(doc: &DocState) -> Vec<Vec<f32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// A mono doc of 8 frames (1..=8) and a clip of 3 frames (10, 20, 30) copied from a second doc.
fn setup(t: &TempDir, mode: MixMode) -> (DocState, edit::Clip, MixOptions) {
    let s = store(&t.0);
    let doc = doc_from(&s, &[vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]]);
    let src = doc_from(&s, &[vec![10.0, 20.0, 30.0]]);
    let clip = edit::copy(&src, 0..3, ChannelMask::ALL).unwrap();
    (doc, clip, MixOptions::new(mode))
}

/// Run `edit::mix_paste` across all channels.
fn run(doc: &DocState, at: u64, clip: &edit::Clip, opts: &MixOptions) -> edit::Edit {
    edit::mix_paste(doc, at, clip, ChannelMask::ALL, opts, &AtomicBool::new(false)).unwrap()
}
