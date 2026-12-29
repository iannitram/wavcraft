//! Biquad coefficient design and combined magnitude response for [`super::ParametricEq`].

use std::f64::consts::PI;

use soundcraft_dsp::biquad::{Coeffs, FilterType};

use super::params::peq;
use crate::effects::eq::common::{BUTTERWORTH_2, Coeffs64, param_or};

/// The Q of a standard 12 dB/oct shelf (RBJ shelf slope `S = 1.0` at every gain).
const SHELF_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;

const BELLS: [(u32, usize, usize, usize, f64, f64); 5] = [
    (peq::BIT_B1, peq::B1_FREQ, peq::B1_GAIN, peq::B1_Q, 50.0, 2.0),
    (peq::BIT_B2, peq::B2_FREQ, peq::B2_GAIN, peq::B2_Q, 200.0, 2.0),
    (peq::BIT_B3, peq::B3_FREQ, peq::B3_GAIN, peq::B3_Q, 800.0, 2.0),
    (peq::BIT_B4, peq::B4_FREQ, peq::B4_GAIN, peq::B4_Q, 3200.0, 2.0),
    (peq::BIT_B5, peq::B5_FREQ, peq::B5_GAIN, peq::B5_Q, 12800.0, 2.0),
];

/// Equivalent biquad Q for a gentle 6 dB/oct RBJ shelf (`S = 0.5`).
/// In RBJ shelves with `S = 0.5`, `alpha = sin(w0)/2 * (sqrt(A) + 1/sqrt(A))`, so
/// `Q = 1 / (sqrt(A) + 1/sqrt(A))` reproduces exact `S = 0.5` across all gains.
fn gentle_shelf_q(gain_db: f64) -> f32 {
    if !gain_db.is_finite() {
        return 0.5;
    }
    let a = 10f64.powf(gain_db.clamp(-48.0, 48.0) / 40.0);
    let sq = a.sqrt();
    (1.0 / (sq + 1.0 / sq)) as f32
}

/// Design a double-precision RBJ peaking biquad (`Q` in `0.05..=10_000`).
fn design_peak64(freq_hz: f64, q: f64, gain_db: f64, sr: f64) -> Coeffs64 {
    let fs = if sr.is_finite() { sr.max(1.0) } else { 48_000.0 };
    let q_clamped = if q.is_finite() { q.clamp(0.05, 10_000.0) } else { 2.0 };
    let hi = (fs * 0.49).max(1.0);
    let f = if freq_hz.is_finite() { freq_hz.clamp(1.0, hi) } else { 1000.0_f64.min(hi) };
    let g = if gain_db.is_finite() { gain_db.clamp(-48.0, 48.0) } else { 0.0 };
    let w0 = 2.0 * PI * f / fs;
    let (sw, cw) = w0.sin_cos();
    let alpha = sw / (2.0 * q_clamped);
    let a = 10f64.powf(g / 40.0);
    let a0 = 1.0 + alpha / a;
    if !a0.is_finite() || a0.abs() < 1e-18 {
        return Coeffs64::IDENTITY;
    }
    let c =
        Coeffs64 { b0: (1.0 + alpha * a) / a0, b1: (-2.0 * cw) / a0, b2: (1.0 - alpha * a) / a0, a1: (-2.0 * cw) / a0, a2: (1.0 - alpha / a) / a0 };
    if [c.b0, c.b1, c.b2, c.a1, c.a2].iter().all(|v| v.is_finite()) && c.a2 < 1.0 && c.a1.abs() < 1.0 + c.a2 { c } else { Coeffs64::IDENTITY }
}

/// Design a single-precision peaking biquad, delegating to `Coeffs::design` for `Q <= 100` (keeping
/// bit-identity with `soundcraft-dsp` vectors) and falling back to `Q = 100` if `f32` quantization
/// would push high-Q poles onto the unit circle (`a2 >= 1.0`). Real-time and offline high-Q audio
/// runs through [`parametric_coeffs64`] in full `f64` precision.
fn design_peak(freq_hz: f64, q: f64, gain_db: f64, sr: f32) -> Coeffs {
    let q_clamped = if q.is_finite() { q.clamp(0.05, 10_000.0) } else { 2.0 };
    if q_clamped <= 100.0 {
        return Coeffs::design(FilterType::Peak, freq_hz as f32, q_clamped as f32, gain_db as f32, sr);
    }
    let c64 = design_peak64(freq_hz, q_clamped, gain_db, f64::from(sr));
    let c = Coeffs { b0: c64.b0 as f32, b1: c64.b1 as f32, b2: c64.b2 as f32, a1: c64.a1 as f32, a2: c64.a2 as f32 };
    if [c.b0, c.b1, c.b2, c.a1, c.a2].iter().all(|v| v.is_finite()) && c.a2 < 0.999_999_9 && c.a1.abs() < 1.0 + c.a2 {
        c
    } else {
        Coeffs::design(FilterType::Peak, freq_hz as f32, 100.0, gain_db as f32, sr)
    }
}

