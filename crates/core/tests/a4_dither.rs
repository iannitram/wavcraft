//! Item A4 (issue #12): dither when reducing bit depth, and remembering the choice.
//! Locked tests for cards wav-c-12-a (`a4a_`), wav-c-12-b (`a4b_`) and wav-c-12-c (`a4c_`).
//! Every expected value is hard-coded; it was computed outside the code under test.
//! The dither is the document's `Ditherer` (crates/core/src/dither.rs), the one the app uses.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::dither::{DitherSettings, DitherType, Ditherer, Shaping};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::io::{OpenOptions, open};
use wavcraft_core::save::{SampleType, save_wav};
use wavcraft_core::settings::Settings;
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "a4_dither/quantize_and_save.rs"]
mod quantize_and_save;
#[path = "a4_dither/settings.rs"]
mod settings;

const RATE: u32 = 48_000;

/// Triangular dither, no noise shaping, the seed the settings use by default.
fn on() -> DitherSettings {
    DitherSettings { dither: DitherType::Triangular, shaping: Shaping::None, seed: wavcraft_core::dither::DEFAULT_SEED }
}

/// No dither and no shaping: plain rounding.
fn off() -> DitherSettings {
    DitherSettings::default()
}

/// A folder in the system's temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-a4-test-{}-{name}", std::process::id()));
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

/// Build a document at [`RATE`] with the given source dither settings.
fn doc_from(dir: &Path, data: &[Vec<f32>], dither: DitherSettings) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    let mut src = SourceFormat::synthetic(RATE, data.len() as u16);
    src.dither = dither;
    DocState::new(s.clone(), chans, RATE, src).unwrap()
}

/// Save `data` (a fresh document with `dither` as its source's dither) to `name` in `dir`;
/// returns the file's bytes.
fn save_bytes(dir: &Path, name: &str, data: &[Vec<f32>], ty: SampleType, dither: DitherSettings) -> Vec<u8> {
    let doc = doc_from(&dir.join(format!("{name}-store")), data, dither);
    let target = dir.join(name);
    save_wav(&doc, &target, ty, &mut |_| {}).unwrap();
    std::fs::read(&target).unwrap()
}

/// The saved file `name` in `dir`, reopened, as integer sample values at `bits`.
fn reopen_ints(dir: &Path, name: &str, bits: u32) -> Vec<Vec<i32>> {
    let opts = OpenOptions { sessions_root: Some(dir.join(format!("{name}-sessions"))), ..OpenOptions::default() };
    let doc = open(&dir.join(name), &opts, &mut |_| {}, &AtomicBool::new(false)).unwrap();
    let scale = (1u64 << (bits - 1)) as f64;
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v.iter().map(|x| (f64::from(*x) * scale).round() as i32).collect()
        })
        .collect()
}

/// Values between the 16-bit steps, longer than two blocks so a save crosses block edges.
fn off_grid(frames: usize) -> Vec<f32> {
    (0..frames).map(|k| ((k * 7_919 % 20_001) as f32 - 10_000.0) / 40_000.0).collect()
}

/// A −90 dBFS 1 kHz sine at 48 kHz, one second (exactly 1000 cycles).
fn sine_minus_90() -> Vec<f32> {
    let amp = 10f64.powf(-90.0 / 20.0);
    (0..48_000).map(|i| (amp * (2.0 * std::f64::consts::PI * 1000.0 * i as f64 / 48_000.0).sin()) as f32).collect()
}

/// Amplitude in LSBs of harmonic `n` of 1 kHz in one second of 48 kHz samples (one DFT bin).
fn harmonic(q: &[i32], n: usize) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, v) in q.iter().enumerate() {
        let ph = 2.0 * std::f64::consts::PI * (n * 1000) as f64 * i as f64 / 48_000.0;
        re += f64::from(*v) * ph.cos();
        im += f64::from(*v) * ph.sin();
    }
    2.0 / q.len() as f64 * re.hypot(im)
}
