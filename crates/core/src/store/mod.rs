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
mod packs;
mod session;
#[cfg(test)]
mod tests;

pub use block::{BlockHandle, BlockId, BlockRef};
pub use cache::{BlockCache, CacheStats, default_cache_bytes, physical_memory};
pub use encoding::{Encoding, I24_MAX, I24_MIN, f32_to_i16_exact, f32_to_i24_exact, i16_to_f32, i24_to_f32};
pub(crate) use session::stale_candidates;
pub use session::{StaleSession, default_sessions_root, has_journal, machine_id, stale_sessions, sweep_stale_sessions, this_host};

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use cache::Cache;
use session::{lock_text, session_id};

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
type CreateHook = Mutex<Option<Box<dyn Fn(&Path) + Send>>>;

#[cfg(test)]
static CREATE_HOOK: CreateHook = Mutex::new(None);

/// How a store is set up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreOptions {
    /// Roll over to a new pack before a pack passes this many bytes (tests set it small).
    pub pack_bytes: u64,
    /// The block cache's budget in bytes.
    pub cache_bytes: u64,
    /// Leave the session folder on disk when the store is dropped.
    pub keep: bool,
    /// Refuse an append that would take the bytes written past this, with the error a full
    /// disk gives (`StorageFull`). `None`: no limit but the disk. Tests use it to act out a disk
    /// filling up.
    pub max_bytes: Option<u64>,
    /// Shared block cache across multiple stores. `None` gives this store its own cache of
    /// `cache_bytes`.
    pub cache: Option<BlockCache>,
}

impl Default for StoreOptions {
    fn default() -> Self {
        StoreOptions { pack_bytes: DEFAULT_PACK_BYTES, cache_bytes: default_cache_bytes(), keep: false, max_bytes: None, cache: None }
    }
}

/// The shared store. `Clone` is cheap and shares it.
#[derive(Clone)]
pub struct Store {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").field("dir", &self.inner.dir).finish_non_exhaustive()
    }
}

struct Inner {
    dir: PathBuf,
    /// [`HELD_FILE`], locked while the store lives.
    held: Mutex<Option<File>>,
    keep: AtomicBool,
    pack_bytes: u64,
    next_id: AtomicU64,
    /// The pack being written, readable without the writer's lock.
    writing_pack: AtomicU32,
    writer: Mutex<Writer>,
    packs: Mutex<HashMap<u32, Pack>>,
    store_id: u64,
    cache: Arc<Mutex<Cache>>,
    live_bytes: AtomicU64,
    max_bytes: Option<u64>,
    /// Bytes appended since the store was made (never goes down).
    written: AtomicU64,
    /// An adopted session until its recovery is complete: no pack file is deleted and the folder
    /// is kept if the store is dropped (a failed recovery must leave every file as it found it).
    frozen: AtomicBool,
}

struct Writer {
    /// The pack being written (0 before the first append).
    pack: u32,
    out: Option<BufWriter<File>>,
    /// Bytes in the pack, buffered ones included.
    len: u64,
    /// Bytes of the pack that have reached the OS.
    flushed: u64,
}

struct Pack {
    live: u64,
    sealed: bool,
    len: u64,
    /// Opened on the first read.
    file: Option<Arc<File>>,
}

impl Store {
    /// A store in `dir` (made if missing) with the default options.
    pub fn create(dir: &Path) -> io::Result<Store> {
        Store::create_with(dir, StoreOptions::default())
    }

