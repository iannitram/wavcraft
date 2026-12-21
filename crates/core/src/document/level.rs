//! Chunked overview levels, incremental level building, and coarser-level reduction.

mod builder;

pub(super) use builder::LevelBuilder;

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

/// Combines two `(min, max)` overview pairs by taking the outer bounds.
pub(super) fn merge(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    (a.0.min(b.0), a.1.max(b.1))
}

/// Converts an empty accumulator into `(0.0, 0.0)`, leaving populated bounds unchanged.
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
    /// Returns the `(min, max)` entry at index `i`, if in bounds.
    pub(super) fn get(&self, i: usize) -> Option<(f32, f32)> {
        self.chunks.get(i / CHUNK)?.get(i % CHUNK).copied()
    }

    /// Constructs a chunked `Level` from a contiguous slice of `(min, max)` entries.
    pub(super) fn from_flat(entries: &[(f32, f32)]) -> Level {
        Level { chunks: entries.chunks(CHUNK).map(|c| Arc::new(c.to_vec())).collect(), len: entries.len() }
    }

    /// Flattens all chunks into a single `Vec<(f32, f32)>`.
    pub(super) fn to_flat(&self) -> Vec<(f32, f32)> {
        self.chunks.iter().flat_map(|c| c.iter().copied()).collect()
    }

    /// Returns the logical entry payload size in bytes.
    pub(super) fn bytes(&self) -> usize {
        self.len * std::mem::size_of::<(f32, f32)>()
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
