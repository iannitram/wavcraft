//! Input metering (f56, roadmap A216, C033, C013): what an input stream hears, for the Levels
//! panel while nothing is recording and for the mic check.
//!
//! The input callback's side is [`InputTap::feed`]: a few atomic operations per callback, no lock
//! and no allocation. The window takes the per-channel peaks once a frame ([`InputTap::take_peaks`],
//! the same [`LevelTap`](crate::levels::LevelTap) the player uses) and, for a mic check, reads the
//! run's totals ([`InputTap::stats`]) when the time is up.
//!
//! [`FakeInput`] is a synthetic source (`WAVCRAFT_FAKE_INPUT=sine:440:-12`) so tests and scripted
//! runs never open a real input device (which on some systems asks for microphone permission).

mod fake;
mod stats;
mod tap;

#[cfg(test)]
mod tests;

/// A sample at or above this magnitude counts as clipped (shared with `stats::CLIP_LEVEL`).
pub use crate::stats::CLIP_LEVEL;
pub use fake::{FAKE_RATE, FakeInput};
pub use stats::{InputStats, QUIET_BELOW_DB, Verdict, to_db};
pub use tap::InputTap;
