//! The system clipboard for Copy, Cut and Paste (roadmap A153). Copy puts the clip on the OS
//! clipboard as a 24-bit WAV file (a file entry, which is what Finder, Explorer and the Linux
//! file managers and most audio programs paste from), and Paste takes an audio file another
//! program put there. The files live in one temporary folder, removed on exit. Clips over
//! `wavcraft_core::clipboard::MAX_FILE_BYTES` stay in the internal clipboard.
//! Crate used: `arboard` (MIT OR Apache-2.0), for the file list on all three systems.

mod hooks;
mod io;
mod stamp;

use std::path::PathBuf;

use stamp::Seen;

pub struct OsClipboard {
    board: Option<arboard::Clipboard>,
    dir: PathBuf,
    counter: u32,
    /// The file Copy last put there.
    ours: Option<PathBuf>,
    /// The last entry we acted on (put there, or pasted from), so a second Paste does not read it again.
    seen: Option<Seen>,
}

impl OsClipboard {
    pub fn new() -> OsClipboard {
        let dir = std::env::temp_dir().join(format!("wavcraft-clipboard-{}", std::process::id()));
        OsClipboard { board: None, dir, counter: 0, ours: None, seen: None }
    }

    fn board(&mut self) -> Result<&mut arboard::Clipboard, String> {
        if self.board.is_none() {
            self.board = Some(arboard::Clipboard::new().map_err(|e| format!("no system clipboard: {e}"))?);
        }
        self.board.as_mut().ok_or_else(|| "no system clipboard".to_string())
    }
}

impl Drop for OsClipboard {
    fn drop(&mut self) {
        // Only our own folder; the clipboard entry would point at a missing file after this.
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
