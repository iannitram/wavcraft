//! Four-band Linkwitz-Riley Multiband Compressor effect with output limiter.

mod dsp;
mod params;
#[cfg(test)]
mod tests;

use std::io;

use self::dsp::MultibandCore;
use self::params::MULTIBAND_PARAMS;
pub use self::params::multiband;
use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

struct MultibandRun(MultibandCore);

impl Run for MultibandRun {
    /// Process one offline chunk through the multiband compressor.
    fn process(&mut self, _f: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.0.run(input, output);
        Ok(())
    }
}

impl EffectStream for MultibandRun {
    /// Process one live Effects Rack audio block through the multiband compressor.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.0.run(input, output);
    }
    /// Clear all multiband crossover filters and dynamics states.
    fn reset(&mut self) {
        self.0.clear();
    }
}

pub struct MultibandCompressor;

impl Effect for MultibandCompressor {
    /// Return the stable effect identifier (`"multiband_compressor"`).
    fn id(&self) -> &'static str {
        "multiband_compressor"
    }
    /// Return the display name (`"Multiband Compressor"`).
    fn name(&self) -> &'static str {
        "Multiband Compressor"
    }
    /// Return the 40-parameter descriptor table for crossovers, 4 bands, and the output limiter.
    fn parameters(&self) -> &'static [ParamDesc] {
        &MULTIBAND_PARAMS
    }
    /// Start an offline Multiband Compressor run (up to 8 channels).
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        if ctx.channels.len() > 8 {
            return Err(io::Error::other("Multiband Compressor handles up to eight channels"));
        }
        Ok(Some(Box::new(MultibandRun(MultibandCore::new(p, ctx.channels.len(), ctx.sample_rate)))))
    }
    /// Create a real-time Effects Rack Multiband Compressor stream (up to 8 channels).
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if channels > 8 {
            return Err("Multiband Compressor handles up to eight channels".into());
        }
        Ok(Some(Box::new(MultibandRun(MultibandCore::new(p, channels, rate)))))
    }
    /// Reject stateless processing because crossover filters and band compressors retain state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Multiband Compressor runs through Effect::begin"))
    }
}
