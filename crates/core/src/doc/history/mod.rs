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

use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use super::DocState;
use super::edit::Change;
use crate::space::{FreeSpaceFn, free_space};
use crate::store::BlockId;

mod accounting;
mod ops;
mod queries;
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
    /// Format a compact summary of the history without dumping document states.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("History")
            .field("steps", &self.steps.len())
            .field("cursor", &self.cursor)
            .field("cap_disk_bytes", &self.cap_disk_bytes)
            .finish()
    }
}

impl History {
    /// Allocate the next monotonic step identifier.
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
}
