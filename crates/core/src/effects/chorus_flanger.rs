//! Chorus/Flanger, with Audition's simplified controls: Mode (Chorus or Flanger), Speed, Width,
//! Intensity and Transience. Built from the published descriptions of the controls, not measured:
//! Speed is the sweep rate; Width how far the delay sweeps (Chorus: three voices around 20 ms,
//! up to 8 ms either way, spread across the stereo field; Flanger: one copy from 0.5 ms up to
//! 5.5 ms with 50 % feedback); Intensity how much of the copies is mixed in; Transience adds the
//! copies' sharp onsets (their difference from a 5 ms average) for a crisper sound.

use std::f64::consts::TAU;
use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub const MODE: usize = 0;
pub const SPEED: usize = 1;
pub const WIDTH: usize = 2;
pub const INTENSITY: usize = 3;
pub const TRANSIENCE: usize = 4;

pub struct ChorusFlanger;

const PARAMS: [ParamDesc; 5] = [
    ParamDesc::choice("mode", "Mode", &["Chorus", "Flanger"], 0),
    ParamDesc::number("speed", "Speed", 0.0, 10.0, 2.0, "Hz"),
    ParamDesc::percent("width", "Width", 0.0, 100.0, 65.0),
    ParamDesc::percent("intensity", "Intensity", 0.0, 100.0, 50.0),
    ParamDesc::percent("transience", "Transience", 0.0, 100.0, 20.0),
];

impl Effect for ChorusFlanger {
    /// Returns the stable machine identifier (`"chorus_flanger"`) for this effect.
    fn id(&self) -> &'static str {
        "chorus_flanger"
    }
    /// Returns the display name (`"Chorus/Flanger"`) shown in the UI.
    fn name(&self) -> &'static str {
        "Chorus/Flanger"
    }
    /// Returns the 5 parameter descriptors: mode, speed (Hz), width (%), intensity (%), and transience (%).
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    /// Creates a stateful offline `Run` instance sized to `ctx.channels.len()` and `ctx.sample_rate` (Hz).
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(CfRun::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    /// Creates a real-time `EffectStream` for `channels` at `rate` (Hz); returns `Ok(None)` if `p.len() != 5`.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != PARAMS.len() {
            return Ok(None);
        }
        Ok(Some(Box::new(CfRun::new(p, channels, rate))))
    }
    /// Unsupported stateless entry point; always returns an error directing callers to `Effect::begin`.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Chorus/Flanger runs through Effect::begin"))
    }
}

struct Chan {
    line: Vec<f32>,
    at: usize,
    last: f32,
    avg: f32,
}

struct CfRun {
    chans: Vec<Chan>,
    flanger: bool,
    phase: f64,
    inc: f64,
    /// Base delay and sweep half-width in frames.
    base: f64,
    swing: f64,
    feedback: f32,
    dry: f32,
    wet: f32,
    transience: f32,
    avg_coef: f32,
}

impl CfRun {
    /// Builds per-channel delay lines and LFO/mix coefficients from `p` for `channels` at `rate` (Hz).
    ///
    /// Non-finite or missing values fall back to defaults: `MODE` (`>= 0.5` selects Flanger), `SPEED`
    /// (`>= 0.0` Hz), `WIDTH`/`INTENSITY`/`TRANSIENCE` (clamped to `0.0..=100.0` % and normalized to
    /// `0.0..=1.0`). Buffer length adds 8 guard frames beyond `base + swing` so fractional reads stay in bounds.
    fn new(p: &[f64], channels: usize, rate: u32) -> CfRun {
        let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let sr = f64::from(rate);
        let flanger = get(MODE, 0.0) >= 0.5;
        let width = get(WIDTH, 65.0).clamp(0.0, 100.0) / 100.0;
        // Flanger sweeps 0.5 ms up to 0.5 + 5.0 * width ms; Chorus centers at 20 ms with +/- 8 * width ms swing.
        let (base, swing) = if flanger { (0.0005 * sr + 0.0025 * sr * width, 0.0025 * sr * width) } else { (0.020 * sr, 0.008 * sr * width) };
        let intensity = (get(INTENSITY, 50.0).clamp(0.0, 100.0) / 100.0) as f32;
        let frames = (base + swing).ceil() as usize + 8;
        CfRun {
            chans: (0..channels).map(|_| Chan { line: vec![0.0; frames], at: 0, last: 0.0, avg: 0.0 }).collect(),
            flanger,
            phase: 0.0,
            inc: get(SPEED, 2.0).max(0.0) / sr,
            base,
            swing,
            feedback: if flanger { 0.5 } else { 0.0 },
            dry: 1.0 - 0.5 * intensity,
            wet: 0.5 * intensity,
            transience: (get(TRANSIENCE, 20.0).clamp(0.0, 100.0) / 100.0) as f32,
            // One-pole exponential moving average coefficient for a 5 ms time constant.
            avg_coef: (1.0 - (-1.0 / (0.005 * sr)).exp()) as f32,
        }
    }

