//! SMPTE timecode (roadmap A098) and frame snapping (A128): `hh:mm:ss:ff` at 24, 25, 29.97 (drop
//! and non-drop), 30 and 59.94 frames a second, from a sample position and back.
//!
//! The model: a *timecode frame* is numbered from 0 at the start of the file and lasts
//! `den / num` seconds (`num / den` is the true frame rate: 30000/1001 for 29.97). Sample frame `s`
//! at `rate` Hz lies in timecode frame `floor(s * num / (den * rate))`, and that timecode frame
//! begins at the first sample frame `ceil(n * den * rate / num)`. Everything is integer maths
//! (`u128` inside), so a long file does not drift.
//!
//! The label of timecode frame `n` counts `nominal` frames to the labelled second (24, 25, 30, 60).
//! At 29.97 the true rate is a little under 30, so non-drop timecode slowly runs behind the clock;
//! drop-frame fixes the labels (never the pictures): it skips the numbers 0 and 1 at the start of
//! every minute except each tenth minute, which saves 2 x 9 = 18 numbers in 10 minutes
//! (10 x 60 x 30 - 18 = 17,982 timecode frames, the true count of a ten-minute span at 29.97).
//! 59.94 is non-drop here.

mod format;
mod frames;
mod label;
mod rate;
#[cfg(test)]
mod tests;

pub use rate::{CUSTOM_DEFAULT_FPS, CUSTOM_MAX_FPS, CUSTOM_MIN_FPS, SmpteRate};
