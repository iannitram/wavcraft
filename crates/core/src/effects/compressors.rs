//! Audition's Amplitude and Compression processors that WavCraft lacked: Hard Limiter,
//! Single-band Compressor, Tube-modeled Compressor, Multiband Compressor and Dynamics Processing.
//! The controls, their ranges and the factory presets were read from Audition 2025's dialogs
//! (2026-12-09); the processing follows Audition's published descriptions of each control.
//!
//! Common shape: a level detector feeds a static curve (input dB to output dB), the difference
//! is the gain in dB, and that gain moves towards its target at the attack time when it falls
//! and the release time when it rises. Times are one-pole time constants.
//!
//! Lookahead (Hard Limiter, Dynamics Processing) delays the audio inside a stream. The offline
//! run ([`Ahead`]) reads that many frames past each chunk from the document, so the processed
//! range stays aligned with the original.

use std::collections::VecDeque;
use std::f64::consts::PI;
use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};
use crate::doc::DocState;

/// Level floor for silence, dB.
const FLOOR_DB: f64 = -200.0;

/// Convert linear amplitude `x` to decibels, clamping signals at or below `1e-10` to [`FLOOR_DB`].
fn to_db(x: f64) -> f64 {
    if x > 1e-10 { 20.0 * x.log10() } else { FLOOR_DB }
}

/// Convert a decibel level `db` to a linear amplitude multiplier (`10^(db / 20)`).
fn from_db(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// The share a one-pole follower moves each frame for a time constant of `ms`.
fn coef(ms: f64, rate: f64) -> f64 {
    if ms <= 0.0 { 1.0 } else { 1.0 - (-1.0 / (ms * 0.001 * rate)).exp() }
}

/// Read finite parameter `i` from `p`, falling back to `d` when absent or non-finite.
fn get(p: &[f64], i: usize, d: f64) -> f64 {
    p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d)
}

/// A processor with a fixed latency in frames (its output lags its input by that much).
pub(super) trait Latent: Send {
    /// Return this processor's fixed lookahead latency in frames.
    fn latency(&self) -> usize;
    /// Process one multi-channel block from `input` into `output` without allocating.
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]);
    /// Reset all delay lines, envelopes, gain smoothers, and sidechain filters to rest.
    fn clear(&mut self);
}

/// The offline run of a [`Latent`]: it feeds the processor the audio `latency` frames ahead of
/// each chunk, read from the document (silence past the range), so the output lines up.
pub(super) struct Ahead {
    doc: DocState,
    range: std::ops::Range<u64>,
    channels: Vec<usize>,
    inner: Box<dyn Latent>,
    primed: bool,
    bufs: Vec<Vec<f32>>,
    outs: Vec<Vec<f32>>,
}

impl Ahead {
    /// Wrap `inner` in an offline lookahead runner that reads ahead from `ctx.doc` to preserve alignment.
    pub(super) fn new(ctx: &RunContext, inner: Box<dyn Latent>) -> Ahead {
        let n = ctx.channels.len();
        Ahead {
            doc: ctx.doc.clone(),
            range: ctx.range.clone(),
            channels: ctx.channels.clone(),
            inner,
            primed: false,
            bufs: vec![Vec::new(); n],
            outs: vec![Vec::new(); n],
        }
    }

    /// Read `len` frames from `from` for every channel into `bufs`, silence outside the range.
    fn read(&mut self, from: u64, len: usize) -> io::Result<()> {
        for (b, &ch) in self.bufs.iter_mut().zip(&self.channels) {
            b.clear();
            b.resize(len, 0.0);
            let lo = from.max(self.range.start);
            let hi = (from + len as u64).min(self.range.end);
            if hi > lo {
                let at = (lo - from) as usize;
                let want = (hi - lo) as usize;
                let got = self.doc.read(ch, lo, &mut b[at..at + want])?;
                if got != want {
                    return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length"));
                }
            }
        }
        Ok(())
    }

    /// Run `inner` over `len` frames currently staged in `self.bufs`, storing aligned output in `self.outs`.
    fn feed(&mut self, len: usize) {
        for o in self.outs.iter_mut() {
            o.clear();
            o.resize(len, 0.0);
        }
        let ins: Vec<&[f32]> = self.bufs.iter().map(|b| b.as_slice()).collect();
        let mut outs: Vec<&mut [f32]> = self.outs.iter_mut().map(|o| o.as_mut_slice()).collect();
        self.inner.run(&ins, &mut outs);
    }
}

impl Run for Ahead {
    /// Prime the lookahead buffer on the first chunk, then read `latency` frames ahead so output aligns with `first_frame`.
    fn process(&mut self, first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        let lat = self.inner.latency();
        if !self.primed {
            self.primed = true;
            if lat > 0 {
                self.read(first_frame, lat)?;
                self.feed(lat);
            }
        }
        let n = input.first().map_or(0, |c| c.len());
        self.read(first_frame + lat as u64, n)?;
        self.feed(n);
        for (o, src) in output.iter_mut().zip(&self.outs) {
            o.copy_from_slice(&src[..o.len().min(src.len())]);
        }
        Ok(())
    }
}

/// The rack stream of a [`Latent`] (it keeps its latency).
pub(super) struct Live(pub(super) Box<dyn Latent>);

impl EffectStream for Live {
    /// Forward a live Effects Rack audio block to the wrapped latent processor.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.0.run(input, output);
    }
    /// Clear the wrapped processor's internal delay lines and detector states.
    fn reset(&mut self) {
        self.0.clear();
    }
}

/// A delay line of `look` zeros with room to push before popping.
fn delay_line(look: usize) -> VecDeque<f32> {
    let mut d = VecDeque::with_capacity(look + 2);
    d.extend(std::iter::repeat_n(0.0f32, look));
    d
}

/// A gain smoother: moves `g` (dB) towards a target at the attack share when the target is lower
/// and the release share when it is higher.
#[derive(Clone, Copy)]
struct Smooth {
    g: f64,
    att: f64,
    rel: f64,
}

impl Smooth {
    /// Create a gain-reduction smoother initialized at 0 dB with attack/release time constants in ms.
    fn new(att_ms: f64, rel_ms: f64, rate: f64) -> Smooth {
        Smooth { g: 0.0, att: coef(att_ms, rate), rel: coef(rel_ms, rate) }
    }
    /// Advance one frame toward `target` (dB), using attack when gain falls and release when it recovers.
    fn step(&mut self, target: f64) -> f64 {
        let k = if target < self.g { self.att } else { self.rel };
        self.g += k * (target - self.g);
        self.g
    }
}

