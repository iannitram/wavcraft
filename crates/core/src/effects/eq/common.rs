//! Shared biquad filter chains, double-precision Ultra-Quiet runner, and parameter helpers for
//! the EQ and filter effects.

use std::io;

use soundcraft_dsp::biquad::{Biquad, Coeffs};

use super::super::{EffectStream, Run, RunContext};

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
            o.copy_from_slice(i);
            for section in chain.iter_mut() {
                section.process_block(o);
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

/// Double-precision transposed direct form II biquad for Ultra-Quiet mode.
#[derive(Clone, Copy)]
struct Biquad64 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad64 {
    /// Promote single-precision RBJ biquad coefficients to a zero-initialized `f64` section.
    fn from_coeffs(c: Coeffs) -> Self {
        Self { b0: f64::from(c.b0), b1: f64::from(c.b1), b2: f64::from(c.b2), a1: f64::from(c.a1), a2: f64::from(c.a2), z1: 0.0, z2: 0.0 }
    }

    /// Zero the transposed Direct Form II delay registers `z1` and `z2`.
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Filter `samples` in place using `f64` transposed Direct Form II arithmetic, resetting on non-finite output.
    fn process_block(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            let x = f64::from(*s);
            // Transposed Direct Form II in f64 lowers quantization noise floor for Ultra-Quiet mode.
            let y = self.b0 * x + self.z1;
            self.z1 = self.b1 * x - self.a1 * y + self.z2;
            self.z2 = self.b2 * x - self.a2 * y;
            if y.is_finite() {
                *s = y as f32;
            } else {
                self.reset();
                *s = 0.0;
            }
        }
    }
}

/// Parametric EQ processor supporting bypass, master output gain, standard f32 biquads and
/// double-precision Ultra-Quiet processing.
pub(super) struct ParametricRun {
    bypass: bool,
    gain: f32,
    chains_f32: Vec<Vec<Biquad>>,
    chains_f64: Vec<Vec<Biquad64>>,
}

impl ParametricRun {
    /// Build a bypassed runner that copies input to output unchanged.
    pub(super) fn bypass() -> Self {
        Self { bypass: true, gain: 1.0, chains_f32: Vec::new(), chains_f64: Vec::new() }
    }

    /// Build a runner from pre-designed biquad `sections` in either `f32` or `f64` (Ultra-Quiet) precision.
    pub(super) fn from_sections(sections: &[Coeffs], channels: usize, gain: f32, ultra_quiet: bool) -> Self {
        if ultra_quiet {
            let chains_f64 = (0..channels).map(|_| sections.iter().copied().map(Biquad64::from_coeffs).collect()).collect();
            Self { bypass: false, gain, chains_f32: Vec::new(), chains_f64 }
        } else {
            let chains_f32 = (0..channels).map(|_| sections.iter().copied().map(Biquad::new).collect()).collect();
            Self { bypass: false, gain, chains_f32, chains_f64: Vec::new() }
        }
    }

    /// Copy `input` to `output`, run the active biquad chains (or bypass), and apply master output gain.
    fn run_into(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        if self.bypass {
            for (i, o) in input.iter().zip(output.iter_mut()) {
                o.copy_from_slice(i);
            }
            return;
        }
        if !self.chains_f64.is_empty() {
            for ((i, o), chain) in input.iter().zip(output.iter_mut()).zip(self.chains_f64.iter_mut()) {
                o.copy_from_slice(i);
                for section in chain.iter_mut() {
                    section.process_block(o);
                }
            }
        } else {
            for ((i, o), chain) in input.iter().zip(output.iter_mut()).zip(self.chains_f32.iter_mut()) {
                o.copy_from_slice(i);
                for section in chain.iter_mut() {
                    section.process_block(o);
                }
            }
        }
        if (self.gain - 1.0).abs() > 1e-6 {
            let g = self.gain;
            for o in output.iter_mut() {
                for s in o.iter_mut() {
                    *s *= g;
                }
            }
        }
    }
}

impl Run for ParametricRun {
    /// Process one offline chunk through the parametric EQ runner.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_into(input, output);
        Ok(())
    }
}

impl EffectStream for ParametricRun {
    /// Process one live Effects Rack audio block without allocating.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_into(input, output);
    }

    /// Reset delay state across both `f32` and `f64` biquad chains.
    fn reset(&mut self) {
        for chain in self.chains_f32.iter_mut() {
            for section in chain.iter_mut() {
                section.reset();
            }
        }
        for chain in self.chains_f64.iter_mut() {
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
