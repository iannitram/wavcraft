use std::f64::consts::PI;

use super::types::{Complex, FilterFamily};

pub(super) fn bessel_poles(order: usize) -> Option<&'static [Complex]> {
    const N1: [Complex; 1] = [Complex { re: -1.0, im: 0.0 }];
    const N2: [Complex; 1] = [Complex { re: -1.5, im: 0.8660254 }];
    const N3: [Complex; 2] = [Complex { re: -1.838907, im: 1.754381 }, Complex { re: -2.322185, im: 0.0 }];
    const N4: [Complex; 2] = [Complex { re: -2.103789, im: 2.657419 }, Complex { re: -2.896211, im: 0.867235 }];
    const N5: [Complex; 3] =
        [Complex { re: -3.351956399, im: 1.742661416 }, Complex { re: -2.324674303, im: 3.571022920 }, Complex { re: -3.646738595, im: 0.0 }];
    const N6: [Complex; 3] = [
        Complex { re: -4.248359396, im: 0.8675096732 },
        Complex { re: -3.735708356, im: 2.626272311 },
        Complex { re: -2.515932248, im: 4.492672954 },
    ];
    const N7: [Complex; 4] = [
        Complex { re: -4.758290528, im: 1.739286061 },
        Complex { re: -4.070139164, im: 3.517174048 },
        Complex { re: -2.685676879, im: 5.420694131 },
        Complex { re: -4.971786859, im: 0.0 },
    ];
    const N8: [Complex; 4] = [
        Complex { re: -5.587886043, im: 0.8676144454 },
        Complex { re: -5.204840791, im: 2.616175153 },
        Complex { re: -4.368289217, im: 4.414442500 },
        Complex { re: -2.838983949, im: 6.353911299 },
    ];
    match order {
        1 => Some(&N1),
        2 => Some(&N2),
        3 => Some(&N3),
        4 => Some(&N4),
        5 => Some(&N5),
        6 => Some(&N6),
        7 => Some(&N7),
        8 => Some(&N8),
        _ => None,
    }
}

pub(super) fn prototype_poles(family: FilterFamily, order: usize, ripple_db: f64, stopband_db: f64) -> Option<(Vec<Complex>, Vec<f64>, f64)> {
    if order == 0 {
        return Some((Vec::new(), Vec::new(), 1.0));
    }
    if family == FilterFamily::Bessel {
        return bessel_poles(order).map(|poles| (poles.to_vec(), Vec::new(), 1.0));
    }
    let mut poles = Vec::new();
    let mut zeros = Vec::new();
    let ripple = if ripple_db.is_finite() { ripple_db.clamp(0.001, 60.0) } else { 1.0 };
    let attenuation = if stopband_db.is_finite() { stopband_db.clamp(0.1, 160.0) } else { 60.0 };
    let eps = (10.0_f64.powf(ripple / 10.0) - 1.0).sqrt();
    let mu = if family == FilterFamily::ChebyshevI { (1.0 / eps).asinh() / order as f64 } else { 0.0 };
    for k in (1..=order.div_ceil(2)).rev() {
        let theta = (2 * k - 1) as f64 * PI / (2.0 * order as f64);
        let (real, imag) = if family == FilterFamily::Butterworth {
            (-theta.sin(), theta.cos())
        } else if family == FilterFamily::ChebyshevI {
            (-mu.sinh() * theta.sin(), mu.cosh() * theta.cos())
        } else {
            let epsilon = 1.0 / (10.0_f64.powf(attenuation / 10.0) - 1.0).sqrt();
            let sinh = (1.0 / epsilon).asinh() / order as f64;
            let (re, im) = (-sinh.sinh() * theta.sin(), sinh.cosh() * theta.cos());
            let norm = re * re + im * im;
            (re / norm, -im / norm)
        };
        poles.push(Complex::new(real, imag));
        if imag.abs() > 1e-10 {
            poles.push(Complex::new(real, -imag));
        }
        if family == FilterFamily::ChebyshevII && imag.abs() > 1e-10 {
            zeros.push(1.0 / theta.cos());
        }
    }
    Some((poles, zeros, if family == FilterFamily::ChebyshevI && order.is_multiple_of(2) { 1.0 / (1.0 + eps * eps).sqrt() } else { 1.0 }))
}
