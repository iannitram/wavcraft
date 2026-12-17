//! Modulation effects: Chorus, Flanger and Phaser.
//!
//! Chorus: the dry sound is scaled by Dry, voices sit evenly across the Stereo Field (at 100 %
//! each outer voice stays on its own side), and each voice reads its own delay line through a
//! smooth cosine-interpolated random walk `D * (0.875 + 0.375 n(t))` at the Delay Rate with a
//! distinct seed per voice, scaled by Wet. Voices take their input from their side (or both sides
//! averaged when Average Left & Right Channel Input is enabled), sit `Spread` apart in delay,
//! feed back into their own line, and are amplitude-modulated by Modulation Depth at Modulation
//! Rate. Add Binaural Cues delays each voice's far side by up to 0.6 ms. Highest Quality uses
//! cubic interpolation instead of linear.
//!
//! Flanger: the dry sound is `1 - Mix`, the delayed copy is inverted by default (Inverted flips
//! its polarity), and feedback alternates sign per repeat without cross-channel bleed. The delay
//! sweeps between Initial and Final Delay Time using a triangle (or sine when Sinusoidal is set)
//! at the Modulation Rate, with the right channel offset by Stereo Phasing degrees. Special
//! Effects adds a second inverted tap at half the delay.

use std::f64::consts::{PI, TAU};
use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

/// A cosine-interpolated random walk in -1..1 that moves to a new random point `rate` times a
/// second.
#[derive(Clone)]
struct Wander {
    seed: u64,
    phase: f64,
    from: f64,
    to: f64,
}

impl Wander {
    /// Creates a deterministic random-walk generator from `seed`, drawing its initial `from`/`to` endpoints.
    ///
    /// Mixes `seed` with the 64-bit golden-ratio constant and forces the LSB to 1 so the xorshift64*
    /// state can never be zero.
    fn new(seed: u64) -> Wander {
        let mut w = Wander { seed: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, phase: 0.0, from: 0.0, to: 0.0 };
        w.from = w.next_random();
        w.to = w.next_random();
        w
    }
    /// Advances the xorshift64* PRNG and returns a uniform sample in `-1.0..1.0` using 53 mantissa bits.
    fn next_random(&mut self) -> f64 {
        // xorshift64*
        self.seed ^= self.seed >> 12;
        self.seed ^= self.seed << 25;
        self.seed ^= self.seed >> 27;
        let r = self.seed.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        r as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
    /// Advances phase by `inc` (segments per sample, `rate_hz / sample_rate`) and returns the
    /// raised-cosine-interpolated value in `-1.0..=1.0`.
    fn step(&mut self, inc: f64) -> f64 {
        self.phase += inc;
        while self.phase >= 1.0 {
            self.phase -= 1.0;
            self.from = self.to;
            self.to = self.next_random();
        }
        // Raised-cosine easing guarantees zero slope at segment boundaries to avoid pitch clicks.
        self.from + (self.to - self.from) * (1.0 - (PI * self.phase).cos()) * 0.5
    }
}

/// A delay line read at a fractional delay.
#[derive(Clone)]
struct Line {
    buf: Vec<f32>,
    at: usize,
}

impl Line {
    /// Allocates a zeroed circular delay buffer of at least 4 samples (required for 4-point cubic reads).
    fn new(frames: usize) -> Line {
        Line { buf: vec![0.0; frames.max(4)], at: 0 }
    }
    /// Writes sample `x` at the current write cursor and advances the cursor modulo buffer length.
    fn push(&mut self, x: f32) {
        self.buf[self.at] = x;
        self.at = (self.at + 1) % self.buf.len();
    }
    /// The sample `d` frames before the last one pushed (`d` at least 1 for a delay; 0 is the
    /// last sample).
    ///
    /// Clamps `d` to `0.0..=(len - 3)` samples so 4-point Catmull-Rom cubic interpolation (`cubic = true`
    /// and `whole >= 1`) never reads out of bounds; falls back to linear interpolation otherwise.
    fn read(&self, d: f64, cubic: bool) -> f32 {
        let n = self.buf.len();
        let d = d.clamp(0.0, (n - 3) as f64);
        let whole = d.floor() as usize;
        let frac = (d - whole as f64) as f32;
        let at = |k: usize| self.buf[(self.at + 2 * n - 1 - k) % n];
        if cubic && whole >= 1 {
            // 4-point Catmull-Rom cubic polynomial evaluated via Horner's method.
            let (y0, y1, y2, y3) = (at(whole - 1), at(whole), at(whole + 1), at(whole + 2));
            let c1 = 0.5 * (y2 - y0);
            let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
            let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
            ((c3 * frac + c2) * frac + c1) * frac + y1
        } else {
            at(whole) + (at(whole + 1) - at(whole)) * frac
        }
    }
}

// ----- Chorus -----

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
            v.line.buf.iter_mut().for_each(|s| *s = 0.0);
            v.line.at = 0;
            v.last = 0.0;
            v.wander = Wander::new(k as u64 + 1);
            v.am_phase = k as f64 / n as f64;
        }
    }
}

