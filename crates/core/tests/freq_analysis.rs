//! Frequency Analysis (roadmap A309-A312): the spectrum of a moment or a range, in dB with 0 dB
//! a full-scale sine, on synthetic audio.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::f32::consts::TAU;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use wavcraft_core::ChannelMask;
use wavcraft_core::analysis::freq::{self, FftWindow, MAX_FFT, MIN_FFT};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "freq_analysis/cases.rs"]
mod cases;

const RATE: u32 = 48_000;

struct TempDir(PathBuf);

impl TempDir {
    /// Creates a fresh temporary directory scoped to this process and `name`.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-freq-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary directory on drop.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A document holding `data` (one `Vec` per channel), written in blocks of 10 000 frames so a
/// scan crosses piece boundaries.
fn doc_from(dir: &TempDir, data: &[Vec<f32>]) -> DocState {
    let s = Store::create_with(&dir.0, StoreOptions { pack_bytes: 8 << 20, cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans =
        data.iter().map(|c| Channel::from_pieces(c.chunks(10_000.min(BLOCK_FRAMES)).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Generates a sine wave at `hz` and linear amplitude `amp` for `frames` samples.
fn sine(hz: f32, amp: f32, frames: usize) -> Vec<f32> {
    (0..frames).map(|i| amp * (TAU * hz * i as f32 / RATE as f32).sin()).collect()
}

/// Deterministic white noise in -1..1.
fn noise(frames: usize, seed: u64) -> Vec<f32> {
    let mut s = seed;
    (0..frames)
        .map(|_| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((s >> 33) as f32 / (1u64 << 31) as f32) * 2.0 - 1.0
        })
        .collect()
}

/// Converts a decibel level to linear amplitude.
fn db_to_amp(d: f32) -> f32 {
    10f32.powf(d / 20.0)
}

#[test]
fn a_full_scale_sine_peaks_at_its_frequency_at_0_db() {
    let dir = TempDir::new("sine");
    let doc = doc_from(&dir, &[sine(1000.0, 1.0, 20_000)]);
    let sp = freq::spectrum_at(&doc, 10_000, ChannelMask::ALL, 4096, FftWindow::Hann).unwrap();
    assert_eq!(sp.bins(), 2049);
    let p = sp.peak(0, 0.0, 24_000.0).unwrap();
    let bin_hz = RATE as f32 / 4096.0;
    assert!((p.hz - 1000.0).abs() <= bin_hz, "peak at {} Hz", p.hz);
    assert!((p.db - 0.0).abs() <= 0.5, "peak level {} dB", p.db);
    // The raw bin is within a scalloping loss of full scale.
    let raw = sp.channels[0].iter().cloned().fold(f32::MIN, f32::max);
    assert!(raw > -1.5 && raw <= 0.1, "raw {raw}");
}

#[test]
fn two_tones_are_found_at_their_levels() {
    let dir = TempDir::new("two");
    let a = sine(440.0, db_to_amp(-6.0), 100_000);
    let b = sine(5000.0, db_to_amp(-20.0), 100_000);
    let mix: Vec<f32> = a.iter().zip(&b).map(|(x, y)| x + y).collect();
    let doc = doc_from(&dir, &[mix]);
    let sp = freq::scan(&doc, 0..100_000, ChannelMask::ALL, 4096, FftWindow::Hann, &AtomicBool::new(false)).unwrap().unwrap();
    let low = sp.peak(0, 300.0, 600.0).unwrap();
    let high = sp.peak(0, 4000.0, 6000.0).unwrap();
    assert!((low.hz - 440.0).abs() < 12.0 && (low.db + 6.0).abs() <= 1.0, "{low:?}");
    assert!((high.hz - 5000.0).abs() < 12.0 && (high.db + 20.0).abs() <= 1.0, "{high:?}");
}
