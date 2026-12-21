//! Analog Delay: Mode (Tape, Tape/Tube, Analog), Dry Out, Wet Out, Delay (10 ms to 8 s),
//! Feedback (up to 200 %), Trash and Spread.
//!
//! The dry sound is scaled by Dry Out and otherwise left alone; the first echo is Wet Out through
//! the mode's tone-shaping filter, and each repeat passes through the filter again scaled by
//! Feedback. The mode filters are a 2-pole low-pass at 5.74 kHz (Q 0.375) for Tape; a 4.08 kHz
//! (Q 0.58) low-pass with -5.7 dB trim for Tape/Tube; and a 1.6 kHz (Q 0.3) low-pass plus a
//! +9.1 dB peak at 1.48 kHz (Q 0.56) for Analog. Trash drives an odd-symmetric soft clipper,
//! `x / (1 + |g x|^4)^(1/4)`, inside the loop (`g` scales from 0.32 at 0 % to 2.27 at 100 %,
//! driven harder in Tape/Tube and Analog), which also keeps Feedback above 100 % bounded. Spread
//! scales the stereo side component of the echoes (0 % mono, 100 % unchanged, 200 % doubled side).
//! Echoes past the end of the selection are cut there.

use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

mod run;
use run::AnalogRun;

pub const MODE: usize = 0;
pub const DRY: usize = 1;
pub const WET: usize = 2;
pub const DELAY: usize = 3;
pub const FEEDBACK: usize = 4;
pub const TRASH: usize = 5;
pub const SPREAD: usize = 6;
/// The mode names, as Audition's radio buttons.
pub const MODES: [&str; 3] = ["Tape", "Tape/Tube", "Analog"];

pub struct AnalogDelay;

const PARAMS: [ParamDesc; 7] = [
    ParamDesc::choice("mode", "Mode", &MODES, 0),
    ParamDesc::percent("dry", "Dry Out", 0.0, 100.0, 70.0),
    ParamDesc::percent("wet", "Wet Out", 0.0, 100.0, 30.0),
    ParamDesc::time("delay_ms", "Delay", 10.0, 8000.0, 200.0, "ms"),
    ParamDesc::percent("feedback", "Feedback", 0.0, 200.0, 20.0),
    ParamDesc::percent("trash", "Trash", 0.0, 100.0, 25.0),
    ParamDesc::percent("spread", "Spread", 0.0, 200.0, 100.0),
];

impl Effect for AnalogDelay {
    /// Return the stable effect identifier (`"analog_delay"`).
    fn id(&self) -> &'static str {
        "analog_delay"
    }
    /// Return the display name (`"Analog Delay"`).
    fn name(&self) -> &'static str {
        "Analog Delay"
    }
    /// Return the mode, dry/wet, delay, feedback, trash, and spread parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    /// Start an offline analog delay run for the selection's channel count and sample rate.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(AnalogRun::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    /// Create a real-time Effects Rack analog delay stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != PARAMS.len() {
            return Ok(None);
        }
        Ok(Some(Box::new(AnalogRun::new(p, channels, rate))))
    }
    /// Reject stateless processing because analog delay maintains delay-line and filter state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Analog Delay runs through Effect::begin"))
    }
}

/// The clipper's drive for a Trash of `trash` percent in `mode`.
pub fn drive(trash: f64, mode: usize) -> f64 {
    let t = trash.clamp(0.0, 100.0);
    let g = 0.32 + 0.0105 * t + 0.00009 * t * t;
    g * [1.0, 1.6, 2.0][mode.min(2)]
}
