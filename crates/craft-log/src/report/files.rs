//! Log-file discovery and metadata helpers.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The most recently modified file in `dir` whose name `wanted` accepts.
pub fn newest_file(dir: &Path, wanted: &dyn Fn(&str) -> bool) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(wanted) && e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p)
}

/// The last line of the file at `path` that contains `needle`, looking at its last `max_bytes`.
/// Only a regular file is read: opening a FIFO waits for a writer (see [`crate::cli::open_append`]).
pub fn last_line_with(path: &Path, needle: &str, max_bytes: u64) -> Option<String> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    crate::cli::nonblocking(&mut options);
    let mut f = options.open(path).ok()?;
    let meta = f.metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    let len = meta.len();
    f.seek(SeekFrom::Start(len.saturating_sub(max_bytes))).ok()?;
    let mut bytes = Vec::new();
    f.take(max_bytes).read_to_end(&mut bytes).ok()?;
    String::from_utf8_lossy(&bytes).lines().rev().find(|l| l.contains(needle)).map(str::to_owned)
}

/// When `path` was created, where the file system records it (a rename keeps it).
pub fn created(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.created().ok()
}

/// When `path` was last modified.
pub fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}
