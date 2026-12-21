//! Stateful DSP delay lines, mode tone-shaping biquads, soft clipper, and stereo M/S spread for [`super::AnalogDelay`].

use std::io;

use soundcraft_dsp::biquad::{Biquad, FilterType};

use super::super::{EffectStream, Run};
use super::{DELAY, DRY, FEEDBACK, MODE, SPREAD, TRASH, WET, drive};

/// The soft clipper: unity for small signals, levelling off at `1 / g`.
fn clip(x: f32, g: f32) -> f32 {
    let gx = g * x;
    let q = gx * gx;
    // p=4 algebraic soft clipper x / (1 + (g*x)^4)^(1/4): flat near zero and bounded by +/-1/g.
    x / (1.0 + q * q).sqrt().sqrt()
}

/// The echo filter of `mode` at `rate`, and its gain.
fn mode_filter(mode: usize, rate: f32) -> (Vec<Biquad>, f32) {
    let top = rate * 0.45;
    match mode {
        1 => (vec![Biquad::design(FilterType::LowPass, 4080.0f32.min(top), 0.58, 0.0, rate)], 0.52),
        2 => (
            vec![
                Biquad::design(FilterType::LowPass, 1600.0f32.min(top), 0.3, 0.0, rate),
                Biquad::design(FilterType::Peak, 1476.0f32.min(top), 0.556, 9.09, rate),
            ],
            1.0,
        ),
        _ => (vec![Biquad::design(FilterType::LowPass, 5740.0f32.min(top), 0.375, 0.0, rate)], 1.0),
    }
}

struct Chan {
    line: Vec<f32>,
    at: usize,
    filter: Vec<Biquad>,
}

pub(super) struct AnalogRun {
    chans: Vec<Chan>,
    dry: f32,
    wet: f32,
    feedback: f32,
    drive: f32,
    /// Spread as a side gain (1 is the channels as they are); used with two channels.
    side: f32,
    echo: Vec<f32>,
}

impl AnalogRun {
    /// Allocate per-channel circular delay lines and mode-specific tone-shaping biquads.
    pub(super) fn new(p: &[f64], channels: usize, rate: u32) -> AnalogRun {
        let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let mode = get(MODE, 0.0).round().clamp(0.0, 2.0) as usize;
        let frames = (get(DELAY, 200.0).clamp(10.0, 8000.0) / 1000.0 * f64::from(rate)).round().max(1.0) as usize;
        let (filter, gain) = mode_filter(mode, rate as f32);
        AnalogRun {
            chans: (0..channels).map(|_| Chan { line: vec![0.0; frames], at: 0, filter: filter.clone() }).collect(),
            dry: (get(DRY, 70.0) / 100.0) as f32,
            wet: (get(WET, 30.0) / 100.0) as f32 * gain,
            feedback: (get(FEEDBACK, 20.0) / 100.0) as f32,
            drive: drive(get(TRASH, 25.0), mode) as f32,
            side: (get(SPREAD, 100.0) / 100.0) as f32,
            echo: vec![0.0; channels],
        }
    }

    /// Step each channel's delay tap, feedback tone filter, soft clipper, and stereo M/S spread.
    fn run_into(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let frames = input.first().map_or(0, |c| c.len());
        let n = input.len().min(output.len()).min(self.chans.len());
        for f in 0..frames {
            for ((ch, i), echo) in self.chans.iter_mut().zip(input).zip(self.echo.iter_mut()).take(n) {
                let mut e = ch.line[ch.at];
                for b in &mut ch.filter {
                    e = b.process_sample(e);
                }
                *echo = e;
                ch.line[ch.at] = clip(i[f] + self.feedback * e, self.drive);
                ch.at = (ch.at + 1) % ch.line.len();
            }
            if n == 2 {
                let (l, r) = (self.echo[0], self.echo[1]);
                // Mid/side decomposition scales stereo echo width (0 = mono, 1 = original, 2 = double side).
                let (mid, side) = ((l + r) * 0.5, (l - r) * 0.5 * self.side);
                self.echo[0] = mid + side;
                self.echo[1] = mid - side;
            }
            for ((o, i), e) in output.iter_mut().zip(input).zip(&self.echo).take(n) {
                o[f] = self.dry * i[f] + self.wet * e;
            }
        }
    }
}

impl Run for AnalogRun {
    /// Process one offline chunk through the analog delay lines.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_into(input, output);
        Ok(())
    }
}

impl EffectStream for AnalogRun {
    /// Process one live Effects Rack audio block without allocating.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_into(input, output);
    }
    /// Zero all delay lines, reset biquad filter states, and clear the stereo echo scratch buffer.
    fn reset(&mut self) {
        for ch in &mut self.chans {
            ch.line.iter_mut().for_each(|v| *v = 0.0);
            ch.at = 0;
            ch.filter.iter_mut().for_each(Biquad::reset);
        }
        self.echo.iter_mut().for_each(|v| *v = 0.0);
    }
}
