//! What Auto Save and recovery tell the owner: journal failures in the status line, where other
//! errors are shown, and what a recovery could not bring back.

use super::WaveApp;

impl WaveApp {
    /// Show a journal failure once; take it down when the journal is written again. Also looks
    /// after the journals of documents saved while they were not current.
    pub(super) fn report_autosave(&mut self, ctx: &egui::Context) {
        let docs = &self.docs;
        let parked = |dir: &std::path::Path| {
            let mut editors = docs.parked().iter().filter_map(|s| s.editor.as_ref());
            editors.find(|e| e.history.current().store().dir() == dir).map(|e| &e.history)
        };
        self.recovery.tend_refiles(parked, ctx);
        self.recovery.tell(&mut self.error);
    }

    /// Say that the work is back, and as an error what of it (`lost`) is not.
    pub(super) fn report_recovered(&mut self, how: &str, lost: &[&str]) {
        self.notice = Some(format!("Recovered the unsaved work ({how})"));
        if !lost.is_empty() {
            let lost = lost.join(", ");
            self.error = Some(format!("Recovered, but not everything: {lost} could not be restored."));
        }
    }
}

#[cfg(test)]
#[path = "autosave_status_tests.rs"]
mod tests;
