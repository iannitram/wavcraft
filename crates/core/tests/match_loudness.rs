//! f33: Match Loudness on synthetic audio, judged by the loudness meter (f26) on the edited
//! document: loudness within 0.5 LU of the target, true peak under the ceiling.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::loudness::{Loudness, measure};
use wavcraft_core::match_loudness::{PRESETS, Target, plan, run};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

const RATE: u32 = 48_000;

#[path = "match_loudness/behavior_and_presets.rs"]
mod behavior_and_presets;
#[path = "match_loudness/levels_and_limiting.rs"]
mod levels_and_limiting;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-match-test-{}-{name}", std::process::id()));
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
fn doc_from(dir: &Path, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans =
        data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES.min(30_000)).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Generate a sine wave at `RATE` with the given peak dBFS.
fn sine(secs: f64, hz: f64, peak_db: f64) -> Vec<f32> {
    let a = 10f64.powf(peak_db / 20.0);
    (0..(secs * f64::from(RATE)) as usize).map(|n| (a * (2.0 * PI * hz * n as f64 / f64::from(RATE)).sin()) as f32).collect()
}

/// Read all samples from channel `ch` of `doc`.
fn read_all(doc: &DocState, ch: usize) -> Vec<f32> {
    let mut v = vec![0.0; doc.len_frames() as usize];
    doc.read(ch, 0, &mut v).unwrap();
    v
}

/// Measure loudness over the entire document.
fn meas(doc: &DocState) -> Loudness {
    measure(doc, 0..doc.len_frames(), &AtomicBool::new(false), &mut |_| {}).unwrap()
}

/// Run Match Loudness with the given target.
fn go(doc: &DocState, t: &Target) -> wavcraft_core::match_loudness::MatchResult {
    run(doc, t, None, &AtomicBool::new(false), &mut |_| {}).unwrap()
}

/// A tone with sharp one-sample clicks every 0.37 s: peaky enough that a gain to -16 LUFS puts
/// the peaks well over 0 dBFS.
fn peaky(secs: f64, tone_db: f64, click: f32) -> Vec<f32> {
    let mut s = sine(secs, 440.0, tone_db);
    let mut at = 1000;
    while at < s.len() {
        s[at] = click;
        at += (0.37 * f64::from(RATE)) as usize;
    }
    s
}
