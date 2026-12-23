//! Before/After (K4.9): after a fix, `CHECK ab before|after` and the panel's toggle swap the player
//! between the History step before the fix and the step it made, at the playhead. A Delete fix
//! restarts at the range start instead, because the two steps differ in length there; a new play or
//! jump goes back to "after", and a running playlist stops. It is for
//! listening only: the document and History are never touched, and it ends (the player back on
//! "after") on any edit, undo, Clear History, document switch or new scan.

use std::sync::Arc;

use wavcraft_core::DocState;
use wavcraft_core::doc::span::EditSpan;

use crate::app::WaveApp;

/// The comparison of the last fix.
pub(in crate::app) struct Ab {
    /// The document the fix ran on.
    pub(super) doc_id: u64,
    pub(super) before: Arc<DocState>,
    pub(super) after: Arc<DocState>,
    /// The range start of a Delete fix: every swap restarts there.
    pub(super) delete_at: Option<u64>,
    /// The player holds `before`.
    pub(in crate::app) on_before: bool,
}

impl WaveApp {
    /// End the comparison once it no longer describes the open document, giving the player
    /// "after" back. Called every frame and wherever an edit or a scan starts.
    pub(in crate::app) fn sync_ab(&mut self) {
        let Some(ab) = self.ab.as_ref() else { return };
        // Another document: its audio has been handed to the player already, or is about to be.
        let same_doc = ab.doc_id == self.doc_id;
        let history = self.editor.as_ref().map(|e| &e.history);
        if same_doc
            && history.is_some_and(|h| Arc::ptr_eq(h.current(), &ab.after))
            // Clear History forgets the step before the fix.
            && history.is_some_and(|h| h.steps().iter().any(|s| Arc::ptr_eq(s.state(), &ab.before)))
            && self.running.is_none()
            && self.edit_lock().is_none()
            && !self.rec.is_active()
            && !self.check_run.running()
            && self.check_run.report_for(self.doc_id).is_some()
        {
            return;
        }
        if let Some(ab) = self.ab.take()
            && ab.on_before
            && same_doc
        {
            let span = EditSpan::between(&ab.before, &ab.after);
            self.player.replace_audio(Some(ab.after.as_ref().clone()), &span);
        }
    }

    /// Before a new play or a jump, after a Delete fix: its frames are the fixed document's, so
    /// "before", which is longer, gives the player back to "after".
    pub(in crate::app) fn ab_leave_before_for_new_play(&mut self) {
        let Some(ab) = self.ab.as_mut().filter(|ab| ab.on_before && ab.delete_at.is_some()) else { return };
        ab.on_before = false;
        let span = EditSpan::between(&ab.before, &ab.after);
        let after = ab.after.as_ref().clone();
        self.player.replace_audio(Some(after), &span);
    }

    /// `CHECK ab before|after`: answers `OK source=<side>`, or `ERR ...` when there is no fix to
    /// compare or the fixed audio is not on the player yet.
    pub(in crate::app) fn check_ab(&mut self, side: &str) -> String {
        let before = match side.trim() {
            "before" => true,
            "after" => false,
            _ => return "ERR CHECK ab before|after".to_string(),
        };
        self.sync_ab();
        if self.rebuilding.is_some() || self.running.is_some() {
            return "ERR wait for the current job to finish".to_string();
        }
        let Some(ab) = self.ab.as_mut() else { return "ERR CHECK ab needs a fix to compare".to_string() };
        if ab.on_before != before {
            ab.on_before = before;
            let (from, to) = if before { (&ab.after, &ab.before) } else { (&ab.before, &ab.after) };
            let span = EditSpan::between(from, to);
            let to = to.as_ref().clone();
            match ab.delete_at {
                Some(at) => {
                    // The playlist's ranges are the fixed document's frames.
                    self.playlist_ui.cancel();
                    self.player.replace_audio_at(to, &span, at);
                }
                None => self.player.replace_audio(Some(to), &span),
            }
        }
        format!("OK source={}", if before { "before" } else { "after" })
    }

    /// The panel's Before/After toggle, shown while there is a fix to compare.
    pub(in crate::app) fn ab_toggle(&mut self, ui: &mut egui::Ui) {
        self.sync_ab();
        let Some(on_before) = self.ab.as_ref().map(|ab| ab.on_before) else { return };
        let ready = self.rebuilding.is_none();
        let mut picked = None;
        ui.horizontal(|ui| {
            for (label, side, on) in [("Before", "before", on_before), ("After", "after", !on_before)] {
                if ui.add_enabled(ready, egui::Button::selectable(on, label)).on_hover_text("Listen to the last fix").clicked() {
                    picked = Some(side);
                }
            }
        });
        if let Some(side) = picked {
            let _ = self.control_request(&format!("CHECK ab {side}"), ui.ctx());
        }
    }
}
