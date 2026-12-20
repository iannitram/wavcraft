//! Brick-wall Hard Limiter effect with lookahead peak and Catmull-Rom true-peak detection.

mod engine;
mod lane;
mod params;

#[cfg(test)]
mod tests;

use std::io;

use self::engine::LimiterCore;
use self::params::LIMITER_PARAMS;
use super::common::{Ahead, Live};
use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub use self::params::limiter;

pub struct HardLimiter;

impl Effect for HardLimiter {
    /// Return the stable effect identifier (`"hard_limiter"`).
    fn id(&self) -> &'static str {
        "hard_limiter"
    }
    /// Return the display name (`"Hard Limiter"`).
    fn name(&self) -> &'static str {
        "Hard Limiter"
    }
    /// Return the peak/true-peak mode, ceiling, boost, lookahead, release, and link parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &LIMITER_PARAMS
    }
    /// Start an offline lookahead-compensated Hard Limiter run.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Ahead::new(ctx, Box::new(LimiterCore::new(p, ctx.channels.len(), ctx.sample_rate))))))
    }
    /// Create a real-time Effects Rack Hard Limiter stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Live(Box::new(LimiterCore::new(p, channels, rate))))))
    }
    /// Reject stateless processing because the hard limiter requires lookahead buffering and state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Hard Limiter runs through Effect::begin"))
    }
}
