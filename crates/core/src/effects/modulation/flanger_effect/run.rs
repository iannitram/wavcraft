//! Stateful delay-line runner for [`super::Flanger`].

use std::f64::consts::TAU;
use std::io;

use super::super::common::Line;
use super::flanger;
use crate::effects::{EffectStream, Run};

/// Per-channel delay lines and LFO sweep state for offline and streaming flanging.
pub(super) struct FlangerRun {
    lines: Vec<Line>,
    last: Vec<f32>,
    phase: Vec<f64>,
    phase_offset: f64,
    inc: f64,
    lo: f64,
    hi: f64,
    sine: bool,
    special: bool,
    /// The copy's sign (-1 unless Inverted) and the feedback (carrying the same sign).
    sign: f32,
    feedback: f32,
    dry: f32,
    wet: f32,
}

impl FlangerRun {
    /// Builds per-channel 21 ms delay lines and sweep parameters from `p` for `channels` at `rate` (Hz).
    ///
    /// Clamps `INITIAL`/`FINAL` to `0.0..=20.0` ms, `MIX` to `0.0..=1.0`, `RATE` to `>= 0.0` Hz, and
    /// `FEEDBACK` magnitude to `0.0..=0.99` to guarantee IIR feedback stability. Applies `PHASING`
    /// (degrees) as a fractional cycle offset on odd channels.
    pub(super) fn new(p: &[f64], channels: usize, rate: u32) -> FlangerRun {
        use flanger::*;
        let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let sr = f64::from(rate);
        let lo = get(INITIAL, 0.0).clamp(0.0, 20.0) / 1000.0 * sr;
        let hi = get(FINAL, 4.16).clamp(0.0, 20.0) / 1000.0 * sr;
        let sign = if get(INVERTED, 0.0) >= 0.5 { 1.0 } else { -1.0 };
        let mix = (get(MIX, 40.0) / 100.0).clamp(0.0, 1.0) as f32;
        let offset = get(PHASING, 0.0) / 360.0;
        FlangerRun {
            lines: vec![Line::new((0.021 * sr).ceil() as usize + 8); channels],
            last: vec![0.0; channels],
            phase: (0..channels).map(|c| (offset * (c % 2) as f64).fract()).collect(),
            phase_offset: offset,
            inc: get(RATE, 0.232).max(0.0) / sr,
            lo,
            hi,
            sine: get(SINE, 0.0) >= 0.5,
            special: get(SPECIAL, 0.0) >= 0.5,
            sign,
            feedback: sign * (get(FEEDBACK, 60.0) / 100.0).clamp(0.0, 0.99) as f32,
            dry: 1.0 - mix,
            wet: mix,
        }
    }

    /// Processes a block of planar channels from `input` into `output` with a cubic-interpolated comb delay.
    ///
    /// Sweeps delay `d` between `lo` and `hi` samples using a raised-cosine (`sine`) or symmetric
    /// triangle LFO in `0.0..=1.0`. When `special` is enabled, subtracts a half-delay tap to add a
    /// secondary comb notch series.
    fn run_into(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let channels = self.lines.iter_mut().zip(self.last.iter_mut()).zip(self.phase.iter_mut());
        for (((line, last), phase), (i, o)) in channels.zip(input.iter().zip(output.iter_mut())) {
            for (x, y) in i.iter().zip(o.iter_mut()) {
                let ph = *phase;
                // Map LFO phase in [0, 1) to a smooth raised-cosine or linear triangle in [0, 1].
                let shape = if self.sine { 0.5 - 0.5 * (TAU * ph).cos() } else { 1.0 - (2.0 * ph - 1.0).abs() };
                *phase = (ph + self.inc).fract();
                let d = (self.lo + (self.hi - self.lo) * shape).max(0.0);
                let x = *x;
                line.push(x + self.feedback * *last);
                let mut copy = line.read(d, true);
                *last = copy;
                if self.special {
                    // Half-delay inverted tap introduces extra harmonic comb notches.
                    copy = 0.5 * (copy - line.read(d * 0.5, true));
                }
                *y = self.dry * x + self.wet * self.sign * copy;
            }
        }
    }
}

impl Run for FlangerRun {
    /// Processes one offline chunk from `input` into `output`, maintaining delay and LFO phase state.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_into(input, output);
        Ok(())
    }
}

impl EffectStream for FlangerRun {
    /// Processes one real-time audio block from `input` into `output`.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_into(input, output);
    }
    /// Clears all delay lines and feedback history, restoring each channel's initial stereo phase offset.
    fn reset(&mut self) {
        for l in &mut self.lines {
            l.clear();
        }
        self.last.iter_mut().for_each(|v| *v = 0.0);
        for (c, ph) in self.phase.iter_mut().enumerate() {
            *ph = (self.phase_offset * (c % 2) as f64).fract();
        }
    }
}
