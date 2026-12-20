use std::f64::consts::PI;

// TODO: share with effects/eq.rs once #135 lands

#[derive(Clone, Copy)]
pub(super) struct Coef {
    pub(super) b0: f64,
    pub(super) b1: f64,
    pub(super) b2: f64,
    pub(super) a1: f64,
    pub(super) a2: f64,
}

/// RBJ peaking EQ, normalised by a0.
pub(super) fn peaking(centre: f64, q: f64, db: f64, rate: f64) -> Coef {
    let a = 10f64.powf(db / 40.0);
    let w = 2.0 * PI * centre / rate;
    let alpha = w.sin() / (2.0 * q);
    let cw = w.cos();
    let a0 = 1.0 + alpha / a;
    Coef { b0: (1.0 + alpha * a) / a0, b1: -2.0 * cw / a0, b2: (1.0 - alpha * a) / a0, a1: -2.0 * cw / a0, a2: (1.0 - alpha / a) / a0 }
}

/// RBJ high shelf (slope 1), normalised by a0.
pub(super) fn high_shelf(corner: f64, db: f64, rate: f64) -> Coef {
    let a = 10f64.powf(db / 40.0);
    let w = 2.0 * PI * corner / rate;
    let (cw, alpha) = (w.cos(), w.sin() / 2.0 * 2f64.sqrt());
    let k = 2.0 * a.sqrt() * alpha;
    let a0 = (a + 1.0) - (a - 1.0) * cw + k;
    Coef {
        b0: a * ((a + 1.0) + (a - 1.0) * cw + k) / a0,
        b1: -2.0 * a * ((a - 1.0) + (a + 1.0) * cw) / a0,
        b2: a * ((a + 1.0) + (a - 1.0) * cw - k) / a0,
        a1: 2.0 * ((a - 1.0) - (a + 1.0) * cw) / a0,
        a2: ((a + 1.0) - (a - 1.0) * cw - k) / a0,
    }
}

/// Magnitude of a biquad at angular frequency `w`, in dB.
pub(super) fn response_db(c: &Coef, w: f64) -> f64 {
    let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
    let num = (c.b0 + c.b1 * c1 + c.b2 * c2).powi(2) + (c.b1 * s1 + c.b2 * s2).powi(2);
    let den = (1.0 + c.a1 * c1 + c.a2 * c2).powi(2) + (c.a1 * s1 + c.a2 * s2).powi(2);
    10.0 * (num / den).log10()
}
