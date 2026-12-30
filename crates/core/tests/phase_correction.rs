//! Automatic Phase Correction (B076): lines up two channels recorded with a time offset.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::actions::{ActionId, Editor};
use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects::{self, Effect, RunContext, parse_params};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "phase_correction/alignment.rs"]
mod alignment;
#[path = "phase_correction/tracking_and_boundaries.rs"]
mod tracking_and_boundaries;

const RATE: u32 = 44_100;
const FRAMES: usize = BLOCK_FRAMES * 3 + 7_000;

/// Temporary directory removed automatically when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a unique empty directory under the system temp folder.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-phase-test-{}-{name}", std::process::id()));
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

/// Builds a document from per-channel sample slices stored under `dir`.
fn doc(dir: &Path, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Filtered white noise (a one-pole low-pass of a deterministic generator): pink-ish, never periodic.
fn noise(frames: usize, seed: u64) -> Vec<f32> {
    let mut s = seed;
    let mut lp = 0.0f32;
    (0..frames)
        .map(|_| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let w = ((s >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0;
            lp = 0.9 * lp + 0.1 * w;
            lp * 3.0
        })
        .collect()
}

/// `x` delayed by `d` frames (zeros in front), same length.
fn delayed(x: &[f32], d: usize) -> Vec<f32> {
    (0..x.len()).map(|k| if k >= d { x[k - d] } else { 0.0 }).collect()
}

/// Computes normalized correlation between `a` and `b`.
fn corr(a: &[f32], b: &[f32]) -> f64 {
    let (mut ab, mut aa, mut bb) = (0.0f64, 0.0f64, 0.0f64);
    for (x, y) in a.iter().zip(b) {
        ab += f64::from(*x) * f64::from(*y);
        aa += f64::from(*x) * f64::from(*x);
        bb += f64::from(*y) * f64::from(*y);
    }
    ab / (aa * bb).sqrt()
}

/// Reads all samples for every channel of `d`.
fn read_all(d: &DocState) -> Vec<Vec<f32>> {
    (0..d.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; d.len_frames() as usize];
            assert_eq!(d.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Looks up the registered Automatic Phase Correction effect.
fn fx() -> &'static dyn Effect {
    effects::find("phase_correction").expect("phase_correction is registered")
}

/// Applies Automatic Phase Correction to all channels and frames of `d`.
fn run(d: &DocState, args: &str) -> Vec<Vec<f32>> {
    let params = parse_params(fx(), args).unwrap();
    let cancel = AtomicBool::new(false);
    let edit = effects::apply(fx(), &params, d, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    read_all(&edit.state)
}
