//! Background VST3 plugin scanning and the `VST3` control command for [`RackPanel`].

use super::RackPanel;

impl RackPanel {
    /// The folders to scan for VST3 plugins: `WAVCRAFT_VST3_PATH` (a list, for tests) or the
    /// standard ones.
    fn vst3_dirs() -> Vec<std::path::PathBuf> {
        match std::env::var_os("WAVCRAFT_VST3_PATH") {
            Some(v) => std::env::split_paths(&v).collect(),
            None => wavcraft_core::vst3::default_dirs(),
        }
    }

    /// Start scanning in the background (worker processes, one per bundle, with a timeout).
    pub fn start_scan(&mut self) -> Result<(), String> {
        if self.scan.is_some() {
            return Err("a scan is already running".to_string());
        }
        let exe = std::env::current_exe().map_err(|e| format!("cannot find the app's own executable: {e}"))?;
        let dirs = Self::vst3_dirs();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(wavcraft_core::vst3::scan_with(&exe, &dirs, wavcraft_core::vst3::BUNDLE_TIMEOUT));
        });
        self.scan = Some(rx);
        self.scans += 1;
        Ok(())
    }

    /// A scan that runs until the returned sender answers or is dropped, with no worker.
    #[cfg(test)]
    pub(crate) fn pretend_scan(&mut self) -> std::sync::mpsc::Sender<wavcraft_core::vst3::ScanReport> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.scan = Some(rx);
        self.scans += 1;
        tx
    }

    /// Which scan is running, counted from the first.
    pub fn scan_serial(&self) -> Option<u64> {
        self.scan.as_ref().map(|_| self.scans)
    }

    /// Stop waiting for the running scan and drop its result.
    pub fn drop_scan(&mut self) {
        self.scan = None;
    }

    /// Take a finished scan's result, if there is one.
    pub fn poll_scan(&mut self) {
        let Some(rx) = &self.scan else { return };
        match rx.try_recv() {
            Ok(report) => {
                log::info!("VST3 scan: {} plugin(s), {} skipped", report.plugins.len(), report.skipped.len());
                for s in &report.skipped {
                    log::warn!("VST3 scan skipped {s}");
                }
                wavcraft_core::vst3::set_found(report.plugins);
                self.skipped = report.skipped;
                self.scan = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.scan = None,
        }
    }

    /// `VST3 scan` starts a scan; `VST3 list` says whether one is running, then the plugins found.
    pub fn vst3_command(&mut self, rest: &str) -> String {
        self.poll_scan();
        match rest.trim() {
            "scan" => match self.start_scan() {
                Ok(()) => "OK scanning=1".to_string(),
                Err(e) => format!("ERR {e}"),
            },
            "list" | "" => {
                let found = wavcraft_core::vst3::found();
                let names: Vec<String> = found.iter().map(|f| format!("{} [{}]", f.name, f.vendor)).collect();
                format!(
                    "OK scanning={} count={} skipped={} plugins={}",
                    u8::from(self.scan.is_some()),
                    found.len(),
                    self.skipped.len(),
                    names.join("; ")
                )
            }
            _ => "ERR VST3 scan|list".to_string(),
        }
    }
}
