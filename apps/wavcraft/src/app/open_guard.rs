//! Opening a file never throws away an effect or an insert that is running: the open is refused,
//! or, when it is already under way, its file takes over the window only once the work is done.

use std::path::{Path, PathBuf};

use super::*;

impl WaveApp {
    /// Why a file cannot take over the window now: an effect or another job whose result would be
    /// lost is running. An insert has no Cancel button, so it is only waited for.
    pub(super) fn open_blocked(&self) -> Option<String> {
        let wait = match &self.running {
            Some(r) => format!("{} to finish, or cancel it", r.job.label()),
            None if self.matcher.animating() => "Match Loudness to finish, or cancel it".to_string(),
            None if self.inserting.is_some() => "Insert Audio from File to finish".to_string(),
            None => return None,
        };
        Some(format!("The file was not opened: wait for {wait}"))
    }

    /// [`open_blocked`](Self::open_blocked) for `paths`: a session file opens beside the work.
    pub(super) fn open_blocked_for(&self, paths: &[PathBuf]) -> Option<String> {
        let session = |p: &Path| wavcraft_core::sesx::is_session_path(p) && v1::offered(Feature::Multitrack);
        self.open_blocked().filter(|_| !paths.iter().all(|p| session(p)))
    }

    /// Open `path` now, or, while such work runs, once it has finished (a take just recorded).
    pub(super) fn open_when_free(&mut self, path: PathBuf, ctx: &egui::Context) {
        if self.open_blocked().is_some() {
            self.open_queue.push_back(path);
        } else {
            self.open(path, ctx);
        }
    }
}

#[cfg(test)]
#[path = "open_guard_tests.rs"]
mod tests;
