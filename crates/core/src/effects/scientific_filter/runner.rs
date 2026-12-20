//! Parameter descriptors, stateful per-channel runner, and `Effect` / `EffectStream` wiring
//! for the Scientific Filter.

use std::io;

use super::design::{Design, Sos};
use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub struct ScientificFilter;

static PARAMS: [ParamDesc; 11] = [
    ParamDesc::choice("type", "Type", &["Bessel", "Butterworth", "Chebychev", "Elliptical"], 0),
    ParamDesc::choice("mode", "Mode", &["LowPass", "HighPass", "BandPass", "BandStop"], 0),
    ParamDesc::frequency("cutoff_hz", "Cutoff", 1.0, 24000.0, 59.0),
    ParamDesc::frequency("high_cutoff_hz", "High Cutoff", 1.0, 24000.0, 61.0),
    ParamDesc::choice("by", "Set by", &["Order", "Transition Bandwidth"], 0),
    ParamDesc::number("order", "Order", 1.0, 80.0, 3.0, ""),
    ParamDesc::frequency("transition_hz", "Transition Bandwidth", 0.1, 10000.0, 7.37),
    ParamDesc::db("stop_attn_db", "Stop Attn", 1.0, 120.0, 10.0),
    ParamDesc::db("pass_ripple_db", "Pass ripple", 0.0, 6.0, 0.0),
    ParamDesc::db("gain_db", "Gain", -50.0, 50.0, 0.0),
    ParamDesc::frequency("high_width_hz", "High width", 0.1, 10000.0, 7.625),
];

pub(super) struct SciRun {
    design: Vec<Vec<Sos>>,
    gain: f64,
}

impl SciRun {
    /// Build a per-channel stateful runner cloned from the synthesized [`Design`].
    pub(super) fn new(p: &[f64], channels: usize, rate: u32) -> SciRun {
        let d = Design::new(p, f64::from(rate));
        SciRun { design: vec![d.sections.clone(); channels], gain: d.gain }
    }
    /// Stream every channel through its cascaded double-precision second-order sections and output gain.
    pub(super) fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        for ((i, o), secs) in input.iter().zip(output.iter_mut()).zip(self.design.iter_mut()) {
            for (x, y) in i.iter().zip(o.iter_mut()) {
                let mut v = f64::from(*x);
                for s in secs.iter_mut() {
                    v = s.tick(v);
                }
                *y = (v * self.gain) as f32;
            }
        }
    }
}

impl Run for SciRun {
    /// Process one offline chunk through the scientific filter cascade.
    fn process(&mut self, _f: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run(input, output);
        Ok(())
    }
}

impl EffectStream for SciRun {
    /// Process one live Effects Rack audio block without allocating.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run(input, output);
    }
    /// Zero all second-order section delay states across every channel.
    fn reset(&mut self) {
        for s in self.design.iter_mut().flatten() {
            s.z = [0.0; 2];
        }
    }
}

impl Effect for ScientificFilter {
    /// Return the stable effect identifier (`"scientific_filter"`).
    fn id(&self) -> &'static str {
        "scientific_filter"
    }
    /// Return the display name (`"Scientific Filter"`).
    fn name(&self) -> &'static str {
        "Scientific Filter"
    }
    /// Return the filter family, mode, cutoff, order/transition, ripple, and gain parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    /// Start an offline scientific filter run for `ctx`'s channel count and sample rate.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(SciRun::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    /// Create a real-time Effects Rack scientific filter stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(SciRun::new(p, channels, rate))))
    }
    /// Reject stateless processing because IIR sections retain delay state across chunks.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Scientific Filter runs through Effect::begin"))
    }
}
