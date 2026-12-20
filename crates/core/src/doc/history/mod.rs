//! Undo history (task 04): a list of document states with a cursor.
//!
//! Undo is keeping the old [`DocState`]: each step holds an `Arc` of its state, and undo, redo and
//! [`History::go_to`] only move the cursor. The states share blocks, so a step costs RAM only for
//! its piece lists; its **disk** cost is the blocks no other kept state uses.
//!
//! **Disk cap.** The bytes the history holds beyond the current state are the distinct blocks
//! (the zero block aside) that kept steps use and the current state doesn't. When a push takes
//! that over the cap, the oldest steps are dropped until it fits, never the current one, and
//! [`History::push`] says how many went. Dropping a step releases its blocks, and the store
//! deletes packs that empty. To keep a push cheap with hundreds of steps behind it, the history
//! counts, per block, how many kept steps use it, and the total of every block counted: the bytes
//! held beyond the current state are that total less the current state's own bytes.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use super::DocState;
use super::edit::Change;
use crate::markers::Shift;
use crate::space::{FreeSpaceFn, free_space};
use crate::store::BlockId;

mod ops;
mod squash;
mod types;

pub use types::{Anchor, FREE_RESERVE, MAX_DEFAULT_CAP, NoSpace, OPEN, Step, StepId};

/// The undo history of one open document.
pub struct History {
    steps: Vec<Step>,
    cursor: usize,
    next_id: u64,
    cap_disk_bytes: u64,
    /// Per block: how many kept steps use it, and its size.
    counts: HashMap<BlockId, (u32, u64)>,
    /// Bytes of every distinct block a kept step uses.
    held_bytes: u64,
    /// Bytes of the current state's distinct blocks.
    current_bytes: u64,
    /// Steps dropped by the cap since the history began.
    dropped: usize,
    free_space: FreeSpaceFn,
}

impl fmt::Debug for History {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("History")
            .field("steps", &self.steps.len())
            .field("cursor", &self.cursor)
            .field("cap_disk_bytes", &self.cap_disk_bytes)
            .finish()
    }
}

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
    fn alloc_id(&mut self) -> StepId {
        let id = StepId(self.next_id);
        self.next_id += 1;
        id
    }

    /// A history whose first step ("Open") is `initial`.
    pub fn new(initial: DocState, cap_disk_bytes: u64) -> History {
        let mut h = History {
            steps: Vec::new(),
            cursor: 0,
            next_id: 1,
            cap_disk_bytes,
            counts: HashMap::new(),
            held_bytes: 0,
            current_bytes: 0,
            dropped: 0,
            free_space,
        };
        let state = Arc::new(initial);
        let made = h.add_counts(&state);
        h.current_bytes = state.disk_bytes_referenced();
        let id = h.alloc_id();
        h.steps.push(Step { id, label: OPEN.to_string(), state, made_bytes: made, change: Change::None, shifts: Vec::new(), shifts_known: true });
        h
    }

    /// A history rebuilt from steps (label and state, oldest first) with the cursor on `cursor`:
    /// what crash recovery restores. `None` for no steps or a cursor past them. The first step
    /// is kept as it is (it is "Open" unless the oldest steps were dropped by the cap).
    pub fn restore(steps: Vec<(String, DocState)>, cursor: usize, cap_disk_bytes: u64) -> Option<History> {
        if cursor >= steps.len() {
            return None;
        }
        let mut h = History {
            steps: Vec::new(),
            cursor,
            next_id: 1,
            cap_disk_bytes,
            counts: HashMap::new(),
            held_bytes: 0,
            current_bytes: 0,
            dropped: 0,
            free_space,
        };
        for (label, state) in steps {
            let state = Arc::new(state);
            let made = h.add_counts(&state);
            let id = h.alloc_id();
            let (change, shifts, shifts_known) = (Change::LengthFrom { frame: 0 }, Vec::new(), false);
            h.steps.push(Step { id, label, state, made_bytes: made, change, shifts, shifts_known });
        }
        h.current_bytes = h.current().disk_bytes_referenced();
        Some(h)
    }

    /// Use another free-space query (tests).
    pub fn with_free_space(mut self, f: FreeSpaceFn) -> History {
        self.free_space = f;
        self
    }

    /// The default cap for a session folder: the smaller of 100 GB and half the free space on
    /// its disk (100 GB when the free space is unknown).
    pub fn default_cap(session_dir: &Path) -> u64 {
        free_space(session_dir).map_or(MAX_DEFAULT_CAP, |f| (f / 2).min(MAX_DEFAULT_CAP))
    }

    pub fn current(&self) -> &Arc<DocState> {
        // There is always at least one step and the cursor is on one.
        &self.steps[self.cursor].state
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn current_id(&self) -> StepId {
        self.steps[self.cursor].id
    }

    pub fn index_of(&self, id: StepId) -> Option<usize> {
        self.steps.iter().position(|s| s.id == id)
    }

    /// The shifts of every step after `id` up to and including the cursor step, in order,
    /// flattening the several shifts a compound step may hold. `None` when `id` is not in the
    /// history, or lies after the cursor (a step still in the redo tail): a scan that started on
    /// such a step cannot be folded forward. `None` too when a step in the range moved audio in a
    /// way it did not record. `Some(vec![])` when `id` is the current step.
    pub fn shifts_since(&self, id: StepId) -> Option<Vec<Shift>> {
        let at = self.index_of(id)?;
        if at > self.cursor {
            return None;
        }
        let after = &self.steps[at + 1..=self.cursor];
        after.iter().all(|s| s.shifts_known).then(|| after.iter().flat_map(|s| s.shifts.iter().cloned()).collect())
    }

    /// Capture an anchor at the current step before running a multi-step script (N4.9).
    pub fn anchor(&self) -> Anchor {
        let step = &self.steps[self.cursor];
        Anchor { id: step.id, next_id: self.next_id, label: step.label.clone(), state: step.state.clone(), change: step.change.clone() }
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn cap_disk_bytes(&self) -> u64 {
        self.cap_disk_bytes
    }

    /// A new cap; takes effect at the next push.
    pub fn set_cap_disk_bytes(&mut self, cap: u64) {
        self.cap_disk_bytes = cap;
    }

    /// Bytes the kept steps hold beyond the current state.
    pub fn held_bytes(&self) -> u64 {
        self.held_bytes - self.current_bytes
    }

    /// Steps dropped by the cap since the history began.
    pub fn dropped_total(&self) -> usize {
        self.dropped
    }

    fn evict_over_cap(&mut self) -> usize {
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

    fn add_counts(&mut self, state: &DocState) -> u64 {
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

    fn remove_counts(&mut self, state: &DocState) {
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

    fn move_to(&mut self, index: usize) -> Option<Arc<DocState>> {
        if index >= self.steps.len() {
            return None;
        }
        if index != self.cursor {
            self.cursor = index;
            self.current_bytes = self.current().disk_bytes_referenced();
        }
        Some(self.current().clone())
    }

    /// Whether a job that writes `bytes` may start: it must leave at least [`FREE_RESERVE`] free
    /// on the session folder's disk. Allowed when the free space is unknown.
    pub fn can_afford(&self, bytes: u64) -> Result<(), NoSpace> {
        let Some(free) = (self.free_space)(self.current().store().dir()) else { return Ok(()) };
        if free.saturating_sub(bytes) < FREE_RESERVE || bytes > free {
            return Err(NoSpace { needed: bytes, free });
        }
        Ok(())
    }

    /// Every block id some kept step uses (tests and diagnostics).
    pub fn held_blocks(&self) -> HashSet<BlockId> {
        self.counts.keys().copied().collect()
    }
}
