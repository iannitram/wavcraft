//! `CHECK fix <row>` and the panel's Fix button (K4.8): run the row's suggested fix on the open
//! document as a background job (`jobs::Job`, the same slot, progress and cancel as the other
//! edits), one History step when it lands, then hand the list on as `check::list::after_fix`. The
//! list is stale (see `CheckRun::is_stale`) when history moves any other way.

mod job;
#[cfg(test)]
pub(super) mod tests_hold;

use wavcraft_core::check::{Report, fix};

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
