//! Effects › Run Episode Check (K1): the scan runs on a worker thread, streamed from the
//! document's store (never the whole file in memory), with progress and Cancel. The detectors are
//! in `wavcraft_core::check`. The window drives a [`CheckRun`] the way it drives the Sample
//! Statistics scan in statspanel.rs.

mod list;
mod run;
#[cfg(test)]
#[path = "check_panel_tests.rs"]
mod tests;

pub use list::{findings_list, summary_box};
pub use run::CheckRun;
