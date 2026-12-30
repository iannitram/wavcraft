//! f73: Batch Process. Three small synthetic files, one of them unreadable.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use wavcraft_core::batch::{Event, Job, Op, Outcome, output_name, run};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::io::{OpenOptions, open};
use wavcraft_core::save::{SampleType, save_wav};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "batch/patterns_and_collisions.rs"]
mod patterns_and_collisions;
#[path = "batch/processing.rs"]
mod processing;

const RATE: u32 = 48_000;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);
impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-batch-test-{}-{name}", std::process::id()));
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

/// Write a float32 WAV fixture file under `dir`.
fn write_wav(dir: &Path, name: &str, data: &[Vec<f32>]) -> PathBuf {
    let s = Store::create_with(&dir.join(format!("store-{name}")), StoreOptions { cache_bytes: 16 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    let doc = DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap();
    let path = dir.join(name);
    save_wav(&doc, &path, SampleType::Float32, &mut |_| {}).unwrap();
    path
}

/// Generate a sine wave at [`RATE`].
fn sine(frames: usize, amp: f32, hz: f32) -> Vec<f32> {
    (0..frames).map(|i| amp * (i as f32 * hz * std::f32::consts::TAU / RATE as f32).sin()).collect()
}

/// Reopen a WAV file and read all channels into memory.
fn read_back(path: &Path, sessions: &Path) -> Vec<Vec<f32>> {
    let opts = OpenOptions { sessions_root: Some(sessions.to_path_buf()), ..OpenOptions::default() };
    let doc = open(path, &opts, &mut |_| {}, &AtomicBool::new(false)).unwrap();
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![0f32; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Return the maximum absolute sample across all channels.
fn peak(c: &[Vec<f32>]) -> f32 {
    c.iter().flatten().fold(0f32, |p, x| p.max(x.abs()))
}
