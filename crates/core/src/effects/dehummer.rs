//! Audition-style DeHummer (B073): remove mains hum (or any fundamental in 20..20000 Hz) and
//! up to 8 harmonics with per-harmonic linear dB slope taper and resonant Output Hum Only
//! audition.
//!
//! Uses `f64` transposed Direct Form II RBJ biquads shared across offline `Effect::begin` and
//! live Effects Rack `Effect::stream`, with zero audio-thread allocations and deterministic
//! `reset()`. Harmonics at or above `0.45 * sample_rate` are skipped cleanly.

use std::f64::consts::TAU;
use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub const FREQUENCY: usize = 0;
pub const Q: usize = 1;
pub const GAIN_DB: usize = 2;
pub const HARMONICS: usize = 3;
pub const SLOPE: usize = 4;
pub const HUM_ONLY: usize = 5;

const OFF_ON: &[&str] = &["Off", "On"];

pub struct DeHummer;

/// Double-precision transposed Direct Form II biquad.
#[derive(Clone, Copy)]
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
    const IDENTITY: Biquad = Biquad { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 };

    /// RBJ peaking filter: `gain_db` at `freq`, unity far away, width set by `q`.
    fn peaking(freq: f64, q: f64, gain_db: f64, rate: f64) -> Biquad {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = TAU * freq / rate;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        if !a0.is_finite() || a0.abs() < 1e-18 {
            return Self::IDENTITY;
        }
        Biquad {
            b0: (1.0 + alpha * a) / a0,
            b1: -2.0 * cw / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: -2.0 * cw / a0,
            a2: (1.0 - alpha / a) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// RBJ constant-0dB-peak bandpass filter for Output Hum Only audition.
    fn bandpass(freq: f64, q: f64, rate: f64) -> Biquad {
        let w0 = TAU * freq / rate;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q);
        let a0 = 1.0 + alpha;
        if !a0.is_finite() || a0.abs() < 1e-18 {
            return Self::IDENTITY;
        }
        Biquad { b0: alpha / a0, b1: 0.0, b2: -alpha / a0, a1: -2.0 * cw / a0, a2: (1.0 - alpha) / a0, z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if y.is_finite() {
            y
        } else {
            self.reset();
            0.0
        }
    }

    fn mag_sq(&self, hz: f64, rate: f64) -> f64 {
        let w = TAU * hz / rate;
        let (s1, c1) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        let den = dr * dr + di * di;
        if den <= 1e-30 { 1.0 } else { (nr * nr + ni * ni) / den }
    }
}

/// Gain in dB for zero-based harmonic `k` (`0..n`), applying Audition's linear Harmonic Slope
/// taper: `gain_k = gain_db * (1 - (slope / 100) * k / (n - 1))`.
pub fn harmonic_gain_db(gain_db: f64, slope_pct: f64, k: usize, n: usize) -> f64 {
    if n <= 1 {
        gain_db
    } else {
        let s = (slope_pct / 100.0).clamp(0.0, 1.0);
        gain_db * (1.0 - s * (k as f64) / ((n - 1) as f64))
    }
}

fn read_param(params: &[f64], idx: usize, fallback: f64) -> f64 {
    params.get(idx).copied().filter(|v| v.is_finite()).unwrap_or(fallback)
}

fn parse_settings(params: &[f64]) -> (f64, f64, f64, usize, f64, bool) {
    let freq = read_param(params, FREQUENCY, 60.0).clamp(20.0, 20_000.0);
    let q = read_param(params, Q, 60.0).clamp(30.0, 3000.0);
    let gain_db = read_param(params, GAIN_DB, -60.0).clamp(-80.0, 5.0);
    let harmonics = (read_param(params, HARMONICS, 8.0).round() as usize).clamp(1, 8);
    let slope = read_param(params, SLOPE, 50.0).clamp(0.0, 100.0);
    let hum_only = read_param(params, HUM_ONLY, 0.0) >= 0.5;
    (freq, q, gain_db, harmonics, slope, hum_only)
}

/// Combined magnitude response (in dB) of the DeHummer notch cascade at `hz`.
pub fn response_db(params: &[f64], hz: f64, sample_rate: f64) -> f64 {
    let rate = sample_rate.max(1.0);
    let (freq, q, gain_db, harmonics, slope, _) = parse_settings(params);
    let mut mag_sq = 1.0;
    for k in 0..harmonics {
        let f = freq * (k + 1) as f64;
        if f >= 0.45 * rate {
            break;
        }
        let g = harmonic_gain_db(gain_db, slope, k, harmonics);
        if g.abs() >= 1e-6 {
            mag_sq *= Biquad::peaking(f, q, g, rate).mag_sq(hz, rate);
        }
    }
    10.0 * mag_sq.max(1e-12).log10()
}

struct HumRun {
    channels: usize,
    hum_only: bool,
    /// Per-channel cascade of peaking filters (normal mode) or parallel bandpass filters (hum-only mode).
    chains: Vec<Vec<(Biquad, f64)>>,
}

impl HumRun {
    fn new(params: &[f64], channels: usize, sample_rate: u32) -> Self {
        let rate = f64::from(sample_rate.max(1));
        let (freq, q, gain_db, harmonics, slope, hum_only) = parse_settings(params);
        let mut sections = Vec::with_capacity(harmonics);
        for k in 0..harmonics {
            let f = freq * (k + 1) as f64;
            if f >= 0.45 * rate {
                break;
            }
            let g = harmonic_gain_db(gain_db, slope, k, harmonics);
            if hum_only {
                let weight = if g < 0.0 { (1.0 - 10f64.powf(g / 20.0)).clamp(0.0, 1.0) } else { 1.0 };
                if weight > 1e-6 {
                    sections.push((Biquad::bandpass(f, q, rate), weight));
                }
            } else if g.abs() >= 1e-6 {
                sections.push((Biquad::peaking(f, q, g, rate), 1.0));
            }
        }
        Self { channels, hum_only, chains: vec![sections; channels] }
    }

    fn run_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        if input.len() != self.channels || output.len() != self.channels {
            for (i, o) in input.iter().zip(output.iter_mut()) {
                let n = i.len().min(o.len());
                o[..n].copy_from_slice(&i[..n]);
            }
            return;
        }
        for ((i, o), chain) in input.iter().zip(output.iter_mut()).zip(self.chains.iter_mut()) {
            for (&sample, out) in i.iter().zip(o.iter_mut()) {
                let raw = f64::from(sample);
                let x = if raw.is_finite() { raw } else { 0.0 };
                let y = if self.hum_only {
                    let mut sum = 0.0;
                    for (bp, weight) in chain.iter_mut() {
                        sum += *weight * bp.tick(x);
                    }
                    sum
                } else {
                    let mut acc = x;
                    for (cut, _) in chain.iter_mut() {
                        acc = cut.tick(acc);
                    }
                    acc
                };
                *out = if y.is_finite() { y as f32 } else { 0.0 };
            }
        }
    }
}

