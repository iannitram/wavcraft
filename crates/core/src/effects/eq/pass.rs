//! High-Pass and Low-Pass quick Butterworth cut filters (12 or 24 dB/oct).

use std::io;

use soundcraft_dsp::biquad::{Biquad, FilterType};

use super::super::{Effect, EffectStream, ParamDesc, Run, RunContext};
use super::common::{BUTTERWORTH_2, Chains, rate};

/// Butterworth Q values of the two sections of a 24 dB/oct (fourth order) filter.
const BUTTERWORTH_4: [f32; 2] = [0.541_196_1, 1.306_563];

const SLOPES: &[&str] = &["12", "24"];

/// Design a 12 dB/oct (2nd-order) or 24 dB/oct (4th-order) Butterworth cut-filter chain.
fn cut_chain(kind: FilterType, cutoff: f64, slope: f64, sr: f32) -> Vec<Biquad> {
    let qs: &[f32] = if slope >= 1.0 { &BUTTERWORTH_4 } else { &[BUTTERWORTH_2] };
    qs.iter().map(|&q| Biquad::design(kind, cutoff as f32, q, 0.0, sr)).collect()
}

/// Instantiate per-channel Butterworth cut-filter chains from cutoff and slope parameters.
fn cut_chains(kind: FilterType, params: &[f64], channels: usize, sr: f32) -> Chains {
    let (cutoff, slope) = (params[0], params[1]);
    Chains::new(channels, move || cut_chain(kind, cutoff, slope, sr))
}

/// High-pass quick filter: cuts below the cutoff at 12 or 24 dB per octave.
pub struct HighPass;

impl Effect for HighPass {
    /// Return the stable effect identifier (`"high_pass"`).
    fn id(&self) -> &'static str {
        "high_pass"
    }
    /// Return the display name (`"High-Pass Filter"`).
    fn name(&self) -> &'static str {
        "High-Pass Filter"
    }
    /// Return the cutoff frequency and 12/24 dB/oct slope parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        const P: &[ParamDesc] =
            &[ParamDesc::frequency("cutoff", "Cutoff", 20.0, 20000.0, 80.0), ParamDesc::choice("slope", "Slope (dB/oct)", SLOPES, 0)];
        P
    }
    /// Start an offline High-Pass Filter run.
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(cut_chains(FilterType::HighPass, params, ctx.channels.len(), rate(ctx)))))
    }
    /// Create a real-time Effects Rack High-Pass Filter stream.
    fn stream(&self, params: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if params.len() != 2 {
            return Ok(None);
        }
        Ok(Some(Box::new(cut_chains(FilterType::HighPass, params, channels, rate as f32))))
    }
    /// Reject stateless processing because the high-pass filter requires sample rate and biquad state.
    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "High-Pass Filter needs the sample rate: run it through effects::apply"))
    }
}

/// Low-pass quick filter: cuts above the cutoff at 12 or 24 dB per octave.
pub struct LowPass;

impl Effect for LowPass {
    /// Return the stable effect identifier (`"low_pass"`).
    fn id(&self) -> &'static str {
        "low_pass"
    }
    /// Return the display name (`"Low-Pass Filter"`).
    fn name(&self) -> &'static str {
        "Low-Pass Filter"
    }
    /// Return the cutoff frequency and 12/24 dB/oct slope parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        const P: &[ParamDesc] =
            &[ParamDesc::frequency("cutoff", "Cutoff", 20.0, 20000.0, 12000.0), ParamDesc::choice("slope", "Slope (dB/oct)", SLOPES, 0)];
        P
    }
    /// Start an offline Low-Pass Filter run.
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(cut_chains(FilterType::LowPass, params, ctx.channels.len(), rate(ctx)))))
    }
    /// Create a real-time Effects Rack Low-Pass Filter stream.
    fn stream(&self, params: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if params.len() != 2 {
            return Ok(None);
        }
        Ok(Some(Box::new(cut_chains(FilterType::LowPass, params, channels, rate as f32))))
    }
    /// Reject stateless processing because the low-pass filter requires sample rate and biquad state.
    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "Low-Pass Filter needs the sample rate: run it through effects::apply"))
    }
}
