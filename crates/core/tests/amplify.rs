//! Acceptance tests for Amplify (E2, issue #28):
//! - Per-channel gain in dB (`left_db`, `right_db`), range -80 to +40 dB, default 0 dB.
//! - `Link Sliders` (`link`) on by default (`1.0`).
//! - Exact gain to 0.001 dB on a test signal across 64 K-frame block boundaries.
//! - Float headroom kept above 0 dBFS in the document until save.
//!
//! Carried over from the `fleet/card-wav-28b` job card and rewritten to main's save and open API.
//! Every case is `#[ignore]`d until E2 is built: the effect is not registered and its `process` is
//! still a stub. Remove the attribute when Amplify lands.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::actions::by_name;
use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects::{self, Amplify, ParamDesc, Params, parse_params};
use wavcraft_core::io::{self, OpenOptions};
use wavcraft_core::save::{SampleType, save_wav};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "amplify/headroom_and_routing.rs"]
mod headroom_and_routing;
#[path = "amplify/params_and_gain.rs"]
mod params_and_gain;

const RATE: u32 = 48_000;

/// Temporary directory removed automatically when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a unique empty directory under the system temp folder.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-amplify-test-{}-{name}", std::process::id()));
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

/// Creates a test store inside `dir`.
fn store(dir: &Path) -> Store {
    Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap()
}

/// Builds a document from per-channel sample slices stored in `s`.
fn doc_from(s: &Store, data: &[Vec<f32>]) -> DocState {
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Reads all samples for every channel of `doc`.
fn content(doc: &DocState) -> Vec<Vec<f32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Reopen a saved WAV as a document, in its own session store under `dir`.
fn reopen(dir: &Path, path: &Path, cancel: &AtomicBool) -> DocState {
    let opts = OpenOptions { sessions_root: Some(dir.join("sessions")), ..OpenOptions::default() };
    io::open(path, &opts, &mut |_: f64| {}, cancel).unwrap()
}