    /// A store in `dir` (made if missing). Fails if `dir` already holds a lock file: another
    /// store is using it, or one ended without cleaning up.
    ///
    /// The order inside matters: [`HELD_FILE`] is created and locked before [`LOCK_FILE`] is
    /// written. [`stale_sessions`] skips folders without a readable lock file, so creating and
    /// locking `HELD_FILE` first ensures a concurrent sweep never mistakes a session mid-creation
    /// for a stale one.
    pub fn create_with(dir: &Path, opts: StoreOptions) -> io::Result<Store> {
        std::fs::create_dir_all(dir)?;
        // Held for the store's whole life; the system releases it when the program ends.
        let held = OpenOptions::new().read(true).write(true).create_new(true).open(dir.join(HELD_FILE))?;
        #[cfg(test)]
        if let Some(hook) = lock(&CREATE_HOOK).as_ref() {
            hook(dir);
        }
        held.try_lock().map_err(|e| io::Error::other(format!("could not lock the session: {e}")))?;
        let mut lock_file = OpenOptions::new().write(true).create_new(true).open(dir.join(LOCK_FILE))?;
        lock_file.write_all(lock_text().as_bytes())?;
        let cache = opts.cache.map_or_else(|| Arc::new(Mutex::new(Cache::new(opts.cache_bytes))), BlockCache::into_inner);
        let store_id = lock(&cache).register_store();
        Ok(Store {
            inner: Arc::new(Inner {
                dir: dir.to_path_buf(),
                held: Mutex::new(Some(held)),
                keep: AtomicBool::new(opts.keep),
                pack_bytes: opts.pack_bytes.max(BLOCK_FRAMES as u64 * BYTES_PER_SAMPLE),
                next_id: AtomicU64::new(1),
                writing_pack: AtomicU32::new(0),
                writer: Mutex::new(Writer { pack: 0, out: None, len: 0, flushed: 0 }),
                packs: Mutex::new(HashMap::new()),
                store_id,
                cache,
                live_bytes: AtomicU64::new(0),
                max_bytes: opts.max_bytes,
                written: AtomicU64::new(0),
                frozen: AtomicBool::new(false),
            }),
        })
    }

