//! B047: the silence scan and Delete Silence, on synthetic files: five 1 s tone bursts
//! with gaps of 2 s, 0.3 s, 2 s and 0.3 s of noise at -60 dB. The first gap crosses the 64 K-frame
//! chunk joins of the scan (frames 65,536 and 131,072).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![allow(clippy::needless_range_loop)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::actions::{ActionId, Editor};
use wavcraft_core::diagnostics::silence::{SilenceError, SilenceParams, Stretch, delete_silence, scan_silence};
use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

const RATE: u32 = 48_000;
const BURST: usize = RATE as usize;
const GAPS: [usize; 4] = [2 * RATE as usize, 14_400, 2 * RATE as usize, 14_400];
const KEEP: usize = 7_200; // 150 ms
static NEVER: AtomicBool = AtomicBool::new(false);

#[path = "delete_silence/scan_and_delete.rs"]
mod scan_and_delete;
#[path = "delete_silence/undo_and_errors.rs"]
mod undo_and_errors;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);
impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-dsil-test-{}-{name}", std::process::id()));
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

/// Create a store configured for delete-silence tests.
fn store(dir: &Path) -> Store {
    Store::create_with(dir, StoreOptions { pack_bytes: 1 << 30, cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap()
}

/// Build a document from per-channel sample slices using pieces of up to `block` frames.
fn doc_from(s: &Store, data: &[Vec<f32>], block: usize) -> DocState {
    let chans = data
        .iter()
        .map(|c| Channel::from_pieces(c.chunks(block.clamp(1, BLOCK_FRAMES)).map(|b| Piece::whole(s.append(b).unwrap()).unwrap())))
        .collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Read all channels of `doc` as raw IEEE-754 sample bit patterns.
fn content(doc: &DocState) -> Vec<Vec<u32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v.iter().map(|x| x.to_bits()).collect()
        })
        .collect()
}

/// One channel: tone bursts (amplitude 0.5, loud at both ends) and -60 dB noise gaps.
/// Returns the samples and the gaps as stretches.
fn channel(phase: f64, seed: u32) -> (Vec<f32>, Vec<Stretch>) {
    let mut v = Vec::new();
    let mut gaps = Vec::new();
    let mut state = seed;
    for b in 0..5 {
        v.extend((0..BURST).map(|n| (0.5 * (std::f64::consts::TAU * 440.0 * n as f64 / f64::from(RATE) + phase).sin()) as f32));
        if b < 4 {
            gaps.push(Stretch { start: v.len() as u64, len: GAPS[b] as u64 });
            v.extend((0..GAPS[b]).map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (f64::from(state >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0) as f32 * 0.001 // -60 dB peak
            }));
        }
    }
    (v, gaps)
}

/// Build a multi-channel synthetic test file and its expected silence gaps.
fn file(channels: usize) -> (Vec<Vec<f32>>, Vec<Stretch>) {
    let mut data = Vec::new();
    let mut gaps = Vec::new();
    for c in 0..channels {
        let (v, g) = channel(1.0 + 0.3 * c as f64, 7 + c as u32);
        data.push(v);
        gaps = g;
    }
    (data, gaps)
}

/// `data` with the middle of each long gap removed, keeping KEEP frames of it.
fn reference(data: &[Vec<f32>], gaps: &[Stretch]) -> Vec<Vec<u32>> {
    data.iter()
        .map(|ch| {
            let mut out = Vec::new();
            let mut at = 0usize;
            for g in gaps.iter().filter(|g| g.len >= 24_000) {
                out.extend(ch[at..g.start as usize + KEEP / 2].iter().map(|x| x.to_bits()));
                at = (g.start + g.len) as usize - KEEP / 2;
            }
            out.extend(ch[at..].iter().map(|x| x.to_bits()));
            out
        })
        .collect()
}
