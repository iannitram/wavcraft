//! Background worker loop and block-handle pinning for [`super::Autosaver`].

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use super::super::Snapshot;
use super::write_journal;
use crate::store::{BlockHandle, BlockId, Store};

#[derive(Default)]
pub(super) struct Shared {
    pub(super) offered: AtomicU64,
    pub(super) handled: AtomicU64,
    pub(super) written: AtomicU64,
    pub(super) failed: AtomicU64,
    pub(super) last_error: Mutex<Option<String>>,
}

/// Drain queued snapshots, coalesce to the newest pending snapshot, write its journal, and pin blocks.
pub(super) fn worker(store: &Store, rx: &Receiver<Snapshot>, sh: &Shared) {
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

/// Collect unique non-zero block handles referenced across every undo step in `snap`.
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
