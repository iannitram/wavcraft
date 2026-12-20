use std::f64::consts::PI;

use super::process::magnitude_linear;
use super::prototype::{bessel_poles, prototype_poles};
use super::types::{BiquadSection, Complex, FilterFamily, ResponseType, SciFilterError};

fn invert(pole: Complex) -> Complex {
    let norm = pole.re * pole.re + pole.im * pole.im;
    Complex::new(pole.re / norm, -pole.im / norm)
}

/// `k` is the bilinear constant relative to the prewarped cutoff: 1 / tan(pi fc / fs).
fn section_from_poles(pole: Complex, k: f64, response: ResponseType, zero: Option<f64>) -> BiquadSection {
    let highpass = response == ResponseType::Highpass;
    let q = (pole.re * pole.re + pole.im * pole.im).sqrt() / (-2.0 * pole.re);
    let pole = if highpass { invert(pole) } else { pole };
    let zero = zero.map(|w| if highpass { 1.0 / w } else { w });
    let m = pole.re * pole.re + pole.im * pole.im;
    let a0 = k * k - pole.re * 2.0 * k + m;
    let a1 = -2.0 * k * k + 2.0 * m;
    let a2 = k * k + pole.re * 2.0 * k + m;
    let (n0, n1, n2) = match (response, zero) {
        (_, Some(w)) => (k * k + w * w, 2.0 * (w * w - k * k), k * k + w * w),
        (ResponseType::Highpass, None) => (k * k, -2.0 * k * k, k * k),
        (ResponseType::Lowpass, None) => (m, 2.0 * m, m),
    };
    BiquadSection { b0: n0 / a0, b1: n1 / a0, b2: n2 / a0, a1: a1 / a0, a2: a2 / a0, q }
}

/// Designs a bilinear-transform cascade. `ripple_db` applies to Chebyshev I and
/// `stopband_db` applies to Chebyshev II; the other families ignore those values.
/// An unsupported Bessel order returns `Err(SciFilterError::UnsupportedBesselOrder(order))`.
/// An invalid sample rate or cutoff still returns an empty design.
pub fn design_filter(
    family: FilterFamily,
    response: ResponseType,
    order: usize,
    cutoff_hz: f64,
    sample_rate: f64,
    ripple_db: f64,
    stopband_db: f64,
) -> Result<Vec<BiquadSection>, SciFilterError> {
    if family == FilterFamily::Bessel && bessel_poles(order).is_none() {
        return Err(SciFilterError::UnsupportedBesselOrder(order));
    }
    if order == 0 {
        return Ok(Vec::new());
    }
    if !sample_rate.is_finite() || sample_rate <= 0.0 || !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= sample_rate / 2.0 {
        return Ok(Vec::new());
    }
    let cutoff = 1.0 / (PI * cutoff_hz / sample_rate).tan();
    let Some((poles, prototype_zeros, prototype_gain)) = prototype_poles(family, order, ripple_db, stopband_db) else {
        return Ok(Vec::new());
    };
    let mut zeros = prototype_zeros.into_iter();
    let mut sections = Vec::new();
    let mut used = vec![false; poles.len()];
    for index in 0..poles.len() {
        if used[index] {
            continue;
        }
        let pole = poles[index];
        if pole.im.abs() > 1e-10 {
            let pair = pole.conj();
            for other in (index + 1)..poles.len() {
                if !used[other] && (poles[other].re - pair.re).abs() < 1e-5 && (poles[other].im - pair.im).abs() < 1e-5 {
                    used[other] = true;
                    break;
                }
            }
            let zero = zeros.next();
            sections.push(section_from_poles(pole, cutoff, response, zero));
        } else {
            used[index] = true;
            let p = if response == ResponseType::Highpass { 1.0 / pole.re } else { pole.re };
            let a0 = cutoff - p;
            let a1 = -cutoff - p;
            let (n0, n1) = if response == ResponseType::Highpass { (cutoff, -cutoff) } else { (1.0, 1.0) };
            sections.push(BiquadSection { b0: n0 / a0, b1: n1 / a0, b2: 0.0, a1: a1 / a0, a2: 0.0, q: 0.0 });
        }
    }
    let target = prototype_gain;
    let frequency = if response == ResponseType::Highpass { sample_rate * 0.5 } else { 0.0 };
    let current = magnitude_linear(&sections, frequency, sample_rate);
    if current.is_finite() && current > 0.0 {
        let scale = target / current;
        if let Some(first) = sections.first_mut() {
            first.b0 *= scale;
            first.b1 *= scale;
            first.b2 *= scale;
        }
    }
    Ok(sections)
}
