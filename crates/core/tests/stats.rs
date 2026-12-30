//! Amplitude statistics on a document (A313, A316): the streamed scan over a piece table, with
//! exact expected values on a synthetic signal, a selection, cancel and progress.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::stats::{self, DEFAULT_RMS_WINDOW_MS};
use wavcraft_core::store::{Store, StoreOptions};

const RATE: u32 = 48_000;

#[path = "stats/document_scan.rs"]
mod document_scan;
#[path = "stats/measurements.rs"]
mod measurements;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);
impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-stats-test-{}-{name}", std::process::id()));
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

/// Build a document from per-channel sample slices stored with `block`-frame pieces.
fn doc(dir: &TempDir, data: &[Vec<f32>], block: usize) -> DocState {
    let s = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(block).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// 16-bit steps: left holds DC 0.25 plus a clipped run at 100_000..100_010 and a peak of 0.75
/// at 30_000; right is a quiet constant 1/64 with a single full-scale sample (not a run).
fn kit() -> Vec<Vec<f32>> {
    let n = 200_000;
    let mut l = vec![0.25f32; n];
    l[30_000] = 0.75;
    l[100_000..100_010].fill(1.0);
    let mut r = vec![1.0f32 / 64.0; n];
    r[150_000] = 1.0;
    vec![l, r]
}

/// `dc + amp * sin(2 pi f n / RATE)` for `frames` frames.
fn sine(dc: f64, amp: f64, hz: f64, frames: usize) -> Vec<f32> {
    (0..frames).map(|n| (dc + amp * (2.0 * std::f64::consts::PI * hz * n as f64 / f64::from(RATE)).sin()) as f32).collect()
}

/// Scan the entire document using the default RMS window.
fn scan_all(d: &DocState) -> stats::Stats {
    stats::scan(d, 0..d.len_frames(), DEFAULT_RMS_WINDOW_MS, &mut |_| {}, &AtomicBool::new(false)).unwrap().unwrap()
}

/// Assert that `got` is within `tol` of `want`.
fn close(got: f64, want: f64, tol: f64) {
    assert!((got - want).abs() <= tol, "got {got}, want {want} (within {tol})");
}
