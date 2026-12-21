//! Chorus/Flanger, with Audition's simplified controls: Mode (Chorus or Flanger), Speed, Width,
//! Intensity and Transience. Built from the published descriptions of the controls, not measured:
//! Speed is the sweep rate; Width how far the delay sweeps (Chorus: three voices around 20 ms,
//! up to 8 ms either way, spread across the stereo field; Flanger: one copy from 0.5 ms up to
//! 5.5 ms with 50 % feedback); Intensity how much of the copies is mixed in; Transience adds the
//! copies' sharp onsets (their difference from a 5 ms average) for a crisper sound.

mod run;

use std::io;

use run::CfRun;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub const MODE: usize = 0;
pub const SPEED: usize = 1;
pub const WIDTH: usize = 2;
pub const INTENSITY: usize = 3;
pub const TRANSIENCE: usize = 4;

/// Chorus/Flanger modulation effect.
pub struct ChorusFlanger;

const PARAMS: [ParamDesc; 5] = [
    ParamDesc::choice("mode", "Mode", &["Chorus", "Flanger"], 0),
    ParamDesc::number("speed", "Speed", 0.0, 10.0, 2.0, "Hz"),
    ParamDesc::percent("width", "Width", 0.0, 100.0, 65.0),
    ParamDesc::percent("intensity", "Intensity", 0.0, 100.0, 50.0),
    ParamDesc::percent("transience", "Transience", 0.0, 100.0, 20.0),
];

impl Effect for ChorusFlanger {
    /// Returns the stable machine identifier (`"chorus_flanger"`) for this effect.
    fn id(&self) -> &'static str {
        "chorus_flanger"
    }
    /// Returns the display name (`"Chorus/Flanger"`) shown in the UI.
    fn name(&self) -> &'static str {
        "Chorus/Flanger"
    }
    /// Returns the 5 parameter descriptors: mode, speed (Hz), width (%), intensity (%), and transience (%).
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    /// Creates a stateful offline `Run` instance sized to `ctx.channels.len()` and `ctx.sample_rate` (Hz).
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(CfRun::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    /// Creates a real-time `EffectStream` for `channels` at `rate` (Hz); returns `Ok(None)` if `p.len() != 5`.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != PARAMS.len() {
            return Ok(None);
        }
        Ok(Some(Box::new(CfRun::new(p, channels, rate))))
    }
    /// Unsupported stateless entry point; always returns an error directing callers to `Effect::begin`.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Chorus/Flanger runs through Effect::begin"))
    }
}
