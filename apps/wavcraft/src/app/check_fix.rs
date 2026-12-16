//! `CHECK fix <row>` and the panel's Fix button (K4.8): run the row's suggested fix on the open
//! document as one History step, then hand the list on as `check::list::after_fix`. The list is
//! stale (see `CheckRun::is_stale`) when history moves any other way.

use std::sync::atomic::AtomicBool;

use wavcraft_core::check::{fix, list};

use super::{Selection, WaveApp};

impl WaveApp {
    /// Fix finding `row_index` of the list. The answer is `OK steps=<n> findings=<n>` or `ERR ...`.
    pub(super) fn check_fix(&mut self, row_index: Option<usize>, ctx: &egui::Context) -> String {
        if self.editor.is_none() || self.doc.is_none() {
            return "ERR CHECK fix needs a file open".to_string();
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
        if self.running.is_some() || self.saving.is_some() {
            return "ERR wait for the current job to finish".to_string();
        }
        if let Some(why) = self.edit_lock() {
            return format!("ERR {why}");
        }
        let Some(editor) = self.editor.as_mut() else { return "ERR no file is open".to_string() };
        let edit = match fix::apply(editor.history.current(), &suggestion, editor.crossfades, &AtomicBool::new(false)) {
            Ok(edit) => edit,
            Err(e) => return format!("ERR {e}"),
        };
        // A Delete takes its range out; any other fix leaves the length, so nothing moves.
        let start = suggestion.range.start;
        let removed = match suggestion.operation {
            fix::Operation::Delete => suggestion.range.clone(),
            _ => start..start,
        };
        let is_delete = matches!(suggestion.operation, fix::Operation::Delete);
        let next = list::after_fix(report, row, removed);
        editor.history.push_edit(edit);
        let state = editor.history.current().clone();
        self.check_run.adopt(state, next);
        if is_delete {
            self.selection = Selection::at(start as usize);
        }
        self.check_row = None;
        self.error = None;
        self.notice = Some(format!("{}: done", suggestion.label));
        self.rebuild(ctx);
        let steps = self.editor.as_ref().map_or(0, |e| e.history.steps().len());
        let findings = self.check_run.report().map_or(0, |r| r.findings.len());
        format!("OK steps={steps} findings={findings} stale=0")
    }
}
