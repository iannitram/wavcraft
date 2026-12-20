//! Stereo Flanger effect with swept cubic-interpolated comb delay and optional half-delay tap.

use std::f64::consts::TAU;
use std::io;

use super::common::Line;
use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub mod flanger {
    pub const INITIAL: usize = 0;
    pub const FINAL: usize = 1;
    pub const PHASING: usize = 2;
    pub const FEEDBACK: usize = 3;
    pub const RATE: usize = 4;
    pub const INVERTED: usize = 5;
    pub const SPECIAL: usize = 6;
    pub const SINE: usize = 7;
    pub const MIX: usize = 8;
}

pub struct Flanger;

const FLANGER_PARAMS: [ParamDesc; 9] = [
    ParamDesc::time("initial_ms", "Initial Delay Time", 0.0, 20.0, 0.0, "ms"),
    ParamDesc::time("final_ms", "Final Delay Time", 0.0, 20.0, 4.16, "ms"),
    ParamDesc::number("phasing", "Stereo Phasing", 0.0, 360.0, 28.0, "°"),
    ParamDesc::percent("feedback", "Feedback", 0.0, 100.0, 60.0),
    ParamDesc::number("rate", "Modulation Rate", 0.01, 60.0, 0.232, "Hz"),
    ParamDesc::choice("inverted", "Inverted", &["off", "on"], 0),
    ParamDesc::choice("special", "Special Effects", &["off", "on"], 0),
    ParamDesc::choice("sine", "Sinusoidal", &["off", "on"], 0),
    ParamDesc::percent("mix", "Mix", 0.0, 100.0, 40.0),
];

impl Effect for Flanger {
    /// Returns the stable machine identifier (`"flanger"`) for this effect.
    fn id(&self) -> &'static str {
        "flanger"
    }
    /// Returns the display name (`"Flanger"`) shown in the UI.
    fn name(&self) -> &'static str {
        "Flanger"
    }
    /// Returns the 9 Flanger parameter descriptors (delays in ms, phasing in degrees, rate in Hz, feedback/mix in %).
    fn parameters(&self) -> &'static [ParamDesc] {
        &FLANGER_PARAMS
    }
    /// Creates a stateful offline `Run` instance for `ctx.channels.len()` channels at `ctx.sample_rate` (Hz).
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(FlangerRun::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    /// Creates a real-time `EffectStream` for `channels` at `rate` (Hz); returns `Ok(None)` if `p.len() != 9`.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != FLANGER_PARAMS.len() {
            return Ok(None);
        }
        Ok(Some(Box::new(FlangerRun::new(p, channels, rate))))
    }
    /// Unsupported stateless entry point; always returns an error directing callers to `Effect::begin`.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Flanger runs through Effect::begin"))
    }
}

struct FlangerRun {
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
    fn new(p: &[f64], channels: usize, rate: u32) -> FlangerRun {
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