    /// Reads a linearly interpolated sample `d` frames behind write cursor `at` in circular buffer `line`.
    ///
    /// Clamps `d` to `1.0..=(line.len() - 2)` samples so both `whole` and `whole + 1` taps stay
    /// strictly inside the buffer and never alias the slot being written.
    fn read(line: &[f32], at: usize, d: f64) -> f32 {
        let n = line.len();
        let d = d.clamp(1.0, (n - 2) as f64);
        let whole = d.floor() as usize;
        let frac = (d - whole as f64) as f32;
        let a = line[(at + n - whole) % n];
        let b = line[(at + n - whole - 1) % n];
        a + (b - a) * frac
    }

    /// Processes a block of planar channels from `input` into `output` using sine-modulated delay taps.
    ///
    /// Flanger mode uses 1 voice with 50% feedback; Chorus mode averages 3 voices spaced 120 degrees
    /// apart with quadrature stereo offsets on odd channels. Applies transient sharpening via the
    /// difference from a 5 ms moving average before blending dry and wet signals.
    fn run_into(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let frames = input.first().map_or(0, |c| c.len());
        let voices: &[f64] = if self.flanger { &[0.0] } else { &[0.0, 1.0 / 3.0, 2.0 / 3.0] };
        let count = voices.len() as f32;
        for f in 0..frames {
            let phase = self.phase;
            self.phase = (self.phase + self.inc).fract();
            for (c, (ch, (i, o))) in self.chans.iter_mut().zip(input.iter().zip(output.iter_mut())).enumerate() {
                let x = i[f];
                ch.line[ch.at] = x + self.feedback * ch.last;
                let mut copy = 0.0f32;
                for (k, offset) in voices.iter().enumerate() {
                    // Voices sit on alternate sides: the right channel reads them a quarter turn later.
                    let side = if c % 2 == 1 { 0.25 * (k % 2) as f64 } else { 0.0 };
                    let lfo = (TAU * (phase + offset + side)).sin();
                    copy += Self::read(&ch.line, ch.at, self.base + self.swing * lfo);
                }
                copy /= count;
                ch.last = copy;
                ch.at = (ch.at + 1) % ch.line.len();
                // Subtracting the 5 ms low-pass average isolates sharp onsets to emphasize transients.
                ch.avg += self.avg_coef * (copy - ch.avg);
                let sharp = copy + self.transience * (copy - ch.avg);
                o[f] = self.dry * x + self.wet * sharp;
            }
        }
    }
}

impl Run for CfRun {
    /// Processes one offline chunk from `input` into `output`, maintaining delay-line and LFO continuity.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_into(input, output);
        Ok(())
    }
}

impl EffectStream for CfRun {
    /// Processes one real-time audio block from `input` into `output`.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_into(input, output);
    }
    /// Clears all delay buffers, feedback/average states, and resets the LFO phase to `0.0`.
    fn reset(&mut self) {
        for ch in &mut self.chans {
            ch.line.iter_mut().for_each(|v| *v = 0.0);
            ch.at = 0;
            ch.last = 0.0;
            ch.avg = 0.0;
        }
        self.phase = 0.0;
    }
}
