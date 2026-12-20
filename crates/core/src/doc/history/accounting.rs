//! Block reference counting, disk-cap eviction, and cursor movement helpers for [`History`].

use std::collections::HashMap;
use std::sync::Arc;

use super::History;
use crate::doc::DocState;
use crate::store::BlockId;

/// The distinct blocks of a state with their sizes, the zero block left out.
fn blocks(state: &DocState) -> HashMap<BlockId, u64> {
    let mut seen = HashMap::new();
    for ch in state.channels() {
        for p in ch.pieces() {
            let b = p.block().block();
            if !b.is_zero() {
                seen.insert(b.id, b.disk_bytes());
            }
        }
    }
    seen
}

impl History {
    /// Drop oldest steps while held bytes exceed the configured disk cap, keeping the cursor step.
    pub(super) fn evict_over_cap(&mut self) -> usize {
        let mut dropped = 0;
        while self.held_bytes() > self.cap_disk_bytes && self.cursor > 0 {
            let step = self.steps.remove(0);
            self.remove_counts(&step.state);
            drop(step);
            self.cursor -= 1;
            dropped += 1;
        }
        self.dropped += dropped;
        dropped
    }

    /// Increment reference counts for all non-zero blocks referenced by `state`.
    pub(super) fn add_counts(&mut self, state: &DocState) -> u64 {
        let mut made = 0;
        for (id, bytes) in blocks(state) {
            let e = self.counts.entry(id).or_insert((0, bytes));
            if e.0 == 0 {
                self.held_bytes += bytes;
                made += bytes;
            }
            e.0 += 1;
        }
        made
    }

    /// Decrement reference counts for all non-zero blocks referenced by `state`.
    pub(super) fn remove_counts(&mut self, state: &DocState) {
        for id in blocks(state).into_keys() {
            if let Some(e) = self.counts.get_mut(&id) {
                e.0 -= 1;
                if e.0 == 0 {
                    self.held_bytes -= e.1;
                    self.counts.remove(&id);
                }
            }
        }
    }

    /// Move the history cursor to `index` and refresh `current_bytes` if it changed.
    pub(super) fn move_to(&mut self, index: usize) -> Option<Arc<DocState>> {
        if index >= self.steps.len() {
            return None;
        }
        if index != self.cursor {
            self.cursor = index;
            self.current_bytes = self.current().disk_bytes_referenced();
        }
        Some(self.current().clone())
    }
}
