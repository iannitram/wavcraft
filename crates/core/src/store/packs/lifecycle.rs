//! Pack file lifecycle: rollover, sealing, deletion, and block release.

use std::fs::OpenOptions;
use std::io::{self, BufWriter, Write};
use std::sync::atomic::Ordering;

use crate::store::cache::CacheKey;
use crate::store::{BlockRef, Pack, Store, Writer, lock};

impl Store {
    /// Seal the pack being written and start the next one.
    pub(super) fn roll_over(&self, w: &mut Writer) -> io::Result<()> {
        if let Some(mut out) = w.out.take() {
            // Flush errors are reported, but the pack is sealed either way.
            let flushed = out.flush().and_then(|()| out.get_ref().sync_data());
            w.flushed = w.len;
            drop(out);
            self.seal(w.pack);
            flushed?;
        } else if w.pack != 0 {
            self.seal(w.pack);
        }
        let next = w.pack + 1;
        let file = OpenOptions::new().write(true).create_new(true).open(self.pack_path(next))?;
        lock(&self.inner.packs).insert(next, Pack { live: 0, sealed: false, len: 0, file: None });
        w.pack = next;
        w.out = Some(BufWriter::with_capacity(1 << 20, file));
        w.len = 0;
        w.flushed = 0;
        self.inner.writing_pack.store(next, Ordering::SeqCst);
        Ok(())
    }

    /// Mark `pack` as no longer written; delete it now if nothing in it is live.
    fn seal(&self, pack: u32) {
        let dead = {
            let mut packs = lock(&self.inner.packs);
            match packs.get_mut(&pack) {
                Some(p) if p.live == 0 => packs.remove(&pack),
                Some(p) => {
                    p.sealed = true;
                    None
                }
                None => None,
            }
        };
        if let Some(p) = dead {
            drop(p.file);
            self.delete_pack(pack);
        }
    }

    fn delete_pack(&self, pack: u32) {
        // A kept store acts as a run that ended abruptly: it deletes nothing.
        if self.inner.frozen.load(Ordering::SeqCst) || self.inner.keep.load(Ordering::Relaxed) {
            return;
        }
        if let Err(e) = std::fs::remove_file(self.pack_path(pack)) {
            log::warn!("could not delete {}: {e}", self.pack_path(pack).display());
        }
    }

    /// A block's handle dropped.
    pub(in crate::store) fn release(&self, block: &BlockRef) {
        let inner = &self.inner;
        inner.live_bytes.fetch_sub(block.disk_bytes(), Ordering::Relaxed);
        lock(&inner.cache).remove(CacheKey { store: inner.store_id, block: block.id });
        let dead = {
            let mut packs = lock(&inner.packs);
            match packs.get_mut(&block.pack) {
                Some(p) => {
                    p.live = p.live.saturating_sub(1);
                    if p.live == 0 && p.sealed { packs.remove(&block.pack) } else { None }
                }
                None => None,
            }
        };
        if let Some(p) = dead {
            drop(p.file);
            self.delete_pack(block.pack);
        }
    }
}
