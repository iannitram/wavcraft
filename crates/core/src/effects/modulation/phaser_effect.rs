//! Multi-stage swept all-pass Phaser effect with stereo phase offset and feedback.

use std::f64::consts::{PI, TAU};
use std::io;

use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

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
