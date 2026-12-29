use std::io;

use super::super::{EffectStream, Run};
use super::curve::{STEPS, table};
use super::params::{CURVE_SMOOTHING, TIME_SMOOTHING};

/// Time Smoothing's envelope time at 100 %, in seconds.
const LONGEST: f64 = 0.010;
/// Keeps the gain finite in silence.
const FLOOR: f64 = 1e-6;

/// The running effect: the two transfer tables and each channel's two envelopes.
pub(super) struct Shaper {
    tables: [Vec<f64>; 2],
    /// The envelopes' step per sample, or none at 0 % Time Smoothing.
    step: Option<f64>,
    env: Vec<[f64; 2]>,
}

impl Shaper {
    pub(super) fn new(p: &[f64], channels: usize, rate: u32) -> Shaper {
        let part = |i: usize| (p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
        let time = part(TIME_SMOOTHING);
        let samples = LONGEST * f64::from(rate.max(1)) * time * time;
        Shaper {
            tables: [0, 1].map(|side| table(p, side, part(CURVE_SMOOTHING[side]))),
            step: (samples > 0.0).then(|| 1.0 - (-1.0 / samples).exp()),
            env: vec![[0.0; 2]; channels],
        }
    }

    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let tables = &self.tables;
        let read = |side: usize, x: f64| {
            let at = (x * STEPS as f64).clamp(0.0, STEPS as f64);
            let k = (at as usize).min(STEPS - 1);
            let t = &tables[side];
            t[k] + (t[k + 1] - t[k]) * (at - k as f64)
        };
        for ((i, o), env) in input.iter().zip(output.iter_mut()).zip(self.env.iter_mut()) {
            for (a, b) in i.iter().zip(o.iter_mut()) {
                let x = if a.is_finite() { f64::from(*a) } else { 0.0 };
                let y = match self.step {
                    None if x >= 0.0 => read(0, x),
                    None => -read(1, -x),
                    Some(step) => {
                        env[0] += step * (x.max(0.0) - env[0]);
                        env[1] += step * ((-x).max(0.0) - env[1]);
                        x * (read(0, env[0]) + read(1, env[1]) + FLOOR) / (env[0] + env[1] + FLOOR)
                    }
                };
                *b = y.clamp(-1.0, 1.0) as f32;
            }
        }
    }
}

impl Run for Shaper {
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run(input, output);
        Ok(())
    }
}

impl EffectStream for Shaper {
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run(input, output);
    }
    fn reset(&mut self) {
        self.env.iter_mut().for_each(|e| *e = [0.0; 2]);
    }
}
