//! Shared synthetic document, effect-runner, and signal-measurement helpers.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects;
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

/// Sample rate used across reverb/delay tests.
pub(super) const RATE: u32 = 48_000;

/// RAII temporary directory removed when dropped.
pub(super) struct TempDir(pub(super) PathBuf);

impl TempDir {
    /// Creates a fresh temporary directory for a test case.
    pub(super) fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-revdelay-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary directory on drop.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Builds a synthetic `DocState` backed by a store in `dir` from per-channel samples.
pub(super) fn doc(dir: &std::path::Path, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Applies `effect` with `args` over `range` and returns the resulting `DocState`.
pub(super) fn run(effect: &str, args: &str, d: &DocState, range: std::ops::Range<u64>) -> DocState {
    let e = effects::find(effect).unwrap();
    let p = effects::parse_params(e, args).unwrap();
    let cancel = AtomicBool::new(false);
    effects::apply(e, &p, d, range, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap().state
}

/// Reads all frames from channel `ch` of `d`.
pub(super) fn read(d: &DocState, ch: usize) -> Vec<f32> {
    let mut v = vec![0.0; d.len_frames() as usize];
    assert_eq!(d.read(ch, 0, &mut v).unwrap(), v.len());
    v
}

/// Sum of samples in a small window around `at` (a low-pass smears an impulse over a few frames;
/// its area is kept).
pub(super) fn area(v: &[f32], at: usize) -> f32 {
    v[at - 3..at + 5].iter().sum()
}

/// Computes total squared sample energy between `from` and `to` seconds.
pub(super) fn energy(v: &[f32], from: f64, to: f64) -> f64 {
    v[(from * RATE as f64) as usize..(to * RATE as f64) as usize].iter().map(|x| (*x as f64).powi(2)).sum::<f64>()
}

/// Generates `n` deterministic pseudo-random samples in `[-1.0, 1.0)`.
pub(super) fn noise(n: usize, seed: u32) -> Vec<f32> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            (s >> 8) as f32 / (1u32 << 23) as f32 - 1.0
        })
        .collect()
}
