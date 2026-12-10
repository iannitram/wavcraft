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
use super::edit::{Change, ChannelMask, Edit};
use crate::markers::Shift;
use crate::space::{FreeSpaceFn, format_bytes, free_space};
use crate::store::BlockId;

/// The largest default disk cap: 100 GB.
pub const MAX_DEFAULT_CAP: u64 = 100_000_000_000;
/// A job may not leave less than this free on the session folder's disk: 2 GB.
pub const FREE_RESERVE: u64 = 2_000_000_000;
/// The first step's label.
pub const OPEN: &str = "Open";

/// Monotonic identifier for a [`Step`] within one [`History`]. Never reused after eviction or
/// rollback, so anchors remain valid even when earlier steps are dropped by the disk cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StepId(u64);

/// A saved rollback/squash anchor captured before a multi-step script runs (N4.9). Holds an
/// `Arc` to the pre-script [`DocState`] so rollback succeeds even if the disk cap evicted the
/// anchored step mid-script.
#[derive(Debug, Clone)]
pub struct Anchor {
    id: StepId,
    next_id: u64,
    label: String,
    state: Arc<DocState>,
    change: Change,
}

impl Anchor {
    pub fn id(&self) -> StepId {
        self.id
    }

    pub fn state(&self) -> &Arc<DocState> {
        &self.state
    }
}

/// One state in the history.
#[derive(Debug, Clone)]
pub struct Step {
    id: StepId,
    label: String,
    state: Arc<DocState>,
    /// Bytes of blocks this step brought into the history (new audio it made).
    made_bytes: u64,
    /// What the step changed from the one before it (for the views, task 05).
    change: Change,
    /// The audio-position shifts this step applied, in order (a compound edit may apply several).
    /// Empty when the edit did not move time.
    shifts: Vec<Shift>,
    /// Whether `shifts` accounts for every move of audio this step made. False when the length
    /// may have changed with no shift recorded (a plain [`History::push`], a restored journal), or
    /// when the step stands for steps that are partly unknown or gone.
    shifts_known: bool,
}

impl Step {
    pub fn id(&self) -> StepId {
        self.id
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn state(&self) -> &Arc<DocState> {
        &self.state
    }

    pub fn made_bytes(&self) -> u64 {
        self.made_bytes
    }

    pub fn change(&self) -> &Change {
        &self.change
    }

    /// The single shift this step applied, or `None` when it applied none or several.
    pub fn shift(&self) -> Option<&Shift> {
        match self.shifts.as_slice() {
            [one] => Some(one),
            _ => None,
        }
    }

    /// Every shift this step applied, in order.
    pub fn shifts(&self) -> &[Shift] {
        &self.shifts
    }
}

/// A job would leave too little disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoSpace {
    pub needed: u64,
    pub free: u64,
}

impl fmt::Display for NoSpace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "needs {}, {} free (WavCraft keeps {} free on the session folder's disk)",
            format_bytes(self.needed),
            format_bytes(self.free),
            format_bytes(FREE_RESERVE)
        )
    }
}

