//! K5.6 (locked): `check::verify_export` stream-decodes an exported MP3 and reports the decoded
//! integrated loudness and true peak, a pass flag against the channel target, and a suggestion
//! when MP3 quantization pushed the true peak above -0.8 dBTP.
//!
//! The signals are synthetic and headless: a speech-like stereo signal at a -1.0 dBFS sample
//! peak whose decoded loudness lands on the -16 LUFS stereo target, a quieter copy of it, a
//! transient-rich square at the same peak that MP3 overshoots, and two bad paths. Each exported
//! file is also decoded independently through `io::open` and measured with `loudness::measure`,
//! so the verify numbers are checked against the same meter on the same decoded samples.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::check::verify_export;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::io::{OpenOptions, open};
use wavcraft_core::loudness::{Loudness, measure};
use wavcraft_core::mp3_options::Mp3Options;
use wavcraft_core::save::save_mp3;
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "k5_6_verify_export/checks.rs"]
mod checks;

const RATE: u32 = 48_000;

/// Guard for a temporary directory removed automatically on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a clean temporary folder scoped to `name` and this process.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-k5-6-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary folder when the guard goes out of scope.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Builds a synthetic `DocState` in `dir` from the provided channel buffers.
fn doc_from(dir: &Path, data: &[Vec<f32>]) -> DocState {
    let store = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let channels =
        data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(store.append(b).unwrap()).unwrap()))).collect();
    DocState::new(store.clone(), channels, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Deterministic white-ish noise, generated once so every path sees the same samples.
fn lcg(state: &mut u64) -> f32 {
    *state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
    ((*state >> 33) as f32 / (1u64 << 31) as f32) * 2.0 - 1.0
}

/// A speech-like stereo signal: low-passed noise gated into syllables with pauses. At a -1.0
/// dBFS sample peak its decoded loudness is within 0.3 LU of -16 LUFS.
fn speech_like(secs: f64, peak_db: f64) -> Vec<Vec<f32>> {
    let n = (secs * f64::from(RATE)) as usize;
    let mut rng = 999u64;
    let mut lp = 0f32;
    let mut one = vec![0f32; n];
    for x in &mut one {
        lp = 0.85 * lp + 0.15 * lcg(&mut rng);
        *x = lp;
    }
    for (i, x) in one.iter_mut().enumerate() {
        let phase = (i as f64 / f64::from(RATE) / 0.65).fract();
        let duty = 0.28;
        let env = if phase < duty { (PI * phase / duty).sin() } else { 0.0 };
        *x = (*x as f64 * env) as f32;
    }
    let peak = one.iter().fold(0f32, |m, &x| m.max(x.abs()));
    let gain = if peak > 0.0 { (10f64.powf(peak_db / 20.0) / f64::from(peak)) as f32 } else { 0.0 };
    one.iter_mut().for_each(|x| *x *= gain);
    vec![one.clone(), one]
}

/// A square-ish signal at the same -1.0 dBFS sample peak: MP3 quantization rings its edges above
/// -0.8 dBTP.
fn square_like(secs: f64, peak_db: f64) -> Vec<Vec<f32>> {
    let n = (secs * f64::from(RATE)) as usize;
    let mut one = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / f64::from(RATE);
        let phase = (t / 0.5).fract();
        let env = if phase < 0.4 { (PI * phase / 0.4).sin() } else { 0.0 };
        let square = if (440.0 * t).fract() < 0.5 { 1.0 } else { -1.0 };
        one.push((square * env) as f32);
    }
    let peak = one.iter().fold(0f32, |m, &x| m.max(x.abs()));
    let gain = if peak > 0.0 { (10f64.powf(peak_db / 20.0) / f64::from(peak)) as f32 } else { 0.0 };
    one.iter_mut().for_each(|x| *x *= gain);
    vec![one.clone(), one]
}

/// Encode `data` at `bitrate` kbps into `dir/tag-<bitrate>.mp3`.
fn encode(dir: &Path, tag: &str, data: &[Vec<f32>], bitrate: u32) -> PathBuf {
    let doc = doc_from(&dir.join(format!("store-{tag}-{bitrate}")), data);
    let target = dir.join(format!("{tag}-{bitrate}.mp3"));
    save_mp3(&doc, &target, Mp3Options { bitrate_kbps: bitrate, mono: false }, &mut |_| {}).unwrap();
    target
}

/// Decode `path` through `io::open` and measure it with `loudness::measure`, the independent
/// reference the verify numbers must match.
fn reference(path: &Path, dir: &Path, tag: &str) -> Loudness {
    let sessions = dir.join(format!("sessions-{tag}"));
    std::fs::create_dir_all(&sessions).unwrap();
    let opts = OpenOptions { sessions_root: Some(sessions), ..OpenOptions::default() };
    let doc = open(path, &opts, &mut |_| {}, &AtomicBool::new(false)).unwrap();
    measure(&doc, 0..doc.len_frames(), &AtomicBool::new(false), &mut |_| {}).unwrap()
}
