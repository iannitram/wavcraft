//! Multitrack action dispatch helpers and menu-state queries.

use std::collections::HashMap;

use wavcraft_core::Document;
use wavcraft_core::multitrack::soundcraft_model::{ClipId, TrackId, TrackKind};

use super::super::super::{MtTool, MtView};
#[cfg(test)]
use super::super::types::{ClipFacts, facts};
use super::super::types::{MenuState, MtCmd, MtMarkerKind, OpenFileEntry};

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

    /// Returns whether at least one currently selected clip still exists in the session.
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
}
