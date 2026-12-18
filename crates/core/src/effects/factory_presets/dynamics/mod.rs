//! Dynamics, level, and compressor factory presets.

mod compressors;
mod levels;
mod multiband;

pub(super) use compressors::{dynamics, single_band_and_tube};
pub(super) use levels::{amplify, deesser, hard_limiter, speech_leveler};
pub(super) use multiband::multiband_compressor;
