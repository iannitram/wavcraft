//! L4.3 (#1060): `transcript::delete_ranges` cuts several ranges as one edit, last to first, the
//! way Delete Silence does, so removing every filler is one History step.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::ops::Range;
use std::path::{Path, PathBuf};

use wavcraft_core::doc::edit::{self, Change, ChannelMask, Crossfades, EditError};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};
use wavcraft_core::transcript::delete_ranges;

#[path = "l4_3_delete_ranges/edge_cases.rs"]
mod edge_cases;
#[path = "l4_3_delete_ranges/order_and_edits.rs"]
mod order_and_edits;

const RATE: u32 = 48_000;
const LABEL: &str = "Remove Fillers";

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-l4-3-test-{}-{name}", std::process::id()));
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

/// Convert samples to raw IEEE 754 bit patterns for exact comparison.
fn bits(data: &[Vec<f32>]) -> Vec<Vec<u32>> {
    data.iter().map(|c| c.iter().map(|x| x.to_bits()).collect()).collect()
}

/// Stereo, 2 s: left a ramp, right the ramp negated, so every frame is different.
fn ramp_stereo() -> Vec<Vec<f32>> {
    let left: Vec<f32> = (0..2 * RATE as usize).map(|i| i as f32 / 96_000.0).collect();
    let right: Vec<f32> = left.iter().map(|x| -x).collect();
    vec![left, right]
}

/// Mono, 2 s, full-scale 1 kHz sine.
fn sine_1k() -> Vec<Vec<f32>> {
    vec![(0..2 * RATE as usize).map(|i| (2.0 * std::f64::consts::PI * 1_000.0 * i as f64 / f64::from(RATE)).sin() as f32).collect()]
}

/// Maximum absolute step between adjacent samples.
fn max_step(x: &[f32]) -> f32 {
    x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

/// The cuts done one by one with `edit::delete` on every channel, last to first.
fn by_hand(doc: &DocState, ranges: &[Range<u64>], xf: Crossfades) -> DocState {
    let mut sorted = ranges.to_vec();
    sorted.sort_by_key(|r| r.start);
    let mut state = doc.clone();
    for r in sorted.iter().rev() {
        state = edit::delete(&state, r.clone(), ChannelMask::ALL, xf).unwrap().state;
    }
    state
}

/// Sample filler ranges used across delete-range tests.
fn fillers() -> Vec<Range<u64>> {
    vec![1_000..2_000, 10_000..12_000, 30_000..30_500]
}
