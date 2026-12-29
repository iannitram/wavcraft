//! Three-band Mastering Equalizer (Low Shelf, Peaking, High Shelf) in double precision.
//!
//! Shelf gain specifies the midpoint gain at the corner frequency (so the passband approaches
//! `2 * gain_db`), and shelf Q (`0.2..12`) maps linearly to RBJ shelf slope `S`, matching
//! observed Audition 2025 responses across `Q = 1, 6, 12`.

use std::f64::consts::TAU;

use super::params::{BandConfig, Settings};

/// Double-precision transposed Direct Form II biquad filter.
#[derive(Clone, Copy, Debug)]
pub(super) struct Biquad64 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad64 {
    pub(super) const IDENTITY: Self = Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 };

    pub(super) fn new(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        if !a0.is_finite() || a0.abs() < 1e-18 {
            return Self::IDENTITY;
        }
        let inv = 1.0 / a0;
        let out = Self { b0: b0 * inv, b1: b1 * inv, b2: b2 * inv, a1: a1 * inv, a2: a2 * inv, z1: 0.0, z2: 0.0 };
        if out.b0.is_finite() && out.b1.is_finite() && out.b2.is_finite() && out.a1.is_finite() && out.a2.is_finite() { out } else { Self::IDENTITY }
    }

    pub(super) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub(super) fn process_sample(&mut self, x: f64) -> f64 {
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

    /// Frequency response magnitude squared `|H(e^{j w})|^2` at `hz`.
    pub(super) fn mag_sq(&self, hz: f64, sample_rate: f64) -> f64 {
        if !sample_rate.is_finite() || sample_rate <= 0.0 || !hz.is_finite() {
            return 1.0;
        }
        let w = TAU * hz / sample_rate;
        let c1 = w.cos();
        let s1 = w.sin();
        let c2 = (2.0 * w).cos();
        let s2 = (2.0 * w).sin();
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        let den = dr * dr + di * di;
        if den <= 1e-30 { 1.0 } else { (nr * nr + ni * ni) / den }
    }
}

fn clamp_fc(freq_hz: f64, sample_rate: f64) -> Option<f64> {
    if !sample_rate.is_finite() || !freq_hz.is_finite() {
        return None;
    }
    let hi = sample_rate * 0.49;
    if hi <= 20.0 { None } else { Some(freq_hz.clamp(20.0, hi)) }
}

/// Map Audition's Mastering shelf Q (`0.2..12`) to RBJ shelf slope `S`.
/// Fitted to measured Audition 2025 responses (`Q = 1 -> 0.160`, `Q = 6 -> 0.542`, `Q = 12 -> 1.000`).
pub(super) fn shelf_slope_from_q(q: f64) -> f64 {
    (0.084 + 0.916 * (q.clamp(0.2, 12.0) / 12.0)).clamp(0.05, 1.0)
}

pub(super) fn design_peaking(freq_hz: f64, gain_db: f64, q: f64, sample_rate: f64) -> Biquad64 {
    if !gain_db.is_finite() || gain_db.abs() < 1e-6 {
        return Biquad64::IDENTITY;
    }
    let Some(fc) = clamp_fc(freq_hz, sample_rate) else {
        return Biquad64::IDENTITY;
    };
    let a = 10f64.powf(gain_db / 40.0);
    let w0 = TAU * fc / sample_rate;
    let cw = w0.cos();
    let sw = w0.sin();
    let alpha = sw / (2.0 * q.clamp(0.2, 12.0));
    Biquad64::new(1.0 + alpha * a, -2.0 * cw, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cw, 1.0 - alpha / a)
}

