//! Parametric EQ runner supporting bypass, master gain, and f32/f64 biquad chains.

use std::io;

use soundcraft_dsp::biquad::{Biquad, Coeffs};

use super::super::super::{EffectStream, Run};
use super::biquad64::{Biquad64, Coeffs64};

/// Parametric EQ processor supporting bypass, master output gain, standard f32 biquads and
/// double-precision Ultra-Quiet / high-Q processing.
pub(in crate::effects::eq) struct ParametricRun {
    bypass: bool,
    gain: f32,
    chains_f32: Vec<Vec<Biquad>>,
    chains_f64: Vec<Vec<Biquad64>>,
}

impl ParametricRun {
    /// Build a bypassed runner that copies input to output unchanged.
    pub(in crate::effects::eq) fn bypass() -> Self {
        Self { bypass: true, gain: 1.0, chains_f32: Vec::new(), chains_f64: Vec::new() }
    }

    /// Build a runner from pre-designed single-precision biquad `sections` in either `f32` or `f64` precision.
    pub(in crate::effects::eq) fn from_sections(sections: &[Coeffs], channels: usize, gain: f32, ultra_quiet: bool) -> Self {
        if ultra_quiet {
            let chains_f64 = (0..channels).map(|_| sections.iter().copied().map(Biquad64::from_coeffs).collect()).collect();
            Self { bypass: false, gain, chains_f32: Vec::new(), chains_f64 }
        } else {
            let chains_f32 = (0..channels).map(|_| sections.iter().copied().map(Biquad::new).collect()).collect();
            Self { bypass: false, gain, chains_f32, chains_f64: Vec::new() }
        }
    }

    /// Build a double-precision runner directly from `f64` biquad `sections` without `f32` coefficient truncation.
    pub(in crate::effects::eq) fn from_sections64(sections: &[Coeffs64], channels: usize, gain: f32) -> Self {
        let chains_f64 = (0..channels).map(|_| sections.iter().copied().map(Biquad64::from_coeffs64).collect()).collect();
        Self { bypass: false, gain, chains_f32: Vec::new(), chains_f64 }
    }

    /// Copy `input` to `output`, run the active biquad chains (or bypass), and apply master output gain.
    fn run_into(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        if self.bypass {
            for (i, o) in input.iter().zip(output.iter_mut()) {
                let n = i.len().min(o.len());
                o[..n].copy_from_slice(&i[..n]);
            }
            return;
        }
        if !self.chains_f64.is_empty() {
            for ((i, o), chain) in input.iter().zip(output.iter_mut()).zip(self.chains_f64.iter_mut()) {
                let n = i.len().min(o.len());
                o[..n].copy_from_slice(&i[..n]);
                for section in chain.iter_mut() {
                    section.process_block(&mut o[..n]);
                }
                if (self.gain - 1.0).abs() > 1e-6 {
                    let g = self.gain;
                    for s in &mut o[..n] {
                        *s *= g;
                    }
                }
            }
        } else {
            for ((i, o), chain) in input.iter().zip(output.iter_mut()).zip(self.chains_f32.iter_mut()) {
                let n = i.len().min(o.len());
                o[..n].copy_from_slice(&i[..n]);
                for section in chain.iter_mut() {
                    section.process_block(&mut o[..n]);
                }
                if (self.gain - 1.0).abs() > 1e-6 {
                    let g = self.gain;
                    for s in &mut o[..n] {
                        *s *= g;
                    }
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
