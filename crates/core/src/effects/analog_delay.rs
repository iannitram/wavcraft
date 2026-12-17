//! Analog Delay: Mode (Tape, Tape/Tube, Analog), Dry Out, Wet Out, Delay (10 ms to 8 s),
//! Feedback (up to 200 %), Trash and Spread.
//!
//! The dry sound is scaled by Dry Out and otherwise left alone; the first echo is Wet Out through
//! the mode's tone-shaping filter, and each repeat passes through the filter again scaled by
//! Feedback. The mode filters are a 2-pole low-pass at 5.74 kHz (Q 0.375) for Tape; a 4.08 kHz
//! (Q 0.58) low-pass with -5.7 dB trim for Tape/Tube; and a 1.6 kHz (Q 0.3) low-pass plus a
//! +9.1 dB peak at 1.48 kHz (Q 0.56) for Analog. Trash drives an odd-symmetric soft clipper,
//! `x / (1 + |g x|^4)^(1/4)`, inside the loop (`g` scales from 0.32 at 0 % to 2.27 at 100 %,
//! driven harder in Tape/Tube and Analog), which also keeps Feedback above 100 % bounded. Spread
//! scales the stereo side component of the echoes (0 % mono, 100 % unchanged, 200 % doubled side).
//! Echoes past the end of the selection are cut there.

use std::io;

use soundcraft_dsp::biquad::{Biquad, FilterType};

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub const MODE: usize = 0;
pub const DRY: usize = 1;
pub const WET: usize = 2;
pub const DELAY: usize = 3;
pub const FEEDBACK: usize = 4;
pub const TRASH: usize = 5;
pub const SPREAD: usize = 6;
/// The mode names, as Audition's radio buttons.
pub const MODES: [&str; 3] = ["Tape", "Tape/Tube", "Analog"];

pub struct AnalogDelay;

const PARAMS: [ParamDesc; 7] = [
    ParamDesc::choice("mode", "Mode", &MODES, 0),
    ParamDesc::percent("dry", "Dry Out", 0.0, 100.0, 70.0),
    ParamDesc::percent("wet", "Wet Out", 0.0, 100.0, 30.0),
    ParamDesc::time("delay_ms", "Delay", 10.0, 8000.0, 200.0, "ms"),
    ParamDesc::percent("feedback", "Feedback", 0.0, 200.0, 20.0),
    ParamDesc::percent("trash", "Trash", 0.0, 100.0, 25.0),
    ParamDesc::percent("spread", "Spread", 0.0, 200.0, 100.0),
];

impl Effect for AnalogDelay {
    /// Return the stable effect identifier (`"analog_delay"`).
    fn id(&self) -> &'static str {
        "analog_delay"
    }
    /// Return the display name (`"Analog Delay"`).
    fn name(&self) -> &'static str {
        "Analog Delay"
    }
    /// Return the mode, dry/wet, delay, feedback, trash, and spread parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    /// Start an offline analog delay run for the selection's channel count and sample rate.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(AnalogRun::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    /// Create a real-time Effects Rack analog delay stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != PARAMS.len() {
            return Ok(None);
        }
        Ok(Some(Box::new(AnalogRun::new(p, channels, rate))))
    }
    /// Reject stateless processing because analog delay maintains delay-line and filter state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Analog Delay runs through Effect::begin"))
    }
}

/// The clipper's drive for a Trash of `trash` percent in `mode`.
pub fn drive(trash: f64, mode: usize) -> f64 {
    let t = trash.clamp(0.0, 100.0);
    let g = 0.32 + 0.0105 * t + 0.00009 * t * t;
    g * [1.0, 1.6, 2.0][mode.min(2)]
}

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

struct AnalogRun {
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
    fn new(p: &[f64], channels: usize, rate: u32) -> AnalogRun {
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
