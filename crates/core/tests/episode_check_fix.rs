//! K4.4: applying a suggested fix runs it on the finding's range and channels as one undoable
//! History step. A rescan no longer reports that kind, and undo restores every sample bit for bit.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "episode_check_fix/apply_all.rs"]
mod apply_all;
#[path = "episode_check_fix/clipping_chain.rs"]
mod clipping_chain;
#[path = "episode_check_fix/fixtures.rs"]
mod fixtures;
#[path = "episode_check_fix/hum.rs"]
mod hum;
#[path = "episode_check_fix/stale_and_cancel.rs"]
mod stale_and_cancel;
#[path = "episode_check_fix/true_peak.rs"]
mod true_peak;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use wavcraft_core::check::{self, Finding, Kind, Report};
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

pub(crate) const RATE: u32 = 48_000;
pub(crate) const LONG: f64 = 240.0;
pub(crate) const PI_F: f64 = std::f64::consts::PI;

pub(crate) struct TempDir(PathBuf);

impl TempDir {
    /// Creates a fresh temporary directory for a test case.
    pub(crate) fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-check-fix-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary directory when dropped.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Converts seconds at [`RATE`] into a rounded frame index.
pub(crate) fn frame(seconds: f64) -> u64 {
    (seconds * f64::from(RATE)).round() as u64
}

/// Creates a test [`Store`] inside `dir`.
pub(crate) fn store(dir: &TempDir) -> Store {
    Store::create_with(&dir.0, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap()
}

/// Builds a [`DocState`] from per-channel sample slices.
pub(crate) fn doc_from(s: &Store, data: &[Vec<f32>]) -> DocState {
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    DocState::new(s.clone(), chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap()
}

/// Reads every channel of `doc` into owned sample vectors.
pub(crate) fn content(doc: &DocState) -> Vec<Vec<f32>> {
    (0..doc.channel_count())
        .map(|c| {
            let mut v = vec![f32::NAN; doc.len_frames() as usize];
            assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
            v
        })
        .collect()
}

/// Filters `report` findings down to those matching `kind`.
pub(crate) fn of_kind(report: &Report, kind: Kind) -> Vec<Finding> {
    report.findings.iter().filter(|f| f.kind == kind).copied().collect()
}

/// Asserts that `doc` matches `want` bit-for-bit across all channels.
pub(crate) fn assert_same_bits(doc: &DocState, want: &[Vec<f32>], what: &str) {
    let got = content(doc);
    assert_eq!(got.len(), want.len(), "{what}: channel count");
    for (c, (got, want)) in got.iter().zip(want.iter()).enumerate() {
        assert_eq!(got.len(), want.len(), "{what}: channel {c} length");
        for (i, (a, b)) in got.iter().zip(want.iter()).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "{what}: channel {c} frame {i} is not bit-identical");
        }
    }
}

/// Scan `history`'s current state, apply the fix for `finding`, push it as one step.
pub(crate) fn apply_one(history: &mut History, finding: &Finding, xf: Crossfades) {
    let fix = check::fix::suggest(finding).expect("the finding suggests a fix");
    let before = history.steps().len();
    let edit = check::fix::apply(history.current(), &fix, xf, &AtomicBool::new(false)).unwrap_or_else(|e| panic!("apply failed: {e}"));
    assert!(!edit.is_noop(), "{finding:?}: the fix changed nothing");
    history.push_edit(edit);
    assert_eq!(history.steps().len(), before + 1, "one History step");
}

/// Runs `check::scan_doc` on `history`'s current document.
pub(crate) fn rescan(history: &History) -> Report {
    check::scan_doc(history.current(), &AtomicBool::new(false), &mut |_| {}).unwrap().expect("scan gives a report")
}
