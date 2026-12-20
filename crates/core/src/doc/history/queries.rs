//! Read-only accessors, shift folding, and free-space budget checks for [`History`].

use std::collections::HashSet;
use std::sync::Arc;

use super::{Anchor, FREE_RESERVE, History, NoSpace, Step, StepId};
use crate::doc::DocState;
use crate::markers::Shift;
use crate::store::BlockId;

impl History {
    /// Return the document state at the current cursor position.
    pub fn current(&self) -> &Arc<DocState> {
        // There is always at least one step and the cursor is on one.
        &self.steps[self.cursor].state
    }

    /// Return the current cursor index into [`History::steps`].
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Return the [`StepId`] of the current cursor step.
    pub fn current_id(&self) -> StepId {
        self.steps[self.cursor].id
    }

    /// Return the index of `id` in the history, if still present.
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

    /// Return all retained history steps, oldest first.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// Return the configured disk-byte cap for retained history beyond the current state.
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
