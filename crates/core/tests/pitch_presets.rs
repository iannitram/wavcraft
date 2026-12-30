//! B111: the pitch preset table for the Pitch Shifter.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::f64::consts::TAU;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects::pitch_presets::{PitchPreset, PresetError, check_shift, lookup, names, params_for, presets};
use wavcraft_core::effects::{self, validate};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "pitch_presets/table_and_lookup.rs"]
mod table_and_lookup;
#[path = "pitch_presets/validation_and_dsp.rs"]
mod validation_and_dsp;

const RATE: u32 = 44_100;

const ORDER: [&str; 15] = [
    "Octave Up",
    "Octave Down",
    "Two Octaves Up",
    "Two Octaves Down",
    "Fifth Up",
    "Fifth Down",
    "Fourth Up",
    "Fourth Down",
    "Major Third Up",
    "Minor Third Down",
    "Semitone Up",
    "Semitone Down",
    "Quarter Tone Up",
    "Quarter Tone Down",
    "A440 to A432",
];

/// Build an expected [`PresetError::OutOfRange`] result.
fn out_of_range(param: &'static str, value: f64, min: f64, max: f64) -> Result<(), PresetError> {
    Err(PresetError::OutOfRange { param, value, min, max })
}

/// Check whether two `f64` values agree within `1e-9`.
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

/// Temporary directory removed on drop.
struct TempDir(PathBuf);
impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-b111-{}-{name}", std::process::id()));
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

/// Apply the named pitch preset to `input` and return the processed samples.
fn run_preset(tag: &str, preset: &str, input: &[f32]) -> Vec<f32> {
    let tmp = TempDir::new(tag);
    let s = Store::create_with(&tmp.0, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chan = Channel::from_pieces(input.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()));
    let d = DocState::new(s, vec![chan], RATE, SourceFormat::synthetic(RATE, 1)).unwrap();
    let e = effects::find("pitch_shift").unwrap();
    let params = params_for(preset).unwrap();
    let cancel = AtomicBool::new(false);
    let edit = effects::apply(e, &params, &d, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    let mut out = vec![0.0f32; input.len()];
    assert_eq!(edit.state.read(0, 0, &mut out).unwrap(), input.len());
    out
}

/// Strongest frequency in `lo..=hi` Hz over `x[from..to]`, 1 Hz steps (Goertzel).
fn peak_hz(x: &[f32], from: usize, to: usize, lo: u32, hi: u32) -> u32 {
    let seg = &x[from..to];
    let mut best = (0.0f64, 0u32);
    for f in lo..=hi {
        let w = TAU * f as f64 / RATE as f64;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, s) in seg.iter().enumerate() {
            re += *s as f64 * (w * i as f64).cos();
            im += *s as f64 * (w * i as f64).sin();
        }
        let m = re * re + im * im;
        if m > best.0 {
            best = (m, f);
        }
    }
    best.1
}
