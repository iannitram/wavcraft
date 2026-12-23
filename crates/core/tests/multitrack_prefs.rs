//! a283: the Multitrack and Multitrack Clips preferences kept in the settings file.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use wavcraft_core::settings::multitrack::MultitrackPrefs;

#[path = "multitrack_prefs/file_io.rs"]
mod file_io;
#[path = "multitrack_prefs/keys_and_bounds.rs"]
mod keys_and_bounds;
#[path = "multitrack_prefs/parse_and_merge.rs"]
mod parse_and_merge;
#[path = "multitrack_prefs/validation_and_color.rs"]
mod validation_and_color;

/// Temporary directory guard for `multitrack_prefs` integration tests.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a clean temporary directory under `std::env::temp_dir()`.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-mtprefs-test-{}-{name}", std::process::id()));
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

/// Builds a `MultitrackPrefs` instance with non-default values for every key.
fn custom() -> MultitrackPrefs {
    let mut p = MultitrackPrefs::default();
    p.set("multitrack_track_height", "200").unwrap();
    p.set("multitrack_clip_crossfade_ms", "40").unwrap();
    p.set("multitrack_clip_color", "clip").unwrap();
    p
}

/// Serialized settings block for default `MultitrackPrefs`.
const DEFAULT_BLOCK: &str = "multitrack_track_height = 88\nmultitrack_clip_crossfade_ms = 5\nmultitrack_clip_color = track\n";

/// Serialized settings block for `custom()`.
const CUSTOM_BLOCK: &str = "multitrack_track_height = 200\nmultitrack_clip_crossfade_ms = 40\nmultitrack_clip_color = clip\n";