pub(super) fn design_shelf(high: bool, freq_hz: f64, gain_db: f64, q: f64, sample_rate: f64) -> Biquad64 {
    if !gain_db.is_finite() || gain_db.abs() < 1e-6 {
        return Biquad64::IDENTITY;
    }
    let Some(fc) = clamp_fc(freq_hz, sample_rate) else {
        return Biquad64::IDENTITY;
    };
    // In Audition's Mastering Equalizer, the shelf gain readout is the midpoint gain at fc,
    // so full passband gain is 2 * gain_db.
    let full_db = 2.0 * gain_db;
    let a = 10f64.powf(full_db / 40.0);
    let s = shelf_slope_from_q(q);
    let w0 = TAU * fc / sample_rate;
    let cw = w0.cos();
    let sw = w0.sin();
    let rad = ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).max(0.0);
    let alpha = (sw * 0.5) * rad.sqrt();
    let sq = 2.0 * a.sqrt() * alpha;
    if !high {
        let b0 = a * ((a + 1.0) - (a - 1.0) * cw + sq);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cw);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cw - sq);
        let a0 = (a + 1.0) + (a - 1.0) * cw + sq;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cw);
        let a2 = (a + 1.0) + (a - 1.0) * cw - sq;
        Biquad64::new(b0, b1, b2, a0, a1, a2)
    } else {
        let b0 = a * ((a + 1.0) + (a - 1.0) * cw + sq);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cw);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cw - sq);
        let a0 = (a + 1.0) - (a - 1.0) * cw + sq;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cw);
        let a2 = (a + 1.0) - (a - 1.0) * cw - sq;
        Biquad64::new(b0, b1, b2, a0, a1, a2)
    }
}

pub(super) fn design_butterworth(high: bool, freq_hz: f64, sample_rate: f64) -> Biquad64 {
    let Some(fc) = clamp_fc(freq_hz, sample_rate) else {
        return Biquad64::IDENTITY;
    };
    let w0 = TAU * fc / sample_rate;
    let cw = w0.cos();
    let sw = w0.sin();
    let alpha = sw / std::f64::consts::SQRT_2;
    let a0 = 1.0 + alpha;
    let a1 = -2.0 * cw;
    let a2 = 1.0 - alpha;
    if high {
        let b0 = (1.0 + cw) * 0.5;
        let b1 = -(1.0 + cw);
        let b2 = (1.0 + cw) * 0.5;
        Biquad64::new(b0, b1, b2, a0, a1, a2)
    } else {
        let b0 = (1.0 - cw) * 0.5;
        let b1 = 1.0 - cw;
        let b2 = (1.0 - cw) * 0.5;
        Biquad64::new(b0, b1, b2, a0, a1, a2)
    }
}

fn band_biquad(kind: u8, cfg: BandConfig, sample_rate: f64) -> (bool, Biquad64) {
    if !cfg.enabled || cfg.gain_db.abs() < 1e-6 {
        return (false, Biquad64::IDENTITY);
    }
    let bq = match kind {
        0 => design_shelf(false, cfg.freq_hz, cfg.gain_db, cfg.q, sample_rate),
        1 => design_peaking(cfg.freq_hz, cfg.gain_db, cfg.q, sample_rate),
        _ => design_shelf(true, cfg.freq_hz, cfg.gain_db, cfg.q, sample_rate),
    };
    (true, bq)
}

pub(super) struct EqStage {
    active: [bool; 3],
    channels: Vec<[Biquad64; 3]>,
}

impl EqStage {
    pub(super) fn new(s: &Settings, channels: usize, sample_rate: f64) -> Self {
        let (a0, b0) = band_biquad(0, s.low, sample_rate);
        let (a1, b1) = band_biquad(1, s.peak, sample_rate);
        let (a2, b2) = band_biquad(2, s.high, sample_rate);
        Self { active: [a0, a1, a2], channels: vec![[b0, b1, b2]; channels] }
    }

    pub(super) fn reset(&mut self) {
        for ch in &mut self.channels {
            for bq in ch.iter_mut() {
                bq.reset();
            }
        }
    }

    #[inline]
    pub(super) fn process_sample(&mut self, ch: usize, mut x: f64) -> f64 {
        let Some(chain) = self.channels.get_mut(ch) else {
            return x;
        };
        for (on, bq) in self.active.iter().zip(chain.iter_mut()) {
            if *on {
                x = bq.process_sample(x);
            }
        }
        x
    }
}

/// Combined magnitude response (in dB) of the Mastering Equalizer at `hz`.
pub fn response_db(params: &[f64], hz: f64, sample_rate: f64) -> f64 {
    let s = Settings::from_params(params);
    let mut mag_sq = 1.0;
    for (kind, cfg) in [(0u8, s.low), (1u8, s.peak), (2u8, s.high)] {
        let (on, bq) = band_biquad(kind, cfg, sample_rate);
        if on {
            mag_sq *= bq.mag_sq(hz, sample_rate);
        }
    }
    10.0 * mag_sq.max(1e-12).log10()
}
