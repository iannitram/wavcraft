//! Multi-voice stereo Chorus effect with modulated delay lines, feedback, AM, and optional binaural cues.

use std::f64::consts::{PI, TAU};
use std::io;

use super::common::{Line, Wander};
use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub mod chorus {
    pub const VOICES: usize = 0;
    pub const DELAY: usize = 1;
    pub const DELAY_RATE: usize = 2;
    pub const FEEDBACK: usize = 3;
    pub const SPREAD: usize = 4;
    pub const MOD_DEPTH: usize = 5;
    pub const MOD_RATE: usize = 6;
    pub const QUALITY: usize = 7;
    pub const AVERAGE: usize = 8;
    pub const BINAURAL: usize = 9;
    pub const FIELD: usize = 10;
    pub const DRY: usize = 11;
    pub const WET: usize = 12;
}

pub struct Chorus;

const CHORUS_PARAMS: [ParamDesc; 13] = [
    ParamDesc::number("voices", "Voices", 1.0, 12.0, 2.0, ""),
    ParamDesc::time("delay_ms", "Delay Time", 0.0, 50.0, 31.4, "ms"),
    ParamDesc::number("delay_rate", "Delay Rate", 0.0, 12.0, 0.1, "Hz"),
    ParamDesc::percent("feedback", "Feedback", 0.0, 50.0, 0.0),
    ParamDesc::time("spread_ms", "Spread", 0.0, 200.0, 30.0, "ms"),
    ParamDesc::db("mod_depth_db", "Modulation Depth", 0.0, 15.0, 0.0),
    ParamDesc::number("mod_rate", "Modulation Rate", 0.0, 30.0, 0.1, "Hz"),
    ParamDesc::choice("quality", "Highest Quality", &["off", "on"], 0),
    ParamDesc::choice("average", "Average Left & Right Channel Input", &["off", "on"], 0),
    ParamDesc::choice("binaural", "Add Binaural Cues", &["off", "on"], 0),
    ParamDesc::percent("field", "Stereo Field", 0.0, 100.0, 100.0),
    ParamDesc::percent("dry", "Dry", 0.0, 200.0, 70.0),
    ParamDesc::percent("wet", "Wet", 0.0, 200.0, 30.0),
];

impl Effect for Chorus {
    /// Returns the stable machine identifier (`"chorus"`) for this effect.
    fn id(&self) -> &'static str {
        "chorus"
    }
    /// Returns the display name (`"Chorus"`) shown in the UI.
    fn name(&self) -> &'static str {
        "Chorus"
    }
    /// Returns the 13 Chorus parameter descriptors (voices, delay/spread in ms, rates in Hz, depth in dB, and % mixes).
    fn parameters(&self) -> &'static [ParamDesc] {
        &CHORUS_PARAMS
    }
    /// Creates a stateful offline `Run` instance for `ctx.channels.len()` channels at `ctx.sample_rate` (Hz).
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(ChorusRun::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    /// Creates a real-time `EffectStream` for `channels` at `rate` (Hz); returns `Ok(None)` if `p.len() != 13`.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != CHORUS_PARAMS.len() {
            return Ok(None);
        }
        Ok(Some(Box::new(ChorusRun::new(p, channels, rate))))
    }
    /// Unsupported stateless entry point; always returns an error directing callers to `Effect::begin`.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Chorus runs through Effect::begin"))
    }
}

#[derive(Clone)]
struct Voice {
    line: Line,
    /// The voice's base delay in frames.
    base: f64,
    wander: Wander,
    /// Amplitude-modulation phase (cycles).
    am_phase: f64,
    /// Input weights from the left and the right channel.
    take: (f32, f32),
    /// Output gains to the left and the right channel, and the far side's extra delay (frames).
    give: (f32, f32),
    itd: (f64, f64),
    last: f32,
}

struct ChorusRun {
    voices: Vec<Voice>,
    channels: usize,
    dry: f32,
    feedback: f32,
    depth_db: f64,
    wander_inc: f64,
    am_inc: f64,
    cubic: bool,
}

