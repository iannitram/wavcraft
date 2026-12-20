use super::super::edit::{Change, ChannelMask};
use super::{Anchor, History, Step};
use crate::markers::Shift;

fn union_mask(a: ChannelMask, b: ChannelMask) -> ChannelMask {
    let bits = a.bits() | b.bits();
    let high = a.contains(64) || b.contains(64);
    let mut out = if high { ChannelMask::ALL } else { ChannelMask::NONE };
    for ch in 0..64 {
        let on = (bits & (1u64 << ch)) != 0;
        out = if on { out.with(ch) } else { out.without(ch) };
    }
    out
}

fn union_change<'a>(changes: impl Iterator<Item = &'a Change>) -> Change {
    changes.fold(Change::None, |acc, next| match (acc, next) {
        (Change::None, other) => other.clone(),
        (other, Change::None) => other,
        (Change::SameLength { range: r1, channels: c1 }, Change::SameLength { range: r2, channels: c2 }) => {
            Change::SameLength { range: r1.start.min(r2.start)..r1.end.max(r2.end), channels: union_mask(c1, *c2) }
        }
        (Change::SameLength { range, .. }, Change::LengthFrom { frame }) => Change::LengthFrom { frame: range.start.min(*frame) },
        (Change::LengthFrom { frame }, Change::SameLength { range, .. }) => Change::LengthFrom { frame: frame.min(range.start) },
        (Change::LengthFrom { frame: f1 }, Change::LengthFrom { frame: f2 }) => Change::LengthFrom { frame: f1.min(*f2) },
    })
}

impl History {
    /// Replace every step after step `cursor` (redo steps included) with one step that holds the
    /// current state under `label`, so a run of edits undoes in one step (N4.3). Records the union
    /// [`Change`] of the squashed steps up to the current cursor. Returns how many steps it
    /// replaced, or `None` when `cursor` is not before the current step (no change).
    pub fn squash_since(&mut self, cursor: usize, label: impl Into<String>) -> Option<usize> {
        if cursor >= self.cursor {
            return None;
        }
        let change = union_change(self.steps[cursor + 1..=self.cursor].iter().map(|s| &s.change));
        let shifts: Vec<Shift> = self.steps[cursor + 1..=self.cursor].iter().flat_map(|s| s.shifts.iter().cloned()).collect();
        let shifts_known = self.steps[cursor + 1..=self.cursor].iter().all(|s| s.shifts_known);
        let state = self.current().clone();
        let gone = self.steps.len() - (cursor + 1);
        for step in self.steps.split_off(cursor + 1) {
            self.remove_counts(&step.state);
        }
        let made = self.add_counts(&state);
        let current_bytes = state.disk_bytes_referenced();
        let id = self.alloc_id();
        self.steps.push(Step { id, label: label.into(), state, made_bytes: made, change, shifts, shifts_known });
        self.cursor = self.steps.len() - 1;
        self.current_bytes = current_bytes;
        Some(gone)
    }

    /// Anchor-based variant of [`History::squash_since`] (N4.9): stays valid even if the disk cap
    /// dropped `anchor` (or earlier steps) mid-script. When `anchor` is still in the history this
    /// delegates to `squash_since` (computing the exact union `Change`). When `anchor` was
    /// evicted, any remaining steps since the anchor are replaced with `[anchor, squashed]` (subject
    /// to the disk cap).
    pub fn squash_since_anchor(&mut self, anchor: &Anchor, label: impl Into<String>) -> Option<usize> {
        if let Some(idx) = self.index_of(anchor.id) {
            return self.squash_since(idx, label);
        }
        if !self.steps[..=self.cursor].iter().any(|s| s.id.0 >= anchor.next_id) {
            return None;
        }
        let gone = self.steps.len();
        let state = self.current().clone();
        let shifts: Vec<Shift> =
            self.steps[..=self.cursor].iter().filter(|s| s.id.0 >= anchor.next_id).flat_map(|s| s.shifts.iter().cloned()).collect();
        for step in std::mem::take(&mut self.steps) {
            self.remove_counts(&step.state);
        }
        let anchor_made = self.add_counts(&anchor.state);
        self.steps.push(Step {
            id: anchor.id,
            label: anchor.label.clone(),
            state: anchor.state.clone(),
            made_bytes: anchor_made,
            change: anchor.change.clone(),
            shifts: Vec::new(),
            shifts_known: true,
        });
        let made = self.add_counts(&state);
        let current_bytes = state.disk_bytes_referenced();
        let id = self.alloc_id();
        // The cap dropped some of the script's steps, and their shifts with them.
        let (change, shifts_known) = (Change::LengthFrom { frame: 0 }, false);
        self.steps.push(Step { id, label: label.into(), state, made_bytes: made, change, shifts, shifts_known });
        self.cursor = self.steps.len() - 1;
        self.current_bytes = current_bytes;
        self.evict_over_cap();
        Some(gone)
    }

    /// Roll back to `anchor` after a failed script (N4.9): removes any steps created at or after
    /// `anchor.next_id` while leaving pre-script redo steps intact if nothing was pushed. If the
    /// disk cap evicted `anchor` mid-script, clears the script's steps and restores `anchor`'s held
    /// state.
    pub fn rollback_to(&mut self, anchor: &Anchor) {
        if let Some(idx) = self.index_of(anchor.id) {
            if let Some(first_new) = self.steps.iter().position(|s| s.id.0 >= anchor.next_id) {
                let keep_to = first_new.max(idx + 1);
                for step in self.steps.split_off(keep_to) {
                    self.remove_counts(&step.state);
                }
            }
            self.move_to(idx);
            return;
        }
        for step in std::mem::take(&mut self.steps) {
            self.remove_counts(&step.state);
        }
        let made = self.add_counts(&anchor.state);
        let current_bytes = anchor.state.disk_bytes_referenced();
        self.steps.push(Step {
            id: anchor.id,
            label: anchor.label.clone(),
            state: anchor.state.clone(),
            made_bytes: made,
            change: anchor.change.clone(),
            shifts: Vec::new(),
            shifts_known: true,
        });
        self.cursor = 0;
        self.current_bytes = current_bytes;
    }
}
