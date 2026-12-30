//! DeClicker and Automatic Click Remover (B046, B072): scan finds clicks, repair redraws them.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::actions::{Editor, by_name};
use wavcraft_core::diagnostics::declick::{self, AutoParams, Params};
use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "declick/bounds_and_pulses.rs"]
mod bounds_and_pulses;
#[path = "declick/scan_and_repair.rs"]
mod scan_and_repair;

const RATE: u32 = 48_000;
const FRAMES: usize = 4 * RATE as usize;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-declick-test-{}-{name}", std::process::id()));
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

/// Build an [`Editor`] at the default sample rate.
fn editor(dir: &Path, data: &[Vec<f32>]) -> Editor {
    editor_at(dir, data, RATE)
}

/// Build an [`Editor`] at `rate` with no crossfades.
fn editor_at(dir: &Path, data: &[Vec<f32>], rate: u32) -> Editor {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    let doc = DocState::new(s, chans, rate, SourceFormat::synthetic(rate, data.len() as u16)).unwrap();
    let mut e = Editor::new(History::new(doc, u64::MAX));
    e.crossfades = Crossfades::NONE;
    e
}

/// Read all channels of the current document into memory.
fn now(e: &Editor) -> Vec<Vec<f32>> {
    let doc = e.history.current();
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Generate a 1 kHz sine wave at 0.5 amplitude.
fn sine(phase: f64) -> Vec<f32> {
    (0..FRAMES).map(|n| (0.5 * (2.0 * std::f64::consts::PI * 1000.0 * n as f64 / f64::from(RATE) + phase).sin()) as f32).collect()
}

/// Simple xorshift64 pseudo-random number generator.
struct Rng(u64);

impl Rng {
    /// Return a uniform sample in `[0, 1)`.
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Gaussian white noise at -20 dBFS RMS (0.1).
fn noise(seed: u64) -> Vec<f32> {
    let mut r = Rng(seed);
    (0..FRAMES)
        .map(|_| {
            let (u, v) = (r.next().max(1e-12), r.next());
            (0.1 * (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()) as f32
        })
        .collect()
}

/// (first frame, width) of the 20 synthetic clicks: widths 1..30, one across the first 64 K join.
fn click_plan() -> Vec<(u64, usize)> {
    let mut v: Vec<(u64, usize)> = (0..20).map(|i| (5_000 + i as u64 * 9_000, 1 + (i * 7) % 30)).collect();
    v[7] = (BLOCK_FRAMES as u64 - 6, 12);
    v
}

/// A click: an alternating-sign burst of size 0.8 for its whole width.
fn add_clicks(clean: &[f32]) -> Vec<f32> {
    add_shaped(clean, &click_plan(), false)
}

/// Flat-topped pulses (constant +0.8, 5 to 30 samples), the same positions as the bursts.
fn flat_plan() -> Vec<(u64, usize)> {
    click_plan().into_iter().map(|(s, w)| (s, 5 + (w * 3) % 26)).collect()
}

/// Add burst or flat-topped pulse artifacts at `plan` positions.
fn add_shaped(clean: &[f32], plan: &[(u64, usize)], flat: bool) -> Vec<f32> {
    let mut x = clean.to_vec();
    for &(s, w) in plan {
        for k in 0..w {
            let sign = if flat || k % 2 == 0 { 1.0 } else { -1.0 };
            x[s as usize + k] += (0.8 * sign) as f32;
        }
    }
    x
}

/// Stereo sine and noise test fixtures.
fn fixtures() -> Vec<(&'static str, Vec<Vec<f32>>)> {
    vec![("sine", vec![sine(0.0), sine(1.0)]), ("noise", vec![noise(1), noise(2)])]
}
