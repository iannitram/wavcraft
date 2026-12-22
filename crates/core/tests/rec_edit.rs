//! Recording into an open document (roadmap C026, C027, C030): the edit a finished take makes.
//! Synthetic data only; the take lives in its own store, as it does when opened from its file.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::rec_edit::{RecMode, RecPlan, RecTarget};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "rec_edit/history_and_errors.rs"]
mod history_and_errors;
#[path = "rec_edit/latency.rs"]
mod latency;
#[path = "rec_edit/modes.rs"]
mod modes;

const RATE: u32 = 48_000;
const NONE: Crossfades = Crossfades::NONE;

struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temporary directory for a test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-recedit-test-{}-{name}", std::process::id()));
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

/// Build a `DocState` in `dir` at `rate` Hz from per-channel sample slices.
fn doc_in(dir: &Path, rate: u32, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES / 4).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, rate, SourceFormat::synthetic(rate, data.len() as u16)).unwrap()
}

/// Read all channels of `doc` into memory for sample-exact assertions.
fn content(doc: &DocState) -> Vec<Vec<f32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Channel `c` of frame `i`: distinct values, exact in f32.
fn val(c: usize, i: usize) -> f32 {
    ((c + 1) * 1000 + i % 997) as f32 / 8192.0
}

/// Generate synthetic document audio with distinct positive values per channel and frame.
fn music(channels: usize, frames: usize) -> Vec<Vec<f32>> {
    (0..channels).map(|c| (0..frames).map(|i| val(c, i)).collect()).collect()
}

/// A take: `frames` of a value no document frame has (negative).
fn take_data(channels: usize, frames: usize) -> Vec<Vec<f32>> {
    (0..channels).map(|c| (0..frames).map(|i| -val(c, i) - 0.01).collect()).collect()
}

/// Construct a `RecPlan` from its fields.
fn plan(mode: RecMode, target: RecTarget, cursor: u64, selection: std::ops::Range<u64>) -> RecPlan {
    RecPlan { mode, target, cursor, selection }
}

struct Setup {
    _a: TempDir,
    _b: TempDir,
    doc: DocState,
    take: DocState,
    doc_data: Vec<Vec<f32>>,
    take_data: Vec<Vec<f32>>,
}

/// Create paired document and take stores in temporary directories.
fn setup(name: &str, doc_ch: usize, doc_frames: usize, take_ch: usize, take_frames: usize) -> Setup {
    let (a, b) = (TempDir::new(&format!("{name}-doc")), TempDir::new(&format!("{name}-take")));
    let (dd, td) = (music(doc_ch, doc_frames), take_data(take_ch, take_frames));
    let doc = doc_in(&a.0, RATE, &dd);
    let take = doc_in(&b.0, RATE, &td);
    Setup { _a: a, _b: b, doc, take, doc_data: dd, take_data: td }
}
