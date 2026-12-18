//! Static gain-transfer curve for [`super::Dynamics`].

use super::params::{COMP, COMP_ON, EXPAND, EXPAND_ON, GATE, KNEE, LIMIT, LIMIT_ON, MAKEUP, RATIO, on};

/// The curve before the makeup and the limiter.
pub(super) fn curve_core(p: &[f64], x: f64) -> f64 {
    if on(p, EXPAND_ON) && x < p[GATE] {
        p[GATE] + (x - p[GATE]) * p[EXPAND]
    } else if on(p, COMP_ON) && p[RATIO] > 1.0 {
        let (t, r, w) = (p[COMP], p[RATIO], p[KNEE]);
        let d = x - t;
        if 2.0 * d < -w {
            x
        } else if w > 0.0 && 2.0 * d.abs() <= w {
            let k = d + w / 2.0;
            x + (1.0 / r - 1.0) * k * k / (2.0 * w)
        } else if d <= 0.0 {
            x
        } else {
            t + d / r
        }
    } else {
        x
    }
}

/// The output level in dB for an input level in dB under `params` (in the order of
/// [`crate::effects::Effect::parameters`]), makeup included. The limiter comes last, so the output
/// never exceeds `limit_db` whatever the makeup. A later curve editor draws this.
pub fn static_curve(params: &[f64], in_db: f64) -> f64 {
    let makeup = if on(params, COMP_ON) { params[MAKEUP] } else { 0.0 };
    let out = curve_core(params, in_db) + makeup;
    if on(params, LIMIT_ON) { out.min(params[LIMIT]) } else { out }
}
