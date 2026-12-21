//! Second-order section cascade synthesis, frequency transforms, bilinear transform, and
//! magnitude response evaluation for the Scientific Filter.

mod transform;

use std::f64::consts::PI;

use super::prototypes::{C, bessel_poles, butter_poles, cheby_poles};
use super::{CUTOFF, GAIN, HIGH_CUTOFF, MODE, PASS_RIPPLE, TYPE};
use transform::{analog_transform, bilinear_sections, prototype_order};

/// Read finite parameter `i` from `p`, falling back to `default` when absent or non-finite.
fn param(p: &[f64], i: usize, default: f64) -> f64 {
    p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(default)
}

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

/// The designed filter: sections and overall gain.
pub struct Design {
    pub(super) sections: Vec<Sos>,
    pub(super) gain: f64,
}

impl Design {
    /// Synthesize cascaded digital second-order sections and passband-normalized gain from `p` at `rate` Hz.
    pub fn new(p: &[f64], rate: f64) -> Design {
        let kind = param(p, TYPE, 0.0).round().clamp(0.0, 3.0) as usize;
        let mode = param(p, MODE, 0.0).round().clamp(0.0, 3.0) as usize;
        let nyq = 0.49 * rate;
        let f1 = param(p, CUTOFF, 59.0).clamp(1.0, nyq);
        let f2 = param(p, HIGH_CUTOFF, 61.0).clamp(f1 * 1.0001, nyq.max(f1 * 1.0002));
        let ripple = param(p, PASS_RIPPLE, 0.0);
        // Bilinear frequency prewarping maps digital cutoff f to analog rad/s so critical edges land exactly.
        let warp = |f: f64| 2.0 * rate * (PI * f / rate).tan();
        let (w1, w2) = (warp(f1), warp(f2));
        let w0 = (w1 * w2).sqrt();
        let bw = w2 - w1;
        let order = prototype_order(p, kind, mode, f1, f2, nyq);
        let proto = match kind {
            0 => bessel_poles(order),
            1 => butter_poles(order),
            _ => cheby_poles(order, ripple),
        };
        let (poles, zeros) = analog_transform(mode, &proto, w1, w0, bw);
        let sections = bilinear_sections(&poles, &zeros, rate);
        // Normalise to unity at a pass-band frequency.
        let k = 2.0 * rate;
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
        Design { sections, gain: norm * 10f64.powf(param(p, GAIN, 0.0) / 20.0) }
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
