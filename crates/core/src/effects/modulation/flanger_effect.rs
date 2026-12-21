//! Stereo Flanger effect with swept cubic-interpolated comb delay and optional half-delay tap.

mod run;

use std::io;

use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};
use run::FlangerRun;

pub mod flanger {
    pub const INITIAL: usize = 0;
    pub const FINAL: usize = 1;
    pub const PHASING: usize = 2;
    pub const FEEDBACK: usize = 3;
    pub const RATE: usize = 4;
    pub const INVERTED: usize = 5;
    pub const SPECIAL: usize = 6;
    pub const SINE: usize = 7;
    pub const MIX: usize = 8;
}

pub struct Flanger;

const FLANGER_PARAMS: [ParamDesc; 9] = [
    ParamDesc::time("initial_ms", "Initial Delay Time", 0.0, 20.0, 0.0, "ms"),
    ParamDesc::time("final_ms", "Final Delay Time", 0.0, 20.0, 4.16, "ms"),
    ParamDesc::number("phasing", "Stereo Phasing", 0.0, 360.0, 28.0, "°"),
    ParamDesc::percent("feedback", "Feedback", 0.0, 100.0, 60.0),
    ParamDesc::number("rate", "Modulation Rate", 0.01, 60.0, 0.232, "Hz"),
    ParamDesc::choice("inverted", "Inverted", &["off", "on"], 0),
    ParamDesc::choice("special", "Special Effects", &["off", "on"], 0),
    ParamDesc::choice("sine", "Sinusoidal", &["off", "on"], 0),
    ParamDesc::percent("mix", "Mix", 0.0, 100.0, 40.0),
];

impl Effect for Flanger {
    /// Returns the stable machine identifier (`"flanger"`) for this effect.
    fn id(&self) -> &'static str {
        "flanger"
    }
    /// Returns the display name (`"Flanger"`) shown in the UI.
    fn name(&self) -> &'static str {
        "Flanger"
    }
    /// Returns the 9 Flanger parameter descriptors (delays in ms, phasing in degrees, rate in Hz, feedback/mix in %).
    fn parameters(&self) -> &'static [ParamDesc] {
        &FLANGER_PARAMS
    }
    /// Creates a stateful offline `Run` instance for `ctx.channels.len()` channels at `ctx.sample_rate` (Hz).
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(FlangerRun::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    /// Creates a real-time `EffectStream` for `channels` at `rate` (Hz); returns `Ok(None)` if `p.len() != 9`.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != FLANGER_PARAMS.len() {
            return Ok(None);
        }
        Ok(Some(Box::new(FlangerRun::new(p, channels, rate))))
    }
    /// Unsupported stateless entry point; always returns an error directing callers to `Effect::begin`.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Flanger runs through Effect::begin"))
    }
}
