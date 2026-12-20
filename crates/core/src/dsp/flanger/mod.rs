//! A mono flanger with a short sine-modulated delay and feedback. Delay stays within 0.1..10 ms, depth is 0..1,
//! feedback is 0..=0.95, rate is positive Hz, and mix is a 0..1 dry/wet blend; NaN values for depth, feedback,
//! and mix are treated as zero, while unusable rates disable modulation. Stereo and phase inversion deferred.

mod delay;
mod engine;

pub use delay::{MAX_DELAY_MS, MIN_DELAY_MS};
pub use engine::flanger;

#[cfg(test)]
mod tests;
