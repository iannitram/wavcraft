//! Multi-stage swept all-pass Phaser effect with stereo phase offset and feedback.

mod run;

use std::io;

use self::run::PhaserRun;
use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub mod phaser {
    pub const STAGES: usize = 0;
    pub const INTENSITY: usize = 1;
    pub const DEPTH: usize = 2;
    pub const RATE: usize = 3;
    pub const PHASE_DIFF: usize = 4;
    pub const UPPER: usize = 5;
    pub const FEEDBACK: usize = 6;
    pub const MIX: usize = 7;
    pub const GAIN: usize = 8;
}

/// Phaser: Stages first-order all-pass filters whose corner frequency sweeps on a log scale from
/// Upper Freq down by up to eight octaves (Depth) and back at Mod Rate, with the right channel
/// offset by Phase Diff degrees; the all-pass output mixes with the input via Intensity, feeds
/// back via Feedback (negative inverts), blends with dry via Mix, and scales by Output Gain.
pub struct Phaser;

const PHASER_PARAMS: [ParamDesc; 9] = [
    ParamDesc::number("stages", "Stages", 1.0, 12.0, 3.0, ""),
    ParamDesc::percent("intensity", "Intensity", 0.0, 100.0, 95.0),
    ParamDesc::percent("depth", "Depth", 0.0, 100.0, 70.0),
    ParamDesc::number("rate", "Mod Rate", 0.0, 5.0, 0.25, "Hz"),
    ParamDesc::number("phase_diff", "Phase Diff", -180.0, 180.0, 0.0, "°"),
    ParamDesc::frequency("upper_hz", "Upper Freq", 20.0, 20000.0, 14000.0),
    ParamDesc::percent("feedback", "Feedback", -90.0, 90.0, 0.0),
    ParamDesc::percent("mix", "Mix", 0.0, 100.0, 50.0),
    ParamDesc::db("gain_db", "Output Gain", -18.0, 6.0, 0.0),
];

impl Effect for Phaser {
    /// Returns the stable machine identifier (`"phaser"`) for this effect.
    fn id(&self) -> &'static str {
        "phaser"
    }
    /// Returns the display name (`"Phaser"`) shown in the UI.
    fn name(&self) -> &'static str {
        "Phaser"
    }
    /// Returns the 9 Phaser parameter descriptors (stages, rate in Hz, phase diff in degrees, upper Hz, gain in dB, and % controls).
    fn parameters(&self) -> &'static [ParamDesc] {
        &PHASER_PARAMS
    }
    /// Creates a stateful offline `Run` instance for `ctx.channels.len()` channels at `ctx.sample_rate` (Hz).
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(PhaserRun::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    /// Creates a real-time `EffectStream` for `channels` at `rate` (Hz); returns `Ok(None)` if `p.len() != 9`.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != PHASER_PARAMS.len() {
            return Ok(None);
        }
        Ok(Some(Box::new(PhaserRun::new(p, channels, rate))))
    }
    /// Unsupported stateless entry point; always returns an error directing callers to `Effect::begin`.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Phaser runs through Effect::begin"))
    }
}
