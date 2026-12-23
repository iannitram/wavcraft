//! Dynamics (B029): gate/expander, compressor and limiter in one stateful effect.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "dynamics/chunking_and_edges.rs"]
mod chunking_and_edges;
#[path = "dynamics/curve_and_gain.rs"]
mod curve_and_gain;
#[path = "dynamics/routing_and_limits.rs"]
mod routing_and_limits;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects::{self, dynamics::Dynamics};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

const RATE: u32 = 48_000;

struct TempDir(PathBuf);

impl TempDir {
    /// Create a unique temporary directory for a test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-dyn-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Remove the temporary test directory on drop.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Create a block store in `dir` for a test document.
fn store(dir: &Path) -> Store {
    Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap()
}

/// Build a `DocState` from per-channel sample slices.
fn doc(dir: &Path, data: &[Vec<f32>]) -> DocState {
    let s = store(dir);
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// The settings these tests were written for (the expander, compressor and limiter on), with
/// `args` on top.
const BASE: &str = "gate_db=-60 expand_ratio=2 comp_ratio=3 knee_db=6 attack_ms=5 release_ms=100 \
                    limit_release_ms=100 comp_on=on expand_on=on limit_on=on";

/// Parse `Dynamics` parameters by combining `BASE` with `args`.
fn params(args: &str) -> Vec<f64> {
    effects::parse_params(&Dynamics, &format!("{BASE} {args}")).unwrap()
}

/// Run Dynamics through the seam over `range` and return the whole document afterwards.
fn run(name: &str, args: &str, data: &[Vec<f32>], range: std::ops::Range<u64>) -> Vec<Vec<f32>> {
    let tmp = TempDir::new(name);
    let d = doc(&tmp.0, data);
    let cancel = AtomicBool::new(false);
    let edit = effects::apply(&Dynamics, &params(args), &d, range, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    (0..data.len())
        .map(|c| {
            let mut v = vec![f32::NAN; data[c].len()];
            assert_eq!(edit.state.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Convert a linear amplitude ratio to decibels.
fn db(x: f64) -> f64 {
    20.0 * x.max(1e-12).log10()
}

/// Convert a decibel value to linear amplitude.
fn amp(db: f64) -> f32 {
    10f64.powf(db / 20.0) as f32
}

/// Generate a sine wave at `level_db` and `hz` for `frames` samples.
fn sine(level_db: f64, hz: f64, frames: usize) -> Vec<f32> {
    let a = amp(level_db) as f64;
    (0..frames).map(|n| (a * (2.0 * std::f64::consts::PI * hz * n as f64 / RATE as f64).sin()) as f32).collect()
}

/// Return the maximum absolute sample value in `x`.
fn peak(x: &[f32]) -> f64 {
    x.iter().fold(0.0f64, |m, v| m.max(v.abs() as f64))
}
