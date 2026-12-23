//! Item 03b: the settings file and choosing the session folder, with its fall-back to the default.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

#[path = "settings/autosave_and_metadata.rs"]
mod autosave_and_metadata;
#[path = "settings/f83_preferences.rs"]
mod f83_preferences;
#[path = "settings/folder_hex.rs"]
mod folder_hex;
#[path = "settings/panels_and_file.rs"]
mod panels_and_file;
#[path = "settings/playback_and_input.rs"]
mod playback_and_input;
#[path = "settings/session_folder.rs"]
mod session_folder;
#[path = "settings/view_and_ui.rs"]
mod view_and_ui;

/// A folder in the system's temp directory, removed when dropped.
pub(crate) struct TempDir(pub(crate) PathBuf);

impl TempDir {
    /// Create a clean scratch folder for `name`.
    pub(crate) fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-settings-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Remove the scratch folder when dropped.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Folder-check stub that accepts any path.
pub(crate) fn ok(_: &Path) -> Result<(), String> {
    Ok(())
}
