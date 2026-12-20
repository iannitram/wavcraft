//! Publishing clips to and taking incoming audio files from the OS clipboard.

use std::path::{Path, PathBuf};

use wavcraft_core::clipboard;
use wavcraft_core::doc::edit::Clip;
use wavcraft_core::io::OpenOptions;

use super::OsClipboard;
use super::stamp::stamp;

impl OsClipboard {
    /// Put `clip` on the OS clipboard. An error says why it stayed internal.
    pub fn publish(&mut self, clip: &Clip) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        self.counter += 1;
        let path = self.dir.join(format!("WavCraft clip {}.wav", self.counter));
        clipboard::write_clip_wav(clip, &path).map_err(|e| e.to_string())?;
        let put = self.board()?.set().file_list(&[&path]).map_err(|e| format!("could not use the system clipboard: {e}"));
        if let Err(e) = put {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        if let Some(old) = self.ours.replace(path.clone()) {
            let _ = std::fs::remove_file(old);
        }
        self.seen = Some(stamp(&path));
        Ok(())
    }

    /// The audio file on the OS clipboard that another program put there and we have not
    /// taken yet, if any.
    pub fn incoming(&mut self) -> Option<PathBuf> {
        let files = self.board().ok()?.get().file_list().ok()?;
        let path = files.into_iter().find(|p| clipboard::is_audio_path(p) && p.is_file())?;
        let now = stamp(&path);
        (self.seen.as_ref() != Some(&now)).then_some(path)
    }

    /// Read `path` (from [`incoming`](Self::incoming)) into a clip, and remember it was taken.
    pub fn take(&mut self, path: &Path, opts: &OpenOptions) -> Result<Clip, String> {
        self.seen = Some(stamp(path));
        clipboard::clip_from_file(path, opts).map_err(|e| e.to_string())
    }
}