/// A peak envelope (linear) with attack and release.
#[derive(Clone, Copy)]
struct Envelope {
    e: f64,
    att: f64,
    rel: f64,
}

impl Envelope {
    /// Create a linear peak envelope follower initialized at 0 with attack/release time constants in ms.
    fn new(att_ms: f64, rel_ms: f64, rate: f64) -> Envelope {
        Envelope { e: 0.0, att: coef(att_ms, rate), rel: coef(rel_ms, rate) }
    }
    /// Advance the envelope one frame toward linear input level `x`.
    fn step(&mut self, x: f64) -> f64 {
        let k = if x > self.e { self.att } else { self.rel };
        self.e += k * (x - self.e);
        self.e
    }
}

// ---------------------------------------------------------------------------------------------
// Hard Limiter

pub mod limiter {
    pub const MODE: usize = 0;
    pub const MAX_DB: usize = 1;
    pub const BOOST_DB: usize = 2;
    pub const LOOKAHEAD: usize = 3;
    pub const RELEASE: usize = 4;
    pub const LINK: usize = 5;
}

pub struct HardLimiter;

static LIMITER_PARAMS: [ParamDesc; 6] = [
    ParamDesc::choice("mode", "Peak or True Peak", &["Peak", "True Peak"], 0),
    ParamDesc::db("max_amplitude_db", "Maximum Amplitude", -100.0, 0.0, -0.1),
    ParamDesc::db("boost_db", "Input Boost", -100.0, 50.0, 0.0),
    ParamDesc::time("lookahead_ms", "Look-Ahead Time", 1.0, 20.0, 7.0, "ms"),
    ParamDesc::time("release_ms", "Release Time", 10.0, 200.0, 100.0, "ms"),
    ParamDesc::choice("link", "Link Channels", &["off", "on"], 1),
];

/// Brick-wall limiter: input boost, then a gain that is the smallest needed anywhere in the
/// next look-ahead window (so it is already down when a peak arrives), eased in over that window
/// and released at the release time. True Peak also counts the peaks between samples (estimated
/// by cubic interpolation at three points between each pair). A final clamp keeps every sample
/// at or under the ceiling.
struct LimiterCore {
    ceiling: f64,
    boost: f64,
    look: usize,
    rel: f64,
    link: bool,
    true_peak: bool,
    /// Per gain lane (one when linked): sliding window minimum of needed gain.
    lanes: Vec<Lane>,
    /// Delay lines per channel.
    lines: Vec<VecDeque<f32>>,
    /// Per-channel needed gain scratch (avoids allocating in the audio callback).
    needs: Vec<f64>,
    /// Last four samples per channel, for the true-peak estimate.
    hist: Vec<[f64; 4]>,
}

struct Lane {
    t: u64,
    window: VecDeque<(u64, f64)>,
    held: f64,
    boxed: VecDeque<f64>,
    sum: f64,
}

impl Lane {
    /// Preallocate monotonic-minimum and boxcar-smoothing deques for a `look`-frame lookahead window.
    fn with_capacity(look: usize) -> Lane {
        Lane { t: 0, window: VecDeque::with_capacity(look + 2), held: 1.0, boxed: VecDeque::with_capacity(look + 2), sum: 0.0 }
    }
    /// Push the gain needed now; returns the gain for the frame `look` frames ago.
    fn step(&mut self, need: f64, look: usize, rel: f64) -> f64 {
        let t = self.t;
        self.t += 1;
        // Monotonic deque maintains the minimum required gain across the next `look` frames in O(1) amortized time.
        while self.window.back().is_some_and(|(_, v)| *v >= need) {
            self.window.pop_back();
        }
        self.window.push_back((t, need));
        while self.window.front().is_some_and(|(i, _)| *i + (look as u64) < t) {
            self.window.pop_front();
        }
        let m = self.window.front().map_or(1.0, |(_, v)| *v);
        // Release towards unity, never above what the window needs.
        self.held = (self.held + rel * (1.0 - self.held)).min(m);
        self.boxed.push_back(self.held);
        self.sum += self.held;
        if self.boxed.len() > look {
            self.sum -= self.boxed.pop_front().unwrap_or(1.0);
        }
        // Boxcar moving average over `look` frames eases gain transitions linearly into upcoming peaks.
        (self.sum / self.boxed.len().max(1) as f64).clamp(0.0, 1.0)
    }
}

impl LimiterCore {
    /// Configure ceiling, input boost, lookahead delay lines, and peak/true-peak lanes from `p`.
    fn new(p: &[f64], channels: usize, rate: u32) -> LimiterCore {
        let rate = f64::from(rate.max(1));
        let look = ((get(p, limiter::LOOKAHEAD, 7.0).clamp(1.0, 20.0) * 0.001 * rate).round() as usize).max(1);
        let link = get(p, limiter::LINK, 1.0) >= 0.5;
        let lanes = if link { 1 } else { channels.max(1) };
        LimiterCore {
            ceiling: from_db(get(p, limiter::MAX_DB, -0.1).clamp(-100.0, 0.0)),
            boost: from_db(get(p, limiter::BOOST_DB, 0.0).clamp(-100.0, 50.0)),
            look,
            rel: coef(get(p, limiter::RELEASE, 100.0).clamp(1.0, 2000.0), rate),
            link,
            true_peak: get(p, limiter::MODE, 0.0) >= 0.5,
            lanes: (0..lanes).map(|_| Lane::with_capacity(look)).collect(),
            lines: (0..channels).map(|_| delay_line(look)).collect(),
            needs: vec![1.0; channels],
            hist: vec![[0.0; 4]; channels],
        }
    }

    /// Update channel `c`'s 4-sample history and return its sample peak or Catmull-Rom 4x true-peak estimate.
    fn peak_of(&mut self, c: usize, x: f64) -> f64 {
        let h = &mut self.hist[c];
        h.rotate_left(1);
        h[3] = x;
        if !self.true_peak {
            return x.abs();
        }
        // Catmull-Rom between h[1] and h[2] at quarter steps.
        let [p0, p1, p2, p3] = *h;
        let mut m = p2.abs().max(p1.abs());
        for t in [0.25, 0.5, 0.75] {
            let v = 0.5 * (2.0 * p1 + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t * t * t);
            m = m.max(v.abs());
        }
        m.max(x.abs())
    }
}

