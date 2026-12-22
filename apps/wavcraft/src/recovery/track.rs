use std::path::Path;
use std::time::{Duration, Instant};

use wavcraft_core::actions::Editor;
use wavcraft_core::autosave::{Autosaver, Snapshot};
use wavcraft_core::save::KeptType;

use super::retry::Retry;
use super::{Recovery, Report};

/// How soon to look again at a journal that is being written.
pub(super) const PENDING_POLL: Duration = Duration::from_millis(250);

impl Recovery {
    /// Apply the Auto Save preferences (called every frame; cheap). Turning Auto Save off stops
    /// new journals; the one already on disk stays, as it is the newest durable state.
    pub fn configure(&mut self, enabled: bool, interval_secs: u64) {
        self.enabled = enabled;
        self.interval = Duration::from_secs(interval_secs.max(1));
    }

    /// Drop the open document's journal writer (when the document closes or Auto Save is turned off).
    pub fn stop(&mut self) {
        self.saver = None;
        self.last_sig = None;
        self.last_file = None;
        self.last_offer = None;
        self.retry = Retry::default();
    }

    /// Called every frame: keep the journal of the open document current. `unsaved`: the current
    /// step differs from the file on disk. A document nobody has changed gets no journal (a crash
    /// then loses nothing); once there is one, it follows every change, undo included. `path` and
    /// `kept`: the document's file; a Save As that changes it goes into the journal at once.
    pub fn track(&mut self, editor: Option<&Editor>, path: &Path, kept: Option<KeptType>, unsaved: bool, ctx: &egui::Context) {
        let Some(editor) = editor else {
            self.stop();
            return;
        };
        if !self.enabled {
            self.stop();
            return;
        }
        let dir = editor.history.current().store().dir().to_path_buf();
        if self.saver.as_ref().is_none_or(|(d, _)| *d != dir) {
            // A new document: the old writer goes first (so its store can close), then the new one.
            self.saver = None;
            // Its journal may still be waiting to be brought up to date: this writer does that.
            let stale = self.take_refile(&dir);
            let force = unsaved || stale.is_some();
            self.retry = stale.unwrap_or_default();
            let saver = Autosaver::start(editor.history.current().store());
            // A recovered document is unsaved from the start: its journal is written at once, so
            // the blocks it names are held from now on.
            if force {
                saver.offer(Snapshot::of(&editor.history).with_file(path, kept));
                self.last_offer = Some(Instant::now());
                ctx.request_repaint_after(PENDING_POLL);
            } else {
                self.last_offer = None;
            }
            self.saver = Some((dir, saver));
            self.last_sig = Some(Snapshot::signature(&editor.history));
            self.last_file = Some((path.to_path_buf(), kept));
            return;
        }
        let Some((_, saver)) = &self.saver else { return };
        let sig = Snapshot::signature(&editor.history);
        let stats = saver.stats();
        let now = Instant::now();
        // The worker cannot wake the window: look again while it writes, and when a retry is due.
        if stats.pending() {
            ctx.request_repaint_after(PENDING_POLL);
        } else {
            self.retry.observe(stats.failed, stats.written, saver.last_error(), now);
        }
        let retrying = !stats.pending() && self.retry.due.is_some_and(|due| due <= now);
        if let Some(due) = self.retry.due
            && !retrying
        {
            ctx.request_repaint_after(due.saturating_duration_since(now));
        }
        let same_file = self.last_file.as_ref().is_some_and(|(p, k)| p == path && *k == kept);
        if !retrying && ((Some(sig) == self.last_sig && same_file) || !(unsaved || stats.written > 0 || stats.offered > 0)) {
            return;
        }
        if !retrying
            && same_file
            && let Some(wait) = self.last_offer.and_then(|t| self.interval.checked_sub(t.elapsed()))
        {
            ctx.request_repaint_after(wait);
            return;
        }
        saver.offer(Snapshot::of(&editor.history).with_file(path, kept));
        self.retry.due = None;
        ctx.request_repaint_after(PENDING_POLL);
        self.last_sig = Some(sig);
        self.last_file = Some((path.to_path_buf(), kept));
        self.last_offer = Some(Instant::now());
    }

    /// What the status line should now say about Auto Save; each thing is returned once.
    pub fn take_report(&mut self) -> Option<Report> {
        self.retry.report.take().or_else(|| self.reports.pop())
    }

    /// Make a waiting retry due now.
    #[cfg(test)]
    pub fn retry_now(&mut self) {
        for due in std::iter::once(&mut self.retry).chain(self.refiles.iter_mut().map(|r| &mut r.retry)).filter_map(|r| r.due.as_mut()) {
            *due = Instant::now();
        }
    }

    /// `offered written failed pending` of the open document's writer.
    pub fn stats(&self) -> (u64, u64, u64, bool) {
        self.saver.as_ref().map_or((0, 0, 0, false), |(_, s)| {
            let st = s.stats();
            (st.offered, st.written, st.failed, st.pending())
        })
    }
}
