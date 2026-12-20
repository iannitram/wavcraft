use std::sync::Arc;

use super::super::DocState;
use super::super::edit::{Change, Edit};
use super::{History, Step};
use crate::markers::Shift;

impl History {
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
}