impl Latent for LimiterCore {
    /// Return the limiter's lookahead delay in frames.
    fn latency(&self) -> usize {
        self.look
    }
    /// Boost input, compute linked or per-channel lookahead gain, apply it to delayed samples, and clamp at ceiling.
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let frames = input.first().map_or(0, |c| c.len());
        let chans = input.len().min(output.len()).min(self.lines.len());
        for f in 0..frames {
            let mut linked_need = 1.0f64;
            for (c, inp) in input.iter().enumerate().take(chans) {
                let raw = f64::from(inp[f]);
                let x = if raw.is_finite() { raw * self.boost } else { 0.0 };
                let pk = self.peak_of(c, x);
                let need = if pk > self.ceiling { self.ceiling / pk } else { 1.0 };
                linked_need = linked_need.min(need);
                self.needs[c] = need;
                self.lines[c].push_back(x as f32);
            }
            let look = self.look;
            let rel = self.rel;
            if self.link {
                let g = self.lanes[0].step(linked_need, look, rel);
                for (line, out) in self.lines.iter_mut().zip(output.iter_mut()).take(chans) {
                    let d = f64::from(line.pop_front().unwrap_or(0.0));
                    out[f] = (d * g).clamp(-self.ceiling, self.ceiling) as f32;
                }
            } else {
                for (((lane, need), line), out) in
                    self.lanes.iter_mut().zip(self.needs.iter().copied()).zip(self.lines.iter_mut()).zip(output.iter_mut()).take(chans)
                {
                    let g = lane.step(need, look, rel);
                    let d = f64::from(line.pop_front().unwrap_or(0.0));
                    out[f] = (d * g).clamp(-self.ceiling, self.ceiling) as f32;
                }
            }
        }
    }
    /// Zero all limiter delay lines, true-peak histories, and gain-smoothing deques.
    fn clear(&mut self) {
        for l in &mut self.lanes {
            l.t = 0;
            l.window.clear();
            l.held = 1.0;
            l.boxed.clear();
            l.sum = 0.0;
        }
        for line in &mut self.lines {
            line.iter_mut().for_each(|v| *v = 0.0);
        }
        self.hist.iter_mut().for_each(|h| *h = [0.0; 4]);
    }
}

impl Effect for HardLimiter {
    /// Return the stable effect identifier (`"hard_limiter"`).
    fn id(&self) -> &'static str {
        "hard_limiter"
    }
    /// Return the display name (`"Hard Limiter"`).
    fn name(&self) -> &'static str {
        "Hard Limiter"
    }
    /// Return the peak/true-peak mode, ceiling, boost, lookahead, release, and link parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &LIMITER_PARAMS
    }
    /// Start an offline lookahead-compensated Hard Limiter run.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Ahead::new(ctx, Box::new(LimiterCore::new(p, ctx.channels.len(), ctx.sample_rate))))))
    }
    /// Create a real-time Effects Rack Hard Limiter stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Live(Box::new(LimiterCore::new(p, channels, rate))))))
    }
    /// Reject stateless processing because the hard limiter requires lookahead buffering and state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Hard Limiter runs through Effect::begin"))
    }
}

// ---------------------------------------------------------------------------------------------
// Single-band and Tube-modeled Compressor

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

/// The gain reduction (dB, at most 0) of a compressor at `level` dB: hard knee, or a quadratic
/// soft knee `knee` dB wide.
fn compress_db(level: f64, threshold: f64, ratio: f64, knee: f64) -> f64 {
    let over = level - threshold;
    let slope = 1.0 / ratio.max(1.0) - 1.0;
    if knee > 0.0 && over.abs() <= knee / 2.0 {
        let t = over + knee / 2.0;
        // Quadratic soft-knee transition joins 0 dB below threshold - knee/2 to linear slope above threshold + knee/2.
        slope * t * t / (2.0 * knee)
    } else if over > 0.0 {
        slope * over
    } else {
        0.0
    }
}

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