impl ChorusRun {
    /// Initializes 1 to 12 stereo-distributed chorus voices from `p` for `channels` at `rate` (Hz).
    ///
    /// `DELAY` and `SPREAD` (ms, `>= 0.0`) convert to frames; `DELAY_RATE` and `MOD_RATE` (Hz, `>= 0.0`)
    /// convert to cycles/sample; `FIELD` clamps to `0.0..=1.0`; `DRY`/`WET`/`FEEDBACK` convert from `%`;
    /// `MOD_DEPTH` is in dB. Delay lines include `1.25x` wander headroom plus `0.6 ms` binaural ITD and 8 guard frames.
    fn new(p: &[f64], channels: usize, rate: u32) -> ChorusRun {
        use chorus::*;
        let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let on = |i: usize| get(i, 0.0) >= 0.5;
        let sr = f64::from(rate);
        let n = get(VOICES, 2.0).round().clamp(1.0, 12.0) as usize;
        let delay = get(DELAY, 31.4).max(0.0) / 1000.0 * sr;
        let spread = get(SPREAD, 30.0).max(0.0) / 1000.0 * sr;
        let field = (get(FIELD, 100.0) / 100.0).clamp(0.0, 1.0);
        let wet = (get(WET, 30.0) / 100.0) as f32;
        // Scale uncorrelated voices by sqrt(2 / n) above 2 voices to keep perceived wet loudness steady.
        let scale = if n > 2 { (2.0 / n as f32).sqrt() } else { 1.0 };
        let binaural = on(BINAURAL);
        let longest = (delay * 1.25 + spread * 1.25 + 0.0006 * sr + 8.0).ceil() as usize;
        let voices = (0..n)
            .map(|k| {
                let pos = if n == 1 { 0.0 } else { -1.0 + 2.0 * k as f64 / (n - 1) as f64 };
                let pan = pos * field;
                let take = if on(AVERAGE) || channels < 2 { (0.5, 0.5) } else { (((1.0 - pos) * 0.5) as f32, ((1.0 + pos) * 0.5) as f32) };
                // Constant power, 1 to each side in the middle and the square root of two at a side.
                let theta = (pan + 1.0) * PI / 4.0;
                let give = ((2f64.sqrt() * theta.cos()) as f32 * wet * scale, (2f64.sqrt() * theta.sin()) as f32 * wet * scale);
                // Up to 0.6 ms interaural time difference (ITD) approximates human head width at hard pan.
                let far = if binaural { 0.0006 * sr * pan.abs() } else { 0.0 };
                let itd = if pan < 0.0 { (0.0, far) } else { (far, 0.0) };
                let base = delay + if n == 1 { 0.0 } else { spread * k as f64 / (n - 1) as f64 };
                Voice { line: Line::new(longest), base, wander: Wander::new(k as u64 + 1), am_phase: k as f64 / n as f64, take, give, itd, last: 0.0 }
            })
            .collect();
        ChorusRun {
            voices,
            channels,
            dry: (get(DRY, 70.0) / 100.0) as f32,
            feedback: (get(FEEDBACK, 0.0) / 100.0) as f32,
            depth_db: get(MOD_DEPTH, 0.0),
            wander_inc: get(DELAY_RATE, 0.1).max(0.0) / sr,
            am_inc: get(MOD_RATE, 0.1).max(0.0) / sr,
            cubic: on(QUALITY),
        }
    }

    /// Processes a block of planar channels from `input` into `output` across all chorus voices.
    ///
    /// Modulates each voice's delay in `0.5 * base..=1.25 * base` (clamped `>= 1.0` sample to avoid
    /// zero-delay feedback), applies sinusoidal AM attenuation up to `depth_db` dB, and sums voices
    /// into stereo (passing channels `>= 2` through) or power-normalized mono.
    fn run_into(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let frames = input.first().map_or(0, |c| c.len());
        let n = input.len().min(output.len()).min(self.channels.max(1));
        for f in 0..frames {
            let (l, r) = if n >= 2 { (input[0][f], input[1][f]) } else { (input[0][f], input[0][f]) };
            let (mut out_l, mut out_r) = (0.0f32, 0.0f32);
            for v in &mut self.voices {
                let x = v.take.0 * l + v.take.1 * r;
                v.line.push(x + self.feedback * v.last);
                // Wander in -1..=1 maps delay to [0.5, 1.25] * base; floor at 1 sample prevents zero-delay feedback.
                let d = (v.base * (0.875 + 0.375 * v.wander.step(self.wander_inc))).max(1.0);
                v.am_phase = (v.am_phase + self.am_inc).fract();
                // Sine LFO dips amplitude from 0 dB down to -depth_db dB.
                let am = if self.depth_db > 0.0 { 10f64.powf(-self.depth_db * 0.5 * (1.0 - (TAU * v.am_phase).sin()) / 20.0) as f32 } else { 1.0 };
                let near = v.line.read(d, self.cubic);
                v.last = near;
                let (a, b) =
                    if v.itd == (0.0, 0.0) { (near, near) } else { (v.line.read(d + v.itd.0, self.cubic), v.line.read(d + v.itd.1, self.cubic)) };
                out_l += am * v.give.0 * a;
                out_r += am * v.give.1 * b;
            }
            if n >= 2 {
                output[0][f] = self.dry * l + out_l;
                output[1][f] = self.dry * r + out_r;
                for (o, i) in output.iter_mut().zip(input).skip(2) {
                    o[f] = i[f];
                }
            } else if n == 1 {
                output[0][f] = self.dry * l + (out_l + out_r) * std::f32::consts::FRAC_1_SQRT_2;
            }
        }
    }
}

impl Run for ChorusRun {
    /// Processes one offline chunk from `input` into `output`, preserving voice delay and LFO states.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_into(input, output);
        Ok(())
    }
}

impl EffectStream for ChorusRun {
    /// Processes one real-time audio block from `input` into `output`.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_into(input, output);
    }
    /// Clears all voice delay lines and re-seeds each voice's random walk and AM phase deterministically.
    fn reset(&mut self) {
        let n = self.voices.len().max(1);
        for (k, v) in self.voices.iter_mut().enumerate() {
            v.line.clear();
            v.last = 0.0;
            v.wander = Wander::new(k as u64 + 1);
            v.am_phase = k as f64 / n as f64;
        }
    }
}
