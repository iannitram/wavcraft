//! Peak level meters (f26, roadmap A213): what the player sends, as dBFS bars with peak hold and
//! a clip light.
//!
//! Two halves, so the audio thread never waits for the window:
//! - [`LevelTap`]: the audio callback records the largest sample magnitude it sent on each of the
//!   first two channels with one lock-free `fetch_max` per channel per callback. No lock, no
//!   allocation. It also carries energy (a sum of squares and a frame count) for the RMS reading.
//! - [`Levels`]: the window takes those peaks once a frame ([`LevelTap::take`]) and feeds them,
//!   with the time since the last frame, to soundcraft-dsp's `PeakMeter` per channel (instant
//!   attack, 20 dB/s fall, peak hold, clip latch).

/// How long the peak-hold tick stays before it falls, in seconds.
pub const HOLD_SECS: f32 = 1.5;
/// How far down the bars go, dBFS.
pub const FLOOR_DB: f32 = -60.0;
/// The level a channel with no signal ever seen reports for its static peak, dBFS.
pub const SILENT_DB: f32 = -120.0;
/// Longest hold time that can be set, seconds.
pub const MAX_HOLD_SECS: f32 = 60.0;
/// A channel's meter can have this many frames of rate to turn a frame's duration into samples.
const METER_RATE: f32 = 48_000.0;

mod meter;
/// RMS reading beside the peak meter (A217); a separate file so the peak code stays untouched.
pub mod rms;
mod tap;
#[cfg(test)]
mod tests;

pub use meter::{Levels, PeakMode, Reading};
pub use tap::LevelTap;
