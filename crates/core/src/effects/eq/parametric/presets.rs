//! Built-in Audition 2025 factory presets for [`super::ParametricEq`].

mod specs_a;
mod specs_b;

use super::ParametricEq;
use super::params::peq;
use crate::effects::Effect;

/// Compact specification for one Parametric Equalizer factory preset.
pub(super) struct PresetSpec {
    name: &'static str,
    master_db: f64,
    hp: (bool, f64, usize),
    low: (bool, f64, f64, bool),
    bells: [(bool, f64, f64, f64); 5],
    high: (bool, f64, f64, bool),
    lp: (bool, f64, usize),
    ultra_quiet: bool,
    range_96: bool,
}

/// Expand a [`PresetSpec`] into its full 32-element parameter array.
fn build(spec: &PresetSpec) -> (&'static str, Vec<f64>) {
    let mut v: Vec<f64> = ParametricEq.parameters().iter().map(|d| d.default).collect();
    v[peq::MASTER_GAIN] = spec.master_db;

    v[peq::HP_ON] = if spec.hp.0 { 1.0 } else { 0.0 };
    v[peq::HP_FREQ] = spec.hp.1;
    v[peq::HP_SLOPE] = spec.hp.2 as f64;

    v[peq::LP_ON] = if spec.lp.0 { 1.0 } else { 0.0 };
    v[peq::LP_FREQ] = spec.lp.1;
    v[peq::LP_SLOPE] = spec.lp.2 as f64;

    let mut mask = 0u32;
    let mut shelf = 0u32;

    if spec.low.0 {
        mask |= peq::BIT_LOW;
    }
    v[peq::LOW_FREQ] = spec.low.1;
    v[peq::LOW_GAIN] = spec.low.2;
    if spec.low.3 {
        shelf |= peq::SHELF_LOW_GENTLE;
    }

    let bell_slots = [
        (peq::BIT_B1, peq::B1_FREQ, peq::B1_GAIN, peq::B1_Q),
        (peq::BIT_B2, peq::B2_FREQ, peq::B2_GAIN, peq::B2_Q),
        (peq::BIT_B3, peq::B3_FREQ, peq::B3_GAIN, peq::B3_Q),
        (peq::BIT_B4, peq::B4_FREQ, peq::B4_GAIN, peq::B4_Q),
        (peq::BIT_B5, peq::B5_FREQ, peq::B5_GAIN, peq::B5_Q),
    ];
    for ((bit, fi, gi, qi), &(on, hz, db, q)) in bell_slots.into_iter().zip(&spec.bells) {
        if on {
            mask |= bit;
        }
        v[fi] = hz;
        v[gi] = db;
        v[qi] = q;
    }

    if spec.high.0 {
        mask |= peq::BIT_HIGH;
    }
    v[peq::HIGH_FREQ] = spec.high.1;
    v[peq::HIGH_GAIN] = spec.high.2;
    if spec.high.3 {
        shelf |= peq::SHELF_HIGH_GENTLE;
    }

    v[peq::BAND_MASK] = f64::from(mask);
    v[peq::SHELF_FLAGS] = f64::from(shelf);
    v[peq::ULTRA_QUIET] = if spec.ultra_quiet { 1.0 } else { 0.0 };
    v[peq::RANGE_96] = if spec.range_96 { 1.0 } else { 0.0 };
    (spec.name, v)
}

/// All 12 Audition 2025 Parametric Equalizer factory presets `(name, 32-value param array)`.
pub fn parametric_eq_factory_presets() -> Vec<(&'static str, Vec<f64>)> {
    specs_a::SPECS_A.iter().chain(specs_b::SPECS_B.iter()).map(build).collect()
}
