//! Convert Sample Type, Interpret Sample Rate and the conversion presets (roadmap A136, A160-A164).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use wavcraft_core::actions::Editor;
use wavcraft_core::convert::{self, ConvertSettings, PresetFile, Quality, builtin_presets};
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::save::{SampleType, save_wav};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "convert/depth_undo_and_presets.rs"]
mod depth_undo_and_presets;
#[path = "convert/resampling_and_channels.rs"]
mod resampling_and_channels;

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-convert-test-{}-{name}", std::process::id()));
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

/// Build a document at `rate` from channel slices.
fn doc_at(dir: &Path, rate: u32, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, rate, SourceFormat::synthetic(rate, data.len() as u16)).unwrap()
}

/// Read all channels of `doc` into memory.
fn content(doc: &DocState) -> Vec<Vec<f32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Generate a sine wave at `rate` and `hz`.
fn sine(rate: u32, hz: f64, frames: usize, amp: f64) -> Vec<f32> {
    (0..frames).map(|n| (amp * (2.0 * PI * hz * n as f64 / f64::from(rate)).sin()) as f32).collect()
}

/// Execute a conversion and assert its undo label.
fn run(doc: &DocState, s: &ConvertSettings) -> DocState {
    let e = convert::convert(doc, s, &AtomicBool::new(false), &mut |_| {}).unwrap();
    assert_eq!(e.label, "Convert Sample Type");
    e.state
}

/// Build [`ConvertSettings`] changing only the sample rate.
fn rate(r: u32) -> ConvertSettings {
    ConvertSettings { rate: Some(r), ..ConvertSettings::default() }
}

/// The RMS of `x[from..to]`, in dB relative to full scale.
fn rms_db(x: &[f32], from: usize, to: usize) -> f64 {
    let ms = x[from..to].iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / (to - from) as f64;
    10.0 * ms.max(1e-30).log10()
}
