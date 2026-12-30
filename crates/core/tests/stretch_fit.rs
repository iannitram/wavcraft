//! Stretch to fit a duration (B112): the ratio, its limits, and applying it to a buffer.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use wavcraft_core::store::{Store, StoreOptions};
use wavcraft_core::timepitch::fit::{FitError, FitLimits, SUPPORTED, TOLERANCE_FRAMES, Target, fit_ratio, stretch_to_duration, target_frames};

#[path = "stretch_fit/duration_stretch.rs"]
mod duration_stretch;
#[path = "stretch_fit/ratio_validation.rs"]
mod ratio_validation;

const RATE: u32 = 48_000;
const WIDE: FitLimits = FitLimits { min: 0.01, max: 100.0 };

/// Temporary directory removed on drop.
struct TempDir(PathBuf);
impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-stretchfit-test-{}-{name}", std::process::id()));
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

/// Open a [`Store`] rooted at `dir`.
fn store(dir: &TempDir) -> Store {
    Store::create_with(&dir.0, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap()
}

/// Generate a sine wave at [`RATE`].
fn sine(hz: f64, frames: usize) -> Vec<f32> {
    (0..frames).map(|i| (0.5 * (2.0 * std::f64::consts::PI * hz * i as f64 / RATE as f64).sin()) as f32).collect()
}

/// Frequency from positive-going zero crossings in the middle half.
fn freq(x: &[f32]) -> f64 {
    let (a, b) = (x.len() / 4, x.len() * 3 / 4);
    let n = (a..b).filter(|&i| x[i - 1] < 0.0 && x[i] >= 0.0).count();
    n as f64 * RATE as f64 / (b - a) as f64
}

/// Return an unset cancellation flag.
fn no_cancel() -> AtomicBool {
    AtomicBool::new(false)
}
