use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use crate::settings::Settings;

/// The first line of a bundle.
pub const MAGIC: &str = "WAVCRAFT-SETTINGS 1";
/// A bundle larger than this is refused.
pub const MAX_BUNDLE_BYTES: usize = 4 * 1024 * 1024;
/// More files than this is refused.
pub const MAX_FILES: usize = 64;
/// The file every bundle carries.
pub const SETTINGS_FILE: &str = "settings.txt";
/// Shortcut overrides, when the app has any.
pub const SHORTCUTS_FILE: &str = "shortcuts.txt";
const WORKSPACES_DIR: &str = "workspaces";

/// Whether `name` is a file a bundle may carry: `settings.txt`, `shortcuts.txt`, or
/// `workspaces/<name>.txt` with a plain name.
pub fn is_bundle_name(name: &str) -> bool {
    if name == SETTINGS_FILE || name == SHORTCUTS_FILE {
        return true;
    }
    let Some(stem) = name.strip_prefix("workspaces/").and_then(|n| n.strip_suffix(".txt")) else { return false };
    !stem.is_empty()
        && stem.len() <= 64
        && !stem.starts_with('.')
        && stem.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.'))
}

/// The files of a settings bundle: relative name to text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bundle {
    pub files: BTreeMap<String, String>,
}

impl Bundle {
    /// Read the settings files in `dir` (the config folder). `settings.txt` is always in the
    /// result: the defaults' text when the file is missing.
    pub fn collect(dir: &Path) -> io::Result<Bundle> {
        let mut files = BTreeMap::new();
        for name in [SETTINGS_FILE, SHORTCUTS_FILE] {
            match std::fs::read_to_string(dir.join(name)) {
                Ok(t) => {
                    files.insert(name.to_string(), t);
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        files.entry(SETTINGS_FILE.to_string()).or_insert_with(|| Settings::default().to_text());
        if let Ok(rd) = std::fs::read_dir(dir.join(WORKSPACES_DIR)) {
            for entry in rd.flatten() {
                let name = format!("{WORKSPACES_DIR}/{}", entry.file_name().to_string_lossy());
                if is_bundle_name(&name) && entry.file_type().is_ok_and(|t| t.is_file()) {
                    files.insert(name, std::fs::read_to_string(entry.path())?);
                }
            }
        }
        Ok(Bundle { files })
    }
}
