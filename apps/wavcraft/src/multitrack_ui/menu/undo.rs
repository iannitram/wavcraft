//! Multitrack undo/redo stack, checkpointing, and selection helpers.

mod actions;

use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{ClipId, TrackId, TrackKind};

use super::super::MtView;
use super::types::MtSnapshot;

/// The most edits the Multitrack undo stack keeps.
const UNDO_DEPTH: usize = 100;

/// Keep `mt` as an undo step (`undo_gen` names the session the steps belong to: the steps of
/// another session are dropped first). A new step clears redo.
pub(crate) fn push_undo(undo: &mut Vec<MtSnapshot>, redo: &mut Vec<MtSnapshot>, undo_gen: &mut u64, session_gen: u64, mt: &Multitrack) {
    if *undo_gen != session_gen {
        undo.clear();
        redo.clear();
        *undo_gen = session_gen;
    }
    undo.push(MtSnapshot::capture(mt));
    if undo.len() > UNDO_DEPTH {
        undo.remove(0);
    }
    redo.clear();
}

impl MtView {
    /// Keep an undo step: the full session plus clip types and tempo before an edit.
    pub(crate) fn checkpoint(&mut self) {
        let Some(mt) = &self.mt else { return };
        push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
    }

    /// Drop the last undo step when the edit it was kept for changed nothing.
    pub(crate) fn drop_checkpoint_if_unchanged(&mut self) {
        if let (Some(mt), Some(last)) = (&self.mt, self.undo.last())
            && last.matches(mt)
        {
            self.undo.pop();
        }
    }

    /// Swap the current session state with the top of either the undo or redo stack.
    fn swap_session(&mut self, from_undo: bool) -> bool {
        if self.undo_gen != self.session_gen {
            self.undo.clear();
            self.redo.clear();
            self.undo_gen = self.session_gen;
            return false;
        }
        let Some(mt) = self.mt.as_mut() else { return false };
        let (take, keep) = if from_undo { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some(state) = take.pop() else { return false };
        let now = MtSnapshot::capture(mt);
        mt.session = state.session;
        mt.restore_extras(state.clip_types, state.tempo_meta);
        keep.push(now);
        self.sel_clips.retain(|c| mt.clip(*c).is_some());
        if self.sel_clip.is_some_and(|(_, c)| mt.clip(c).is_none()) {
            self.sel_clip = None;
        }
        self.peak_cache.clear();
        self.clip_drag = None;
        self.clip_trim = None;
        self.right_drag = None;
        true
    }

    /// Edit > Undo in the Multitrack Editor. Returns whether there was a step to undo.
    pub fn undo(&mut self) -> bool {
        let ok = self.swap_session(true);
        if ok {
            self.sync_live_playback();
        }
        ok
    }

    /// Edit > Redo in the Multitrack Editor.
    pub fn redo(&mut self) -> bool {
        let ok = self.swap_session(false);
        if ok {
            self.sync_live_playback();
        }
        ok
    }

    /// The time selection in samples, when it is a range.
    pub(super) fn selection_samples(&self) -> Option<(i64, i64)> {
        let r = self.mt.as_ref()?.session.edit.selection;
        (r.end > r.start).then_some((r.start, r.end))
    }

    /// Select these clips (the first gets the focus).
    pub(crate) fn select_clips(&mut self, clips: Vec<ClipId>) {
        let Some(mt) = &self.mt else { return };
        self.sel_clip = clips.first().and_then(|c| Some((mt.clip_track(*c)?, *c)));
        self.sel_clips = clips;
    }

    /// The audio track a paste or an insert goes on: the selected one, or the first.
    pub(crate) fn target_track(&self) -> Option<TrackId> {
        let mt = self.mt.as_ref()?;
        self.selected
            .filter(|t| mt.session.track(*t).is_some_and(|t| t.kind == TrackKind::Audio))
            .or_else(|| mt.clip_tracks(TrackKind::Audio).first().copied())
    }
}
