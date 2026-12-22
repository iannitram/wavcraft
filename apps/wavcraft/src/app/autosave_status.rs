//! Auto Save failures in the status line, where other errors are shown.

use crate::recovery::Report;

use super::WaveApp;

impl WaveApp {
    /// Show a journal failure once; take it down when the journal is written again.
    pub(super) fn report_autosave(&mut self) {
        match self.recovery.take_report() {
            Some(Report::Failed(message)) => self.error = Some(message),
            Some(Report::Cleared(message)) if self.error.as_ref() == Some(&message) => self.error = None,
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "autosave_status_tests.rs"]
mod tests;
