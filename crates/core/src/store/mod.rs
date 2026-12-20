//! The on-disk sample store: where every sample of an open document lives.
//!
//! Samples are written once into append-only **pack files** (`pack-0001.f32`, `pack-0002.f32`,
//! …) in a **session folder**. Each block records its [`Encoding`]: little-endian `f32`, or the
//! 16- or 24-bit integers a 16- or 24-bit source holds (half or three quarters the bytes). A read
//! converts integers to `f32` exactly as open converts them, so the cache and every reader see
//! `f32` whatever is on disk. A **block** is a run of up to
//! [`BLOCK_FRAMES`] samples of one channel, at a fixed place in one pack, and it never changes
//! after [`Store::append`] returns. RAM holds only a **block cache** with a byte budget: a read
//! that misses it reads the whole block with one positioned read (no `mmap`; the workspace forbids
//! `unsafe`).
//!
//! Blocks are handed out as [`Arc<BlockHandle>`]. While a handle lives its block is **live**, and
//! each pack counts its live blocks. When a pack that is no longer being written (a *sealed*
//! pack) has no live blocks left, its file is deleted. Dropping the last handle and the last
//! [`Store`] removes the session folder, unless [`Store::set_keep`] asked to keep it.
//!
//! The **zero block** ([`BlockRef::ZERO`], [`Store::zero`]) is never on disk: a read of it fills
//! zeros, and it is as long as any piece needs (up to `u32::MAX` frames per piece).
//!
//! A `Store` is a cheap handle (`Clone` shares it) and is `Send + Sync`: any number of threads
//! may read while one appends.

mod block;
mod cache;
mod encoding;
mod inner;
mod open;
mod options;
mod packs;
mod query;
mod session;
#[cfg(test)]
mod tests;

pub use block::{BlockHandle, BlockId, BlockRef};
pub use cache::{BlockCache, CacheStats, default_cache_bytes, physical_memory};
pub use encoding::{Encoding, I24_MAX, I24_MIN, f32_to_i16_exact, f32_to_i24_exact, i16_to_f32, i24_to_f32};
pub use options::StoreOptions;
pub(crate) use session::stale_candidates;
pub use session::{StaleSession, default_sessions_root, has_journal, machine_id, stale_sessions, sweep_stale_sessions, this_host};

use inner::{Inner, Pack, Writer, lock};
#[cfg(test)]
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(test)]
use std::sync::Mutex;
#[cfg(test)]
use std::sync::atomic::{AtomicU64, Ordering};

/// The most frames one block holds (256 KiB of `f32`).
pub const BLOCK_FRAMES: usize = 65_536;
/// Packs roll over to a new file once they would pass this size.
pub const DEFAULT_PACK_BYTES: u64 = 1 << 30;
/// The smallest and largest default cache budgets.
pub const MIN_CACHE_BYTES: u64 = 256 << 20;
pub const MAX_CACHE_BYTES: u64 = 1 << 30;
/// The lock file inside a session folder that is in use: who made it (`pid=`, `host=`,
/// `machine=`, `app=`), plain text anyone can read.
pub const LOCK_FILE: &str = "session.lock";

/// The file a running store keeps open with an operating-system lock for its whole life (Codex
/// review CX-W3, 2026-10-19). The system drops the lock when the program ends, however it ends,
/// so a session whose `session.held` can be locked has no program left. Kept apart from
/// [`LOCK_FILE`] because on Windows a locked file cannot be read by others.
pub const HELD_FILE: &str = "session.held";

/// Bytes of one cached (`f32`) sample.
const BYTES_PER_SAMPLE: u64 = 4;

#[cfg(test)]
type CreateHook = Mutex<Option<Box<dyn Fn(&std::path::Path) + Send>>>;

#[cfg(test)]
static CREATE_HOOK: CreateHook = Mutex::new(None);

/// The shared store. `Clone` is cheap and shares it.
#[derive(Clone)]
pub struct Store {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Store {
    /// Format a non-exhaustive debug view showing the store directory.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").field("dir", &self.inner.dir).finish_non_exhaustive()
    }
}