/// Whether any enabled non-zero peaking band requests `Q > 100`, requiring `f64` filter execution.
pub(super) fn has_high_q_bell(params: &[f64]) -> bool {
    if param_or(params, peq::POWER, 1.0) < 0.5 {
        return false;
    }
    let mask = param_or(params, peq::BAND_MASK, f64::from(peq::ALL_BANDS)).round() as u32;
    BELLS.iter().any(|&(bit, _, gi, qi, _, dq)| (mask & bit) != 0 && param_or(params, gi, 0.0) != 0.0 && param_or(params, qi, dq) > 100.0)
}

/// Filter order for a [`super::PEQ_PASS_SLOPES`] choice index (6..48 dB/Oct).
fn pass_order(slope_idx: usize) -> usize {
    match slope_idx {
        0 => 1, // 6 dB/Oct
        1 => 2, // 12 dB/Oct
        2 => 3, // 18 dB/Oct
        3 => 4, // 24 dB/Oct
        4 => 5, // 30 dB/Oct
        5 => 6, // 36 dB/Oct
        _ => 8, // 48 dB/Oct
    }
}

/// Design cascaded Butterworth high-pass or low-pass sections of order 1..=8.
fn design_pass_sections(high: bool, cutoff: f32, slope_idx: usize, sr: f32, out: &mut Vec<Coeffs>) {
    let order = pass_order(slope_idx);
    let (k1, k2) = if high { (FilterType::HighPass1, FilterType::HighPass) } else { (FilterType::LowPass1, FilterType::LowPass) };
    if order % 2 == 1 {
        out.push(Coeffs::design(k1, cutoff, BUTTERWORTH_2, 0.0, sr));
    }
    let pairs = order / 2;
    for k in 0..pairs {
        // Butterworth pole angles on the unit semicircle give Q_k = 1 / (2 sin(theta_k)) for maximally flat passband.
        let theta = PI * (2 * k + 1) as f64 / (2 * order) as f64;
        let q = (1.0 / (2.0 * theta.sin())) as f32;
        out.push(Coeffs::design(k2, cutoff, q, 0.0, sr));
    }
}

/// All active biquad sections of [`super::ParametricEq`] in signal order. Bands at 0 dB or disabled in
/// `band_mask` are omitted so flat settings stay bit-exact with [`soundcraft_dsp::biquad::Biquad::design`].
pub fn parametric_coeffs(params: &[f64], sr: f32) -> Vec<Coeffs> {
    if param_or(params, peq::POWER, 1.0) < 0.5 {
        return Vec::new();
    }
    let mask = param_or(params, peq::BAND_MASK, f64::from(peq::ALL_BANDS)).round() as u32;
    let shelf = param_or(params, peq::SHELF_FLAGS, 0.0).round() as u32;
    let mut out = Vec::with_capacity(15);
    if param_or(params, peq::HP_ON, 0.0) >= 0.5 {
        let f = param_or(params, peq::HP_FREQ, 40.0) as f32;
        let s = param_or(params, peq::HP_SLOPE, 3.0).round().clamp(0.0, 6.0) as usize;
        design_pass_sections(true, f, s, sr, &mut out);
    }
    let low_g = param_or(params, peq::LOW_GAIN, 0.0);
    if (mask & peq::BIT_LOW) != 0 && low_g != 0.0 {
        let q = if (shelf & peq::SHELF_LOW_GENTLE) != 0 { gentle_shelf_q(low_g) } else { SHELF_Q };
        out.push(Coeffs::design(FilterType::LowShelf, param_or(params, peq::LOW_FREQ, 40.0) as f32, q, low_g as f32, sr));
    }
    for (bit, fi, gi, qi, df, dq) in BELLS {
        let g = param_or(params, gi, 0.0);
        if (mask & bit) != 0 && g != 0.0 {
            let f = param_or(params, fi, df);
            let q = param_or(params, qi, dq);
            out.push(design_peak(f, q, g, sr));
        }
    }
    let high_g = param_or(params, peq::HIGH_GAIN, 0.0);
    if (mask & peq::BIT_HIGH) != 0 && high_g != 0.0 {
        let q = if (shelf & peq::SHELF_HIGH_GENTLE) != 0 { gentle_shelf_q(high_g) } else { SHELF_Q };
        out.push(Coeffs::design(FilterType::HighShelf, param_or(params, peq::HIGH_FREQ, 18000.0) as f32, q, high_g as f32, sr));
    }
    if param_or(params, peq::LP_ON, 0.0) >= 0.5 {
        let f = param_or(params, peq::LP_FREQ, 18000.0) as f32;
        let s = param_or(params, peq::LP_SLOPE, 3.0).round().clamp(0.0, 6.0) as usize;
        design_pass_sections(false, f, s, sr, &mut out);
    }
    out
}

