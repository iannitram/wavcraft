//! Atomic temporary-file saving and non-destructive merging into `settings.txt`.

use crate::settings::NEXT_TEMP_FILE;
use crate::settings::schema::{FILE_ONLY_KEYS, KEYS, Settings};
use std::io;
use std::path::Path;
use std::sync::atomic::Ordering;

impl Settings {
    /// Write the settings to `path` (its folder made if missing), keeping lines for other groups.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file_name = path.file_name().unwrap_or_default().to_string_lossy();
        self.save_with_names(path, || {
            let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            format!("{file_name}.{}.{nanos}.{}.tmp", std::process::id(), NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed))
        })
    }

    /// Merge into any existing file at `path` and write atomically via exclusive temporary file names from `next_name`.
    pub(super) fn save_with_names(&self, path: &Path, mut next_name: impl FnMut() -> String) -> io::Result<()> {
        let existing = std::fs::read_to_string(path).unwrap_or_default();
        let text = self.merge_into(&existing);
        // Create the temp file exclusively (O_EXCL: never follows a symlink, never truncates)
        // under a unique name; if the name is taken, try another.
        for _ in 0..16 {
            let tmp = path.with_file_name(next_name());
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp) {
                Ok(mut file) => {
                    let written = io::Write::write_all(&mut file, text.as_bytes());
                    drop(file);
                    if let Err(error) = written {
                        let _ = std::fs::remove_file(&tmp);
                        return Err(error);
                    }
                    if let Err(error) = std::fs::rename(&tmp, path) {
                        let _ = std::fs::remove_file(&tmp);
                        return Err(error);
                    }
                    return Ok(());
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(io::ErrorKind::AlreadyExists, "no unused temporary file name found"))
    }

    /// Replace settings keys and the comments `to_text` writes, retaining every line owned by another preferences group.
    fn merge_into(&self, existing: &str) -> String {
        let mut out = String::new();
        for segment in existing.split_inclusive('\n') {
            let line = segment.trim();
            let ours = line.split_once('=').is_some_and(|(key, _)| {
                let key = key.trim();
                KEYS.contains(&key) || FILE_ONLY_KEYS.contains(&key)
            });
            if !ours && !OWN_COMMENTS.iter().any(|c| line.starts_with(c)) {
                out.push_str(segment);
            }
        }
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&self.to_text());
        out
    }
}

/// The start of every comment line `Settings::to_text` can write. `merge_into` drops the old
/// file's copies of these, so each save leaves one copy; other modules' comments are kept.
const OWN_COMMENTS: [&str; 24] = [
    "# WavCraft settings.",
    "# session_folder:",
    "# session_folder_hex:",
    "# language:",
    "# status_fields:",
    "# spectral_view:",
    "# right_click:",
    "# wheel_zoom:",
    "# hidden_panels:",
    "# crossfade_*_ms:",
    "# save_include_metadata:",
    "# time_display:",
    "# sync_selection, sync_zoom, sync_playhead",
    "# tempo:",
    "# zoom_presets:",
    "# custom_fps:",
    "# panel_layout:",
    "# workspace:",
    "# snap_*:",
    "# marker_columns:",
    "# metadata_fields:",
    "# Preferences pages (",
    "# dither:",
    "# dither_type, dither_shaping:",
];
