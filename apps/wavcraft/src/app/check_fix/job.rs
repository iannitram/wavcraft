//! Readiness checks and background job lifecycle for `CHECK fix`.

use std::sync::Arc;

use wavcraft_core::check::{fix, list};
use wavcraft_core::jobs;

use crate::app::{Running, Selection, WaveApp};

#[cfg(test)]
use super::tests_hold;
use super::{Ab, PendingFix};

impl WaveApp {
    /// Why no fix can start now, or `None`: the one rule `CHECK fix` refuses by and the panel's
    /// Fix button is disabled by. Row-specific refusals (no such row, no fix for it) are not here.
    pub(in crate::app) fn fix_blocked(&self) -> Option<String> {
        if self.editor.is_none() || self.doc.is_none() {
            return Some("ERR CHECK fix needs a file open".to_string());
        }
        if self.running.is_some() || self.saving.is_some() || self.rebuilding.is_some() || self.opening.is_some() {
            return Some("ERR wait for the current job to finish".to_string());
        }
        if let Some(why) = self.edit_lock() {
            return Some(format!("ERR {why}"));
        }
        if self.check_run.running() {
            return Some("ERR CHECK fix: a scan is running".to_string());
        }
        if self.check_run.report_for(self.doc_id).is_none() {
            return Some("ERR CHECK fix needs a finished check".to_string());
        }
        if self.check_run.stale_for(self.doc_id, self.editor.as_ref().map(|e| e.history.current())) {
            return Some("ERR CHECK fix: the list is stale, run CHECK run again".to_string());
        }
        None
    }

    /// Start fixing finding `row_index` of the list. The answer is `OK` (the job runs; poll
    /// `STATE`/`CHECK state`) or `ERR ...`. `finish_job` lands the step and `finish_check_fix` the list.
    pub(in crate::app) fn check_fix(&mut self, row_index: Option<usize>, ctx: &egui::Context) -> String {
        if let Some(why) = self.fix_blocked() {
            return why;
        }
        let Some(report) = self.check_run.report_for(self.doc_id) else {
            return "ERR CHECK fix needs a finished check".to_string();
        };
        let Some((row, finding)) = row_index.and_then(|i| report.findings.get(i).map(|f| (i, f))) else {
            let last = report.findings.len().checked_sub(1).map_or_else(|| "-1".to_string(), |i| i.to_string());
            return format!("ERR CHECK fix <row>, 0 to {last}");
        };
        let Some(suggestion) = fix::suggest(finding) else {
            return format!("ERR CHECK fix: no fix for row {row}");
        };
        let Some(editor) = self.editor.as_ref() else { return "ERR no file is open".to_string() };
        // A Delete takes its range out; any other fix leaves the length, so nothing moves.
        let start = suggestion.range.start;
        let (removed, cursor) = match suggestion.operation {
            fix::Operation::Delete => (suggestion.range.clone(), Some(start as usize)),
            _ => (start..start, None),
        };
        let next = list::after_fix(report, row, removed);
        let base = editor.history.current().clone();
        let crossfades = editor.crossfades;
        let wake: Arc<dyn Fn() + Send + Sync> = {
            let ctx = ctx.clone();
            Arc::new(move || ctx.request_repaint())
        };
        #[cfg(test)]
        let hold = tests_hold::take();
        let before = base.clone();
        let job = jobs::Job::spawn_with(base, suggestion.label, Some(wake), move |doc, cancel, progress| {
            #[cfg(test)]
            tests_hold::wait(hold.as_ref());
            fix::apply_with_progress(doc, &suggestion, crossfades, cancel, progress)
        });
        self.running = Some(Running { job, fix: Some(PendingFix { next, cursor, before }) });
        self.sync_ab();
        self.halt_play();
        self.check_row = None;
        self.error = None;
        self.notice = None;
        "OK".to_string()
    }

    /// The fix's step is now current: the list is the adopted one.
    pub(in crate::app) fn finish_check_fix(&mut self, fix: PendingFix) {
        let Some(editor) = self.editor.as_ref() else { return };
        let after = editor.history.current().clone();
        self.check_run.adopt(after.clone(), fix.next);
        let delete_at = fix.cursor.map(|at| at as u64);
        self.ab = Some(Ab { doc_id: self.doc_id, before: fix.before, after, delete_at, on_before: false });
        if let Some(at) = fix.cursor {
            self.selection = Selection::at(at);
        }
        self.check_row = None;
    }
}
