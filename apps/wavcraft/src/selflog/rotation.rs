//! Log directory resolution and startup log rotation (`wavcraft.log` → `wavcraft.1.log` →
//! `wavcraft.2.log`).

use std::fs;
use std::path::{Path, PathBuf};

pub const LOG_FILE: &str = "wavcraft.log";
/// Earlier runs' logs kept beside the current one.
const KEEP: usize = 2;

/// The folder the logs and crash files go in: `WAVCRAFT_LOG_DIR` when set (scripted checks put
/// it in their scratch folder: on Windows the config folder comes from the system, not from
/// `APPDATA`), else `logs` in WavCraft's config folder, else the temp folder when the system
/// names no config folder. Made, parents included, by [`open_fresh`].
pub fn log_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("WAVCRAFT_LOG_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    Some(dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("wavcraft").join("logs"))
}

/// Rotate `wavcraft.log` → `wavcraft.1.log` → `wavcraft.2.log` (the oldest goes) and return the
/// path for this run's log.
pub fn open_fresh(dir: &Path) -> std::io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let name = |i: usize| if i == 0 { dir.join(LOG_FILE) } else { dir.join(format!("wavcraft.{i}.log")) };
    for i in (0..KEEP).rev() {
        let from = name(i);
        if from.exists() {
            fs::rename(&from, name(i + 1))?;
        }
    }
    Ok(name(0))
}
