//! Recordings folder resolution.

use std::path::{Path, PathBuf};

/// The folder takes go in: `WAVCRAFT_RECORD_DIR`, else the `recordings_folder` preference, else
/// `WavCraft Recordings` in the system's audio (or documents, or home) folder.
pub fn record_dir(preference: Option<&Path>) -> Result<PathBuf, String> {
    let env = std::env::var_os("WAVCRAFT_RECORD_DIR").filter(|d| !d.is_empty()).map(PathBuf::from);
    let default = dirs::audio_dir().or_else(dirs::document_dir).or_else(dirs::home_dir).map(|d| d.join("WavCraft Recordings"));
    record_dir_from(env, preference, default)
}

/// The order of the recordings folder, as data: `env`, else `preference`, else `system_default`.
/// Nothing is read from the file system or the environment here.
pub fn record_dir_from(env: Option<PathBuf>, preference: Option<&Path>, system_default: Option<PathBuf>) -> Result<PathBuf, String> {
    env.or_else(|| preference.map(Path::to_path_buf))
        .or(system_default)
        .ok_or_else(|| "no folder for recordings: set WAVCRAFT_RECORD_DIR or choose one in Preferences".to_string())
}
