//! Text serialization, merging, and file I/O for [`MultitrackPrefs`].

use std::io;
use std::path::Path;

use super::{COMMENT, KEY_CLIP_COLOR, KEY_CLIP_CROSSFADE, KEY_TRACK_HEIGHT, KEYS, MultitrackPrefs};

impl MultitrackPrefs {
    /// Preferences from the settings file's text: lines for other keys are ignored, and a
    /// missing or bad value leaves that preference at its default.
    pub fn parse(text: &str) -> MultitrackPrefs {
        let mut p = MultitrackPrefs::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let _ = p.set(key.trim(), value.trim());
        }
        p
    }

    /// The comment line and the three `key = value` lines, each ending in a newline.
    pub fn to_text(&self) -> String {
        format!(
            "{COMMENT}\n{KEY_TRACK_HEIGHT} = {}\n{KEY_CLIP_CROSSFADE} = {}\n{KEY_CLIP_COLOR} = {}\n",
            self.track_height,
            self.clip_crossfade_ms,
            self.clip_color.as_str()
        )
    }

    /// `existing` (a settings file's text) with these preferences in it: every line that is not
    /// one of ours is kept as it was, in order; ours are written once, at the end.
    pub fn merge_into(&self, existing: &str) -> String {
        let mut out = String::new();
        for line in existing.lines() {
            let t = line.trim();
            let ours = t.split_once('=').is_some_and(|(k, _)| KEYS.contains(&k.trim()));
            if t == COMMENT || (ours && !t.starts_with('#')) {
                // Skip our lines
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
        out.push_str(&self.to_text());
        out
    }

    /// Read `path`. A missing or unreadable file gives the defaults.
    pub fn load(path: &Path) -> MultitrackPrefs {
        match std::fs::read_to_string(path) {
            Ok(text) => MultitrackPrefs::parse(&text),
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    log::warn!("could not read the settings file {}: {e}", path.display());
                }
                MultitrackPrefs::default()
            }
        }
    }

    /// Write these preferences into the settings file at `path` (its folder made if missing),
    /// keeping the other lines the file has, replacing the file whole through a temporary file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let existing = std::fs::read_to_string(path).unwrap_or_default();
        let tmp = path.with_extension("txt.new");
        std::fs::write(&tmp, self.merge_into(&existing))?;
        std::fs::rename(&tmp, path)
    }
}
