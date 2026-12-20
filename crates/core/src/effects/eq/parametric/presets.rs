//! Built-in factory presets for [`super::ParametricEq`].

use super::ParametricEq;
use super::params::peq;
use crate::effects::Effect;

/// Built-in Parametric Equalizer presets `(name, 32-value param array)`.
pub fn parametric_eq_factory_presets() -> Vec<(&'static str, Vec<f64>)> {
    let base = || ParametricEq.parameters().iter().map(|d| d.default).collect::<Vec<f64>>();
    let mut vocal = base();
    vocal[peq::HP_ON] = 1.0;
    vocal[peq::HP_FREQ] = 80.0;
    vocal[peq::B2_FREQ] = 250.0;
    vocal[peq::B2_GAIN] = -2.5;
    vocal[peq::B2_Q] = 1.6;
    vocal[peq::B4_FREQ] = 3500.0;
    vocal[peq::B4_GAIN] = 3.5;
    vocal[peq::B4_Q] = 1.4;
    vocal[peq::HIGH_FREQ] = 10000.0;
    vocal[peq::HIGH_GAIN] = 2.0;

    let mut loudness = base();
    loudness[peq::LOW_FREQ] = 100.0;
    loudness[peq::LOW_GAIN] = 4.5;
    loudness[peq::B3_FREQ] = 1000.0;
    loudness[peq::B3_GAIN] = -2.0;
    loudness[peq::B3_Q] = 0.8;
    loudness[peq::HIGH_FREQ] = 8000.0;
    loudness[peq::HIGH_GAIN] = 4.0;

    let mut radio = base();
    radio[peq::HP_ON] = 1.0;
    radio[peq::HP_FREQ] = 350.0;
    radio[peq::HP_SLOPE] = 3.0;
    radio[peq::LP_ON] = 1.0;
    radio[peq::LP_FREQ] = 3200.0;
    radio[peq::LP_SLOPE] = 3.0;
    radio[peq::B3_FREQ] = 1400.0;
    radio[peq::B3_GAIN] = 5.0;
    radio[peq::B3_Q] = 1.5;

    let mut rap = base();
    rap[peq::HP_ON] = 1.0;
    rap[peq::HP_FREQ] = 90.0;
    rap[peq::B2_FREQ] = 300.0;
    rap[peq::B2_GAIN] = -3.0;
    rap[peq::B2_Q] = 2.0;
    rap[peq::B4_FREQ] = 4500.0;
    rap[peq::B4_GAIN] = 4.0;
    rap[peq::B4_Q] = 1.6;
    rap[peq::HIGH_FREQ] = 12000.0;
    rap[peq::HIGH_GAIN] = 3.0;

    let mut acoustic = base();
    acoustic[peq::HP_ON] = 1.0;
    acoustic[peq::HP_FREQ] = 75.0;
    acoustic[peq::B2_FREQ] = 220.0;
    acoustic[peq::B2_GAIN] = -2.5;
    acoustic[peq::B2_Q] = 1.8;
    acoustic[peq::B4_FREQ] = 4200.0;
    acoustic[peq::B4_GAIN] = 2.5;
    acoustic[peq::B4_Q] = 1.2;
    acoustic[peq::HIGH_FREQ] = 10000.0;
    acoustic[peq::HIGH_GAIN] = 3.5;

    let mut rumble = base();
    rumble[peq::HP_ON] = 1.0;
    rumble[peq::HP_FREQ] = 80.0;
    rumble[peq::HP_SLOPE] = 3.0;

    vec![
        ("(Default)", base()),
        ("Vocal Enhancer", vocal),
        ("Loudness Maximizer", loudness),
        ("Old Time Radio", radio),
        ("Rap Vocals", rap),
        ("Acoustic Guitar", acoustic),
        ("High-Pass 80 Hz", rumble),
    ]
}
