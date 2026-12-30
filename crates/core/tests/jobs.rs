//! Roadmap B003 (background job runner) and B012 (float headroom kept above 0 dBFS until save).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades, EditError};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::io::{OpenOptions, open};
use wavcraft_core::jobs::{Job, JobPoll};
use wavcraft_core::save::{SampleType, save_wav};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "jobs/headroom.rs"]
mod headroom;
#[path = "jobs/runner.rs"]
mod runner;

const RATE: u32 = 48_000;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-jobs-test-{}-{name}", std::process::id()));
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
fn doc_from(dir: &Path, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Read all channels from `doc` into memory.
fn content(doc: &DocState) -> Vec<Vec<f32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Generate a stereo sine test signal.
fn wave(frames: usize, amp: f32) -> Vec<Vec<f32>> {
    (0..2).map(|c| (0..frames).map(|i| amp * ((i as f32) * 0.01 * (c as f32 + 1.0)).sin()).collect()).collect()
}

/// Poll `job` until completion or timeout.
fn wait(job: &mut Job) -> Result<edit::Edit, EditError> {
    let t = Instant::now();
    loop {
        match job.poll() {
            JobPoll::Done(r) => return r,
            JobPoll::Running => {
                assert!(t.elapsed() < Duration::from_secs(60), "the job never finished");
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }
}

/// Identity producer that sleeps `ms` milliseconds per call.
fn copy_slowly(ms: u64) -> impl FnMut(u64, &[&[f32]], &mut [&mut [f32]]) -> io::Result<()> + Send + 'static {
    move |_, input, output| {
        std::thread::sleep(Duration::from_millis(ms));
        for (a, b) in input.iter().zip(output.iter_mut()) {
            b.copy_from_slice(a);
        }
        Ok(())
    }
}

/// Gain producer scaling every sample by `db` decibels.
fn gain(db: f32) -> impl FnMut(u64, &[&[f32]], &mut [&mut [f32]]) -> io::Result<()> + Send + 'static {
    let g = 10f32.powf(db / 20.0);
    move |_, input, output| {
        for (i, o) in input.iter().zip(output.iter_mut()) {
            for (a, b) in i.iter().zip(o.iter_mut()) {
                *b = a * g;
            }
        }
        Ok(())
    }
}
