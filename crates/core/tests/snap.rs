//! f09: snapping (A123, A127) and channel enable (A132), without a window.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use wavcraft_core::actions::Editor;
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::snap::SnapSettings;
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "snap/basic.rs"]
mod basic;
#[path = "snap/markers.rs"]
mod markers;
#[path = "snap/targets.rs"]
mod targets;

const RATE: u32 = 48_000;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-snap-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn doc_from(dir: &Path, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Left flips from +1 to -1 at frame 5000; right is a constant 0.25.
fn flip_stereo() -> Vec<Vec<f32>> {
    vec![(0..20_000).map(|k| if k < 5000 { 1.0 } else { -1.0 }).collect(), vec![0.25; 20_000]]
}

fn on() -> SnapSettings {
    SnapSettings::default()
}

fn editor(dir: &Path, data: &[Vec<f32>]) -> Editor {
    let mut e = Editor::new(History::new(doc_from(dir, data), u64::MAX));
    e.crossfades = Crossfades::NONE;
    e
}
