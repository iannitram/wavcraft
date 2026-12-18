use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::{EXT, HEADER_HASH_BYTES};

/// What identifies a source file's peaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub path: PathBuf,
    pub size: u64,
    /// Modification time as nanoseconds since the Unix epoch (0 when unknown).
    pub mtime_ns: u128,
    /// Hash ([`fnv1a`]) of the first [`HEADER_HASH_BYTES`] bytes.
    pub header_hash: u64,
}

impl Key {
    /// The key of the file at `path` as it is now (reads its first 64 KiB).
    pub fn of_file(path: &Path) -> std::io::Result<Key> {
        let meta = fs::metadata(path)?;
        let mtime_ns = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        let mut head = Vec::new();
        File::open(path)?.take(HEADER_HASH_BYTES as u64).read_to_end(&mut head)?;
        Ok(Key { path: path.to_path_buf(), size: meta.len(), mtime_ns, header_hash: fnv1a(&head) })
    }

    /// The cache file name for this source path (stable for the path, not for its contents).
    pub fn file_name(&self) -> String {
        format!("{:016x}.{EXT}", fnv1a(self.path.to_string_lossy().as_bytes()))
    }
}

/// Why a lookup gave no peaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Miss {
    /// No cache file for this path.
    Absent,
    /// A cache file made for another version of the source (size, time, header, shape).
    Stale,
    /// A cache file that is damaged or not ours.
    Corrupt,
}

impl Miss {
    pub fn word(self) -> &'static str {
        match self {
            Miss::Absent => "miss",
            Miss::Stale => "stale",
            Miss::Corrupt => "corrupt",
        }
    }
}

/// A fast 64-bit hash (FNV-style, eight bytes at a time): for the header hash, the checksum and
/// the file names. Not cryptographic; it only has to notice a changed or damaged file.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    const P: u64 = 0x0000_0100_0000_01b3;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut rest = bytes;
    while let Some((w, tail)) = rest.split_first_chunk::<8>() {
        h = (h ^ u64::from_le_bytes(*w)).wrapping_mul(P);
        h ^= h >> 29;
        rest = tail;
    }
    for b in rest {
        h = (h ^ u64::from(*b)).wrapping_mul(P);
    }
    (h ^ bytes.len() as u64).wrapping_mul(P)
}
