//! Single-band Compressor and Tube-modeled Compressor effects.

use std::collections::VecDeque;
use std::io;

use super::common::{Ahead, Envelope, Latent, Live, coef, compress_db, delay_line, from_db, get, to_db};
use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub mod comp {
    pub const THRESHOLD: usize = 0;
    pub const RATIO: usize = 1;
    pub const ATTACK: usize = 2;
    pub const RELEASE: usize = 3;
    pub const GAIN: usize = 4;
}

static COMP_PARAMS: [ParamDesc; 5] = [
    ParamDesc::db("threshold_db", "Threshold", -60.0, 0.0, 0.0),
    ParamDesc::number("ratio", "Ratio", 1.0, 30.0, 1.0, "x:1"),
    ParamDesc::time("attack_ms", "Attack", 0.0, 500.0, 10.0, "ms"),
    ParamDesc::time("release_ms", "Release", 0.0, 5000.0, 100.0, "ms"),
    ParamDesc::db("gain_db", "Output Gain", -30.0, 30.0, 0.0),
];

/// Audition's Single-band Compressor, as measured on test tones (Audition 2025, 48 kHz): the
/// Tube-modeled Compressor gives the same samples for the same settings.
///
/// - The louder channel's level sets one gain for all channels.
/// - The level detector looks 1 ms ahead and follows the peak with a 0.05 ms rise and a 2.1 ms
///   fall, so a steady sine reads about 0.25 dB under its peak while a square reads its peak.
/// - The static curve is a hard knee: above the threshold the output rises 1/ratio dB per dB.
/// - The gain falls through two one-pole stages, each with a time constant of 0.35 x Attack, and
///   rises through one, with a time constant of Release / 2 (both on linear gain).
///
/// These constants fit Audition's output to about 0.02 dB RMS at Attack 1 / Release 50 and
/// Attack 10 / Release 200 (docs/audition/effects.md).
///
/// Observed Attack 0 / Release 0 behaviour (intentionally matched): with Attack and Release both
/// at 0, Audition applies gain reduction only on odd frames (counted from the start of the range)
/// and on frames where its level detector rises; every other frame passes at unity. In this mode
/// the detector looks 47 frames ahead at 48 kHz, rises immediately and falls with a 14.2 ms time
/// constant, with unsmoothed gain from the static curve (within 0.0005 dB RMS on probe signals).
struct CompCore {
    threshold: f64,
    ratio: f64,
    makeup: f64,
    look: usize,
    lines: Vec<VecDeque<f32>>,
    level: Envelope,
    /// The two gain stages (linear): `fall` follows the target, `gain` follows `fall` down.
    fall: f64,
    gain: f64,
    attack: f64,
    release: f64,
    /// Active when Attack and Release are both 0 (observed alternate-frame behaviour above).
    zero_time: Option<ZeroTimeDetector>,
    /// Frames fed so far; the output frame is `fed - look`.
    fed: u64,
}

/// Instant-rise level detector state used when Attack and Release are both 0.
struct ZeroTimeDetector {
    level: f64,
    fall: f64,
}

/// The detector's look-ahead, rise and fall (ms), and the attack and release time-constant shares.
const COMP_LOOKAHEAD_MS: f64 = 1.0;
const COMP_DETECT_RISE_MS: f64 = 0.05;
const COMP_DETECT_FALL_MS: f64 = 2.1;
const COMP_ATTACK_SHARE: f64 = 0.35;
const COMP_RELEASE_SHARE: f64 = 0.5;
/// Look-ahead (47 frames at 48 kHz) and detector fall time constant (ms) for Attack 0 / Release 0.
const ZERO_TIME_LOOKAHEAD_MS: f64 = 47.0 / 48.0;
const ZERO_TIME_FALL_MS: f64 = 14.2;

