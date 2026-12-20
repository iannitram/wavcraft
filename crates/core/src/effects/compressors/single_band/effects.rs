//! `Effect` trait implementations for Single-band Compressor and Tube-modeled Compressor.

use std::io;

use super::super::common::{Ahead, Live};
use super::dsp::CompCore;
use super::params::COMP_PARAMS;
use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub struct SingleBandCompressor;
pub struct TubeCompressor;

impl Effect for SingleBandCompressor {
    /// Return the stable effect identifier (`"single_band_compressor"`).
    fn id(&self) -> &'static str {
        "single_band_compressor"
    }
    /// Return the display name (`"Single-band Compressor"`).
    fn name(&self) -> &'static str {
        "Single-band Compressor"
    }
    /// Return the threshold, ratio, attack, release, and output-gain parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &COMP_PARAMS
    }
    /// Start an offline lookahead-compensated Single-band Compressor run.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Ahead::new(ctx, Box::new(CompCore::new(p, ctx.channels.len(), ctx.sample_rate))))))
    }
    /// Create a real-time Effects Rack Single-band Compressor stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Live(Box::new(CompCore::new(p, channels, rate))))))
    }
    /// Reject stateless processing because the compressor requires lookahead and gain-smoother state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Single-band Compressor runs through Effect::begin"))
    }
}

impl Effect for TubeCompressor {
    /// Return the stable effect identifier (`"tube_compressor"`).
    fn id(&self) -> &'static str {
        "tube_compressor"
    }
    /// Return the display name (`"Tube-modeled Compressor"`).
    fn name(&self) -> &'static str {
        "Tube-modeled Compressor"
    }
    /// Return the shared threshold, ratio, attack, release, and output-gain parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &COMP_PARAMS
    }
    /// Start an offline lookahead-compensated Tube-modeled Compressor run.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Ahead::new(ctx, Box::new(CompCore::new(p, ctx.channels.len(), ctx.sample_rate))))))
    }
    /// Create a real-time Effects Rack Tube-modeled Compressor stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Live(Box::new(CompCore::new(p, channels, rate))))))
    }
    /// Reject stateless processing because the tube compressor requires lookahead and gain-smoother state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Tube-modeled Compressor runs through Effect::begin"))
    }
}
