//! `CHECK fix <row>` and the panel's Fix button (K4.8): run the row's suggested fix on the open
//! document as a background job (`jobs::Job`, the same slot, progress and cancel as the other
//! edits), one History step when it lands, then hand the list on as `check::list::after_fix`. The
//! list is stale (see `CheckRun::is_stale`) when history moves any other way.

use std::sync::Arc;

use wavcraft_core::check::{Report, fix, list};
use wavcraft_core::jobs;

use super::{Running, Selection, WaveApp};

/// What `finish_job` does for a fix job once its step is in History.
pub(super) struct PendingFix {
    /// The list for the document after the fix.
    next: Report,
    /// Where the cursor goes after a Delete.
    cursor: Option<usize>,
}

/// The panel's Fix button per row: the fix's label, or `None` for a row with no fix. Row `i` here
/// is row `i` of `CHECK fix <i>` (both read `report.findings` in order).
pub(super) fn fix_labels(report: &Report) -> Vec<Option<&'static str>> {
    report.findings.iter().map(|f| fix::suggest(f).map(|s| s.label)).collect()
}

impl WaveApp {
    /// Start fixing finding `row_index` of the list. The answer is `OK` (the job runs; poll
    /// `STATE`/`CHECK state`) or `ERR ...`. `finish_job` lands the step and `finish_check_fix` the list.
    pub(super) fn check_fix(&mut self, row_index: Option<usize>, ctx: &egui::Context) -> String {
        if self.editor.is_none() || self.doc.is_none() {
            return "ERR CHECK fix needs a file open".to_string();
        }
        if self.running.is_some() || self.saving.is_some() || self.rebuilding.is_some() || self.opening.is_some() {
            return "ERR wait for the current job to finish".to_string();
        }
        if let Some(why) = self.edit_lock() {
            return format!("ERR {why}");
        }
        if self.check_run.running() {
            return "ERR CHECK fix: a scan is running".to_string();
        }
        let Some(report) = self.check_run.report() else {
            return "ERR CHECK fix needs a finished check".to_string();
        };
        if self.check_run.is_stale(self.editor.as_ref().map(|e| e.history.current())) {
            return "ERR CHECK fix: the list is stale, run CHECK run again".to_string();
        }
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
        let job =
            jobs::Job::spawn_with(base, suggestion.label, Some(wake), move |doc, cancel, _progress| fix::apply(doc, &suggestion, crossfades, cancel));
        self.running = Some(Running { job, fix: Some(PendingFix { next, cursor }) });
        self.halt_play();
        self.check_row = None;
        self.error = None;
        self.notice = None;
        "OK".to_string()
    }

    /// The fix's step is now current: the list is the adopted one.
    pub(super) fn finish_check_fix(&mut self, fix: PendingFix) {
        let Some(editor) = self.editor.as_ref() else { return };
        self.check_run.adopt(editor.history.current().clone(), fix.next);
        if let Some(at) = fix.cursor {
            self.selection = Selection::at(at);
        }
        self.check_row = None;
    }
}
