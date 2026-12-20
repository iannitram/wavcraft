//! Stateful offline `Run` and real-time `EffectStream` processor for Guitar Suite.

use std::io;

use soundcraft_dsp::biquad::Biquad;

use super::super::{EffectStream, Run};
use super::params::{
    BOX, BOX_BYPASS, COMP_AMOUNT, COMP_BYPASS, DIST_AMOUNT, DIST_BYPASS, DIST_TYPE, FILTER, FILTER_BYPASS, FILTER_FREQ, FILTER_RES, FILTER_TYPE, MIX,
};
use super::stages::{design_amp, design_filter, distort, distortion_curve};

struct Chan {
    filter: Vec<Biquad>,
    amp: Vec<Biquad>,
    env: f64,
}

pub(super) struct SuiteRun {
    chans: Vec<Chan>,
    comp: Option<(f64, f64, f64)>,
    attack: f64,
    release: f64,
    filter_gain: f32,
    dist: Option<(usize, f64, f64)>,
    amp_gain: f32,
    mix: f32,
}

impl SuiteRun {
    /// Designs per-channel compressor, filter, distortion, and amplifier biquad stages from `p` at `rate` (Hz).
    ///
    /// Bypass flags are active when `< 0.5`; all filter corner frequencies are clamped below `0.45 * rate`
    /// Hz for biquad stability. Compressor uses fixed 5 ms attack and 120 ms release envelope times;
    /// `MIX` clamps to `0.0..=100.0` % (normalized `0.0..=1.0`).
    pub(super) fn new(p: &[f64], channels: usize, rate: u32) -> SuiteRun {
        let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let on = |i: usize| get(i, 1.0) < 0.5;
        let sr = rate as f32;
        let comp = on(COMP_BYPASS).then(|| {
            let a = get(COMP_AMOUNT, 50.0).clamp(0.0, 100.0) / 100.0;
            // Threshold drops from -6 dB to -36 dB as ratio rises from 2:1 to 8:1, with half-range makeup gain.
            let threshold = -6.0 - 30.0 * a;
            let ratio = 2.0 + 6.0 * a;
            let makeup = -threshold * (1.0 - 1.0 / ratio) * 0.5;
            (threshold, ratio, makeup)
        });
        let (filter, filter_gain) = if on(FILTER_BYPASS) {
            let kind = get(FILTER, 0.0).round().clamp(0.0, 6.0) as usize;
            let ty = get(FILTER_TYPE, 0.0).round().clamp(0.0, 2.0) as usize;
            let hz = get(FILTER_FREQ, 1000.0).clamp(20.0, 20000.0) as f32;
            let res = (get(FILTER_RES, 20.0).clamp(0.0, 100.0) / 100.0) as f32;
            design_filter(kind, ty, hz, res, sr)
        } else {
            (Vec::new(), 1.0)
        };
        let dist = on(DIST_BYPASS).then(|| {
            let kind = get(DIST_TYPE, 0.0).round().clamp(0.0, 2.0) as usize;
            let (g, c) = distortion_curve(kind, get(DIST_AMOUNT, 0.0));
            (kind, g, c)
        });
        let (amp, amp_gain) = if on(BOX_BYPASS) { design_amp(get(BOX, 0.0).round().clamp(0.0, 14.0) as usize, sr) } else { (Vec::new(), 1.0) };
        SuiteRun {
            chans: (0..channels).map(|_| Chan { filter: filter.clone(), amp: amp.clone(), env: 0.0 }).collect(),
            comp,
            // One-pole envelope decay factors for 5 ms attack and 120 ms release.
            attack: (-1.0 / (0.005 * f64::from(rate))).exp(),
            release: (-1.0 / (0.120 * f64::from(rate))).exp(),
            filter_gain,
            dist,
            amp_gain,
            mix: (get(MIX, 100.0).clamp(0.0, 100.0) / 100.0) as f32,
        }
    }

    /// Processes a block of planar channels from `input` into `output` through the active Guitar Suite chain.
    ///
    /// Runs stages in fixed order: peak-envelope compressor (with a `1e-9` floor guarding `log10`),
    /// resonant/talkbox filter cascade, memoryless distortion, speaker-cabinet biquad cascade, and dry/wet mix.
    fn run_into(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        for (ch, (i, o)) in self.chans.iter_mut().zip(input.iter().zip(output.iter_mut())) {
            for (x, y) in i.iter().zip(o.iter_mut()) {
                let mut v = f64::from(*x);
                if let Some((threshold, ratio, makeup)) = self.comp {
                    let level = v.abs();
                    let coef = if level > ch.env { self.attack } else { self.release };
                    ch.env = coef * ch.env + (1.0 - coef) * level;
                    // Floor at 1e-9 (-180 dBFS) avoids -inf from log10(0) on silent sections.
                    let db = 20.0 * ch.env.max(1e-9).log10();
                    let over = (db - threshold).max(0.0);
                    v *= 10f64.powf((makeup - over * (1.0 - 1.0 / ratio)) / 20.0);
                }
                let mut s = v as f32;
                if !ch.filter.is_empty() {
                    for b in &mut ch.filter {
                        s = b.process_sample(s);
                    }
                    s *= self.filter_gain;
                }
                if let Some((kind, g, c)) = self.dist {
                    s = distort(kind, f64::from(s), g, c) as f32;
                }
                if !ch.amp.is_empty() {
                    for b in &mut ch.amp {
                        s = b.process_sample(s);
                    }
                    s *= self.amp_gain;
                }
                *y = (1.0 - self.mix) * *x + self.mix * s;
            }
        }
    }
}

impl Run for SuiteRun {
    /// Processes one offline chunk from `input` into `output`, maintaining compressor and biquad states.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_into(input, output);
        Ok(())
    }
}

impl EffectStream for SuiteRun {
    /// Processes one real-time audio block from `input` into `output`.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_into(input, output);
    }
    /// Resets all filter and amplifier biquad delay registers and zeros each channel's compressor envelope.
    fn reset(&mut self) {
        for ch in &mut self.chans {
            ch.filter.iter_mut().for_each(Biquad::reset);
            ch.amp.iter_mut().for_each(Biquad::reset);
            ch.env = 0.0;
        }
    }
}
