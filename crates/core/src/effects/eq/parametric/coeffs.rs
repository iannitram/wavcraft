//! Biquad coefficient design and combined magnitude response for [`super::ParametricEq`].

use std::f64::consts::PI;

use soundcraft_dsp::biquad::{Coeffs, FilterType};

use super::params::peq;
use crate::effects::eq::common::{BUTTERWORTH_2, param_or};

/// The Q of a standard 12 dB/oct shelf.
const SHELF_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// The Q of a gentler 6 dB/oct-style shelf.
const GENTLE_SHELF_Q: f32 = 0.5;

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
        let q = if (shelf & peq::SHELF_LOW_GENTLE) != 0 { GENTLE_SHELF_Q } else { SHELF_Q };
        out.push(Coeffs::design(FilterType::LowShelf, param_or(params, peq::LOW_FREQ, 40.0) as f32, q, low_g as f32, sr));
    }
    let bells = [
        (peq::BIT_B1, peq::B1_FREQ, peq::B1_GAIN, peq::B1_Q, 50.0, 2.0),
        (peq::BIT_B2, peq::B2_FREQ, peq::B2_GAIN, peq::B2_Q, 200.0, 2.0),
        (peq::BIT_B3, peq::B3_FREQ, peq::B3_GAIN, peq::B3_Q, 800.0, 2.0),
        (peq::BIT_B4, peq::B4_FREQ, peq::B4_GAIN, peq::B4_Q, 3200.0, 2.0),
        (peq::BIT_B5, peq::B5_FREQ, peq::B5_GAIN, peq::B5_Q, 12800.0, 2.0),
    ];
    for (bit, fi, gi, qi, df, dq) in bells {
        let g = param_or(params, gi, 0.0);
        if (mask & bit) != 0 && g != 0.0 {
            let f = param_or(params, fi, df) as f32;
            let q = param_or(params, qi, dq) as f32;
            out.push(Coeffs::design(FilterType::Peak, f, q, g as f32, sr));
        }
    }
    let high_g = param_or(params, peq::HIGH_GAIN, 0.0);
    if (mask & peq::BIT_HIGH) != 0 && high_g != 0.0 {
        let q = if (shelf & peq::SHELF_HIGH_GENTLE) != 0 { GENTLE_SHELF_Q } else { SHELF_Q };
        out.push(Coeffs::design(FilterType::HighShelf, param_or(params, peq::HIGH_FREQ, 18000.0) as f32, q, high_g as f32, sr));
    }
    if param_or(params, peq::LP_ON, 0.0) >= 0.5 {
        let f = param_or(params, peq::LP_FREQ, 18000.0) as f32;
        let s = param_or(params, peq::LP_SLOPE, 3.0).round().clamp(0.0, 6.0) as usize;
        design_pass_sections(false, f, s, sr, &mut out);
    }
    out
}

/// Combined magnitude response in dB at `freq_hz` for `params` (including master output gain;
/// returns 0 dB when master power is off).
pub fn parametric_eq_response_db(params: &[f64], freq_hz: f64, sample_rate: f64) -> f64 {
    if param_or(params, peq::POWER, 1.0) < 0.5 {
        return 0.0;
    }
    let sr = sample_rate.max(8000.0) as f32;
    let coeffs = parametric_coeffs(params, sr);
    let mut db = param_or(params, peq::MASTER_GAIN, 0.0);
    for c in coeffs {
        db += f64::from(c.magnitude_db(freq_hz as f32, sr));
    }
    db
}
