//! Biquad coefficient design and combined magnitude response for [`super::ParametricEq`].

mod design;

use soundcraft_dsp::biquad::{Coeffs, FilterType};

pub(super) use self::design::has_high_q_bell;
use self::design::{BELLS, SHELF_Q, design_pass_sections, design_peak, design_peak64, gentle_shelf_q};
use super::params::peq;
use crate::effects::eq::common::{Coeffs64, param_or};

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
