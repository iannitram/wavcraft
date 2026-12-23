//! The journals of documents that are not the current one: those left with a write unfinished,
//! failing or not yet made, and those saved while parked. Each is written on its own writer,
//! reported and retried like the current one's.

use std::path::{Path, PathBuf};
use std::time::Instant;

use wavcraft_core::autosave::{Autosaver, JOURNAL_FILE, Snapshot};
use wavcraft_core::doc::history::History;
use wavcraft_core::save::KeptType;

use super::Recovery;
use super::retry::Retry;
use super::track::PENDING_POLL;

/// One journal that may still have to be brought up to date.
pub(super) struct Refile {
    pub(super) dir: PathBuf,
    pub(super) path: PathBuf,
    pub(super) kept: Option<KeptType>,
    pub(super) saver: Autosaver,
    pub(super) retry: Retry,
    /// The history last handed to the writer ([`Snapshot::signature`]).
    pub(super) sig: Option<(usize, usize, usize, usize, usize)>,
}

impl Recovery {
    /// Bring the journal of a document that is not the current one up to date after it was saved
    /// to `path`. Nothing for a document that has no journal and none on the way.
    pub fn refile(&mut self, history: &History, path: &Path, kept: Option<KeptType>) {
        let dir = history.current().store().dir();
        if !self.refiles.iter().any(|r| r.dir == dir) && !dir.join(JOURNAL_FILE).exists() {
            return;
        }
        self.hand_over(history, path, kept);
    }

    /// Write the journal of a parked document that just gained unsaved work (a finished
    /// transcript), whether or not it has one yet. Nothing with Auto Save off.
    pub fn journal_parked(&mut self, history: &History, path: &Path, kept: Option<KeptType>) {
        if !self.enabled {
            return;
        }
        // The window may not have left it yet: two writers must not share a folder.
        if self.saver.as_ref().is_some_and(|(d, _)| d == history.current().store().dir()) {
            self.stop();
        }
        self.hand_over(history, path, kept);
    }

    /// Hand `history` to the writer of its journal, parked from now on.
    fn hand_over(&mut self, history: &History, path: &Path, kept: Option<KeptType>) {
        let store = history.current().store();
        let parked = self.take_refile(store.dir());
        let (saver, mut retry) = match parked {
            Some(r) => (r.saver, r.retry),
            None => (Autosaver::start(store), Retry::default()),
        };
        saver.offer(Snapshot::of(history).with_file(path, kept));
        retry.due = None;
        let sig = Some(Snapshot::signature(history));
        self.refiles.push(Refile { dir: store.dir().to_path_buf(), path: path.to_path_buf(), kept, saver, retry, sig });
    }

    /// The parked writer of the journal in `dir`, to be carried on by the caller.
    pub(super) fn take_refile(&mut self, dir: &Path) -> Option<Refile> {
        let at = self.refiles.iter().position(|r| r.dir == dir)?;
        Some(self.refiles.remove(at))
    }

    /// Called every frame. `parked`: the history of the document with that session folder, while
    /// it is open and not current. Written journals and closed documents are let go, but not
    /// before their write is over, so dropping one never waits for the disk. With Auto Save off,
    /// what is unwritten is kept, silently, until it is on again.
    pub fn tend_refiles<'a>(&mut self, parked: impl Fn(&Path) -> Option<&'a History>, ctx: &egui::Context) {
        let (enabled, reports, now) = (self.enabled, &mut self.reports, Instant::now());
        self.refiles.retain_mut(|r| {
            let stats = r.saver.stats();
            if stats.pending() {
                ctx.request_repaint_after(PENDING_POLL);
                return true;
            }
            let Some(history) = parked(&r.dir) else {
                reports.extend(r.retry.give_up());
                return false;
            };
            r.retry.observe(stats.failed, stats.written, r.saver.last_error(), now);
            let sig = Some(Snapshot::signature(history));
            let behind = r.sig != sig;
            if !enabled {
                reports.extend(r.retry.give_up());
                return behind || r.retry.due.is_some();
            }
            reports.extend(r.retry.report.take());
            match r.retry.due {
                Some(due) if due > now => ctx.request_repaint_after(due - now),
                None if !behind => return false,
                _ => {
                    r.saver.offer(Snapshot::of(history).with_file(&r.path, r.kept));
                    (r.sig, r.retry.due) = (sig, None);
                    ctx.request_repaint_after(PENDING_POLL);
                }
            }
            true
        });
    }
}

#[cfg(test)]
#[path = "leave_tests.rs"]
mod leave_tests;
#[cfg(test)]
#[path = "refile_tests.rs"]
mod tests;
