//! Per-channel Studio Reverb tank: onset delay, band-limiting, multi-tap early reflections,
//! damped parallel combs, and variable-diffusion allpass stages.

use std::f64::consts::{SQRT_2, TAU};

use super::params::Settings;

/// Eight comb offsets (samples at 48 kHz) added to the Room Size onset delay so comb 0 lands
/// directly on Audition's measured onset (`1500` samples at Room Size 70, `2000` at 90).
const COMB_OFFSETS_48K: [usize; 8] = [0, 73, 163, 251, 331, 419, 509, 599];
/// Four prime allpass lengths at 48 kHz for variable Diffusion.
const AP_48K: [usize; 4] = [227, 347, 463, 593];
/// Six early-reflection tap offsets (ms) relative to the Room Size onset.
const ER_TAPS_MS: [f64; 6] = [0.0, 4.7, 11.3, 18.1, 25.9, 34.3];
const ER_GAINS: [f64; 6] = [0.52, -0.44, 0.37, -0.31, 0.25, -0.20];

fn scale_len(samples_48k: usize, scale: f64, sr: f64) -> usize {
    ((samples_48k as f64 * scale * (sr / 48_000.0)).round() as usize).max(1)
}

#[derive(Clone, Copy)]
struct Biquad64 {
    active: bool,
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad64 {
    const BYPASS: Self = Self { active: false, b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 };

    fn butterworth(high: bool, freq_hz: f64, sr: f64) -> Self {
        if !sr.is_finite() || !freq_hz.is_finite() || sr * 0.49 <= 20.0 {
            return Self::BYPASS;
        }
        let fc = freq_hz.clamp(20.0, sr * 0.49);
        let w0 = TAU * fc / sr;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / SQRT_2;
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = if high { ((1.0 + cw) * 0.5, -(1.0 + cw), (1.0 + cw) * 0.5) } else { ((1.0 - cw) * 0.5, 1.0 - cw, (1.0 - cw) * 0.5) };
        let inv = 1.0 / a0;
        Self { active: true, b0: b0 * inv, b1: b1 * inv, b2: b2 * inv, a1: -2.0 * cw * inv, a2: (1.0 - alpha) * inv, z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        if !self.active {
            return x;
        }
        let y = self.b0 * x + self.z1;
        let z1 = self.b1 * x - self.a1 * y + self.z2;
        let z2 = self.b2 * x - self.a2 * y;
        self.z1 = if z1.abs() < 1e-18 { 0.0 } else { z1 };
        self.z2 = if z2.abs() < 1e-18 { 0.0 } else { z2 };
        if y.is_finite() {
            y
        } else {
            self.reset();
            0.0
        }
    }
}

struct DelayTapLine {
    buf: Vec<f64>,
    pos: usize,
    taps: [usize; 6],
}

impl DelayTapLine {
    fn new(onset_samples: usize, room_scale: f64, sr: f64) -> Self {
        let mut taps = [0usize; 6];
        let mut max_tap = onset_samples.max(1);
        for (i, &ms) in ER_TAPS_MS.iter().enumerate() {
            let offset = (ms * room_scale * 0.001 * sr).round() as usize;
            let d = onset_samples.saturating_add(offset).max(1);
            taps[i] = d;
            max_tap = max_tap.max(d);
        }
        Self { buf: vec![0.0; max_tap + 2], pos: 0, taps }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    #[inline]
    fn push_and_read(&mut self, x: f64) -> f64 {
        let len = self.buf.len();
        self.buf[self.pos] = x;
        let mut er = 0.0;
        for (i, &g) in ER_GAINS.iter().enumerate() {
            let idx = (self.pos + len - self.taps[i]) % len;
            er += g * self.buf[idx];
        }
        self.pos += 1;
        if self.pos >= len {
            self.pos = 0;
        }
        er
    }
}

struct DampedComb {
    buf: Vec<f64>,
    pos: usize,
    feedback: f64,
    damp_a: f64,
    lp: f64,
}

impl DampedComb {
    fn new(len: usize, decay_s: f64, damping_frac: f64, sr: f64) -> Self {
        let n = len.max(1);
        let delay_s = n as f64 / sr.max(1.0);
        // Damping gently absorbs high frequencies inside the loop and slightly shortens HF decay,
        // matching the measured -50 to -60 dB/s transition across Damping 0..100 %.
        let effective_rt60 = decay_s * (1.0 - 0.16 * damping_frac);
        let feedback = 10f64.powf((-3.0 * delay_s) / effective_rt60.max(0.05)).clamp(0.0, 0.996);
        let damp_a = if damping_frac <= 1e-6 {
            0.0
        } else {
            let cut_hz = 18_000.0 * (2500.0 / 18_000.0_f64).powf(damping_frac);
            (-TAU * cut_hz / sr.max(1.0)).exp().clamp(0.0, 0.98)
        };
        Self { buf: vec![0.0; n], pos: 0, feedback, damp_a, lp: 0.0 }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
        self.lp = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.buf[self.pos];
        let lp = (1.0 - self.damp_a) * y + self.damp_a * self.lp;
        self.lp = if lp.abs() < 1e-18 { 0.0 } else { lp };
        let next = x + self.feedback * self.lp;
        self.buf[self.pos] = if next.is_finite() && next.abs() >= 1e-18 { next } else { 0.0 };
        self.pos += 1;
        if self.pos >= self.buf.len() {
            self.pos = 0;
        }
        y
    }
}

struct Allpass {
    buf: Vec<f64>,
    pos: usize,
    gain: f64,
}

impl Allpass {
    fn new(len: usize, gain: f64) -> Self {
        Self { buf: vec![0.0; len.max(1)], pos: 0, gain }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        if self.gain <= 1e-6 {
            return x;
        }
        let d = self.buf[self.pos];
        let v = x + self.gain * d;
        let y = d - self.gain * v;
        self.buf[self.pos] = if v.is_finite() && v.abs() >= 1e-18 { v } else { 0.0 };
        self.pos += 1;
        if self.pos >= self.buf.len() {
            self.pos = 0;
        }
        y
    }
}

/// One independent channel reverb tank.
pub(super) struct ReverbTank {
    hp: Biquad64,
    lp: Biquad64,
    er_line: DelayTapLine,
    combs: [DampedComb; 8],
    allpasses: [Allpass; 4],
    er_mix: f64,
    late_mix: f64,
}

/// Onset delay in samples as a function of Room Size (`1..100`), matching Audition 2025's
/// measured `31.25 ms` (1500 samples) at Room Size 70 and `41.67 ms` (2000 samples) at 90.
pub(super) fn onset_samples(room_size: f64, sr: f64) -> usize {
    let onset_ms = ((room_size - 10.0).max(0.0) * (25.0 / 48.0)).max(5.0);
    ((onset_ms * 0.001 * sr).round() as usize).max(1)
}

impl ReverbTank {
    pub(super) fn new(s: &Settings, ch_offset: usize, sr: f64) -> Self {
        let hp = if s.low_cut_hz > 20.5 { Biquad64::butterworth(true, s.low_cut_hz, sr) } else { Biquad64::BYPASS };
        let lp = if s.high_cut_hz < 19_999.5 { Biquad64::butterworth(false, s.high_cut_hz, sr) } else { Biquad64::BYPASS };
        let room_frac = (s.room_size / 100.0).clamp(0.01, 1.0);
        let room_scale = 0.55 + 0.65 * room_frac;
        let onset = onset_samples(s.room_size, sr);
        let decay_s = s.decay_ms * 0.001;
        let damp = (s.damping / 100.0).clamp(0.0, 1.0);
        let diff_gain = 0.68 * (s.diffusion / 100.0).clamp(0.0, 1.0);
        // Subtle per-channel prime offset on combs 1..8 keeps independent L/R tanks naturally
        // decorrelated while keeping comb 0 pinned to the exact Room Size onset.
        let spread = (ch_offset % 4) * 19;
        let mut combs_idx = 0usize;
        let combs = COMB_OFFSETS_48K.map(|off| {
            let extra = if combs_idx == 0 { 0 } else { scale_len(off + spread, room_scale, sr) };
            combs_idx += 1;
            DampedComb::new(onset + extra, decay_s, damp, sr)
        });
        let allpasses = AP_48K.map(|n| Allpass::new(scale_len(n + spread / 2, room_scale, sr), diff_gain));
        let er_frac = (s.early_reflections / 100.0).clamp(0.0, 1.0);
        // Raising Early Reflections from 0 % to 100 % lifts early + fed wet energy by ~12 dB,
        // matching the measured Studio Reverb response.
        Self { hp, lp, er_line: DelayTapLine::new(onset, room_scale, sr), combs, allpasses, er_mix: 0.72 * er_frac, late_mix: 0.20 + 0.55 * er_frac }
    }

    pub(super) fn reset(&mut self) {
        self.hp.reset();
        self.lp.reset();
        self.er_line.reset();
        for c in &mut self.combs {
            c.reset();
        }
        for ap in &mut self.allpasses {
            ap.reset();
        }
    }

    #[inline]
    pub(super) fn process(&mut self, x: f64) -> f64 {
        let band = self.lp.process(self.hp.process(x));
        let er = self.er_line.push_and_read(band);
        // Feed band directly into the combs (whose shortest length equals the Room Size onset)
        // plus early reflections so the first wet sample lands right on the measured onset.
        let feed = band + 0.45 * self.er_mix * er;
        let mut late = 0.0;
        for c in &mut self.combs {
            late += c.process(feed);
        }
        late *= 0.125;
        for ap in &mut self.allpasses {
            late = ap.process(late);
        }
        self.er_mix * er + self.late_mix * late
    }
}