// ---------------------------------------------------------------------------------------------
// Biquads shared by the multiband crossovers and the Dynamics Processing side chain

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    /// Design an RBJ Audio EQ Cookbook 2nd-order low-pass biquad at `fc` Hz with quality factor `q`.
    fn lowpass(fc: f64, q: f64, rate: f64) -> Biquad {
        let w = 2.0 * PI * (fc / rate).clamp(1e-5, 0.49);
        let (s, c) = w.sin_cos();
        let a = s / (2.0 * q);
        let a0 = 1.0 + a;
        Biquad { b0: (1.0 - c) / 2.0 / a0, b1: (1.0 - c) / a0, b2: (1.0 - c) / 2.0 / a0, a1: -2.0 * c / a0, a2: (1.0 - a) / a0, z1: 0.0, z2: 0.0 }
    }
    /// Design an RBJ Audio EQ Cookbook 2nd-order high-pass biquad at `fc` Hz with quality factor `q`.
    fn highpass(fc: f64, q: f64, rate: f64) -> Biquad {
        let w = 2.0 * PI * (fc / rate).clamp(1e-5, 0.49);
        let (s, c) = w.sin_cos();
        let a = s / (2.0 * q);
        let a0 = 1.0 + a;
        Biquad { b0: (1.0 + c) / 2.0 / a0, b1: -(1.0 + c) / a0, b2: (1.0 + c) / 2.0 / a0, a1: -2.0 * c / a0, a2: (1.0 - a) / a0, z1: 0.0, z2: 0.0 }
    }
    /// Advance one sample through this transposed Direct Form II biquad section.
    fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
    /// Zero the biquad's transposed Direct Form II delay registers `z1` and `z2`.
    fn clear(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

const BUTTER_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// A Linkwitz-Riley 4th-order split: two Butterworth sections each way. `lp + hp` is an allpass.
#[derive(Clone, Copy)]
struct Split {
    lp: [Biquad; 2],
    hp: [Biquad; 2],
}

impl Split {
    /// Build a 4th-order Linkwitz-Riley crossover at `fc` Hz from paired Butterworth low-pass and high-pass sections.
    fn new(fc: f64, rate: f64) -> Split {
        Split { lp: [Biquad::lowpass(fc, BUTTER_Q, rate); 2], hp: [Biquad::highpass(fc, BUTTER_Q, rate); 2] }
    }
    /// Split one sample into phase-aligned `(low, high)` outputs whose sum is an allpass.
    fn tick(&mut self, x: f64) -> (f64, f64) {
        let l = self.lp[0].tick(x);
        let l = self.lp[1].tick(l);
        let h = self.hp[0].tick(x);
        let h = self.hp[1].tick(h);
        (l, h)
    }
    /// Reset delay states in all four Butterworth biquad sections of this crossover.
    fn clear(&mut self) {
        self.lp.iter_mut().chain(self.hp.iter_mut()).for_each(Biquad::clear);
    }
}

// ---------------------------------------------------------------------------------------------
// Multiband Compressor

pub mod multiband {
    pub const LOW: usize = 0;
    pub const MID: usize = 1;
    pub const HIGH: usize = 2;
    /// Band `b` (0..4) settings start at `BAND + b * STRIDE`: threshold, gain, ratio, attack,
    /// release, solo, bypass.
    pub const BAND: usize = 3;
    pub const STRIDE: usize = 7;
    pub const LIMIT_BYPASS: usize = 31;
    pub const LIMIT_THRESHOLD: usize = 32;
    pub const LIMIT_MARGIN: usize = 33;
    pub const LIMIT_ATTACK: usize = 34;
    pub const LIMIT_RELEASE: usize = 35;
    pub const OUTPUT_GAIN: usize = 36;
    pub const BRICKWALL: usize = 37;
    pub const SPECTRUM_INPUT: usize = 38;
    pub const LINK_BANDS: usize = 39;
}

macro_rules! band_params {
    ($t:literal, $g:literal, $r:literal, $a:literal, $rl:literal, $s:literal, $b:literal, $n:literal) => {
        [
            ParamDesc::db($t, concat!("Band ", $n, " Threshold"), -60.0, 0.0, 0.0),
            ParamDesc::db($g, concat!("Band ", $n, " Gain"), -18.0, 18.0, 0.0),
            ParamDesc::number($r, concat!("Band ", $n, " Ratio"), 1.0, 30.0, 2.0, "x:1"),
            ParamDesc::time($a, concat!("Band ", $n, " Attack"), 0.0, 500.0, 10.0, "ms"),
            ParamDesc::time($rl, concat!("Band ", $n, " Release"), 0.0, 5000.0, 100.0, "ms"),
            ParamDesc::choice($s, concat!("Band ", $n, " Solo"), &["off", "on"], 0),
            ParamDesc::choice($b, concat!("Band ", $n, " Bypass"), &["off", "on"], 0),
        ]
    };
}

static MULTIBAND_PARAMS: [ParamDesc; 40] = {
    const B1: [ParamDesc; 7] =
        band_params!("b1_threshold_db", "b1_gain_db", "b1_ratio", "b1_attack_ms", "b1_release_ms", "b1_solo", "b1_bypass", "1");
    const B2: [ParamDesc; 7] =
        band_params!("b2_threshold_db", "b2_gain_db", "b2_ratio", "b2_attack_ms", "b2_release_ms", "b2_solo", "b2_bypass", "2");
    const B3: [ParamDesc; 7] =
        band_params!("b3_threshold_db", "b3_gain_db", "b3_ratio", "b3_attack_ms", "b3_release_ms", "b3_solo", "b3_bypass", "3");
    const B4: [ParamDesc; 7] =
        band_params!("b4_threshold_db", "b4_gain_db", "b4_ratio", "b4_attack_ms", "b4_release_ms", "b4_solo", "b4_bypass", "4");
    let mut p = [ParamDesc::frequency("low_hz", "Crossover Low", 20.0, 22000.0, 120.0); 40];
    p[multiband::MID] = ParamDesc::frequency("mid_hz", "Crossover Mid", 20.0, 22000.0, 2000.0);
    p[multiband::HIGH] = ParamDesc::frequency("high_hz", "Crossover High", 20.0, 22000.0, 10000.0);
    let mut i = 0;
    while i < 7 {
        p[multiband::BAND + i] = B1[i];
        p[multiband::BAND + multiband::STRIDE + i] = B2[i];
        p[multiband::BAND + 2 * multiband::STRIDE + i] = B3[i];
        p[multiband::BAND + 3 * multiband::STRIDE + i] = B4[i];
        i += 1;
    }
    p[multiband::LIMIT_BYPASS] = ParamDesc::choice("limit_bypass", "Limiter Bypass", &["off", "on"], 0);
    p[multiband::LIMIT_THRESHOLD] = ParamDesc::db("limit_threshold_db", "Limiter Threshold", -60.0, 0.0, 0.0);
    p[multiband::LIMIT_MARGIN] = ParamDesc::db("limit_margin_db", "Limiter Margin", -60.0, 0.0, 0.0);
    p[multiband::LIMIT_ATTACK] = ParamDesc::time("limit_attack_ms", "Limiter Attack", 0.0, 500.0, 4.0, "ms");
    p[multiband::LIMIT_RELEASE] = ParamDesc::time("limit_release_ms", "Limiter Release", 0.0, 5000.0, 500.0, "ms");
    p[multiband::OUTPUT_GAIN] = ParamDesc::db("output_gain_db", "Output Gain", -18.0, 18.0, 0.0);
    p[multiband::BRICKWALL] = ParamDesc::choice("brickwall", "Brickwall Limiter", &["off", "on"], 0);
    p[multiband::SPECTRUM_INPUT] = ParamDesc::choice("spectrum_on_input", "Spectrum on Input", &["off", "on"], 0);
    p[multiband::LINK_BANDS] = ParamDesc::choice("link_bands", "Link Band Controls", &["off", "on"], 0);
    p
};

struct BandComp {
    threshold: f64,
    ratio: f64,
    gain: f64,
    smooth: Smooth,
    active: bool,
}

/// Four LR4 bands (lower bands pass the upper crossovers' allpass so they sum flat), a
/// compressor per band (linked across channels), output gain, then the limiter: above its
/// threshold the level is held there, then the output is raised so the threshold lands on the
/// margin; Brickwall clamps every sample at the margin.
struct MultibandCore {
    /// Per channel: splits [low, mid, high] and allpass compensation copies.
    splits: Vec<[Split; 3]>,
    /// Per channel: band 1 through mid+high allpass, band 2 through high allpass.
    comp1: Vec<[Split; 2]>,
    comp2: Vec<Split>,
    bands: [BandComp; 4],
    any_solo: bool,
    solo: [bool; 4],
    out_gain: f64,
    limit_on: bool,
    limit_threshold: f64,
    limit_margin: f64,
    limit_smooth: Smooth,
    limit_env: Envelope,
    brickwall: bool,
    scratch: Vec<[f64; 4]>,
}

impl MultibandCore {
    /// Construct the 4-band LR4 crossover network, phase-compensation allpasses, per-band compressors, and output limiter.
    fn new(p: &[f64], channels: usize, rate: u32) -> MultibandCore {
        let r = f64::from(rate);
        let nyq = (0.45 * r).max(20.0);
        let low = get(p, multiband::LOW, 120.0).clamp(20.0, nyq);
        let mid = get(p, multiband::MID, 2000.0).clamp(low, nyq);
        let high = get(p, multiband::HIGH, 10000.0).clamp(mid, nyq);
        let band = |b: usize| {
            let at = multiband::BAND + b * multiband::STRIDE;
            BandComp {
                threshold: get(p, at, 0.0),
                gain: get(p, at + 1, 0.0),
                ratio: get(p, at + 2, 2.0).max(1.0),
                smooth: Smooth::new(get(p, at + 3, 10.0).max(0.0), get(p, at + 4, 100.0).max(0.0), r),
                active: get(p, at + 6, 0.0) < 0.5,
            }
        };
        let solo: [bool; 4] = std::array::from_fn(|b| get(p, multiband::BAND + b * multiband::STRIDE + 5, 0.0) >= 0.5);
        MultibandCore {
            splits: (0..channels).map(|_| [Split::new(low, r), Split::new(mid, r), Split::new(high, r)]).collect(),
            comp1: (0..channels).map(|_| [Split::new(mid, r), Split::new(high, r)]).collect(),
            comp2: (0..channels).map(|_| Split::new(high, r)).collect(),
            bands: [band(0), band(1), band(2), band(3)],
            any_solo: solo.iter().any(|s| *s),
            solo,
            out_gain: from_db(get(p, multiband::OUTPUT_GAIN, 0.0)),
            limit_on: get(p, multiband::LIMIT_BYPASS, 0.0) < 0.5,
            limit_threshold: get(p, multiband::LIMIT_THRESHOLD, 0.0),
            limit_margin: get(p, multiband::LIMIT_MARGIN, 0.0),
            limit_smooth: Smooth::new(get(p, multiband::LIMIT_ATTACK, 4.0).max(0.0), get(p, multiband::LIMIT_RELEASE, 500.0).max(0.0), r),
            limit_env: Envelope::new(0.0, get(p, multiband::LIMIT_RELEASE, 500.0).max(0.0), r),
            brickwall: get(p, multiband::BRICKWALL, 0.0) >= 0.5,
            scratch: vec![[0.0; 4]; channels],
        }
    }

    /// Split channels into 4 phase-aligned bands, compress each band, sum with solo/gain, and apply the output limiter.
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let frames = input.first().map_or(0, |c| c.len());
        let chans = input.len().min(output.len()).min(self.splits.len());
        let ceiling = from_db(self.limit_margin);
        for f in 0..frames {
            // Split every channel into four bands.
            let mut peaks = [0.0f64; 4];
            for (c, inp) in input.iter().enumerate().take(chans) {
                let x = f64::from(inp[f]);
                let [s0, s1, s2] = &mut self.splits[c];
                let (b1, rest) = s0.tick(x);
                let (b2, rest) = s1.tick(rest);
                let (b3, b4) = s2.tick(rest);
                // Pass lower bands through upper crossovers' lp+hp sum (allpass) so all 4 bands share identical phase shift.
                let [c1a, c1b] = &mut self.comp1[c];
                let (l, h) = c1a.tick(b1);
                let (l, h2) = c1b.tick(l + h);
                let b1 = l + h2;
                let (l, h) = self.comp2[c].tick(b2);
                let b2 = l + h;
                let v = [b1, b2, b3, b4];
                for (p, s) in peaks.iter_mut().zip(v) {
                    *p = p.max(s.abs());
                }
                self.scratch[c] = v;
            }
            let mut gains = [1.0f64; 4];
            for ((g, band), pk) in gains.iter_mut().zip(self.bands.iter_mut()).zip(peaks) {
                let target = if band.active { compress_db(to_db(pk), band.threshold, band.ratio, 0.0) } else { 0.0 };
                let gr = band.smooth.step(target);
                *g = from_db(gr + if band.active { band.gain } else { 0.0 });
            }
            let mut sums = [0.0f64; 8];
            let mut level = 0.0f64;
            for (c, sum) in sums.iter_mut().enumerate().take(chans) {
                let v = self.scratch[c];
                let mut s = 0.0;
                for b in 0..4 {
                    if !self.any_solo || self.solo[b] {
                        s += v[b] * gains[b];
                    }
                }
                *sum = s * self.out_gain;
                level = level.max(sum.abs());
            }
            let mut lim = 1.0;
            if self.limit_on {
                let env = self.limit_env.step(level);
                let target = (self.limit_threshold - to_db(env)).min(0.0);
                lim = from_db(self.limit_smooth.step(target) + self.limit_margin - self.limit_threshold);
            }
            for c in 0..chans {
                let s = if c < sums.len() { sums[c] } else { 0.0 };
                let mut y = s * lim;
                if self.brickwall {
                    y = y.clamp(-ceiling, ceiling);
                }
                output[c][f] = y as f32;
            }
        }
    }

    /// Reset all crossover/allpass biquads, band gain smoothers, and the output limiter state.
    fn clear(&mut self) {
        for s in self.splits.iter_mut().flatten().chain(self.comp1.iter_mut().flatten()).chain(self.comp2.iter_mut()) {
            s.clear();
        }
        for b in &mut self.bands {
            b.smooth.g = 0.0;
        }
        self.limit_smooth.g = 0.0;
        self.limit_env.e = 0.0;
    }
}

