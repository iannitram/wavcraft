//! DeClipper (B045): scan finds clipped runs, repair rebuilds them as one undo step.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::actions::{Editor, by_name};
use wavcraft_core::diagnostics::declip::{self, Params};
use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

const RATE: u32 = 48_000;

#[path = "declip/limits_and_actions.rs"]
mod limits_and_actions;
#[path = "declip/scan_and_repair.rs"]
mod scan_and_repair;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-declip-test-{}-{name}", std::process::id()));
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

/// Build an [`Editor`] backed by a store under `dir`.
fn editor(dir: &Path, data: &[Vec<f32>]) -> Editor {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    let doc = DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap();
    let mut e = Editor::new(History::new(doc, u64::MAX));
    e.crossfades = Crossfades::NONE;
    e
}

/// Read all channels from the editor's current document.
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

/// 1 kHz sine, `amp` amplitude, `frames` long; the right channel is phase-shifted.
fn sine(frames: usize, amp: f64, phase: f64) -> Vec<f32> {
    (0..frames).map(|n| (amp * (2.0 * std::f64::consts::PI * 1000.0 * n as f64 / f64::from(RATE) + phase).sin()) as f32).collect()
}

/// Hard-clip samples to `[-1.0, 1.0]`.
fn clip(v: &[f32]) -> Vec<f32> {
    v.iter().map(|x| x.clamp(-1.0, 1.0)).collect()
}

/// Runs of |x| >= the default -0.1 dB level, computed the dumb way.
fn runs(v: &[f32], min_run: usize) -> Vec<(u64, u64)> {
    let level = 10f32.powf(-0.1 / 20.0);
    let mut out = Vec::new();
    let mut i = 0;
    while i < v.len() {
        if v[i].abs() >= level {
            let s = i;
            while i < v.len() && v[i].abs() >= level && v[i].signum() == v[s].signum() {
                i += 1;
            }
            if i - s >= min_run {
                out.push((s as u64, (i - s) as u64));
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Stereo fixture holding both unclipped original and hard-clipped audio.
struct Fixture {
    original: Vec<Vec<f32>>,
    clipped: Vec<Vec<f32>>,
}

/// Construct the default stereo clipping fixture.
fn fixture() -> Fixture {
    let frames = 3 * RATE as usize;
    // 0.9 scaled by 1.5, then hard-clipped at full scale.
    let original = vec![sine(frames, 0.9 * 1.5, 0.0), sine(frames, 0.9 * 1.5, 1.0)];
    let clipped = original.iter().map(|c| clip(c)).collect();
    Fixture { original, clipped }
}
