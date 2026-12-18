//! Chunked overview levels, incremental level building, and coarser-level reduction.

use std::sync::Arc;

/// Blocks of one level merged into a block of the next.
pub(super) const FANOUT: usize = 4;
/// Entries per chunk of an overview level (32 KB of `(f32, f32)`). A power of four, so a chunk of
/// a coarser level is made of exactly [`FANOUT`] whole chunks of the level below and the two line
/// up. Chunks are fixed-size and shared by `Arc`: an edit allocates only the chunks it changes,
/// and freed chunks of one size are reused by the allocator, which a whole-file `Vec` per step is not.
pub(super) const CHUNK: usize = 4096;
const _: () = assert!(CHUNK.is_multiple_of(FANOUT) && CHUNK.is_power_of_two());

pub(super) const EMPTY: (f32, f32) = (f32::INFINITY, f32::NEG_INFINITY);

pub(super) fn merge(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    (a.0.min(b.0), a.1.max(b.1))
}

pub(super) fn finish(acc: (f32, f32)) -> (f32, f32) {
    if acc.0 > acc.1 { (0.0, 0.0) } else { acc }
}

/// One level of an overview: its entries in chunks of [`CHUNK`] (only the last may be shorter).
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Level {
    pub(super) chunks: Vec<Arc<Vec<(f32, f32)>>>,
    pub(super) len: usize,
}

impl Level {
    pub(super) fn get(&self, i: usize) -> Option<(f32, f32)> {
        self.chunks.get(i / CHUNK)?.get(i % CHUNK).copied()
    }

    pub(super) fn from_flat(entries: &[(f32, f32)]) -> Level {
        Level { chunks: entries.chunks(CHUNK).map(|c| Arc::new(c.to_vec())).collect(), len: entries.len() }
    }

    pub(super) fn to_flat(&self) -> Vec<(f32, f32)> {
        self.chunks.iter().flat_map(|c| c.iter().copied()).collect()
    }

    pub(super) fn bytes(&self) -> usize {
        self.len * std::mem::size_of::<(f32, f32)>()
    }
}

/// Appends entries to a [`Level`], one chunk at a time. Runs of entries that are whole chunks of an
/// earlier level are shared by `Arc` instead of copied.
pub(super) struct LevelBuilder<'a> {
    chunks: Vec<Arc<Vec<(f32, f32)>>>,
    pending: Vec<(f32, f32)>,
    pub(super) len: usize,
    /// The earlier level that `reuse` takes from, and the run of its entries not yet appended.
    old: Option<&'a Level>,
    run: (usize, usize),
}

impl<'a> LevelBuilder<'a> {
    pub(super) fn new(old: Option<&'a Level>) -> Self {
        LevelBuilder { chunks: Vec::new(), pending: Vec::new(), len: 0, old, run: (0, 0) }
    }

    /// Append entry `index..index + count` of the earlier level. Runs that continue each other
    /// are appended together, so whole chunks inside them are shared. `false` if there is no
    /// such level or range.
    pub(super) fn reuse(&mut self, index: usize, count: usize) -> bool {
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

    pub(super) fn push(&mut self, value: (f32, f32)) {
        self.flush();
        self.room();
        self.pending.push(value);
        self.len += 1;
        if self.pending.len() == CHUNK {
            self.seal();
        }
    }

    fn room(&mut self) {
        if self.pending.capacity() < CHUNK {
            self.pending.reserve_exact(CHUNK - self.pending.len());
        }
    }

    fn seal(&mut self) {
        let full = std::mem::take(&mut self.pending);
        self.chunks.push(Arc::new(full));
    }

    pub(super) fn finish(mut self) -> Level {
        self.flush();
        if !self.pending.is_empty() {
            self.seal();
        }
        Level { chunks: self.chunks, len: self.len }
    }
}

/// The level above `prev`: entry `i` merges entries `4i..4i + 4` of `prev`. Chunk `j` of the new
/// level merges chunks `4j..4j + 4` of `prev`. When `old` (the previous `prev` and the previous
/// level above it) holds chunk `j` and the same chunks of `prev`, that chunk is shared instead.
pub(super) fn coarser(prev: &Level, old: Option<(&Level, &Level)>) -> Level {
    let len = prev.len.div_ceil(FANOUT);
    let mut chunks = Vec::with_capacity(len.div_ceil(CHUNK));
    for j in 0..len.div_ceil(CHUNK) {
        let entries = (len - j * CHUNK).min(CHUNK);
        let sources = j * FANOUT..(j * FANOUT + FANOUT).min(prev.chunks.len());
        let shared = old.and_then(|(old_prev, old_next)| {
            let same = sources.clone().all(|k| old_prev.chunks.get(k).is_some_and(|o| Arc::ptr_eq(o, &prev.chunks[k])));
            old_next.chunks.get(j).filter(|c| c.len() == entries && same)
        });
        if let Some(chunk) = shared {
            chunks.push(Arc::clone(chunk));
            continue;
        }
        let mut out = Vec::with_capacity(entries);
        for i in j * CHUNK..j * CHUNK + entries {
            let group = (i * FANOUT..((i + 1) * FANOUT).min(prev.len)).fold(EMPTY, |acc, k| merge(acc, prev.get(k).unwrap_or(EMPTY)));
            out.push(group);
        }
        chunks.push(Arc::new(out));
    }
    Level { chunks, len }
}
