//! Shared LRU block cache and memory budget helpers.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use super::{BYTES_PER_SAMPLE, BlockId, MAX_CACHE_BYTES, MIN_CACHE_BYTES, lock};

pub(super) type Samples = Arc<Vec<f32>>;

/// How many evicted buffers are kept for reuse (1 MiB of them).
pub(super) const SPARE_BUFFERS: usize = 4;

/// A block cache that one or more stores can share so their cached blocks stay within one
/// byte budget. `Clone` is cheap and shares the cache.
#[derive(Clone)]
pub struct BlockCache {
    inner: Arc<Mutex<Cache>>,
}

impl std::fmt::Debug for BlockCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlockCache").finish_non_exhaustive()
    }
}

impl PartialEq for BlockCache {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for BlockCache {}

impl Default for BlockCache {
    fn default() -> Self {
        Self::new(default_cache_bytes())
    }
}

impl BlockCache {
    /// A block cache with `budget_bytes` of capacity.
    pub fn new(budget_bytes: u64) -> BlockCache {
        BlockCache { inner: Arc::new(Mutex::new(Cache::new(budget_bytes))) }
    }

    pub(super) fn into_inner(self) -> Arc<Mutex<Cache>> {
        self.inner
    }

    pub fn stats(&self) -> CacheStats {
        lock(&self.inner).stats()
    }

    pub fn clear(&self) {
        lock(&self.inner).clear();
    }

    /// Change the budget (evicting the oldest blocks if the cache now holds more than `budget_bytes`).
    pub fn set_budget(&self, budget_bytes: u64) {
        lock(&self.inner).set_budget(budget_bytes);
    }
}

/// This machine's physical memory in bytes, when the system says.
pub fn physical_memory() -> Option<u64> {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    Some(sys.total_memory()).filter(|m| *m > 0)
}

/// The default cache budget: 1/16 of physical memory, at least 256 MB and at most 1 GB
/// (512 MB on an 8 GB machine). 256 MB when the memory size is unknown.
pub fn default_cache_bytes() -> u64 {
    physical_memory().map_or(MIN_CACHE_BYTES, |m| (m / 16).clamp(MIN_CACHE_BYTES, MAX_CACHE_BYTES))
}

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
pub(super) struct CacheKey {
    pub(super) store: u64,
    pub(super) block: BlockId,
}

/// An LRU of whole blocks with a byte budget.
pub(super) struct Cache {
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
    pub(super) spare: Vec<Vec<f32>>,
    /// Byte buffers integer blocks were read into, for the next integer miss to reuse.
    pub(super) spare_bytes: Vec<Vec<u8>>,
}

impl Cache {
    pub(super) fn new(budget: u64) -> Cache {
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

    pub(super) fn register_store(&mut self) -> u64 {
        self.next_store += 1;
        self.next_store
    }

    pub(super) fn set_budget(&mut self, budget: u64) {
        self.budget = budget;
        while self.bytes > self.budget {
            let Some((_, oldest)) = self.order.pop_first() else { break };
            self.remove_entry(oldest);
        }
    }

    pub(super) fn get(&mut self, id: CacheKey) -> Option<Samples> {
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

    pub(super) fn insert(&mut self, id: CacheKey, samples: Samples) {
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

    pub(super) fn remove(&mut self, id: CacheKey) {
        if let Some((_, stamp)) = self.map.get(&id) {
            let stamp = *stamp;
            self.order.remove(&stamp);
            self.remove_entry(id);
        }
    }

    pub(super) fn remove_store(&mut self, store: u64) {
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

    pub(super) fn clear(&mut self) {
        let next_store = self.next_store;
        *self = Cache::new(self.budget);
        self.next_store = next_store;
    }

    pub(super) fn stats(&self) -> CacheStats {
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
