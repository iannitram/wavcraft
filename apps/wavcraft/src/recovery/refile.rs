//! The journal of a document saved while it was not the current one (its writer stopped when it
//! was left): written on a writer of its own, reported and retried like the current one's.

use std::path::{Path, PathBuf};
use std::time::Instant;

use wavcraft_core::autosave::{Autosaver, JOURNAL_FILE, Snapshot};
use wavcraft_core::doc::history::History;
use wavcraft_core::save::KeptType;

use super::Recovery;
use super::retry::Retry;
use super::track::PENDING_POLL;

/// One journal still to be brought up to date.
pub(super) struct Refile {
    dir: PathBuf,
    path: PathBuf,
    kept: Option<KeptType>,
    saver: Autosaver,
    pub(super) retry: Retry,
}

impl Recovery {
    /// Bring the journal of a document that is not the current one up to date after it was saved
    /// to `path`. Nothing for a document that has no journal.
    pub fn refile(&mut self, history: &History, path: &Path, kept: Option<KeptType>) {
        let store = history.current().store();
        if !store.dir().join(JOURNAL_FILE).exists() {
            return;
        }
        let dir = store.dir().to_path_buf();
        let retry = self.take_refile(&dir).unwrap_or_default();
        let saver = Autosaver::start(store);
        saver.offer(Snapshot::of(history).with_file(path, kept));
        self.refiles.push(Refile { dir, path: path.to_path_buf(), kept, saver, retry });
    }

    /// Stop looking after the journal in `dir`, once its write in progress is over, and hand on
    /// its failures.
    pub(super) fn take_refile(&mut self, dir: &Path) -> Option<Retry> {
        let at = self.refiles.iter().position(|r| r.dir == dir)?;
        Some(self.refiles.remove(at).retry.carried())
    }

    /// Called every frame. `parked`: the history of the document with that session folder, while
    /// it is open and not current. Written journals and closed documents are let go.
    pub fn tend_refiles<'a>(&mut self, parked: impl Fn(&Path) -> Option<&'a History>, ctx: &egui::Context) {
        let (enabled, reports, now) = (self.enabled, &mut self.reports, Instant::now());
        self.refiles.retain_mut(|r| {
            let Some(history) = parked(&r.dir) else { return false };
            let stats = r.saver.stats();
            if stats.pending() {
                ctx.request_repaint_after(PENDING_POLL);
                return true;
            }
            r.retry.observe(stats.failed, stats.written, r.saver.last_error(), now);
            reports.extend(r.retry.report.take());
            if stats.written > 0 || !enabled {
                return false;
            }
            match r.retry.due {
                Some(due) if due <= now => {
                    r.saver.offer(Snapshot::of(history).with_file(&r.path, r.kept));
                    r.retry.due = None;
                    ctx.request_repaint_after(PENDING_POLL);
                }
                Some(due) => ctx.request_repaint_after(due - now),
                None => {}
            }
            true
        });
    }
}

#[cfg(test)]
#[path = "refile_tests.rs"]
mod tests;
