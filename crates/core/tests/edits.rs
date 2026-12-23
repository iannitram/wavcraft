//! Task 04 acceptance tests on synthetic data: the edits against a reference model (tests 1, 2),
//! undo and redo (3-5), the disk cap (6), silence writes nothing (7), `replace_range` streams and
//! cancels (7b), crossfades (8, 9d), paste channel rules (9), one-channel crop and paste, the empty-range
//! regression (W1), and the history's own behaviour.
//! The kit-file tests (1 on `ramp`, 9b, 9c, 10) are in `crates/testkit/tests/edits.rs`.
//!
//! Task 04b test 5: the documents here are 16-bit, as a 16-bit file opens: their test values are
//! 16-bit steps and [`doc_from`] stores them as `I16` blocks, so every edit cuts and splices
//! integer blocks. New audio (effects, crossfades, mixes) is `F32`.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use wavcraft_core::doc::edit::{Clip, Crossfades};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, BlockHandle, Store, StoreOptions, f32_to_i16_exact};

#[path = "edits/boundary_cases.rs"]
mod boundary_cases;
#[path = "edits/crossfades.rs"]
mod crossfades;
#[path = "edits/history_cap.rs"]
mod history_cap;
#[path = "edits/history_steps.rs"]
mod history_steps;
#[path = "edits/labels.rs"]
mod labels;
#[path = "edits/model.rs"]
mod model;
#[path = "edits/one_channel.rs"]
mod one_channel;
#[path = "edits/paste_channels.rs"]
mod paste_channels;
#[path = "edits/places.rs"]
mod places;
#[path = "edits/random_model.rs"]
mod random_model;
#[path = "edits/replace_stream.rs"]
mod replace_stream;

pub(crate) use boundary_cases::fade_spans;
pub(crate) use crossfades::sine;
pub(crate) use model::{Model, check};
pub(crate) use places::{effect, replace};

pub(crate) const RATE: u32 = 48_000;
pub(crate) const NONE: Crossfades = Crossfades::NONE;

/// A folder in the system's temp directory, removed when dropped.
pub(crate) struct TempDir(pub(crate) PathBuf);

impl TempDir {
    /// Create a clean scratch folder for `name`.
    pub(crate) fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-edit-test-{}-{name}", std::process::id()));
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

/// Create a store in `dir` with `pack_bytes` pack capacity.
pub(crate) fn store(dir: &Path, pack_bytes: u64) -> Store {
    Store::create_with(dir, StoreOptions { pack_bytes, cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap()
}

/// A document holding `data` (one `Vec` per channel), written in blocks of `block` frames: as
/// `I16` blocks where every sample is a 16-bit step (as open stores a 16-bit file), else `F32`.
pub(crate) fn doc_from(s: &Store, data: &[Vec<f32>], block: usize) -> DocState {
    doc_with(s, data, block, true)
}

/// [`doc_from`], with `F32` blocks only when `ints` is false.
pub(crate) fn doc_with(s: &Store, data: &[Vec<f32>], block: usize, ints: bool) -> DocState {
    let chans = data
        .iter()
        .map(|c| Channel::from_pieces(c.chunks(block.clamp(1, BLOCK_FRAMES)).map(|b| Piece::whole(append16(s, b, ints)).unwrap())))
        .collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// `samples` as an `I16` block when they are all 16-bit steps (and `ints`), else `F32`.
pub(crate) fn append16(s: &Store, samples: &[f32], ints: bool) -> std::sync::Arc<BlockHandle> {
    match samples.iter().map(|&x| f32_to_i16_exact(x)).collect::<Option<Vec<i16>>>() {
        Some(v) if ints => s.append_i16(&v),
        _ => s.append(samples),
    }
    .unwrap()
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

/// Read every channel of `clip` into sample vectors.
pub(crate) fn clip_content(clip: &Clip) -> Vec<Vec<f32>> {
    (0..clip.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; clip.len_frames() as usize];
            assert_eq!(clip.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Convert sample vectors to raw IEEE-754 bit patterns.
pub(crate) fn bits(v: &[Vec<f32>]) -> Vec<Vec<u32>> {
    v.iter().map(|c| c.iter().map(|x| x.to_bits()).collect()).collect()
}

/// Distinct test values (65,536 in a row), each a 16-bit step, so exact in f32 and in `I16`.
pub(crate) fn data(channels: usize, frames: usize, seed: usize) -> Vec<Vec<f32>> {
    (0..channels).map(|c| (0..frames).map(|i| (((i * 31 + c * 7_919 + seed * 104_729) % 65_536) as f32 - 32_768.0) / 32_768.0).collect()).collect()
}
