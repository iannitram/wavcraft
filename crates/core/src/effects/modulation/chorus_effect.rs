//! Multi-voice stereo Chorus effect with modulated delay lines, feedback, AM, and optional binaural cues.

use std::io;

use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

mod runtime;

use runtime::ChorusRun;

pub mod chorus {
    pub const VOICES: usize = 0;
    pub const DELAY: usize = 1;
    pub const DELAY_RATE: usize = 2;
    pub const FEEDBACK: usize = 3;
    pub const SPREAD: usize = 4;
    pub const MOD_DEPTH: usize = 5;
    pub const MOD_RATE: usize = 6;
    pub const QUALITY: usize = 7;
    pub const AVERAGE: usize = 8;
    pub const BINAURAL: usize = 9;
    pub const FIELD: usize = 10;
    pub const DRY: usize = 11;
    pub const WET: usize = 12;
}

pub struct Chorus;

const CHORUS_PARAMS: [ParamDesc; 13] = [
    ParamDesc::number("voices", "Voices", 1.0, 12.0, 2.0, ""),
    ParamDesc::time("delay_ms", "Delay Time", 0.0, 50.0, 31.4, "ms"),
    ParamDesc::number("delay_rate", "Delay Rate", 0.0, 12.0, 0.1, "Hz"),
    ParamDesc::percent("feedback", "Feedback", 0.0, 50.0, 0.0),
    ParamDesc::time("spread_ms", "Spread", 0.0, 200.0, 30.0, "ms"),
    ParamDesc::db("mod_depth_db", "Modulation Depth", 0.0, 15.0, 0.0),
    ParamDesc::number("mod_rate", "Modulation Rate", 0.0, 30.0, 0.1, "Hz"),
    ParamDesc::choice("quality", "Highest Quality", &["off", "on"], 0),
    ParamDesc::choice("average", "Average Left & Right Channel Input", &["off", "on"], 0),
    ParamDesc::choice("binaural", "Add Binaural Cues", &["off", "on"], 0),
    ParamDesc::percent("field", "Stereo Field", 0.0, 100.0, 100.0),
    ParamDesc::percent("dry", "Dry", 0.0, 200.0, 70.0),
    ParamDesc::percent("wet", "Wet", 0.0, 200.0, 30.0),
];

impl Effect for Chorus {
    /// Returns the stable machine identifier (`"chorus"`) for this effect.
    fn id(&self) -> &'static str {
        "chorus"
    }
    /// Returns the display name (`"Chorus"`) shown in the UI.
    fn name(&self) -> &'static str {
        "Chorus"
    }
    /// Returns the 13 Chorus parameter descriptors (voices, delay/spread in ms, rates in Hz, depth in dB, and % mixes).
    fn parameters(&self) -> &'static [ParamDesc] {
        &CHORUS_PARAMS
    }
    /// Creates a stateful offline `Run` instance for `ctx.channels.len()` channels at `ctx.sample_rate` (Hz).
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(ChorusRun::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    /// Creates a real-time `EffectStream` for `channels` at `rate` (Hz); returns `Ok(None)` if `p.len() != 13`.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != CHORUS_PARAMS.len() {
            return Ok(None);
        }
        Ok(Some(Box::new(ChorusRun::new(p, channels, rate))))
    }
    /// Unsupported stateless entry point; always returns an error directing callers to `Effect::begin`.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Chorus runs through Effect::begin"))
    }
}
