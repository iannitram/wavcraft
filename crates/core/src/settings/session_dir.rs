//! Session directory validation and resolution from CLI flag, environment variable, settings, or default.

use super::NEXT_TEMP_FILE;
use super::schema::Settings;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

/// Make `path` if it is missing and check that a file can be written in it. The error says why
/// not, in words.
pub fn check_folder(path: &Path) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err("no folder given".into());
    }
    std::fs::create_dir_all(path).map_err(|e| format!("it can't be made ({e})"))?;
    if !path.is_dir() {
        return Err("it is not a folder".into());
    }
    // Create the probe exclusively (O_EXCL: never follows a symlink, never truncates) under a
    // random name; if the name is taken, try another.
    for _ in 0..16 {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let probe = path.join(format!(".wavcraft-write-test-{}-{nanos}-{}", std::process::id(), NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed)));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
            Ok(mut file) => {
                let written = io::Write::write_all(&mut file, b"x");
                drop(file);
                let _ = std::fs::remove_file(&probe);
                return written.map_err(|e| format!("it can't be written to ({e})"));
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("it can't be written to ({e})")),
        }
    }
    Err("it can't be written to (no unused probe file name found)".into())
}

/// Where the session folder setting came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderSource {
    CommandLine,
    Environment,
    SettingsFile,
    Default,
}

impl FolderSource {
    pub fn describe(self) -> &'static str {
        match self {
            FolderSource::CommandLine => "set by --session-dir",
            FolderSource::Environment => "set by WAVCRAFT_SESSION_DIR",
            FolderSource::SettingsFile => "set in WavCraft's settings",
            FolderSource::Default => "the default",
        }
    }
}

/// The session folder in use and how it was chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionFolder {
    pub path: PathBuf,
    pub source: FolderSource,
    /// Set when the folder asked for could not be used and the default is used instead.
    pub warning: Option<String>,
}

/// Choose the session folder: the first of `command_line`, `env` (the value of
/// [`super::ENV_SESSION_DIR`]) and `settings` that is set and not empty, else `default`. If the chosen
/// folder fails `check` ([`check_folder`] outside tests), the default is used and `warning` says
/// why. Relative paths are taken from the current folder.
pub fn resolve_session_folder(
    command_line: Option<PathBuf>,
    env: Option<OsString>,
    settings: &Settings,
    default: PathBuf,
    check: impl Fn(&Path) -> Result<(), String>,
) -> SessionFolder {
    let asked = [
        (command_line, FolderSource::CommandLine),
        (env.map(PathBuf::from), FolderSource::Environment),
        (settings.session_folder.clone(), FolderSource::SettingsFile),
    ]
    .into_iter()
    .find_map(|(p, source)| p.filter(|p| !p.as_os_str().is_empty()).map(|p| (p, source)));
    let Some((path, source)) = asked else {
        return SessionFolder { path: default, source: FolderSource::Default, warning: None };
    };
    let path = std::path::absolute(&path).unwrap_or(path);
    match check(&path) {
        Ok(()) => SessionFolder { path, source, warning: None },
        Err(why) => {
            let mut warning = format!(
                "The session folder {} ({}) can't be used: {why}. Using the default, {}, instead.",
                path.display(),
                source.describe(),
                default.display()
            );
            if let Err(also) = check(&default) {
                warning.push_str(&format!(" That one can't be used either: {also}."));
            }
            log::warn!("{warning}");
            SessionFolder { path: default, source: FolderSource::Default, warning: Some(warning) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::check_folder;
    use std::path::PathBuf;

    fn unique_folder(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        std::env::temp_dir().join(format!("wavcraft-q371-{tag}-{}-{nanos}", std::process::id()))
    }

    #[cfg(unix)]
    #[test]
    fn q371_symlink_at_old_probe_name_keeps_its_target() -> Result<(), String> {
        let folder = unique_folder("symlink");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let victim = folder.join("recording.wav");
        std::fs::write(&victim, b"KEEP-ME-0123456789").map_err(|e| e.to_string())?;
        let probe = folder.join(format!(".wavcraft-write-test-{}", std::process::id()));
        std::os::unix::fs::symlink(&victim, &probe).map_err(|e| e.to_string())?;

        let meta = std::fs::symlink_metadata(&probe).map_err(|e| e.to_string())?;
        assert!(meta.file_type().is_symlink(), "FIXTURE CHECK: probe path is not a symlink");
        let target = std::fs::read_link(&probe).map_err(|e| e.to_string())?;
        assert_eq!(target, victim, "FIXTURE CHECK: symlink does not point to the victim");
        let before = std::fs::read(&victim).map_err(|e| e.to_string())?;
        assert_eq!(before, b"KEEP-ME-0123456789".to_vec(), "FIXTURE CHECK: victim does not hold the 18 bytes");

        assert_eq!(check_folder(&folder), Ok(()));
        let after = std::fs::read(&victim).map_err(|e| e.to_string())?;
        assert_eq!(after, b"KEEP-ME-0123456789".to_vec());
        let _ = std::fs::remove_dir_all(&folder);
        Ok(())
    }

    #[test]
    fn q371_regular_file_at_old_probe_name_is_not_overwritten() -> Result<(), String> {
        let folder = unique_folder("regular");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let file = folder.join(format!(".wavcraft-write-test-{}", std::process::id()));
        std::fs::write(&file, b"KEEP-ME-0123456789").map_err(|e| e.to_string())?;
        let before = std::fs::read(&file).map_err(|e| e.to_string())?;
        assert_eq!(before, b"KEEP-ME-0123456789".to_vec(), "FIXTURE CHECK: file does not hold the 18 bytes");

        assert_eq!(check_folder(&folder), Ok(()));
        let after = std::fs::read(&file).map_err(|e| e.to_string())?;
        assert_eq!(after, b"KEEP-ME-0123456789".to_vec());
        let _ = std::fs::remove_dir_all(&folder);
        Ok(())
    }

    #[test]
    fn q371_empty_folder_passes_and_leaves_no_probe() -> Result<(), String> {
        let folder = unique_folder("empty");
        assert_eq!(check_folder(&folder), Ok(()));
        let mut count = 0;
        for entry in std::fs::read_dir(&folder).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry.file_name().to_string_lossy().starts_with(".wavcraft-write-test-") {
                count += 1;
            }
        }
        assert_eq!(count, 0);
        let _ = std::fs::remove_dir_all(&folder);
        Ok(())
    }
}
