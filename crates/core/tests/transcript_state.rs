//! L1.3 (#1057): the transcript is part of a document state, so undo and redo carry it.
//! L3.3a (#1059): an edit that moves audio moves the words with it, as it moves the markers.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;

use wavcraft_core::doc::{Channel, DocState, SourceFormat};
use wavcraft_core::store::{Store, StoreOptions};
use wavcraft_core::transcript::{Transcript, Word};

#[path = "transcript_state/edits_and_undo.rs"]
mod edits_and_undo;
#[path = "transcript_state/preservation_and_errors.rs"]
mod preservation_and_errors;
#[path = "transcript_state/shifts.rs"]
mod shifts;
#[path = "transcript_state/shifts_edge_cases.rs"]
mod shifts_edge_cases;

/// Temporary directory guard for `transcript_state` integration tests.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a clean temporary directory under `std::env::temp_dir()`.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-transcript-state-test-{}-{name}", std::process::id()));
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

/// Builds a mono silent `DocState` at 48 kHz with `frames` frames.
fn silent_doc(dir: &TempDir, frames: u64) -> DocState {
    let s = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let mut ch = Channel::new();
    ch.push_zeros(frames);
    DocState::new(s, vec![ch], 48_000, SourceFormat::synthetic(48_000, 1)).unwrap()
}

/// Builds a stereo silent `DocState` at 48 kHz with `frames` frames.
fn stereo_silent_doc(dir: &TempDir, frames: u64) -> DocState {
    let s = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let chans = (0..2)
        .map(|_| {
            let mut ch = Channel::new();
            ch.push_zeros(frames);
            ch
        })
        .collect();
    DocState::new(s, chans, 48_000, SourceFormat::synthetic(48_000, 2)).unwrap()
}

/// The words of a state's transcript as (text, start, end); panics when it has none.
fn words_of(d: &DocState) -> Vec<(String, u64, u64)> {
    d.transcript().expect("the state has a transcript").words.iter().map(|w| (w.text.clone(), w.start, w.end)).collect()
}

/// Packs three `(text, start, end)` tuples into an owned `Vec`.
fn w3(a: (&str, u64, u64), b: (&str, u64, u64), c: (&str, u64, u64)) -> Vec<(String, u64, u64)> {
    vec![(a.0.to_string(), a.1, a.2), (b.0.to_string(), b.1, b.2), (c.0.to_string(), c.1, c.2)]
}

/// Returns a three-word `Transcript` at 48 kHz (`one`, `two`, `three`).
fn three_words() -> Arc<Transcript> {
    let w = |t: &str, s, e| Word { text: t.to_string(), start: s, end: e };
    Arc::new(Transcript::new(48_000, vec![w("one", 0, 100), w("two", 200, 300), w("three", 400, 500)]))
}

/// A transcript with three words at 10_000, 30_000 and 50_000 frames.
fn scanned_words() -> Transcript {
    let w = |t: &str, s, e| Word { text: t.to_string(), start: s, end: e };
    Transcript::new(48_000, vec![w("one", 10_000, 12_000), w("two", 30_000, 32_000), w("three", 50_000, 52_000)])
}
