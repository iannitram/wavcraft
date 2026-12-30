//! A134: surround and many-channel files. Open and save keep the channel count, the samples and
//! the speaker mask; an edit on some channels leaves the others alone.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::channels;
use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::io::{OpenError, OpenOptions, open};
use wavcraft_core::save::{SampleType, save_wav};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "multichannel/edits_and_limits.rs"]
mod edits_and_limits;
#[path = "multichannel/round_trip.rs"]
mod round_trip;

const RATE: u32 = 48_000;

/// Temporary directory removed automatically when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a unique empty directory under the system temp folder.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-mc-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary directory and its contents.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Channel `c` of `n`: values exactly representable in 16 bits, different in every channel.
fn data(n: usize, frames: usize) -> Vec<Vec<f32>> {
    (0..n).map(|c| (0..frames).map(|k| (((k * 31 + c * 977) % 65_536) as f32 - 32_768.0) / 32_768.0).collect()).collect()
}

/// Builds a document with the given channel samples and optional speaker mask.
fn doc_from(dir: &Path, data: &[Vec<f32>], mask: Option<u32>) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    let mut src = SourceFormat::synthetic(RATE, data.len() as u16);
    src.channel_mask = mask;
    DocState::new(s.clone(), chans, RATE, src).unwrap()
}

/// Reads all samples for every channel of `doc`.
fn content(doc: &DocState) -> Vec<Vec<f32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Reads all samples for every channel of `clip`.
fn clip_content(clip: &edit::Clip) -> Vec<Vec<f32>> {
    (0..clip.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; clip.len_frames() as usize];
            assert_eq!(clip.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Opens `path` using `sessions` as the session store root.
fn reopen(path: &Path, sessions: &Path) -> DocState {
    let opts = OpenOptions { sessions_root: Some(sessions.to_path_buf()), ..OpenOptions::default() };
    open(path, &opts, &mut |_| {}, &AtomicBool::new(false)).unwrap()
}
