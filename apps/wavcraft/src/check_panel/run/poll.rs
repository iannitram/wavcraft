//! Polling finished background Episode Check scans into [`CheckRun`].

use std::sync::mpsc::TryRecvError;

use super::{CheckRun, Checked};

impl CheckRun {
    /// Take a finished scan's result (call every frame). True when a run ended this call.
    pub fn poll(&mut self) -> bool {
        let Some(job) = &self.job else { return false };
        match job.result.try_recv() {
            Ok(Ok(Some((report, loudness)))) => {
                if let Some(j) = self.job.take() {
                    log::info!(target: "wavcraft", "episode check: {} findings{}", report.findings.len(), if report.truncated { " (truncated)" } else { "" });
                    self.checked = Some(Checked { state: j.state, report, loudness });
                }
            }
            Ok(Ok(None)) => self.job = None,
            Ok(Err(e)) => {
                self.job = None;
                self.error = Some(format!("Episode Check: {e}"));
            }
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                self.error = Some("Episode Check: the scan stopped unexpectedly".to_string());
            }
        }
        true
    }
}
