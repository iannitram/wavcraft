//! Audition-style Studio Reverb (`Effects > Reverb > Studio Reverb`).
//!
//! Dual-mono reverb tanks (Room Size onset delay, band-limiting Low/High Cut, Early Reflections,
//! damped comb network, variable Diffusion) followed by Audition's measured linear Stereo Width
//! crossmix `L' = (1 + w)/2 * L + (1 - w)/2 * R`, `R' = (1 - w)/2 * L + (1 + w)/2 * R` on the primary L/R stereo pair (channels `2+` run isolated dry/wet tanks).
//!
//! Offline `Effect::begin` and live rack `Effect::stream` share [`StudioReverbRun`], with zero
//! audio-thread allocations and deterministic `reset()`.

mod params;
mod tank;

#[cfg(test)]
mod studio_reverb_tests;

use std::io;

pub use params::{DAMPING, DECAY_MS, DIFFUSION, DRY, EARLY_REFLECTIONS, HIGH_CUT_HZ, LOW_CUT_HZ, PARAMS, ROOM_SIZE, WET, WIDTH};

use params::Settings;
use tank::ReverbTank;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

/// Audition-style Studio Reverb (`Effects > Reverb > Studio Reverb`).
pub struct StudioReverb;

struct StudioReverbRun {
    channels: usize,
    dry_gain: f64,
    wet_gain: f64,
    same_mix: f64,
    cross_mix: f64,
    tanks: Vec<ReverbTank>,
    wet_buf: Vec<f64>,
}

impl StudioReverbRun {
    fn new(params: &[f64], channels: usize, sample_rate: u32) -> Self {
        let s = Settings::from_params(params);
        let sr = f64::from(sample_rate.max(1));
        let w = (s.width / 100.0).clamp(0.0, 1.0);
        let tanks = (0..channels).map(|c| ReverbTank::new(&s, c, sr)).collect();
        Self {
            channels,
            dry_gain: s.dry / 100.0,
            wet_gain: s.wet / 100.0,
            same_mix: 0.5 * (1.0 + w),
            cross_mix: 0.5 * (1.0 - w),
            tanks,
            wet_buf: vec![0.0; channels],
        }
    }

    fn reset_state(&mut self) {
        for tank in &mut self.tanks {
            tank.reset();
        }
        self.wet_buf.fill(0.0);
    }

    fn run_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        if input.len() != self.channels || output.len() != self.channels || self.channels == 0 {
            for (i, o) in input.iter().zip(output.iter_mut()) {
                let n = i.len().min(o.len());
                o[..n].copy_from_slice(&i[..n]);
            }
            return;
        }
        let frames = input.iter().map(|c| c.len()).chain(output.iter().map(|c| c.len())).min().unwrap_or(0);
        for f in 0..frames {
            if self.wet_gain > 0.0 {
                for (c, inp) in input.iter().enumerate() {
                    let raw = f64::from(inp[f]);
                    let clean = if raw.is_finite() { raw } else { 0.0 };
                    self.wet_buf[c] = self.tanks[c].process(clean);
                }
                if self.channels >= 2 {
                    let l = self.wet_buf[0];
                    let r = self.wet_buf[1];
                    self.wet_buf[0] = self.same_mix * l + self.cross_mix * r;
                    self.wet_buf[1] = self.cross_mix * l + self.same_mix * r;
                }
            } else {
                self.wet_buf.fill(0.0);
            }

            for (c, out) in output.iter_mut().enumerate() {
                let raw = f64::from(input[c][f]);
                let dry = if raw.is_finite() { raw } else { 0.0 };
                let y = self.dry_gain * dry + self.wet_gain * self.wet_buf[c];
                out[f] = if y.is_finite() { y as f32 } else { 0.0 };
            }
        }
    }
}

impl Run for StudioReverbRun {
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_block(input, output);
        Ok(())
    }
}

impl EffectStream for StudioReverbRun {
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_block(input, output);
    }

    fn reset(&mut self) {
        self.reset_state();
    }
}

impl Effect for StudioReverb {
    fn id(&self) -> &'static str {
        "studio_reverb"
    }

    fn name(&self) -> &'static str {
        "Studio Reverb"
    }

    fn parameters(&self) -> &'static [ParamDesc] {
        PARAMS
    }

    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(StudioReverbRun::new(params, ctx.channels.len(), ctx.sample_rate))))
    }

    fn stream(&self, params: &[f64], channels: usize, sample_rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(StudioReverbRun::new(params, channels, sample_rate))))
    }

    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Studio Reverb runs through Effect::begin"))
    }
}
