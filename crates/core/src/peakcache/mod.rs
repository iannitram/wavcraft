//! Peak files for a fast reopen (roadmap A075): the waveform overview of a file, kept in a small
//! cache file in the app's cache folder (never beside the user's audio) so reopening a long file
//! does not recompute it.
//!
//! One cache file per source path, named by a hash of the path. It holds the key it was made for
//! (source size, modification time, a hash of the file's first 64 KiB, the number of channels and
//! frames) and a checksum of its payload. A file whose key differs is [`Miss::Stale`]; one that
//! does not parse or fails its checksum is [`Miss::Corrupt`]; both are ignored and replaced by
//! the next [`store`]. [`evict`] keeps the folder under a size cap, oldest first.

mod codec;
mod key;
mod storage;
#[cfg(test)]
mod tests;

pub use key::{Key, Miss, fnv1a};
pub use storage::{clear, default_dir, evict, info, load, store};

/// Default cap for the cache folder: 256 MiB.
pub const DEFAULT_CAP_BYTES: u64 = 256 << 20;
/// Maximum size of a single peak cache file read into memory: 64 MiB.
pub const MAX_PEAK_FILE_BYTES: u64 = 64 << 20;
/// How much of the source's start is hashed.
pub const HEADER_HASH_BYTES: usize = 64 << 10;

const EXT: &str = "peaks";
