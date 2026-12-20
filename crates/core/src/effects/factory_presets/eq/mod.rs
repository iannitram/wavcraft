//! Equalizer factory presets (Graphic Equalizer 10/20/30 bands and Parametric Equalizer).

mod geq_10;
mod geq_20;
mod geq_30;

use super::super::{Effect, ParametricEq, parametric_eq_factory_presets};
use super::{DEFAULT, preset};

pub(super) fn graphic_eq(e: &dyn Effect) -> Vec<(&'static str, Vec<f64>)> {
    let mut out = geq_10::presets(e);
    for (count, list) in [(1.0, geq_20::GEQ_20), (2.0, geq_30::GEQ_30)] {
        for (name, range, gain, bands) in list {
            let (_, mut v) = preset(e, name, &[("bands", count), ("range_db", *range), ("master_db", *gain)]);
            v[1..1 + bands.len()].copy_from_slice(bands);
            // The top slider is now a treble shelf from 16 kHz. Audition's >22k/>25k value
            // was out of hearing, so the presets leave the shelf flat to sound as they did.
            v[bands.len()] = 0.0;
            out.push((name, v));
        }
    }
    out
}

pub(super) fn parametric_eq() -> Vec<(&'static str, Vec<f64>)> {
    let mut out = parametric_eq_factory_presets();
    if out.first().is_none_or(|(n, _)| *n != DEFAULT) {
        out.insert(0, preset(&ParametricEq, DEFAULT, &[]));
    }
    out
}
