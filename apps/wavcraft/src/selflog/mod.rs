//! The app's own log (`SELF-LOGGING.md`, contract A and D): every run writes
//! `<config folder>/logs/wavcraft.log`, a new file each start with the two before it kept as
//! `wavcraft.1.log` and `wavcraft.2.log`, capped at 16 MiB. craft-log wraps it: the build line
//! first, the `CRAFT_LOG` filter (`CRAFT_LOG=debug` is our own crates at debug, everything else at
//! warn), repeated lines collapsed, the last 200 lines kept for a crash file, and a panic writes
//! `crash-<UTC stamp>.txt` beside the log.
//!
//! Until this, the app had no logger: its `log::warn!` lines went nowhere.

mod file_log;
mod rotation;
#[cfg(test)]
mod unit_tests;

use std::fs::File;
use std::path::PathBuf;
use std::sync::OnceLock;

use craft_log::filter::Filter;

use self::file_log::FileLog;
use self::rotation::{log_dir, open_fresh};

/// The app's version carries the build's commit hash (`WAVCRAFT_COMMIT`, from `build.rs`), so the
/// craft-log startup line names the exact build: `wavcraft 0.1.0+abc1234 (commit …, …)`.
pub const APP: craft_log::App = craft_log::App {
    name: "wavcraft",
    version: concat!(env!("CARGO_PKG_VERSION"), "+", env!("WAVCRAFT_COMMIT")),
    ours: "wavcraft",
    default_filter: "warn,wavcraft=info",
};

/// Install the logger and the crash hook. Returns the log file's path; `None` when the folder
/// can't be made (the app then runs without a log, as before, and says so on standard error).
pub fn install() -> Option<PathBuf> {
    let dir = log_dir()?;
    let path = match open_fresh(&dir) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("wavcraft: no log file in {}: {e}", dir.display());
            return None;
        }
    };
    let (spec, _) = APP.filter_spec();
    let filter = Filter::parse(&spec);
    let max = filter.max();
    let file = match File::create(&path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("wavcraft: no log file at {}: {e}", path.display());
            return None;
        }
    };
    static LOGGER: OnceLock<FileLog> = OnceLock::new();
    let inner = LOGGER.get_or_init(|| FileLog::new(filter, file));
    if !craft_log::install_wrapped(&APP, inner, max) {
        return None;
    }
    craft_log::set_log_path(Some(path.clone()));
    craft_log::crash::install_hook(APP, dir);
    log::info!(target: "wavcraft", "log file {}", path.display());
    Some(path)
}