impl std::error::Error for NoSpace {}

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

    /// Record an edit (nothing for a no-op edit). Returns how many old steps the cap dropped.
    pub fn push_edit(&mut self, edit: Edit) -> usize {
        if edit.is_noop() {
            return 0;
        }
        let Edit { state, label, change, shifts } = edit;
        self.push_with_change(label, state, change, false, shifts)
    }

    /// Record a step that changes what is saved with the audio but not the audio (metadata):
    /// unlike [`push`](Self::push) it is recorded although it shares every channel.
    pub fn push_metadata(&mut self, label: impl Into<String>, state: DocState) -> usize {
        self.push_with_change(label.into(), state, Change::None, true, Vec::new())
    }

    /// Record a marker change as a step (nothing when the markers are the current ones).
    pub fn push_markers(&mut self, label: impl Into<String>, markers: Arc<crate::Markers>) -> usize {
        let state = self.current().with_markers(markers);
        self.push_with_change(label.into(), state, Change::None, false, Vec::new())
    }

    /// Record a new transcript (or none) as a step, like [`push_markers`](Self::push_markers):
    /// nothing when it equals the current one. The audio is shared, so the step makes no bytes.
    pub fn push_transcript(&mut self, label: impl Into<String>, transcript: impl Into<Option<Arc<crate::transcript::Transcript>>>) -> usize {
        let state = self.current().with_transcript(transcript.into());
        self.push_with_change(label.into(), state, Change::None, false, Vec::new())
    }

    /// Make `state` the current step, after the cursor; any redo steps go. A state that is the
    /// current one (it shares every channel) records nothing. Returns how many old steps the cap
    /// dropped.
    pub fn push(&mut self, label: impl Into<String>, state: DocState) -> usize {
        self.push_with_change(label.into(), state, Change::LengthFrom { frame: 0 }, false, Vec::new())
    }

    fn push_with_change(&mut self, label: String, state: DocState, change: Change, same_audio_ok: bool, shifts: Vec<Shift>) -> usize {
        let cur = self.current();
        // The same channels, rate, source, markers and transcript: nothing changed. (A rate or bit-depth
        // relabel keeps every channel but is a step: it differs in rate or source. A metadata step
        // (`same_audio_ok`) is recorded although the audio is shared.)
        if !same_audio_ok
            && cur.channel_count() == state.channel_count()
            && cur.sample_rate() == state.sample_rate()
            && Arc::ptr_eq(cur.source(), state.source())
            && cur.channels().iter().zip(state.channels()).all(|(a, b)| Arc::ptr_eq(a, b))
            && cur.markers() == state.markers()
            && cur.transcript() == state.transcript()
        {
            return 0;
        }
        while self.steps.len() > self.cursor + 1 {
            if let Some(step) = self.steps.pop() {
                self.remove_counts(&step.state);
            }
        }
        let state = Arc::new(state);
        let made = self.add_counts(&state);
        self.current_bytes = state.disk_bytes_referenced();
        let id = self.alloc_id();
        // A change of length with no shift recorded: where the audio went is not known.
        let shifts_known = !shifts.is_empty() || !matches!(change, Change::LengthFrom { .. });
        self.steps.push(Step { id, label, state, made_bytes: made, change, shifts, shifts_known });
        self.cursor = self.steps.len() - 1;
        self.evict_over_cap()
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

    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.steps.len()
    }

    /// Step back. The new current state, or `None` at the first step.
    pub fn undo(&mut self) -> Option<Arc<DocState>> {
        if !self.can_undo() {
            return None;
        }
        self.move_to(self.cursor - 1)
    }

    /// Step forward. The new current state, or `None` at the last step.
    pub fn redo(&mut self) -> Option<Arc<DocState>> {
        if !self.can_redo() {
            return None;
        }
        self.move_to(self.cursor + 1)
    }

    /// Jump to step `index` (the History panel). `None` if there is no such step.
    pub fn go_to(&mut self, index: usize) -> Option<Arc<DocState>> {
        self.move_to(index)
    }

    /// The label of the step Undo would undo ("Delete", for "Undo Delete").
    pub fn undo_label(&self) -> Option<&str> {
        self.can_undo().then(|| self.steps[self.cursor].label.as_str())
    }

    /// The label of the step Redo would redo.
    pub fn redo_label(&self) -> Option<&str> {
        self.steps.get(self.cursor + 1).map(|s| s.label.as_str())
    }

    /// Audition's Clear History: keep only the current state.
    pub fn clear(&mut self) {
        let keep = self.steps.swap_remove(self.cursor);
        for step in std::mem::take(&mut self.steps) {
            self.remove_counts(&step.state);
        }
        self.steps.push(keep);
        self.cursor = 0;
    }

    /// Delete step `index` and every step after it (the History panel's delete). Each step is a
    /// finished snapshot of the whole document, with no record of how to redo its edit on another
    /// state, so a later step can't be kept without the step it builds on. Open (0) can't be
    /// deleted. If the cursor was on a removed step it moves to the one before `index`. Returns
    /// how many steps went, or `None` for step 0 or a step that doesn't exist.
    pub fn delete_step(&mut self, index: usize) -> Option<usize> {
        if index == 0 || index >= self.steps.len() {
            return None;
        }
        let gone = self.steps.len() - index;
        for step in self.steps.split_off(index) {
            self.remove_counts(&step.state);
        }
        if self.cursor >= index {
            self.cursor = index - 1;
        }
        self.current_bytes = self.current().disk_bytes_referenced();
        Some(gone)
    }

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