struct MultibandRun(MultibandCore);

impl Run for MultibandRun {
    /// Process one offline chunk through the multiband compressor.
    fn process(&mut self, _f: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.0.run(input, output);
        Ok(())
    }
}

impl EffectStream for MultibandRun {
    /// Process one live Effects Rack audio block through the multiband compressor.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.0.run(input, output);
    }
    /// Clear all multiband crossover filters and dynamics states.
    fn reset(&mut self) {
        self.0.clear();
    }
}

pub struct MultibandCompressor;

impl Effect for MultibandCompressor {
    /// Return the stable effect identifier (`"multiband_compressor"`).
    fn id(&self) -> &'static str {
        "multiband_compressor"
    }
    /// Return the display name (`"Multiband Compressor"`).
    fn name(&self) -> &'static str {
        "Multiband Compressor"
    }
    /// Return the 40-parameter descriptor table for crossovers, 4 bands, and the output limiter.
    fn parameters(&self) -> &'static [ParamDesc] {
        &MULTIBAND_PARAMS
    }
    /// Start an offline Multiband Compressor run (up to 8 channels).
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        if ctx.channels.len() > 8 {
            return Err(io::Error::other("Multiband Compressor handles up to eight channels"));
        }
        Ok(Some(Box::new(MultibandRun(MultibandCore::new(p, ctx.channels.len(), ctx.sample_rate)))))
    }
    /// Create a real-time Effects Rack Multiband Compressor stream (up to 8 channels).
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if channels > 8 {
            return Err("Multiband Compressor handles up to eight channels".into());
        }
        Ok(Some(Box::new(MultibandRun(MultibandCore::new(p, channels, rate)))))
    }
    /// Reject stateless processing because crossover filters and band compressors retain state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Multiband Compressor runs through Effect::begin"))
    }
}

