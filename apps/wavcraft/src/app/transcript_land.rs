//! A finished transcript goes to the document it was made from, current or parked, and is never
//! dropped without saying so in the status bar.

use std::sync::Arc;

use wavcraft_core::i18n::tr;
use wavcraft_core::transcript::fold_shifts;

use super::{AppendTo, WaveApp};

impl WaveApp {
    /// Take a finished transcription (called every frame): fold in the shifts made since its
    /// starting step and push it as that document's "Transcribe" step.
    pub(super) fn poll_transcript(&mut self) {
        if self.quit_holds_edits() || self.transcript_held() {
            return;
        }
        let Some((doc_id, start_step, transcript)) = self.transcript_run.poll() else { return };
        let here = doc_id == self.doc_id && self.editor.is_some();
        let mut slot = None;
        let editor = if here {
            self.editor.as_mut()
        } else {
            slot = self.docs.parked_mut().iter_mut().find(|s| s.doc_id == doc_id);
            slot.as_mut().and_then(|s| s.editor.as_mut())
        };
        let Some(editor) = editor else {
            self.drop_transcript("transcript.dropped_closed");
            return;
        };
        let Some(shifts) = editor.history.shifts_since(start_step) else {
            self.drop_transcript("transcript.dropped_step");
            return;
        };
        editor.history.push_transcript("Transcribe", Arc::new(fold_shifts(&transcript, &shifts)));
        // The current document's journal follows it in this frame; a parked one is handed over now.
        if let Some(slot) = slot
            && let Some(editor) = &slot.editor
        {
            self.recovery.journal_parked(&editor.history, &slot.doc_path, slot.kept_type);
        }
    }

    /// Tell the owner, in the status bar, that a transcript was not kept (`key` says why).
    pub(super) fn drop_transcript(&mut self, key: &str) {
        let why = tr(key);
        log::warn!(target: "wavcraft", "{why}");
        self.error = Some(why);
    }

    /// Whether the result must wait: work under way on its document would be thrown away if the
    /// document's step changed now.
    fn transcript_held(&self) -> bool {
        let Some(doc) = self.transcript_run.running_on() else { return false };
        let appending = self.appending.as_ref().is_some_and(|a| matches!(a.to, AppendTo::Current { doc_id, .. } if doc_id == doc));
        // A take keeps to its document even while another one is shown.
        let recording = self.rec.going_into_doc().is_some_and(|i| i.doc_id == doc) || self.integrating.as_ref().is_some_and(|i| i.doc_id == doc);
        let working = self.running.is_some() || self.matcher.holds_work();
        appending || recording || (doc == self.doc_id && working)
    }
}

#[cfg(test)]
#[path = "transcript_land_tests.rs"]
pub(super) mod tests;
