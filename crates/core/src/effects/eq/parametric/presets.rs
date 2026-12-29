//! Built-in Audition 2025 factory presets for [`super::ParametricEq`].

use super::ParametricEq;
use super::params::peq;
use crate::effects::Effect;

struct PresetSpec {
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
    const SPECS: &[PresetSpec] = &[
        PresetSpec {
            name: "(Default)",
            master_db: 0.0,
            hp: (false, 40.0, 3),
            low: (true, 40.0, 0.0, true),
            bells: [(true, 50.0, 0.0, 2.0), (true, 200.0, 0.0, 2.0), (true, 800.0, 0.0, 2.0), (true, 3200.0, 0.0, 2.0), (true, 12800.0, 0.0, 2.0)],
            high: (true, 18000.0, 0.0, true),
            lp: (false, 18000.0, 3),
            ultra_quiet: false,
            range_96: false,
        },
        PresetSpec {
            name: "Acoustic Guitar",
            master_db: 0.0,
            hp: (false, 38.0, 3),
            low: (true, 40.0, -6.0, false),
            bells: [(false, 50.0, 0.0, 2.0), (true, 200.0, -3.0, 1.0), (false, 800.0, 0.0, 2.0), (true, 2000.0, -2.0, 1.0), (true, 5000.0, 2.0, 1.0)],
            high: (true, 15000.0, 2.0, true),
            lp: (false, 16538.0, 3),
            ultra_quiet: false,
            range_96: true,
        },
        PresetSpec {
            name: "Beefy Snare",
            master_db: 0.0,
            hp: (false, 38.0, 3),
            low: (true, 20.0, -20.0, false),
            bells: [
                (false, 50.0, 0.0, 2.0),
                (true, 271.0, 8.0, 4.0),
                (false, 2598.0, 12.4, 2.0),
                (true, 5705.0, -10.0, 1.0),
                (false, 12800.0, 0.0, 2.0),
            ],
            high: (true, 20000.0, -10.0, true),
            lp: (false, 16538.0, 3),
            ultra_quiet: false,
            range_96: true,
        },
        PresetSpec {
            name: "Full Reset",
            master_db: 0.0,
            hp: (false, 38.0, 3),
            low: (true, 40.0, 0.0, true),
            bells: [
                (false, 50.0, 0.0, 2.0),
                (false, 200.0, 0.0, 2.0),
                (false, 800.0, 0.0, 2.0),
                (false, 3200.0, 0.0, 2.0),
                (false, 12800.0, 0.0, 2.0),
            ],
            high: (true, 18000.0, 0.0, true),
            lp: (false, 16538.0, 3),
            ultra_quiet: false,
            range_96: true,
        },
        PresetSpec {
            name: "Generic Hi-Pass",
            master_db: 0.0,
            hp: (false, 38.0, 3),
            low: (true, 20.0, -38.5, false),
            bells: [
                (true, 110.0, 2.0, 1.0),
                (false, 216.0, 0.0, 2.0),
                (false, 869.0, 0.0, 2.0),
                (false, 3481.0, 0.0, 2.0),
                (false, 12358.0, 0.0, 2.0),
            ],
            high: (false, 21746.0, 0.0, true),
            lp: (false, 16538.0, 3),
            ultra_quiet: false,
            range_96: true,
        },
        PresetSpec {
            name: "Generic Low-Pass",
            master_db: 0.0,
            hp: (false, 38.0, 3),
            low: (false, 40.0, 0.0, true),
            bells: [
                (false, 50.0, 0.0, 2.0),
                (false, 200.0, 0.0, 2.0),
                (false, 800.0, 0.0, 2.0),
                (false, 3200.0, 0.0, 2.0),
                (false, 11355.0, 0.0, 2.0),
            ],
            high: (true, 20000.0, -30.0, false),
            lp: (false, 16538.0, 3),
            ultra_quiet: false,
            range_96: true,
        },
        PresetSpec {
            name: "Heavy Guitar",
            master_db: 0.0,
            hp: (false, 38.0, 3),
            low: (true, 20.0, -15.0, false),
            bells: [
                (true, 120.0, -3.0, 1.0),
                (true, 454.0, 4.0, 4.0),
                (false, 401.0, 6.0, 2.0),
                (true, 2938.0, -3.0, 1.0),
                (false, 12800.0, 0.0, 2.0),
            ],
            high: (true, 18000.0, -15.0, false),
            lp: (false, 16538.0, 3),
            ultra_quiet: false,
            range_96: true,
        },
        PresetSpec {
            name: "Kick",
            master_db: 0.0,
            hp: (false, 38.0, 3),
            low: (true, 20.0, -9.0, true),
            bells: [(true, 80.0, 3.0, 2.0), (true, 120.0, -3.0, 4.0), (false, 800.0, 0.0, 2.0), (true, 2474.0, 4.0, 2.0), (false, 12800.0, 0.0, 2.0)],
            high: (true, 18000.0, -20.0, true),
            lp: (false, 16538.0, 3),
            ultra_quiet: false,
            range_96: true,
        },
        PresetSpec {
            name: "Loudness Maximizer",
            master_db: 0.0,
            hp: (false, 38.0, 3),
            low: (true, 120.0, 3.0, false),
            bells: [
                (false, 50.0, 0.0, 2.0),
                (false, 200.0, 0.0, 2.0),
                (false, 800.0, 0.0, 2.0),
                (false, 3200.0, 0.0, 2.0),
                (false, 12800.0, 0.0, 2.0),
            ],
            high: (true, 6000.0, 6.0, false),
            lp: (false, 16538.0, 3),
            ultra_quiet: false,
            range_96: true,
        },
        PresetSpec {
            name: "Old Time Radio",
            master_db: -3.0,
            hp: (false, 38.0, 3),
            low: (true, 42.0, -5.0, true),
            bells: [
                (true, 80.0, -30.0, 4.0),
                (true, 200.0, -13.0, 4.0),
                (true, 672.0, 11.0, 4.0),
                (true, 2032.0, -12.0, 4.0),
                (false, 12800.0, 0.0, 4.0),
            ],
            high: (true, 14000.0, -22.0, true),
            lp: (false, 16538.0, 3),
            ultra_quiet: false,
            range_96: true,
        },
        PresetSpec {
            name: "Rap Vocals",
            master_db: 0.0,
            hp: (true, 80.0, 3),
            low: (true, 110.0, 6.0, true),
            bells: [(false, 50.0, 0.0, 2.0), (false, 200.0, 0.0, 2.0), (true, 291.0, -3.0, 1.5), (true, 1440.0, 5.1, 2.0), (true, 12800.0, 0.0, 2.0)],
            high: (true, 21781.0, 33.9, true),
            lp: (false, 18000.0, 3),
            ultra_quiet: true,
            range_96: true,
        },
        PresetSpec {
            name: "Vocal Enhancer",
            master_db: 0.0,
            hp: (true, 80.0, 3),
            low: (true, 110.0, 6.0, true),
            bells: [(false, 50.0, 0.0, 2.0), (false, 200.0, 0.0, 2.0), (true, 291.0, -3.0, 1.5), (true, 3200.0, 0.0, 2.0), (true, 12800.0, 0.0, 2.0)],
            high: (true, 17458.0, 13.9, true),
            lp: (false, 18000.0, 3),
            ultra_quiet: true,
            range_96: false,
        },
    ];
    SPECS.iter().map(build).collect()
}
