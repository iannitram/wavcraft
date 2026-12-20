use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::document::WavePeaks;

use super::codec::{decode, encode};
use super::key::{Key, Miss};
use super::{EXT, MAX_PEAK_FILE_BYTES};

/// The cached peaks for `key` in `dir`, if there are any for this version of the file with this
/// many channels and frames. A hit refreshes the entry's modification time, so eviction drops the
/// least recently used first. Cache files larger than [`MAX_PEAK_FILE_BYTES`] are rejected as
/// [`Miss::Corrupt`].
pub fn load(dir: &Path, key: &Key, channels: usize, frames: u64) -> Result<Vec<WavePeaks>, Miss> {
    let path = dir.join(key.file_name());
    let meta = match fs::metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(Miss::Absent),
        Err(_) => return Err(Miss::Corrupt),
    };
    if meta.len() > MAX_PEAK_FILE_BYTES {
        return Err(Miss::Corrupt);
    }
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(Miss::Absent),
        Err(_) => return Err(Miss::Corrupt),
    };
    let peaks = decode(&bytes, key, channels, frames)?;
    if let Ok(f) = File::options().write(true).open(&path) {
        let _ = f.set_modified(std::time::SystemTime::now());
    }
    Ok(peaks)
}

/// Write the peaks of `key`'s file into `dir` (made if missing), replacing any older entry for
/// the path, then evict down to `cap` bytes. Written to a temporary name and renamed, so a
/// reader never sees half a file. A failure is returned for the log; opening never depends on it.
pub fn store(dir: &Path, key: &Key, frames: u64, peaks: &[WavePeaks], cap: u64) -> std::io::Result<()> {
    let bytes = encode(key, frames, peaks).ok_or_else(|| std::io::Error::other("cannot encode the peaks"))?;
    fs::create_dir_all(dir)?;
    let name = key.file_name();
    let tmp = dir.join(format!("{name}.tmp{}", std::process::id()));
    fs::write(&tmp, &bytes)?;
    if let Err(e) = fs::rename(&tmp, dir.join(&name)) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    evict(dir, cap);
    Ok(())
}

/// Cache files in `dir` as `(path, bytes, modified)`, oldest first.
fn entries(dir: &Path) -> Vec<(PathBuf, u64, std::time::SystemTime)> {
    let mut v: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == EXT))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            m.is_file().then(|| (e.path(), m.len(), m.modified().unwrap_or(UNIX_EPOCH)))
        })
        .collect();
    v.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
    v
}

/// Delete the oldest cache files until the folder holds at most `cap` bytes. Returns how many
/// went.
pub fn evict(dir: &Path, cap: u64) -> usize {
    let list = entries(dir);
    let mut total: u64 = list.iter().map(|e| e.1).sum();
    let mut gone = 0;
    for (path, bytes, _) in list {
        if total <= cap {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total -= bytes;
            gone += 1;
        }
    }
    gone
}

/// `(files, bytes)` in `dir`.
pub fn info(dir: &Path) -> (usize, u64) {
    let list = entries(dir);
    (list.len(), list.iter().map(|e| e.1).sum())
}

/// Delete every cache file in `dir` (and stray temporary files). Returns how many went.
pub fn clear(dir: &Path) -> usize {
    let mut gone = 0;
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let ours = p.extension().is_some_and(|x| x == EXT) || p.file_name().is_some_and(|n| n.to_string_lossy().contains(&format!(".{EXT}.tmp")));
        if ours && fs::remove_file(&p).is_ok() {
            gone += 1;
        }
    }
    gone
}

/// The app's peak cache folder: `<system cache folder>/wavcraft/peaks`.
pub fn default_dir() -> PathBuf {
    dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("wavcraft").join("peaks")
}
