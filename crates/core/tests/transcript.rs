//! L1.1 and L1.2 (#1057): the word-timed transcript, its JSON form, and the sidecar file saved
//! beside the audio.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use wavcraft_core::markers::Shift;
use wavcraft_core::transcript::{self, Transcript, Word};

#[path = "transcript/json_and_sidecar.rs"]
mod json_and_sidecar;
#[path = "transcript/shifts_and_view.rs"]
mod shifts_and_view;

/// Build a single timed [`Word`].
fn word(text: &str, start: u64, end: u64) -> Word {
    Word { text: text.to_string(), start, end }
}

/// Sample three-word [`Transcript`] fixture at 48 kHz.
fn three_words() -> Transcript {
    Transcript::new(48_000, vec![word("hello", 4_800, 26_400), word("there", 28_000, 51_123), word("world", 51_123, 96_001)])
}

/// Temporary directory removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// Create a fresh temp directory for this test case.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-transcript-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Remove the temporary test directory.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
