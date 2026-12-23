//! What a Multitrack session holds that is not in a file yet, and what waits for the user's answer
//! to the Save / Don't Save / Cancel prompt before the session goes away.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use wavcraft_core::multitrack::soundcraft_model::{ClipId, EditState, Session};
use wavcraft_core::multitrack::{AudioType, ClipTempo, Multitrack};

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

/// The parts of `mt` that count as changes: not the playhead, selection, tool or zoom (the edit
/// state's `values`, which hold clip order and loop lengths, do count), and not the audio pool.
fn mark(mt: &Multitrack) -> SavedMark {
    let mut session = mt.session.clone();
    let mut edit = EditState::default();
    edit.values = std::mem::take(&mut session.edit.values);
    session.edit = edit;
    session.pool = Default::default();
    let (clip_types, tempo_meta) = mt.snapshot_extras();
    SavedMark { session, clip_types, tempo_meta }
}

impl MtView {
    /// Remember the session as it is now as the one with nothing to lose.
    pub(in crate::multitrack_ui) fn mark_saved(&mut self) {
        self.saved_mark = self.mt.as_ref().map(|mt| Box::new(mark(mt)));
    }

    /// Whether the session differs from the one last made, opened or saved, or is recording.
    pub fn has_unsaved_changes(&self) -> bool {
        let Some(mt) = &self.mt else { return false };
        self.recorder.is_some() || self.saved_mark.as_deref().is_none_or(|s| *s != mark(mt))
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

    /// The prompt's Save: place a running take, then File › Save Session. `false` when the session
    /// was not saved (the file dialog was cancelled, or `message` says what failed).
    pub fn save_before_replace(&mut self) -> bool {
        if let Some(mt) = self.mt.as_mut()
            && self.recorder.is_some()
        {
            let stopped = stop_recording(&mut self.recorder, mt, &mut self.transport).and_then(|(n, f)| stop_result(n, &f));
            if let Err(e) = stopped {
                self.message = Some(e.to_string());
                return false;
            }
        }
        self.save_session_dialog(false)
    }
}