// ---------------------------------------------------------------------------------------------
// Dynamics Processing

pub mod dynproc {
    /// How many thresholds the curve has (1 to 4); segments are one more.
    pub const POINTS: usize = 0;
    /// Thresholds T1 > T2 > ... (dB), at `THRESHOLD + k`.
    pub const THRESHOLD: usize = 1;
    /// Segment `s` (0 is above T1, `s` is below T`s`): type at `SEGMENT + 2 * s`, ratio next.
    pub const SEGMENT: usize = 5;
    pub const SPLINE: usize = 15;
    pub const MAKEUP: usize = 16;
    pub const LOOKAHEAD: usize = 17;
    pub const NOISE_GATING: usize = 18;
    pub const INPUT_GAIN: usize = 19;
    pub const LD_ATTACK: usize = 20;
    pub const LD_RELEASE: usize = 21;
    pub const DETECTOR: usize = 22;
    pub const OUTPUT_GAIN: usize = 23;
    pub const GP_ATTACK: usize = 24;
    pub const GP_RELEASE: usize = 25;
    pub const LINK: usize = 26;
    pub const LOW_CUT: usize = 27;
    pub const HIGH_CUT: usize = 28;
    /// Segment types.
    pub const NEUTRAL: f64 = 0.0;
    pub const COMPRESSOR: f64 = 1.0;
    pub const EXPANDER: f64 = 2.0;
    /// A ratio at or above this is "Infinite".
    pub const INFINITE: f64 = 1000.0;
}

const SEG_TYPES: &[&str] = &["Neutral", "Compressor", "Expander"];

