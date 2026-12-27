//! Mastering Reverb: stereo-decorrelated Schroeder/comb-allpass hall with 23.25 ms pre-delay,
//! dry gain `1 - 0.15 * a`, and decay scaling from 0.4 s to 2.2 s across `0..100 %`.

use std::f64::consts::TAU;

const PRE_DELAY_MS: f64 = 23.25;
const DAMPING_HZ: f64 = 7500.0;
const ALLPASS_GAIN: f64 = 0.5;

/// Eight prime comb delay lengths at 48 kHz (4 for left bus, 4 for right bus) chosen to avoid
/// metallic beating and decorrelate L/R tails.
const COMB_L_48K: [usize; 4] = [1487, 1693, 1907, 2113];
const COMB_R_48K: [usize; 4] = [1553, 1759, 1979, 2179];
const AP_L_48K: [usize; 2] = [241, 557];
const AP_R_48K: [usize; 2] = [271, 599];

fn scale_len(samples_48k: usize, sample_rate: f64) -> usize {
    ((samples_48k as f64 * (sample_rate / 48_000.0)).round() as usize).max(1)
}

struct DelayLine {
    buf: Vec<f64>,
    pos: usize,
}

impl DelayLine {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(1)], pos: 0 }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    #[inline]
    fn push_pop(&mut self, x: f64) -> f64 {
        let y = self.buf[self.pos];
        self.buf[self.pos] = x;
        self.pos += 1;
        if self.pos >= self.buf.len() {
            self.pos = 0;
        }
        y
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
    fn new(len: usize, rt60_s: f64, sample_rate: f64) -> Self {
        let n = len.max(1);
        let delay_s = n as f64 / sample_rate.max(1.0);
        let feedback = 10f64.powf((-3.0 * delay_s) / rt60_s.max(0.05)).clamp(0.0, 0.995);
        let damp_a = (-TAU * DAMPING_HZ / sample_rate.max(1.0)).exp().clamp(0.0, 0.99);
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
        self.lp = (1.0 - self.damp_a) * y + self.damp_a * self.lp;
        let next = x + self.feedback * self.lp;
        self.buf[self.pos] = if next.is_finite() { next } else { 0.0 };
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
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(1)], pos: 0 }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let d = self.buf[self.pos];
        let v = x + ALLPASS_GAIN * d;
        let y = d - ALLPASS_GAIN * v;
        self.buf[self.pos] = if v.is_finite() { v } else { 0.0 };
        self.pos += 1;
        if self.pos >= self.buf.len() {
            self.pos = 0;
        }
        y
    }
}

pub(super) struct ReverbStage {
    active: bool,
    dry_gain: f64,
    wet_gain: f64,
    pre_l: DelayLine,
    pre_r: DelayLine,
    combs_l: [DampedComb; 4],
    combs_r: [DampedComb; 4],
    ap_l: [Allpass; 2],
    ap_r: [Allpass; 2],
}

impl ReverbStage {
    pub(super) fn new(amount_pct: f64, sample_rate: f64) -> Self {
        let a = (amount_pct / 100.0).clamp(0.0, 1.0);
        let active = a > 1e-6;
        let dry_gain = 1.0 - 0.15 * a;
        let wet_gain = 0.90 * a * (0.45 + 0.55 * a);
        let rt60 = 0.40 + 1.80 * a;
        let pre_len = if active { ((PRE_DELAY_MS * 0.001 * sample_rate).round() as usize).max(1) } else { 1 };
        let cl = |n| if active { scale_len(n, sample_rate) } else { 1 };
        Self {
            active,
            dry_gain,
            wet_gain,
            pre_l: DelayLine::new(pre_len),
            pre_r: DelayLine::new(pre_len),
            combs_l: COMB_L_48K.map(|n| DampedComb::new(cl(n), rt60, sample_rate)),
            combs_r: COMB_R_48K.map(|n| DampedComb::new(cl(n), rt60, sample_rate)),
            ap_l: AP_L_48K.map(|n| Allpass::new(cl(n))),
            ap_r: AP_R_48K.map(|n| Allpass::new(cl(n))),
        }
    }

    pub(super) fn reset(&mut self) {
        self.pre_l.reset();
        self.pre_r.reset();
        for c in &mut self.combs_l {
            c.reset();
        }
        for c in &mut self.combs_r {
            c.reset();
        }
        for a in &mut self.ap_l {
            a.reset();
        }
        for a in &mut self.ap_r {
            a.reset();
        }
    }

    #[inline]
    pub(super) fn process_mono(&mut self, x: f64) -> f64 {
        if !self.active {
            return x;
        }
        let d = self.pre_l.push_pop(x);
        let mut sum = 0.0;
        for c in &mut self.combs_l {
            sum += c.process(d);
        }
        let mut wet = sum * 0.25;
        for ap in &mut self.ap_l {
            wet = ap.process(wet);
        }
        self.dry_gain * x + self.wet_gain * wet
    }

    #[inline]
    pub(super) fn process_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        if !self.active {
            return (left, right);
        }
        let dl = self.pre_l.push_pop(left);
        let dr = self.pre_r.push_pop(right);
        // Feed the summed mono signal into two prime-offset stereo tanks so an L-only impulse
        // produces equal-energy, decorrelated stereo tails matching Audition 2025.
        let mono = 0.5 * (dl + dr);
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        for c in &mut self.combs_l {
            sum_l += c.process(mono);
        }
        for c in &mut self.combs_r {
            sum_r += c.process(mono);
        }
        let mut wet_l = sum_l * 0.25;
        let mut wet_r = -sum_r * 0.25;
        for ap in &mut self.ap_l {
            wet_l = ap.process(wet_l);
        }
        for ap in &mut self.ap_r {
            wet_r = ap.process(wet_r);
        }
        (self.dry_gain * left + self.wet_gain * wet_l, self.dry_gain * right + self.wet_gain * wet_r)
    }
}
