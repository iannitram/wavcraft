//! Downmixing functions for audio processing.

mod gains;
mod stream;

pub use gains::{MIX_GAIN, NORMALISE_GAIN, downmix_51_to_stereo, downmix_51_to_stereo_raw};
pub use stream::downmix_51_interleaved;

#[cfg(test)]
mod tests;
