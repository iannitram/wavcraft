//! Sample-rate conversion for playback: a windowed-sinc (Kaiser) interpolator that can be asked
//! for the file's signal at any fractional frame.
//!
//! It is stateless: output frame `n` of a run that starts at document frame `start` is the
//! signal at `start + n * in_rate / out_rate`, worked out from the integer `n` each time, so
//! nothing accumulates and a run of any length cannot drift. The player evaluates it in the audio
//! callback, straight out of its read-ahead ring of document frames (the kernel table is built
//! off the audio thread). Audition is a behaviour reference only; the maths is the textbook windowed sinc (own code, no dependency).
//!
//! [`Resampler::sample_with`] reads its input through a closure, so a player can interpolate
//! straight out of its read-ahead ring of document frames.
//!
//! When the rates match the resampler is the identity and copies frames exactly.

mod kernel;
mod quality;
mod resampler;
#[cfg(test)]
mod tests;

pub use quality::Quality;
pub use resampler::Resampler;
