//! Opening a file never throws away an effect or an insert that is running: the open is refused,
//! or, when it is already under way, its file takes over the window only once the work is done.

use std::path::{Path, PathBuf};

use super::*;

/// The refusal that names background `work` (read back by `refusal.rs`).
fn still_running(work: &str) -> String {
    format!("Wait for {work} to finish, or cancel it")
}

impl WaveApp {
    /// Why a file cannot take over the window now: an effect or another job whose result would be
    /// lost is running. An insert has no Cancel button, so it is only waited for.
    pub(super) fn open_blocked(&self) -> Option<String> {
        self.work_to_wait_for().map(|wait| format!("The file was not opened: wait for {wait}"))
    }

    /// Why another document cannot take over the window now (switching to it or making one):
    /// the same work would be cancelled or its result dropped.
    pub(super) fn switch_blocked(&self) -> Option<String> {
        self.work_to_wait_for().map(|wait| format!("Wait for {wait}"))
    }

    /// Why the current document cannot be closed now: a save, a recording going into it or work on
    /// it would be lost, or an effect dialog would be left over another file.
    pub(super) fn close_blocked(&self) -> Option<String> {
        let behind = || self.background_work(Some(self.doc_id)).map(still_running);
        self.discard_blocked().or_else(behind)
    }

    /// The refusal for background work on any document (Close All closes every one of them).
    pub(super) fn background_wait(&self) -> Option<String> {
        self.background_work(None).map(still_running)
    }

    /// [`close_blocked`](Self::close_blocked) for `CLOSE discard`, which already says to drop what
    /// runs behind the document.
    pub(super) fn discard_blocked(&self) -> Option<String> {
        let saving = || self.saving.is_some().then(|| "wait for the save to finish".to_string());
        let dialog = || self.effect_dialog.is_some().then(|| "Close the effect dialog first".to_string());
        saving().or_else(|| self.edit_lock().map(str::to_string)).or_else(|| self.switch_blocked()).or_else(dialog)
    }

    /// The Transcribe, Episode Check or Open Append running on document `doc` (`None`: on any).
    pub(super) fn background_work(&self, doc: Option<u64>) -> Option<&'static str> {
        let on = |id: u64| doc.is_none_or(|d| d == id);
        if self.transcript_run.running_on().is_some_and(on) {
            Some("Transcribe")
        } else if self.check_run.running() && on(self.check_run.doc) {
            Some("Run Episode Check")
        } else {
            self.appending.as_ref().is_some_and(|a| matches!(a.to, AppendTo::Current { doc_id, .. } if on(doc_id))).then_some("Open Append")
        }
    }

    /// The work under way on the current document whose result must not be lost.
    fn work_to_wait_for(&self) -> Option<String> {
        let wait = match &self.running {
            Some(r) => format!("{} to finish, or cancel it", r.job.label()),
            None if self.matcher.holds_work() => "Match Loudness to finish, or cancel it".to_string(),
            None if self.inserting.is_some() => "Insert Audio from File to finish".to_string(),
            None => return None,
        };
        Some(wait)
    }

    /// [`open_blocked`](Self::open_blocked) for `paths`: a session file opens beside the work.
    pub(super) fn open_blocked_for(&self, paths: &[PathBuf]) -> Option<String> {
        let session = |p: &Path| wavcraft_core::sesx::is_session_path(p) && v1::offered(Feature::Multitrack);
        self.open_blocked().filter(|_| !paths.iter().all(|p| session(p)))
    }

    /// Open `path` now, or, while such work runs, once it has finished (a take just recorded).
    pub(super) fn open_when_free(&mut self, path: PathBuf, ctx: &egui::Context) {
        if self.open_blocked().is_some() || self.quit_prompt_up() {
            self.open_queue.push_back(path);
        } else {
            self.open(path, ctx);
        }
    }
}

#[cfg(test)]
#[path = "open_guard_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "switch_guard_tests.rs"]
mod switch_tests;