// ----- Flanger -----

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
            l.buf.iter_mut().for_each(|s| *s = 0.0);
            l.at = 0;
        }
        self.last.iter_mut().for_each(|v| *v = 0.0);
        for (c, ph) in self.phase.iter_mut().enumerate() {
            *ph = (self.phase_offset * (c % 2) as f64).fract();
        }
    }
}

// ----- Phaser -----

pub mod phaser {
    pub const STAGES: usize = 0;
    pub const INTENSITY: usize = 1;
    pub const DEPTH: usize = 2;
    pub const RATE: usize = 3;
    pub const PHASE_DIFF: usize = 4;
    pub const UPPER: usize = 5;
    pub const FEEDBACK: usize = 6;
    pub const MIX: usize = 7;
    pub const GAIN: usize = 8;
}

/// Phaser: Stages first-order all-pass filters whose corner frequency sweeps on a log scale from
/// Upper Freq down by up to eight octaves (Depth) and back at Mod Rate, with the right channel
/// offset by Phase Diff degrees; the all-pass output mixes with the input via Intensity, feeds
/// back via Feedback (negative inverts), blends with dry via Mix, and scales by Output Gain.
pub struct Phaser;

const PHASER_PARAMS: [ParamDesc; 9] = [
    ParamDesc::number("stages", "Stages", 1.0, 12.0, 3.0, ""),
    ParamDesc::percent("intensity", "Intensity", 0.0, 100.0, 95.0),
    ParamDesc::percent("depth", "Depth", 0.0, 100.0, 70.0),
    ParamDesc::number("rate", "Mod Rate", 0.0, 5.0, 0.25, "Hz"),
    ParamDesc::number("phase_diff", "Phase Diff", -180.0, 180.0, 0.0, "°"),
    ParamDesc::frequency("upper_hz", "Upper Freq", 20.0, 20000.0, 14000.0),
    ParamDesc::percent("feedback", "Feedback", -90.0, 90.0, 0.0),
    ParamDesc::percent("mix", "Mix", 0.0, 100.0, 50.0),
    ParamDesc::db("gain_db", "Output Gain", -18.0, 6.0, 0.0),
];

impl Effect for Phaser {
    /// Returns the stable machine identifier (`"phaser"`) for this effect.
    fn id(&self) -> &'static str {
        "phaser"
    }
    /// Returns the display name (`"Phaser"`) shown in the UI.
    fn name(&self) -> &'static str {
        "Phaser"
    }
    /// Returns the 9 Phaser parameter descriptors (stages, rate in Hz, phase diff in degrees, upper Hz, gain in dB, and % controls).
    fn parameters(&self) -> &'static [ParamDesc] {
        &PHASER_PARAMS
    }
    /// Creates a stateful offline `Run` instance for `ctx.channels.len()` channels at `ctx.sample_rate` (Hz).
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(PhaserRun::new(p, ctx.channels.len(), ctx.sample_rate))))
    }
    /// Creates a real-time `EffectStream` for `channels` at `rate` (Hz); returns `Ok(None)` if `p.len() != 9`.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if p.len() != PHASER_PARAMS.len() {
            return Ok(None);
        }
        Ok(Some(Box::new(PhaserRun::new(p, channels, rate))))
    }
    /// Unsupported stateless entry point; always returns an error directing callers to `Effect::begin`.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Phaser runs through Effect::begin"))
    }
}

struct PhaserChan {
    /// Each stage's previous input and output.
    state: Vec<(f64, f64)>,
    phase: f64,
    last: f64,
}

struct PhaserRun {
    chans: Vec<PhaserChan>,
    phase_diff: f64,
    sr: f64,
    inc: f64,
    upper: f64,
    octaves: f64,
    intensity: f64,
    feedback: f64,
    mix: f64,
    gain: f64,
}

