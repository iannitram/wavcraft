//! L1.6 (#1057): the transcription runner over a speech engine, with the fake engine.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};
use wavcraft_core::transcript::windows::plan;
use wavcraft_core::transcript::{FakeEngine, SpeechEngine, Word, transcribe};

#[path = "transcript_run/basic_runs.rs"]
mod basic_runs;
#[path = "transcript_run/pauses_and_seams.rs"]
mod pauses_and_seams;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-transcript-run-test-{}-{name}", std::process::id()));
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

/// `secs` of stereo silence at 48 kHz (zero-block pieces: nothing is written to disk).
fn silent_doc(dir: &TempDir, secs: u64) -> DocState {
    let s = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let chans = (0..2)
        .map(|_| {
            let mut c = Channel::new();
            c.push_zeros(secs * 48_000);
            c
        })
        .collect();
    DocState::new(s, chans, 48_000, SourceFormat::synthetic(48_000, 2)).unwrap()
}

/// `secs` of stereo 1 kHz tone at 48 kHz: not silence, so the runner never skips it.
fn loud_doc(dir: &TempDir, secs: u64) -> DocState {
    let rate = 48_000u32;
    let data: Vec<f32> =
        (0..secs * u64::from(rate)).map(|i| (0.5 * (2.0 * std::f64::consts::PI * 1_000.0 * i as f64 / f64::from(rate)).sin()) as f32).collect();
    let s = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let chans = (0..2).map(|_| Channel::from_pieces(data.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s, chans, rate, SourceFormat::synthetic(rate, 2)).unwrap()
}

/// `secs` of a 1 kHz tone at 16 kHz mono, with the frame ranges in `silent` set to true digital
/// silence. At 16 kHz the planner's own frames are the document's, so nothing is rounded.
fn tone_doc(dir: &TempDir, secs: u64, silent: &[std::ops::Range<u64>]) -> DocState {
    let rate = 16_000u32;
    let frames = secs * u64::from(rate);
    let mut data: Vec<f32> = (0..frames).map(|i| (0.5 * (2.0 * std::f64::consts::PI * 1_000.0 * i as f64 / f64::from(rate)).sin()) as f32).collect();
    for r in silent {
        data[r.start as usize..r.end as usize].fill(0.0);
    }
    let s = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let ch = Channel::from_pieces(data.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()));
    DocState::new(s, vec![ch], rate, SourceFormat::synthetic(rate, 1)).unwrap()
}
