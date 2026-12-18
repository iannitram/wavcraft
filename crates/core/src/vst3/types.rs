use std::time::Duration;

/// A rack slot's effect text starts with this for a hosted plugin.
pub const PREFIX: &str = "vst3:";
/// The command-line flag that makes the app act as a scan worker for one bundle.
pub const WORKER_FLAG: &str = "--vst3-scan";
/// Starts every result line of a worker.
pub const WORKER_TAG: &str = "WAVCRAFT-VST3";
/// How long one bundle may take to report before its worker is killed.
pub const BUNDLE_TIMEOUT: Duration = Duration::from_secs(10);

/// One plugin (an audio effect class) a scan found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// `vst3:<32 hex digits>`.
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub path: String,
}

/// What a scan found.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ScanReport {
    pub plugins: Vec<Found>,
    /// Bundles that hung, crashed or could not be read, with the reason.
    pub skipped: Vec<String>,
}
