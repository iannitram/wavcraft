//! Audition-style Mastering effect: three-band Equalizer, Reverb, Exciter (Retro / Tape / Tube),
//! Widener, Loudness Maximizer, and Output Gain.
//!
//! Zero-latency streaming and offline paths share the exact same [`MasteringRun`] processor so
//! live Effects Rack playback matches offline `effects::apply` bit for bit.

mod eq;
mod exciter;
mod maximizer;
mod params;
mod reverb;
mod widener;

#[cfg(test)]
mod mastering_tests;

use std::io;

pub use eq::response_db;
pub use params::{
    EXCITER, EXCITER_MODE, EXCITER_MODES, HIGH_FREQ_HZ, HIGH_GAIN_DB, HIGH_ON, HIGH_Q, LOW_FREQ_HZ, LOW_GAIN_DB, LOW_ON, LOW_Q, MAXIMIZER, OFF_ON,
    OUTPUT_GAIN_DB, PARAMS, PEAK_FREQ_HZ, PEAK_GAIN_DB, PEAK_ON, PEAK_Q, REVERB, WIDENER,
};

use exciter::ExciterStage;
use maximizer::MaximizerStage;
use params::Settings;
use reverb::ReverbStage;
use widener::WidenerStage;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

/// Audition-style Mastering processor (`Effects > Special > Mastering`).
pub struct Mastering;

struct MasteringRun {
    channels: usize,
    eq: eq::EqStage,
    reverb: ReverbStage,
    exciter: ExciterStage,
    widener: WidenerStage,
    maximizer: MaximizerStage,
    output_gain: f64,
    frame_buf: Vec<f64>,
}

impl MasteringRun {
    fn new(params: &[f64], channels: usize, sample_rate: u32) -> Self {
        let s = Settings::from_params(params);
        let sr = f64::from(sample_rate.max(1));
        let output_gain = if s.output_gain_db.abs() < 1e-6 { 1.0 } else { 10f64.powf(s.output_gain_db / 20.0) };
        Self {
            channels,
            eq: eq::EqStage::new(&s, channels, sr),
            reverb: ReverbStage::new(s.reverb, sr),
            exciter: ExciterStage::new(s.exciter_mode, s.exciter, channels, sr),
            widener: WidenerStage::new(s.widener, channels, sr),
            maximizer: MaximizerStage::new(s.maximizer, sr),
            output_gain,
            frame_buf: vec![0.0; channels],
        }
    }

    fn reset_state(&mut self) {
        self.eq.reset();
        self.reverb.reset();
        self.exciter.reset();
        self.widener.reset();
        self.maximizer.reset();
        self.frame_buf.fill(0.0);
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
            for (c, inp) in input.iter().enumerate() {
                let raw = f64::from(inp[f]);
                let clean = if raw.is_finite() { raw } else { 0.0 };
                self.frame_buf[c] = self.eq.process_sample(c, clean);
            }

            if self.channels >= 2 {
                let (l, r) = self.reverb.process_stereo(self.frame_buf[0], self.frame_buf[1]);
                self.frame_buf[0] = l;
                self.frame_buf[1] = r;
            } else {
                self.frame_buf[0] = self.reverb.process_mono(self.frame_buf[0]);
            }

            for c in 0..self.channels {
                self.frame_buf[c] = self.exciter.process_sample(c, self.frame_buf[c]);
            }

            if self.channels >= 2 {
                let (l, r) = self.widener.process_stereo(self.frame_buf[0], self.frame_buf[1]);
                self.frame_buf[0] = l;
                self.frame_buf[1] = r;
            }

            self.maximizer.process_frame(&mut self.frame_buf);

            for (c, out) in output.iter_mut().enumerate() {
                let y = self.frame_buf[c] * self.output_gain;
                out[f] = if y.is_finite() { y as f32 } else { 0.0 };
            }
        }
    }
}

impl Run for MasteringRun {
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_block(input, output);
        Ok(())
    }
}

impl EffectStream for MasteringRun {
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_block(input, output);
    }

    fn reset(&mut self) {
        self.reset_state();
    }
}

impl Effect for Mastering {
    fn id(&self) -> &'static str {
        "mastering"
    }

    fn name(&self) -> &'static str {
        "Mastering"
    }

    fn parameters(&self) -> &'static [ParamDesc] {
        PARAMS
    }

    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(MasteringRun::new(params, ctx.channels.len(), ctx.sample_rate))))
    }

    fn stream(&self, params: &[f64], channels: usize, sample_rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(MasteringRun::new(params, channels, sample_rate))))
    }

    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Mastering runs through Effect::begin"))
    }
}
