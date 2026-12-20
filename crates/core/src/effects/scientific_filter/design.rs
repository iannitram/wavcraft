//! Second-order section cascade synthesis, frequency transforms, bilinear transform, and
//! magnitude response evaluation for the Scientific Filter.

use std::f64::consts::PI;

use super::prototypes::{C, bessel_poles, butter_poles, cheby_poles, order_for};
use super::{BY_TRANSITION, CUTOFF, GAIN, HIGH_CUTOFF, HIGH_WIDTH, MODE, ORDER, PASS_RIPPLE, STOP_ATTN, TRANSITION, TYPE};

#[derive(Clone, Copy, Default)]
pub(super) struct Sos {
    pub(super) b: [f64; 3],
    pub(super) a: [f64; 2],
    pub(super) z: [f64; 2],
}

impl Sos {
    /// Advance one sample through this transposed Direct Form II second-order section.
    pub(super) fn tick(&mut self, x: f64) -> f64 {
        // Transposed Direct Form II minimizes internal overflow and roundoff noise in high-order cascades.
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// Split roots into conjugate pairs and reals, returning quadratic factors (1, -2re, |r|^2) or
/// (1, -(r1 + r2), r1 r2); a lone real gives (1, -r, 0).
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

/// The designed filter: sections and overall gain.
pub struct Design {
    pub(super) sections: Vec<Sos>,
    pub(super) gain: f64,
}

impl Design {
    /// Synthesize cascaded digital second-order sections and passband-normalized gain from `p` at `rate` Hz.
    pub fn new(p: &[f64], rate: f64) -> Design {
        let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let kind = get(TYPE, 0.0).round().clamp(0.0, 3.0) as usize;
        let mode = get(MODE, 0.0).round().clamp(0.0, 3.0) as usize;
        let band = mode >= 2;
        let nyq = 0.49 * rate;
        let f1 = get(CUTOFF, 59.0).clamp(1.0, nyq);
        let f2 = get(HIGH_CUTOFF, 61.0).clamp(f1 * 1.0001, nyq.max(f1 * 1.0002));
        let ripple = get(PASS_RIPPLE, 0.0);
        // Bilinear frequency prewarping maps digital cutoff f to analog rad/s so critical edges land exactly.
        let warp = |f: f64| 2.0 * rate * (PI * f / rate).tan();
        let (w1, w2) = (warp(f1), warp(f2));
        let w0 = (w1 * w2).sqrt();
        let bw = w2 - w1;
        let order = if get(BY_TRANSITION, 0.0) >= 0.5 {
            // The order estimate uses the analog edges, not the prewarped ones: that is what
            // reproduces the order Audition's greyed field shows ("Notch around 1kHz by 6dB": 12).
            // Band modes have a skirt at each cutoff: Transition Bandwidth sets the one at Cutoff,
            // High width the one at High Cutoff, and the steeper of the two sets the order.
            let t = get(TRANSITION, 7.37).max(0.01);
            let w = get(HIGH_WIDTH, 7.625).max(0.01);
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
            order_for(kind, ratio, get(STOP_ATTN, 10.0), ripple)
        } else {
            let n = get(ORDER, 3.0).round().max(1.0) as usize;
            if band { n.div_ceil(2) } else { n }
        };
        let order = order.clamp(1, if kind == 0 { 25 } else { 40 });
        let proto = match kind {
            0 => bessel_poles(order),
            1 => butter_poles(order),
            _ => cheby_poles(order, ripple),
        };
        // Frequency transform: analog poles and zeros (zeros at infinity are left out).
        let mut poles = Vec::new();
        let mut zeros = Vec::new();
        let wc = w1;
        match mode {
            0 => poles.extend(proto.iter().map(|p| p.scale(wc))),
            1 => {
                for p in &proto {
                    poles.push(C::new(wc, 0.0).div(*p));
                    zeros.push(C::new(0.0, 0.0));
                }
            }
            2 => {
                for p in &proto {
                    let b = p.scale(bw);
                    let disc = b.mul(b).sub(C::new(4.0 * w0 * w0, 0.0)).sqrt();
                    poles.push(b.add(disc).scale(0.5));
                    poles.push(b.sub(disc).scale(0.5));
                    zeros.push(C::new(0.0, 0.0));
                }
            }
            _ => {
                for p in &proto {
                    let b = C::new(bw, 0.0).div(*p);
                    let disc = b.mul(b).sub(C::new(4.0 * w0 * w0, 0.0)).sqrt();
                    poles.push(b.add(disc).scale(0.5));
                    poles.push(b.sub(disc).scale(0.5));
                    zeros.push(C::new(0.0, w0));
                    zeros.push(C::new(0.0, -w0));
                }
            }
        }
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
        let sections: Vec<Sos> =
            den.iter().zip(num.iter().chain(std::iter::repeat(&[1.0, 0.0, 0.0]))).map(|(d, n)| Sos { b: *n, a: [d[1], d[2]], z: [0.0; 2] }).collect();
        // Normalise to unity at a pass-band frequency.
        let f_ref = match mode {
            0 | 3 => 0.0,
            1 => 0.5 * rate,
            _ => (w0 / k).atan() * rate / PI,
        };
        let w = 2.0 * PI * f_ref / rate;
        let z1 = C::new(w.cos(), -w.sin());
        let z2 = z1.mul(z1);
        let mut h = C::new(1.0, 0.0);
        for s in &sections {
            let n = C::new(s.b[0], 0.0).add(z1.scale(s.b[1])).add(z2.scale(s.b[2]));
            let d = C::new(1.0, 0.0).add(z1.scale(s.a[0])).add(z2.scale(s.a[1]));
            h = h.mul(n.div(d));
        }
        let norm = if h.abs() > 1e-30 { 1.0 / h.abs() } else { 1.0 };
        Design { sections, gain: norm * 10f64.powf(get(GAIN, 0.0) / 20.0) }
    }

    /// The magnitude response (dB) at `hz`.
    pub fn response_db(&self, hz: f64, rate: f64) -> f64 {
        let w = 2.0 * PI * hz / rate;
        let z1 = C::new(w.cos(), -w.sin());
        let z2 = z1.mul(z1);
        let mut h = C::new(self.gain, 0.0);
        for s in &self.sections {
            let n = C::new(s.b[0], 0.0).add(z1.scale(s.b[1])).add(z2.scale(s.b[2]));
            let d = C::new(1.0, 0.0).add(z1.scale(s.a[0])).add(z2.scale(s.a[1]));
            h = h.mul(n.div(d));
        }
        20.0 * h.abs().max(1e-30).log10()
    }

    /// Return the number of cascaded second-order sections in this filter design.
    pub fn order(&self) -> usize {
        self.sections.len()
    }
}
