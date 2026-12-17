//! Shared DSP building blocks for compressors and lookahead dynamics effects: dB conversion,
//! one-pole smoothers, envelope followers, lookahead runners, static compression curve, and
//! Linkwitz-Riley / RBJ biquad filters.

use std::collections::VecDeque;
use std::f64::consts::PI;
use std::io;

use crate::doc::DocState;
use crate::effects::{EffectStream, Run, RunContext};

/// Level floor for silence, dB.
pub(super) const FLOOR_DB: f64 = -200.0;

/// Convert linear amplitude `x` to decibels, clamping signals at or below `1e-10` to [`FLOOR_DB`].
pub(super) fn to_db(x: f64) -> f64 {
    if x > 1e-10 { 20.0 * x.log10() } else { FLOOR_DB }
}

/// Convert a decibel level `db` to a linear amplitude multiplier (`10^(db / 20)`).
pub(super) fn from_db(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// The share a one-pole follower moves each frame for a time constant of `ms`.
pub(super) fn coef(ms: f64, rate: f64) -> f64 {
    if ms <= 0.0 { 1.0 } else { 1.0 - (-1.0 / (ms * 0.001 * rate)).exp() }
}

/// Read finite parameter `i` from `p`, falling back to `d` when absent or non-finite.
pub(super) fn get(p: &[f64], i: usize, d: f64) -> f64 {
    p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d)
}

/// A processor with a fixed latency in frames (its output lags its input by that much).
pub(in crate::effects) trait Latent: Send {
    /// Return this processor's fixed lookahead latency in frames.
    fn latency(&self) -> usize;
    /// Process one multi-channel block from `input` into `output` without allocating.
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]);
    /// Reset all delay lines, envelopes, gain smoothers, and sidechain filters to rest.
    fn clear(&mut self);
}

/// The offline run of a [`Latent`]: it feeds the processor the audio `latency` frames ahead of
/// each chunk, read from the document (silence past the range), so the output lines up.
pub(in crate::effects) struct Ahead {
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
    pub(in crate::effects) fn new(ctx: &RunContext, inner: Box<dyn Latent>) -> Ahead {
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
pub(in crate::effects) struct Live(pub(in crate::effects) Box<dyn Latent>);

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
pub(super) fn delay_line(look: usize) -> VecDeque<f32> {
    let mut d = VecDeque::with_capacity(look + 2);
    d.extend(std::iter::repeat_n(0.0f32, look));
    d
}

/// A gain smoother: moves `g` (dB) towards a target at the attack share when the target is lower
/// and the release share when it is higher.
#[derive(Clone, Copy)]
pub(super) struct Smooth {
    pub(super) g: f64,
    att: f64,
    rel: f64,
}

impl Smooth {
    /// Create a gain-reduction smoother initialized at 0 dB with attack/release time constants in ms.
    pub(super) fn new(att_ms: f64, rel_ms: f64, rate: f64) -> Smooth {
        Smooth { g: 0.0, att: coef(att_ms, rate), rel: coef(rel_ms, rate) }
    }
    /// Advance one frame toward `target` (dB), using attack when gain falls and release when it recovers.
    pub(super) fn step(&mut self, target: f64) -> f64 {
        let k = if target < self.g { self.att } else { self.rel };
        self.g += k * (target - self.g);
        self.g
    }
}

/// A peak envelope (linear) with attack and release.
#[derive(Clone, Copy)]
pub(super) struct Envelope {
    pub(super) e: f64,
    att: f64,
    rel: f64,
}

impl Envelope {
    /// Create a linear peak envelope follower initialized at 0 with attack/release time constants in ms.
    pub(super) fn new(att_ms: f64, rel_ms: f64, rate: f64) -> Envelope {
        Envelope { e: 0.0, att: coef(att_ms, rate), rel: coef(rel_ms, rate) }
    }
    /// Advance the envelope one frame toward linear input level `x`.
    pub(super) fn step(&mut self, x: f64) -> f64 {
        let k = if x > self.e { self.att } else { self.rel };
        self.e += k * (x - self.e);
        self.e
    }
}

/// The gain reduction (dB, at most 0) of a compressor at `level` dB: hard knee, or a quadratic
/// soft knee `knee` dB wide.
pub(super) fn compress_db(level: f64, threshold: f64, ratio: f64, knee: f64) -> f64 {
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

// ---------------------------------------------------------------------------------------------
// Biquads shared by the multiband crossovers and the Dynamics Processing side chain

#[derive(Clone, Copy, Default)]
pub(super) struct Biquad {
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
    pub(super) fn lowpass(fc: f64, q: f64, rate: f64) -> Biquad {
        let w = 2.0 * PI * (fc / rate).clamp(1e-5, 0.49);
        let (s, c) = w.sin_cos();
        let a = s / (2.0 * q);
        let a0 = 1.0 + a;
        Biquad { b0: (1.0 - c) / 2.0 / a0, b1: (1.0 - c) / a0, b2: (1.0 - c) / 2.0 / a0, a1: -2.0 * c / a0, a2: (1.0 - a) / a0, z1: 0.0, z2: 0.0 }
    }
    /// Design an RBJ Audio EQ Cookbook 2nd-order high-pass biquad at `fc` Hz with quality factor `q`.
    pub(super) fn highpass(fc: f64, q: f64, rate: f64) -> Biquad {
        let w = 2.0 * PI * (fc / rate).clamp(1e-5, 0.49);
        let (s, c) = w.sin_cos();
        let a = s / (2.0 * q);
        let a0 = 1.0 + a;
        Biquad { b0: (1.0 + c) / 2.0 / a0, b1: -(1.0 + c) / a0, b2: (1.0 + c) / 2.0 / a0, a1: -2.0 * c / a0, a2: (1.0 - a) / a0, z1: 0.0, z2: 0.0 }
    }
    /// Advance one sample through this transposed Direct Form II biquad section.
    pub(super) fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
    /// Zero the biquad's transposed Direct Form II delay registers `z1` and `z2`.
    pub(super) fn clear(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

pub(super) const BUTTER_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// A Linkwitz-Riley 4th-order split: two Butterworth sections each way. `lp + hp` is an allpass.
#[derive(Clone, Copy)]
pub(super) struct Split {
    lp: [Biquad; 2],
    hp: [Biquad; 2],
}

impl Split {
    /// Build a 4th-order Linkwitz-Riley crossover at `fc` Hz from paired Butterworth low-pass and high-pass sections.
    pub(super) fn new(fc: f64, rate: f64) -> Split {
        Split { lp: [Biquad::lowpass(fc, BUTTER_Q, rate); 2], hp: [Biquad::highpass(fc, BUTTER_Q, rate); 2] }
    }
    /// Split one sample into phase-aligned `(low, high)` outputs whose sum is an allpass.
    pub(super) fn tick(&mut self, x: f64) -> (f64, f64) {
        let l = self.lp[0].tick(x);
        let l = self.lp[1].tick(l);
        let h = self.hp[0].tick(x);
        let h = self.hp[1].tick(h);
        (l, h)
    }
    /// Reset delay states in all four Butterworth biquad sections of this crossover.
    pub(super) fn clear(&mut self) {
        self.lp.iter_mut().chain(self.hp.iter_mut()).for_each(Biquad::clear);
    }
}