impl PhaserRun {
    /// Builds per-channel cascaded first-order all-pass states and sweep settings from `p` at `rate` (Hz).
    ///
    /// Clamps `STAGES` to `1..=12`, `UPPER` to `20.0..=(0.45 * rate)` Hz (below Nyquist for bilinear
    /// stability), `DEPTH` to `0.0..=8.0` octaves, `INTENSITY`/`MIX` to `0.0..=1.0`, `FEEDBACK` to
    /// `-0.9..=0.9`, and `RATE` to `>= 0.0` Hz; converts `GAIN` (dB) to linear amplitude.
    fn new(p: &[f64], channels: usize, rate: u32) -> PhaserRun {
        use phaser::*;
        let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let stages = get(STAGES, 3.0).round().clamp(1.0, 12.0) as usize;
        let diff = get(PHASE_DIFF, 0.0) / 360.0;
        PhaserRun {
            chans: (0..channels)
                .map(|c| PhaserChan { state: vec![(0.0, 0.0); stages], phase: (diff * (c % 2) as f64).rem_euclid(1.0), last: 0.0 })
                .collect(),
            phase_diff: diff,
            sr: f64::from(rate),
            inc: get(RATE, 0.25).max(0.0) / f64::from(rate),
            upper: get(UPPER, 14000.0).clamp(20.0, f64::from(rate) * 0.45),
            octaves: get(DEPTH, 70.0).clamp(0.0, 100.0) / 100.0 * 8.0,
            intensity: get(INTENSITY, 95.0).clamp(0.0, 100.0) / 100.0,
            feedback: get(FEEDBACK, 0.0).clamp(-90.0, 90.0) / 100.0,
            mix: get(MIX, 50.0).clamp(0.0, 100.0) / 100.0,
            gain: 10f64.powf(get(GAIN, 0.0) / 20.0),
        }
    }

    /// Processes a block of planar channels from `input` into `output` through the swept all-pass cascade.
    ///
    /// Sweeps corner frequency `fc` (clamped `>= 10.0` Hz) logarithmically via a raised-cosine LFO,
    /// updates the bilinear first-order all-pass coefficient `a = (tan(pi*fc/sr) - 1) / (tan(pi*fc/sr) + 1)`,
    /// applies feedback and normalized phase cancellation, then blends dry/wet and scales by `gain`.
    fn run_into(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        for (ch, (i, o)) in self.chans.iter_mut().zip(input.iter().zip(output.iter_mut())) {
            for (x, y) in i.iter().zip(o.iter_mut()) {
                let lfo = 0.5 - 0.5 * (TAU * ch.phase).cos();
                ch.phase = (ch.phase + self.inc).fract();
                // Exponential sweep moves the notch uniformly in octaves; 10 Hz floor avoids DC lockup.
                let fc = (self.upper * 2f64.powf(-self.octaves * (1.0 - lfo))).max(10.0);
                // Bilinear-transformed 1st-order all-pass coefficient: -90 deg phase shift at fc.
                let t = (PI * fc / self.sr).tan();
                let a = (t - 1.0) / (t + 1.0);
                let x = f64::from(*x);
                let mut v = x + self.feedback * ch.last;
                for (px, py) in &mut ch.state {
                    let out = a * v + *px - a * *py;
                    *px = v;
                    *py = out;
                    v = out;
                }
                ch.last = v;
                // Normalize by (1 + intensity) so passband stays at unity while 180-deg frequencies cancel.
                let phased = (x + self.intensity * v) / (1.0 + self.intensity);
                *y = (self.gain * ((1.0 - self.mix) * x + self.mix * phased)) as f32;
            }
        }
    }
}

impl Run for PhaserRun {
    /// Processes one offline chunk from `input` into `output`, maintaining all-pass and LFO state.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_into(input, output);
        Ok(())
    }
}

impl EffectStream for PhaserRun {
    /// Processes one real-time audio block from `input` into `output`.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_into(input, output);
    }
    /// Clears all-pass stage memories and feedback history, restoring each channel's stereo phase offset.
    fn reset(&mut self) {
        for (c, ch) in self.chans.iter_mut().enumerate() {
            ch.state.iter_mut().for_each(|s| *s = (0.0, 0.0));
            ch.phase = (self.phase_diff * (c % 2) as f64).rem_euclid(1.0);
            ch.last = 0.0;
        }
    }
}
