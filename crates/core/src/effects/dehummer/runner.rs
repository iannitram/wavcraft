//! Parameter parsing, response calculation, and stateful runner for DeHummer.

use std::io;

use super::biquad::Biquad;
use super::{FREQUENCY, GAIN_DB, HARMONICS, HUM_ONLY, Q, SLOPE};
use crate::effects::{EffectStream, Run};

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

/// Read a finite parameter value at `idx` or return `fallback`.
fn read_param(params: &[f64], idx: usize, fallback: f64) -> f64 {
    params.get(idx).copied().filter(|v| v.is_finite()).unwrap_or(fallback)
}

/// Parse and clamp the six DeHummer parameter values.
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

/// Stateful per-channel DeHummer processor shared by offline and live runs.
pub(super) struct HumRun {
    channels: usize,
    hum_only: bool,
    /// Per-channel cascade of peaking filters (normal mode) or parallel bandpass filters (hum-only mode).
    chains: Vec<Vec<(Biquad, f64)>>,
}

impl HumRun {
    /// Build filter chains for `channels` at `sample_rate`.
    pub(super) fn new(params: &[f64], channels: usize, sample_rate: u32) -> Self {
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

    /// Process one multi-channel block in place into `output`.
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
