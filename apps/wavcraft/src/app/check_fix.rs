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
    /// Why no fix can start now, or `None`: the one rule `CHECK fix` refuses by and the panel's
    /// Fix button is disabled by. Row-specific refusals (no such row, no fix for it) are not here.
    pub(super) fn fix_blocked(&self) -> Option<String> {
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
        if self.check_run.report().is_none() {
            return Some("ERR CHECK fix needs a finished check".to_string());
        }
        if self.check_run.is_stale(self.editor.as_ref().map(|e| e.history.current())) {
            return Some("ERR CHECK fix: the list is stale, run CHECK run again".to_string());
        }
        None
    }

    /// Start fixing finding `row_index` of the list. The answer is `OK` (the job runs; poll
    /// `STATE`/`CHECK state`) or `ERR ...`. `finish_job` lands the step and `finish_check_fix` the list.
    pub(super) fn check_fix(&mut self, row_index: Option<usize>, ctx: &egui::Context) -> String {
        if let Some(why) = self.fix_blocked() {
            return why;
        }
        let Some(report) = self.check_run.report() else {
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
        let job = jobs::Job::spawn_with(base, suggestion.label, Some(wake), move |doc, cancel, progress| {
            #[cfg(test)]
            tests_hold::wait(hold.as_ref());
            fix::apply_with_progress(doc, &suggestion, crossfades, cancel, progress)
        });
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

/// Test hook: a gate the next `CHECK fix` job waits at before it starts its work, so a test can
/// cancel the job (or look at the app) while it has certainly not begun. Per thread, so tests do
/// not see each other's.
#[cfg(test)]
pub(super) mod tests_hold {
    use std::cell::RefCell;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    thread_local! {
        static GATE: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
    }

    /// Hold the next fix job until the returned flag is set to true.
    pub(crate) fn set() -> Arc<AtomicBool> {
        let gate = Arc::new(AtomicBool::new(false));
        GATE.with(|g| *g.borrow_mut() = Some(gate.clone()));
        gate
    }

    pub(super) fn take() -> Option<Arc<AtomicBool>> {
        GATE.with(|g| g.borrow_mut().take())
    }

    pub(super) fn wait(gate: Option<&Arc<AtomicBool>>) {
        if let Some(gate) = gate {
            while !gate.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
    }
}
