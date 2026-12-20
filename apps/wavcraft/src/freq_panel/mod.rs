//! Window › Frequency Analysis: level against frequency for the cursor's moment, or the average
//! over a scanned selection (roadmap A309-A312). Read-only: it never changes the document.
//!
//! The spectrum under the cursor is one FFT, computed on the window's thread and cached until
//! the cursor, the settings or the document change. A scan of the selection runs on a worker
//! thread (it can be minutes of audio) with a progress bar and a Cancel button. Up to
//! [`MAX_HOLDS`] snapshots can be held and are drawn faintly behind the live curve; they live in
//! memory only.

mod cmd;
mod panel;
mod plot;
#[cfg(test)]
mod tests;

pub use cmd::control;
pub use panel::FreqPanel;

/// Snapshots that can be held at once; the oldest goes when a ninth is taken.
pub const MAX_HOLDS: usize = 8;
const DEFAULT_FFT: usize = 4096;