impl CompCore {
    /// Initialize the single-band/tube compressor detector, dual-stage attack smoother, and lookahead lines.
    fn new(p: &[f64], channels: usize, rate: u32) -> CompCore {
        let r = f64::from(rate.max(1));
        let attack_ms = get(p, comp::ATTACK, 10.0).clamp(0.0, 500.0);
        let release_ms = get(p, comp::RELEASE, 100.0).clamp(0.0, 5000.0);
        let zero_time =
            (attack_ms == 0.0 && release_ms == 0.0).then(|| ZeroTimeDetector { level: 0.0, fall: (-1.0 / (ZERO_TIME_FALL_MS * 0.001 * r)).exp() });
        let look_ms = if zero_time.is_some() { ZERO_TIME_LOOKAHEAD_MS } else { COMP_LOOKAHEAD_MS };
        let look = ((look_ms * 0.001 * r).round() as usize).max(1);
        let attack = attack_ms * COMP_ATTACK_SHARE;
        let release = release_ms * COMP_RELEASE_SHARE;
        CompCore {
            threshold: get(p, comp::THRESHOLD, 0.0).clamp(-60.0, 0.0),
            ratio: get(p, comp::RATIO, 1.0).clamp(1.0, 30.0),
            makeup: from_db(get(p, comp::GAIN, 0.0).clamp(-30.0, 30.0)),
            look,
            lines: (0..channels.max(1)).map(|_| delay_line(look)).collect(),
            level: Envelope::new(COMP_DETECT_RISE_MS, COMP_DETECT_FALL_MS, r),
            fall: 1.0,
            gain: 1.0,
            attack: coef(attack, r),
            release: coef(release, r),
            zero_time,
            fed: 0,
        }
    }

    /// The gain (linear) for one frame whose louder channel is at `peak`.
    fn step(&mut self, peak: f64) -> f64 {
        let frame = self.fed.wrapping_sub(self.look as u64);
        self.fed += 1;
        if let Some(z) = &mut self.zero_time {
            let rose = peak > z.level;
            z.level = if rose { peak } else { z.level * z.fall };
            if frame % 2 == 1 || rose {
                return from_db(compress_db(to_db(z.level), self.threshold, self.ratio, 0.0));
            }
            return 1.0;
        }
        let e = self.level.step(peak);
        let target = from_db(compress_db(to_db(e), self.threshold, self.ratio, 0.0));
        let k = if target < self.fall { self.attack } else { self.release };
        self.fall += k * (target - self.fall);
        // Second one-pole stage softens gain drops while letting releases track the first stage immediately.
        if self.fall < self.gain {
            self.gain += self.attack * (self.fall - self.gain);
        } else {
            self.gain = self.fall;
        }
        self.gain
    }
}

impl Latent for CompCore {
    /// Return the compressor's detector lookahead latency in frames.
    fn latency(&self) -> usize {
        self.look
    }
    /// Detect the linked peak across channels, step the gain computer, and scale delayed samples with makeup gain.
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let frames = input.first().map_or(0, |c| c.len());
        let chans = input.len().min(output.len()).min(self.lines.len());
        for f in 0..frames {
            let peak = input.iter().take(chans).map(|c| f64::from(c[f]).abs()).fold(0.0, f64::max);
            let g = self.step(peak) * self.makeup;
            for c in 0..chans {
                self.lines[c].push_back(input[c][f]);
                let d = f64::from(self.lines[c].pop_front().unwrap_or(0.0));
                output[c][f] = (d * g) as f32;
            }
        }
    }
    /// Reset the level envelope, dual gain stages, zero-time detector, and lookahead delay lines.
    fn clear(&mut self) {
        self.level.e = 0.0;
        self.fall = 1.0;
        self.gain = 1.0;
        self.fed = 0;
        if let Some(z) = &mut self.zero_time {
            z.level = 0.0;
        }
        for line in &mut self.lines {
            line.iter_mut().for_each(|v| *v = 0.0);
        }
    }
}

pub struct SingleBandCompressor;
pub struct TubeCompressor;

impl Effect for SingleBandCompressor {
    /// Return the stable effect identifier (`"single_band_compressor"`).
    fn id(&self) -> &'static str {
        "single_band_compressor"
    }
    /// Return the display name (`"Single-band Compressor"`).
    fn name(&self) -> &'static str {
        "Single-band Compressor"
    }
    /// Return the threshold, ratio, attack, release, and output-gain parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &COMP_PARAMS
    }
    /// Start an offline lookahead-compensated Single-band Compressor run.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Ahead::new(ctx, Box::new(CompCore::new(p, ctx.channels.len(), ctx.sample_rate))))))
    }
    /// Create a real-time Effects Rack Single-band Compressor stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Live(Box::new(CompCore::new(p, channels, rate))))))
    }
    /// Reject stateless processing because the compressor requires lookahead and gain-smoother state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Single-band Compressor runs through Effect::begin"))
    }
}

