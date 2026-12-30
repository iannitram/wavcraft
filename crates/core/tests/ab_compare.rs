//! A/B compare for effect settings (B169): two sets of settings, which one is active, flip,
//! copy one onto the other, and apply the active one. Gain (`gain_db`, -60 to 24, default 0) is
//! the effect with a setting; Invert has none.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::EditError;
use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects::{AbCompare, Gain, Invert, Side};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "ab_compare/apply.rs"]
mod apply;
#[path = "ab_compare/state.rs"]
mod state;

const RATE: u32 = 48_000;

/// Temporary directory removed automatically when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a unique empty directory under the system temp folder.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-ab-compare-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary directory and its contents.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Builds a mono document from `data` stored under `dir`.
fn doc(dir: &Path, data: &[f32]) -> DocState {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let ch = Channel::from_pieces(data.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()));
    DocState::new(s, vec![ch], RATE, SourceFormat::synthetic(RATE, 1)).unwrap()
}

/// Reads all frames of channel 0 from `d`.
fn read(d: &DocState) -> Vec<f32> {
    let mut v = vec![f32::NAN; d.len_frames() as usize];
    assert_eq!(d.read(0, 0, &mut v).unwrap(), v.len());
    v
}

/// Returns whether `a` and `b` agree within relative tolerance.
fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-5 * b.abs().max(1.0)
}

/// Builds a Gain A/B compare with `-20 dB` on A and `+20 dB` on B.
fn two_sets() -> AbCompare {
    let mut ab = AbCompare::new(&Gain);
    ab.set_params(&Gain, Side::A, &[-20.0]).unwrap();
    ab.set_params(&Gain, Side::B, &[20.0]).unwrap();
    ab
}
