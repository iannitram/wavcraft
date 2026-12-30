//! DeReverb (B074): the tail between bursts of sound drops, the bursts barely change, amount 0
//! is a pass-through, and the result does not depend on how the range was cut into chunks.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use rustfft::FftPlanner;
use rustfft::num_complex::Complex32;
use wavcraft_core::actions::{ActionId, Editor, by_name};
use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects::{self, RunContext};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "dereverb/cases.rs"]
mod cases;

const RATE: u32 = 48_000;
const PERIOD: usize = 24_000; // 500 ms
const ON: usize = 4_800; // 100 ms
const FRAMES: usize = 8 * PERIOD + 6_000;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-dereverb-test-{}-{name}", std::process::id()));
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

/// Build a [`DocState`] backed by a store under `dir`.
fn doc(dir: &std::path::Path, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Deterministic uniform noise in [-1, 1).
fn noise(frames: usize, seed: u64) -> Vec<f32> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    (0..frames)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            ((x >> 11) as f64 / (1u64 << 52) as f64 - 1.0) as f32
        })
        .collect()
}

/// Bursts of low-passed noise, 100 ms on and 400 ms off.
fn dry(seed: u64) -> Vec<f32> {
    let n = noise(FRAMES, seed);
    let mut lp = 0.0f32;
    n.iter()
        .enumerate()
        .map(|(i, v)| {
            lp += 0.35 * (v - lp);
            if i % PERIOD < ON { lp * 0.5 } else { 0.0 }
        })
        .collect()
}

/// `x` convolved with an exponentially decaying noise impulse response (60 dB over 600 ms).
fn reverberate(x: &[f32], seed: u64) -> Vec<f32> {
    let ir_len = (0.6 * f64::from(RATE)) as usize;
    let ir: Vec<f32> = noise(ir_len, seed).iter().enumerate().map(|(i, v)| v * 10f32.powf(-3.0 * i as f32 / ir_len as f32) * 0.05).collect();
    let n = (x.len() + ir_len).next_power_of_two();
    let mut planner = FftPlanner::<f32>::new();
    let (fwd, inv) = (planner.plan_fft_forward(n), planner.plan_fft_inverse(n));
    let spectrum = |s: &[f32]| {
        let mut b: Vec<Complex32> = s.iter().map(|v| Complex32::new(*v, 0.0)).collect();
        b.resize(n, Complex32::new(0.0, 0.0));
        fwd.process(&mut b);
        b
    };
    let (a, b) = (spectrum(x), spectrum(&ir));
    let mut prod: Vec<Complex32> = a.iter().zip(&b).map(|(p, q)| p * q).collect();
    inv.process(&mut prod);
    let mut wet: Vec<f32> = prod[..x.len()].iter().map(|c| c.re / n as f32).collect();
    // Keep the direct sound at its own level: add the dry signal on top of the tail.
    wet.iter_mut().zip(x).for_each(|(w, d)| *w += d);
    wet
}

/// Sum of squared sample values.
fn energy(x: &[f32]) -> f64 {
    x.iter().map(|v| f64::from(*v).powi(2)).sum()
}

/// Convert a power ratio to decibels.
fn db(ratio: f64) -> f64 {
    10.0 * ratio.log10()
}

/// Read an entire channel from `d`.
fn read_all(d: &DocState, ch: usize) -> Vec<f32> {
    let mut v = vec![f32::NAN; d.len_frames() as usize];
    assert_eq!(d.read(ch, 0, &mut v).unwrap(), v.len());
    v
}

/// Parse DeReverb parameters for the requested amount.
fn params(amount: f64) -> Vec<f64> {
    let e = effects::find("dereverb").expect("dereverb is registered");
    effects::parse_params(e, &format!("amount={amount}")).unwrap()
}

/// Apply DeReverb to `range` in `d`.
fn run(d: &DocState, range: std::ops::Range<u64>, amount: f64) -> DocState {
    let e = effects::find("dereverb").unwrap();
    let cancel = AtomicBool::new(false);
    effects::apply(e, &params(amount), d, range, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap().state
}

/// Energy of `x` over the tail-only part of each gap and over the bursts, across periods 1..7.
fn gap_and_burst(x: &[f32]) -> (f64, f64) {
    let (mut gap, mut burst) = (0.0, 0.0);
    for p in 1..7 {
        let t = p * PERIOD;
        burst += energy(&x[t + 480..t + ON]);
        gap += energy(&x[t + ON + 7_200..t + PERIOD - 480]);
    }
    (gap, burst)
}
