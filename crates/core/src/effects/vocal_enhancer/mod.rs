//! Vocal Enhancer, as Audition's: one choice of three modes (Low Tone, High Tone, Music), each a
//! fixed equalizer and compressor. Measured in Audition 2025 (2026-12) by running my own test
//! signals through each mode.
//!
//! - Low Tone cuts below about 110 Hz and lifts 2.8 kHz. High Tone cuts below about 200 Hz and
//!   lifts 4.7 kHz. Both add 4 dB of gain after a 5:1 compressor. The filters fit the recordings
//!   to 0.01 dB from 25 Hz to 19 kHz.
//! - Music dips 2.5 kHz to leave room for a voice and compresses lightly.
//! - The compressor looks 1 ms ahead, follows the louder channel and lets go in 50 ms. In the
//!   voice modes its detector reads no higher than full scale.
//!
//! - The voice modes soften sudden starts, over 10 to 40 ms (see `softener.rs`).
//!
//! What is not matched exactly: the softening is a fit, not Audition's own method, and Low Tone's
//! gain near 200 Hz, just under the threshold, is up to 0.9 dB off.

use std::io;

use super::compressors::{Ahead, Live};
use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

mod chain;
mod filter;
mod softener;
#[cfg(test)]
#[path = "vocal_enhancer_tests.rs"]
mod tests;

use chain::Chain;

/// The mode: 0 Low Tone, 1 High Tone, 2 Music.
pub const MODE: usize = 0;
pub const MODES: &[&str] = &["Low Tone", "High Tone", "Music"];

static PARAMS: [ParamDesc; 1] = [ParamDesc::choice("mode", "Mode", MODES, 0)];

pub struct VocalEnhancer;

impl Effect for VocalEnhancer {
    fn id(&self) -> &'static str {
        "vocal_enhancer"
    }
    fn name(&self) -> &'static str {
        "Vocal Enhancer"
    }
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Ahead::new(ctx, Box::new(Chain::new(p, ctx.channels.len(), ctx.sample_rate))))))
    }
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Live(Box::new(Chain::new(p, channels, rate))))))
    }
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Vocal Enhancer runs through Effect::begin"))
    }
}
