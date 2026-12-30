//! Plate (b086): measured behaviour of the plate reverb through the effect seam and the stateful Run.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects;
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "effect_plate/response_and_parity.rs"]
mod response_and_parity;
#[path = "effect_plate/settings_and_mix.rs"]
mod settings_and_mix;

const RATE: u32 = 48_000;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-plate-test-{}-{name}", std::process::id()));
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

/// Build a [`DocState`] from channel buffers stored under `dir`.
fn doc(dir: &std::path::Path, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Apply an effect by id and parameter string to `d` over `range`.
fn run(effect: &str, args: &str, d: &DocState, range: std::ops::Range<u64>) -> DocState {
    let e = effects::find(effect).unwrap();
    let p = effects::parse_params(e, args).unwrap();
    let cancel = AtomicBool::new(false);
    effects::apply(e, &p, d, range, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap().state
}

/// Read channel `ch` from `d` into memory.
fn read(d: &DocState, ch: usize) -> Vec<f32> {
    let mut v = vec![0.0; d.len_frames() as usize];
    assert_eq!(d.read(ch, 0, &mut v).unwrap(), v.len());
    v
}

/// Sum squared energy of `v` between `from` and `to` seconds.
fn energy(v: &[f32], from: f64, to: f64) -> f64 {
    v[(from * RATE as f64) as usize..(to * RATE as f64) as usize].iter().map(|x| (*x as f64).powi(2)).sum::<f64>()
}

/// Generate deterministic LCG noise of length `n`.
fn noise(n: usize, seed: u32) -> Vec<f32> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            (s >> 8) as f32 / (1u32 << 23) as f32 - 1.0
        })
        .collect()
}

/// A short noise burst followed by silence, `secs` long in all.
fn burst(secs: usize) -> Vec<f32> {
    let mut x = noise(RATE as usize / 10, 7);
    x.resize(RATE as usize * secs, 0.0);
    x
}

/// Return the maximum absolute sample difference between `a` and `b`.
fn max_diff(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max)
}
