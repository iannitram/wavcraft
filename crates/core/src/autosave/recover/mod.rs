//! Crash-recovery scanning, adoption, and discard helpers for stale autosave sessions.

mod error;
mod restore;
mod scan;

pub use error::RecoverError;
pub use restore::{Recovered, discard, recover};
pub use scan::{JournalInfo, Recoverable, recoverable_sessions};

#[cfg(test)]
mod tests;
