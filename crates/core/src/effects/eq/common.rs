//! Shared biquad filter chains, double-precision Ultra-Quiet runner, and parameter helpers for
//! the EQ and filter effects.

use std::io;

use soundcraft_dsp::biquad::Biquad;

use super::super::{EffectStream, Run, RunContext};

mod biquad64;
mod parametric_run;

pub(super) use biquad64::Coeffs64;
pub(super) use parametric_run::ParametricRun;

/// Butterworth Q of one 12 dB/oct (second order) section.
pub(super) const BUTTERWORTH_2: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// One filter chain per channel; every channel gets the same design.
pub(super) struct Chains {
    chains: Vec<Vec<Biquad>>,
}

impl Chains {
    /// Build one independent biquad chain per channel using `design`.
    pub(super) fn new(channels: usize, design: impl Fn() -> Vec<Biquad>) -> Chains {
        Chains { chains: (0..channels).map(|_| design()).collect() }
    }

    /// Copies `input` to `output` and runs every channel's sections over it. No allocation.
    fn run_into(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        for ((i, o), chain) in input.iter().zip(output.iter_mut()).zip(self.chains.iter_mut()) {
            let n = i.len().min(o.len());
            o[..n].copy_from_slice(&i[..n]);
            for section in chain.iter_mut() {
                section.process_block(&mut o[..n]);
            }
        }
    }
}

impl Run for Chains {
    /// Process one offline chunk through each channel's biquad cascade.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_into(input, output);
        Ok(())
    }
}

impl EffectStream for Chains {
    /// Process one live Effects Rack audio block through each channel's biquad cascade.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_into(input, output);
    }

    /// Clear delay memory in every biquad section across all channels.
    fn reset(&mut self) {
        for chain in self.chains.iter_mut() {
            for section in chain.iter_mut() {
                section.reset();
            }
        }
    }
}

/// Extract the document sample rate as `f32` for biquad coefficient design.
pub(super) fn rate(ctx: &RunContext) -> f32 {
    ctx.sample_rate as f32
}

/// Read finite parameter `idx` from `params`, returning `fallback` when missing or non-finite.
pub(super) fn param_or(params: &[f64], idx: usize, fallback: f64) -> f64 {
    params.get(idx).copied().filter(|v| v.is_finite()).unwrap_or(fallback)
}
