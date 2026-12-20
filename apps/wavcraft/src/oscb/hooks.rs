//! Control-channel test hooks for inspecting and injecting OS clipboard entries.

use std::path::{Path, PathBuf};

use super::OsClipboard;

impl OsClipboard {
    /// Test hook (control channel): put any file on the OS clipboard as if another program had.
    pub fn put_foreign(&mut self, path: &Path) -> Result<(), String> {
        self.board()?.set().file_list(&[path]).map_err(|e| e.to_string())
    }

    /// Test hook: the first file on the OS clipboard, and whether it is ours.
    pub fn peek(&mut self) -> (Option<PathBuf>, bool) {
        let first = self.board().ok().and_then(|b| b.get().file_list().ok()).and_then(|f| f.into_iter().next());
        let ours = matches!((&first, &self.ours), (Some(a), Some(b)) if a.file_name() == b.file_name());
        (first, ours)
    }
}
