//! Shared store state, pack/writer records, drop cleanup, and poisoned-mutex helper.

use std::collections::HashMap;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use super::cache::Cache;

pub(super) struct Inner {
    pub(super) dir: PathBuf,
    /// [`super::HELD_FILE`], locked while the store lives.
    pub(super) held: Mutex<Option<File>>,
    pub(super) keep: AtomicBool,
    pub(super) pack_bytes: u64,
    pub(super) next_id: AtomicU64,
    /// The pack being written, readable without the writer's lock.
    pub(super) writing_pack: AtomicU32,
    pub(super) writer: Mutex<Writer>,
    pub(super) packs: Mutex<HashMap<u32, Pack>>,
    pub(super) store_id: u64,
    pub(super) cache: Arc<Mutex<Cache>>,
    pub(super) live_bytes: AtomicU64,
    pub(super) max_bytes: Option<u64>,
    /// Bytes appended since the store was made (never goes down).
    pub(super) written: AtomicU64,
    /// An adopted session until its recovery is complete: no pack file is deleted and the folder
    /// is kept if the store is dropped (a failed recovery must leave every file as it found it).
    pub(super) frozen: AtomicBool,
}

pub(super) struct Writer {
    /// The pack being written (0 before the first append).
    pub(super) pack: u32,
    pub(super) out: Option<BufWriter<File>>,
    /// Bytes in the pack, buffered ones included.
    pub(super) len: u64,
    /// Bytes of the pack that have reached the OS.
    pub(super) flushed: u64,
}

pub(super) struct Pack {
    pub(super) live: u64,
    pub(super) sealed: bool,
    pub(super) len: u64,
    /// Opened on the first read.
    pub(super) file: Option<Arc<File>>,
}

impl Drop for Inner {
    /// Close handles, deregister from the cache, and delete the session folder unless kept or frozen.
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
pub(super) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
