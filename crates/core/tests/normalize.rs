//! Normalize (E3, #29): the result's sample peak equals the target to 0.01 dB, in % and in dB;
//! Normalize All Channels Equally (on by default) and per channel; DC Bias Adjust (off by
//! default); a selection measured on its own; masked channels neither measured nor changed.
//! Every input has a known peak (one spike over a quieter tone), so every expected value is fixed.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use wavcraft_core::actions::{ActionId, Editor, by_name};
use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects::{self, Params};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

const RATE: u32 = 48_000;

#[path = "normalize/options_and_ranges.rs"]
mod options_and_ranges;
#[path = "normalize/targets.rs"]
mod targets;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-normalize-test-{}-{name}", std::process::id()));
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

/// Build an [`Editor`] backed by a store under `dir`.
fn editor(dir: &Path, data: &[Vec<f32>]) -> Editor {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    let doc = DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap();
    let mut e = Editor::new(History::new(doc, u64::MAX));
    e.crossfades = Crossfades::NONE;
    e
}

/// Read all samples from channel `c` of the current document.
fn channel(e: &Editor, c: usize) -> Vec<f32> {
    let doc = e.history.current();
    let mut v = vec![f32::NAN; doc.len_frames() as usize];
    assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
    v
}

/// A 440 Hz sine of amplitude `amp` with one sample set to `spike` at frame `at`.
fn tone_with_spike(amp: f64, frames: usize, at: usize, spike: f32) -> Vec<f32> {
    let mut v: Vec<f32> = (0..frames).map(|k| (amp * (2.0 * PI * 440.0 * k as f64 / f64::from(RATE)).sin()) as f32).collect();
    v[at] = spike;
    v
}

/// Return the maximum absolute sample amplitude in `v`.
fn peak(v: &[f32]) -> f64 {
    v.iter().map(|x| f64::from(x.abs())).fold(0.0, f64::max)
}

/// Convert a linear amplitude ratio to decibels.
fn db(linear: f64) -> f64 {
    20.0 * linear.log10()
}

/// Look up the effect index registered for `id`.
fn index_of(id: &str) -> u16 {
    match by_name(&format!("effect.{id}")).expect("registered").id {
        ActionId::Effect(i) => i,
        other => panic!("{other:?}"),
    }
}

/// Parse `args` and run Normalize on `range`.
fn run(e: &mut Editor, args: &str, range: std::ops::Range<u64>) {
    let effect = effects::find("normalize").expect("normalize is registered");
    let p = effects::parse_params(effect, args).unwrap();
    e.run_effect(index_of("normalize"), p, range).unwrap();
}

/// Scale every sample in `v` by `k`.
fn scaled(v: &[f32], k: f32) -> Vec<f32> {
    v.iter().map(|x| x * k).collect()
}
