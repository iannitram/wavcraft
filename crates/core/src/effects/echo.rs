//! Echo: for each of the left and right channels, a Delay Time (up to 2 s), Feedback and Echo
//! Level, an eight-band Successive Echo Equalization bank (+/-15 dB) inside the feedback loop, and
//! Echo Bounce (repeats alternate between left and right).
//!
//! The dry sound is passed through unchanged, and each repeat applies `feedback * EQ` inside the
//! delay loop: `v[n] = EQ(feedback * (x[n - d] + v[n - d]))` with output `x[n] + level * v[n]`.
//! A transparent soft ceiling above +/-2.0 inside the feedback loop keeps extreme high-feedback
//! plus EQ-boost combinations finite. The eight bands are octave-wide peaking filters at 86, 172,
//! 344 and 689 Hz, 1.4, 3 and 7.4 kHz, and a high shelf at 22 kHz (held below Nyquist). Repeats
//! past the end of the selection are cut there. A mono file, and odd channels of a file with more
//! than two, use the left settings; Echo Bounce requires two channels. Lock Left & Right only
//! links the dialog controls.

use std::io;

use soundcraft_dsp::biquad::{Biquad, FilterType};

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

/// Indexes of the settings.
pub const LEFT_MS: usize = 0;
pub const RIGHT_MS: usize = 3;
/// The first of the eight band gains.
pub const EQ: usize = 6;
pub const LOCK: usize = 14;
pub const BOUNCE: usize = 15;
/// The band centres, as Audition labels them.
pub const EQ_HZ: [f64; 8] = [86.0, 172.0, 344.0, 689.0, 1400.0, 3000.0, 7400.0, 22000.0];
/// The width of a peaking band (an octave).
const EQ_Q: f32 = 1.41;

pub struct Echo;

const PARAMS: [ParamDesc; 16] = [
    ParamDesc::time("left_ms", "Left Delay Time", 1.0, 2000.0, 348.8, "ms"),
    ParamDesc::percent("left_feedback", "Left Feedback", 0.0, 100.0, 63.96),
    ParamDesc::percent("left_level", "Left Echo Level", 0.0, 100.0, 84.98),
    ParamDesc::time("right_ms", "Right Delay Time", 1.0, 2000.0, 232.6, "ms"),
    ParamDesc::percent("right_feedback", "Right Feedback", 0.0, 100.0, 63.96),
    ParamDesc::percent("right_level", "Right Echo Level", 0.0, 100.0, 84.98),
    ParamDesc::db("eq86", "86 Hz", -15.0, 15.0, -9.8),
    ParamDesc::db("eq172", "172 Hz", -15.0, 15.0, -9.9),
    ParamDesc::db("eq344", "344 Hz", -15.0, 15.0, -9.6),
    ParamDesc::db("eq689", "689 Hz", -15.0, 15.0, -9.5),
    ParamDesc::db("eq1k4", "1.4 kHz", -15.0, 15.0, -2.4),
    ParamDesc::db("eq3k", "3 kHz", -15.0, 15.0, -7.0),
    ParamDesc::db("eq7k4", "7.4 kHz", -15.0, 15.0, -1.1),
    ParamDesc::db("eq22k", "22 kHz", -15.0, 15.0, 0.0),
    ParamDesc::choice("lock", "Lock Left & Right", &["off", "on"], 0),
    ParamDesc::choice("bounce", "Echo Bounce", &["off", "on"], 0),
];

impl Effect for Echo {
    /// Return the stable effect identifier (`"echo"`).
    fn id(&self) -> &'static str {
        "echo"
    }
    /// Return the display name (`"Echo"`).
    fn name(&self) -> &'static str {
        "Echo"
    }
    /// Return the stereo delay, feedback, level, 8-band feedback EQ, lock, and bounce descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    /// Start an offline echo run using each channel's parity to select left or right settings.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(EchoRun::new(p, &ctx.channels, ctx.sample_rate))))
    }
    /// Create a real-time Effects Rack echo stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != PARAMS.len() {
            return Ok(None);
        }
        let list: Vec<usize> = (0..channels).collect();
        Ok(Some(Box::new(EchoRun::new(p, &list, rate))))
    }
    /// Reject stateless processing because echo keeps feedback delay-line and EQ state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Echo runs through Effect::begin"))
    }
}

/// The repeat equalizer's sections at `rate`.
pub fn echo_eq(p: &[f64], rate: f32) -> Vec<Biquad> {
    let top = rate * 0.45;
    EQ_HZ
        .iter()
        .enumerate()
        .filter_map(|(k, hz)| {
            let g = p.get(EQ + k).copied().unwrap_or(0.0) as f32;
            if g == 0.0 {
                return None;
            }
            Some(if k + 1 == EQ_HZ.len() {
                Biquad::design(FilterType::HighShelf, (*hz as f32).min(top), 0.71, g, rate)
            } else {
                Biquad::design(FilterType::Peak, (*hz as f32).min(top), EQ_Q, g, rate)
            })
        })
        .collect()
}

/// The repeat equalizer's response in dB at `hz` (for the dialog).
pub fn echo_eq_db(p: &[f64], hz: f64, rate: f64) -> f64 {
    echo_eq(p, rate as f32).iter().map(|b| f64::from(b.magnitude_db(hz as f32, rate as f32))).sum()
}

/// One channel: its delay line of `x + v` (what enters the loop), the repeat filter and gains.
struct Line {
    line: Vec<f32>,
    at: usize,
    feedback: f32,
    level: f32,
    eq: Vec<Biquad>,
}

struct EchoRun {
    lines: Vec<Line>,
    /// Echo Bounce with two channels: each line reads the other channel's loop.
    bounce: bool,
}

/// Transparent ceiling inside the feedback loop: exact identity up to +/-2.0 (+6 dBFS), smoothly
/// saturating toward +/-4.0 so high feedback combined with positive EQ boost stays finite.
#[inline]
fn limit_loop(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let a = x.abs();
    // C1-continuous knee at |x| = 2.0: slope is 1 at the join and asymptotes smoothly to +/-4.0.
    if a <= 2.0 { x } else { x.signum() * (2.0 + 2.0 * ((a - 2.0) * 0.5).tanh()) }
}

impl EchoRun {
    /// Build per-channel circular delay lines and feedback EQ banks from `p`.
    fn new(p: &[f64], channels: &[usize], rate: u32) -> EchoRun {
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
    fn run_into(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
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
