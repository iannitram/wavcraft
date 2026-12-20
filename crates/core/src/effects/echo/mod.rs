//! Echo: for each of the left and right channels, a Delay Time (up to 2 s), Feedback and Echo
//! Level, an eight-band Successive Echo Equalization bank (+/-15 dB) inside the feedback loop, and
//! Echo Bounce (repeats alternate between left and right).
//!
//! The dry sound is passed through unchanged, and each repeat applies `feedback * EQ` inside the
//! delay loop: `v[n] = EQ(feedback * (x[n - d] + v[n - d]))` with output `x[n] + level * v[n]`.
//! A transparent soft ceiling above +/-2.0 inside the feedback loop keeps extreme high-feedback
//! plus EQ-boost combinations finite. The eight bands are octave-wide peaking filters at 86, 172,
//! 344 and 689 Hz, 1.4, 3 and 7.4 kHz, and a high shelf at 22 kHz (held below Nyquist). Repeats
//! past the end of the selection are cut there. A mono file, and odd channels of a file with more
//! than two, use the left settings; Echo Bounce requires two channels. Lock Left & Right only
//! links the dialog controls.

mod eq;
mod params;
mod processor;

use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};
pub use eq::{echo_eq, echo_eq_db};
use params::PARAMS;
pub use params::{BOUNCE, EQ, EQ_HZ, LEFT_MS, LOCK, RIGHT_MS};
use processor::EchoRun;

/// Stereo echo effect with per-channel delay, feedback, level, 8-band feedback EQ, and bounce.
pub struct Echo;

impl Effect for Echo {
    /// Return the stable effect identifier (`"echo"`).
    fn id(&self) -> &'static str {
        "echo"
    }
    /// Return the display name (`"Echo"`).
    fn name(&self) -> &'static str {
        "Echo"
    }
    /// Return the stereo delay, feedback, level, 8-band feedback EQ, lock, and bounce descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    /// Start an offline echo run using each channel's parity to select left or right settings.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(EchoRun::new(p, &ctx.channels, ctx.sample_rate))))
    }
    /// Create a real-time Effects Rack echo stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != PARAMS.len() {
            return Ok(None);
        }
        let list: Vec<usize> = (0..channels).collect();
        Ok(Some(Box::new(EchoRun::new(p, &list, rate))))
    }
    /// Reject stateless processing because echo keeps feedback delay-line and EQ state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Echo runs through Effect::begin"))
    }
}

#[cfg(test)]
mod tests;
