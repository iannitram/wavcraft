//! Notch Filter factory presets.

mod data;

use super::super::super::{Effect, notch};
use super::super::preset;

/// Notch Filter: six notches (frequency, gain, enabled), Notch Width, Ultra Quiet and the fixed
/// gain when "Fix Gain to" is on.
#[allow(clippy::too_many_arguments)]
fn notch_preset(
    effect: &dyn Effect,
    name: &'static str,
    freqs: [f64; 6],
    gains: [f64; 6],
    on: [bool; 6],
    width: f64,
    quiet: bool,
    fix: Option<f64>,
) -> (&'static str, Vec<f64>) {
    let (_, mut v) = preset(effect, name, &[]);
    for n in 0..6 {
        let at = n * notch::STRIDE;
        v[at] = freqs[n];
        v[at + 1] = gains[n];
        v[at + 2] = if on[n] { 1.0 } else { 0.0 };
    }
    v[notch::WIDTH] = width;
    v[notch::ULTRA_QUIET] = if quiet { 1.0 } else { 0.0 };
    v[notch::FIX_GAIN] = if fix.is_some() { 1.0 } else { 0.0 };
    v[notch::FIX_GAIN_DB] = fix.unwrap_or(-30.0);
    (name, v)
}

/// Append all Notch Filter factory presets to `out`.
pub(in super::super) fn notch(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    for &(name, f, g, on, width, quiet, fix) in &data::PRESETS {
        out.push(notch_preset(e, name, f, g, on, width, quiet, fix));
    }
}
