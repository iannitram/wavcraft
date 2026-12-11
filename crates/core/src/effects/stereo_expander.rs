//! Stereo Expander, as Audition's: Center Channel Pan (-100 left to 100 right) moves the centre
//! (mid) image, and Stereo Expand (0 to 300 %, 100 % normal) scales the side signal: 0 % folds
//! the pair to mono, 300 % triples the width. Controls, ranges and presets read from Audition
//! 2025's dialog (2026-12-09). The centre is panned with a constant-power law; at 0 it is left
//! where it was. With fewer than two channels the audio passes through.

use std::f64::consts::FRAC_PI_4;
use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub const PAN: usize = 0;
pub const EXPAND: usize = 1;

pub struct StereoExpander;

static PARAMS: [ParamDesc; 2] =
    [ParamDesc::number("center_pan", "Center Channel Pan", -100.0, 100.0, 0.0, ""), ParamDesc::percent("expand", "Stereo Expand", 0.0, 300.0, 100.0)];

#[derive(Clone, Copy)]
struct Expand {
    mid_l: f32,
    mid_r: f32,
    side: f32,
}

impl Expand {
    fn new(p: &[f64]) -> Expand {
        let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let pan = get(PAN, 0.0).clamp(-100.0, 100.0) / 100.0;
        // Constant power, normalised so the centre (pan 0) keeps unity in each channel.
        let angle = FRAC_PI_4 * (1.0 + pan);
        let norm = std::f64::consts::SQRT_2;
        Expand { mid_l: (angle.cos() * norm) as f32, mid_r: (angle.sin() * norm) as f32, side: (get(EXPAND, 100.0).clamp(0.0, 300.0) / 100.0) as f32 }
    }

    fn run(&self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        if input.len() < 2 || output.len() < 2 {
            for (i, o) in input.iter().zip(output.iter_mut()) {
                o.copy_from_slice(i);
            }
            return;
        }
        let (left, right) = output.split_at_mut(1);
        for (((l, r), ol), or) in input[0].iter().zip(input[1].iter()).zip(left[0].iter_mut()).zip(right[0].iter_mut()) {
            let mid = 0.5 * (l + r);
            let side = 0.5 * (l - r) * self.side;
            *ol = mid * self.mid_l + side;
            *or = mid * self.mid_r - side;
        }
        for (i, o) in input.iter().zip(output.iter_mut()).skip(2) {
            o.copy_from_slice(i);
        }
    }
}

impl Run for Expand {
    fn process(&mut self, _f: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        Expand::run(self, input, output);
        Ok(())
    }
}

impl EffectStream for Expand {
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        Expand::run(self, input, output);
    }
    fn reset(&mut self) {}
}

impl Effect for StereoExpander {
    fn id(&self) -> &'static str {
        "stereo_expander"
    }
    fn name(&self) -> &'static str {
        "Stereo Expander"
    }
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    fn begin(&self, p: &[f64], _ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Expand::new(p))))
    }
    fn stream(&self, p: &[f64], _channels: usize, _rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Expand::new(p))))
    }
    fn process(&self, p: &[f64], _f: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        Expand::new(p).run(input, output);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_unchanged_zero_is_mono_and_pan_moves_the_centre() {
        let l = [0.5f32, 0.2];
        let r = [0.1f32, -0.4];
        let mut ol = [0.0f32; 2];
        let mut or = [0.0f32; 2];
        Expand::new(&[0.0, 100.0]).run(&[&l, &r], &mut [&mut ol, &mut or]);
        assert!(ol.iter().zip(&l).chain(or.iter().zip(&r)).all(|(a, b)| (a - b).abs() < 1e-6));
        Expand::new(&[0.0, 0.0]).run(&[&l, &r], &mut [&mut ol, &mut or]);
        assert!((ol[0] - or[0]).abs() < 1e-6 && (ol[0] - 0.3).abs() < 1e-6);
        let c = [0.5f32];
        let (mut a, mut b) = ([0.0f32], [0.0f32]);
        Expand::new(&[-100.0, 100.0]).run(&[&c, &c], &mut [&mut a, &mut b]);
        assert!(b[0].abs() < 1e-6 && (a[0] - 0.5 * std::f32::consts::SQRT_2).abs() < 1e-6);
    }
}