impl Effect for DeHummer {
    fn id(&self) -> &'static str {
        "dehummer"
    }
    fn name(&self) -> &'static str {
        "DeHummer"
    }
    fn parameters(&self) -> &'static [ParamDesc] {
        const P: &[ParamDesc] = &[
            ParamDesc::frequency("frequency", "Base Frequency", 20.0, 20_000.0, 60.0),
            ParamDesc::number("q", "Q", 30.0, 3000.0, 60.0, ""),
            ParamDesc::db("gain_db", "Gain", -80.0, 5.0, -60.0),
            ParamDesc::number("harmonics", "Number of Harmonics", 1.0, 8.0, 8.0, ""),
            ParamDesc::percent("slope", "Harmonic Slope", 0.0, 100.0, 50.0),
            ParamDesc::choice("hum_only", "Output Hum Only", OFF_ON, 0),
        ];
        P
    }
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        if params.len() != 6 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "DeHummer takes 6 settings"));
        }
        Ok(Some(Box::new(HumRun::new(params, ctx.channels.len(), ctx.sample_rate))))
    }
    fn stream(&self, params: &[f64], channels: usize, sample_rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(HumRun::new(params, channels, sample_rate))))
    }
    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("DeHummer keeps filter state and runs only through begin"))
    }
}

impl Run for HumRun {
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        self.run_block(input, output);
        Ok(())
    }
}

impl EffectStream for HumRun {
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        self.run_block(input, output);
    }

    fn reset(&mut self) {
        for chain in &mut self.chains {
            for (bq, _) in chain.iter_mut() {
                bq.reset();
            }
        }
    }
}
