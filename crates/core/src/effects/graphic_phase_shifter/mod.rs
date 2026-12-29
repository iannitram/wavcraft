//! Graphic Phase Shifter, as Audition's: a phase curve drawn over frequency, applied as a
//! zero-delay linear filter. Controls and preset curves were measured in Audition 2025
//! (2026-12-11) by running each preset over an impulse.
//!
//! Measured behaviour, which this reproduces to the 24-bit output's rounding:
//! - The filter is an FIR with FFT Size / 4 taps, centred so it adds no delay. Its spectrum is
//!   the curve's phase on each bin, unit magnitude, with the DC and Nyquist bins left at 0 degrees;
//!   the taps are then shaped by a Hann window across the whole length.
//! - Between points the phase is interpolated in a straight line over log frequency
//!   (Logarithmic scale) or frequency (Linear scale), and held flat past the first and last.
//! - Spline Curves smooths the points as an approximating uniform cubic B-spline in the same
//!   (frequency, phase) plane, with each end point doubled; the curve need not pass through the
//!   inner points.
//! - Channel picks Both, Left or Right; the other channel passes unchanged.

use std::io;

use super::compressors::{Ahead, Live};
use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

mod curve;
mod params;
mod shifter;
#[cfg(test)]
#[path = "graphic_phase_shifter_tests.rs"]
mod tests;

pub use curve::{PhaseCurve, phase_at, points, taps};
pub use params::{CHANNEL, COUNT, FFT_SIZE, FFT_SIZES, MAX_POINTS, POINTS, RANGE, SCALE, SPLINE};

pub(super) use curve::{bspline, interp};
use params::PARAMS;
pub(super) use shifter::Shifter;
use shifter::chosen;

pub struct GraphicPhaseShifter;

impl Effect for GraphicPhaseShifter {
    fn id(&self) -> &'static str {
        "graphic_phase_shifter"
    }
    fn name(&self) -> &'static str {
        "Graphic Phase Shifter"
    }
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        let on = chosen(p, &ctx.channels);
        Ok(Some(Box::new(Ahead::new(ctx, Box::new(Shifter::new(p, on, ctx.sample_rate))))))
    }
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        let doc: Vec<usize> = (0..channels).collect();
        Ok(Some(Box::new(Live(Box::new(Shifter::new(p, chosen(p, &doc), rate))))))
    }
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Graphic Phase Shifter runs through Effect::begin"))
    }
}
