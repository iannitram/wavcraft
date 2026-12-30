//! B002 and the one-shot effects (Reverse, Amplify, Normalize, Fade In, Fade Out) through the
//! action table, on documents longer than one 64 K-frame chunk so the streaming path is used.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use wavcraft_core::actions::{ActionId, Editor, by_name};
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "oneshot_effects/fades_and_params.rs"]
mod fades_and_params;
#[path = "oneshot_effects/reverse_and_gain.rs"]
mod reverse_and_gain;

const RATE: u32 = 48_000;
const LEN: usize = 150_000;

/// A folder in the system's temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-effects-test-{}-{name}", std::process::id()));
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
    Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap()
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

/// An editor on `data` with crossfades off, so contents can be checked exactly.
fn editor(dir: &Path, data: &[Vec<f32>]) -> Editor {
    let s = store(dir);
    let mut e = Editor::new(History::new(doc_from(&s, data), u64::MAX));
    e.crossfades = Crossfades::NONE;
    e
}

/// Read the editor's current document contents.
fn now(e: &Editor) -> Vec<Vec<f32>> {
    content(e.history.current())
}

/// Two channels, a distinct exact ramp each, longer than two chunks.
fn ramps() -> Vec<Vec<f32>> {
    vec![(0..LEN).map(|k| (k as f32) * 1e-6).collect(), (0..LEN).map(|k| -(k as f32) * 2e-6 - 1e-6).collect()]
}

/// Relative tolerance check for two float samples.
fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-6 * b.abs().max(1.0)
}

/// Run a named action on `sel` and assert it changed the document.
fn run(e: &mut Editor, name: &str, sel: std::ops::Range<u64>) {
    let out = e.run(by_name(name).unwrap().id, sel).unwrap();
    assert!(out.doc_changed, "{name} changed nothing");
}
