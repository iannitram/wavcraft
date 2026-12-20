//! Byte-budgeted LRU block cache and statistics.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use crate::store::{BYTES_PER_SAMPLE, BlockId};

pub(in crate::store) type Samples = Arc<Vec<f32>>;

/// How many evicted buffers are kept for reuse (1 MiB of them).
pub(in crate::store) const SPARE_BUFFERS: usize = 4;

/// What the block cache holds and has held.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub budget_bytes: u64,
    pub blocks: usize,
    pub bytes: u64,
    /// The most it has held at once since it was made or last cleared.
    pub peak_blocks: usize,
    pub peak_bytes: u64,
    pub hits: u64,
    pub misses: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::store) struct CacheKey {
    pub(in crate::store) store: u64,
    pub(in crate::store) block: BlockId,
}

/// An LRU of whole blocks with a byte budget.
pub(in crate::store) struct Cache {
    budget: u64,
    bytes: u64,
    tick: u64,
    next_store: u64,
    map: HashMap<CacheKey, (Samples, u64)>,
    order: BTreeMap<u64, CacheKey>,
    peak_blocks: usize,
    peak_bytes: u64,
    hits: u64,
    misses: u64,
    /// Buffers of evicted blocks nobody else held, for the next miss to reuse.
    pub(in crate::store) spare: Vec<Vec<f32>>,
    /// Byte buffers integer blocks were read into, for the next integer miss to reuse.
    pub(in crate::store) spare_bytes: Vec<Vec<u8>>,
}

impl Cache {
    pub(in crate::store) fn new(budget: u64) -> Cache {
        Cache {
            budget,
            bytes: 0,
            tick: 0,
            next_store: 0,
            map: HashMap::new(),
            order: BTreeMap::new(),
            peak_blocks: 0,
            peak_bytes: 0,
            hits: 0,
            misses: 0,
            spare: Vec::new(),
            spare_bytes: Vec::new(),
        }
    }

    pub(in crate::store) fn register_store(&mut self) -> u64 {
        self.next_store += 1;
        self.next_store
    }

    pub(in crate::store) fn set_budget(&mut self, budget: u64) {
        self.budget = budget;
        while self.bytes > self.budget {
            let Some((_, oldest)) = self.order.pop_first() else { break };
            self.remove_entry(oldest);
        }
    }

    pub(in crate::store) fn get(&mut self, id: CacheKey) -> Option<Samples> {
        self.tick += 1;
        let tick = self.tick;
        match self.map.get_mut(&id) {
            Some((s, stamp)) => {
                self.order.remove(stamp);
                *stamp = tick;
                self.order.insert(tick, id);
                self.hits += 1;
                Some(s.clone())
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    pub(in crate::store) fn insert(&mut self, id: CacheKey, samples: Samples) {
        let size = samples.len() as u64 * BYTES_PER_SAMPLE;
        if size > self.budget || self.map.contains_key(&id) {
            return;
        }
        while self.bytes + size > self.budget {
            let Some((_, oldest)) = self.order.pop_first() else { break };
            self.remove_entry(oldest);
        }
        self.tick += 1;
        self.order.insert(self.tick, id);
        self.map.insert(id, (samples, self.tick));
        self.bytes += size;
        self.peak_blocks = self.peak_blocks.max(self.map.len());
        self.peak_bytes = self.peak_bytes.max(self.bytes);
    }

    pub(in crate::store) fn remove(&mut self, id: CacheKey) {
        if let Some((_, stamp)) = self.map.get(&id) {
            let stamp = *stamp;
            self.order.remove(&stamp);
            self.remove_entry(id);
        }
    }

    pub(in crate::store) fn remove_store(&mut self, store: u64) {
        let keys: Vec<(CacheKey, u64)> = self.map.iter().filter(|(k, _)| k.store == store).map(|(k, (_, stamp))| (*k, *stamp)).collect();
        for (key, stamp) in keys {
            self.order.remove(&stamp);
            self.remove_entry(key);
        }
    }

    fn remove_entry(&mut self, id: CacheKey) {
        if let Some((s, _)) = self.map.remove(&id) {
            self.bytes = self.bytes.saturating_sub(s.len() as u64 * BYTES_PER_SAMPLE);
            if self.spare.len() < SPARE_BUFFERS
                && let Ok(v) = Arc::try_unwrap(s)
            {
                self.spare.push(v);
            }
        }
    }

    pub(in crate::store) fn clear(&mut self) {
        let next_store = self.next_store;
        *self = Cache::new(self.budget);
        self.next_store = next_store;
    }

    pub(in crate::store) fn stats(&self) -> CacheStats {
        CacheStats {
            budget_bytes: self.budget,
            blocks: self.map.len(),
            bytes: self.bytes,
            peak_blocks: self.peak_blocks,
            peak_bytes: self.peak_bytes,
            hits: self.hits,
            misses: self.misses,
        }
    }
}