impl Effect for TubeCompressor {
    /// Return the stable effect identifier (`"tube_compressor"`).
    fn id(&self) -> &'static str {
        "tube_compressor"
    }
    /// Return the display name (`"Tube-modeled Compressor"`).
    fn name(&self) -> &'static str {
        "Tube-modeled Compressor"
    }
    /// Return the shared threshold, ratio, attack, release, and output-gain parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &COMP_PARAMS
    }
    /// Start an offline lookahead-compensated Tube-modeled Compressor run.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Ahead::new(ctx, Box::new(CompCore::new(p, ctx.channels.len(), ctx.sample_rate))))))
    }
    /// Create a real-time Effects Rack Tube-modeled Compressor stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Live(Box::new(CompCore::new(p, channels, rate))))))
    }
    /// Reject stateless processing because the tube compressor requires lookahead and gain-smoother state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Tube-modeled Compressor runs through Effect::begin"))
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::*;

    #[test]
    fn single_band_compressor_reduces_by_the_ratio() {
        assert!((compress_db(-10.0, -20.0, 2.0, 0.0) + 5.0).abs() < 1e-9);
        assert_eq!(compress_db(-30.0, -20.0, 4.0, 0.0), 0.0);
        // A square at 0.5 (-6.02 dB) is 13.98 dB over: Audition turns it down by 13.98 x 3/4.
        let mut core = CompCore::new(&[-20.0, 4.0, 1.0, 50.0, 0.0], 1, 48_000);
        let x: Vec<f32> = (0..9600).map(|n| if (n / 24) % 2 == 0 { 0.5 } else { -0.5 }).collect();
        let mut y = vec![0.0f32; x.len()];
        core.run(&[&x], &mut [&mut y]);
        let want = 0.5 * from_db(-13.979_4 * 0.75);
        assert!((f64::from(y[9599].abs()) - want).abs() < 1e-3, "{}", y[9599]);
        // The output lags by the 1 ms look-ahead.
        assert_eq!(core.latency(), 48);
    }

    /// Audition's measured gain on a 1 kHz sine at -6 dBFS (threshold -20, 4:1, attack 10 ms,
    /// release 200 ms): -10.31 dB once settled, against -10.5 for the sine's peak.
    #[test]
    fn single_band_compressor_settles_where_audition_does_on_a_sine() {
        let mut core = CompCore::new(&[-20.0, 4.0, 10.0, 200.0, 0.0], 1, 48_000);
        let x: Vec<f32> = (0..48_000).map(|n| (0.501_187 * (2.0 * PI * f64::from(n) / 48.0).sin()) as f32).collect();
        let mut y = vec![0.0f32; x.len()];
        core.run(&[&x], &mut [&mut y]);
        let peak = y[40_000..].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let g = to_db(f64::from(peak) / 0.501_187);
        assert!((g + 10.31).abs() < 0.05, "{g}");
    }

    /// Observed Attack 0 / Release 0 behaviour (intentionally matched): a square over the
    /// threshold is compressed on odd frames only (0 and -6.0 dB alternating).
    #[test]
    fn compressor_at_zero_times_matches_alternate_frame_behaviour() {
        let mut core = CompCore::new(&[-20.0, 4.0, 0.0, 0.0, 0.0], 1, 48_000);
        let x: Vec<f32> = (0..4800).map(|n| if (n / 24) % 2 == 0 { 0.251_189 } else { -0.251_189 }).collect();
        let mut y = vec![0.0f32; x.len()];
        core.run(&[&x], &mut [&mut y]);
        let look = core.latency();
        assert_eq!(look, 47);
        for out in 1000..1100 {
            let g = to_db(f64::from(y[out + look] / x[out]));
            let want = if out % 2 == 1 { -6.0 } else { 0.0 };
            assert!((g - want).abs() < 0.01, "frame {out}: {g}");
        }
    }
}
