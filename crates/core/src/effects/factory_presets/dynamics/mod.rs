//! Dynamics, level, and compressor factory presets.

mod levels;
mod multiband;
mod single_band;

pub(super) use levels::{amplify, deesser, dynamics, hard_limiter, speech_leveler};
pub(super) use multiband::multiband_compressor;
pub(super) use single_band::single_band_and_tube;
