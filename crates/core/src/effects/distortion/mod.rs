//! Distortion, as Audition's: a drawn transfer curve for each half of the wave, with Curve
//! Smoothing and Time Smoothing. The controls and the behaviour were measured in Audition 2025
//! (2026-12) by running my own test signals through it.
//!
//! Measured behaviour, which this reproduces:
//! - Each curve maps input level to output level in dB from (dB Range, low) to 0. Curve Smoothing
//!   turns the points into a Bezier curve over all of them, its weights sharpened by the
//!   setting: 0 % is straight lines and 100 % is the plain Bezier curve.
//! - The curve is read through a table of 4096 steps in linear amplitude. Below the first point
//!   the amplitude carries on in a straight line, so silence stays silent.
//! - Time Smoothing follows each half of the wave with a one-pole envelope whose time grows with
//!   the square of the setting, to 10 ms at 100 %. The sample is scaled by the two curves' output
//!   over the two envelopes. At 0 % the curve works on every sample directly.
//! - Linear Scale reads both axes as amplitude, 0 to 1, with the points where they were drawn.
//! - The output never passes full scale, and there is no delay.
//!
//! One difference is left: for the first few milliseconds after digital silence, with Time
//! Smoothing on, Audition's output is quieter than this.

use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

mod curve;
mod params;
mod shaper;
#[cfg(test)]
#[path = "distortion_tests.rs"]
mod tests;

pub use curve::{MIN_POINTS, points, shape, table};
pub use params::{COUNT, CURVE_SMOOTHING, LINEAR, MAX_POINTS, POINTS, RANGE, TIME_SMOOTHING};

use params::PARAMS;
use shaper::Shaper;

pub struct Distortion;

impl Effect for Distortion {
    fn id(&self) -> &'static str {
        "distortion"
    }
    fn name(&self) -> &'static str {
        "Distortion"
    }
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Shaper::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Shaper::new(p, channels, rate))))
    }
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Distortion runs through Effect::begin"))
    }
}
