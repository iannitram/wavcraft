//! Speech Volume Leveler (B038): even out loud and quiet talkers in one pass. A stateful effect
//! on the Run seam; the level detector and the gain carry across 64 K-frame chunks.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::actions::Editor;
use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects::{self, Effect};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "speech_leveler/chunking_and_options.rs"]
mod chunking_and_options;
#[path = "speech_leveler/levels_and_limits.rs"]
mod levels_and_limits;

const RATE: u32 = 48_000;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-leveler-test-{}-{name}", std::process::id()));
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
fn doc(dir: &Path, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Read channel `ch` from `d` into memory.
fn read(d: &DocState, ch: usize) -> Vec<f32> {
    let mut v = vec![f32::NAN; d.len_frames() as usize];
    assert_eq!(d.read(ch, 0, &mut v).unwrap(), v.len());
    v
}

/// Compute the RMS level of `x` in dBFS.
fn rms_db(x: &[f32]) -> f64 {
    let p = x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64;
    10.0 * p.log10()
}

/// Scale `x` to hit the target RMS level in dBFS.
fn scaled_to(mut x: Vec<f32>, db: f64) -> Vec<f32> {
    let k = 10f64.powf((db - rms_db(&x)) / 20.0);
    for v in &mut x {
        *v = (*v as f64 * k) as f32;
    }
    x
}

/// A 300 Hz + 1.2 kHz two-tone with a 4 Hz syllable envelope, `secs` long, at `db` RMS.
fn speechlike(secs: usize, db: f64) -> Vec<f32> {
    let x = (0..secs * RATE as usize)
        .map(|k| {
            let t = k as f64 / RATE as f64;
            let env = 0.5 + 0.5 * (2.0 * std::f64::consts::PI * 4.0 * t).sin();
            let tones = (2.0 * std::f64::consts::PI * 300.0 * t).sin() + 0.5 * (2.0 * std::f64::consts::PI * 1200.0 * t).sin();
            (env * tones) as f32
        })
        .collect();
    scaled_to(x, db)
}

/// Deterministic white-ish noise at `db` RMS.
fn noise(secs: usize, db: f64) -> Vec<f32> {
    let mut s = 0x2545_F491u32;
    let x = (0..secs * RATE as usize)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            (s as f64 / u32::MAX as f64 - 0.5) as f32
        })
        .collect();
    scaled_to(x, db)
}

/// Look up the registered Speech Volume Leveler effect.
fn leveler() -> &'static dyn Effect {
    effects::find("speech_leveler").expect("the Speech Volume Leveler is registered")
}

/// target, amount, max gain, max cut, gate, attack, release (the order of the effect's settings),
/// then Audition's settings at their defaults.
fn params(target: f64, amount: f64, max_gain: f64, max_cut: f64, gate: f64) -> Vec<f64> {
    let mut p = vec![target, amount, max_gain, max_cut, gate, 100.0, 300.0];
    p.extend_from_slice(&effects::Params::defaults(leveler())[7..]);
    p
}

/// Apply the Speech Volume Leveler effect to `d` over `doc_range`.
fn level(d: &DocState, p: &[f64], doc_range: std::ops::Range<u64>) -> DocState {
    let cancel = AtomicBool::new(false);
    effects::apply(leveler(), p, d, doc_range, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap().state
}
