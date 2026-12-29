//! Center Channel Extractor, as Audition's: it splits a stereo signal, bin by bin, into what the
//! two channels share (the center) and the rest (the side), and sets the level of each.
//! Measured in Audition 2025 (2026-12) with panned, phase-shifted and independent noise through
//! the presets and two Crossover Bleed settings.
//!
//! Measured behaviour, which this reproduces:
//! - Blocks of FFT Size x Window Width samples, a new one every 1 / Overlays of that, with a
//!   Blackman-Harris window, padded with zeros to FFT Size. The blocks start at the beginning of
//!   the audio.
//! - Each bin gets one center share for both channels. By level it is 1 while the channels are
//!   within Amplitude Discrimination of each other and falls in a straight line to 0 over
//!   Amplitude Bandwidth more dB.
//! - The bin's gain is the larger of center share x center level and side share x side level.
//!   Outside the frequency range everything is side.
//!
//! Fitted rather than solved: how the share falls with the phase difference (Phase
//! Discrimination and Crossover Bleed). It matches sound that is in phase, and uncorrelated
//! sound closely. A channel shifted by one constant phase angle passes as center more easily in
//! Audition than here. High Voice spans 140 to 20000 Hz (measured in Audition 2025). Extract modes
//! other than Center and Spectral Decay Rate follow their descriptions and have not been measured.

use std::io;

use super::compressors::{Ahead, Live};
use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

mod extractor;
mod params;
#[cfg(test)]
#[path = "center_channel_tests.rs"]
mod tests;

pub use params::{
    AMP_BANDWIDTH, AMP_DISCRIMINATION, BLEED, CENTER_DB, DECAY, DELAY, END_HZ, EXTRACT, EXTRACTS, FFT_SIZE, FFT_SIZES, OVERLAYS, PAN, PHASE,
    PHASE_DISCRIMINATION, RANGE, RANGE_HZ, RANGES, SIDE_DB, START_HZ, WINDOW_WIDTH, range_hz,
};

use extractor::Extractor;
use params::PARAMS;

pub struct CenterChannel;

impl Effect for CenterChannel {
    fn id(&self) -> &'static str {
        "center_channel"
    }
    fn name(&self) -> &'static str {
        "Center Channel Extractor"
    }
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Ahead::new(ctx, Box::new(Extractor::new(p, ctx.channels.len(), ctx.sample_rate))))))
    }
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Live(Box::new(Extractor::new(p, channels, rate))))))
    }
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Center Channel Extractor runs through Effect::begin"))
    }
}
