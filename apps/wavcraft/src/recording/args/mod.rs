//! Recording arguments, limits, folder resolution, and macOS microphone permission messages.

mod folder;
mod parse;
mod permission;
#[cfg(test)]
mod unit_tests;

pub use folder::record_dir;
#[cfg(test)]
pub use folder::record_dir_from;
#[cfg(test)]
pub use parse::StartOpts;
pub use parse::{DEFAULT_PREROLL_MS, Max, parse_start_args};
pub use permission::{mic_blocked_hint, open_error_text};
