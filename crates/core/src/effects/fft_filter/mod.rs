//! FFT Filter (B054), as Audition's: a drawn frequency response applied as a zero-delay linear
//! filter. The controls, the curve's rules and the preset curves were measured in Audition 2025
//! (2026-12) by running every preset and window over impulses.
//!
//! Measured behaviour, which this reproduces within 1 % of Audition's output on every preset (most
//! are within 0.2 %):
//! - The filter is an FIR with FFT Size taps, centred so it adds no delay. Its spectrum is the
//!   curve's gain on each bin; the taps are then shaped by the chosen window over their length.
//! - Gain is drawn on a warped axis: a level of `d` dB sits at 10^(d / 85) up to 0 dB, and above
//!   it at 2 - 10^(-d / 85). Minus infinity is 0.
//! - Between points the curve is a straight line over frequency in Hz on that axis. Frequency
//!   Scale only changes the drawing. The curve is flat past its first and last points.
//! - Spline Curves takes the points as control points of a uniform cubic B-spline in the same
//!   plane, with each end point used three times, so the curve starts and ends on them.
//!
//! Observed Audition behaviour (intentionally matched): the bins at 0 Hz and at half the sample
//! rate get twice their gain, and the window called Gaussian is a parabola.

use std::io;

use super::compressors::{Ahead, Live};
use super::graphic_phase_shifter::Shifter;
use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

mod curve;
mod params;
#[cfg(test)]
#[path = "fft_filter_tests.rs"]
mod tests;

pub use curve::{GainCurve, axis, from_axis, points, taps};
pub use params::{COUNT, FFT_SIZE, FFT_SIZES, MAX_POINTS, MIN_DB, POINTS, SCALE, SPLINE, WINDOW, WINDOWS};

use params::PARAMS;

pub struct FftFilter;

fn filter(p: &[f64], channels: usize, rate: u32) -> Box<Shifter> {
    Box::new(Shifter::from_taps(&taps(p, f64::from(rate.max(1))), vec![true; channels]))
}

impl Effect for FftFilter {
    fn id(&self) -> &'static str {
        "fft_filter"
    }
    fn name(&self) -> &'static str {
        "FFT Filter"
    }
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Ahead::new(ctx, filter(p, ctx.channels.len(), ctx.sample_rate)))))
    }
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Live(filter(p, channels, rate)))))
    }
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("FFT Filter runs through Effect::begin"))
    }
}
