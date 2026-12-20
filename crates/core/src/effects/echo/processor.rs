//! Delay-line state, soft feedback ceiling, and offline/streaming processor for Echo.

use std::io;

use soundcraft_dsp::biquad::Biquad;

use super::eq::echo_eq;
use super::params::{BOUNCE, LEFT_MS, RIGHT_MS};
use crate::effects::{EffectStream, Run};

/// One channel: its delay line of `x + v` (what enters the loop), the repeat filter and gains.
struct Line {
    line: Vec<f32>,
    at: usize,
    feedback: f32,
    level: f32,
    eq: Vec<Biquad>,
}

/// Stateful per-channel echo delay runner shared by offline [`Run`] and live [`EffectStream`].
pub(super) struct EchoRun {
    lines: Vec<Line>,
    /// Echo Bounce with two channels: each line reads the other channel's loop.
    bounce: bool,
}

/// Transparent ceiling inside the feedback loop: exact identity up to +/-2.0 (+6 dBFS), smoothly
/// saturating toward +/-4.0 so high feedback combined with positive EQ boost stays finite.
#[inline]
pub(super) fn limit_loop(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let a = x.abs();
    // C1-continuous knee at |x| = 2.0: slope is 1 at the join and asymptotes smoothly to +/-4.0.
    if a <= 2.0 { x } else { x.signum() * (2.0 + 2.0 * ((a - 2.0) * 0.5).tanh()) }
}

impl EchoRun {
    /// Build per-channel circular delay lines and feedback EQ banks from `p` at `rate` Hz.
    pub(super) fn new(p: &[f64], channels: &[usize], rate: u32) -> EchoRun {
        let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let lines = channels
            .iter()
            .map(|&c| {
                let at = if c % 2 == 1 { RIGHT_MS } else { LEFT_MS };
                let frames = (get(at, 100.0).clamp(1.0, 2000.0) / 1000.0 * f64::from(rate)).round().max(1.0) as usize;
                Line {
                    line: vec![0.0; frames],
                    at: 0,
                    feedback: (get(at + 1, 50.0) / 100.0).clamp(0.0, 1.0) as f32,
                    level: (get(at + 2, 80.0) / 100.0).clamp(0.0, 1.0) as f32,
                    eq: echo_eq(p, rate as f32),
                }
            })
            .collect();
        EchoRun { lines, bounce: get(BOUNCE, 0.0) >= 0.5 && channels.len() == 2 }
    }

    /// Advance the echo delay lines, applying feedback EQ, loop limiting, and optional stereo bounce.
    pub(super) fn run_into(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let frames = input.first().map_or(0, |c| c.len());
        let n = input.len().min(output.len()).min(self.lines.len());
        let mut out_of_line = [0.0f32; 2];
        for f in 0..frames {
            if self.bounce && n == 2 {
                // Read both lines first: each feeds the other channel.
                for (k, l) in self.lines.iter().enumerate().take(2) {
                    out_of_line[k] = l.line[l.at];
                }
                for k in 0..2 {
                    let l = &mut self.lines[k];
                    let mut v = l.feedback * out_of_line[1 - k];
                    for b in &mut l.eq {
                        v = b.process_sample(v);
                    }
                    v = limit_loop(v);
                    let x = input[k][f];
                    output[k][f] = x + l.level * v;
                    l.line[l.at] = limit_loop(x + v);
                    l.at = (l.at + 1) % l.line.len();
                }
            } else {
                for k in 0..n {
                    let l = &mut self.lines[k];
                    let mut v = l.feedback * l.line[l.at];
                    for b in &mut l.eq {
                        v = b.process_sample(v);
                    }
                    v = limit_loop(v);
                    let x = input[k][f];
                    output[k][f] = x + l.level * v;
                    l.line[l.at] = limit_loop(x + v);
                    l.at = (l.at + 1) % l.line.len();
                }
            }
        }
    }
}

impl Run for EchoRun {
    /// Process one offline chunk through the echo feedback lines.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_into(input, output);
        Ok(())
    }
}

impl EffectStream for EchoRun {
    /// Process one live Effects Rack audio block without allocating.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_into(input, output);
    }
    /// Zero all delay lines, rewind write pointers, and reset every feedback EQ biquad.
    fn reset(&mut self) {
        for l in &mut self.lines {
            l.line.iter_mut().for_each(|v| *v = 0.0);
            l.at = 0;
            l.eq.iter_mut().for_each(Biquad::reset);
        }
    }
}
