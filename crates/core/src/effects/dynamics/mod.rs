//! Dynamics (B029): a gate/expander, a compressor and a limiter in one stateful effect, for
//! cleaning up voice.
//!
//! The static curve ([`static_curve`], in dB) has four regions: below `gate_db` the level is
//! expanded by `expand_ratio`; between the gate and `comp_db` it is left alone; above `comp_db`
//! it is compressed by `comp_ratio` through a soft knee `knee_db` wide; and nothing leaves above
//! `limit_db` (a ratio of infinity). `makeup_db` is added before the limiter, so the limiter is the
//! final ceiling whatever the makeup.
//!
//! The detector is a peak follower in the log domain: the level in dB rises and falls through
//! one-pole smoothers (`attack_ms`, `release_ms`), and the gain applied is the curve's output
//! minus its input at that smoothed level. Its state is kept in `f64` and carried across chunks.
//! "Linked" takes the louder channel as the level for every channel; "per channel" gives each
//! channel its own detector.
//!
//! Lookahead: with `lookahead_ms` above zero the audio is delayed by that many frames inside the
//! fixed length of the range while the detector sees the undelayed signal, so the gain is ready
//! when the loud part arrives. The first lookahead frames of the range are therefore silence
//! (the delay line starts empty) and the last lookahead frames of the audio are lost off the end.
//! With a lookahead, a final per-sample ceiling keeps every output sample at or below
//! `limit_db`, whatever the attack time; with none, the limiter is only as fast
//! as the attack.
//!
//! The same processor also serves the Effects Rack, through `Effect::stream`.
//!
//! Audition's sections: the settings after the first eleven switch the Expander (`gate_db` and
//! `expand_ratio`), the Compressor (`comp_db`, `comp_ratio`, the knee, the attack and release and
//! the makeup) and the Limiter (`limit_db`) on and off, as Audition's section boxes do, and add
//! the AutoGate (a gate that closes 96 dB below its threshold, opening at its attack time,
//! closing at its release time after holding open for its hold time) and the Limiter's own
//! release. The limiter reads a second detector with the same attack and that release. All four
//! sections are off by default, as in Audition, which leaves the audio as it is.

mod curve;
mod detector;
mod params;
mod run;

use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub use curve::static_curve;
pub use params::{AUTOGATE_DB, COMP_ON, EXPAND_ON, GATE_ATTACK, GATE_HOLD, GATE_ON, GATE_RELEASE, LIMIT_ON, LIMIT_RELEASE};

pub struct Dynamics;

impl Effect for Dynamics {
    fn id(&self) -> &'static str {
        "dynamics"
    }
    fn name(&self) -> &'static str {
        "Dynamics"
    }
    fn parameters(&self) -> &'static [ParamDesc] {
        params::PARAMS
    }
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(run::DynamicsRun::new(params, ctx.sample_rate, ctx.channels.len()))))
    }
    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Dynamics needs its run"))
    }
    fn stream(&self, params: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(run::DynamicsRun::new(params, rate, channels))))
    }
}
