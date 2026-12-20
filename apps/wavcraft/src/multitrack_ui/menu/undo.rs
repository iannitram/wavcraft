//! Multitrack undo/redo stack, action dispatch helpers, and menu-state queries.

use std::collections::HashMap;

use wavcraft_core::Document;
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{ClipId, TrackId, TrackKind};

use super::super::{MtTool, MtView};
#[cfg(test)]
use super::types::{ClipFacts, facts};
use super::types::{MenuState, MtCmd, MtMarkerKind, MtSnapshot, OpenFileEntry};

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
    /// An Edit command or shortcut while the Multitrack Editor is up; returns whether it was the
    /// session's (otherwise the Waveform Editor's file takes it).
    pub fn run_action(&mut self, id: wavcraft_core::actions::ActionId, doc: Option<&Document>) -> bool {
        use wavcraft_core::actions::ActionId as A;
        let cmd = match id {
            A::Undo => {
                self.undo();
                return true;
            }
            A::Redo => {
                self.redo();
                return true;
            }
            A::ToolSelect => {
                self.tool = MtTool::TimeSelection;
                return true;
            }
            A::ToolMarquee => {
                self.tool = MtTool::Marquee;
                return true;
            }
            A::Cut => MtCmd::Cut,
            A::Copy => MtCmd::Copy,
            A::Paste => MtCmd::Paste,
            A::Delete => MtCmd::Delete,
            A::SelectAll => MtCmd::SelectAll,
            A::DeselectAll => MtCmd::DeselectAll,
            A::ClearTimeSelection => MtCmd::ClearTimeSelection,
            A::MarkerAdd => MtCmd::AddMarker(MtMarkerKind::Cue),
            _ => return false,
        };
        self.run_cmd(cmd, doc);
        true
    }

    /// Public trigger for top-bar Clip menu actions (Nudge Left / Right, Split, Merge, etc.).
    pub fn nudge_selected(&mut self, right: bool) {
        self.run_cmd(if right { MtCmd::NudgeRight } else { MtCmd::NudgeLeft }, None);
    }

    pub fn has_selected_clips(&self) -> bool {
        let Some(mt) = &self.mt else { return false };
        self.sel_clips.iter().any(|c| mt.clip(*c).is_some())
    }

    /// What the menus grey out, from the session and the selection now.
    pub(crate) fn menu_state(&self, doc: Option<&Document>, open_files: &[OpenFileEntry]) -> MenuState {
        let Some(mt) = &self.mt else { return MenuState::default() };
        let ph = mt.session.edit.playhead;
        let track = self.selected.and_then(|t| mt.session.track(t)).filter(|t| t.kind == TrackKind::Audio);
        let sel: Vec<ClipId> = self.sel_clips.iter().copied().filter(|c| mt.clip(*c).is_some()).collect();
        let mut per_track: HashMap<TrackId, usize> = HashMap::new();
        for &cid in &sel {
            if let Some((tid, c)) = mt.session.find_clip(cid)
                && c.is_audio()
            {
                *per_track.entry(tid).or_insert(0) += 1;
            }
        }
        MenuState {
            clipboard: !self.clipboard.is_empty(),
            time_selection: mt.selection_seconds().is_some(),
            selected_clips: sel.len(),
            selected_audio_same_track: per_track.values().any(|&n| n >= 2),
            selected_grouped: sel.iter().any(|c| mt.clip(*c).is_some_and(|c| c.group.is_some())),
            any_groups: mt.session.all_clips().any(|c| c.group.is_some()),
            groups_suspended: self.suspend_groups,
            track: track.is_some(),
            track_clips: track.is_some_and(|t| !t.clips().is_empty()),
            any_clips: mt.clip_count() > 0,
            under_playhead: mt.session.all_clips().any(|c| c.start < ph && c.end() > ph),
            doc_name: doc.map(|d| d.path.file_stem().map_or_else(|| "Untitled".to_string(), |s| s.to_string_lossy().into_owned())),
            open_files: open_files.to_vec(),
        }
    }

    /// The facts a clip menu needs about `clip`.
    #[cfg(test)]
    pub(crate) fn clip_facts(&self, clip: ClipId) -> ClipFacts {
        let Some(mt) = &self.mt else { return ClipFacts::default() };
        let Some(c) = mt.clip(clip) else { return ClipFacts::default() };
        facts(c, mt.session.edit.playhead, mt.session.edit.selection)
    }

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
