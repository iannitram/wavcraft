use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::codec::encode;
use super::{JOURNAL_FILE, JOURNAL_TMP, Snapshot};
use crate::store::{BlockHandle, BlockId, Store};

/// Write `snap` as the session's journal, durably: sync the store, write the new file beside the
/// old one, fsync it, rename it over, fsync the folder. Returns the journal's size in bytes. The
/// old journal stays whole until the rename.
pub fn write_journal(store: &Store, snap: &Snapshot) -> io::Result<u64> {
    let text = encode(snap, store.next_block_id()).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    store.sync()?;
    let dir = store.dir();
    let (tmp, dst) = (dir.join(JOURNAL_TMP), dir.join(JOURNAL_FILE));
    let mut opts = OpenOptions::new();
    // A leftover half-written file is removed, not reused: a new file gets the owner-only mode.
    let _ = std::fs::remove_file(&tmp);
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let mut f = opts.open(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, &dst)?;
    sync_dir(dir);
    Ok(text.len() as u64)
}

/// Make a folder's entries (a new or renamed file) durable. Where the system cannot, nothing.
fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// How far an [`Autosaver`] has got.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AutosaveStats {
    /// Snapshots handed to [`Autosaver::offer`].
    pub offered: u64,
    /// Snapshots dealt with: written, failed, or skipped because a newer one had come.
    pub handled: u64,
    /// Journals made durable.
    pub written: u64,
    /// Writes that failed (the previous journal stays).
    pub failed: u64,
}

impl AutosaveStats {
    /// Whether a snapshot is still waiting or being written.
    pub fn pending(&self) -> bool {
        self.handled < self.offered
    }
}

#[derive(Default)]
struct Shared {
    offered: AtomicU64,
    handled: AtomicU64,
    written: AtomicU64,
    failed: AtomicU64,
    last_error: Mutex<Option<String>>,
}

/// Writes journals on a worker thread: [`offer`](Autosaver::offer) is cheap and never blocks on
/// the disk; of snapshots that pile up only the newest is written. Dropping it waits for the
/// write in progress and stops the thread (so the store can then close).
pub struct Autosaver {
    tx: Option<Sender<Snapshot>>,
    thread: Option<JoinHandle<()>>,
    shared: Arc<Shared>,
}

impl Autosaver {
    /// A worker for `store`'s session folder.
    pub fn start(store: &Store) -> Autosaver {
        let (tx, rx) = channel::<Snapshot>();
        let shared = Arc::new(Shared::default());
        let (store, sh) = (store.clone(), shared.clone());
        let thread = std::thread::Builder::new().name("autosave".into()).spawn(move || worker(&store, &rx, &sh)).ok();
        Autosaver { tx: thread.as_ref().and(Some(tx)), thread, shared }
    }

    /// Hand over the history as it is now.
    pub fn offer(&self, snap: Snapshot) {
        if let Some(tx) = &self.tx {
            self.shared.offered.fetch_add(1, Ordering::SeqCst);
            if tx.send(snap).is_err() {
                self.shared.handled.fetch_add(1, Ordering::SeqCst);
            }
        }
    }

    pub fn stats(&self) -> AutosaveStats {
        let s = &self.shared;
        AutosaveStats {
            offered: s.offered.load(Ordering::SeqCst),
            handled: s.handled.load(Ordering::SeqCst),
            written: s.written.load(Ordering::SeqCst),
            failed: s.failed.load(Ordering::SeqCst),
        }
    }

    /// The last write error, if the last attempt failed.
    pub fn last_error(&self) -> Option<String> {
        self.shared.last_error.lock().ok().and_then(|e| e.clone())
    }

    /// Wait until nothing is pending, at most `timeout`. Whether it got there.
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        let t0 = Instant::now();
        while self.stats().pending() {
            if t0.elapsed() > timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        true
    }
}

impl Drop for Autosaver {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn worker(store: &Store, rx: &Receiver<Snapshot>, sh: &Shared) {
    // The blocks of the journal last made durable: held so the store keeps their packs.
    let mut pin: Vec<Arc<BlockHandle>> = Vec::new();
    while let Ok(mut snap) = rx.recv() {
        let mut taken = 1;
        while let Ok(newer) = rx.try_recv() {
            snap = newer;
            taken += 1;
        }
        match write_journal(store, &snap) {
            Ok(_) => {
                pin = pinned(&snap);
                sh.written.fetch_add(1, Ordering::SeqCst);
                if let Ok(mut e) = sh.last_error.lock() {
                    *e = None;
                }
            }
            Err(e) => {
                sh.failed.fetch_add(1, Ordering::SeqCst);
                log::warn!(target: "wavcraft", "autosave: could not write the journal in {}: {e}", store.dir().display());
                if let Ok(mut le) = sh.last_error.lock() {
                    *le = Some(e.to_string());
                }
            }
        }
        drop(snap);
        sh.handled.fetch_add(taken, Ordering::SeqCst);
    }
    drop(pin);
}

fn pinned(snap: &Snapshot) -> Vec<Arc<BlockHandle>> {
    let mut seen: HashMap<BlockId, Arc<BlockHandle>> = HashMap::new();
    for (_, st) in &snap.steps {
        for ch in st.channels() {
            for p in ch.pieces() {
                if !p.block().is_zero() {
                    seen.entry(p.block().id()).or_insert_with(|| p.block().clone());
                }
            }
        }
    }
    seen.into_values().collect()
}
