//! Auto Save and crash recovery (A239, feature f10): the journal of the piece table and history,
//! written durably and read back after a "crash" (a store dropped with `keep`, which leaves the
//! folder as a killed run does). The rules fixed in #8 hold: the sweep never removes a session
//! that can be recovered, never a live one, and a failed recovery leaves every file as found.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "autosave/autosaver.rs"]
mod autosaver;
#[path = "autosave/rates_and_extras.rs"]
mod rates_and_extras;
#[path = "autosave/recovery.rs"]
mod recovery;
#[path = "autosave/safety.rs"]
mod safety;
#[path = "autosave/state_damaged.rs"]
mod state_damaged;
#[path = "autosave/state_kept.rs"]
mod state_kept;

use std::path::{Path, PathBuf};

use wavcraft_core::History;
use wavcraft_core::autosave::{Snapshot, write_journal};
use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades, PasteAt};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

pub(crate) const RATE: u32 = 48_000;
pub(crate) const NONE: Crossfades = Crossfades::NONE;

pub(crate) struct TempDir(pub(crate) PathBuf);

impl TempDir {
    /// Creates a fresh temporary directory for a test case.
    pub(crate) fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-autosave-test-{}-{name}", std::process::id()));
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

/// Builds [`StoreOptions`] with `keep = true` and the given `pack_bytes`.
pub(crate) fn opts(pack_bytes: u64) -> StoreOptions {
    StoreOptions { pack_bytes, cache_bytes: 64 << 20, keep: true, ..StoreOptions::default() }
}

/// A two-channel document of `frames` distinct values, in blocks of `block` frames.
pub(crate) fn doc(s: &Store, frames: usize, block: usize) -> DocState {
    let chans: Vec<Channel> = (0..2)
        .map(|c| {
            let v: Vec<f32> = (0..frames).map(|i| (((i * 31 + c * 7_919) % 1_000_003) as f32 - 500_000.0) / 524_288.0).collect();
            Channel::from_pieces(v.chunks(block.clamp(1, BLOCK_FRAMES)).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))
        })
        .collect();
    let mut src = SourceFormat::synthetic(RATE, 2);
    src.path = PathBuf::from("/some where/my file %1.wav");
    src.warnings = vec!["cut short: 12 frames missing".to_string()];
    DocState::new(s.clone(), chans, RATE, src).unwrap()
}

/// Reads every channel of `d` into raw `f32` bit vectors.
pub(crate) fn content(d: &DocState) -> Vec<Vec<u32>> {
    (0..d.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; d.len_frames() as usize];
            assert_eq!(d.read(c, 0, &mut v).unwrap(), v.len());
            v.iter().map(|x| x.to_bits()).collect()
        })
        .collect()
}

/// A history with a few edits of different kinds.
pub(crate) fn edited(s: &Store, frames: usize, block: usize) -> History {
    let mut h = History::new(doc(s, frames, block), u64::MAX);
    let cur = h.current().clone();
    h.push_edit(edit::delete(&cur, 1_000..9_000, ChannelMask::ALL, NONE).unwrap());
    let cur = h.current().clone();
    h.push_edit(edit::silence(&cur, 500..2_500, ChannelMask::only(1), NONE).unwrap());
    let cur = h.current().clone();
    let (cut, clip) = edit::cut(&cur, 3_000..6_000, ChannelMask::ALL, NONE).unwrap();
    h.push_edit(cut);
    let cur = h.current().clone();
    h.push_edit(edit::paste(&cur, PasteAt::Insert(100), &clip, ChannelMask::ALL, NONE).unwrap());
    let cur = h.current().clone();
    h.push_edit(edit::insert_silence(&cur, 50, 700, NONE).unwrap());
    h
}

/// Lists all files in `dir` sorted by name with their contents (excluding lock bytes).
pub(crate) fn all_files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                if e.file_name().to_string_lossy() == "session.lock" { Vec::new() } else { std::fs::read(e.path()).unwrap() },
            )
        })
        .collect();
    v.sort();
    v
}

/// Captured history steps as `(label, channel_sample_bits)` pairs.
pub(crate) type Seen = Vec<(String, Vec<Vec<u32>>)>;

/// Make a session as a crashed run leaves it: edits, a durable journal, store dropped with `keep`.
pub(crate) fn crashed(root: &Path, frames: usize, pack_bytes: u64, block: usize) -> (PathBuf, Seen, usize) {
    let s = Store::create_session(Some(root), opts(pack_bytes)).unwrap();
    let mut h = edited(&s, frames, block);
    h.undo();
    let seen: Vec<_> = h.steps().iter().map(|st| (st.label().to_string(), content(st.state()))).collect();
    write_journal(&s, &Snapshot::of(&h)).unwrap();
    let (dir, cursor) = (s.dir().to_path_buf(), h.cursor());
    drop(h);
    drop(s);
    (dir, seen, cursor)
}
