//! What a Multitrack session holds that is not in a file yet, and what waits for the user's answer
//! to the Save / Don't Save / Cancel prompt before the session goes away.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use wavcraft_core::multitrack::soundcraft_model::{ClipId, EditState, Session, Tool, ZoomState};
use wavcraft_core::multitrack::{AudioType, ClipTempo, MtError, Multitrack};

use super::super::state::MtView;
use super::super::transport::{stop_recording, stop_result};

/// What the prompt is holding back.
#[derive(Debug, Clone, PartialEq)]
pub enum Replace {
    Quit,
    NewSession,
    Open(PathBuf),
}

/// The session as it was last made, opened or saved.
#[derive(PartialEq)]
pub struct SavedMark {
    session: Session,
    clip_types: HashMap<ClipId, AudioType>,
    tempo_meta: BTreeMap<ClipId, ClipTempo>,
}

/// The parts of `mt` that count as changes: all the session file holds but where the user is
/// looking (playhead, selections, tool, zoom, keyboard focus), and not the audio pool. Grid,
/// nudge, loop, link, ruler, counter, roll and the other settings count.
fn mark(mt: &Multitrack) -> SavedMark {
    let mut session = mt.session.clone();
    let view = EditState {
        tool: Tool::Smart,
        selection: Default::default(),
        selected_tracks: Vec::new(),
        selected_clips: Vec::new(),
        selected_sources: Vec::new(),
        playhead: 0,
        zoom: ZoomState::default(),
        zoom_toggle: None,
        keyboard_focus: String::new(),
        timeline_selection: Default::default(),
        ..session.edit
    };
    session.edit = view;
    session.pool = Default::default();
    let (clip_types, tempo_meta) = mt.snapshot_extras();
    SavedMark { session, clip_types, tempo_meta }
}

impl MtView {
    /// Remember the session as it is now as the one with nothing to lose.
    pub(in crate::multitrack_ui) fn mark_saved(&mut self) {
        self.saved_mark = self.current_mark();
    }

    /// The session as it is now, to tell later whether it has changed.
    pub(in crate::multitrack_ui) fn current_mark(&self) -> Option<Box<SavedMark>> {
        self.mt.as_ref().map(|mt| Box::new(mark(mt)))
    }

    /// Remember that the prompt was answered, for a window close, for the session as it is now.
    pub(crate) fn keep_close_answer(&mut self) {
        self.close_answer = self.current_mark();
    }

    /// Drop the remembered answer.
    pub(crate) fn forget_close_answer(&mut self) {
        self.close_answer = None;
    }

    /// Whether the remembered answer is about the session as it is now, with no new recording.
    pub(crate) fn close_answer_holds(&self) -> bool {
        self.recorder.is_none() && self.close_answer.is_some() && self.close_answer == self.current_mark()
    }

    /// The New Multitrack Session dialog's OK: the dialog is not modal, so a change made behind it
    /// is asked about before the session is replaced. Whether OK must wait (the prompt is then up).
    pub(in crate::multitrack_ui) fn defer_create(&mut self) -> bool {
        let changed = self.dialog.as_ref().is_some_and(|d| d.opened_on != self.current_mark());
        let defer = changed && self.has_unsaved_changes();
        if defer {
            self.replacing = Some(Replace::NewSession);
        }
        defer
    }

    /// Whether the session differs from the one last made, opened or saved, or is recording.
    pub fn has_unsaved_changes(&self) -> bool {
        let Some(mt) = &self.mt else { return false };
        self.recorder.is_some() || self.saved_mark.as_deref().is_none_or(|s| *s != mark(mt))
    }

    /// Arm the first track and start a stand-in recording into `dir`.
    #[cfg(test)]
    pub(crate) fn record_stand_in(&mut self, dir: &Path) {
        let mt = self.mt.as_mut().expect("a session");
        let id = mt.session.tracks[0].id;
        mt.arm_track(id, Some(1)).expect("an armed track");
        let plans = mt.plan_takes(dir, 8);
        self.recorder = Some(wavcraft_core::mtrecord::Recorder::start_fake(plans, 48_000, 0).expect("a recorder"));
    }

    /// The open session's name, for the prompt.
    pub fn session_name(&self) -> String {
        self.mt.as_ref().map(|mt| mt.name().to_string()).unwrap_or_default()
    }

    /// New Multitrack Session: the dialog, after the prompt when there are unsaved changes.
    pub fn request_new_session(&mut self) {
        if self.has_unsaved_changes() {
            self.replacing = Some(Replace::NewSession);
        } else {
            self.open_dialog();
        }
    }

    /// Whether opening `path` must wait for the prompt (which is then up).
    pub fn defer_open(&mut self, path: &Path) -> bool {
        let defer = self.has_unsaved_changes();
        if defer {
            self.replacing = Some(Replace::Open(path.to_path_buf()));
        }
        defer
    }

    /// Stop a running recording and place its takes, before the session is saved or goes away.
    pub fn stop_for_replace(&mut self) -> Result<(), MtError> {
        match self.mt.as_mut() {
            Some(mt) if self.recorder.is_some() => {
                let (n, f) = stop_recording(&mut self.recorder, mt, &mut self.transport)?;
                stop_result(n, &f).map(|_| ())
            }
            _ => Ok(()),
        }
    }

    /// The prompt's Save: place a running take, then File › Save Session. `false` when the session
    /// was not saved (the file dialog was cancelled, or `message` says what failed).
    pub fn save_before_replace(&mut self) -> bool {
        if let Err(e) = self.stop_for_replace() {
            self.message = Some(e.to_string());
            return false;
        }
        self.save_session_dialog(false)
    }
}

#[cfg(test)]
mod tests;
