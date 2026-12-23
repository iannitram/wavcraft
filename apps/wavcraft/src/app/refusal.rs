//! A refusal in the status bar ("Wait for … to finish") goes once what it names has ended.

use super::*;

impl WaveApp {
    /// Clear the status bar's error when it asks to wait for work that is no longer under way.
    pub(super) fn expire_refusal(&mut self) {
        if self.error.as_deref().is_some_and(|message| self.still_awaited(message) == Some(false)) {
            self.error = None;
        }
    }

    /// Whether the work `message` asks to wait for is still under way; `None` for any other error.
    fn still_awaited(&self, message: &str) -> Option<bool> {
        let message = message.to_lowercase();
        let (_, wait) = message.split_once("wait for ")?;
        // "The save" is also said while an edit is being rebuilt, and "the file being opened or
        // added" while a new document is being made: each holds its message.
        let saving = self.saving.is_some() || self.save_all.is_some() || self.making.is_some() || self.rebuilding.is_some();
        let recording = self.rec.going_into_doc().is_some() || self.integrating.is_some();
        let opening = self.opening.is_some() || !self.open_queue.is_empty() || self.appending.is_some() || self.making.is_some();
        let starts = |start: &str| wait.starts_with(start);
        Some(if starts("match loudness") {
            self.matcher.holds_work()
        } else if starts("insert audio") {
            self.inserting.is_some()
        } else if starts("transcribe") {
            self.transcript_run.running()
        } else if starts("run episode check") {
            self.check_run.running()
        } else if starts("open append") {
            self.appending.is_some()
        } else if starts("the save to finish") {
            saving
        } else if starts("the recording") {
            recording
        } else if starts("the file") {
            opening
        } else if !starts("the ") && wait.contains("or cancel it") {
            // A job named by its label.
            self.running.as_ref().is_some_and(|r| wait.starts_with(&r.job.label().to_lowercase()))
        } else {
            // "the current job", "the background job": whatever is busy.
            saving
                || recording
                || opening
                || self.rec.is_active()
                || self.running.is_some()
                || self.inserting.is_some()
                || self.batch_write.is_some()
                || self.matcher.animating()
                || self.transcript_run.running()
                || self.check_run.running()
        })
    }
}
