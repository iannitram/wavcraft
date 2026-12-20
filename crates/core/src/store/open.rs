//! Store creation, session allocation, and crash-recovery adoption.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[cfg(test)]
use super::CREATE_HOOK;
use super::cache::{BlockCache, Cache};
use super::session::{lock_text, session_id};
use super::{
    BLOCK_FRAMES, BYTES_PER_SAMPLE, BlockHandle, BlockRef, HELD_FILE, Inner, LOCK_FILE, Pack, Store, StoreOptions, Writer, default_sessions_root,
    lock,
};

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
}
