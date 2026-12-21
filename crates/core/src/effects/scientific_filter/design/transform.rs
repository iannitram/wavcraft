//! Analog prototype order selection, frequency transforms, and bilinear SOS factorization.

use std::f64::consts::PI;

use super::super::prototypes::{C, order_for};
use super::super::{BY_TRANSITION, HIGH_WIDTH, ORDER, PASS_RIPPLE, STOP_ATTN, TRANSITION};
use super::{Sos, param};

/// Split roots into conjugate pairs and reals, returning quadratic factors `(1, -2re, |r|^2)` or
/// `(1, -(r1 + r2), r1 r2)`; a lone real gives `(1, -r, 0)`.
fn quadratics(roots: &[C]) -> Vec<[f64; 3]> {
    let mut complex: Vec<C> = roots.iter().copied().filter(|r| r.im > 1e-9).collect();
    complex.sort_by(|a, b| a.re.total_cmp(&b.re));
    let mut reals: Vec<f64> = roots.iter().filter(|r| r.im.abs() <= 1e-9).map(|r| r.re).collect();
    reals.sort_by(f64::total_cmp);
    let mut out: Vec<[f64; 3]> = complex.iter().map(|r| [1.0, -2.0 * r.re, r.re * r.re + r.im * r.im]).collect();
    for pair in reals.chunks(2) {
        match pair {
            [a, b] => out.push([1.0, -(a + b), a * b]),
            [a] => out.push([1.0, -a, 0.0]),
            _ => {}
        }
    }
    out
}

/// Determine the clamped analog prototype order from either transition bandwidth or explicit order.
pub(super) fn prototype_order(p: &[f64], kind: usize, mode: usize, f1: f64, f2: f64, nyq: f64) -> usize {
    let band = mode >= 2;
    let ripple = param(p, PASS_RIPPLE, 0.0);
    let order = if param(p, BY_TRANSITION, 0.0) >= 0.5 {
        // The order estimate uses the analog edges, not the prewarped ones: that is what
        // reproduces the order Audition's greyed field shows ("Notch around 1kHz by 6dB": 12).
        // Band modes have a skirt at each cutoff: Transition Bandwidth sets the one at Cutoff,
        // High width the one at High Cutoff, and the steeper of the two sets the order.
        let t = param(p, TRANSITION, 7.37).max(0.01);
        let w = param(p, HIGH_WIDTH, 7.625).max(0.01);
        let (a1, a2) = (2.0 * PI * f1, 2.0 * PI * f2);
        let (a0, abw) = ((a1 * a2).sqrt(), a2 - a1);
        let pass = |f: f64| {
            let ws = 2.0 * PI * f;
            (ws * ws - a0 * a0).abs() / (ws * abw)
        };
        let stop = |f: f64| {
            let ws = 2.0 * PI * f;
            abw * ws / (a0 * a0 - ws * ws).abs().max(1e-9)
        };
        let ratio = match mode {
            0 => (f1 + t).min(nyq) / f1,
            1 => f1 / (f1 - t).max(0.5),
            2 => pass((f1 - t).max(0.5)).min(pass((f2 + w).min(nyq))),
            _ => stop((f1 + t).min(f2)).min(stop((f2 - w).max(f1))),
        };
        order_for(kind, ratio, param(p, STOP_ATTN, 10.0), ripple)
    } else {
        let n = param(p, ORDER, 3.0).round().max(1.0) as usize;
        if band { n.div_ceil(2) } else { n }
    };
    order.clamp(1, if kind == 0 { 25 } else { 40 })
}

/// Transform unit-cutoff analog low-pass prototype poles into target-mode analog poles and finite zeros.
pub(super) fn analog_transform(mode: usize, proto: &[C], wc: f64, w0: f64, bw: f64) -> (Vec<C>, Vec<C>) {
    let mut poles = Vec::new();
    let mut zeros = Vec::new();
    match mode {
        0 => poles.extend(proto.iter().map(|p| p.scale(wc))),
        1 => {
            for p in proto {
                poles.push(C::new(wc, 0.0).div(*p));
                zeros.push(C::new(0.0, 0.0));
            }
        }
        2 => {
            for p in proto {
                let b = p.scale(bw);
                let disc = b.mul(b).sub(C::new(4.0 * w0 * w0, 0.0)).sqrt();
                poles.push(b.add(disc).scale(0.5));
                poles.push(b.sub(disc).scale(0.5));
                zeros.push(C::new(0.0, 0.0));
            }
        }
        _ => {
            for p in proto {
                let b = C::new(bw, 0.0).div(*p);
                let disc = b.mul(b).sub(C::new(4.0 * w0 * w0, 0.0)).sqrt();
                poles.push(b.add(disc).scale(0.5));
                poles.push(b.sub(disc).scale(0.5));
                zeros.push(C::new(0.0, w0));
                zeros.push(C::new(0.0, -w0));
            }
        }
    }
    (poles, zeros)
}

/// Map analog poles and zeros through the bilinear transform and pair them into digital SOS stages.
pub(super) fn bilinear_sections(poles: &[C], zeros: &[C], rate: f64) -> Vec<Sos> {
    // Bilinear transform; zeros at infinity land on z = -1.
    let k = 2.0 * rate;
    let bil = |s: C| C::new(k, 0.0).add(s).div(C::new(k, 0.0).sub(s));
    let zp: Vec<C> = poles.iter().map(|p| bil(*p)).collect();
    let mut zz: Vec<C> = zeros.iter().map(|z| bil(*z)).collect();
    while zz.len() < zp.len() {
        zz.push(C::new(-1.0, 0.0));
    }
    let den = quadratics(&zp);
    let num = quadratics(&zz);
    den.iter().zip(num.iter().chain(std::iter::repeat(&[1.0, 0.0, 0.0]))).map(|(d, n)| Sos { b: *n, a: [d[1], d[2]], z: [0.0; 2] }).collect()
}