/// Double-precision active biquad sections for Ultra-Quiet and high-Q (`Q > 100`) execution.
pub(super) fn parametric_coeffs64(params: &[f64], sr: f32) -> Vec<Coeffs64> {
    if param_or(params, peq::POWER, 1.0) < 0.5 {
        return Vec::new();
    }
    let mask = param_or(params, peq::BAND_MASK, f64::from(peq::ALL_BANDS)).round() as u32;
    let shelf = param_or(params, peq::SHELF_FLAGS, 0.0).round() as u32;
    let fs64 = f64::from(sr).max(1.0);
    let mut out = Vec::with_capacity(15);
    if param_or(params, peq::HP_ON, 0.0) >= 0.5 {
        let f = param_or(params, peq::HP_FREQ, 40.0) as f32;
        let s = param_or(params, peq::HP_SLOPE, 3.0).round().clamp(0.0, 6.0) as usize;
        let mut tmp = Vec::with_capacity(5);
        design_pass_sections(true, f, s, sr, &mut tmp);
        out.extend(tmp.into_iter().map(Coeffs64::from_coeffs32));
    }
    let low_g = param_or(params, peq::LOW_GAIN, 0.0);
    if (mask & peq::BIT_LOW) != 0 && low_g != 0.0 {
        let q = if (shelf & peq::SHELF_LOW_GENTLE) != 0 { gentle_shelf_q(low_g) } else { SHELF_Q };
        out.push(Coeffs64::from_coeffs32(Coeffs::design(FilterType::LowShelf, param_or(params, peq::LOW_FREQ, 40.0) as f32, q, low_g as f32, sr)));
    }
    for (bit, fi, gi, qi, df, dq) in BELLS {
        let g = param_or(params, gi, 0.0);
        if (mask & bit) != 0 && g != 0.0 {
            let f = param_or(params, fi, df);
            let q = param_or(params, qi, dq);
            if q > 100.0 {
                out.push(design_peak64(f, q, g, fs64));
            } else {
                out.push(Coeffs64::from_coeffs32(design_peak(f, q, g, sr)));
            }
        }
    }
    let high_g = param_or(params, peq::HIGH_GAIN, 0.0);
    if (mask & peq::BIT_HIGH) != 0 && high_g != 0.0 {
        let q = if (shelf & peq::SHELF_HIGH_GENTLE) != 0 { gentle_shelf_q(high_g) } else { SHELF_Q };
        out.push(Coeffs64::from_coeffs32(Coeffs::design(
            FilterType::HighShelf,
            param_or(params, peq::HIGH_FREQ, 18000.0) as f32,
            q,
            high_g as f32,
            sr,
        )));
    }
    if param_or(params, peq::LP_ON, 0.0) >= 0.5 {
        let f = param_or(params, peq::LP_FREQ, 18000.0) as f32;
        let s = param_or(params, peq::LP_SLOPE, 3.0).round().clamp(0.0, 6.0) as usize;
        let mut tmp = Vec::with_capacity(5);
        design_pass_sections(false, f, s, sr, &mut tmp);
        out.extend(tmp.into_iter().map(Coeffs64::from_coeffs32));
    }
    out
}

/// Combined magnitude response in dB at `freq_hz` for `params` (including master output gain;
/// returns 0 dB when master power is off).
pub fn parametric_eq_response_db(params: &[f64], freq_hz: f64, sample_rate: f64) -> f64 {
    if param_or(params, peq::POWER, 1.0) < 0.5 {
        return 0.0;
    }
    let sr = if sample_rate.is_finite() { sample_rate.max(8000.0) } else { 48_000.0 };
    let mut db = param_or(params, peq::MASTER_GAIN, 0.0);
    if has_high_q_bell(params) {
        for c in parametric_coeffs64(params, sr as f32) {
            db += c.magnitude_db(freq_hz, sr);
        }
    } else {
        let sr32 = sr as f32;
        for c in parametric_coeffs(params, sr32) {
            db += f64::from(c.magnitude_db(freq_hz as f32, sr32));
        }
    }
    db
}