    /// Take over the session folder `dir` that a run left behind (recovery, see `autosave`).
    /// `held` is its [`HELD_FILE`], already locked by the caller (so no running program has it).
    /// The lock file is replaced (write-new-then-rename) by one naming this run, the pack files
    /// found are adopted as sealed packs with no live blocks, and new blocks go to a pack after
    /// the last one, so nothing a journal points at is ever overwritten. The store is **frozen**
    /// (deletes nothing, keeps the folder) until [`Store::thaw`]; block ids continue from `next_id`.
    pub(crate) fn adopt(dir: &Path, held: File, opts: StoreOptions, next_id: u64) -> io::Result<Store> {
        let tmp = dir.join("session.lock.tmp");
        std::fs::write(&tmp, lock_text())?;
        std::fs::rename(&tmp, dir.join(LOCK_FILE))?;
        let mut packs = HashMap::new();
        for e in std::fs::read_dir(dir)?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let number = name.strip_prefix("pack-").and_then(|n| n.strip_suffix(".f32")).and_then(|n| n.parse::<u32>().ok());
            if let Some(n) = number.filter(|n| *n > 0) {
                let len = e.metadata()?.len();
                packs.insert(n, Pack { live: 0, sealed: true, len, file: None });
            }
        }
        let last = packs.keys().copied().max().unwrap_or(0);
        let cache = opts.cache.map_or_else(|| Arc::new(Mutex::new(Cache::new(opts.cache_bytes))), BlockCache::into_inner);
        let store_id = lock(&cache).register_store();
        Ok(Store {
            inner: Arc::new(Inner {
                dir: dir.to_path_buf(),
                held: Mutex::new(Some(held)),
                keep: AtomicBool::new(opts.keep),
                pack_bytes: opts.pack_bytes.max(BLOCK_FRAMES as u64 * BYTES_PER_SAMPLE),
                next_id: AtomicU64::new(next_id.max(1)),
                writing_pack: AtomicU32::new(0),
                writer: Mutex::new(Writer { pack: last, out: None, len: 0, flushed: 0 }),
                packs: Mutex::new(packs),
                store_id,
                cache,
                live_bytes: AtomicU64::new(0),
                max_bytes: opts.max_bytes,
                written: AtomicU64::new(0),
                frozen: AtomicBool::new(true),
            }),
        })
    }

    /// A handle to a block of an adopted session, checked against the pack file it points into.
    pub(crate) fn adopt_block(&self, block: BlockRef) -> io::Result<Arc<BlockHandle>> {
        let bad = |why: &str| io::Error::new(io::ErrorKind::InvalidData, format!("block {} {why}", block.id.0));
        if block.is_zero() || block.frames == 0 || block.frames as usize > BLOCK_FRAMES {
            return Err(bad("has an impossible size"));
        }
        if block.id.0 >= self.inner.next_id.load(Ordering::Relaxed) {
            return Err(bad("is newer than the journal says the store ever made"));
        }
        let mut packs = lock(&self.inner.packs);
        let p = packs.get_mut(&block.pack).ok_or_else(|| bad(&format!("is in pack {}, which is gone", block.pack)))?;
        if block.byte_offset.checked_add(block.disk_bytes()).is_none_or(|end| end > p.len) {
            return Err(bad(&format!("runs past the end of pack {}", block.pack)));
        }
        p.live += 1;
        drop(packs);
        self.inner.live_bytes.fetch_add(block.disk_bytes(), Ordering::Relaxed);
        Ok(BlockHandle::new(block, self.clone()))
    }

    /// End the frozen state of an adopted store: it now deletes packs that empty, and removes its
    /// folder when dropped, like any store.
    pub(crate) fn thaw(&self) {
        self.inner.frozen.store(false, Ordering::SeqCst);
    }

    /// The id the next block will get (the journal records it).
    pub fn next_block_id(&self) -> u64 {
        self.inner.next_id.load(Ordering::Relaxed)
    }

    /// A store in a new session folder with a random name under `root` (the local app data
    /// folder's `wavcraft/sessions` when `None`).
    pub fn create_session(root: Option<&Path>, opts: StoreOptions) -> io::Result<Store> {
        let root = root.map_or_else(default_sessions_root, Path::to_path_buf);
        std::fs::create_dir_all(&root)?;
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        for _ in 0..100 {
            let id = session_id(COUNTER.fetch_add(1, Ordering::Relaxed));
            let dir = root.join(id);
            match std::fs::create_dir(&dir) {
                Ok(()) => return Store::create_with(&dir, opts),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other("could not find a free session folder name"))
    }

    /// Whether `other` is a handle to this same store.
    pub fn same_store(&self, other: &Store) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    /// The session folder.
    pub fn dir(&self) -> &Path {
        &self.inner.dir
    }

    /// Keep the session folder (and its lock file, as a crash would leave it) when the store is
    /// dropped, or not.
    pub fn set_keep(&self, keep: bool) {
        self.inner.keep.store(keep, Ordering::Relaxed);
    }

    /// The zero block's handle (shared; it counts against no pack).
    pub fn zero() -> Arc<BlockHandle> {
        block::zero_handle()
    }

    /// The file a pack lives in.
    pub fn pack_path(&self, pack: u32) -> PathBuf {
        self.inner.dir.join(format!("pack-{pack:04}.f32"))
    }

    /// Bytes in pack files on disk now (live and dead blocks, buffered writes included).
    pub fn bytes_on_disk(&self) -> u64 {
        lock(&self.inner.packs).values().map(|p| p.len).sum()
    }

    /// Bytes of the blocks that are live (some handle holds them).
    pub fn bytes_live(&self) -> u64 {
        self.inner.live_bytes.load(Ordering::Relaxed)
    }

    /// The packs that exist now, in order.
    pub fn packs(&self) -> Vec<u32> {
        let mut p: Vec<u32> = lock(&self.inner.packs).keys().copied().collect();
        p.sort_unstable();
        p
    }

    pub fn cache_stats(&self) -> CacheStats {
        lock(&self.inner.cache).stats()
    }

    /// Empty the block cache and reset its counters (for cold-read tests and measurements).
    pub fn clear_cache(&self) {
        lock(&self.inner.cache).clear();
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        lock(&self.cache).remove_store(self.store_id);
        // Close every file before the folder goes (Windows will not remove open files).
        if let Ok(w) = self.writer.get_mut() {
            w.out = None;
        }
        if let Ok(p) = self.packs.get_mut() {
            p.clear();
        }
        if let Ok(h) = self.held.get_mut() {
            *h = None;
        }
        if !self.keep.load(Ordering::Relaxed)
            && !self.frozen.load(Ordering::SeqCst)
            && let Err(e) = std::fs::remove_dir_all(&self.dir)
        {
            log::warn!("could not remove the session folder {}: {e}", self.dir.display());
        }
    }
}

/// Lock a mutex, carrying on if another thread panicked while holding it (the data stays
/// consistent: every critical section here is a few plain assignments).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
