//! B041: Match Volume (gain from a selection's integrated loudness to a reference's), on synthetic
//! data. A 1 kHz stereo sine reads its peak level in LUFS (see `loudness.rs`), so gains are known.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::loudness::{Loudness, MATCH_VOLUME_LABEL, MatchVolume, MatchVolumeError, match_gain_db, match_volume, measure};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "match_volume/cases.rs"]
mod cases;

const RATE: u32 = 48_000;

struct TempDir(PathBuf);

impl TempDir {
    /// Creates a fresh temporary directory scoped to this process and `name`.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-matchvol-test-{}-{name}", std::process::id()));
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

/// Builds a document in `dir` from per-channel sample slices.
fn doc_from(dir: &Path, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans =
        data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES.min(30_000)).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Generates a 1 kHz sine wave of `secs` seconds at `peak_db`.
fn sine(secs: f64, peak_db: f64) -> Vec<f32> {
    let a = 10f64.powf(peak_db / 20.0);
    (0..(secs * f64::from(RATE)) as usize).map(|n| (a * (2.0 * PI * 1000.0 * n as f64 / f64::from(RATE)).sin()) as f32).collect()
}

/// Concatenates `parts` and duplicates them into a stereo pair.
fn stereo(parts: &[Vec<f32>]) -> Vec<Vec<f32>> {
    let all: Vec<f32> = parts.concat();
    vec![all.clone(), all]
}

/// Generates `secs` seconds of stereo silence.
fn silent(secs: u64) -> Vec<Vec<f32>> {
    vec![vec![0.0; (secs * u64::from(RATE)) as usize]; 2]
}

/// Reads all frames of channel `ch` from `doc`.
fn frames(doc: &DocState, ch: usize) -> Vec<f32> {
    let mut v = vec![0.0f32; doc.len_frames() as usize];
    let got = doc.read(ch, 0, &mut v).unwrap();
    assert_eq!(got, v.len());
    v
}

/// Measures the integrated loudness in LUFS of `r` in `doc`.
fn lufs(doc: &DocState, r: std::ops::Range<u64>) -> f64 {
    measure(doc, r, &AtomicBool::new(false), &mut |_| {}).unwrap().integrated_lufs
}

/// Converts seconds to frames at `RATE`.
fn secs(s: u64) -> u64 {
    s * u64::from(RATE)
}

/// Constructs a synthetic `Loudness` reading with the given integrated value.
fn loud(integrated: f64) -> Loudness {
    Loudness { frames: 1, integrated_lufs: integrated, range_lu: 0.0, true_peak_dbtp: -1.0, sample_peak_dbfs: -1.0, max_momentary_lufs: integrated }
}

/// Runs `match_volume` with an uncancelled flag and no-op progress callback.
fn go(doc: &DocState, sel: std::ops::Range<u64>, rdoc: &DocState, rr: std::ops::Range<u64>) -> Result<MatchVolume, MatchVolumeError> {
    match_volume(doc, sel, rdoc, rr, &AtomicBool::new(false), &mut |_| {})
}