static DYNPROC_PARAMS: [ParamDesc; 29] = [
    ParamDesc::number("points", "Thresholds", 1.0, 4.0, 1.0, ""),
    ParamDesc::db("t1_db", "Threshold 1", -100.0, 0.0, -20.0),
    ParamDesc::db("t2_db", "Threshold 2", -100.0, 0.0, -40.0),
    ParamDesc::db("t3_db", "Threshold 3", -100.0, 0.0, -60.0),
    ParamDesc::db("t4_db", "Threshold 4", -100.0, 0.0, -80.0),
    ParamDesc::choice("s0_type", "Segment 1 Type", SEG_TYPES, 0),
    ParamDesc::number("s0_ratio", "Segment 1 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("s1_type", "Segment 2 Type", SEG_TYPES, 0),
    ParamDesc::number("s1_ratio", "Segment 2 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("s2_type", "Segment 3 Type", SEG_TYPES, 0),
    ParamDesc::number("s2_ratio", "Segment 3 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("s3_type", "Segment 4 Type", SEG_TYPES, 0),
    ParamDesc::number("s3_ratio", "Segment 4 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("s4_type", "Segment 5 Type", SEG_TYPES, 0),
    ParamDesc::number("s4_ratio", "Segment 5 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("spline", "Spline Curves", &["off", "on"], 0),
    ParamDesc::db("makeup_db", "Make-Up Gain", -40.0, 40.0, 0.0),
    ParamDesc::time("lookahead_ms", "Look-Ahead Time", 0.0, 500.0, 3.0, "ms"),
    ParamDesc::choice("noise_gating", "Noise Gating (if expanding more than 50:1)", &["off", "on"], 0),
    ParamDesc::db("input_gain_db", "Level Detector Input Gain", -40.0, 40.0, 0.0),
    ParamDesc::time("ld_attack_ms", "Level Detector Attack Time", 0.0, 500.0, 1.0, "ms"),
    ParamDesc::time("ld_release_ms", "Level Detector Release Time", 0.0, 2000.0, 100.0, "ms"),
    ParamDesc::choice("detector", "Level Detector", &["Peak", "RMS"], 1),
    ParamDesc::db("output_gain_db", "Gain Processor Output Gain", -40.0, 40.0, 0.0),
    ParamDesc::time("gp_attack_ms", "Gain Processor Attack Time", 0.0, 500.0, 24.0, "ms"),
    ParamDesc::time("gp_release_ms", "Gain Processor Release Time", 0.0, 2000.0, 100.0, "ms"),
    ParamDesc::choice("link", "Link Channels", &["off", "on"], 0),
    ParamDesc::frequency("low_cut_hz", "Low Cutoff", 20.0, 24000.0, 20.0),
    ParamDesc::frequency("high_cut_hz", "High Cutoff", 20.0, 24000.0, 24000.0),
];

/// The transfer curve of Dynamics Processing, from the segment table as Audition lists it.
pub struct Curve {
    thresholds: Vec<f64>,
    /// Slopes (output dB per input dB) of segment 0 (above T1) down to the last.
    slopes: Vec<f64>,
    spline: bool,
}

/// Map a segment type (Neutral, Compressor, Expander) and ratio to its transfer-curve slope (dB out per dB in).
fn slope(kind: f64, ratio: f64, gate_over_50: bool) -> f64 {
    let r = ratio.max(1.0);
    match kind.round() as i64 {
        1 => 1.0 / r,
        2 => {
            if r >= dynproc::INFINITE || (gate_over_50 && r > 50.0) {
                f64::INFINITY
            } else {
                r
            }
        }
        _ => 1.0,
    }
}

impl Curve {
    /// Parse sorted thresholds, segment slopes, noise-gating flag, and spline smoothing from `p`.
    pub fn from_params(p: &[f64]) -> Curve {
        let n = get(p, dynproc::POINTS, 1.0).round().clamp(1.0, 4.0) as usize;
        let gate = get(p, dynproc::NOISE_GATING, 0.0) >= 0.5;
        let mut thresholds: Vec<f64> = (0..n).map(|k| get(p, dynproc::THRESHOLD + k, -20.0)).collect();
        for k in 1..thresholds.len() {
            thresholds[k] = thresholds[k].min(thresholds[k - 1]);
        }
        let slopes = (0..=n).map(|s| slope(get(p, dynproc::SEGMENT + 2 * s, 0.0), get(p, dynproc::SEGMENT + 2 * s + 1, 1.0), gate)).collect();
        Curve { thresholds, slopes, spline: get(p, dynproc::SPLINE, 0.0) >= 0.5 }
    }

    /// Output level (dB) for input level `x` (dB) on the straight-line curve: the first
    /// threshold sits on the unity line and each segment runs from its threshold at its slope.
    /// `inf_out` is the output returned when an infinite-slope gate segment is reached.
    fn linear_with(&self, x: f64, inf_out: f64) -> f64 {
        let Some(&t1) = self.thresholds.first() else { return x };
        if x >= t1 {
            return t1 + (x - t1) * self.slopes[0];
        }
        let mut y = t1;
        for (k, &t) in self.thresholds.iter().enumerate() {
            let s = self.slopes[k + 1];
            let lower = self.thresholds.get(k + 1).copied().unwrap_or(f64::NEG_INFINITY);
            if x >= lower {
                return if s.is_infinite() { inf_out } else { y + (x - t) * s };
            }
            if s.is_infinite() {
                return inf_out;
            }
            y += (lower - t) * s;
        }
        y
    }

    /// The curve, smoothed over +-3 dB when Spline Curves is on.
    pub fn out_db(&self, x: f64) -> f64 {
        if !self.spline {
            return self.linear_with(x, FLOOR_DB).max(FLOOR_DB);
        }
        let n = 7;
        // 7-point uniform boxcar average over [x - 3 dB, x + 3 dB] rounds sharp threshold knees.
        let sum: f64 = (0..n).map(|i| self.linear_with(x - 3.0 + i as f64, FLOOR_DB)).sum();
        (sum / n as f64).max(FLOOR_DB)
    }

    /// Target gain change (dB) at input level `lvl` (dB). Keeps infinite/steep expanders closed at
    /// `FLOOR_DB` down to silence rather than cancelling `FLOOR_DB - FLOOR_DB` back to 0 dB.
    fn gain_db(&self, lvl: f64) -> f64 {
        let eval = |x: f64| (self.linear_with(x, x + FLOOR_DB) - x).clamp(FLOOR_DB, 100.0);
        if !self.spline {
            return eval(lvl);
        }
        let n = 7;
        let sum: f64 = (0..n).map(|i| eval(lvl - 3.0 + i as f64)).sum();
        (sum / n as f64).clamp(FLOOR_DB, 100.0)
    }
}

struct DynProcCore {
    curve: Curve,
    look: usize,
    lines: Vec<VecDeque<f32>>,
    det: Vec<f64>,
    in_gain: f64,
    rms: bool,
    env: Vec<Envelope>,
    smooth: Vec<Smooth>,
    link: bool,
    side: Vec<[Biquad; 2]>,
    use_low: bool,
    use_high: bool,
    out: f64,
}

impl DynProcCore {
    /// Initialize the transfer curve, lookahead lines, sidechain band-limiting biquads, and detector/gain smoothers.
    fn new(p: &[f64], channels: usize, rate: u32) -> DynProcCore {
        let r = f64::from(rate.max(1));
        let look = (get(p, dynproc::LOOKAHEAD, 3.0).clamp(0.0, 500.0) * 0.001 * r).round() as usize;
        let low = get(p, dynproc::LOW_CUT, 20.0);
        let high = get(p, dynproc::HIGH_CUT, 24000.0);
        let lanes = channels.max(1);
        DynProcCore {
            curve: Curve::from_params(p),
            look,
            lines: (0..channels).map(|_| delay_line(look)).collect(),
            det: vec![0.0; channels],
            in_gain: from_db(get(p, dynproc::INPUT_GAIN, 0.0)),
            rms: get(p, dynproc::DETECTOR, 1.0) >= 0.5,
            env: vec![Envelope::new(get(p, dynproc::LD_ATTACK, 1.0), get(p, dynproc::LD_RELEASE, 100.0), r); lanes],
            smooth: vec![Smooth::new(get(p, dynproc::GP_ATTACK, 24.0), get(p, dynproc::GP_RELEASE, 100.0), r); lanes],
            link: get(p, dynproc::LINK, 0.0) >= 0.5,
            side: (0..channels).map(|_| [Biquad::highpass(low, BUTTER_Q, r), Biquad::lowpass(high.min(0.45 * r), BUTTER_Q, r)]).collect(),
            use_low: low > 21.0,
            use_high: high < 0.45 * r,
            out: get(p, dynproc::MAKEUP, 0.0) + get(p, dynproc::OUTPUT_GAIN, 0.0),
        }
    }

    /// Update detector `lane` with sample `x`, returning smoothed RMS or peak linear amplitude.
    fn level(&mut self, lane: usize, x: f64) -> f64 {
        if self.rms { (self.env[lane].step(x * x)).sqrt() } else { self.env[lane].step(x.abs()) }
    }
}

impl Latent for DynProcCore {
    /// Return the Dynamics Processing lookahead latency in frames.
    fn latency(&self) -> usize {
        self.look
    }
    /// Filter the sidechain, evaluate the piecewise/spline gain curve, smooth gain, and scale lookahead-delayed audio.
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let frames = input.first().map_or(0, |c| c.len());
        let chans = input.len().min(output.len()).min(self.lines.len());
        let mut det = std::mem::take(&mut self.det);
        for f in 0..frames {
            for c in 0..chans {
                let x = f64::from(input[c][f]);
                self.lines[c].push_back(x as f32);
                let mut s = x * self.in_gain;
                if self.use_low {
                    s = self.side[c][0].tick(s);
                }
                if self.use_high {
                    s = self.side[c][1].tick(s);
                }
                det[c] = s;
            }
            if self.link {
                let loud = det.iter().take(chans).map(|v| v.abs()).fold(0.0, f64::max);
                let lvl = to_db(self.level(0, loud));
                let target = self.curve.gain_db(lvl);
                let g = from_db(self.smooth[0].step(target) + self.out);
                for (line, out) in self.lines.iter_mut().zip(output.iter_mut()).take(chans) {
                    let d = f64::from(line.pop_front().unwrap_or(0.0));
                    out[f] = (d * g) as f32;
                }
            } else {
                for c in 0..chans {
                    let lvl = to_db(self.level(c, det[c]));
                    let target = self.curve.gain_db(lvl);
                    let g = from_db(self.smooth[c].step(target) + self.out);
                    let d = f64::from(self.lines[c].pop_front().unwrap_or(0.0));
                    output[c][f] = (d * g) as f32;
                }
            }
        }
        self.det = det;
    }
    /// Clear lookahead delay lines, level envelopes, gain smoothers, and sidechain biquads.
    fn clear(&mut self) {
        for l in &mut self.lines {
            l.iter_mut().for_each(|v| *v = 0.0);
        }
        self.env.iter_mut().for_each(|e| e.e = 0.0);
        self.smooth.iter_mut().for_each(|s| s.g = 0.0);
        self.side.iter_mut().flatten().for_each(Biquad::clear);
    }
}

pub struct DynamicsProcessing;

impl Effect for DynamicsProcessing {
    /// Return the stable effect identifier (`"dynamics_processing"`).
    fn id(&self) -> &'static str {
        "dynamics_processing"
    }
    /// Return the display name (`"Dynamics Processing"`).
    fn name(&self) -> &'static str {
        "Dynamics Processing"
    }
    /// Return the 29-parameter descriptor table for curve points, segments, lookahead, detector, and sidechain filters.
    fn parameters(&self) -> &'static [ParamDesc] {
        &DYNPROC_PARAMS
    }
    /// Start an offline lookahead-compensated Dynamics Processing run.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Ahead::new(ctx, Box::new(DynProcCore::new(p, ctx.channels.len(), ctx.sample_rate))))))
    }
    /// Create a real-time Effects Rack Dynamics Processing stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Live(Box::new(DynProcCore::new(p, channels, rate))))))
    }
    /// Reject stateless processing because Dynamics Processing requires lookahead and envelope state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Dynamics Processing runs through Effect::begin"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dp(points: usize, t: &[f64], segs: &[(f64, f64)]) -> Vec<f64> {
        let mut p: Vec<f64> = DYNPROC_PARAMS.iter().map(|d| d.default).collect();
        p[dynproc::POINTS] = points as f64;
        for (k, v) in t.iter().enumerate() {
            p[dynproc::THRESHOLD + k] = *v;
        }
        for (s, (kind, r)) in segs.iter().enumerate() {
            p[dynproc::SEGMENT + 2 * s] = *kind;
            p[dynproc::SEGMENT + 2 * s + 1] = *r;
        }
        p
    }

    #[test]
    fn dynamics_processing_curves_match_audition_graphs() {
        use dynproc::{COMPRESSOR as C, EXPANDER as E, INFINITE, NEUTRAL as N};
        // "3:1, Expander < 10dB": Audition's graph puts its points at (-38.8, -96.4) and
        // (-93.9, -100).
        let c = Curve::from_params(&dp(3, &[-10.0, -38.8, -93.9], &[(N, 1.0), (E, 3.0), (C, 15.31), (E, INFINITE)]));
        assert!((c.out_db(-10.0) + 10.0).abs() < 1e-9);
        assert!((c.out_db(-38.8) + 96.4).abs() < 1e-6);
        assert!((c.out_db(-93.9) + 100.0).abs() < 0.01);
        assert_eq!(c.out_db(-95.0), FLOOR_DB);
        // "Voice Over": 2.5:1 above -15, 2:1 below: 0 dB in gives -9, -100 gives -57.5.
        let c = Curve::from_params(&dp(1, &[-15.0], &[(C, 2.5), (C, 2.0)]));
        assert!((c.out_db(0.0) + 9.0).abs() < 1e-9);
        assert!((c.out_db(-100.0) + 57.5).abs() < 1e-9);
    }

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

    #[test]
    fn dynamics_processing_infinite_expander_stays_closed_on_silence() {
        use dynproc::{COMPRESSOR as C, EXPANDER as E, INFINITE, NEUTRAL as N};
        let c = Curve::from_params(&dp(3, &[-10.0, -38.8, -93.9], &[(N, 1.0), (E, 3.0), (C, 15.31), (E, INFINITE)]));
        assert_eq!(c.gain_db(FLOOR_DB), FLOOR_DB);
        assert_eq!(c.gain_db(-95.0), FLOOR_DB);
        // Neutral default remains unity on silence.
        let flat = Curve::from_params(&dp(1, &[-20.0], &[(N, 1.0), (N, 1.0)]));
        assert_eq!(flat.gain_db(FLOOR_DB), 0.0);
    }

    #[test]
    fn hard_limiter_holds_the_ceiling_with_lookahead() {
        let p = [0.0, -6.0, 10.0, 7.0, 100.0, 1.0];
        let mut core = LimiterCore::new(&p, 1, 48_000);
        let x: Vec<f32> = (0..9600).map(|n| (0.8 * (n as f64 * 0.05).sin()) as f32).collect();
        let mut y = vec![0.0f32; x.len()];
        core.run(&[&x], &mut [&mut y]);
        let ceiling = from_db(-6.0) as f32;
        assert!(y.iter().all(|v| v.abs() <= ceiling + 1e-6));
        assert!(y.iter().fold(0.0f32, |m, v| m.max(v.abs())) > 0.9 * ceiling);
    }

    #[test]
    fn multiband_at_unity_sums_back_to_the_input_spectrum() {
        let mut p: Vec<f64> = MULTIBAND_PARAMS.iter().map(|d| d.default).collect();
        for b in 0..4 {
            p[multiband::BAND + b * multiband::STRIDE + 2] = 1.0;
        }
        let mut core = MultibandCore::new(&p, 1, 48_000);
        let x: Vec<f32> = (0..48_000).map(|n| (0.5 * (2.0 * PI * 1000.0 * n as f64 / 48_000.0).sin()) as f32).collect();
        let mut y = vec![0.0f32; x.len()];
        core.run(&[&x], &mut [&mut y]);
        let rms = |v: &[f32]| (v.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
        let (a, b) = (rms(&x[24_000..]), rms(&y[24_000..]));
        assert!((to_db(b) - to_db(a)).abs() < 0.1, "{a} {b}");
    }
}
