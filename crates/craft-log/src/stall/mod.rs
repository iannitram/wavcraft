//! The stall watch: listens to craft-stage scopes, warns when one passes [`STALL_AFTER`] (and
//! every [`STALL_EVERY`] after that) naming its current stage and the log file, and logs each
//! scope's total and per-stage times when it ends. It reports; it never cancels anything.

mod format;
mod listener;
mod watch;

#[cfg(test)]
mod tests;

use std::time::Duration;

pub use listener::start;
pub use watch::Watch;

/// A scope running this long gets its first warning.
pub const STALL_AFTER: Duration = Duration::from_secs(10);
/// Then one warning this often while it keeps running.
pub const STALL_EVERY: Duration = Duration::from_secs(30);
/// A scope that ends after at least this long logs its times at info (shorter ones at debug).
pub const INFO_AFTER: Duration = Duration::from_secs(1);
