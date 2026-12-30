//! Graphic EQ (B055): fixed-band sliders on the chunk-state Run seam.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::actions::Editor;
use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects::{self, Effect, RunContext};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

const RATE: u32 = 48_000;

#[path = "graphic_eq/chunking_and_actions.rs"]
mod chunking_and_actions;
#[path = "graphic_eq/frequency_response.rs"]
mod frequency_response;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-geq-test-{}-{name}", std::process::id()));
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

/// Build a document from per-channel sample slices stored under `dir`.
fn doc(dir: &Path, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Read all samples from channel `c` of `d`.
fn read(d: &DocState, c: usize) -> Vec<f32> {
    let mut v = vec![f32::NAN; d.len_frames() as usize];
    assert_eq!(d.read(c, 0, &mut v).unwrap(), v.len());
    v
}

/// Generate a sine wave at `RATE`.
fn sine(hz: f64, frames: usize) -> Vec<f32> {
    (0..frames).map(|k| (0.25 * (2.0 * std::f64::consts::PI * hz * k as f64 / RATE as f64).sin()) as f32).collect()
}

/// Compute RMS amplitude of `v`.
fn rms(v: &[f32]) -> f64 {
    (v.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
}

/// Look up the registered Graphic EQ effect.
fn geq() -> &'static dyn Effect {
    effects::find("graphic_eq").expect("graphic_eq is registered")
}

/// Settings: `bands` index, then `(band number 1-based, dB)` pairs, master 0.
fn settings(bands: usize, gains: &[(usize, f64)], master: f64) -> Vec<f64> {
    let mut p = effects::Params::defaults(geq());
    p[0] = bands as f64;
    for (n, db) in gains {
        p[*n] = *db;
    }
    *p.last_mut().unwrap() = master;
    p
}

/// Apply Graphic EQ with `params` across the whole document.
fn run(d: &DocState, params: &[f64]) -> DocState {
    let cancel = AtomicBool::new(false);
    effects::apply(geq(), params, d, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap().state
}

/// Gain in dB of a sine through the effect, measured away from the start-up transient.
fn gain_db(params: &[f64], hz: f64, name: &str) -> f64 {
    let tmp = TempDir::new(name);
    let frames = RATE as usize;
    let input = sine(hz, frames);
    let out = read(&run(&doc(&tmp.0, std::slice::from_ref(&input)), params), 0);
    let (a, b) = (RATE as usize / 4, frames);
    20.0 * (rms(&out[a..b]) / rms(&input[a..b])).log10()
}
