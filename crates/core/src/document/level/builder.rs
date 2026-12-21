//! Incremental chunk-sharing builder for [`super::Level`].

use std::sync::Arc;

use super::{CHUNK, Level};

/// Appends entries to a [`Level`], one chunk at a time. Runs of entries that are whole chunks of an
/// earlier level are shared by `Arc` instead of copied.
pub(in crate::document) struct LevelBuilder<'a> {
    chunks: Vec<Arc<Vec<(f32, f32)>>>,
    pending: Vec<(f32, f32)>,
    pub(in crate::document) len: usize,
    /// The earlier level that `reuse` takes from, and the run of its entries not yet appended.
    old: Option<&'a Level>,
    run: (usize, usize),
}

impl<'a> LevelBuilder<'a> {
    /// Creates an empty builder, optionally reusing unchanged chunks from `old`.
    pub(in crate::document) fn new(old: Option<&'a Level>) -> Self {
        LevelBuilder { chunks: Vec::new(), pending: Vec::new(), len: 0, old, run: (0, 0) }
    }

    /// Append entry `index..index + count` of the earlier level. Runs that continue each other
    /// are appended together, so whole chunks inside them are shared. `false` if there is no
    /// such level or range.
    pub(in crate::document) fn reuse(&mut self, index: usize, count: usize) -> bool {
        let Some(old) = self.old else { return false };
        if index.checked_add(count).is_none_or(|end| end > old.len) {
            return false;
        }
        if self.run.1 > 0 && self.run.0 + self.run.1 == index {
            self.run.1 += count;
        } else {
            self.flush();
            self.run = (index, count);
        }
        // Counted now, though the entries are appended by the next flush: `len` is the length so far.
        self.len += count;
        true
    }

    /// Appends any deferred reused run, sharing whole aligned chunks without copying.
    fn flush(&mut self) {
        let (start, count) = std::mem::take(&mut self.run);
        let Some(old) = self.old else { return };
        let (mut at, end) = (start, start + count);
        while at < end {
            let (chunk, off) = (at / CHUNK, at % CHUNK);
            if self.pending.is_empty() && off == 0 && end - at >= CHUNK {
                // Whole chunks of the earlier level: the same chunks, with no copy.
                if let Some(shared) = old.chunks.get(chunk) {
                    self.chunks.push(Arc::clone(shared));
                    at += CHUNK;
                    continue;
                }
                break;
            }
            let Some(source) = old.chunks.get(chunk) else { break };
            let n = (end - at).min(source.len() - off).min(CHUNK - self.pending.len());
            self.room();
            self.pending.extend_from_slice(&source[off..off + n]);
            at += n;
            if self.pending.len() == CHUNK {
                self.seal();
            }
        }
    }

    /// Appends a single new `(min, max)` entry, sealing a chunk when it fills.
    pub(in crate::document) fn push(&mut self, value: (f32, f32)) {
        self.flush();
        self.room();
        self.pending.push(value);
        self.len += 1;
        if self.pending.len() == CHUNK {
            self.seal();
        }
    }

    /// Ensures the pending buffer has capacity for a full [`CHUNK`].
    fn room(&mut self) {
        if self.pending.capacity() < CHUNK {
            self.pending.reserve_exact(CHUNK - self.pending.len());
        }
    }

    /// Moves the pending buffer into an `Arc`-wrapped chunk.
    fn seal(&mut self) {
        let full = std::mem::take(&mut self.pending);
        self.chunks.push(Arc::new(full));
    }

    /// Flushes any pending entries and returns the completed [`Level`].
    pub(in crate::document) fn finish(mut self) -> Level {
        self.flush();
        if !self.pending.is_empty() {
            self.seal();
        }
        Level { chunks: self.chunks, len: self.len }
    }
}
