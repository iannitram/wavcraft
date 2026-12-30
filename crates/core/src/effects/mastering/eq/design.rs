//! RBJ peaking, shelf, and Butterworth filter designers for the Mastering Equalizer.

use std::f64::consts::TAU;

use super::biquad::Biquad64;

/// Clamp a cutoff frequency into `[20, 0.49 * sample_rate]` when valid.
fn clamp_fc(freq_hz: f64, sample_rate: f64) -> Option<f64> {
    if !sample_rate.is_finite() || !freq_hz.is_finite() {
        return None;
    }
    let hi = sample_rate * 0.49;
    if hi <= 20.0 { None } else { Some(freq_hz.clamp(20.0, hi)) }
}

/// Map Audition's Mastering shelf Q (`0.2..12`) to RBJ shelf slope `S`.
/// Fitted to measured Audition 2025 responses (`Q = 1 -> 0.160`, `Q = 6 -> 0.542`, `Q = 12 -> 1.000`).
pub(in crate::effects::mastering) fn shelf_slope_from_q(q: f64) -> f64 {
    (0.084 + 0.916 * (q.clamp(0.2, 12.0) / 12.0)).clamp(0.05, 1.0)
}

/// Design a double-precision RBJ peaking biquad filter.
pub(in crate::effects::mastering) fn design_peaking(freq_hz: f64, gain_db: f64, q: f64, sample_rate: f64) -> Biquad64 {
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

/// Design a double-precision RBJ low-shelf (`high == false`) or high-shelf filter where `gain_db`
/// is the midpoint gain at `freq_hz`.
pub(in crate::effects::mastering) fn design_shelf(high: bool, freq_hz: f64, gain_db: f64, q: f64, sample_rate: f64) -> Biquad64 {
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

/// Design a 2nd-order Butterworth high-pass (`high == true`) or low-pass filter.
pub(in crate::effects::mastering) fn design_butterworth(high: bool, freq_hz: f64, sample_rate: f64) -> Biquad64 {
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
