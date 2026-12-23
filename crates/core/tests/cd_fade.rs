//! C245: track fades for the CD layout (core only). Fade lengths and their limits, the linear
//! gain, applying fades to per-channel buffers (bit-identical when there are none), and where
//! each track starts with the pauses counted.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use wavcraft_core::cd::fade::TrackFade;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "cd_fade/apply_fades.rs"]
mod apply_fades;
#[path = "cd_fade/fade_params_and_fit.rs"]
mod fade_params_and_fit;
#[path = "cd_fade/track_starts.rs"]
mod track_starts;

/// Temporary directory guard for `cd_fade` integration tests.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a clean temporary directory under `std::env::temp_dir()`.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-cdfade-test-{}-{name}", std::process::id()));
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

/// A document of `frames` frames at `rate` with `channels` channels, each a constant `level`.
fn doc(dir: &Path, rate: u32, channels: usize, frames: usize, level: f32) -> Arc<DocState> {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 16 << 20, ..StoreOptions::default() }).unwrap();
    let data = vec![level; frames];
    let chans = (0..channels).map(|_| Channel::from_pieces(data.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    Arc::new(DocState::new(s.clone(), chans, rate, SourceFormat::synthetic(rate, channels as u16)).unwrap())
}

/// Shorthand for `TrackFade::new(i, o).unwrap()`.
fn fade(i: f64, o: f64) -> TrackFade {
    TrackFade::new(i, o).unwrap()
}

/// Converts each channel's `f32` samples to raw `u32` bit patterns for exact comparison.
fn bits(chs: &[Vec<f32>]) -> Vec<Vec<u32>> {
    chs.iter().map(|c| c.iter().map(|x| x.to_bits()).collect()).collect()
}

/// Asserts that two `f32` slices match within `1e-6` at every frame.
fn near(got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!((g - w).abs() < 1e-6, "frame {i}: {g} vs {w} in {got:?}");
    }
}

/// Formats a `CdError` as a string, or returns an empty string on `Ok`.
fn err_text<T>(r: Result<T, wavcraft_core::cd::CdError>) -> String {
    match r {
        Ok(_) => String::new(),
        Err(e) => e.to_string(),
    }
}
